//! Turn markers ("during your opponent's next turn ...") and the order of the damage steps.

use crate::common::*;
use pkm_engine::actions::{Action, Side};
use pkm_engine::cards::CardId;
use pkm_engine::cards::EnergyType::{
    Darkness, Fighting, Fire, Grass, Lightning, Metal, Psychic, Water,
};
use pkm_engine::effects::MarkerKind;
use pkm_engine::game::Game;
use pkm_engine::state::{EventKind, InPlay, Marker, Slot, State};
use pkm_engine::testing::{coin_seed, energy, in_main, logged, print};

fn seedot() -> CardId {
    print("TEF", "3")
}

fn chikorita() -> CardId {
    print("ASC", "8")
}

fn roserade() -> CardId {
    print("TEF", "9")
}

fn elgyem() -> CardId {
    print("TEF", "73")
}

fn munkidori() -> CardId {
    print("TWM", "95")
}

fn golett() -> CardId {
    print("TEF", "87")
}

fn dipplin() -> CardId {
    print("SCR", "13")
}

fn cubchoo() -> CardId {
    print("BLK", "25")
}

fn sandygast() -> CardId {
    print("TWM", "91")
}

/// Latias ex: 210 HP, resists Fighting.
fn latias() -> CardId {
    print("SSP", "76")
}

fn black_belt() -> CardId {
    print("JTG", "143")
}

fn switch() -> CardId {
    print("MEG", "130")
}

/// Plays `action` from `s` with a seed whose first coin lands on `heads`.
fn flipped(s: &State, action: &Action, heads: bool) -> Game {
    let mut game = Game::from_state(s.clone(), coin_seed(s, action, heads));
    game.step(action).unwrap();
    game
}

/// Player 0 uses attack `i` of `maker` on `defender`; it is then turn 4, player 1.
fn after(maker: InPlay, i: u8, defender: InPlay) -> Game {
    let mut game = Game::from_state(setup(maker, defender), 1);
    game.step(&Action::Attack(i)).unwrap();
    assert_eq!((game.state.turn, game.state.current), (4, 1));
    game
}

fn active(game: &Game, player: usize) -> &InPlay {
    game.state.players[player].active.as_ref().unwrap()
}

fn can_attack(game: &Game) -> bool {
    game.legal_actions()
        .iter()
        .any(|a| matches!(a, Action::Attack(_)))
}

fn can_retreat(game: &Game) -> bool {
    game.legal_actions()
        .iter()
        .any(|a| matches!(a, Action::Retreat { .. }))
}

fn end_turns(game: &mut Game, n: usize) {
    for _ in 0..n {
        game.step(&Action::EndTurn).unwrap();
    }
}

#[test]
fn bind_down_stops_retreat_for_one_turn() {
    // Roserade TEF 9 Bind Down (70) on Charmander (80 HP), which could retreat to Froakie.
    let make = || {
        let mut s = setup(
            with_energy(roserade(), &[Grass, Grass]),
            with_energy(charmander(), &[Water]),
        );
        s.players[1].bench.push(InPlay::new(froakie(), 0));
        s.players[1].hand = vec![switch()];
        let mut game = Game::from_state(s, 1);
        game.step(&Action::Attack(0)).unwrap();
        game
    };
    let mut game = make();
    // Marker value 2 = can't retreat.
    assert_eq!(
        logged(&game, EventKind::Marker),
        vec![(1, Some(charmander()), 2)]
    );
    assert_eq!(game.state.turn, 4);
    assert!(!can_retreat(&game));
    // Switch still works, and the marker ends when Charmander leaves the Active Spot.
    game.step(&Action::PlayTrainer(switch())).unwrap();
    game.step(&mine(Slot::Bench(0))).unwrap();
    let benched = &game.state.players[1].bench[0];
    assert_eq!(benched.top_card(), charmander());
    assert!(benched.markers.is_empty());

    // Without a Switch, the marker is gone after turn 4.
    let mut game = make();
    end_turns(&mut game, 2);
    assert_eq!(game.state.turn, 6);
    assert!(can_retreat(&game));
    assert!(active(&game, 1).markers.is_empty());
}

#[test]
fn a_marker_on_a_knocked_out_pokemon_is_still_logged() {
    // Bind Down (70) Knocks Out Froakie (60 HP). Like a Condition, the Marker event is logged
    // (it resolves before the Knock Out check), then KnockOut; the marker leaves with Froakie.
    let mut s = setup(
        with_energy(roserade(), &[Grass, Grass]),
        InPlay::new(froakie(), 0),
    );
    s.players[1].bench.push(InPlay::new(charmander(), 0));
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(0)).unwrap();
    let kinds: Vec<EventKind> = game.state.events.iter().map(|e| e.kind).collect();
    let at = |k| kinds.iter().position(|&x| x == k).unwrap();
    assert!(at(EventKind::Damage) < at(EventKind::Marker));
    assert!(at(EventKind::Marker) < at(EventKind::KnockOut));
    assert_eq!(
        logged(&game, EventKind::Marker),
        vec![(1, Some(froakie()), 2)]
    );
}

#[test]
fn rigidify_takes_less_after_weakness() {
    // Seedot TEF 3 Rigidify (30 less); turn 4 their Charmander Fire Claws: (30 × 2) − 30.
    let fire_claws = with_energy(charmander(), &[Fire, Fire]);
    let mut game = after(with_energy(seedot(), &[Grass]), 0, fire_claws.clone());
    assert_eq!(
        logged(&game, EventKind::Marker),
        vec![(0, Some(seedot()), 3)]
    );
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(
        logged(&game, EventKind::Damage),
        vec![(0, Some(seedot()), 30)]
    );
    // Grotle TEF 11 Ramming Shell (50, 20 less): (30 × 2) − 20.
    let grotle = print("TEF", "11");
    let mut game = after(with_energy(grotle, &[Grass; 3]), 1, fire_claws);
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(hits(&game, 0), vec![(Some(grotle), 40)]);
}

#[test]
fn growl_deals_less_before_weakness() {
    // Chikorita ASC 8 Growl (20 less); turn 4 Charmander Fire Claws: (30 − 20) × 2.
    let fire_claws = with_energy(charmander(), &[Fire, Fire]);
    let mut game = after(with_energy(chikorita(), &[Grass]), 0, fire_claws);
    assert_eq!(
        logged(&game, EventKind::Marker),
        vec![(1, Some(charmander()), 4)]
    );
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(
        logged(&game, EventKind::Damage),
        vec![(0, Some(chikorita()), 20)]
    );
    // Pawmi PFL 32 Growl (30 less); Landorus Buster Swing 130 on Pawmi (weak to Fighting):
    // (130 − 30) × 2.
    let pawmi = print("PFL", "32");
    let landorus = with_energy(print("SSP", "110"), &[Fighting; 4]);
    let mut game = after(with_energy(pawmi, &[Lightning]), 0, landorus);
    game.step(&Action::Attack(1)).unwrap();
    assert_eq!(hits(&game, 0), vec![(Some(pawmi), 200)]);
}

#[test]
fn hide_prevents_damage_and_effects_on_heads() {
    // Elgyem TEF 73 Hide; turn 4 Munkidori Mind Bend (60, Confused).
    let s = setup(
        with_energy(elgyem(), &[Psychic]),
        with_energy(munkidori(), &[Psychic, Psychic]),
    );
    let mut game = flipped(&s, &Action::Attack(0), true);
    // 6 = damage prevented, 7 = effects prevented.
    assert_eq!(
        logged(&game, EventKind::Marker),
        vec![(0, Some(elgyem()), 6), (0, Some(elgyem()), 7)]
    );
    game.step(&Action::Attack(0)).unwrap();
    assert!(logged(&game, EventKind::Damage).is_empty());
    assert!(logged(&game, EventKind::Condition).is_empty());
    assert_eq!(active(&game, 0).rotation, None);

    let game = flipped(&s, &Action::Attack(0), false);
    assert!(logged(&game, EventKind::Marker).is_empty());
}

#[test]
fn iron_defense_prevents_damage_but_not_effects() {
    // Golett TEF 87 Iron Defense (heads); turn 4 Munkidori Mind Bend: no damage, still Confused.
    let s = setup(
        with_energy(golett(), &[Fighting]),
        with_energy(munkidori(), &[Psychic, Psychic]),
    );
    let mut game = flipped(&s, &Action::Attack(0), true);
    assert_eq!(
        logged(&game, EventKind::Marker),
        vec![(0, Some(golett()), 6)]
    );
    game.step(&Action::Attack(0)).unwrap();
    assert!(logged(&game, EventKind::Damage).is_empty());
    assert_eq!(
        logged(&game, EventKind::Condition),
        vec![(0, Some(golett()), 3)]
    );
}

#[test]
fn coated_attack_stops_only_basic_attackers() {
    // Dipplin SCR 13 Coated Attack; turn 4 a Basic (Charmander) does nothing to it.
    let dipplin_mon = with_energy(dipplin(), &[Grass]);
    let mut game = after(
        dipplin_mon.clone(),
        0,
        with_energy(charmander(), &[Fire, Fire]),
    );
    game.step(&Action::Attack(0)).unwrap();
    assert!(hits(&game, 0).is_empty());
    // A Stage 1 (Croconaw TEF 40 Reverse Thrust, 30) still hits.
    let croconaw = with_energy(print("TEF", "40"), &[Water]);
    let mut game = after(dipplin_mon, 0, croconaw);
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(hits(&game, 0), vec![(Some(dipplin()), 30)]);
}

#[test]
fn snotted_up_stops_the_defending_pokemon_attacking() {
    // Cubchoo BLK 25 Snotted Up: turn 4 no attack; turn 6 attacks are back.
    let fire_claws = with_energy(charmander(), &[Fire, Fire]);
    let mut game = after(with_energy(cubchoo(), &[Water]), 0, fire_claws);
    assert_eq!(
        logged(&game, EventKind::Marker),
        vec![(1, Some(charmander()), 0)]
    );
    assert!(!can_attack(&game));
    end_turns(&mut game, 2);
    assert_eq!(game.state.turn, 6);
    assert!(game.legal_actions().contains(&Action::Attack(0)));
    // Frosmoth TEF 46 Freezing Chill: "can't attack" means the same.
    let frosmoth = with_energy(print("TEF", "46"), &[Water, Water]);
    let game = after(frosmoth, 0, with_energy(kangaskhan(), &[Water; 3]));
    assert!(!can_attack(&game));
}

#[test]
fn sand_attack_can_stop_the_defending_attack() {
    // Sandygast TWM 91 Sand Attack; turn 4 their Charmander tries Fire Claws.
    let fire_claws = with_energy(charmander(), &[Fire, Fire]);
    let game = after(with_energy(sandygast(), &[Psychic]), 0, fire_claws);
    let turn4 = game.state.clone();
    let game = flipped(&turn4, &Action::Attack(0), false);
    assert!(hits(&game, 0).is_empty());
    assert_eq!(game.state.turn, 5);
    // The coin is the attacker's: player 1 flipped it.
    assert_eq!(logged(&game, EventKind::CoinFlip), vec![(1, None, 0)]);
    let game = flipped(&turn4, &Action::Attack(0), true);
    assert_eq!(hits(&game, 0), vec![(Some(sandygast()), 30)]);
}

#[test]
fn named_and_full_attack_locks() {
    // Virizion WHT 10 Emerald Blade: no attack at all during turn 5, back on turn 7.
    let virizion = with_energy(print("WHT", "10"), &[Grass, Grass, Grass]);
    let mut game = after(virizion, 1, InPlay::new(latias(), 0));
    end_turns(&mut game, 1);
    assert_eq!(game.state.turn, 5);
    assert!(!can_attack(&game));
    end_turns(&mut game, 2);
    assert!(game.legal_actions().contains(&Action::Attack(1)));

    // Koraidon ex ASC 121 Impact Blow: only Impact Blow is locked (marker value 1).
    let koraidon = with_energy(print("ASC", "121"), &[Fighting, Fighting, Fighting]);
    let mut game = after(koraidon, 1, InPlay::new(latias(), 0));
    assert_eq!(
        logged(&game, EventKind::Marker),
        vec![(0, Some(print("ASC", "121")), 1)]
    );
    end_turns(&mut game, 1);
    let legal = game.legal_actions();
    assert!(legal.contains(&Action::Attack(0)) && !legal.contains(&Action::Attack(1)));
    end_turns(&mut game, 2);
    let legal = game.legal_actions();
    assert!(legal.contains(&Action::Attack(0)) && legal.contains(&Action::Attack(1)));

    // Zacian 30C 106 Slashing Strike (its text has no full stop).
    let zacian = with_energy(print("30C", "106"), &[Metal, Metal, Metal]);
    let mut game = after(zacian, 1, InPlay::new(latias(), 0));
    end_turns(&mut game, 1);
    let legal = game.legal_actions();
    assert!(legal.contains(&Action::Attack(0)) && !legal.contains(&Action::Attack(1)));
}

#[test]
fn power_rush_locks_attacks_on_tails() {
    // Eternatus PFL 69 (130) and Raikou ex DLR 33 (200) Power Rush vs Mega Kangaskhan ex.
    for (card, types) in [
        (print("PFL", "69"), [Darkness; 3]),
        (print("DLR", "33"), [Lightning; 3]),
    ] {
        let s = setup(with_energy(card, &types), InPlay::new(kangaskhan(), 0));
        let mut tails = flipped(&s, &Action::Attack(1), false);
        assert_eq!(logged(&tails, EventKind::Marker), vec![(0, Some(card), 0)]);
        end_turns(&mut tails, 1);
        assert!(!can_attack(&tails));
        let mut heads = flipped(&s, &Action::Attack(1), true);
        assert!(logged(&heads, EventKind::Marker).is_empty());
        end_turns(&mut heads, 1);
        assert!(heads.legal_actions().contains(&Action::Attack(1)));
    }
}

#[test]
fn markers_end_when_the_pokemon_evolves() {
    // Cubchoo's Snotted Up on Seedot; on turn 4 its owner evolves it into Nuzleaf TEF 4.
    let nuzleaf = print("TEF", "4");
    let mut s = setup(
        with_energy(cubchoo(), &[Water]),
        with_energy(seedot(), &[Grass]),
    );
    s.players[1].hand = vec![nuzleaf];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(active(&game, 1).markers.len(), 1);
    assert!(!can_attack(&game));
    game.step(&Action::Evolve {
        card: nuzleaf,
        target: Slot::Active,
    })
    .unwrap();
    assert!(active(&game, 1).markers.is_empty());
    assert!(game.legal_actions().contains(&Action::Attack(0)));
}

#[test]
fn damage_mods_ignore_resistance_weakness_or_defender_effects() {
    // Landorus SSP 110 Buster Swing vs Chatot (Fighting Resistance): 130, not 100.
    let landorus = with_energy(print("SSP", "110"), &[Fighting; 4]);
    let mut game = Game::from_state(setup(landorus, InPlay::new(print("TEF", "132"), 0)), 1);
    game.step(&Action::Attack(1)).unwrap();
    assert_eq!(hits(&game, 1), vec![(Some(print("TEF", "132")), 130)]);
    // Medicham ex SCR 80 Yoga Kick vs Kangaskhan (weak to Fighting): 190, not 380.
    let medicham = with_energy(print("SCR", "80"), &[Fighting; 3]);
    let mut game = Game::from_state(setup(medicham, InPlay::new(kangaskhan(), 0)), 1);
    game.step(&Action::Attack(1)).unwrap();
    assert_eq!(hits(&game, 1), vec![(Some(kangaskhan()), 190)]);

    // Seedot with Rigidify (30 less): N's Zekrom ASC 155 Shred and Ledian PR-SV 133 Swift do 70.
    let rigid = with_energy(seedot(), &[Grass]);
    for (card, index) in [(print("ASC", "155"), 0), (print("PR-SV", "133"), 0)] {
        let mut game = after(rigid.clone(), 0, with_energy(card, &[Water; 3]));
        game.step(&Action::Attack(index)).unwrap();
        assert_eq!(hits(&game, 0), vec![(Some(seedot()), 70)]);
    }
    // Swift vs Golett (weak to Grass) under Iron Defense: no Weakness and no prevention.
    let s = setup(
        with_energy(golett(), &[Fighting]),
        with_energy(print("PR-SV", "133"), &[Grass, Grass]),
    );
    let mut game = flipped(&s, &Action::Attack(0), true);
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(hits(&game, 0), vec![(Some(golett()), 70)]);
}

#[test]
fn zero_base_damage_gets_no_bonus() {
    // After Black Belt's Training, Growl (0) still does nothing to Mega Kangaskhan ex.
    let mut s = setup(
        with_energy(chikorita(), &[Grass]),
        InPlay::new(kangaskhan(), 0),
    );
    s.players[0].hand = vec![black_belt()];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::PlayTrainer(black_belt())).unwrap();
    game.step(&Action::Attack(0)).unwrap();
    assert!(logged(&game, EventKind::Damage).is_empty());
    assert_eq!(
        logged(&game, EventKind::Marker),
        vec![(1, Some(kangaskhan()), 4)]
    );
}

#[test]
fn black_belts_training_adds_forty_to_an_active_ex_this_turn() {
    let trained = |mut s: State| {
        s.players[0].hand = vec![black_belt()];
        let mut game = Game::from_state(s, 1);
        game.step(&Action::PlayTrainer(black_belt())).unwrap();
        assert_eq!(game.state.flags.ex_attack_bonus, 40);
        game
    };
    let fire_claws = with_energy(charmander(), &[Fire, Fire]);
    // Charmander vs Mega Kangaskhan ex: 30 + 40.
    let mut game = trained(setup(fire_claws.clone(), InPlay::new(kangaskhan(), 0)));
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(hits(&game, 1), vec![(Some(kangaskhan()), 70)]);
    // The next turns have no bonus.
    assert_eq!(game.state.flags.ex_attack_bonus, 0);
    end_turns(&mut game, 1);
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(hits(&game, 1).last(), Some(&(Some(kangaskhan()), 30)));
    // Not a Pokémon ex: 30.
    let mut game = trained(setup(fire_claws, InPlay::new(charmander(), 0)));
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(hits(&game, 1), vec![(Some(charmander()), 30)]);

    // Fezandipiti ex Cruel Arrow: 100 + 40 into the Active ex, 100 into a Benched ex.
    let arrow = with_energy(print("ASC", "142"), &[Water; 3]);
    let mut game = trained(setup(arrow.clone(), InPlay::new(kangaskhan(), 0)));
    game.step(&Action::Attack(0)).unwrap();
    game.step(&theirs(Slot::Active)).unwrap();
    assert_eq!(hits(&game, 1), vec![(Some(kangaskhan()), 140)]);
    let mut s = setup(arrow, InPlay::new(charmander(), 0));
    s.players[1].bench.push(InPlay::new(kangaskhan(), 0));
    let mut game = trained(s);
    game.step(&Action::Attack(0)).unwrap();
    game.step(&theirs(Slot::Bench(0))).unwrap();
    assert_eq!(hits(&game, 1), vec![(Some(kangaskhan()), 100)]);
}

#[test]
fn binding_mochi_adds_forty_while_poisoned() {
    // Charmander with Binding Mochi PRE 95 vs Mega Kangaskhan ex.
    for (poisoned, dealt) in [(true, 70), (false, 30)] {
        let mut attacker = with_energy(charmander(), &[Fire, Fire]);
        attacker.tools = vec![print("PRE", "95")];
        attacker.poisoned = poisoned;
        let s = setup(attacker, InPlay::new(kangaskhan(), 0));
        let mut game = Game::from_state(s, 1);
        game.step(&Action::Attack(0)).unwrap();
        assert_eq!(hits(&game, 1), vec![(Some(kangaskhan()), dealt)]);
    }
}

#[test]
fn poison_and_retreat_lock() {
    // Pecharunt PR-SV 129 Poison Chain, Turtonator SCR 25 Ring of Fire (Burned) and
    // Team Rocket's Muk DRI 124 Gooped Up (Confused): the condition, then can't retreat.
    for (card, types, special) in [
        (print("PR-SV", "129"), [Darkness; 3], 0),
        (print("SCR", "25"), [Fire; 3], 1),
        (print("DRI", "124"), [Darkness; 3], 3),
    ] {
        let mut s = setup(
            with_energy(card, &types),
            with_energy(charmander(), &[Water]),
        );
        s.players[1].bench.push(InPlay::new(froakie(), 0));
        let mut game = Game::from_state(s, 1);
        game.step(&Action::Attack(0)).unwrap();
        let effects: Vec<(EventKind, i16)> = game
            .state
            .events
            .iter()
            .filter(|e| matches!(e.kind, EventKind::Condition | EventKind::Marker))
            .map(|e| (e.kind, e.value))
            .collect();
        assert_eq!(
            effects,
            vec![(EventKind::Condition, special), (EventKind::Marker, 2)]
        );
        assert_eq!(game.state.turn, 4);
        assert!(!can_retreat(&game));
    }
}

#[test]
fn shielded_pokemon_ignores_attack_effects_but_not_trainers() {
    // Elgyem (Hide, heads) with a Psychic Energy and a Benched Froakie.
    let mut s = setup(
        with_energy(elgyem(), &[Psychic]),
        with_energy(print("TEF", "102"), &[Darkness]),
    );
    s.players[0].bench.push(InPlay::new(froakie(), 0));
    let turn4 = flipped(&s, &Action::Attack(0), true).state;
    let energy = active_energy(&turn4);
    assert_eq!(energy.len(), 1);

    // Gastly TEF 102 Mysterious Beam (heads): no decision, the Energy stays.
    let game = flipped(&turn4, &Action::Attack(0), true);
    assert_eq!(game.state.turn, 5);
    assert_eq!(active_energy(&game.state), energy);

    // Crushing Hammer (heads) is a Trainer: it discards the Energy.
    let hammer = print("POR", "71");
    let mut s = turn4.clone();
    s.players[1].hand = vec![hammer];
    let mut game = flipped(&s, &Action::PlayTrainer(hammer), true);
    game.step(&theirs(Slot::Active)).unwrap();
    game.step(&Action::ChooseCard(energy[0])).unwrap();
    assert!(in_main(&game));
    assert!(active_energy(&game.state).is_empty());

    // Metagross CRI 61 Bounce Back: no damage, and Elgyem is not switched out.
    let mut s = turn4;
    s.players[1].active = Some(with_energy(print("CRI", "61"), &[Metal]));
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(game.state.turn, 5);
    assert!(hits(&game, 0).is_empty());
    assert_eq!(active(&game, 0).top_card(), elgyem());
}

fn active_energy(s: &State) -> Vec<CardId> {
    s.players[0].active.as_ref().unwrap().energy.clone()
}

fn scyther() -> CardId {
    print("TEF", "1")
}

/// https://compendium.pokegym.net/ruling/545/: the lock is on Slowking, whose attack is Seek
/// Inspiration, so it may copy the locked attack again.
#[test]
fn a_copied_attack_lock_does_not_filter_the_copy_next_time() {
    // Slowking SCR 58 Seek Inspiration copies Scyther's Slashing Strike ("this Pokémon can't use
    // Slashing Strike" during my next turn). On turn 5 the copy is still offered.
    let slowking = with_energy(print("SCR", "58"), &[Psychic, Water]);
    let mut s = setup(slowking, InPlay::new(kangaskhan(), 0));
    // The top card is the last: turn 3 discards a Scyther, turn 5 draws a Water, then discards one.
    s.players[0].deck = vec![scyther(), water(), scyther()];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(
        game.legal_actions(),
        vec![Action::Attack(0), Action::Attack(1)]
    );
    game.step(&Action::Attack(1)).unwrap();
    end_turns(&mut game, 1);
    assert_eq!(game.state.turn, 5);
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(
        game.legal_actions(),
        vec![Action::Attack(0), Action::Attack(1)]
    );
}

#[test]
fn memory_helix_attack_lock_is_kept_by_name() {
    // Mew ex 30C 66 uses Scyther's Slashing Strike from the Bench; next turn Mew may not use it,
    // but may still use Cut Up.
    let mut s = setup(
        with_energy(print("30C", "66"), &[Psychic, Psychic]),
        InPlay::new(kangaskhan(), 0),
    );
    s.players[0].bench.push(InPlay::new(scyther(), 0));
    let mut game = Game::from_state(s, 1);
    assert!(
        game.legal_actions()
            .contains(&Action::AttackWith { bench: 0, index: 1 })
    );
    game.step(&Action::AttackWith { bench: 0, index: 1 })
        .unwrap();
    end_turns(&mut game, 1);
    assert_eq!(game.state.turn, 5);
    let legal = game.legal_actions();
    assert!(!legal.contains(&Action::AttackWith { bench: 0, index: 1 }));
    assert!(legal.contains(&Action::AttackWith { bench: 0, index: 0 }));
}

#[test]
fn prevented_damage_to_the_active_draws_no_lucky_helmet() {
    // Elgyem TEF 73 (Lucky Helmet TWM 158) uses Hide on heads; Fezandipiti ex's Cruel Arrow
    // (100 to 1 of the opponent's Pokémon) at the Active does 0, so the Helmet draws nothing.
    let mut elgyem = with_energy(elgyem(), &[Psychic]);
    elgyem.tools = vec![print("TWM", "158")];
    let s = setup(
        elgyem,
        with_energy(print("ASC", "142"), &[Water, Water, Water]),
    );
    let helmet_draws = |game: &Game| {
        logged(game, EventKind::Draw)
            .into_iter()
            .filter(|d| d.0 == 0 && d.2 == 2)
            .count()
    };

    let mut game = flipped(&s, &Action::Attack(0), true);
    game.step(&Action::Attack(0)).unwrap();
    game.step(&theirs(Slot::Active)).unwrap();
    assert!(hits(&game, 0).is_empty());
    assert_eq!(helmet_draws(&game), 0);
    assert!(game.state.players[0].active.as_ref().unwrap().damage == 0);

    // Control: Hide fails (tails), the arrow knocks Elgyem out and the Helmet still draws 2.
    let mut game = flipped(&s, &Action::Attack(0), false);
    game.step(&Action::Attack(0)).unwrap();
    game.step(&theirs(Slot::Active)).unwrap();
    assert_eq!(hits(&game, 0).len(), 1);
    assert_eq!(helmet_draws(&game), 1);
}

#[test]
fn metal_block_takes_100_less_from_evolutions() {
    // Bronzong PBL 64 Metal Block (index 1, [M, M, C]): 120, and during their next turn it takes
    // 100 less damage from attacks from Evolution Pokémon (after Weakness and Resistance).
    let bronzong = || with_energy(print("PBL", "64"), &[Metal, Metal, Metal]);
    let reply = |attacker: InPlay, index: u8| {
        let mut game = Game::from_state(setup(bronzong(), attacker), 1);
        game.step(&Action::Attack(1)).unwrap();
        assert_eq!((game.state.turn, game.state.current), (4, 1));
        game.step(&Action::Attack(index)).unwrap();
        hits(&game, 0).first().map(|d| d.1)
    };
    // Dragapult ex (Stage 2) Phantom Dive 200 (index 1): 100 of it is left.
    let dragapult_ready = || with_energy(dragapult(), &[Fire, Psychic]);
    assert_eq!(reply(dragapult_ready(), 1), Some(100));
    // Jet Headbutt 70: nothing is left.
    assert_eq!(reply(dragapult_ready(), 0), None);
    // A Basic Pokémon is not an Evolution Pokémon.
    // (Team Rocket's Kangaskhan ex ASC 162, Wicked Impact 120: all of it.)
    let basic = with_energy(print("ASC", "162"), &[Water; 3]);
    assert_eq!(reply(basic, 1), Some(120));
}

#[test]
fn metal_defender_removes_the_weakness_for_the_next_turn() {
    // Archaludon ex SSP 130 (weak to Fire): their Charmander does 30, not 60, during their next turn.
    let fire_two = || with_energy(charmander(), &[Fire, Fire]);
    let mut s = setup(
        with_energy(print("SSP", "130"), &[Metal, Metal, Metal]),
        fire_two(),
    );
    s.players[1].bench = vec![fire_two()];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(0)).unwrap();
    game.step(&choose_slot(Side::Mine, Slot::Bench(0))).unwrap();
    assert_eq!(game.state.turn, 4);
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(hits(&game, 0), vec![(Some(print("SSP", "130")), 30)]);

    // Control: without the marker the Weakness doubles it.
    let s = setup(fire_two(), with_energy(print("SSP", "130"), &[]));
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(hits(&game, 1), vec![(Some(print("SSP", "130")), 60)]);
}

#[test]
fn crown_opal_blocks_basic_non_colorless() {
    // Terapagos ex SCR 128 Crown Opal (180) on Reshiram ex WHT 20 (Basic Fire, 230 HP).
    let terapagos = with_energy(print("SCR", "128"), &[Grass, Water, Lightning]);
    let reshiram = with_energy(print("WHT", "20"), &[Fire, Fire]);
    let mut game = Game::from_state(setup(terapagos.clone(), reshiram), 1);
    game.step(&Action::Attack(1)).unwrap();
    assert_eq!(damage_on(&game, 1, Slot::Active), 180);
    let opal = MarkerKind::PreventDamageFromBasicNonColorless;
    let me = game.state.players[0].active.as_ref().unwrap();
    assert_eq!(
        me.markers,
        vec![Marker {
            kind: opal,
            turn: 4
        }]
    );
    // Their next turn: Reshiram ex's Slash (50) does nothing; the turn after, all of it.
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(damage_on(&game, 0, Slot::Active), 0);
    game.step(&Action::EndTurn).unwrap();
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(damage_on(&game, 0, Slot::Active), 50);
    // The marker in their turn: a Basic Colorless Patrat WHT 72 (Gnaw 10) and a Stage 1 Fire
    // Charmeleon ASC 21 (Heat Blast 50) do all of their damage.
    let hit = |attacker: InPlay, index: u8| {
        let mut shielded = terapagos.clone();
        shielded.markers = vec![Marker {
            kind: opal,
            turn: 4,
        }];
        let mut s = setup(shielded, attacker);
        (s.turn, s.current) = (4, 1);
        let mut game = Game::from_state(s, 1);
        game.step(&Action::Attack(index)).unwrap();
        damage_on(&game, 0, Slot::Active)
    };
    assert_eq!(hit(with_energy(print("WHT", "72"), &[Fire]), 1), 10);
    assert_eq!(hit(with_energy(print("ASC", "21"), &[Fire, Fire]), 0), 50);
    assert_eq!(hit(with_energy(charmander(), &[Fire, Fire]), 0), 0);
}

#[test]
fn overwriting_bolt_makes_the_defender_weak_to_lightning_until_the_end_of_my_next_turn() {
    // Pikachu 30C 40: 10 damage; the Defending Pokémon (Mega Kangaskhan ex, weak to Fighting)
    // is weak to Lightning during turn 4 and my turn 5 (x2), but not on turn 7.
    let pikachu = || with_energy(print("30C", "40"), &[Lightning]);
    let mut game = after(pikachu(), 0, with_energy(kangaskhan(), &[]));
    // Its own damage is dealt before the Weakness changes.
    assert_eq!(hits(&game, 1), vec![(Some(kangaskhan()), 10)]);
    // One marker for the opponent's next turn and one for mine, both in the Weakness column
    // (value 12).
    let marked = logged(&game, EventKind::Marker);
    assert_eq!(marked, vec![(1, Some(kangaskhan()), 12); 2]);
    end_turns(&mut game, 1);
    assert_eq!(game.state.turn, 5);
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(hits(&game, 1).last(), Some(&(Some(kangaskhan()), 20)));

    // On turn 7 the markers of turns 4 and 5 are gone.
    let mut game = after(pikachu(), 0, with_energy(kangaskhan(), &[]));
    end_turns(&mut game, 3);
    assert_eq!(game.state.turn, 7);
    assert!(active(&game, 1).markers.is_empty());
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(hits(&game, 1).last(), Some(&(Some(kangaskhan()), 10)));

    // It ends when the Pokémon leaves the Active Spot (Switch).
    let mut s = setup(pikachu(), with_energy(kangaskhan(), &[]));
    s.players[1].bench.push(InPlay::new(froakie(), 0));
    s.players[1].hand = vec![switch()];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(0)).unwrap();
    game.step(&Action::PlayTrainer(switch())).unwrap();
    game.step(&mine(Slot::Bench(0))).unwrap();
    let benched = &game.state.players[1].bench[0];
    assert_eq!(benched.top_card(), kangaskhan());
    assert!(benched.markers.is_empty());
}

#[test]
fn now_youre_in_my_power_makes_the_defenders_weakness_colorless() {
    // Oranguru SSP 156 (Colorless) [C]: the Defending Pokémon's Weakness is Colorless during
    // turn 4 and my turn 5. Mega Kangaskhan ex is weak to Fighting only; Smack (index 1) does 80.
    let oranguru = || with_energy(print("SSP", "156"), &[Water, Water, Water]);
    let mut game = after(oranguru(), 0, with_energy(kangaskhan(), &[]));
    assert!(hits(&game, 1).is_empty());
    // One marker for each of the two turns, in the Weakness column (value 12).
    assert_eq!(
        logged(&game, EventKind::Marker),
        vec![(1, Some(kangaskhan()), 12); 2]
    );
    end_turns(&mut game, 1);
    assert_eq!(game.state.turn, 5);
    game.step(&Action::Attack(1)).unwrap();
    assert_eq!(hits(&game, 1), vec![(Some(kangaskhan()), 160)]);

    // On turn 7 the markers are gone: no Weakness to Colorless any more.
    let mut game = after(oranguru(), 0, with_energy(kangaskhan(), &[]));
    end_turns(&mut game, 3);
    assert_eq!(game.state.turn, 7);
    assert!(active(&game, 1).markers.is_empty());
    game.step(&Action::Attack(1)).unwrap();
    assert_eq!(hits(&game, 1), vec![(Some(kangaskhan()), 80)]);

    // A Pokémon with no printed Weakness takes x2 as well (Dragapult ex).
    let mut game = after(oranguru(), 0, with_energy(dragapult(), &[]));
    end_turns(&mut game, 1);
    game.step(&Action::Attack(1)).unwrap();
    assert_eq!(hits(&game, 1), vec![(Some(dragapult()), 160)]);
}

fn attach_targets(game: &Game, card: CardId) -> Vec<Slot> {
    game.legal_actions()
        .into_iter()
        .filter_map(|a| match a {
            Action::AttachEnergy { card: c, target } if c == card => Some(target),
            _ => None,
        })
        .collect()
}

#[test]
fn corrosive_shards_poisons_and_stops_energy_from_hand_to_that_pokemon_next_turn() {
    // Glimmora SSP 115 (20): their Active is Poisoned; during their next turn no Energy goes
    // from their hand to it. A Benched Pokémon still gets the manual attachment.
    let make = || {
        let mut s = setup(
            with_energy(print("SSP", "115"), &[Water]),
            with_energy(charmander(), &[Water]),
        );
        s.players[1].bench = vec![InPlay::new(froakie(), 0)];
        s.players[1].hand = vec![water()];
        Game::from_state(s, 1)
    };
    let mut game = make();
    game.step(&Action::Attack(0)).unwrap();
    assert!(active(&game, 1).poisoned);
    // The "other markers" column (value 9).
    assert_eq!(
        logged(&game, EventKind::Marker),
        vec![(1, Some(charmander()), 9)]
    );
    assert_eq!(attach_targets(&game, water()), vec![Slot::Bench(0)]);

    // They retreat: the marker was on that Pokémon, which has left the Active Spot, so it can
    // get Energy again; the new Active was never marked.
    game.step(&Action::Retreat { to: 0 }).unwrap();
    assert!(game.state.players[1].bench[0].markers.is_empty());
    let targets = attach_targets(&game, water());
    assert!(targets.contains(&Slot::Active) && targets.contains(&Slot::Bench(0)));

    // Their turn after that: the marker is gone.
    let mut game = make();
    game.step(&Action::Attack(0)).unwrap();
    end_turns(&mut game, 2);
    assert_eq!(game.state.turn, 6);
    assert!(active(&game, 1).markers.is_empty());
    let targets = attach_targets(&game, water());
    assert!(targets.contains(&Slot::Active) && targets.contains(&Slot::Bench(0)));
}

#[test]
fn corrosive_shards_also_stops_attach_effects_from_the_hand() {
    // Iono's Bellibolt ex JTG 53 (Electric Streamer, as often as you like) is their Active and
    // marked: its Ability offers only the Benched Iono's Pokémon, and is not offered at all
    // when there is none (it could only do nothing again and again).
    let lightning = energy(Lightning);
    let make = |bench: Vec<InPlay>| {
        let mut s = setup(
            with_energy(print("SSP", "115"), &[Water]),
            with_energy(print("JTG", "53"), &[Water]),
        );
        s.players[1].bench = bench;
        s.players[1].hand = vec![lightning, lightning];
        let mut game = Game::from_state(s, 1);
        game.step(&Action::Attack(0)).unwrap();
        game
    };
    let mut game = make(vec![InPlay::new(print("JTG", "55"), 0)]);
    assert!(can_use(&game, Slot::Active));
    game.step(&use_ability(Slot::Active)).unwrap();
    assert_eq!(game.legal_actions(), vec![mine_slot(Slot::Bench(0))]);
    game.step(&mine_slot(Slot::Bench(0))).unwrap();
    game.step(&Action::ChooseCard(lightning)).unwrap();
    assert_eq!(game.state.players[1].bench[0].energy, vec![lightning]);
    assert!(active(&game, 1).energy == vec![water()]);

    let game = make(vec![InPlay::new(froakie(), 0)]);
    assert!(!can_use(&game, Slot::Active));
    let game = make(vec![]);
    assert!(!can_use(&game, Slot::Active));
}

#[test]
fn no_energy_from_hand_also_stops_an_attack_that_attaches_from_the_hand() {
    // Gorebyss DRI 56 (Crescendo Wave) carries the marker during this turn: its `AttachAny` from
    // the hand asks nothing, the hand stays, only the Energy already attached counts (30).
    let marker = Marker {
        kind: MarkerKind::NoEnergyFromHand,
        turn: 3,
    };
    let mut gorebyss = with_energy(print("DRI", "56"), &[Water]);
    gorebyss.markers.push(marker);
    let mut s = setup(gorebyss, InPlay::new(kangaskhan(), 0));
    s.players[0].hand = vec![water(), water()];
    let mut game = Game::from_state(s.clone(), 1);
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(game.state.players[0].hand, vec![water(), water()]);
    assert_eq!(hits(&game, 1), vec![(Some(kangaskhan()), 30)]);
    // The same Pokémon without the marker is asked (see the Crescendo Wave test).
    s.players[0].active.as_mut().unwrap().markers.clear();
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(0)).unwrap();
    assert!(!game.legal_actions().is_empty() && game.state.pending.len() == 1);
}

#[test]
fn a_forever_marker_ends_when_its_pokemon_retreats() {
    // Charmander carries a marker that lasts until it leaves the Active Spot (`u16::MAX`, Blaze
    // Blitz's lock); it retreats, and on the Bench the marker is gone.
    let mut marked = with_energy(charmander(), &[Fire]);
    marked.markers.push(Marker {
        kind: MarkerKind::CantUseAttack("Ember"),
        turn: u16::MAX,
    });
    let mut s = setup(marked, InPlay::new(dragapult(), 0));
    s.players[0].bench = vec![InPlay::new(froakie(), 0)];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Retreat { to: 0 }).unwrap();
    let me = &game.state.players[0];
    assert_eq!(me.active.as_ref().unwrap().top_card(), froakie());
    assert_eq!(me.bench[0].top_card(), charmander());
    assert!(me.bench[0].markers.is_empty());
}
