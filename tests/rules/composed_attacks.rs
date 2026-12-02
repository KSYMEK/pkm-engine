//! Attacks that are compositions of existing operations (attack templates): conditions, draws,
//! searches of the deck and recoveries from the discard pile.

use crate::common::*;
use pkm_engine::actions::Action;
use pkm_engine::cards::{CardId, EnergyType, all_cards, card};
use pkm_engine::game::Game;
use pkm_engine::observe::token;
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
    // Dialga SSP 135: 2 cards, shuffle, back on top in pick order (the last picked is the top).
    let dialga = print("SSP", "135");
    let cards = vec![water(), froakie(), charmander(), ultra_ball(), water()];
    let s = with_deck(dialga, cards);
    let before = s.cards_of(0).len();
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(
        options(&game),
        (
            sorted(vec![water(), froakie(), charmander(), ultra_ball()]),
            true
        )
    );
    pick(&mut game, ultra_ball());
    // The held card is still counted.
    assert_eq!(game.state.cards_of(0).len(), before);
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

    // `Done` after one card: that one goes on top; an empty deck: nothing happens.
    let mut game = go(with_deck(dialga, vec![water(), froakie()]), 0);
    pick(&mut game, froakie());
    game.step(&Action::Done).unwrap();
    assert_eq!(game.state.players[0].deck.last(), Some(&froakie()));
    assert_eq!(game.observe(0).deck_top, token(froakie()));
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
        (sorted(vec![froakie(), charmander(), water()]), false)
    );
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
