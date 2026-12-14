//! Damage counter ops: putting and moving counters, and healing.

use std::mem;

use super::{
    EffectFrame, attacker_slot, count, counters_blocked, discard_card, discard_tool, frame, heal,
    heal_slots, knocks_itself_out, log_counters, next_op, ops, passive, public_event, push_event,
    put_counters, reachable, reachable_counters, side_player, slot_actions, target_slots,
    this_slot, top,
};
use crate::actions::{Action, MAX_NUMBER, Side};
use crate::effects::{Count, Op, Target};
use crate::state::{EventKind, Slot, State, TurnStep};

/// Options of a counters choice op right now.
pub(super) fn options(state: &State, f: &EffectFrame, op: Op) -> Vec<Action> {
    match op {
        Op::PlaceCounters(n, t) if f.count < n => slot_actions(reachable_counters(
            state,
            f,
            target_slots(state, f.owner, t, |_| true),
        )),
        // Any number from 0 to `max`.
        Op::PlaceOwnCountersForDamage(max) => (0..=max).map(Action::ChooseNumber).collect(),
        Op::Heal { target, .. } if f.count == 0 => {
            slot_actions(target_slots(state, f.owner, target, |m| m.damage > 0))
        }
        Op::HealChosen {
            target, recover, ..
        } if f.count == 0 => slot_actions(heal_slots(state, f.owner, target, recover)),
        Op::MoveCounters { .. } if passive::counters_cant_move(state) => Vec::new(),
        Op::MoveCounters {
            max,
            from,
            to,
            repeat,
        } => match (f.target, f.target2) {
            (None, _) => {
                // Only a Pokémon its effects reach, with another one to move the counters to.
                let sources = reachable(
                    state,
                    f,
                    target_slots(state, f.owner, from, |m| m.damage > 0),
                );
                let mut out = Vec::new();
                for (side, slot) in sources {
                    let source = Some((side_player(side, f.owner), slot));
                    if !move_targets(state, f, to, source).is_empty() {
                        out.push(Action::ChooseSlot { side, slot });
                    }
                }
                if repeat && !out.is_empty() {
                    out.push(Action::Done);
                }
                out
            }
            (Some(source), None) => slot_actions(move_targets(state, f, to, Some(source))),
            (Some((p, s)), Some(_)) => {
                let counters = state.players[p].slot(s).expect("source is in play").damage / 10;
                // At most 60 in one move (the action space ends there): Strange Hacking can pile
                // more on one Pokémon, and moves them in two steps.
                // ponytail: Rocket Mirror would move only 60 of more; its source is alive on the
                // Bench, so it has fewer.
                let most = counters.min(max as u16).min(MAX_NUMBER as u16) as u8;
                // `max: u8::MAX` without `repeat`: all of them (Rocket Mirror).
                if max == u8::MAX && !repeat {
                    return vec![Action::ChooseNumber(most)];
                }
                (1..=most).map(Action::ChooseNumber).collect()
            }
        },
        // Up to `targets` different Pokémon its effects reach (Battle Cage, shields).
        Op::MultiplyCounters {
            targets, target, ..
        }
        | Op::CountersOnChosen {
            targets, target, ..
        } if f.chosen.len() < targets as usize => {
            let mut slots =
                reachable_counters(state, f, target_slots(state, f.owner, target, |_| true));
            slots.retain(|&(side, slot)| !f.chosen.contains(&(side_player(side, f.owner), slot)));
            slot_actions(slots)
        }
        // No counters (a count of 0): nothing to put, like `execute`. Cursed Blast Knocks Out its
        // own Pokémon either way, so it may pick a Pokémon the counters can't reach (they then
        // land nowhere).
        Op::CountersOn { n, per, target } if counters_of(state, f.owner, n, per) > 0 => {
            let slots = target_slots(state, f.owner, target, |_| true);
            if knocks_itself_out(ops(&f.source)) {
                slot_actions(slots)
            } else {
                slot_actions(reachable_counters(state, f, slots))
            }
        }
        _ => Vec::new(),
    }
}

/// The Pokémon of `to` that counters can be moved to from `source`, not the source itself.
/// Battle Cage prevents placing them, not choosing that Pokémon: it stays a target, and the
/// counters only leave the source (see `apply`).
fn move_targets(
    state: &State,
    f: &EffectFrame,
    to: Target,
    source: Option<(usize, Slot)>,
) -> Vec<(Side, Slot)> {
    let mut slots = reachable(state, f, target_slots(state, f.owner, to, |_| true));
    slots.retain(|&(side, slot)| Some((side_player(side, f.owner), slot)) != source);
    slots
}

/// The damage counters `CountersOn { n, per, .. }` puts on: `n`, times `per` when it counts.
fn counters_of(state: &State, owner: usize, n: u8, per: Option<Count>) -> u16 {
    let source = state.effects.last().expect("an effect is running").source;
    let times = per.map_or(1, |c| count(state, owner, &source, c));
    n as u16 * times
}

/// The Pokémon of `target` this effect can put counters on (`counters_blocked` ones left out).
fn counter_slots(state: &State, owner: usize, target: Target) -> Vec<(Side, Slot)> {
    let f = state.effects.last().expect("an effect is running");
    reachable_counters(state, f, target_slots(state, owner, target, |_| true))
}

/// The damage counters on player `p`'s Pokémon at `slot` become `factor` times as many. Not
/// damage: no Weakness, Resistance or Tera, only more counters.
fn multiply_counters(state: &mut State, p: usize, slot: Slot, factor: u8) {
    let mon = state.players[p].slot_mut(slot).expect("in play");
    let more = mon.damage * (factor as u16 - 1);
    mon.damage += more;
    if more > 0 {
        log_counters(state, p, slot, more as i16);
    }
}

/// Heal `amount` from each of the owner's Pokémon; the total healed.
fn heal_mine(state: &mut State, owner: usize, amount: u16) -> u16 {
    let bench = state.players[owner].bench.len() as u8;
    let mut healed = heal(state, owner, Slot::Active, amount);
    for i in 0..bench {
        healed += heal(state, owner, Slot::Bench(i), amount);
    }
    healed
}

/// A counters op that needs no choice.
pub(super) fn execute(state: &mut State, owner: usize, op: Op) {
    match op {
        Op::CountersEach { n, target } => {
            let f = state.effects.last().expect("an effect is running");
            let slots = target_slots(state, owner, target, |_| true);
            let slots: Vec<(usize, Slot)> = slots
                .into_iter()
                .map(|(side, slot)| (side_player(side, owner), slot))
                .filter(|&(p, s)| !counters_blocked(state, f, p, s))
                .collect();
            for (p, s) in slots {
                put_counters(state, p, s, n as u16);
            }
        }
        Op::MultiplyCountersEach { factor, target } => {
            for (side, slot) in counter_slots(state, owner, target) {
                multiply_counters(state, side_player(side, owner), slot, factor);
            }
        }
        Op::CountersOnAbilities(n) => {
            let f = state.effects.last().expect("an effect is running");
            let mut slots = target_slots(state, owner, Target::MyAny, |_| true);
            slots.extend(target_slots(state, owner, Target::OppAny, |_| true));
            let slots: Vec<(usize, Slot)> = slots
                .into_iter()
                .map(|(side, slot)| (side_player(side, owner), slot))
                .filter(|&(p, s)| passive::has_working_ability(state, p, s))
                .filter(|&(p, s)| !counters_blocked(state, f, p, s))
                .collect();
            for (p, s) in slots {
                put_counters(state, p, s, n as u16);
            }
        }
        Op::Heal {
            amount,
            target: Target::This,
        } => {
            let slot = this_slot(state, top(state));
            heal(state, owner, slot, amount);
        }
        Op::HealEach {
            amount,
            target: Target::MyAny,
        } => {
            heal_mine(state, owner, amount);
        }
        Op::HealEach {
            amount,
            target: Target::Any,
        } => {
            for player in [owner, 1 - owner] {
                let bench = state.players[player].bench.len() as u8;
                heal(state, player, Slot::Active, amount);
                for i in 0..bench {
                    heal(state, player, Slot::Bench(i), amount);
                }
            }
        }
        Op::HealMineThenEndTurn(amount) => {
            if heal_mine(state, owner, amount) > 0 {
                state.step = TurnStep::Checkup;
            }
        }
        Op::HealEach {
            amount,
            target: Target::MyBasic,
        } => {
            for (_, slot) in target_slots(state, owner, Target::MyBasic, |_| true) {
                heal(state, owner, slot, amount);
            }
        }
        Op::HealEach {
            amount,
            target: Target::MyBench,
        } => {
            for i in 0..state.players[owner].bench.len() as u8 {
                heal(state, owner, Slot::Bench(i), amount);
            }
        }
        // Any other target (Lightning Pokémon, Tera Pokémon): each Pokémon it allows.
        Op::HealEach { amount, target } => {
            for (side, slot) in target_slots(state, owner, target, |_| true) {
                heal(state, side_player(side, owner), slot, amount);
            }
        }
        Op::Heal {
            amount,
            target: Target::MyActive,
        } => {
            heal(state, owner, Slot::Active, amount);
        }
        Op::HealPer {
            amount,
            per,
            count: c,
        } => {
            let source = frame(state).source;
            let total = amount + per * count(state, owner, &source, c);
            heal(state, owner, Slot::Active, total);
        }
        Op::HealAttached(amount) => {
            if let Some((player, slot)) = frame(state).attached {
                heal(state, player, slot, amount);
            }
        }
        Op::CountersOnAttached(n) => {
            let f = state.effects.last().expect("an effect is running");
            if let Some((p, slot)) = f.attached
                && !counters_blocked(state, f, p, slot)
            {
                put_counters(state, p, slot, n as u16);
            }
        }
        Op::CountersUntilHp { hp, target } => {
            for (side, slot) in counter_slots(state, owner, target) {
                let p = side_player(side, owner);
                let mon = state.players[p].slot(slot).expect("in play");
                let left = passive::max_hp(state, mon).saturating_sub(mon.damage);
                if left > hp {
                    put_counters(state, p, slot, (left - hp) / 10);
                }
            }
        }
        Op::HealDealt => {
            let (slot, dealt) = (this_slot(state, top(state)), frame(state).dealt);
            heal(state, owner, slot, dealt);
        }
        Op::CountersOnAttackerThenDiscardTool(n) => {
            let found = attacker_slot(state, owner);
            let f = state.effects.last().expect("an effect is running");
            if let Some((p, slot)) = found
                && !counters_blocked(state, f, p, slot)
            {
                put_counters(state, p, slot, n as u16);
                // The Tool whose reaction this is, from the Pokémon holding it now: the attack
                // may have switched that Pokémon out after its hit.
                let tool = frame(state).source.card();
                let holder = target_slots(state, owner, Target::MyAny, |m| m.tools.contains(&tool));
                if let Some(&(_, s)) = holder.first() {
                    discard_tool(state, owner, s, tool);
                }
            }
        }
        // Every hurt Pokémon of the target is healed of all its damage; the healed ones lose
        // their Energy.
        Op::HealAllDiscardEnergy { target } => {
            let hurt = target_slots(state, owner, target, |m| m.damage > 0);
            for (side, slot) in hurt {
                let p = side_player(side, owner);
                if heal(state, p, slot, u16::MAX) > 0 {
                    let mon = state.players[p].slot_mut(slot).expect("in play");
                    let energy = mem::take(&mut mon.energy);
                    for e in energy {
                        discard_card(state, p, e);
                    }
                }
            }
        }
        Op::CountersOn { n, per, target } => {
            let found = match target {
                Target::OppActive => Some((1 - owner, Slot::Active)),
                Target::Attacker => attacker_slot(state, owner),
                Target::MyActive => Some((owner, Slot::Active)),
                Target::This => Some((owner, this_slot(state, top(state)))),
                _ => panic!("{target:?} is not a counters target"),
            };
            let counters = counters_of(state, owner, n, per);
            if let Some((p, slot)) = found
                && counters > 0
                && !counters_blocked(
                    state,
                    state.effects.last().expect("an effect is running"),
                    p,
                    slot,
                )
            {
                put_counters(state, p, slot, counters);
            }
        }
        other => panic!("{other:?} is not interpreted yet"),
    }
}

/// An answer to a counters choice op.
pub(super) fn apply(state: &mut State, owner: usize, op: Op, action: &Action) {
    match (op, action) {
        (Op::Heal { amount, .. }, Action::ChooseSlot { side, slot }) => {
            heal(state, side_player(*side, owner), *slot, amount);
            next_op(state);
        }
        (
            Op::HealChosen {
                amount,
                recover,
                energy_to_hand,
                ..
            },
            Action::ChooseSlot { side, slot },
        ) => {
            let p = side_player(*side, owner);
            let healed = heal(state, p, *slot, amount);
            if healed > 0 {
                // `DiscardEnergyFromHealed` reads it (Super Potion).
                frame(state).attached = Some((p, *slot));
            }
            // Milotic: the Energy stays.
            let to_hand = energy_to_hand && !passive::in_play_to_hand_locked(state, p);
            let mon = state.players[p].slot_mut(*slot).expect("in play");
            if recover {
                mon.recover_all();
            }
            if to_hand && healed > 0 {
                let energy = mem::take(&mut mon.energy);
                for e in energy {
                    state.players[p].hand.push(e);
                    push_event(state, public_event(EventKind::ToHand, p, Some(e), 0));
                }
            }
            next_op(state);
        }
        (Op::MoveCounters { .. }, Action::ChooseSlot { side, slot }) => {
            let chosen = Some((side_player(*side, owner), *slot));
            let f = frame(state);
            if f.target.is_none() {
                f.target = chosen;
            } else {
                f.target2 = chosen;
            }
        }
        (Op::MoveCounters { .. }, Action::ChooseNumber(n)) => {
            let f = frame(state);
            let ((sp, ss), (dp, ds)) = (
                f.target.expect("source chosen"),
                f.target2.expect("destination chosen"),
            );
            // Moved counters ignore Weakness, Resistance and Tera. Battle Cage: they leave the
            // source, none land on the Benched Pokémon.
            let f = state.effects.last().expect("an effect is running");
            let lands = !counters_blocked(state, f, dp, ds);
            let hp = *n as u16 * 10;
            state.players[sp].slot_mut(ss).expect("in play").damage -= hp;
            log_counters(state, sp, ss, -(hp as i16));
            if lands {
                state.players[dp].slot_mut(ds).expect("in play").damage += hp;
                log_counters(state, dp, ds, hp as i16);
            }
            // "Any number of": ask for the next move.
            if matches!(op, Op::MoveCounters { repeat: true, .. }) {
                let f = frame(state);
                f.target = None;
                f.target2 = None;
            } else {
                next_op(state);
            }
        }
        (Op::PlaceCounters(..), Action::ChooseSlot { side, slot }) => {
            // Damage counters ignore Weakness, Resistance and Tera.
            let p = side_player(*side, owner);
            state.players[p].slot_mut(*slot).expect("in play").damage += 10;
            log_counters(state, p, *slot, 10);
            frame(state).count += 1;
        }
        (Op::PlaceOwnCountersForDamage(_), Action::ChooseNumber(n)) => {
            // On this Pokémon, by the one counters path; the printed damage multiplies by `n`.
            let slot = this_slot(state, top(state));
            if *n > 0 {
                put_counters(state, owner, slot, *n as u16);
            }
            frame(state).times = Some(*n as u16);
            next_op(state);
        }
        (Op::CountersOn { n, per, .. }, Action::ChooseSlot { side, slot }) => {
            let (counters, p) = (counters_of(state, owner, n, per), side_player(*side, owner));
            let f = state.effects.last().expect("an effect is running");
            if !counters_blocked(state, f, p, *slot) {
                put_counters(state, p, *slot, counters);
            }
            next_op(state);
        }
        (Op::MultiplyCounters { factor, .. }, Action::ChooseSlot { side, slot }) => {
            let p = side_player(*side, owner);
            multiply_counters(state, p, *slot, factor);
            frame(state).chosen.push((p, *slot));
        }
        (Op::CountersOnChosen { n, .. }, Action::ChooseSlot { side, slot }) => {
            let p = side_player(*side, owner);
            put_counters(state, p, *slot, n as u16);
            frame(state).chosen.push((p, *slot));
        }
        (_, Action::Done) => next_op(state),
        (_, other) => unreachable!("{other:?} is not an option of {op:?}"),
    }
}

/// Choices this step took so far, and the most it takes, for a counters op.
pub(super) fn prompt(f: &EffectFrame, op: Op) -> (u8, u8) {
    let chosen = |t: Option<(usize, Slot)>| t.is_some() as u8;
    match op {
        Op::PlaceCounters(n, _) => (f.count, n),
        Op::MultiplyCounters { targets, .. } | Op::CountersOnChosen { targets, .. } => {
            (f.chosen.len() as u8, targets)
        }
        // From, to, how many.
        Op::MoveCounters { .. } => (chosen(f.target) + chosen(f.target2), 3),
        _ => (0, 1),
    }
}
