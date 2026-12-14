//! Attacks that are compositions of existing operations (attack templates): conditions, draws,
//! searches of the deck and recoveries from the discard pile.

use crate::common::*;
use pkm_engine::actions::Action;
use pkm_engine::cards::{CardId, EnergyType, all_cards, card};
use pkm_engine::effects::MarkerKind;
use pkm_engine::game::Game;
use pkm_engine::observe::token;
use pkm_engine::state::{EventKind, InPlay, Rotation, Slot, State};
use pkm_engine::testing::{coin_seed, energy, in_main, in_play, logged, options, print};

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

fn done(game: &mut Game) {
    game.step(&Action::Done).unwrap();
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

    // Ho-Oh CRI 10: up to 3 Basics onto the Bench (no Stage 2, no Energy); an attack's "up to"
    // may take none.
    let pool = vec![charmander(), froakie(), dragapult(), water()];
    let mut game = go(with_discard(print("CRI", "10"), pool), 0);
    assert_eq!(
        options(&game),
        (sorted(vec![charmander(), froakie()]), true)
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
    assert_eq!(options(&game), (vec![froakie()], true));
    // The text does not say Basic: a Stage 1 Water Pokémon (Croconaw TEF 40) is
    // offered too and lands on the Bench.
    let croconaw = print("TEF", "40");
    let pool = vec![charmander(), froakie(), croconaw];
    let mut game = go(with_discard(kingdra, pool), 0);
    assert_eq!(options(&game), (sorted(vec![froakie(), croconaw]), true));
    pick(&mut game, croconaw);
    assert_eq!(
        game.state.players[0].bench.last().map(|m| m.top_card()),
        Some(croconaw)
    );

    // Duskull SFA 18: only Duskull is offered, and it is the only name starting with "Duskull".
    let duskull = print("SFA", "18");
    let pool = vec![froakie(), duskull, print("SFA", "19")];
    let game = go(with_discard(duskull, pool), 0);
    assert_eq!(options(&game), (vec![duskull], true));
    let mut names: Vec<&str> = all_cards()
        .iter()
        .filter(|c| c.legal && c.name.starts_with("Duskull"))
        .map(|c| c.name.as_str())
        .collect();
    names.dedup();
    assert_eq!(names, vec!["Duskull"]);
    assert_eq!(card(duskull).name, "Duskull");
}

/// Player 0's Bench: one Charmander per entry, each with that much damage.
fn bench_with_damage(s: &mut State, damage: &[u16]) {
    s.players[0].bench = damage
        .iter()
        .map(|&d| {
            let mut mon = InPlay::new(charmander(), 0);
            mon.damage = d;
            mon
        })
        .collect();
}

fn bench_damage(game: &Game) -> Vec<u16> {
    let bench = &game.state.players[0].bench;
    bench.iter().map(|m| m.damage).collect()
}

#[test]
fn comforting_aroma_heals_one_benched_pokemon() {
    // Comfey 30C 77: 80 from 1 Benched Pokémon; only a damaged one is offered.
    let comfey = print("30C", "77");
    let mut s = duel(comfey);
    bench_with_damage(&mut s, &[70, 0, 30]);
    s.players[0].active.as_mut().unwrap().damage = 20;
    let mut game = go(s.clone(), 0);
    assert_eq!(
        game.legal_actions(),
        vec![mine(Slot::Bench(0)), mine(Slot::Bench(2))]
    );
    game.step(&mine(Slot::Bench(0))).unwrap();
    assert_eq!(bench_damage(&game), vec![0, 0, 30]);
    assert_eq!(
        logged(&game, EventKind::Heal),
        vec![(0, Some(charmander()), 70)]
    );
    // The Active is not a Benched Pokémon.
    assert_eq!(damage_on(&game, 0, Slot::Active), 20);
    assert_eq!(game.state.turn, 4);

    // Never below 0: 30 damage heals 30.
    let mut game = go(s, 0);
    game.step(&mine(Slot::Bench(2))).unwrap();
    assert_eq!(bench_damage(&game), vec![70, 0, 0]);

    // No damaged Benched Pokémon (or no Bench): nothing to choose, the attack just ends.
    let mut s = duel(comfey);
    bench_with_damage(&mut s, &[0, 0]);
    let game = go(s, 0);
    assert_eq!((game.state.turn, bench_damage(&game)), (4, vec![0, 0]));
    let game = go(duel(comfey), 0);
    assert_eq!(game.state.turn, 4);
}

#[test]
fn sacred_breath_discards_all_energy_then_heals_a_benched_pokemon() {
    // Ho-Oh 30C 12: all Energy off this Pokémon, then ALL damage from 1 Benched Pokémon.
    let hooh = print("30C", "12");
    let paid = [EnergyType::Fire, EnergyType::Fire, EnergyType::Water];
    let mut s = setup(with_energy(hooh, &paid), InPlay::new(dragapult(), 0));
    bench_with_damage(&mut s, &[130, 0, 40]);
    let mut game = go(s.clone(), 0);
    assert!(
        game.state.players[0]
            .active
            .as_ref()
            .unwrap()
            .energy
            .is_empty()
    );
    assert_eq!(logged(&game, EventKind::Discard).len(), 3);
    assert_eq!(
        game.legal_actions(),
        vec![mine(Slot::Bench(0)), mine(Slot::Bench(2))]
    );
    game.step(&mine(Slot::Bench(0))).unwrap();
    assert_eq!(bench_damage(&game), vec![0, 0, 40]);
    assert_eq!(game.state.turn, 4);

    // No damaged Benched Pokémon: the Energy still goes, nothing is asked.
    bench_with_damage(&mut s, &[0]);
    let game = go(s, 0);
    assert!(
        game.state.players[0]
            .active
            .as_ref()
            .unwrap()
            .energy
            .is_empty()
    );
    assert_eq!(game.state.turn, 4);
}

#[test]
fn moss_agate_heals_each_benched_pokemon() {
    // Leafeon ex PRE 6 (index 1): 100 from each Benched Pokémon, not the Active, not the opponent.
    let mut s = duel(print("PRE", "6"));
    bench_with_damage(&mut s, &[150, 30, 0]);
    s.players[0].active.as_mut().unwrap().damage = 50;
    s.players[1].bench = vec![InPlay::new(charmander(), 0)];
    s.players[1].bench[0].damage = 60;
    let game = go(s, 1);
    assert_eq!(bench_damage(&game), vec![50, 0, 0]);
    assert_eq!(damage_on(&game, 0, Slot::Active), 50);
    assert_eq!(game.state.players[1].bench[0].damage, 60);
    let values: Vec<i16> = logged(&game, EventKind::Heal).iter().map(|h| h.2).collect();
    assert_eq!(values, vec![100, 30]);
    assert_eq!(game.state.turn, 4);
}

#[test]
fn spreading_light_and_flock_bench_named_pokemon() {
    // Lampent PBL 37: up to 3 Pokémon named Lampent (any printing, Stage 1 too), Bench room permitting.
    let (lampent, lampent2) = (print("PBL", "37"), print("TWM", "37"));
    let deck = vec![water(), lampent, lampent2, lampent, froakie(), charmander()];
    let mut game = go(with_deck(lampent, deck.clone()), 0);
    assert_eq!(options(&game), (sorted(vec![lampent, lampent2]), true));
    pick(&mut game, lampent);
    pick(&mut game, lampent2);
    pick(&mut game, lampent);
    // Three found: the search is over, one Shuffle, no other card moved.
    assert_eq!(game.state.players[0].bench.len(), 3);
    assert_eq!(logged(&game, EventKind::Shuffle).len(), 1);
    assert_eq!(game.state.players[0].deck.len(), 3);
    assert_eq!(game.state.turn, 4);

    // A Bench with room for one takes one.
    let mut s = with_deck(lampent, deck);
    bench_with_damage(&mut s, &[0, 0, 0, 0]);
    let mut game = go(s, 0);
    pick(&mut game, lampent);
    assert_eq!(game.state.turn, 4);
    assert_eq!(game.state.players[0].bench.len(), 5);

    // Froakie TWM 56: up to 2 Froakie, any printing; Done ends early.
    let froakie2 = print("TWM", "56");
    let deck = vec![water(), froakie(), froakie2, froakie2, lampent];
    let mut game = go(with_deck(froakie2, deck), 0);
    assert_eq!(options(&game), (sorted(vec![froakie(), froakie2]), true));
    pick(&mut game, froakie2);
    assert_eq!(options(&game), (sorted(vec![froakie(), froakie2]), true));
    game.step(&Action::Done).unwrap();
    assert_eq!(game.state.players[0].bench.len(), 1);
    assert_eq!(logged(&game, EventKind::Shuffle).len(), 1);
    assert_eq!(game.state.turn, 4);
}

#[test]
fn geonavigation_takes_up_to_two_stadiums() {
    // Xerneas 30C 76: up to 2 Stadium cards, revealed, into the hand; one Shuffle.
    let stadium = print("PR-SV", "45");
    let other = print("SFA", "54");
    let deck = vec![water(), stadium, other, ultra_ball()];
    let mut game = go(with_deck(print("30C", "76"), deck), 0);
    assert_eq!(options(&game), (sorted(vec![stadium, other]), true));
    pick(&mut game, other);
    pick(&mut game, stadium);
    assert_eq!(game.state.players[0].hand, vec![other, stadium]);
    assert_eq!(public_reveals(&game), vec![other, stadium]);
    assert_eq!(logged(&game, EventKind::Shuffle).len(), 1);
    assert_eq!(game.state.turn, 4);
}

#[test]
fn time_manipulation_puts_two_chosen_cards_on_top_known_to_the_owner() {
    // Dialga SSP 135: 2 cards, shuffle, back on top in an order of my choice.
    let dialga = print("SSP", "135");
    let cards = vec![water(), froakie(), charmander(), ultra_ball(), water()];
    let s = with_deck(dialga, cards);
    let before = s.cards_of(0).len();
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(0)).unwrap();
    // "2 cards" of any kind: exactly 2 (rulebook update of February 2026), no `Done`.
    assert_eq!(
        options(&game),
        (
            sorted(vec![water(), froakie(), charmander(), ultra_ball()]),
            false
        )
    );
    pick(&mut game, ultra_ball());
    // The held card is still counted.
    assert_eq!(game.state.cards_of(0).len(), before);
    assert_eq!(
        options(&game),
        (sorted(vec![water(), froakie(), charmander()]), false)
    );
    pick(&mut game, froakie());
    // Put back in an order of my choice: the first chosen goes on top, the last card under it.
    pick(&mut game, froakie());
    let deck = &game.state.players[0].deck;
    assert_eq!(deck.len(), 5);
    assert_eq!((deck[4], deck[3]), (froakie(), ultra_ball()));
    assert_eq!(logged(&game, EventKind::Shuffle).len(), 1);
    // The owner knows the top two cards; the opponent learns nothing.
    let (seen_by_me, theirs) = (game.observe(0), game.observe(1));
    assert_eq!(
        (seen_by_me.deck_top, seen_by_me.deck_top_2),
        (token(froakie()), token(ultra_ball()))
    );
    assert_eq!((theirs.deck_top, theirs.deck_top_2), (0, 0));
    assert_eq!(game.state.turn, 4);

    // A 1-card deck: that card is taken and goes back on top; an empty deck: nothing happens.
    let mut game = go(with_deck(dialga, vec![froakie()]), 0);
    assert_eq!(options(&game), (vec![froakie()], false));
    pick(&mut game, froakie());
    assert_eq!(game.state.players[0].deck, vec![froakie()]);
    assert_eq!(game.observe(0).deck_top, token(froakie()));
    assert_eq!(game.state.turn, 4);
    let game = go(with_deck(dialga, vec![]), 0);
    assert_eq!(game.state.turn, 4);
}

#[test]
fn reversed_clock_shuffles_pokemon_and_basic_energy_from_the_discard_pile() {
    // Dialga 30C 103: up to 3 Pokémon / Basic Energy from the discard pile into the deck.
    let special = print("TEF", "161");
    let discard = vec![
        ultra_ball(),
        special,
        froakie(),
        charmander(),
        water(),
        water(),
    ];
    let mut game = go(with_discard(print("30C", "103"), discard.clone()), 0);
    assert_eq!(
        options(&game),
        (sorted(vec![froakie(), charmander(), water()]), true)
    );
    // None shuffled in: no shuffle.
    let mut none = game.clone();
    none.step(&Action::Done).unwrap();
    assert_eq!(none.state.players[0].discard, discard);
    assert!(logged(&none, EventKind::Shuffle).is_empty());
    pick(&mut game, froakie());
    pick(&mut game, water());
    assert!(options(&game).1);
    game.step(&Action::Done).unwrap();
    let me = &game.state.players[0];
    assert_eq!(me.deck.len(), 12);
    assert_eq!(me.discard.len(), 4);
    assert_eq!(logged(&game, EventKind::Shuffle).len(), 1);
    assert_eq!(game.observe(0).deck_top, 0);
    assert_eq!(game.state.turn, 4);

    // Three picks end the search at once; the Special Energy and the Trainer are never offered.
    let mut game = go(with_discard(print("30C", "103"), discard), 0);
    pick(&mut game, froakie());
    pick(&mut game, charmander());
    pick(&mut game, water());
    let left = vec![ultra_ball(), special, water()];
    assert_eq!(game.state.players[0].discard, left);
    assert_eq!(game.state.turn, 4);

    // Nothing to shuffle in: no decision.
    let game = go(with_discard(print("30C", "103"), vec![ultra_ball()]), 0);
    assert_eq!(game.state.turn, 4);
    assert!(logged(&game, EventKind::Shuffle).is_empty());
}

#[test]
fn but_first_food_attaches_from_hand_and_heals() {
    // Snorlax TWM 136: an Energy card from the hand to this Pokémon; if you do, heal 60.
    let snorlax = print("TWM", "136");
    let fire = energy(EnergyType::Fire);
    let mut s = setup(InPlay::new(snorlax, 0), InPlay::new(dragapult(), 0));
    s.players[0].active.as_mut().unwrap().energy = vec![water()];
    s.players[0].active.as_mut().unwrap().damage = 90;
    s.players[0].hand = vec![fire, ultra_ball(), water()];
    let mut game = go(s.clone(), 0);
    assert_eq!(options(&game), (sorted(vec![fire, water()]), false));
    pick(&mut game, fire);
    let mon = game.state.players[0].active.as_ref().unwrap();
    assert_eq!((mon.energy.clone(), mon.damage), (vec![water(), fire], 30));
    assert_eq!(game.state.players[0].hand, vec![ultra_ball(), water()]);
    assert_eq!(logged(&game, EventKind::Heal), vec![(0, Some(snorlax), 60)]);
    assert_eq!(game.state.turn, 4);

    // No Energy in hand: nothing attached, nothing healed.
    s.players[0].hand = vec![ultra_ball()];
    let game = go(s, 0);
    assert_eq!(game.state.players[0].active.as_ref().unwrap().damage, 90);
    assert!(logged(&game, EventKind::Heal).is_empty());
    assert_eq!(game.state.turn, 4);
}

#[test]
fn gormandizer_attaches_basic_energy_per_heads() {
    // Snorlax POR 63: flip until tails; up to that many heads in Basic Energy from the deck onto
    // this Pokémon; shuffle.
    let (fire, grass) = (energy(EnergyType::Fire), energy(EnergyType::Grass));
    let mut s = setup(
        with_energy(print("POR", "63"), &[EnergyType::Water]),
        InPlay::new(dragapult(), 0),
    );
    s.players[0].deck = vec![
        fire,
        fire,
        fire,
        fire,
        fire,
        fire,
        grass,
        ultra_ball(),
        froakie(),
    ];
    let run = |seed: u64| {
        let mut game = Game::from_state(s.clone(), seed);
        game.step(&Action::Attack(0)).unwrap();
        game
    };
    let heads = |game: &Game| {
        let flips = logged(game, EventKind::CoinFlip);
        flips.iter().filter(|c| c.2 == 1).count()
    };
    let seed_of = |want: usize| (0..2048).find(|&seed| heads(&run(seed)) == want).unwrap();
    let energy_of = |game: &Game| {
        game.state.players[0]
            .active
            .as_ref()
            .unwrap()
            .energy
            .clone()
    };
    // 2 heads: up to 2 Basic Energy (only Energy is offered); `Done` is always allowed.
    let mut game = run(seed_of(2));
    assert_eq!(options(&game), (sorted(vec![fire, grass]), true));
    pick(&mut game, grass);
    pick(&mut game, fire);
    assert_eq!(energy_of(&game), vec![water(), grass, fire]);
    assert_eq!(logged(&game, EventKind::Shuffle).len(), 1);
    assert_eq!(game.state.turn, 4);
    // `Done` ends the search early.
    let mut game = run(seed_of(3));
    pick(&mut game, fire);
    game.step(&Action::Done).unwrap();
    assert_eq!(energy_of(&game), vec![water(), fire]);
    // 0 heads: nothing to attach; like Kaleidowaltz the text's shuffle still happens.
    let game = run(seed_of(0));
    assert_eq!(energy_of(&game), vec![water()]);
    assert_eq!(logged(&game, EventKind::Shuffle).len(), 1);
    assert_eq!(game.state.turn, 4);
}

#[test]
fn brighten_and_burn_looks_at_the_top_card_and_may_discard_it() {
    // Litwick WHT 16: look at the top card (only the owner sees it), may discard it.
    let litwick = with_energy(print("WHT", "16"), &[EnergyType::Fire]);
    let mut s = setup(litwick, InPlay::new(dragapult(), 0));
    s.players[0].deck = vec![water(), water(), ultra_ball()];
    let mut game = Game::from_state(s.clone(), 1);
    game.step(&Action::Attack(0)).unwrap();
    // The card is private to the owner (the log), and Yes / Done is asked.
    assert_eq!(game.legal_actions(), vec![Action::Yes, Action::Done]);
    let seen = |game: &Game, p: usize| {
        let o = game.observe(p);
        o.events.iter().any(|e| e[2] == token(ultra_ball()))
    };
    assert!(seen(&game, 0));
    assert!(!seen(&game, 1));
    game.step(&Action::Yes).unwrap();
    assert_eq!(game.state.players[0].discard, vec![ultra_ball()]);
    assert_eq!(game.state.players[0].deck, vec![water(), water()]);
    assert_eq!(game.observe(0).deck_top, 0);
    assert_eq!(game.state.turn, 4);

    // Declined: the card stays on top, and the owner knows it.
    let mut game = Game::from_state(s.clone(), 1);
    game.step(&Action::Attack(0)).unwrap();
    game.step(&Action::Done).unwrap();
    assert!(game.state.players[0].discard.is_empty());
    assert_eq!(game.state.players[0].deck.last(), Some(&ultra_ball()));
    assert_eq!(game.observe(0).deck_top, token(ultra_ball()));
    assert_eq!(game.observe(1).deck_top, 0);

    // An empty deck: nothing to look at, no question.
    s.players[0].deck.clear();
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(game.state.turn, 4);
}

/// A game from `s` after player 0 attacks with `index` and then answers with `answers`, using
/// the first seed whose coins land as `heads` (every CoinFlip of the attack, in order).
fn flipped_as(s: &State, index: u8, answers: &[Action], heads: &[bool]) -> Game {
    for seed in 0..4096 {
        let mut game = Game::from_state(s.clone(), seed);
        game.step(&Action::Attack(index)).unwrap();
        for a in answers {
            game.step(a).unwrap();
        }
        let flips: Vec<bool> = logged(&game, EventKind::CoinFlip)
            .iter()
            .map(|c| c.2 == 1)
            .collect();
        if flips == heads {
            return game;
        }
    }
    panic!("no seed flips {heads:?}");
}

/// Plays `action` from `s` with a seed whose first coin lands on `heads`.
fn flipped(s: &State, action: &Action, heads: bool) -> Game {
    let mut game = Game::from_state(s.clone(), coin_seed(s, action, heads));
    game.step(action).unwrap();
    game
}

fn marker_kinds(game: &Game, player: usize) -> Vec<MarkerKind> {
    let mon = game.state.players[player].active.as_ref().unwrap();
    mon.markers.iter().map(|m| m.kind).collect()
}

#[test]
fn rocket_mirror_moves_all_counters_from_a_benched_team_rocket_pokemon() {
    // Team Rocket's Wobbuffet DRI 82 Rocket Mirror: Murkrow (Team Rocket's) 30 damage -> their Active.
    let wobbuffet = with_energy(
        print("DRI", "82"),
        &[EnergyType::Psychic, EnergyType::Darkness],
    );
    let mut s = setup(wobbuffet, InPlay::new(dragapult(), 0));
    let mut murkrow = InPlay::new(print("DRI", "127"), 0);
    murkrow.damage = 30;
    let mut other = InPlay::new(charmander(), 0);
    other.damage = 20;
    s.players[0].bench = vec![murkrow, other.clone()];
    let mut game = Game::from_state(s.clone(), 1);
    game.step(&Action::Attack(0)).unwrap();
    // Only the damaged Team Rocket's Pokémon is offered.
    assert_eq!(game.legal_actions(), vec![mine(Slot::Bench(0))]);
    game.step(&mine(Slot::Bench(0))).unwrap();
    game.step(&theirs(Slot::Active)).unwrap();
    // All of them move: no choice of an amount.
    assert_eq!(game.legal_actions(), vec![Action::ChooseNumber(3)]);
    game.step(&Action::ChooseNumber(3)).unwrap();
    assert_eq!(game.state.players[0].bench[0].damage, 0);
    assert_eq!(game.state.players[0].bench[1].damage, 20);
    assert_eq!(game.state.players[1].active.as_ref().unwrap().damage, 30);
    assert_eq!(game.state.turn, 4);
    // No damaged Team Rocket's Pokémon on the Bench: nothing happens.
    s.players[0].bench = vec![other];
    let game = go(s.clone(), 0);
    assert_eq!(game.state.turn, 4);
    assert_eq!(game.state.players[1].active.as_ref().unwrap().damage, 0);
    // Their Active is shielded (Mist Energy): no Pokémon has a destination, nothing is asked.
    let mut murkrow = InPlay::new(print("DRI", "127"), 0);
    murkrow.damage = 30;
    s.players[0].bench = vec![murkrow];
    s.players[1].active.as_mut().unwrap().energy = vec![print("TEF", "161")];
    let game = go(s, 0);
    assert_eq!(game.state.turn, 4);
    assert_eq!(game.state.players[0].bench[0].damage, 30);
}

#[test]
fn stunfisk_paralyzes_and_discards_an_energy_on_heads() {
    // Stunfisk SSP 64 Paralyzing Crackle (50).
    let stunfisk = with_energy(print("SSP", "64"), &[EnergyType::Lightning; 2]);
    let defender = with_energy(dragapult(), &[EnergyType::Fire, EnergyType::Psychic]);
    let s = setup(stunfisk, defender);
    let mut game = flipped(&s, &Action::Attack(0), true);
    let both = sorted(vec![energy(EnergyType::Fire), energy(EnergyType::Psychic)]);
    assert_eq!(options(&game), (both, false));
    pick(&mut game, energy(EnergyType::Fire));
    let them = game.state.players[1].active.as_ref().unwrap();
    assert_eq!(them.energy, vec![energy(EnergyType::Psychic)]);
    assert!(matches!(them.rotation, Some(Rotation::Paralyzed { .. })));
    assert_eq!(hits(&game, 1), vec![(Some(dragapult()), 50)]);
    let game = flipped(&s, &Action::Attack(0), false);
    let them = game.state.players[1].active.as_ref().unwrap();
    assert_eq!(them.energy.len(), 2);
    assert_eq!(them.rotation, None);
    assert_eq!(game.state.turn, 4);
}

#[test]
fn pouncing_trap_binds_now_and_adds_100_next_turn() {
    // Stunfisk ASC 62 Pouncing Trap (30).
    let stunfisk = with_energy(print("ASC", "62"), &[EnergyType::Lightning]);
    let defender = with_energy(dragapult(), &[EnergyType::Fire, EnergyType::Psychic]);
    let mut s = setup(stunfisk, defender);
    s.players[1].bench = vec![InPlay::new(charmander(), 0)];
    let mut game = go(s, 0);
    assert_eq!(
        marker_kinds(&game, 1),
        vec![MarkerKind::CantRetreat, MarkerKind::TakesMore(100)]
    );
    assert!(
        !game
            .legal_actions()
            .iter()
            .any(|a| matches!(a, Action::Retreat { .. }))
    );
    game.step(&Action::EndTurn).unwrap();
    assert_eq!(game.state.turn, 5);
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(
        hits(&game, 1),
        vec![(Some(dragapult()), 30), (Some(dragapult()), 130)]
    );
}

#[test]
fn slow_crunch_knocks_out_the_defender_at_the_end_of_their_next_turn() {
    // Pinsir TWM 3 Slow Crunch (0): discards its Energy; the Defending Pokémon is Knocked Out.
    let pinsir = with_energy(print("TWM", "3"), &[EnergyType::Grass, EnergyType::Fire]);
    let defender = with_energy(dragapult(), &[EnergyType::Fire]);
    let mut s = setup(pinsir, defender);
    s.players[1].bench = vec![InPlay::new(charmander(), 0)];
    let mut game = go(s.clone(), 0);
    assert!(
        game.state.players[0]
            .active
            .as_ref()
            .unwrap()
            .energy
            .is_empty()
    );
    assert_eq!(marker_kinds(&game, 1), vec![MarkerKind::KnockOutAtEnd]);
    // Still alive during their turn; Knocked Out when it ends, 2 Prize cards for Pinsir's owner.
    assert!(logged(&game, EventKind::KnockOut).is_empty());
    game.step(&Action::EndTurn).unwrap();
    assert_eq!(logged(&game, EventKind::KnockOut).len(), 1);
    assert_eq!(game.state.players[0].prizes.len(), 4);
    assert!(game.state.players[1].discard.contains(&dragapult()));

    // The Defending Pokémon retreated: it is not Knocked Out.
    let mut game = go(s, 0);
    game.step(&Action::Retreat { to: 0 }).unwrap();
    assert!(game.state.players[1].bench[0].markers.is_empty());
    game.step(&Action::EndTurn).unwrap();
    assert!(logged(&game, EventKind::KnockOut).is_empty());
    assert_eq!(game.state.players[0].prizes.len(), 6);
}

#[test]
fn nullifying_zero_flips_a_coin_for_each_of_their_pokemon() {
    // Mega Zygarde ex POR 47 Nullifying Zero: 150 to each Pokémon with heads; no Weakness for
    // the Benched (Kangaskhan is weak to Fighting).
    let zygarde = with_energy(print("POR", "47"), &[EnergyType::Fighting; 5]);
    let mut s = setup(zygarde, InPlay::new(dragapult(), 0));
    s.players[1].bench = vec![InPlay::new(kangaskhan(), 0), InPlay::new(latias(), 0)];
    let game = flipped_as(&s, 1, &[], &[true, true, false]);
    let mut damage = vec![game.state.players[1].active.as_ref().unwrap().damage];
    damage.extend(game.state.players[1].bench.iter().map(|m| m.damage));
    assert_eq!(damage, vec![150, 150, 0]);
    // Every coin is flipped before any damage is dealt.
    let kinds: Vec<EventKind> = game.state.events.iter().map(|e| e.kind).collect();
    let last_coin = kinds.iter().rposition(|&k| k == EventKind::CoinFlip);
    let first_hit = kinds.iter().position(|&k| k == EventKind::Damage);
    assert!(last_coin < first_hit);
    let game = flipped_as(&s, 1, &[], &[false, false, true]);
    assert_eq!(game.state.players[1].active.as_ref().unwrap().damage, 0);
    assert_eq!(game.state.players[1].bench[1].damage, 150);
    assert_eq!(game.state.turn, 4);
}

#[test]
fn bemusing_aroma_paralyzes_and_poisons_on_heads_confuses_on_tails() {
    // Lilligant BLK 7 Bemusing Aroma (30).
    let s = setup(
        with_energy(print("BLK", "7"), &[EnergyType::Grass]),
        InPlay::new(dragapult(), 0),
    );
    let game = flipped(&s, &Action::Attack(0), true);
    let (poisoned, _, rotation) = specials(&game, 1);
    assert!(poisoned && matches!(rotation, Some(Rotation::Paralyzed { .. })));
    let game = flipped(&s, &Action::Attack(0), false);
    assert_eq!(specials(&game, 1), (false, false, Some(Rotation::Confused)));
}

#[test]
fn upthrusting_horns_may_put_2_energy_of_a_stage_2_into_their_hand() {
    // Paldean Tauros SSP 39 Upthrusting Horns (30).
    let tauros = with_energy(print("SSP", "39"), &[EnergyType::Fighting; 2]);
    let defender = with_energy(
        dragapult(),
        &[EnergyType::Fire, EnergyType::Psychic, EnergyType::Water],
    );
    let s = setup(tauros.clone(), defender);
    let mut game = go(s.clone(), 0);
    assert_eq!(game.legal_actions(), vec![Action::Yes, Action::Done]);
    game.step(&Action::Yes).unwrap();
    pick(&mut game, energy(EnergyType::Fire));
    pick(&mut game, energy(EnergyType::Water));
    // (The opponent also drew for their turn.)
    assert_eq!(
        game.state.players[1].hand[..2],
        [energy(EnergyType::Fire), energy(EnergyType::Water)]
    );
    assert_eq!(
        game.state.players[1].active.as_ref().unwrap().energy,
        vec![energy(EnergyType::Psychic)]
    );
    // Declined: nothing moves.
    let mut game = go(s, 0);
    game.step(&Action::Done).unwrap();
    assert_eq!(game.state.players[1].hand.len(), 1);
    // "2 Energy" counts units: Neo Upper Energy on a Stage 2 provides 2, so it alone is the 2.
    let neo_upper = print("TEF", "162");
    let fire = energy(EnergyType::Fire);
    let mut defender = with_energy(dragapult(), &[]);
    defender.energy = vec![neo_upper, fire];
    let mut game = go(setup(tauros.clone(), defender), 0);
    game.step(&Action::Yes).unwrap();
    pick(&mut game, neo_upper);
    assert!(game.state.effects.is_empty());
    let opp = &game.state.players[1];
    assert_eq!(opp.active.as_ref().unwrap().energy, vec![fire]);
    assert!(opp.hand.contains(&neo_upper));
    // A Basic Pokémon: no question.
    let s = setup(tauros, with_energy(latias(), &[EnergyType::Fire]));
    let game = go(s, 0);
    assert_eq!(game.state.turn, 4);
}

#[test]
fn blocking_stomp_stops_a_basic_defender_from_attacking() {
    // Paldean Tauros SSP 101 Blocking Stomp (index 1, 90).
    let tauros = with_energy(print("SSP", "101"), &[EnergyType::Fighting; 3]);
    let game = go(setup(tauros.clone(), InPlay::new(latias(), 0)), 1);
    assert_eq!(marker_kinds(&game, 1), vec![MarkerKind::CantAttack]);
    let game = go(setup(tauros, InPlay::new(dragapult(), 0)), 1);
    assert!(marker_kinds(&game, 1).is_empty());
}

#[test]
fn target_together_flips_a_coin_for_each_tauros_in_play() {
    // Tauros CRI 69 Target Together: 50 per heads to the chosen Pokémon, 2 Tauros in play.
    let tauros = with_energy(print("CRI", "69"), &[EnergyType::Fire; 2]);
    let mut s = setup(tauros, InPlay::new(dragapult(), 0));
    s.players[0].bench = vec![
        InPlay::new(print("SSP", "39"), 0),
        InPlay::new(charmander(), 0),
    ];
    s.players[1].bench = vec![InPlay::new(kangaskhan(), 0)];
    let choose = [theirs(Slot::Bench(0))];
    let game = flipped_as(&s, 0, &choose, &[true, true]);
    assert_eq!(game.state.players[1].bench[0].damage, 100);
    let game = flipped_as(&s, 0, &choose, &[true, false]);
    assert_eq!(game.state.players[1].bench[0].damage, 50);
    let game = flipped_as(&s, 0, &[theirs(Slot::Active)], &[false, false]);
    assert_eq!(game.state.players[1].active.as_ref().unwrap().damage, 0);
    assert_eq!(game.state.turn, 4);
}

#[test]
fn land_collapse_discards_more_after_an_ancient_supporter() {
    // Great Tusk TEF 97 Land Collapse (0): 1 card, 4 with an Ancient Supporter played.
    let tusk = with_energy(print("TEF", "97"), &[EnergyType::Fighting; 2]);
    let mut s = setup(tusk, InPlay::new(dragapult(), 0));
    s.players[1].deck = vec![water(); 10];
    let game = go(s.clone(), 0);
    // The opponent also drew for their turn.
    assert_eq!(game.state.players[1].deck.len(), 8);
    assert_eq!(game.state.players[1].discard.len(), 1);
    // Explorer's Guidance TEF 147 (Ancient).
    s.flags.supporter = Some(print("TEF", "147"));
    let game = go(s.clone(), 0);
    assert_eq!(game.state.players[1].deck.len(), 5);
    assert_eq!(game.state.players[1].discard.len(), 4);
    // An ordinary Supporter does not count.
    s.flags.supporter = Some(boss());
    let game = go(s, 0);
    assert_eq!(game.state.players[1].discard.len(), 1);
}

#[test]
fn slow_crunch_knock_out_is_logged_as_counters_and_is_not_an_attack_knock_out() {
    // The end-of-turn Knock Out is like a Checkup one: Maractus (JTG 8, Exploding Needles) does
    // not react (no attack Knocked it Out), and the counters are in the log.
    let pinsir = with_energy(print("TWM", "3"), &[EnergyType::Grass, EnergyType::Fire]);
    let mut s = setup(pinsir, InPlay::new(print("JTG", "8"), 0));
    s.players[1].bench = vec![InPlay::new(charmander(), 0)];
    let mut game = go(s, 0);
    game.step(&Action::EndTurn).unwrap();
    assert_eq!(logged(&game, EventKind::KnockOut).len(), 1);
    assert!(
        logged(&game, EventKind::Counters)
            .iter()
            .any(|c| c.0 == 1 && c.2 > 0)
    );
    assert_eq!(game.state.players[0].active.as_ref().unwrap().damage, 0);
}

#[test]
fn pouncing_trap_markers_end_when_the_defending_pokemon_leaves_the_active_spot() {
    let stunfisk = with_energy(print("ASC", "62"), &[EnergyType::Lightning]);
    let mut s = setup(stunfisk, InPlay::new(dragapult(), 0));
    s.players[1].bench = vec![InPlay::new(charmander(), 0)];
    s.players[1].hand = vec![print("MEG", "130")];
    let mut game = go(s, 0);
    assert_eq!(marker_kinds(&game, 1).len(), 2);
    // A Switch moves it to the Bench: both markers are gone with it.
    game.step(&Action::PlayTrainer(print("MEG", "130")))
        .unwrap();
    game.step(&mine(Slot::Bench(0))).unwrap();
    assert!(game.state.players[1].bench[0].markers.is_empty());
    assert!(marker_kinds(&game, 1).is_empty());
}

#[test]
fn slow_crunch_knock_out_is_not_healed_away_by_a_sleeping_snorlax() {
    // Snorlax 30C 119 (Good Sleep) heals all damage in the Checkup while Asleep, but Slow Crunch's
    // Knock Out still happens.
    let asleep = |g: &Game| {
        g.state.players[1].active.as_ref().map(|m| m.rotation) == Some(Some(Rotation::Asleep))
    };
    let mut tested = 0;
    for seed in 0..60 {
        let pinsir = with_energy(print("TWM", "3"), &[EnergyType::Grass, EnergyType::Fire]);
        let mut snorlax = InPlay::new(print("30C", "119"), 0);
        snorlax.rotation = Some(Rotation::Asleep);
        let mut s = setup(pinsir, snorlax);
        s.players[1].bench = vec![InPlay::new(charmander(), 0)];
        let mut game = Game::from_state(s, seed);
        game.step(&Action::Attack(0)).unwrap();
        if !asleep(&game) {
            continue;
        }
        game.step(&Action::EndTurn).unwrap();
        // Only the seeds where Snorlax stays Asleep through its own Checkup count.
        let koed = !logged(&game, EventKind::KnockOut).is_empty();
        if !koed && !asleep(&game) {
            continue;
        }
        tested += 1;
        assert!(koed, "seed {seed}");
    }
    assert!(tested > 0);
}

#[test]
fn flashing_spear_discards_basic_from_bench() {
    // Jolteon ex PRE 30 Flashing Spear: 60, +90 for each Basic Energy card discarded from my Bench (up to 2).
    let (fire, water_e, mist) = (
        energy(EnergyType::Fire),
        energy(EnergyType::Water),
        print("TEF", "161"),
    );
    let make = || {
        let mut s = setup(
            with_energy(print("PRE", "30"), &[EnergyType::Lightning; 2]),
            InPlay::new(dragapult(), 0),
        );
        s.players[0].bench = vec![
            in_play_with(&[fire, water_e]),
            in_play_with(&[mist]),
            in_play_with(&[fire]),
        ];
        Game::from_state(s, 1)
    };
    let mut game = make();
    game.step(&Action::Attack(0)).unwrap();
    // The Pokémon holding only a Special Energy is no option, nor is the Active.
    assert_eq!(
        game.legal_actions(),
        vec![mine(Slot::Bench(0)), mine(Slot::Bench(2)), Action::Done]
    );
    game.step(&mine(Slot::Bench(0))).unwrap();
    // The cards of that Pokémon: both are Basic.
    assert_eq!(options(&game), (sorted(vec![fire, water_e]), false));
    game.step(&Action::ChooseCard(water_e)).unwrap();
    game.step(&mine(Slot::Bench(2))).unwrap();
    game.step(&Action::ChooseCard(fire)).unwrap();
    // The cap of 2 ends the question.
    assert_eq!(hits(&game, 1), vec![(Some(dragapult()), 240)]);
    assert_eq!(game.state.players[0].discard.len(), 2);
    assert_eq!(game.state.players[0].bench[1].energy, vec![mist]);

    // One card, then Done: 150. Done at once: 60.
    let mut game = make();
    game.step(&Action::Attack(0)).unwrap();
    game.step(&mine(Slot::Bench(0))).unwrap();
    game.step(&Action::ChooseCard(fire)).unwrap();
    game.step(&Action::Done).unwrap();
    assert_eq!(hits(&game, 1), vec![(Some(dragapult()), 150)]);
    let mut game = make();
    game.step(&Action::Attack(0)).unwrap();
    game.step(&Action::Done).unwrap();
    assert_eq!(hits(&game, 1), vec![(Some(dragapult()), 60)]);
}

/// A Charmander with these cards attached.
fn in_play_with(cards: &[CardId]) -> InPlay {
    in_play(charmander(), cards)
}

#[test]
fn inferno_x_discards_fire_from_any() {
    // Mega Charizard X ex PFL 13 Inferno X: 90 for each Fire Energy discarded from my Pokémon.
    let (fire, water_e) = (energy(EnergyType::Fire), energy(EnergyType::Water));
    let make = || {
        let mut s = setup(
            with_energy(print("PFL", "13"), &[EnergyType::Fire; 2]),
            InPlay::new(dragapult(), 0),
        );
        s.players[0].active.as_mut().unwrap().energy.push(water_e);
        s.players[0].bench = vec![in_play_with(&[fire]), in_play_with(&[water_e])];
        Game::from_state(s, 1)
    };
    let mut game = make();
    game.step(&Action::Attack(0)).unwrap();
    // Only the Pokémon with a Fire Energy.
    assert_eq!(
        game.legal_actions(),
        vec![mine(Slot::Active), mine(Slot::Bench(0)), Action::Done]
    );
    game.step(&mine(Slot::Active)).unwrap();
    assert_eq!(options(&game), (vec![fire], false));
    game.step(&Action::ChooseCard(fire)).unwrap();
    game.step(&mine(Slot::Active)).unwrap();
    game.step(&Action::ChooseCard(fire)).unwrap();
    game.step(&mine(Slot::Bench(0))).unwrap();
    game.step(&Action::ChooseCard(fire)).unwrap();
    // Nothing left to discard ends the question: 3 cards.
    assert_eq!(hits(&game, 1), vec![(Some(dragapult()), 270)]);
    assert_eq!(game.state.players[0].discard, vec![fire; 3]);
    assert_eq!(game.state.players[0].bench[1].energy, vec![water_e]);

    // Done at once: nothing is discarded and no damage is dealt.
    let mut game = make();
    game.step(&Action::Attack(0)).unwrap();
    game.step(&Action::Done).unwrap();
    assert!(hits(&game, 1).is_empty());
    assert!(game.state.players[0].discard.is_empty());
}

#[test]
fn garland_ray_discards_up_to_two() {
    // Mega Diancie ex PFL 41 Garland Ray: up to 2 Energy cards from this Pokémon, 120 for each.
    let (psychic, water_e, mist) = (
        energy(EnergyType::Psychic),
        energy(EnergyType::Water),
        print("TEF", "161"),
    );
    let make = |attached: Vec<CardId>| {
        let m = in_play(print("PFL", "41"), &attached);
        let mut s = setup(m, InPlay::new(dragapult(), 0));
        // A Benched Pokémon with Energy is never an option.
        s.players[0].bench = vec![in_play_with(&[water_e])];
        Game::from_state(s, 1)
    };
    let three = vec![psychic, psychic, mist];
    let mut game = make(three.clone());
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(options(&game), (sorted(vec![psychic, mist]), true));
    game.step(&Action::ChooseCard(mist)).unwrap();
    assert_eq!(options(&game), (vec![psychic], true));
    game.step(&Action::ChooseCard(psychic)).unwrap();
    // The cap of 2 ends the question.
    assert_eq!(hits(&game, 1), vec![(Some(dragapult()), 240)]);
    assert_eq!(game.state.players[0].discard, vec![mist, psychic]);
    assert_eq!(
        game.state.players[0].active.as_ref().unwrap().energy.len(),
        1
    );

    // One card, then Done: 120. Done at once: no damage.
    let mut game = make(three.clone());
    game.step(&Action::Attack(0)).unwrap();
    game.step(&Action::ChooseCard(psychic)).unwrap();
    game.step(&Action::Done).unwrap();
    assert_eq!(hits(&game, 1), vec![(Some(dragapult()), 120)]);
    let mut game = make(three);
    game.step(&Action::Attack(0)).unwrap();
    game.step(&Action::Done).unwrap();
    assert!(hits(&game, 1).is_empty());
    assert!(game.state.players[0].discard.is_empty());
    assert_eq!(game.state.turn, 4);
    // Only 2 cards attached: both go, 240, without a question after the second.
    let mut game = make(vec![psychic, psychic]);
    game.step(&Action::Attack(0)).unwrap();
    game.step(&Action::ChooseCard(psychic)).unwrap();
    game.step(&Action::ChooseCard(psychic)).unwrap();
    assert_eq!(hits(&game, 1), vec![(Some(dragapult()), 240)]);
}

#[test]
fn poisonous_musculature_attaches_and_poisons() {
    // Okidogi ex SFA 36 Poisonous Musculature: up to 2 Basic Darkness Energy from the deck onto
    // this Pokémon, shuffle; if any were attached, this Pokémon is Poisoned.
    let (dark, fire) = (energy(EnergyType::Darkness), energy(EnergyType::Fire));
    let make = || {
        let mut s = setup(
            with_energy(print("SFA", "36"), &[EnergyType::Darkness]),
            InPlay::new(dragapult(), 0),
        );
        s.players[0].deck = vec![dark, fire, dark, dark, charmander()];
        Game::from_state(s, 1)
    };
    let mut game = make();
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(options(&game), (vec![dark], true));
    game.step(&Action::ChooseCard(dark)).unwrap();
    game.step(&Action::ChooseCard(dark)).unwrap();
    let me = &game.state.players[0];
    let okidogi = me.active.as_ref().unwrap();
    assert_eq!(okidogi.energy, vec![dark; 3]);
    assert!(okidogi.poisoned);
    assert_eq!(me.deck.len(), 3);
    assert_eq!(logged(&game, EventKind::Shuffle).len(), 1);
    assert!(hits(&game, 1).is_empty());

    // Done at once: nothing attached, no Poison, the deck is still shuffled.
    let mut game = make();
    game.step(&Action::Attack(0)).unwrap();
    game.step(&Action::Done).unwrap();
    let me = &game.state.players[0];
    assert_eq!(me.active.as_ref().unwrap().energy, vec![dark]);
    assert!(!me.active.as_ref().unwrap().poisoned);
    assert_eq!(logged(&game, EventKind::Shuffle).len(), 1);

    // One Basic Darkness Energy in the deck: it is attached, Okidogi is Poisoned.
    let mut s = setup(
        with_energy(print("SFA", "36"), &[EnergyType::Fire]),
        InPlay::new(dragapult(), 0),
    );
    s.players[0].deck = vec![fire, dark];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(0)).unwrap();
    game.step(&Action::ChooseCard(dark)).unwrap();
    game.step(&Action::Done).unwrap();
    assert!(game.state.players[0].active.as_ref().unwrap().poisoned);
}

#[test]
fn thunder_clad_works_on_first_turn() {
    // Raikou ex DLR 33 Thunder-Clad: usable on the first turn of the player who goes first;
    // an Energy card from the deck onto this Pokémon, shuffle.
    let (fire, lightning) = (energy(EnergyType::Fire), energy(EnergyType::Lightning));
    let mut s = setup(
        with_energy(print("DLR", "33"), &[EnergyType::Lightning]),
        InPlay::new(dragapult(), 0),
    );
    s.turn = 1;
    s.first_player = 0;
    s.players[0].deck = vec![charmander(), fire, lightning, fire];
    let mut game = Game::from_state(s.clone(), 1);
    assert!(game.legal_actions().contains(&Action::Attack(0)));
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(options(&game), (sorted(vec![fire, lightning]), true));
    game.step(&Action::ChooseCard(fire)).unwrap();
    // Up to 1: the question ends by itself.
    let me = &game.state.players[0];
    assert_eq!(me.active.as_ref().unwrap().energy, vec![lightning, fire]);
    assert_eq!(me.deck.len(), 3);
    assert_eq!(logged(&game, EventKind::Shuffle).len(), 1);
    assert_eq!((game.state.turn, game.state.current), (2, 1));
    // Done: no Energy attached, still shuffled.
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(0)).unwrap();
    game.step(&Action::Done).unwrap();
    assert_eq!(game.state.players[0].deck.len(), 4);
    assert_eq!(logged(&game, EventKind::Shuffle).len(), 1);
}

/// `attacker` (attack 0) searches `deck`: the decision offers `offered`; every card of `take` is picked,
/// then the Bench holds `take.len()` of them, one Shuffle, nothing else moved. A full Bench takes none.
fn bench_search(attacker: CardId, deck: Vec<CardId>, offered: Vec<CardId>, take: &[CardId]) {
    let mut game = go(with_deck(attacker, deck.clone()), 0);
    assert_eq!(options(&game), (sorted(offered), true));
    for &c in take {
        pick(&mut game, c);
    }
    let bench = &game.state.players[0].bench;
    assert_eq!(bench.iter().map(|m| m.top_card()).collect::<Vec<_>>(), take);
    assert_eq!(game.state.players[0].deck.len(), deck.len() - take.len());
    assert_eq!(logged(&game, EventKind::Shuffle).len(), 1);
    assert_eq!(game.state.turn, 4);

    // A full Bench: nothing to find.
    let mut s = with_deck(attacker, deck);
    bench_with_damage(&mut s, &[0, 0, 0, 0, 0]);
    let game = go(s, 0);
    assert_eq!(game.state.players[0].bench.len(), 5);
    assert_eq!(game.state.turn, 4);
}

#[test]
fn summoning_sign_benches_basic_stevens_pokemon() {
    // Steven's Baltoy DRI 83: up to 2 BASIC Steven's Pokémon (Claydol is Stage 1).
    let (carbink, skarmory) = (print("DRI", "86"), print("DRI", "142"));
    let (beldum, claydol) = (print("DRI", "143"), print("DRI", "84"));
    let deck = vec![water(), carbink, skarmory, beldum, claydol, charmander()];
    bench_search(
        print("DRI", "83"),
        deck,
        vec![carbink, skarmory, beldum],
        &[skarmory, carbink],
    );
}

#[test]
fn flock_benches_grubbin_of_any_printing() {
    // Grubbin TEF 18: up to 2 Grubbin, any printing.
    let (a, b, c) = (print("TEF", "18"), print("SCR", "9"), print("PBL", "2"));
    bench_search(a, vec![water(), a, b, c, froakie()], vec![a, b, c], &[b, c]);
}

#[test]
fn multiply_benches_surskit() {
    // Surskit DLR 2: up to 2 Surskit.
    let surskit = print("DLR", "2");
    let deck = vec![water(), surskit, surskit, charmander()];
    bench_search(surskit, deck, vec![surskit], &[surskit, surskit]);
}

#[test]
fn familial_march_benches_maushold() {
    // Maushold SSP 158: up to 2 Maushold (Stage 1 goes to the Bench), any printing.
    let (a, b) = (print("SSP", "158"), print("30C", "125"));
    bench_search(a, vec![water(), a, b, charmander()], vec![a, b], &[b, a]);
}

#[test]
fn parallel_placement_benches_up_to_three_charjabug() {
    // Charjabug SCR 52: up to 3 Charjabug (Stage 1), any printing.
    let (a, b, c) = (print("TEF", "55"), print("PBL", "25"), print("SCR", "52"));
    bench_search(
        c,
        vec![water(), a, b, c, froakie()],
        vec![a, b, c],
        &[a, b, c],
    );
}

#[test]
fn trials_and_trip_ulations_takes_two_transformation_tomes() {
    // Sudowoodo CRI 43: up to 2 Transformation Tome cards, revealed, into the hand.
    let tome = print("CRI", "83");
    let deck = vec![water(), tome, tome, ultra_ball()];
    let mut game = go(with_deck(print("CRI", "43"), deck), 0);
    assert_eq!(options(&game), (vec![tome], true));
    pick(&mut game, tome);
    pick(&mut game, tome);
    assert_eq!(game.state.players[0].hand, vec![tome, tome]);
    assert_eq!(public_reveals(&game), vec![tome, tome]);
    assert_eq!(logged(&game, EventKind::Shuffle).len(), 1);
    assert_eq!(game.state.turn, 4);

    // No Tome in the deck: nothing is found.
    let mut game = go(
        with_deck(print("CRI", "43"), vec![water(), ultra_ball()]),
        0,
    );
    assert_eq!(game.legal_actions(), vec![Action::Done]);
    game.step(&Action::Done).unwrap();
    assert!(game.state.players[0].hand.is_empty());
    assert_eq!(game.state.turn, 4);
}

#[test]
fn swim_together_takes_up_to_three_mistys_pokemon() {
    // Misty's Lapras DRI 50: Misty's Pokémon only (not the Supporter Misty's Vitality).
    let (psyduck, staryu) = (print("DRI", "45"), print("DRI", "46"));
    let (starmie, magikarp) = (print("DRI", "47"), print("DRI", "48"));
    let vitality = print("PBL", "80");
    let deck = vec![
        water(),
        psyduck,
        staryu,
        starmie,
        magikarp,
        vitality,
        charmander(),
    ];
    let mut game = go(with_deck(print("DRI", "50"), deck), 0);
    let offered = sorted(vec![psyduck, staryu, starmie, magikarp]);
    assert_eq!(options(&game), (offered, true));
    pick(&mut game, starmie);
    pick(&mut game, psyduck);
    game.step(&Action::Done).unwrap();
    assert_eq!(game.state.players[0].hand, vec![starmie, psyduck]);
    assert_eq!(public_reveals(&game), vec![starmie, psyduck]);
    assert_eq!(logged(&game, EventKind::Shuffle).len(), 1);
    assert_eq!(game.state.turn, 4);
}

#[test]
fn licking_catch_takes_fire_pokemon_and_basic_fire_energy() {
    // Heatmor WHT 19: any combination of Fire Pokémon and Basic Fire Energy, up to 3.
    let fire = energy(EnergyType::Fire);
    let deck = vec![water(), fire, charmander(), froakie(), ultra_ball()];
    let mut game = go(with_deck(print("WHT", "19"), deck), 0);
    assert_eq!(options(&game), (sorted(vec![fire, charmander()]), true));
    pick(&mut game, fire);
    pick(&mut game, charmander());
    game.step(&Action::Done).unwrap();
    assert_eq!(game.state.players[0].hand, vec![fire, charmander()]);
    assert_eq!(public_reveals(&game), vec![fire, charmander()]);
    assert_eq!(logged(&game, EventKind::Shuffle).len(), 1);

    // Neither in the deck: nothing is offered.
    let mut game = go(with_deck(print("WHT", "19"), vec![water(), froakie()]), 0);
    assert_eq!(game.legal_actions(), vec![Action::Done]);
    game.step(&Action::Done).unwrap();
    assert!(game.state.players[0].hand.is_empty());
    assert_eq!(game.state.turn, 4);
}

#[test]
fn scoop_water_shuffles_basic_water_energy_from_the_discard_pile() {
    // Wooper PR-SV 155: up to 3 Basic Water Energy cards from the discard pile into the deck.
    let fire = energy(EnergyType::Fire);
    let discard = vec![water(), water(), fire, water(), water()];
    let mut game = go(with_discard(print("PR-SV", "155"), discard.clone()), 0);
    assert_eq!(options(&game), (vec![water()], true));
    for _ in 0..3 {
        pick(&mut game, water());
    }
    let p = &game.state.players[0];
    assert_eq!(p.deck.len(), 13);
    assert_eq!(p.discard.len(), 2);
    assert!(p.discard.contains(&fire));
    assert_eq!(logged(&game, EventKind::Shuffle).len(), 1);
    assert_eq!(game.state.turn, 4);

    // Done after one card; no Basic Water in the discard pile: nothing, not even a Shuffle.
    let mut game = go(with_discard(print("PR-SV", "155"), discard.clone()), 0);
    pick(&mut game, water());
    game.step(&Action::Done).unwrap();
    assert_eq!(game.state.players[0].deck.len(), 11);
    // An attack's "up to" may shuffle in none (Rulings Compendium #2304); with no card shuffled
    // in, the deck is not shuffled (rulebook update of February 2026).
    let mut game = go(with_discard(print("PR-SV", "155"), discard), 0);
    game.step(&Action::Done).unwrap();
    assert_eq!(game.state.players[0].deck.len(), 10);
    assert_eq!(game.state.players[0].discard.len(), 5);
    assert!(logged(&game, EventKind::Shuffle).is_empty());
    assert_eq!(game.state.turn, 4);
    let game = go(
        with_discard(print("PR-SV", "155"), vec![fire, charmander()]),
        0,
    );
    assert_eq!(game.state.players[0].deck.len(), 10);
    assert!(logged(&game, EventKind::Shuffle).is_empty());
    assert_eq!(game.state.turn, 4);
}

#[test]
fn volt_switch_swaps_only_with_a_benched_lightning_pokemon() {
    // Vikavolt SCR 53: 90, then switch with a Benched Lightning Pokémon only.
    let charjabug = print("SCR", "52");
    let mut s = duel(print("SCR", "53"));
    s.players[0].bench = vec![InPlay::new(charmander(), 0), InPlay::new(charjabug, 0)];
    let mut game = go(s.clone(), 0);
    assert_eq!(hits(&game, 1), vec![(Some(dragapult()), 90)]);
    assert_eq!(game.legal_actions(), vec![mine(Slot::Bench(1))]);
    game.step(&mine(Slot::Bench(1))).unwrap();
    let p = &game.state.players[0];
    assert_eq!(p.active.as_ref().unwrap().top_card(), charjabug);
    assert_eq!(p.bench[1].top_card(), print("SCR", "53"));
    assert_eq!(game.state.turn, 4);

    // Only a Fire Pokémon on the Bench: no switch.
    s.players[0].bench = vec![InPlay::new(charmander(), 0)];
    let game = go(s, 0);
    let active = game.state.players[0].active.as_ref().unwrap();
    assert_eq!(active.top_card(), print("SCR", "53"));
    assert_eq!(game.state.turn, 4);
}

#[test]
fn chilling_wings_hurts_each_of_their_pokemon_and_puts_the_active_to_sleep() {
    // Frosmoth MEG 43: 20 to each of their Pokémon (the Active takes Weakness: Charmander is weak
    // to Water), none for a Benched one; their Active is Asleep.
    let frosmoth = print("MEG", "43");
    let mut s = setup(
        with_energy(frosmoth, &[EnergyType::Water]),
        InPlay::new(charmander(), 0),
    );
    s.players[1].bench = vec![InPlay::new(froakie(), 0), InPlay::new(charmander(), 0)];
    let game = go_tails(s.clone(), 0);
    assert_eq!(
        hits(&game, 1),
        vec![
            (Some(charmander()), 40),
            (Some(froakie()), 20),
            (Some(charmander()), 20)
        ]
    );
    assert_eq!(specials(&game, 1), (false, false, Some(Rotation::Asleep)));
    assert!(hits(&game, 0).is_empty());
    // No Bench: only the Active; it still falls asleep.
    s.players[1].bench.clear();
    let game = go_tails(s, 0);
    assert_eq!(hits(&game, 1), vec![(Some(charmander()), 40)]);
    assert_eq!(specials(&game, 1).2, Some(Rotation::Asleep));
}

#[test]
fn hydro_turn_counts_water_energy_then_switches() {
    // Lapras ex POR 22 Hydro Turn 30x per Water Energy (2 of 3 attached = 60), then I switch.
    let lapras = print("POR", "22");
    let mut s = setup(
        with_energy(
            lapras,
            &[EnergyType::Water, EnergyType::Water, EnergyType::Fire],
        ),
        InPlay::new(dragapult(), 0),
    );
    s.players[0].bench = vec![InPlay::new(charmander(), 0)];
    let mut game = go(s.clone(), 0);
    assert_eq!(hits(&game, 1), vec![(Some(dragapult()), 60)]);
    assert_eq!(game.legal_actions(), vec![mine(Slot::Bench(0))]);
    game.step(&mine(Slot::Bench(0))).unwrap();
    assert_eq!(
        game.state.players[0].active.as_ref().unwrap().top_card(),
        charmander()
    );
    assert_eq!(game.state.players[0].bench[0].top_card(), lapras);
    // No Bench: the damage, no switch.
    s.players[0].bench.clear();
    let game = go(s.clone(), 0);
    assert_eq!(hits(&game, 1), vec![(Some(dragapult()), 60)]);
    assert_eq!(
        game.state.players[0].active.as_ref().unwrap().top_card(),
        lapras
    );
}

#[test]
fn kaboom_needles_hurts_each_of_their_pokemon_then_itself() {
    // Ferrothorn 30C 104 (index 1): 50 to each of their Pokémon (Weakness only on the Active:
    // Dragapult has none), then 130 to itself (its 130 HP), after the damage to them.
    let ferrothorn = print("30C", "104");
    let mut s = setup(
        with_energy(ferrothorn, &[EnergyType::Metal; 2]),
        InPlay::new(dragapult(), 0),
    );
    s.players[0].bench = vec![InPlay::new(charmander(), 0)];
    s.players[1].bench = vec![InPlay::new(froakie(), 0), InPlay::new(charmander(), 0)];
    let game = go(s.clone(), 1);
    assert_eq!(
        hits(&game, 1),
        vec![
            (Some(dragapult()), 50),
            (Some(froakie()), 50),
            (Some(charmander()), 50)
        ]
    );
    let order: Vec<u8> = game
        .state
        .events
        .iter()
        .filter(|e| e.kind == EventKind::Damage)
        .map(|e| e.player)
        .collect();
    assert_eq!(order, vec![1, 1, 1, 0]);
    assert_eq!(hits(&game, 0), vec![(Some(ferrothorn), 130)]);
    // Its own 130 Knocks it Out: it is in the discard pile, they take a Prize card.
    assert!(game.state.players[0].discard.contains(&ferrothorn));
    assert_eq!(game.state.players[1].prizes.len(), 5);
    // Each of their Pokémon takes it also with an empty Bench.
    s.players[1].bench.clear();
    let game = go(s, 1);
    assert_eq!(hits(&game, 1), vec![(Some(dragapult()), 50)]);
}

#[test]
fn inviting_flowers_benches_any_number_of_basic_lillies_pokemon() {
    // Lillie's Comfey JTG 68: search for Basic Lillie's Pokémon (not the Stage 1, not Charmander),
    // onto my Bench, then shuffle. The Bench holds 5.
    let (cutiefly, clefairy) = (print("JTG", "66"), print("JTG", "56"));
    let ribombee = print("JTG", "67");
    let mut s = setup(
        with_energy(print("JTG", "68"), &[EnergyType::Water]),
        InPlay::new(dragapult(), 0),
    );
    s.players[0].deck = vec![
        water(),
        charmander(),
        ribombee,
        cutiefly,
        clefairy,
        cutiefly,
    ];
    s.players[0].bench = vec![InPlay::new(charmander(), 0)];
    let mut game = go(s.clone(), 0);
    assert_eq!(options(&game), (sorted(vec![cutiefly, clefairy]), true));
    pick(&mut game, cutiefly);
    pick(&mut game, clefairy);
    pick(&mut game, cutiefly);
    // Every Basic is out (the deck is hidden: `Done` is still offered); the Bench has 4.
    assert_eq!(options(&game), (vec![], true));
    done(&mut game);
    assert_eq!(game.state.players[0].bench.len(), 4);
    assert_eq!(logged(&game, EventKind::Shuffle).len(), 1);
    assert_eq!(game.state.players[0].deck.len(), 3);
    // Done takes fewer.
    let mut game = go(s.clone(), 0);
    pick(&mut game, clefairy);
    done(&mut game);
    assert_eq!(game.state.players[0].bench.len(), 2);
    assert_eq!(logged(&game, EventKind::Shuffle).len(), 1);
    // A full Bench: nothing to put there, nothing is asked, and the deck is not searched or
    // shuffled.
    s.players[0].bench = vec![InPlay::new(charmander(), 0); 5];
    let game = go(s, 0);
    assert_eq!(game.state.players[0].bench.len(), 5);
    assert!(logged(&game, EventKind::Shuffle).is_empty());
    assert_eq!(game.state.turn, 4);
}

#[test]
fn dream_calling_takes_any_number_of_fennel_and_reveals_them() {
    // Musharna BLK 36: any number of Fennel, revealed, into my hand; then shuffle.
    let fennel = print("BLK", "82");
    let mut s = setup(
        with_energy(print("BLK", "36"), &[EnergyType::Water]),
        InPlay::new(dragapult(), 0),
    );
    s.players[0].deck = vec![water(), fennel, ultra_ball(), fennel, fennel];
    let mut game = go(s.clone(), 0);
    assert_eq!(options(&game), (vec![fennel], true));
    pick(&mut game, fennel);
    pick(&mut game, fennel);
    pick(&mut game, fennel);
    done(&mut game);
    assert_eq!(sorted(game.state.players[0].hand.clone()), vec![fennel; 3]);
    assert_eq!(sorted(public_reveals(&game)), vec![fennel; 3]);
    assert_eq!(logged(&game, EventKind::Shuffle).len(), 1);
    assert_eq!(game.state.players[0].deck.len(), 2);
    // None in the deck: a search that finds nothing still shuffles.
    s.players[0].deck = vec![water(), ultra_ball()];
    let mut game = go(s, 0);
    assert_eq!(options(&game), (vec![], true));
    done(&mut game);
    assert!(game.state.players[0].hand.is_empty());
    assert_eq!(logged(&game, EventKind::Shuffle).len(), 1);
}

#[test]
fn inviting_kiss_benches_a_basic_and_moves_an_energy_to_it() {
    // Jynx TWM 46: a Basic Pokémon from the deck onto my Bench, shuffle; then an Energy of Jynx
    // moves to the new Benched Pokémon.
    let (jynx, lightning) = (print("TWM", "46"), energy(EnergyType::Lightning));
    let attacker = with_energy(jynx, &[EnergyType::Water, EnergyType::Lightning]);
    let mut s = setup(attacker, InPlay::new(dragapult(), 0));
    s.players[0].deck = vec![water(), froakie(), charmander()];
    let mut game = go(s.clone(), 0);
    assert_eq!(
        options(&game),
        (sorted(vec![froakie(), charmander()]), true)
    );
    pick(&mut game, froakie());
    // Any Energy attached to Jynx may move.
    assert_eq!(options(&game), (sorted(vec![water(), lightning]), false));
    pick(&mut game, lightning);
    let me = &game.state.players[0];
    assert_eq!(me.bench.len(), 1);
    assert_eq!(me.bench[0].top_card(), froakie());
    assert_eq!(me.bench[0].energy, vec![lightning]);
    assert_eq!(me.active.as_ref().unwrap().energy, vec![water()]);
    assert_eq!(logged(&game, EventKind::Shuffle).len(), 1);
    let attached: Vec<_> = logged(&game, EventKind::Attach);
    assert_eq!(attached, vec![(0, Some(lightning), 0)]);
    assert!(in_main(&game));

    // Done: no Pokémon is benched, so no Energy moves (the deck is still shuffled).
    let mut game = go(s.clone(), 0);
    done(&mut game);
    assert!(game.state.players[0].bench.is_empty());
    assert_eq!(
        game.state.players[0].active.as_ref().unwrap().energy.len(),
        2
    );
    assert_eq!(logged(&game, EventKind::Shuffle).len(), 1);
    assert!(logged(&game, EventKind::Attach).is_empty());

    // A full Bench: nothing is put there and nothing moves.
    s.players[0].bench = vec![InPlay::new(charmander(), 0); 5];
    let game = go(s, 0);
    assert!(in_main(&game));
    assert_eq!(
        game.state.players[0].active.as_ref().unwrap().energy.len(),
        2
    );
    assert!(
        game.state.players[0]
            .bench
            .iter()
            .all(|b| b.energy.is_empty())
    );
}

#[test]
fn chirp_takes_up_to_two_pokemon_with_fighting_resistance() {
    // Fletchling POR 66, Chimecho TWM 85 and Jynx MEG 57 resist Fighting; Charmander and
    // Dragapult ex do not.
    let (fletchling, chimecho, jynx) = (print("POR", "66"), print("TWM", "85"), print("MEG", "57"));
    let mut s = setup(
        with_energy(fletchling, &[EnergyType::Water]),
        InPlay::new(dragapult(), 0),
    );
    s.players[0].deck = vec![
        water(),
        charmander(),
        chimecho,
        dragapult(),
        jynx,
        fletchling,
    ];
    let mut game = go(s.clone(), 0);
    assert_eq!(
        options(&game),
        (sorted(vec![chimecho, jynx, fletchling]), true)
    );
    pick(&mut game, chimecho);
    pick(&mut game, fletchling);
    // Two are the most.
    assert_eq!(
        sorted(game.state.players[0].hand.clone()),
        sorted(vec![chimecho, fletchling])
    );
    assert_eq!(
        sorted(public_reveals(&game)),
        sorted(vec![chimecho, fletchling])
    );
    assert_eq!(logged(&game, EventKind::Shuffle).len(), 1);
    assert_eq!(game.state.players[0].deck.len(), 4);

    // Done after the first; none in the deck: nothing found, still shuffled.
    let mut game = go(s.clone(), 0);
    pick(&mut game, jynx);
    done(&mut game);
    assert_eq!(game.state.players[0].hand, vec![jynx]);
    s.players[0].deck = vec![water(), charmander(), dragapult()];
    let mut game = go(s, 0);
    assert_eq!(options(&game), (vec![], true));
    done(&mut game);
    assert!(game.state.players[0].hand.is_empty());
    assert_eq!(logged(&game, EventKind::Shuffle).len(), 1);
}

#[test]
fn colorful_confection_takes_pokemon_of_the_types_of_attached_basic_energy() {
    // Alcremie SCR 65 (Psychic) with a Basic Water and a Basic Fire Energy and a Prism Energy
    // (not a Basic Energy: its types don't count). Water and Fire Pokémon are found, any stage.
    let (alcremie, prism, chimecho) = (print("SCR", "65"), print("BLK", "86"), print("TWM", "85"));
    let mut attacker = with_energy(alcremie, &[EnergyType::Water, EnergyType::Fire]);
    attacker.energy.push(prism);
    let mut s = setup(attacker, InPlay::new(dragapult(), 0));
    s.players[0].deck = vec![
        water(),
        chimecho,
        froakie(),
        charmander(),
        dragapult(),
        froakie(),
    ];
    let mut game = go(s.clone(), 0);
    assert_eq!(
        options(&game),
        (sorted(vec![froakie(), charmander()]), true)
    );
    pick(&mut game, charmander());
    pick(&mut game, froakie());
    pick(&mut game, froakie());
    done(&mut game);
    assert_eq!(
        sorted(game.state.players[0].hand.clone()),
        sorted(vec![charmander(), froakie(), froakie()])
    );
    assert_eq!(public_reveals(&game).len(), 3);
    assert_eq!(logged(&game, EventKind::Shuffle).len(), 1);

    // Only a Prism Energy attached: no Basic Energy, no type, nothing to find.
    s.players[0].active = Some(InPlay {
        energy: vec![prism],
        ..InPlay::new(alcremie, 0)
    });
    let mut game = go(s, 0);
    assert_eq!(options(&game), (vec![], true));
    done(&mut game);
    assert!(game.state.players[0].hand.is_empty());
    assert_eq!(logged(&game, EventKind::Shuffle).len(), 1);
}

#[test]
fn roto_call_benches_any_number_of_pokemon_with_rotom_in_the_name() {
    // Rotom ASC 92 Roto Call: any number of Pokémon with "Rotom" in the name (also Fan Rotom
    // and Rotom ex, not Charmander), onto my Bench; then shuffle.
    let (rotom, fan, rotom_ex) = (print("ASC", "92"), print("SCR", "118"), print("PFL", "29"));
    let mut s = setup(
        with_energy(rotom, &[EnergyType::Water]),
        InPlay::new(dragapult(), 0),
    );
    s.players[0].deck = vec![water(), charmander(), rotom, fan, rotom_ex, rotom];
    let mut game = go(s.clone(), 0);
    assert_eq!(options(&game), (sorted(vec![rotom, fan, rotom_ex]), true));
    pick(&mut game, fan);
    pick(&mut game, rotom_ex);
    done(&mut game);
    let me = &game.state.players[0];
    let benched: Vec<CardId> = me.bench.iter().map(|m| m.top_card()).collect();
    assert_eq!(benched, vec![fan, rotom_ex]);
    assert_eq!(me.deck.len(), 4);
    assert_eq!(logged(&game, EventKind::Shuffle).len(), 1);

    // A Bench with room for one: only one Rotom fits, then nothing more is asked.
    s.players[0].bench = vec![InPlay::new(charmander(), 0); 4];
    let mut game = go(s.clone(), 0);
    pick(&mut game, fan);
    assert_eq!(game.state.players[0].bench.len(), 5);
    assert_eq!(game.state.turn, 4);

    // No Rotom in the deck: nothing to take.
    s.players[0].bench.clear();
    s.players[0].deck = vec![water(), charmander()];
    let mut game = go(s, 0);
    assert_eq!(options(&game), (vec![], true));
    done(&mut game);
    assert!(game.state.players[0].bench.is_empty());
}

#[test]
fn discard_energy_then_paralyze_their_active() {
    // Regice ex ASC 48 Ice Prison (index 1): 2 chosen Energy go; Weavile SFA 14 Hail Claw (index
    // 1): all of its Energy go. Both paralyze their Active after the damage.
    let water = EnergyType::Water;
    let s = setup(
        with_energy(print("ASC", "48"), &[water; 4]),
        InPlay::new(dragapult(), 0),
    );
    let mut game = go(s.clone(), 1);
    pick(&mut game, energy(water));
    pick(&mut game, energy(water));
    assert_eq!(game.state.players[0].discard.len(), 2);
    assert_eq!(
        game.state.players[0].active.as_ref().unwrap().energy.len(),
        2
    );
    assert_eq!(hits(&game, 1), vec![(Some(dragapult()), 140)]);
    assert!(matches!(
        specials(&game, 1).2,
        Some(Rotation::Paralyzed { .. })
    ));

    let types = [water, water, EnergyType::Fire];
    let s = setup(
        with_energy(print("SFA", "14"), &types),
        InPlay::new(dragapult(), 0),
    );
    let game = go(s.clone(), 1);
    assert!(in_main(&game));
    assert!(
        game.state.players[0]
            .active
            .as_ref()
            .unwrap()
            .energy
            .is_empty()
    );
    assert_eq!(game.state.players[0].discard.len(), 3);
    assert_eq!(hits(&game, 1), vec![(Some(dragapult()), 70)]);
    assert!(matches!(
        specials(&game, 1).2,
        Some(Rotation::Paralyzed { .. })
    ));

    // Mist Energy stops the Paralysis; the Energy is still discarded and the damage is done.
    let mut shielded = s;
    shielded.players[1].active.as_mut().unwrap().energy = vec![print("TEF", "161")];
    let game = go(shielded, 1);
    assert_eq!(specials(&game, 1).2, None);
    assert_eq!(game.state.players[0].discard.len(), 3);
}

#[test]
fn pull_switches_a_benched_pokemon_in_on_heads() {
    // Drifloon MEP 5 Pull: heads, a chosen Benched Pokémon of theirs becomes Active.
    let drifloon = print("MEP", "5");
    let mut s = setup(
        with_energy(drifloon, &[EnergyType::Psychic]),
        InPlay::new(dragapult(), 0),
    );
    s.players[1].bench = vec![InPlay::new(froakie(), 0), InPlay::new(kangaskhan(), 0)];
    let attack = Action::Attack(0);

    let heads = coin_seed(&s, &attack, true);
    let mut game = Game::from_state(s.clone(), heads);
    game.step(&attack).unwrap();
    assert_eq!(
        game.legal_actions(),
        vec![theirs(Slot::Bench(0)), theirs(Slot::Bench(1))]
    );
    game.step(&theirs(Slot::Bench(1))).unwrap();
    let opp = &game.state.players[1];
    assert_eq!(opp.active.as_ref().unwrap().top_card(), kangaskhan());
    assert_eq!(opp.bench[1].top_card(), dragapult());
    assert_eq!(game.state.turn, 4);

    // Tails: nothing moves.
    let tails = coin_seed(&s, &attack, false);
    let mut game = Game::from_state(s.clone(), tails);
    game.step(&attack).unwrap();
    let opp = &game.state.players[1];
    assert_eq!(opp.active.as_ref().unwrap().top_card(), dragapult());
    assert_eq!(game.state.turn, 4);

    // No Benched Pokémon: the attack just ends.
    s.players[1].bench.clear();
    let heads = coin_seed(&s, &attack, true);
    let mut game = Game::from_state(s, heads);
    game.step(&attack).unwrap();
    assert_eq!(game.state.turn, 4);
}

#[test]
fn healing_fluff_heals_all_damage_from_a_benched_pokemon() {
    // Whimsicott MEP 19 (attack 0): ALL damage from 1 Benched Pokémon, not the Active.
    let mut s = duel(print("MEP", "19"));
    s.players[0].active.as_mut().unwrap().damage = 30;
    bench_with_damage(&mut s, &[130, 0, 40]);
    let mut game = go(s.clone(), 0);
    assert_eq!(
        game.legal_actions(),
        vec![mine(Slot::Bench(0)), mine(Slot::Bench(2))]
    );
    game.step(&mine(Slot::Bench(0))).unwrap();
    assert_eq!(bench_damage(&game), vec![0, 0, 40]);
    assert_eq!(game.state.players[0].active.as_ref().unwrap().damage, 30);
    assert_eq!(game.state.turn, 4);

    // No damaged Benched Pokémon: nothing is asked.
    bench_with_damage(&mut s, &[0]);
    let game = go(s, 0);
    assert_eq!(game.state.turn, 4);
}
