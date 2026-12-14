//! pkm-engine: paper Pokémon TCG rules engine.
pub mod actions;
pub mod cards;
pub mod deck;
pub mod effects;
pub mod encode;
pub mod game;
pub mod observe;
#[cfg(feature = "python")]
mod python;
pub mod replay;
mod rules;
pub mod sim;
pub mod state;
mod templates;
pub mod testing;
pub mod vec_env;

pub use game::Game;
pub use rules::{
    MAX_ACTIONS_PER_TURN, MAX_BENCH, MAX_BENCH_SLOTS, MAX_TURNS, OPENING_HAND, PRIZE_COUNT,
    bench_limit, condition_immune, deck_search_owner, knocked_out, max_hp, tool_limit,
};
