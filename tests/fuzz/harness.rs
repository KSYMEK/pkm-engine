//! The fuzz driver: seeded bots, deck loaders and the loop that plays games and checks invariants.

use std::collections::BTreeMap;
use std::fs;

use crate::coverage::{Programs, evolve_offer, ex_into_crustle, multi_unit_attack, programs_of};
use crate::invariants::check_invariants;
use pkm_engine::actions::Action;
use pkm_engine::cards::card;
use pkm_engine::deck::Deck;
use pkm_engine::effects::{
    MarkerKind, Op, PromptKind, Trigger, ability_effect, attack_effect_at, effect,
};
use pkm_engine::game::Game;
use pkm_engine::observe::effect_prompt;
use pkm_engine::state::{Event, EventKind, GameResult, RuleStep, Source, State};
use pkm_engine::testing::print;
use pkm_engine::{MAX_TURNS, max_hp};
use rand::{RngExt, SeedableRng};
use rand_chacha::ChaCha8Rng;

/// Seeds per run; the debug build (pre-commit hook) plays fewer games than the release build.
pub fn seeds(debug: u64, release: u64) -> u64 {
    if cfg!(debug_assertions) {
        debug
    } else {
        release
    }
}

pub fn dragapult() -> Deck {
    Deck::parse(&fs::read_to_string("decks/meta/dragapult.txt").unwrap()).unwrap()
}

pub fn meta(name: &str) -> Deck {
    Deck::parse(&fs::read_to_string(format!("decks/meta/{name}.txt")).unwrap()).unwrap()
}

pub fn slowking() -> Deck {
    Deck::parse(&fs::read_to_string("decks/meta/slowking.txt").unwrap()).unwrap()
}

/// Abilities: look at the deck, play from the hand, attach from the hand, discard a Stadium.
pub fn abilities() -> Deck {
    let text = fs::read_to_string("tests/fixtures/abilities.txt").unwrap();
    Deck::parse(&text).unwrap()
}

/// N's Zoroark ex (Night Joker) with N's PP Up, Special Red Card and Koraidon-free support.
pub fn ns_zoroark() -> Deck {
    let text = fs::read_to_string("tests/fixtures/ns-zoroark-playable.txt").unwrap();
    Deck::parse(&text).unwrap()
}

/// The N's Zoroark ex list with 2 Team Rocket's Bother-Bot, which turns Prize cards face up.
pub fn ns_zoroark_bother_bot() -> Deck {
    let text = fs::read_to_string("tests/fixtures/ns-zoroark.txt").unwrap();
    Deck::parse(&text).unwrap()
}

/// Blowtorch, Transformation Tome, Hero's Cape, Lucky Helmet and a Stadium to discard.
pub fn items_and_tools() -> Deck {
    let text = fs::read_to_string("tests/fixtures/items-and-tools.txt").unwrap();
    Deck::parse(&text).unwrap()
}

/// Rare Candy, evolving from the deck (Ascension, Cellular Evolution, Evo-Powder) and the
/// evolve-from-hand Abilities, with Gravity Mountain.
pub fn evolution() -> Deck {
    let text = fs::read_to_string("tests/fixtures/evolution.txt").unwrap();
    Deck::parse(&text).unwrap()
}

/// "Choose 1" cards (Kieran, Brock's Scouting), Lumiose City and the other Crustle deck Trainers.
pub fn modes() -> Deck {
    let text = fs::read_to_string("tests/fixtures/modes.txt").unwrap();
    Deck::parse(&text).unwrap()
}

pub fn decks() -> (Deck, Deck) {
    let fire = fs::read_to_string("decks/vanilla-fire.txt").unwrap();
    let water = fs::read_to_string("decks/vanilla-water.txt").unwrap();
    (Deck::parse(&fire).unwrap(), Deck::parse(&water).unwrap())
}

/// Festival Lead (Dipplin, Seaking) under Festival Grounds, with Ignition Energy.
pub fn festival() -> Deck {
    Deck::parse(&fs::read_to_string("tests/fixtures/festival.txt").unwrap()).unwrap()
}

/// Knock Out reactions of different names: Maractus, Pecharunt, Huntail and Amulet of Hope.
pub fn knock_out_reactions() -> Deck {
    let text = fs::read_to_string("tests/fixtures/knock-out-reactions.txt").unwrap();
    Deck::parse(&text).unwrap()
}

/// Jet, Ignition, Luminous, Prism, Rocky Fighting, Voltaic Lightning and Legacy Energy.
pub fn special_energy() -> Deck {
    Deck::parse(&fs::read_to_string("tests/fixtures/special-energy.txt").unwrap()).unwrap()
}

/// How the bot picks. `Uniform`: any legal action. `Attacker`: an attack when one is legal
/// (p = 0.9). `Builder`: also Evolve, then AttachEnergy, in the main phase (p = 0.8 each).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Mode {
    Uniform,
    Attacker,
    Builder,
}

/// A random legal action of the kind `keep` accepts, taken with probability `p`.
pub fn prefer(
    legal: &[Action],
    rng: &mut ChaCha8Rng,
    p: f64,
    keep: fn(&Action) -> bool,
) -> Option<Action> {
    let some: Vec<&Action> = legal.iter().filter(|a| keep(a)).collect();
    if some.is_empty() || !rng.random_bool(p) {
        return None;
    }
    Some(some[rng.random_range(0..some.len())].clone())
}

pub fn pick(game: &Game, legal: &[Action], rng: &mut ChaCha8Rng, mode: Mode) -> Action {
    if mode == Mode::Builder && game.state.pending.is_empty() {
        let evolve = |a: &Action| matches!(a, Action::Evolve { .. });
        let attach = |a: &Action| matches!(a, Action::AttachEnergy { .. });
        if let Some(a) = prefer(legal, rng, 0.8, evolve).or_else(|| prefer(legal, rng, 0.8, attach))
        {
            return a;
        }
    }
    if mode == Mode::Attacker {
        // A Basic whose Ability puts it onto the Bench from the hand (Talonflame ex).
        let from_hand = |a: &Action| {
            matches!(a, Action::PlayBasic(c) if card(*c).abilities.iter().any(|ab|
                matches!(effect(&ab.text).map(|e| e.trigger), Some(Trigger::FromHand { .. }))))
        };
        if let Some(a) = prefer(legal, rng, 0.8, from_hand) {
            return a;
        }
    }
    if mode != Mode::Uniform {
        let attack = |a: &Action| matches!(a, Action::Attack(_) | Action::AttackWith { .. });
        if let Some(a) = prefer(legal, rng, 0.9, attack) {
            return a;
        }
    }
    legal[rng.random_range(0..legal.len())].clone()
}

/// How many events one step appended (the log keeps only the newest `MAX_EVENTS`).
// ponytail: matches the longest overlap, so a log of identical events can undercount; stats only
pub fn appended(old: &[Event], new: &[Event]) -> usize {
    (0..=new.len())
        .find(|&k| {
            let keep = new.len() - k;
            keep <= old.len() && new[..keep] == old[old.len() - keep..]
        })
        .expect("the empty overlap always matches")
}

pub fn end_reason(s: &State) -> &'static str {
    match s.result.expect("game over") {
        GameResult::Tie if s.truncated => "tie: limit",
        GameResult::Tie => "tie: both win",
        GameResult::Win(w) if s.players[w].prizes.is_empty() => "win: prizes",
        GameResult::Win(w) if !s.players[1 - w].has_pokemon_in_play() => "win: no Pokémon",
        GameResult::Win(_) => "win: deck-out",
    }
}

#[derive(Debug, Default)]
pub struct Stats {
    pub end: BTreeMap<&'static str, u64>,
    pub attacks: u64,
    pub knockouts: u64,
    pub attack_with: u64,
    pub choose_attack: u64,
    pub use_stadium: u64,
    pub attach_tool: u64,
    pub helmet_draws: u64,
    pub boomerang_returns: u64,
    pub opponent_decisions: u64,
    pub markers: u64,
    pub heals: u64,
    pub discard_bench: u64,
    pub talonflame: u64,
    pub night_joker: u64,
    pub modified_hp_kos: u64,
    /// Evolutions by an effect (Rare Candy, from the deck), not by the Evolve action.
    pub effect_evolutions: u64,
    /// Uses of an Ability offered after evolving from the hand (Psychic Draw).
    pub evolve_abilities: u64,
    /// Steps that offered a pick from a revealed opponent's hand, or made the opponent discard.
    pub opp_hand: u64,
    /// Steps that offered a "Choose 1" mode.
    pub choose_mode: u64,
    /// `Yes` answers to an Ability offered after evolving from the hand.
    pub evolve_offers: u64,
    /// Attacks after which the attacker's side got damage counters (Spiky Energy).
    pub attacker_counters: u64,
    /// Attacks of an ex with printed damage into Crustle's Active that dealt no damage.
    pub ex_walled: u64,
    /// Second attacks in a turn (Festival Lead).
    pub second_attack: u64,
    /// Attacks whose cost has more symbols than the attacker has Energy cards (multi-unit Energy).
    pub multi_unit_paid: u64,
    /// Steps that offered the Torment choice (`LockOppAttack`).
    pub lock_opp_attack: u64,
    /// Ignition Energy discarded at the end of the turn or by an attack.
    pub end_of_turn_discard: u64,
    /// Steps that offered an "up to" discard from the hand (`Done` is legal).
    pub discard_up_to: u64,
    /// Jet Energy attached from the hand that switched the Active.
    pub jet_switch: u64,
    /// `ChooseCard` answers to an `AttachAny` decision.
    pub attach_any: u64,
    /// `Yes` answers to a `MayFor`.
    pub may_for: u64,
    /// Knock Outs of a Pokémon that got no `Damage` event in the same step.
    pub effect_ko: u64,
    /// `Damage` events while a `DealsMore`, `AttackDealsMore` or `TakesMore` marker was in play.
    pub marker_boost: u64,
    /// Attacks that put counters on the attacker while the defender had a `Retaliate` marker.
    pub retaliate: u64,
    /// Steps that asked which waiting effect resolves next (`PromptKind::ChooseNextEffect`).
    pub choose_next_effect: u64,
    /// Steps that asked which Prize card to take (`PromptKind::TakePrize`).
    pub take_prize: u64,
    /// Programs that ran: "attack: <text>", "trainer: <text>", "ability: <text>".
    pub ran: Programs,
}

impl Stats {
    pub fn count(&self, name: &str) -> u64 {
        match name {
            "markers" => self.markers,
            "heals" => self.heals,
            "discard_bench" => self.discard_bench,
            "talonflame" => self.talonflame,
            "night_joker" => self.night_joker,
            "modified_hp_kos" => self.modified_hp_kos,
            "effect_evolutions" => self.effect_evolutions,
            "evolve_abilities" => self.evolve_abilities,
            "opp_hand" => self.opp_hand,
            "choose_mode" => self.choose_mode,
            "evolve_offers" => self.evolve_offers,
            "attacker_counters" => self.attacker_counters,
            "ex_walled" => self.ex_walled,
            "second_attack" => self.second_attack,
            "multi_unit_paid" => self.multi_unit_paid,
            "lock_opp_attack" => self.lock_opp_attack,
            "end_of_turn_discard" => self.end_of_turn_discard,
            "discard_up_to" => self.discard_up_to,
            "jet_switch" => self.jet_switch,
            "attach_any" => self.attach_any,
            "may_for" => self.may_for,
            "effect_ko" => self.effect_ko,
            "marker_boost" => self.marker_boost,
            "retaliate" => self.retaliate,
            "choose_next_effect" => self.choose_next_effect,
            "take_prize" => self.take_prize,
            _ => panic!("unknown stat {name}"),
        }
    }
}

/// The op the top effect frame is at (for the op stats).
pub fn current_op(s: &State) -> Option<Op> {
    let f = s.effects.last()?;
    let effect = match f.source {
        Source::Attack { card, index } => attack_effect_at(card, index),
        Source::Ability { card, index, .. } => ability_effect(card, index),
        Source::Trainer(c) => card(c).rules.iter().find_map(|r| effect(r)),
        Source::Retaliate(..) => return Some(Op::Retaliate),
        Source::Rule(_, RuleStep::TakePrize) => return Some(Op::TakePrize),
        Source::Rule(..) => return Some(Op::ChooseNextEffect),
    };
    effect.and_then(|e| e.ops.get(f.pc as usize).copied())
}

/// Does any Pokémon in play carry a marker accepted by `wanted`?
pub fn has_marker(s: &State, wanted: fn(&MarkerKind) -> bool) -> bool {
    s.players.iter().any(|pl| {
        pl.active
            .iter()
            .chain(&pl.bench)
            .any(|m| m.markers.iter().any(|k| wanted(&k.kind)))
    })
}

pub fn boosts(k: &MarkerKind) -> bool {
    matches!(
        k,
        MarkerKind::DealsMore(_) | MarkerKind::AttackDealsMore(..) | MarkerKind::TakesMore(_)
    )
}

pub fn retaliates(k: &MarkerKind) -> bool {
    matches!(k, MarkerKind::Retaliate(_))
}

/// Plays `seeds` games and checks the invariants after every step.
pub fn fuzz(deck_a: &Deck, deck_b: &Deck, seeds: u64, mode: Mode) -> Stats {
    let mut sorted = [deck_a.cards.clone(), deck_b.cards.clone()];
    for cards in sorted.iter_mut() {
        cards.sort();
    }
    let mut stats = Stats::default();
    for seed in 0..seeds {
        let mut game = match Game::new(deck_a, deck_b, seed) {
            Ok(game) => game,
            Err(_) => panic!("decks must be legal"),
        };
        // Same bot RNG scheme as play_random_game.
        let mut rng = ChaCha8Rng::seed_from_u64(seed ^ 0x9E37_79B9_7F4A_7C15);
        let mut prizes = [usize::MAX; 2];
        check_invariants(&game, &sorted);
        while !game.is_over() {
            let actions = game.legal_actions();
            let pick = pick(&game, &actions, &mut rng, mode);
            stats.attacks += matches!(pick, Action::Attack(_)) as u64;
            let attack = matches!(pick, Action::Attack(_) | Action::AttackWith { .. });
            stats.second_attack += (attack && game.state.flags.attacks == 1) as u64;
            stats.multi_unit_paid += multi_unit_attack(&game.state, &pick) as u64;
            stats.attack_with += matches!(pick, Action::AttackWith { .. }) as u64;
            stats.use_stadium += matches!(pick, Action::UseStadium) as u64;
            stats.attach_tool += matches!(pick, Action::AttachTool { .. }) as u64;
            let prompt = effect_prompt(&game.state).map(|q| q.kind);
            stats.choose_attack += (prompt == Some(PromptKind::ChooseAttack)) as u64;
            if let (Some(p), Some(f)) = (game.state.pending.last(), game.state.effects.last()) {
                stats.opponent_decisions += (prompt.is_some() && p.player != f.owner) as u64;
            }
            stats.night_joker += (matches!(pick, Action::AttackWith { .. })
                && prompt == Some(PromptKind::ChooseAttack))
                as u64;
            stats.lock_opp_attack += (prompt == Some(PromptKind::LockOppAttack)) as u64;
            stats.discard_up_to += (prompt == Some(PromptKind::DiscardFromHand)
                && actions.contains(&Action::Done)) as u64;
            stats.discard_bench += (prompt == Some(PromptKind::DiscardBench)) as u64;
            stats.opp_hand += matches!(
                prompt,
                Some(PromptKind::ChooseFromOppHand | PromptKind::OppDiscardsFromHand)
            ) as u64;
            stats.choose_mode += (prompt == Some(PromptKind::ChooseMode)) as u64;
            stats.choose_next_effect += (prompt == Some(PromptKind::ChooseNextEffect)) as u64;
            stats.take_prize += (prompt == Some(PromptKind::TakePrize)) as u64;
            stats.evolve_offers += (pick == Action::Yes && evolve_offer(&game.state)) as u64;
            if !game.state.effects.last().is_some_and(|f| f.offer) {
                let op = current_op(&game.state);
                stats.attach_any += (matches!(op, Some(Op::AttachAny { .. }))
                    && matches!(pick, Action::ChooseCard(_)))
                    as u64;
                stats.may_for +=
                    (matches!(op, Some(Op::MayFor { .. })) && pick == Action::Yes) as u64;
            }
            let boosted_before = has_marker(&game.state, boosts);
            let defender_retaliates = game.state.players[1 - game.state.current]
                .active
                .as_ref()
                .is_some_and(|m| m.markers.iter().any(|k| retaliates(&k.kind)));
            let wall = ex_into_crustle(&game.state, &pick);
            stats.talonflame += matches!(&pick, Action::PlayBasic(c) if card(*c).name.starts_with("Talonflame"))
                as u64;
            stats.ran.0.extend(programs_of(&game.state, &pick));
            // Pokémon whose HP differs from the printed one (Hero's Cape, Gravity Mountain).
            let mut modified = Vec::new();
            for (p, pl) in game.state.players.iter().enumerate() {
                for m in pl.active.iter().chain(&pl.bench) {
                    if max_hp(&game.state, m) != m.top().hp {
                        modified.push((p as u8, m.top().id));
                    }
                }
            }
            let helmet_worn = game.state.players[1 - game.state.current]
                .active
                .as_ref()
                .is_some_and(|m| m.tools.contains(&print("TWM", "158")));
            let (before, turn_before, mover) = (
                game.state.events.clone(),
                game.state.turn,
                game.state.current,
            );
            let legacy_before = game.state.legacy_used;
            game.step(&pick).expect("legal action");
            check_invariants(&game, &sorted);
            for (now, before) in game.state.legacy_used.iter().zip(legacy_before) {
                assert!(*now || !before, "legacy_used went back");
            }
            let s = &game.state;
            let new = &s.events[s.events.len() - appended(&before, &s.events)..];
            let ignition = print("WHT", "86");
            let ends = matches!(
                pick,
                Action::EndTurn | Action::Attack(_) | Action::AttackWith { .. }
            );
            stats.end_of_turn_discard += new
                .iter()
                .filter(|e| e.kind == EventKind::Discard && e.card == Some(ignition) && ends)
                .count() as u64;
            let jet =
                matches!(&pick, Action::AttachEnergy { card: c, .. } if *c == print("SSP", "252"));
            stats.jet_switch += (jet && new.iter().any(|e| e.kind == EventKind::Switch)) as u64;
            let kos = new.iter().filter(|e| e.kind == EventKind::KnockOut).count();
            stats.knockouts += kos as u64;
            stats.markers += new.iter().filter(|e| e.kind == EventKind::Marker).count() as u64;
            stats.heals += new.iter().filter(|e| e.kind == EventKind::Heal).count() as u64;
            for e in new.iter().filter(|e| e.kind == EventKind::KnockOut) {
                stats.modified_hp_kos += modified.contains(&(e.player, e.card.unwrap())) as u64;
            }
            let attacked = matches!(pick, Action::Attack(_) | Action::AttackWith { .. });
            let own_counters = new.iter().any(|e| {
                e.kind == EventKind::Counters && e.value > 0 && e.player as usize == mover
            });
            stats.attacker_counters += (attacked && own_counters) as u64;
            let dealt = new.iter().any(|e| e.kind == EventKind::Damage);
            stats.ex_walled += (wall && !dealt) as u64;
            for e in new.iter().filter(|e| e.kind == EventKind::KnockOut) {
                let hit = new.iter().any(|d| {
                    d.kind == EventKind::Damage && d.player == e.player && d.card == e.card
                });
                stats.effect_ko += !hit as u64;
            }
            if dealt && (boosted_before || has_marker(s, boosts)) {
                stats.marker_boost += 1;
            }
            let defender_hit = new
                .iter()
                .any(|e| e.kind == EventKind::Damage && e.player as usize != mover);
            stats.retaliate +=
                (attacked && own_counters && defender_retaliates && defender_hit) as u64;
            let by_effect = !matches!(pick, Action::Evolve { .. });
            for e in new {
                stats.effect_evolutions += (e.kind == EventKind::Evolve && by_effect) as u64;
                let evolving = e.card.is_some_and(|c| {
                    card(c).abilities.iter().any(|ab| {
                        let trigger = effect(&ab.text).map(|x| x.trigger);
                        matches!(trigger, Some(Trigger::OnEvolveFromHand { .. }))
                    })
                });
                stats.evolve_abilities += (e.kind == EventKind::Ability && evolving) as u64;
            }
            // A Draw of 2 in the other player's turn is Lucky Helmet; an Attach in a step that
            // ended the turn, other than by an Attach action, is a Boomerang Energy returning.
            for e in new {
                let other = e.player as usize != mover;
                stats.helmet_draws +=
                    (e.kind == EventKind::Draw && other && e.value == 2 && helmet_worn) as u64;
                let back = e.kind == EventKind::Attach && !other && s.turn > turn_before;
                stats.boomerang_returns += back as u64;
            }
            // Prizes are dealt in turn 0; after that they only go down.
            if s.turn > 0 {
                for (p, last) in prizes.iter_mut().enumerate() {
                    let now = s.players[p].prizes.len();
                    assert!(now <= *last, "seed {seed}: prizes of player {p} grew");
                    *last = now;
                }
            }
        }
        assert!(game.result().is_some(), "seed {seed}");
        assert!(game.state.turn <= MAX_TURNS + 1, "seed {seed}");
        *stats.end.entry(end_reason(&game.state)).or_default() += 1;
    }
    // `cargo test --release --test fuzz -- --nocapture` prints these.
    if seeds > 1 {
        println!("{mode:?} x{seeds}: {stats:?}");
    }
    stats
}

/// Attacking bots must reach the parts a uniform bot rarely does: knockouts and prize wins.
pub fn fuzz_attacking(deck_a: &Deck, deck_b: &Deck, seeds: u64) {
    fuzz_attacking_with(deck_a, deck_b, seeds, &[]);
}

/// Like `fuzz_attacking`; at release scale each stat in `needed` must be non-zero over both modes.
pub fn fuzz_attacking_with(deck_a: &Deck, deck_b: &Deck, seeds: u64, needed: &[&str]) {
    let mut total: BTreeMap<&str, u64> = BTreeMap::new();
    for mode in [Mode::Attacker, Mode::Builder] {
        let stats = fuzz(deck_a, deck_b, seeds, mode);
        for &name in needed {
            *total.entry(name).or_default() += stats.count(name);
        }
        if !cfg!(debug_assertions) {
            // Release scale only: a silent regression of these mechanics must fail.
            if deck_a.cards.contains(&print("TWM", "158")) {
                assert!(stats.helmet_draws > 0, "{mode:?}: no Lucky Helmet draw");
            }
            if deck_a.cards.contains(&print("TWM", "166")) {
                assert!(stats.boomerang_returns > 0, "{mode:?}: no Boomerang return");
            }
        }
        assert!(stats.knockouts > 0, "{mode:?}: no knockouts");
        assert!(
            stats.end.contains_key("win: prizes"),
            "{mode:?}: no prize win"
        );
    }
    if !cfg!(debug_assertions) {
        for (name, n) in total {
            assert!(n > 0, "no {name} over the whole run");
        }
    }
}
