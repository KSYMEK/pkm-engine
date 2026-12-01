//! Release benchmark of `VecEnv::step` on the Rust side (no Python):
//! `cargo run --release --example bench_vecenv -- [envs] [steps] [deck_a deck_b]`
//! (defaults: 1024 envs, 200 steps, vanilla fire vs water; self-play, random legal actions).
//! Also prints a checksum of every returned batch: same seed and decks give the same checksum,
//! so a speed-up that changes any observation, mask or reward shows up here.

use std::env;
use std::fs;
use std::time::Instant;

use pkm_engine::deck::Deck;
use pkm_engine::encode::ACTION_SPACE;
use pkm_engine::vec_env::{Batch, Opponent, VecEnv};
use rand::{RngExt, SeedableRng};
use rand_chacha::ChaCha8Rng;

fn read(path: &str) -> Deck {
    let text = fs::read_to_string(path).unwrap_or_else(|e| panic!("{path}: {e}"));
    Deck::parse(&text).unwrap_or_else(|e| panic!("{path}: {e}"))
}

/// Folds 32-bit words into a 64-bit checksum (FNV-style).
fn fold(h: &mut u64, words: impl Iterator<Item = u32>) {
    for w in words {
        *h = (*h ^ w as u64).wrapping_mul(0x0000_0100_0000_01B3);
    }
}

fn checksum(h: &mut u64, b: &Batch) {
    let o = &b.obs;
    for v in [
        &o.hand,
        &o.discard,
        &o.decklist,
        &o.deck_cards,
        &o.pokemon,
        &o.energy,
        &o.stadium,
        &o.decision,
        &o.choices,
        &o.events,
        &b.player,
    ] {
        fold(h, v.iter().map(|&x| x as u32));
    }
    for v in [&o.pokemon_feats, &o.global, &b.reward] {
        fold(h, v.iter().map(|x| x.to_bits()));
    }
    for v in [&b.mask, &b.done, &b.truncated] {
        fold(h, v.iter().map(|&x| x as u32));
    }
}

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    let n: usize = args.first().map_or(1024, |a| a.parse().expect("envs"));
    let steps: usize = args.get(1).map_or(200, |a| a.parse().expect("steps"));
    let (a, b) = match (args.get(2), args.get(3)) {
        (Some(a), Some(b)) => (a.as_str(), b.as_str()),
        _ => ("decks/vanilla-fire.txt", "decks/vanilla-water.txt"),
    };
    let pairs = vec![(read(a), read(b))];
    let mut vec_env = VecEnv::new(pairs, n, 0, Opponent::SelfPlay, true).expect("legal decks");
    let mut rng = ChaCha8Rng::seed_from_u64(0);
    let mut batch = vec_env.reset();
    let mut sum = 0xCBF2_9CE4_8422_2325;
    checksum(&mut sum, &batch);
    let mut secs = 0.0;
    for _ in 0..steps {
        let actions: Vec<usize> = batch
            .mask
            .chunks(ACTION_SPACE)
            .map(|row| {
                let legal: Vec<usize> = (0..ACTION_SPACE).filter(|&k| row[k]).collect();
                legal[rng.random_range(0..legal.len())]
            })
            .collect();
        let t = Instant::now();
        batch = vec_env.step(&actions).expect("legal actions");
        secs += t.elapsed().as_secs_f64();
        checksum(&mut sum, &batch);
    }
    println!(
        "{n} envs x {steps} steps: {:.0} env-steps/s, {:.2} ms per step, checksum {sum:016x}",
        (n * steps) as f64 / secs,
        secs / steps as f64 * 1000.0
    );
}
