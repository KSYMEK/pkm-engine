//! The Bench limit (Area Zero Underdepths) and Glass Trumpet.

use crate::common::*;
use pkm_engine::actions::Action;
use pkm_engine::cards::CardId;
use pkm_engine::cards::EnergyType::{Fire, Grass, Water};
use pkm_engine::effects::PromptKind;
use pkm_engine::game::Game;
use pkm_engine::observe::effect_prompt;
use pkm_engine::state::{EventKind, InPlay, Slot, State};
use pkm_engine::testing::{blank_state, energy, in_main, logged, print};

/// Teal Mask Ogerpon ex: a Tera Pokémon, 210 HP, weak to Fire.
fn ogerpon() -> CardId {
    print("TWM", "25")
}

fn area_zero() -> CardId {
    print("SCR", "131")
}

fn trumpet() -> CardId {
    print("SCR", "135")
}

fn ruins() -> CardId {
    print("MEG", "127")
}

fn latias() -> CardId {
    print("SSP", "76")
}

fn meowth() -> CardId {
    print("POR", "62")
}

fn lucky_helmet() -> CardId {
    print("TWM", "158")
}

fn charmanders(n: usize) -> Vec<InPlay> {
    (0..n).map(|_| InPlay::new(charmander(), 0)).collect()
}

/// Both players: Active Ogerpon ex, 6 Prize cards, a Water deck. Area Zero (played by
/// `owner`) is in play.
fn zero_board(turn: u16, current: usize, owner: usize) -> State {
    let mut s = blank_state(turn, current);
    for pl in &mut s.players {
        pl.active = Some(InPlay::new(ogerpon(), 0));
        pl.deck = vec![water(); 10];
        pl.prizes = vec![water(); 6];
    }
    s.stadium = Some((area_zero(), owner));
    s
}

fn can_bench(s: &State) -> bool {
    let game = Game::from_state(s.clone(), 1);
    game.legal_actions().contains(&Action::PlayBasic(froakie()))
}

fn bench_choices(n: usize) -> Vec<Action> {
    (0..n).map(|i| mine(Slot::Bench(i as u8))).collect()
}

#[test]
fn area_zero_allows_eight_benched_with_a_tera() {
    let mut s = zero_board(3, 0, 0);
    s.players[0].hand = vec![froakie()];
    s.players[0].bench = charmanders(5);
    assert!(can_bench(&s));
    s.players[0].bench = charmanders(7);
    assert!(can_bench(&s));
    s.players[0].bench = charmanders(8);
    assert!(!can_bench(&s));
    // No Tera Pokémon in play: the normal limit.
    s.players[0].active = Some(InPlay::new(charmander(), 0));
    s.players[0].bench = charmanders(5);
    assert!(!can_bench(&s));
    // A Tera Pokémon on the Bench counts.
    s.players[0].bench = charmanders(4);
    s.players[0].bench.push(InPlay::new(ogerpon(), 0));
    assert!(can_bench(&s));
    s.players[0].bench.push(InPlay::new(charmander(), 0));
    assert!(can_bench(&s));
    // Without the Stadium: 5.
    s.stadium = None;
    s.players[0].bench = charmanders(4);
    assert!(can_bench(&s));
    s.players[0].bench = charmanders(5);
    assert!(!can_bench(&s));
}

#[test]
fn a_search_to_the_bench_respects_the_limit() {
    // Buddy-Buddy Poffin needs room on the Bench (`Cond::MyBenchSpace`).
    let mut s = zero_board(3, 0, 0);
    s.players[0].bench = charmanders(5);
    let poffin = print("TEF", "144");
    s.players[0].hand = vec![poffin];
    s.players[0].deck = vec![froakie(); 3];
    let game = Game::from_state(s.clone(), 1);
    assert!(game.legal_actions().contains(&Action::PlayTrainer(poffin)));
    // The same Bench without Area Zero is full.
    s.stadium = None;
    let game = Game::from_state(s, 1);
    assert!(!game.legal_actions().contains(&Action::PlayTrainer(poffin)));
}

#[test]
fn losing_the_last_tera_discards_down_to_five() {
    // Player 0: Active Ogerpon ex (200 damage), Bench of 7; turn 4 their Charmander knocks it out.
    let mut s = zero_board(4, 1, 0);
    let mut hurt = InPlay::new(ogerpon(), 0);
    hurt.damage = 200;
    s.players[0].active = Some(hurt);
    s.players[0].bench = charmanders(7);
    s.players[1].active = Some(with_energy(charmander(), &[Fire, Fire]));
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(0)).unwrap();
    // The Bench limit comes before the promotion: 2 of the 7 go, then 1 of the 5 is promoted.
    assert_eq!(game.decision_player(), 0);
    assert_eq!(
        effect_prompt(&game.state).map(|p| p.kind),
        Some(PromptKind::DiscardBench)
    );
    assert_eq!(game.legal_actions(), bench_choices(7));
    game.step(&mine(Slot::Bench(0))).unwrap();
    game.step(&mine(Slot::Bench(0))).unwrap();
    assert_eq!(game.state.players[0].bench.len(), 5);
    assert_eq!(game.decision_player(), 0);
    game.step(&mine(Slot::Bench(0))).unwrap();
    assert_eq!(game.state.players[0].bench.len(), 4);
    assert_eq!(game.state.players[1].prizes.len(), 4); // 2 for the ex, nothing for the discard
    assert!(in_main(&game));
}

#[test]
fn replacing_area_zero_asks_its_owner_first() {
    // Both players: Active Ogerpon ex, Bench of 6; player 1 played Area Zero; I play Risky Ruins.
    let mut s = zero_board(3, 0, 1);
    for pl in &mut s.players {
        pl.bench = charmanders(6);
    }
    s.players[0].hand = vec![ruins()];
    let before = [sorted(s.cards_of(0)), sorted(s.cards_of(1))];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::PlayTrainer(ruins())).unwrap();
    assert_eq!(game.decision_player(), 1);
    assert_eq!(game.legal_actions(), bench_choices(6));
    assert_eq!(
        effect_prompt(&game.state).map(|p| (p.kind, p.count, p.max)),
        Some((PromptKind::DiscardBench, 0, 1))
    );
    game.step(&mine(Slot::Bench(2))).unwrap();
    assert_eq!(game.state.players[1].bench.len(), 5);
    assert_eq!(game.decision_player(), 0);
    game.step(&mine(Slot::Bench(5))).unwrap();
    assert_eq!(game.state.players[0].bench.len(), 5);
    assert!(in_main(&game));
    for (p, cards) in before.iter().enumerate() {
        assert_eq!(&sorted(game.state.cards_of(p)), cards, "player {p}");
    }
}

#[test]
fn discarding_from_the_bench_is_not_a_knockout() {
    let mut s = zero_board(3, 0, 1);
    s.players[0].bench = charmanders(6);
    s.players[0].bench[1].energy = vec![energy(Water)];
    s.players[0].bench[1].tools = vec![lucky_helmet()];
    s.players[0].hand = vec![ruins()];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::PlayTrainer(ruins())).unwrap();
    // Only player 0 is over the limit.
    assert_eq!(game.decision_player(), 0);
    game.step(&mine(Slot::Bench(1))).unwrap();
    assert!(in_main(&game));
    assert!(logged(&game, EventKind::KnockOut).is_empty());
    assert_eq!(game.state.players[1].prizes.len(), 6);
    assert_eq!(game.state.players[0].prizes.len(), 6);
    assert_eq!(game.state.ko_this_turn, [false, false]);
    assert_eq!(game.state.ko_last_turn, [false, false]);
    // The Pokémon, its Energy and its Tool are in the discard pile, each with a Discard event.
    let discard = &game.state.players[0].discard;
    assert!(discard.contains(&charmander()) && discard.contains(&energy(Water)));
    assert!(discard.contains(&lucky_helmet()));
    let discards = logged(&game, EventKind::Discard);
    assert!(discards.iter().filter(|d| d.0 == 0).count() >= 3);
}

#[test]
fn only_a_player_over_the_limit_discards_and_may_need_several() {
    // Player 1 has no Tera and a Bench of 5: nothing to discard; player 0 (Tera, 7) discards 2.
    let mut s = zero_board(3, 0, 0);
    s.players[1].active = Some(InPlay::new(charmander(), 0));
    s.players[1].bench = charmanders(5);
    s.players[0].bench = charmanders(7);
    s.players[0].hand = vec![ruins()];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::PlayTrainer(ruins())).unwrap();
    assert_eq!(game.decision_player(), 0);
    assert_eq!(
        effect_prompt(&game.state).map(|p| (p.count, p.max)),
        Some((0, 2))
    );
    game.step(&mine(Slot::Bench(0))).unwrap();
    assert_eq!(
        effect_prompt(&game.state).map(|p| (p.count, p.max)),
        Some((1, 2))
    );
    game.step(&mine(Slot::Bench(0))).unwrap();
    assert!(in_main(&game));
    assert_eq!(game.state.players[0].bench.len(), 5);
}

fn trumpet_game(bench: Vec<InPlay>, discard: Vec<CardId>) -> Game {
    let mut s = blank_state(3, 0);
    for pl in &mut s.players {
        pl.active = Some(InPlay::new(ogerpon(), 0));
        pl.deck = vec![water(); 10];
        pl.prizes = vec![water(); 6];
    }
    s.players[0].bench = bench;
    s.players[0].discard = discard;
    s.players[0].hand = vec![trumpet()];
    Game::from_state(s, 1)
}

fn grass() -> CardId {
    energy(Grass)
}

fn colorless_bench() -> Vec<InPlay> {
    vec![
        InPlay::new(kangaskhan(), 0),
        InPlay::new(latias(), 0),
        InPlay::new(meowth(), 0),
    ]
}

#[test]
fn glass_trumpet_attaches_to_up_to_two_benched_colorless() {
    let mut game = trumpet_game(colorless_bench(), vec![water(), grass()]);
    game.step(&Action::PlayTrainer(trumpet())).unwrap();
    assert_eq!(
        game.legal_actions(),
        vec![mine(Slot::Bench(0)), mine(Slot::Bench(2))]
    );
    game.step(&mine(Slot::Bench(0))).unwrap();
    assert_eq!(
        effect_prompt(&game.state).map(|p| (p.kind, p.count, p.max)),
        Some((PromptKind::AttachFromDiscard, 1, 4))
    );
    game.step(&Action::ChooseCard(water())).unwrap();
    assert_eq!(
        game.legal_actions(),
        vec![mine(Slot::Bench(2)), Action::Done]
    );
    game.step(&mine(Slot::Bench(2))).unwrap();
    game.step(&Action::ChooseCard(grass())).unwrap();
    assert!(in_main(&game));
    assert_eq!(game.state.players[0].bench[0].energy, vec![water()]);
    assert_eq!(game.state.players[0].bench[2].energy, vec![grass()]);
    assert!(game.state.players[0].discard.contains(&trumpet()));
    assert!(!game.state.players[0].discard.contains(&water()));
}

#[test]
fn glass_trumpet_may_stop_after_one_and_stops_when_the_discard_runs_out() {
    let mut game = trumpet_game(colorless_bench(), vec![water(), grass()]);
    game.step(&Action::PlayTrainer(trumpet())).unwrap();
    game.step(&mine(Slot::Bench(2))).unwrap();
    game.step(&Action::ChooseCard(grass())).unwrap();
    game.step(&Action::Done).unwrap();
    assert!(in_main(&game));
    assert_eq!(game.state.players[0].bench[2].energy, vec![grass()]);
    // One Energy only: the effect ends after it.
    let mut game = trumpet_game(colorless_bench(), vec![water()]);
    game.step(&Action::PlayTrainer(trumpet())).unwrap();
    game.step(&mine(Slot::Bench(0))).unwrap();
    game.step(&Action::ChooseCard(water())).unwrap();
    assert!(in_main(&game));
}

#[test]
fn glass_trumpet_needs_a_tera_energy_and_a_target() {
    let can = |game: &Game| {
        game.legal_actions()
            .contains(&Action::PlayTrainer(trumpet()))
    };
    assert!(can(&trumpet_game(colorless_bench(), vec![water()])));
    // No Energy in the discard pile (a Trainer card does not count).
    assert!(!can(&trumpet_game(colorless_bench(), vec![])));
    assert!(!can(&trumpet_game(colorless_bench(), vec![ruins()])));
    // No Colorless Pokémon on the Bench.
    assert!(!can(&trumpet_game(
        vec![InPlay::new(latias(), 0)],
        vec![water()]
    )));
    // No Tera Pokémon in play.
    let mut game = trumpet_game(colorless_bench(), vec![water()]);
    game.state.players[0].active = Some(InPlay::new(charmander(), 0));
    assert!(!can(&game));
    // A Tera on the Bench is enough.
    game.state.players[0].bench.push(InPlay::new(ogerpon(), 0));
    assert!(can(&game));
}
