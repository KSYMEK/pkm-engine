//! Trainers that change the board: gust and switch effects, Tool and Stadium removal, healing Items.

use pkm_engine::actions::{Action, Side};
use pkm_engine::cards::{CardId, EnergyType};
use pkm_engine::effects::PromptKind;
use pkm_engine::game::Game;
use pkm_engine::observe::effect_prompt;
use pkm_engine::state::{EventKind, InPlay, Rotation, Slot};
use pkm_engine::testing::{coin_seed, energy, in_main, in_play, logged, print};

use crate::common::{
    can_play, charmander, choose_slot, damage_on, dragapult, froakie, kangaskhan, mine,
    play_trainer, sorted, theirs, trainer_base, trainer_options, water, with_energy,
};

fn judge() -> CardId {
    print("SVI", "176")
}

/// Stage 1.
fn charmeleon() -> CardId {
    print("PFL", "12")
}

/// Stage 2.
fn blaziken() -> CardId {
    print("DRI", "42")
}

fn boss_orders() -> CardId {
    print("MEG", "114")
}

fn switch() -> CardId {
    print("MEG", "130")
}

fn rosa() -> CardId {
    print("POR", "84")
}

#[test]
fn boss_orders_gusts_chosen_bench() {
    let mut s = trainer_base(3);
    s.players[0].hand = vec![boss_orders()];
    s.players[1].bench = vec![InPlay::new(froakie(), 0), InPlay::new(charmeleon(), 0)];
    s.players[1].active.as_mut().unwrap().poisoned = true;
    s.players[1].bench[1].burned = true;
    let mut game = Game::from_state(s, 1);
    game.step(&Action::PlayTrainer(boss_orders())).unwrap();
    assert_eq!(
        game.legal_actions(),
        vec![
            choose_slot(Side::Theirs, Slot::Bench(0)),
            choose_slot(Side::Theirs, Slot::Bench(1)),
        ]
    );
    game.step(&choose_slot(Side::Theirs, Slot::Bench(1)))
        .unwrap();
    assert!(in_main(&game));
    let opp = &game.state.players[1];
    // The new Active keeps its condition; the old one loses it on the Bench.
    let active = opp.active.as_ref().unwrap();
    assert_eq!(active.cards, vec![charmeleon()]);
    assert!(active.burned);
    assert_eq!(opp.bench[1].cards, vec![charmander()]);
    assert!(!opp.bench[1].poisoned);
    assert_eq!(opp.bench[0].cards, vec![froakie()]);
    let switched = vec![(1, Some(charmeleon()), 0)];
    assert_eq!(logged(&game, EventKind::Switch), switched);
}

#[test]
fn boss_orders_needs_opponent_bench() {
    let mut s = trainer_base(3);
    s.players[0].hand = vec![boss_orders()];
    s.players[0].bench = vec![InPlay::new(froakie(), 0)];
    assert!(!can_play(&Game::from_state(s.clone(), 1), boss_orders()));
    s.players[1].bench = vec![InPlay::new(froakie(), 0)];
    assert!(can_play(&Game::from_state(s, 1), boss_orders()));
}

#[test]
fn switch_swaps_and_clears_conditions() {
    let mut s = trainer_base(3);
    s.players[0].hand = vec![switch()];
    assert!(!can_play(&Game::from_state(s.clone(), 1), switch()));
    s.players[0].bench = vec![InPlay::new(froakie(), 0), InPlay::new(charmeleon(), 0)];
    s.players[0].active.as_mut().unwrap().poisoned = true;
    s.players[0].active.as_mut().unwrap().damage = 20;
    let mut game = Game::from_state(s, 1);
    game.step(&Action::PlayTrainer(switch())).unwrap();
    assert_eq!(
        game.legal_actions(),
        vec![
            choose_slot(Side::Mine, Slot::Bench(0)),
            choose_slot(Side::Mine, Slot::Bench(1)),
        ]
    );
    game.step(&choose_slot(Side::Mine, Slot::Bench(0))).unwrap();
    assert!(in_main(&game));
    let me = &game.state.players[0];
    assert_eq!(me.active.as_ref().unwrap().cards, vec![froakie()]);
    let old = &me.bench[0];
    assert_eq!(old.cards, vec![charmander()]);
    assert!(!old.poisoned);
    assert_eq!(old.damage, 20);
    assert_eq!(
        logged(&game, EventKind::Switch),
        vec![(0, Some(froakie()), 0)]
    );
}

#[test]
fn rosa_needs_more_prizes() {
    let mut s = trainer_base(3);
    s.players[0].hand = vec![rosa()];
    s.players[0].bench = vec![InPlay::new(blaziken(), 0)];
    s.players[0].prizes = vec![water(); 3];
    s.players[1].prizes = vec![water(); 3];
    assert!(!can_play(&Game::from_state(s.clone(), 1), rosa()));
    s.players[0].prizes = vec![water(); 4];
    // A Stage 2 must be in play.
    let mut no_stage2 = s.clone();
    no_stage2.players[0].bench.clear();
    assert!(!can_play(&Game::from_state(no_stage2, 1), rosa()));

    let fire = energy(EnergyType::Fire);
    s.players[0].discard = vec![water(), water(), fire, judge()];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::PlayTrainer(rosa())).unwrap();
    // Only the Stage 2 is a target.
    assert_eq!(
        game.legal_actions(),
        vec![choose_slot(Side::Mine, Slot::Bench(0))]
    );
    game.step(&choose_slot(Side::Mine, Slot::Bench(0))).unwrap();
    // A Trainer's "up to 2" attaches at least one: no `Done` before the first card.
    assert_eq!(trainer_options(&game), (sorted(vec![water(), fire]), false));
    game.step(&Action::ChooseCard(water())).unwrap();
    game.step(&Action::ChooseCard(fire)).unwrap();
    // Two cards attached: the effect is over.
    assert!(in_main(&game));
    let p = &game.state.players[0];
    assert_eq!(p.bench[0].energy, vec![water(), fire]);
    assert_eq!(
        sorted(p.discard.clone()),
        sorted(vec![water(), judge(), rosa()])
    );

    // "Up to 2" with one Basic Energy card in the discard pile: that one, then the effect ends.
    let mut s = trainer_base(3);
    s.players[0].hand = vec![rosa()];
    s.players[0].bench = vec![InPlay::new(blaziken(), 0)];
    s.players[0].prizes = vec![water(); 4];
    s.players[0].discard = vec![water()];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::PlayTrainer(rosa())).unwrap();
    game.step(&choose_slot(Side::Mine, Slot::Bench(0))).unwrap();
    assert_eq!(trainer_options(&game), (vec![water()], false));
    game.step(&Action::ChooseCard(water())).unwrap();
    assert!(in_main(&game));
    assert_eq!(game.state.players[0].bench[0].energy, vec![water()]);
}

fn academy() -> CardId {
    print("SFA", "54")
}

fn blowtorch() -> CardId {
    print("PFL", "86")
}

fn tome() -> CardId {
    print("CRI", "83")
}

fn lucky_helmet() -> CardId {
    print("TWM", "158")
}

fn boomerang() -> CardId {
    print("TWM", "166")
}

fn heros_cape() -> CardId {
    print("TEF", "152")
}

#[test]
fn blowtorch_discards_a_tool_a_special_energy_or_the_stadium() {
    let fire = energy(EnergyType::Fire);
    let mut s = trainer_base(3);
    s.players[0].hand = vec![blowtorch(), fire];
    let mut helmeted = InPlay::new(froakie(), 0);
    helmeted.tools = vec![lucky_helmet()];
    s.players[1].bench = vec![helmeted, InPlay::new(froakie(), 0)];
    s.players[1].active.as_mut().unwrap().energy = vec![boomerang()];
    s.stadium = Some((academy(), 1));
    let mut game = Game::from_state(s.clone(), 1);

    game.step(&Action::PlayTrainer(blowtorch())).unwrap();
    assert_eq!(trainer_options(&game), (vec![fire], false));
    game.step(&Action::ChooseCard(fire)).unwrap();
    assert_eq!(
        game.legal_actions(),
        vec![
            theirs(Slot::Active),
            theirs(Slot::Bench(0)),
            Action::ChooseCard(academy()),
        ]
    );
    game.step(&theirs(Slot::Bench(0))).unwrap();
    assert_eq!(trainer_options(&game), (vec![lucky_helmet()], false));
    game.step(&Action::ChooseCard(lucky_helmet())).unwrap();
    assert!(in_main(&game));
    assert!(game.state.players[1].bench[0].tools.is_empty());
    assert_eq!(game.state.players[1].discard, vec![lucky_helmet()]);

    // The Stadium: it goes to its owner's discard pile.
    let mut game = Game::from_state(s.clone(), 1);
    game.step(&Action::PlayTrainer(blowtorch())).unwrap();
    game.step(&Action::ChooseCard(fire)).unwrap();
    game.step(&Action::ChooseCard(academy())).unwrap();
    assert_eq!(game.state.stadium, None);
    assert_eq!(game.state.players[1].discard, vec![academy()]);

    // A Special Energy.
    let mut game = Game::from_state(s.clone(), 1);
    game.step(&Action::PlayTrainer(blowtorch())).unwrap();
    game.step(&Action::ChooseCard(fire)).unwrap();
    game.step(&theirs(Slot::Active)).unwrap();
    game.step(&Action::ChooseCard(boomerang())).unwrap();
    assert!(
        game.state.players[1]
            .active
            .as_ref()
            .unwrap()
            .energy
            .is_empty()
    );

    // No Basic Fire Energy in hand, or nothing to discard: it can't be played.
    let mut no_fire = s.clone();
    no_fire.players[0].hand = vec![blowtorch(), water()];
    assert!(!can_play(&Game::from_state(no_fire, 1), blowtorch()));
    let mut nothing = s;
    nothing.stadium = None;
    nothing.players[1].bench[0].tools.clear();
    nothing.players[1].active.as_mut().unwrap().energy.clear();
    assert!(!can_play(&Game::from_state(nothing, 1), blowtorch()));
}

#[test]
fn blowtorch_removing_heros_cape_can_knock_out() {
    let fire = energy(EnergyType::Fire);
    let mut s = trainer_base(3);
    s.players[0].hand = vec![blowtorch(), fire];
    s.players[0].prizes = vec![water(); 6];
    let mut caped = InPlay::new(charmander(), 0);
    caped.tools = vec![heros_cape()];
    caped.damage = 150; // 80 + 100 HP with the Cape
    s.players[1].active = Some(caped);
    s.players[1].bench = vec![InPlay::new(froakie(), 0)];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::PlayTrainer(blowtorch())).unwrap();
    game.step(&Action::ChooseCard(fire)).unwrap();
    game.step(&theirs(Slot::Active)).unwrap();
    game.step(&Action::ChooseCard(heros_cape())).unwrap();
    assert_eq!(game.state.players[0].prizes.len(), 5);
    assert!(game.state.players[1].active.is_none());
    assert!(game.state.players[1].discard.contains(&heros_cape()));
    assert!(game.state.players[1].discard.contains(&charmander()));
}

#[test]
fn transformation_tome_swaps_a_basic_from_the_discard() {
    let fire = energy(EnergyType::Fire);
    let mut s = trainer_base(3);
    s.players[0].hand = vec![tome(), tome()];
    let mut mon = InPlay::new(charmander(), 0);
    mon.damage = 30;
    mon.energy = vec![fire];
    s.players[0].active = Some(mon);
    s.players[0].discard = vec![kangaskhan()];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::PlayTrainer(tome())).unwrap();
    assert_eq!(trainer_options(&game), (vec![kangaskhan()], false));
    game.step(&Action::ChooseCard(kangaskhan())).unwrap();
    assert_eq!(game.legal_actions(), vec![mine(Slot::Active)]);
    game.step(&mine(Slot::Active)).unwrap();
    assert!(in_main(&game));
    let me = &game.state.players[0];
    let active = me.active.as_ref().unwrap();
    assert_eq!(active.cards, vec![kangaskhan()]);
    assert_eq!((active.damage, active.energy.clone()), (30, vec![fire]));
    assert!(me.hand.is_empty());
    assert_eq!(
        sorted(me.discard.clone()),
        sorted(vec![tome(), tome(), charmander()])
    );
    assert_eq!(logged(&game, EventKind::PlayTrainer).len(), 2);
}

#[test]
fn transformation_tome_needs_two_copies() {
    let mut s = trainer_base(3);
    s.players[0].hand = vec![tome()];
    s.players[0].discard = vec![kangaskhan()];
    assert!(!can_play(&Game::from_state(s.clone(), 1), tome()));
    s.players[0].hand = vec![tome(), tome()];
    assert!(can_play(&Game::from_state(s.clone(), 1), tome()));
    s.item_lock_turn[0] = 3;
    assert!(!can_play(&Game::from_state(s.clone(), 1), tome()));
    // No Basic Pokémon in the discard pile.
    s.item_lock_turn[0] = 0;
    s.players[0].discard.clear();
    assert!(!can_play(&Game::from_state(s, 1), tome()));
}

#[test]
fn observing_a_game_ended_by_a_swap_knockout_does_not_panic() {
    // The swap leaves 200 damage on an 80 HP Basic: knocked out, no Bench, the opponent's last
    // Prize. The finished game has no Active Pokémon and no legal actions to build.
    let mut s = trainer_base(3);
    s.players[0].hand = vec![tome(); 4];
    s.players[1].prizes.truncate(1);
    let mut mon = InPlay::new(kangaskhan(), 0);
    mon.damage = 200;
    s.players[0].active = Some(mon);
    s.players[0].discard = vec![charmander(); 2];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::PlayTrainer(tome())).unwrap();
    game.step(&Action::ChooseCard(charmander())).unwrap();
    game.step(&mine(Slot::Active)).unwrap();
    assert!(game.is_over());
    for viewer in 0..2 {
        assert!(game.observe(viewer).choices.iter().all(|&c| c == 0));
    }
}

fn kieran() -> CardId {
    print("TWM", "154")
}

fn jumbo_ice_cream() -> CardId {
    print("PFL", "91")
}

fn rice_ball() -> CardId {
    print("DLR", "101")
}

fn mode_prompt(game: &Game) -> (PromptKind, u8, u8) {
    let p = effect_prompt(&game.state).unwrap();
    (p.kind, p.count, p.max)
}

#[test]
fn kieran_chooses_switch_or_ex_bonus() {
    let mut s = trainer_base(3);
    s.players[0].hand = vec![kieran()];
    s.players[0].bench = vec![InPlay::new(froakie(), 0)];
    let modes = vec![Action::ChooseNumber(0), Action::ChooseNumber(1)];

    // Mode 0: switch.
    let mut game = Game::from_state(s.clone(), 1);
    play_trainer(&mut game, kieran());
    assert_eq!(game.legal_actions(), modes);
    assert_eq!(mode_prompt(&game), (PromptKind::ChooseMode, 0, 1));
    // Both players see the decision kind (ChooseMode = 21, shown as 22).
    assert_eq!(game.observe(0).decision[2], 22);
    assert_eq!(game.observe(1).decision[2], 22);
    game.step(&Action::ChooseNumber(0)).unwrap();
    assert_eq!(game.legal_actions(), vec![mine(Slot::Bench(0))]);
    game.step(&mine(Slot::Bench(0))).unwrap();
    assert!(in_main(&game));
    let me = &game.state.players[0];
    assert_eq!(me.active.as_ref().unwrap().top_card(), froakie());
    assert_eq!(me.bench[0].top_card(), charmander());
    // The other mode did not run.
    assert_eq!(game.state.flags.ex_attack_bonus, 0);

    // Mode 1: +30 against an Active ex, visible in the observation.
    let mut game = Game::from_state(s.clone(), 1);
    play_trainer(&mut game, kieran());
    game.step(&Action::ChooseNumber(1)).unwrap();
    assert!(in_main(&game));
    assert_eq!(game.state.flags.ex_attack_bonus, 30);
    assert_eq!(game.observe(0).global[20], 30.0);
    let me = &game.state.players[0];
    assert_eq!(me.active.as_ref().unwrap().top_card(), charmander());

    // No Bench: the switch does nothing, so only mode 1 is offered.
    s.players[0].bench.clear();
    let mut game = Game::from_state(s, 1);
    assert!(can_play(&game, kieran()));
    play_trainer(&mut game, kieran());
    assert_eq!(game.legal_actions(), vec![Action::ChooseNumber(1)]);
    game.step(&Action::ChooseNumber(1)).unwrap();
    assert!(in_main(&game));
    assert_eq!(game.state.flags.ex_attack_bonus, 30);
}

#[test]
fn active_heal_items() {
    let hurt = |energy: usize, damage: u16| {
        let mut s = trainer_base(3);
        let mut mon = InPlay::new(kangaskhan(), 0);
        mon.energy = vec![water(); energy];
        mon.damage = damage;
        s.players[0].active = Some(mon);
        s
    };
    let damage = |game: &Game| game.state.players[0].active.as_ref().unwrap().damage;
    // Jumbo Ice Cream: needs 3 Energy attached to the Active, then heals 80.
    let mut s = hurt(3, 100);
    s.players[0].hand = vec![jumbo_ice_cream()];
    let mut game = Game::from_state(s, 1);
    play_trainer(&mut game, jumbo_ice_cream());
    assert!(in_main(&game));
    assert_eq!(damage(&game), 20);
    assert_eq!(logged(&game, EventKind::Heal).len(), 1);
    let mut s = hurt(2, 100);
    s.players[0].hand = vec![jumbo_ice_cream()];
    assert!(!can_play(&Game::from_state(s, 1), jumbo_ice_cream()));
    // An undamaged Active: nothing to heal, so it can't be played
    // (https://compendium.pokegym.net/ruling/1085/).
    let mut s = hurt(3, 0);
    s.players[0].hand = vec![jumbo_ice_cream()];
    assert!(!can_play(&Game::from_state(s, 1), jumbo_ice_cream()));

    // Tasty Rice Ball: 30, and 30 more per other copy in the discard pile.
    let mut s = hurt(0, 200);
    s.players[0].hand = vec![rice_ball()];
    s.players[0].discard = vec![rice_ball(), rice_ball(), water()];
    let mut game = Game::from_state(s.clone(), 1);
    play_trainer(&mut game, rice_ball());
    assert_eq!(damage(&game), 110);
    s.players[0].discard.clear();
    let mut game = Game::from_state(s, 1);
    play_trainer(&mut game, rice_ball());
    assert_eq!(damage(&game), 170);
}

fn prime_catcher() -> CardId {
    print("TEF", "157")
}

fn pokemon_catcher() -> CardId {
    print("SVI", "187")
}

fn surfer() -> CardId {
    print("SSP", "187")
}

fn active_of(game: &Game, p: usize) -> CardId {
    game.state.players[p].active.as_ref().unwrap().top_card()
}

#[test]
fn prime_catcher_gusts_then_switches() {
    let mut s = trainer_base(3);
    s.players[0].hand = vec![prime_catcher()];
    s.players[0].bench = vec![InPlay::new(froakie(), 0), InPlay::new(charmeleon(), 0)];
    // No opponent bench: not playable.
    assert!(!can_play(&Game::from_state(s.clone(), 1), prime_catcher()));

    s.players[1].bench = vec![InPlay::new(froakie(), 0)];
    let mut game = Game::from_state(s.clone(), 1);
    game.step(&Action::PlayTrainer(prime_catcher())).unwrap();
    game.step(&choose_slot(Side::Theirs, Slot::Bench(0)))
        .unwrap();
    // Then the player's own Active swaps with a chosen Benched Pokémon.
    game.step(&choose_slot(Side::Mine, Slot::Bench(1))).unwrap();
    assert!(in_main(&game));
    assert_eq!(active_of(&game, 1), froakie());
    assert_eq!(game.state.players[1].bench[0].top_card(), charmander());
    assert_eq!(active_of(&game, 0), charmeleon());
    assert_eq!(game.state.players[0].bench[1].top_card(), charmander());

    // Their only Benched Pokémon is out of reach of Items (Fraxure): it may be chosen, but
    // nothing is switched in, so my own switch does not happen either.
    let mut stopped = s.clone();
    stopped.players[1].bench = vec![InPlay::new(print("SFA", "45"), 0)];
    let mut game = Game::from_state(stopped, 1);
    game.step(&Action::PlayTrainer(prime_catcher())).unwrap();
    game.step(&choose_slot(Side::Theirs, Slot::Bench(0)))
        .unwrap();
    assert!(in_main(&game));
    assert!(logged(&game, EventKind::Switch).is_empty());
    assert_eq!(active_of(&game, 1), charmander());
    assert_eq!(active_of(&game, 0), charmander());

    // Without a bench of their own only the gust happens.
    s.players[0].bench.clear();
    let mut game = Game::from_state(s, 1);
    game.step(&Action::PlayTrainer(prime_catcher())).unwrap();
    game.step(&choose_slot(Side::Theirs, Slot::Bench(0)))
        .unwrap();
    assert!(in_main(&game));
    assert_eq!(active_of(&game, 1), froakie());
    assert_eq!(active_of(&game, 0), charmander());
}

#[test]
fn pokemon_catcher_gusts_on_heads() {
    let mut s = trainer_base(3);
    s.players[0].hand = vec![pokemon_catcher()];
    assert!(!can_play(
        &Game::from_state(s.clone(), 1),
        pokemon_catcher()
    ));
    s.players[1].bench = vec![InPlay::new(froakie(), 0)];
    let play = Action::PlayTrainer(pokemon_catcher());
    for heads in [true, false] {
        let seed = coin_seed(&s, &play, heads);
        let mut game = Game::from_state(s.clone(), seed);
        game.step(&play).unwrap();
        if heads {
            game.step(&choose_slot(Side::Theirs, Slot::Bench(0)))
                .unwrap();
        }
        assert!(in_main(&game));
        let new_active = if heads { froakie() } else { charmander() };
        assert_eq!(active_of(&game, 1), new_active);
        assert_eq!(game.state.players[0].discard, vec![pokemon_catcher()]);
    }
}

#[test]
fn surfer_switches_then_draws_to_five() {
    let mut s = trainer_base(3);
    s.players[0].hand = vec![surfer(), charmander()];
    assert!(!can_play(&Game::from_state(s.clone(), 1), surfer()));

    s.players[0].bench = vec![InPlay::new(froakie(), 0)];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::PlayTrainer(surfer())).unwrap();
    game.step(&choose_slot(Side::Mine, Slot::Bench(0))).unwrap();
    assert!(in_main(&game));
    assert_eq!(active_of(&game, 0), froakie());
    assert_eq!(game.state.players[0].hand.len(), 5);
}

fn az_tranquility() -> CardId {
    print("CRI", "76")
}

#[test]
fn az_tranquility_heals_the_ex_it_benches() {
    let make = |active: CardId, damage: u16| {
        let mut s = trainer_base(3);
        let mut hurt = InPlay::new(active, 0);
        hurt.damage = damage;
        s.players[0].active = Some(hurt);
        s.players[0].bench = vec![InPlay::new(froakie(), 0)];
        s.players[0].hand = vec![az_tranquility()];
        Game::from_state(s, 1)
    };
    // Dragapult ex goes to the Bench and heals 80.
    let mut game = make(dragapult(), 100);
    game.step(&Action::PlayTrainer(az_tranquility())).unwrap();
    assert_eq!(game.legal_actions(), vec![mine(Slot::Bench(0))]);
    game.step(&mine(Slot::Bench(0))).unwrap();
    let p = &game.state.players[0];
    assert_eq!(p.active.as_ref().unwrap().top_card(), froakie());
    assert_eq!(
        (p.bench[0].top_card(), p.bench[0].damage),
        (dragapult(), 20)
    );
    assert!(in_main(&game));
    // A Pokémon that is not ex switches without healing.
    let mut game = make(charmander(), 30);
    game.step(&Action::PlayTrainer(az_tranquility())).unwrap();
    game.step(&mine(Slot::Bench(0))).unwrap();
    assert_eq!(game.state.players[0].bench[0].damage, 30);
    // No Bench: not playable.
    let mut s = trainer_base(3);
    s.players[0].hand = vec![az_tranquility()];
    assert!(!can_play(&Game::from_state(s, 1), az_tranquility()));
}

fn dark_bell() -> CardId {
    print("PBL", "75")
}

#[test]
fn dark_bell_confuses_non_darkness_actives() {
    let rotation = |game: &Game, p: usize| game.state.players[p].active.as_ref().unwrap().rotation;
    let mut s = trainer_base(3);
    s.players[0].hand = vec![dark_bell()];
    let mut game = Game::from_state(s.clone(), 1);
    game.step(&Action::PlayTrainer(dark_bell())).unwrap();
    assert_eq!(rotation(&game, 0), Some(Rotation::Confused));
    assert_eq!(rotation(&game, 1), Some(Rotation::Confused));
    assert!(in_main(&game));
    // A Darkness Active (Marnie's Impidimp) is not Confused.
    s.players[1].active = Some(InPlay::new(print("DRI", "134"), 0));
    let mut game = Game::from_state(s, 1);
    game.step(&Action::PlayTrainer(dark_bell())).unwrap();
    assert_eq!(rotation(&game, 0), Some(Rotation::Confused));
    assert_eq!(rotation(&game, 1), None);
}

fn cook() -> CardId {
    print("TWM", "147")
}

fn jacinthe() -> CardId {
    print("POR", "75")
}

fn poke_vital_a() -> CardId {
    print("SFA", "62")
}

fn venture_bomb() -> CardId {
    print("DRI", "179")
}

fn lisias_appeal() -> CardId {
    print("SSP", "179")
}

fn latias_ex() -> CardId {
    print("SSP", "76")
}

fn hurt(card: CardId, damage: u16) -> InPlay {
    let mut mon = InPlay::new(card, 0);
    mon.damage = damage;
    mon
}

#[test]
fn cook_heals_the_active() {
    let mut s = trainer_base(3);
    s.players[0].hand = vec![cook()];
    s.players[0].active = Some(hurt(kangaskhan(), 100));
    s.players[0].bench = vec![hurt(charmander(), 30)];
    let mut game = Game::from_state(s.clone(), 1);
    assert!(can_play(&game, cook()));
    play_trainer(&mut game, cook());
    assert!(in_main(&game));
    assert_eq!(game.state.players[0].active.as_ref().unwrap().damage, 30);
    assert_eq!(game.state.players[0].bench[0].damage, 30);
    assert_eq!(
        logged(&game, EventKind::Heal),
        vec![(0, Some(kangaskhan()), 70)]
    );

    // Only a Benched Pokémon is damaged: nothing to heal, Cook can't be played.
    s.players[0].active = Some(InPlay::new(kangaskhan(), 0));
    assert!(!can_play(&Game::from_state(s, 1), cook()));
}

#[test]
fn jacinthe_heals_a_psychic_pokemon() {
    let mut s = trainer_base(3);
    s.players[0].hand = vec![jacinthe()];
    s.players[0].active = Some(hurt(charmander(), 50));
    s.players[0].bench = vec![hurt(latias_ex(), 160), hurt(froakie(), 20)];
    let mut game = Game::from_state(s.clone(), 1);
    play_trainer(&mut game, jacinthe());
    // Only the damaged Psychic Pokémon is offered.
    assert_eq!(game.legal_actions(), vec![mine(Slot::Bench(0))]);
    game.step(&mine(Slot::Bench(0))).unwrap();
    assert!(in_main(&game));
    assert_eq!(game.state.players[0].bench[0].damage, 10);
    assert_eq!(game.state.players[0].active.as_ref().unwrap().damage, 50);

    // No damaged Psychic Pokémon: not playable.
    s.players[0].bench = vec![hurt(froakie(), 20)];
    assert!(!can_play(&Game::from_state(s, 1), jacinthe()));
}

#[test]
fn poke_vital_a_heals_and_never_leaves_the_discard_pile() {
    let mut s = trainer_base(3);
    s.players[0].hand = vec![poke_vital_a()];
    s.players[0].active = Some(hurt(kangaskhan(), 200));
    s.players[0].bench = vec![hurt(charmander(), 30)];
    let mut game = Game::from_state(s, 1);
    play_trainer(&mut game, poke_vital_a());
    assert_eq!(
        game.legal_actions(),
        vec![mine(Slot::Active), mine(Slot::Bench(0))]
    );
    game.step(&mine(Slot::Active)).unwrap();
    assert_eq!(game.state.players[0].active.as_ref().unwrap().damage, 50);
    assert!(game.state.players[0].discard.contains(&poke_vital_a()));

    // Dedenne's Electromagnetic Sonar takes a Trainer from the discard pile: not Poké Vital A.
    let dedenne = print("SSP", "87");
    let mut s = trainer_base(3);
    let mut mon = InPlay::new(dedenne, 0);
    mon.energy = vec![water()];
    s.players[0].active = Some(mon);
    s.players[0].discard = vec![poke_vital_a(), boss_orders()];
    let mut game = Game::from_state(s.clone(), 1);
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(trainer_options(&game), (vec![boss_orders()], false));
    // With only Poké Vital A there it is not even a decision.
    s.players[0].discard = vec![poke_vital_a()];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(0)).unwrap();
    assert!(game.state.players[0].hand.is_empty());
}

#[test]
fn venture_bomb_puts_counters_by_the_coin() {
    let mut s = trainer_base(3);
    s.players[0].hand = vec![venture_bomb()];
    s.players[1].bench = vec![InPlay::new(froakie(), 0)];
    let play = Action::PlayTrainer(venture_bomb());

    // Heads: 2 counters on 1 of their Pokémon, chosen.
    let mut game = Game::from_state(s.clone(), coin_seed(&s, &play, true));
    game.step(&play).unwrap();
    assert_eq!(
        game.legal_actions(),
        vec![theirs(Slot::Active), theirs(Slot::Bench(0))]
    );
    game.step(&theirs(Slot::Bench(0))).unwrap();
    assert!(in_main(&game));
    assert_eq!(game.state.players[1].bench[0].damage, 20);
    assert_eq!(game.state.players[0].active.as_ref().unwrap().damage, 0);

    // Tails: 2 counters on my Active, no choice.
    let mut game = Game::from_state(s.clone(), coin_seed(&s, &play, false));
    game.step(&play).unwrap();
    assert!(in_main(&game));
    assert_eq!(game.state.players[0].active.as_ref().unwrap().damage, 20);
    assert_eq!(game.state.players[1].bench[0].damage, 0);
    assert_eq!(game.state.players[1].active.as_ref().unwrap().damage, 0);
}

#[test]
fn lisias_appeal_gusts_a_basic_and_confuses_it() {
    let mut s = trainer_base(3);
    s.players[0].hand = vec![lisias_appeal()];
    s.players[1].bench = vec![InPlay::new(charmeleon(), 0), InPlay::new(froakie(), 0)];
    let mut game = Game::from_state(s.clone(), 1);
    play_trainer(&mut game, lisias_appeal());
    // The Stage 1 is not offered.
    assert_eq!(game.legal_actions(), vec![theirs(Slot::Bench(1))]);
    game.step(&theirs(Slot::Bench(1))).unwrap();
    assert!(in_main(&game));
    let active = game.state.players[1].active.as_ref().unwrap();
    assert_eq!(active.top_card(), froakie());
    assert_eq!(active.rotation, Some(Rotation::Confused));

    // The only Basic there is out of reach of Supporters (Antique Sail Fossil): the card plays
    // and may choose it, but nothing is switched in, so the Active that stays is not Confused.
    s.players[1].bench = vec![InPlay::new(print("POR", "69"), 0)];
    let mut game = Game::from_state(s.clone(), 1);
    play_trainer(&mut game, lisias_appeal());
    game.step(&theirs(Slot::Bench(0))).unwrap();
    assert!(in_main(&game));
    assert!(logged(&game, EventKind::Switch).is_empty());
    let active = game.state.players[1].active.as_ref().unwrap();
    assert_eq!(active.top_card(), charmander());
    assert_eq!(active.rotation, None);

    // Only a Stage 1 on the Bench: not playable.
    s.players[1].bench = vec![InPlay::new(charmeleon(), 0)];
    assert!(!can_play(&Game::from_state(s, 1), lisias_appeal()));
}

fn super_potion() -> CardId {
    print("JTG", "158")
}

fn lumiose_galette() -> CardId {
    print("POR", "78")
}

fn fennel() -> CardId {
    print("BLK", "82")
}

fn scoop_up_cyclone() -> CardId {
    print("TWM", "162")
}

#[test]
fn super_potion_heals_sixty_then_discards_an_energy() {
    let (fire, wat) = (energy(EnergyType::Fire), water());
    let mut s = trainer_base(3);
    s.players[0].hand = vec![super_potion()];
    s.players[0].active.as_mut().unwrap().damage = 70;
    s.players[0].active.as_mut().unwrap().energy = vec![fire, wat];
    let mut bench = InPlay::new(froakie(), 0);
    bench.damage = 20;
    s.players[0].bench = vec![bench];

    // Healed from the Active: then its Energy is asked (one of the distinct cards).
    let mut game = Game::from_state(s.clone(), 1);
    game.step(&Action::PlayTrainer(super_potion())).unwrap();
    assert_eq!(
        game.legal_actions(),
        vec![mine(Slot::Active), mine(Slot::Bench(0))]
    );
    game.step(&mine(Slot::Active)).unwrap();
    assert_eq!(trainer_options(&game), (sorted(vec![fire, wat]), false));
    game.step(&Action::ChooseCard(fire)).unwrap();
    assert!(in_main(&game));
    let p = &game.state.players[0];
    assert_eq!(p.active.as_ref().unwrap().damage, 10);
    assert_eq!(p.active.as_ref().unwrap().energy, vec![wat]);
    assert_eq!(
        sorted(p.discard.clone()),
        sorted(vec![super_potion(), fire])
    );

    // A Pokémon without Energy: only the heal (20 is all it had).
    let mut game = Game::from_state(s.clone(), 1);
    game.step(&Action::PlayTrainer(super_potion())).unwrap();
    game.step(&mine(Slot::Bench(0))).unwrap();
    assert!(in_main(&game));
    assert_eq!(game.state.players[0].bench[0].damage, 0);
    assert_eq!(
        game.state.players[0].active.as_ref().unwrap().energy.len(),
        2
    );

    // Nothing damaged: it can't be played.
    s.players[0].active.as_mut().unwrap().damage = 0;
    s.players[0].bench[0].damage = 0;
    assert!(!can_play(&Game::from_state(s, 1), super_potion()));
}

#[test]
fn lumiose_galette_heals_twenty_and_removes_one_condition() {
    let mut s = trainer_base(3);
    s.players[0].hand = vec![lumiose_galette()];
    {
        let active = s.players[0].active.as_mut().unwrap();
        active.damage = 50;
        active.poisoned = true;
        active.burned = true;
    }
    // Two conditions: the owner chooses which one goes (0 Poisoned, 1 Burned, 2 the rotation).
    let mut game = Game::from_state(s.clone(), 1);
    game.step(&Action::PlayTrainer(lumiose_galette())).unwrap();
    assert_eq!(
        game.legal_actions(),
        vec![Action::ChooseNumber(0), Action::ChooseNumber(1)]
    );
    game.step(&Action::ChooseNumber(1)).unwrap();
    assert!(in_main(&game));
    let active = game.state.players[0].active.as_ref().unwrap();
    assert_eq!(active.damage, 30);
    assert!(active.poisoned && !active.burned);

    // Only damage: it just heals. Only a condition: it just removes it.
    for (damage, rotation) in [(40, None), (0, Some(Rotation::Asleep))] {
        let active = s.players[0].active.as_mut().unwrap();
        active.damage = damage;
        active.poisoned = false;
        active.burned = false;
        active.rotation = rotation;
        let mut game = Game::from_state(s.clone(), 1);
        game.step(&Action::PlayTrainer(lumiose_galette())).unwrap();
        if rotation.is_some() {
            game.step(&Action::ChooseNumber(2)).unwrap();
        }
        assert!(in_main(&game));
        let active = game.state.players[0].active.as_ref().unwrap();
        assert_eq!(active.damage, damage.saturating_sub(20));
        assert_eq!(active.rotation, None);
    }

    // Nothing to heal or remove: it can't be played.
    let active = s.players[0].active.as_mut().unwrap();
    active.damage = 0;
    active.rotation = None;
    assert!(!can_play(&Game::from_state(s, 1), lumiose_galette()));
}

#[test]
fn fennel_heals_forty_from_each_of_your_pokemon() {
    let mut s = trainer_base(3);
    s.players[0].hand = vec![fennel()];
    s.players[0].active.as_mut().unwrap().damage = 50;
    let mut a = InPlay::new(froakie(), 0);
    a.damage = 30;
    let mut b = InPlay::new(froakie(), 0);
    b.damage = 10;
    s.players[0].bench = vec![a, b, InPlay::new(froakie(), 0)];
    s.players[1].active.as_mut().unwrap().damage = 50;
    let mut game = Game::from_state(s.clone(), 1);
    game.step(&Action::PlayTrainer(fennel())).unwrap();
    assert!(in_main(&game));
    let p = &game.state.players[0];
    assert_eq!(p.active.as_ref().unwrap().damage, 10);
    assert_eq!(
        p.bench.iter().map(|m| m.damage).collect::<Vec<_>>(),
        [0, 0, 0]
    );
    // The opponent's Pokémon are not healed.
    assert_eq!(game.state.players[1].active.as_ref().unwrap().damage, 50);

    // Without damage on your side it can't be played.
    s.players[0].active.as_mut().unwrap().damage = 0;
    s.players[0].bench.clear();
    assert!(!can_play(&Game::from_state(s, 1), fennel()));
}

#[test]
fn scoop_up_cyclone_returns_a_pokemon_and_everything_attached() {
    let (fire, wat) = (energy(EnergyType::Fire), water());
    let tool = print("TWM", "158");
    let mut s = trainer_base(3);
    s.players[0].hand = vec![scoop_up_cyclone()];
    s.players[0].active.as_mut().unwrap().energy = vec![fire];
    let mut stack = InPlay::new(charmeleon(), 0);
    stack.cards = vec![charmander(), charmeleon()];
    stack.energy = vec![wat, wat];
    stack.tools = vec![tool];
    stack.damage = 30;
    s.players[0].bench = vec![stack, InPlay::new(froakie(), 0)];

    // The Bench: the whole stack, Energy and Tool go to the hand.
    let mut game = Game::from_state(s.clone(), 1);
    game.step(&Action::PlayTrainer(scoop_up_cyclone())).unwrap();
    assert_eq!(
        game.legal_actions(),
        vec![
            mine(Slot::Active),
            mine(Slot::Bench(0)),
            mine(Slot::Bench(1))
        ]
    );
    game.step(&mine(Slot::Bench(0))).unwrap();
    assert!(in_main(&game));
    let p = &game.state.players[0];
    let back = vec![charmander(), charmeleon(), wat, wat, tool];
    assert_eq!(sorted(p.hand.clone()), sorted(back));
    assert_eq!(p.bench.len(), 1);
    assert_eq!(logged(&game, EventKind::ToHand).len(), 5);

    // The Active: the owner promotes a new one, and the cards come to the hand.
    let mut game = Game::from_state(s.clone(), 1);
    game.step(&Action::PlayTrainer(scoop_up_cyclone())).unwrap();
    game.step(&mine(Slot::Active)).unwrap();
    assert_eq!(
        game.legal_actions(),
        vec![mine(Slot::Bench(0)), mine(Slot::Bench(1))]
    );
    game.step(&mine(Slot::Bench(1))).unwrap();
    assert!(in_main(&game));
    let p = &game.state.players[0];
    assert_eq!(p.active.as_ref().unwrap().top_card(), froakie());
    assert_eq!(p.hand, vec![charmander(), fire]);
    assert_eq!(p.bench.len(), 1);

    // The only Pokémon: the player has none left and loses.
    s.players[0].bench.clear();
    let mut game = Game::from_state(s, 1);
    game.step(&Action::PlayTrainer(scoop_up_cyclone())).unwrap();
    game.step(&mine(Slot::Active)).unwrap();
    assert!(game.state.is_over());
}

fn ruffian() -> CardId {
    print("JTG", "157")
}

/// Ruffian: 1 of the opponent's Pokémon loses its Tool and 1 Special Energy.
#[test]
fn ruffian_discards_a_tool_and_a_special_energy() {
    let (helmet, jet, fire) = (
        print("PFL", "92"),
        print("SSP", "252"),
        energy(EnergyType::Fire),
    );
    let make = || {
        let mut s = trainer_base(3);
        s.players[0].hand = vec![ruffian()];
        let mut loaded = InPlay::new(charmander(), 0);
        loaded.tools = vec![helmet];
        loaded.energy = vec![fire, jet];
        s.players[1].active = Some(loaded);
        let mut only_special = InPlay::new(froakie(), 0);
        only_special.energy = vec![jet];
        let mut only_tool = InPlay::new(froakie(), 0);
        only_tool.tools = vec![helmet];
        s.players[1].bench = vec![
            InPlay::new(froakie(), 0),
            only_special,
            only_tool,
            InPlay::new(froakie(), 0),
        ];
        s
    };
    let mut game = Game::from_state(make(), 1);
    play_trainer(&mut game, ruffian());
    // Only Pokémon with a Tool or a Special Energy can be chosen.
    assert_eq!(
        game.legal_actions(),
        vec![
            theirs(Slot::Active),
            theirs(Slot::Bench(1)),
            theirs(Slot::Bench(2))
        ]
    );
    game.step(&theirs(Slot::Active)).unwrap();
    assert_eq!(
        game.state.players[1].discard,
        vec![helmet],
        "the Tool goes first"
    );
    assert_eq!(game.legal_actions(), vec![Action::ChooseCard(jet)]);
    game.step(&Action::ChooseCard(jet)).unwrap();
    assert!(in_main(&game));
    let active = game.state.players[1].active.as_ref().unwrap();
    assert_eq!(
        (active.tools.clone(), active.energy.clone()),
        (vec![], vec![fire])
    );
    assert_eq!(game.state.players[1].discard, vec![helmet, jet]);

    // Only a Special Energy, or only a Tool: that one goes.
    let mut game = Game::from_state(make(), 1);
    play_trainer(&mut game, ruffian());
    game.step(&theirs(Slot::Bench(1))).unwrap();
    game.step(&Action::ChooseCard(jet)).unwrap();
    assert!(in_main(&game));
    assert!(game.state.players[1].bench[1].energy.is_empty());
    let mut game = Game::from_state(make(), 1);
    play_trainer(&mut game, ruffian());
    game.step(&theirs(Slot::Bench(2))).unwrap();
    assert!(in_main(&game));
    assert!(game.state.players[1].bench[2].tools.is_empty());
    assert_eq!(game.state.players[1].discard, vec![helmet]);

    // Nothing to take: the Supporter can't be played (a Stadium does not count).
    let mut s = make();
    s.players[1].active = Some(InPlay::new(charmander(), 0));
    s.players[1].bench.clear();
    s.stadium = Some((print("TWM", "153"), 1));
    assert!(!can_play(&Game::from_state(s, 1), ruffian()));
}

fn zinnias_trust() -> CardId {
    print("DLR", "103")
}

#[test]
fn zinnias_trust_switches_and_moves_energy() {
    let fire = energy(EnergyType::Fire);
    let make = |attached: &[EnergyType]| {
        let mut s = trainer_base(3);
        s.players[0].active = Some(with_energy(charmander(), attached));
        s.players[0].bench = vec![InPlay::new(froakie(), 0), InPlay::new(dragapult(), 0)];
        s.players[0].hand = vec![zinnias_trust()];
        Game::from_state(s, 1)
    };
    let mut game = make(&[EnergyType::Water, EnergyType::Fire]);
    play_trainer(&mut game, zinnias_trust());
    assert_eq!(
        effect_prompt(&game.state).unwrap().kind,
        PromptKind::SwitchMine
    );
    assert_eq!(
        game.legal_actions(),
        vec![mine(Slot::Bench(0)), mine(Slot::Bench(1))]
    );
    game.step(&mine(Slot::Bench(1))).unwrap();
    // Then an Energy of the Pokémon that went to the Bench; the move is not optional.
    assert_eq!(
        effect_prompt(&game.state).unwrap().kind,
        PromptKind::MoveEnergy
    );
    assert_eq!(trainer_options(&game), (sorted(vec![water(), fire]), false));
    game.step(&Action::ChooseCard(water())).unwrap();
    assert!(in_main(&game));
    let p = &game.state.players[0];
    let active = p.active.as_ref().unwrap();
    assert_eq!(
        (active.top_card(), active.energy.clone()),
        (dragapult(), vec![water()])
    );
    assert_eq!(
        (p.bench[1].top_card(), p.bench[1].energy.clone()),
        (charmander(), vec![fire])
    );
    assert_eq!(
        logged(&game, EventKind::Switch),
        vec![(0, Some(dragapult()), 0)]
    );
    assert_eq!(
        logged(&game, EventKind::Attach),
        vec![(0, Some(water()), 0)]
    );

    // An old Active without Energy: only the switch.
    let mut game = make(&[]);
    play_trainer(&mut game, zinnias_trust());
    game.step(&mine(Slot::Bench(0))).unwrap();
    assert!(in_main(&game));
    assert_eq!(active_of(&game, 0), froakie());
    assert!(logged(&game, EventKind::Attach).is_empty());

    // No Bench: not playable.
    let mut s = trainer_base(3);
    s.players[0].hand = vec![zinnias_trust()];
    assert!(!can_play(&Game::from_state(s, 1), zinnias_trust()));
}

fn grisham() -> CardId {
    print("DLR", "93")
}

#[test]
fn grisham_heals_both_sides() {
    let mut s = trainer_base(3);
    s.players[0].hand = vec![grisham()];
    s.players[0].bench = vec![InPlay::new(froakie(), 0), InPlay::new(froakie(), 0)];
    // Nobody is damaged: not playable.
    assert!(!can_play(&Game::from_state(s.clone(), 1), grisham()));
    s.players[1].bench = vec![InPlay::new(froakie(), 0)];
    s.players[0].active.as_mut().unwrap().damage = 70;
    s.players[0].bench[1].damage = 30;
    s.players[1].bench[0].damage = 20;
    let mut game = Game::from_state(s.clone(), 1);
    play_trainer(&mut game, grisham());
    assert!(in_main(&game));
    // 50 from each Pokémon of both players, never below 0.
    assert_eq!(damage_on(&game, 0, Slot::Active), 20);
    assert_eq!(damage_on(&game, 0, Slot::Bench(0)), 0);
    assert_eq!(damage_on(&game, 0, Slot::Bench(1)), 0);
    assert_eq!(damage_on(&game, 1, Slot::Active), 0);
    assert_eq!(damage_on(&game, 1, Slot::Bench(0)), 0);

    // Only the opponent's Pokémon is damaged: still playable.
    s.players[0].active.as_mut().unwrap().damage = 0;
    s.players[0].bench[1].damage = 0;
    s.players[1].active.as_mut().unwrap().damage = 80;
    let mut game = Game::from_state(s, 1);
    play_trainer(&mut game, grisham());
    assert_eq!(damage_on(&game, 1, Slot::Active), 30);
}

fn rust_syndicate_grunt() -> CardId {
    print("PBL", "81")
}

#[test]
fn rust_syndicate_grunt_discards_opponent_energy() {
    let fire = energy(EnergyType::Fire);
    let make = |ko: bool| {
        let mut s = trainer_base(3);
        s.players[0].hand = vec![rust_syndicate_grunt()];
        s.players[1].active.as_mut().unwrap().energy = vec![water(), fire];
        s.players[1].bench = vec![InPlay::new(froakie(), 0), InPlay::new(froakie(), 0)];
        s.players[1].bench[1].energy = vec![water()];
        s.ko_last_turn = [ko, false];
        s
    };
    // No Knock Out of my Pokémon during the opponent's last turn (theirs does not count).
    assert!(!can_play(
        &Game::from_state(make(false), 1),
        rust_syndicate_grunt()
    ));
    let mut s = make(false);
    s.ko_last_turn = [false, true];
    assert!(!can_play(&Game::from_state(s, 1), rust_syndicate_grunt()));
    // The opponent has no Energy: not playable.
    let mut s = make(true);
    s.players[1].active.as_mut().unwrap().energy.clear();
    s.players[1].bench[1].energy.clear();
    assert!(!can_play(&Game::from_state(s, 1), rust_syndicate_grunt()));

    let mut game = Game::from_state(make(true), 1);
    play_trainer(&mut game, rust_syndicate_grunt());
    // Only Pokémon with Energy can be picked; no coin.
    assert_eq!(
        game.legal_actions(),
        vec![
            choose_slot(Side::Theirs, Slot::Active),
            choose_slot(Side::Theirs, Slot::Bench(1)),
        ]
    );
    game.step(&choose_slot(Side::Theirs, Slot::Active)).unwrap();
    assert_eq!(trainer_options(&game), (sorted(vec![water(), fire]), false));
    game.step(&Action::ChooseCard(fire)).unwrap();
    assert!(in_main(&game));
    let opp = &game.state.players[1];
    assert_eq!(opp.active.as_ref().unwrap().energy, vec![water()]);
    assert_eq!(opp.discard, vec![fire]);
    assert!(logged(&game, EventKind::CoinFlip).is_empty());
}

fn scramble_switch() -> CardId {
    print("SSP", "186")
}

#[test]
fn scramble_switch_moves_any_energy() {
    let (fire, grass) = (energy(EnergyType::Fire), energy(EnergyType::Grass));
    let make = || {
        let mut s = trainer_base(3);
        s.players[0].active = Some(with_energy(
            charmander(),
            &[EnergyType::Water, EnergyType::Fire, EnergyType::Grass],
        ));
        s.players[0].bench = vec![InPlay::new(froakie(), 0), InPlay::new(dragapult(), 0)];
        s.players[0].hand = vec![scramble_switch()];
        Game::from_state(s, 1)
    };
    let mut game = make();
    play_trainer(&mut game, scramble_switch());
    assert_eq!(
        game.legal_actions(),
        vec![mine(Slot::Bench(0)), mine(Slot::Bench(1))]
    );
    game.step(&mine(Slot::Bench(1))).unwrap();
    assert_eq!(
        effect_prompt(&game.state).unwrap().kind,
        PromptKind::MoveEnergy
    );
    // Every Energy may move, and Done is open from the start.
    assert_eq!(
        trainer_options(&game),
        (sorted(vec![water(), fire, grass]), true)
    );
    game.step(&Action::ChooseCard(water())).unwrap();
    assert_eq!(trainer_options(&game), (sorted(vec![fire, grass]), true));
    game.step(&Action::ChooseCard(fire)).unwrap();
    game.step(&Action::ChooseCard(grass)).unwrap();
    // The last one moved: nothing more to ask.
    assert!(in_main(&game));
    let p = &game.state.players[0];
    let active = p.active.as_ref().unwrap();
    assert_eq!(active.top_card(), dragapult());
    assert_eq!(
        sorted(active.energy.clone()),
        sorted(vec![water(), fire, grass])
    );
    assert!(p.bench[1].energy.is_empty());
    assert_eq!(logged(&game, EventKind::Attach).len(), 3);

    // Done after the first: the other two stay on the Pokémon that went to the Bench.
    let mut game = make();
    play_trainer(&mut game, scramble_switch());
    game.step(&mine(Slot::Bench(1))).unwrap();
    game.step(&Action::ChooseCard(fire)).unwrap();
    game.step(&Action::Done).unwrap();
    assert!(in_main(&game));
    let p = &game.state.players[0];
    assert_eq!(p.active.as_ref().unwrap().energy, vec![fire]);
    assert_eq!(p.bench[1].energy, vec![water(), grass]);

    // "You may": Done at once moves nothing.
    let mut game = make();
    play_trainer(&mut game, scramble_switch());
    game.step(&mine(Slot::Bench(0))).unwrap();
    game.step(&Action::Done).unwrap();
    assert!(in_main(&game));
    assert_eq!(active_of(&game, 0), froakie());
    assert!(
        game.state.players[0]
            .active
            .as_ref()
            .unwrap()
            .energy
            .is_empty()
    );
    assert_eq!(game.state.players[0].bench[0].energy.len(), 3);

    // No Bench: not playable.
    let mut s = trainer_base(3);
    s.players[0].hand = vec![scramble_switch()];
    assert!(!can_play(&Game::from_state(s, 1), scramble_switch()));
}

/// Basic Metal, 90 HP.
fn mawile() -> CardId {
    print("TEF", "112")
}

fn iron_defender() -> CardId {
    print("MEG", "118")
}

fn other_iron_defender() -> CardId {
    print("PBL", "110")
}

fn jasmines_gaze() -> CardId {
    print("SSP", "178")
}

/// Player 0 plays `plays` from `hand` in order, then passes; player 1's Dragapult ex hits the
/// Active with Jet Headbutt (70) after `idle` more passes. Returns that Active's damage.
fn jet_headbutt_on(active: CardId, hand: Vec<CardId>, plays: &[CardId], idle: u16) -> u16 {
    let mut s = trainer_base(3);
    s.players[0].active = Some(InPlay::new(active, 0));
    s.players[0].bench = vec![InPlay::new(froakie(), 0)];
    s.players[0].hand = hand;
    s.players[1].active = Some(with_energy(dragapult(), &[EnergyType::Water]));
    let mut game = Game::from_state(s, 1);
    for &c in plays {
        play_trainer(&mut game, c);
    }
    game.step(&Action::EndTurn).unwrap();
    for _ in 0..idle {
        game.step(&Action::EndTurn).unwrap();
        game.step(&Action::EndTurn).unwrap();
    }
    game.step(&Action::Attack(0)).unwrap();
    damage_on(&game, 0, Slot::Active)
}

#[test]
fn iron_defender_shields_metal_next_turn() {
    let one = || vec![iron_defender()];
    // 30 less for a Metal Pokémon, none for another type.
    assert_eq!(jet_headbutt_on(mawile(), one(), &one(), 0), 40);
    assert_eq!(jet_headbutt_on(charmander(), one(), &one(), 0), 70);
    // Two cards: 60 less.
    let two = vec![iron_defender(), other_iron_defender()];
    assert_eq!(jet_headbutt_on(mawile(), two.clone(), &two, 0), 10);
    // Only during the opponent's next turn, not the one after it.
    assert_eq!(jet_headbutt_on(mawile(), one(), &one(), 1), 70);

    // A Metal Pokémon that comes into play after the card is covered too.
    let mut s = trainer_base(3);
    s.players[0].hand = vec![iron_defender(), mawile(), switch()];
    s.players[1].active = Some(with_energy(dragapult(), &[EnergyType::Water]));
    let mut game = Game::from_state(s, 1);
    play_trainer(&mut game, iron_defender());
    game.step(&Action::PlayBasic(mawile())).unwrap();
    play_trainer(&mut game, switch());
    game.step(&mine(Slot::Bench(0))).unwrap();
    assert_eq!(active_of(&game, 0), mawile());
    game.step(&Action::EndTurn).unwrap();
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(damage_on(&game, 0, Slot::Active), 40);

    // Jasmine's Gaze covers every Pokémon; with Iron Defender a Metal Pokémon gets both.
    let gaze = || vec![jasmines_gaze()];
    assert_eq!(jet_headbutt_on(charmander(), gaze(), &gaze(), 0), 40);
    // An Antique fossil in play is a Pokémon too.
    let fossil = print("SCR", "129");
    assert_eq!(jet_headbutt_on(fossil, gaze(), &gaze(), 0), 40);
    let both = vec![jasmines_gaze(), iron_defender()];
    assert_eq!(jet_headbutt_on(mawile(), both.clone(), &both, 0), 10);
}

#[test]
fn repel_lets_the_opponent_choose_the_new_active() {
    let repel = print("MEG", "126");
    let mut s = trainer_base(3);
    s.players[0].hand = vec![repel];
    s.players[1].bench = vec![InPlay::new(froakie(), 0), InPlay::new(kangaskhan(), 0)];
    let mut game = Game::from_state(s.clone(), 1);
    play_trainer(&mut game, repel);
    // The opponent answers.
    assert_eq!(game.decision_player(), 1);
    let pick = |i| choose_slot(Side::Mine, Slot::Bench(i));
    assert_eq!(game.legal_actions(), vec![pick(0), pick(1)]);
    game.step(&pick(1)).unwrap();
    assert!(in_main(&game));
    let opp = &game.state.players[1];
    assert_eq!(opp.active.as_ref().unwrap().top_card(), kangaskhan());
    assert_eq!(opp.bench[1].top_card(), charmander());

    // No Benched Pokémon to switch in: it can't be played.
    s.players[1].bench = vec![];
    assert!(!can_play(&Game::from_state(s, 1), repel));
}

fn ogres_mask() -> CardId {
    print("TWM", "159")
}
fn teal_mask_ex() -> CardId {
    print("TWM", "25")
}
fn hearthflame_ex() -> CardId {
    print("TWM", "40")
}
fn wellspring_ex() -> CardId {
    print("TWM", "64")
}
fn teal_mask() -> CardId {
    print("TWM", "24")
}

#[test]
fn ogres_mask_swaps_an_ogerpon_ex_with_one_from_the_discard_pile() {
    let mut active = in_play(teal_mask_ex(), &[water()]);
    active.damage = 50;
    active.poisoned = true;
    active.tools = vec![print("TWM", "158")];
    active.turn_played = 2;
    let mut s = trainer_base(3);
    s.players[0].active = Some(active);
    s.players[0].bench = vec![
        InPlay::new(charmander(), 0),
        InPlay::new(wellspring_ex(), 0),
    ];
    s.players[0].hand = vec![ogres_mask()];
    // A non-ex Ogerpon in the discard pile is no option.
    s.players[0].discard = vec![hearthflame_ex(), teal_mask()];
    let mut game = Game::from_state(s.clone(), 1);
    play_trainer(&mut game, ogres_mask());
    assert_eq!(trainer_options(&game), (vec![hearthflame_ex()], false));
    game.step(&Action::ChooseCard(hearthflame_ex())).unwrap();
    // Only my Ogerpon ex in play: the Active and Bench 1 (not Charmander).
    assert_eq!(
        game.legal_actions(),
        vec![mine(Slot::Active), mine(Slot::Bench(1))]
    );
    game.step(&mine(Slot::Active)).unwrap();
    assert!(in_main(&game));
    let me = &game.state.players[0];
    let new = me.active.as_ref().unwrap();
    assert_eq!(new.cards, vec![hearthflame_ex()]);
    // Everything else stays on the new Pokémon.
    assert_eq!((new.damage, new.energy.clone()), (50, vec![water()]));
    assert!(new.poisoned);
    assert_eq!(new.tools, vec![print("TWM", "158")]);
    assert_eq!(new.turn_played, 2);
    assert!(me.discard.contains(&teal_mask_ex()));
    assert!(!me.discard.contains(&hearthflame_ex()));
    assert!(me.discard.contains(&ogres_mask()));

    // A Benched Ogerpon ex can be the one swapped out.
    let mut game = Game::from_state(s.clone(), 1);
    play_trainer(&mut game, ogres_mask());
    game.step(&Action::ChooseCard(hearthflame_ex())).unwrap();
    game.step(&mine(Slot::Bench(1))).unwrap();
    assert_eq!(game.state.players[0].bench[1].cards, vec![hearthflame_ex()]);
    assert!(game.state.players[0].discard.contains(&wellspring_ex()));

    // No Ogerpon ex in the discard pile, or none in play: it can't be played.
    let mut none = s.clone();
    none.players[0].discard = vec![teal_mask()];
    assert!(!can_play(&Game::from_state(none, 1), ogres_mask()));
    let mut none = s;
    none.players[0].active = Some(InPlay::new(teal_mask(), 0));
    none.players[0].bench = vec![InPlay::new(charmander(), 0)];
    assert!(!can_play(&Game::from_state(none, 1), ogres_mask()));
}

#[test]
fn happy_return_puts_a_benched_pokemon_and_its_cards_into_the_hand() {
    // Swoobat WHT 37 (Happy Return): a Benched Pokémon only, never the Active.
    let (wat, fire) = (water(), energy(EnergyType::Fire));
    let tool = print("TWM", "158");
    let mut s = trainer_base(3);
    s.players[0].active = Some(with_energy(print("WHT", "37"), &[EnergyType::Water]));
    let mut stack = InPlay::new(charmeleon(), 0);
    stack.cards = vec![charmander(), charmeleon()];
    stack.energy = vec![wat, fire];
    stack.tools = vec![tool];
    stack.damage = 30;
    s.players[0].bench = vec![stack, InPlay::new(froakie(), 0)];

    let mut game = Game::from_state(s.clone(), 1);
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(effect_prompt(&game.state).unwrap().kind, PromptKind::Heal);
    assert_eq!(
        game.legal_actions(),
        vec![mine(Slot::Bench(0)), mine(Slot::Bench(1))]
    );
    game.step(&mine(Slot::Bench(0))).unwrap();
    // The whole stack, the Energy and the Tool go to the hand; Swoobat stays.
    assert_eq!(game.state.turn, 4);
    let p = &game.state.players[0];
    let back = vec![charmander(), charmeleon(), wat, fire, tool];
    assert_eq!(sorted(p.hand.clone()), sorted(back));
    assert_eq!(p.bench.len(), 1);
    assert_eq!(p.bench[0].top_card(), froakie());
    assert_eq!(p.active.as_ref().unwrap().top_card(), print("WHT", "37"));
    assert_eq!(logged(&game, EventKind::ToHand).len(), 5);

    // An empty Bench: nothing to choose, nothing happens.
    s.players[0].bench.clear();
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(game.state.turn, 4);
    assert!(game.state.players[0].hand.is_empty());
}
