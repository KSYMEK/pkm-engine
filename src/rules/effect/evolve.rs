//! Evolution ops: evolving from the deck and Rare Candy.

use super::{
    EffectFrame, candy_slots, choose, choose_or_done, counted, distinct,
    end_conditions_on_stage_change, evolve, evolved_fits, evolves_onto, fits, frame, next_op,
    passive, reachable, remove_from_hand, side_player, slot_actions, take, target_slots, this_slot,
    top,
};
use crate::actions::{Action, Side};
use crate::cards::{CardId, basics_of};
use crate::effects::{Op, Target, Zone};
use crate::state::{EventKind, Slot, State, public_event, push_event};

/// Does the owner have a Basic Pokémon that may evolve now (`Cond::MyBasicMayEvolve`)? Reads only
/// the board, never the hidden deck.
pub(super) fn basic_may_evolve(state: &State, owner: usize) -> bool {
    state.turn > 2
        && !target_slots(state, owner, Target::MyBasic, |m| {
            m.turn_played < state.turn
        })
        .is_empty()
}

/// The owner's Basic Pokémon the deck card `c` may evolve now, by the normal evolution rules:
/// not on the owner's first turn, and not a Pokémon put into play this turn (Grand Tree).
fn evolve_slots(state: &State, owner: usize, c: CardId) -> Vec<(Side, Slot)> {
    // Grand Tree prints its own restriction: Eevee's Ability does not lift it.
    if state.turn <= 2 {
        return Vec::new();
    }
    target_slots(state, owner, Target::MyBasic, |m| {
        evolves_onto(c, m) && passive::evolve_by_printed_rules(state, m, c)
    })
}

/// The owner's Pokémon the deck card `c` evolves from, except one that already evolved this turn
/// (Salvatore lifts only the "put into play this turn" limit, not "once per turn").
fn salvatore_slots(state: &State, owner: usize, c: CardId) -> Vec<(Side, Slot)> {
    target_slots(state, owner, Target::MyAny, |m| {
        evolves_onto(c, m) && !(m.cards.len() > 1 && m.turn_played == state.turn)
    })
}

/// Does the deck card `c` evolve this Basic Pokémon, skipping its Stage 1 (Pidove)? No turn or
/// first-turn limit, like Salvatore.
fn skip_stage(state: &State, f: &EffectFrame, c: CardId) -> bool {
    let me = &state.players[f.owner];
    me.slot(this_slot(state, f)).is_some_and(|mon| {
        passive::plays_as_basic(mon)
            && basics_of(c) == Some(mon.top().name.as_str())
            && passive::may_enter_play(c, None)
    })
}

/// The Pokémon of `t` the deck card `c` evolves, except the one the previous `EvolveFromDeck` of
/// this effect just evolved (`attached`): "up to 2 different Pokémon" never picks one twice.
fn unevolved(state: &State, f: &EffectFrame, t: Target, c: CardId) -> Vec<(Side, Slot)> {
    let slots = target_slots(state, f.owner, t, |m| evolves_onto(c, m));
    let not_last =
        |&(side, slot): &(Side, Slot)| f.attached != Some((side_player(side, f.owner), slot));
    slots.into_iter().filter(not_last).collect()
}

/// Options of an evolve choice op right now.
pub(super) fn options(state: &State, f: &EffectFrame, op: Op) -> Vec<Action> {
    let me = &state.players[f.owner];
    match op {
        // A Stage 2 in the hand with a Basic to go on, then (held) that Basic.
        Op::RareCandy => match f.held.first() {
            None => choose(
                distinct(&me.hand, |c| !candy_slots(state, f.owner, c).is_empty()),
                false,
            ),
            Some(&c) => slot_actions(candy_slots(state, f.owner, c)),
        },
        // Grand Tree: like `EvolveFromDeck`, for the Basic Pokémon that may evolve now.
        Op::EvolveFromDeck(Target::MyBasic) => match f.held.first() {
            None => {
                let found = distinct(&me.deck, |c| !evolve_slots(state, f.owner, c).is_empty());
                choose_or_done(found, !me.deck.is_empty())
            }
            Some(&c) => slot_actions(evolve_slots(state, f.owner, c)),
        },
        // A deck card that evolves from one of the Pokémon (the hidden deck: `Done` always), then
        // (held) the Pokémon it evolves.
        Op::EvolveFromDeck(Target::This) => match f.held.first() {
            None => {
                let mons = counted(state, f.owner, f.source, Target::This);
                let found = distinct(&me.deck, |c| mons.iter().any(|(_, m)| evolves_onto(c, m)));
                choose_or_done(found, !me.deck.is_empty())
            }
            Some(&c) => slot_actions(target_slots(state, f.owner, Target::This, |m| {
                evolves_onto(c, m)
            })),
        },
        Op::EvolveFromDeck(t) => match f.held.first() {
            None => {
                let found = distinct(&me.deck, |c| !unevolved(state, f, t, c).is_empty());
                choose_or_done(found, !me.deck.is_empty())
            }
            Some(&c) => slot_actions(unevolved(state, f, t, c)),
        },
        // Salvatore: any of the owner's Pokémon, the deck card must pass the filter.
        Op::EvolveFromDeckWith(filter) => match f.held.first() {
            None => {
                let any = |c| fits(filter, c) && !salvatore_slots(state, f.owner, c).is_empty();
                choose_or_done(distinct(&me.deck, any), !me.deck.is_empty())
            }
            Some(&c) => slot_actions(salvatore_slots(state, f.owner, c)),
        },
        // Pidove: a deck card passing the filter that evolves this Pokémon through its Stage 1.
        Op::EvolveThisSkipFromDeck(filter) => {
            let any = |c| fits(filter, c) && skip_stage(state, f, c);
            choose_or_done(distinct(&me.deck, any), !me.deck.is_empty())
        }
        // Archeops: an evolved Pokémon of the target that the effect reaches.
        Op::DevolveChosenToHand(target) => {
            let slots = target_slots(state, f.owner, target, |m| m.cards.len() > 1);
            let open = |&(side, _): &(Side, Slot)| {
                !passive::in_play_to_hand_locked(state, side_player(side, f.owner))
            };
            slot_actions(reachable(
                state,
                f,
                slots.into_iter().filter(open).collect(),
            ))
        }
        // The Pokémon `EvolveFromDeck(MyBasic)` just evolved (`attached`), once more.
        Op::EvolveAgainFromDeck => match f.attached.and_then(|(p, s)| state.players[p].slot(s)) {
            Some(mon) => choose_or_done(
                distinct(&me.deck, |c| evolves_onto(c, mon)),
                !me.deck.is_empty(),
            ),
            None => Vec::new(),
        },
        // An evolved Pokémon of the filter, then how many cards to take off it.
        Op::Devolve(_) if passive::in_play_to_hand_locked(state, f.owner) => Vec::new(),
        Op::Devolve(filter) => match f.target {
            None => slot_actions(target_slots(state, f.owner, Target::MyAny, |m| {
                evolved_fits(state, filter, m)
            })),
            Some((p, s)) => {
                let cards = state.players[p].slot(s).map_or(0, |m| m.cards.len());
                (1..cards as u8).map(Action::ChooseNumber).collect()
            }
        },
        Op::EvolveEachFromDeck => match me.bench.get(f.count as usize) {
            Some(mon) => choose_or_done(
                distinct(&me.deck, |c| evolves_onto(c, mon)),
                !me.deck.is_empty(),
            ),
            None => Vec::new(),
        },
        // Phantump: a card of the hand that evolves from this Pokémon and may be played from the
        // hand (Potent Glare).
        Op::EvolveThisFromHand => {
            let Some(mon) = me.slot(this_slot(state, f)) else {
                return Vec::new();
            };
            let playable = |c| evolves_onto(c, mon) && !passive::hand_locked(state, f.owner, c);
            choose(distinct(&me.hand, playable), false)
        }
        _ => Vec::new(),
    }
}

/// An evolve op that needs no choice: each evolved Pokémon of the target the effect reaches loses
/// its top card into its owner's hand (a public ToHand). Like `Op::Devolve`: damage, Energy and
/// Tool stay, conditions end, and too much damage Knocks it Out after the effect.
pub(super) fn execute(state: &mut State, owner: usize, op: Op) {
    let Op::DevolveToHand(target) = op else {
        panic!("{op:?} is not interpreted yet")
    };
    let f = state.effects.last().expect("an effect is running");
    let evolved = target_slots(state, owner, target, |m| m.cards.len() > 1);
    for (side, slot) in reachable(state, f, evolved) {
        top_to_hand(state, side_player(side, owner), slot);
    }
}

/// The evolved Pokémon at (`p`, `slot`) loses its top card into `p`'s hand (a public ToHand), for
/// `DevolveToHand` and `DevolveChosenToHand`. Like `Op::Devolve`: damage, Energy and Tool stay,
/// the conditions end through the one stage-change path, and a different top card has unused
/// Abilities.
fn top_to_hand(state: &mut State, p: usize, slot: Slot) {
    // Milotic: the card stays.
    if passive::in_play_to_hand_locked(state, p) {
        return;
    }
    let mon = state.players[p].slot_mut(slot).expect("in play");
    let top = mon.cards.pop().expect("an evolved Pokémon");
    mon.ability_used_turn = [0; 2];
    end_conditions_on_stage_change(state, p, slot, true);
    state.players[p].hand.push(top);
    push_event(state, public_event(EventKind::ToHand, p, Some(top), 0));
}

/// An answer to an evolve choice op.
pub(super) fn apply(state: &mut State, owner: usize, op: Op, action: &Action) {
    match (op, action) {
        (Op::RareCandy, Action::ChooseCard(c)) => {
            remove_from_hand(state, owner, *c);
            frame(state).held.push(*c);
        }
        // Played from the hand: "evolve from the hand" effects apply (Darkest Impulse).
        (Op::EvolveThisFromHand, Action::ChooseCard(c)) => {
            remove_from_hand(state, owner, *c);
            let slot = this_slot(state, top(state));
            next_op(state);
            evolve(state, owner, slot, *c, true);
        }
        (Op::EvolveFromDeck(Target::This), Action::ChooseCard(c)) => {
            take(state, owner, Zone::Deck, *c);
            let slot = this_slot(state, top(state));
            next_op(state);
            evolve(state, owner, slot, *c, false);
        }
        (Op::EvolveFromDeck(_) | Op::EvolveFromDeckWith(_), Action::ChooseCard(c)) => {
            take(state, owner, Zone::Deck, *c);
            frame(state).held.push(*c);
        }
        (
            Op::RareCandy | Op::EvolveFromDeck(_) | Op::EvolveFromDeckWith(_),
            Action::ChooseSlot { slot, .. },
        ) => {
            let c = frame(state).held.pop().expect("a card is held");
            // `EvolveAgainFromDeck` goes onto this Pokémon next.
            if matches!(
                op,
                Op::EvolveFromDeck(Target::MyBasic | Target::MyAnyOfType(_))
            ) {
                frame(state).attached = Some((owner, *slot));
            }
            // The frame moves on first: an offered Ability (Psychic Draw after Rare Candy) goes
            // on top of it, like a copied attack.
            next_op(state);
            evolve(state, owner, *slot, c, op == Op::RareCandy);
        }
        (Op::EvolveThisSkipFromDeck(_), Action::ChooseCard(c)) => {
            take(state, owner, Zone::Deck, *c);
            let slot = this_slot(state, top(state));
            next_op(state);
            evolve(state, owner, slot, *c, false);
        }
        (Op::DevolveChosenToHand(_), Action::ChooseSlot { side, slot }) => {
            top_to_hand(state, side_player(*side, owner), *slot);
            next_op(state);
        }
        (Op::EvolveAgainFromDeck, Action::ChooseCard(c)) => {
            take(state, owner, Zone::Deck, *c);
            let (_, slot) = frame(state).attached.expect("a Pokémon evolved");
            next_op(state);
            evolve(state, owner, slot, *c, false);
        }
        (Op::Devolve(_), Action::ChooseSlot { slot, .. }) => {
            frame(state).target = Some((owner, *slot));
        }
        (Op::Devolve(_), Action::ChooseNumber(n)) => {
            let (_, slot) = frame(state).target.expect("a Pokémon was chosen");
            let turn = state.turn;
            let mon = state.players[owner].slot_mut(slot).expect("in play");
            let removed = mon.cards.split_off(mon.cards.len() - *n as usize);
            // Like an evolved Pokémon: it can't evolve again this turn.
            mon.turn_played = turn;
            // A different top card: its Abilities have not been used yet this turn.
            mon.ability_used_turn = [0; 2];
            end_conditions_on_stage_change(state, owner, slot, true);
            for c in removed {
                state.players[owner].hand.push(c);
                push_event(state, public_event(EventKind::ToHand, owner, Some(c), 0));
            }
            next_op(state);
        }
        (Op::EvolveEachFromDeck, Action::ChooseCard(c)) => {
            take(state, owner, Zone::Deck, *c);
            let i = frame(state).count;
            frame(state).count += 1;
            evolve(state, owner, Slot::Bench(i), *c, false);
        }
        // This Benched Pokémon does not evolve; the next one is asked.
        (Op::EvolveEachFromDeck, Action::Done) => frame(state).count += 1,
        (_, Action::Done) => next_op(state),
        (_, other) => unreachable!("{other:?} is not an option of {op:?}"),
    }
}

/// Choices this step took so far, and the most it takes, for an evolve op.
pub(super) fn prompt(state: &State, f: &EffectFrame, op: Op) -> (u8, u8) {
    match op {
        // A card, then (held) its Pokémon; `This` has no second step.
        Op::RareCandy
        | Op::EvolveFromDeckWith(_)
        | Op::EvolveFromDeck(Target::MyAny | Target::MyBasic | Target::MyAnyOfType(_)) => {
            (f.held.len() as u8, 2)
        }
        // The Pokémon, then the number of cards.
        Op::Devolve(_) => (f.target.is_some() as u8, 2),
        // The Benched Pokémon searched for so far.
        Op::EvolveEachFromDeck => (f.count, state.players[f.owner].bench.len() as u8),
        _ => (0, 1),
    }
}
