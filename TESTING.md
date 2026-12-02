# Testing

## Layout

- **Unit tests** live next to the code, in `#[cfg(test)]` modules.
- **Rules tests** live in `tests/rules/` and build as a single test binary: `tests/rules/main.rs`
  declares one module per file. The folder is flat, with no subdirectories, because the guard test
  `every_program_names_an_existing_test` reads only that folder. Files are grouped by a name
  prefix:
  - Trainers: `trainer_search`, `trainer_hand`, `trainer_board`, `trainer_deck`, `trainer_energy`,
    and `stadiums`;
  - attacks: `attack_effects`, `attack_copy`, `attack_targets`;
  - Abilities: `abilities`, `ability_deck`, `ability_hand`;
  - Energy: `energy`, `special_energy`;
  - observations: `observe`, `hidden_info`, `determinize`;
  - one file per other mechanic (`retreat`, `knockouts`, `markers`, `coins`, ...).
- **Shared helpers** of the rules tests live in `tests/rules/common.rs` (`use crate::common::{...};`).
  A one-line card lookup is copied into the file that uses it rather than shared.
- **Fuzz tests** live in `tests/fuzz/`, also one binary with `main.rs` as its root. They play few
  games in a debug build (the pre-commit hook) and many in a release build (`seeds(debug, release)`
  in `harness.rs`). The files are `harness.rs` (bots and the game loop), `invariants.rs` (checks
  after every action, among them that every legal action has its own index),
  `coverage.rs` (how many programs ran, and the floor they must reach), `random.rs` (random games
  and random legal decks) and `decks.rs` (the supported decks, in the mirror and against Dragapult).
- **Other integration tests:** `tests/encode.rs` (the fixed action and observation layout, and that
  the action encoding is one-to-one over random games), `tests/replay.rs` (replay recording and the
  hidden-information views), `tests/status.rs` and `tests/cli_play.rs` (the command line).
- **Python tests** live in `python/tests/` and run with pytest against the module built by
  `maturin develop`.

## Adding a test

1. Pick the file of the mechanic in `tests/rules/` (the list above). For a new file, create it there
   and register it in `tests/rules/main.rs` with `mod x;`, in alphabetical order. A file without
   its `mod` line still compiles, but its tests never run.
2. Build the position directly, then play through the API: start from a helper such as
   `trainer_base(turn)` or `blank_state(turn, player)`, set the hands and the board, create the game
   with `Game::from_state(state, seed)` and call `game.step(&action)`.
3. Get cards with `print(set, number)` from `pkm_engine::testing`, so a test names the exact print.
4. Check the legal options of each decision, the cards in every zone afterwards, the event log, that
   the card cannot be played when its condition fails, and the edge cases where the effect does
   nothing (an empty deck, no target).
5. An effect that reveals or looks at hidden cards also needs a hidden-information test: compare
   `game.observe(0)` with `game.observe(1)` for `choices` and `events` (see `tests/rules/hidden_info.rs`).
6. Name the test after what it checks (`boss_orders_gusts_chosen_bench`). A card program refers to
   its test by this name, and `every_program_names_an_existing_test` checks that the name exists in
   a file directly under `tests/rules/`.

Tests use only the public `Game` API and the helpers from `pkm_engine::testing`, never the engine's
internals.

## Useful commands

```bash
cargo test                                       # everything (unit, rules, fuzz, other integration tests)
cargo test --test rules                          # only the rules tests
cargo test --test rules trainer_search::         # one file (the module name is the file name)
cargo test --test rules boss_orders              # tests whose name contains a string
cargo test --release --test fuzz -- --nocapture  # the full fuzz run, with its statistics
cargo test --lib                                 # only the unit tests
uv run --no-sync pytest python/tests -q          # the Python tests (after maturin develop --release)
```
