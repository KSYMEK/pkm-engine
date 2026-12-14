//! Attacks with chosen targets and counters: Phantom Dive, Cruel Arrow, Trifrost, Thunder Raid, Pinpoint Dive.

use pkm_engine::actions::{Action, Side};
use pkm_engine::cards::EnergyType::{Psychic, Water};
use pkm_engine::cards::{CardId, EnergyType, card};
use pkm_engine::effects::PromptKind;
use pkm_engine::game::Game;
use pkm_engine::observe::effect_prompt;
use pkm_engine::state::{Decision, EventKind, GameResult, InPlay, Slot};
use pkm_engine::testing::{coin_seed, energy, logged, print};

use crate::common::{
    attack_theirs, charmander, choose_slot, damage_on, dragapult, fezandipiti, froakie, kangaskhan,
    latias, setup, water, with_energy,
};

fn munkidori() -> CardId {
    print("TWM", "95")
}

fn budew() -> CardId {
    print("ASC", "16")
}

fn meowth() -> CardId {
    print("POR", "62")
}

#[test]
fn phantom_dive_distributes_six_counters() {
    let attacker = with_energy(dragapult(), &[EnergyType::Fire, EnergyType::Psychic]);
    let mut s = setup(attacker, InPlay::new(dragapult(), 0));
    s.players[1].bench.push(InPlay::new(dragapult(), 0)); // Tera on the bench still gets counters
    s.players[1].bench.push(InPlay::new(froakie(), 0));
    let mut game = Game::from_state(s, 1);

    game.step(&Action::Attack(1)).unwrap();
    assert_eq!(damage_on(&game, 1, Slot::Active), 200);
    let both = vec![
        choose_slot(Side::Theirs, Slot::Bench(0)),
        choose_slot(Side::Theirs, Slot::Bench(1)),
    ];
    for i in 0..6 {
        assert_eq!(game.decision_player(), 0);
        assert_eq!(game.legal_actions(), both);
        // Four counters on the Tera Pokémon, two on the other one.
        let slot = if i < 4 { 0 } else { 1 };
        game.step(&choose_slot(Side::Theirs, Slot::Bench(slot)))
            .unwrap();
    }
    assert_eq!(damage_on(&game, 1, Slot::Bench(0)), 40);
    assert_eq!(damage_on(&game, 1, Slot::Bench(1)), 20);
    assert_eq!(game.state.turn, 4);
    let attack = vec![(1, Some(dragapult()), 200)];
    assert_eq!(logged(&game, EventKind::Damage), attack);
    let counters = logged(&game, EventKind::Counters);
    assert_eq!(counters.len(), 6);
    assert_eq!(counters[0], (1, Some(dragapult()), 10));
    assert_eq!(counters[5], (1, Some(froakie()), 10));
}

#[test]
fn phantom_dive_knocks_out_three_and_wins() {
    let attacker = with_energy(dragapult(), &[EnergyType::Fire, EnergyType::Psychic]);
    let mut s = setup(attacker, InPlay::new(charmander(), 0));
    s.players[0].prizes = vec![water(); 3];
    let mut hurt_ex = InPlay::new(fezandipiti(), 0);
    hurt_ex.damage = 180; // 30 HP left
    let survivor = InPlay::new(froakie(), 0);
    s.players[1].bench = vec![hurt_ex, InPlay::new(budew(), 0), survivor];
    let mut game = Game::from_state(s, 1);

    game.step(&Action::Attack(1)).unwrap();
    for slot in [0, 0, 0, 1, 1, 1] {
        game.step(&choose_slot(Side::Theirs, Slot::Bench(slot)))
            .unwrap();
    }
    // Active (1 prize) + ex (2) + Budew (1) is worth 4, and only 3 were left.
    assert_eq!(game.result(), Some(GameResult::Win(0)));
    assert!(game.state.pending.is_empty() && game.state.effects.is_empty());
    assert!(game.state.players[0].prizes.is_empty());
    assert_eq!(logged(&game, EventKind::KnockOut).len(), 3);
    assert_eq!(logged(&game, EventKind::Prizes), vec![(0, None, 3)]);
}

#[test]
fn cruel_arrow_knocks_out_a_benched_ex_for_two_prizes() {
    let attacker = with_energy(fezandipiti(), &[EnergyType::Water; 3]);
    let mut s = setup(attacker, InPlay::new(charmander(), 0));
    let mut hurt_ex = InPlay::new(meowth(), 0);
    hurt_ex.damage = 70; // Meowth ex: 170 HP, 100 left
    s.players[1].bench.push(hurt_ex);
    let mut game = Game::from_state(s, 1);

    game.step(&Action::Attack(0)).unwrap();
    game.step(&choose_slot(Side::Theirs, Slot::Bench(0)))
        .unwrap();
    let hit = vec![(1, Some(meowth()), 100)];
    assert_eq!(logged(&game, EventKind::Damage), hit);
    let ko = vec![(1, Some(meowth()), 0)];
    assert_eq!(logged(&game, EventKind::KnockOut), ko);
    assert_eq!(logged(&game, EventKind::Prizes), vec![(0, None, 2)]);
    assert_eq!(game.state.players[0].prizes.len(), 4);
    assert_eq!(game.state.turn, 4);
}

#[test]
fn cruel_arrow_into_the_active_applies_weakness() {
    // Fezandipiti ex is a Darkness Pokémon and Munkidori is weak to Darkness: 100 doubled.
    assert_eq!(card(fezandipiti()).types, vec![EnergyType::Darkness]);
    assert_eq!(card(munkidori()).weakness, Some(EnergyType::Darkness));
    let attacker = with_energy(fezandipiti(), &[EnergyType::Water; 3]);
    let mut s = setup(attacker, InPlay::new(munkidori(), 0));
    s.players[1].bench.push(InPlay::new(froakie(), 0));
    let mut game = Game::from_state(s, 1);

    game.step(&Action::Attack(0)).unwrap();
    game.step(&choose_slot(Side::Theirs, Slot::Active)).unwrap();
    let hit = vec![(1, Some(munkidori()), 200)];
    assert_eq!(logged(&game, EventKind::Damage), hit);
    let ko = vec![(1, Some(munkidori()), 0)];
    assert_eq!(logged(&game, EventKind::KnockOut), ko);
}

#[test]
fn phantom_dive_without_bench_just_hits() {
    let attacker = with_energy(dragapult(), &[EnergyType::Fire, EnergyType::Psychic]);
    let s = setup(attacker, InPlay::new(dragapult(), 0));
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(1)).unwrap();
    assert_eq!(damage_on(&game, 1, Slot::Active), 200);
    assert_eq!(game.state.turn, 4);
}

#[test]
fn tera_blocks_bench_attack_damage_only() {
    let attacker = || with_energy(fezandipiti(), &[EnergyType::Water; 3]);
    let build = || {
        let mut s = setup(attacker(), InPlay::new(dragapult(), 0));
        s.players[1].bench.push(InPlay::new(dragapult(), 0));
        s.players[1].bench.push(InPlay::new(munkidori(), 0));
        s
    };
    let all = vec![
        choose_slot(Side::Theirs, Slot::Active),
        choose_slot(Side::Theirs, Slot::Bench(0)),
        choose_slot(Side::Theirs, Slot::Bench(1)),
    ];

    // Benched Tera Pokémon: no damage.
    let mut game = Game::from_state(build(), 1);
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(game.legal_actions(), all);
    game.step(&all[1]).unwrap();
    assert_eq!(damage_on(&game, 1, Slot::Bench(0)), 0);
    assert_eq!(game.state.turn, 4);

    // Active Tera Pokémon is not protected.
    let mut game = Game::from_state(build(), 1);
    game.step(&Action::Attack(0)).unwrap();
    game.step(&all[0]).unwrap();
    assert_eq!(damage_on(&game, 1, Slot::Active), 100);

    // Benched non-Tera Pokémon: 100, with no Weakness (Munkidori is weak to Darkness).
    let mut game = Game::from_state(build(), 1);
    game.step(&Action::Attack(0)).unwrap();
    game.step(&all[2]).unwrap();
    assert_eq!(damage_on(&game, 1, Slot::Bench(1)), 100);
}

/// Mew ex: Teleportation Burst 30, may switch this Pokémon with a Benched one.
fn mew() -> CardId {
    print("30C", "66")
}

/// Kyurem: Trifrost, 110 to 3 of the opponent's Pokémon.
fn kyurem() -> CardId {
    print("SFA", "47")
}

/// Zeraora: Scratch, Thunder Raid.
fn zeraora() -> CardId {
    print("DRI", "78")
}

fn trifrost_attacker() -> InPlay {
    with_energy(
        kyurem(),
        &[
            EnergyType::Water,
            EnergyType::Water,
            EnergyType::Metal,
            EnergyType::Metal,
            EnergyType::Fire,
        ],
    )
}

#[test]
fn trifrost_hits_three_different_pokemon() {
    let mut s = setup(trifrost_attacker(), InPlay::new(kangaskhan(), 0));
    s.players[1].bench = vec![
        InPlay::new(latias(), 0),
        InPlay::new(mew(), 0),
        InPlay::new(charmander(), 0),
    ];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(0)).unwrap();
    assert!(
        game.state.players[0]
            .active
            .as_ref()
            .unwrap()
            .energy
            .is_empty()
    );
    assert_eq!(game.state.players[0].discard.len(), 5);
    assert_eq!(game.legal_actions().len(), 4);
    assert_eq!(
        effect_prompt(&game.state).unwrap().kind,
        PromptKind::DamageTo
    );
    assert_eq!(effect_prompt(&game.state).unwrap().count, 0);
    assert_eq!(effect_prompt(&game.state).unwrap().max, 3);
    game.step(&attack_theirs(Slot::Active)).unwrap();
    assert!(!game.legal_actions().contains(&attack_theirs(Slot::Active)));
    assert_eq!(effect_prompt(&game.state).unwrap().count, 1);
    game.step(&attack_theirs(Slot::Bench(0))).unwrap();
    game.step(&attack_theirs(Slot::Bench(2))).unwrap();
    let damage = logged(&game, EventKind::Damage);
    assert_eq!(
        damage,
        vec![
            (1, Some(kangaskhan()), 110),
            (1, Some(latias()), 110),
            (1, Some(charmander()), 110)
        ]
    );
    assert_eq!(game.state.players[0].prizes.len(), 5);
    assert_eq!(game.state.players[1].bench.len(), 2);
    assert_eq!(game.state.turn, 4);
}

#[test]
fn trifrost_with_fewer_targets_hits_them_all() {
    let mut s = setup(trifrost_attacker(), InPlay::new(kangaskhan(), 0));
    s.players[1].bench = vec![InPlay::new(latias(), 0)];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(game.legal_actions().len(), 2);
    game.step(&attack_theirs(Slot::Bench(0))).unwrap();
    assert_eq!(game.legal_actions(), vec![attack_theirs(Slot::Active)]);
    game.step(&attack_theirs(Slot::Active)).unwrap();
    assert_eq!(damage_on(&game, 1, Slot::Active), 110);
    assert_eq!(damage_on(&game, 1, Slot::Bench(0)), 110);
    assert_eq!(game.state.turn, 4);
}

#[test]
fn trifrost_resolves_two_knockouts_once_after_the_attack() {
    let mut s = setup(trifrost_attacker(), InPlay::new(froakie(), 0));
    s.players[1].bench = vec![InPlay::new(charmander(), 0), InPlay::new(mew(), 0)];
    let mut game = Game::from_state(s.clone(), 1);
    game.step(&Action::Attack(0)).unwrap();
    for slot in [Slot::Active, Slot::Bench(0), Slot::Bench(1)] {
        // Nothing is knocked out until the whole attack is chosen.
        assert_eq!(game.state.players[0].prizes.len(), 6);
        game.step(&attack_theirs(slot)).unwrap();
    }
    assert_eq!(game.state.players[0].prizes.len(), 4);
    assert_eq!(
        game.state.pending.last().unwrap().decision,
        Decision::PromoteActive
    );
    assert_eq!(game.decision_player(), 1);
    assert_eq!(game.state.turn, 3);
    assert_eq!(game.result(), None);

    // Taking the last prizes wins right after the attack.
    s.players[0].prizes = vec![water(); 2];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(0)).unwrap();
    for slot in [Slot::Active, Slot::Bench(0), Slot::Bench(1)] {
        game.step(&attack_theirs(slot)).unwrap();
    }
    assert_eq!(game.result(), Some(GameResult::Win(0)));
}

#[test]
fn thunder_raid_targets_only_benched_ex() {
    let make = || {
        let attacker = with_energy(zeraora(), &[EnergyType::Lightning; 3]);
        let mut s = setup(attacker, InPlay::new(kangaskhan(), 0));
        s.players[1].bench = vec![
            InPlay::new(froakie(), 0),
            InPlay::new(latias(), 0),
            InPlay::new(dragapult(), 0),
        ];
        Game::from_state(s, 1)
    };
    let mut game = make();
    game.step(&Action::Attack(1)).unwrap();
    assert!(
        game.state.players[0]
            .active
            .as_ref()
            .unwrap()
            .energy
            .is_empty()
    );
    assert_eq!(game.state.players[0].discard.len(), 3);
    assert_eq!(
        game.legal_actions(),
        vec![attack_theirs(Slot::Bench(1)), attack_theirs(Slot::Bench(2))]
    );
    game.step(&attack_theirs(Slot::Bench(1))).unwrap();
    assert_eq!(
        logged(&game, EventKind::Damage),
        vec![(1, Some(latias()), 210)]
    );
    assert_eq!(game.state.players[0].prizes.len(), 4);
    assert_eq!(game.state.turn, 4);

    // A Tera ex takes nothing: no Damage event, no knockout.
    let mut game = make();
    game.step(&Action::Attack(1)).unwrap();
    game.step(&attack_theirs(Slot::Bench(2))).unwrap();
    assert!(logged(&game, EventKind::Damage).is_empty());
    assert_eq!(damage_on(&game, 1, Slot::Bench(2)), 0);
    assert_eq!(game.state.players[0].prizes.len(), 6);
    assert_eq!(game.state.turn, 4);
}

#[test]
fn thunder_raid_without_benched_ex_only_discards() {
    let attacker = with_energy(zeraora(), &[EnergyType::Lightning; 3]);
    let mut s = setup(attacker, InPlay::new(kangaskhan(), 0));
    s.players[1].bench = vec![InPlay::new(froakie(), 0)];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(1)).unwrap();
    assert_eq!(game.state.players[0].discard.len(), 3);
    assert!(logged(&game, EventKind::Damage).is_empty());
    assert_eq!(game.state.turn, 4);
}

/// Stage 2 Psychic: Powerful Hand [P], 2 counters per card in my hand.
fn alakazam() -> CardId {
    print("MEG", "56")
}

/// Stage 1 Darkness: Haunt [D], 3 counters on their Active.
fn haunter() -> CardId {
    print("POR", "49")
}

/// Basic Psychic Ancient: Hex Hurl [C, C, C] 90, 2 counters on their Bench as I like.
fn flutter_mane() -> CardId {
    print("TEF", "78")
}

/// Stage 1 Grass: Cursed Drop [G], 4 counters on their Pokémon as I like.
fn sinistcha() -> CardId {
    print("TWM", "22")
}

fn mist_energy() -> CardId {
    print("TEF", "161")
}

fn counters_logged(game: &Game) -> Vec<(u8, Option<CardId>, i16)> {
    logged(game, EventKind::Counters)
}

#[test]
fn counter_placing_attacks() {
    // Powerful Hand: 2 counters for each card in my hand, at once, no Damage event.
    let mut s = setup(
        with_energy(alakazam(), &[Psychic]),
        InPlay::new(kangaskhan(), 0),
    );
    s.players[0].hand = vec![water(); 4];
    let mut game = Game::from_state(s.clone(), 1);
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(counters_logged(&game), vec![(1, Some(kangaskhan()), 80)]);
    assert!(logged(&game, EventKind::Damage).is_empty());
    assert_eq!(damage_on(&game, 1, Slot::Active), 80);
    // An empty hand puts none.
    s.players[0].hand.clear();
    let mut game = Game::from_state(s.clone(), 1);
    game.step(&Action::Attack(0)).unwrap();
    assert!(counters_logged(&game).is_empty());
    // Mist Energy stops the effect of the attack.
    s.players[0].hand = vec![water(); 4];
    s.players[1].active = Some(with_energy(kangaskhan(), &[]));
    s.players[1].active.as_mut().unwrap().energy = vec![mist_energy()];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(0)).unwrap();
    assert!(counters_logged(&game).is_empty());
    assert_eq!(damage_on(&game, 1, Slot::Active), 0);

    // Haunt: 3 counters on their Active.
    let s = setup(
        with_energy(haunter(), &[EnergyType::Darkness]),
        InPlay::new(kangaskhan(), 0),
    );
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(counters_logged(&game), vec![(1, Some(kangaskhan()), 30)]);

    // Hex Hurl: 90, then 2 counters one at a time on their Bench.
    let mut s = setup(
        with_energy(flutter_mane(), &[Water; 3]),
        InPlay::new(kangaskhan(), 0),
    );
    s.players[1].bench = vec![InPlay::new(froakie(), 0), InPlay::new(charmander(), 0)];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(0)).unwrap();
    let both = vec![
        choose_slot(Side::Theirs, Slot::Bench(0)),
        choose_slot(Side::Theirs, Slot::Bench(1)),
    ];
    for _ in 0..2 {
        assert_eq!(game.legal_actions(), both);
        game.step(&choose_slot(Side::Theirs, Slot::Bench(1)))
            .unwrap();
    }
    assert_eq!(damage_on(&game, 1, Slot::Active), 90);
    assert_eq!(damage_on(&game, 1, Slot::Bench(1)), 20);
    assert_eq!(game.state.turn, 4);

    // Cursed Drop: 4 counters on any of their Pokémon, the Active too.
    let mut s = setup(
        with_energy(sinistcha(), &[EnergyType::Grass]),
        InPlay::new(kangaskhan(), 0),
    );
    s.players[1].bench = vec![InPlay::new(froakie(), 0)];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(0)).unwrap();
    let any = vec![
        choose_slot(Side::Theirs, Slot::Active),
        choose_slot(Side::Theirs, Slot::Bench(0)),
    ];
    for i in 0..4 {
        assert_eq!(game.legal_actions(), any);
        let slot = if i < 1 { Slot::Active } else { Slot::Bench(0) };
        game.step(&choose_slot(Side::Theirs, slot)).unwrap();
    }
    assert_eq!(damage_on(&game, 1, Slot::Active), 10);
    assert_eq!(damage_on(&game, 1, Slot::Bench(0)), 30);
    assert_eq!(game.state.turn, 4);
}

/// Shaymin TEF 13, Pinpoint Dive: 60 damage to 1 Benched Pokémon ex (no Pokémon V is legal in
/// Standard, so "ex or V" is ex), nothing to the Active; without a Benched ex nothing happens.
#[test]
fn pinpoint_dive_hits_only_a_benched_ex() {
    let shaymin = with_energy(print("TEF", "13"), &[EnergyType::Grass]);
    let make = |bench: Vec<InPlay>| {
        let mut s = setup(shaymin.clone(), InPlay::new(kangaskhan(), 0));
        s.players[1].bench = bench;
        Game::from_state(s, 1)
    };
    let mut game = make(vec![InPlay::new(froakie(), 0), InPlay::new(latias(), 0)]);
    game.step(&Action::Attack(0)).unwrap();
    let ex = choose_slot(Side::Theirs, Slot::Bench(1));
    assert_eq!(game.legal_actions(), vec![ex.clone()]);
    game.step(&ex).unwrap();
    assert_eq!(
        logged(&game, EventKind::Damage),
        vec![(1, Some(latias()), 60)]
    );
    assert_eq!(game.state.turn, 4);

    let mut game = make(vec![InPlay::new(froakie(), 0)]);
    game.step(&Action::Attack(0)).unwrap();
    assert!(logged(&game, EventKind::Damage).is_empty());
    assert_eq!(game.state.turn, 4);
}

fn arboliva() -> CardId {
    print("DRI", "23")
}

fn spiritomb() -> CardId {
    print("MEG", "87")
}

#[test]
fn oil_salvo_spreads_six_hits() {
    // Spiritomb is weak to Grass: 6 hits of 20 on one Pokémon are 120, never doubled.
    let mut s = setup(
        with_energy(arboliva(), &[EnergyType::Grass]),
        InPlay::new(spiritomb(), 0),
    );
    s.players[1].bench = vec![InPlay::new(charmander(), 0)];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(
        effect_prompt(&game.state).unwrap().kind,
        PromptKind::DamageTo
    );
    let all = vec![
        choose_slot(Side::Theirs, Slot::Active),
        choose_slot(Side::Theirs, Slot::Bench(0)),
    ];
    for _ in 0..6 {
        // The same Pokémon may be chosen again, and no damage lands before the last choice.
        assert_eq!(game.legal_actions(), all);
        assert!(logged(&game, EventKind::Damage).is_empty());
        game.step(&choose_slot(Side::Theirs, Slot::Active)).unwrap();
    }
    assert_eq!(
        logged(&game, EventKind::Damage),
        vec![(1, Some(spiritomb()), 120)]
    );

    // 3 + 3 on two Pokémon: one hit of 60 each.
    let mut s = setup(
        with_energy(arboliva(), &[EnergyType::Grass]),
        InPlay::new(kangaskhan(), 0),
    );
    s.players[1].bench = vec![InPlay::new(charmander(), 0)];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(0)).unwrap();
    for slot in [Slot::Active, Slot::Bench(0)] {
        for _ in 0..3 {
            game.step(&choose_slot(Side::Theirs, slot)).unwrap();
        }
    }
    assert_eq!(
        logged(&game, EventKind::Damage),
        vec![(1, Some(kangaskhan()), 60), (1, Some(charmander()), 60)]
    );
    assert_eq!(game.state.turn, 4);
}

/// Mega Greninja ex CRI 22: Water, 350 HP, weak to Lightning.
fn greninja() -> InPlay {
    InPlay::new(print("CRI", "22"), 0)
}

#[test]
fn mega_eelektross_hits_two_for_sixty() {
    // Mega Eelektross ex ASC 61 Split Bomb: 60 to 2 different Pokémon, Weakness only on the Active.
    let attacker = || with_energy(print("ASC", "61"), &[EnergyType::Lightning; 2]);
    let mut s = setup(attacker(), greninja());
    s.players[1].bench = vec![greninja(), InPlay::new(kangaskhan(), 0)];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(0)).unwrap();
    let all = vec![
        attack_theirs(Slot::Active),
        attack_theirs(Slot::Bench(0)),
        attack_theirs(Slot::Bench(1)),
    ];
    assert_eq!(game.legal_actions(), all);
    game.step(&attack_theirs(Slot::Active)).unwrap();
    // The same Pokémon can't be chosen twice.
    assert_eq!(game.legal_actions(), all[1..].to_vec());
    game.step(&attack_theirs(Slot::Bench(0))).unwrap();
    assert_eq!(damage_on(&game, 1, Slot::Active), 120);
    assert_eq!(damage_on(&game, 1, Slot::Bench(0)), 60);
    assert_eq!(damage_on(&game, 1, Slot::Bench(1)), 0);
    assert_eq!(game.state.turn, 4);
    // Only 1 Pokémon: 1 target.
    let mut game = Game::from_state(setup(attacker(), greninja()), 1);
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(game.legal_actions(), vec![attack_theirs(Slot::Active)]);
    game.step(&attack_theirs(Slot::Active)).unwrap();
    assert_eq!(damage_on(&game, 1, Slot::Active), 120);
    assert_eq!(game.state.turn, 4);
}

#[test]
fn team_rocket_sneasel_snipes_per_counter() {
    // Team Rocket's Sneasel DRI 128 Strike the Sleeper: 20 for each counter on 1 of their Benched
    // Pokémon; Latias ex is weak to Darkness, but not on the Bench.
    let attacker = || with_energy(print("DRI", "128"), &[EnergyType::Darkness; 2]);
    let mut hurt = InPlay::new(latias(), 0);
    hurt.damage = 40;
    let mut active = InPlay::new(kangaskhan(), 0);
    active.damage = 50;
    let mut s = setup(attacker(), active);
    s.players[1].bench = vec![hurt, InPlay::new(charmander(), 0)];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(1)).unwrap();
    // Only the Bench, damaged or not.
    assert_eq!(
        game.legal_actions(),
        vec![attack_theirs(Slot::Bench(0)), attack_theirs(Slot::Bench(1))]
    );
    game.step(&attack_theirs(Slot::Bench(0))).unwrap();
    assert_eq!(damage_on(&game, 1, Slot::Bench(0)), 120);
    assert_eq!(damage_on(&game, 1, Slot::Active), 50);
    // No Bench: nothing is asked.
    let mut game = Game::from_state(setup(attacker(), InPlay::new(kangaskhan(), 0)), 1);
    game.step(&Action::Attack(1)).unwrap();
    assert_eq!(game.state.turn, 4);
    assert_eq!(damage_on(&game, 1, Slot::Active), 0);
}

#[test]
fn reversing_gust_shuffles_a_chosen_pokemon_into_their_deck() {
    // Shiftry MEG 15 Reversing Gust (0, [G]): on heads 1 of their Pokémon, Active or Benched,
    // and everything on it, goes into their deck.
    let shiftry = print("MEG", "15");
    let mut hurt = with_energy(charmander(), &[Water]);
    hurt.damage = 30;
    let mut s = setup(with_energy(shiftry, &[EnergyType::Grass]), hurt);
    s.players[1].bench = vec![InPlay::new(froakie(), 0)];
    let heads = coin_seed(&s, &Action::Attack(0), true);
    let tails = coin_seed(&s, &Action::Attack(0), false);

    // Heads: every Pokémon of theirs may be chosen.
    let mut game = Game::from_state(s.clone(), heads);
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(
        game.legal_actions(),
        vec![
            choose_slot(Side::Theirs, Slot::Active),
            choose_slot(Side::Theirs, Slot::Bench(0))
        ]
    );
    assert_eq!(
        effect_prompt(&game.state).map(|p| p.kind),
        Some(PromptKind::Heal)
    );
    // The Active leaves with its Energy; the deck is shuffled; they promote the Benched one.
    game.step(&choose_slot(Side::Theirs, Slot::Active)).unwrap();
    assert!(game.state.players[1].active.is_none());
    assert_eq!(game.state.players[1].deck.len(), 12);
    assert!(game.state.players[1].discard.is_empty());
    assert_eq!(logged(&game, EventKind::Shuffle), vec![(1, None, 0)]);
    assert_eq!(
        game.state.pending.last().unwrap().decision,
        Decision::PromoteActive
    );
    assert!(game.state.result.is_none());

    // A Benched Pokémon: the Active stays.
    let mut game = Game::from_state(s.clone(), heads);
    game.step(&Action::Attack(0)).unwrap();
    game.step(&choose_slot(Side::Theirs, Slot::Bench(0)))
        .unwrap();
    assert!(game.state.players[1].bench.is_empty());
    // They drew 1 for their turn.
    assert_eq!(game.state.players[1].deck.len(), 10);
    assert_eq!(damage_on(&game, 1, Slot::Active), 30);
    assert_eq!(game.state.turn, 4);

    // Tails: nothing happens.
    let mut game = Game::from_state(s.clone(), tails);
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(game.state.players[1].deck.len(), 9);
    assert_eq!(game.state.turn, 4);

    // Their only Pokémon shuffled away: they have none left and lose.
    let mut alone = s;
    alone.players[1].bench.clear();
    let mut game = Game::from_state(alone, heads);
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(
        game.legal_actions(),
        vec![choose_slot(Side::Theirs, Slot::Active)]
    );
    game.step(&choose_slot(Side::Theirs, Slot::Active)).unwrap();
    assert_eq!(game.state.result, Some(GameResult::Win(0)));
}

#[test]
fn damage_to_one_of_my_benched_pokemon_is_chosen_without_weakness() {
    // Girafarig TWM 83 Dual Headbutt (30 + 10) and Zarude PBL 56 Overhead Throw (30 + 30): the
    // extra damage hits 1 chosen Benched Pokémon of MINE, with no Weakness (Charmander is weak to Water).
    let tera = print("TWM", "25");
    for (card, extra) in [(print("TWM", "83"), 10), (print("PBL", "56"), 30)] {
        let mut s = setup(
            with_energy(card, &[Psychic, EnergyType::Darkness]),
            InPlay::new(kangaskhan(), 0),
        );
        s.players[0].bench = vec![InPlay::new(froakie(), 0), InPlay::new(charmander(), 0)];
        let mut game = Game::from_state(s.clone(), 1);
        game.step(&Action::Attack(0)).unwrap();
        assert_eq!(game.decision_player(), 0);
        assert_eq!(
            game.legal_actions(),
            vec![
                choose_slot(Side::Mine, Slot::Bench(0)),
                choose_slot(Side::Mine, Slot::Bench(1))
            ]
        );
        game.step(&choose_slot(Side::Mine, Slot::Bench(1))).unwrap();
        assert_eq!(damage_on(&game, 0, Slot::Bench(1)), extra);
        assert_eq!(damage_on(&game, 0, Slot::Bench(0)), 0);
        assert_eq!(damage_on(&game, 1, Slot::Active), 30);
        let own: Vec<_> = logged(&game, EventKind::Damage)
            .into_iter()
            .filter(|d| d.0 == 0)
            .collect();
        assert_eq!(own, vec![(0, Some(charmander()), extra as i16)]);
        assert_eq!(game.state.turn, 4);

        // A Benched Tera Pokémon takes nothing.
        s.players[0].bench = vec![InPlay::new(tera, 0), InPlay::new(froakie(), 0)];
        let mut game = Game::from_state(s.clone(), 1);
        game.step(&Action::Attack(0)).unwrap();
        game.step(&choose_slot(Side::Mine, Slot::Bench(0))).unwrap();
        assert_eq!(damage_on(&game, 0, Slot::Bench(0)), 0);

        // No Bench: only the attack's own damage.
        s.players[0].bench.clear();
        let mut game = Game::from_state(s, 1);
        game.step(&Action::Attack(0)).unwrap();
        assert_eq!(damage_on(&game, 1, Slot::Active), 30);
        assert_eq!(game.state.turn, 4);
    }
}

#[test]
fn super_sandstorm_hits_every_damaged_benched_pokemon_of_both_players() {
    // Hippowdon DRI 106 attack 2 (150): also 40 to each Benched Pokémon with damage counters,
    // theirs and mine, no Weakness (Charmander is weak to Water, Froakie is not).
    let hippowdon = print("DRI", "106");
    let mut s = setup(
        with_energy(
            hippowdon,
            &[EnergyType::Fighting, EnergyType::Fighting, Water],
        ),
        InPlay::new(dragapult(), 0),
    );
    let hurt = |card: CardId, damage: u16| InPlay {
        damage,
        ..InPlay::new(card, 0)
    };
    s.players[1].bench = vec![hurt(charmander(), 20), InPlay::new(froakie(), 0)];
    s.players[0].bench = vec![InPlay::new(charmander(), 0), hurt(charmander(), 30)];
    let mut game = Game::from_state(s.clone(), 1);
    game.step(&Action::Attack(1)).unwrap();
    assert_eq!(damage_on(&game, 1, Slot::Active), 150);
    assert_eq!(damage_on(&game, 1, Slot::Bench(0)), 60);
    assert_eq!(damage_on(&game, 1, Slot::Bench(1)), 0);
    assert_eq!(damage_on(&game, 0, Slot::Bench(0)), 0);
    assert_eq!(damage_on(&game, 0, Slot::Bench(1)), 70);
    assert_eq!(game.state.turn, 4);

    // My own damaged Benched Pokémon may be Knocked Out: they take a Prize card.
    s.players[0].bench = vec![hurt(froakie(), 30)];
    let mut game = Game::from_state(s.clone(), 1);
    game.step(&Action::Attack(1)).unwrap();
    assert!(game.state.players[0].bench.is_empty());
    assert_eq!(game.state.players[1].prizes.len(), 5);

    // No damaged Benched Pokémon: only the attack's own damage.
    s.players[0].bench = vec![InPlay::new(froakie(), 0)];
    s.players[1].bench = vec![InPlay::new(froakie(), 0)];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(1)).unwrap();
    assert_eq!(damage_on(&game, 1, Slot::Bench(0)), 0);
    assert_eq!(damage_on(&game, 0, Slot::Bench(0)), 0);
    assert_eq!(logged(&game, EventKind::Damage).len(), 1);
}

fn hurt(card: CardId, damage: u16) -> InPlay {
    InPlay {
        damage,
        ..InPlay::new(card, 0)
    }
}

#[test]
fn collateral_bolts_hits_every_damaged_pokemon_but_the_attacker() {
    // Raichu TEF 52 Collateral Bolts [L, C]: 50 to each Pokémon with damage counters, theirs
    // and mine, except Raichu itself. Dragapult ex has no Weakness.
    let raichu = print("TEF", "52");
    let mut s = setup(
        InPlay {
            damage: 30,
            ..with_energy(raichu, &[EnergyType::Lightning, Water])
        },
        hurt(dragapult(), 10),
    );
    s.players[1].bench = vec![hurt(charmander(), 20), InPlay::new(froakie(), 0)];
    s.players[0].bench = vec![InPlay::new(charmander(), 0), hurt(charmander(), 10)];
    let mut game = Game::from_state(s.clone(), 1);
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(damage_on(&game, 1, Slot::Active), 60);
    assert_eq!(damage_on(&game, 1, Slot::Bench(0)), 70);
    assert_eq!(damage_on(&game, 1, Slot::Bench(1)), 0);
    assert_eq!(damage_on(&game, 0, Slot::Bench(0)), 0);
    assert_eq!(damage_on(&game, 0, Slot::Bench(1)), 60);
    assert_eq!(damage_on(&game, 0, Slot::Active), 30);
    assert_eq!(game.state.turn, 4);

    // The Active takes Weakness (Flamigo ex SSP 160 is weak to Lightning), the Bench does not.
    let flamigo = print("SSP", "160");
    s.players[1].active = Some(hurt(flamigo, 10));
    s.players[1].bench = vec![hurt(flamigo, 10)];
    let mut game = Game::from_state(s.clone(), 1);
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(damage_on(&game, 1, Slot::Active), 110);
    assert_eq!(damage_on(&game, 1, Slot::Bench(0)), 60);

    // Nothing damaged but Raichu: no damage event at all.
    s.players[1].active = Some(InPlay::new(dragapult(), 0));
    s.players[1].bench = vec![InPlay::new(froakie(), 0)];
    s.players[0].bench = vec![InPlay::new(froakie(), 0)];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(0)).unwrap();
    assert!(logged(&game, EventKind::Damage).is_empty());
    assert_eq!(game.state.turn, 4);
}

#[test]
fn bone_sniper_chooses_a_pokemon_with_special_energy() {
    // Mandibuzz PBL 50 Bone Sniper [D]: 70 to 1 of their Pokémon with any Special Energy
    // (Jet Energy SSP 252); the Active takes Weakness, a Benched one does not.
    let mandibuzz = print("PBL", "50");
    let jet = print("SSP", "252");
    let with_jet = |card: CardId| {
        let mut m = InPlay::new(card, 0);
        m.energy = vec![jet];
        m
    };
    let mut s = setup(
        with_energy(mandibuzz, &[EnergyType::Darkness]),
        InPlay::new(dragapult(), 0),
    );
    s.players[1].bench = vec![
        InPlay::new(froakie(), 0),
        with_jet(charmander()),
        with_jet(charmander()),
    ];
    // Special Energy on my own Pokémon is no target.
    s.players[0].bench = vec![with_jet(charmander())];
    let mut game = Game::from_state(s.clone(), 1);
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(
        game.legal_actions(),
        vec![
            choose_slot(Side::Theirs, Slot::Bench(1)),
            choose_slot(Side::Theirs, Slot::Bench(2)),
        ]
    );
    assert_eq!(
        effect_prompt(&game.state).unwrap().kind,
        PromptKind::DamageTo
    );
    game.step(&attack_theirs(Slot::Bench(2))).unwrap();
    assert_eq!(damage_on(&game, 1, Slot::Bench(2)), 70);
    assert_eq!(damage_on(&game, 1, Slot::Active), 0);
    assert_eq!(game.state.turn, 4);

    // The Active qualifies too (Dragapult ex has no Weakness).
    s.players[1].active = Some(with_jet(dragapult()));
    let mut game = Game::from_state(s.clone(), 1);
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(game.legal_actions().len(), 3);
    game.step(&attack_theirs(Slot::Active)).unwrap();
    assert_eq!(damage_on(&game, 1, Slot::Active), 70);

    // No Special Energy among their Pokémon: nothing happens.
    s.players[1].active = Some(with_energy(dragapult(), &[Water]));
    s.players[1].bench = vec![InPlay::new(froakie(), 0)];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(game.state.turn, 4);
    assert!(logged(&game, EventKind::Damage).is_empty());
}

#[test]
fn photon_bullets_hits_each_pokemon_ex_of_theirs() {
    // Mewtwo ex 30C 64 Photon Bullets [P, P]: 50 to each of their Pokémon ex, Benched ones
    // too; Charmander is no ex.
    let mewtwo = print("30C", "64");
    let mut s = setup(
        with_energy(mewtwo, &[Psychic, Psychic]),
        InPlay::new(kangaskhan(), 0),
    );
    s.players[1].bench = vec![
        InPlay::new(fezandipiti(), 0),
        InPlay::new(charmander(), 0),
        InPlay::new(latias(), 0),
    ];
    s.players[0].bench = vec![InPlay::new(latias(), 0)];
    let mut game = Game::from_state(s.clone(), 1);
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(damage_on(&game, 1, Slot::Active), 50);
    assert_eq!(damage_on(&game, 1, Slot::Bench(0)), 50);
    assert_eq!(damage_on(&game, 1, Slot::Bench(1)), 0);
    assert_eq!(damage_on(&game, 1, Slot::Bench(2)), 50);
    assert_eq!(damage_on(&game, 0, Slot::Bench(0)), 0);
    assert_eq!(game.state.turn, 4);

    // An Active that is no ex takes nothing; no ex at all: nothing happens.
    s.players[1].active = Some(InPlay::new(charmander(), 0));
    s.players[1].bench = vec![InPlay::new(froakie(), 0)];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(0)).unwrap();
    assert!(logged(&game, EventKind::Damage).is_empty());
    assert_eq!(game.state.turn, 4);
}

#[test]
fn expelling_tornado_keeps_3_of_their_benched_pokemon_and_shuffles_the_rest_into_their_deck() {
    // Shiftry TEF 5 Expelling Tornado ([G], 0).
    let shiftry = || with_energy(print("TEF", "5"), &[EnergyType::Grass]);
    let mist = print("TEF", "161");
    let bench = || {
        vec![
            with_energy(charmander(), &[EnergyType::Fire]),
            with_energy(froakie(), &[EnergyType::Water]),
            InPlay::new(kangaskhan(), 0),
            InPlay::new(latias(), 0),
            with_energy(dragapult(), &[EnergyType::Psychic]),
        ]
    };
    let mut s = setup(shiftry(), InPlay::new(dragapult(), 0));
    s.players[1].bench = bench();
    let deck = s.players[1].deck.len();
    let mut game = Game::from_state(s.clone(), 1);
    game.step(&Action::Attack(0)).unwrap();
    // Choose 3 of the 5, one at a time; a chosen one is not offered again.
    let all: Vec<_> = (0..5).map(|i| attack_theirs(Slot::Bench(i))).collect();
    assert_eq!(game.decision_player(), 0);
    assert_eq!(game.legal_actions(), all);
    let p = effect_prompt(&game.state).unwrap();
    assert_eq!((p.kind, p.count, p.max), (PromptKind::Heal, 0, 3));
    game.step(&attack_theirs(Slot::Bench(4))).unwrap();
    assert_eq!(game.legal_actions(), all[..4].to_vec());
    assert_eq!(effect_prompt(&game.state).unwrap().count, 1);
    game.step(&attack_theirs(Slot::Bench(2))).unwrap();
    game.step(&attack_theirs(Slot::Bench(3))).unwrap();
    // The two not chosen (Charmander and Froakie) and everything on them are in their deck.
    let opp = &game.state.players[1];
    let kept: Vec<CardId> = opp.bench.iter().map(|m| m.top_card()).collect();
    assert_eq!(kept, vec![kangaskhan(), latias(), dragapult()]);
    // (They drew a card for their turn.)
    assert_eq!(opp.deck.len() + opp.hand.len(), deck + 4);
    for c in [
        charmander(),
        froakie(),
        energy(EnergyType::Fire),
        energy(Water),
    ] {
        assert!(opp.deck.iter().chain(&opp.hand).any(|&x| x == c));
    }
    assert_eq!(opp.bench[2].energy, vec![energy(Psychic)]);
    assert!(opp.discard.is_empty());
    assert_eq!(logged(&game, EventKind::Shuffle), vec![(1, None, 0)]);
    assert_eq!(game.state.turn, 4);

    // A Pokémon shielded from effects (Mist Energy) that was not chosen stays on the Bench.
    s.players[1].bench[1].energy = vec![mist];
    let mut game = Game::from_state(s.clone(), 1);
    game.step(&Action::Attack(0)).unwrap();
    for i in [2, 3, 4] {
        game.step(&attack_theirs(Slot::Bench(i))).unwrap();
    }
    let opp = &game.state.players[1];
    assert_eq!(opp.bench.len(), 4);
    assert_eq!(opp.bench[0].top_card(), froakie());
    assert_eq!(opp.deck.len() + opp.hand.len(), deck + 2);

    // 3 or fewer Benched Pokémon: nothing to choose, nothing is shuffled.
    s.players[1].bench.truncate(3);
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(game.state.turn, 4);
    assert_eq!(game.state.players[1].bench.len(), 3);
    assert!(logged(&game, EventKind::Shuffle).is_empty());
}
