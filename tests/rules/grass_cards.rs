//! Hydrapple deck cards: Forest of Vitality, Ripening Charge, Bug Catching Set and
//! Traverse Time.

use pkm_engine::actions::{Action, Side};
use pkm_engine::cards::{CardId, EnergyType};
use pkm_engine::game::Game;
use pkm_engine::state::{EventKind, InPlay, Slot, State};
use pkm_engine::testing::{blank_state, energy, in_main, in_play, logged, options, print};

fn chikorita() -> CardId {
    print("ASC", "8")
}

fn bayleef() -> CardId {
    print("MEG", "9")
}

fn meganium() -> CardId {
    print("MEG", "10")
}

fn charmander() -> CardId {
    print("ASC", "20")
}

fn charmeleon() -> CardId {
    print("PFL", "12")
}

fn forest() -> CardId {
    print("MEG", "117")
}

fn hydrapple() -> CardId {
    print("SCR", "14")
}

fn ogerpon() -> CardId {
    print("TWM", "25")
}

fn bug_catching_set() -> CardId {
    print("TWM", "143")
}

fn celebi() -> CardId {
    print("MEG", "12")
}

fn grass() -> CardId {
    energy(EnergyType::Grass)
}

fn water() -> CardId {
    energy(EnergyType::Water)
}

fn sorted(mut v: Vec<CardId>) -> Vec<CardId> {
    v.sort();
    v
}

/// Player `turn % 2`-th current player's turn `turn`, a Kangaskhan Active on both sides, a deck of
/// Water to draw from.
fn board(turn: u16) -> State {
    let current = (turn as usize + 1) % 2;
    let mut s = blank_state(turn, current);
    for p in 0..2 {
        s.players[p].active = Some(InPlay::new(print("MEG", "104"), 0));
        s.players[p].deck = vec![water(); 10];
        s.players[p].prizes = vec![water(); 6];
    }
    s
}

fn can_evolve(game: &Game, c: CardId, slot: Slot) -> bool {
    game.legal_actions().contains(&Action::Evolve {
        card: c,
        target: slot,
    })
}

#[test]
fn forest_of_vitality_evolves_grass_the_turn_they_are_played() {
    // Turn 3, Forest in play.
    let mut s = board(3);
    let me = s.current;
    s.stadium = Some((forest(), me));
    s.players[me].hand = vec![
        chikorita(),
        bayleef(),
        meganium(),
        charmander(),
        charmeleon(),
    ];
    let mut game = Game::from_state(s.clone(), 1);
    game.step(&Action::PlayBasic(chikorita())).unwrap();
    let new = Slot::Bench(0);
    assert!(can_evolve(&game, bayleef(), new));
    // Evolving counts as put into play this turn: the chain goes on.
    game.step(&Action::Evolve {
        card: bayleef(),
        target: new,
    })
    .unwrap();
    assert!(can_evolve(&game, meganium(), new));
    // A Fire Basic does not.
    game.step(&Action::PlayBasic(charmander())).unwrap();
    assert!(!can_evolve(&game, charmeleon(), Slot::Bench(1)));
    // Without Forest the new Chikorita can't evolve.
    let mut s2 = s.clone();
    s2.stadium = None;
    let mut game = Game::from_state(s2, 1);
    game.step(&Action::PlayBasic(chikorita())).unwrap();
    assert!(!can_evolve(&game, bayleef(), new));
    // Turn 2: the second player's first turn, no Evolve at all.
    let mut s3 = board(2);
    let me = s3.current;
    s3.stadium = Some((forest(), me));
    s3.players[me].hand = vec![chikorita(), bayleef()];
    let mut game = Game::from_state(s3, 1);
    game.step(&Action::PlayBasic(chikorita())).unwrap();
    assert!(!can_evolve(&game, bayleef(), new));
}

#[test]
fn ripening_charge_attaches_grass_and_heals_that_pokemon() {
    let mut s = board(3);
    s.players[0].active = Some(InPlay::new(hydrapple(), 0));
    let mut oger = in_play(ogerpon(), &[]);
    oger.damage = 50;
    s.players[0].bench = vec![oger];
    s.players[0].hand = vec![grass()];
    let use_ability = Action::UseAbility {
        slot: Slot::Active,
        index: 0,
    };
    let mut game = Game::from_state(s.clone(), 1);
    assert!(game.legal_actions().contains(&use_ability));
    game.step(&use_ability).unwrap();
    game.step(&Action::ChooseSlot {
        side: Side::Mine,
        slot: Slot::Bench(0),
    })
    .unwrap();
    game.step(&Action::ChooseCard(grass())).unwrap();
    assert!(in_main(&game));
    let p = &game.state.players[0];
    assert_eq!(p.bench[0].damage, 20);
    assert_eq!(p.bench[0].energy, vec![grass()]);
    assert_eq!(
        logged(&game, EventKind::Heal),
        vec![(0, Some(ogerpon()), 30)]
    );
    // Not the turn's attachment.
    assert!(!game.state.flags.energy_attached);
    s.players[0].hand = vec![grass(), grass()];
    let mut game = Game::from_state(s.clone(), 1);
    game.step(&use_ability).unwrap();
    game.step(&Action::ChooseSlot {
        side: Side::Mine,
        slot: Slot::Bench(0),
    })
    .unwrap();
    game.step(&Action::ChooseCard(grass())).unwrap();
    assert!(
        game.legal_actions()
            .iter()
            .any(|a| matches!(a, Action::AttachEnergy { .. }))
    );
    // Once per turn.
    assert!(!game.legal_actions().contains(&use_ability));
    // No Basic Grass in hand: no Ability.
    s.players[0].hand = vec![water()];
    let game = Game::from_state(s, 1);
    assert!(!game.legal_actions().contains(&use_ability));
}

#[test]
fn grass_searches_take_grass_pokemon_energy_and_stadiums() {
    // Bottom..top: the top seven are Chikorita, Grass, Charmander, Forest, Water, Bayleef, Grass.
    let mut s = board(3);
    s.players[0].hand = vec![bug_catching_set()];
    s.players[0].deck = vec![
        water(),
        water(),
        grass(),
        bayleef(),
        water(),
        forest(),
        charmander(),
        grass(),
        chikorita(),
    ];
    let mut game = Game::from_state(s.clone(), 1);
    game.step(&Action::PlayTrainer(bug_catching_set())).unwrap();
    // Seven looked at: Water (bottom of the seven) is not the pile's bottom two.
    assert_eq!(
        options(&game),
        (sorted(vec![chikorita(), grass(), bayleef()]), true)
    );
    game.step(&Action::ChooseCard(chikorita())).unwrap();
    game.step(&Action::ChooseCard(bayleef())).unwrap();
    assert!(in_main(&game));
    let public = game
        .state
        .events
        .iter()
        .filter(|e| e.kind == EventKind::Reveal && e.private_to.is_none())
        .count();
    assert_eq!(public, 2);
    assert_eq!(game.state.players[0].deck.len(), 7);
    assert_eq!(game.state.players[0].hand, vec![chikorita(), bayleef()]);
    assert!(!logged(&game, EventKind::Shuffle).is_empty());
    let reveal = EventKind::Reveal as i32 + 1;
    let seen = game
        .observe(1)
        .events
        .iter()
        .filter(|r| r[0] == reveal)
        .count();
    assert_eq!(seen, 2);

    // Traverse Time: Grass Pokémon and Stadiums only, up to three.
    let mut s = board(3);
    s.players[0].active = Some(in_play(celebi(), &[grass()]));
    s.players[0].deck = vec![
        water(),
        grass(),
        charmander(),
        forest(),
        chikorita(),
        bayleef(),
    ];
    let mut game = Game::from_state(s, 1);
    let attack = game
        .legal_actions()
        .into_iter()
        .find(|a| matches!(a, Action::Attack(0)))
        .expect("Traverse Time is legal");
    game.step(&attack).unwrap();
    assert_eq!(
        options(&game),
        (sorted(vec![forest(), chikorita(), bayleef()]), true)
    );
    for c in [forest(), chikorita(), bayleef()] {
        game.step(&Action::ChooseCard(c)).unwrap();
    }
    let reveals = game
        .state
        .events
        .iter()
        .filter(|e| e.kind == EventKind::Reveal && e.private_to.is_none())
        .count();
    assert_eq!(reveals, 3);
    assert_eq!(game.state.players[0].hand.len(), 3);
    assert_eq!(game.state.players[0].deck.len(), 3);
    assert!(!logged(&game, EventKind::Shuffle).is_empty());
}

#[test]
fn forest_of_vitality_owned_by_the_opponent_still_works_for_me() {
    // "Each player's": my Forest or theirs, I evolve a Grass Pokémon played this turn.
    let mut s = board(3);
    let me = s.current;
    s.stadium = Some((forest(), 1 - me));
    s.players[me].hand = vec![chikorita(), bayleef()];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::PlayBasic(chikorita())).unwrap();
    assert!(can_evolve(&game, bayleef(), Slot::Bench(0)));
}

#[test]
fn bug_catching_set_edge_cases() {
    let set_game = |deck: Vec<CardId>| {
        let mut s = board(3);
        s.players[0].hand = vec![bug_catching_set()];
        s.players[0].deck = deck;
        Game::from_state(s, 1)
    };
    // Blocked on an empty deck.
    let game = set_game(Vec::new());
    assert!(
        !game
            .legal_actions()
            .contains(&Action::PlayTrainer(bug_catching_set()))
    );
    // No Grass card among the top seven: the decision still opens, Done only.
    let mut game = set_game(vec![water(); 10]);
    game.step(&Action::PlayTrainer(bug_catching_set())).unwrap();
    assert_eq!(options(&game), (vec![], true));
    game.step(&Action::Done).unwrap();
    assert!(in_main(&game));
    assert_eq!(game.state.players[0].deck.len(), 10);
    assert!(game.state.players[0].hand.is_empty());
    // Taking 0 cards: Done at once, everything goes back.
    let deck = vec![
        water(),
        water(),
        water(),
        grass(),
        bayleef(),
        water(),
        charmander(),
        grass(),
        chikorita(),
        water(),
    ];
    let mut game = set_game(deck.clone());
    game.step(&Action::PlayTrainer(bug_catching_set())).unwrap();
    assert_eq!(
        options(&game),
        (sorted(vec![grass(), bayleef(), chikorita()]), true)
    );
    // Hidden information: the seven looked-at cards are the owner's alone.
    let hidden = set_game(vec![water(); 10]);
    let mut hidden = hidden;
    hidden
        .step(&Action::PlayTrainer(bug_catching_set()))
        .unwrap();
    assert_eq!(game.observe(1), hidden.observe(1));
    game.step(&Action::Done).unwrap();
    assert!(in_main(&game));
    assert!(game.state.players[0].hand.is_empty());
    assert_eq!(game.state.players[0].deck.len(), 10);
    assert!(
        game.state
            .events
            .iter()
            .all(|e| e.kind != EventKind::Reveal || e.private_to.is_some())
    );
    // Taking 1 card, then Done: one public Reveal.
    let mut game = set_game(deck);
    game.step(&Action::PlayTrainer(bug_catching_set())).unwrap();
    game.step(&Action::ChooseCard(bayleef())).unwrap();
    game.step(&Action::Done).unwrap();
    assert!(in_main(&game));
    assert_eq!(game.state.players[0].hand, vec![bayleef()]);
    assert_eq!(game.state.players[0].deck.len(), 9);
    let public = game
        .state
        .events
        .iter()
        .filter(|e| e.kind == EventKind::Reveal && e.private_to.is_none())
        .count();
    assert_eq!(public, 1);
}

#[test]
fn traverse_time_search_is_private() {
    let attack = |deck: Vec<CardId>| {
        let mut s = board(3);
        s.players[0].active = Some(in_play(celebi(), &[grass()]));
        s.players[0].deck = deck;
        let mut game = Game::from_state(s, 1);
        game.step(&Action::Attack(0)).unwrap();
        game
    };
    let full = attack(vec![
        water(),
        grass(),
        charmander(),
        forest(),
        chikorita(),
        bayleef(),
    ]);
    let empty = attack(vec![water(); 6]);
    assert!(full.observe(1).deck_cards.iter().all(|&t| t == 0));
    assert_eq!(full.observe(1), empty.observe(1));
}
