//! Pokémon Checkup and Special Conditions between turns.

use pkm_engine::actions::Action;
use pkm_engine::cards::{CardId, EnergyType};
use pkm_engine::game::Game;
use pkm_engine::state::{EventKind, GameResult, InPlay, Rotation, Slot, State};
use pkm_engine::testing::{blank_state, energy, logged, print};

fn froakie() -> CardId {
    print("SCR", "39")
}

fn charmander() -> CardId {
    print("ASC", "20")
}

fn charmeleon() -> CardId {
    print("PFL", "12")
}

/// Both players have a Charmander active, a 10-card deck and 6 prizes.
fn base(turn: u16, current: usize) -> State {
    let mut s = blank_state(turn, current);
    for pl in &mut s.players {
        pl.active = Some(InPlay::new(charmander(), 0));
        pl.deck = vec![energy(EnergyType::Water); 10];
        pl.prizes = vec![energy(EnergyType::Water); 6];
    }
    s
}

fn active(game: &Game, p: usize) -> &InPlay {
    game.state.players[p].active.as_ref().unwrap()
}

#[test]
fn poison_and_burn_between_turns() {
    let mut s = base(3, 0);
    let mon = s.players[0].active.as_mut().unwrap();
    mon.poisoned = true;
    mon.burned = true;
    let mut game = Game::from_state(s, 1);
    game.step(&Action::EndTurn).unwrap();
    assert_eq!(active(&game, 0).damage, 30);
    assert!(active(&game, 0).poisoned);
}

#[test]
fn checkup_damage_is_logged_as_counters() {
    // Poisoned: 10 for player 1's Active. Poisoned and Burned: 10, then 20 for player 0's.
    let mut s = base(3, 0);
    s.players[1].active.as_mut().unwrap().poisoned = true;
    let mut game = Game::from_state(s, 1);
    game.step(&Action::EndTurn).unwrap();
    assert_eq!(
        logged(&game, EventKind::Counters),
        vec![(1, Some(charmander()), 10)]
    );

    let mut s = base(3, 0);
    let mon = s.players[0].active.as_mut().unwrap();
    mon.poisoned = true;
    mon.burned = true;
    let mut game = Game::from_state(s, 1);
    game.step(&Action::EndTurn).unwrap();
    let c = Some(charmander());
    assert_eq!(
        logged(&game, EventKind::Counters),
        vec![(0, c, 10), (0, c, 20)]
    );
}

#[test]
fn asleep_blocks_attack_and_retreat() {
    let mut s = base(3, 0);
    let mut mon = InPlay::new(charmander(), 0);
    mon.energy = vec![energy(EnergyType::Fire); 3];
    mon.rotation = Some(Rotation::Asleep);
    s.players[0].active = Some(mon);
    s.players[0].bench.push(InPlay::new(charmander(), 0));
    let game = Game::from_state(s, 1);
    assert!(
        !game
            .legal_actions()
            .iter()
            .any(|a| matches!(a, Action::Attack(_) | Action::Retreat { .. }))
    );
}

#[test]
fn paralysis_wears_off_after_owners_next_turn() {
    let mut s = base(4, 1);
    let mut mon = InPlay::new(charmander(), 0);
    mon.energy = vec![energy(EnergyType::Fire); 3];
    mon.rotation = Some(Rotation::Paralyzed { since_turn: 4 });
    s.players[0].active = Some(mon);
    let mut game = Game::from_state(s, 1);
    game.step(&Action::EndTurn).unwrap();
    assert_eq!(game.state.turn, 5);
    assert!(matches!(
        active(&game, 0).rotation,
        Some(Rotation::Paralyzed { .. })
    ));
    assert!(
        !game
            .legal_actions()
            .iter()
            .any(|a| matches!(a, Action::Attack(_)))
    );
    game.step(&Action::EndTurn).unwrap();
    assert_eq!(active(&game, 0).rotation, None);
}

#[test]
fn confusion_either_hits_or_hurts_self() {
    let (mut hit, mut hurt) = (false, false);
    for seed in 0..40 {
        let mut s = base(3, 0);
        let mut mon = InPlay::new(froakie(), 0);
        mon.energy = vec![energy(EnergyType::Water); 2];
        mon.rotation = Some(Rotation::Confused);
        s.players[0].active = Some(mon);
        let mut game = Game::from_state(s, seed);
        game.step(&Action::Attack(0)).unwrap();
        let (def, att) = (active(&game, 1).damage, active(&game, 0).damage);
        // The Confusion coin is logged: heads = the attack hits.
        let heads = (def == 40) as i16;
        assert_eq!(logged(&game, EventKind::CoinFlip), vec![(0, None, heads)]);
        match (def, att) {
            (40, 0) => hit = true,
            (0, 30) => hurt = true,
            other => panic!("seed {seed}: unexpected damage {other:?}"),
        }
    }
    assert!(hit && hurt);
}

#[test]
fn checkup_coins_are_logged_by_the_owner() {
    // Player 0's Active is Burned and Asleep, player 1's is Asleep: three coins, current player
    // first, burn before sleep. Poison and Paralysis flip nothing.
    let (mut healed, mut woke) = (false, false);
    for seed in 0..16 {
        let mut s = base(3, 0);
        let mon = s.players[0].active.as_mut().unwrap();
        mon.burned = true;
        mon.poisoned = true;
        mon.rotation = Some(Rotation::Asleep);
        s.players[1].active.as_mut().unwrap().rotation = Some(Rotation::Asleep);
        let mut game = Game::from_state(s, seed);
        game.step(&Action::EndTurn).unwrap();
        let coins = logged(&game, EventKind::CoinFlip);
        let who: Vec<u8> = coins.iter().map(|c| c.0).collect();
        assert_eq!(who, [0, 0, 1]);
        assert!(coins.iter().all(|c| c.1.is_none()));
        assert_eq!(coins[0].2 == 1, !active(&game, 0).burned);
        assert_eq!(coins[1].2 == 1, active(&game, 0).rotation.is_none());
        assert_eq!(coins[2].2 == 1, active(&game, 1).rotation.is_none());
        healed |= coins[0].2 == 1;
        woke |= coins[1].2 == 1;
    }
    assert!(healed && woke);

    let mut s = base(4, 1);
    let mon = s.players[0].active.as_mut().unwrap();
    mon.poisoned = true;
    mon.rotation = Some(Rotation::Paralyzed { since_turn: 4 });
    let mut game = Game::from_state(s, 1);
    game.step(&Action::EndTurn).unwrap();
    assert!(logged(&game, EventKind::CoinFlip).is_empty());
}

#[test]
fn evolving_and_retreating_clear_conditions() {
    // Evolving clears poison.
    let mut s = base(3, 0);
    s.players[0].hand = vec![charmeleon()];
    let mon = s.players[0].active.as_mut().unwrap();
    mon.turn_played = 1;
    mon.poisoned = true;
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Evolve {
        card: charmeleon(),
        target: Slot::Active,
    })
    .unwrap();
    assert!(!active(&game, 0).poisoned);

    // Asleep cannot retreat; poisoned can, and the benched Pokémon is clean.
    let mut s = base(3, 0);
    let mut mon = InPlay::new(charmander(), 0);
    mon.energy = vec![energy(EnergyType::Fire); 3];
    mon.rotation = Some(Rotation::Asleep);
    mon.poisoned = true;
    s.players[0].active = Some(mon.clone());
    s.players[0].bench.push(InPlay::new(charmander(), 0));
    let game = Game::from_state(s, 1);
    assert!(
        !game
            .legal_actions()
            .iter()
            .any(|a| matches!(a, Action::Retreat { .. }))
    );

    let mut s = base(3, 0);
    mon.rotation = None;
    s.players[0].active = Some(mon);
    s.players[0].bench.push(InPlay::new(charmander(), 0));
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Retreat { to: 0 }).unwrap();
    while game.state.players[0].bench[0].cards.len() != 1 || !game.state.pending.is_empty() {
        let a = game.legal_actions()[0].clone();
        game.step(&a).unwrap();
    }
    assert!(!game.state.players[0].bench[0].poisoned);
}

#[test]
fn simultaneous_knockouts_in_checkup_tie() {
    let mut s = base(3, 0);
    for pl in &mut s.players {
        let mon = pl.active.as_mut().unwrap();
        mon.poisoned = true;
        mon.damage = mon.printed_hp() - 10;
    }
    let mut game = Game::from_state(s, 1);
    game.step(&Action::EndTurn).unwrap();
    assert_eq!(game.result(), Some(GameResult::Tie));
}

/// Froslass with Freezing Shroud.
fn froslass() -> CardId {
    print("PR-SV", "117")
}

fn battle_cage() -> CardId {
    print("PFL", "85")
}

#[test]
fn freezing_shroud_hits_pokemon_with_abilities() {
    let (latias, fezandipiti) = (print("SSP", "76"), print("ASC", "142"));
    let make = || {
        let mut s = base(3, 0);
        s.players[0].bench = vec![InPlay::new(froslass(), 0), InPlay::new(fezandipiti, 0)];
        s.players[1].active = Some(InPlay::new(latias, 0));
        s.players[1].bench = vec![InPlay::new(fezandipiti, 0)];
        s
    };
    let damage = |game: &Game| {
        let p = &game.state.players;
        [
            p[0].active.as_ref().unwrap().damage,
            p[0].bench[0].damage,
            p[0].bench[1].damage,
            p[1].active.as_ref().unwrap().damage,
            p[1].bench[0].damage,
        ]
    };
    // Every Pokémon with an Ability gets 1 counter; Charmander (none) and Froslass itself don't.
    let mut game = Game::from_state(make(), 1);
    game.step(&Action::EndTurn).unwrap();
    assert_eq!(damage(&game), [0, 0, 10, 10, 10]);
    assert_eq!(logged(&game, EventKind::Counters).len(), 3);
    // Two Froslass: 2 counters each.
    let mut s = make();
    s.players[0].bench.push(InPlay::new(froslass(), 0));
    let mut game = Game::from_state(s, 1);
    game.step(&Action::EndTurn).unwrap();
    assert_eq!(damage(&game), [0, 0, 20, 20, 20]);
    // Battle Cage: none on the opponent's Benched Pokémon; its own still get theirs.
    let mut s = make();
    s.stadium = Some((battle_cage(), 1));
    let mut game = Game::from_state(s, 1);
    game.step(&Action::EndTurn).unwrap();
    assert_eq!(damage(&game), [0, 0, 10, 10, 0]);
}

/// Team Rocket's Tyranitar DRI 96 (Stage 2): Sand Stream.
fn tyranitar() -> CardId {
    print("DRI", "96")
}

#[test]
fn sand_stream_puts_counters_on_the_opponents_basic_pokemon() {
    let pyroduct = print("DLR", "94");
    let shuppet = print("PBL", "33");
    let make = |tyranitar_slot: Slot| {
        let mut s = base(3, 0);
        match tyranitar_slot {
            Slot::Active => s.players[0].active = Some(InPlay::new(tyranitar(), 0)),
            Slot::Bench(_) => s.players[0].bench.push(InPlay::new(tyranitar(), 0)),
        }
        // Their Active and first Benched Pokémon are Basic, the second one is an Evolution.
        s.players[1].bench = vec![InPlay::new(froakie(), 0), InPlay::new(charmeleon(), 0)];
        s
    };
    let damage = |game: &Game| {
        let p = &game.state.players[1];
        [
            p.active.as_ref().unwrap().damage,
            p.bench[0].damage,
            p.bench[1].damage,
        ]
    };
    // Active Tyranitar: 2 counters on each Basic Pokémon, none on the Evolution; its own side is safe.
    let mut game = Game::from_state(make(Slot::Active), 1);
    game.step(&Action::EndTurn).unwrap();
    assert_eq!(damage(&game), [20, 20, 0]);
    assert_eq!(active(&game, 0).damage, 0);
    assert_eq!(
        logged(&game, EventKind::Counters),
        vec![(1, Some(charmander()), 20), (1, Some(froakie()), 20)]
    );
    // On the Bench it does nothing.
    let mut game = Game::from_state(make(Slot::Bench(0)), 1);
    game.step(&Action::EndTurn).unwrap();
    assert_eq!(damage(&game), [0, 0, 0]);
    // Its Ability off (Legendary Pyroduct): nothing.
    let mut s = make(Slot::Active);
    s.stadium = Some((pyroduct, 1));
    let mut game = Game::from_state(s, 1);
    game.step(&Action::EndTurn).unwrap();
    assert_eq!(damage(&game), [0, 0, 0]);
    // Battle Cage: none on their Benched Pokémon, the Active still gets them.
    let mut s = make(Slot::Active);
    s.stadium = Some((battle_cage(), 1));
    let mut game = Game::from_state(s, 1);
    game.step(&Action::EndTurn).unwrap();
    assert_eq!(damage(&game), [20, 0, 0]);
    // Shuppet's shield against effects of Abilities (damage counters are not damage).
    let mut s = make(Slot::Active);
    s.players[1].bench[0] = InPlay::new(shuppet, 0);
    let mut game = Game::from_state(s, 1);
    game.step(&Action::EndTurn).unwrap();
    assert_eq!(damage(&game), [20, 0, 0]);
}
