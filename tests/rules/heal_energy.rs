//! Healing, and discarding or moving Energy (templates in `src/templates/`).

use crate::common::*;
use pkm_engine::actions::Action;
use pkm_engine::cards::EnergyType::{Fire, Grass, Lightning, Psychic, Water};
use pkm_engine::cards::{CardId, EnergyType, all_cards};
use pkm_engine::effects::PromptKind;
use pkm_engine::game::Game;
use pkm_engine::observe::effect_prompt;
use pkm_engine::state::{EventKind, InPlay, Slot, State};
use pkm_engine::testing::{energy, logged, options, print};

fn trevenant() -> CardId {
    print("TWM", "13")
}

fn boomerang() -> CardId {
    print("TWM", "166")
}

/// Plays attack `index` of the Active; returns the game (paused at a decision, if any).
fn attack(s: State, index: u8) -> Game {
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(index)).unwrap();
    game
}

/// A legal card with an attack printing exactly `text`: (card, attack index, Energy that pays
/// the attack, Colorless as Water).
fn user_of(text: &str) -> (CardId, u8, Vec<EnergyType>) {
    for c in all_cards().iter().filter(|c| c.legal) {
        if let Some(i) = c.attacks.iter().position(|a| a.text == text) {
            let paid = c.attacks[i].cost.iter();
            let types = paid
                .map(|&t| if t == EnergyType::Colorless { Water } else { t })
                .collect();
            return (c.id, i as u8, types);
        }
    }
    panic!("no card prints {text}");
}

fn damage_of(game: &Game, player: usize, slot: Slot) -> u16 {
    game.state.players[player].slot(slot).unwrap().damage
}

fn heals(game: &Game) -> Vec<(u8, Option<CardId>, i16)> {
    logged(game, EventKind::Heal)
}

fn energy_of(game: &Game, player: usize, slot: Slot) -> Vec<CardId> {
    game.state.players[player]
        .slot(slot)
        .unwrap()
        .energy
        .clone()
}

#[test]
fn giga_drain_heals_what_it_dealt() {
    // Trevenant TWM 13 (50 damage) vs Charmander: no Weakness, 70 damage -> 20, healed 50.
    let mut attacker = with_energy(trevenant(), &[Grass, Water]);
    attacker.damage = 70;
    let game = attack(setup(attacker, with_energy(charmander(), &[])), 0);
    assert_eq!(damage_of(&game, 0, Slot::Active), 20);
    assert_eq!(heals(&game), vec![(0, Some(trevenant()), 50)]);

    // Healing never goes below 0: 20 damage heals only 20.
    let mut attacker = with_energy(trevenant(), &[Grass, Water]);
    attacker.damage = 20;
    let game = attack(setup(attacker, with_energy(charmander(), &[])), 0);
    assert_eq!(damage_of(&game, 0, Slot::Active), 0);
    assert_eq!(heals(&game), vec![(0, Some(trevenant()), 20)]);

    // The damage after Weakness counts: Kingambit PR-SV 113 is weak to Grass (50 x2 = 100).
    let mut attacker = with_energy(trevenant(), &[Grass, Water]);
    attacker.damage = 120;
    let game = attack(setup(attacker, with_energy(print("PR-SV", "113"), &[])), 0);
    assert_eq!(damage_of(&game, 1, Slot::Active), 100);
    assert_eq!(heals(&game), vec![(0, Some(trevenant()), 100)]);

    // Nothing dealt (no damage on the attacker needed): no Heal event.
    let game = attack(
        setup(
            with_energy(trevenant(), &[Grass, Water]),
            with_energy(charmander(), &[]),
        ),
        0,
    );
    assert!(heals(&game).is_empty());
}

#[test]
fn heal_templates() {
    // Sinistcha ex TWM 23 Matcha Splash (30 from each of my Pokémon): Active 20, Bench 50.
    let mut s = setup(
        with_energy(print("TWM", "23"), &[Grass, Water]),
        with_energy(charmander(), &[]),
    );
    s.players[0].active.as_mut().unwrap().damage = 20;
    let mut b = InPlay::new(charmander(), 0);
    b.damage = 50;
    s.players[0].bench = vec![b];
    let game = attack(s, 1);
    assert_eq!(damage_of(&game, 0, Slot::Active), 0);
    assert_eq!(damage_of(&game, 0, Slot::Bench(0)), 20);
    let values: Vec<i16> = heals(&game).iter().map(|h| h.2).collect();
    assert_eq!(values, vec![20, 30]);

    // Flabébé TWM 86 Bind Wound (30 from 1 of my Pokémon): only damaged Pokémon are offered.
    let mut s = setup(
        with_energy(print("TWM", "86"), &[Water]),
        with_energy(charmander(), &[]),
    );
    let mut damaged = InPlay::new(charmander(), 0);
    damaged.damage = 50;
    s.players[0].bench = vec![InPlay::new(charmander(), 0), damaged];
    let mut game = attack(s, 0);
    assert_eq!(
        effect_prompt(&game.state).map(|p| p.kind),
        Some(PromptKind::Heal)
    );
    assert_eq!(game.legal_actions(), vec![mine(Slot::Bench(1))]);
    game.step(&mine(Slot::Bench(1))).unwrap();
    assert_eq!(damage_of(&game, 0, Slot::Bench(1)), 20);
    assert_eq!(heals(&game), vec![(0, Some(charmander()), 30)]);
    // Nobody damaged: no decision at all.
    let s = setup(
        with_energy(print("TWM", "86"), &[Water]),
        with_energy(charmander(), &[]),
    );
    let game = attack(s, 0);
    assert!(effect_prompt(&game.state).is_none());
    assert!(heals(&game).is_empty());

    // Sprigatito ex PR-SV 87 Magical Leaf (30 from this Pokémon) at 10 damage heals 10; at 0 nothing.
    let sprigatito = || with_energy(print("PR-SV", "87"), &[Grass, Water, Water]);
    let mut attacker = sprigatito();
    attacker.damage = 10;
    let game = attack(setup(attacker, with_energy(froakie(), &[])), 1);
    assert_eq!(heals(&game), vec![(0, Some(print("PR-SV", "87")), 10)]);
    let game = attack(setup(sprigatito(), with_energy(froakie(), &[])), 1);
    assert!(heals(&game).is_empty());

    // Two cards of the family with different numbers: "Heal 10 ..." and "Heal 20 ... from this Pokémon".
    for n in [10u16, 20] {
        let (card, index, types) = user_of(&format!("Heal {n} damage from this Pokémon."));
        let mut attacker = with_energy(card, &types);
        attacker.damage = attacker.printed_hp() - 10;
        let hurt = attacker.damage;
        let game = attack(setup(attacker, with_energy(kangaskhan(), &[])), index);
        assert_eq!(heals(&game), vec![(0, Some(card), n as i16)]);
        assert_eq!(damage_of(&game, 0, Slot::Active), hurt - n);
    }

    // Healing keeps Special Conditions.
    let mut attacker = sprigatito();
    attacker.damage = 40;
    attacker.poisoned = true;
    let game = attack(setup(attacker, with_energy(froakie(), &[])), 1);
    assert!(game.state.players[0].active.as_ref().unwrap().poisoned);
}

#[test]
fn shining_feathers_heals_each_of_my_pokemon() {
    // Ethan's Ho-Oh ex DRI 39 (50 from each): Active 30 -> 0, Bench 80 -> 30, undamaged Bench stays.
    let mut s = setup(
        with_energy(print("DRI", "39"), &[Fire, Fire, Fire, Fire]),
        with_energy(kangaskhan(), &[]),
    );
    s.players[0].active.as_mut().unwrap().damage = 30;
    let mut hurt = InPlay::new(charmander(), 0);
    hurt.damage = 80;
    s.players[0].bench = vec![hurt, InPlay::new(froakie(), 0)];
    let game = attack(s, 0);
    assert_eq!(damage_of(&game, 0, Slot::Active), 0);
    assert_eq!(damage_of(&game, 0, Slot::Bench(0)), 30);
    let values: Vec<i16> = heals(&game).iter().map(|h| h.2).collect();
    assert_eq!(values, vec![30, 50]);
    // The opponent's Pokémon are not healed.
    assert!(heals(&game).iter().all(|h| h.0 == 0));
}

#[test]
fn discard_energy_from_this_asks_which() {
    // Glalie TWM 52 Crazy Headbutt (an Energy): [Water, Water, Psychic] -> distinct options.
    let glalie = with_energy(print("TWM", "52"), &[Water, Water, Psychic]);
    let mut game = attack(setup(glalie, with_energy(kangaskhan(), &[])), 1);
    assert_eq!(
        effect_prompt(&game.state).map(|p| p.kind),
        Some(PromptKind::DiscardEnergy)
    );
    assert_eq!(
        options(&game),
        (sorted(vec![water(), energy(Psychic)]), false)
    );
    game.step(&Action::ChooseCard(energy(Psychic))).unwrap();
    assert!(game.state.effects.is_empty());
    assert_eq!(energy_of(&game, 0, Slot::Active), vec![water(), water()]);
    assert_eq!(logged(&game, EventKind::Discard).len(), 1);

    // Armarouge ex PR-SV 105 (a Fire Energy): one option is still asked; Water stays.
    let fire = energy(Fire);
    let armarouge = with_energy(print("PR-SV", "105"), &[Fire, Fire, Water]);
    let mut game = attack(setup(armarouge, with_energy(froakie(), &[])), 0);
    assert_eq!(game.legal_actions(), vec![Action::ChooseCard(fire)]);
    game.step(&Action::ChooseCard(fire)).unwrap();
    assert_eq!(energy_of(&game, 0, Slot::Active), vec![fire, water()]);
}

#[test]
fn discard_count_energy_asks_for_each_card() {
    // Two cards of the family with different numbers: "Discard 2 Energy" and "Discard 3 Energy".
    for n in [2usize, 3] {
        let (card, index, mut types) = user_of(&format!("Discard {n} Energy from this Pokémon."));
        types.push(Water);
        let attacker = with_energy(card, &types);
        let mut game = attack(setup(attacker, with_energy(kangaskhan(), &[])), index);
        for k in 0..n {
            assert_eq!(
                effect_prompt(&game.state).map(|p| (p.kind, p.count, p.max)),
                Some((PromptKind::DiscardEnergy, k as u8, n as u8))
            );
            let pick = game.legal_actions()[0].clone();
            game.step(&pick).unwrap();
        }
        assert!(effect_prompt(&game.state).is_none());
        // Player 1's Active may be Knocked Out: count player 0's Discard events only.
        let mine = logged(&game, EventKind::Discard);
        assert_eq!(mine.iter().filter(|d| d.0 == 0).count(), n);
        assert_eq!(game.state.players[0].discard.len(), n);
    }
}

#[test]
fn boomerang_returns_after_discard_energy_this() {
    // Glalie with [Boomerang, Water, Water]: discard Boomerang, it is back after the attack.
    let glalie = with_energy(print("TWM", "52"), &[Water, Water]);
    let mut glalie = glalie;
    glalie.energy.insert(0, boomerang());
    let mut game = attack(setup(glalie, with_energy(kangaskhan(), &[])), 1);
    game.step(&Action::ChooseCard(boomerang())).unwrap();
    let left = energy_of(&game, 0, Slot::Active);
    assert!(left.contains(&boomerang()), "{left:?}");
    assert_eq!(left.len(), 3);
    assert!(game.state.players[0].discard.is_empty());
}

#[test]
fn volt_cyclone_moves_an_energy_to_the_bench() {
    // Iron Thorns ex TWM 77 [Lightning, Water, Water], Bench [Charmander].
    let thorns = || with_energy(print("TWM", "77"), &[Lightning, Water, Water]);
    let mut s = setup(thorns(), with_energy(kangaskhan(), &[]));
    s.players[0].bench = vec![InPlay::new(charmander(), 0)];
    let mut game = attack(s, 0);
    assert_eq!(
        effect_prompt(&game.state).map(|p| (p.kind, p.count, p.max)),
        Some((PromptKind::MoveEnergy, 0, 2))
    );
    assert_eq!(
        options(&game),
        (sorted(vec![energy(Lightning), water()]), false)
    );
    game.step(&Action::ChooseCard(energy(Lightning))).unwrap();
    assert_eq!(
        effect_prompt(&game.state).map(|p| (p.kind, p.count)),
        Some((PromptKind::MoveEnergy, 1))
    );
    assert_eq!(game.legal_actions(), vec![mine(Slot::Bench(0))]);
    game.step(&mine(Slot::Bench(0))).unwrap();
    assert_eq!(energy_of(&game, 0, Slot::Bench(0)), vec![energy(Lightning)]);
    assert_eq!(energy_of(&game, 0, Slot::Active), vec![water(), water()]);
    assert_eq!(
        logged(&game, EventKind::Attach),
        vec![(0, Some(energy(Lightning)), 0)]
    );
    // No Bench: no decision.
    let game = attack(setup(thorns(), with_energy(kangaskhan(), &[])), 0);
    assert!(effect_prompt(&game.state).is_none());
    assert_eq!(energy_of(&game, 0, Slot::Active).len(), 3);
}

#[test]
fn icicle_loop_puts_an_energy_into_the_hand() {
    // Chien-Pao SSP 56 [Water x3]: one option; the Energy goes to the hand, publicly.
    let chien = with_energy(print("SSP", "56"), &[Water, Water, Water]);
    let mut game = attack(setup(chien, with_energy(kangaskhan(), &[])), 0);
    assert_eq!(game.legal_actions(), vec![Action::ChooseCard(water())]);
    game.step(&Action::ChooseCard(water())).unwrap();
    assert_eq!(energy_of(&game, 0, Slot::Active).len(), 2);
    assert_eq!(game.state.players[0].hand, vec![water()]);
    assert_eq!(
        logged(&game, EventKind::ToHand),
        vec![(0, Some(water()), 0)]
    );
}

#[test]
fn discard_all_energy_from_this_takes_everything() {
    let (card, index, types) = user_of("Discard all Energy from this Pokémon.");
    let attacker = with_energy(card, &types);
    let game = attack(setup(attacker, with_energy(kangaskhan(), &[])), index);
    let left = game.state.players[0]
        .active
        .as_ref()
        .map(|a| a.energy.len());
    assert_ne!(left, Some(types.len()));
    assert_eq!(game.state.players[0].discard.len(), types.len());
}

#[test]
fn torrential_pump_may_shuffle_three_for_bench_damage() {
    // Wellspring Mask Ogerpon ex TWM 64 [Water x3]: Yes / Done.
    let pump = |n: usize| with_energy(print("TWM", "64"), &vec![Water; n]);
    let mut s = setup(pump(3), with_energy(kangaskhan(), &[]));
    s.players[1].bench = vec![InPlay::new(kangaskhan(), 0)];
    let mut game = attack(s.clone(), 1);
    assert_eq!(game.legal_actions(), vec![Action::Yes, Action::Done]);
    let deck_before = game.state.players[0].deck.len();
    game.step(&Action::Yes).unwrap();
    // Which 3 is the player's choice, one card at a time.
    assert_eq!(game.legal_actions(), vec![Action::ChooseCard(water())]);
    assert_eq!(
        effect_prompt(&game.state).unwrap().kind,
        PromptKind::DiscardEnergy
    );
    for _ in 0..3 {
        game.step(&Action::ChooseCard(water())).unwrap();
    }
    assert!(energy_of(&game, 0, Slot::Active).is_empty());
    assert_eq!(game.state.players[0].deck.len(), deck_before + 3);
    assert_eq!(logged(&game, EventKind::Shuffle).len(), 1);
    assert_eq!(game.legal_actions(), vec![theirs(Slot::Bench(0))]);
    game.step(&theirs(Slot::Bench(0))).unwrap();
    assert_eq!(damage_of(&game, 1, Slot::Bench(0)), 120);
    assert_eq!(game.state.turn, 4);

    // With 5 attached the player picks which 3 go: keep the two Water, shuffle the Fire.
    let mut s5 = s.clone();
    s5.players[0].active = Some(InPlay::new(print("TWM", "64"), 0));
    s5.players[0].active.as_mut().unwrap().energy = vec![
        energy(Water),
        energy(Water),
        energy(Fire),
        energy(Fire),
        energy(Fire),
    ];
    let total = s5.cards_of(0).len();
    let mut game = attack(s5, 1);
    game.step(&Action::Yes).unwrap();
    let both = [
        Action::ChooseCard(energy(Water)),
        Action::ChooseCard(energy(Fire)),
    ];
    assert!(game.legal_actions().iter().all(|a| both.contains(a)));
    assert_eq!(game.legal_actions().len(), 2);
    for _ in 0..3 {
        game.step(&Action::ChooseCard(energy(Fire))).unwrap();
    }
    assert_eq!(energy_of(&game, 0, Slot::Active), vec![energy(Water); 2]);
    assert_eq!(game.state.cards_of(0).len(), total);
    game.step(&theirs(Slot::Bench(0))).unwrap();
    assert_eq!(damage_of(&game, 1, Slot::Bench(0)), 120);

    // Done: the 100 to the Active only, Energy stays, no bench damage, the turn passes.
    let mut game = attack(s.clone(), 1);
    game.step(&Action::Done).unwrap();
    assert_eq!(game.state.turn, 4);
    assert_eq!(energy_of(&game, 0, Slot::Active).len(), 3);
    assert_eq!(damage_of(&game, 1, Slot::Bench(0)), 0);
    assert_eq!(damage_of(&game, 1, Slot::Active), 100);
}

#[test]
fn energy_cards_are_conserved_by_the_energy_ops() {
    // Moving, discarding and shuffling never lose or duplicate a card (`cards_of`).
    let mut s = setup(
        with_energy(print("TWM", "77"), &[Lightning, Water, Water]),
        with_energy(kangaskhan(), &[]),
    );
    s.players[0].bench = vec![InPlay::new(charmander(), 0)];
    let total = s.cards_of(0).len();
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(0)).unwrap();
    game.step(&Action::ChooseCard(water())).unwrap();
    // The Energy waits in the frame while the destination is chosen.
    assert_eq!(game.state.cards_of(0).len(), total);
    game.step(&mine(Slot::Bench(0))).unwrap();
    assert_eq!(game.state.cards_of(0).len(), total);
}
