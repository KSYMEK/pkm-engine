# Contributing to pkm-engine

Thank you for helping. Most of the work left is card effects: about two thirds of the legal
Standard cards play today, and `cargo run --release -- status` lists the missing texts, the ones
that unlock the most cards first. Bug reports about rules are just as welcome.

## Getting started

- **Rust:** install [rustup](https://rustup.rs/). The repository's `rust-toolchain.toml` picks the
  exact compiler version and installs `rustfmt` and `clippy` with it, so plain `cargo` commands
  work.
- **Python** (only for the bindings, the browser play page and the Python tests): install
  [uv](https://docs.astral.sh/uv/), then from the repository root:

  ```bash
  uv venv
  uv pip install maturin numpy pytest
  uv run --no-sync maturin develop --release
  ```

- **Check that everything works:** `cargo test`, then `uv run --no-sync pytest python/tests -q`.
- New to Rust? The code keeps to plain structs, enums and `match`, so
  [The Rust Programming Language](https://doc.rust-lang.org/book/) up to the chapter on enums and
  pattern matching covers most of what you will read here.

## How to contribute

### The card guide, with or without an AI assistant

The guide [`docs/implementing-cards.md`](docs/implementing-cards.md) walks through adding a card effect:
finding the missing text, writing the program, adding an operation when none fits, and testing
it. If you work with an AI coding assistant, give it that guide, this file and
[TESTING.md](TESTING.md) before you start, and read what it writes as you would read your own
code: the rules below still apply, and the tests must check the card's real behaviour.

### Pull requests

1. Fork pkm-engine on GitHub and clone your fork.
2. Create a branch for one change: `git checkout -b add-<card-name>`.
3. Make the change together with its tests (see [TESTING.md](TESTING.md)).
4. Run the [code quality checks](#code-quality-checks).
5. Commit, push the branch to your fork and open a pull request against `main`. Say which cards or
   rules it covers and how you tested them.

## Adding a card effect

Every card text maps to a program, a short list of operations in the file of the card's kind in
`src/effects/` (Trainers, Stadiums, Tools, Special Energy, Abilities or attacks). Find the text with
`status`, copy it exactly from `data/cards.json`, and compose the program from the existing
operations; add a new operation in `src/rules/effect/` only when no combination expresses the text.
Texts that share a shape and differ only in numbers or types get one template in `src/templates/`
instead of one entry each. Each program names the test in `tests/rules/` that plays it through the
public `Game` API, and a guard test fails when that test does not exist. The full procedure, with
examples and the one function that each rule goes through, is in
[`docs/implementing-cards.md`](docs/implementing-cards.md).

## Reporting issues

Open an issue on GitHub. For a rules bug, include:

- the cards involved and the exact text you expected to apply;
- how to reproduce it: the decks and `--seed` of a `simulate` or `play` run, a replay file, or a
  failing test;
- what happened and what the rules say should happen, with a link to the official rules or an
  official answer about the card if you have one.

For a missing card, `status` already tracks it; an issue is still useful when it unlocks a deck you
want to play.

## Code quality checks

Every pull request must pass:

```bash
cargo fmt -- --check
cargo clippy --all-targets -- -D warnings
cargo clippy --all-targets --features python -- -D warnings
cargo test
uv run --no-sync maturin develop --release && uv run --no-sync pytest python/tests -q
```

- Run `cargo test` without `--features python`; that feature is only for clippy and maturin (with
  it, the test binaries would try to link against libpython).
- If PyO3 cannot find Python for the `--features python` clippy run, set `PYO3_PYTHON` to an
  ABSOLUTE path, because build scripts run in another directory: in Git Bash on Windows
  `PYO3_PYTHON="$(pwd)/.venv/Scripts/python.exe"`, elsewhere `"$(pwd)/.venv/bin/python"`.
- Enable the pre-commit hook, which runs `cargo fmt`, `cargo clippy` and `cargo test`:
  `git config core.hooksPath .githooks`.

## Project rules

- **Determinism.** The same seed and the same decisions give the same game. Randomness comes only
  from the game's RNG, and rules code never iterates a `HashMap` or `HashSet` (use `Vec` or
  `BTreeMap`). A game that exceeds `MAX_TURNS` (200) or `MAX_ACTIONS_PER_TURN` (500) ends in a tie.
- **No vanilla cards.** A card without a program for every one of its texts never plays as if it had
  no effect. A deck that contains one is rejected with the list of missing cards.
- **Card data only through the script.** `data/cards.json` changes only by running
  `python scripts/fetch_cards.py`, never by hand. The oldest legal regulation mark
  (`MIN_REGULATION_MARK = "H"`) is set in that script and nowhere else; data quirks are fixed there
  too.
- **No code from deckgym-core.** Do not copy code (or text) from
  [deckgym-core](https://github.com/bcollazo/deckgym-core): it is licensed under AGPL-3.0, and this
  project is MIT OR Apache-2.0. The same goes for any other project whose license is not compatible.
- **Simple Rust.** Plain `struct`, `enum` and `match`; no custom macros, and no generics, traits or
  explicit lifetimes the code does not need. `use` imports go first in each module, and short names
  are preferred.
- **Tests through the public API.** Rules tests drive the public `Game` API with the helpers from
  `pkm_engine::testing` (see [TESTING.md](TESTING.md)).
- **The encoding is a contract.** A change to the observation or the action space (a new decision
  kind, event kind or marker column) is appended at the end and raises `ENCODING_VERSION`; update
  [`docs/interface.md`](docs/interface.md) in the same pull request.

### `ponytail:` comments

A comment that starts with `ponytail:` marks a deliberate simplification and names its limit and
upgrade path, for example
`// ponytail: >16 attached energies truncated; raise MAX_ENERGY + bump ENCODING_VERSION if a deck needs it`.
Keep the marker when you touch such code, and remove the comment when you lift the limit.
