//! Single-attack effects: Knock Out flags, extra Energy, shuffling the attacker into the deck.

use pkm_engine::actions::{Action, Side};
use pkm_engine::cards::EnergyType::{Fire, Lightning, Metal, Psychic, Water};
use pkm_engine::cards::{CardId, EnergyType};
use pkm_engine::effects::{PromptKind, attack_effect};
use pkm_engine::game::Game;
use pkm_engine::observe::effect_prompt;
use pkm_engine::replay::player_view;
use pkm_engine::state::{Decision, EventKind, GameResult, InPlay, Rotation, Slot, State};
use pkm_engine::testing::{blank_state, energy, in_play, logged, options, print};

use crate::common::{
    cant_attack_marker, charmander, choose_slot, damage_on, dragapult, evolved, froakie, hits,
    kangaskhan, latias, mine, setup, sorted, theirs, water, with_energy,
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
fn bounce_back_does_nothing_without_bench_and_moves_a_knocked_out_active() {
    let attacker = || with_energy(metagross(), &[EnergyType::Metal]);
    let mut game = Game::from_state(setup(attacker(), InPlay::new(kangaskhan(), 0)), 1);
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(game.state.turn, 4);

    // The Knocked Out Froakie is switched out too: its owner picks the new Active during the
    // attack, then Froakie is Knocked Out on the Bench, with no promotion
    // (https://compendium.pokegym.net/ruling/2400/).
    let mut s = setup(attacker(), InPlay::new(froakie(), 0));
    s.players[1].bench.push(InPlay::new(charmander(), 0));
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(
        game.state.pending.last().unwrap().decision,
        Decision::Effect
    );
    game.step(&choose_slot(Side::Mine, Slot::Bench(0))).unwrap();
    let opp = &game.state.players[1];
    assert_eq!(opp.active.as_ref().unwrap().top_card(), charmander());
    assert!(opp.bench.is_empty());
    assert_eq!(game.state.players[0].prizes.len(), 5);
    assert_eq!(game.state.turn, 4);
}

#[test]
fn metallic_hammer_counts_metal_energy_units() {
    // Neo Upper Energy TEF 162: every type, 2 units on a Stage 2 Pokémon such as Metagross.
    let neo_upper = print("TEF", "162");
    let hammer = |attached: &[CardId]| {
        let attacker = in_play(metagross(), attached);
        let mut game = Game::from_state(setup(attacker, InPlay::new(dragapult(), 0)), 1);
        game.step(&Action::Attack(1)).unwrap();
        assert_eq!(game.legal_actions(), vec![Action::Yes, Action::Done]);
        game.step(&Action::Yes).unwrap();
        assert_eq!(
            logged(&game, EventKind::Damage),
            vec![(1, Some(dragapult()), 300)]
        );
        game.state.players[0].clone()
    };
    // Two cards, 4 Metal units: offered, and both cards pay the 3.
    let me = hammer(&[neo_upper, neo_upper]);
    assert!(me.active.unwrap().energy.is_empty());
    assert_eq!(me.discard, vec![neo_upper, neo_upper]);
    // Neo Upper (2 units) and one Metal (1) reach 3: the other Metal stays.
    let me = hammer(&[neo_upper, energy(Metal), energy(Metal)]);
    assert_eq!(me.active.unwrap().energy, vec![energy(Metal)]);
    assert_eq!(me.discard, vec![neo_upper, energy(Metal)]);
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

    // Team Rocket's Energy goes only onto a Team Rocket's Pokémon: Shaymin does not offer it.
    let mut game = make(vec![InPlay::new(shaymin, 0)]);
    game.state.players[0].deck = vec![grass, print("DRI", "182")];
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(options(&game), (vec![grass], true));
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

fn meg_abra() -> CardId {
    print("MEG", "54")
}
fn meg_kadabra() -> CardId {
    print("MEG", "55")
}
fn meg_alakazam() -> CardId {
    print("MEG", "56")
}

#[test]
fn mystical_return_shuffles_a_chosen_benched_pokemon_into_their_deck() {
    use pkm_engine::effects::MarkerKind;
    use pkm_engine::state::Marker;
    use pkm_engine::testing::coin_seed;
    // Sylveon SFA 22 Mystical Return (index 0, [P]): flip a coin; heads: 1 of their Benched
    // Pokémon and all attached cards go into their deck.
    let fire = energy(EnergyType::Fire);
    let mut s = setup(
        with_energy(print("SFA", "22"), &[Psychic]),
        InPlay::new(charmander(), 0),
    );
    let tooled = {
        let mut m = evolved(&[meg_abra(), meg_kadabra()], &[water(), fire]);
        m.damage = 20;
        m
    };
    s.players[1].bench = vec![InPlay::new(froakie(), 0), tooled];
    let deck = s.players[1].deck.len();
    let go = |s: &State, heads: bool| {
        let seed = coin_seed(s, &Action::Attack(0), heads);
        let mut game = Game::from_state(s.clone(), seed);
        game.step(&Action::Attack(0)).unwrap();
        game
    };
    // Tails: nothing is asked.
    let game = go(&s, false);
    assert_eq!(game.state.players[1].bench.len(), 2);
    assert_eq!((game.state.turn, game.state.current), (4, 1));
    // Heads: any Benched Pokémon; its whole stack and Energy go into the deck, which is shuffled.
    let mut game = go(&s, true);
    assert_eq!(
        game.legal_actions(),
        vec![theirs(Slot::Bench(0)), theirs(Slot::Bench(1))]
    );
    game.step(&theirs(Slot::Bench(1))).unwrap();
    let opp = &game.state.players[1];
    assert_eq!(opp.bench.len(), 1);
    // They drew a card for their turn: the deck and the hand hold the 4 cards together.
    let held: Vec<CardId> = opp.deck.iter().chain(&opp.hand).copied().collect();
    assert_eq!(held.len(), deck + 4);
    for c in [meg_abra(), meg_kadabra(), fire] {
        assert!(held.contains(&c));
    }
    assert_eq!(logged(&game, EventKind::Shuffle).len(), 1);
    assert_eq!((game.state.turn, game.state.current), (4, 1));
    // An effect shield keeps a Benched Pokémon out of the choice; with no other, nothing is asked.
    let mut shielded = s.clone();
    let protect = Marker {
        kind: MarkerKind::PreventEffects,
        turn: 3,
    };
    shielded.players[1].bench[0].markers.push(protect);
    let game = go(&shielded, true);
    assert_eq!(game.legal_actions(), vec![theirs(Slot::Bench(1))]);
    shielded.players[1].bench[1].markers.push(protect);
    let game = go(&shielded, true);
    assert_eq!(game.state.players[1].bench.len(), 2);
    assert_eq!((game.state.turn, game.state.current), (4, 1));
    // No Benched Pokémon: nothing is asked either.
    s.players[1].bench.clear();
    assert_eq!(go(&s, true).state.turn, 4);
}

#[test]
fn amazez_devolves_each_evolved_pokemon_of_theirs() {
    use pkm_engine::effects::MarkerKind;
    use pkm_engine::state::Marker;
    // Espeon ex PRE 34 Amazez (index 1, [G, P, D]): each of their evolved Pokémon loses its
    // highest Stage card into their deck (shuffled); damage stays, conditions end, too much
    // damage Knocks it Out.
    let attacker = || {
        with_energy(
            print("PRE", "34"),
            &[EnergyType::Grass, Psychic, EnergyType::Darkness],
        )
    };
    let mut active = evolved(&[meg_abra(), meg_kadabra(), meg_alakazam()], &[water()]);
    active.damage = 40;
    active.poisoned = true;
    let mut doomed = evolved(&[meg_abra(), meg_kadabra()], &[]);
    doomed.damage = 60;
    let mut s = setup(attacker(), active);
    s.players[1].bench = vec![doomed, InPlay::new(charmander(), 0)];
    let deck = s.players[1].deck.len();
    let mut game = Game::from_state(s.clone(), 1);
    game.step(&Action::Attack(1)).unwrap();
    let opp = &game.state.players[1];
    let now = opp.active.as_ref().unwrap();
    assert_eq!(now.cards, vec![meg_abra(), meg_kadabra()]);
    assert_eq!((now.damage, now.poisoned, now.energy.len()), (40, false, 1));
    // Abra has 50 HP: 60 damage Knocks it Out; the Basic Charmander is left alone.
    assert_eq!(opp.bench.len(), 1);
    assert_eq!(opp.bench[0].top_card(), charmander());
    assert_eq!(opp.discard, vec![meg_abra()]);
    // Alakazam and Kadabra went into the deck; Abra is in the discard pile.
    let held: Vec<CardId> = opp.deck.iter().chain(&opp.hand).copied().collect();
    assert_eq!(held.len(), deck + 2);
    assert!(held.contains(&meg_alakazam()) && held.contains(&meg_kadabra()));
    assert_eq!(logged(&game, EventKind::Shuffle).len(), 1);
    assert_eq!(game.state.players[0].prizes.len(), 5);
    // An effect shield on a Pokémon keeps its stack as it is.
    s.players[1].bench[0].markers.push(Marker {
        kind: MarkerKind::PreventEffects,
        turn: 3,
    });
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(1)).unwrap();
    let opp = &game.state.players[1];
    assert_eq!(opp.bench[0].cards, vec![meg_abra(), meg_kadabra()]);
    assert_eq!(opp.active.as_ref().unwrap().cards.len(), 2);
    // Nothing evolved: no shuffle.
    let mut s = setup(attacker(), InPlay::new(charmander(), 0));
    s.players[1].bench = vec![InPlay::new(froakie(), 0)];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(1)).unwrap();
    assert!(logged(&game, EventKind::Shuffle).is_empty());
}

#[test]
fn quick_sign_can_attack_on_the_first_turn_of_the_player_who_goes_first() {
    // Volbeat TWM 9 Quick Sign (index 0, [C]): usable in the first turn; Coordinated Strike
    // (index 1) is not. Up to 2 Basic Pokémon from the deck onto the Bench, then a shuffle.
    let volbeat = || with_energy(print("TWM", "9"), &[EnergyType::Grass; 2]);
    let mut s = setup(volbeat(), InPlay::new(charmander(), 0));
    s.turn = 1;
    s.first_player = 0;
    s.players[0].deck = vec![water(), froakie(), charmander(), water(), froakie()];
    let game = Game::from_state(s.clone(), 1);
    assert!(game.legal_actions().contains(&Action::Attack(0)));
    assert!(!game.legal_actions().contains(&Action::Attack(1)));
    let blockers = game.attack_blockers(0);
    assert_eq!(blockers[0], ("Quick Sign".to_string(), None));
    assert!(blockers[1].1.as_deref().unwrap().contains("first turn"));
    let mut game = game;
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(
        options(&game),
        (sorted(vec![froakie(), charmander()]), true)
    );
    game.step(&Action::ChooseCard(froakie())).unwrap();
    game.step(&Action::ChooseCard(charmander())).unwrap();
    let me = &game.state.players[0];
    assert_eq!(me.bench.len(), 2);
    assert_eq!(me.deck.len(), 3);
    assert_eq!(logged(&game, EventKind::Shuffle).len(), 1);
    assert_eq!((game.state.turn, game.state.current), (2, 1));
    // Not in the first turn: both attacks are legal as usual.
    s.turn = 3;
    let game = Game::from_state(s, 1);
    assert!(game.legal_actions().contains(&Action::Attack(1)));
}

#[test]
fn kaleidowaltz_attaches_two_basic_energy_per_heads() {
    // Mega Audino ex ASC 172 Kaleidowaltz (index 0, [C]): flip 3 coins; for each heads, up to 2
    // Basic Energy from the deck onto your Pokémon in any way; shuffle.
    let (fire, grass) = (energy(EnergyType::Fire), energy(EnergyType::Grass));
    let mut s = setup(
        with_energy(print("ASC", "172"), &[Water]),
        InPlay::new(charmander(), 0),
    );
    s.players[0].bench = vec![InPlay::new(froakie(), 0)];
    s.players[0].deck = vec![fire, fire, fire, fire, fire, grass, charmander()];
    let flips = |seed: u64| {
        let mut game = Game::from_state(s.clone(), seed);
        game.step(&Action::Attack(0)).unwrap();
        game
    };
    let heads = |game: &Game| {
        logged(game, EventKind::CoinFlip)
            .iter()
            .filter(|c| c.2 == 1)
            .count()
    };
    let seed_of = |want: usize| (0..512).find(|&seed| heads(&flips(seed)) == want).unwrap();
    let mut game = flips(seed_of(1));
    // 1 heads: up to 2 cards, Energy only, each to any of my Pokémon; `Done` any time.
    assert_eq!(options(&game), (sorted(vec![fire, grass]), true));
    game.step(&Action::ChooseCard(grass)).unwrap();
    game.step(&mine(Slot::Bench(0))).unwrap();
    game.step(&Action::ChooseCard(fire)).unwrap();
    game.step(&mine(Slot::Active)).unwrap();
    // Two attached: the search is over.
    assert_eq!(logged(&game, EventKind::Shuffle).len(), 1);
    let me = &game.state.players[0];
    assert_eq!(me.bench[0].energy, vec![grass]);
    assert_eq!(me.active.as_ref().unwrap().energy, vec![water(), fire]);
    assert_eq!((game.state.turn, game.state.current), (4, 1));
    // 3 heads: 6 cards possible; `Done` ends early.
    let mut game = flips(seed_of(3));
    for _ in 0..4 {
        game.step(&Action::ChooseCard(fire)).unwrap();
        game.step(&mine(Slot::Active)).unwrap();
    }
    assert!(options(&game).1);
    game.step(&Action::Done).unwrap();
    assert_eq!(
        game.state.players[0].active.as_ref().unwrap().energy.len(),
        5
    );
    assert_eq!((game.state.turn, game.state.current), (4, 1));
    // 0 heads: nothing is asked.
    let game = flips(seed_of(0));
    assert_eq!((game.state.turn, game.state.current), (4, 1));
    assert_eq!(game.state.players[0].deck.len(), 7);
}

#[test]
fn overflowing_wishes_attaches_a_psychic_energy_to_each_benched_pokemon() {
    // Mega Gardevoir ex MEG 60 Overflowing Wishes (index 0, [P]): for each Benched Pokémon, a
    // Basic Psychic Energy from the deck onto it; shuffle. The deck is hidden: `Done` always.
    let psychic = energy(Psychic);
    let mut s = setup(
        with_energy(print("MEG", "60"), &[Psychic]),
        InPlay::new(charmander(), 0),
    );
    s.players[0].bench = vec![InPlay::new(froakie(), 0), InPlay::new(charmander(), 0)];
    s.players[0].deck = vec![psychic, psychic, psychic, water(), charmander()];
    let mut game = Game::from_state(s.clone(), 1);
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(options(&game), (vec![psychic], true));
    game.step(&Action::ChooseCard(psychic)).unwrap();
    game.step(&Action::ChooseCard(psychic)).unwrap();
    let me = &game.state.players[0];
    assert_eq!(me.bench[0].energy, vec![psychic]);
    assert_eq!(me.bench[1].energy, vec![psychic]);
    assert_eq!(me.active.as_ref().unwrap().energy.len(), 1);
    assert_eq!(me.deck.len(), 3);
    assert_eq!(logged(&game, EventKind::Shuffle).len(), 1);
    assert_eq!((game.state.turn, game.state.current), (4, 1));
    // `Done` skips only the first Benched Pokémon; the second still gets one, then one shuffle.
    let mut game = Game::from_state(s.clone(), 1);
    game.step(&Action::Attack(0)).unwrap();
    game.step(&Action::Done).unwrap();
    assert_eq!(options(&game), (vec![psychic], true));
    game.step(&Action::ChooseCard(psychic)).unwrap();
    let me = &game.state.players[0];
    assert!(me.bench[0].energy.is_empty());
    assert_eq!(me.bench[1].energy, vec![psychic]);
    assert_eq!(me.deck.len(), 4);
    assert_eq!(logged(&game, EventKind::Shuffle).len(), 1);
    assert_eq!((game.state.turn, game.state.current), (4, 1));
    // The other print has the same text. No Bench: nothing happens, no shuffle.
    s.players[0].bench.clear();
    s.players[0].active = Some(with_energy(print("ASC", "89"), &[Psychic]));
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(0)).unwrap();
    assert!(logged(&game, EventKind::Shuffle).is_empty());
    assert_eq!((game.state.turn, game.state.current), (4, 1));
}

#[test]
fn tail_generator_attaches_up_to_the_energy_on_their_pokemon() {
    // Dedenne POR 29 Tail Generator (index 0, [L]): Basic Lightning Energy from the discard pile,
    // up to the number of Energy (units) attached to all of their Pokémon, onto my Lightning
    // Pokémon in any way.
    let lightning = energy(Lightning);
    let dedenne = print("POR", "29");
    let mut s = setup(
        with_energy(dedenne, &[Lightning]),
        with_energy(charmander(), &[Water, Water]),
    );
    s.players[1].bench = vec![with_energy(froakie(), &[Water])];
    s.players[0].bench = vec![InPlay::new(dedenne, 0), InPlay::new(froakie(), 0)];
    s.players[0].discard = vec![lightning; 4];
    s.players[0].discard.push(water());
    let mut game = Game::from_state(s.clone(), 1);
    game.step(&Action::Attack(0)).unwrap();
    // 3 Energy on their side: up to 3 Lightning cards; only Basic Lightning is offered.
    assert_eq!(options(&game), (vec![lightning], true));
    game.step(&Action::ChooseCard(lightning)).unwrap();
    // Only my Lightning Pokémon (the Active and the Benched Dedenne) can get it.
    assert_eq!(
        game.legal_actions(),
        vec![mine(Slot::Active), mine(Slot::Bench(0))]
    );
    game.step(&mine(Slot::Bench(0))).unwrap();
    game.step(&Action::ChooseCard(lightning)).unwrap();
    game.step(&mine(Slot::Active)).unwrap();
    game.step(&Action::ChooseCard(lightning)).unwrap();
    game.step(&mine(Slot::Active)).unwrap();
    // 3 attached: the attack is over.
    let me = &game.state.players[0];
    assert_eq!(me.bench[0].energy, vec![lightning]);
    assert_eq!(me.active.as_ref().unwrap().energy.len(), 3);
    assert_eq!(me.discard, vec![lightning, water()]);
    assert_eq!((game.state.turn, game.state.current), (4, 1));
    // `Done` any time.
    let mut game = Game::from_state(s.clone(), 1);
    game.step(&Action::Attack(0)).unwrap();
    game.step(&Action::Done).unwrap();
    assert_eq!(game.state.players[0].discard.len(), 5);
    assert_eq!((game.state.turn, game.state.current), (4, 1));
    // They have no Energy: nothing is asked.
    s.players[1].active.as_mut().unwrap().energy.clear();
    s.players[1].bench[0].energy.clear();
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!((game.state.turn, game.state.current), (4, 1));
}

/// Mega Greninja ex CRI 22: Ninja Spinner 120+ for [W, W].
fn greninja() -> CardId {
    print("CRI", "22")
}

#[test]
fn ninja_spinner_returns_water_for_eighty() {
    // Its cost needs a Water Energy attached, so the question always has one to take.
    let fire = energy(EnergyType::Fire);
    let attacker = with_energy(greninja(), &[Water, Water, EnergyType::Fire]);
    let s = setup(attacker, InPlay::new(kangaskhan(), 0));
    // Yes: a Water Energy (never the Fire one) goes to the hand, and the attack does 80 more.
    let mut game = Game::from_state(s.clone(), 1);
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(game.legal_actions(), vec![Action::Yes, Action::Done]);
    game.step(&Action::Yes).unwrap();
    assert_eq!(game.legal_actions(), vec![Action::ChooseCard(water())]);
    game.step(&Action::ChooseCard(water())).unwrap();
    assert_eq!(damage_on(&game, 1, Slot::Active), 200);
    let me = &game.state.players[0];
    assert_eq!(me.hand, vec![water()]);
    assert_eq!(me.active.as_ref().unwrap().energy, vec![water(), fire]);
    // Done: 120, and the Energy stays.
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(0)).unwrap();
    game.step(&Action::Done).unwrap();
    assert_eq!(damage_on(&game, 1, Slot::Active), 120);
    assert!(game.state.players[0].hand.is_empty());
}

/// Beedrill ex CRI 3: Rumbling Bees 110× for [G].
fn beedrill() -> CardId {
    print("CRI", "3")
}

/// Mega Eelektross ex ASC 61: Split Bomb, Disaster Shock 190 for [L, L, L]; 350 HP.
fn eelektross() -> CardId {
    print("ASC", "61")
}

#[test]
fn beedrill_ex_counts_beedrill_names() {
    // No plain Beedrill is legal: 3 Beedrill ex of mine count; Kakuna and their Beedrill ex don't.
    let attacker = with_energy(beedrill(), &[EnergyType::Grass]);
    let mut s = setup(attacker, InPlay::new(eelektross(), 0));
    let kakuna = InPlay::new(print("CRI", "2"), 0);
    let bee = InPlay::new(beedrill(), 0);
    s.players[0].bench = vec![bee.clone(), kakuna, bee.clone()];
    s.players[1].bench = vec![bee];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(damage_on(&game, 1, Slot::Active), 330);
}

/// Giratina DLR 45: Chaos Crawler 120 for [P, P, C], Retreat Cost 3.
fn giratina() -> InPlay {
    with_energy(print("DLR", "45"), &[Psychic; 3])
}

#[test]
fn chaos_crawler_blocks_next_turn() {
    let forbidden = Some("this attack's text forbids using it now".to_string());
    let crawler = |game: &Game, p: usize| {
        let blockers = game.attack_blockers(p);
        assert_eq!(blockers[0].0, "Chaos Crawler");
        blockers[0].1.clone()
    };
    let mut s = setup(giratina(), giratina());
    s.players[0].bench = vec![giratina()];
    let mut game = Game::from_state(s, 1);
    // Turn 3: 120 to their Giratina.
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(damage_on(&game, 1, Slot::Active), 120);
    // Turn 4: my Chaos Crawler doesn't stop theirs, and theirs does nothing to my Giratina.
    assert_eq!(game.state.turn, 4);
    assert_eq!(crawler(&game, 1), None);
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(damage_on(&game, 0, Slot::Active), 0);
    // Turn 5: neither this Giratina nor the other one can use it.
    assert_eq!(game.state.turn, 5);
    assert_eq!(crawler(&game, 0), forbidden);
    assert!(!game.legal_actions().contains(&Action::Attack(0)));
    game.step(&Action::Retreat { to: 0 }).unwrap();
    while !game.state.pending.is_empty() {
        let pay = game.legal_actions()[0].clone();
        game.step(&pay).unwrap();
    }
    assert_eq!(
        game.state.players[0].active.as_ref().unwrap().energy.len(),
        3
    );
    assert_eq!(crawler(&game, 0), forbidden);
    assert!(!game.legal_actions().contains(&Action::Attack(0)));
    game.step(&Action::EndTurn).unwrap();
    // Turn 6: they used it in turn 4.
    assert_eq!(crawler(&game, 1), forbidden);
    game.step(&Action::EndTurn).unwrap();
    // Turn 7: I did not use it in turn 5, so it is back.
    assert_eq!(game.state.turn, 7);
    assert_eq!(crawler(&game, 0), None);
    assert!(game.legal_actions().contains(&Action::Attack(0)));
}

#[test]
fn mega_eelektross_may_paralyze() {
    // Its cost (L, L, L) needs 2 Lightning Energy cards, so the question can always be paid.
    let lightning = energy(Lightning);
    let attacker = with_energy(eelektross(), &[Lightning; 3]);
    let s = setup(attacker, InPlay::new(kangaskhan(), 0));
    // After the damage, Yes discards 2 Lightning Energy and Paralyzes their Active.
    let mut game = Game::from_state(s.clone(), 1);
    game.step(&Action::Attack(1)).unwrap();
    assert_eq!(damage_on(&game, 1, Slot::Active), 190);
    assert_eq!(game.legal_actions(), vec![Action::Yes, Action::Done]);
    game.step(&Action::Yes).unwrap();
    game.step(&Action::ChooseCard(lightning)).unwrap();
    game.step(&Action::ChooseCard(lightning)).unwrap();
    let me = &game.state.players[0];
    assert_eq!(me.discard, vec![lightning; 2]);
    assert_eq!(me.active.as_ref().unwrap().energy, vec![lightning]);
    let theirs = game.state.players[1].active.as_ref().unwrap();
    assert!(matches!(theirs.rotation, Some(Rotation::Paralyzed { .. })));
    // Done: no discard, no Paralysis.
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(1)).unwrap();
    game.step(&Action::Done).unwrap();
    assert!(game.state.players[0].discard.is_empty());
    assert_eq!(
        game.state.players[1].active.as_ref().unwrap().rotation,
        None
    );
}

/// Terapagos ex SCR 128: Unified Beatdown 30× for [C, C], Crown Opal 180 for [G, W, L].
fn terapagos(types: &[EnergyType]) -> InPlay {
    with_energy(print("SCR", "128"), types)
}

#[test]
fn unified_beatdown_counts_bench_not_turn_one_second() {
    let bench = vec![InPlay::new(charmander(), 0); 3];
    let mut s = setup(terapagos(&[Water, Water]), InPlay::new(kangaskhan(), 0));
    s.players[0].bench = bench.clone();
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(damage_on(&game, 1, Slot::Active), 90);
    // Player 1 went second: not in their first turn (turn 2), with the reason; in turn 4 it can.
    let mut s = setup(InPlay::new(kangaskhan(), 0), terapagos(&[Water, Water]));
    s.players[1].bench = bench;
    (s.turn, s.current) = (2, 1);
    let game = Game::from_state(s.clone(), 1);
    assert!(!game.legal_actions().contains(&Action::Attack(0)));
    let blockers = game.attack_blockers(1);
    assert_eq!(blockers[0].0, "Unified Beatdown");
    assert_eq!(
        blockers[0].1,
        Some("this attack's text forbids using it now".to_string())
    );
    s.turn = 4;
    let game = Game::from_state(s, 1);
    assert!(game.legal_actions().contains(&Action::Attack(0)));
}

#[test]
fn lure_out_benches_basics_from_opponent_top() {
    // Sableye DLR 60 Lure Out (index 0, [D]): reveal their top 5; Basics go onto their Bench.
    let (wet, fire) = (water(), energy(EnergyType::Fire));
    let board = |bench: usize| {
        let mut s = setup(
            with_energy(print("DLR", "60"), &[EnergyType::Darkness]),
            InPlay::new(kangaskhan(), 0),
        );
        // The top is the deck's last card: Froakie, Charmander, Froakie and two Energy.
        let mut deck = vec![wet; 4];
        deck.extend([froakie(), wet, charmander(), fire, froakie()]);
        s.players[1].deck = deck;
        s.players[1].bench = vec![InPlay::new(kangaskhan(), 0); bench];
        s
    };
    let mut game = Game::from_state(board(0), 1);
    game.step(&Action::Attack(0)).unwrap();
    // Public: all five are revealed.
    assert_eq!(logged(&game, EventKind::Reveal).len(), 5);
    assert_eq!(
        options(&game),
        (sorted(vec![froakie(), charmander()]), true)
    );
    game.step(&Action::ChooseCard(froakie())).unwrap();
    game.step(&Action::ChooseCard(charmander())).unwrap();
    game.step(&Action::Done).unwrap();
    let opp = &game.state.players[1];
    let benched: Vec<CardId> = opp.bench.iter().map(|m| m.top_card()).collect();
    assert_eq!(benched, vec![froakie(), charmander()]);
    // The other three (a Froakie and two Energy) went back, shuffled: the deck and the hand
    // (they drew one for the turn) hold 4 + 3 cards.
    assert_eq!(opp.deck.len() + opp.hand.len(), 4 + 3);
    assert_eq!(logged(&game, EventKind::Shuffle).len(), 1);
    assert_eq!(game.state.turn, 4);

    // A full Bench: nothing is chosen, all five go back.
    let mut game = Game::from_state(board(5), 1);
    game.step(&Action::Attack(0)).unwrap();
    assert!(effect_prompt(&game.state).is_none());
    let opp = &game.state.players[1];
    assert_eq!(opp.bench.len(), 5);
    assert_eq!(opp.deck.len() + opp.hand.len(), 9);
    assert_eq!(game.state.turn, 4);
}

#[test]
fn angelite_shuffles_two_benched() {
    // Sylveon ex PRE 41 Angelite (index 1, [W, L, P]): 2 of their Benched Pokémon and all
    // attached cards go into their deck; it can't be used in the turn after.
    let sylveon = print("PRE", "41");
    let board = || {
        let attacker = with_energy(sylveon, &[Water, Lightning, Psychic]);
        let mut s = setup(attacker, InPlay::new(kangaskhan(), 0));
        let mut wet = InPlay::new(charmander(), 0);
        wet.energy = vec![water()];
        s.players[1].bench = vec![InPlay::new(froakie(), 0), wet, InPlay::new(kangaskhan(), 0)];
        s
    };
    let mut game = Game::from_state(board(), 1);
    game.step(&Action::Attack(1)).unwrap();
    assert_eq!(
        game.legal_actions(),
        (0..3).map(|i| theirs(Slot::Bench(i))).collect::<Vec<_>>()
    );
    game.step(&theirs(Slot::Bench(1))).unwrap();
    // The other two are still on the Bench.
    assert_eq!(
        game.legal_actions(),
        vec![theirs(Slot::Bench(0)), theirs(Slot::Bench(1))]
    );
    game.step(&theirs(Slot::Bench(1))).unwrap();
    let opp = &game.state.players[1];
    assert_eq!(opp.bench.len(), 1);
    assert_eq!(opp.bench[0].top_card(), froakie());
    // Charmander, its Energy and Kangaskhan: the deck and the hand (they drew) hold all 13.
    let held: Vec<CardId> = opp.deck.iter().chain(&opp.hand).copied().collect();
    assert_eq!(held.len(), 10 + 3);
    assert!(held.contains(&charmander()) && held.contains(&kangaskhan()));
    assert_eq!(logged(&game, EventKind::Shuffle).len(), 2);
    assert_eq!(game.state.turn, 4);

    // Their turn, then mine: Angelite is not offered; the turn after, it is.
    game.step(&Action::EndTurn).unwrap();
    assert!(!game.legal_actions().contains(&Action::Attack(1)));
    game.step(&Action::EndTurn).unwrap();
    game.step(&Action::EndTurn).unwrap();
    assert_eq!(game.state.turn, 7);
    assert!(game.legal_actions().contains(&Action::Attack(1)));

    // One Benched Pokémon: just that one. A shielded one (Mist Energy) is not offered at all.
    let mut s = board();
    s.players[1].bench.truncate(1);
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(1)).unwrap();
    game.step(&theirs(Slot::Bench(0))).unwrap();
    assert!(game.state.players[1].bench.is_empty());
    assert_eq!(game.state.turn, 4);
    let mut s = board();
    s.players[1].bench[0].energy = vec![print("TEF", "161")];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(1)).unwrap();
    assert_eq!(
        game.legal_actions(),
        vec![theirs(Slot::Bench(1)), theirs(Slot::Bench(2))]
    );
}

#[test]
fn assassins_return_puts_crobat_in_hand() {
    // Team Rocket's Crobat ex DRI 122 (index 0, [D, D]): 120, then you may discard everything
    // attached and put the Pokémon (its whole stack) into your hand.
    let (zubat, golbat, crobat) = (
        print("DRI", "120"),
        print("DRI", "121"),
        print("DRI", "122"),
    );
    let (dark, cape) = (energy(EnergyType::Darkness), print("TEF", "152"));
    let board = || {
        let mut attacker = evolved(&[zubat, golbat, crobat], &[dark, dark]);
        attacker.tools = vec![cape];
        let mut s = setup(attacker, InPlay::new(kangaskhan(), 0));
        s.players[0].bench = vec![InPlay::new(froakie(), 0)];
        s
    };
    let mut game = Game::from_state(board(), 1);
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(damage_on(&game, 1, Slot::Active), 120);
    assert_eq!(
        effect_prompt(&game.state).unwrap().kind,
        PromptKind::UseAbility
    );
    assert_eq!(game.legal_actions(), vec![Action::Yes, Action::Done]);
    game.step(&Action::Yes).unwrap();
    let me = &game.state.players[0];
    assert_eq!(sorted(me.hand.clone()), sorted(vec![zubat, golbat, crobat]));
    assert_eq!(sorted(me.discard.clone()), sorted(vec![dark, dark, cape]));
    assert!(me.active.is_none());
    assert_eq!(game.decision_player(), 0);
    assert_eq!(game.legal_actions(), vec![mine(Slot::Bench(0))]);
    game.step(&mine(Slot::Bench(0))).unwrap();
    assert_eq!(
        game.state.players[0].active.as_ref().unwrap().top_card(),
        froakie()
    );
    assert_eq!(game.state.turn, 4);

    // Done: it stays, with everything attached.
    let mut game = Game::from_state(board(), 1);
    game.step(&Action::Attack(0)).unwrap();
    game.step(&Action::Done).unwrap();
    let me = &game.state.players[0];
    let active = me.active.as_ref().unwrap();
    assert_eq!((active.energy.len(), active.tools.clone()), (2, vec![cape]));
    assert!(me.hand.is_empty() && me.discard.is_empty());
    assert_eq!(game.state.turn, 4);

    // No Benched Pokémon to promote: it loses.
    let mut s = board();
    s.players[0].bench.clear();
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(0)).unwrap();
    game.step(&Action::Yes).unwrap();
    assert_eq!(game.result(), Some(GameResult::Win(1)));
}

#[test]
fn ground_crasher_hits_bench_and_discards_stadium() {
    // Ting-Lu TWM 110 Ground Crasher (index 0, [F]): 30, and with a Stadium in play 30 to each
    // of their Benched Pokémon (no Weakness) and the Stadium is discarded.
    let tower = print("TWM", "153");
    let board = |stadium: bool| {
        let mut s = setup(
            with_energy(print("TWM", "110"), &[EnergyType::Fighting]),
            InPlay::new(charmander(), 0),
        );
        // Mega Kangaskhan ex is weak to Fighting: on the Bench it takes 30, not 60.
        s.players[1].bench = vec![InPlay::new(kangaskhan(), 0), InPlay::new(froakie(), 0)];
        s.stadium = stadium.then_some((tower, 1));
        s
    };
    let mut game = Game::from_state(board(true), 1);
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(damage_on(&game, 1, Slot::Active), 30);
    assert_eq!(damage_on(&game, 1, Slot::Bench(0)), 30);
    assert_eq!(damage_on(&game, 1, Slot::Bench(1)), 30);
    assert!(game.state.stadium.is_none());
    assert_eq!(game.state.players[1].discard, vec![tower]);
    assert_eq!(game.state.turn, 4);

    let mut game = Game::from_state(board(false), 1);
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(damage_on(&game, 1, Slot::Active), 30);
    assert_eq!(damage_on(&game, 1, Slot::Bench(0)), 0);
    assert_eq!(damage_on(&game, 1, Slot::Bench(1)), 0);
    assert_eq!(game.state.turn, 4);
}

#[test]
fn jet_cyclone_moves_three_to_one() {
    // Yanmega ex DRI 3 Jet Cyclone ([G, G, G, C]): 210, then 3 Energy to 1 Benched Pokémon.
    let (grass, wet) = (energy(EnergyType::Grass), water());
    let board = |bench: Vec<InPlay>| {
        let attacker = with_energy(print("DRI", "3"), &[EnergyType::Grass; 3]);
        let mut attacker = attacker;
        attacker.energy.push(wet);
        let mut s = setup(attacker, InPlay::new(kangaskhan(), 0));
        s.players[0].bench = bench;
        s
    };
    let mut game = Game::from_state(
        board(vec![
            InPlay::new(froakie(), 0),
            InPlay::new(charmander(), 0),
        ]),
        1,
    );
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(damage_on(&game, 1, Slot::Active), 210);
    assert_eq!(
        effect_prompt(&game.state).unwrap().kind,
        PromptKind::MoveEnergy
    );
    assert_eq!(
        game.legal_actions(),
        vec![mine(Slot::Bench(0)), mine(Slot::Bench(1))]
    );
    game.step(&mine(Slot::Bench(1))).unwrap();
    // Cards, one at a time, no `Done`: 3 of the 4.
    for card in [grass, grass, wet] {
        assert_eq!(options(&game), (sorted(vec![grass, wet]), false));
        game.step(&Action::ChooseCard(card)).unwrap();
    }
    let me = &game.state.players[0];
    assert_eq!(me.active.as_ref().unwrap().energy, vec![grass]);
    assert_eq!(me.bench[1].energy, vec![grass, grass, wet]);
    assert!(me.bench[0].energy.is_empty());
    assert_eq!(logged(&game, EventKind::Attach).len(), 3);
    assert_eq!(game.state.turn, 4);

    // An empty Bench: nothing is moved.
    let mut game = Game::from_state(board(Vec::new()), 1);
    game.step(&Action::Attack(0)).unwrap();
    assert!(effect_prompt(&game.state).is_none());
    assert_eq!(
        game.state.players[0].active.as_ref().unwrap().energy.len(),
        4
    );
    assert_eq!(game.state.turn, 4);
}

#[test]
fn twister_spewing_mills_three_after_tarragon() {
    // Hippowdon POR 40 Twister Spewing (0, [F, F, C]): 80, and 3 cards of their deck are
    // discarded when Tarragon POR 85 was played from the hand this turn.
    let mill = |played: Option<CardId>| {
        let mut s = setup(
            with_energy(print("POR", "40"), &[EnergyType::Fighting; 3]),
            InPlay::new(dragapult(), 0),
        );
        s.flags.supporter = played;
        s.players[1].deck = vec![water(); 10];
        let mut game = Game::from_state(s, 1);
        game.step(&Action::Attack(0)).unwrap();
        assert_eq!(damage_on(&game, 1, Slot::Active), 80);
        game
    };
    let game = mill(Some(print("POR", "85")));
    assert_eq!(game.state.players[1].discard, vec![water(); 3]);
    // They drew for their turn after the 3 milled cards.
    assert_eq!(game.state.players[1].deck.len(), 6);
    let game = mill(None);
    assert!(game.state.players[1].discard.is_empty());
    // Another Supporter does not count.
    let game = mill(Some(print("MEG", "114")));
    assert!(game.state.players[1].discard.is_empty());
}

#[test]
fn breezy_gift_shuffles_eldegoss_into_the_deck_and_takes_three_cards() {
    // Eldegoss SCR 11 Breezy Gift (0, [C]): this Pokémon and its attached cards go into the
    // deck; then up to 3 cards of the deck go to the hand, and the deck is shuffled.
    let eldegoss = print("SCR", "11");
    let mut s = setup(with_energy(eldegoss, &[Water]), InPlay::new(dragapult(), 0));
    s.players[0].bench = vec![InPlay::new(froakie(), 0)];
    s.players[0].deck = vec![charmander(), water()];
    let mut game = Game::from_state(s.clone(), 1);
    game.step(&Action::Attack(0)).unwrap();
    // Eldegoss and its Energy are in the deck, so they can be found.
    assert_eq!(game.state.players[0].deck.len(), 4);
    assert!(game.state.players[0].active.is_none());
    // "Up to 3 cards" of any kind: at least one, so no `Done` yet.
    let (cards, done) = options(&game);
    assert_eq!(cards, sorted(vec![charmander(), eldegoss, water()]));
    assert!(!done);
    game.step(&Action::ChooseCard(eldegoss)).unwrap();
    game.step(&Action::ChooseCard(charmander())).unwrap();
    game.step(&Action::ChooseCard(water())).unwrap();
    // Three cards: the search ends by itself; the Bench Pokémon is promoted.
    assert_eq!(
        sorted(game.state.players[0].hand.clone()),
        sorted(vec![charmander(), eldegoss, water()])
    );
    assert_eq!(game.state.players[0].deck.len(), 1);
    assert_eq!(logged(&game, EventKind::Shuffle).len(), 2);
    assert_eq!(game.legal_actions(), vec![mine(Slot::Bench(0))]);
    game.step(&mine(Slot::Bench(0))).unwrap();
    assert!(game.state.players[0].active.is_some());
    assert_eq!((game.state.turn, game.state.current), (4, 1));
    // The player may stop after the first.
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(0)).unwrap();
    game.step(&Action::ChooseCard(water())).unwrap();
    assert!(options(&game).1);
    game.step(&Action::Done).unwrap();
    assert_eq!(game.state.players[0].hand, vec![water()]);
    assert_eq!(game.state.players[0].deck.len(), 3);
}

#[test]
fn homeward_chime_shuffles_a_benched_pokemon_and_all_its_cards_into_the_deck() {
    // Chimecho TWM 85 attack 2 (no damage): a Benched Pokémon, its stack and its Energy go into
    // my deck, then it is shuffled.
    let charmeleon = print("PFL", "12");
    let mut s = setup(
        with_energy(print("TWM", "85"), &[Water, Water]),
        InPlay::new(dragapult(), 0),
    );
    s.players[0].bench = vec![
        evolved(&[charmander(), charmeleon], &[water()]),
        InPlay::new(froakie(), 0),
    ];
    let mut game = Game::from_state(s.clone(), 1);
    game.step(&Action::Attack(1)).unwrap();
    assert_eq!(
        game.legal_actions(),
        vec![mine(Slot::Bench(0)), mine(Slot::Bench(1))]
    );
    game.step(&mine(Slot::Bench(0))).unwrap();
    let me = &game.state.players[0];
    assert_eq!(me.bench.len(), 1);
    assert_eq!(me.bench[0].top_card(), froakie());
    assert_eq!(me.deck.len(), 13);
    for c in [charmander(), charmeleon] {
        assert!(me.deck.contains(&c));
    }
    assert_eq!(logged(&game, EventKind::Shuffle).len(), 1);
    assert_eq!(damage_on(&game, 1, Slot::Active), 0);
    assert_eq!(game.state.turn, 4);

    // No Benched Pokémon: nothing happens and the deck is not shuffled.
    s.players[0].bench.clear();
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(1)).unwrap();
    assert_eq!(game.state.players[0].deck.len(), 10);
    assert!(logged(&game, EventKind::Shuffle).is_empty());
    assert_eq!(game.state.turn, 4);
}

#[test]
fn blaze_blitz_locks_itself_until_the_pokemon_leaves_the_active_spot() {
    // Gouging Fire ex TEF 38 attack 2: 260 damage, then it can't use Blaze Blitz again until it
    // leaves the Active Spot (not just for one turn). Its other attack stays usable.
    let switch = print("MEG", "130");
    let attack_two = Action::Attack(1);
    let mut s = setup(
        with_energy(
            print("TEF", "38"),
            &[EnergyType::Fire, EnergyType::Fire, Water],
        ),
        InPlay::new(dragapult(), 0),
    );
    s.players[0].bench = vec![InPlay::new(charmander(), 0)];
    s.players[0].hand = vec![switch, switch];
    let mut game = Game::from_state(s, 1);
    game.step(&attack_two).unwrap();
    assert_eq!(damage_on(&game, 1, Slot::Active), 260);
    // Turn 4 is the opponent's, turn 5 mine, turn 7 mine again: still locked.
    let usable = |game: &Game| -> Vec<Action> {
        let all = game.legal_actions();
        all.into_iter()
            .filter(|a| matches!(a, Action::Attack(_)))
            .collect()
    };
    game.step(&Action::EndTurn).unwrap();
    assert_eq!(game.state.turn, 5);
    assert_eq!(usable(&game), vec![Action::Attack(0)]);
    game.step(&Action::EndTurn).unwrap();
    game.step(&Action::EndTurn).unwrap();
    assert_eq!(game.state.turn, 7);
    assert_eq!(usable(&game), vec![Action::Attack(0)]);
    // Switch it out (the marker ends) and back: Blaze Blitz is usable again.
    game.step(&Action::PlayTrainer(switch)).unwrap();
    game.step(&mine(Slot::Bench(0))).unwrap();
    assert!(game.state.players[0].bench[0].markers.is_empty());
    game.step(&Action::PlayTrainer(switch)).unwrap();
    game.step(&mine(Slot::Bench(0))).unwrap();
    assert!(game.legal_actions().contains(&attack_two));
}

fn miltank() -> CardId {
    print("PRE", "81")
}

fn legal_attacks(game: &Game) -> Vec<Action> {
    game.legal_actions()
        .into_iter()
        .filter(|a| matches!(a, Action::Attack(_)))
        .collect()
}

#[test]
fn moomoo_rolling_needs_rollout_during_my_last_turn() {
    // Miltank PRE 81: Rollout (20, index 0) and Moomoo Rolling (100, index 1) [C, C].
    let s = setup(
        with_energy(miltank(), &[Water, Water]),
        InPlay::new(dragapult(), 0),
    );
    let both = vec![Action::Attack(0), Action::Attack(1)];
    // Turn 3 without a Rollout in the turn before: Moomoo Rolling is not offered.
    let game = Game::from_state(s.clone(), 1);
    assert_eq!(legal_attacks(&game), vec![Action::Attack(0)]);
    // Rollout in turn 3: Moomoo Rolling in turn 5, 100 damage.
    let mut game = Game::from_state(s.clone(), 1);
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(damage_on(&game, 1, Slot::Active), 20);
    game.step(&Action::EndTurn).unwrap();
    assert_eq!(game.state.turn, 5);
    assert_eq!(legal_attacks(&game), both);
    game.step(&Action::Attack(1)).unwrap();
    assert_eq!(damage_on(&game, 1, Slot::Active), 120);
    // Moomoo Rolling itself is no Rollout: not offered again in turn 7.
    game.step(&Action::EndTurn).unwrap();
    assert_eq!(game.state.turn, 7);
    assert_eq!(legal_attacks(&game), vec![Action::Attack(0)]);
    // No attack at all in turn 5: Rollout in turn 3 is two turns back in turn 7.
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(0)).unwrap();
    game.step(&Action::EndTurn).unwrap();
    game.step(&Action::EndTurn).unwrap();
    game.step(&Action::EndTurn).unwrap();
    assert_eq!(game.state.turn, 7);
    assert_eq!(legal_attacks(&game), vec![Action::Attack(0)]);
}

/// Player 1 goes second and attacks in turn `turn` with Illumise / Scream Tail ex ...
fn second_player_turn(turn: u16, attacker: InPlay) -> State {
    let mut s = blank_state(turn, 1);
    s.players[1].active = Some(attacker);
    s.players[0].active = Some(InPlay::new(dragapult(), 0));
    for pl in &mut s.players {
        pl.deck = vec![water(); 10];
        pl.prizes = vec![water(); 6];
    }
    s
}

#[test]
fn slowing_perfume_works_only_on_the_second_players_first_turn() {
    // Illumise TWM 10 [C]: only when I go second, in my first turn (turn 2): shuffle 1 of their
    // Benched Pokémon and all attached cards into their deck.
    let illumise = || with_energy(print("TWM", "10"), &[Water]);
    let mut s = second_player_turn(2, illumise());
    s.players[0].bench = vec![
        InPlay::new(froakie(), 0),
        with_energy(charmander(), &[Water, Water]),
    ];
    let mut game = Game::from_state(s.clone(), 1);
    assert_eq!(legal_attacks(&game), vec![Action::Attack(0)]);
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(effect_prompt(&game.state).unwrap().kind, PromptKind::Heal);
    assert_eq!(
        game.legal_actions(),
        vec![
            choose_slot(Side::Theirs, Slot::Bench(0)),
            choose_slot(Side::Theirs, Slot::Bench(1)),
        ]
    );
    game.step(&choose_slot(Side::Theirs, Slot::Bench(1)))
        .unwrap();
    assert_eq!(game.state.players[0].bench.len(), 1);
    // The Pokémon and its two Energy come back; player 0 drew for the turn.
    assert_eq!(game.state.players[0].deck.len(), 10 + 3 - 1);
    assert_eq!(logged(&game, EventKind::Shuffle), vec![(0, None, 0)]);
    assert_eq!(game.state.turn, 3);

    // Not their first turn (turn 4), and not the first player's first turn (turn 3): not offered.
    let late = second_player_turn(4, illumise());
    assert!(legal_attacks(&Game::from_state(late, 1)).is_empty());
    let mut first = blank_state(3, 0);
    first.players[0].active = Some(illumise());
    first.players[1].active = Some(InPlay::new(dragapult(), 0));
    first.players[0].deck = vec![water(); 10];
    assert!(legal_attacks(&Game::from_state(first, 1)).is_empty());

    // Their Bench is empty: the attack is used and nothing happens.
    let mut empty = s;
    empty.players[0].bench.clear();
    let mut game = Game::from_state(empty, 1);
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(game.state.turn, 3);
    assert_eq!(game.state.players[0].deck.len(), 10 - 1);
}

/// Active Pokémon of player 0 with `energy` attached, a Bench of Pokémon with the given Energy.
fn mover(card: CardId, active: &[EnergyType], bench: &[&[EnergyType]]) -> State {
    let mut s = setup(with_energy(card, active), InPlay::new(dragapult(), 0));
    s.players[0].bench = bench
        .iter()
        .map(|&types| with_energy(charmander(), types))
        .collect();
    s
}

fn energy_of_slot(game: &Game, slot: Slot) -> Vec<CardId> {
    game.state.players[0].slot(slot).unwrap().energy.clone()
}

#[test]
fn energy_blender_moves_any_amount_of_energy_between_my_pokemon() {
    // Delcatty TEF 131 attack 2 (110) [C, C, C]: then any Energy from my Pokémon to my other
    // Pokémon, one at a time, until Done.
    let delcatty = print("TEF", "131");
    let s = mover(delcatty, &[Water, Fire, Lightning], &[&[], &[Water]]);
    let mut game = Game::from_state(s.clone(), 1);
    game.step(&Action::Attack(1)).unwrap();
    assert_eq!(damage_on(&game, 1, Slot::Active), 110);
    // A Pokémon with Energy first (the Bench one without Energy is no source), `Done` any time.
    assert_eq!(
        game.legal_actions(),
        vec![mine(Slot::Active), mine(Slot::Bench(1)), Action::Done]
    );
    assert_eq!(
        effect_prompt(&game.state).unwrap().kind,
        PromptKind::MoveEnergy
    );
    game.step(&mine(Slot::Active)).unwrap();
    // Then which Energy (all kinds are offered), then to a different Pokémon.
    assert_eq!(game.legal_actions().len(), 4);
    game.step(&Action::ChooseCard(energy(Fire))).unwrap();
    assert_eq!(
        game.legal_actions(),
        vec![mine(Slot::Bench(0)), mine(Slot::Bench(1))]
    );
    game.step(&mine(Slot::Bench(0))).unwrap();
    assert_eq!(energy_of_slot(&game, Slot::Bench(0)), vec![energy(Fire)]);
    assert_eq!(energy_of_slot(&game, Slot::Active).len(), 2);
    // Again: from a Benched Pokémon to the Active.
    game.step(&mine(Slot::Bench(1))).unwrap();
    game.step(&Action::ChooseCard(energy(Water))).unwrap();
    assert!(!game.legal_actions().contains(&mine(Slot::Bench(1))));
    game.step(&mine(Slot::Active)).unwrap();
    assert!(energy_of_slot(&game, Slot::Bench(1)).is_empty());
    assert_eq!(energy_of_slot(&game, Slot::Active).len(), 3);
    game.step(&Action::Done).unwrap();
    assert_eq!(game.state.turn, 4);
    assert_eq!(logged(&game, EventKind::Attach).len(), 2);

    // The decision ends by itself once as many moves were made as there are Energy cards.
    let s = mover(delcatty, &[Water, Water, Water], &[&[]]);
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(1)).unwrap();
    for _ in 0..3 {
        assert_eq!(game.state.turn, 3);
        game.step(&mine(Slot::Active)).unwrap();
        game.step(&Action::ChooseCard(water())).unwrap();
        game.step(&mine(Slot::Bench(0))).unwrap();
    }
    assert_eq!(game.state.turn, 4);

    // No other Pokémon of mine: nothing to move, no decision.
    let s = mover(delcatty, &[Water, Water, Water], &[]);
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(1)).unwrap();
    assert_eq!(game.state.turn, 4);
    assert_eq!(energy_of_slot(&game, Slot::Active).len(), 3);
}

#[test]
fn iron_shake_up_moves_only_metal_energy() {
    // Forretress DRI 140 attack 1 (20) [C]: any amount of Metal Energy to my other Pokémon.
    // Prism Energy (BLK 86) on a Basic Pokémon counts as Metal.
    let forretress = print("DRI", "140");
    let prism = print("BLK", "86");
    let mut s = mover(forretress, &[Metal, Water], &[&[Water], &[]]);
    s.players[0].bench[1].energy = vec![prism];
    let mut game = Game::from_state(s.clone(), 1);
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(damage_on(&game, 1, Slot::Active), 20);
    // Sources: the Active (a Metal Energy) and the Bench with the Prism; the Water-only Bench
    // Pokémon is none.
    assert_eq!(
        game.legal_actions(),
        vec![mine(Slot::Active), mine(Slot::Bench(1)), Action::Done]
    );
    game.step(&mine(Slot::Active)).unwrap();
    // Only the Metal Energy, not the Water.
    assert_eq!(
        game.legal_actions(),
        vec![Action::ChooseCard(energy(Metal)), Action::Done]
    );
    game.step(&Action::ChooseCard(energy(Metal))).unwrap();
    game.step(&mine(Slot::Bench(0))).unwrap();
    assert_eq!(
        energy_of_slot(&game, Slot::Bench(0)),
        vec![water(), energy(Metal)]
    );
    assert_eq!(energy_of_slot(&game, Slot::Active), vec![water()]);
    game.step(&mine(Slot::Bench(1))).unwrap();
    game.step(&Action::ChooseCard(prism)).unwrap();
    game.step(&mine(Slot::Active)).unwrap();
    assert_eq!(energy_of_slot(&game, Slot::Active), vec![water(), prism]);
    // Both Metal cards moved: the choice ends by itself.
    assert_eq!(game.state.turn, 4);

    // No Metal Energy anywhere: nothing to move, no decision.
    let s = mover(forretress, &[Water], &[&[Water]]);
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(game.state.turn, 4);
}

fn fire() -> CardId {
    energy(EnergyType::Fire)
}

fn their_energy(game: &Game) -> Vec<CardId> {
    game.state.players[1]
        .active
        .as_ref()
        .unwrap()
        .energy
        .clone()
}

#[test]
fn firefighting_discards_a_fire_energy_from_their_active() {
    // Ducklett WHT 25 Firefighting (a Water Energy pays it).
    let ducklett = print("WHT", "25");
    let defender = with_energy(dragapult(), &[EnergyType::Fire, Water, EnergyType::Fire]);
    let mut game = Game::from_state(setup(with_energy(ducklett, &[Water]), defender), 1);
    game.step(&Action::Attack(0)).unwrap();
    // Only the Fire Energy is offered, not the Water.
    assert_eq!(game.legal_actions(), vec![Action::ChooseCard(fire())]);
    game.step(&Action::ChooseCard(fire())).unwrap();
    assert_eq!(their_energy(&game), vec![water(), fire()]);
    assert_eq!(game.state.players[1].discard, vec![fire()]);
    assert_eq!(
        logged(&game, EventKind::Discard),
        vec![(1, Some(fire()), 0)]
    );

    // No Fire Energy on their Active: nothing is asked or discarded.
    let defender = with_energy(dragapult(), &[Water]);
    let mut game = Game::from_state(setup(with_energy(ducklett, &[Water]), defender), 1);
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(game.state.turn, 4);
    assert_eq!(their_energy(&game), vec![water()]);
    assert!(game.state.players[1].discard.is_empty());
}

#[test]
fn fully_singe_discards_an_energy_from_an_ex_active_only() {
    // Turtonator SSP 137 Fully Singe: their Active ex loses 1 Energy of their choice.
    let turtonator = print("SSP", "137");
    let defender = with_energy(dragapult(), &[EnergyType::Fire, Water]);
    let mut game = Game::from_state(
        setup(with_energy(turtonator, &[EnergyType::Fire]), defender),
        1,
    );
    game.step(&Action::Attack(0)).unwrap();
    let mut both = vec![fire(), water()];
    both.sort();
    assert_eq!(options(&game), (both, false));
    game.step(&Action::ChooseCard(water())).unwrap();
    assert_eq!(their_energy(&game), vec![fire()]);
    assert_eq!(game.state.players[1].discard, vec![water()]);

    // A Pokémon that is not an ex keeps its Energy, and nothing is asked.
    let defender = with_energy(froakie(), &[Water]);
    let mut game = Game::from_state(
        setup(with_energy(turtonator, &[EnergyType::Fire]), defender),
        1,
    );
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(game.state.turn, 4);
    assert_eq!(their_energy(&game), vec![water()]);
}

#[test]
fn fulgurite_discards_all_energy_and_locks_their_items() {
    // Galvantula ex SCR 51 Fulgurite (index 1): 180, all its Energy, no Items next turn only.
    let types = [EnergyType::Grass, Lightning, EnergyType::Fighting];
    let mut s = setup(
        with_energy(print("SCR", "51"), &types),
        with_energy(dragapult(), &[]),
    );
    s.players[1].hand = vec![ultra_ball(), water(), water()];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(1)).unwrap();
    assert_eq!(hits(&game, 1), vec![(Some(dragapult()), 180)]);
    assert!(
        game.state.players[0]
            .active
            .as_ref()
            .unwrap()
            .energy
            .is_empty()
    );
    assert_eq!(game.state.players[0].discard.len(), 3);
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
fn dragon_pulse_discards_the_top_cards_of_your_deck() {
    // Salamence ex 30C 109 (2 cards), Fraxure SFA 45 (1 card), Haxorus SFA 46 (3 cards).
    for (card, index, types, n, damage) in [
        (
            print("30C", "109"),
            1u8,
            [EnergyType::Fire, Water],
            2usize,
            240i16,
        ),
        (
            print("SFA", "45"),
            0,
            [EnergyType::Fighting, EnergyType::Metal],
            1,
            80,
        ),
        (
            print("SFA", "46"),
            1,
            [EnergyType::Fighting, EnergyType::Metal],
            3,
            230,
        ),
    ] {
        let mut s = setup(with_energy(card, &types), with_energy(dragapult(), &[]));
        s.players[0].deck = vec![water(), fire(), water(), energy(Psychic), energy(Lightning)];
        let mut game = Game::from_state(s, 1);
        game.step(&Action::Attack(index)).unwrap();
        // The deck's last card is its top.
        let all = [water(), fire(), water(), energy(Psychic), energy(Lightning)];
        assert_eq!(game.state.players[0].deck, all[..5 - n].to_vec());
        let mut gone = all[5 - n..].to_vec();
        gone.reverse();
        assert_eq!(game.state.players[0].discard, gone);
        assert_eq!(logged(&game, EventKind::Discard).len(), n);
        assert_eq!(hits(&game, 1), vec![(Some(dragapult()), damage)]);
        assert_eq!(game.state.turn, 4);
    }

    // A deck shorter than the number discards what is there.
    let mut s = setup(
        with_energy(
            print("SFA", "46"),
            &[EnergyType::Fighting, EnergyType::Metal],
        ),
        with_energy(dragapult(), &[]),
    );
    s.players[0].deck = vec![fire()];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(1)).unwrap();
    assert!(game.state.players[0].deck.is_empty());
    assert_eq!(game.state.players[0].discard, vec![fire()]);
    assert_eq!(game.state.turn, 4);
}

#[test]
fn ground_burn_does_140_more_damage_for_each_energy_discarded_from_the_top_of_both_decks() {
    use pkm_engine::cards::EnergyType::Fire;
    // Magcargo ex TWM 29 Ground Burn (index 1, [R][R][C], 140): the top card of each deck.
    let magcargo = || with_energy(print("TWM", "29"), &[Fire, Fire, Fire]);
    let mist = print("TEF", "161");
    // (My top card, their top card) of decks that otherwise hold 10 Water, then the damage.
    let run = |mine: CardId, theirs: CardId| {
        let mut s = setup(magcargo(), InPlay::new(dragapult(), 0));
        s.players[0].deck.push(mine);
        s.players[1].deck.push(theirs);
        let mut game = Game::from_state(s, 1);
        game.step(&Action::Attack(1)).unwrap();
        game
    };
    let damage = |game: &Game| hits(game, 1)[0].1;
    let (fire, trainer, pokemon) = (energy(Fire), ultra_ball(), charmander());
    // Both Energy cards: 140 + 2 x 140 (Dragapult ex has 320 HP: Knocked Out).
    let game = run(fire, energy(Water));
    assert_eq!(damage(&game), 420);
    assert_eq!(logged(&game, EventKind::KnockOut).len(), 1);
    // Public Discard events: mine first, then theirs (then their Knocked Out Pokémon).
    assert_eq!(
        logged(&game, EventKind::Discard)[..2],
        [(0, Some(fire), 0), (1, Some(energy(Water)), 0)]
    );
    assert_eq!(game.state.players[0].discard, vec![fire]);
    // One Energy card: 280. Special Energy counts too; a Trainer or a Pokémon does not.
    assert_eq!(damage(&run(fire, pokemon)), 280);
    assert_eq!(damage(&run(trainer, mist)), 280);
    let game = run(trainer, pokemon);
    assert_eq!(damage(&game), 140);
    assert_eq!(game.state.players[0].discard, vec![trainer]);
    assert_eq!(game.state.players[1].discard, vec![pokemon]);

    // Empty decks: nothing is discarded, the printed damage.
    let mut s = setup(magcargo(), InPlay::new(dragapult(), 0));
    s.players[0].deck.clear();
    s.players[1].deck.clear();
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(1)).unwrap();
    assert_eq!(damage(&game), 140);
    assert!(logged(&game, EventKind::Discard).is_empty());
}

fn combee() -> CardId {
    print("DLR", "6")
}

fn masquerain() -> CardId {
    print("DLR", "3")
}

fn spinarak() -> CardId {
    print("DLR", "58")
}

/// Bug Out (Combee, Masquerain, Sizzlipede, Spinarak): the bottom 7 cards are revealed, 50 damage
/// for each Pokémon there with Bug Out; the Pokémon found are shuffled back, the rest discarded.
#[test]
fn bug_out_counts_bug_out_pokemon_at_the_bottom_of_the_deck() {
    let ball = ultra_ball();
    // Combee (Bug Out is attack 1, [C, C, C]). Bottom..top: the bottom 7 hold 3 Pokémon with Bug
    // Out, a Charmander and 3 other cards; 2 Water lie above them.
    let mut s = setup(
        with_energy(combee(), &[Water; 3]),
        InPlay::new(kangaskhan(), 0),
    );
    s.players[0].deck = vec![
        combee(),
        water(),
        spinarak(),
        ball,
        masquerain(),
        charmander(),
        water(),
        water(),
        water(),
    ];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(1)).unwrap();
    assert_eq!(hits(&game, 1), vec![(Some(kangaskhan()), 150)]);
    let me = &game.state.players[0];
    assert_eq!(
        sorted(me.discard.clone()),
        sorted(vec![water(), ball, water()])
    );
    assert_eq!(
        sorted(me.deck.clone()),
        sorted(vec![
            water(),
            water(),
            combee(),
            spinarak(),
            masquerain(),
            charmander()
        ])
    );
    let revealed: Vec<CardId> = logged(&game, EventKind::Reveal)
        .into_iter()
        .map(|e| e.1.unwrap())
        .collect();
    assert_eq!(
        sorted(revealed),
        sorted(vec![
            combee(),
            water(),
            spinarak(),
            ball,
            masquerain(),
            charmander(),
            water()
        ])
    );
    assert_eq!(logged(&game, EventKind::Shuffle).len(), 1);

    // Masquerain ([G]) with 2 cards, no Pokémon: no damage, both discarded, no shuffle.
    let mut s = setup(
        with_energy(masquerain(), &[EnergyType::Grass]),
        InPlay::new(kangaskhan(), 0),
    );
    s.players[0].deck = vec![ball, water()];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(1)).unwrap();
    assert!(hits(&game, 1).is_empty());
    assert!(game.state.players[0].deck.is_empty());
    assert_eq!(game.state.players[0].discard.len(), 2);
    assert!(logged(&game, EventKind::Shuffle).is_empty());
}
