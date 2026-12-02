//! Knockouts, prizes, win conditions and promotion of a new active Pokémon.

use super::effect::attacker_slot;
use super::passive::{self, knocked_out};
use crate::actions::{Action, Side};
use crate::cards::CardId;
use crate::effects::{Passive, Trigger, rule_effect};
use crate::state::{
    Decision, EventKind, GameResult, InPlay, Pending, Slot, State, public_event, push_event,
};

/// Prize cards the Knocked Out Pokémon `mon` (of `player`, at `slot`) gives. The printed value;
/// then, only when attack damage Knocked it Out, 1 fewer for each different source (its Tool,
/// the owner's Ability, the Stadium) and 1 more for each of: the attacker's Ability, Briar
/// (`TurnFlags::tera_extra_prize`: the Active, by a Tera attacker) and Unown's Mysterious Signal
/// (`TurnFlags::attack_extra_prize`), never below 0; "can't take any" gives 0.
fn prizes_for(state: &State, player: usize, slot: Slot, mon: &InPlay, legacy: bool) -> usize {
    let base = mon.top().prize_value as usize;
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
    if let Some(Passive::FewerPrizesNamed(prefix)) = passive::tool_passive(state, mon)
        && mon.top().name.starts_with(prefix)
    {
        fewer += 1;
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
    let types = passive::types(mon);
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
    let mut more = match attacker {
        Some((p, s, _))
            if passive::plays_as_basic(mon)
                && passive::has_passive(state, p, s, Passive::MorePrizesVsBasic) =>
        {
            1
        }
        _ => 0,
    };
    // The turn's flags belong to the player whose turn it is; the Knocked Out Pokémon is the
    // opponent's.
    if state.current != player {
        let tera_hit = attacker.is_some_and(|(_, _, a)| a.top().has_subtype("Tera"));
        if state.flags.tera_extra_prize && slot == Slot::Active && tera_hit {
            more += 1;
        }
        if state.flags.attack_extra_prize {
            more += 1;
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

/// Discards every Pokémon of `player` that is knocked out.
fn discard_knocked_out(state: &mut State, player: usize) {
    let mut gone: Vec<InPlay> = Vec::new();
    if let Some(m) = &state.players[player].active
        && knocked_out(state, m)
    {
        gone.extend(state.players[player].active.take());
    }
    let mut i = 0;
    while i < state.players[player].bench.len() {
        if knocked_out(state, &state.players[player].bench[i]) {
            gone.push(state.players[player].bench.remove(i));
        } else {
            i += 1;
        }
    }
    for mon in gone {
        if mon.hit_by_attack {
            state.ko_by_attack[player] = true;
        }
        let top = *mon.cards.last().expect("in-play stack is never empty");
        let mut all = mon.cards;
        all.extend(mon.energy);
        all.extend(mon.tool);
        state.players[player].discard.extend(&all);
        state.ko_this_turn[player] = true;
        state.ko_cards[player].push(top);
        push_event(
            state,
            public_event(EventKind::KnockOut, player, Some(top), 0),
        );
        for c in all {
            push_event(state, public_event(EventKind::Discard, player, Some(c), 0));
        }
    }
}

/// The one path for taking a Prize card: the last one goes into the hand (no event).
pub(crate) fn take_prize(state: &mut State, player: usize) {
    let p = &mut state.players[player];
    let prize = p
        .prizes
        .pop()
        .expect("a player with no Prize cards has won");
    p.hand.push(prize);
    state.prizes_taken_this_turn[player] += 1;
}

/// Any change that can lower HP (Tool removal, evolving, playing a Stadium) must call this.
/// Removes knocked-out Pokémon, awards prizes, decides the game or asks for promotions.
pub(crate) fn resolve_knockouts(state: &mut State) {
    let mut took = [false; 2];
    // Most calls find nothing Knocked Out: then no prize count and no discard pass. The rest
    // still runs (a fossil discarded from play leaves no Pokémon or an empty Active).
    let any_ko = state.players.iter().any(|p| {
        let mut all = p.active.iter().chain(&p.bench);
        all.any(|m| knocked_out(state, m))
    });
    if any_ko {
        // Prizes first, for everyone: no Pokémon leaves play before all values are known.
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
            discard_knocked_out(state, owner);
            let taker = 1 - owner;
            let n = value.min(state.players[taker].prizes.len());
            for _ in 0..n {
                take_prize(state, taker);
                took[taker] = true;
            }
            if n > 0 {
                push_event(
                    state,
                    public_event(EventKind::Prizes, taker, None, n as i16),
                );
            }
        }
    }

    for player in &mut state.players {
        for mon in player.active.iter_mut().chain(&mut player.bench) {
            mon.hit_by_attack = false;
        }
    }

    let wins = |p: usize| {
        let me = &state.players[p];
        (took[p] && me.prizes.is_empty()) || !state.players[1 - p].has_pokemon_in_play()
    };
    match (wins(0), wins(1)) {
        (true, true) => state.result = Some(GameResult::Tie),
        (true, false) => state.result = Some(GameResult::Win(0)),
        (false, true) => state.result = Some(GameResult::Win(1)),
        (false, false) => {}
    }
    if state.is_over() {
        state.pending.clear();
        return;
    }

    // The current player is pushed last, so that player promotes first.
    for player in [1 - state.current, state.current] {
        let p = &state.players[player];
        if p.active.is_none() && !p.bench.is_empty() {
            state.pending.push(Pending {
                player,
                decision: Decision::PromoteActive,
            });
        }
    }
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
    }
}
