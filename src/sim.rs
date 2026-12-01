//! Random bot and parallel simulation.

use rand::{RngExt, SeedableRng};
use rand_chacha::ChaCha8Rng;
use rayon::prelude::*;

use crate::deck::Deck;
use crate::encode::encode_action;
use crate::game::Game;
use crate::replay::{Recorder, Replay};
use crate::state::GameResult;

pub struct SimSummary {
    pub games: u32,
    pub wins: [u32; 2],
    pub ties: u32,
    pub total_turns: u64,
}

/// Plays one game to the end, picking a uniformly random legal action each time.
/// Panics if a deck is illegal (check decks with `Deck::problems` first).
pub fn play_random_game(deck_a: &Deck, deck_b: &Deck, seed: u64) -> Game {
    play_game(deck_a, deck_b, seed, false).0
}

/// Same game as `play_random_game`, also recorded (labels "A" / "B").
pub fn play_recorded_game(deck_a: &Deck, deck_b: &Deck, seed: u64) -> (Game, Replay) {
    let (game, replay) = play_game(deck_a, deck_b, seed, true);
    (game, replay.expect("recording was requested"))
}

fn play_game(deck_a: &Deck, deck_b: &Deck, seed: u64, record: bool) -> (Game, Option<Replay>) {
    let mut game = match Game::new(deck_a, deck_b, seed) {
        Ok(game) => game,
        Err(_) => panic!("decks must be legal"),
    };
    let mut recorder = record.then(|| {
        let labels = ["A".to_string(), "B".to_string()];
        Recorder::new(&game, seed, labels, [deck_a, deck_b])
    });
    let mut rng = ChaCha8Rng::seed_from_u64(seed ^ 0x9E37_79B9_7F4A_7C15);
    while !game.is_over() {
        let actions = game.legal_actions();
        let pick = &actions[rng.random_range(0..actions.len())];
        let before = recorder
            .as_ref()
            .map(|_| (game.decision_player(), encode_action(&game.state, pick)));
        // `pick` comes from `legal_actions`, so `step`'s legality check would only repeat it.
        game.step_trusted(pick);
        if let (Some(rec), Some((actor, index))) = (recorder.as_mut(), before) {
            rec.record(&game, actor, pick, index);
        }
    }
    let replay = recorder.map(|r| r.finish(&game));
    (game, replay)
}

/// Game `i` uses seed `seed + i`, so the result does not depend on thread count.
pub fn simulate(deck_a: &Deck, deck_b: &Deck, games: u32, seed: u64) -> SimSummary {
    let results: Vec<(Option<GameResult>, u16)> = (0..games)
        .into_par_iter()
        .map(|i| {
            let game = play_random_game(deck_a, deck_b, seed + i as u64);
            (game.result(), game.state.turn)
        })
        .collect();
    let mut summary = SimSummary {
        games,
        wins: [0, 0],
        ties: 0,
        total_turns: 0,
    };
    for (result, turns) in results {
        summary.total_turns += turns as u64;
        match result {
            Some(GameResult::Win(p)) => summary.wins[p] += 1,
            _ => summary.ties += 1,
        }
    }
    summary
}
