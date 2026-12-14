//! `VecEnv`: many games stepped in parallel, with auto-reset.

use std::error::Error;
use std::fmt;

use rand::{RngExt, SeedableRng};
use rand_chacha::ChaCha8Rng;
use rayon::prelude::*;

use crate::actions::Action;
use crate::deck::{Deck, InvalidDecks};
use crate::encode::{self, ACTION_SPACE, Codes};
use crate::game::Game;
use crate::observe::{FlatObs, Observation, flatten, observe_into};
use crate::state::GameResult;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Opponent {
    /// The caller plays both seats.
    SelfPlay,
    /// Player 1 plays a random legal action; the caller only sees player 0.
    Random,
}

/// One row per env, in env order. `mask` is `N * ACTION_SPACE`, `reward` is `N * 2`.
#[derive(Debug, Clone, PartialEq)]
pub struct Batch {
    pub obs: FlatObs,
    pub mask: Vec<bool>,
    pub player: Vec<i32>,
    pub reward: Vec<f32>,
    pub done: Vec<bool>,
    /// With `done`: the game was a Tie by the turn or action limit, not by the rules.
    pub truncated: Vec<bool>,
}

#[derive(Debug, PartialEq, Eq)]
pub struct IllegalStep {
    pub env: usize,
    pub index: usize,
}

impl fmt::Display for IllegalStep {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "env {}: action {} is not legal", self.env, self.index)
    }
}

impl Error for IllegalStep {}

/// One game slot: the running game plus what is needed to start the next one.
struct Env {
    index: usize,
    game: Game,
    games_played: usize,
    bot_rng: ChaCha8Rng,
    /// Legal actions of the current state; refreshed by every `auto_play`.
    codes: Codes,
    /// How the last step ended for this env.
    outcome: Outcome,
}

/// How a step ended for one env: reward, done, truncated.
type Outcome = ([f32; 2], bool, bool);

const NO_OUTCOME: Outcome = ([0.0; 2], false, false);

pub struct VecEnv {
    envs: Vec<Env>,
    /// One observation per env, overwritten by every step: allocated once, not per step.
    rows: Vec<Observation>,
    /// Empty for `from_games`: a finished game stays finished, no new one starts.
    pairs: Vec<(Deck, Deck)>,
    seed: u64,
    opponent: Opponent,
    skip_forced: bool,
    /// `from_games`: the positions `reset` goes back to.
    starts: Vec<Game>,
}

fn new_game(
    pairs: &[(Deck, Deck)],
    seed: u64,
    num_envs: usize,
    index: usize,
    g: usize,
) -> Result<Game, InvalidDecks> {
    let n = g * num_envs + index;
    let (a, b) = &pairs[n % pairs.len()];
    Game::new(a, b, mix(seed, n as u64))
}

/// Every pair must build a game, so no later auto-reset can fail.
fn check_pairs(pairs: &[(Deck, Deck)]) -> Result<(), InvalidDecks> {
    for (a, b) in pairs {
        Game::new(a, b, 0)?;
    }
    Ok(())
}

fn bot_rng(seed: u64, index: usize) -> ChaCha8Rng {
    ChaCha8Rng::seed_from_u64(mix(seed ^ 0x9E37_79B9_7F4A_7C15, index as u64))
}

/// One round of splitmix64: spreads nearby numbers over the whole u64 range.
fn splitmix64(x: u64) -> u64 {
    let mut z = x.wrapping_add(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

/// Seed for stream `b` of run `a`. Plain `a + b` would make run 1 replay run 0 shifted by one env.
fn mix(a: u64, b: u64) -> u64 {
    splitmix64(a ^ splitmix64(b))
}

impl VecEnv {
    /// Game `g` of env `i` plays `pairs[(g * num_envs + i) % pairs.len()]`. `pairs` must not be empty.
    pub fn new(
        pairs: Vec<(Deck, Deck)>,
        num_envs: usize,
        seed: u64,
        opponent: Opponent,
        skip_forced: bool,
    ) -> Result<VecEnv, InvalidDecks> {
        check_pairs(&pairs)?;
        let mut envs = Vec::new();
        for index in 0..num_envs {
            let game = new_game(&pairs, seed, num_envs, index, 0)?;
            envs.push(Env {
                index,
                game,
                games_played: 0,
                bot_rng: bot_rng(seed, index),
                codes: Codes::default(),
                outcome: NO_OUTCOME,
            });
        }
        let mut env = VecEnv {
            envs,
            rows: vec![Observation::empty(); num_envs],
            pairs,
            seed,
            opponent,
            skip_forced,
            starts: Vec::new(),
        };
        env.auto_play_all();
        Ok(env)
    }

    /// Env `i` plays on from a clone of `games[i]`; the caller plays both seats. `reset` goes back
    /// to these positions and plays nothing. A finished game stays finished: every batch keeps
    /// its `done`, `reward` and `truncated`, its mask allows every index, and `step` ignores its
    /// action.
    pub fn from_games(games: Vec<Game>, skip_forced: bool) -> VecEnv {
        let mut env = VecEnv {
            envs: Vec::new(),
            rows: vec![Observation::empty(); games.len()],
            pairs: Vec::new(),
            seed: 0,
            opponent: Opponent::SelfPlay,
            skip_forced,
            starts: games,
        };
        env.start_over();
        env
    }

    /// `false` for an env made by `from_games`.
    pub fn has_decks(&self) -> bool {
        !self.pairs.is_empty()
    }

    /// `from_games`: every env back at its given position.
    fn start_over(&mut self) {
        self.envs = self
            .starts
            .par_iter()
            .enumerate()
            .map(|(index, game)| Env {
                index,
                game: game.clone(),
                games_played: 0,
                bot_rng: bot_rng(0, index),
                codes: encode::codes(&game.state),
                outcome: if game.is_over() {
                    finished(game)
                } else {
                    NO_OUTCOME
                },
            })
            .collect();
    }

    pub fn num_envs(&self) -> usize {
        self.envs.len()
    }

    /// Replaces the deck pool; it applies from each env's next auto-reset and in `reset`.
    /// Running games continue. On `Err` nothing changes. Panics on an empty list, or for an env
    /// made by `from_games`.
    pub fn set_decks(&mut self, pairs: Vec<(Deck, Deck)>) -> Result<(), InvalidDecks> {
        assert!(!pairs.is_empty(), "set_decks needs at least one pair");
        assert!(
            self.has_decks(),
            "an env made by from_games has no deck pool"
        );
        check_pairs(&pairs)?;
        self.pairs = pairs;
        Ok(())
    }

    /// Starts game 0 again in every env (same seeds as right after `new`); an env made by
    /// `from_games` goes back to its given positions.
    pub fn reset(&mut self) -> Batch {
        if self.has_decks() {
            let n = self.envs.len();
            for env in &mut self.envs {
                // All deck pairs were validated in `new` and `set_decks`, so this cannot fail.
                env.game = new_game(&self.pairs, self.seed, n, env.index, 0).expect("valid decks");
                env.games_played = 0;
                env.bot_rng = bot_rng(self.seed, env.index);
                env.outcome = NO_OUTCOME;
            }
            // ponytail: a game that ends during reset auto-play drops its reward; unreachable with real decks.
            self.auto_play_all();
        } else {
            self.start_over();
        }
        self.envs
            .par_iter_mut()
            .zip(&mut self.rows)
            .for_each(|(env, obs)| observe_row(env, obs));
        self.batch()
    }

    /// Needs exactly one action per env (panics otherwise).
    /// Checks every action first; on `Err` nothing has changed.
    pub fn step(&mut self, actions: &[usize]) -> Result<Batch, IllegalStep> {
        assert_eq!(
            actions.len(),
            self.envs.len(),
            "VecEnv::step needs one action per env"
        );
        let mut decoded: Vec<Option<Action>> = Vec::new();
        for (env, (e, &index)) in self.envs.iter().zip(actions).enumerate() {
            // A finished game (`from_games`) ignores its action.
            if e.game.is_over() {
                decoded.push(None);
                continue;
            }
            match e.codes.codes.iter().position(|&c| c == index) {
                Some(pos) => decoded.push(Some(e.codes.actions[pos].clone())),
                None => return Err(IllegalStep { env, index }),
            }
        }
        let n = self.envs.len();
        let (pairs, seed) = (&self.pairs, self.seed);
        let (opponent, skip_forced) = (self.opponent, self.skip_forced);
        self.envs
            .par_iter_mut()
            .zip(&mut self.rows)
            .zip(decoded)
            .for_each(|((env, obs), action)| {
                if let Some(action) = action {
                    env.game.step_trusted(&action);
                    env.outcome = auto_play(env, pairs, seed, n, opponent, skip_forced);
                    observe_row(env, obs);
                }
            });
        Ok(self.batch())
    }

    fn auto_play_all(&mut self) {
        let n = self.envs.len();
        let (pairs, seed) = (&self.pairs, self.seed);
        let (opponent, skip_forced) = (self.opponent, self.skip_forced);
        self.envs.par_iter_mut().for_each(|env| {
            auto_play(env, pairs, seed, n, opponent, skip_forced);
        });
    }

    /// The rows, masks and outcomes of all envs, each in one buffer of known length. Serial, like
    /// `flatten`: the output is fresh memory, and parallel first-touch page faults contend.
    fn batch(&self) -> Batch {
        let envs = &self.envs;
        let mut mask = vec![false; envs.len() * ACTION_SPACE];
        for (row, env) in mask.chunks_mut(ACTION_SPACE).zip(envs) {
            // A finished game (`from_games`) takes any index, and ignores it.
            if env.game.is_over() {
                row.fill(true);
            }
            for &code in &env.codes.codes {
                row[code] = true;
            }
        }
        Batch {
            obs: flatten(&self.rows),
            mask,
            player: envs
                .iter()
                .map(|e| e.game.decision_player() as i32)
                .collect(),
            reward: envs.iter().flat_map(|e| e.outcome.0).collect(),
            done: envs.iter().map(|e| e.outcome.1).collect(),
            truncated: envs.iter().map(|e| e.outcome.2).collect(),
        }
    }
}

/// The observation of the env's deciding player, written over `obs`.
fn observe_row(env: &Env, obs: &mut Observation) {
    let player = env.game.decision_player();
    observe_into(&env.game.state, player, &env.codes.actions, obs);
}

/// How a finished game ended.
fn finished(game: &Game) -> Outcome {
    let reward = match game.result() {
        Some(GameResult::Win(0)) => [1.0, -1.0],
        Some(GameResult::Win(_)) => [-1.0, 1.0],
        _ => [0.0, 0.0],
    };
    (reward, true, game.state.truncated)
}

/// Plays forced moves and the random opponent, restarting finished games (not without `pairs`:
/// `from_games`). Returns the reward of a game that finished, whether one did, and whether it
/// hit a limit.
fn auto_play(
    env: &mut Env,
    pairs: &[(Deck, Deck)],
    seed: u64,
    num_envs: usize,
    opponent: Opponent,
    skip_forced: bool,
) -> Outcome {
    let mut outcome = NO_OUTCOME;
    loop {
        if env.game.is_over() {
            outcome = finished(&env.game);
            if pairs.is_empty() {
                env.codes = Codes::default();
                break;
            }
            env.games_played += 1;
            env.game =
                new_game(pairs, seed, num_envs, env.index, env.games_played).expect("valid decks");
            continue;
        }
        let c = encode::codes(&env.game.state);
        let bot_turn = opponent == Opponent::Random && env.game.decision_player() == 1;
        let pick = if c.actions.is_empty() {
            None
        } else if bot_turn {
            Some(env.bot_rng.random_range(0..c.actions.len()))
        } else if skip_forced && c.actions.len() == 1 {
            Some(0)
        } else {
            None
        };
        match pick {
            Some(i) => env.game.step_trusted(&c.actions[i]),
            None => {
                env.codes = c;
                break;
            }
        }
    }
    outcome
}

#[cfg(test)]
mod tests {
    use super::*;
    use rand::{RngExt, SeedableRng};
    use rand_chacha::ChaCha8Rng;
    use std::fs;

    use crate::MAX_TURNS;
    use crate::observe::{
        DECISION_FEATS, DECK_SIZE, EVENT_FEATS, EVENT_ROWS, FlatObs, GLOBAL_FEATS, MAX_CHOICES,
        MAX_DISCARD, MAX_ENERGY, MAX_HAND, POKEMON_FEATS, PRIZES, SLOTS, STACK, flatten,
    };
    use crate::state::InPlay;
    use crate::testing::{blank_state, print};

    fn pair() -> Vec<(Deck, Deck)> {
        let read = |p: &str| Deck::parse(&fs::read_to_string(p).unwrap()).unwrap();
        vec![(
            read("decks/vanilla-fire.txt"),
            read("decks/vanilla-water.txt"),
        )]
    }

    fn row(batch: &Batch, i: usize) -> &[bool] {
        &batch.mask[i * ACTION_SPACE..(i + 1) * ACTION_SPACE]
    }

    fn trainers_pair() -> Vec<(Deck, Deck)> {
        let read = |p: &str| Deck::parse(&fs::read_to_string(p).unwrap()).unwrap();
        let trainers = read("tests/fixtures/fire-trainers.txt");
        vec![(trainers.clone(), trainers)]
    }

    /// Row `i` of a batch as a one-row `FlatObs`.
    fn obs_row(f: &FlatObs, i: usize) -> FlatObs {
        let r = |v: &Vec<i32>, len: usize| v[i * len..(i + 1) * len].to_vec();
        let feats = 2 * SLOTS * POKEMON_FEATS;
        FlatObs {
            hand: r(&f.hand, MAX_HAND),
            discard: r(&f.discard, 2 * MAX_DISCARD),
            decklist: r(&f.decklist, DECK_SIZE),
            deck_cards: r(&f.deck_cards, DECK_SIZE),
            pokemon: r(&f.pokemon, 2 * SLOTS * STACK),
            energy: r(&f.energy, 2 * SLOTS * MAX_ENERGY),
            pokemon_feats: f.pokemon_feats[i * feats..(i + 1) * feats].to_vec(),
            global: f.global[i * GLOBAL_FEATS..(i + 1) * GLOBAL_FEATS].to_vec(),
            stadium: r(&f.stadium, 1),
            decision: r(&f.decision, DECISION_FEATS),
            choices: r(&f.choices, MAX_CHOICES),
            events: r(&f.events, EVENT_ROWS * EVENT_FEATS),
            deck_top: r(&f.deck_top, 1),
            deck_top_2: r(&f.deck_top_2, 1),
            prizes: r(&f.prizes, 2 * PRIZES),
        }
    }

    fn first_legal(batch: &Batch, n: usize) -> Vec<usize> {
        (0..n)
            .map(|i| row(batch, i).iter().position(|&m| m).unwrap())
            .collect()
    }

    fn random_legal(batch: &Batch, n: usize, rng: &mut ChaCha8Rng) -> Vec<usize> {
        (0..n)
            .map(|i| {
                let legal: Vec<usize> = (0..ACTION_SPACE).filter(|&k| row(batch, i)[k]).collect();
                legal[rng.random_range(0..legal.len())]
            })
            .collect()
    }

    #[test]
    fn batch_rows_match_game_observe() {
        let n = 6;
        let mut env = VecEnv::new(pair(), n, 11, Opponent::Random, true).unwrap();
        let mut batch = env.reset();
        for _ in 0..50 {
            for (i, e) in env.envs.iter().enumerate() {
                let expected = flatten(&[e.game.observe(e.game.decision_player())]);
                assert_eq!(obs_row(&batch.obs, i), expected);
                assert_eq!(row(&batch, i), e.game.action_mask());
            }
            batch = env.step(&first_legal(&batch, n)).unwrap();
        }
    }

    /// Basic Box and N's Zoroark against Dragapult, attacking whenever possible: rows (written
    /// over the same per-env buffer every step) still equal `Game::observe`, including the
    /// turn markers in `pokemon_feats` 19-31 and `deck_cards` during a deck search.
    #[test]
    fn marker_and_search_rows_match_game_observe() {
        let dragapult = deck("decks/meta/dragapult.txt");
        let pairs = vec![
            (deck("decks/meta/basic-box.txt"), dragapult.clone()),
            (deck("decks/meta/ns-zoroark.txt"), dragapult),
        ];
        let n = 8;
        let mut env = VecEnv::new(pairs, n, 7, Opponent::SelfPlay, true).unwrap();
        let mut rng = ChaCha8Rng::seed_from_u64(7);
        let mut batch = env.reset();
        let (mut searches, mut markers) = (0, 0);
        for _ in 0..500 {
            for (i, e) in env.envs.iter().enumerate() {
                let expected = flatten(&[e.game.observe(e.game.decision_player())]);
                assert_eq!(obs_row(&batch.obs, i), expected);
                assert_eq!(row(&batch, i), e.game.action_mask());
                searches += (batch.obs.deck_cards[i * DECK_SIZE] != 0) as usize;
                let w = 2 * SLOTS * POKEMON_FEATS;
                let feats = &batch.obs.pokemon_feats[i * w..(i + 1) * w];
                let marked = |f: &&[f32]| f[19..32] != [0.0; 13];
                markers += feats.chunks(POKEMON_FEATS).filter(marked).count();
            }
            let mut actions = random_legal(&batch, n, &mut rng);
            for (i, a) in actions.iter_mut().enumerate() {
                if let Some(k) = (encode::ATTACK..encode::ATTACK + 4).find(|&k| row(&batch, i)[k]) {
                    *a = k;
                }
            }
            batch = env.step(&actions).unwrap();
        }
        assert!(
            searches > 0 && markers > 0,
            "{searches} searches, {markers} markers"
        );
    }

    #[test]
    fn effect_decisions_match_game_observe() {
        let n = 6;
        let mut env = VecEnv::new(trainers_pair(), n, 4, Opponent::SelfPlay, true).unwrap();
        let mut rng = ChaCha8Rng::seed_from_u64(4);
        let mut batch = env.reset();
        let mut effects = 0;
        for _ in 0..400 {
            for (i, e) in env.envs.iter().enumerate() {
                let expected = flatten(&[e.game.observe(e.game.decision_player())]);
                assert_eq!(obs_row(&batch.obs, i), expected);
                assert_eq!(row(&batch, i), e.game.action_mask());
                effects += (batch.obs.decision[i * 3] == 8) as usize;
            }
            batch = env.step(&random_legal(&batch, n, &mut rng)).unwrap();
        }
        assert!(effects > 20, "only {effects} effect decisions");
    }

    #[test]
    fn limit_tie_is_done_and_truncated() {
        let mut env = VecEnv::new(pair(), 3, 8, Opponent::SelfPlay, true).unwrap();
        let batch = env.reset();
        // Env 1 is in its last allowed turn; ending it ties the game by the turn limit.
        let charmander = print("ASC", "20");
        let mut s = blank_state(MAX_TURNS, 0);
        for p in &mut s.players {
            p.active = Some(InPlay::new(charmander, 0));
            p.deck = vec![charmander; 10];
            p.prizes = vec![charmander; 6];
        }
        env.envs[1].game = Game::from_state(s, 1);
        env.envs[1].codes = encode::codes(&env.envs[1].game.state);
        let mut actions = first_legal(&batch, 3);
        actions[1] = encode::END_TURN;
        let batch = env.step(&actions).unwrap();
        assert_eq!(batch.done, [false, true, false]);
        assert_eq!(batch.truncated, [false, true, false]);
        assert_eq!(batch.reward[2..4], [0.0, 0.0]);
    }

    fn deck(path: &str) -> Deck {
        Deck::parse(&fs::read_to_string(path).unwrap()).unwrap()
    }

    /// True when every card in `player`'s deck, hand and prizes comes from `deck`.
    fn plays_only(game: &Game, player: usize, deck: &Deck) -> bool {
        let p = &game.state.players[player];
        let all = p.deck.iter().chain(&p.hand).chain(&p.prizes);
        all.into_iter().all(|c| deck.cards.contains(c))
    }

    #[test]
    fn pair_is_chosen_per_game() {
        let (fire, water) = (
            deck("decks/vanilla-fire.txt"),
            deck("decks/vanilla-water.txt"),
        );
        let pairs = vec![(fire.clone(), fire.clone()), (water.clone(), water.clone())];
        let g0 = new_game(&pairs, 0, 1, 0, 0).unwrap();
        let g1 = new_game(&pairs, 0, 1, 0, 1).unwrap();
        assert!(plays_only(&g0, 0, &fire) && !plays_only(&g0, 0, &water));
        assert!(plays_only(&g1, 0, &water) && !plays_only(&g1, 0, &fire));
    }

    #[test]
    fn new_rejects_a_bad_pair_beyond_the_first_games() {
        let (fire, water) = (
            deck("decks/vanilla-fire.txt"),
            deck("decks/vanilla-water.txt"),
        );
        let bad = deck("tests/fixtures/bad-deck.txt");
        let pairs = vec![(fire, water.clone()), (bad, water)];
        assert!(VecEnv::new(pairs, 1, 1, Opponent::SelfPlay, true).is_err());
    }

    #[test]
    fn set_decks_applies_from_the_next_game() {
        let (fire, water) = (
            deck("decks/vanilla-fire.txt"),
            deck("decks/vanilla-water.txt"),
        );
        let start = vec![(fire.clone(), water.clone())];
        let mut env = VecEnv::new(start, 2, 2, Opponent::SelfPlay, true).unwrap();
        let mut batch = env.reset();
        env.set_decks(vec![(water.clone(), water.clone())]).unwrap();
        let mut rng = ChaCha8Rng::seed_from_u64(9);
        while !batch.done[0] {
            // Env 1 may also finish; stop at env 0's first finish.
            batch = env.step(&random_legal(&batch, 2, &mut rng)).unwrap();
        }
        assert!(plays_only(&env.envs[0].game, 0, &water));
        assert!(plays_only(&env.envs[0].game, 1, &water));
        // Env 1 must still be in its first (fire) game, or this test checks nothing.
        assert_eq!(env.envs[1].games_played, 0);
        assert!(plays_only(&env.envs[1].game, 0, &fire));
        // A bad pool is rejected and changes nothing: a twin without the call stays identical.
        let mut a = VecEnv::new(pair(), 2, 1, Opponent::SelfPlay, true).unwrap();
        let mut b = VecEnv::new(pair(), 2, 1, Opponent::SelfPlay, true).unwrap();
        let (mut ba, mut bb) = (a.reset(), b.reset());
        assert_eq!(ba, bb);
        let bad = vec![(deck("tests/fixtures/bad-deck.txt"), water)];
        assert!(a.set_decks(bad).is_err());
        for _ in 0..300 {
            let actions = first_legal(&ba, 2);
            ba = a.step(&actions).unwrap();
            bb = b.step(&actions).unwrap();
            assert_eq!(ba, bb);
        }
    }

    #[test]
    fn same_seed_same_batches() {
        let mut a = VecEnv::new(pair(), 8, 5, Opponent::SelfPlay, true).unwrap();
        let mut b = VecEnv::new(pair(), 8, 5, Opponent::SelfPlay, true).unwrap();
        let (mut ba, mut bb) = (a.reset(), b.reset());
        assert_eq!(ba, bb);
        for _ in 0..200 {
            let actions = first_legal(&ba, 8);
            ba = a.step(&actions).unwrap();
            bb = b.step(&actions).unwrap();
            assert_eq!(ba, bb);
        }
    }

    #[test]
    fn cached_codes_match_fresh_mask() {
        let mut env = VecEnv::new(pair(), 8, 3, Opponent::Random, true).unwrap();
        let mut batch = env.reset();
        for _ in 0..300 {
            batch = env.step(&first_legal(&batch, 8)).unwrap();
            for e in &env.envs {
                assert_eq!(e.codes.codes, encode::codes(&e.game.state).codes);
            }
        }
    }

    #[test]
    fn finished_games_reset_with_rewards() {
        let mut env = VecEnv::new(pair(), 4, 3, Opponent::Random, true).unwrap();
        let mut rng = ChaCha8Rng::seed_from_u64(1);
        let mut batch = env.reset();
        for _ in 0..5000 {
            batch = env.step(&random_legal(&batch, 4, &mut rng)).unwrap();
            if let Some(i) = batch.done.iter().position(|&d| d) {
                assert_eq!(batch.reward[i * 2] + batch.reward[i * 2 + 1], 0.0);
                assert!(batch.reward[i * 2].abs() <= 1.0 && batch.reward[i * 2 + 1].abs() <= 1.0);
                assert!(!batch.truncated[i], "a normal game end is not truncated");
                let g = &batch.obs.global[i * GLOBAL_FEATS..(i + 1) * GLOBAL_FEATS];
                let t = g[0];
                assert!(t <= 2.0 && (t == 0.0 || (g[8] == 6.0 && g[9] == 6.0)));
                return;
            }
        }
        panic!("no game finished");
    }

    #[test]
    fn illegal_index_changes_nothing() {
        let mut a = VecEnv::new(pair(), 4, 9, Opponent::SelfPlay, true).unwrap();
        let mut b = VecEnv::new(pair(), 4, 9, Opponent::SelfPlay, true).unwrap();
        let first = a.reset();
        b.reset();
        let good = first_legal(&first, 4);
        let mut bad = good.clone();
        bad[1] = row(&first, 1).iter().position(|&m| !m).unwrap();
        assert_eq!(a.step(&bad).unwrap_err().env, 1);
        assert_eq!(a.step(&good).unwrap(), b.step(&good).unwrap());
    }

    #[test]
    #[should_panic(expected = "one action per env")]
    fn wrong_action_count_panics() {
        let mut env = VecEnv::new(pair(), 4, 1, Opponent::SelfPlay, true).unwrap();
        env.reset();
        let _ = env.step(&[0, 0]);
    }

    #[test]
    fn random_opponent_only_returns_player_zero() {
        let mut env = VecEnv::new(pair(), 4, 4, Opponent::Random, true).unwrap();
        let mut rng = ChaCha8Rng::seed_from_u64(2);
        let mut batch = env.reset();
        for _ in 0..300 {
            assert!(batch.player.iter().all(|&p| p == 0));
            batch = env.step(&random_legal(&batch, 4, &mut rng)).unwrap();
        }
    }

    /// `from_games` gives the same rows, masks and results as stepping the same games one by one;
    /// a finished game stays finished and ignores any index; `reset` goes back to the positions.
    #[test]
    fn from_games_steps_like_the_games_one_by_one() {
        let (a, b) = trainers_pair().remove(0);
        let mut rng = ChaCha8Rng::seed_from_u64(6);
        for skip_forced in [false, true] {
            let mut games = Vec::new();
            for seed in 0..6 {
                let mut g = Game::new(&a, &b, seed).unwrap();
                for _ in 0..rng.random_range(0..200) {
                    // A game may end during the warm-up (its seed decides how).
                    if g.is_over() {
                        break;
                    }
                    let legal = g.legal_actions();
                    g.step(&legal[rng.random_range(0..legal.len())]).unwrap();
                }
                games.push(g);
            }
            let mut env = VecEnv::from_games(games.clone(), skip_forced);
            let first = env.reset();
            let mut batch = first.clone();
            while !games.iter().all(|g| g.is_over()) {
                for (i, g) in games.iter().enumerate() {
                    let expected = flatten(&[g.observe(g.decision_player())]);
                    assert_eq!(obs_row(&batch.obs, i), expected);
                    assert_eq!(batch.player[i], g.decision_player() as i32);
                    assert_eq!(batch.done[i], g.is_over());
                    if g.is_over() {
                        assert!(row(&batch, i).iter().all(|&m| m));
                        let (reward, _, truncated) = finished(g);
                        assert_eq!(batch.reward[i * 2..i * 2 + 2], reward);
                        assert_eq!(batch.truncated[i], truncated);
                    } else {
                        assert_eq!(row(&batch, i), g.action_mask());
                    }
                }
                let actions = random_legal(&batch, 6, &mut rng);
                for (g, &index) in games.iter_mut().zip(&actions) {
                    if g.is_over() {
                        continue;
                    }
                    g.step(&g.action_from_index(index).unwrap()).unwrap();
                    while skip_forced && g.legal_actions().len() == 1 {
                        let only = g.legal_actions().remove(0);
                        g.step(&only).unwrap();
                    }
                }
                batch = env.step(&actions).unwrap();
            }
            assert_eq!(env.reset(), first);
        }
    }

    /// Observations of every env over a few steps (first legal action each time): a fingerprint of its deals.
    fn trace(seed: u64) -> Vec<Vec<FlatObs>> {
        let mut env = VecEnv::new(pair(), 8, seed, Opponent::SelfPlay, true).unwrap();
        let mut batch = env.reset();
        let mut rows = vec![Vec::new(); 8];
        for _ in 0..30 {
            for (i, r) in rows.iter_mut().enumerate() {
                r.push(obs_row(&batch.obs, i));
            }
            batch = env.step(&first_legal(&batch, 8)).unwrap();
        }
        rows
    }

    #[test]
    fn different_seeds_do_not_share_deals() {
        let (a, b) = (trace(0), trace(1));
        let same = (0..8).filter(|&i| a[i] == b[i]).count();
        assert!(same <= 1, "{same} of 8 rows equal across seeds");
        let shifted = (0..7).filter(|&i| b[i] == a[i + 1]).count();
        assert!(shifted < 7, "seed 1 is seed 0 shifted by one row");
    }
}
