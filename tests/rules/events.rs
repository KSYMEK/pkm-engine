//! The event log: what is logged, the cap, and Knock Out flags.

use pkm_engine::actions::{Action, Side};
use pkm_engine::cards::{CardId, EnergyType};
use pkm_engine::game::Game;
use pkm_engine::state::{Event, EventKind, InPlay, MAX_EVENTS, Slot, State};
use pkm_engine::testing::{blank_state, energy, print};

fn froakie() -> CardId {
    print("SCR", "39")
}

fn charmander() -> CardId {
    print("ASC", "20")
}

/// Turn `turn`, player 0 to act; player 0's active has two Water energy.
fn base(turn: u16) -> State {
    let mut s = blank_state(turn, 0);
    let mut attacker = InPlay::new(froakie(), 0);
    attacker.energy = vec![energy(EnergyType::Water); 2];
    s.players[0].active = Some(attacker);
    s.players[1].active = Some(InPlay::new(charmander(), 0));
    for pl in &mut s.players {
        pl.deck = vec![energy(EnergyType::Water); 100];
        pl.prizes = vec![energy(EnergyType::Water); 6];
    }
    s
}

fn kinds(game: &Game) -> Vec<EventKind> {
    game.state.events.iter().map(|e| e.kind).collect()
}

#[test]
fn events_are_logged() {
    let mut s = base(3);
    s.players[0].hand = vec![charmander()];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::PlayBasic(charmander())).unwrap();
    let last: &Event = game.state.events.last().unwrap();
    assert_eq!(last.kind, EventKind::Bench);
    assert_eq!(last.player, 0);
    assert_eq!(last.card, Some(charmander()));
    assert_eq!(last.private_to, None);

    game.step(&Action::Attack(0)).unwrap();
    let attack = game
        .state
        .events
        .iter()
        .find(|e| e.kind == EventKind::Attack)
        .unwrap();
    assert_eq!(attack.value, 0);

    // Knock out the defender.
    let mut s = base(3);
    s.players[1].active.as_mut().unwrap().damage = 70;
    s.players[1].bench.push(InPlay::new(charmander(), 0));
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(0)).unwrap();
    let ko = game
        .state
        .events
        .iter()
        .find(|e| e.kind == EventKind::KnockOut)
        .unwrap();
    assert_eq!((ko.player, ko.card), (1, Some(charmander())));
    let prizes = game.state.events.last().unwrap();
    assert_eq!(prizes.kind, EventKind::Prizes);
    assert_eq!((prizes.player, prizes.value), (0, 1));
}

#[test]
fn event_log_is_capped() {
    let mut game = Game::from_state(base(3), 1);
    for _ in 0..70 {
        game.step(&Action::EndTurn).unwrap();
    }
    assert_eq!(game.state.events.len(), MAX_EVENTS);
    assert_eq!(MAX_EVENTS, 64);
    assert!(kinds(&game).iter().all(|k| *k == EventKind::Draw));
}

#[test]
fn ko_flags_roll_over() {
    let mut s = base(3);
    s.players[1].active.as_mut().unwrap().damage = 70;
    s.players[1].bench.push(InPlay::new(charmander(), 0));
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(game.state.ko_this_turn, [false, true]);
    game.step(&Action::ChooseSlot {
        side: Side::Mine,
        slot: Slot::Bench(0),
    })
    .unwrap();
    assert_eq!(game.state.turn, 4);
    assert_eq!(game.state.ko_last_turn, [false, true]);
    assert_eq!(game.state.ko_this_turn, [false, false]);
    game.step(&Action::EndTurn).unwrap();
    assert_eq!(game.state.turn, 5);
    assert_eq!(game.state.ko_last_turn, [false, false]);
}

#[test]
fn put_on_bench_is_the_only_path() {
    let mut s = base(3);
    s.players[0].hand = vec![charmander()];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::PlayBasic(charmander())).unwrap();
    assert_eq!(game.state.players[0].bench.len(), 1);
    assert_eq!(game.state.players[0].bench[0].turn_played, 3);
    assert!(game.state.players[0].hand.is_empty());
}
