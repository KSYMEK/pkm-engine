//! Basic attacking: cost, weakness, resistance, Knock Outs, prizes and winning.

use pkm_engine::actions::{Action, Side};
use pkm_engine::cards::{CardId, EnergyType, find_by_name};
use pkm_engine::game::Game;
use pkm_engine::state::{GameResult, InPlay, Slot, State};
use pkm_engine::testing::{blank_state, energy, print};

fn froakie() -> CardId {
    print("SCR", "39")
}

fn charmander() -> CardId {
    print("ASC", "20")
}

fn with_energy(card: CardId, types: &[EnergyType]) -> InPlay {
    let mut mon = InPlay::new(card, 0);
    for &t in types {
        mon.energy.push(energy(t));
    }
    mon
}

/// Turn `turn`, player 0 attacks with `attacker` (given energy) into `defender`.
fn setup(turn: u16, attacker: InPlay, defender: InPlay) -> State {
    let mut s = blank_state(turn, 0);
    s.players[0].active = Some(attacker);
    s.players[1].active = Some(defender);
    for pl in &mut s.players {
        pl.deck = vec![energy(EnergyType::Water); 10];
        pl.prizes = vec![energy(EnergyType::Water); 6];
    }
    s
}

fn has_attack(game: &Game) -> bool {
    game.legal_actions().contains(&Action::Attack(0))
}

#[test]
fn first_player_cannot_attack_turn_one() {
    let s = setup(
        1,
        with_energy(froakie(), &[EnergyType::Water, EnergyType::Water]),
        InPlay::new(charmander(), 0),
    );
    assert!(!has_attack(&Game::from_state(s, 1)));
}

#[test]
fn colorless_cost_paid_by_any_type() {
    let fire_water = setup(
        3,
        with_energy(charmander(), &[EnergyType::Fire, EnergyType::Water]),
        InPlay::new(froakie(), 0),
    );
    assert!(has_attack(&Game::from_state(fire_water, 1)));
    let water_water = setup(
        3,
        with_energy(charmander(), &[EnergyType::Water, EnergyType::Water]),
        InPlay::new(froakie(), 0),
    );
    assert!(!has_attack(&Game::from_state(water_water, 1)));
}

#[test]
fn weakness_doubles_damage() {
    let s = setup(
        3,
        with_energy(froakie(), &[EnergyType::Water, EnergyType::Water]),
        InPlay::new(charmander(), 0),
    );
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(game.state.players[1].active.as_ref().unwrap().damage, 40);
}

#[test]
fn resistance_subtracts_thirty() {
    let s = setup(
        3,
        with_energy(print("MEG", "8"), &[EnergyType::Grass]),
        InPlay::new(print("MEG", "96"), 0),
    );
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(game.state.players[1].active.as_ref().unwrap().damage, 0);
}

#[test]
fn turn_ends_after_attack() {
    let s = setup(
        3,
        with_energy(froakie(), &[EnergyType::Water, EnergyType::Water]),
        InPlay::new(charmander(), 0),
    );
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(game.state.turn, 4);
    assert_eq!(game.state.current, 1);
}

#[test]
fn knockout_takes_prize_and_promotes() {
    let mut s = setup(
        3,
        with_energy(froakie(), &[EnergyType::Water, EnergyType::Water]),
        InPlay::new(charmander(), 0),
    );
    s.players[1].active.as_mut().unwrap().damage = 70;
    s.players[1].bench.push(InPlay::new(charmander(), 0));
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(game.state.players[0].prizes.len(), 5);
    assert_eq!(game.state.players[0].hand.len(), 1);
    assert_eq!(game.state.players[1].discard, vec![charmander()]);
    assert_eq!(game.decision_player(), 1);
    assert_eq!(
        game.legal_actions(),
        vec![Action::ChooseSlot {
            side: Side::Mine,
            slot: Slot::Bench(0),
        }]
    );
    game.step(&Action::ChooseSlot {
        side: Side::Mine,
        slot: Slot::Bench(0),
    })
    .unwrap();
    assert!(game.state.players[1].active.is_some());
    assert!(game.state.players[1].bench.is_empty());
    assert_eq!(game.state.turn, 4);
    assert!(!game.is_over());
}

fn ko_attack(defender: CardId, prizes: usize) -> Game {
    let mut s = setup(
        3,
        with_energy(froakie(), &[EnergyType::Water, EnergyType::Water]),
        InPlay::new(defender, 0),
    );
    let hp = s.players[1].active.as_ref().unwrap().printed_hp();
    s.players[1].active.as_mut().unwrap().damage = hp - 1;
    s.players[1].bench.push(InPlay::new(charmander(), 0));
    s.players[0].prizes.truncate(prizes);
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(0)).unwrap();
    game
}

#[test]
fn ex_gives_two_prizes_and_mega_three() {
    let game = ko_attack(print("SCR", "82"), 6);
    assert_eq!(game.state.players[0].prizes.len(), 4);
    let game = ko_attack(find_by_name("Mega Venusaur ex").unwrap(), 6);
    assert_eq!(game.state.players[0].prizes.len(), 3);
}

#[test]
fn fewer_prizes_left_than_value_still_wins() {
    let game = ko_attack(print("SCR", "82"), 1);
    assert_eq!(game.result(), Some(GameResult::Win(0)));
    assert!(game.state.players[0].prizes.is_empty());
}

#[test]
fn no_pokemon_left_loses() {
    let mut s = setup(
        3,
        with_energy(froakie(), &[EnergyType::Water, EnergyType::Water]),
        InPlay::new(charmander(), 0),
    );
    s.players[1].active.as_mut().unwrap().damage = 70;
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(game.result(), Some(GameResult::Win(0)));
    assert_eq!(game.state.players[0].prizes.len(), 5);
}
