//! Attacks that copy another attack: Seek Inspiration, Memory Helix, Night Joker.

use pkm_engine::actions::{Action, Side};
use pkm_engine::cards::{CardId, EnergyType, card};
use pkm_engine::effects::{MarkerKind, PromptKind};
use pkm_engine::game::Game;
use pkm_engine::observe::effect_prompt;
use pkm_engine::state::{Decision, EventKind, InPlay, Marker, Rotation, Slot, State};
use pkm_engine::testing::{coin_seed, energy, logged, print};

use crate::common::{
    attack_theirs, cant_attack_marker, charmander, choose_slot, damage_on, froakie, kangaskhan,
    latias, setup, water, with_energy,
};

/// Slowpoke: Dangle Tail (no damage), Tackle (vanilla).
fn slowpoke() -> CardId {
    print("SCR", "57")
}

/// Mew ex: Teleportation Burst 30, may switch this Pokémon with a Benched one.
fn mew() -> CardId {
    print("30C", "66")
}

/// Metagross: Bounce Back 60, the opponent chooses the new Active.
fn metagross() -> CardId {
    print("CRI", "61")
}

/// Kyurem: Trifrost, 110 to 3 of the opponent's Pokémon.
fn kyurem() -> CardId {
    print("SFA", "47")
}

/// Zeraora: Scratch, Thunder Raid.
fn zeraora() -> CardId {
    print("DRI", "78")
}

/// Slowking: Seek Inspiration (P C, copies an attack of the discarded top card), Super Psy Bolt.
fn slowking() -> CardId {
    print("SCR", "58")
}

fn boomerang() -> CardId {
    print("TWM", "166")
}

fn colress() -> CardId {
    print("SFA", "57")
}

fn slowking_attacker() -> InPlay {
    with_energy(slowking(), &[EnergyType::Psychic, EnergyType::Water])
}

/// Slowking attacks with `top` on top of its owner's deck.
fn seek(top: CardId, defender: InPlay) -> State {
    let mut s = setup(slowking_attacker(), defender);
    s.players[0].deck.push(top);
    s
}

#[test]
fn seek_inspiration_copies_a_discarded_attack() {
    let mut s = seek(zeraora(), InPlay::new(charmander(), 0));
    s.players[1].bench = vec![InPlay::new(latias(), 0)];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(
        logged(&game, EventKind::Discard).last(),
        Some(&(0, Some(zeraora()), 0))
    );
    assert_eq!(
        game.legal_actions(),
        vec![Action::Attack(0), Action::Attack(1)]
    );
    assert_eq!(
        effect_prompt(&game.state).unwrap().kind,
        PromptKind::ChooseAttack
    );
    game.step(&Action::Attack(1)).unwrap(); // Thunder Raid: LLL not paid
    assert!(
        game.state.players[0]
            .active
            .as_ref()
            .unwrap()
            .energy
            .is_empty()
    );
    game.step(&attack_theirs(Slot::Bench(0))).unwrap();
    assert_eq!(game.state.players[0].prizes.len(), 4);
    assert_eq!(
        logged(&game, EventKind::Attack),
        vec![(0, Some(slowking()), 0), (0, Some(zeraora()), 1)]
    );
    assert_eq!(game.state.turn, 4);
}

#[test]
fn seek_inspiration_whiffs_on_rule_box_energy_or_empty_deck() {
    for top in [Some(latias()), Some(water()), None] {
        let mut s = setup(slowking_attacker(), InPlay::new(charmander(), 0));
        match top {
            Some(c) => s.players[0].deck.push(c),
            None => s.players[0].deck.clear(),
        }
        let mut game = Game::from_state(s, 1);
        game.step(&Action::Attack(0)).unwrap();
        // No decision: the card is in the discard pile and the turn is over.
        assert_eq!(game.state.players[0].discard, Vec::from_iter(top));
        assert_eq!(logged(&game, EventKind::Attack).len(), 1);
        assert_eq!(game.state.turn, 4);
        assert_eq!(game.result(), None);
    }
}

#[test]
fn copied_attack_uses_the_attackers_type() {
    assert_eq!(card(froakie()).weakness, Some(EnergyType::Lightning));
    let mut game = Game::from_state(seek(zeraora(), InPlay::new(froakie(), 0)), 1);
    game.step(&Action::Attack(0)).unwrap();
    game.step(&Action::Attack(0)).unwrap(); // Scratch
    // Slowking is Psychic: no ×2.
    assert_eq!(
        logged(&game, EventKind::Damage),
        vec![(1, Some(froakie()), 20)]
    );
}

/// Official Q&A ruling (Rulings Compendium #2352): Slowking copying Metallic Hammer without Metal
/// Energy may still do 150 more.
#[test]
fn copied_metallic_hammer_adds_150_without_metal() {
    let mut game = Game::from_state(seek(metagross(), InPlay::new(kangaskhan(), 0)), 1);
    game.step(&Action::Attack(0)).unwrap();
    // MMMC not paid and no Metal to discard: Yes still adds the 150.
    game.step(&Action::Attack(1)).unwrap();
    assert_eq!(game.legal_actions(), vec![Action::Yes, Action::Done]);
    game.step(&Action::Yes).unwrap();
    assert_eq!(
        logged(&game, EventKind::Damage),
        vec![(1, Some(kangaskhan()), 300)]
    );
    // Nothing to discard: Slowking keeps its 2 Energy.
    assert_eq!(
        game.state.players[0].active.as_ref().unwrap().energy.len(),
        2
    );
    // 300 Knocks Out the 300-HP Mega Kangaskhan ex, the opponent's only Pokémon.
    assert!(game.is_over());
}

/// Compendium #2352: with some Metal Energy attached, Yes discards as much as it can (up to 3) and
/// still adds 150; Done keeps the Energy and adds nothing.
#[test]
fn copied_metallic_hammer_discards_the_metal_it_has() {
    let make = || {
        let mut s = setup(
            with_energy(slowking(), &[EnergyType::Psychic, EnergyType::Metal]),
            InPlay::new(dragapult(), 0),
        );
        s.players[0].deck.push(metagross());
        let mut game = Game::from_state(s, 1);
        game.step(&Action::Attack(0)).unwrap();
        game.step(&Action::Attack(1)).unwrap();
        game
    };
    let mut game = make();
    game.step(&Action::Yes).unwrap();
    assert_eq!(
        logged(&game, EventKind::Damage),
        vec![(1, Some(dragapult()), 300)]
    );
    let slowking_energy = &game.state.players[0].active.as_ref().unwrap().energy;
    assert_eq!(slowking_energy, &vec![energy(EnergyType::Psychic)]);

    let mut game = make();
    game.step(&Action::Done).unwrap();
    assert_eq!(
        logged(&game, EventKind::Damage),
        vec![(1, Some(dragapult()), 150)]
    );
    assert_eq!(
        game.state.players[0].active.as_ref().unwrap().energy.len(),
        2
    );
}

/// Lillie's Clefairy ex's Fairy Zone makes the opponent's Dragon Pokémon weak to Psychic: the copied
/// Metallic Hammer with its bonus (300) doubles to 600 against Dragapult ex.
#[test]
fn copied_metallic_hammer_bonus_comes_before_weakness() {
    let mut s = seek(metagross(), InPlay::new(dragapult(), 0));
    s.players[0].bench = vec![InPlay::new(print("JTG", "56"), 0)];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(0)).unwrap();
    game.step(&Action::Attack(1)).unwrap();
    game.step(&Action::Yes).unwrap();
    assert_eq!(
        logged(&game, EventKind::Damage),
        vec![(1, Some(dragapult()), 600)]
    );
}

#[test]
fn copied_trifrost_resolves_knockouts_once_after_the_attack() {
    let mut attacker = InPlay::new(slowking(), 0);
    attacker.energy = vec![energy(EnergyType::Psychic), boomerang()];
    let mut s = setup(attacker, InPlay::new(charmander(), 0));
    s.players[1].bench = vec![InPlay::new(froakie(), 0), InPlay::new(kangaskhan(), 0)];
    s.players[0].deck.push(kyurem());
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(game.legal_actions(), vec![Action::Attack(0)]);
    game.step(&Action::Attack(0)).unwrap(); // Trifrost, the only option
    game.step(&attack_theirs(Slot::Active)).unwrap();
    game.step(&attack_theirs(Slot::Bench(0))).unwrap();
    assert_eq!(game.decision_player(), 0); // still choosing; nothing resolved yet
    assert!(logged(&game, EventKind::KnockOut).is_empty());
    game.step(&attack_theirs(Slot::Bench(1))).unwrap();
    assert_eq!(logged(&game, EventKind::KnockOut).len(), 2);
    assert_eq!(game.state.players[0].prizes.len(), 4);
    // Boomerang was discarded by an attack Slowking used: it comes back.
    assert_eq!(
        game.state.players[0].active.as_ref().unwrap().energy,
        vec![boomerang()]
    );
    assert_eq!(
        game.state.pending.last().unwrap().decision,
        Decision::PromoteActive
    );
    game.step(&choose_slot(Side::Mine, Slot::Bench(0))).unwrap(); // player 1 promotes Kangaskhan
    assert_eq!(game.state.turn, 4);
}

#[test]
fn a_confused_slowking_flips_once_for_the_copy() {
    let mut copied = 0;
    for seed in 0..20 {
        let mut attacker = slowking_attacker();
        attacker.rotation = Some(Rotation::Confused);
        let mut s = setup(attacker, InPlay::new(kangaskhan(), 0));
        s.players[0].deck.push(zeraora());
        let mut game = Game::from_state(s, seed);
        game.step(&Action::Attack(0)).unwrap();
        if game.state.turn == 4 {
            // Tails: 30 to itself, nothing discarded.
            assert_eq!(damage_on(&game, 0, Slot::Active), 30);
            assert!(game.state.players[0].discard.is_empty());
            continue;
        }
        game.step(&Action::Attack(0)).unwrap(); // Scratch
        // The copied attack does not flip for Confusion again.
        assert_eq!(damage_on(&game, 0, Slot::Active), 0);
        assert_eq!(game.state.turn, 4);
        copied += 1;
    }
    assert!(copied > 0);
}

fn with(bench: u8, index: u8) -> Action {
    Action::AttackWith { bench, index }
}

#[test]
fn memory_helix_uses_benched_attacks_with_mews_energy() {
    let make = |types: &[EnergyType]| {
        let mut s = setup(with_energy(mew(), types), InPlay::new(kangaskhan(), 0));
        s.players[0].bench.push(InPlay::new(slowpoke(), 0));
        Game::from_state(s, 1)
    };
    let legal = make(&[EnergyType::Psychic]).legal_actions();
    assert!(legal.contains(&with(0, 0))); // Dangle Tail (C)
    assert!(!legal.contains(&with(0, 1))); // Tackle (P C)

    let mut game = make(&[EnergyType::Psychic, EnergyType::Water]);
    game.step(&with(0, 1)).unwrap();
    assert_eq!(
        logged(&game, EventKind::Damage),
        vec![(1, Some(kangaskhan()), 30)]
    );
    assert_eq!(
        logged(&game, EventKind::Attack),
        vec![(0, Some(slowpoke()), 1)]
    );
    assert_eq!(game.state.turn, 4);

    // Mew on the Bench, Slowpoke Active: no AttackWith at all.
    let slowpoke_active = with_energy(slowpoke(), &[EnergyType::Psychic, EnergyType::Water]);
    let mut s = setup(slowpoke_active, InPlay::new(kangaskhan(), 0));
    s.players[0]
        .bench
        .push(with_energy(mew(), &[EnergyType::Psychic]));
    let legal = Game::from_state(s, 1).legal_actions();
    assert!(legal.contains(&Action::Attack(1)));
    assert!(!legal.iter().any(|a| matches!(a, Action::AttackWith { .. })));
}

#[test]
fn memory_helix_pays_the_printed_trifrost_cost() {
    let make = |types: &[EnergyType]| {
        let mut s = setup(with_energy(mew(), types), InPlay::new(kangaskhan(), 0));
        s.players[0].bench.push(InPlay::new(kyurem(), 0));
        s.players[1].discard = vec![colress()];
        Game::from_state(s, 1)
    };
    // Plasma Bane lowers only Kyurem's own cost.
    assert!(
        !make(&[EnergyType::Water])
            .legal_actions()
            .contains(&with(0, 0))
    );
    let full = [
        EnergyType::Water,
        EnergyType::Water,
        EnergyType::Metal,
        EnergyType::Metal,
        EnergyType::Fire,
    ];
    assert!(make(&full).legal_actions().contains(&with(0, 0)));
}

fn mew_of(s: &mut State) -> &mut InPlay {
    s.players[0].active.as_mut().unwrap()
}

#[test]
fn attack_with_obeys_the_attack_blocks() {
    let blocked = |change: fn(&mut State)| {
        let mew_active = with_energy(mew(), &[EnergyType::Psychic]);
        let mut s = setup(mew_active, InPlay::new(kangaskhan(), 0));
        s.players[0].bench.push(InPlay::new(slowpoke(), 0));
        change(&mut s);
        let legal = Game::from_state(s, 1).legal_actions();
        !legal.iter().any(|a| matches!(a, Action::AttackWith { .. }))
    };
    assert!(!blocked(|_| {}));
    assert!(blocked(|s| s.turn = 1));
    assert!(blocked(|s| mew_of(s).rotation = Some(Rotation::Asleep)));
    assert!(blocked(|s| {
        mew_of(s).rotation = Some(Rotation::Paralyzed { since_turn: 2 })
    }));
    assert!(blocked(|s| mew_of(s).markers.push(cant_attack_marker(3)))); // Eon Blade
}

#[test]
fn memory_helix_into_seek_inspiration_ends_one_turn() {
    let mew_active = with_energy(mew(), &[EnergyType::Psychic, EnergyType::Water]);
    let mut s = setup(mew_active, InPlay::new(kangaskhan(), 0));
    s.players[0].bench.push(InPlay::new(slowking(), 0));
    s.players[0].deck.push(slowpoke());
    let mut game = Game::from_state(s, 1);
    game.step(&with(0, 0)).unwrap();
    assert_eq!(
        game.legal_actions(),
        vec![Action::Attack(0), Action::Attack(1)]
    );
    game.step(&Action::Attack(1)).unwrap(); // copied Tackle
    assert_eq!(
        logged(&game, EventKind::Damage),
        vec![(1, Some(kangaskhan()), 30)]
    );
    assert_eq!(
        logged(&game, EventKind::Attack),
        vec![(0, Some(slowking()), 0), (0, Some(slowpoke()), 1)]
    );
    assert_eq!((game.state.turn, game.state.current), (4, 1));
    // Exactly one new turn started: player 1 drew once.
    assert_eq!(logged(&game, EventKind::Draw), vec![(1, None, 1)]);
}

#[test]
fn academy_then_seek_inspiration_discards_the_placed_card() {
    let mut s = seek(water(), InPlay::new(charmander(), 0));
    s.stadium = Some((print("SFA", "54"), 1));
    s.players[0].hand = vec![froakie()];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::UseStadium).unwrap();
    game.step(&Action::ChooseCard(froakie())).unwrap();
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(
        logged(&game, EventKind::Discard).last(),
        Some(&(0, Some(froakie()), 0))
    );
    assert_eq!(game.state.players[0].discard.last(), Some(&froakie()));
}

#[test]
fn memory_helix_with_eon_blade_blocks_mew_not_the_benched_latias() {
    // Latias ex (P P C) is paid with Mew's Energy: it needs three.
    let mew_active = with_energy(mew(), &[EnergyType::Psychic; 3]);
    let mut s = setup(mew_active, InPlay::new(kangaskhan(), 0));
    s.players[0].bench.push(InPlay::new(latias(), 0));
    let mut game = Game::from_state(s, 1);
    game.step(&with(0, 0)).unwrap();
    assert_eq!(game.state.turn, 4);
    assert_eq!(mew_of_player(&game).markers, vec![cant_attack_marker(5)]);
    assert!(game.state.players[0].bench[0].markers.is_empty());
}

fn mew_of_player(game: &Game) -> &InPlay {
    game.state.players[0].active.as_ref().unwrap()
}

/// N's Zoroark ex: Night Joker (DD) uses an attack of a Benched N's Pokémon.
fn zoroark() -> CardId {
    print("JTG", "98")
}

/// N's Zekrom: Shred 70, Rampaging Thunder 250 (FLLC, then it can't attack next turn).
fn zekrom() -> CardId {
    print("ASC", "155")
}

fn darmanitan() -> CardId {
    print("JTG", "27")
}

fn night_joker_state(bench: Vec<InPlay>) -> State {
    let attacker = with_energy(zoroark(), &[EnergyType::Darkness, EnergyType::Darkness]);
    let mut s = setup(attacker, InPlay::new(kangaskhan(), 0));
    s.players[0].bench = bench;
    s
}

#[test]
fn night_joker_uses_a_benched_ns_attack() {
    let bench = vec![InPlay::new(zekrom(), 0), InPlay::new(darmanitan(), 0)];
    let mut game = Game::from_state(night_joker_state(bench), 1);
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(
        effect_prompt(&game.state).unwrap().kind,
        PromptKind::ChooseAttack
    );
    let with = |bench, index| Action::AttackWith { bench, index };
    assert_eq!(
        game.legal_actions(),
        vec![with(0, 0), with(0, 1), with(1, 0), with(1, 1)]
    );
    game.step(&with(0, 1)).unwrap(); // Rampaging Thunder, cost not paid
    assert_eq!(
        logged(&game, EventKind::Damage),
        vec![(1, Some(kangaskhan()), 250)]
    );
    assert_eq!(
        logged(&game, EventKind::Attack),
        vec![(0, Some(zoroark()), 0), (0, Some(zekrom()), 1)]
    );
    assert_eq!(game.state.turn, 4);
    // "Can't use attacks" lands on the attacker, Zoroark: nothing to attack with on turn 5.
    game.step(&Action::EndTurn).unwrap();
    assert_eq!(game.state.turn, 5);
    assert!(
        !game
            .legal_actions()
            .iter()
            .any(|a| matches!(a, Action::Attack(_)))
    );
}

#[test]
fn night_joker_offers_no_night_joker() {
    let mut game = Game::from_state(night_joker_state(vec![InPlay::new(zoroark(), 0)]), 1);
    game.step(&Action::Attack(0)).unwrap();
    assert!(effect_prompt(&game.state).is_none());
    assert_eq!(game.state.turn, 4);
    assert_eq!(logged(&game, EventKind::Attack).len(), 1);
}

#[test]
fn night_joker_respects_locked_attacks() {
    let bench = vec![InPlay::new(zekrom(), 0)];
    let mut s = night_joker_state(bench);
    let name = card(zekrom()).attacks[1].name.as_str();
    let active = s.players[0].active.as_mut().unwrap();
    active.markers.push(Marker {
        kind: MarkerKind::CantUseAttack(name),
        turn: 3,
    });
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(
        game.legal_actions(),
        vec![Action::AttackWith { bench: 0, index: 0 }]
    );
}

fn mimikyu() -> CardId {
    print("DRI", "87")
}

/// Dragapult ex: a Tera Pokémon with Jet Headbutt 70 and Phantom Dive.
fn dragapult() -> CardId {
    print("TWM", "130")
}

#[test]
fn gemstone_mimicry_copies_tera_attack() {
    let attacker = with_energy(mimikyu(), &[EnergyType::Psychic, EnergyType::Water]);
    let mut s = setup(attacker, InPlay::new(dragapult(), 0));
    s.players[1].bench = vec![InPlay::new(froakie(), 0)];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(
        effect_prompt(&game.state).unwrap().kind,
        PromptKind::ChooseAttack
    );
    assert_eq!(
        game.legal_actions(),
        vec![Action::Attack(0), Action::Attack(1)]
    );
    game.step(&Action::Attack(0)).unwrap(); // Jet Headbutt, cost not paid
    assert_eq!(
        logged(&game, EventKind::Damage),
        vec![(1, Some(dragapult()), 70)]
    );
    assert_eq!(
        logged(&game, EventKind::Attack),
        vec![(0, Some(mimikyu()), 0), (0, Some(dragapult()), 0)]
    );
    assert_eq!(game.state.turn, 4);

    // The Defending Pokémon is not a Tera Pokémon: the attack does nothing.
    let attacker = with_energy(mimikyu(), &[EnergyType::Psychic, EnergyType::Water]);
    let mut game = Game::from_state(setup(attacker, InPlay::new(charmander(), 0)), 1);
    game.step(&Action::Attack(0)).unwrap();
    assert!(effect_prompt(&game.state).is_none());
    assert_eq!(game.state.turn, 4);
    assert_eq!(logged(&game, EventKind::Attack).len(), 1);
    assert!(logged(&game, EventKind::Damage).is_empty());
}

#[test]
fn a_copied_chaos_crawler_counts_and_is_blocked() {
    // Giratina DLR 45 has only Chaos Crawler: copied in turn 3, it can't be copied in turn 5.
    let giratina = print("DLR", "45");
    let mut s = seek(giratina, InPlay::new(kangaskhan(), 0));
    // Under the Water card drawn in turn 5.
    let n = s.players[0].deck.len();
    s.players[0].deck.insert(n - 2, giratina);
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(0)).unwrap();
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(damage_on(&game, 1, Slot::Active), 120);
    game.step(&Action::EndTurn).unwrap();
    // Turn 5: the next Giratina on top is discarded, and nothing is asked.
    assert_eq!(game.state.turn, 5);
    let top = *game.state.players[0].deck.last().unwrap();
    assert_eq!(top, giratina);
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(game.state.turn, 6);
    assert_eq!(damage_on(&game, 1, Slot::Active), 120);
    let attacks = logged(&game, EventKind::Attack);
    assert_eq!(attacks[2..], [(0, Some(slowking()), 0)]);
}

#[test]
fn metronome_copies_opponent_attack() {
    // Clefable TWM 79 Metronome (index 0, [C, C]): use one of their Active's attacks, no cost.
    let clefable = print("TWM", "79");
    let attacker = || with_energy(clefable, &[EnergyType::Water; 2]);
    let mut game = Game::from_state(setup(attacker(), InPlay::new(dragapult(), 0)), 1);
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(
        effect_prompt(&game.state).unwrap().kind,
        PromptKind::ChooseAttack
    );
    assert_eq!(
        game.legal_actions(),
        vec![Action::Attack(0), Action::Attack(1)]
    );
    game.step(&Action::Attack(0)).unwrap(); // Jet Headbutt
    assert_eq!(
        logged(&game, EventKind::Damage),
        vec![(1, Some(dragapult()), 70)]
    );
    assert_eq!(
        logged(&game, EventKind::Attack),
        vec![(0, Some(clefable), 0), (0, Some(dragapult()), 0)]
    );
    assert_eq!(game.state.turn, 4);

    // Wooper PR-SV 155: Scoop Water has no program, so only Headbutt is offered.
    let wooper = print("PR-SV", "155");
    let mut game = Game::from_state(setup(attacker(), InPlay::new(wooper, 0)), 1);
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(game.legal_actions(), vec![Action::Attack(1)]);
    game.step(&Action::Attack(1)).unwrap();
    assert_eq!(
        logged(&game, EventKind::Damage),
        vec![(1, Some(wooper), 10)]
    );

    // Zoroark WHT 62 Foul Play (index 1, [C, C, C]) has the same text.
    let zoroark = print("WHT", "62");
    let mut game = Game::from_state(
        setup(
            with_energy(zoroark, &[EnergyType::Darkness; 3]),
            InPlay::new(dragapult(), 0),
        ),
        1,
    );
    game.step(&Action::Attack(1)).unwrap();
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(
        logged(&game, EventKind::Damage),
        vec![(1, Some(dragapult()), 70)]
    );
}

#[test]
fn try_to_imitate_copies_on_heads() {
    // Ethan's Sudowoodo DRI 93 Try to Imitate (index 1, [C, C]): heads, copy; tails, nothing.
    let sudowoodo = print("DRI", "93");
    let s = setup(
        with_energy(sudowoodo, &[EnergyType::Fighting; 2]),
        InPlay::new(dragapult(), 0),
    );
    let go = |heads: bool| {
        let seed = coin_seed(&s, &Action::Attack(1), heads);
        let mut game = Game::from_state(s.clone(), seed);
        game.step(&Action::Attack(1)).unwrap();
        game
    };
    let mut game = go(true);
    assert_eq!(
        effect_prompt(&game.state).unwrap().kind,
        PromptKind::ChooseAttack
    );
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(
        logged(&game, EventKind::Damage),
        vec![(1, Some(dragapult()), 70)]
    );
    assert_eq!(game.state.turn, 4);

    let game = go(false);
    assert!(effect_prompt(&game.state).is_none());
    assert!(logged(&game, EventKind::Damage).is_empty());
    assert_eq!(logged(&game, EventKind::Attack).len(), 1);
    assert_eq!(game.state.turn, 4);
}
