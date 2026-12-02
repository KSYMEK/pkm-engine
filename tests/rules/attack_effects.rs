//! Single-attack effects: Knock Out flags, extra Energy, shuffling the attacker into the deck.

use pkm_engine::actions::{Action, Side};
use pkm_engine::cards::EnergyType::{Lightning, Psychic, Water};
use pkm_engine::cards::{CardId, EnergyType};
use pkm_engine::effects::{PromptKind, attack_effect};
use pkm_engine::game::Game;
use pkm_engine::observe::effect_prompt;
use pkm_engine::replay::player_view;
use pkm_engine::state::{Decision, EventKind, GameResult, InPlay, Rotation, Slot, State};
use pkm_engine::testing::{energy, logged, options, print};

use crate::common::{
    cant_attack_marker, charmander, choose_slot, damage_on, dragapult, froakie, kangaskhan, latias,
    setup, sorted, water, with_energy,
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

fn moltres() -> CardId {
    print("PFL", "14")
}

fn ultra_ball() -> CardId {
    print("MEG", "131")
}

/// Lillie's Clefairy ex: Full Moon Rondo 20+.
fn clefairy() -> CardId {
    print("JTG", "56")
}

/// Slowpoke: Dangle Tail (no damage), Tackle (vanilla).
fn slowpoke() -> CardId {
    print("SCR", "57")
}

#[test]
fn fighting_wings_bonus_only_vs_ex() {
    let attacker = || with_energy(moltres(), &[EnergyType::Fire]);
    let mut game = Game::from_state(setup(attacker(), InPlay::new(dragapult(), 0)), 1);
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(damage_on(&game, 1, Slot::Active), 110);

    let mut game = Game::from_state(setup(attacker(), InPlay::new(munkidori(), 0)), 1);
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(damage_on(&game, 1, Slot::Active), 20);
}

#[test]
fn itchy_pollen_locks_items_next_turn_only() {
    let mut s = setup(InPlay::new(budew(), 0), InPlay::new(charmander(), 0));
    s.players[1].hand = vec![ultra_ball(), water(), water()];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(damage_on(&game, 1, Slot::Active), 10);
    assert_eq!((game.state.turn, game.state.current), (4, 1));
    assert!(
        !game
            .legal_actions()
            .contains(&Action::PlayTrainer(ultra_ball()))
    );

    game.step(&Action::EndTurn).unwrap();
    game.step(&Action::EndTurn).unwrap();
    assert_eq!((game.state.turn, game.state.current), (6, 1));
    assert!(
        game.legal_actions()
            .contains(&Action::PlayTrainer(ultra_ball()))
    );
    assert_eq!(logged(&game, EventKind::ItemLock), vec![(1, None, 4)]);
}

#[test]
fn tuck_tail_returns_cards_and_forces_promotion() {
    let attacker = with_energy(meowth(), &[EnergyType::Water; 3]);
    let mut s = setup(attacker, InPlay::new(charmander(), 0));
    s.players[0].bench.push(InPlay::new(froakie(), 0));
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(0)).unwrap();

    assert_eq!(damage_on(&game, 1, Slot::Active), 60);
    let mut hand = game.state.players[0].hand.clone();
    hand.sort();
    let mut expected = vec![meowth(), water(), water(), water()];
    expected.sort();
    assert_eq!(hand, expected);
    assert!(game.state.players[0].active.is_none());
    assert_eq!(game.decision_player(), 0);
    assert_eq!(
        game.legal_actions(),
        vec![choose_slot(Side::Mine, Slot::Bench(0))]
    );
    game.step(&choose_slot(Side::Mine, Slot::Bench(0))).unwrap();
    assert!(game.state.players[0].active.is_some());
    assert_eq!(game.state.turn, 4);
    // Public: the cards that went back to the hand, and the promoted Pokémon.
    let back: Vec<_> = logged(&game, EventKind::ToHand);
    let w = Some(water());
    assert_eq!(
        back,
        vec![(0, Some(meowth()), 0), (0, w, 0), (0, w, 0), (0, w, 0)]
    );
    assert_eq!(
        logged(&game, EventKind::Switch),
        vec![(0, Some(froakie()), 0)]
    );
}

#[test]
fn tuck_tail_without_bench_loses() {
    let attacker = with_energy(meowth(), &[EnergyType::Water; 3]);
    let mut game = Game::from_state(setup(attacker, InPlay::new(charmander(), 0)), 1);
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(game.result(), Some(GameResult::Win(1)));
}

#[test]
fn mind_bend_confuses() {
    let attacker = with_energy(munkidori(), &[EnergyType::Psychic, EnergyType::Water]);
    let mut defender = InPlay::new(charmander(), 0);
    defender.rotation = Some(Rotation::Asleep);
    let mut game = Game::from_state(setup(attacker, defender), 1);
    game.step(&Action::Attack(0)).unwrap();
    let d = game.state.players[1].active.as_ref().unwrap();
    assert_eq!(d.damage, 60);
    assert_eq!(d.rotation, Some(Rotation::Confused));
    // Special code 3 = Confused.
    let confused = vec![(1, Some(charmander()), 3)];
    assert_eq!(logged(&game, EventKind::Condition), confused);
}

#[test]
fn rapid_fire_combo_adds_fifty_per_heads() {
    let mut any_heads = false;
    for seed in 0..20 {
        let attacker = with_energy(kangaskhan(), &[EnergyType::Water; 3]);
        let mut game = Game::from_state(setup(attacker, InPlay::new(kangaskhan(), 0)), seed);
        game.step(&Action::Attack(0)).unwrap();
        let flips = logged(&game, EventKind::CoinFlip);
        let heads = flips.iter().filter(|f| f.2 == 1).count() as i16;
        assert_eq!(flips.last().unwrap().2, 0); // stops at the first tails
        assert_eq!(flips.len() as i16, heads + 1);
        assert_eq!(
            logged(&game, EventKind::Damage)[0],
            (1, Some(kangaskhan()), 200 + 50 * heads)
        );
        any_heads |= heads > 0;
    }
    assert!(any_heads);
}

#[test]
fn full_moon_rondo_counts_both_benches() {
    let attacker = with_energy(clefairy(), &[EnergyType::Psychic, EnergyType::Water]);
    let mut s = setup(attacker, InPlay::new(kangaskhan(), 0));
    s.players[0].bench = vec![InPlay::new(charmander(), 0), InPlay::new(charmander(), 0)];
    s.players[1].bench.push(InPlay::new(charmander(), 0));
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(0)).unwrap();
    // 20 + 3 × 20
    let hit = vec![(1, Some(kangaskhan()), 80)];
    assert_eq!(logged(&game, EventKind::Damage), hit);
}

#[test]
fn dangle_tail_takes_a_pokemon_from_the_discard() {
    let attacker = || with_energy(slowpoke(), &[EnergyType::Water]);
    let mut s = setup(attacker(), InPlay::new(charmander(), 0));
    s.players[0].discard = vec![charmander(), water()];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(0)).unwrap();
    // The discard pile is public: the Pokémon must be taken, no Done.
    assert_eq!(game.legal_actions(), vec![Action::ChooseCard(charmander())]);
    game.step(&Action::ChooseCard(charmander())).unwrap();
    assert!(game.state.players[0].hand.contains(&charmander()));
    let back = vec![(0, Some(charmander()), 0)];
    assert_eq!(logged(&game, EventKind::ToHand), back);
    assert!(logged(&game, EventKind::Damage).is_empty());
    assert_eq!(game.state.turn, 4);

    // No Pokémon in the discard: no decision, the turn ends, the hand is unchanged.
    let mut s = setup(attacker(), InPlay::new(charmander(), 0));
    s.players[0].discard = vec![water()];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(game.state.turn, 4);
    assert!(game.state.players[0].hand.is_empty());
}

/// Mew ex: Teleportation Burst 30, may switch this Pokémon with a Benched one.
fn mew() -> CardId {
    print("30C", "66")
}

/// Metagross: Bounce Back 60, the opponent chooses the new Active.
fn metagross() -> CardId {
    print("CRI", "61")
}

#[test]
fn eon_blade_blocks_the_next_turn_only() {
    let attacker = with_energy(latias(), &[EnergyType::Psychic; 3]);
    let mut game = Game::from_state(setup(attacker, InPlay::new(kangaskhan(), 0)), 1);
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(
        logged(&game, EventKind::Damage),
        vec![(1, Some(kangaskhan()), 200)]
    );
    assert_eq!(game.state.turn, 4);
    game.step(&Action::EndTurn).unwrap();
    assert_eq!(game.state.turn, 5);
    assert!(
        !game
            .legal_actions()
            .iter()
            .any(|a| matches!(a, Action::Attack(_)))
    );
    game.step(&Action::EndTurn).unwrap();
    game.step(&Action::EndTurn).unwrap();
    assert_eq!(game.state.turn, 7);
    assert!(game.legal_actions().contains(&Action::Attack(0)));
}

#[test]
fn eon_blade_marker_ends_on_the_bench() {
    let attacker = with_energy(latias(), &[EnergyType::Psychic; 3]);
    let mut s = setup(attacker, InPlay::new(kangaskhan(), 0));
    s.players[0].bench.push(InPlay::new(charmander(), 0));
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(0)).unwrap();
    game.step(&Action::EndTurn).unwrap();
    assert_eq!(game.state.turn, 5);
    assert_eq!(
        game.state.players[0].active.as_ref().unwrap().markers,
        vec![cant_attack_marker(5)]
    );
    game.step(&Action::Retreat { to: 0 }).unwrap();
    // Pay the retreat cost with the first offered energy.
    while !game.state.pending.is_empty() {
        let pay = game.legal_actions()[0].clone();
        game.step(&pay).unwrap();
    }
    assert_eq!(game.state.players[0].bench[0].top_card(), latias());
    assert!(game.state.players[0].bench[0].markers.is_empty());
}

#[test]
fn teleportation_burst_may_switch() {
    let make = |bench: bool| {
        let attacker = with_energy(mew(), &[EnergyType::Psychic]);
        let mut s = setup(attacker, InPlay::new(kangaskhan(), 0));
        if bench {
            s.players[0].bench.push(InPlay::new(slowpoke(), 0));
        }
        Game::from_state(s, 1)
    };
    let mut game = make(true);
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(
        game.legal_actions(),
        vec![choose_slot(Side::Mine, Slot::Bench(0)), Action::Done]
    );
    assert_eq!(
        effect_prompt(&game.state).unwrap().kind,
        PromptKind::SwitchMine
    );
    game.step(&choose_slot(Side::Mine, Slot::Bench(0))).unwrap();
    let me = &game.state.players[0];
    assert_eq!(me.active.as_ref().unwrap().top_card(), slowpoke());
    assert_eq!(me.bench[0].top_card(), mew());
    assert_eq!(
        logged(&game, EventKind::Damage),
        vec![(1, Some(kangaskhan()), 30)]
    );
    assert_eq!(game.state.turn, 4);

    let mut game = make(true);
    game.step(&Action::Attack(0)).unwrap();
    game.step(&Action::Done).unwrap();
    assert_eq!(
        game.state.players[0].active.as_ref().unwrap().top_card(),
        mew()
    );
    assert_eq!(game.state.turn, 4);

    let mut game = make(false);
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(game.state.turn, 4);
}

#[test]
fn bounce_back_lets_the_opponent_choose() {
    let attacker = with_energy(metagross(), &[EnergyType::Metal]);
    let mut s = setup(attacker, InPlay::new(kangaskhan(), 0));
    s.players[1].bench = vec![InPlay::new(froakie(), 0), InPlay::new(charmander(), 0)];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(game.decision_player(), 1);
    let mine = |i| choose_slot(Side::Mine, Slot::Bench(i));
    assert_eq!(game.legal_actions(), vec![mine(0), mine(1)]);
    assert_eq!(
        game.observe(1).decision[2],
        PromptKind::SwitchMine as i32 + 1
    );
    assert_eq!(
        (game.observe(1).global[2], game.observe(0).global[2]),
        (1.0, 0.0)
    );
    game.step(&mine(1)).unwrap();
    let opp = &game.state.players[1];
    assert_eq!(opp.active.as_ref().unwrap().top_card(), charmander());
    assert_eq!(opp.bench[1].damage, 60);
    assert_eq!(
        logged(&game, EventKind::Switch),
        vec![(1, Some(charmander()), 0)]
    );
    assert_eq!(game.state.turn, 4);
}

#[test]
fn bounce_back_does_nothing_without_bench_or_after_a_knockout() {
    let attacker = || with_energy(metagross(), &[EnergyType::Metal]);
    let mut game = Game::from_state(setup(attacker(), InPlay::new(kangaskhan(), 0)), 1);
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(game.state.turn, 4);

    let mut s = setup(attacker(), InPlay::new(froakie(), 0));
    s.players[1].bench.push(InPlay::new(charmander(), 0));
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(
        game.state.pending.last().unwrap().decision,
        Decision::PromoteActive
    );
}

#[test]
fn metallic_hammer_may_discard_three_metal() {
    let make = || {
        let attacker = with_energy(metagross(), &[EnergyType::Metal; 4]);
        Game::from_state(setup(attacker, InPlay::new(dragapult(), 0)), 1)
    };
    let mut game = make();
    game.step(&Action::Attack(1)).unwrap();
    assert_eq!(game.legal_actions(), vec![Action::Yes, Action::Done]);
    assert_eq!(
        effect_prompt(&game.state).unwrap().kind,
        PromptKind::UseAbility
    );
    game.step(&Action::Yes).unwrap();
    assert_eq!(
        logged(&game, EventKind::Damage),
        vec![(1, Some(dragapult()), 300)]
    );
    assert_eq!(game.state.players[0].discard.len(), 3);
    assert_eq!(
        game.state.players[0].active.as_ref().unwrap().energy.len(),
        1
    );
    assert_eq!(game.state.turn, 4);

    let mut game = make();
    game.step(&Action::Attack(1)).unwrap();
    let text = player_view(&game.state, 0).pending.unwrap();
    assert_eq!(text, "Metagross: use the optional effect of this attack?");
    game.step(&Action::Done).unwrap();
    assert_eq!(
        logged(&game, EventKind::Damage),
        vec![(1, Some(dragapult()), 150)]
    );
    assert!(game.state.players[0].discard.is_empty());
    assert_eq!(
        game.state.players[0].active.as_ref().unwrap().energy.len(),
        4
    );
}

/// Koraidon ex (Tera): Orichalcum Fang 50 (FC).
fn koraidon() -> CardId {
    print("ASC", "121")
}

fn koraidon_attacker(ko_by_attack: bool) -> State {
    let attacker = with_energy(koraidon(), &[EnergyType::Fighting, EnergyType::Water]);
    let mut s = setup(attacker, InPlay::new(charmander(), 0));
    s.players[1].bench = vec![InPlay::new(froakie(), 0)];
    s.ko_by_attack_last[0] = ko_by_attack;
    s
}

#[test]
fn orichalcum_fang_after_a_ko_by_attack_damage() {
    for (flag, expected) in [(true, 170), (false, 50)] {
        let mut game = Game::from_state(koraidon_attacker(flag), 1);
        game.step(&Action::Attack(0)).unwrap();
        assert_eq!(
            logged(&game, EventKind::Damage),
            vec![(1, Some(charmander()), expected)]
        );
    }
    // The same shape with another number (a template, not a literal entry).
    let text = "If any of your Pokémon were Knocked Out by damage from an attack during your opponent's last turn, this attack does 90 more damage.";
    assert!(attack_effect(text).is_some());
}

#[test]
fn ko_by_counters_is_not_ko_by_attack_damage() {
    // Phantom Dive puts the counters that knock out a Benched Pokémon.
    let attacker = with_energy(dragapult(), &[EnergyType::Fire, EnergyType::Psychic]);
    let mut s = setup(attacker, InPlay::new(dragapult(), 0));
    let mut weak = InPlay::new(froakie(), 0);
    weak.damage = 50;
    s.players[1].bench = vec![weak, InPlay::new(froakie(), 0)];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(1)).unwrap();
    for _ in 0..6 {
        game.step(&choose_slot(Side::Theirs, Slot::Bench(0)))
            .unwrap();
    }
    assert_eq!(game.state.turn, 4);
    assert_eq!(game.state.ko_last_turn, [false, true]);
    assert_eq!(game.state.ko_by_attack_last, [false, false]);
}

#[test]
fn ko_by_attack_damage_sets_the_flag_for_the_next_turn() {
    let mut weak = InPlay::new(froakie(), 0);
    weak.damage = 40;
    let attacker = with_energy(charmander(), &[EnergyType::Fire, EnergyType::Fire]);
    let mut s = setup(attacker, weak);
    s.players[1].bench = vec![InPlay::new(froakie(), 0)];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(0)).unwrap(); // Fire Claws 30 on 40 damage and 60 HP
    assert_eq!(game.state.ko_by_attack, [false, true]);
    game.step(&choose_slot(Side::Mine, Slot::Bench(0))).unwrap();
    assert_eq!(game.state.turn, 4);
    assert_eq!(game.state.ko_by_attack_last, [false, true]);
    assert_eq!(game.state.ko_by_attack, [false, false]);
    assert!(
        game.state
            .players
            .iter()
            .flat_map(|p| p.active.iter().chain(&p.bench))
            .all(|m| !m.hit_by_attack)
    );
}

/// Stage 1 MEGA ex Metal: Maximum Drilling [M, M, M] 200+ (2 extra Energy: 130 more).
fn mega_excadrill() -> CardId {
    print("PBL", "65")
}

/// Stage 1 ex Lightning: High-Voltage Press [L, L, C] 180+ (2 extra Energy: 100 more).
fn electivire() -> CardId {
    print("DRI", "69")
}

/// Basic Psychic: Psyspear [P, P, P] 120, with 2 extra Energy also 120 to a Benched Pokémon.
fn deoxys() -> CardId {
    print("CRI", "32")
}

/// Stage 1 Grass: Jumping Shot [C, C, C] 150, shuffles itself into the deck.
fn lokix() -> CardId {
    print("PFL", "10")
}

/// Basic Psychic: Float Up [P] 20, may shuffle itself into the deck.
fn drifloon() -> CardId {
    print("30C", "73")
}

/// Basic Psychic: Teleporter (Active only) shuffles itself into the deck.
fn abra() -> CardId {
    print("TWM", "80")
}

#[test]
fn extra_energy_attacks() {
    let metal = EnergyType::Metal;
    // Maximum Drilling: 3 Metal pay the cost, 5 are 2 extra.
    for (energy_count, want) in [(3, 200), (4, 200), (5, 330)] {
        let attacker = with_energy(mega_excadrill(), &vec![metal; energy_count]);
        let mut game = Game::from_state(setup(attacker, InPlay::new(kangaskhan(), 0)), 1);
        game.step(&Action::Attack(1)).unwrap();
        assert_eq!(
            logged(&game, EventKind::Damage),
            vec![(1, Some(kangaskhan()), want)],
            "{energy_count} Energy"
        );
    }
    // High-Voltage Press: [L, L, C] plus 2 extra of any kind.
    let power = [Lightning, Lightning, Water, Water, Water];
    for (energy, want) in [(&power[..3], 180), (&power[..4], 180), (&power[..], 280)] {
        let attacker = with_energy(electivire(), energy);
        let mut game = Game::from_state(setup(attacker, InPlay::new(kangaskhan(), 0)), 1);
        game.step(&Action::Attack(1)).unwrap();
        assert_eq!(
            damage_on(&game, 1, Slot::Active),
            want,
            "{} Energy",
            energy.len()
        );
    }

    // Psyspear: without the extra Energy no Bench damage and no choice.
    let mut s = setup(
        with_energy(deoxys(), &[Psychic; 3]),
        InPlay::new(kangaskhan(), 0),
    );
    s.players[1].bench = vec![InPlay::new(kangaskhan(), 0)];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(game.state.turn, 4);
    assert_eq!(damage_on(&game, 1, Slot::Bench(0)), 0);
    assert_eq!(damage_on(&game, 1, Slot::Active), 120);

    // With them: 120 more to one Benched Pokémon, which I pick; no Weakness for the Bench.
    let mut s = setup(
        with_energy(deoxys(), &[Psychic; 5]),
        InPlay::new(kangaskhan(), 0),
    );
    s.players[1].bench = vec![InPlay::new(kangaskhan(), 0), InPlay::new(charmander(), 0)];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(game.decision_player(), 0);
    assert_eq!(
        game.legal_actions(),
        vec![
            choose_slot(Side::Theirs, Slot::Bench(0)),
            choose_slot(Side::Theirs, Slot::Bench(1))
        ]
    );
    game.step(&choose_slot(Side::Theirs, Slot::Bench(0)))
        .unwrap();
    assert_eq!(damage_on(&game, 1, Slot::Active), 120);
    assert_eq!(damage_on(&game, 1, Slot::Bench(0)), 120);
    assert_eq!(game.state.turn, 4);
}

#[test]
fn shuffle_this_into_the_deck() {
    // Jumping Shot: the damage, then this Pokémon and its Energy go into the deck.
    let mut s = setup(
        with_energy(lokix(), &[Water; 3]),
        InPlay::new(kangaskhan(), 0),
    );
    s.players[0].bench = vec![InPlay::new(froakie(), 0)];
    let mut game = Game::from_state(s.clone(), 1);
    game.step(&Action::Attack(1)).unwrap();
    assert_eq!(damage_on(&game, 1, Slot::Active), 150);
    assert!(game.state.players[0].active.is_none());
    // The Pokémon and 3 Energy were added to the 10 cards.
    assert_eq!(game.state.players[0].deck.len(), 14);
    assert!(game.state.players[0].deck.contains(&lokix()));
    assert_eq!(logged(&game, EventKind::Shuffle), vec![(0, None, 0)]);
    assert_eq!(
        game.state.pending.last().unwrap().decision,
        Decision::PromoteActive
    );
    assert_eq!(game.decision_player(), 0);
    assert_eq!(
        game.legal_actions(),
        vec![choose_slot(Side::Mine, Slot::Bench(0))]
    );
    game.step(&choose_slot(Side::Mine, Slot::Bench(0))).unwrap();
    assert_eq!(game.state.turn, 4);
    // No Pokémon left in play: I lose, like Tuck Tail.
    s.players[0].bench.clear();
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(1)).unwrap();
    assert_eq!(game.state.result, Some(GameResult::Win(1)));

    // Float Up: a choice. Yes shuffles it in; Done keeps it.
    let mut s = setup(
        with_energy(drifloon(), &[Psychic]),
        InPlay::new(kangaskhan(), 0),
    );
    s.players[0].bench = vec![InPlay::new(froakie(), 0)];
    let mut game = Game::from_state(s.clone(), 1);
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(damage_on(&game, 1, Slot::Active), 20);
    assert_eq!(game.legal_actions(), vec![Action::Yes, Action::Done]);
    game.step(&Action::Yes).unwrap();
    assert!(game.state.players[0].active.is_none());
    assert_eq!(game.state.players[0].deck.len(), 12);
    assert_eq!(game.decision_player(), 0);
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(0)).unwrap();
    game.step(&Action::Done).unwrap();
    assert_eq!(
        game.state.players[0].active.as_ref().unwrap().top_card(),
        drifloon()
    );
    assert_eq!(game.state.turn, 4);
    assert!(logged(&game, EventKind::Shuffle).is_empty());

    // Teleporter: only from the Active Spot.
    let teleporter = |slot| Action::UseAbility { slot, index: 0 };
    let mut s = setup(InPlay::new(abra(), 0), InPlay::new(froakie(), 0));
    s.players[0].bench = vec![InPlay::new(charmander(), 0)];
    let mut game = Game::from_state(s.clone(), 1);
    assert!(game.legal_actions().contains(&teleporter(Slot::Active)));
    game.step(&teleporter(Slot::Active)).unwrap();
    assert!(game.state.players[0].active.is_none());
    assert_eq!(game.state.players[0].deck.len(), 11);
    assert_eq!(
        game.legal_actions(),
        vec![choose_slot(Side::Mine, Slot::Bench(0))]
    );
    s.players[0].active = Some(InPlay::new(charmander(), 0));
    s.players[0].bench = vec![InPlay::new(abra(), 0)];
    let game = Game::from_state(s, 1);
    assert!(!game.legal_actions().contains(&teleporter(Slot::Bench(0))));
}

/// Shaymin POR 3, Send Flowers: any Energy card from the deck onto 1 Benched Grass Pokémon, then
/// a shuffle; without a Benched Grass Pokémon there is no search.
#[test]
fn send_flowers_attaches_an_energy_to_a_benched_grass_pokemon() {
    let shaymin = print("POR", "3");
    let (grass, mist) = (energy(EnergyType::Grass), print("TEF", "161"));
    let make = |bench: Vec<InPlay>| {
        let attacker = with_energy(shaymin, &[EnergyType::Grass]);
        let mut s = setup(attacker, InPlay::new(kangaskhan(), 0));
        s.players[0].bench = bench;
        s.players[0].deck = vec![grass, mist, charmander()];
        Game::from_state(s, 1)
    };
    let mut game = make(vec![InPlay::new(charmander(), 0), InPlay::new(shaymin, 0)]);
    game.step(&Action::Attack(0)).unwrap();
    // Basic or Special; a deck search may find nothing.
    assert_eq!(options(&game), (vec![grass, mist], true));
    game.step(&Action::ChooseCard(mist)).unwrap();
    let grass_bench = choose_slot(Side::Mine, Slot::Bench(1));
    assert_eq!(game.legal_actions(), vec![grass_bench.clone()]);
    game.step(&grass_bench).unwrap();
    assert_eq!(game.state.players[0].bench[1].energy, vec![mist]);
    assert_eq!(logged(&game, EventKind::Attach), vec![(0, Some(mist), 0)]);
    assert_eq!(logged(&game, EventKind::Shuffle), vec![(0, None, 0)]);
    assert_eq!(game.state.players[0].deck.len(), 2);
    assert_eq!(game.state.turn, 4);

    let mut game = make(vec![InPlay::new(charmander(), 0)]);
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(game.state.players[0].deck.len(), 3);
    assert!(logged(&game, EventKind::Shuffle).is_empty());
    assert_eq!(game.state.turn, 4);
}

#[test]
fn aroma_shot_recovers_this() {
    // Arboliva ex DRI 23 Aroma Shot (160): after the damage it recovers from every condition.
    let mut attacker = with_energy(print("DRI", "23"), &[Water; 3]);
    attacker.poisoned = true;
    attacker.burned = true;
    let mut s = setup(attacker, InPlay::new(kangaskhan(), 0));
    s.players[1].bench = vec![InPlay::new(froakie(), 0)];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(1)).unwrap();
    assert_eq!(damage_on(&game, 1, Slot::Active), 160);
    let me = game.state.players[0].active.as_ref().unwrap();
    assert!(!me.poisoned && !me.burned && me.rotation.is_none());
    // Not even Burn's coin flip happens at the Checkup.
    assert!(logged(&game, EventKind::CoinFlip).is_empty());
}

#[test]
fn colorful_catch_finds_different_energy_types() {
    use pkm_engine::cards::EnergyType::Fire;
    // Eevee SFA 50 Colorful Catch (index 0, [C]): up to 3 Basic Energy of different types.
    let mut s = setup(
        with_energy(print("SFA", "50"), &[Water]),
        InPlay::new(charmander(), 0),
    );
    let (fire, lightning, water, psychic) = (
        energy(Fire),
        energy(Lightning),
        energy(Water),
        energy(Psychic),
    );
    s.players[0].deck = vec![fire, fire, water, water, lightning, psychic, charmander()];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(0)).unwrap();
    // Basic Energy cards only, one of each type.
    assert_eq!(
        options(&game),
        (sorted(vec![fire, lightning, water, psychic]), true)
    );
    game.step(&Action::ChooseCard(fire)).unwrap();
    // Fire is taken: the other Fire card is not offered again.
    assert_eq!(
        options(&game),
        (sorted(vec![lightning, water, psychic]), true)
    );
    game.step(&Action::ChooseCard(psychic)).unwrap();
    game.step(&Action::Done).unwrap();
    let me = &game.state.players[0];
    assert_eq!(me.hand, vec![fire, psychic]);
    assert_eq!(me.deck.len(), 5);
    assert_eq!(logged(&game, EventKind::Reveal).len(), 2);
    assert_eq!(logged(&game, EventKind::Shuffle).len(), 1);
    assert_eq!((game.state.turn, game.state.current), (4, 1));
}
