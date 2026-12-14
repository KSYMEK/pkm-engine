//! Python bindings (feature `python`): `Game`, `VecEnv` and the encoding constants.

use std::iter;

use numpy::{IntoPyArray, PyArrayMethods, PyReadonlyArray1};
use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use pyo3::types::PyDict;

use crate::actions::Action;
use crate::cards::{self, CardId, all_cards};
use crate::deck::Deck;
use crate::encode;
use crate::game::Game;
use crate::observe::{self, FlatObs, flatten};
use crate::replay::{Recorder, player_view};
use crate::state::GameResult;
use crate::vec_env::{Batch, Opponent, VecEnv};

/// Shape of one array as in docs/interface.md, with a leading batch dimension when `batched`.
fn shape(n: usize, dims: &[usize], batched: bool) -> Vec<usize> {
    let mut shape = Vec::new();
    if batched {
        shape.push(n);
    }
    shape.extend_from_slice(dims);
    shape
}

fn put_i32(dict: &Bound<PyDict>, key: &str, data: Vec<i32>, shape: Vec<usize>) -> PyResult<()> {
    let array = data.into_pyarray(dict.py()).reshape(shape)?;
    dict.set_item(key, array)
}

fn put_f32(dict: &Bound<PyDict>, key: &str, data: Vec<f32>, shape: Vec<usize>) -> PyResult<()> {
    let array = data.into_pyarray(dict.py()).reshape(shape)?;
    dict.set_item(key, array)
}

/// Flat buffers as a dict of numpy arrays (keys, dtypes, shapes of docs/interface.md), no copying.
/// With `batched` every array gets a leading dimension `n`; without it `n` must be 1.
pub fn obs_to_dict<'py>(
    py: Python<'py>,
    flat: FlatObs,
    n: usize,
    batched: bool,
) -> PyResult<Bound<'py, PyDict>> {
    let dict = PyDict::new(py);
    let s = |dims: &[usize]| shape(n, dims, batched);
    put_i32(&dict, "hand", flat.hand, s(&[observe::MAX_HAND]))?;
    put_i32(
        &dict,
        "discard",
        flat.discard,
        s(&[2, observe::MAX_DISCARD]),
    )?;
    let deck = s(&[observe::DECK_SIZE]);
    put_i32(&dict, "decklist", flat.decklist, deck.clone())?;
    put_i32(&dict, "deck_cards", flat.deck_cards, deck)?;
    put_i32(
        &dict,
        "pokemon",
        flat.pokemon,
        s(&[2, observe::SLOTS, observe::STACK]),
    )?;
    put_i32(
        &dict,
        "energy",
        flat.energy,
        s(&[2, observe::SLOTS, observe::MAX_ENERGY]),
    )?;
    let feats = s(&[2, observe::SLOTS, observe::POKEMON_FEATS]);
    put_f32(&dict, "pokemon_feats", flat.pokemon_feats, feats)?;
    put_f32(&dict, "global", flat.global, s(&[observe::GLOBAL_FEATS]))?;
    put_i32(&dict, "stadium", flat.stadium, s(&[1]))?;
    let decision = s(&[observe::DECISION_FEATS]);
    put_i32(&dict, "decision", flat.decision, decision)?;
    put_i32(&dict, "choices", flat.choices, s(&[observe::MAX_CHOICES]))?;
    let events = s(&[observe::EVENT_ROWS, observe::EVENT_FEATS]);
    put_i32(&dict, "events", flat.events, events)?;
    put_i32(&dict, "deck_top", flat.deck_top, s(&[1]))?;
    put_i32(&dict, "deck_top_2", flat.deck_top_2, s(&[1]))?;
    put_i32(&dict, "prizes", flat.prizes, s(&[2, observe::PRIZES]))?;
    Ok(dict)
}

fn parse_deck(label: &str, text: &str) -> PyResult<Deck> {
    Deck::parse(text).map_err(|e| PyValueError::new_err(format!("deck {label}: {e}")))
}

/// Card ids from Python; `ValueError` for an id that is not a card.
fn card_ids(ids: &[i64]) -> PyResult<Vec<CardId>> {
    ids.iter()
        .map(|&i| {
            usize::try_from(i)
                .ok()
                .filter(|&i| i < all_cards().len())
                .map(|i| i as CardId)
                .ok_or_else(|| PyValueError::new_err(format!("unknown card id {i}")))
        })
        .collect()
}

#[pyclass(name = "Game")]
struct PyGame {
    game: Game,
    recorder: Option<Recorder>,
}

impl PyGame {
    /// The legal action with this code; `ValueError` otherwise.
    fn action_at(&self, i: i64) -> PyResult<Action> {
        usize::try_from(i)
            .ok()
            .and_then(|index| self.game.action_from_index(index))
            .ok_or_else(|| PyValueError::new_err(format!("action {i} is not legal now")))
    }
}

#[pymethods]
impl PyGame {
    #[new]
    #[pyo3(signature = (deck_a, deck_b, seed = 0, record = false))]
    fn new(deck_a: &str, deck_b: &str, seed: u64, record: bool) -> PyResult<PyGame> {
        let a = parse_deck("A", deck_a)?;
        let b = parse_deck("B", deck_b)?;
        let game = Game::new(&a, &b, seed).map_err(|e| PyValueError::new_err(e.to_string()))?;
        let labels = ["A".to_string(), "B".to_string()];
        let recorder = record.then(|| Recorder::new(&game, seed, labels, [&a, &b]));
        Ok(PyGame { game, recorder })
    }

    fn decision_player(&self) -> usize {
        self.game.decision_player()
    }

    fn legal_actions(&self) -> Vec<usize> {
        let mask = self.game.action_mask();
        (0..mask.len()).filter(|&i| mask[i]).collect()
    }

    fn action_mask<'py>(&self, py: Python<'py>) -> Bound<'py, numpy::PyArray1<bool>> {
        self.game.action_mask().into_pyarray(py)
    }

    fn action_name(&self, i: i64) -> PyResult<String> {
        self.action_at(i)?;
        let index = i as usize;
        encode::action_name(&self.game.state, index)
            .ok_or_else(|| PyValueError::new_err(format!("action {i} is not legal now")))
    }

    /// Each attack of `player`'s Active as (name, why it can't be used now or None).
    fn attack_blockers(&self, player: usize) -> PyResult<Vec<(String, Option<String>)>> {
        if player > 1 {
            return Err(PyValueError::new_err(format!(
                "player {player} is not 0 or 1"
            )));
        }
        Ok(self.game.attack_blockers(player))
    }

    /// Legal actions as (index, human-facing label).
    fn legal_action_names(&self) -> Vec<(usize, String)> {
        encode::legal_action_names(&self.game.state)
    }

    /// What `player` may see (hidden-information `Step` JSON).
    fn view_json(&self, player: usize) -> PyResult<String> {
        if player > 1 {
            return Err(PyValueError::new_err("player must be 0 or 1"));
        }
        let view = player_view(&self.game.state, player);
        Ok(serde_json::to_string(&view).expect("a view always serializes"))
    }

    /// Card info map of both decks as JSON; needs `record=True`.
    fn cards_json(&self) -> PyResult<String> {
        let rec = self
            .recorder
            .as_ref()
            .ok_or_else(|| PyValueError::new_err("game was created without record=True"))?;
        Ok(rec.cards_json())
    }

    fn step(&mut self, i: i64) -> PyResult<()> {
        let action = self.action_at(i)?;
        let meta = self.recorder.as_ref().map(|_| {
            let index = encode::encode_action(&self.game.state, &action);
            (self.game.decision_player(), index)
        });
        self.game
            .step(&action)
            .map_err(|e| PyValueError::new_err(e.to_string()))?;
        if let (Some(rec), Some((actor, index))) = (self.recorder.as_mut(), meta) {
            rec.record(&self.game, actor, &action, index);
        }
        Ok(())
    }

    /// The replay so far as JSON; needs `record=True`.
    fn replay_json(&self) -> PyResult<String> {
        let rec = self
            .recorder
            .as_ref()
            .ok_or_else(|| PyValueError::new_err("game was created without record=True"))?;
        Ok(rec.snapshot(&self.game).to_json())
    }

    fn is_over(&self) -> bool {
        self.game.is_over()
    }

    /// 0 / 1 for the winner, -1 for a tie, `None` while the game is running.
    fn result(&self) -> Option<i32> {
        match self.game.result() {
            Some(GameResult::Win(player)) => Some(player as i32),
            Some(GameResult::Tie) => Some(-1),
            None => None,
        }
    }

    fn turn(&self) -> u16 {
        self.game.state.turn
    }

    fn observe<'py>(&self, py: Python<'py>, player: usize) -> PyResult<Bound<'py, PyDict>> {
        if player > 1 {
            return Err(PyValueError::new_err("player must be 0 or 1"));
        }
        obs_to_dict(py, flatten(&[self.game.observe(player)]), 1, false)
    }

    fn clone(&self) -> PyGame {
        PyGame {
            game: self.game.clone(),
            recorder: self.recorder.clone(),
        }
    }

    /// `n` clones, like `clone()` called `n` times.
    fn clone_many(&self, n: usize) -> Vec<PyGame> {
        (0..n).map(|_| self.clone()).collect()
    }

    /// Search: deals again what `player` cannot see, from `seed`; see `Game::determinize`.
    fn determinize(&mut self, player: usize, seed: u64) -> PyResult<()> {
        self.game
            .determinize(player, seed)
            .map_err(PyValueError::new_err)
    }

    /// Replay: replaces the hand, prizes and deck (top first) of a player; see `Game::set_hidden`.
    fn set_hidden(
        &mut self,
        player: usize,
        hand: Vec<i64>,
        prizes: Vec<i64>,
        deck: Vec<i64>,
    ) -> PyResult<()> {
        let (hand, prizes, deck) = (card_ids(&hand)?, card_ids(&prizes)?, card_ids(&deck)?);
        self.game
            .set_hidden(player, &hand, &prizes, &deck)
            .map_err(PyValueError::new_err)
    }

    /// Replay: the next coin flips give these results (True = heads).
    fn force_coins(&mut self, results: Vec<bool>) {
        self.game.force_coins(&results);
    }

    /// Replay: the next random picks from a hand or from face-down Prize cards take these cards.
    fn force_random_cards(&mut self, cards: Vec<i64>) -> PyResult<()> {
        self.game.force_random_cards(&card_ids(&cards)?);
        Ok(())
    }

    /// Replay: who chooses to go first or second (only right after creating the game).
    fn set_toss_winner(&mut self, player: usize) -> PyResult<()> {
        self.game
            .set_toss_winner(player)
            .map_err(PyValueError::new_err)
    }

    /// Replay: mulligans a player took (only before the deal).
    fn set_mulligans(&mut self, player: usize, n: u8) -> PyResult<()> {
        self.game
            .set_mulligans(player, n)
            .map_err(PyValueError::new_err)
    }

    /// Replay: (hand, prizes, deck top first) of a player, as lists of card ids.
    fn hidden(&self, player: usize) -> PyResult<(Vec<u16>, Vec<u16>, Vec<u16>)> {
        if player > 1 {
            return Err(PyValueError::new_err("player must be 0 or 1"));
        }
        Ok(self.game.hidden(player))
    }
}

#[pyclass(name = "VecEnv")]
struct PyVecEnv {
    env: VecEnv,
}

/// One `(deck_a, deck_b)` tuple or a list of them.
fn parse_pairs(decks: &Bound<PyAny>) -> PyResult<Vec<(Deck, Deck)>> {
    let texts: Vec<(String, String)> = match decks.extract::<(String, String)>() {
        Ok(pair) => vec![pair],
        Err(_) => decks.extract()?,
    };
    if texts.is_empty() {
        return Err(PyValueError::new_err("decks must not be empty"));
    }
    let mut pairs = Vec::new();
    for (a, b) in &texts {
        pairs.push((parse_deck("A", a)?, parse_deck("B", b)?));
    }
    Ok(pairs)
}

fn batch_to_dict<'py>(py: Python<'py>, batch: Batch) -> PyResult<Bound<'py, PyDict>> {
    let n = batch.player.len();
    let dict = obs_to_dict(py, batch.obs, n, true)?;
    let mask = batch
        .mask
        .into_pyarray(py)
        .reshape(vec![n, encode::ACTION_SPACE])?;
    dict.set_item("mask", mask)?;
    dict.set_item("player", batch.player.into_pyarray(py))?;
    put_f32(&dict, "reward", batch.reward, vec![n, 2])?;
    dict.set_item("done", batch.done.into_pyarray(py))?;
    dict.set_item("truncated", batch.truncated.into_pyarray(py))?;
    Ok(dict)
}

#[pymethods]
impl PyVecEnv {
    #[new]
    #[pyo3(signature = (decks, num_envs, seed = 0, opponent = "self", skip_forced = true))]
    fn new(
        decks: &Bound<PyAny>,
        num_envs: usize,
        seed: u64,
        opponent: &str,
        skip_forced: bool,
    ) -> PyResult<PyVecEnv> {
        let opponent = match opponent {
            "self" => Opponent::SelfPlay,
            "random" => Opponent::Random,
            other => {
                return Err(PyValueError::new_err(format!(
                    "opponent must be \"self\" or \"random\", got \"{other}\""
                )));
            }
        };
        let pairs = parse_pairs(decks)?;
        let env = VecEnv::new(pairs, num_envs, seed, opponent, skip_forced)
            .map_err(|e| PyValueError::new_err(e.to_string()))?;
        Ok(PyVecEnv { env })
    }

    /// Env i starts from a clone of `games[i]`; see `VecEnv::from_games`.
    #[staticmethod]
    #[pyo3(signature = (games, skip_forced = true))]
    fn from_games(games: Vec<PyRef<PyGame>>, skip_forced: bool) -> PyVecEnv {
        let games = games.iter().map(|g| g.game.clone()).collect();
        PyVecEnv {
            env: VecEnv::from_games(games, skip_forced),
        }
    }

    #[getter]
    fn num_envs(&self) -> usize {
        self.env.num_envs()
    }

    /// Same argument as `decks` in the constructor; `ValueError` for bad decks.
    fn set_decks(&mut self, decks: &Bound<PyAny>) -> PyResult<()> {
        if !self.env.has_decks() {
            return Err(PyValueError::new_err(
                "a VecEnv made by from_games has no decks",
            ));
        }
        let pairs = parse_pairs(decks)?;
        self.env
            .set_decks(pairs)
            .map_err(|e| PyValueError::new_err(e.to_string()))
    }

    fn reset<'py>(&mut self, py: Python<'py>) -> PyResult<Bound<'py, PyDict>> {
        let batch = py.detach(|| self.env.reset());
        batch_to_dict(py, batch)
    }

    fn step<'py>(
        &mut self,
        py: Python<'py>,
        actions: &Bound<PyAny>,
    ) -> PyResult<Bound<'py, PyDict>> {
        let actions: Vec<i64> = match actions.extract::<PyReadonlyArray1<i64>>() {
            Ok(array) => array.as_array().to_vec(),
            Err(_) => actions.extract()?,
        };
        if actions.len() != self.env.num_envs() {
            return Err(PyValueError::new_err(format!(
                "expected {} actions, got {}",
                self.env.num_envs(),
                actions.len()
            )));
        }
        if let Some(env) = actions.iter().position(|&a| a < 0) {
            return Err(PyValueError::new_err(format!(
                "env {env}: action {} is not legal",
                actions[env]
            )));
        }
        let indices: Vec<usize> = actions.iter().map(|&a| a as usize).collect();
        let batch = py
            .detach(|| self.env.step(&indices))
            .map_err(|e| PyValueError::new_err(e.to_string()))?;
        batch_to_dict(py, batch)
    }
}

/// Card name for every token: index 0 is the empty slot, index `id + 1` is card `id`.
#[pyfunction]
fn card_names() -> Vec<String> {
    let names = all_cards().iter().map(|c| c.name.clone());
    iter::once(String::new()).chain(names).collect()
}

/// The card ids of a deck list, one per card; `ValueError` for a list that does not parse.
#[pyfunction]
fn deck_cards(text: &str) -> PyResult<Vec<CardId>> {
    Ok(parse_deck("list", text)?.cards)
}

/// The compiled-in `data/cards.json`, with Special Energy `provides` filled (`cards::card_data_json`).
#[pyfunction]
fn card_data_json() -> &'static str {
    cards::card_data_json()
}

#[pymodule]
fn _core(m: &Bound<PyModule>) -> PyResult<()> {
    m.add_class::<PyGame>()?;
    m.add_class::<PyVecEnv>()?;
    m.add("ENCODING_VERSION", encode::ENCODING_VERSION)?;
    m.add("ACTION_SPACE_SIZE", encode::ACTION_SPACE)?;
    m.add("NUM_CARD_TOKENS", observe::num_card_tokens())?;
    m.add_function(wrap_pyfunction!(card_names, m)?)?;
    m.add_function(wrap_pyfunction!(card_data_json, m)?)?;
    m.add_function(wrap_pyfunction!(deck_cards, m)?)?;
    Ok(())
}
