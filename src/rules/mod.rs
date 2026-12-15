//! Game rules. The `pub(crate)` functions below are the only entry points.

mod attack;
mod bench;
mod checkup;
mod damage;
mod effect;
mod energy;
mod knockout;
mod marker;
mod passive;
mod setup;
mod turn;

use rand::RngExt;
use rand_chacha::ChaCha8Rng;

use crate::actions::Action;
use crate::cards::CardId;
use crate::state::{Decision, State, TurnStep};
use checkup::pokemon_checkup;
use knockout::resolve_knockouts;
use turn::start_turn;

pub use attack::attack_blockers;
pub(crate) use attack::attack_list;
pub use bench::MAX_BENCH_SLOTS;
pub(crate) use effect::program;
pub use effect::{deck_search_owner, effect_prompt, face_down, shown_hidden};
pub(crate) use energy::{card_units, changes_units};
pub(crate) use marker::column as marker_column;
pub(crate) use passive::{absent, fits_mon};
pub use passive::{bench_limit, condition_immune, knocked_out, max_hp, tool_limit};

pub const MAX_BENCH: usize = 5;
pub const PRIZE_COUNT: usize = 6;
pub const OPENING_HAND: usize = 7;
pub const MAX_TURNS: u16 = 200;
pub const MAX_ACTIONS_PER_TURN: u16 = 500;

/// Fisher-Yates shuffle through the game RNG.
pub(crate) fn shuffle(rng: &mut ChaCha8Rng, cards: &mut [CardId]) {
    for i in (1..cards.len()).rev() {
        let j = rng.random_range(0..=i);
        cards.swap(i, j);
    }
}

pub(crate) fn legal_actions(state: &State) -> Vec<Action> {
    match state.pending.last() {
        Some(p) => match p.decision {
            Decision::ChooseTurnOrder
            | Decision::MulliganDraw { .. }
            | Decision::SetupActive
            | Decision::SetupBench => setup::legal_actions(state, p.player, p.decision),
            Decision::RetreatPayment { .. } => turn::payment_actions(state),
            Decision::PromoteActive => knockout::promote_actions(state, p.player),
            Decision::Effect => effect::legal_actions(state, p.player),
        },
        None => turn::legal_actions(state),
    }
}

/// `action` is already validated against `legal_actions`.
pub(crate) fn apply(state: &mut State, rng: &mut ChaCha8Rng, action: &Action) {
    apply_action(state, rng, action);
    passive::recover_immune(state);
    energy::sweep(state);
}

fn apply_action(state: &mut State, rng: &mut ChaCha8Rng, action: &Action) {
    if let Some(p) = state.pending.pop() {
        match p.decision {
            Decision::ChooseTurnOrder
            | Decision::MulliganDraw { .. }
            | Decision::SetupActive
            | Decision::SetupBench => setup::apply(state, rng, p.player, p.decision, action),
            Decision::RetreatPayment { remaining, to } => {
                turn::apply_payment(state, remaining, to, action)
            }
            Decision::PromoteActive => knockout::apply_promote(state, p.player, action),
            Decision::Effect => effect::apply(state, rng, action),
        }
    } else {
        turn::apply(state, rng, action);
    }
}

/// Runs automatic steps until the next decision.
pub(crate) fn advance(state: &mut State, rng: &mut ChaCha8Rng) {
    advance_steps(state, rng);
    // Frame work done here (a Handheld Fan move) may leave an Energy where it can't stay.
    energy::sweep(state);
}

fn advance_steps(state: &mut State, rng: &mut ChaCha8Rng) {
    loop {
        // Once every Knock Out reaction is over: the Prize cards and the win check.
        knockout::settle(state, rng);
        if state.is_over() || !state.pending.is_empty() {
            return;
        }
        if !state.effects.is_empty() {
            // A frame paused for another decision resumes here.
            effect::run(state, rng);
            continue;
        }
        if bench::any_above_normal(state) {
            // The Bench limit dropped (a Tera Pokémon left play): discard down to it.
            bench::enforce_bench_limits(state, state.current);
            if !state.effects.is_empty() {
                continue;
            }
        }
        // Rotom ex's Multi Adapter went away: discard Tools down to the limit.
        if effect::discard_extra_tools(state) {
            continue;
        }
        // The last step of a Knock Out, after the Bench and Tool limits: the promotions.
        if knockout::promote(state) {
            continue;
        }
        // No frame or decision is open: the frame or action that moved a Pokémon is over.
        if turn::offer_on_move(state) {
            continue;
        }
        if state.turn == 0 && state.step == TurnStep::Main {
            setup::finish(state);
            continue;
        }
        match state.step {
            TurnStep::StartNextTurn => start_turn(state),
            TurnStep::Checkup => {
                // End of the turn, before Pokémon Checkup: each Powerglass may ask its owner.
                if effect::end_of_turn_tool(state, rng) {
                    continue;
                }
                marker::knock_out_at_end(state);
                turn::close_turn(state);
                energy::end_of_turn(state);
                pokemon_checkup(state, rng);
                resolve_knockouts(state);
                state.step = TurnStep::StartNextTurn;
            }
            // After an attack (`attack::end_attack`): Festival Lead's second attack decision only
            // if `attack_again` holds now (the attacker may be Knocked Out, its Ability off, ...).
            TurnStep::Main if state.flags.attacks > 0 && !attack::attack_again(state) => {
                state.step = TurnStep::Checkup;
            }
            TurnStep::Main => return,
        }
    }
}
