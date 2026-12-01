//! Command line: `pkm-engine-cli simulate A B`, `check DECK` and `status [DECK]`.

use std::cmp::Reverse;
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;
use std::process::ExitCode;
use std::time::Instant;

use clap::{Parser, Subcommand};
use pkm_engine::cards::{all_cards, is_implemented, missing_texts};
use pkm_engine::deck::{Deck, DeckProblem};
use pkm_engine::game::Game;
use pkm_engine::sim::{play_recorded_game, simulate};
use pkm_engine::state::GameResult;

#[derive(Parser)]
#[command(name = "pkm-engine-cli", about = "Pokemon TCG rules engine")]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Play many random games between two decks.
    Simulate {
        deck_a: String,
        deck_b: String,
        #[arg(short = 'n', long, default_value_t = 1000)]
        games: u32,
        #[arg(long, default_value_t = 0)]
        seed: u64,
        /// Write replays of the first games (`game-<i>.json`) into this directory.
        #[arg(long)]
        replay_dir: Option<String>,
        /// How many games to record with `--replay-dir`.
        #[arg(long, default_value_t = 10)]
        replay_sample: u32,
    },
    /// Play one random game and write its replay JSON.
    Play {
        deck_a: String,
        deck_b: String,
        #[arg(long, default_value_t = 0)]
        seed: u64,
        /// Output file (default `replays/<seed>.json`).
        #[arg(long)]
        replay: Option<String>,
    },
    /// Validate a deck file.
    Check { deck: String },
    /// Show which effect texts are still missing (whole Standard, or one deck).
    Status {
        deck: Option<String>,
        /// One line per missing text of each legal card: `name<TAB>kind<TAB>text`.
        #[arg(long, conflicts_with = "deck")]
        cards: bool,
    },
}

/// Reads and parses a deck; the error is a message ready to print.
fn load_deck(path: &str) -> Result<Deck, String> {
    let text = fs::read_to_string(path).map_err(|e| format!("{path}: {e}"))?;
    Deck::parse(&text).map_err(|e| format!("{path}: {e}"))
}

fn pct(n: u32, total: u32) -> f64 {
    100.0 * n as f64 / total.max(1) as f64
}

/// Writes `game-<i>.json` for the first `sample` games (same seeds as `simulate`).
fn write_replays(a: &Deck, b: &Deck, seed: u64, dir: &str, sample: u32) -> Result<(), String> {
    fs::create_dir_all(dir).map_err(|e| format!("{dir}: {e}"))?;
    for i in 0..sample {
        let (_, replay) = play_recorded_game(a, b, seed + i as u64);
        let path = Path::new(dir).join(format!("game-{i}.json"));
        fs::write(&path, replay.to_json()).map_err(|e| format!("{}: {e}", path.display()))?;
    }
    println!("{sample} replays in {dir}");
    Ok(())
}

fn run_play(path_a: &str, path_b: &str, seed: u64, out: Option<String>) -> Result<(), String> {
    let deck_a = load_deck(path_a)?;
    let deck_b = load_deck(path_b)?;
    Game::new(&deck_a, &deck_b, seed).map_err(|e| e.to_string())?;
    let (game, replay) = play_recorded_game(&deck_a, &deck_b, seed);
    let out = out.unwrap_or_else(|| format!("replays/{seed}.json"));
    if let Some(parent) = Path::new(&out).parent() {
        fs::create_dir_all(parent).map_err(|e| format!("{out}: {e}"))?;
    }
    fs::write(&out, replay.to_json()).map_err(|e| format!("{out}: {e}"))?;
    let winner = match game.result() {
        Some(GameResult::Win(0)) => "A wins",
        Some(GameResult::Win(_)) => "B wins",
        _ => "tie",
    };
    println!("{winner} after {} turns | replay {out}", game.state.turn);
    Ok(())
}

fn run_simulate(path_a: &str, path_b: &str, games: u32, seed: u64) -> Result<(), String> {
    let deck_a = load_deck(path_a)?;
    let deck_b = load_deck(path_b)?;
    if let Err(e) = Game::new(&deck_a, &deck_b, seed) {
        return Err(e.to_string());
    }
    let start = Instant::now();
    let s = simulate(&deck_a, &deck_b, games, seed);
    let secs = start.elapsed().as_secs_f64();
    let n = s.games;
    println!("A {path_a}: {} wins ({:.1}%)", s.wins[0], pct(s.wins[0], n));
    println!("B {path_b}: {} wins ({:.1}%)", s.wins[1], pct(s.wins[1], n));
    println!(
        "ties {} ({:.1}%) | avg turns {:.1} | {n} games in {secs:.2}s ({:.0} games/s)",
        s.ties,
        pct(s.ties, n),
        s.total_turns as f64 / n.max(1) as f64,
        n as f64 / secs
    );
    Ok(())
}

fn run_check(path: &str) -> Result<(), String> {
    let deck = load_deck(path)?;
    let problems = deck.problems();
    if problems.is_empty() {
        println!("OK");
        return Ok(());
    }
    let mut lines = Vec::new();
    for p in &problems {
        match p {
            DeckProblem::NotLegal(names) | DeckProblem::NotImplemented(names) => {
                let text = p.to_string();
                lines.push(format!("{}:", text.split(": ").next().unwrap_or("")));
                for name in names {
                    lines.push(format!("  - {name}"));
                }
            }
            _ => lines.push(p.to_string()),
        }
    }
    Err(lines.join("\n"))
}

/// Missing effect texts of all legal cards, most useful first, then the totals.
fn run_status() {
    let mut unlocks: BTreeMap<&str, u32> = BTreeMap::new();
    let (mut done, mut legal) = (0, 0);
    for c in all_cards().iter().filter(|c| c.legal) {
        legal += 1;
        if is_implemented(c.id) {
            done += 1;
        }
        // A card counts once per text, even when it prints the text twice.
        let mut texts: Vec<&str> = missing_texts(c.id).into_iter().map(|(_, t)| t).collect();
        texts.sort();
        texts.dedup();
        for text in texts {
            *unlocks.entry(text).or_insert(0) += 1;
        }
    }
    let mut rows: Vec<(&str, u32)> = unlocks.into_iter().collect();
    // BTreeMap order breaks ties alphabetically (the sort is stable).
    rows.sort_by_key(|row| Reverse(row.1));
    for (text, n) in rows {
        let short: String = text.chars().take(80).collect();
        println!("{n} cards | {short}");
    }
    println!("implemented {done} / {legal} legal cards");
}

/// Every missing text of every legal card, ascending by card id: `name<TAB>kind<TAB>text`.
fn run_status_cards() {
    for c in all_cards().iter().filter(|c| c.legal) {
        for (kind, text) in missing_texts(c.id) {
            println!("{}\t{kind}\t{text}", c.name);
        }
    }
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    let result = match cli.command {
        Command::Simulate {
            deck_a,
            deck_b,
            games,
            seed,
            replay_dir,
            replay_sample,
        } => run_simulate(&deck_a, &deck_b, games, seed).and_then(|()| match replay_dir {
            Some(dir) => {
                let (a, b) = (load_deck(&deck_a)?, load_deck(&deck_b)?);
                write_replays(&a, &b, seed, &dir, replay_sample.min(games))
            }
            None => Ok(()),
        }),
        Command::Play {
            deck_a,
            deck_b,
            seed,
            replay,
        } => run_play(&deck_a, &deck_b, seed, replay),
        Command::Check { deck } => run_check(&deck),
        Command::Status { cards: true, .. } => {
            run_status_cards();
            Ok(())
        }
        Command::Status {
            deck: Some(deck), ..
        } => run_check(&deck),
        Command::Status { deck: None, .. } => {
            run_status();
            Ok(())
        }
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("{message}");
            ExitCode::FAILURE
        }
    }
}
