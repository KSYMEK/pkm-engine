//! Energy units: the one path for what attached Energy provides, pays and counts. An attached
//! card provides `n` units of one mask (`card_units`); a unit pays any type whose bit it has.
//! Units are read from the board on every call, never stored: a Knocked Out Meganium, an
//! evolved Prism Energy holder or a second Special Energy next to Luminous change them at once.
//! Effects that discard, move or shuffle "N Energy" count cards and stay in `effect.rs`.

use super::effect::fits;
use super::marker;
use super::passive;
use crate::cards::{CardId, EnergyType, Stage, card, provides};
use crate::effects::{Filter, MarkerKind, Passive, Trigger, rule_effect};
use crate::state::{EventKind, InPlay, Slot, State, public_event, push_event};

/// One unit of Energy: bit `t as u16` set = it can pay type `t`.
pub(crate) type Unit = u16;

/// A unit of every type, Colorless included.
pub(crate) const ANY: Unit = 0x3FF;

pub(crate) fn bit(t: EnergyType) -> Unit {
    1 << t as u16
}

/// Does card `c` make an attached Energy other than one unit of each printed type, or need a hook
/// that reads attached Energy? A Special Energy with a shape or typed passive, or a Pokémon with
/// Wild Growth. The one list behind
/// `Absent::unit_changers` and the guard `every_multi_unit_energy_text_has_a_shape`.
pub(crate) fn changes_units(c: CardId) -> bool {
    let shaped = matches!(
        rule_effect(c).map(|e| e.trigger),
        Some(Trigger::Passive(
            Passive::EveryTypeOn(..)
                | Passive::EveryTypeAlone
                | Passive::OnlyOnNamed(_)
                | Passive::IgnitionEnergy
                | Passive::LegacyEnergy
                | Passive::PreventEffectsForType(_)
                | Passive::NoConditionsForType(_)
                | Passive::ToHandAfterAttack(_)
                | Passive::BenchNoDamageForType(_)
                | Passive::DealsMoreForType(..)
        ))
    );
    let doubles = |p: &Passive| matches!(p, Passive::DoubleBasicEnergy(_));
    shaped || passive::card_passives(c).iter().any(doubles)
}

/// What the attached card `e` provides on `mon`, a Pokémon of `owner`: the types each unit can
/// pay and how many units. By default the card's printed types (`provides`), one unit each;
/// Wild Growth doubles a Basic Grass Energy, and a Special Energy's shape passive can make it
/// every type.
pub(crate) fn card_units(state: &State, owner: usize, mon: &InPlay, e: CardId) -> (Unit, u8) {
    let printed = provides(e);
    let mut mask = 0;
    for &t in printed {
        mask |= bit(t);
    }
    let n = printed.len() as u8;
    // Neither deck has a card that changes units.
    if state.absent.unit_changers {
        return (mask, n);
    }
    if card(e).is_basic_energy() {
        // Wild Growth, the only source of 2, doubles Basic Grass: no lookup for other types.
        let grass = EnergyType::Grass;
        let doubled = printed == [grass]
            && passive::any_in_play(state, owner, Passive::DoubleBasicEnergy(grass));
        return (mask, if doubled { 2 } else { n });
    }
    match rule_effect(e).map(|x| x.trigger) {
        Some(Trigger::Passive(Passive::EveryTypeOn(f, k))) if shape_fits(mon, f) => (ANY, k),
        // Two Luminous Energy: each has another Special Energy, so both are Colorless.
        Some(Trigger::Passive(Passive::EveryTypeAlone)) => {
            let specials = mon
                .energy
                .iter()
                .filter(|&&o| fits(Filter::SpecialEnergy, o));
            if specials.count() > 1 {
                (bit(EnergyType::Colorless), 1)
            } else {
                (ANY, 1)
            }
        }
        Some(Trigger::Passive(Passive::LegacyEnergy)) => (ANY, 1),
        Some(Trigger::Passive(Passive::IgnitionEnergy)) => match mon.top().stage() {
            Some(Stage::Stage1 | Stage::Stage2) => (bit(EnergyType::Colorless), 3),
            _ => (mask, n),
        },
        _ => (mask, n),
    }
}

/// May the Energy `e` be attached to `mon` from the hand? Team Rocket's Energy only to a Pokémon
/// whose name starts with "Team Rocket's "; any other Energy anywhere.
pub(crate) fn can_attach(e: CardId, mon: &InPlay) -> bool {
    match rule_effect(e).map(|x| x.trigger) {
        Some(Trigger::Passive(Passive::OnlyOnNamed(prefix))) => mon.top().name.starts_with(prefix),
        _ => true,
    }
}

/// Is Energy from the hand stopped from going to the Pokémon of `player` at `slot` right now
/// (Glimmora's Corrosive Shards)? The one check for the turn's attachment and for effects that
/// attach from the hand; the Pokémon's own marker decides, so it needs the turn (`can_attach`
/// does not know it, and `sweep` must not read it).
pub(crate) fn hand_attach_blocked(state: &State, player: usize, slot: Slot) -> bool {
    state.players[player]
        .slot(slot)
        .is_some_and(|m| marker::has(m, state.turn, MarkerKind::NoEnergyFromHand))
}

/// Every attached Energy that `can_attach` rejects (moved by Handheld Fan, attached by an effect)
/// goes to its owner's discard pile, with a Discard event.
pub(crate) fn sweep(state: &mut State) {
    if state.absent.unit_changers {
        return;
    }
    for owner in 0..2 {
        let mut out = Vec::new();
        let p = &mut state.players[owner];
        for mon in p.active.iter_mut().chain(p.bench.iter_mut()) {
            let (keep, gone): (Vec<CardId>, Vec<CardId>) =
                mon.energy.iter().partition(|&&e| can_attach(e, mon));
            mon.energy = keep;
            out.extend(gone);
        }
        discard_all(state, owner, out);
    }
}

/// The current player's turn ends: their Ignition Energy goes to the discard pile.
pub(crate) fn end_of_turn(state: &mut State) {
    if state.absent.unit_changers {
        return;
    }
    let owner = state.current;
    let mut out = Vec::new();
    let p = &mut state.players[owner];
    for mon in p.active.iter_mut().chain(p.bench.iter_mut()) {
        let is_ignition = |&e: &CardId| {
            matches!(
                rule_effect(e).map(|x| x.trigger),
                Some(Trigger::Passive(Passive::IgnitionEnergy))
            )
        };
        let (gone, keep): (Vec<CardId>, Vec<CardId>) =
            mon.energy.iter().partition(|e| is_ignition(e));
        mon.energy = keep;
        out.extend(gone);
    }
    discard_all(state, owner, out);
}

fn discard_all(state: &mut State, owner: usize, cards: Vec<CardId>) {
    for c in cards {
        state.players[owner].discard.push(c);
        push_event(state, public_event(EventKind::Discard, owner, Some(c), 0));
    }
}

/// Does `mon` pass the filter of `EveryTypeOn`? A Basic Pokémon is one that plays as a Basic
/// (also an Antique fossil); any other filter reads the top card.
fn shape_fits(mon: &InPlay, f: Filter) -> bool {
    match f {
        Filter::BasicPokemon => passive::plays_as_basic(mon),
        _ => fits(f, mon.top_card()),
    }
}

/// Every unit attached to `mon` (a Pokémon of `owner`), in attach order.
pub(crate) fn units(state: &State, owner: usize, mon: &InPlay) -> Vec<Unit> {
    let mut out = Vec::with_capacity(mon.energy.len());
    for &e in &mon.energy {
        let (mask, n) = card_units(state, owner, mon, e);
        for _ in 0..n {
            out.push(mask);
        }
    }
    out
}

/// Can `units` pay `cost`? Each typed symbol needs its own unit that can pay that type; Colorless
/// is paid by whatever units are left.
pub(crate) fn can_pay(cost: &[EnergyType], units: &[Unit]) -> bool {
    if units.len() < cost.len() {
        return false;
    }
    if !units.iter().all(|u| u.count_ones() == 1) {
        return matching(cost, units);
    }
    // One type per unit: count what is left of each type (no allocation).
    let mut left = [0usize; 10];
    for &u in units {
        left[u.trailing_zeros() as usize] += 1;
    }
    let mut colorless = 0;
    for &c in cost {
        if c == EnergyType::Colorless {
            colorless += 1;
        } else if left[c as usize] > 0 {
            left[c as usize] -= 1;
        } else {
            return false;
        }
    }
    left.iter().sum::<usize>() >= colorless
}

/// `can_pay` for units of several types: a bipartite matching of typed symbols to units
/// (Kuhn's augmenting paths). The caller checked `units.len() >= cost.len()`, so the units left
/// over always pay the Colorless symbols.
fn matching(cost: &[EnergyType], units: &[Unit]) -> bool {
    let typed: Vec<EnergyType> = cost
        .iter()
        .copied()
        .filter(|&c| c != EnergyType::Colorless)
        .collect();
    // payer[u]: the typed symbol unit `u` pays, if any.
    let mut payer: Vec<Option<usize>> = vec![None; units.len()];
    for i in 0..typed.len() {
        let mut seen = vec![false; units.len()];
        if !augment(&typed, units, i, &mut seen, &mut payer) {
            return false;
        }
    }
    true
}

/// Finds a unit for symbol `i`, moving a symbol already placed to another unit when needed.
fn augment(
    typed: &[EnergyType],
    units: &[Unit],
    i: usize,
    seen: &mut [bool],
    payer: &mut [Option<usize>],
) -> bool {
    for (u, &unit) in units.iter().enumerate() {
        if seen[u] || unit & bit(typed[i]) == 0 {
            continue;
        }
        seen[u] = true;
        let free = match payer[u] {
            None => true,
            Some(j) => augment(typed, units, j, seen, payer),
        };
        if free {
            payer[u] = Some(i);
            return true;
        }
    }
    false
}

/// Units of Energy attached to `mon` (a Pokémon of `owner`) from cards passing `filter`:
/// `Energy` counts every card; a type filter counts a unit that can pay the type, once even when
/// it can pay both types of `EnergyOfEither` (it is one unit); any other filter (no type: Basic,
/// Special) reads the card (`fits`). No allocation.
pub(crate) fn count(state: &State, owner: usize, mon: &InPlay, filter: Filter) -> u16 {
    let mut total = 0;
    for &e in &mon.energy {
        let (mask, n) = card_units(state, owner, mon, e);
        if mask_fits(filter, e, mask) {
            total += n as u16;
        }
    }
    total
}

/// Does the card `e` attached to `mon` (a Pokémon of `owner`) pass `filter`? A type filter reads
/// the types its units can pay, like `count`: Prism Energy on a Basic Pokémon is a
/// Grass Energy for "Discard a Grass Energy from this Pokémon". Any other filter reads the card.
/// The one test for a filter on attached Energy; how many cards go stays card-based.
pub(crate) fn attached_fits(
    state: &State,
    owner: usize,
    mon: &InPlay,
    filter: Filter,
    e: CardId,
) -> bool {
    mask_fits(filter, e, card_units(state, owner, mon, e).0)
}

/// `filter` on the attached card `e` whose units pay the types in `mask`.
fn mask_fits(filter: Filter, e: CardId, mask: Unit) -> bool {
    match filter {
        Filter::Energy => true,
        Filter::EnergyOfType(t) => mask & bit(t) != 0,
        Filter::BasicEnergyOfType(t) => card(e).is_basic_energy() && mask & bit(t) != 0,
        Filter::EnergyOfEither(a, b) => mask & (bit(a) | bit(b)) != 0,
        other => fits(other, e),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cards::EnergyType::{Colorless, Darkness, Fire, Grass, Psychic, Water};

    /// The count-based check from before units: each Energy one unit of one type.
    fn old_can_pay(cost: &[EnergyType], provided: &[EnergyType]) -> bool {
        let mut left = [0usize; 10];
        for &e in provided {
            left[e as usize] += 1;
        }
        let mut colorless = 0;
        for &c in cost {
            if c == Colorless {
                colorless += 1;
            } else if left[c as usize] > 0 {
                left[c as usize] -= 1;
            } else {
                return false;
            }
        }
        left.iter().sum::<usize>() >= colorless
    }

    #[test]
    fn can_pay_matches_typed_symbols() {
        let pd = bit(Psychic) | bit(Darkness);
        // Greedy (the first unit that fits) would spend ANY on Psychic and miss Darkness.
        assert!(can_pay(&[Psychic, Darkness], &[ANY, bit(Psychic)]));
        assert!(can_pay(&[Psychic, Darkness], &[pd, pd]));
        assert!(!can_pay(&[Psychic, Psychic, Colorless], &[pd, pd]));
        assert!(!can_pay(&[Fire], &[bit(Colorless)]));
        assert!(can_pay(&[Fire, Colorless], &[bit(Colorless), ANY]));
        assert!(can_pay(&[], &[]));

        // One type per unit: the matching agrees with the old count, on both paths.
        let costs: [&[EnergyType]; 7] = [
            &[],
            &[Colorless],
            &[Fire],
            &[Fire, Colorless],
            &[Fire, Fire, Colorless],
            &[Fire, Water, Colorless, Colorless],
            &[Grass, Grass, Grass],
        ];
        let boards: [&[EnergyType]; 6] = [
            &[],
            &[Fire],
            &[Water, Water],
            &[Fire, Water, Colorless],
            &[Fire, Fire, Water, Grass],
            &[Grass, Grass, Fire, Water, Colorless, Psychic],
        ];
        for cost in costs {
            for board in boards {
                let units: Vec<Unit> = board.iter().map(|&t| bit(t)).collect();
                let want = old_can_pay(cost, board);
                assert_eq!(can_pay(cost, &units), want, "{cost:?} {board:?}");
                // `matching` trusts `can_pay` to have checked the number of units.
                if units.len() >= cost.len() {
                    assert_eq!(matching(cost, &units), want, "{cost:?} {board:?}");
                }
            }
        }
    }
}
