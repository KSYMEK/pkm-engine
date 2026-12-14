//! Knockouts, prizes, win conditions and promotion of a new active Pokémon.

use std::mem;

use rand_chacha::ChaCha8Rng;

use super::checkup::flip_coin;
use super::effect::{
    ability_trigger, attacker_slot, discard_cards, push_frame, takes_ko_cards, trainer_trigger,
};
use super::marker::now;
use super::passive::{self, knocked_out};
use super::turn::after_swap;
use crate::actions::{Action, Side};
use crate::cards::{CardId, card};
use crate::effects::{KoCards, MarkerKind, Passive, Trigger, rule_effect};
use crate::state::{
    Decision, EffectFrame, EventKind, GameResult, InPlay, Pending, RuleStep, Slot, Source, State,
    TurnStep, public_event, push_event,
};

/// Prize cards the Knocked Out Pokémon `mon` (of `player`, at `slot`) gives. The printed value and
/// Ribombee's Plentiful Pollen (any Knock Out); then, only when attack damage Knocked it Out, 1
/// fewer for each source (each of its Tools, the owner's Ability, the Stadium) and 1 more for
/// each of: the attacker's Ability, Briar
/// (`TurnFlags::tera_extra_prize`: damaged in the Active Spot, by a Tera attacker) and Unown's Mysterious Signal
/// (`TurnFlags::attack_extra_prize`), never below 0; "can't take any" gives 0.
fn prizes_for(state: &State, player: usize, slot: Slot, mon: &InPlay, legacy: bool) -> usize {
    // Ribombee's Plentiful Pollen: its marker on the Knocked Out Pokémon, for this turn, whatever
    // Knocked it Out. Not at the Pokémon Checkup (between turns; the marker lives until the next
    // turn starts): the Checkup's Knock Outs resolve in the Checkup step.
    let in_turn = mon.hit_by_attack || state.step == TurnStep::Main;
    let marked: u8 = now(mon, state.turn)
        .filter(|_| in_turn)
        .map(|k| match k {
            MarkerKind::ExtraPrizes(n) => n,
            _ => 0,
        })
        .sum();
    let base = mon.top().prize_value as usize + marked as usize;
    if !mon.hit_by_attack {
        return base;
    }
    let attacker = attacker_slot(state, player).and_then(|(p, s)| {
        let a = state.players[p].slot(s)?;
        Some((p, s, a))
    });
    let by_ex = attacker.is_some_and(|(_, _, a)| a.top().has_subtype("ex"));
    let own = |p: Passive| passive::has_passive(state, player, slot, p);
    if by_ex && own(Passive::NoPrizesVsEx) {
        return 0;
    }
    let mut fewer = usize::from(legacy);
    for tool in passive::tool_passives(state, mon) {
        if let Some(Passive::FewerPrizesNamed(prefix)) = tool
            && mon.top().name.starts_with(prefix)
        {
            fewer += 1;
        }
    }
    let named = passive::passives(mon).iter().find_map(|p| match p {
        Passive::FewerPrizesWithInPlay(name) => Some(*name),
        _ => None,
    });
    if let Some(name) = named
        && passive::abilities_on(state, player, slot)
        && state.players[player]
            .active
            .iter()
            .chain(&state.players[player].bench)
            .any(|m| m.top().name == name)
    {
        fewer += 1;
    }
    let types = passive::types(state, mon);
    if by_ex
        && types
            .iter()
            .any(|&t| passive::any_in_play(state, player, Passive::FewerPrizesTypeVsEx(t)))
    {
        fewer += 1;
    }
    if let Some(Passive::FewerPrizesForType(t)) = passive::stadium_passive(state)
        && types.contains(&t)
    {
        fewer += 1;
    }
    let mut more = 0;
    if let Some((p, s, _)) = attacker
        && passive::plays_as_basic(mon)
        && passive::has_passive(state, p, s, Passive::MorePrizesVsBasic)
    {
        more += 1;
    }
    // The turn's flags belong to the player whose turn it is; the Knocked Out Pokémon is the
    // opponent's.
    if state.current != player {
        let tera_hit = attacker.is_some_and(|(_, _, a)| a.top().has_subtype("Tera"));
        if state.flags.tera_extra_prize && mon.hit_in_active && tera_hit {
            more += 1;
        }
        if state.flags.attack_extra_prize {
            more += 1;
        }
        if let Some((prefix, n)) = state.flags.named_extra_prize
            && mon.hit_in_active
            && attacker.is_some_and(|(_, _, a)| a.top().name.starts_with(prefix))
        {
            more += n as usize;
        }
    }
    (base + more).saturating_sub(fewer)
}

/// Legacy Energy: the Knocked Out Pokémon of `player` whose Legacy Energy applies now. Not once
/// the owner has used it; of several, the first in slot order (Active, then Bench). The first
/// Knock Out of a holder by damage from an attack spends it, even when the cut removes
/// nothing (a Pokémon worth 0 Prize cards).
fn legacy_pick(state: &State, player: usize) -> Option<Slot> {
    if state.absent.unit_changers || state.legacy_used[player] {
        return None;
    }
    let p = &state.players[player];
    let legacy = |&e: &CardId| {
        rule_effect(e).is_some_and(|x| x.trigger == Trigger::Passive(Passive::LegacyEnergy))
    };
    let applies =
        |m: &InPlay| m.hit_by_attack && knocked_out(state, m) && m.energy.iter().any(legacy);
    if p.active.as_ref().is_some_and(applies) {
        return Some(Slot::Active);
    }
    let i = p.bench.iter().position(applies)?;
    Some(Slot::Bench(i as u8))
}

/// The prizes every Knocked Out Pokémon of `player` is worth, counted while all of them are
/// still in play (so a Pokémon Knocked Out together with the attacker still sees it).
fn prizes_of_knocked_out(state: &State, player: usize) -> usize {
    let p = &state.players[player];
    let legacy = legacy_pick(state, player);
    let mut value = 0;
    if let Some(m) = &p.active
        && knocked_out(state, m)
    {
        value += prizes_for(state, player, Slot::Active, m, legacy == Some(Slot::Active));
    }
    for (i, m) in p.bench.iter().enumerate() {
        if knocked_out(state, m) {
            let slot = Slot::Bench(i as u8);
            value += prizes_for(state, player, slot, m, legacy == Some(slot));
        }
    }
    value
}

/// The Knock Out reactions, found before any Pokémon leaves play, as (owner, source, cards). For
/// each Pokémon Knocked Out by damage from an attack: its `OnKnockedOut` Tool and Abilities while
/// they work (Amulet of Hope; Maractus, Pecharunt; Flygon's `OnEvolveOrKnockedOut`), then the
/// `OnKnockedOutCards` ones (Heavy Baton, Photon Cord, Diver's Catch) with `cards` = its slot,
/// whose cards they take. Frames are pushed in this order, so the last resolves first: the Tool
/// moves Energy, then its Abilities, then Diver's Catch takes what is left.
fn knocked_out_reactions(state: &State) -> Vec<(usize, Source, Option<Slot>)> {
    let mut found = Vec::new();
    for owner in 0..2 {
        let p = &state.players[owner];
        let bench = p.bench.iter().enumerate();
        let bench = bench.map(|(i, m)| (Slot::Bench(i as u8), m));
        for (slot, mon) in p.active.iter().map(|m| (Slot::Active, m)).chain(bench) {
            if !mon.hit_by_attack || !knocked_out(state, mon) {
                continue;
            }
            // "In the Active Spot": where it was when the attack damaged it.
            let active = mon.hit_in_active;
            // `KoCards::Active`: from the Active Spot, with that Retreat Cost if one is named, and
            // a Benched Pokémon that stays in play to move the Energy to.
            let to = p.bench.iter().any(|m| !knocked_out(state, m));
            let fits = |retreat: Option<u8>| {
                active
                    && to
                    && retreat.is_none_or(|n| passive::retreat_cost(state, owner, slot) == n)
            };
            // Resolve order: the Tools' (in the order attached), its Abilities', then Diver's Catch.
            let mut takers = Vec::new();
            // Jamming Tower: a Tool does not react.
            let tools = if passive::tools_work(state) {
                &mon.tools[..]
            } else {
                &[]
            };
            for &t in tools {
                match rule_effect(t).map(|e| e.trigger) {
                    Some(Trigger::OnKnockedOut { active_only }) if !active_only || active => {
                        found.push((owner, Source::Trainer(t), None));
                    }
                    Some(Trigger::OnKnockedOutCards(KoCards::Active(retreat))) if fits(retreat) => {
                        takers.push(Source::Trainer(t));
                    }
                    _ => {}
                }
            }
            if passive::abilities_on(state, owner, slot) {
                let card = mon.top_card();
                for index in 0..mon.top().abilities.len() as u8 {
                    let source = Source::Ability { slot, card, index };
                    match ability_trigger(card, index) {
                        Some(Trigger::OnKnockedOut { active_only }) if !active_only || active => {
                            found.push((owner, source, None));
                        }
                        // Its leading `MayFor` asks; the Pokémon is gone, so nothing is marked used.
                        Some(Trigger::OnEvolveOrKnockedOut) if active => {
                            found.push((owner, source, None));
                        }
                        Some(Trigger::OnKnockedOutCards(KoCards::Active(retreat)))
                            if fits(retreat) =>
                        {
                            takers.push(source);
                        }
                        _ => {}
                    }
                }
            }
            takers.extend(type_reaction(state, owner, mon));
            found.extend(takers.into_iter().rev().map(|t| (owner, t, Some(slot))));
        }
    }
    found
}

/// Diver's Catch: the first working Ability of `owner`'s Pokémon in play (Active, then Bench) that
/// takes the cards of their Knocked Out `mon` of its type; one however many hold it.
fn type_reaction(state: &State, owner: usize, mon: &InPlay) -> Option<Source> {
    let p = &state.players[owner];
    let bench = (0..p.bench.len()).map(|i| Slot::Bench(i as u8));
    for slot in p.active.iter().map(|_| Slot::Active).chain(bench) {
        if !passive::abilities_on(state, owner, slot) {
            continue;
        }
        let holder = p.slot(slot).expect("in play");
        let card = holder.top_card();
        for index in 0..holder.top().abilities.len() as u8 {
            if let Some(Trigger::OnKnockedOutCards(KoCards::MineOfType(t))) =
                ability_trigger(card, index)
                && passive::types(state, mon).contains(&t)
            {
                return Some(Source::Ability { slot, card, index });
            }
        }
    }
    None
}

/// Wonder Kiss: the players who take a Prize card for a Knocked Out Active Pokémon while they
/// have a working Togekiss in play get a coin (flipped in `settle`), once however many Togekiss.
fn mark_coin_prizes(state: &mut State) {
    for owner in 0..2 {
        let taker = 1 - owner;
        let active_out = state.players[owner]
            .active
            .as_ref()
            .is_some_and(|m| knocked_out(state, m));
        if active_out && passive::any_in_play(state, taker, Passive::ExtraPrizeOnKoCoin) {
            state.coin_prizes[taker] = true;
        }
    }
}

/// The Knock Out process after its reactions, once no frame is open (`rules::advance`, the first
/// place after a Knock Out that has the game RNG): both players take the Prize cards of the Knock
/// Outs (the current player first), Wonder Kiss flips its coins (heads: 1 more Prize card), then
/// the win check. The Bench and Tool limits and the promotions come after it (`rules::advance`).
/// A Prize card an effect took meanwhile (`Op::TakePrizes`) is counted by the same win check.
pub(crate) fn settle(state: &mut State, rng: &mut ChaCha8Rng) {
    let took = state.took_prizes.contains(&true);
    if !(state.ko_pending || took) || !state.effects.is_empty() || state.is_over() {
        return;
    }
    // A taker who picks their Prize cards (`take_prizes`) does it in a frame: the rest waits for it.
    for taker in [state.current, 1 - state.current] {
        let n = mem::take(&mut state.ko_prizes[taker]);
        take_prizes(state, taker, n as usize);
        if !state.effects.is_empty() {
            return;
        }
    }
    for taker in [state.current, 1 - state.current] {
        if mem::take(&mut state.coin_prizes[taker])
            && !state.players[taker].prizes.is_empty()
            && flip_coin(state, rng, taker)
        {
            take_prizes(state, taker, 1);
            if !state.effects.is_empty() {
                return;
            }
        }
    }
    state.ko_pending = false;
    check_prize_win(state);
}

/// Discards every Pokémon of `player` that is knocked out, except the cards of those at `keep`
/// (slots from before any left play): they are returned, for the reactions that take from them.
fn discard_knocked_out(
    state: &mut State,
    player: usize,
    keep: &[Slot],
) -> Vec<(Slot, Vec<CardId>)> {
    // Gengar's Infinite Shadow, decided while every Knocked Out Pokémon is still in play.
    let p = &state.players[player];
    let bench = (0..p.bench.len()).map(|i| Slot::Bench(i as u8));
    let to_hand: Vec<Slot> = p
        .active
        .iter()
        .map(|_| Slot::Active)
        .chain(bench)
        .filter(|&s| {
            let m = p.slot(s).expect("in play");
            knocked_out(state, m)
                && m.hit_by_attack
                && passive::has_passive(state, player, s, Passive::KoToHand)
                && !passive::in_play_to_hand_locked(state, player)
        })
        .collect();
    let mut gone: Vec<(Slot, InPlay)> = Vec::new();
    if let Some(m) = &state.players[player].active
        && knocked_out(state, m)
    {
        let m = state.players[player].active.take();
        gone.extend(m.map(|m| (Slot::Active, m)));
    }
    // `i` indexes the Bench as it is now, `n` as it was.
    let (mut i, mut n) = (0, 0);
    while i < state.players[player].bench.len() {
        if knocked_out(state, &state.players[player].bench[i]) {
            gone.push((Slot::Bench(n), state.players[player].bench.remove(i)));
        } else {
            i += 1;
        }
        n += 1;
    }
    let mut kept = Vec::new();
    for (slot, mon) in gone {
        let top = *mon.cards.last().expect("in-play stack is never empty");
        if mon.hit_by_attack {
            state.ko_by_attack[player] = true;
            state.ko_attack_cards[player].push(top);
        }
        let mut all = mon.cards;
        // Infinite Shadow: the Pokémon, its whole stack, goes to the hand; the attached cards are
        // discarded as usual.
        let saved = if to_hand.contains(&slot) {
            mem::take(&mut all)
        } else {
            Vec::new()
        };
        all.extend(mon.energy);
        all.extend(mon.tools);
        state.ko_this_turn[player] = true;
        state.ko_cards[player].push(top);
        push_event(
            state,
            public_event(EventKind::KnockOut, player, Some(top), 0),
        );
        if keep.contains(&slot) {
            kept.push((slot, all));
        } else {
            discard_cards(state, player, all);
        }
        for c in saved {
            state.players[player].hand.push(c);
            push_event(state, public_event(EventKind::ToHand, player, Some(c), 0));
        }
    }
    kept
}

/// The one path for taking a Prize card: the one at `i` goes into the hand; a face-up one
/// (`PlayerState::face_up_prizes`) with a public ToHand (no event for a face-down one).
fn take_prize(state: &mut State, player: usize, i: usize) {
    let p = &mut state.players[player];
    let up = i >= p.face_down_prizes();
    let prize = p.prizes.remove(i);
    p.hand.push(prize);
    if up {
        p.prizes_up -= 1;
        push_event(
            state,
            public_event(EventKind::ToHand, player, Some(prize), 0),
        );
    }
    state.prizes_taken_this_turn[player] += 1;
}

/// The choices for the next Prize card `player` takes: each face-up one (one per card), and
/// `Done` for a face-down one. None when there is nothing to choose (no face-up card, or only
/// copies of one face-up card): then it is the last one.
pub(crate) fn prize_options(state: &State, player: usize) -> Vec<Action> {
    let p = &state.players[player];
    let mut out = Vec::new();
    for &c in p.face_up_prizes() {
        if !out.contains(&Action::ChooseCard(c)) {
            out.push(Action::ChooseCard(c));
        }
    }
    if p.face_down_prizes() > 0 {
        out.push(Action::Done);
    }
    if out.len() < 2 {
        out.clear();
    }
    out
}

/// Does `taker` pick the `n` Prize cards they take, one at a time (`take_prizes` pushes a
/// `RuleStep::TakePrize` frame)? While they have a face-up Prize card and any other, unless they
/// take every one left (then the order changes nothing).
pub(crate) fn picks_prizes(state: &State, taker: usize, n: usize) -> bool {
    n > 0 && n < state.players[taker].prizes.len() && !prize_options(state, taker).is_empty()
}

/// The one path for `taker` taking up to `n` Prize cards (as many as remain), for Knock Outs and
/// for effects, with one public Prizes event of value n. When they pick them (`picks_prizes`), it
/// is in a frame (`RuleStep::TakePrize`, `apply_take_prize`) pushed here. The win waits for the
/// win check (`settle`).
pub(crate) fn take_prizes(state: &mut State, taker: usize, n: usize) {
    let n = n.min(state.players[taker].prizes.len());
    if n == 0 {
        return;
    }
    if picks_prizes(state, taker, n) {
        let c = state.players[taker].face_up_prizes()[0];
        push_frame(state, taker, Source::Rule(c, RuleStep::TakePrize));
        state.effects.last_mut().expect("pushed").times = Some(n as u16);
        return;
    }
    for _ in 0..n {
        let last = state.players[taker].prizes.len() - 1;
        take_prize(state, taker, last);
    }
    prizes_taken(state, taker, n);
}

/// `taker` took `n` Prize cards: the public Prizes event; the win check counts them.
fn prizes_taken(state: &mut State, taker: usize, n: usize) {
    push_event(
        state,
        public_event(EventKind::Prizes, taker, None, n as i16),
    );
    state.took_prizes[taker] = true;
}

/// Answer to a `RuleStep::TakePrize` frame (`count` taken of `times`): the picked Prize card
/// (`Done`: the last face-down one), then the rest at once when there is nothing left to choose.
/// True once all are taken.
pub(crate) fn apply_take_prize(state: &mut State, action: &Action) -> bool {
    let f = state.effects.last().expect("a TakePrize frame");
    let (owner, n, mut taken) = (f.owner, f.times.unwrap_or(1) as usize, f.count as usize);
    let p = &state.players[owner];
    let i = match *action {
        Action::ChooseCard(c) => p.prizes.iter().rposition(|&x| x == c),
        _ => p.face_down_prizes().checked_sub(1),
    };
    take_prize(state, owner, i.expect("an offered Prize card"));
    taken += 1;
    while taken < n && !picks_prizes(state, owner, n - taken) {
        let last = state.players[owner].prizes.len() - 1;
        take_prize(state, owner, last);
        taken += 1;
    }
    if taken < n {
        state.effects.last_mut().expect("the frame").count = taken as u8;
        return false;
    }
    prizes_taken(state, owner, n);
    true
}

/// The one win check, once everything has resolved (`settle`). Each player counts their win
/// conditions: they took their last Prize card (since the last check), and their opponent has no
/// Pokémon in play. More conditions wins; an equal count (not 0) is a tie. A printed "you win
/// the game" (`Op::WinGame`) does not wait for it.
fn check_prize_win(state: &mut State) {
    let took = mem::take(&mut state.took_prizes);
    let conditions = |p: usize| {
        let last = took[p] && state.players[p].prizes.is_empty();
        let empty = !state.players[1 - p].has_pokemon_in_play();
        u8::from(last) + u8::from(empty)
    };
    let (a, b) = (conditions(0), conditions(1));
    if a > b {
        state.result = Some(GameResult::Win(0));
    } else if b > a {
        state.result = Some(GameResult::Win(1));
    } else if a > 0 {
        state.result = Some(GameResult::Tie);
    }
}

/// Any change that can lower HP (Tool removal, evolving, playing a Stadium) must call this.
/// Starts the Knock Out process: removes the Knocked Out Pokémon and pushes their reactions; the
/// Prize cards and the win check follow once those are over (`settle`), then the promotions
/// (`promote`).
pub(crate) fn resolve_knockouts(state: &mut State) {
    state.ko_pending = true;
    let mut reactions = Vec::new();
    // The cards of the Knocked Out Pokémon that reactions take from, as (owner, slot, cards).
    let mut piles = Vec::new();
    // Most calls find nothing Knocked Out: then no prize count and no discard pass. The rest
    // still runs (a fossil discarded from play leaves no Pokémon or an empty Active).
    let any_ko = state.players.iter().any(|p| {
        let mut all = p.active.iter().chain(&p.bench);
        all.any(|m| knocked_out(state, m))
    });
    if any_ko {
        reactions = knocked_out_reactions(state);
        mark_coin_prizes(state);
        // Prize values first, for everyone: no Pokémon leaves play before all values are known.
        // ponytail: counted at the Knock Out, before the reactions; no reaction in the pool moves
        // a Legacy Energy or changes a Prize count. Count them in `settle` if one does.
        let values = [
            prizes_of_knocked_out(state, 0),
            prizes_of_knocked_out(state, 1),
        ];
        // Legacy Energy is spent when it applied, even if it cut no Prize card.
        for player in 0..2 {
            if legacy_pick(state, player).is_some() {
                state.legacy_used[player] = true;
            }
        }
        for (owner, &value) in values.iter().enumerate() {
            let keep: Vec<Slot> = reactions
                .iter()
                .filter(|r| r.0 == owner)
                .filter_map(|r| r.2)
                .collect();
            for (slot, cards) in discard_knocked_out(state, owner, &keep) {
                piles.push((owner, slot, cards));
            }
            state.ko_prizes[1 - owner] += value as u8;
        }
    }

    for player in &mut state.players {
        for mon in player.active.iter_mut().chain(&mut player.bench) {
            mon.hit_by_attack = false;
            mon.hit_in_active = false;
            mon.hit_weak = false;
            mon.hit_damage = 0;
        }
    }

    if state.is_over() {
        // No reaction runs: the cards kept for them go to the discard pile.
        for (owner, _, cards) in piles {
            discard_cards(state, owner, cards);
        }
        return;
    }

    // Maractus and Pecharunt answer once the Knocked Out Pokémon are gone. The current player's
    // frames are pushed last, so they resolve first unless the current player orders them.
    reactions.sort_by_key(|r| r.0 == state.current);
    let pushed = reactions.len();
    // A Knocked Out Pokémon's cards wait in the top frame of its card reactions, the first to
    // resolve; `effect::finish` hands what it leaves to the next one, then to the discard pile.
    let mut below: Option<(usize, Slot)> = None;
    for (owner, source, cards) in reactions {
        push_frame(state, owner, source);
        if let Some(slot) = cards {
            let n = state.effects.len();
            let pile = if below == Some((owner, slot)) {
                mem::take(&mut state.effects[n - 2].held)
            } else {
                // A Pokémon that stopped being Knocked Out has no pile: nothing to hold.
                match piles.iter().position(|p| (p.0, p.1) == (owner, slot)) {
                    Some(i) => piles.remove(i).2,
                    None => Vec::new(),
                }
            };
            state.effects[n - 1].held = pile;
            state.effects[n - 1].pile = Some(slot);
        }
        below = cards.map(|slot| (owner, slot));
    }
    // Several at once: the current player orders them (`next_reactions`).
    if pushed >= 2 {
        let top = state.effects.last().expect("pushed").source.card();
        push_frame(
            state,
            state.current,
            Source::Rule(top, RuleStep::NextReaction),
        );
        if next_reactions(state).is_empty() {
            state.effects.pop();
        }
    }
}

/// A Knock Out reaction (`Trigger::OnKnockedOut`, `OnKnockedOutCards`, `OnEvolveOrKnockedOut`).
fn ko_reaction(f: &EffectFrame) -> bool {
    let trigger = match f.source {
        Source::Trainer(c) => trainer_trigger(c),
        Source::Ability { card, index, .. } => ability_trigger(card, index),
        _ => None,
    };
    let ko = matches!(
        trigger,
        Some(
            Trigger::OnKnockedOut { .. }
                | Trigger::OnKnockedOutCards(_)
                | Trigger::OnEvolveOrKnockedOut
        )
    );
    ko && !f.offer
}

/// The Knock Out reactions waiting right below the top frame (a `RuleStep::NextReaction` frame),
/// nearest first: indexes in `state.effects` of the frames not started yet.
fn waiting_reactions(state: &State) -> Vec<usize> {
    let below = state.effects.len() - 1;
    (0..below)
        .rev()
        .take_while(|&i| state.effects[i].pc == 0 && ko_reaction(&state.effects[i]))
        .collect()
}

/// Options of a `RuleStep::NextReaction` frame: the current player picks which waiting Knock
/// Out reaction resolves next, by its card (one per name: cards of one name do the same). None
/// when fewer than 2 names wait: then they resolve as pushed, the frame ends.
pub(crate) fn next_reactions(state: &State) -> Vec<Action> {
    let mut names: Vec<&str> = Vec::new();
    let mut out = Vec::new();
    for i in waiting_reactions(state) {
        let c = state.effects[i].source.card();
        let name = card(c).name.as_str();
        if !names.contains(&name) {
            names.push(name);
            out.push(Action::ChooseCard(c));
        }
    }
    if out.len() < 2 {
        out.clear();
    }
    out
}

/// Answer to a `RuleStep::NextReaction` frame: the nearest waiting reaction with the chosen card's
/// name moves above it and resolves; the frame asks again once that one is over. A reaction to a
/// Knocked Out Pokémon's cards takes them along from the frame that held them.
pub(crate) fn apply_next_reaction(state: &mut State, action: &Action) {
    let Action::ChooseCard(c) = *action else {
        return;
    };
    let name = &card(c).name;
    let i = waiting_reactions(state)
        .into_iter()
        .find(|&i| card(state.effects[i].source.card()).name == *name)
        .expect("an offered reaction");
    let mut f = state.effects.remove(i);
    if takes_ko_cards(&f) && f.held.is_empty() {
        let holder = state.effects.iter_mut().find(|h| {
            takes_ko_cards(h) && h.owner == f.owner && h.pile == f.pile && !h.held.is_empty()
        });
        if let Some(h) = holder {
            f.held = mem::take(&mut h.held);
        }
    }
    state.effects.push(f);
}

/// The last step of the Knock Out process (`rules::advance`, after `settle` and the Bench and Tool
/// limits): each player with no Active Pokémon and a Bench promotes. Both at once: the player
/// whose turn is next first (pushed last; at the Checkup `current` is still the player whose turn
/// ended), per the rulebook's Knock Out steps. True if one is asked.
pub(crate) fn promote(state: &mut State) -> bool {
    let mut asked = false;
    if state.turn == 0 {
        // Setup fills the Active Spots itself.
        return false;
    }
    for player in [state.current, 1 - state.current] {
        let p = &state.players[player];
        if p.active.is_none() && !p.bench.is_empty() {
            state.pending.push(Pending {
                player,
                decision: Decision::PromoteActive,
            });
            asked = true;
        }
    }
    asked
}

pub(super) fn promote_actions(state: &State, player: usize) -> Vec<Action> {
    (0..state.players[player].bench.len())
        .map(|i| Action::ChooseSlot {
            side: Side::Mine,
            slot: Slot::Bench(i as u8),
        })
        .collect()
}

/// Answer to `PromoteActive`; the decision is already popped.
pub(super) fn apply_promote(state: &mut State, player: usize, action: &Action) {
    if let Action::ChooseSlot {
        side: Side::Mine,
        slot: Slot::Bench(i),
    } = action
    {
        let turn = state.turn;
        let p = &mut state.players[player];
        let mut mon = p.bench.remove(*i as usize);
        mon.to_active_turn = turn;
        let top = mon.top_card();
        p.active = Some(mon);
        push_event(state, public_event(EventKind::Switch, player, Some(top), 0));
        after_swap(state, player, None);
    }
}
