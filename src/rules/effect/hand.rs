//! Hand ops: drawing, discarding from the hand and moving cards between the hand and the deck.

use std::mem;

use rand::RngExt;
use rand_chacha::ChaCha8Rng;

use super::deck::may_put;
use super::{
    EffectFrame, choose, choose_or_done, count, discard_card, distinct, draw_cards, fits,
    flip_coin, floor, frame, holds, next_op, passive, players, private_event, public_event,
    push_event, put_on_bench, remove_from_hand, shuffle, shuffle_deck,
};
use crate::actions::{Action, MAX_NUMBER};
use crate::cards::{CardId, card, find_by_name};
use crate::effects::{Cond, Dest, Filter, Op};
use crate::state::{EventKind, InPlay, Source, State};

/// How many cards the owner draws to hold `hand` (0 when they hold that many already).
fn missing_cards(state: &State, owner: usize, hand: u8) -> u8 {
    (hand as usize).saturating_sub(state.players[owner].hand.len()) as u8
}

/// The cards of `player`'s hand, ascending by id (the order of the hand stays hidden).
fn sorted_hand(state: &State, player: usize) -> Vec<CardId> {
    let mut hand = state.players[player].hand.clone();
    hand.sort();
    hand
}

/// Takes a uniformly random card (by position) out of `player`'s hand, from the game RNG. A replay
/// can force the card (`State::forced_picks`); if it is not in the hand, the pick falls back to the
/// RNG (the replay notices the divergence through public state).
fn random_from_hand(state: &mut State, rng: &mut ChaCha8Rng, player: usize) -> Option<CardId> {
    if let Some(forced) = state.forced_picks.pop_front()
        && let Some(pos) = state.players[player].hand.iter().position(|&c| c == forced)
    {
        return Some(state.players[player].hand.remove(pos));
    }
    let hand = &mut state.players[player].hand;
    if hand.is_empty() {
        return None;
    }
    Some(hand.remove(rng.random_range(0..hand.len())))
}

/// The owner's whole hand goes to their discard pile, a public Discard each.
fn discard_hand(state: &mut State, owner: usize) {
    for c in mem::take(&mut state.players[owner].hand) {
        state.players[owner].discard.push(c);
        push_event(state, public_event(EventKind::Discard, owner, Some(c), 0));
    }
}

/// Options of a hand choice op right now.
pub(super) fn options(state: &State, f: &EffectFrame, op: Op) -> Vec<Action> {
    let me = &state.players[f.owner];
    match op {
        Op::DiscardUpTo { max, min, filter } if f.count < max => choose(
            distinct(&me.hand, |c| fits(filter, c)),
            f.count >= floor(f, min, max),
        ),
        // Any number of cards passing the filter (a type once with `distinct_types`). `Done` is
        // always there: an empty answer is a decision too, so it tells the opponent nothing.
        Op::RevealFromHand {
            filter,
            distinct_types,
        } if !me.hand.is_empty() => {
            let new_type = |c: CardId| !f.held.iter().any(|&h| card(h).types == card(c).types);
            let found = distinct(&me.hand, |c| {
                fits(filter, c) && (!distinct_types || new_type(c))
            });
            choose_or_done(found, true)
        }
        Op::DiscardFromHand { count, filter } if f.count < count => {
            choose(distinct(&me.hand, |c| fits(filter, c)), false)
        }
        // "Up to" (Perrin): a Trainer puts at least one card in. Then `Done` stays open (alone if
        // no other card passes) while the hidden hand is not empty.
        Op::HandIntoDeckUpTo { max, filter } if f.count < max => {
            let found = distinct(&me.hand, |c| fits(filter, c));
            if f.count < floor(f, 0, max) {
                choose(found, false)
            } else {
                choose_or_done(found, !me.hand.is_empty())
            }
        }
        // Tyme: the owner names a Pokémon of their hand; once it is face down (`held`), the
        // opponent guesses its HP in tens (`chooser`), from 10 to 600 whatever the name.
        // `Game::determinize` deals it again for them (`face_down`).
        Op::TymeGuess if f.held.is_empty() => {
            choose(distinct(&me.hand, |c| fits(Filter::Pokemon, c)), false)
        }
        Op::TymeGuess => (1..=MAX_NUMBER).map(Action::ChooseNumber).collect(),
        // Nothing to discard: nothing is asked.
        Op::MayDiscardHandForBonus(_) if !me.hand.is_empty() => vec![Action::Yes, Action::Done],
        Op::HandToDeckTop | Op::HandToDeckBottomOne | Op::SwitchHandWithTop if f.count == 0 => {
            choose(distinct(&me.hand, |_| true), false)
        }
        // The opponent picks from their OWN hand; the decision is theirs (`chooser`).
        Op::OppDiscards(n) if f.count < n => {
            choose(distinct(&state.players[1 - f.owner].hand, |_| true), false)
        }
        Op::OppHandToDeck(n) if f.count < n => {
            choose(distinct(&state.players[1 - f.owner].hand, |_| true), false)
        }
        Op::OppDiscardsDownTo(k) if state.players[1 - f.owner].hand.len() > k as usize => {
            choose(distinct(&state.players[1 - f.owner].hand, |_| true), false)
        }
        Op::DiscardDownTo(k) if me.hand.len() > k as usize => {
            choose(distinct(&me.hand, |_| true), false)
        }
        // The hand was revealed (public), so the candidates leak nothing.
        // A Pokémon for their Bench needs room there.
        Op::FromOppHand {
            dest: Dest::OppBench,
            ..
        } if state.players[1 - f.owner].bench.len() >= passive::bench_limit(state, 1 - f.owner) => {
            Vec::new()
        }
        Op::FromOppHand {
            max,
            min,
            filter,
            dest,
        } if f.count < max => choose(
            distinct(&state.players[1 - f.owner].hand, |c| {
                fits(filter, c) && may_put(f, dest, c)
            }),
            f.count >= floor(f, min, max),
        ),
        Op::DrawUntil { hand, may: true } if f.count == 0 => {
            if missing_cards(state, f.owner, hand) > 0 {
                vec![Action::Yes, Action::Done]
            } else {
                Vec::new()
            }
        }
        _ => Vec::new(),
    }
}

/// A hand op that needs no choice.
pub(super) fn execute(state: &mut State, rng: &mut ChaCha8Rng, owner: usize, op: Op) {
    match op {
        Op::ShuffleHandIntoDeck(who) => {
            for p in players(who, owner) {
                // An empty hand puts no card in: no shuffle (rulebook update of February 2026).
                let pl = &mut state.players[p];
                if !pl.hand.is_empty() {
                    pl.deck.append(&mut pl.hand);
                    shuffle_deck(state, rng, p);
                }
            }
        }
        Op::Draw(who, n) => {
            for p in players(who, owner) {
                draw_cards(state, p, n);
            }
        }
        Op::DrawKeepTrainer {
            n,
            stadium,
            to_deck,
        } => {
            let drew = n > 0 && !state.players[owner].deck.is_empty();
            draw_cards(state, owner, n);
            let f = frame(state);
            let (source, used) = (f.source, f.by_attack);
            let Source::Trainer(played) = source else {
                panic!("only a Trainer keeps itself");
            };
            // An attack that uses the card's effect did not play it: it keeps nothing.
            let named = !used && holds(state, owner, &source, Cond::StadiumNamed(stadium));
            let pos = state.players[owner]
                .discard
                .iter()
                .rposition(|&c| c == played);
            if let (true, true, Some(pos)) = (drew, named, pos) {
                state.players[owner].discard.remove(pos);
                if to_deck {
                    state.players[owner].deck.push(played);
                    shuffle_deck(state, rng, owner);
                } else {
                    state.players[owner].hand.push(played);
                    let event = public_event(EventKind::ToHand, owner, Some(played), 0);
                    push_event(state, event);
                }
            }
        }
        Op::HandToDeckBottomRedraw => {
            let opp = 1 - owner;
            let mut hand = mem::take(&mut state.players[opp].hand);
            let n = hand.len().min(u8::MAX as usize) as u8;
            if hand.is_empty() {
                frame(state).stopped = true;
            } else {
                shuffle(rng, &mut hand);
                state.players[opp].deck.splice(0..0, hand);
                push_event(state, public_event(EventKind::Shuffle, opp, None, 0));
                draw_cards(state, opp, n);
            }
        }
        Op::DiscardHandAtEnd(n) => state.flags.discard_hand_at_end = Some(n),
        Op::DrawEach { me, opp } => {
            draw_cards(state, owner, me);
            draw_cards(state, 1 - owner, opp);
        }
        Op::DrawPer(c) => {
            let source = frame(state).source;
            let n = count(state, owner, &source, c);
            draw_cards(state, owner, n.min(u8::MAX as u16) as u8);
        }
        Op::DrawTimes(n) => {
            let times = frame(state).times.unwrap_or(0);
            draw_cards(state, owner, (n as u16 * times).min(u8::MAX as u16) as u8);
        }
        Op::RevealHand(who) => {
            for p in players(who, owner) {
                for c in sorted_hand(state, p) {
                    push_event(state, public_event(EventKind::Reveal, p, Some(c), 0));
                }
            }
        }
        Op::RandomToDeckTimes => {
            let times = frame(state).times.unwrap_or(0).min(u8::MAX as u16) as u8;
            execute(state, rng, owner, Op::RandomToDeck(times));
        }
        // Meant to follow `RevealHand(Opp)`: the hand is already public, so these show nothing new.
        Op::OppHandDiscardAll(filter) => {
            let opp = 1 - owner;
            for c in state.players[opp].hand.clone() {
                if fits(filter, c) {
                    remove_from_hand(state, opp, c);
                    discard_card(state, opp, c);
                }
            }
        }
        Op::DiscardRandom(n) => {
            for _ in 0..n {
                let Some(c) = random_from_hand(state, rng, 1 - owner) else {
                    break;
                };
                discard_card(state, 1 - owner, c);
            }
        }
        Op::DiscardRandomDownTo(k) => {
            while state.players[1 - owner].hand.len() > k as usize {
                let c = random_from_hand(state, rng, 1 - owner).expect("the hand is not empty");
                discard_card(state, 1 - owner, c);
            }
        }
        // Public; the card waits in `held` (still theirs) for the next op, unless `TurnOppPrizeUp`
        // turned no Prize card up (`times` 0): then there is nothing to switch it with.
        Op::RevealRandomOppHand => {
            let opp = 1 - owner;
            if let Some(c) = random_from_hand(state, rng, opp) {
                push_event(state, public_event(EventKind::Reveal, opp, Some(c), 0));
                if frame(state).times == Some(0) {
                    state.players[opp].hand.push(c);
                } else {
                    let f = frame(state);
                    f.held.push(c);
                    f.held_owner = opp;
                }
            }
        }
        Op::RandomToDeck(n) => {
            let opp = 1 - owner;
            let mut moved = false;
            for _ in 0..n {
                let Some(c) = random_from_hand(state, rng, opp) else {
                    break;
                };
                push_event(state, public_event(EventKind::Reveal, opp, Some(c), 0));
                state.players[opp].deck.push(c);
                moved = true;
            }
            if moved {
                shuffle_deck(state, rng, opp);
            }
        }
        Op::DrawPrizeBonus {
            count,
            prizes,
            bonus,
        } => {
            let exact = state.players[owner].prizes.len() == prizes as usize;
            draw_cards(state, owner, if exact { bonus } else { count });
        }
        Op::DrawUntil { hand, .. } => {
            let n = missing_cards(state, owner, hand);
            if n > 0 {
                draw_cards(state, owner, n);
            }
        }
        Op::DrawUntilCount(c) => {
            let source = frame(state).source;
            let hand = count(state, owner, &source, c).min(u8::MAX as u16) as u8;
            let n = missing_cards(state, owner, hand);
            if n > 0 {
                draw_cards(state, owner, n);
            }
        }
        Op::DiscardHand => discard_hand(state, owner),
        Op::HandToDeckBottom(who) => {
            for p in players(who, owner) {
                let mut hand = mem::take(&mut state.players[p].hand);
                if hand.is_empty() {
                    frame(state).stopped = true;
                    continue;
                }
                shuffle(rng, &mut hand);
                state.players[p].deck.splice(0..0, hand);
                push_event(state, public_event(EventKind::Shuffle, p, None, 0));
            }
        }
        Op::HandsBottomThenCoinDraw => {
            let mut any = false;
            for p in [owner, 1 - owner] {
                let mut hand = mem::take(&mut state.players[p].hand);
                if !hand.is_empty() {
                    any = true;
                    shuffle(rng, &mut hand);
                    state.players[p].deck.splice(0..0, hand);
                    push_event(state, public_event(EventKind::Shuffle, p, None, 0));
                }
            }
            if any {
                for p in [owner, 1 - owner] {
                    let heads = flip_coin(state, rng, p);
                    draw_cards(state, p, if heads { 6 } else { 3 });
                }
            }
        }
        Op::DiscardOtherCopy => {
            let Source::Trainer(played) = frame(state).source else {
                panic!("only a Trainer has copies");
            };
            let me = &mut state.players[owner];
            let pos = me
                .hand
                .iter()
                .position(|&h| card(h).name == card(played).name);
            if let Some(pos) = pos {
                let other = me.hand.remove(pos);
                me.discard.push(other);
                let event = public_event(EventKind::PlayTrainer, owner, Some(other), 0);
                push_event(state, event);
            }
        }
        other => panic!("{other:?} is not interpreted yet"),
    }
}

/// `RevealFromHand` is over: the revealed cards go back to the hand and the frame's `times` is
/// their number.
pub(super) fn finish_reveal(state: &mut State) {
    let f = frame(state);
    let owner = f.owner;
    let revealed = mem::take(&mut f.held);
    f.times = Some(revealed.len() as u16);
    state.players[owner].hand.extend(revealed);
}

/// An answer to a hand choice op.
pub(super) fn apply(
    state: &mut State,
    rng: &mut ChaCha8Rng,
    owner: usize,
    op: Op,
    action: &Action,
) {
    match (op, action) {
        (Op::DiscardFromHand { .. } | Op::DiscardUpTo { .. }, Action::ChooseCard(c)) => {
            remove_from_hand(state, owner, *c);
            state.players[owner].discard.push(*c);
            push_event(state, public_event(EventKind::Discard, owner, Some(*c), 0));
            frame(state).count += 1;
        }
        (Op::RevealFromHand { .. }, Action::ChooseCard(c)) => {
            // Public; the card waits in `held` until the op ends (it can't be chosen twice).
            remove_from_hand(state, owner, *c);
            push_event(state, public_event(EventKind::Reveal, owner, Some(*c), 0));
            frame(state).held.push(*c);
        }
        (Op::RevealFromHand { .. }, Action::Done) => {
            finish_reveal(state);
            next_op(state);
        }
        // Revealed, then into the deck (under it, so a known top stays known; a shuffle follows).
        (Op::HandIntoDeckUpTo { .. }, Action::ChooseCard(c)) => {
            remove_from_hand(state, owner, *c);
            push_event(state, public_event(EventKind::Reveal, owner, Some(*c), 0));
            state.players[owner].deck.insert(0, *c);
            frame(state).count += 1;
        }
        // Face down: only the name is told, as the first card with that name.
        (Op::TymeGuess, Action::ChooseCard(c)) => {
            remove_from_hand(state, owner, *c);
            let named = find_by_name(&card(*c).name).expect("the card's own name");
            push_event(
                state,
                public_event(EventKind::Reveal, owner, Some(named), 0),
            );
            frame(state).held.push(*c);
        }
        (Op::TymeGuess, Action::ChooseNumber(tens)) => {
            let c = frame(state).held.pop().expect("a Pokémon is face down");
            push_event(state, public_event(EventKind::Reveal, owner, Some(c), 0));
            let right = card(c).hp == *tens as u16 * 10;
            draw_cards(state, if right { 1 - owner } else { owner }, 4);
            state.players[owner].hand.push(c);
            push_event(state, public_event(EventKind::ToHand, owner, Some(c), 0));
            next_op(state);
        }
        (Op::OppDiscards(_) | Op::OppDiscardsDownTo(_), Action::ChooseCard(c)) => {
            remove_from_hand(state, 1 - owner, *c);
            discard_card(state, 1 - owner, *c);
            frame(state).count += 1;
        }
        // Into their deck, no event; the shuffle after the last card hides which cards went.
        (Op::OppHandToDeck(n), Action::ChooseCard(c)) => {
            let opp = 1 - owner;
            remove_from_hand(state, opp, *c);
            state.players[opp].deck.push(*c);
            let f = frame(state);
            f.count += 1;
            if f.count >= n || state.players[opp].hand.is_empty() {
                shuffle_deck(state, rng, opp);
            }
        }
        (Op::DiscardDownTo(_), Action::ChooseCard(c)) => {
            remove_from_hand(state, owner, *c);
            discard_card(state, owner, *c);
            frame(state).count += 1;
        }
        (Op::FromOppHand { dest, .. }, Action::ChooseCard(c)) => {
            let opp = 1 - owner;
            remove_from_hand(state, opp, *c);
            match dest {
                Dest::Discard => discard_card(state, opp, *c),
                // Public already (the hand was revealed): no event.
                Dest::DeckBottom => state.players[opp].deck.insert(0, *c),
                Dest::OppBench => {
                    put_on_bench(state, opp, InPlay::new(*c, state.turn));
                }
                Dest::DeckShuffle => {
                    state.players[opp].deck.push(*c);
                    shuffle_deck(state, rng, opp);
                }
                _ => unreachable!(
                    "FromOppHand discards, goes into or under the deck or onto the Bench"
                ),
            }
            frame(state).count += 1;
        }
        (Op::HandToDeckTop, Action::ChooseCard(c)) => {
            remove_from_hand(state, owner, *c);
            // The last card of the deck is its top.
            state.players[owner].put_known_on_top(*c);
            push_event(state, private_event(owner, *c));
            frame(state).count += 1;
        }
        // The old top card goes to the hand, the chosen card on top; both only the owner sees.
        (Op::SwitchHandWithTop, Action::ChooseCard(c)) => {
            remove_from_hand(state, owner, *c);
            let me = &mut state.players[owner];
            let top = me.take_top().expect("the Ability needs a deck");
            me.hand.push(top);
            me.put_known_on_top(*c);
            push_event(state, private_event(owner, top));
            push_event(state, private_event(owner, *c));
            frame(state).count += 1;
        }
        (Op::HandToDeckBottomOne, Action::ChooseCard(c)) => {
            remove_from_hand(state, owner, *c);
            // The first card of the deck is its bottom.
            state.players[owner].deck.insert(0, *c);
            push_event(state, private_event(owner, *c));
            frame(state).count += 1;
        }
        (Op::MayDiscardHandForBonus(more), Action::Yes) => {
            discard_hand(state, owner);
            frame(state).bonus += more;
            next_op(state);
        }
        (Op::DrawUntil { hand, .. }, Action::Yes) => {
            let n = missing_cards(state, owner, hand);
            draw_cards(state, owner, n);
            next_op(state);
        }
        (Op::DiscardUpTo { .. } | Op::HandIntoDeckUpTo { .. }, Action::Done) => {
            let f = frame(state);
            f.times = Some(f.count as u16);
            next_op(state);
        }
        (_, Action::Done) => next_op(state),
        (_, other) => unreachable!("{other:?} is not an option of {op:?}"),
    }
}

/// (Choices made, most choices) of a hand choice op.
pub(super) fn prompt(state: &State, f: &EffectFrame, op: Op) -> (u8, u8) {
    match op {
        Op::DiscardFromHand { count: n, .. }
        | Op::DiscardUpTo { max: n, .. }
        | Op::HandIntoDeckUpTo { max: n, .. } => (f.count, n),
        Op::OppDiscards(n) | Op::OppHandToDeck(n) => (f.count, n),
        Op::FromOppHand { max, .. } => (f.count, max),
        // Cards discarded so far; the cards still above the target follow.
        Op::OppDiscardsDownTo(k) => {
            let over = state.players[1 - f.owner]
                .hand
                .len()
                .saturating_sub(k as usize);
            (f.count, f.count + over as u8)
        }
        Op::DiscardDownTo(k) => {
            let over = state.players[f.owner].hand.len().saturating_sub(k as usize);
            (f.count, f.count + over as u8)
        }
        _ => (0, 1),
    }
}
