//! Basic attacking: cost, weakness, resistance, Knock Outs, prizes and winning.

use pkm_engine::actions::{Action, Side};
use pkm_engine::cards::{CardId, EnergyType, find_by_name};
use pkm_engine::game::Game;
use pkm_engine::state::{EventKind, GameResult, InPlay, Rotation, Slot, State};
use pkm_engine::testing::{blank_state, energy, logged, print};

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

/// Each attack's reason not to be usable agrees with the legal actions, and says why.
#[test]
fn attack_blockers_say_why_an_attack_is_not_legal() {
    let dragapult = print("TWM", "130"); // Jet Headbutt [Colorless], Phantom Dive [Fire Psychic]
    let check = |s: State| {
        let game = Game::from_state(s, 1);
        let blockers = game.attack_blockers(0);
        for (i, (_, why)) in blockers.iter().enumerate() {
            let legal = game.legal_actions().contains(&Action::Attack(i as u8));
            assert_eq!(why.is_none(), legal, "{blockers:?}");
        }
        blockers
    };
    // One Water Energy: Jet Headbutt works, Phantom Dive needs 1 more Energy.
    let one = with_energy(dragapult, &[EnergyType::Water]);
    let b = check(setup(3, one.clone(), InPlay::new(froakie(), 0)));
    assert_eq!(b[0], ("Jet Headbutt".to_string(), None));
    assert_eq!(b[1].1.as_deref(), Some("needs 1 more Energy"));
    // Two Water: enough Energy, the wrong types.
    let two = with_energy(dragapult, &[EnergyType::Water; 2]);
    let b = check(setup(3, two, InPlay::new(froakie(), 0)));
    assert_eq!(b[1].1.as_deref(), Some("needs other types of Energy"));
    // Nighttime Mine raises the Tera attacker's costs and says so.
    let mut s = setup(3, one.clone(), InPlay::new(froakie(), 0));
    s.stadium = Some((print("ASC", "197"), 1));
    let b = check(s);
    assert_eq!(
        b[0].1.as_deref(),
        Some("needs 1 more Energy (an effect changed its cost to Colorless Colorless)")
    );
    // Asleep, or the first turn: every attack is blocked for that reason.
    let mut asleep = one.clone();
    asleep.rotation = Some(Rotation::Asleep);
    let b = check(setup(3, asleep, InPlay::new(froakie(), 0)));
    assert!(
        b.iter()
            .all(|(_, w)| w.as_deref() == Some("this Pokémon is Asleep"))
    );
    let b = check(setup(1, one, InPlay::new(froakie(), 0)));
    assert!(
        b.iter().all(|(_, w)| w.as_deref()
            == Some("the player who goes first can't attack in their first turn"))
    );
}

#[test]
fn if_you_go_first_attacks_work_on_the_first_turn() {
    // Tapu Koko ASC 67 Fast Flight (0, [L]): discard the hand and draw 5. Thunder Blast (1)
    // is not usable in turn 1.
    let (water, fire) = (energy(EnergyType::Water), energy(EnergyType::Fire));
    let koko = with_energy(print("ASC", "67"), &[EnergyType::Lightning; 3]);
    let mut s = setup(1, koko, InPlay::new(charmander(), 0));
    s.players[0].hand = vec![fire, froakie(), charmander()];
    let mut game = Game::from_state(s.clone(), 1);
    assert!(game.legal_actions().contains(&Action::Attack(0)));
    assert!(!game.legal_actions().contains(&Action::Attack(1)));
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(game.state.players[0].hand, vec![water; 5]);
    assert_eq!(game.state.players[0].deck.len(), 5);
    let mut discarded = game.state.players[0].discard.clone();
    discarded.sort();
    let mut old = vec![fire, froakie(), charmander()];
    old.sort();
    assert_eq!(discarded, old);
    assert_eq!((game.state.turn, game.state.current), (2, 1));
    // An empty hand still draws.
    s.players[0].hand = vec![];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(game.state.players[0].hand.len(), 5);

    // Delibird MEG 105 Quick Gift (0, [C]): any card from the deck into the hand, then a
    // shuffle. Gentle Slap (1) is not usable in turn 1.
    let delibird = with_energy(print("MEG", "105"), &[EnergyType::Water; 2]);
    let mut s = setup(1, delibird, InPlay::new(charmander(), 0));
    s.players[0].deck = vec![fire, water, froakie()];
    let mut game = Game::from_state(s.clone(), 1);
    assert!(game.legal_actions().contains(&Action::Attack(0)));
    assert!(!game.legal_actions().contains(&Action::Attack(1)));
    game.step(&Action::Attack(0)).unwrap();
    let mut all = vec![fire, water, froakie()];
    all.sort();
    // "A card" of any kind: one is taken, no `Done`.
    let mut options = game.legal_actions();
    options.sort_by_key(|a| format!("{a:?}"));
    assert_eq!(options.len(), 3);
    assert!(!options.contains(&Action::Done));
    for c in &all {
        assert!(options.contains(&Action::ChooseCard(*c)));
    }
    // Only the searcher sees the deck.
    assert!(game.observe(1).choices.iter().all(|&t| t == 0));
    game.step(&Action::ChooseCard(froakie())).unwrap();
    assert_eq!(game.state.players[0].hand, vec![froakie()]);
    assert_eq!(game.state.players[0].deck.len(), 2);
    assert_eq!(logged(&game, EventKind::Shuffle).len(), 1);
    assert_eq!((game.state.turn, game.state.current), (2, 1));
    // An empty deck: nothing to find, no decision.
    s.players[0].deck = vec![];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(0)).unwrap();
    assert!(game.state.players[0].hand.is_empty());
    assert_eq!((game.state.turn, game.state.current), (2, 1));
}

/// Is attack `index` of `attacker` legal in turn 3 against a Charmander?
fn can_attack(attacker: InPlay, index: u8) -> bool {
    let game = Game::from_state(setup(3, attacker, InPlay::new(charmander(), 0)), 1);
    game.legal_actions().contains(&Action::Attack(index))
}

/// `types` attached to `card`, with 10 damage on it.
fn damaged(card: CardId, types: &[EnergyType]) -> InPlay {
    let mut mon = with_energy(card, types);
    mon.damage = 10;
    mon
}

#[test]
fn cutting_riposte_costs_only_darkness_while_damaged() {
    use EnergyType::{Darkness, Water};
    // Crawdaunt MEG 85 Cutting Riposte (index 1): 130 for [D, D, C], [D] with damage counters on it.
    let crawdaunt = print("MEG", "85");
    assert!(can_attack(damaged(crawdaunt, &[Darkness]), 1));
    assert!(!can_attack(with_energy(crawdaunt, &[Darkness]), 1));
    // A wrong type does not pay it, and the full cost always does.
    assert!(!can_attack(damaged(crawdaunt, &[Water]), 1));
    assert!(can_attack(
        with_energy(crawdaunt, &[Darkness, Darkness, Water]),
        1
    ));
    let dragapult = print("TWM", "130");
    let mut game = Game::from_state(
        setup(
            3,
            damaged(crawdaunt, &[Darkness]),
            InPlay::new(dragapult, 0),
        ),
        1,
    );
    game.step(&Action::Attack(1)).unwrap();
    assert_eq!(
        logged(&game, EventKind::Damage),
        vec![(1, Some(dragapult), 130)]
    );
}

#[test]
fn raging_tentacles_costs_only_fighting_while_damaged() {
    use EnergyType::{Fighting, Water};
    // Grapploct SSP 113 Raging Tentacles (index 1): 130 for [F, F, C], [F] with damage counters on it.
    let grapploct = print("SSP", "113");
    assert!(can_attack(damaged(grapploct, &[Fighting]), 1));
    assert!(!can_attack(with_energy(grapploct, &[Fighting]), 1));
    assert!(!can_attack(damaged(grapploct, &[Water]), 1));
    assert!(can_attack(
        with_energy(grapploct, &[Fighting, Fighting, Water]),
        1
    ));
    let dragapult = print("TWM", "130");
    let mut game = Game::from_state(
        setup(
            3,
            damaged(grapploct, &[Fighting]),
            InPlay::new(dragapult, 0),
        ),
        1,
    );
    game.step(&Action::Attack(1)).unwrap();
    assert_eq!(
        logged(&game, EventKind::Damage),
        vec![(1, Some(dragapult), 130)]
    );
}

#[test]
fn meloetta_attacks_on_the_first_turn_of_the_player_who_goes_first() {
    // Meloetta ex BLK 44 (Debut Performance): Echoed Voice costs [P].
    let meloetta = print("BLK", "44");
    let ready = |turn: u16, attacker: InPlay, defender: InPlay| {
        has_attack(&Game::from_state(setup(turn, attacker, defender), 1))
    };
    let psychic = [EnergyType::Psychic];
    let iron_thorns = print("TWM", "77");
    assert!(ready(
        1,
        with_energy(meloetta, &psychic),
        InPlay::new(charmander(), 0)
    ));
    // A Pokémon without the Ability still can't (Abra MEG 54 Teleportation Attack costs [P]).
    let abra = print("MEG", "54");
    assert!(!ready(
        1,
        with_energy(abra, &psychic),
        InPlay::new(charmander(), 0)
    ));
    // Its Ability off (Initialization of an Active Iron Thorns ex): no attack in the first turn.
    assert!(!ready(
        1,
        with_energy(meloetta, &psychic),
        InPlay::new(iron_thorns, 0)
    ));
    // Without the Energy it can't attack either, and on the Bench the Ability does nothing.
    assert!(!ready(
        1,
        InPlay::new(meloetta, 0),
        InPlay::new(charmander(), 0)
    ));
    let mut s = setup(1, with_energy(abra, &psychic), InPlay::new(charmander(), 0));
    s.players[0].bench = vec![with_energy(meloetta, &psychic)];
    assert!(!has_attack(&Game::from_state(s, 1)));
    // Later turns follow the normal rules for everyone.
    assert!(ready(
        3,
        with_energy(abra, &psychic),
        InPlay::new(charmander(), 0)
    ));
    // The attack really hits.
    let mut game = Game::from_state(
        setup(
            1,
            with_energy(meloetta, &psychic),
            InPlay::new(charmander(), 0),
        ),
        1,
    );
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(game.state.players[1].active.as_ref().unwrap().damage, 30);
}
