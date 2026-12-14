//! Energy and attachment ops: attaching, moving and discarding attached Energy.

use std::mem;

use rand_chacha::ChaCha8Rng;

use super::{
    EffectFrame, attach_from_hand, attacker_slot, blocked, choose, choose_or_done,
    discard_attacker_energy, discard_card, discard_tool, distinct, energy, energy_owner, fits,
    floor, frame, has_energy, move_source, next_op, open_to_hand_energy, passive, public_event,
    push_event, reachable, shuffle_deck, side_player, slot_actions, take, takes_ko_cards,
    target_slots, this_slot, zone,
};
use crate::actions::{Action, Side};
use crate::cards::CardId;
use crate::effects::{Filter, Op, Target, Zone};
use crate::state::{EventKind, InPlay, Slot, Source, State};

/// The Energy attached to player `p`'s Pokémon at `slot` passing `filter`
/// (`energy::attached_fits`), one of each kind, ascending.
fn energy_of(state: &State, p: usize, slot: Slot, filter: Filter) -> Vec<CardId> {
    match state.players[p].slot(slot) {
        Some(mon) => distinct(&mon.energy, |e| {
            energy::attached_fits(state, p, mon, filter, e)
        }),
        None => Vec::new(),
    }
}

/// May the Energy `e` go onto player `p`'s Pokémon at `slot`? Team Rocket's Energy only onto a
/// Team Rocket's Pokémon (`energy::can_attach`), also when an effect attaches or moves it.
fn fits_on(state: &State, p: usize, slot: Slot, e: CardId) -> bool {
    state.players[p]
        .slot(slot)
        .is_some_and(|m| energy::can_attach(e, m))
}

/// The Pokémon of `slots` (sides as player `viewer` sees them) that one of `cards` may go onto.
fn slots_taking(
    state: &State,
    viewer: usize,
    slots: Vec<(Side, Slot)>,
    cards: &[CardId],
) -> Vec<(Side, Slot)> {
    let takes = |&(side, s): &(Side, Slot)| {
        let p = side_player(side, viewer);
        cards.iter().any(|&c| fits_on(state, p, s, c))
    };
    slots.into_iter().filter(takes).collect()
}

/// The cards of `cards` that may go onto one of `slots` (sides as player `viewer` sees them).
fn cards_for(
    state: &State,
    viewer: usize,
    cards: Vec<CardId>,
    slots: &[(Side, Slot)],
) -> Vec<CardId> {
    let goes = |&c: &CardId| {
        let onto = |&(side, s): &(Side, Slot)| fits_on(state, side_player(side, viewer), s, c);
        slots.iter().any(onto)
    };
    cards.into_iter().filter(goes).collect()
}

/// The Energy passing `filter` on player `p`'s Pokémon at `from` that may move onto one of `dests`
/// other than that Pokémon (sides as player `viewer` sees them).
fn movable(
    state: &State,
    viewer: usize,
    (p, from): (usize, Slot),
    filter: Filter,
    dests: &[(Side, Slot)],
) -> Vec<CardId> {
    let others: Vec<(Side, Slot)> = dests.iter().copied().filter(|&(_, d)| d != from).collect();
    cards_for(state, viewer, energy_of(state, p, from, filter), &others)
}

/// The units the Energy `e` attached to player `p`'s Pokémon at `slot` provides
/// (`energy::card_units`). "Discard / move / shuffle N Energy" is paid like a Retreat Cost: a card
/// that provides 2 pays 2 of the N, and one more card may overpay (Rulings Compendium #652, #1673,
/// #2340).
fn units_of(state: &State, p: usize, slot: Slot, e: CardId) -> u8 {
    let mon = state.players[p].slot(slot).expect("in play");
    energy::card_units(state, p, mon, e).1
}

/// Where `AttachFromHand` to this Pokémon attaches: an attack's Pokémon wherever it is now
/// (`attacked_turn`), as the attack may have switched it to the Bench first (Return Charge).
fn this_now(state: &State, f: &EffectFrame) -> Slot {
    match f.source {
        Source::Attack { .. } => attacker_slot(state, 1 - f.owner).map_or(Slot::Active, |(_, s)| s),
        _ => this_slot(f),
    }
}

/// Where `MoveEnergyAnyToThis` (this Pokémon) and `MoveEnergyToActive` (the owner's Active, also
/// for an Ability of a Benched Pokémon) move the Energy.
fn move_destination(f: &EffectFrame, op: Op) -> Slot {
    match op {
        Op::MoveEnergyToActive(_) => Slot::Active,
        _ => this_slot(f),
    }
}

/// The Pokémon of `target` with an attached Energy passing `filter` (`has_energy`).
fn slots_with_energy(
    state: &State,
    owner: usize,
    target: Target,
    filter: Filter,
) -> Vec<(Side, Slot)> {
    let mut slots = target_slots(state, owner, target, |m| !m.energy.is_empty());
    slots.retain(|&(side, slot)| {
        let p = side_player(side, owner);
        let mon = state.players[p].slot(slot).expect("in play");
        has_energy(state, p, mon, filter)
    });
    slots
}

/// How many Energy cards passing `filter` the owner's Pokémon have in all (`MoveEnergyAny` makes
/// at most that many moves).
fn matching_energy(state: &State, owner: usize, filter: Filter) -> usize {
    let me = &state.players[owner];
    let count = |m: &InPlay| {
        let passes = |&&e: &&CardId| energy::attached_fits(state, owner, m, filter, e);
        m.energy.iter().filter(passes).count()
    };
    me.active.iter().chain(me.bench.iter()).map(count).sum()
}

/// An attack effect discarding Energy `e` from the owner's Pokémon at `slot`. The attacker's
/// own Energy goes through `discard_attacker_energy`.
fn discard_own_energy(state: &mut State, owner: usize, slot: Slot, e: CardId) {
    if slot == Slot::Active {
        discard_attacker_energy(state, owner, e);
        return;
    }
    let mon = state.players[owner].slot_mut(slot).expect("in play");
    let pos = mon
        .energy
        .iter()
        .position(|&x| x == e)
        .expect("energy is attached");
    mon.energy.remove(pos);
    state.players[owner].discard.push(e);
    push_event(state, public_event(EventKind::Discard, owner, Some(e), 0));
}

/// Is the opponent's Active protected from the effects of this attack or Ability?
fn shielded_for(state: &State, f: &EffectFrame) -> bool {
    blocked(state, f, 1 - f.owner, Slot::Active)
}

/// A Pokémon with a matching Energy, then one of its cards; `Done` only between rounds.
fn mine_options(state: &State, f: &EffectFrame, filter: Filter) -> Vec<Action> {
    match f.target {
        None => {
            let slots = slots_with_energy(state, f.owner, Target::MyAny, filter);
            if slots.is_empty() {
                return Vec::new();
            }
            let mut out = slot_actions(slots);
            out.push(Action::Done);
            out
        }
        Some((p, s)) => choose(energy_of(state, p, s, filter), false),
    }
}

/// Takes `c` out of the owner's `z` and attaches it to the Pokémon of `player` at `slot` (public).
fn attach(state: &mut State, z: Zone, c: CardId, player: usize, slot: Slot) {
    let owner = frame(state).owner;
    if z == Zone::Hand && player == owner {
        attach_from_hand(state, owner, c, slot);
    } else {
        take(state, owner, z, c);
        let mon = state.players[player].slot_mut(slot).expect("in play");
        mon.energy.push(c);
        push_event(state, public_event(EventKind::Attach, player, Some(c), 0));
    }
    let f = frame(state);
    f.count += 1;
    f.attached = Some((player, slot));
}

/// `AttachAnyTimes` as the `AttachAny` it stands for: up to `per` cards for each of the frame's
/// `times` (none when unset). Any other op stays as it is.
fn plain(f: &EffectFrame, op: Op) -> Op {
    match op {
        Op::AttachAnyTimes {
            zone,
            per,
            filter,
            target,
        } => {
            let max = (per as u16 * f.times.unwrap_or(0)).min(u8::MAX as u16) as u8;
            Op::AttachAny {
                zone,
                max,
                min: 0,
                filter,
                target,
            }
        }
        other => other,
    }
}

/// Options of an Energy choice op right now. `AttachAny` asks for a card of the zone, then
/// (unless it is for `This`) for the Pokémon it goes to.
pub(super) fn options(state: &State, f: &EffectFrame, op: Op) -> Vec<Action> {
    let me = &state.players[f.owner];
    match plain(f, op) {
        // The next Pokémon of the target in turn gets a card; `Done` skips only that Pokémon.
        Op::AttachToEachFromDeck(target, filter) => {
            match target_slots(state, f.owner, target, |_| true).get(f.count as usize) {
                Some(&(side, s)) => {
                    let p = side_player(side, f.owner);
                    let found = distinct(&me.deck, |c| fits(filter, c) && fits_on(state, p, s, c));
                    choose_or_done(found, !me.deck.is_empty())
                }
                None => Vec::new(),
            }
        }
        Op::AttachFromHand {
            max,
            min,
            filter,
            target,
        } => {
            let found = distinct(&me.hand, |c| fits(filter, c));
            match f.target {
                None if target != Target::This && !found.is_empty() => {
                    let slots = target_slots(state, f.owner, target, |_| true);
                    let slots = open_to_hand_energy(state, f.owner, slots);
                    slot_actions(slots_taking(state, f.owner, slots, &found))
                }
                _ if target == Target::This
                    && energy::hand_attach_blocked(state, f.owner, this_now(state, f)) =>
                {
                    Vec::new()
                }
                _ if (target == Target::This || f.target.is_some()) && f.count < max => {
                    let (p, s) = f.target.unwrap_or((f.owner, this_now(state, f)));
                    choose(
                        cards_for(state, p, found, &[(Side::Mine, s)]),
                        f.count >= floor(f, min, max),
                    )
                }
                _ => Vec::new(),
            }
        }
        // A Pokémon with a matching Energy, then one of its cards; `Done` only between rounds.
        Op::MayDiscardEnergyFromMine(filter) => mine_options(state, f, filter),
        // The same with a cap on the cards; reaching it ends the question without `Done`.
        Op::MayDiscardEnergyMineUpTo { max, filter } if f.count < max => {
            mine_options(state, f, filter)
        }
        Op::MayDiscardEnergyMineUpTo { .. } => Vec::new(),
        // Like `MayDiscardEnergyFromMine` on the Bench; the cap ends the question without `Done`.
        Op::MayDiscardBenchEnergy { max, filter, .. } if f.count < max => match f.target {
            None => {
                let slots = slots_with_energy(state, f.owner, Target::MyBench, filter);
                if slots.is_empty() {
                    return Vec::new();
                }
                let mut out = slot_actions(slots);
                out.push(Action::Done);
                out
            }
            Some((p, s)) => choose(energy_of(state, p, s, filter), false),
        },
        Op::MayDiscardBenchEnergy { .. } => Vec::new(),
        // This Pokémon's cards; `Done` any time, the cap ends the question.
        Op::MayDiscardEnergyThis { max, filter } if f.count < max => {
            choose(energy_of(state, f.owner, Slot::Active, filter), true)
        }
        Op::MayDiscardEnergyThis { .. } => Vec::new(),
        Op::DiscardEnergyThis { count, filter } if f.count < count => {
            choose(energy_of(state, f.owner, Slot::Active, filter), false)
        }
        Op::EnergyToHand(filter)
            if f.count == 0 && !passive::in_play_to_hand_locked(state, f.owner) =>
        {
            choose(energy_of(state, f.owner, Slot::Active, filter), false)
        }
        // After Yes (count 1): which attached Energy, one at a time.
        Op::MayShuffleEnergyThis(_) if f.count > 0 => choose(
            energy_of(state, f.owner, Slot::Active, Filter::Energy),
            false,
        ),
        Op::MayShuffleEnergyThis(n) => {
            let units = |a: &InPlay| energy::units(state, f.owner, a).len();
            if me.active.as_ref().map_or(0, units) >= n as usize {
                vec![Action::Yes, Action::Done]
            } else {
                Vec::new()
            }
        }
        // Which Pokémon, which Energy (it then waits in `held`), which other Pokémon.
        Op::MoveEnergy { from, to, filter } => {
            // `This` as the destination is the only Pokémon the Energy can go to.
            let dests = match to {
                Target::This => vec![(Side::Mine, this_slot(f))],
                _ => target_slots(state, f.owner, to, |_| true),
            };
            let cards = |p: usize, s: Slot| movable(state, f.owner, (p, s), filter, &dests);
            match (move_source(state, f, from), f.held.last()) {
                (None, _) if matches!(from, Target::Attacker | Target::OppActive) => Vec::new(),
                (None, _) => {
                    let mut slots = slots_with_energy(state, f.owner, from, filter);
                    slots.retain(|&(side, s)| !cards(side_player(side, f.owner), s).is_empty());
                    slot_actions(slots)
                }
                (Some((p, s)), None) => choose(cards(p, s), false),
                (Some((_, s)), Some(&e)) => {
                    let mut slots = slots_taking(state, f.owner, dests, &[e]);
                    slots.retain(|&(_, d)| d != s);
                    slot_actions(slots)
                }
            }
        }
        // An Energy card of this Pokémon, for the Pokémon a `Search` put onto the Bench; nothing
        // when it put none.
        Op::MoveEnergyThisToNew => match f.attached {
            Some((p, to)) if to != this_slot(f) => {
                let cards = energy_of(state, f.owner, this_slot(f), Filter::Energy);
                choose(cards_for(state, p, cards, &[(Side::Mine, to)]), false)
            }
            _ => Vec::new(),
        },
        // The first Energy still attached to this Pokémon goes to a Benched Pokémon; the op ends
        // when none is left.
        Op::MoveEnergySpreadToBench => {
            let from = this_slot(f);
            let has_energy = state.players[f.owner]
                .slot(from)
                .is_some_and(|m| !m.energy.is_empty());
            if has_energy {
                slot_actions(target_slots(state, f.owner, Target::MyBench, |_| true))
            } else {
                Vec::new()
            }
        }
        // A Pokémon other than the one the Energy goes to with a matching Energy, then one of its
        // cards; `Done` any time once the floor is moved ("up to": `floor`). Nothing to move: no
        // decision.
        Op::MoveEnergyAnyToThis(_) | Op::MoveEnergyToActive(_) => {
            let (filter, max) = match op {
                Op::MoveEnergyToActive(n) => (Filter::Energy, n),
                Op::MoveEnergyAnyToThis(filter) => (filter, u8::MAX),
                _ => unreachable!("matched above"),
            };
            if f.count >= max {
                return Vec::new();
            }
            let this = move_destination(f, op);
            let done = f.count >= floor(f, 0, max);
            let cards =
                |p: usize, s: Slot| movable(state, f.owner, (p, s), filter, &[(Side::Mine, this)]);
            match f.target {
                Some((p, s)) => choose(cards(p, s), done),
                None => {
                    let mut slots = slots_with_energy(state, f.owner, Target::MyAny, filter);
                    slots.retain(|&(side, s)| !cards(side_player(side, f.owner), s).is_empty());
                    if slots.is_empty() {
                        return Vec::new();
                    }
                    let mut out = slot_actions(slots);
                    if done {
                        out.push(Action::Done);
                    }
                    out
                }
            }
        }
        // A Pokémon of `to` (only when this one has Energy), then this Pokémon's cards one at a
        // time, no `Done`; with fewer than `n` Energy the cards run out first.
        Op::MoveEnergyToOne { n, to } if f.count < n => {
            let cards = energy_of(state, f.owner, this_slot(f), Filter::Energy);
            match f.target {
                None => {
                    let slots = target_slots(state, f.owner, to, |_| true);
                    slot_actions(slots_taking(state, f.owner, slots, &cards))
                }
                Some((p, s)) => choose(cards_for(state, p, cards, &[(Side::Mine, s)]), false),
            }
        }
        Op::MoveEnergyToOne { .. } => Vec::new(),
        // A Pokémon with a matching Energy, which card, then another Pokémon it moves to; `Done`
        // while the Pokémon or the card is asked. Nothing to move, or enough moves: no decision.
        Op::MoveEnergyAny(filter) => {
            let dests = target_slots(state, f.owner, Target::MyAny, |_| true);
            if f.count as usize >= matching_energy(state, f.owner, filter) {
                return Vec::new();
            }
            let cards = |p: usize, s: Slot| movable(state, f.owner, (p, s), filter, &dests);
            match (f.target, f.discarded) {
                (None, _) => {
                    let mut slots = slots_with_energy(state, f.owner, Target::MyAny, filter);
                    slots.retain(|&(side, s)| !cards(side_player(side, f.owner), s).is_empty());
                    if slots.is_empty() {
                        return Vec::new();
                    }
                    let mut out = slot_actions(slots);
                    out.push(Action::Done);
                    out
                }
                (Some((p, s)), None) => {
                    let mut out = choose(cards(p, s), false);
                    out.push(Action::Done);
                    out
                }
                (Some((_, from)), Some(e)) => {
                    let mut slots = slots_taking(state, f.owner, dests, &[e]);
                    slots.retain(|&(_, d)| d != from);
                    slot_actions(slots)
                }
            }
        }
        // The Pokémon the last `HealChosen` healed: one of its Energy cards.
        Op::DiscardEnergyFromHealed if f.count == 0 => match f.attached {
            Some((p, s)) => choose(energy_of(state, p, s, Filter::Energy), false),
            None => Vec::new(),
        },
        // Only Basic Energy is held here (Team Rocket's Energy is attached through `AttachAny`).
        Op::HeldAttachTo(t) if !f.held.is_empty() => {
            slot_actions(target_slots(state, f.owner, t, |_| true))
        }
        // One card per `times`, from a Pokémon that needs no choice (the opponent's Active).
        Op::DiscardEnergyFromTimes(t, filter) => match energy_owner(state, f, t) {
            Some((p, s)) if (f.count as u16) < f.times.unwrap_or(0) && !blocked(state, f, p, s) => {
                choose(energy_of(state, p, s, filter), false)
            }
            _ => Vec::new(),
        },
        Op::DiscardEnergyFrom(t, filter) => match energy_owner(state, f, t) {
            None if t == Target::Attacker => Vec::new(),
            None => {
                let slots = slots_with_energy(state, f.owner, t, filter);
                slot_actions(reachable(state, f, slots))
            }
            Some((p, s)) if f.count == 0 && !blocked(state, f, p, s) => {
                choose(energy_of(state, p, s, filter), false)
            }
            Some(_) => Vec::new(),
        },
        // A Pokémon with a matching Energy card that the effect reaches (a Trainer shield such as
        // Fraxure's keeps it out), then one of those cards.
        // Milotic: not from a Pokémon whose owner's hand is locked.
        Op::EnergyToHandFrom(t, filter) => match energy_owner(state, f, t) {
            None => {
                let slots = slots_with_energy(state, f.owner, t, filter);
                let open = |&(side, _): &(Side, Slot)| {
                    !passive::in_play_to_hand_locked(state, side_player(side, f.owner))
                };
                slot_actions(reachable(
                    state,
                    f,
                    slots.into_iter().filter(open).collect(),
                ))
            }
            Some((p, s)) if f.count == 0 && !passive::in_play_to_hand_locked(state, p) => {
                choose(energy_of(state, p, s, filter), false)
            }
            Some(_) => Vec::new(),
        },
        // A held card first (`discarded` remembers it), then the Pokémon it goes to. The cards
        // looked at are private, so with nothing to attach the decision still offers `Done`; a
        // Knocked Out Pokémon's cards are public, so then nothing is asked, and its "up to" has
        // the floor of its source (`floor`: Heavy Baton moves at least one).
        Op::HeldAttachAny { max, .. } if f.count >= max => Vec::new(),
        Op::HeldAttachAny {
            filter,
            target,
            max,
        } => {
            let slots = target_slots(state, f.owner, target, |_| true);
            let found = cards_for(
                state,
                f.owner,
                distinct(&f.held, |c| fits(filter, c)),
                &slots,
            );
            match f.discarded {
                Some(c) => slot_actions(slots_taking(state, f.owner, slots, &[c])),
                None if f.held.is_empty() => Vec::new(),
                None if takes_ko_cards(f) => choose(found, f.count >= floor(f, 0, max)),
                None => choose_or_done(found, true),
            }
        }
        // A Pokémon of `to` (only when a held card passes), then up to `max` cards, `Done` once the
        // floor is moved (`floor`: Photon Cord moves at least one).
        Op::HeldAttachToOne { filter, max, to } => {
            let cards = distinct(&f.held, |c| fits(filter, c));
            match f.target {
                _ if cards.is_empty() || f.count >= max => Vec::new(),
                None => {
                    let slots = target_slots(state, f.owner, to, |_| true);
                    slot_actions(slots_taking(state, f.owner, slots, &cards))
                }
                Some((p, s)) => choose(
                    cards_for(state, p, cards, &[(Side::Mine, s)]),
                    f.count >= floor(f, 0, max),
                ),
            }
        }
        Op::AttachFromDiscard {
            max,
            min,
            filter,
            target,
        } => {
            let found = distinct(&me.discard, |c| fits(filter, c));
            match f.target {
                None if !found.is_empty() => {
                    let slots = target_slots(state, f.owner, target, |_| true);
                    slot_actions(slots_taking(state, f.owner, slots, &found))
                }
                Some((p, s)) if f.count < max => choose(
                    cards_for(state, p, found, &[(Side::Mine, s)]),
                    f.count >= floor(f, min, max),
                ),
                _ => Vec::new(),
            }
        }
        Op::AttachToEach {
            targets,
            min,
            filter,
            target,
            zone: z,
        } => {
            let found = distinct(zone(state, f.owner, z), |c| fits(filter, c));
            // The deck is hidden: it is asked while it has cards, even when none fits.
            let hidden = z == Zone::Deck && !me.deck.is_empty();
            if found.is_empty() && !hidden {
                return Vec::new();
            }
            if let Some((p, s)) = f.target {
                let found = cards_for(state, p, found, &[(Side::Mine, s)]);
                return if z == Zone::Deck {
                    choose_or_done(found, true)
                } else {
                    choose(found, false)
                };
            }
            if f.chosen.len() >= targets as usize {
                return Vec::new();
            }
            // A Pokémon not chosen yet (one a card can go onto, unless the deck hides them);
            // `Done` once the floor of Pokémon got a card ("up to": `floor`).
            let mut slots = target_slots(state, f.owner, target, |_| true);
            slots.retain(|&(side, slot)| !f.chosen.contains(&(side_player(side, f.owner), slot)));
            if z != Zone::Deck {
                slots = slots_taking(state, f.owner, slots, &found);
            }
            let mut out = slot_actions(slots);
            if !out.is_empty() && f.chosen.len() >= floor(f, min, targets) as usize {
                out.push(Action::Done);
            }
            out
        }
        Op::AttachAny {
            zone: z,
            max,
            min,
            filter,
            target,
        } => {
            // No Pokémon to attach to: nothing is asked.
            let mut slots = match target {
                Target::This => Vec::new(),
                _ => target_slots(state, f.owner, target, |_| true),
            };
            let from_hand = z == Zone::Hand;
            if from_hand {
                slots = open_to_hand_energy(state, f.owner, slots);
            }
            let this_blocked = from_hand
                && target == Target::This
                && energy::hand_attach_blocked(state, f.owner, this_slot(f));
            if f.count >= max || this_blocked || (target != Target::This && slots.is_empty()) {
                return Vec::new();
            }
            if let Some(c) = f.discarded {
                return slot_actions(slots_taking(state, f.owner, slots, &[c]));
            }
            let cards = distinct(zone(state, f.owner, z), |c| fits(filter, c));
            let cards = match target {
                Target::This => cards_for(state, f.owner, cards, &[(Side::Mine, this_slot(f))]),
                _ => cards_for(state, f.owner, cards, &slots),
            };
            if z == Zone::Deck {
                // The deck is hidden: a search that finds nothing still asks (`Done` only).
                choose_or_done(cards, !state.players[f.owner].deck.is_empty())
            } else {
                choose(cards, f.count >= floor(f, min, max))
            }
        }
        // Energy cards of THEIR discard pile (`Done` once the floor is attached), then one of their
        // Pokémon the effect reaches. Nothing is asked without an Energy card or a Pokémon to put
        // it on.
        Op::AttachOppDiscard { max } => {
            let opp = &state.players[1 - f.owner];
            let slots = target_slots(state, f.owner, Target::OppAny, |_| true);
            let slots = reachable(state, f, slots);
            if f.count >= max || slots.is_empty() {
                return Vec::new();
            }
            if let Some(c) = f.discarded {
                return slot_actions(slots_taking(state, f.owner, slots, &[c]));
            }
            let found = distinct(&opp.discard, |c| fits(Filter::Energy, c));
            let found = cards_for(state, f.owner, found, &slots);
            choose(found, f.count >= floor(f, 0, max))
        }
        // THEY attach from their own hand to their own Pokémon (`chooser`: sides are theirs). The
        // hand is hidden: `Done` is offered even when no card passes, unless it is empty, once
        // the floor is attached (`floor`).
        Op::OppAttachFromHand { max, filter } => {
            let opp = 1 - f.owner;
            let slots = target_slots(state, opp, Target::MyAny, |_| true);
            let slots = open_to_hand_energy(state, opp, slots);
            if f.count >= max || slots.is_empty() {
                return Vec::new();
            }
            if let Some(c) = f.discarded {
                return slot_actions(slots_taking(state, opp, slots, &[c]));
            }
            let hand = &state.players[opp].hand;
            let found = cards_for(state, opp, distinct(hand, |c| fits(filter, c)), &slots);
            if f.count < floor(f, 0, max) {
                choose(found, false)
            } else {
                choose_or_done(found, !hand.is_empty())
            }
        }
        // "You may put N Energy of their Active into their hand": one at a time, not when shielded.
        Op::OppEnergyToHand(n) => {
            let opp = &state.players[1 - f.owner];
            let Some(active) = opp.active.as_ref() else {
                return Vec::new();
            };
            if f.count >= n
                || shielded_for(state, f)
                || passive::in_play_to_hand_locked(state, 1 - f.owner)
            {
                return Vec::new();
            }
            choose(distinct(&active.energy, |_| true), false)
        }
        _ => Vec::new(),
    }
}

/// An Energy op that needs no choice.
pub(super) fn execute(state: &mut State, rng: &mut ChaCha8Rng, owner: usize, op: Op) {
    match op {
        Op::DiscardAllEnergyThis => {
            let all = match state.players[owner].active.as_ref() {
                Some(a) => a.energy.clone(),
                None => Vec::new(),
            };
            for e in all {
                discard_attacker_energy(state, owner, e);
            }
        }
        Op::HeldToolToThis => {
            let slot = this_slot(frame(state));
            for c in mem::take(&mut frame(state).held) {
                let limit = passive::tool_limit(state, owner, slot);
                let mon = state.players[owner].slot_mut(slot).expect("in play");
                if mon.tools.len() >= limit {
                    discard_card(state, owner, c);
                    continue;
                }
                mon.tools.push(c);
                push_event(state, public_event(EventKind::Attach, owner, Some(c), 0));
            }
        }
        Op::DiscardAttached { target, filter } => {
            let f = state.effects.last().expect("an effect is running");
            let slots = target_slots(state, owner, target, |_| true);
            let slots: Vec<(usize, Slot)> = reachable(state, f, slots)
                .into_iter()
                .map(|(side, slot)| (side_player(side, owner), slot))
                .collect();
            for (p, s) in slots {
                let tools = state.players[p]
                    .slot(s)
                    .map_or(Vec::new(), |m| m.tools.clone());
                for t in tools.into_iter().filter(|&t| fits(filter, t)) {
                    discard_tool(state, p, s, t);
                    // `Cond::DiscardedTool` reads it.
                    frame(state).discarded = Some(t);
                }
                let passing = energy_of(state, p, s, filter);
                let mon = state.players[p].slot_mut(s).expect("in play");
                let (gone, kept): (Vec<CardId>, Vec<CardId>) =
                    mon.energy.iter().partition(|e| passing.contains(e));
                mon.energy = kept;
                for e in gone {
                    state.players[p].discard.push(e);
                    push_event(state, public_event(EventKind::Discard, p, Some(e), 0));
                }
            }
        }
        Op::DiscardAllThis { filter, times } => {
            // Which cards go is decided before the first one leaves.
            let gone = match state.players[owner].active.as_ref() {
                Some(a) => a
                    .energy
                    .iter()
                    .copied()
                    .filter(|&e| energy::attached_fits(state, owner, a, filter, e))
                    .collect(),
                None => Vec::new(),
            };
            let mut discarded = 0;
            for e in gone {
                discard_attacker_energy(state, owner, e);
                discarded += 1;
            }
            if times {
                frame(state).times = Some(discarded);
            }
        }
        // Milotic: the Energy stays.
        Op::EnergyThisTo(Zone::Hand) if passive::in_play_to_hand_locked(state, owner) => {}
        Op::EnergyThisTo(z) => {
            let active = state.players[owner].active.as_mut();
            let all = active.map(|a| mem::take(&mut a.energy)).unwrap_or_default();
            let moved = !all.is_empty();
            match z {
                Zone::Deck => state.players[owner].deck.extend(all),
                Zone::Hand => {
                    for e in all {
                        state.players[owner].hand.push(e);
                        push_event(state, public_event(EventKind::ToHand, owner, Some(e), 0));
                    }
                }
                Zone::Discard => unreachable!("discarding is done by the discard ops"),
            }
            if z == Zone::Deck && moved {
                shuffle_deck(state, rng, owner);
            }
        }
        other => panic!("{other:?} is not interpreted yet"),
    }
}

/// An answer to an Energy choice op.
pub(super) fn apply(
    state: &mut State,
    rng: &mut ChaCha8Rng,
    owner: usize,
    op: Op,
    action: &Action,
) {
    let op = plain(frame(state), op);
    match (op, action) {
        (Op::AttachToEachFromDeck(target, _), Action::ChooseCard(c)) => {
            let slots = target_slots(state, owner, target, |_| true);
            let (_, slot) = slots[frame(state).count as usize];
            attach(state, Zone::Deck, *c, owner, slot);
        }
        // This Pokémon gets nothing; the next one is asked.
        (Op::AttachToEachFromDeck(..), Action::Done) => frame(state).count += 1,
        (Op::AttachFromHand { .. }, Action::ChooseSlot { slot, .. }) => {
            frame(state).target = Some((owner, *slot));
        }
        (Op::AttachFromHand { target, .. }, Action::ChooseCard(c)) => {
            let slot = match (target, frame(state).target) {
                (Target::This, _) => {
                    this_now(state, state.effects.last().expect("an effect is running"))
                }
                (_, Some((_, s))) => s,
                _ => unreachable!("a Pokémon was chosen first"),
            };
            attach_from_hand(state, owner, *c, slot);
            let f = frame(state);
            f.count += 1;
            f.attached = Some((owner, slot));
        }
        (Op::HeldAttachTo(_), Action::ChooseSlot { side, slot }) => {
            let cards = mem::take(&mut frame(state).held);
            let player = side_player(*side, owner);
            for c in cards {
                state.players[player]
                    .slot_mut(*slot)
                    .expect("slot is in play")
                    .energy
                    .push(c);
                push_event(state, public_event(EventKind::Attach, player, Some(c), 0));
            }
        }
        (
            Op::DiscardEnergyFrom(..) | Op::EnergyToHandFrom(..) | Op::AttachFromDiscard { .. },
            Action::ChooseSlot { side, slot },
        ) => frame(state).target = Some((side_player(*side, owner), *slot)),
        // Energy of the attacker itself must go through `discard_attacker_energy` (Nitro Fire
        // Energy); this generic path serves other Pokémon.
        (Op::DiscardEnergyFrom(t, _) | Op::DiscardEnergyFromTimes(t, _), Action::ChooseCard(e)) => {
            let f = state.effects.last().expect("an effect is running");
            let (p, s) = energy_owner(state, f, t).expect("a target was chosen");
            let units = units_of(state, p, s, *e);
            let mon = state.players[p].slot_mut(s).expect("target is in play");
            let pos = mon
                .energy
                .iter()
                .position(|x| x == e)
                .expect("energy is attached");
            mon.energy.remove(pos);
            state.players[p].discard.push(*e);
            push_event(state, public_event(EventKind::Discard, p, Some(*e), 0));
            // Units: one heads of `DiscardEnergyFromTimes` per unit.
            let f = frame(state);
            f.count = f.count.saturating_add(units);
        }
        (Op::EnergyToHandFrom(t, _), Action::ChooseCard(e)) => {
            let f = state.effects.last().expect("an effect is running");
            let (p, s) = energy_owner(state, f, t).expect("a target was chosen");
            let mon = state.players[p].slot_mut(s).expect("target is in play");
            let pos = mon
                .energy
                .iter()
                .position(|x| x == e)
                .expect("energy is attached");
            mon.energy.remove(pos);
            state.players[p].hand.push(*e);
            push_event(state, public_event(EventKind::ToHand, p, Some(*e), 0));
            frame(state).count += 1;
        }
        (Op::DiscardEnergyFromHealed, Action::ChooseCard(e)) => {
            let (p, s) = frame(state).attached.expect("a Pokémon was healed");
            let mon = state.players[p].slot_mut(s).expect("target is in play");
            let pos = mon.energy.iter().position(|x| x == e);
            mon.energy.remove(pos.expect("energy is attached"));
            state.players[p].discard.push(*e);
            push_event(state, public_event(EventKind::Discard, p, Some(*e), 0));
            frame(state).count += 1;
        }
        (Op::AttachToEach { .. }, Action::ChooseSlot { side, slot }) => {
            let chosen = (side_player(*side, owner), *slot);
            let f = frame(state);
            f.target = Some(chosen);
            f.chosen.push(chosen);
        }
        (Op::AttachToEach { zone: z, .. }, Action::ChooseCard(c)) => {
            let (p, s) = frame(state).target.expect("a Pokémon was chosen");
            take(state, owner, z, *c);
            state.players[p]
                .slot_mut(s)
                .expect("target is in play")
                .energy
                .push(*c);
            push_event(state, public_event(EventKind::Attach, p, Some(*c), 0));
            let f = frame(state);
            f.target = None;
            f.count += 1;
            // Once the Active got Energy it stays remembered (`Cond::AttachedToActive`).
            if f.attached != Some((p, Slot::Active)) {
                f.attached = Some((p, s));
            }
        }
        (Op::AttachFromDiscard { .. }, Action::ChooseCard(c)) => {
            let (p, s) = frame(state).target.expect("a target was chosen");
            take(state, owner, Zone::Discard, *c);
            state.players[p]
                .slot_mut(s)
                .expect("target is in play")
                .energy
                .push(*c);
            push_event(state, public_event(EventKind::Attach, p, Some(*c), 0));
            frame(state).count += 1;
        }
        (Op::DiscardEnergyThis { .. }, Action::ChooseCard(e)) => {
            // The attacker's own Energy: Boomerang Energy comes back after the attack. The count
            // is in units.
            let units = units_of(state, owner, Slot::Active, *e);
            discard_attacker_energy(state, owner, *e);
            let f = frame(state);
            f.count = f.count.saturating_add(units);
        }
        (Op::EnergyToHand(_), Action::ChooseCard(e)) => {
            let me = &mut state.players[owner];
            let active = me.active.as_mut().expect("attacker exists");
            let pos = active
                .energy
                .iter()
                .position(|x| x == e)
                .expect("energy is attached");
            active.energy.remove(pos);
            me.hand.push(*e);
            push_event(state, public_event(EventKind::ToHand, owner, Some(*e), 0));
            frame(state).count += 1;
        }
        (Op::MayShuffleEnergyThis(_), Action::Yes) => frame(state).count = 1,
        (Op::MayShuffleEnergyThis(n), Action::ChooseCard(e)) => {
            // The chosen Energy waits in `held`; the last one sends them all into the deck.
            let active = state.players[owner]
                .active
                .as_mut()
                .expect("attacker exists");
            let pos = active
                .energy
                .iter()
                .position(|x| x == e)
                .expect("energy is attached");
            let c = active.energy.remove(pos);
            frame(state).held.push(c);
            // Paid in units: the held cards are counted on the Pokémon they left.
            let held = &state.effects.last().expect("an effect is running").held;
            let units = |&h: &CardId| units_of(state, owner, Slot::Active, h) as usize;
            if held.iter().map(units).sum::<usize>() >= n as usize {
                let held = mem::take(&mut frame(state).held);
                state.players[owner].deck.extend(held);
                shuffle_deck(state, rng, owner);
                next_op(state);
            }
        }
        (Op::MayShuffleEnergyThis(_), Action::Done) => {
            frame(state).stopped = true;
            next_op(state);
        }
        (Op::MoveEnergy { .. }, Action::ChooseSlot { side, slot }) => {
            if frame(state).held.is_empty() {
                // The Pokémon the Energy leaves (the opponent's for Elgyem).
                frame(state).target = Some((side_player(*side, owner), *slot));
            } else {
                let f = frame(state);
                let e = f.held.pop().expect("an Energy is held");
                // The held card is back where it belongs (`State::cards_of`).
                f.held_owner = owner;
                let p = side_player(*side, owner);
                state.players[p]
                    .slot_mut(*slot)
                    .expect("in play")
                    .energy
                    .push(e);
                push_event(state, public_event(EventKind::Attach, p, Some(e), 0));
                next_op(state);
            }
        }
        (Op::MoveEnergy { from, .. }, Action::ChooseCard(e)) => {
            let f = state.effects.last().expect("an effect is running");
            let (p, s) = move_source(state, f, from).expect("a Pokémon was chosen");
            let mon = state.players[p].slot_mut(s).expect("in play");
            let pos = mon
                .energy
                .iter()
                .position(|x| x == e)
                .expect("energy is attached");
            mon.energy.remove(pos);
            let f = frame(state);
            f.held.push(*e);
            f.held_owner = p;
        }
        (
            Op::MoveEnergyAnyToThis(_) | Op::MoveEnergyToActive(_),
            Action::ChooseSlot { slot, .. },
        ) => {
            frame(state).target = Some((owner, *slot));
        }
        (Op::MoveEnergyAnyToThis(_) | Op::MoveEnergyToActive(_), Action::ChooseCard(e)) => {
            let (_, from) = frame(state).target.expect("a Pokémon was chosen");
            let to = move_destination(frame(state), op);
            let mon = state.players[owner].slot_mut(from).expect("in play");
            let pos = mon.energy.iter().position(|x| x == e);
            mon.energy.remove(pos.expect("energy is attached"));
            state.players[owner]
                .slot_mut(to)
                .expect("in play")
                .energy
                .push(*e);
            push_event(state, public_event(EventKind::Attach, owner, Some(*e), 0));
            // The next pair starts with a new Pokémon.
            let f = frame(state);
            f.target = None;
            f.count += 1;
        }
        (Op::MoveEnergyAny(_), Action::ChooseCard(e)) => frame(state).discarded = Some(*e),
        (Op::MoveEnergyAny(_), Action::ChooseSlot { slot, .. }) => {
            let f = frame(state);
            let Some((_, from)) = f.target else {
                // The Pokémon the Energy leaves.
                f.target = Some((owner, *slot));
                return;
            };
            let e = f.discarded.take().expect("an Energy was chosen");
            f.target = None;
            f.count += 1;
            let mon = state.players[owner].slot_mut(from).expect("in play");
            let pos = mon.energy.iter().position(|&x| x == e);
            mon.energy.remove(pos.expect("energy is attached"));
            let to = state.players[owner].slot_mut(*slot).expect("in play");
            to.energy.push(e);
            push_event(state, public_event(EventKind::Attach, owner, Some(e), 0));
        }
        (Op::MoveEnergyToOne { .. }, Action::ChooseSlot { slot, .. }) => {
            frame(state).target = Some((owner, *slot));
        }
        (Op::MoveEnergyToOne { .. }, Action::ChooseCard(e)) => {
            let (_, to) = frame(state).target.expect("a Pokémon was chosen");
            let from = this_slot(frame(state));
            let units = units_of(state, owner, from, *e);
            let mon = state.players[owner].slot_mut(from).expect("in play");
            let pos = mon.energy.iter().position(|x| x == e);
            mon.energy.remove(pos.expect("energy is attached"));
            let dest = state.players[owner].slot_mut(to).expect("in play");
            dest.energy.push(*e);
            push_event(state, public_event(EventKind::Attach, owner, Some(*e), 0));
            // Units, counted on the Pokémon the card left.
            let f = frame(state);
            f.count = f.count.saturating_add(units);
        }
        (Op::HeldAttachToOne { .. }, Action::ChooseSlot { side, slot }) => {
            frame(state).target = Some((side_player(*side, owner), *slot));
        }
        (Op::HeldAttachToOne { .. }, Action::ChooseCard(c)) => {
            let f = frame(state);
            let (player, slot) = f.target.expect("a Pokémon was chosen first");
            let pos = f
                .held
                .iter()
                .position(|h| h == c)
                .expect("the card is held");
            f.held.remove(pos);
            f.count += 1;
            let mon = state.players[player].slot_mut(slot).expect("in play");
            mon.energy.push(*c);
            push_event(state, public_event(EventKind::Attach, player, Some(*c), 0));
        }
        (Op::MoveEnergyThisToNew, Action::ChooseCard(e)) => {
            let f = frame(state);
            let (from, (_, to)) = (this_slot(f), f.attached.expect("a Pokémon was benched"));
            let mon = state.players[owner].slot_mut(from).expect("in play");
            let pos = mon.energy.iter().position(|x| x == e);
            mon.energy.remove(pos.expect("energy is attached"));
            state.players[owner]
                .slot_mut(to)
                .expect("in play")
                .energy
                .push(*e);
            push_event(state, public_event(EventKind::Attach, owner, Some(*e), 0));
            next_op(state);
        }
        (Op::MoveEnergySpreadToBench, Action::ChooseSlot { slot, .. }) => {
            let from = this_slot(frame(state));
            let mon = state.players[owner].slot_mut(from).expect("in play");
            let e = mon.energy.remove(0);
            let to = state.players[owner].slot_mut(*slot).expect("in play");
            to.energy.push(e);
            push_event(state, public_event(EventKind::Attach, owner, Some(e), 0));
        }
        (Op::AttachOppDiscard { .. }, Action::ChooseCard(c)) => frame(state).discarded = Some(*c),
        (Op::AttachOppDiscard { .. }, Action::ChooseSlot { slot, .. }) => {
            // The card leaves THEIR discard pile for their Pokémon (public).
            let c = frame(state)
                .discarded
                .take()
                .expect("a card was chosen first");
            let opp = 1 - owner;
            let discard = &mut state.players[opp].discard;
            let pos = discard.iter().position(|&x| x == c);
            discard.remove(pos.expect("the card is in their discard pile"));
            let mon = state.players[opp].slot_mut(*slot).expect("in play");
            mon.energy.push(c);
            push_event(state, public_event(EventKind::Attach, opp, Some(c), 0));
            frame(state).count += 1;
        }
        (Op::HeldAttachAny { .. }, Action::ChooseCard(c)) => frame(state).discarded = Some(*c),
        (Op::HeldAttachAny { .. }, Action::ChooseSlot { side, slot }) => {
            let f = frame(state);
            let c = f.discarded.take().expect("a card was chosen first");
            let pos = f
                .held
                .iter()
                .position(|&h| h == c)
                .expect("the card is held");
            f.held.remove(pos);
            let player = side_player(*side, owner);
            let mon = state.players[player].slot_mut(*slot).expect("in play");
            mon.energy.push(c);
            push_event(state, public_event(EventKind::Attach, player, Some(c), 0));
            frame(state).count += 1;
        }
        (
            Op::MayDiscardEnergyFromMine(_)
            | Op::MayDiscardEnergyMineUpTo { .. }
            | Op::MayDiscardBenchEnergy { .. },
            Action::ChooseSlot { slot, .. },
        ) => {
            frame(state).target = Some((owner, *slot));
        }
        (Op::MayDiscardBenchEnergy { per, .. }, Action::ChooseCard(e)) => {
            let (_, slot) = frame(state).target.expect("a Pokémon was chosen");
            discard_own_energy(state, owner, slot, *e);
            let f = frame(state);
            f.target = None;
            f.count += 1;
            f.bonus += per;
        }
        (Op::MayDiscardBenchEnergy { .. }, Action::Done) => next_op(state),
        (
            Op::MayDiscardEnergyFromMine(_) | Op::MayDiscardEnergyMineUpTo { .. },
            Action::ChooseCard(e),
        ) => {
            let (_, slot) = frame(state).target.expect("a Pokémon was chosen");
            discard_own_energy(state, owner, slot, *e);
            let f = frame(state);
            f.target = None;
            f.count += 1;
        }
        (Op::OppEnergyToHand(_), Action::ChooseCard(e)) => {
            let units = units_of(state, 1 - owner, Slot::Active, *e);
            let opp = &mut state.players[1 - owner];
            let active = opp.active.as_mut().expect("their Active exists");
            let pos = active.energy.iter().position(|x| x == e);
            active.energy.remove(pos.expect("energy is attached"));
            opp.hand.push(*e);
            let event = public_event(EventKind::ToHand, 1 - owner, Some(*e), 0);
            push_event(state, event);
            // Units, like a discard of N Energy.
            let f = frame(state);
            f.count = f.count.saturating_add(units);
        }
        (Op::MayDiscardEnergyThis { .. }, Action::ChooseCard(e)) => {
            discard_attacker_energy(state, owner, *e);
            frame(state).count += 1;
        }
        (
            Op::MayDiscardEnergyFromMine(_)
            | Op::MayDiscardEnergyMineUpTo { .. }
            | Op::MayDiscardEnergyThis { .. },
            Action::Done,
        ) => {
            let f = frame(state);
            f.times = Some(f.count as u16);
            next_op(state);
        }
        (
            Op::AttachAny {
                zone: z, target, ..
            },
            _,
        ) => match action {
            Action::ChooseCard(c) if target == Target::This => {
                let slot = this_slot(frame(state));
                attach(state, z, *c, owner, slot);
            }
            // The card stays in its zone until a Pokémon is chosen.
            Action::ChooseCard(c) => frame(state).discarded = Some(*c),
            Action::ChooseSlot { side, slot } => {
                let c = frame(state)
                    .discarded
                    .take()
                    .expect("a card was chosen first");
                attach(state, z, c, side_player(*side, owner), *slot);
            }
            Action::Done => next_op(state),
            other => unreachable!("{other:?} is not an option of {op:?}"),
        },
        // The card stays in their hand until they choose their Pokémon.
        (Op::OppAttachFromHand { .. }, Action::ChooseCard(c)) => frame(state).discarded = Some(*c),
        (Op::OppAttachFromHand { .. }, Action::ChooseSlot { side, slot }) => {
            let c = frame(state)
                .discarded
                .take()
                .expect("a card was chosen first");
            attach_from_hand(state, side_player(*side, 1 - owner), c, *slot);
            frame(state).count += 1;
        }
        (_, Action::Done) => next_op(state),
        (_, other) => unreachable!("{other:?} is not an option of {op:?}"),
    }
}

/// (Choices made, most choices) of an Energy choice op.
pub(super) fn prompt(f: &EffectFrame, op: Op) -> (u8, u8) {
    let chosen = |t: Option<(usize, Slot)>| t.is_some() as u8;
    match plain(f, op) {
        // Pokémon of the target done so far; one more may follow.
        Op::AttachToEachFromDeck(..) => (f.count, f.count + 1),
        // A Pokémon first (not for `This`), then the cards.
        Op::AttachFromHand {
            max,
            target: Target::This,
            ..
        } => (f.count, max),
        Op::AttachFromHand { max, .. } => (chosen(f.target) + f.count, max.saturating_add(1)),
        // A Pokémon first, then its energy (only the energy for the opponent's Active).
        Op::DiscardEnergyFrom(Target::OppActive | Target::Attacker, _) => (0, 1),
        Op::DiscardEnergyFrom(..) | Op::EnergyToHandFrom(..) => (chosen(f.target), 2),
        // Cards discarded so far, of the most the coins allow.
        Op::DiscardEnergyFromTimes(..) => (f.count, f.times.unwrap_or(0).min(u8::MAX as u16) as u8),
        Op::AttachFromDiscard { max, .. } => (chosen(f.target) + f.count, max.saturating_add(1)),
        // A Pokémon, then its card, for each target.
        Op::AttachToEach { targets, .. } => (f.chosen.len() as u8 + f.count, 2 * targets),
        // Cards discarded so far; one more may follow.
        Op::MayDiscardEnergyFromMine(_) => (f.count, f.count + 1),
        Op::MayDiscardEnergyMineUpTo { max, .. } => (f.count, max),
        Op::MayDiscardBenchEnergy { max, .. } | Op::MayDiscardEnergyThis { max, .. } => {
            (f.count, max)
        }
        Op::DiscardEnergyThis { count, .. } => (f.count, count),
        Op::MayShuffleEnergyThis(n) if f.count > 0 => (f.held.len() as u8, n),
        // (From,) which Energy, to; `This` has no first step.
        Op::MoveEnergy { from, .. } => {
            let held = !f.held.is_empty() as u8;
            match from {
                Target::This | Target::Attacker | Target::OppActive => (held, 2),
                _ => (chosen(f.target) + held, 3),
            }
        }
        // A card of the zone, then the Pokémon it goes to, per attachment.
        Op::AttachAny {
            max,
            target: Target::This,
            ..
        } => (f.count, max),
        // "Any number" (`u8::MAX`) caps at `u8::MAX`.
        Op::AttachAny { max, .. } => (
            2 * f.count + f.discarded.is_some() as u8,
            max.saturating_mul(2),
        ),
        Op::MoveEnergyAnyToThis(_) | Op::MoveEnergyToActive(_) => (chosen(f.target), 2),
        // The Pokémon, the card, the Pokémon it goes to.
        Op::MoveEnergyAny(_) => (chosen(f.target) + f.discarded.is_some() as u8, 3),
        Op::OppEnergyToHand(n) => (f.count, n),
        // A Pokémon, then up to `n` cards.
        Op::MoveEnergyToOne { n, .. } | Op::HeldAttachToOne { max: n, .. } => {
            (chosen(f.target) + f.count, n.saturating_add(1))
        }
        // A card, then the Pokémon, per attachment.
        Op::AttachOppDiscard { max } | Op::OppAttachFromHand { max, .. } => (
            2 * f.count + f.discarded.is_some() as u8,
            max.saturating_mul(2),
        ),
        _ => (0, 1),
    }
}
