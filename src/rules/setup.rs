//! Setup phase: turn order, opening hands, mulligans, active and bench, prizes.

use rand_chacha::ChaCha8Rng;

use super::passive::{card_passives, may_enter_play};
use super::{MAX_BENCH, OPENING_HAND, PRIZE_COUNT, shuffle};
use crate::actions::Action;
use crate::cards::{CardId, card};
use crate::effects::Passive;
use crate::state::{
    Decision, EventKind, InPlay, Pending, State, TurnStep, public_event, push_event,
};

/// May `c` start as the Active Pokémon: a Basic Pokémon, or one with Cinderace's Explosiveness
/// (put face down). It is offered only next to a Basic: the mulligan check needs a real Basic.
// ponytail: the Ability is optional, so a hand with only Cinderace may start with it or mulligan;
// the mulligan loop in `deal` runs before any decision, so that choice would need a rework of it.
fn can_start(c: CardId) -> bool {
    is_basic(c) || card_passives(c).contains(&Passive::StartActiveFromHand)
}

/// A Basic Pokémon that may be put into play at setup (`passive::may_enter_play`); a hand without
/// one is a mulligan.
fn is_basic(c: CardId) -> bool {
    card(c).is_basic_pokemon() && may_enter_play(c, None)
}

/// One `ChooseCard` per distinct Pokémon in hand passing `ok` (duplicates do not multiply actions).
fn in_hand(state: &State, player: usize, ok: fn(CardId) -> bool) -> Vec<Action> {
    let mut seen: Vec<CardId> = Vec::new();
    for &c in &state.players[player].hand {
        if ok(c) && !seen.contains(&c) {
            seen.push(c);
        }
    }
    seen.into_iter().map(Action::ChooseCard).collect()
}

pub(super) fn legal_actions(state: &State, player: usize, decision: Decision) -> Vec<Action> {
    match decision {
        Decision::ChooseTurnOrder => vec![Action::GoFirst, Action::GoSecond],
        Decision::MulliganDraw { max } => (0..=max).map(Action::ChooseNumber).collect(),
        Decision::SetupActive => in_hand(state, player, can_start),
        Decision::SetupBench => {
            let mut out = Vec::new();
            if state.players[player].bench.len() < MAX_BENCH {
                out.extend(in_hand(state, player, is_basic));
            }
            out.push(Action::Done);
            out
        }
        _ => Vec::new(),
    }
}

pub(super) fn draw(state: &mut State, player: usize, n: usize) {
    let p = &mut state.players[player];
    for _ in 0..n {
        if let Some(c) = p.take_top() {
            p.hand.push(c);
        }
    }
}

fn has_basic(state: &State, player: usize) -> bool {
    state.players[player].hand.iter().any(|&c| is_basic(c))
}

pub(super) fn remove_from_hand(state: &mut State, player: usize, c: CardId) {
    let hand = &mut state.players[player].hand;
    let pos = hand.iter().position(|&x| x == c).expect("card is in hand");
    hand.remove(pos);
}

fn push(state: &mut State, player: usize, decision: Decision) {
    state.pending.push(Pending { player, decision });
}

/// Opening hands, mulligan loop, then the setup decision stack.
fn deal(state: &mut State, rng: &mut ChaCha8Rng) {
    for p in 0..2 {
        draw(state, p, OPENING_HAND);
    }
    while !has_basic(state, 0) || !has_basic(state, 1) {
        for p in 0..2 {
            if has_basic(state, p) {
                continue;
            }
            let pl = &mut state.players[p];
            pl.mulligans = pl.mulligans.saturating_add(1);
            pl.deck.append(&mut pl.hand);
            shuffle(rng, &mut pl.deck);
            pl.forget_top();
            draw(state, p, OPENING_HAND);
        }
    }
    let first = state.first_player;
    let second = 1 - first;
    // Shared mulligan rounds cancel out: only the difference gives the opponent extra cards.
    let (m_first, m_second) = (
        state.players[first].mulligans,
        state.players[second].mulligans,
    );
    let bonus_player = if m_first > m_second { second } else { first };
    // Never more than the deck holds: the bonus draw is a ChooseNumber, and the layout ends at 60.
    let max = m_first
        .abs_diff(m_second)
        .min(state.players[bonus_player].deck.len() as u8);
    if max > 0 {
        push(state, bonus_player, Decision::MulliganDraw { max });
    }
    push(state, second, Decision::SetupBench);
    push(state, second, Decision::SetupActive);
    push(state, first, Decision::SetupBench);
    push(state, first, Decision::SetupActive);
}

/// The decision is already popped from the stack.
pub(super) fn apply(
    state: &mut State,
    rng: &mut ChaCha8Rng,
    player: usize,
    decision: Decision,
    action: &Action,
) {
    match (decision, action) {
        (Decision::ChooseTurnOrder, Action::GoFirst) => {
            state.first_player = player;
            deal(state, rng);
        }
        (Decision::ChooseTurnOrder, Action::GoSecond) => {
            state.first_player = 1 - player;
            deal(state, rng);
        }
        (Decision::MulliganDraw { .. }, Action::ChooseNumber(n)) => {
            let n = (*n as usize).min(state.players[player].deck.len());
            draw(state, player, n);
            if n > 0 {
                push(state, player, Decision::SetupBench);
            }
        }
        (Decision::SetupActive, Action::ChooseCard(c)) => {
            remove_from_hand(state, player, *c);
            state.players[player].active = Some(InPlay::new(*c, 0));
        }
        (Decision::SetupBench, Action::ChooseCard(c)) => {
            remove_from_hand(state, player, *c);
            state.players[player].bench.push(InPlay::new(*c, 0));
            // Setup placements are face-down: only their owner may see them.
            let mut event = public_event(EventKind::Bench, player, Some(*c), 0);
            event.private_to = Some(player as u8);
            push_event(state, event);
            if state.players[player].bench.len() < MAX_BENCH {
                push(state, player, Decision::SetupBench);
            }
        }
        _ => {} // Done, or an answer that legal_actions never offers.
    }
}

/// Called when turn 0 has no open decisions: deal prizes, start the first turn.
pub(super) fn finish(state: &mut State) {
    for p in &mut state.players {
        // Prizes imposed during setup (`Game::set_hidden`) are kept; the rest is dealt.
        for _ in 0..PRIZE_COUNT.saturating_sub(p.prizes.len()) {
            if let Some(c) = p.take_top() {
                p.prizes.push(c);
            }
        }
    }
    state.current = 1 - state.first_player;
    state.step = TurnStep::StartNextTurn;
}
