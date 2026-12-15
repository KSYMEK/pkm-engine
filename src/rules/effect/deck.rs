//! Deck ops: searching and looking at the deck, putting cards on it and milling it.

use std::mem;

use rand::RngExt;
use rand_chacha::ChaCha8Rng;

use super::{
    EffectFrame, choose, choose_or_done, discard_card, distinct, fits, floor, frame, next_op, ops,
    passive, provides, public_event, push_event, put_on_bench, recoverable, reveals, search_floor,
    shuffle, shuffle_deck, take, this_slot, top, top_cards, zone,
};
use crate::actions::Action;
use crate::cards::{CardId, card};
use crate::effects::{Dest, Filter, Op, Passive, Who, Zone};
use crate::state::{EventKind, InPlay, Slot, Source, State, private_event};

/// `SearchTimes` as the `Search` it stands for: up to the frame's `times` cards (none when
/// unset). Any other op stays as it is.
fn plain(f: &EffectFrame, op: Op) -> Op {
    match op {
        Op::SearchTimes { zone, filter, dest } => Op::Search {
            zone,
            filter,
            max: f.times.unwrap_or(0).min(u8::MAX as u16) as u8,
            dest,
            distinct_types: false,
            up_to: true,
        },
        other => other,
    }
}

/// Like `fits`, with the filters that read this Pokémon's Basic Energy (Alcremie's Colorful
/// Confection): a Pokémon card with a type of any Basic Energy card attached to it.
fn fits_here(state: &State, f: &EffectFrame, filter: Filter, c: CardId) -> bool {
    if filter != Filter::OfThisEnergyTypes {
        return fits(filter, c);
    }
    let this = state.players[f.owner].slot(this_slot(state, f));
    let basic = this.into_iter().flat_map(|m| m.energy.iter());
    let basic = basic.filter(|&&e| fits(Filter::BasicEnergy, e));
    let attached: Vec<_> = basic.flat_map(|&e| provides(e).iter().copied()).collect();
    fits(Filter::Pokemon, c) && card(c).types.iter().any(|t| attached.contains(t))
}

/// May this effect put card `c` where `dest` puts it? The Bench and a swap put it into play
/// (`passive::may_enter_play`: Palafin ex only by Zero to Hero).
pub(super) fn may_put(f: &EffectFrame, dest: Dest, c: CardId) -> bool {
    !matches!(dest, Dest::Bench | Dest::OppBench | Dest::SwapThis)
        || passive::may_enter_play(c, Some(f.source))
}

/// `HeldIntoDeck` put no card back: the `ShuffleDeck` right after it does not run, as a deck is
/// not shuffled when 0 cards were shuffled in (rulebook update of February 2026). Not after a
/// search of the deck: its "Then, shuffle your deck" always shuffles.
fn skip_empty_shuffle(state: &mut State) {
    let f = frame(state);
    let (prog, pc) = (ops(&f.source), f.pc as usize);
    let searched = prog[..pc].iter().any(|o| {
        matches!(
            o,
            Op::Search {
                zone: Zone::Deck,
                ..
            }
        )
    });
    if !searched && prog.get(pc + 1) == Some(&Op::ShuffleDeck) {
        f.pc += 1;
    }
}

/// Options of a deck choice op right now.
pub(super) fn options(state: &State, f: &EffectFrame, op: Op) -> Vec<Action> {
    let me = &state.players[f.owner];
    match plain(f, op) {
        // The cards looked at wait in `held`; only the owner decides, and may take none.
        Op::HeldSearch {
            filter, max, dest, ..
        } if f.count < max => {
            let room = dest != Dest::Bench || me.bench.len() < passive::bench_limit(state, f.owner);
            if !room {
                return Vec::new();
            }
            let found = distinct(&f.held, |c| fits(filter, c) && may_put(f, dest, c));
            // The cards looked at are hidden: a named kind may be "not found" (`Done`). Any card
            // has the floor of its source (`floor`: Hassel takes at least 1).
            if filter == Filter::Any {
                choose(found, f.count >= floor(f, 0, max))
            } else {
                choose_or_done(found, !f.held.is_empty())
            }
        }
        Op::Search {
            zone: z,
            filter,
            max,
            dest,
            distinct_types,
            up_to,
        } => {
            let room = dest != Dest::Bench || me.bench.len() < passive::bench_limit(state, f.owner);
            if f.count >= max || !room {
                return Vec::new();
            }
            let new_type = |c: CardId| !f.held.iter().any(|&h| provides(h) == provides(c));
            let found = distinct(zone(state, f.owner, z), |c| {
                fits_here(state, f, filter, c)
                    && recoverable(z, c)
                    && (!distinct_types || new_type(c))
                    && may_put(f, dest, c)
            });
            // A deck search for a named kind may fail (hidden zone). With no "up to" every card it
            // can take is taken. Any other "up to" has `search_floor`.
            if z == Zone::Deck && up_to && filter != Filter::Any {
                choose_or_done(found, !me.deck.is_empty())
            } else if !up_to {
                choose(found, false)
            } else {
                choose(found, f.count >= search_floor(f, filter, max))
            }
        }
        // A Pokémon named like one of the opponent's in play; the deck is hidden, so `Done` stays.
        Op::SearchNamedLikeOpp if f.count == 0 => {
            let opp = &state.players[1 - f.owner];
            let theirs: Vec<&str> = opp
                .active
                .iter()
                .chain(&opp.bench)
                .map(|m| m.top().name.as_str())
                .collect();
            let found = distinct(&me.deck, |c| {
                fits(Filter::Pokemon, c) && theirs.contains(&card(c).name.as_str())
            });
            choose_or_done(found, !me.deck.is_empty())
        }
        Op::SearchEach(filters) => {
            let open = |c| (0..filters.len()).any(|k| !taken(f, k) && fits(filters[k], c));
            let left = (0..filters.len()).any(|k| !taken(f, k));
            choose_or_done(distinct(&me.deck, open), left && !me.deck.is_empty())
        }
        Op::LookTopTakeOne(n) => choose(distinct(top_cards(&me.deck, n), |_| true), false),
        // Any of their face-down Prize cards (the first ones), by position.
        Op::LookOppPrize if f.count == 0 => {
            let down = state.players[1 - f.owner].face_down_prizes();
            (0..down as u8).map(Action::ChooseNumber).collect()
        }
        // The same, from 2 face-down cards on; a lone one turns up without a question (`run`).
        Op::TurnOppPrizeUp if state.players[1 - f.owner].face_down_prizes() > 1 => {
            let down = state.players[1 - f.owner].face_down_prizes();
            (0..down as u8).map(Action::ChooseNumber).collect()
        }
        // The revealed hand card waits in `held`; nothing held, nothing to switch.
        Op::MaySwapHeldWithOppPrize if !f.held.is_empty() => vec![Action::Yes, Action::Done],
        Op::MayPrizeUpBonus(_) if me.face_down_prizes() > 0 => vec![Action::Yes, Action::Done],
        // The last card (or none) is placed without a question (`put_back_rest`).
        Op::HeldBackInOrder(_) if f.held.len() > 1 => choose(distinct(&f.held, |_| true), false),
        Op::HeldOneToHand if f.count == 0 => choose(distinct(&f.held, |_| true), false),
        Op::DiscardedOneToHand if f.count == 0 => {
            let n = f.times.unwrap_or(0) as usize;
            choose(
                distinct(&me.discard[me.discard.len() - n..], |_| true),
                false,
            )
        }
        // The held cards are the opponent's, revealed (public): any Basic that fits their Bench.
        Op::HeldBasicsToOppBench => {
            let opp = 1 - f.owner;
            if state.players[opp].bench.len() >= passive::bench_limit(state, opp) {
                return Vec::new();
            }
            let found = distinct(&f.held, |c| {
                fits(Filter::BasicPokemon, c) && may_put(f, Dest::OppBench, c)
            });
            choose(found, true)
        }
        // The held cards are a Knocked Out Pokémon's, public: asked only when one passes.
        // Milotic: the Knocked Out Pokémon's cards are still in play.
        Op::MayHeldToHand(filter)
            if f.held.iter().any(|&c| fits(filter, c))
                && !passive::in_play_to_hand_locked(state, f.owner) =>
        {
            vec![Action::Yes, Action::Done]
        }
        _ => Vec::new(),
    }
}

/// Has `SearchEach` already taken a card for filter `k`? (`count` is a bit set.)
fn taken(f: &EffectFrame, k: usize) -> bool {
    f.count & (1 << k) != 0
}

/// The one path for turning a Prize card face up: the face-down Prize card of `player` at `pos`
/// (counted among the face-down ones) moves to the front of the face-up ones
/// (`PlayerState::face_up_prizes`) and is public (a Reveal). The other face-down cards keep their
/// order, so a position seen earlier (Searching Eyes) still names the same card.
pub(super) fn turn_prize_up(state: &mut State, player: usize, pos: usize) {
    let p = &mut state.players[player];
    let down = p.face_down_prizes();
    p.prizes[pos..down].rotate_left(1);
    p.prizes_up += 1;
    let c = p.prizes[down - 1];
    push_event(state, public_event(EventKind::Reveal, player, Some(c), 0));
}

/// `TurnOppPrizeUp` with nothing to choose: the opponent's lone face-down Prize card turns up, or
/// none when none is face down. `times` is 1 when a card turned up, else 0 (`RevealRandomOppHand`).
pub(super) fn turn_lone_prize_up(state: &mut State, owner: usize) {
    let up = state.players[1 - owner].face_down_prizes() == 1;
    if up {
        turn_prize_up(state, 1 - owner, 0);
    }
    frame(state).times = Some(up as u16);
}

/// Discards the top card of `player`'s deck (a public Discard event); `None` for an empty deck.
fn discard_top(state: &mut State, player: usize) -> Option<CardId> {
    let c = state.players[player].take_top()?;
    state.players[player].discard.push(c);
    push_event(state, public_event(EventKind::Discard, player, Some(c), 0));
    Some(c)
}

/// The one path for "discard from the opponent's deck": their top card goes to their discard pile
/// (public); `None` for an empty deck. Ferrothorn's Startling Drop: the card discarded from their
/// deck answers by discarding from the attacker's, only in the miller's turn ("during your
/// opponent's turn"; not Flygon's Knock Out mill). Plain discards, so no answer to the answer.
fn mill_opp_top(state: &mut State, owner: usize) -> Option<CardId> {
    let c = discard_top(state, 1 - owner)?;
    if state.current != owner {
        return Some(c);
    }
    let back = passive::card_passives(c).iter().find_map(|p| match p {
        Passive::MillBack(k) => Some(*k),
        _ => None,
    });
    for _ in 0..back.unwrap_or(0) {
        if discard_top(state, owner).is_none() {
            break;
        }
    }
    Some(c)
}

/// A deck op that needs no choice.
pub(super) fn execute(state: &mut State, rng: &mut ChaCha8Rng, owner: usize, op: Op) {
    match op {
        Op::ShuffleDeck => shuffle_deck(state, rng, owner),
        Op::HeldAllToHand => {
            let held = mem::take(&mut frame(state).held);
            state.players[owner].hand.extend(held);
        }
        Op::HeldToDiscard => {
            for c in mem::take(&mut frame(state).held) {
                discard_card(state, owner, c);
            }
        }
        Op::MillOpp(n) => mill_opp(state, owner, n as u16),
        Op::MillOppTimes => {
            let n = frame(state).times.unwrap_or(0);
            mill_opp(state, owner, n);
        }
        Op::DiscardDeckTop => {
            let top = discard_top(state, owner);
            frame(state).discarded = top;
        }
        Op::DiscardTopTimes(n, filter) => {
            let mut matching = 0;
            for _ in 0..n {
                let Some(c) = state.players[owner].take_top() else {
                    break;
                };
                state.players[owner].discard.push(c);
                push_event(state, public_event(EventKind::Discard, owner, Some(c), 0));
                if fits(filter, c) {
                    matching += 1;
                }
            }
            frame(state).times = Some(matching);
        }
        // Mine first, then theirs; only these two cards count for the bonus.
        Op::DiscardTopBothForBonus { filter, per } => {
            let mine = discard_top(state, owner);
            let theirs = mill_opp_top(state, owner);
            let matching = [mine, theirs].into_iter().flatten();
            let n = matching.filter(|&c| fits(filter, c)).count() as u16;
            frame(state).bonus += per * n;
        }
        Op::DiscardDeckBottom => {
            if !state.players[owner].deck.is_empty() {
                let c = state.players[owner].take_from_deck(0);
                discard_card(state, owner, c);
            }
        }
        Op::LookTop(n) => {
            let looked = state.players[owner].take_top_n(n as usize);
            // Only the owner sees the cards looked at.
            for &c in &looked {
                push_event(state, private_event(owner, c));
            }
            frame(state).held.extend(looked);
        }
        Op::LookBottom(n) => {
            let looked = state.players[owner].take_bottom_n(n as usize);
            for &c in &looked {
                push_event(state, private_event(owner, c));
            }
            frame(state).held.extend(looked);
        }
        // The Pokémon found go back (shuffled in), the other cards to the discard pile.
        Op::RevealBottomTimes { n, filter } => {
            let looked = state.players[owner].take_bottom_n(n as usize);
            for &c in &looked {
                push_event(state, public_event(EventKind::Reveal, owner, Some(c), 0));
            }
            let matching = looked.iter().filter(|&&c| fits(filter, c)).count();
            frame(state).times = Some(matching as u16);
            let (back, rest): (Vec<CardId>, Vec<CardId>) =
                looked.into_iter().partition(|&c| fits(Filter::Pokemon, c));
            if !back.is_empty() {
                state.players[owner].deck.extend(back);
                shuffle_deck(state, rng, owner);
            }
            for c in rest {
                discard_card(state, owner, c);
            }
        }
        Op::HeldToDeckBottom => {
            let mut held = mem::take(&mut frame(state).held);
            shuffle(rng, &mut held);
            state.players[owner].deck.splice(0..0, held);
        }
        Op::HeldIntoDeck => {
            let held = mem::take(&mut frame(state).held);
            if held.is_empty() {
                skip_empty_shuffle(state);
            } else {
                state.players[owner].deck.extend(held);
                state.players[owner].forget_top();
            }
        }
        Op::HeldToDeckTop => {
            // Pick order: the last card picked ends on top (the deck's last card).
            for c in mem::take(&mut frame(state).held) {
                state.players[owner].put_known_on_top(c);
                push_event(state, private_event(owner, c));
            }
        }
        Op::PrizesToDeckAndBack => {
            let me = &mut state.players[owner];
            let mut prizes = mem::take(&mut me.prizes);
            let n = prizes.len();
            shuffle(rng, &mut prizes);
            me.deck.splice(0..0, prizes);
            // The new Prize cards are the top of the deck, face down: nobody sees them.
            let top = me.deck.len() - n;
            me.prizes = me.deck.split_off(top);
            // A face-up card that went into the deck is a deck card like any other.
            me.prizes_up = 0;
            me.forget_top();
            push_event(state, public_event(EventKind::Shuffle, owner, None, 0));
        }
        Op::RevealOppTop(n) => {
            let opp = 1 - owner;
            let looked = state.players[opp].take_top_n(n as usize);
            for &c in &looked {
                push_event(state, public_event(EventKind::Reveal, opp, Some(c), 0));
            }
            let f = frame(state);
            f.held.extend(looked);
            f.held_owner = opp;
        }
        Op::RevealTopTimes { n, filter } => {
            let looked = state.players[owner].take_top_n(n as usize);
            for &c in &looked {
                push_event(state, public_event(EventKind::Reveal, owner, Some(c), 0));
            }
            // The cards passing the filter are discarded; the others go back and are shuffled.
            let mut times = 0;
            let mut back = false;
            for c in looked {
                if fits(filter, c) {
                    times += 1;
                    discard_card(state, owner, c);
                } else {
                    state.players[owner].deck.push(c);
                    back = true;
                }
            }
            frame(state).times = Some(times);
            // No card went back: no shuffle (rulebook update of February 2026).
            if back {
                shuffle_deck(state, rng, owner);
            }
        }
        Op::LookOppTop(n) => {
            let opp = 1 - owner;
            let looked = state.players[opp].take_top_n(n as usize);
            // Only the owner sees the cards looked at.
            for &c in &looked {
                push_event(state, private_event(owner, c));
            }
            let f = frame(state);
            f.held.extend(looked);
            f.held_owner = opp;
        }
        Op::HeldIntoOppDeck => {
            let opp = 1 - owner;
            let f = frame(state);
            let held = mem::take(&mut f.held);
            f.held_owner = owner;
            // No card goes back: no shuffle (rulebook update of February 2026).
            if !held.is_empty() {
                state.players[opp].deck.extend(held);
                shuffle_deck(state, rng, opp);
            }
        }
        Op::DiscardIntoDeck(filter) => {
            let me = &mut state.players[owner];
            let mut moved = false;
            for c in mem::take(&mut me.discard) {
                if fits(filter, c) && recoverable(Zone::Discard, c) {
                    me.deck.push(c);
                    moved = true;
                } else {
                    me.discard.push(c);
                }
            }
            if moved {
                shuffle_deck(state, rng, owner);
            }
        }
        other => panic!("{other:?} is not interpreted yet"),
    }
}

/// The top `n` cards of the opponent's deck go to their discard pile (fewer when it runs out).
fn mill_opp(state: &mut State, owner: usize, n: u16) {
    for _ in 0..n {
        if mill_opp_top(state, owner).is_none() {
            break;
        }
    }
}

/// The held card `c` goes back on `who`'s deck, below the cards this op already put back (the
/// first one put back is the top card). The owner knows the order of their own deck; the
/// opponent's deck top is unknown to them again.
fn put_back(state: &mut State, who: Who, c: CardId) {
    let f = frame(state);
    let (owner, placed) = (f.owner, f.count as usize);
    f.count += 1;
    if f.held.is_empty() {
        f.held_owner = owner;
    }
    match who {
        Who::Me => {
            let me = &mut state.players[owner];
            me.deck.insert(me.deck.len() - placed, c);
            me.known_top = me.known_top.saturating_add(1);
            push_event(state, private_event(owner, c));
        }
        Who::Opp => {
            let opp = &mut state.players[1 - owner];
            opp.deck.insert(opp.deck.len() - placed, c);
            opp.forget_top();
        }
        Who::Both => unreachable!("held cards go back on one deck"),
    }
}

/// `HeldBackInOrder` with at most one card left: it goes back without a question.
pub(super) fn put_back_rest(state: &mut State, who: Who) {
    for c in mem::take(&mut frame(state).held) {
        put_back(state, who, c);
    }
}

/// An answer to a deck choice op.
pub(super) fn apply(
    state: &mut State,
    rng: &mut ChaCha8Rng,
    owner: usize,
    source: Source,
    op: Op,
    action: &Action,
) {
    // `SearchTimes` takes cards like `Search` does; only its `max` (read by `options`) differs.
    let op = plain(frame(state), op);
    match (op, action) {
        (Op::Search { zone: z, dest, .. }, Action::ChooseCard(c)) => {
            take(state, owner, z, *c);
            if reveals(&source) {
                push_event(state, public_event(EventKind::Reveal, owner, Some(*c), 0));
            }
            match dest {
                Dest::Hand => {
                    state.players[owner].hand.push(*c);
                    // A card from the public discard pile is public.
                    if z == Zone::Discard {
                        push_event(state, public_event(EventKind::ToHand, owner, Some(*c), 0));
                    }
                }
                Dest::Bench => {
                    // Only a card played from the hand can trigger an Ability. A Pokémon that
                    // survived its Risky Ruins counters is the "new Benched Pokémon".
                    if put_on_bench(state, owner, InPlay::new(*c, state.turn)) {
                        let last = state.players[owner].bench.len() - 1;
                        frame(state).attached = Some((owner, Slot::Bench(last as u8)));
                    }
                }
                Dest::Held => frame(state).held.push(*c),
                Dest::SwapThis => {
                    let slot = this_slot(state, top(state));
                    let me = &mut state.players[owner];
                    let mon = me.slot_mut(slot).expect("this Pokémon is in play");
                    let old = mem::replace(mon.cards.last_mut().expect("never empty"), *c);
                    me.deck.push(old);
                    // The new card is on the board now, so both players see it.
                    if !reveals(&source) {
                        push_event(state, public_event(EventKind::Reveal, owner, Some(*c), 0));
                    }
                }
                Dest::AttachThis => unreachable!("only HeldSearch attaches to this Pokémon"),
                Dest::Discard | Dest::DeckBottom | Dest::OppBench | Dest::DeckShuffle => {
                    unreachable!("Search never discards, shuffles in or benches for the opponent")
                }
            }
            frame(state).count += 1;
        }
        (Op::SearchNamedLikeOpp, Action::ChooseCard(c)) => {
            take(state, owner, Zone::Deck, *c);
            if reveals(&source) {
                push_event(state, public_event(EventKind::Reveal, owner, Some(*c), 0));
            }
            state.players[owner].hand.push(*c);
            frame(state).count += 1;
        }
        (Op::SearchEach(filters), Action::ChooseCard(c)) => {
            take(state, owner, Zone::Deck, *c);
            if reveals(&source) {
                push_event(state, public_event(EventKind::Reveal, owner, Some(*c), 0));
            }
            state.players[owner].hand.push(*c);
            let f = frame(state);
            let k = (0..filters.len())
                .find(|&k| !taken(f, k) && fits(filters[k], *c))
                .expect("the card was an option");
            f.count |= 1 << k;
        }
        (Op::HeldSearch { dest, .. }, Action::ChooseCard(c)) => {
            let f = frame(state);
            let pos = f.held.iter().position(|&x| x == *c).expect("card is held");
            f.held.remove(pos);
            f.count += 1;
            let slot = this_slot(state, top(state));
            match dest {
                Dest::Hand => {
                    state.players[owner].hand.push(*c);
                    if reveals(&source) {
                        push_event(state, public_event(EventKind::Reveal, owner, Some(*c), 0));
                    }
                }
                Dest::AttachThis => {
                    let mon = state.players[owner].slot_mut(slot).expect("in play");
                    mon.energy.push(*c);
                    push_event(state, public_event(EventKind::Attach, owner, Some(*c), 0));
                }
                Dest::Bench => {
                    put_on_bench(state, owner, InPlay::new(*c, state.turn));
                }
                Dest::Discard => discard_card(state, owner, *c),
                _ => unreachable!(
                    "HeldSearch puts cards in the hand, on the Bench, on this Pokémon or in the discard pile"
                ),
            }
        }
        (Op::HeldBackInOrder(who), Action::ChooseCard(c)) => {
            let f = frame(state);
            let pos = f.held.iter().position(|&x| x == *c).expect("card is held");
            let card = f.held.remove(pos);
            put_back(state, who, card);
        }
        (Op::HeldBasicsToOppBench, Action::ChooseCard(c)) => {
            let f = frame(state);
            let pos = f.held.iter().position(|&x| x == *c).expect("card is held");
            f.held.remove(pos);
            let opp = 1 - owner;
            put_on_bench(state, opp, InPlay::new(*c, state.turn));
        }
        (Op::HeldOneToHand, Action::ChooseCard(c)) => {
            let f = frame(state);
            let pos = f.held.iter().position(|&x| x == *c).expect("card is held");
            f.held.remove(pos);
            f.count += 1;
            state.players[owner].hand.push(*c);
            // Revealed held cards (Crispin): which one goes to the hand is public.
            if reveals(&source) {
                push_event(state, public_event(EventKind::ToHand, owner, Some(*c), 0));
            }
        }
        // From the discard pile, a public zone: the card is shown.
        (Op::DiscardedOneToHand, Action::ChooseCard(c)) => {
            frame(state).count += 1;
            let me = &mut state.players[owner];
            let pos = me.discard.iter().rposition(|x| x == c).expect("discarded");
            me.discard.remove(pos);
            me.hand.push(*c);
            push_event(state, public_event(EventKind::ToHand, owner, Some(*c), 0));
        }
        (Op::LookTopTakeOne(n), Action::ChooseCard(c)) => {
            let mut looked = state.players[owner].take_top_n(n as usize);
            let deck = &mut state.players[owner].deck;
            let pos = looked.iter().position(|x| x == c).expect("card is on top");
            let taken = looked.remove(pos);
            // The rest goes to the bottom (index 0).
            for (i, rest) in looked.into_iter().enumerate() {
                deck.insert(i, rest);
            }
            state.players[owner].hand.push(taken);
            next_op(state);
        }
        (Op::MayHeldToHand(filter), Action::Yes) => {
            let held = mem::take(&mut frame(state).held);
            let (found, rest): (Vec<CardId>, Vec<CardId>) =
                held.into_iter().partition(|&c| fits(filter, c));
            frame(state).held = rest;
            for c in found {
                state.players[owner].hand.push(c);
                push_event(state, public_event(EventKind::ToHand, owner, Some(c), 0));
            }
            next_op(state);
        }
        // Their newest face-up Prize card goes into their hand, the held card face up in its place.
        (Op::MaySwapHeldWithOppPrize, Action::Yes) => {
            let opp = 1 - owner;
            let f = frame(state);
            let held = f.held.pop().expect("the revealed card is held");
            f.held_owner = owner;
            let p = &mut state.players[opp];
            let at = p.face_down_prizes();
            let prize = mem::replace(&mut p.prizes[at], held);
            p.hand.push(prize);
            push_event(state, public_event(EventKind::ToHand, opp, Some(prize), 0));
            next_op(state);
        }
        // Already revealed: back into their hand with no event.
        (Op::MaySwapHeldWithOppPrize, Action::Done) => {
            let f = frame(state);
            let held = mem::take(&mut f.held);
            f.held_owner = owner;
            state.players[1 - owner].hand.extend(held);
            next_op(state);
        }
        // A random one of the owner's own face-down Prize cards: no card shows a player those, so
        // they can't tell them apart. A replay may force the card (`State::forced_picks`; a card
        // that is not face down falls back to the RNG).
        (Op::MayPrizeUpBonus(more), Action::Yes) => {
            let p = &state.players[owner];
            let down = p.face_down_prizes();
            let forced = state.forced_picks.pop_front();
            let pos = forced
                .and_then(|c| p.prizes[..down].iter().position(|&x| x == c))
                .unwrap_or_else(|| rng.random_range(0..down));
            turn_prize_up(state, owner, pos);
            frame(state).bonus += more;
            next_op(state);
        }
        (Op::TurnOppPrizeUp, Action::ChooseNumber(i)) => {
            turn_prize_up(state, 1 - owner, *i as usize);
            frame(state).times = Some(1);
            next_op(state);
        }
        (Op::LookOppPrize, Action::ChooseNumber(i)) => {
            // Only the owner sees the card, and its position + 1; it stays in its place.
            let seen = state.players[1 - owner].prizes[*i as usize];
            let mut e = private_event(owner, seen);
            e.value = *i as i16 + 1;
            push_event(state, e);
            next_op(state);
        }
        (_, Action::Done) => next_op(state),
        (_, other) => unreachable!("{other:?} is not an option of {op:?}"),
    }
}

/// (Choices made, most choices) of a deck choice op.
pub(super) fn prompt(f: &EffectFrame, op: Op) -> (u8, u8) {
    match plain(f, op) {
        Op::Search { max: n, .. } => (f.count, n),
        Op::SearchEach(filters) => (f.count.count_ones() as u8, filters.len() as u8),
        _ => (0, 1),
    }
}
