//! Special Conditions from Abilities, immunity sources and the Pokémon Checkup extras.

use pkm_engine::actions::Action;
use pkm_engine::cards::EnergyType::Grass;
use pkm_engine::cards::{CardId, EnergyType};
use pkm_engine::game::Game;
use pkm_engine::max_hp;
use pkm_engine::state::{EventKind, InPlay, Rotation, Slot, Special, State};
use pkm_engine::testing::{coin_seed, energy, in_main, in_play, logged, print};

use crate::common::{charmander, setup, with_energy};

fn shiinotic() -> CardId {
    print("SSP", "9")
}

fn volcanion_ex() -> CardId {
    print("JTG", "31")
}

fn volcarona() -> CardId {
    print("BLK", "16")
}

fn cradily() -> CardId {
    print("SCR", "6")
}

fn hoothoot() -> CardId {
    print("PRE", "77")
}

fn snom() -> CardId {
    print("TEF", "45")
}

fn haunter() -> CardId {
    print("TEF", "103")
}

fn brute_bonnet() -> CardId {
    print("TWM", "118")
}

fn capsule() -> CardId {
    print("PAR", "159")
}

fn jamming_tower() -> CardId {
    print("TWM", "153")
}

fn pecharunt() -> CardId {
    print("PR-SV", "129")
}

fn magmortar() -> CardId {
    print("JTG", "21")
}

fn perilous_jungle() -> CardId {
    print("TEF", "156")
}

fn snorlax() -> CardId {
    print("30C", "119")
}

fn zorua() -> CardId {
    print("SFA", "31")
}

/// Hide 'n' Sneak: prevents the effects of attacks and Abilities done to it.
fn shuppet() -> CardId {
    print("PBL", "33")
}

fn mist() -> CardId {
    print("TEF", "161")
}

fn dangerous_laser() -> CardId {
    print("SFA", "58")
}

fn festival_grounds() -> CardId {
    print("TWM", "149")
}

fn fire() -> CardId {
    energy(EnergyType::Fire)
}

fn dark() -> CardId {
    energy(EnergyType::Darkness)
}

fn use_ability(slot: Slot) -> Action {
    Action::UseAbility { slot, index: 0 }
}

fn conditions(game: &Game) -> Vec<(u8, Option<CardId>, i16)> {
    logged(game, EventKind::Condition)
}

fn their(game: &Game) -> &InPlay {
    game.state.players[1].active.as_ref().unwrap()
}

fn mine_active(game: &Game) -> &InPlay {
    game.state.players[0].active.as_ref().unwrap()
}

#[test]
fn abilities_inflict_special_conditions() {
    // Shiinotic: only from the Active Spot.
    let s = setup(in_play(shiinotic(), &[]), InPlay::new(charmander(), 0));
    let mut game = Game::from_state(s, 1);
    assert!(game.legal_actions().contains(&use_ability(Slot::Active)));
    game.step(&use_ability(Slot::Active)).unwrap();
    assert_eq!(
        conditions(&game),
        vec![(1, Some(charmander()), Special::Asleep as i16)]
    );
    assert_eq!(their(&game).rotation, Some(Rotation::Asleep));

    let mut s = setup(InPlay::new(charmander(), 0), InPlay::new(charmander(), 0));
    s.players[0].bench = vec![InPlay::new(shiinotic(), 0)];
    let game = Game::from_state(s, 1);
    assert!(
        !game
            .legal_actions()
            .iter()
            .any(|a| matches!(a, Action::UseAbility { .. }))
    );

    // Hide 'n' Sneak stops an Ability's condition, Mist Energy does not.
    let s = setup(in_play(shiinotic(), &[]), InPlay::new(shuppet(), 0));
    let mut game = Game::from_state(s, 1);
    game.step(&use_ability(Slot::Active)).unwrap();
    assert!(conditions(&game).is_empty());
    assert_eq!(their(&game).rotation, None);
    let s = setup(in_play(shiinotic(), &[]), in_play(charmander(), &[mist()]));
    let mut game = Game::from_state(s, 1);
    game.step(&use_ability(Slot::Active)).unwrap();
    assert_eq!(their(&game).rotation, Some(Rotation::Asleep));

    // Volcanion ex: Burned.
    let s = setup(in_play(volcanion_ex(), &[]), InPlay::new(charmander(), 0));
    let mut game = Game::from_state(s, 1);
    game.step(&use_ability(Slot::Active)).unwrap();
    assert_eq!(
        conditions(&game),
        vec![(1, Some(charmander()), Special::Burned as i16)]
    );
    assert!(their(&game).burned);

    // Volcarona: a Basic Fire Energy from the hand pays for it.
    let s = setup(in_play(volcarona(), &[]), InPlay::new(charmander(), 0));
    let game = Game::from_state(s.clone(), 1);
    assert!(!game.legal_actions().contains(&use_ability(Slot::Active)));
    let mut s = s;
    s.players[0].hand = vec![fire()];
    let mut game = Game::from_state(s, 1);
    assert!(game.legal_actions().contains(&use_ability(Slot::Active)));
    game.step(&use_ability(Slot::Active)).unwrap();
    assert_eq!(game.legal_actions(), vec![Action::ChooseCard(fire())]);
    game.step(&Action::ChooseCard(fire())).unwrap();
    assert!(in_main(&game));
    assert_eq!(
        logged(&game, EventKind::Discard),
        vec![(0, Some(fire()), 0)]
    );
    assert!(game.state.players[0].hand.is_empty());
    assert!(their(&game).burned);

    // Cradily: heads, choose one of three; tails, nothing.
    let s = setup(in_play(cradily(), &[]), InPlay::new(charmander(), 0));
    let seed = coin_seed(&s, &use_ability(Slot::Active), true);
    let mut game = Game::from_state(s.clone(), seed);
    game.step(&use_ability(Slot::Active)).unwrap();
    assert_eq!(
        game.legal_actions(),
        vec![
            Action::ChooseNumber(0),
            Action::ChooseNumber(1),
            Action::ChooseNumber(2)
        ]
    );
    game.step(&Action::ChooseNumber(1)).unwrap();
    assert_eq!(
        conditions(&game),
        vec![(1, Some(charmander()), Special::Confused as i16)]
    );
    assert_eq!(their(&game).rotation, Some(Rotation::Confused));
    let seed = coin_seed(&s, &use_ability(Slot::Active), false);
    let mut game = Game::from_state(s, seed);
    game.step(&use_ability(Slot::Active)).unwrap();
    assert!(conditions(&game).is_empty());
    assert!(in_main(&game));
}

#[test]
fn immunity_sources() {
    // Hoothoot can't be Asleep, but can be Poisoned.
    let s = setup(
        in_play(snom(), &[energy(EnergyType::Water)]),
        InPlay::new(hoothoot(), 0),
    );
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(0)).unwrap();
    assert!(conditions(&game).is_empty());
    assert_eq!(their(&game).rotation, None);
    let s = setup(
        in_play(haunter(), &[dark(), dark()]),
        InPlay::new(hoothoot(), 0),
    );
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(
        conditions(&game),
        vec![(1, Some(hoothoot()), Special::Poisoned as i16)]
    );

    // Ancient Booster Energy Capsule: +60 HP, immune, and it cures on attaching.
    let mut capped = InPlay::new(brute_bonnet(), 0);
    capped.tools = vec![capsule()];
    let s = setup(in_play(brute_bonnet(), &[dark()]), capped.clone());
    let mut game = Game::from_state(s, 1);
    assert_eq!(max_hp(&game.state, their(&game)), 180);
    game.step(&Action::Attack(0)).unwrap();
    assert!(conditions(&game).is_empty());
    assert!(!their(&game).poisoned);

    let mut sick = InPlay::new(brute_bonnet(), 0);
    sick.poisoned = true;
    sick.burned = true;
    sick.rotation = Some(Rotation::Confused);
    let mut s = setup(sick, InPlay::new(charmander(), 0));
    s.players[0].hand = vec![capsule()];
    let mut game = Game::from_state(s, 1);
    let attach = Action::AttachTool {
        card: capsule(),
        target: Slot::Active,
    };
    game.step(&attach).unwrap();
    let mon = mine_active(&game);
    assert!(!mon.poisoned && !mon.burned && mon.rotation.is_none());

    // A non-Ancient holder gets nothing.
    let mut plain = InPlay::new(charmander(), 0);
    plain.tools = vec![capsule()];
    let s = setup(in_play(brute_bonnet(), &[dark()]), plain);
    let mut game = Game::from_state(s, 1);
    assert_eq!(max_hp(&game.state, their(&game)), 80);
    game.step(&Action::Attack(0)).unwrap();
    assert!(their(&game).poisoned);

    // Jamming Tower: the Tool does nothing.
    let mut s = setup(in_play(brute_bonnet(), &[dark()]), capped);
    s.stadium = Some((jamming_tower(), 0));
    let mut game = Game::from_state(s, 1);
    assert_eq!(max_hp(&game.state, their(&game)), 120);
    game.step(&Action::Attack(0)).unwrap();
    assert!(their(&game).poisoned);
}

/// Player 0 ends the turn; returns the game afterwards.
fn end_turn(s: State, seed: u64) -> Game {
    let mut game = Game::from_state(s, seed);
    game.step(&Action::EndTurn).unwrap();
    game
}

fn poisoned(card: CardId) -> InPlay {
    let mut mon = InPlay::new(card, 0);
    mon.poisoned = true;
    mon
}

#[test]
fn checkup_extras_add_after_poison_and_burn() {
    // Pecharunt Active: 10 poison + 50; on the Bench: 10.
    let s = setup(InPlay::new(pecharunt(), 0), poisoned(charmander()));
    assert_eq!(their(&end_turn(s, 1)).damage, 60);
    let mut s = setup(InPlay::new(charmander(), 0), poisoned(charmander()));
    s.players[0].bench = vec![InPlay::new(pecharunt(), 0)];
    assert_eq!(their(&end_turn(s, 1)).damage, 10);
    // Nothing for an unpoisoned Pokémon.
    let s = setup(InPlay::new(pecharunt(), 0), InPlay::new(charmander(), 0));
    assert_eq!(their(&end_turn(s, 1)).damage, 0);

    // Perilous Jungle: both sides, not for Darkness.
    for (mine, theirs, want) in [
        (charmander(), zorua(), (30, 10)),
        (zorua(), charmander(), (10, 30)),
    ] {
        let mut s = setup(poisoned(mine), poisoned(theirs));
        s.stadium = Some((perilous_jungle(), 0));
        let game = end_turn(s, 1);
        assert_eq!((mine_active(&game).damage, their(&game).damage), want);
    }

    // Magma Surge from the Bench: 20 + 30 for a Burned Pokémon, before the burn coin, so the
    // extra counters also land when the burn is cured.
    let mut burned = InPlay::new(charmander(), 0);
    burned.burned = true;
    let mut s = setup(InPlay::new(charmander(), 0), burned);
    s.players[0].bench = vec![InPlay::new(magmortar(), 0)];
    let seed = coin_seed(&s, &Action::EndTurn, false);
    let game = end_turn(s.clone(), seed);
    assert_eq!(their(&game).damage, 50);
    assert!(their(&game).burned);
    let seed = coin_seed(&s, &Action::EndTurn, true);
    let game = end_turn(s, seed);
    assert_eq!(their(&game).damage, 50);
    assert!(!their(&game).burned);

    // Snorlax: still Asleep after the coin, it heals everything; waking up, it does not.
    let mut sleepy = InPlay::new(snorlax(), 0);
    sleepy.damage = 50;
    sleepy.rotation = Some(Rotation::Asleep);
    let s = setup(sleepy, InPlay::new(charmander(), 0));
    let seed = coin_seed(&s, &Action::EndTurn, false);
    let game = end_turn(s.clone(), seed);
    assert_eq!(
        logged(&game, EventKind::Heal),
        vec![(0, Some(snorlax()), 50)]
    );
    assert_eq!(mine_active(&game).damage, 0);
    let seed = coin_seed(&s, &Action::EndTurn, true);
    let game = end_turn(s, seed);
    assert!(logged(&game, EventKind::Heal).is_empty());
    assert_eq!(mine_active(&game).damage, 50);
}

#[test]
fn good_sleep_heals_before_the_checkup_knock_out_check() {
    // Snorlax with 10 HP left, Poisoned and still Asleep after the coin: it heals everything
    // before the KO check, so the 10 poison damage does not knock it out.
    let mut sleepy = poisoned(snorlax());
    sleepy.damage = max_hp(&State::default(), &InPlay::new(snorlax(), 0)) - 10;
    sleepy.rotation = Some(Rotation::Asleep);
    let s = setup(sleepy, InPlay::new(charmander(), 0));
    let seed = coin_seed(&s, &Action::EndTurn, false);
    let game = end_turn(s, seed);
    assert!(game.state.players[0].active.is_some());
    assert_eq!(mine_active(&game).damage, 0);
    assert!(game.state.players[0].discard.is_empty());
}

#[test]
fn the_next_player_orders_good_sleep_against_sand_stream() {
    // My Snorlax (Good Sleep) stays Asleep at the Checkup after my turn; their Active is Team
    // Rocket's Tyranitar DRI 96 (Sand Stream). They play next and order the Checkup: the heal
    // first, then Sand Stream's 2 counters, which stay.
    let tyranitar = InPlay::new(print("DRI", "96"), 0);
    let mut sleepy = InPlay::new(snorlax(), 0);
    sleepy.rotation = Some(Rotation::Asleep);
    sleepy.damage = 30;
    let s = setup(sleepy.clone(), tyranitar.clone());
    let game = end_turn(s.clone(), coin_seed(&s, &Action::EndTurn, false));
    assert_eq!(mine_active(&game).rotation, Some(Rotation::Asleep));
    assert_eq!(mine_active(&game).damage, 20);
    // Their Snorlax at the Checkup after my turn, my Tyranitar: they play next, so the counters
    // come first and the heal takes them too.
    let s = setup(tyranitar, sleepy);
    let game = end_turn(s.clone(), coin_seed(&s, &Action::EndTurn, false));
    assert_eq!(their(&game).rotation, Some(Rotation::Asleep));
    assert_eq!(their(&game).damage, 0);
}

#[test]
fn two_magmortars_stack_in_checkup() {
    // Burned Pokémon: 20 burn + 30 + 30; a Bench Magmortar counts from the Bench.
    let mut burned = InPlay::new(print("MEG", "104"), 0);
    burned.burned = true;
    let mut s = setup(InPlay::new(magmortar(), 0), burned);
    s.players[0].bench = vec![InPlay::new(magmortar(), 0)];
    let seed = coin_seed(&s, &Action::EndTurn, true);
    let game = end_turn(s, seed);
    // The burn is cured by the coin, but the counters were put on before it: 2 + 3 + 3 = 8.
    assert_eq!(their(&game).damage, 80);
}

#[test]
fn dangerous_laser_burns_and_confuses() {
    let mut s = setup(InPlay::new(charmander(), 0), InPlay::new(charmander(), 0));
    s.players[0].hand = vec![dangerous_laser()];
    let mut game = Game::from_state(s.clone(), 1);
    game.step(&Action::PlayTrainer(dangerous_laser())).unwrap();
    assert_eq!(
        conditions(&game),
        vec![
            (1, Some(charmander()), Special::Burned as i16),
            (1, Some(charmander()), Special::Confused as i16)
        ]
    );
    assert!(their(&game).burned && their(&game).rotation == Some(Rotation::Confused));

    s.stadium = Some((festival_grounds(), 0));
    s.players[1].active = Some(in_play(charmander(), &[fire()]));
    let mut game = Game::from_state(s, 1);
    game.step(&Action::PlayTrainer(dangerous_laser())).unwrap();
    assert!(conditions(&game).is_empty());
    assert!(!their(&game).burned && their(&game).rotation.is_none());
}

/// Player 0 attacks with `attack` of `card` (energy `types`) into their Active; returns the game.
fn attack_into(card: CardId, types: &[EnergyType], attack: u8, defender: InPlay) -> Game {
    let s = setup(with_energy(card, types), defender);
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(attack)).unwrap();
    game
}

#[test]
fn poison_counters_replace_the_one_counter_of_the_checkup() {
    use EnergyType::{Darkness, Water};
    let kangaskhan = || InPlay::new(print("MEG", "104"), 0);
    // (card, energy, attack, counters set by the attack, damage after the checkup)
    let cases = [
        (print("CRI", "65"), vec![Water, Darkness], 1, 16, 160),
        (print("DLR", "59"), vec![Darkness], 0, 4, 40),
        (print("SFA", "29"), vec![Darkness, Water], 0, 2, 120 + 20),
        (
            print("DRI", "119"),
            vec![Darkness, Darkness, Water],
            0,
            8,
            100 + 80,
        ),
    ];
    for (card, types, attack, counters, damage) in cases {
        let game = attack_into(card, &types, attack, kangaskhan());
        let theirs = their(&game);
        assert!(theirs.poisoned);
        assert_eq!(theirs.poison_counters, counters);
        assert_eq!(theirs.damage, damage);
    }
    // Plain Poison still puts 1 counter, and a plain Poison on a Pokémon Poisoned with more
    // counters replaces it: 1 counter again (https://compendium.pokegym.net/ruling/1044/).
    let plain = attack_into(haunter(), &[Darkness, Darkness], 0, kangaskhan());
    assert_eq!(
        (their(&plain).poison_counters, their(&plain).damage),
        (0, 30 + 10)
    );
    let mut sick = kangaskhan();
    sick.poisoned = true;
    sick.poison_counters = 4;
    let game = attack_into(haunter(), &[Darkness, Darkness], 0, sick);
    assert_eq!(their(&game).poison_counters, 0);
    assert_eq!(their(&game).damage, 30 + 10);
    // Ariados with no energy cannot attack.
    let s = setup(InPlay::new(print("DLR", "59"), 0), kangaskhan());
    let game = Game::from_state(s, 1);
    assert!(!game.legal_actions().contains(&Action::Attack(0)));
}

#[test]
fn poison_counters_end_with_the_condition() {
    let mut mon = InPlay::new(print("MEG", "104"), 0);
    mon.poisoned = true;
    mon.poison_counters = 8;
    mon.rotation = Some(Rotation::Confused);
    mon.confusion_counters = 8;
    mon.recover_all();
    assert_eq!((mon.poison_counters, mon.confusion_counters), (0, 0));
    // Evolving or moving to the Bench ends the conditions through the same function.
    let mut mon = InPlay::new(print("MEG", "104"), 0);
    mon.poisoned = true;
    mon.poison_counters = 8;
    mon.end_attack_effects();
    assert_eq!(mon.poison_counters, 0);
}

#[test]
fn confusion_counters_replace_the_thirty_damage_of_a_tails() {
    use EnergyType::Water;
    let kangaskhan = || InPlay::new(print("MEG", "104"), 0);
    // Lanturn SCR 49 Disorienting Flash: Confused with 8 counters.
    let game = attack_into(print("SCR", "49"), &[Water, Water], 0, kangaskhan());
    let theirs = their(&game);
    assert_eq!(theirs.rotation, Some(Rotation::Confused));
    assert_eq!(theirs.confusion_counters, 8);
    // Not Confused: nothing is stored.
    let game = attack_into(haunter(), &[EnergyType::Darkness; 2], 0, kangaskhan());
    assert_eq!(their(&game).confusion_counters, 0);

    // A Confused attacker that flips tails hurts itself for the stored counters (default 30).
    for (counters, hurt) in [(8, 80), (0, 30)] {
        let mut me = with_energy(print("MEG", "104"), &[Water; 4]);
        me.rotation = Some(Rotation::Confused);
        me.confusion_counters = counters;
        let s = setup(me, InPlay::new(charmander(), 0));
        let seed = coin_seed(&s, &Action::Attack(0), false);
        let mut game = Game::from_state(s, seed);
        game.step(&Action::Attack(0)).unwrap();
        assert_eq!(mine_active(&game).damage, hurt);
        assert_eq!(their(&game).damage, 0);
    }
    // A plain Confusion on a Pokémon Confused with counters replaces it: the usual 3 again (Mr.
    // Mime TEF 63 Eerie Wave).
    let mut dizzy = kangaskhan();
    dizzy.rotation = Some(Rotation::Confused);
    dizzy.confusion_counters = 8;
    let game = attack_into(print("TEF", "63"), &[EnergyType::Psychic], 1, dizzy);
    assert_eq!(their(&game).rotation, Some(Rotation::Confused));
    assert_eq!(their(&game).confusion_counters, 0);
    // Asleep replaces Confused: the counters go with it, and the next Confusion is plain.
    let mut dizzy = kangaskhan();
    dizzy.rotation = Some(Rotation::Confused);
    dizzy.confusion_counters = 8;
    let game = attack_into(print("PFL", "3"), &[Grass], 0, dizzy);
    assert_eq!(conditions(&game)[0].2, Special::Asleep as i16);
    assert_eq!(their(&game).confusion_counters, 0);
}

#[test]
fn electrifying_chance_paralyzes_with_exactly_one_prize_left() {
    // Togedemaru SCR 54 Electrifying Chance (0, [L]): 30, and with exactly 1 Prize card left
    // their Active is Paralyzed.
    let paralyzed = |prizes: usize| {
        let mut s = setup(
            in_play(print("SCR", "54"), &[energy(EnergyType::Lightning)]),
            InPlay::new(print("TWM", "130"), 0),
        );
        s.players[0].prizes = vec![energy(EnergyType::Water); prizes];
        let mut game = Game::from_state(s, 1);
        game.step(&Action::Attack(0)).unwrap();
        let theirs = game.state.players[1].active.as_ref().unwrap();
        assert_eq!(theirs.damage, 30);
        matches!(theirs.rotation, Some(Rotation::Paralyzed { .. }))
    };
    assert!(paralyzed(1));
    assert!(!paralyzed(2));
    assert!(!paralyzed(6));
}

#[test]
fn ice_age_paralyzes_a_dragon_pokemon() {
    // Black Kyurem ex SSP 48 Ice Age (0, [C, C, C]): 90, and a Dragon Active is Paralyzed.
    let hit = |defender: CardId| {
        let attacker = in_play(print("SSP", "48"), &[energy(EnergyType::Water); 3]);
        let s = setup(attacker, InPlay::new(defender, 0));
        let mut game = Game::from_state(s, 1);
        game.step(&Action::Attack(0)).unwrap();
        let theirs = game.state.players[1].active.as_ref().unwrap();
        assert_eq!(theirs.damage, 90);
        (
            matches!(theirs.rotation, Some(Rotation::Paralyzed { .. })),
            game,
        )
    };
    // Dragapult ex is a Dragon Pokémon.
    let (paralyzed, game) = hit(print("TWM", "130"));
    assert!(paralyzed);
    assert_eq!(logged(&game, EventKind::Condition).len(), 1);
    // Mega Kangaskhan ex is Colorless.
    let (paralyzed, game) = hit(print("MEG", "104"));
    assert!(!paralyzed);
    assert!(logged(&game, EventKind::Condition).is_empty());
}

#[test]
fn dopey_face_keeps_slowpoke_from_being_confused() {
    // Cradily's Ability (choice 1) Confuses; Slowpoke MEP 86 can't be, a Charmander can.
    let slowpoke = print("MEP", "86");
    let confuse = |defender: CardId| {
        let s = setup(in_play(cradily(), &[]), InPlay::new(defender, 0));
        let seed = coin_seed(&s, &use_ability(Slot::Active), true);
        let mut game = Game::from_state(s, seed);
        game.step(&use_ability(Slot::Active)).unwrap();
        game.step(&Action::ChooseNumber(1)).unwrap();
        game
    };
    assert_eq!(
        their(&confuse(charmander())).rotation,
        Some(Rotation::Confused)
    );
    let game = confuse(slowpoke);
    assert_eq!(their(&game).rotation, None);
    assert!(conditions(&game).is_empty());
}
