//! The `play` and `simulate` commands of `pkm-engine-cli`: the replay files they write.

use std::env;
use std::fs;
use std::process::Command;

use pkm_engine::replay::Replay;

#[test]
fn play_writes_a_valid_replay() {
    let dir = env::temp_dir().join("pkm-engine-cli-play-test");
    fs::create_dir_all(&dir).unwrap();
    let out = dir.join("g.json");
    let status = Command::new(env!("CARGO_BIN_EXE_pkm-engine-cli"))
        .args(["play", "decks/vanilla-fire.txt", "decks/vanilla-water.txt"])
        .args(["--seed", "3", "--replay", out.to_str().unwrap()])
        .status()
        .unwrap();
    assert!(status.success());
    let replay: Replay = serde_json::from_str(&fs::read_to_string(&out).unwrap()).unwrap();
    assert_eq!(replay.version, 1);
    assert_eq!(replay.seed, 3);
    assert_eq!(replay.labels, ["A", "B"]);
    assert!(replay.steps.len() > 10 && replay.result.is_some());
}

#[test]
fn simulate_writes_only_sampled_replays() {
    let dir = env::temp_dir().join("pkm-engine-cli-sim-test");
    let _ = fs::remove_dir_all(&dir);
    let status = Command::new(env!("CARGO_BIN_EXE_pkm-engine-cli"))
        .args([
            "simulate",
            "decks/vanilla-fire.txt",
            "decks/vanilla-water.txt",
            "-n",
            "5",
        ])
        .args([
            "--replay-dir",
            dir.to_str().unwrap(),
            "--replay-sample",
            "2",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    assert!(dir.join("game-0.json").exists() && dir.join("game-1.json").exists());
    assert!(!dir.join("game-2.json").exists());
}
