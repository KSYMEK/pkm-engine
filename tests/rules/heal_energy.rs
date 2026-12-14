//! Healing, and discarding or moving Energy (templates in `src/templates/`).

use crate::common::*;
use pkm_engine::actions::{Action, Side};
use pkm_engine::cards::EnergyType::{Fire, Grass, Lightning, Psychic, Water};
use pkm_engine::cards::{CardId, EnergyType, all_cards};
use pkm_engine::effects::PromptKind;
use pkm_engine::game::Game;
use pkm_engine::observe::effect_prompt;
use pkm_engine::state::{EventKind, InPlay, Rotation, Slot, State};
use pkm_engine::testing::{energy, in_main, logged, options, print};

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

    // Alolan Exeggutor 30C 2 Mega Drain: the same text without the final period (150, heal 50).
    let mut exeggutor = with_energy(print("30C", "2"), &[Grass, Water, Water, Water]);
    exeggutor.damage = 80;
    let game = attack(setup(exeggutor, with_energy(charmander(), &[])), 0);
    assert_eq!(heals(&game), vec![(0, Some(print("30C", "2")), 50)]);
    assert_eq!(damage_of(&game, 0, Slot::Active), 30);
}

#[test]
fn healing_wrapping_heals_each_basic() {
    // Leavanny WHT 3 (Evolution) heals 100 from each of my Basic Pokémon, Active and Bench; its own
    // damage and other Evolutions stay.
    let mut leavanny = with_energy(print("WHT", "3"), &[Grass]);
    leavanny.damage = 50;
    let mut s = setup(leavanny, with_energy(kangaskhan(), &[]));
    let mut basic = InPlay::new(charmander(), 0);
    basic.damage = 130;
    let mut evolved = InPlay::new(dragapult(), 0);
    evolved.cards = vec![print("TWM", "128"), print("TWM", "129"), dragapult()];
    evolved.damage = 90;
    let mut light = InPlay::new(froakie(), 0);
    light.damage = 30;
    s.players[0].bench = vec![basic, evolved, light];
    let game = attack(s, 0);
    assert_eq!(damage_of(&game, 0, Slot::Active), 50);
    assert_eq!(damage_of(&game, 0, Slot::Bench(0)), 30);
    assert_eq!(damage_of(&game, 0, Slot::Bench(1)), 90);
    assert_eq!(damage_of(&game, 0, Slot::Bench(2)), 0);
    let values: Vec<i16> = heals(&game).iter().map(|h| h.2).collect();
    assert_eq!(values, vec![100, 30]);
    // Nobody damaged: no Heal event.
    let game = attack(
        setup(
            with_energy(print("WHT", "3"), &[Grass]),
            with_energy(kangaskhan(), &[]),
        ),
        0,
    );
    assert!(heals(&game).is_empty());
}

#[test]
fn soothing_melody_heals_a_benched_psychic_pokemon() {
    // Meloetta PFL 40: 120 from 1 of my Benched Psychic Pokémon; only damaged Psychic ones count.
    let (psychic_a, psychic_b) = (print("SSP", "76"), print("PFL", "40"));
    let mut s = setup(
        with_energy(print("PFL", "40"), &[Psychic]),
        with_energy(kangaskhan(), &[]),
    );
    let mut hurt_psychic = InPlay::new(psychic_a, 0);
    hurt_psychic.damage = 150;
    let mut hurt_fire = InPlay::new(charmander(), 0);
    hurt_fire.damage = 50;
    let mut other_psychic = InPlay::new(psychic_b, 0);
    other_psychic.damage = 20;
    s.players[0].bench = vec![
        hurt_fire,
        hurt_psychic,
        other_psychic,
        InPlay::new(psychic_b, 0),
    ];
    s.players[0].active.as_mut().unwrap().damage = 40;
    let mut game = attack(s, 0);
    assert_eq!(
        effect_prompt(&game.state).map(|p| p.kind),
        Some(PromptKind::Heal)
    );
    assert_eq!(
        game.legal_actions(),
        vec![mine(Slot::Bench(1)), mine(Slot::Bench(2))]
    );
    game.step(&mine(Slot::Bench(1))).unwrap();
    assert_eq!(damage_of(&game, 0, Slot::Bench(1)), 30);
    assert_eq!(damage_of(&game, 0, Slot::Active), 40);
    assert_eq!(heals(&game), vec![(0, Some(psychic_a), 120)]);
    // No damaged Psychic Pokémon on the Bench: no decision.
    let mut s = setup(
        with_energy(print("PFL", "40"), &[Psychic]),
        with_energy(kangaskhan(), &[]),
    );
    let mut fire = InPlay::new(charmander(), 0);
    fire.damage = 50;
    s.players[0].bench = vec![fire];
    let game = attack(s, 0);
    assert!(effect_prompt(&game.state).is_none());
    assert!(heals(&game).is_empty());
}

#[test]
fn gentle_light_heals_every_pokemon() {
    // Mega Floette ex CRI 35: 30 from each Pokémon of both players, Bench included.
    let mut s = setup(
        with_energy(print("CRI", "35"), &[Psychic]),
        with_energy(kangaskhan(), &[]),
    );
    s.players[0].active.as_mut().unwrap().damage = 20;
    s.players[1].active.as_mut().unwrap().damage = 100;
    let mut mine_b = InPlay::new(charmander(), 0);
    mine_b.damage = 60;
    let mut theirs_b = InPlay::new(froakie(), 0);
    theirs_b.damage = 10;
    s.players[0].bench = vec![mine_b];
    s.players[1].bench = vec![theirs_b, InPlay::new(charmander(), 0)];
    let game = attack(s, 0);
    assert_eq!(damage_of(&game, 0, Slot::Active), 0);
    assert_eq!(damage_of(&game, 0, Slot::Bench(0)), 30);
    assert_eq!(damage_of(&game, 1, Slot::Active), 70);
    assert_eq!(damage_of(&game, 1, Slot::Bench(0)), 0);
    assert_eq!(damage_of(&game, 1, Slot::Bench(1)), 0);
    let values: Vec<(u8, i16)> = heals(&game).iter().map(|h| (h.0, h.2)).collect();
    assert_eq!(values, vec![(0, 20), (0, 30), (1, 30), (1, 10)]);
    // Nobody damaged: nothing is healed.
    let s = setup(
        with_energy(print("CRI", "35"), &[Psychic]),
        with_energy(kangaskhan(), &[]),
    );
    assert!(heals(&attack(s, 0)).is_empty());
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

fn center_lady() -> CardId {
    print("MEG", "123")
}

fn biancas_devotion() -> CardId {
    print("TEF", "142")
}

fn wallys_compassion() -> CardId {
    print("MEG", "132")
}

/// Mega Lucario ex (340 HP).
fn mega_ex() -> CardId {
    print("MEG", "77")
}

/// Dragapult ex: an ex that is not a Mega.
fn plain_ex() -> CardId {
    print("TWM", "130")
}

fn slot_options(game: &Game) -> Vec<Action> {
    game.legal_actions()
}

#[test]
fn pokemon_center_lady_heals_and_recovers() {
    let mut s = trainer_base(3);
    s.players[0].hand = vec![center_lady()];
    s.players[0].active.as_mut().unwrap().damage = 100;
    let mut bench = InPlay::new(froakie(), 0);
    bench.poisoned = true;
    bench.burned = true;
    bench.rotation = Some(Rotation::Asleep);
    bench.damage = 0;
    s.players[0].bench = vec![bench, InPlay::new(froakie(), 0)];
    let mut game = Game::from_state(s, 1);
    play_trainer(&mut game, center_lady());
    // The undamaged but Poisoned bench Pokémon is an option; the clean one is not.
    assert_eq!(
        slot_options(&game),
        vec![
            choose_slot(Side::Mine, Slot::Active),
            choose_slot(Side::Mine, Slot::Bench(0)),
        ]
    );
    game.step(&choose_slot(Side::Mine, Slot::Bench(0))).unwrap();
    let healed = game.state.players[0].bench[0].clone();
    assert!(!healed.poisoned && !healed.burned && healed.rotation.is_none());

    // The damaged Active loses 60.
    let mut s = trainer_base(3);
    s.players[0].hand = vec![center_lady()];
    s.players[0].active.as_mut().unwrap().damage = 100;
    let mut game = Game::from_state(s, 1);
    play_trainer(&mut game, center_lady());
    game.step(&choose_slot(Side::Mine, Slot::Active)).unwrap();
    assert_eq!(damage_of(&game, 0, Slot::Active), 40);
    assert_eq!(heals(&game).len(), 1);
}

#[test]
fn pokemon_center_lady_needs_a_hurt_pokemon() {
    let mut s = trainer_base(3);
    s.players[0].hand = vec![center_lady()];
    let game = Game::from_state(s, 1);
    assert!(!can_play(&game, center_lady()));
}

#[test]
fn bianca_devotion_heals_low_hp_only() {
    let mut s = trainer_base(3);
    s.players[0].hand = vec![biancas_devotion()];
    let active = s.players[0].active.as_mut().unwrap();
    active.damage = active.printed_hp() - 30;
    let mut b0 = InPlay::new(mega_ex(), 0);
    b0.damage = 300; // 40 left
    let mut b1 = InPlay::new(mega_ex(), 0);
    b1.damage = 330; // 10 left
    let b2 = InPlay::new(mega_ex(), 0); // no damage
    s.players[0].bench = vec![b0, b1, b2];
    let mut game = Game::from_state(s, 1);
    play_trainer(&mut game, biancas_devotion());
    assert_eq!(
        slot_options(&game),
        vec![
            choose_slot(Side::Mine, Slot::Active),
            choose_slot(Side::Mine, Slot::Bench(1)),
        ]
    );
    game.step(&choose_slot(Side::Mine, Slot::Bench(1))).unwrap();
    assert_eq!(damage_of(&game, 0, Slot::Bench(1)), 0);
    assert_eq!(damage_of(&game, 0, Slot::Bench(0)), 300);
}

#[test]
fn bianca_devotion_needs_a_low_hp_pokemon() {
    let mut s = trainer_base(3);
    s.players[0].hand = vec![biancas_devotion()];
    let mut b = InPlay::new(mega_ex(), 0);
    b.damage = 300;
    s.players[0].bench = vec![b];
    let game = Game::from_state(s, 1);
    assert!(!can_play(&game, biancas_devotion()));
}

#[test]
fn wally_compassion_heals_mega_and_returns_energy() {
    let mut s = trainer_base(3);
    s.players[0].hand = vec![wallys_compassion()];
    let mut hurt = with_energy(mega_ex(), &[Fire, Water]);
    hurt.damage = 120;
    let healthy = with_energy(mega_ex(), &[Fire]);
    let mut other = with_energy(plain_ex(), &[Fire]);
    other.damage = 50;
    s.players[0].active = Some(other);
    s.players[0].bench = vec![healthy, hurt];
    let attached = s.players[0].bench[1].energy.clone();
    let mut game = Game::from_state(s, 1);
    play_trainer(&mut game, wallys_compassion());
    assert_eq!(
        slot_options(&game),
        vec![choose_slot(Side::Mine, Slot::Bench(1))]
    );
    game.step(&choose_slot(Side::Mine, Slot::Bench(1))).unwrap();
    assert_eq!(damage_of(&game, 0, Slot::Bench(1)), 0);
    assert!(energy_of(&game, 0, Slot::Bench(1)).is_empty());
    for e in attached {
        assert!(game.state.players[0].hand.contains(&e));
    }
    assert_eq!(logged(&game, EventKind::ToHand).len(), 2);
    // The unhurt Mega ex kept its Energy.
    assert_eq!(energy_of(&game, 0, Slot::Bench(0)).len(), 1);
}

#[test]
fn wally_compassion_needs_a_hurt_mega_ex() {
    let mut s = trainer_base(3);
    s.players[0].hand = vec![wallys_compassion()];
    let mut other = InPlay::new(plain_ex(), 0);
    other.damage = 50;
    s.players[0].active = Some(other);
    s.players[0].bench = vec![InPlay::new(mega_ex(), 0)];
    let game = Game::from_state(s, 1);
    assert!(!can_play(&game, wallys_compassion()));
}

fn legendary_trench() -> CardId {
    print("DLR", "98")
}

#[test]
fn legendary_trench_doubles_healing() {
    // Pokémon Center Lady heals 120 instead of 60, and never more than the damage there is.
    for (damage, left) in [(150, 30), (100, 0)] {
        let mut s = trainer_base(3);
        s.stadium = Some((legendary_trench(), 1));
        s.players[0].hand = vec![center_lady()];
        s.players[0].active.as_mut().unwrap().damage = damage;
        let mut game = Game::from_state(s, 1);
        play_trainer(&mut game, center_lady());
        game.step(&choose_slot(Side::Mine, Slot::Active)).unwrap();
        assert_eq!(damage_of(&game, 0, Slot::Active), left);
    }
}

fn damaged(card: CardId, damage: u16) -> InPlay {
    let mut mon = InPlay::new(card, 0);
    mon.damage = damage;
    mon
}

#[test]
fn potion_heals_30_from_a_chosen_pokemon() {
    let potion = print("CRZ", "139");
    let mut s = trainer_base(3);
    s.players[0].hand = vec![potion];
    s.players[0].active = Some(damaged(charmander(), 50));
    s.players[0].bench = vec![damaged(froakie(), 40), InPlay::new(froakie(), 0)];
    let mut game = Game::from_state(s.clone(), 1);
    play_trainer(&mut game, potion);
    // Only damaged Pokémon are offered.
    assert_eq!(
        game.legal_actions(),
        vec![mine(Slot::Active), mine(Slot::Bench(0))]
    );
    game.step(&mine(Slot::Bench(0))).unwrap();
    assert!(in_main(&game));
    assert_eq!(game.state.players[0].bench[0].damage, 10);
    assert_eq!(game.state.players[0].active.as_ref().unwrap().damage, 50);
    assert_eq!(logged(&game, EventKind::Heal).len(), 1);

    // Nothing damaged: it can't be played.
    s.players[0].active = Some(InPlay::new(charmander(), 0));
    s.players[0].bench = vec![];
    assert!(!can_play(&Game::from_state(s, 1), potion));
}

#[test]
fn dragon_elixir_heals_60_from_an_active_dragon() {
    let elixir = print("SSP", "172");
    let mut s = trainer_base(3);
    s.players[0].hand = vec![elixir];
    s.players[0].active = Some(damaged(dragapult(), 100));
    let mut game = Game::from_state(s.clone(), 1);
    play_trainer(&mut game, elixir);
    assert!(in_main(&game));
    assert_eq!(game.state.players[0].active.as_ref().unwrap().damage, 40);

    // A damaged non-Dragon Active, or an undamaged Dragon: not playable.
    s.players[0].active = Some(damaged(charmander(), 50));
    assert!(!can_play(&Game::from_state(s.clone(), 1), elixir));
    s.players[0].active = Some(InPlay::new(dragapult(), 0));
    s.players[0].bench = vec![damaged(dragapult(), 50)];
    assert!(!can_play(&Game::from_state(s, 1), elixir));
}

#[test]
fn arvens_sandwich_heals_100_from_an_arvens_pokemon() {
    let sandwich = print("DRI", "161");
    let toedscool = print("DRI", "109");
    let mut s = trainer_base(3);
    s.players[0].hand = vec![sandwich];
    s.players[0].active = Some(damaged(toedscool, 60));
    let mut game = Game::from_state(s.clone(), 1);
    play_trainer(&mut game, sandwich);
    assert_eq!(game.state.players[0].active.as_ref().unwrap().damage, 0);

    // Any other Active heals 30.
    s.players[0].active = Some(damaged(charmander(), 70));
    let mut game = Game::from_state(s.clone(), 1);
    play_trainer(&mut game, sandwich);
    assert_eq!(game.state.players[0].active.as_ref().unwrap().damage, 40);

    // An undamaged Active: not playable.
    s.players[0].active = Some(InPlay::new(toedscool, 0));
    assert!(!can_play(&Game::from_state(s, 1), sandwich));
}

fn clemonts_quick_wit() -> CardId {
    print("SSP", "167")
}

#[test]
fn clemonts_quick_wit_heals_60_from_each_lightning_pokemon() {
    let (hands, thorns) = (print("TEF", "61"), print("TEF", "62"));
    let mut s = trainer_base(3);
    let mut active = InPlay::new(hands, 0);
    active.damage = 70;
    let mut bench = InPlay::new(thorns, 0);
    bench.damage = 40;
    let mut fire = InPlay::new(charmander(), 0);
    fire.damage = 30;
    s.players[0].active = Some(active);
    s.players[0].bench = vec![bench, fire];
    // The opponent's Lightning Pokémon are not healed.
    let mut theirs = InPlay::new(hands, 0);
    theirs.damage = 50;
    s.players[1].active = Some(theirs);
    s.players[0].hand = vec![clemonts_quick_wit()];
    let mut game = Game::from_state(s.clone(), 1);
    game.step(&Action::PlayTrainer(clemonts_quick_wit()))
        .unwrap();
    assert_eq!(damage_of(&game, 0, Slot::Active), 10);
    assert_eq!(damage_of(&game, 0, Slot::Bench(0)), 0);
    assert_eq!(damage_of(&game, 0, Slot::Bench(1)), 30);
    assert_eq!(damage_of(&game, 1, Slot::Active), 50);
    let values: Vec<i16> = heals(&game).iter().map(|h| h.2).collect();
    assert_eq!(values, vec![60, 40]);

    // No damaged Lightning Pokémon: it can't be played.
    s.players[0].active = Some(InPlay::new(hands, 0));
    s.players[0].bench[0].damage = 0;
    let game = Game::from_state(s, 1);
    assert!(!can_play(&game, clemonts_quick_wit()));
}

#[test]
fn supportive_singing_heals_a_benched_ancient_pokemon() {
    // Scream Tail TEF 77 Supportive Singing (0, [C]): heal 100 from 1 of your Benched Ancient
    // Pokémon (Koraidon SSP 116 is Ancient, Charmander is not).
    let koraidon = print("SSP", "116");
    let mut hurt_ancient = InPlay::new(koraidon, 0);
    hurt_ancient.damage = 120;
    let mut hurt_other = InPlay::new(charmander(), 0);
    hurt_other.damage = 30;
    let mut hurt_active = with_energy(print("TEF", "77"), &[Water]);
    hurt_active.damage = 40;
    let mut s = setup(hurt_active, InPlay::new(kangaskhan(), 0));
    s.players[0].bench = vec![hurt_other, hurt_ancient, InPlay::new(koraidon, 0)];
    let mut game = attack(s.clone(), 0);
    // Only the damaged Ancient Pokémon on the Bench: not the Active, not Charmander.
    assert_eq!(game.legal_actions(), vec![mine(Slot::Bench(1))]);
    assert_eq!(
        effect_prompt(&game.state).map(|p| p.kind),
        Some(PromptKind::Heal)
    );
    game.step(&mine(Slot::Bench(1))).unwrap();
    assert_eq!(damage_on(&game, 0, Slot::Bench(1)), 20);
    assert_eq!(damage_on(&game, 0, Slot::Bench(0)), 30);
    assert_eq!(damage_on(&game, 0, Slot::Active), 40);
    assert_eq!(logged(&game, EventKind::Heal).len(), 1);
    assert_eq!(logged(&game, EventKind::Heal)[0].2, 100);

    // Less damage than 100: all of it is healed.
    s.players[0].bench[1].damage = 60;
    let mut game = attack(s.clone(), 0);
    game.step(&mine(Slot::Bench(1))).unwrap();
    assert_eq!(damage_on(&game, 0, Slot::Bench(1)), 0);
    assert_eq!(logged(&game, EventKind::Heal)[0].2, 60);

    // No damaged Ancient Pokémon on the Bench: nothing is asked.
    s.players[0].bench[1].damage = 0;
    let game = attack(s, 0);
    assert_eq!(game.state.turn, 4);
    assert!(logged(&game, EventKind::Heal).is_empty());
}

#[test]
fn wishiwashi_heals_itself_from_the_active_spot() {
    let wishiwashi = print("DLR", "29");
    let mut s = ability_base();
    let mut hurt = InPlay::new(wishiwashi, 0);
    hurt.damage = 80;
    s.players[0].active = Some(hurt.clone());
    s.players[0].bench = vec![hurt];
    let mut game = Game::from_state(s, 1);
    assert!(!can_use(&game, Slot::Bench(0)));
    game.step(&use_ability(Slot::Active)).unwrap();
    assert!(in_main(&game));
    assert_eq!(damage_on(&game, 0, Slot::Active), 30);
    assert_eq!(damage_on(&game, 0, Slot::Bench(0)), 80);
    assert_eq!(
        logged(&game, EventKind::Heal),
        vec![(0, Some(wishiwashi), 50)]
    );
    assert!(!can_use(&game, Slot::Active));
}

#[test]
fn wishiwashi_is_not_offered_when_it_has_no_damage() {
    let mut s = ability_base();
    s.players[0].active = Some(InPlay::new(print("DLR", "29"), 0));
    assert!(!can_use(&Game::from_state(s.clone(), 1), Slot::Active));
    s.players[0].active.as_mut().unwrap().damage = 10;
    assert!(can_use(&Game::from_state(s, 1), Slot::Active));
}

#[test]
fn leaflet_blessings_attaches_a_grass_energy_to_the_bench_and_heals_it() {
    let grass = energy(Grass);
    let board = || {
        let mut s = setup(
            with_energy(print("TWM", "11"), &[Water]),
            with_energy(kangaskhan(), &[]),
        );
        let mut hurt = InPlay::new(charmander(), 0);
        hurt.damage = 50;
        let mut other = InPlay::new(froakie(), 0);
        other.damage = 30;
        s.players[0].bench = vec![hurt, other];
        s
    };
    let mut s = board();
    s.players[0].hand = vec![grass, grass, water()];
    let mut game = attack(s, 0);
    // Only the Bench is offered, not Leafeon itself.
    assert_eq!(
        game.legal_actions(),
        vec![mine(Slot::Bench(0)), mine(Slot::Bench(1))]
    );
    game.step(&mine(Slot::Bench(0))).unwrap();
    assert_eq!(game.legal_actions(), vec![Action::ChooseCard(grass)]);
    game.step(&Action::ChooseCard(grass)).unwrap();
    assert!(in_main(&game));
    assert_eq!(energy_of(&game, 0, Slot::Bench(0)), vec![grass]);
    assert_eq!(damage_of(&game, 0, Slot::Bench(0)), 0);
    assert_eq!(damage_of(&game, 0, Slot::Bench(1)), 30);
    assert_eq!(game.state.players[0].hand, vec![grass, water()]);
    assert_eq!(heals(&game), vec![(0, Some(charmander()), 50)]);

    // No Basic Grass Energy in the hand: nothing is attached and nothing is healed.
    let mut s = board();
    s.players[0].hand = vec![water()];
    let game = attack(s, 0);
    assert!(in_main(&game));
    assert_eq!(damage_of(&game, 0, Slot::Bench(0)), 50);
    assert!(heals(&game).is_empty());

    // No Benched Pokémon: the Energy stays in the hand.
    let mut s = board();
    s.players[0].bench.clear();
    s.players[0].hand = vec![grass];
    let game = attack(s, 0);
    assert!(in_main(&game));
    assert_eq!(game.state.players[0].hand, vec![grass]);
}

#[test]
fn discard_typed_energy_from_this_pokemon_asks_which() {
    // Koraidon 30C 86 (Fighting) and Miraidon 30C 62 (Lightning): "Discard 2 % Energy".
    for (card, t) in [
        (print("30C", "86"), EnergyType::Fighting),
        (print("30C", "62"), Lightning),
    ] {
        let attacker = with_energy(card, &[t, t, t, Water]);
        let mut game = attack(setup(attacker, with_energy(dragapult(), &[])), 1);
        for k in 0..2 {
            assert_eq!(game.legal_actions(), vec![Action::ChooseCard(energy(t))]);
            assert_eq!(
                effect_prompt(&game.state).map(|p| (p.kind, p.count, p.max)),
                Some((PromptKind::DiscardEnergy, k, 2))
            );
            game.step(&Action::ChooseCard(energy(t))).unwrap();
        }
        assert!(in_main(&game));
        // The Water and one of the typed Energy stay.
        assert_eq!(energy_of(&game, 0, Slot::Active), vec![energy(t), water()]);
        assert_eq!(game.state.players[0].discard, vec![energy(t), energy(t)]);
        assert_eq!(hits(&game, 1), vec![(Some(dragapult()), 140)]);
    }
}

#[test]
fn elemental_blast_discards_one_energy_of_each_type() {
    let (fire, lightning) = (energy(Fire), energy(Lightning));
    let lugia = print("30C", "121");
    let attacker = with_energy(lugia, &[Fire, Water, Lightning, Fire]);
    let mut game = attack(setup(attacker, with_energy(dragapult(), &[])), 0);
    // Fire, then Water, then Lightning: one card each, the extra Fire stays.
    for e in [fire, water(), lightning] {
        assert_eq!(game.legal_actions(), vec![Action::ChooseCard(e)]);
        game.step(&Action::ChooseCard(e)).unwrap();
    }
    assert!(in_main(&game));
    assert_eq!(energy_of(&game, 0, Slot::Active), vec![fire]);
    assert_eq!(game.state.players[0].discard.len(), 3);
    assert_eq!(hits(&game, 1), vec![(Some(dragapult()), 250)]);

    // An Energy that counts as every type (Prism on a Basic) is discarded for each of them.
    let prism = print("BLK", "86");
    let attacker = with_energy(lugia, &[]);
    let mut attacker = attacker;
    attacker.energy = vec![prism, prism, prism];
    let mut game = attack(setup(attacker, with_energy(dragapult(), &[])), 0);
    for _ in 0..3 {
        assert_eq!(game.legal_actions(), vec![Action::ChooseCard(prism)]);
        game.step(&Action::ChooseCard(prism)).unwrap();
    }
    assert!(energy_of(&game, 0, Slot::Active).is_empty());
    assert_eq!(hits(&game, 1), vec![(Some(dragapult()), 250)]);
}

#[test]
fn life_locked_still_lets_a_pokemon_recover_from_conditions() {
    // Yveltal (Life-Locked) on their side: my Active can't be healed, but it can be cured.
    let mut s = trainer_base(3);
    s.players[0].hand = vec![center_lady()];
    s.players[1].bench = vec![InPlay::new(print("30C", "100"), 0)];
    s.players[0].active.as_mut().unwrap().poisoned = true;
    let mut game = Game::from_state(s.clone(), 1);
    assert!(can_play(&game, center_lady()));
    play_trainer(&mut game, center_lady());
    game.step(&choose_slot(Side::Mine, Slot::Active)).unwrap();
    assert!(!game.state.players[0].active.as_ref().unwrap().poisoned);

    // Damage alone on the locked Active: the card is played and heals nothing (another effect
    // stops the heal, not the game state).
    s.players[0].active.as_mut().unwrap().poisoned = false;
    s.players[0].active.as_mut().unwrap().damage = 30;
    let mut game = Game::from_state(s, 1);
    assert!(can_play(&game, center_lady()));
    play_trainer(&mut game, center_lady());
    assert!(in_main(&game));
    assert_eq!(game.state.players[0].active.as_ref().unwrap().damage, 30);
    assert!(game.state.players[0].hand.is_empty());
}
