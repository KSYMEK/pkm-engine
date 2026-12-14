//! Special Energy: attaching, payment and the Energy that return or stay discarded.

use pkm_engine::actions::{Action, Side};
use pkm_engine::cards::{CardId, EnergyType};
use pkm_engine::game::Game;
use pkm_engine::state::{EventKind, InPlay, Rotation, Slot, State};
use pkm_engine::testing::{blank_state, energy, in_main, in_play, logged, options, print};

/// Psychic Special Energy: after an attach from the hand to a Psychic Pokémon, up to 2 Basic Psychic.
fn telepathic() -> CardId {
    print("POR", "88")
}

/// Special Energy providing Colorless; returns after an attack effect discards it.
fn boomerang() -> CardId {
    print("TWM", "166")
}

/// Psychic, Dangle Tail (C), Tackle (P C).
fn slowpoke() -> CardId {
    print("SCR", "57")
}

fn latias() -> CardId {
    print("SSP", "76")
}

/// Psychic, Teleportation Burst (P).
fn mew() -> CardId {
    print("30C", "66")
}

fn kyurem() -> CardId {
    print("SFA", "47")
}

fn charmander() -> CardId {
    print("ASC", "20")
}

fn kangaskhan() -> CardId {
    print("MEG", "104")
}

fn water() -> CardId {
    energy(EnergyType::Water)
}

fn metal() -> CardId {
    energy(EnergyType::Metal)
}

fn setup(attacker: InPlay, defender: InPlay) -> State {
    let mut s = blank_state(3, 0);
    s.players[0].active = Some(attacker);
    s.players[1].active = Some(defender);
    for pl in &mut s.players {
        pl.deck = vec![water(); 10];
        pl.prizes = vec![water(); 6];
    }
    s
}

fn choose(side: Side, slot: Slot) -> Action {
    Action::ChooseSlot { side, slot }
}

fn sorted(mut cards: Vec<CardId>) -> Vec<CardId> {
    cards.sort();
    cards
}

/// Hand [`telepathic`], this Active, this deck (the top is the last card).
fn telepathic_game(active: CardId, deck: Vec<CardId>) -> Game {
    let mut s = setup(in_play(active, &[]), in_play(charmander(), &[]));
    s.players[0].hand = vec![telepathic()];
    s.players[0].deck = deck;
    Game::from_state(s, 1)
}

fn attach_telepathic(game: &mut Game) {
    let action = Action::AttachEnergy {
        card: telepathic(),
        target: Slot::Active,
    };
    game.step(&action).unwrap();
}

#[test]
fn special_energy_attaches_and_pays() {
    let s = setup(
        in_play(slowpoke(), &[boomerang()]),
        in_play(charmander(), &[]),
    );
    let game = Game::from_state(s, 1);
    let acts = game.legal_actions();
    assert!(acts.contains(&Action::Attack(0))); // Dangle Tail: C
    assert!(!acts.contains(&Action::Attack(1))); // Tackle: P C

    let s = setup(in_play(mew(), &[telepathic()]), in_play(charmander(), &[]));
    assert!(
        Game::from_state(s, 1)
            .legal_actions()
            .contains(&Action::Attack(0))
    );

    let mut s = setup(in_play(slowpoke(), &[]), in_play(charmander(), &[]));
    s.players[0].hand = vec![boomerang()];
    let game = Game::from_state(s, 1);
    let attach = Action::AttachEnergy {
        card: boomerang(),
        target: Slot::Active,
    };
    assert!(game.legal_actions().contains(&attach));
}

#[test]
fn telepathic_energy_benches_up_to_two_psychic_basics() {
    let deck = vec![water(), charmander(), latias(), slowpoke()];
    let mut game = telepathic_game(slowpoke(), deck);
    attach_telepathic(&mut game);
    assert_eq!(options(&game), (sorted(vec![slowpoke(), latias()]), true));
    game.step(&Action::ChooseCard(latias())).unwrap();
    game.step(&Action::ChooseCard(slowpoke())).unwrap();
    assert!(in_main(&game));
    assert_eq!(
        logged(&game, EventKind::Bench),
        vec![(0, Some(latias()), 0), (0, Some(slowpoke()), 0)]
    );
    assert_eq!(logged(&game, EventKind::Shuffle).len(), 1);
    assert!(game.state.flags.energy_attached);
    assert_eq!(
        game.state.players[0].active.as_ref().unwrap().energy,
        vec![telepathic()]
    );
}

#[test]
fn telepathic_energy_may_stop_early() {
    let mut game = telepathic_game(slowpoke(), vec![latias(), slowpoke()]);
    attach_telepathic(&mut game);
    game.step(&Action::Done).unwrap();
    assert!(in_main(&game));
    assert!(game.state.players[0].bench.is_empty());
    assert_eq!(logged(&game, EventKind::Shuffle).len(), 1);
}

#[test]
fn telepathic_energy_on_a_non_psychic_pokemon_does_nothing() {
    let mut game = telepathic_game(charmander(), vec![latias(), slowpoke()]);
    attach_telepathic(&mut game);
    assert!(in_main(&game));
    assert!(game.state.players[0].bench.is_empty());
    assert!(logged(&game, EventKind::Shuffle).is_empty());
    assert!(game.state.flags.energy_attached);
}

#[test]
fn telepathic_energy_with_a_full_bench_only_shuffles() {
    let mut s = setup(in_play(slowpoke(), &[]), in_play(charmander(), &[]));
    s.players[0].hand = vec![telepathic()];
    s.players[0].deck = vec![latias(), slowpoke()];
    s.players[0].bench = (0..5).map(|_| InPlay::new(charmander(), 0)).collect();
    let mut game = Game::from_state(s, 1);
    attach_telepathic(&mut game);
    assert!(in_main(&game));
    assert_eq!(game.state.players[0].bench.len(), 5);
    assert_eq!(logged(&game, EventKind::Shuffle).len(), 1);
}

fn trifrost_game(active_energy: &[CardId]) -> Game {
    let s = setup(in_play(kyurem(), active_energy), in_play(kangaskhan(), &[]));
    Game::from_state(s, 1)
}

#[test]
fn boomerang_energy_returns_after_trifrost() {
    let mut game = trifrost_game(&[water(), water(), metal(), metal(), boomerang()]);
    game.step(&Action::Attack(0)).unwrap();
    game.step(&choose(Side::Theirs, Slot::Active)).unwrap();
    assert_eq!(
        game.state.players[0].active.as_ref().unwrap().energy,
        vec![boomerang()]
    );
    assert_eq!(game.state.players[0].discard.len(), 4);
    assert_eq!(
        logged(&game, EventKind::Attach).last(),
        Some(&(0, Some(boomerang()), 0))
    );
    assert!(game.state.reattach.is_empty());
    assert_eq!(game.state.turn, 4);
    assert_eq!(game.state.cards_of(0).len(), 10 + 6 + 6);
}

#[test]
fn boomerang_energy_stays_discarded_by_retreat() {
    let mut s = setup(
        in_play(slowpoke(), &[boomerang(), water()]),
        in_play(charmander(), &[]),
    );
    s.players[0].bench.push(InPlay::new(charmander(), 0));
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Retreat { to: 0 }).unwrap();
    game.step(&Action::EndTurn).unwrap();
    assert!(game.state.players[0].discard.contains(&boomerang()));
    assert!(game.state.reattach.is_empty());
    assert!(logged(&game, EventKind::Attach).is_empty());
}

fn zeraora() -> CardId {
    print("DRI", "78")
}

fn metagross() -> CardId {
    print("CRI", "61")
}

fn crushing_hammer() -> CardId {
    print("POR", "71")
}

fn night_stretcher() -> CardId {
    print("SFA", "61")
}

#[test]
fn boomerang_energy_returns_after_thunder_raid() {
    let attacker = in_play(
        zeraora(),
        &[
            energy(EnergyType::Lightning),
            energy(EnergyType::Lightning),
            energy(EnergyType::Lightning),
            boomerang(),
        ],
    );
    let mut game = Game::from_state(setup(attacker, in_play(kangaskhan(), &[])), 1);
    game.step(&Action::Attack(1)).unwrap();
    assert_eq!(
        game.state.players[0].active.as_ref().unwrap().energy,
        vec![boomerang()]
    );
    assert_eq!(game.state.players[0].discard.len(), 3);
    assert!(game.state.reattach.is_empty());
}

#[test]
fn metallic_hammer_never_discards_boomerang() {
    // Boomerang provides Colorless, not Metal: it stays attached.
    let metals = [metal(), metal(), metal(), metal()];
    let mut energies = metals.to_vec();
    energies.push(boomerang());
    let mut game = Game::from_state(
        setup(in_play(metagross(), &energies), in_play(kangaskhan(), &[])),
        1,
    );
    game.step(&Action::Attack(1)).unwrap();
    game.step(&Action::Yes).unwrap();
    let left = &game.state.players[0].active.as_ref().unwrap().energy;
    assert!(left.contains(&boomerang()));
    assert!(!game.state.players[0].discard.contains(&boomerang()));
}

#[test]
fn boomerang_energy_stays_discarded_by_crushing_hammer() {
    let mut seen = false;
    for seed in 0..16 {
        let mut s = setup(
            in_play(charmander(), &[]),
            in_play(slowpoke(), &[boomerang()]),
        );
        s.players[0].hand = vec![crushing_hammer()];
        s.players[1].bench = vec![in_play(charmander(), &[water()])];
        let mut game = Game::from_state(s, seed);
        game.step(&Action::PlayTrainer(crushing_hammer())).unwrap();
        if game.state.pending.is_empty() {
            continue; // tails
        }
        game.step(&choose(Side::Theirs, Slot::Active)).unwrap();
        game.step(&Action::ChooseCard(boomerang())).unwrap();
        seen = true;
        assert_eq!(game.state.players[1].discard, vec![boomerang()]);
        assert!(game.state.reattach.is_empty());
        assert!(logged(&game, EventKind::Attach).is_empty());
    }
    assert!(seen);
}

#[test]
fn boomerang_energy_stays_discarded_when_its_pokemon_is_knocked_out() {
    let mut defender = in_play(charmander(), &[boomerang()]);
    defender.damage = 70;
    let mut s = setup(
        in_play(slowpoke(), &[energy(EnergyType::Psychic), water()]),
        defender,
    );
    s.players[1].bench = vec![InPlay::new(charmander(), 0)];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(1)).unwrap();
    assert!(game.state.players[1].discard.contains(&boomerang()));
    assert!(logged(&game, EventKind::Attach).is_empty());
}

#[test]
fn night_stretcher_cannot_take_special_energy() {
    let mut s = setup(in_play(slowpoke(), &[]), in_play(charmander(), &[]));
    s.players[0].hand = vec![night_stretcher()];
    s.players[0].discard = vec![boomerang()];
    let game = Game::from_state(s, 1);
    assert!(
        !game
            .legal_actions()
            .contains(&Action::PlayTrainer(night_stretcher()))
    );
}

#[test]
fn a_switch_during_the_attack_keeps_boomerang_discarded() {
    // No card discards Energy and switches itself yet, so the state is built by hand.
    let mut s = setup(
        in_play(mew(), &[energy(EnergyType::Psychic)]),
        in_play(charmander(), &[]),
    );
    s.players[0].bench = vec![InPlay::new(slowpoke(), 0)];
    s.players[0].discard = vec![boomerang()];
    s.reattach = vec![boomerang()];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(0)).unwrap();
    game.step(&choose(Side::Mine, Slot::Bench(0))).unwrap();
    assert!(game.state.reattach.is_empty());
    assert_eq!(game.state.players[0].discard, vec![boomerang()]);
    assert!(logged(&game, EventKind::Attach).is_empty());
}

#[test]
fn retreat_pays_with_a_special_energy_as_one_energy() {
    let mut s = setup(
        in_play(slowpoke(), &[boomerang(), water(), water()]),
        in_play(charmander(), &[]),
    );
    s.players[0].bench.push(InPlay::new(charmander(), 0));
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Retreat { to: 0 }).unwrap();
    game.step(&Action::ChooseCard(boomerang())).unwrap();
    game.step(&Action::ChooseCard(water())).unwrap();
    let p = &game.state.players[0];
    assert_eq!(p.discard.len(), 2);
    assert!(p.discard.contains(&boomerang()));
    assert_eq!(p.bench[0].energy, vec![water()]);
}

#[test]
fn telepathic_search_choices_are_private_and_benching_is_public() {
    let mut game = telepathic_game(slowpoke(), vec![water(), latias(), slowpoke()]);
    attach_telepathic(&mut game);
    assert!(game.observe(0).choices.iter().any(|&t| t != 0));
    assert!(game.observe(1).choices.iter().all(|&t| t == 0));
    game.step(&Action::ChooseCard(latias())).unwrap();
    game.step(&Action::Done).unwrap();
    let bench: Vec<_> = game
        .state
        .events
        .iter()
        .filter(|e| e.kind == EventKind::Bench)
        .collect();
    assert_eq!(bench.len(), 1);
    assert!(bench.iter().all(|e| e.private_to.is_none()));
}

/// Tool: the Active holder draws 2 when it is damaged by the opponent's attack.
fn helmet() -> CardId {
    print("TWM", "158")
}

fn froakie() -> CardId {
    print("SCR", "39")
}

fn fezandipiti() -> CardId {
    print("ASC", "142")
}

fn tool_actions(game: &Game) -> Vec<Action> {
    let all = game.legal_actions();
    all.into_iter()
        .filter(|a| matches!(a, Action::AttachTool { .. }))
        .collect()
}

#[test]
fn tool_attaches_once_per_pokemon() {
    let mut s = setup(in_play(charmander(), &[]), in_play(charmander(), &[]));
    s.players[0].bench.push(InPlay::new(froakie(), 0));
    s.players[0].hand = vec![helmet(), helmet()];
    let mut game = Game::from_state(s, 1);
    let attach = Action::AttachTool {
        card: helmet(),
        target: Slot::Active,
    };
    game.step(&attach).unwrap();
    let mon = game.state.players[0].active.as_ref().unwrap();
    assert_eq!(mon.tools, vec![helmet()]);
    assert_eq!(
        logged(&game, EventKind::Attach),
        vec![(0, Some(helmet()), 0)]
    );
    let next = Action::AttachTool {
        card: helmet(),
        target: Slot::Bench(0),
    };
    assert_eq!(tool_actions(&game), vec![next]);
}

#[test]
fn item_lock_does_not_block_tools() {
    let mut s = setup(in_play(charmander(), &[]), in_play(charmander(), &[]));
    s.players[0].hand = vec![helmet()];
    s.item_lock_turn[0] = 3;
    let game = Game::from_state(s, 1);
    // A Pokémon Tool is not an Item card.
    assert_eq!(tool_actions(&game).len(), 1);
}

/// Player 0's Charmander (Fire, Fire) attacks player 1's Active, which holds a Helmet.
fn helmet_game(defender: InPlay) -> Game {
    let mut s = setup(
        in_play(charmander(), &[energy(EnergyType::Fire); 2]),
        defender,
    );
    s.players[1].bench.push(InPlay::new(charmander(), 0));
    Game::from_state(s, 1)
}

#[test]
fn lucky_helmet_draws_two_when_the_active_is_hit() {
    let mut defender = InPlay::new(kangaskhan(), 0);
    defender.tools = vec![helmet()];
    let mut game = helmet_game(defender);
    game.step(&Action::Attack(0)).unwrap();
    let draws = logged(&game, EventKind::Draw);
    assert_eq!(draws[draws.len() - 2..], [(1, None, 2), (1, None, 1)]);
    assert_eq!(game.state.players[1].hand.len(), 3);
    assert!(game.state.queued.is_empty());
}

#[test]
fn lucky_helmet_draws_even_if_knocked_out() {
    let mut defender = InPlay::new(froakie(), 0);
    defender.damage = 40;
    defender.tools = vec![helmet()];
    let mut game = helmet_game(defender);
    game.step(&Action::Attack(0)).unwrap();
    let events = &game.state.events;
    let draw = events
        .iter()
        .position(|e| e.kind == EventKind::Draw && e.value == 2)
        .unwrap();
    let ko = events
        .iter()
        .position(|e| e.kind == EventKind::KnockOut)
        .unwrap();
    assert!(draw < ko);
    assert!(game.state.players[1].discard.contains(&helmet()));
}

#[test]
fn lucky_helmet_needs_attack_damage_on_the_active() {
    let attacker = in_play(fezandipiti(), &[energy(EnergyType::Water); 3]);
    let mut theirs = in_play(charmander(), &[]);
    theirs.tools = vec![helmet()];
    let mut s = setup(attacker, theirs);
    let mut bench = InPlay::new(charmander(), 0);
    bench.tools = vec![helmet()];
    s.players[1].bench.push(bench);
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(0)).unwrap(); // Cruel Arrow: printed 0, 100 to a Benched Pokémon
    game.step(&choose(Side::Theirs, Slot::Bench(0))).unwrap();
    assert!(!logged(&game, EventKind::Draw).contains(&(1, None, 2)));
}

fn munkidori() -> CardId {
    print("TWM", "95")
}

fn slowking() -> CardId {
    print("SCR", "58")
}

fn meowth() -> CardId {
    print("POR", "62")
}

/// True when player 1 drew exactly the 2 cards of a Lucky Helmet (the turn draw is 1).
fn helmet_drew(game: &Game) -> bool {
    logged(game, EventKind::Draw).contains(&(1, None, 2))
}

#[test]
fn lucky_helmet_ignores_confusion_damage() {
    let mut hits = 0;
    for seed in 0..20 {
        let mut attacker = in_play(charmander(), &[energy(EnergyType::Fire); 2]);
        attacker.tools = vec![helmet()];
        attacker.rotation = Some(Rotation::Confused);
        let s = setup(attacker, in_play(charmander(), &[]));
        let mut game = Game::from_state(s, seed);
        game.step(&Action::Attack(0)).unwrap();
        if game.state.players[0].active.as_ref().unwrap().damage == 30 {
            hits += 1; // tails: the self-damage drew nothing for either player
        }
        assert!(!logged(&game, EventKind::Draw).contains(&(0, None, 2)));
        assert!(!helmet_drew(&game));
    }
    assert!(hits > 0);
}

#[test]
fn lucky_helmet_ignores_damage_counters() {
    // Munkidori's Adrena-Brain puts counters on a Helmet holder in the Active Spot.
    let mut s = setup(in_play(charmander(), &[]), in_play(charmander(), &[]));
    let mut munki = InPlay::new(munkidori(), 0);
    munki.energy.push(energy(EnergyType::Darkness));
    s.players[0].bench.push(munki);
    s.players[0].active.as_mut().unwrap().damage = 30;
    s.players[1].active.as_mut().unwrap().tools = vec![helmet()];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::UseAbility {
        slot: Slot::Bench(0),
        index: 0,
    })
    .unwrap();
    game.step(&choose(Side::Mine, Slot::Active)).unwrap();
    game.step(&choose(Side::Theirs, Slot::Active)).unwrap();
    game.step(&Action::ChooseNumber(3)).unwrap();
    assert_eq!(game.state.players[1].active.as_ref().unwrap().damage, 30);
    assert!(!helmet_drew(&game));
}

#[test]
fn lucky_helmet_ignores_a_benched_holder_hit_by_counters() {
    let attacker = in_play(
        print("TWM", "130"), // Dragapult ex: Phantom Dive 200 + 6 counters
        &[energy(EnergyType::Fire), energy(EnergyType::Psychic)],
    );
    let mut s = setup(attacker, in_play(kangaskhan(), &[]));
    let mut bench = InPlay::new(charmander(), 0);
    bench.tools = vec![helmet()];
    s.players[1].bench.push(bench);
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(1)).unwrap();
    for _ in 0..6 {
        game.step(&choose(Side::Theirs, Slot::Bench(0))).unwrap();
    }
    assert!(!helmet_drew(&game));
}

#[test]
fn a_copied_attack_triggers_lucky_helmet_once_before_the_knockout() {
    let mut defender = InPlay::new(froakie(), 0);
    defender.damage = 40;
    defender.tools = vec![helmet()];
    let attacker = in_play(slowking(), &[energy(EnergyType::Psychic), water()]);
    let mut s = setup(attacker, defender);
    s.players[1].bench.push(InPlay::new(charmander(), 0));
    s.players[0].deck.push(charmander()); // Seek Inspiration copies Charmander's Scratch
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(0)).unwrap();
    game.step(&Action::Attack(0)).unwrap();
    let draws: Vec<_> = game.state.events.iter().enumerate().collect();
    let helmet_draws: Vec<_> = draws
        .iter()
        .filter(|(_, e)| e.kind == EventKind::Draw && e.value == 2)
        .collect();
    assert_eq!(helmet_draws.len(), 1);
    let ko = game
        .state
        .events
        .iter()
        .position(|e| e.kind == EventKind::KnockOut)
        .unwrap();
    assert!(helmet_draws[0].0 < ko);
}

#[test]
fn a_tool_stays_attached_across_evolve_and_retreat() {
    let mut s = setup(
        in_play(slowpoke(), &[water(); 4]),
        in_play(charmander(), &[]),
    );
    s.players[0].active.as_mut().unwrap().tools = vec![helmet()];
    s.players[0].bench.push(InPlay::new(charmander(), 0));
    s.players[0].hand = vec![slowking()];
    let mut game = Game::from_state(s, 1);
    let evolve = Action::Evolve {
        card: slowking(),
        target: Slot::Active,
    };
    game.step(&evolve).unwrap();
    let active = game.state.players[0].active.as_ref().unwrap();
    assert_eq!(
        (active.cards.last(), active.tools.clone()),
        (Some(&slowking()), vec![helmet()])
    );
    game.step(&Action::Retreat { to: 0 }).unwrap();
    let benched = game.state.players[0].bench.iter();
    assert!(
        benched
            .filter(|m| m.cards.last() == Some(&slowking()))
            .all(|m| m.tools == [helmet()])
    );
    assert_eq!(game.state.players[0].bench.len(), 1);
}

#[test]
fn tuck_tail_returns_the_tool_to_the_hand() {
    let mut attacker = in_play(meowth(), &[water(); 3]);
    attacker.tools = vec![helmet()];
    let mut s = setup(attacker, in_play(charmander(), &[]));
    s.players[0].bench.push(InPlay::new(froakie(), 0));
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(0)).unwrap();
    assert!(game.state.players[0].hand.contains(&helmet()));
}

/// Elgyem: Slight Shift (P) moves an Energy between the opponent's Pokémon.
fn elgyem() -> CardId {
    print("BLK", "40")
}

#[test]
fn elgyem_moves_an_opponents_energy() {
    let fire = energy(EnergyType::Fire);
    let mut s = blank_state(3, 0);
    let mut attacker = in_play(elgyem(), &[energy(EnergyType::Psychic)]);
    attacker.turn_played = 0;
    s.players[0].active = Some(attacker);
    s.players[1].active = Some(in_play(print("ASC", "20"), &[fire]));
    s.players[1].bench = vec![in_play(print("SCR", "57"), &[])];
    for pl in &mut s.players {
        pl.deck = vec![energy(EnergyType::Water); 10];
        pl.prizes = vec![energy(EnergyType::Water); 6];
    }
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(0)).unwrap();
    let theirs = |slot| Action::ChooseSlot {
        side: Side::Theirs,
        slot,
    };
    // The opponent's Pokémon with Energy, then the Energy, then another of their Pokémon.
    assert_eq!(game.legal_actions(), vec![theirs(Slot::Active)]);
    game.step(&theirs(Slot::Active)).unwrap();
    game.step(&Action::ChooseCard(fire)).unwrap();
    assert_eq!(game.legal_actions(), vec![theirs(Slot::Bench(0))]);
    game.step(&theirs(Slot::Bench(0))).unwrap();
    let p = &game.state.players[1];
    assert!(p.active.as_ref().unwrap().energy.is_empty());
    assert_eq!(p.bench[0].energy, vec![fire]);
    assert_eq!(game.state.turn, 4);
}
