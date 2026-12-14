//! Choosing the Pokémon an effect aims at: the slots a target allows and the ones shields block.

use super::{EffectFrame, attacker_slot, can_heal, passive, shielded, side_player, this_slot};
use crate::actions::{Action, Side};
use crate::cards::{CardId, Stage, card};
use crate::effects::{Filter, Target};
use crate::state::{InPlay, Slot, Source, State};

/// Pokémon `target` allows, as (side, slot) relative to the owner, that also pass `keep`.
pub(super) fn target_slots(
    state: &State,
    owner: usize,
    target: Target,
    keep: impl Fn(&InPlay) -> bool,
) -> Vec<(Side, Slot)> {
    if target == Target::LeastHpRemaining {
        return least_hp_remaining(state, owner, keep);
    }
    let (side, player, active, bench) = match target {
        // `OppActiveBasic` is only read by `KnockOut`, which checks `plays_as_basic` itself.
        Target::This
        | Target::Any
        | Target::BothActive
        | Target::Attacker
        | Target::OppActiveBasic
        | Target::LeastHpRemaining => panic!("{target:?} is never a choice"),
        Target::OppActive => (Side::Theirs, 1 - owner, true, false),
        Target::OppAny
        | Target::OppCounters(_)
        | Target::OppAnyEx
        | Target::OppWithSpecialEnergy => (Side::Theirs, 1 - owner, true, true),
        Target::OppBench
        | Target::OppBenchEx
        | Target::OppBenchBasic
        | Target::OppBenchHpAtMost(_) => (Side::Theirs, 1 - owner, false, true),
        // The damaged ones.
        Target::OppAnyDamaged => (Side::Theirs, 1 - owner, true, true),
        Target::OppBenchDamaged => (Side::Theirs, 1 - owner, false, true),
        Target::MyAny
        | Target::MyStage2
        | Target::MyBasic
        | Target::MyMegaEx
        | Target::MyHpAtMost(_)
        | Target::MyAnyOfType(_)
        | Target::MyAnyOfEither(..)
        | Target::MyNamed(_)
        | Target::MySubtype(_)
        | Target::MyNamedEither(..)
        | Target::MyEvolution
        | Target::MyWithTool(_) => (Side::Mine, owner, true, true),
        Target::MyActive => (Side::Mine, owner, true, false),
        Target::MyBench
        | Target::MyBenchOfType(_)
        | Target::MyBenchNamed(_)
        | Target::MyBenchOfTypeExcept(..)
        | Target::MyBenchDamaged
        | Target::MyBenchSubtype(_) => (Side::Mine, owner, false, true),
    };
    let p = &state.players[player];
    let mut slots = Vec::new();
    if active {
        slots.push(Slot::Active);
    }
    if bench {
        slots.extend((0..p.bench.len()).map(|i| Slot::Bench(i as u8)));
    }
    slots.retain(|&s| {
        let mon = p.slot(s).expect("slot is in play");
        keep(mon)
            && (target != Target::MyStage2 || mon.top().stage() == Some(Stage::Stage2))
            && (target != Target::OppBenchEx || mon.top().has_subtype("ex"))
            && (target != Target::OppBenchBasic || passive::plays_as_basic(mon))
            && (!matches!(
                target,
                Target::OppAnyDamaged | Target::OppBenchDamaged | Target::MyBenchDamaged
            ) || mon.damage > 0)
            && (target != Target::OppAnyEx || mon.top().has_subtype("ex"))
            && (target != Target::OppWithSpecialEnergy
                || passive::fits_mon(state, Filter::WithSpecialEnergy, mon))
            && (target != Target::MyBasic || passive::plays_as_basic(mon))
            && (target != Target::MyEvolution
                || matches!(mon.top().stage(), Some(Stage::Stage1 | Stage::Stage2)))
            && (target != Target::MyMegaEx
                || (mon.top().has_subtype("MEGA") && mon.top().has_subtype("ex")))
            && match target {
                Target::MyHpAtMost(n) | Target::OppBenchHpAtMost(n) => {
                    passive::max_hp(state, mon).saturating_sub(mon.damage) <= n
                }
                Target::OppCounters(n) => mon.damage == n as u16 * 10,
                _ => true,
            }
            && match target {
                Target::MyBenchOfType(t) | Target::MyAnyOfType(t) => {
                    passive::types(state, mon).contains(&t)
                }
                Target::MyBenchNamed(prefix) | Target::MyNamed(prefix) => {
                    mon.top().name.starts_with(prefix)
                }
                Target::MyBenchOfTypeExcept(t, name) => {
                    passive::types(state, mon).contains(&t) && mon.top().name != name
                }
                Target::MyNamedEither(a, b) => mon.top().name == a || mon.top().name == b,
                Target::MyAnyOfEither(a, b) => {
                    passive::types(state, mon).contains(&a)
                        || passive::types(state, mon).contains(&b)
                }
                Target::MyWithTool(name) => mon.tools.iter().any(|&t| card(t).name == name),
                Target::MyBenchSubtype(subtype) | Target::MySubtype(subtype) => {
                    has_subtype(mon, subtype)
                }
                _ => true,
            }
    });
    slots.into_iter().map(|s| (side, s)).collect()
}

/// Does `mon` have `subtype`? "Basic" is a rule (a fossil plays as a Basic), the rest a printed
/// subtype. The one check for `MySubtype` and `MyBenchSubtype`, in choices and in counts.
pub(super) fn has_subtype(mon: &InPlay, subtype: &str) -> bool {
    if subtype == "Basic" {
        passive::plays_as_basic(mon)
    } else {
        mon.top().has_subtype(subtype)
    }
}

/// `Target::LeastHpRemaining`: the Pokémon of both players with the least HP left (max HP minus
/// damage), all of them on a tie, except the owner's Active (the attacker). Ruling: a Pokémon
/// with 0 left (about to be Knocked Out) still counts.
fn least_hp_remaining(
    state: &State,
    owner: usize,
    keep: impl Fn(&InPlay) -> bool,
) -> Vec<(Side, Slot)> {
    let mut all = Vec::new();
    for (side, player) in [(Side::Mine, owner), (Side::Theirs, 1 - owner)] {
        let p = &state.players[player];
        let slots = p.active.iter().map(|_| Slot::Active);
        let slots = slots.chain((0..p.bench.len()).map(|i| Slot::Bench(i as u8)));
        for slot in slots {
            let mon = p.slot(slot).expect("slot is in play");
            if (side == Side::Mine && slot == Slot::Active) || !keep(mon) {
                continue;
            }
            let left = passive::max_hp(state, mon).saturating_sub(mon.damage);
            all.push((left, side, slot));
        }
    }
    let least = all.iter().map(|&(left, ..)| left).min();
    let ties = all.into_iter().filter(|&(left, ..)| Some(left) == least);
    ties.map(|(_, side, slot)| (side, slot)).collect()
}

fn ill(m: &InPlay) -> bool {
    m.poisoned || m.burned || m.rotation.is_some()
}

/// The Pokémon of `target` with damage, or with `recover` also a Special Condition: the game
/// state a heal needs (`Cond::HasHealTarget`). An effect that stops healing (Life-Locked) is not
/// asked: the card is played or the Ability used, and it heals nothing.
pub(super) fn hurt_slots(
    state: &State,
    owner: usize,
    target: Target,
    recover: bool,
) -> Vec<(Side, Slot)> {
    target_slots(state, owner, target, |m| {
        m.damage > 0 || (recover && ill(m))
    })
}

/// The Pokémon `HealChosen` may pick: `hurt_slots` that can be healed now (Life-Locked stops
/// healing damage, not recovering from Special Conditions).
pub(super) fn heal_slots(
    state: &State,
    owner: usize,
    target: Target,
    recover: bool,
) -> Vec<(Side, Slot)> {
    hurt_slots(state, owner, target, recover)
        .into_iter()
        .filter(|&(side, slot)| {
            let player = side_player(side, owner);
            let Some(m) = state.players[player].slot(slot) else {
                return false;
            };
            (m.damage > 0 && can_heal(state, player, slot)) || (recover && ill(m))
        })
        .collect()
}

pub(super) fn slot_actions(slots: Vec<(Side, Slot)>) -> Vec<Action> {
    slots
        .into_iter()
        .map(|(side, slot)| Action::ChooseSlot { side, slot })
        .collect()
}

/// Is (`player`, `slot`) out of reach of this frame's effects? An attack's effects and an
/// Ability's effects on the opponent's Pokémon can be stopped (`damage::shielded`); a Trainer's
/// only by a Supporter/Item shield (`trainer_blocked`). A Supporter whose effect an attack uses
/// (`effect::use_effect`) is the attack's effect: it was not played from the hand, so only the
/// attack's shields stop it.
pub(super) fn blocked(state: &State, f: &EffectFrame, player: usize, slot: Slot) -> bool {
    match f.source {
        Source::Attack { .. } => shielded(state, f.owner, player, slot, false),
        Source::Ability { .. } => shielded(state, f.owner, player, slot, true),
        Source::Trainer(_) if f.by_attack => shielded(state, f.owner, player, slot, false),
        Source::Trainer(c) => trainer_blocked(state, f.owner, c, player, slot),
        Source::Retaliate(..) | Source::Rule(..) => false,
    }
}

/// Do the Abilities of (`player`, `slot`) stop the effects of the Trainer `c` that `by` plays?
fn trainer_blocked(state: &State, by: usize, c: CardId, player: usize, slot: Slot) -> bool {
    let d = card(c);
    player != by
        && passive::trainer_effects_prevented(
            state,
            player,
            slot,
            d.has_subtype("Supporter"),
            d.has_subtype("Item"),
        )
}

/// Can't this frame put counters on (`player`, `slot`)? Attacks and Abilities: `counters_blocked_by`;
/// Trainers by `trainer_blocked`, or like an attack when an attack uses their effect; retaliation
/// counters skip shields but not Battle Cage.
pub(super) fn counters_blocked(state: &State, f: &EffectFrame, player: usize, slot: Slot) -> bool {
    match f.source {
        Source::Attack { .. } => counters_blocked_by(state, f.owner, false, player, slot),
        Source::Ability { .. } => counters_blocked_by(state, f.owner, true, player, slot),
        Source::Trainer(_) if f.by_attack => {
            counters_blocked_by(state, f.owner, false, player, slot)
        }
        Source::Trainer(c) => trainer_blocked(state, f.owner, c, player, slot),
        Source::Retaliate(..) => passive::bench_counters_blocked(state, f.owner, player, slot),
        Source::Rule(..) => false,
    }
}

/// Counters `by` puts with an attack (`ability` false) or an Ability on (`player`, `slot`):
/// stopped by a shield or by Battle Cage. The one check; a new counter shield goes here.
pub(crate) fn counters_blocked_by(
    state: &State,
    by: usize,
    ability: bool,
    player: usize,
    slot: Slot,
) -> bool {
    shielded(state, by, player, slot, ability)
        || passive::bench_counters_blocked(state, by, player, slot)
}

/// `slots` without the ones this frame's effects can't reach (`blocked`).
pub(super) fn reachable(
    state: &State,
    f: &EffectFrame,
    mut slots: Vec<(Side, Slot)>,
) -> Vec<(Side, Slot)> {
    slots.retain(|&(side, slot)| !blocked(state, f, side_player(side, f.owner), slot));
    slots
}

/// `slots` without the ones that can't get counters from this frame (`counters_blocked`).
pub(super) fn reachable_counters(
    state: &State,
    f: &EffectFrame,
    mut slots: Vec<(Side, Slot)>,
) -> Vec<(Side, Slot)> {
    slots.retain(|&(side, slot)| !counters_blocked(state, f, side_player(side, f.owner), slot));
    slots
}

/// The Pokémon whose Energy `DiscardEnergyFrom` takes: the chosen one, or the opponent's Active
/// when that is the only one the target allows. `None` until a Pokémon is chosen.
pub(super) fn energy_owner(
    state: &State,
    f: &EffectFrame,
    target: Target,
) -> Option<(usize, Slot)> {
    match target {
        Target::OppActive => Some((1 - f.owner, Slot::Active)),
        Target::Attacker => attacker_slot(state, f.owner),
        Target::This => Some((f.owner, this_slot(state, f))),
        _ => f.target,
    }
}

/// The Pokémon whose Energy `MoveEnergy` takes: this Pokémon, or the one chosen. `None` until
/// a Pokémon is chosen.
pub(super) fn move_source(state: &State, f: &EffectFrame, from: Target) -> Option<(usize, Slot)> {
    match from {
        Target::This => Some((f.owner, this_slot(state, f))),
        Target::Attacker => attacker_slot(state, f.owner),
        // The opponent's Active, unless an effect shield protects it.
        Target::OppActive if blocked(state, f, 1 - f.owner, Slot::Active) => None,
        Target::OppActive => Some((1 - f.owner, Slot::Active)),
        _ => f.target,
    }
}
