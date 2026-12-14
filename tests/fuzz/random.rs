//! Fuzz tests on random games and random legal decks, including the program coverage floor.

use std::collections::BTreeSet;
use std::fs;

use crate::coverage::{COVERAGE_FLOOR_PERCENT, all_programs};
use crate::harness::{Mode, decks, dragapult, fuzz, meta, seeds, slowking};
use pkm_engine::deck::Deck;
use pkm_engine::game::Game;
use pkm_engine::replay::player_view;
use pkm_engine::sim::play_random_game;
use pkm_engine::state::Absent;
use pkm_engine::testing::random_deck;
use rand::{RngExt, SeedableRng};
use rand_chacha::ChaCha8Rng;

#[test]
fn random_games_keep_invariants() {
    let (fire, water) = decks();
    fuzz(&fire, &water, 2000, Mode::Uniform);
}

#[test]
fn random_decks_are_legal() {
    for seed in 0..200 {
        let deck = random_deck(seed);
        assert_eq!(deck.cards.len(), 60);
        assert_eq!(deck.cards, random_deck(seed).cards, "same seed, same deck");
    }
    assert_ne!(
        random_deck(0).cards,
        random_deck(1).cards,
        "the seed picks the deck"
    );
}

/// Games between random legal decks drawn from every implemented card. Reports how many of the
/// implemented attack / Trainer / activated-Ability programs ran at least once.
#[test]
fn random_decks_keep_invariants() {
    let n = seeds(100, 10000);
    let mut ran = BTreeSet::new();
    // Rarely reached ops; the release run asserts that each ran at least once.
    let mut rare = [0u64; 6];
    let names = [
        "attach_any",
        "may_for",
        "effect_ko",
        "marker_boost",
        "retaliate",
        "take_prize",
    ];
    for s in 0..n {
        let (a, b) = (random_deck(2 * s), random_deck(2 * s + 1));
        for mode in [Mode::Uniform, Mode::Attacker] {
            let stats = fuzz(&a, &b, 1, mode);
            for (total, name) in rare.iter_mut().zip(names) {
                *total += stats.count(name);
            }
            ran.extend(stats.ran.0);
        }
    }
    println!(
        "rare op stats: {:?}",
        names.iter().zip(rare).collect::<Vec<_>>()
    );
    let all = all_programs();
    let never: Vec<&String> = all.difference(&ran).collect();
    // Only programs of `all` count: `ran` may also hold keys outside it.
    let covered = all.intersection(&ran).count();
    println!("programs run: {covered}/{}; never ran:", all.len());
    for k in &never {
        println!("  {k}");
    }
    if !cfg!(debug_assertions) {
        // Floor measured at the first release run; raise it, never lower it.
        for (name, n) in names.iter().zip(rare) {
            assert!(n > 0, "no {name} over the whole run");
        }
        assert!(
            covered * 100 >= all.len() * COVERAGE_FLOOR_PERCENT,
            "coverage dropped"
        );
    }
}

/// `State::absent` (what neither decklist has) only skips work: the same game with every bit
/// cleared (every hook runs) is the same game step for step, and no observation or view differs.
#[test]
fn absent_bits_change_nothing() {
    let (fire, water) = decks();
    let fossils = fs::read_to_string("decks/vanilla-fire.txt")
        .unwrap()
        .replace(
            "36 Basic Fire Energy SVE 2",
            "32 Basic Fire Energy SVE 2\n4 Antique Cover Fossil SCR 129",
        );
    let fossils = Deck::parse(&fossils).unwrap();
    // Energy units: Prism, Neo Upper, Luminous, Ignition, Jet and Team Rocket's, Legacy and the typed Special Energy, and Meganium's Wild Growth.
    let units = fs::read_to_string("decks/vanilla-fire.txt")
        .unwrap()
        .replace(
            "4 Torchic JTG 22
4 Combusken JTG 23",
            "3 Chikorita MEG 8
3 Bayleef MEG 9
2 Meganium MEG 10",
        )
        .replace(
            "36 Basic Fire Energy SVE 2",
            "7 Basic Fire Energy SVE 2
1 Rocky Fighting Energy POR 87
1 Bubbly Water Energy CRI 84
2 Nitro Fire Energy CRI 86
1 Shadowy Darkness Energy PBL 83
2 Voltaic Lightning Energy PBL 84
3 Ignition Energy WHT 86
2 Jet Energy SSP 252
1 Team Rocket's Energy DRI 182
8 Grass Energy MEE 9
3 Prism Energy BLK 86
             1 Neo Upper Energy TEF 162
4 Luminous Energy TWM 226",
        );
    // Legacy Energy is an ACE SPEC like Neo Upper Energy: its own deck, with the typed Energy.
    let legacy = fs::read_to_string("decks/vanilla-fire.txt")
        .unwrap()
        .replace(
            "36 Basic Fire Energy SVE 2",
            "24 Basic Fire Energy SVE 2
1 Legacy Energy TWM 167
2 Rocky Fighting Energy POR 87
2 Bubbly Water Energy CRI 84
2 Nitro Fire Energy CRI 86
2 Shadowy Darkness Energy PBL 83
3 Voltaic Lightning Energy PBL 84",
        );
    let legacy = Deck::parse(&legacy).unwrap();
    // Retreat Cost sources: Agile and Melt Away, Wimpod, Rescue Board, Gravity Gemstone,
    // Paradise Resort and Magnetic Metal Energy.
    let retreat = fs::read_to_string("decks/vanilla-fire.txt")
        .unwrap()
        .replace(
            "4 Torchic JTG 22
4 Combusken JTG 23",
            "4 Wimpod DLR 10
4 Beldum TEF 113",
        )
        .replace("4 Charmander ASC 20", "4 Charmander PFL 11")
        .replace(
            "Energy: 36
36 Basic Fire Energy SVE 2",
            "Trainer: 12
4 Rescue Board TEF 159
4 Gravity Gemstone SCR 137
4 Paradise Resort PR-SV 45
Energy: 24
20 Basic Fire Energy SVE 2
4 Magnetic Metal Energy CRI 85",
        );
    let retreat = Deck::parse(&retreat).unwrap();
    let units = Deck::parse(&units).unwrap();
    // Pokémon Checkup extras: Pecharunt, Snorlax and Perilous Jungle.
    let checkup = fs::read_to_string("decks/vanilla-fire.txt")
        .unwrap()
        .replace(
            "4 Torchic JTG 22
4 Combusken JTG 23",
            "4 Pecharunt PR-SV 129
4 Snorlax 30C 119",
        )
        .replace(
            "Energy: 36
36 Basic Fire Energy SVE 2",
            "Trainer: 4
4 Perilous Jungle TEF 156
Energy: 32
32 Basic Fire Energy SVE 2",
        );
    let checkup = Deck::parse(&checkup).unwrap();
    let all = |a: bool| Absent {
        fossils: a,
        ace_lock: a,
        type_hp_energy: a,
        unit_changers: a,
        retreat_sources: a,
        checkup_extras: a,
    };
    let only =
        |fossils, ace_lock, type_hp_energy, unit_changers, retreat_sources, checkup_extras| {
            Absent {
                fossils,
                ace_lock,
                type_hp_energy,
                unit_changers,
                retreat_sources,
                checkup_extras,
            }
        };
    let mut pairs = vec![
        (fire.clone(), water.clone(), Some(all(true))),
        (
            fossils,
            water.clone(),
            Some(only(false, true, true, true, true, true)),
        ),
        // Growing Grass Energy, and Genesect's ACE Nullifier.
        (
            meta("crustle"),
            meta("alakazam"),
            Some(only(true, false, false, true, true, true)),
        ),
        (
            units,
            water.clone(),
            Some(only(true, true, true, false, true, true)),
        ),
        (
            retreat,
            water.clone(),
            Some(only(true, true, true, true, false, true)),
        ),
        (
            legacy,
            water.clone(),
            Some(only(true, true, true, false, true, true)),
        ),
        (
            checkup,
            water,
            Some(only(true, true, true, true, true, false)),
        ),
        (dragapult(), slowking(), Some(all(true))),
    ];
    for s in 0..seeds(6, 200) {
        pairs.push((random_deck(2 * s), random_deck(2 * s + 1), None));
    }
    for (seed, (a, b, want)) in pairs.iter().enumerate() {
        let seed = seed as u64;
        let mut game = Game::new(a, b, seed).unwrap();
        if let Some(want) = want {
            assert_eq!(game.state.absent, *want, "pair {seed}");
        }
        let mut every_hook = game.clone();
        every_hook.state.absent = all(false);
        let mut rng = ChaCha8Rng::seed_from_u64(seed);
        while !game.is_over() {
            let legal = game.legal_actions();
            assert_eq!(legal, every_hook.legal_actions(), "pair {seed}");
            for p in 0..2 {
                assert_eq!(game.observe(p), every_hook.observe(p));
                assert_eq!(
                    player_view(&game.state, p),
                    player_view(&every_hook.state, p)
                );
            }
            let pick = &legal[rng.random_range(0..legal.len())];
            game.step(pick).unwrap();
            every_hook.step(pick).unwrap();
            let mut same = game.state.clone();
            same.absent = all(false);
            assert_eq!(same, every_hook.state, "pair {seed}");
        }
    }
}

#[test]
fn same_seed_same_game() {
    let (fire, water) = decks();
    let a = play_random_game(&fire, &water, 42);
    let b = play_random_game(&fire, &water, 42);
    assert!(a.is_over());
    assert_eq!(a.state, b.state);
}
