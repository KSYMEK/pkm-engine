# pkm-engine

**A fast rules engine for the paper Pokémon Trading Card Game (Standard format), written in Rust,
with Python bindings for building game-playing agents.**

![Cards implemented: 2193 / 2193](https://img.shields.io/badge/cards_implemented-2193_%2F_2193-blue)

pkm-engine plays complete games of the current Standard format, card effects included, and gives
agents a fixed observation and action encoding through a batched Python environment. It is meant
for people who want to train, test or compare Pokémon TCG agents without writing a rules engine
first. On a 16-core desktop (AMD Ryzen 9 9950X3D, 32 threads, release build) `simulate` plays
about 200,000 random Dragapult ex mirror games per second, and about 10,000 per second on a
single thread.

A deck that contains a card whose text has no program is rejected with the list of missing cards;
such a card never plays as a "vanilla" card without its effect. The badge is a snapshot of the
legal Standard cards that play with all of their texts; `pkm-engine-cli status` gives the current
number.

## Usage

You need Rust from [rustup](https://rustup.rs/); `rust-toolchain.toml` selects the exact version.

```bash
cargo run --release -- simulate decks/meta/dragapult.txt decks/meta/slowking.txt -n 10000
cargo run --release -- check decks/meta/dragapult.txt   # "OK", or the problems (exit code 1)
cargo run --release -- status                           # missing card texts, most useful first
cargo run --release -- status decks/meta/crustle.txt    # the missing cards of one deck
```

- `simulate A B` plays random games between two decks and prints wins, ties, the average number of
  turns and the speed. Options: `-n/--games` (default 1000) and `--seed` (default 0). Games run in
  parallel with rayon; `RAYON_NUM_THREADS=1` keeps it on one core.
- `check DECK` validates a deck file: 60 cards, at most 4 copies of a card, at most one ACE SPEC,
  at least one Basic Pokémon, and only legal cards whose texts are all implemented.
- `status` lists the effect texts that no card can play yet, ordered by how many cards each one
  would unlock, and ends with `implemented X / Y legal cards`. `status --cards` prints one
  `name<TAB>kind<TAB>text` line per missing text.

Deck files use the plain text export of Pokémon TCG Live: a count, the card name, the set code and
the number on each line, under `Pokémon: N`, `Trainer: N` and `Energy: N` headers. Ready decks are
in `decks/` (see [Supported decks](#supported-decks)).

## Replays and the viewer

```bash
cargo run --release -- play decks/meta/dragapult.txt decks/meta/slowking.txt --seed 7 --replay replays/game-7.json
cargo run --release -- simulate A.txt B.txt -n 100 --replay-dir replays --replay-sample 5
python -m http.server 8765        # from the repository root
```

`play A B` plays one random game and writes its replay (default `replays/<seed>.json`).
`simulate --replay-dir DIR [--replay-sample N]` also records the first N games (default 10). Then
open `http://localhost:8765/viewer/?file=../replays/game-7.json` (add `&step=N` to jump to a step),
or open `http://localhost:8765/viewer/` and drop a replay file on the page. Keys: the left and
right arrows step, Space plays, Home and End jump. From Python, `Game(a, b, seed, record=True)`
records a game and `replay_json()` returns it. The viewer and the replay format are described in
[`viewer/README.md`](viewer/README.md).

![Replay viewer](docs/screenshots/replay-dragapult.png)

## Play in the browser

```bash
uv run --no-sync python -m pkm_engine.play --deck-a decks/meta/dragapult.txt --deck-b decks/meta/dragapult.txt --open
```

This serves `http://127.0.0.1:8766/`, where you play one seat at a card table in the browser and a
Python agent plays the other; by default it is `RandomAgent`, which picks a uniformly random legal
action. Options: `--agent module:attr`, `--human-seat 0|1`, `--seed N`, `--port N` and `--open`
(start the browser). At the end of a game you can start a new one or download its replay. The
server only answers on 127.0.0.1. Build the Python module first (see [Python API](#python-api)).

![Play page](docs/screenshots/play.png)

## Python API

The bindings use PyO3 and numpy and are built with [maturin](https://www.maturin.rs/) through
[uv](https://docs.astral.sh/uv/). From the repository root:

```bash
uv venv
uv pip install maturin numpy pytest
uv run --no-sync maturin develop --release
uv run --no-sync pytest python/tests -q
```

One game at a time:

```python
import pkm_engine

fire = open("decks/vanilla-fire.txt").read()
water = open("decks/vanilla-water.txt").read()
g = pkm_engine.Game(fire, water, seed=1)
while not g.is_over():
    g.step(g.legal_actions()[0])        # an index into the 1951 actions
print(g.result(), g.observe(0)["hand"].shape)   # winner 0 / 1, or -1 for a tie
```

Many games at once: `VecEnv` steps N games in parallel in Rust, without the GIL, and starts a new
game in a slot as soon as the old one ends.

```python
import numpy as np
import pkm_engine

env = pkm_engine.VecEnv((fire, water), num_envs=1024, seed=0, opponent="random")
batch = env.reset()      # dict of arrays: observation keys, mask, player, reward, done, truncated
for _ in range(200):
    scores = batch["mask"] * np.random.random(batch["mask"].shape)
    batch = env.step(np.argmax(scores, axis=1))   # a random legal action in every game
```

The observation, the 1951 actions, rewards, self-play (`opponent="self"`) and seeding are specified
in [`docs/interface.md`](docs/interface.md). The encoding is version 7 (`pkm_engine.ENCODING_VERSION`):
it shows face-up Prize cards, a second Pokémon Tool and the lasting effects on a Pokémon or a player. With 1024 games and random legal actions
(`uv run --no-sync python python/bench_vecenv.py`) the environment runs at about 650,000 steps per
second on the machine above. `cargo run --release --example bench_vecenv -- [envs] [steps]
[deck_a deck_b]` measures the Rust side alone and prints a checksum of every batch, so a speed-up
that changes any output shows up. `examples/torch_random_policy.py` runs a PyTorch policy on a
`VecEnv`.

## Your own agent

An agent is any object with `act(obs, mask) -> int`: `obs` is what `Game.observe(seat)` returns,
`mask` is the legal-action mask, and the result is the index of the chosen action.

```python
import numpy as np

class FirstLegal:
    def act(self, obs, mask):
        return int(np.flatnonzero(mask)[0])
```

Play against it in the browser with `python -m pkm_engine.play ... --agent mymodule:FirstLegal` (the
module must be importable, for example from the current folder). `module:attr` may name a class
(created with no arguments), an object with `act`, or a plain function `(obs, mask) -> int`. For
training at scale, use `VecEnv` directly.

## Supported decks

`check` says `OK` for every deck below. The fuzz tests play each of them in the mirror and against
Dragapult, checking the game invariants after every action.

| File | Deck |
|---|---|
| `decks/vanilla-fire.txt`, `decks/vanilla-water.txt` | Pokémon without effects and basic Energy only |
| `decks/meta/dragapult.txt` | Dragapult ex |
| `decks/meta/slowking.txt` | Slowking (Seek Inspiration) with Academy at Night |
| `decks/meta/basic-box.txt` | Basic Pokémon: Mega Kangaskhan ex, Meowth ex, Latias ex |
| `decks/meta/ns-zoroark.txt` | N's Zoroark ex (Night Joker) |
| `decks/meta/mega-rayquaza.txt` | Mega Rayquaza ex with Talonflame and Legendary Pyroduct |
| `decks/meta/mega-greninja.txt` | Mega Greninja ex (Mortal Shuriken) with Mega Kangaskhan ex and Surfing Beach |
| `decks/meta/crustle.txt` | Crustle with Mega Kangaskhan ex, Eri, Xerosic's Machinations and Spiky Energy |
| `decks/meta/mega-excadrill.txt` | Mega Excadrill ex with Metal Maker, Brock's Scouting and Jamming Tower |
| `decks/meta/alakazam.txt` | Alakazam (Psychic Draw) with Dudunsparce (Run Away Draw) |
| `decks/meta/hydrapple.txt` | Hydrapple ex with Meganium (Wild Growth) and Teal Mask Ogerpon ex |
| `decks/meta/dhelmise.txt` | Dhelmise with Banette, Gwynn and Prism Tower |
| `decks/meta/honchkrow.txt` | Team Rocket's Honchkrow (Torment) with Team Rocket's Energy and Ignition Energy |

The lists in `decks/meta/` are public tournament decklists. To make another deck playable, run
`status DECK` and implement the texts it lists ([CONTRIBUTING.md](CONTRIBUTING.md)).

## Project layout

| Path | What is there |
|---|---|
| `src/` | the engine library; `src/main.rs` is the `pkm-engine-cli` command line |
| `src/effects/` | card effect programs: each card text maps to a list of operations, one file per card kind |
| `src/templates/` | one program for every text of the same shape (only numbers and types differ) |
| `src/rules/` | the rules of the game; `src/rules/effect/` runs the effect programs |
| `src/observe.rs`, `src/encode.rs`, `src/vec_env.rs`, `src/python.rs` | observation, action space, batched environment, Python bindings |
| `tests/rules/` | rules tests through the public `Game` API, one test binary |
| `tests/fuzz/` | random games with invariant checks after every action |
| `python/pkm_engine/` | the Python package: agents and the browser play server |
| `viewer/` | the browser card table: replay viewer and play page, no build step |
| `data/cards.json` | card data, generated by `scripts/fetch_cards.py` |
| `decks/`, `examples/`, `docs/` | deck lists, examples, the agent interface, the card guide and screenshots |

[TESTING.md](TESTING.md) explains the test layout. [PRODUCT.md](PRODUCT.md) and
[DESIGN.md](DESIGN.md) describe the purpose and the visual design of the browser table.

## Card data and legal

- `data/cards.json` holds the gameplay fields (names, HP, types, attacks, Abilities, card texts,
  set codes and image URLs) of the cards released since 2023 that are legal in Standard
  (regulation mark H and later, plus basic Energy). It is generated from
  [PokemonTCG/pokemon-tcg-data](https://github.com/PokemonTCG/pokemon-tcg-data) by
  `python scripts/fetch_cards.py` and is never edited by hand. Sets that repository lacks
  (the Mega Evolution promos) come from the [TCGdex](https://tcgdex.dev) API; a reprint keeps
  the card of pokemon-tcg-data and only adds its printing. That repository publishes no
  license file. A TCGdex card without art gets an empty `image`.
- The card names and texts are © The Pokémon Company International (TPCi) and its licensors.
- Card images are not part of this repository. The viewer loads them at run time from
  `images.pokemontcg.io` and `images.scrydex.com`, and shows a plain tile with the name, HP and type
  when an image does not load.
- The screenshots in `docs/screenshots/` show card images from those hosts. They are included only
  to illustrate the viewer; the card art belongs to its rights holders.
- The decklists in `decks/meta/` are public tournament lists.
- pkm-engine contains no code from [deckgym-core](https://github.com/bcollazo/deckgym-core), which
  is licensed under AGPL-3.0, and contributions must not copy any.

pkm-engine is an unofficial fan project. It is not affiliated with, endorsed, sponsored or approved by Nintendo, The Pokémon Company, Creatures Inc. or GAME FREAK inc. Pokémon and all related names are trademarks of their respective owners.

## Contributing

Contributions are welcome, above all new card effects: `status` shows which texts unlock the most
cards. [CONTRIBUTING.md](CONTRIBUTING.md) explains the workflow and the project rules,
[TESTING.md](TESTING.md) the tests, and [`docs/implementing-cards.md`](docs/implementing-cards.md)
is the step by step guide to adding a card effect.

## License

The code is licensed under either of

- Apache License, Version 2.0 ([LICENSE-APACHE](LICENSE-APACHE))
- MIT license ([LICENSE-MIT](LICENSE-MIT))

at your option. Unless you explicitly state otherwise, any contribution intentionally submitted for
inclusion in the work by you, as defined in the Apache-2.0 license, shall be dual licensed as above,
without any additional terms or conditions. The license covers the code only; see
[Card data and legal](#card-data-and-legal) for the card data and images.

## Acknowledgements

- [deckgym-core](https://github.com/bcollazo/deckgym-core), an engine for Pokémon TCG Pocket,
  inspired the architecture of this engine and the layout of this repository and its documents.
  No code or text was copied.
- [PokemonTCG/pokemon-tcg-data](https://github.com/PokemonTCG/pokemon-tcg-data) and
  [TCGdex](https://tcgdex.dev) for the card data.

## Appendix: useful commands

```bash
# quality checks (the pre-commit hook runs the first three)
cargo fmt -- --check
cargo clippy --all-targets -- -D warnings
cargo test                                   # unit, rules and fuzz tests
cargo clippy --all-targets --features python -- -D warnings   # PYO3_PYTHON=<absolute path to .venv's python> if needed
git config core.hooksPath .githooks          # enable the pre-commit hook

# one test file, or one test
cargo test --test rules trainer_search::
cargo test --test rules boss_orders_gusts_chosen_bench

# the command line, built once
cargo build --release
./target/release/pkm-engine-cli simulate decks/meta/dragapult.txt decks/meta/hydrapple.txt -n 20000 --seed 3
./target/release/pkm-engine-cli status --cards | cut -f3 | sort | uniq -c | sort -rn | head   # most repeated missing texts

# Python
uv run --no-sync maturin develop --release   # rebuild the module after a Rust change
uv run --no-sync pytest python/tests -q
uv run --no-sync python python/bench_vecenv.py

# card data (needs network access)
python scripts/fetch_cards.py
```
