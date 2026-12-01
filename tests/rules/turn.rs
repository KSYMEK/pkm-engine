//! Turn rules: ending a turn, the Energy limit, evolution, retreat and the turn and action limits.

use pkm_engine::actions::Action;
use pkm_engine::cards::{CardId, EnergyType};
use pkm_engine::game::Game;
use pkm_engine::state::{GameResult, InPlay, Slot, State};
use pkm_engine::testing::{blank_state, energy, print};

fn charmander() -> CardId {
    print("ASC", "20")
}

fn charmeleon() -> CardId {
    print("PFL", "12")
}

/// Turn `turn`, player 0 to act, both with an active and p1 with a 10-card deck.
fn base(turn: u16) -> State {
    let mut s = blank_state(turn, 0);
    for pl in &mut s.players {
        pl.active = Some(InPlay::new(charmander(), 0));
        pl.deck = vec![energy(EnergyType::Water); 10];
    }
    s
}

#[test]
fn end_turn_passes_and_opponent_draws() {
    let mut game = Game::from_state(base(3), 1);
    game.step(&Action::EndTurn).unwrap();
    assert_eq!(game.state.turn, 4);
    assert_eq!(game.state.current, 1);
    assert_eq!(game.state.players[1].hand.len(), 1);
    assert_eq!(game.state.players[1].deck.len(), 9);
}

#[test]
fn empty_deck_at_turn_start_loses() {
    let mut s = base(3);
    s.players[1].deck.clear();
    let mut game = Game::from_state(s, 1);
    game.step(&Action::EndTurn).unwrap();
    assert_eq!(game.result(), Some(GameResult::Win(0)));
    assert!(game.legal_actions().is_empty());
}

#[test]
fn bench_limit_and_duplicate_actions() {
    let mut s = base(3);
    s.players[0].hand = vec![charmander(), charmander()];
    for _ in 0..4 {
        s.players[0].bench.push(InPlay::new(charmander(), 0));
    }
    let mut game = Game::from_state(s, 1);
    let plays = |g: &Game| {
        g.legal_actions()
            .iter()
            .filter(|a| matches!(a, Action::PlayBasic(_)))
            .count()
    };
    assert_eq!(plays(&game), 1);
    assert!(
        game.legal_actions()
            .contains(&Action::PlayBasic(charmander()))
    );
    game.step(&Action::PlayBasic(charmander())).unwrap();
    assert_eq!(game.state.players[0].bench.len(), 5);
    assert_eq!(game.state.players[0].bench[4].turn_played, 3);
    assert_eq!(plays(&game), 0);
}

#[test]
fn energy_once_per_turn() {
    let fire = energy(EnergyType::Fire);
    let mut s = base(3);
    s.players[0].hand = vec![fire, fire];
    let mut game = Game::from_state(s, 1);
    let attach = Action::AttachEnergy {
        card: fire,
        target: Slot::Active,
    };
    assert!(game.legal_actions().contains(&attach));
    game.step(&attach).unwrap();
    assert!(
        !game
            .legal_actions()
            .iter()
            .any(|a| matches!(a, Action::AttachEnergy { .. }))
    );
    assert_eq!(
        game.state.players[0].active.as_ref().unwrap().energy.len(),
        1
    );
}

fn evolve_action() -> Action {
    Action::Evolve {
        card: charmeleon(),
        target: Slot::Active,
    }
}

#[test]
fn evolution_rules() {
    // Turn 2: nobody evolves yet.
    let mut s = blank_state(2, 1);
    for pl in &mut s.players {
        pl.active = Some(InPlay::new(charmander(), 0));
        pl.deck = vec![energy(EnergyType::Water); 10];
    }
    s.players[1].hand = vec![charmeleon()];
    let game = Game::from_state(s, 1);
    assert!(
        !game
            .legal_actions()
            .iter()
            .any(|a| matches!(a, Action::Evolve { .. }))
    );

    // Turn 3: only a Pokémon that has been in play since an earlier turn.
    let mut s = base(3);
    s.players[0].hand = vec![charmeleon()];
    s.players[0].active.as_mut().unwrap().turn_played = 3;
    let game = Game::from_state(s, 1);
    assert!(!game.legal_actions().contains(&evolve_action()));

    let mut s = base(3);
    s.players[0].hand = vec![charmeleon()];
    let mon = s.players[0].active.as_mut().unwrap();
    mon.turn_played = 1;
    mon.damage = 20;
    mon.poisoned = true;
    let mut game = Game::from_state(s, 1);
    assert!(game.legal_actions().contains(&evolve_action()));
    game.step(&evolve_action()).unwrap();
    let mon = game.state.players[0].active.as_ref().unwrap();
    assert_eq!(mon.cards, vec![charmander(), charmeleon()]);
    assert_eq!(mon.damage, 20);
    assert!(!mon.poisoned);
    assert_eq!(mon.turn_played, 3);
    assert!(game.state.players[0].hand.is_empty());
}

#[test]
fn retreat_with_choice_of_energy() {
    let (fire, water) = (energy(EnergyType::Fire), energy(EnergyType::Water));
    let mut s = base(3);
    let mut active = InPlay::new(charmeleon(), 0);
    active.energy = vec![fire, fire, water];
    s.players[0].active = Some(active);
    s.players[0].bench.push(InPlay::new(charmander(), 0));
    let mut game = Game::from_state(s, 1);

    game.step(&Action::Retreat { to: 0 }).unwrap();
    assert_eq!(
        game.legal_actions(),
        vec![Action::ChooseCard(fire), Action::ChooseCard(water)]
    );
    game.step(&Action::ChooseCard(water)).unwrap();
    game.step(&Action::ChooseCard(fire)).unwrap();

    let p = &game.state.players[0];
    assert_eq!(p.active.as_ref().unwrap().cards, vec![charmander()]);
    assert_eq!(p.bench[0].cards, vec![charmeleon()]);
    assert_eq!(p.bench[0].energy, vec![fire]);
    assert!(p.discard.contains(&water) && p.discard.contains(&fire));
    assert!(
        !game
            .legal_actions()
            .iter()
            .any(|a| matches!(a, Action::Retreat { .. }))
    );
}

#[test]
fn reaching_max_turns_is_a_tie() {
    let mut game = Game::from_state(base(pkm_engine::MAX_TURNS), 1);
    game.step(&Action::EndTurn).unwrap();
    assert_eq!(game.state.result, Some(GameResult::Tie));
    assert!(game.state.truncated);
}

#[test]
fn too_many_actions_in_a_turn_is_a_tie() {
    let mut s = base(3);
    s.actions_this_turn = pkm_engine::MAX_ACTIONS_PER_TURN;
    let mut game = Game::from_state(s, 1);
    game.step(&Action::EndTurn).unwrap();
    assert_eq!(game.state.result, Some(GameResult::Tie));
    assert!(game.state.truncated);
}
