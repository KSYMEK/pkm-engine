//! Fuzz: plays many seeded games (random, attacking and building bots, fixed meta decks and
//! random legal decks) and checks the state and observation invariants after every step.
//! Scale: `seeds(debug, release)` plays few games in the debug build (pre-commit) and many in
//! release (`cargo test --release --test fuzz -- --nocapture` prints the stats).

mod coverage;
mod decks;
mod harness;
mod invariants;
mod random;
