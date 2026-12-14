//! The state and observation invariants checked after every step of a fuzzed game.

use std::iter::once;

use pkm_engine::actions::Action;
use pkm_engine::cards::CardId;
use pkm_engine::effects::{Op, PromptKind, attack_effect_at, rule_effect};
use pkm_engine::encode::codes;
use pkm_engine::game::Game;
use pkm_engine::observe::{effect_prompt, token};
use pkm_engine::state::{Decision, Event, EventKind, Slot, Source};
use pkm_engine::testing::print;
use pkm_engine::{
    MAX_BENCH_SLOTS, MAX_TURNS, bench_limit, condition_immune, deck_search_owner, tool_limit,
};

pub fn check_invariants(game: &Game, decks: &[Vec<CardId>; 2]) {
    let s = &game.state;
    // Every legal action has its own index in the action space (`encode` panics on one outside).
    let c = codes(s);
    let mut distinct = c.codes.clone();
    distinct.sort();
    distinct.dedup();
    assert_eq!(
        distinct.len(),
        c.actions.len(),
        "two actions share an index"
    );
    for (p, expected) in decks.iter().enumerate() {
        let mut got = s.cards_of(p);
        got.sort();
        assert_eq!(&got, expected, "card conservation, player {p}");
        let bench = s.players[p].bench.len();
        assert!(bench <= MAX_BENCH_SLOTS);
        // The face-up Prize cards are the last ones: never more than there are.
        let pl = &s.players[p];
        assert!(
            pl.prizes_up as usize <= pl.prizes.len(),
            "face-up Prize cards, player {p}"
        );
        // At most 2 Tools, and no more than the limit (2 only on a Rotom while a Rotom ex's Multi
        // Adapter works) once no effect or decision is open (the Multi Adapter discard frame).
        // The name check does not trust `tool_limit`: only a Rotom ever holds 2.
        let active = pl.active.iter().map(|m| (Slot::Active, m));
        let benched = pl.bench.iter().enumerate();
        for (slot, m) in active.chain(benched.map(|(i, m)| (Slot::Bench(i as u8), m))) {
            assert!(m.tools.len() <= 2, "{} Tools, player {p}", m.tools.len());
            if s.effects.is_empty() && s.pending.is_empty() && !game.is_over() {
                assert!(
                    m.tools.len() <= tool_limit(s, p, slot),
                    "{} Tools on {}, player {p}",
                    m.tools.len(),
                    m.top().name
                );
                assert!(
                    m.tools.len() < 2 || m.top().name.contains("Rotom"),
                    "2 Tools on {}, player {p}",
                    m.top().name
                );
            }
        }
        // Only an open effect (Bench-filling Abilities) or a pending discard may exceed the limit.
        if s.effects.is_empty() && s.pending.is_empty() && !game.is_over() {
            assert!(
                bench <= bench_limit(s, p),
                "bench {bench} over its limit, player {p}, stadium {:?}, events {:?}",
                s.stadium,
                &s.events[s.events.len().saturating_sub(6)..]
            );
        }
    }
    if s.effects.is_empty() {
        assert!(
            s.players
                .iter()
                .all(|pl| { pl.active.iter().chain(&pl.bench).all(|m| !m.hit_by_attack) }),
            "hit_by_attack left set"
        );
        // In the Main phase with nothing to decide, no marker is from an earlier turn (a game
        // drawn by the turn limit stops at turn MAX_TURNS + 1 with its markers as they were).
        if s.pending.is_empty() && s.turn > 0 && s.turn <= MAX_TURNS {
            for pl in &s.players {
                for m in pl.active.iter().chain(&pl.bench) {
                    assert!(m.markers.iter().all(|k| k.turn >= s.turn), "stale marker");
                }
            }
        }
    }
    // All knockouts are resolved whenever no effect frame is open, except while a Retreat Cost is
    // paid one Energy at a time: a discarded Growing Grass Energy lowers the HP before the swap,
    // and the end of the retreat (`finish_retreat`) resolves it.
    if s.effects.is_empty() {
        assert!(s.queued.is_empty() && s.reattach.is_empty(), "stale queue");
        let paying = matches!(
            s.pending.last().map(|p| p.decision),
            Some(Decision::RetreatPayment { .. })
        );
        for (i, pl) in s.players.iter().enumerate() {
            // Only the Active of the player who pays may be over its HP.
            let exempt = paying && i == s.current;
            assert!(
                pl.bench.iter().all(|m| !pkm_engine::knocked_out(s, m)),
                "unresolved KO on the Bench"
            );
            assert!(
                exempt || pl.active.iter().all(|m| !pkm_engine::knocked_out(s, m)),
                "unresolved KO"
            );
        }
    }
    // Nothing of a Knock Out is still owed once no frame is open in a running game:
    // `knockout::settle` runs at the top of every `advance` step, so the Prize cards, the Wonder
    // Kiss coins and the win check are done before any decision with no frame (a promotion, a
    // Retreat payment, the Main phase). A finished game is left out: `settle` skips it, so a game
    // a printed "you win the game" ends (`Op::WinGame` closes every frame) may keep it.
    if s.effects.is_empty() && !game.is_over() {
        assert!(
            !s.ko_pending
                && s.ko_prizes == [0, 0]
                && s.coin_prizes == [false; 2]
                && s.took_prizes == [false; 2],
            "Knock Out left open: ko_pending {}, ko_prizes {:?}, coin_prizes {:?}, took_prizes {:?}",
            s.ko_pending,
            s.ko_prizes,
            s.coin_prizes,
            s.took_prizes
        );
    }
    // A Pokémon that cannot have Special Conditions (a fossil, Festival Grounds) has none once
    // every effect is done.
    if s.effects.is_empty() && s.pending.is_empty() {
        for (p, pl) in s.players.iter().enumerate() {
            let slots = (0..pl.bench.len() as u8).map(Slot::Bench);
            for slot in once(Slot::Active).chain(slots) {
                let Some(m) = pl.slot(slot) else { continue };
                let ill = m.poisoned || m.burned || m.rotation.is_some();
                assert!(
                    !(ill && condition_immune(s, p, slot)),
                    "immune Pokémon with a condition"
                );
            }
        }
    }
    for pl in &s.players {
        for m in pl.active.iter().chain(&pl.bench) {
            assert!(m.attacked_turn <= s.turn, "attacked_turn in the future");
        }
        assert!(
            pl.known_top as usize <= pl.deck.len(),
            "known deck top past the deck"
        );
    }
    assert!(s.flags.attacks <= 2, "more than two attacks in a turn");
    // Energy rules, once nothing is open: Team Rocket's Energy only on Team Rocket's
    // Pokémon, and the waiting player holds no Ignition Energy (it goes at the end of the turn).
    if s.effects.is_empty() && s.pending.is_empty() && !game.is_over() {
        let rocket = print("DRI", "182");
        let ignition = print("WHT", "86");
        for (p, pl) in s.players.iter().enumerate() {
            for m in pl.active.iter().chain(&pl.bench) {
                if m.energy.contains(&rocket) {
                    assert!(
                        m.top().name.starts_with("Team Rocket's "),
                        "Team Rocket's Energy on {}",
                        m.top().name
                    );
                }
                if s.turn > 0 && p != s.current {
                    assert!(!m.energy.contains(&ignition), "Ignition left over a turn");
                }
            }
        }
    }
    // A finished game has no open effect frame and no open decision.
    if game.is_over() {
        assert!(s.effects.is_empty(), "effect frame in a finished game");
        assert!(s.pending.is_empty(), "decision in a finished game");
    }
    check_observations(game, decks);
    if game.is_over() {
        return;
    }
    // Covers an open effect frame too: it always offers a legal action.
    assert!(!game.legal_actions().is_empty());
    match s.pending.last() {
        // No orphan frame: with no open decision, no effect is running.
        None => {
            assert!(s.effects.is_empty(), "orphan effect frame");
            if s.turn > 0 {
                assert!(s.players.iter().all(|pl| pl.active.is_some()));
            }
            // Festival Lead: the second attack's decision offers attacks and EndTurn, never
            // EndTurn alone, and there is no third.
            if s.flags.attacks > 0 {
                let legal = game.legal_actions();
                assert!(
                    s.flags.attacks == 1 && legal.len() > 1,
                    "no attack to offer"
                );
                assert!(legal.iter().all(|a| matches!(
                    a,
                    Action::Attack(_) | Action::AttackWith { .. } | Action::EndTurn
                )));
            }
        }
        Some(p) if p.decision == Decision::Effect => {
            let f = s.effects.last().expect("an Effect decision has a frame");
            // The frame's owner decides, except when the opponent picks from their own cards:
            // Bounce Back (their Bench), "your opponent discards" (their hand), Lt. Surge's
            // Bargain (the opponent answers Yes / Done), Tyme (they guess a number) and Pleasing
            // Present (they attach from their hand); the last three are checked below.
            let kind = effect_prompt(s).map(|q| q.kind);
            let chooser_is_opponent = p.player == 1 - f.owner
                && matches!(
                    kind,
                    Some(
                        PromptKind::SwitchMine
                            | PromptKind::UseAbility
                            | PromptKind::OppDiscardsFromHand
                            | PromptKind::DiscardBench
                            | PromptKind::ChooseMode
                            | PromptKind::AttachFromHand
                    )
                );
            assert!(f.owner == p.player || chooser_is_opponent, "wrong decider");
            let op = match f.source {
                Source::Trainer(c) => rule_effect(c).map(|e| e.ops[f.pc as usize]),
                Source::Attack { card, index } => {
                    attack_effect_at(card, index).map(|e| e.ops[f.pc as usize])
                }
                _ => None,
            };
            let theirs = match kind {
                Some(PromptKind::UseAbility) => Some(Op::AskOppPrizes),
                Some(PromptKind::ChooseMode) => Some(Op::TymeGuess),
                _ => None,
            };
            if p.player != f.owner && theirs.is_some() {
                assert_eq!(op, theirs, "wrong decider");
            }
            if p.player != f.owner && kind == Some(PromptKind::AttachFromHand) {
                assert!(
                    matches!(op, Some(Op::OppAttachFromHand { .. })),
                    "wrong decider"
                );
            }
            // Hand picks: "your opponent discards" offers the decider's own hand, looking at
            // the revealed hand offers the other player's hand, Pleasing Present the opponent's own.
            let hand_of = match kind {
                Some(PromptKind::OppDiscardsFromHand) => Some(p.player),
                Some(PromptKind::ChooseFromOppHand) => Some(1 - p.player),
                Some(PromptKind::AttachFromHand) if p.player != f.owner => Some(p.player),
                _ => None,
            };
            if let Some(owner) = hand_of {
                for a in game.legal_actions() {
                    if let Action::ChooseCard(c) = a {
                        assert!(s.players[owner].hand.contains(&c), "pick outside the hand");
                    }
                }
            }
        }
        Some(_) => {}
    }
}

/// Each viewer's observation shows only events visible to them (nothing private to the other
/// player, e.g. Ciphermaniac / Academy Reveal rows) and has choices only when they decide.
pub fn check_observations(game: &Game, decks: &[Vec<CardId>; 2]) {
    let s = &game.state;
    for (viewer, deck) in decks.iter().enumerate() {
        let obs = game.observe(viewer);
        let visible: Vec<&Event> = s
            .events
            .iter()
            .filter(|e| e.private_to.is_none_or(|p| p as usize == viewer))
            .collect();
        let rows = obs.events.iter().filter(|r| r[0] != 0).count();
        assert_eq!(rows, visible.len().min(obs.events.len()), "event rows");
        let reveal = EventKind::Reveal as i32 + 1;
        let shown = obs.events.iter().filter(|r| r[0] == reveal).count();
        let newest = visible.iter().rev().take(obs.events.len());
        let expected = newest.filter(|e| e.kind == EventKind::Reveal).count();
        assert_eq!(shown, expected, "reveal rows of viewer {viewer}");
        // My own sorted 60, always; my deck's cards only while I search it.
        let list: Vec<i32> = deck.iter().map(|&c| token(c)).collect();
        assert_eq!(obs.decklist.to_vec(), list, "decklist of viewer {viewer}");
        let cards = &obs.deck_cards;
        if deck_search_owner(s) == Some(viewer) {
            let deck = &s.players[viewer].deck;
            let n = deck.len();
            assert!(cards[..n].iter().all(|&t| t != 0) && cards[n..].iter().all(|&t| t == 0));
            assert!(
                cards[..n].windows(2).all(|w| w[0] <= w[1]),
                "deck_cards sorted"
            );
            let mut rest = list.clone();
            for t in &cards[..n] {
                let at = rest
                    .iter()
                    .position(|x| x == t)
                    .expect("deck_cards in decklist");
                rest.remove(at);
            }
        } else {
            assert!(
                cards.iter().all(|&t| t == 0),
                "deck_cards shown outside a search"
            );
        }
        // The marker columns (24 deals_more, 28 other_markers) stay in range.
        for side in obs.pokemon_feats.iter() {
            for f in side.iter() {
                assert!(f[24] >= 0.0, "deals_more below 0");
                assert!(f[28] == 0.0 || f[28] == 1.0, "other_markers is a flag");
            }
        }
        let has_choices = obs.choices.iter().any(|&c| c != 0);
        if game.is_over() || game.decision_player() != viewer {
            assert!(!has_choices, "choices shown to a non-decider");
        }
    }
}
