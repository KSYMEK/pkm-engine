//! Attacks that are compositions of existing operations (attack templates): conditions, draws,
//! searches of the deck and recoveries from the discard pile.

use crate::common::*;
use pkm_engine::actions::Action;
use pkm_engine::cards::{CardId, EnergyType, all_cards, card};
use pkm_engine::game::Game;
use pkm_engine::state::{EventKind, InPlay, Rotation, Slot, State};
use pkm_engine::testing::{coin_seed, energy, in_main, logged, options, print};

const ALL: [EnergyType; 24] = [
    EnergyType::Grass,
    EnergyType::Grass,
    EnergyType::Grass,
    EnergyType::Fire,
    EnergyType::Fire,
    EnergyType::Fire,
    EnergyType::Water,
    EnergyType::Water,
    EnergyType::Water,
    EnergyType::Lightning,
    EnergyType::Lightning,
    EnergyType::Lightning,
    EnergyType::Psychic,
    EnergyType::Psychic,
    EnergyType::Psychic,
    EnergyType::Fighting,
    EnergyType::Fighting,
    EnergyType::Fighting,
    EnergyType::Darkness,
    EnergyType::Darkness,
    EnergyType::Darkness,
    EnergyType::Metal,
    EnergyType::Metal,
    EnergyType::Metal,
];

fn ultra_ball() -> CardId {
    print("MEG", "131")
}

fn boss() -> CardId {
    print("MEG", "114")
}

/// `attacker` (every Energy type attached) against a Dragapult ex (no Weakness).
fn duel(attacker: CardId) -> State {
    setup(with_energy(attacker, &ALL), InPlay::new(dragapult(), 0))
}

fn go(s: State, index: u8) -> Game {
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(index)).unwrap();
    game
}

/// (poisoned, burned, rotation) of `player`'s Active Pokémon.
fn specials(game: &Game, player: usize) -> (bool, bool, Option<Rotation>) {
    let mon = game.state.players[player].active.as_ref().unwrap();
    (mon.poisoned, mon.burned, mon.rotation)
}

/// Like `go`, with the first coin (a Checkup flip, when the attack has no coin) on tails.
fn go_tails(s: State, index: u8) -> Game {
    let seed = coin_seed(&s, &Action::Attack(index), false);
    let mut game = Game::from_state(s, seed);
    game.step(&Action::Attack(index)).unwrap();
    game
}

fn conditions(game: &Game) -> usize {
    logged(game, EventKind::Condition).len()
}

/// The draws of the attack (the opponent's draw at the start of their turn follows them).
fn draws(game: &Game) -> Vec<(u8, Option<CardId>, i16)> {
    let all = logged(game, EventKind::Draw);
    all[..all.len() - 1].to_vec()
}

fn public_reveals(game: &Game) -> Vec<CardId> {
    let events = game.state.events.iter();
    let public = events.filter(|e| e.kind == EventKind::Reveal && e.private_to.is_none());
    public.filter_map(|e| e.card).collect()
}

fn pick(game: &mut Game, c: CardId) {
    game.step(&Action::ChooseCard(c)).unwrap();
}

#[test]
fn composed_condition_and_draw_attacks() {
    // Arbok TEF 101 Panic Poison: their Active is Burned, Confused and Poisoned.
    let game = go_tails(duel(print("TEF", "101")), 0);
    assert_eq!(conditions(&game), 3);
    assert_eq!(specials(&game, 1), (true, true, Some(Rotation::Confused)));
    assert_eq!(specials(&game, 0), (false, false, None));
    assert!(hits(&game, 1).is_empty());

    // Azumarill 30C 68 Body Slam: heads Paralyzes, tails only the 90 damage.
    let s = duel(print("30C", "68"));
    for heads in [true, false] {
        let seed = coin_seed(&s, &Action::Attack(0), heads);
        let mut game = Game::from_state(s.clone(), seed);
        game.step(&Action::Attack(0)).unwrap();
        assert_eq!(conditions(&game), heads as usize);
        let paralyzed = matches!(specials(&game, 1).2, Some(Rotation::Paralyzed { .. }));
        assert_eq!(paralyzed, heads);
        assert_eq!(hits(&game, 1), vec![(Some(dragapult()), 90)]);
    }

    // Accelgor JTG 13 Poisonous Ploy: Confused and Poisoned, then I switch; no Bench: no switch.
    let mut s = duel(print("JTG", "13"));
    s.players[0].bench = vec![InPlay::new(charmander(), 0)];
    let mut game = go(s, 0);
    assert_eq!(conditions(&game), 2);
    assert_eq!(specials(&game, 1), (true, false, Some(Rotation::Confused)));
    assert_eq!(hits(&game, 1), vec![(Some(dragapult()), 70)]);
    assert_eq!(game.legal_actions(), vec![mine(Slot::Bench(0))]);
    game.step(&mine(Slot::Bench(0))).unwrap();
    let active = game.state.players[0].active.as_ref().unwrap();
    assert_eq!(active.top_card(), charmander());
    let game = go(duel(print("JTG", "13")), 0);
    assert_eq!(conditions(&game), 2);
    assert_eq!(specials(&game, 1), (true, false, Some(Rotation::Confused)));
    assert!(in_main(&game));

    // Salazzle ex POR 16 Dire Nails (index 1): Burned and Poisoned, then the switch.
    let mut s = duel(print("POR", "16"));
    s.players[0].bench = vec![InPlay::new(charmander(), 0)];
    let game = go(s, 1);
    assert_eq!(conditions(&game), 2);
    assert_eq!(specials(&game, 1), (true, true, None));
    assert_eq!(hits(&game, 1), vec![(Some(dragapult()), 100)]);
    assert_eq!(game.legal_actions(), vec![mine(Slot::Bench(0))]);

    // Drapion POR 52 Hazardous Tail (index 1): 100, then 70 to itself, then Paralyzed + Poisoned.
    let game = go(duel(print("POR", "97")), 1);
    assert_eq!(hits(&game, 1), vec![(Some(dragapult()), 100)]);
    assert_eq!(hits(&game, 0), vec![(Some(print("POR", "97")), 70)]);
    assert_eq!(conditions(&game), 2);
    let (poisoned, burned, rotation) = specials(&game, 1);
    assert!(poisoned && !burned);
    assert!(matches!(rotation, Some(Rotation::Paralyzed { .. })));
    assert_eq!(specials(&game, 0), (false, false, None));

    // Munna BLK 35 Rest: Asleep and 30 healed (40 -> 10); Larry's Komala ASC 175: Asleep + draw 2.
    let mut s = duel(print("BLK", "35"));
    s.players[0].active.as_mut().unwrap().damage = 40;
    let game = go_tails(s, 0);
    assert_eq!(game.state.players[0].active.as_ref().unwrap().damage, 10);
    assert_eq!(conditions(&game), 1);
    assert_eq!(specials(&game, 0), (false, false, Some(Rotation::Asleep)));
    assert_eq!(specials(&game, 1), (false, false, None));
    let game = go_tails(duel(print("ASC", "175")), 0);
    assert_eq!(conditions(&game), 1);
    assert_eq!(specials(&game, 0), (false, false, Some(Rotation::Asleep)));
    assert_eq!(specials(&game, 1), (false, false, None));
    assert_eq!(draws(&game), vec![(0, None, 2)]);
    assert_eq!(game.state.players[0].hand.len(), 2);

    // Pikachu 30C 43 Tropical Vibes: Asleep, hand 2 -> 6.
    let mut s = duel(print("30C", "43"));
    s.players[0].hand = vec![water(); 2];
    let game = go_tails(s, 0);
    assert_eq!(conditions(&game), 1);
    assert_eq!(specials(&game, 0), (false, false, Some(Rotation::Asleep)));
    assert_eq!(game.state.players[0].hand.len(), 6);

    // Comfey SCR 63 Flower Shower: each player draws 3, me first.
    let game = go(duel(print("SCR", "63")), 0);
    assert_eq!(draws(&game), vec![(0, None, 3), (1, None, 3)]);

    // Mantine DLR 25 Make Waves: both hands into the decks, then 4 cards each.
    let mut s = duel(print("DLR", "25"));
    s.players[0].hand = vec![water(); 2];
    s.players[1].hand = vec![water(); 3];
    let game = go(s, 0);
    assert_eq!(logged(&game, EventKind::Shuffle).len(), 2);
    assert_eq!(game.state.players[0].hand.len(), 4);
    // They draw for their turn after the attack.
    assert_eq!(game.state.players[1].hand.len(), 5);
    assert_eq!(game.state.players[0].deck.len(), 8);
    assert_eq!(game.state.players[1].deck.len(), 8);

    // Klefki SSP 128 Stick 'n' Draw: discard a card, then draw 2; an empty hand draws nothing.
    let mut s = duel(print("SSP", "128"));
    s.players[0].hand = vec![water()];
    let mut game = go(s, 0);
    assert_eq!(game.legal_actions(), vec![Action::ChooseCard(water())]);
    pick(&mut game, water());
    assert_eq!(draws(&game), vec![(0, None, 2)]);
    assert_eq!(game.state.players[0].hand.len(), 2);
    let game = go(duel(print("SSP", "128")), 0);
    assert!(draws(&game).is_empty());
    assert!(in_main(&game));

    // Tropius JTG 123 Fruit Bearing: the same with 3 cards.
    let mut s = duel(print("JTG", "123"));
    s.players[0].hand = vec![water()];
    let mut game = go(s, 0);
    pick(&mut game, water());
    assert_eq!(draws(&game), vec![(0, None, 3)]);
}

/// A deck of exactly `cards` for player 0.
fn with_deck(attacker: CardId, cards: Vec<CardId>) -> State {
    let mut s = duel(attacker);
    s.players[0].deck = cards;
    s
}

/// A discard pile of exactly `cards` for player 0.
fn with_discard(attacker: CardId, cards: Vec<CardId>) -> State {
    let mut s = duel(attacker);
    s.players[0].discard = cards;
    s
}

#[test]
fn composed_search_and_recovery_attacks() {
    let mist = print("TEF", "161");
    let stadium = print("PR-SV", "45");

    // Ponyta TEF 26 Charge Energy: a Basic Energy only, public Reveal, one Shuffle.
    let s = with_deck(print("TEF", "26"), vec![water(), ultra_ball(), mist]);
    let mut game = go(s, 0);
    assert_eq!(options(&game), (vec![water()], true));
    pick(&mut game, water());
    assert_eq!(game.state.players[0].hand, vec![water()]);
    assert_eq!(public_reveals(&game), vec![water()]);
    assert_eq!(logged(&game, EventKind::Shuffle).len(), 1);
    assert!(in_main(&game));

    // Hop's Silicobra JTG 86: a Stadium.
    let s = with_deck(print("JTG", "86"), vec![water(), stadium, ultra_ball()]);
    let mut game = go(s, 0);
    assert_eq!(options(&game), (vec![stadium], true));
    pick(&mut game, stadium);
    assert_eq!(game.state.players[0].hand, vec![stadium]);
    assert_eq!(logged(&game, EventKind::Shuffle).len(), 1);

    // Pikachu 30C 37: an Energy card, Mist Energy included.
    let s = with_deck(print("30C", "37"), vec![water(), mist, ultra_ball()]);
    let mut game = go(s, 0);
    assert_eq!(options(&game), (sorted(vec![water(), mist]), true));
    pick(&mut game, mist);
    assert_eq!(game.state.players[0].hand, vec![mist]);
    assert_eq!(logged(&game, EventKind::Shuffle).len(), 1);

    // Heliolisk SSP 155 Parabolic Charge: up to 4 Energy cards.
    let s = with_deck(print("SSP", "155"), vec![water(); 6]);
    let mut game = go(s, 0);
    for _ in 0..4 {
        pick(&mut game, water());
    }
    assert_eq!(game.state.players[0].hand.len(), 4);
    assert_eq!(game.state.players[0].deck.len(), 2);
    assert_eq!(logged(&game, EventKind::Shuffle).len(), 1);
    assert!(in_main(&game));

    // Purrloin WHT 55: up to 3 Darkness Pokémon; Done stops early.
    let purrloin = print("WHT", "55");
    let s = with_deck(purrloin, vec![purrloin, froakie(), water()]);
    let mut game = go(s, 0);
    assert_eq!(options(&game), (vec![purrloin], true));
    pick(&mut game, purrloin);
    game.step(&Action::Done).unwrap();
    assert_eq!(game.state.players[0].hand, vec![purrloin]);

    // Tapu Koko SSP 65: up to 2 Lightning Pokémon.
    let koko = print("SSP", "65");
    let s = with_deck(koko, vec![koko, froakie(), charmander()]);
    let mut game = go(s, 0);
    assert_eq!(options(&game), (vec![koko], true));
    pick(&mut game, koko);
    game.step(&Action::Done).unwrap();
    assert_eq!(game.state.players[0].hand, vec![koko]);
    assert_eq!(logged(&game, EventKind::Shuffle).len(), 1);

    // Salazzle ex POR 16 Nasty Plot: up to 2 cards, no public Reveal.
    let s = with_deck(print("POR", "16"), vec![water(), ultra_ball(), froakie()]);
    let mut game = go(s, 0);
    pick(&mut game, ultra_ball());
    pick(&mut game, froakie());
    assert_eq!(game.state.players[0].hand.len(), 2);
    assert!(public_reveals(&game).is_empty());

    // Xerneas MEG 64 Geo Gate: Basic Psychic Pokémon onto the Bench.
    let s = with_deck(print("MEG", "64"), vec![latias(), froakie(), charmander()]);
    let mut game = go(s, 0);
    assert_eq!(options(&game), (vec![latias()], true));
    pick(&mut game, latias());
    game.step(&Action::Done).unwrap();
    assert_eq!(game.state.players[0].bench.len(), 1);
    assert_eq!(logged(&game, EventKind::Shuffle).len(), 1);

    // Pikachu ex 30C 53 Pika-Pika Parade: Basic Pokémon until the Bench is full.
    let s = with_deck(print("30C", "53"), vec![charmander(); 7]);
    let mut game = go(s, 0);
    for _ in 0..5 {
        pick(&mut game, charmander());
    }
    assert_eq!(game.state.players[0].bench.len(), 5);
    assert!(in_main(&game));

    // Poltchageist TWM 21 Tea Server: a Basic Grass Energy from the discard pile.
    let grass = energy(EnergyType::Grass);
    let s = with_discard(print("TWM", "21"), vec![water(), grass, ultra_ball()]);
    let mut game = go(s, 0);
    assert_eq!(options(&game), (vec![grass], false));
    pick(&mut game, grass);
    assert_eq!(game.state.players[0].hand, vec![grass]);
    assert_eq!(game.state.players[0].discard.len(), 2);

    // Phione TWM 55 Beckon: a Supporter. Dedenne SSP 87: a Trainer (Item or Supporter).
    let s = with_discard(print("TWM", "55"), vec![ultra_ball(), boss(), water()]);
    let game = go(s, 0);
    assert_eq!(options(&game), (vec![boss()], false));
    let s = with_discard(print("SSP", "87"), vec![ultra_ball(), boss(), water()]);
    let game = go(s, 0);
    assert_eq!(options(&game), (sorted(vec![ultra_ball(), boss()]), false));

    // Iron Leaves TWM 19 Recovery Net: up to 2 Pokémon into the hand.
    let pool = vec![charmander(), froakie(), water(), latias()];
    let mut game = go(with_discard(print("TWM", "19"), pool), 0);
    pick(&mut game, charmander());
    pick(&mut game, froakie());
    assert_eq!(game.state.players[0].hand, vec![charmander(), froakie()]);
    assert!(in_main(&game));

    // Ho-Oh CRI 10: up to 3 Basics onto the Bench (no Stage 2, no Energy).
    let pool = vec![charmander(), froakie(), dragapult(), water()];
    let mut game = go(with_discard(print("CRI", "10"), pool), 0);
    assert_eq!(
        options(&game),
        (sorted(vec![charmander(), froakie()]), false)
    );
    pick(&mut game, charmander());
    pick(&mut game, froakie());
    assert_eq!(game.state.players[0].bench.len(), 2);

    // Kingdra ex PR-SV 131: only Water Pokémon are offered.
    let kingdra = print("PR-SV", "131");
    let game = go(
        with_discard(kingdra, vec![charmander(), froakie(), water()]),
        0,
    );
    assert_eq!(options(&game), (vec![froakie()], false));
    // The text does not say Basic: a Stage 1 Water Pokémon (Croconaw TEF 40) is
    // offered too and lands on the Bench.
    let croconaw = print("TEF", "40");
    let pool = vec![charmander(), froakie(), croconaw];
    let mut game = go(with_discard(kingdra, pool), 0);
    assert_eq!(options(&game), (sorted(vec![froakie(), croconaw]), false));
    pick(&mut game, croconaw);
    assert_eq!(
        game.state.players[0].bench.last().map(|m| m.top_card()),
        Some(croconaw)
    );

    // Duskull SFA 18: only Duskull is offered, and it is the only name starting with "Duskull".
    let duskull = print("SFA", "18");
    let pool = vec![froakie(), duskull, print("SFA", "19")];
    let game = go(with_discard(duskull, pool), 0);
    assert_eq!(options(&game), (vec![duskull], false));
    let mut names: Vec<&str> = all_cards()
        .iter()
        .filter(|c| c.legal && c.name.starts_with("Duskull"))
        .map(|c| c.name.as_str())
        .collect();
    names.dedup();
    assert_eq!(names, vec!["Duskull"]);
    assert_eq!(card(duskull).name, "Duskull");
}
