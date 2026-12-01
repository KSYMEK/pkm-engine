//! Evolution ops: evolving from the deck and Rare Candy.

use super::{
    EffectFrame, candy_slots, choose, choose_or_done, counted, distinct, evolve, evolves_onto,
    frame, next_op, remove_from_hand, slot_actions, take, target_slots, this_slot,
};
use crate::actions::Action;
use crate::effects::{Op, Target, Zone};
use crate::state::{Slot, State};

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
        // A deck card that evolves from one of the Pokémon (the hidden deck: `Done` always), then
        // (held) the Pokémon it evolves.
        Op::EvolveFromDeck(t) => match f.held.first() {
            None => {
                let mons = counted(state, f.owner, f.source, t);
                let found = distinct(&me.deck, |c| mons.iter().any(|(_, m)| evolves_onto(c, m)));
                choose_or_done(found, !me.deck.is_empty())
            }
            Some(&c) => slot_actions(target_slots(state, f.owner, t, |m| evolves_onto(c, m))),
        },
        Op::EvolveEachFromDeck => match me.bench.get(f.count as usize) {
            Some(mon) => choose_or_done(
                distinct(&me.deck, |c| evolves_onto(c, mon)),
                !me.deck.is_empty(),
            ),
            None => Vec::new(),
        },
        _ => Vec::new(),
    }
}

/// An answer to an evolve choice op.
pub(super) fn apply(state: &mut State, owner: usize, op: Op, action: &Action) {
    match (op, action) {
        (Op::RareCandy, Action::ChooseCard(c)) => {
            remove_from_hand(state, owner, *c);
            frame(state).held.push(*c);
        }
        (Op::EvolveFromDeck(Target::This), Action::ChooseCard(c)) => {
            take(state, owner, Zone::Deck, *c);
            let slot = this_slot(frame(state));
            next_op(state);
            evolve(state, owner, slot, *c, false);
        }
        (Op::EvolveFromDeck(_), Action::ChooseCard(c)) => {
            take(state, owner, Zone::Deck, *c);
            frame(state).held.push(*c);
        }
        (Op::RareCandy | Op::EvolveFromDeck(_), Action::ChooseSlot { slot, .. }) => {
            let c = frame(state).held.pop().expect("a card is held");
            // The frame moves on first: an offered Ability (Psychic Draw after Rare Candy) goes
            // on top of it, like a copied attack.
            next_op(state);
            evolve(state, owner, *slot, c, op == Op::RareCandy);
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
        Op::RareCandy | Op::EvolveFromDeck(Target::MyAny) => (f.held.len() as u8, 2),
        // The Benched Pokémon searched for so far.
        Op::EvolveEachFromDeck => (f.count, state.players[f.owner].bench.len() as u8),
        _ => (0, 1),
    }
}
