//! Attacks that copy another attack (Seek Inspiration, Memory Helix, Night Joker, Haughty Order)
//! or use the effect of a Supporter card (Supernatural Shapeshifter, Look-Alike Show).

use pkm_engine::actions::{Action, Side};
use pkm_engine::cards::{CardId, EnergyType, card};
use pkm_engine::effects::{MarkerKind, PromptKind};
use pkm_engine::game::Game;
use pkm_engine::observe::effect_prompt;
use pkm_engine::state::{Decision, EventKind, GameResult, InPlay, Marker, Rotation, Slot, State};
use pkm_engine::testing::{coin_seed, energy, logged, print};

use crate::common::{
    attack_theirs, cant_attack_marker, charmander, choose_slot, damage_on, froakie, kangaskhan,
    latias, setup, sorted, trainer_options, water, with_energy,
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

/// Effects on the cost of the attacker's attacks change any attack it uses, a Benched Pokémon's
/// too (https://compendium.pokegym.net/ruling/1799/).
#[test]
fn memory_helix_pays_less_with_counter_gain() {
    let make = |prizes: usize| {
        let mut mew_ex = with_energy(mew(), &[EnergyType::Psychic]);
        mew_ex.tools = vec![print("SSP", "169")]; // Counter Gain
        let mut s = setup(mew_ex, InPlay::new(kangaskhan(), 0));
        s.players[0].bench.push(InPlay::new(slowpoke(), 0));
        s.players[0].prizes = vec![water(); prizes];
        s.players[1].prizes = vec![water(); 3];
        Game::from_state(s, 1)
    };
    // Behind in Prize cards: Tackle (P C) costs (P).
    assert!(make(4).legal_actions().contains(&with(0, 1)));
    assert!(!make(3).legal_actions().contains(&with(0, 1)));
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

/// A copying attack may be copied, and copies by its own text; three copies deep, a copying
/// attack does nothing, so the chain ends (https://compendium.pokegym.net/ruling/657/).
#[test]
fn night_joker_may_use_a_benched_night_joker() {
    let mut game = Game::from_state(night_joker_state(vec![InPlay::new(zoroark(), 0)]), 1);
    game.step(&Action::Attack(0)).unwrap();
    let night_joker = Action::AttackWith { bench: 0, index: 0 };
    for _ in 0..3 {
        assert_eq!(game.legal_actions(), vec![night_joker.clone()]);
        game.step(&night_joker).unwrap();
    }
    assert!(effect_prompt(&game.state).is_none());
    assert_eq!(game.state.turn, 4);
    assert_eq!(logged(&game, EventKind::Attack).len(), 4);
}

/// A lock on the copier ("can't use Rampaging Thunder") doesn't stop it copying that attack: its
/// own attack is Night Joker (https://compendium.pokegym.net/ruling/545/).
#[test]
fn night_joker_ignores_a_lock_on_the_copier() {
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
        vec![
            Action::AttackWith { bench: 0, index: 0 },
            Action::AttackWith { bench: 0, index: 1 }
        ]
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

/// Slowking copying Chaos Crawler used Seek Inspiration, not Chaos Crawler: in its next turn Chaos
/// Crawler may be copied again (https://compendium.pokegym.net/ruling/2094/). The copied attack's
/// own "can't be used" still counts a Giratina that used it.
#[test]
fn a_copied_chaos_crawler_is_not_used_by_the_copier() {
    // Giratina DLR 45 has only Chaos Crawler: copied in turn 3, and again in turn 5.
    let giratina = print("DLR", "45");
    let mut s = seek(giratina, InPlay::new(kangaskhan(), 0));
    // Under the Water card drawn in turn 5.
    let n = s.players[0].deck.len();
    s.players[0].deck.insert(n - 2, giratina);
    let mut game = Game::from_state(s.clone(), 1);
    game.step(&Action::Attack(0)).unwrap();
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(damage_on(&game, 1, Slot::Active), 120);
    game.step(&Action::EndTurn).unwrap();
    assert_eq!(game.state.turn, 5);
    let top = *game.state.players[0].deck.last().unwrap();
    assert_eq!(top, giratina);
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(game.legal_actions(), vec![Action::Attack(0)]);

    // A Giratina of Slowking's owner used Chaos Crawler last turn: the copy is not offered.
    s.attack_names_last[0] = vec!["Chaos Crawler"];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(0)).unwrap();
    assert!(effect_prompt(&game.state).is_none());
    assert_eq!(game.state.turn, 4);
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

    // Cresselia SFA 21: both attacks have a program, so both are offered (an attack without one
    // never is: `copyable_with` in src/rules/effect/attack_damage.rs).
    let cresselia = print("SFA", "21");
    let mut game = Game::from_state(setup(attacker(), InPlay::new(cresselia, 0)), 1);
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(
        game.legal_actions(),
        vec![Action::Attack(0), Action::Attack(1)]
    );
    game.step(&Action::Attack(0)).unwrap();
    assert!(logged(&game, EventKind::Damage).is_empty());
    assert_eq!(
        logged(&game, EventKind::Attack),
        vec![(0, Some(clefable), 0), (0, Some(cresselia), 0)]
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

/// Ninetales MEG 20: Supernatural Shapeshifter [C] uses the effect of the discarded top card.
fn ninetales() -> CardId {
    print("MEG", "20")
}

/// Mr. Mime TEF 63: Look-Alike Show [C] uses the effect of a Supporter in the opponent's hand.
fn mr_mime() -> CardId {
    print("TEF", "63")
}

/// Team Rocket's Persian ex DRI 150: Haughty Order [C C] uses an attack of a Pokémon among the
/// opponent's top 10 cards.
fn persian() -> CardId {
    print("DRI", "150")
}

/// Cheren: draw 3 cards.
fn cheren() -> CardId {
    print("WHT", "81")
}

/// Boss's Orders: needs a Benched Pokémon of the opponent to switch in.
fn boss() -> CardId {
    print("MEG", "114")
}

fn lt_surge() -> CardId {
    print("MEG", "120")
}

/// Canari: only if you discard another card from your hand; up to 4 Lightning Pokémon.
fn canari() -> CardId {
    print("ASC", "185")
}

/// Gladion's Final Battle: only when it is the last card in your hand.
fn gladion() -> CardId {
    print("PBL", "77")
}

fn ultra_ball() -> CardId {
    print("MEG", "131")
}

fn mist_energy() -> CardId {
    print("TEF", "161")
}

/// N's Sigilyph: Psychic Sphere 20, Victory Symbol (wins with exactly 1 Prize card left).
fn sigilyph() -> CardId {
    print("JTG", "64")
}

fn persian_energy(game: &Game) -> usize {
    game.state.players[0].active.as_ref().unwrap().energy.len()
}

/// Ninetales attacks with `top` (none: an empty deck) on top of its owner's deck.
fn shapeshift(top: Option<CardId>) -> State {
    let attacker = with_energy(ninetales(), &[EnergyType::Fire]);
    let mut s = setup(attacker, InPlay::new(charmander(), 0));
    match top {
        Some(c) => s.players[0].deck.push(c),
        None => s.players[0].deck.clear(),
    }
    s
}

#[test]
fn supernatural_shapeshifter_uses_a_discarded_supporter() {
    // Cheren: its owner draws 3. The card stays in the discard pile and is not played.
    let mut game = Game::from_state(shapeshift(Some(cheren())), 1);
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(game.state.players[0].discard, vec![cheren()]);
    assert_eq!(game.state.players[0].hand.len(), 3);
    assert_eq!(
        logged(&game, EventKind::Draw),
        vec![(0, None, 3), (1, None, 1)]
    );
    assert!(logged(&game, EventKind::PlayTrainer).is_empty());
    assert_eq!(
        logged(&game, EventKind::Attack),
        vec![(0, Some(ninetales()), 0)]
    );
    assert_eq!(game.state.turn, 4);

    // Boss's Orders asks its own question, and it is not the turn's Supporter.
    let mut s = shapeshift(Some(boss()));
    s.players[1].bench = vec![InPlay::new(froakie(), 0)];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(0)).unwrap();
    let prompt = effect_prompt(&game.state).unwrap();
    assert_eq!((prompt.kind, prompt.source), (PromptKind::Gust, boss()));
    assert_eq!(game.legal_actions(), vec![attack_theirs(Slot::Bench(0))]);
    assert_eq!(game.state.flags.supporter, None);
    game.step(&attack_theirs(Slot::Bench(0))).unwrap();
    let active = game.state.players[1].active.as_ref().unwrap();
    assert_eq!(active.top_card(), froakie());
    assert_eq!(game.state.players[0].discard, vec![boss()]);
    assert_eq!(game.state.turn, 4);

    // Nothing happens: Boss's Orders with no Benched Pokémon to switch in (its condition), an
    // Item, a Pokémon, an empty deck.
    for top in [Some(boss()), Some(ultra_ball()), Some(froakie()), None] {
        let mut game = Game::from_state(shapeshift(top), 1);
        game.step(&Action::Attack(0)).unwrap();
        assert_eq!(game.state.players[0].discard, Vec::from_iter(top));
        assert!(game.state.players[0].hand.is_empty());
        assert_eq!(game.state.turn, 4);
        assert_eq!(game.result(), None);
    }
}

#[test]
fn supernatural_shapeshifter_uses_eri_and_may_discard_none() {
    // Eri's "up to 2" is the attack's effect here, so it may discard no Item (Rulings Compendium
    // #2376).
    let eri = print("TEF", "146");
    let mut s = shapeshift(Some(eri));
    s.players[1].hand = vec![ultra_ball(), water()];
    let mut game = Game::from_state(s.clone(), 1);
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(trainer_options(&game), (vec![ultra_ball()], true));
    game.step(&Action::Done).unwrap();
    assert!(game.state.players[1].discard.is_empty());
    assert_eq!(game.state.turn, 4);
    // It may still discard one.
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(0)).unwrap();
    game.step(&Action::ChooseCard(ultra_ball())).unwrap();
    assert_eq!(game.state.players[1].discard, vec![ultra_ball()]);
    assert_eq!(game.state.turn, 4);
}

/// Mr. Mime attacks; the opponent holds `theirs` and has a Benched Froakie when `bench`.
fn look_alike(theirs: &[CardId], bench: bool) -> State {
    let attacker = with_energy(mr_mime(), &[EnergyType::Psychic]);
    let mut s = setup(attacker, InPlay::new(charmander(), 0));
    s.players[1].hand = theirs.to_vec();
    if bench {
        s.players[1].bench = vec![InPlay::new(froakie(), 0)];
    }
    s
}

fn attacked(s: State) -> Game {
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(0)).unwrap();
    game
}

#[test]
fn look_alike_show_uses_a_supporter_from_the_opponents_hand() {
    // The hand is revealed; the Supporters whose effect can be used now are offered, and Done.
    let theirs = [cheren(), boss(), ultra_ball(), water()];
    let mut game = attacked(look_alike(&theirs, false));
    assert_eq!(logged(&game, EventKind::Reveal).len(), 4);
    let prompt = effect_prompt(&game.state).unwrap();
    assert_eq!(
        (prompt.kind, prompt.source),
        (PromptKind::ChooseFromOppHand, mr_mime())
    );
    // Not Boss's Orders: they have no Benched Pokémon to switch in.
    assert_eq!(trainer_options(&game), (vec![cheren()], true));
    game.step(&Action::ChooseCard(cheren())).unwrap();
    // Mr. Mime's owner draws 3; Cheren stays in their hand and is not played.
    assert_eq!(game.state.players[0].hand.len(), 3);
    assert_eq!(game.state.players[1].hand.len(), 5); // and the card drawn in turn 4
    assert!(game.state.players[1].hand.contains(&cheren()));
    assert!(logged(&game, EventKind::PlayTrainer).is_empty());
    assert_eq!(game.state.turn, 4);

    // With their Bench, Boss's Orders asks its gust as its own question.
    let mut game = attacked(look_alike(&theirs, true));
    assert_eq!(
        trainer_options(&game),
        (sorted(vec![cheren(), boss()]), true)
    );
    game.step(&Action::ChooseCard(boss())).unwrap();
    let prompt = effect_prompt(&game.state).unwrap();
    assert_eq!((prompt.kind, prompt.source), (PromptKind::Gust, boss()));
    assert_eq!(game.state.flags.supporter, None);
    game.step(&attack_theirs(Slot::Bench(0))).unwrap();
    let active = game.state.players[1].active.as_ref().unwrap();
    assert_eq!(active.top_card(), froakie());
    assert!(game.state.players[1].hand.contains(&boss()));
    assert_eq!(game.state.turn, 4);

    // Done uses nothing.
    let mut game = attacked(look_alike(&theirs, true));
    game.step(&Action::Done).unwrap();
    assert!(game.state.players[0].hand.is_empty());
    assert_eq!(game.state.players[1].bench[0].top_card(), froakie());
    assert_eq!(game.state.turn, 4);

    // No Supporter they could use: no question.
    let game = attacked(look_alike(&[boss(), ultra_ball()], false));
    assert_eq!(logged(&game, EventKind::Reveal).len(), 2);
    assert_eq!(game.state.turn, 4);
}

/// The used card is not in its user's hand: its conditions are checked as if it were played from
/// there.
#[test]
fn a_used_supporter_checks_its_conditions_as_if_played_from_the_hand() {
    let theirs = [canari(), gladion()];
    // An empty hand: Gladion's Final Battle would be the last card in it; Canari has nothing
    // else to discard.
    let game = attacked(look_alike(&theirs, false));
    assert_eq!(trainer_options(&game), (vec![gladion()], true));

    // One card: Canari discards it; Gladion's Final Battle would not be the last card.
    let zeraora = zeraora();
    let mut s = look_alike(&theirs, false);
    s.players[0].hand = vec![water()];
    s.players[0].deck.push(zeraora);
    let mut game = attacked(s);
    assert_eq!(trainer_options(&game), (vec![canari()], true));
    game.step(&Action::ChooseCard(canari())).unwrap();
    let prompt = effect_prompt(&game.state).unwrap();
    assert_eq!(
        (prompt.kind, prompt.source),
        (PromptKind::DiscardFromHand, canari())
    );
    game.step(&Action::ChooseCard(water())).unwrap();
    assert_eq!(trainer_options(&game), (vec![zeraora], true));
    game.step(&Action::ChooseCard(zeraora)).unwrap();
    game.step(&Action::Done).unwrap();
    assert_eq!(game.state.players[0].hand, vec![zeraora]);
    assert_eq!(game.state.players[0].discard, vec![water()]);
    assert!(game.state.players[1].hand.contains(&canari()));
    assert_eq!(game.state.turn, 4);
}

/// The Supporter's effect is the attack's: Mist Energy on their only Benched Pokémon stops the
/// gust of a used Boss's Orders (a played one may choose it). Mist Energy on their Active doesn't:
/// the gust is an effect on the Benched Pokémon only.
#[test]
fn a_used_supporter_is_an_effect_of_the_attack() {
    let misty = |card: CardId| {
        let mut m = InPlay::new(card, 0);
        m.energy = vec![mist_energy()];
        m
    };
    let attacker = || with_energy(mr_mime(), &[EnergyType::Psychic]);
    let mut s = setup(attacker(), InPlay::new(charmander(), 0));
    s.players[1].hand = vec![boss()];
    s.players[1].bench = vec![misty(froakie())];
    let mut game = attacked(s);
    game.step(&Action::ChooseCard(boss())).unwrap();
    // No gust question: the turn is over, their Active stays.
    assert_eq!(game.state.turn, 4);
    let active = game.state.players[1].active.as_ref().unwrap();
    assert_eq!(active.top_card(), charmander());

    // Their Active has the Mist Energy: the Benched Froakie is switched in.
    let mut s = setup(attacker(), misty(charmander()));
    s.players[1].hand = vec![boss()];
    s.players[1].bench = vec![InPlay::new(froakie(), 0)];
    let mut game = attacked(s);
    game.step(&Action::ChooseCard(boss())).unwrap();
    assert_eq!(game.legal_actions(), vec![attack_theirs(Slot::Bench(0))]);
    game.step(&attack_theirs(Slot::Bench(0))).unwrap();
    assert_eq!(game.state.turn, 4);
    let active = game.state.players[1].active.as_ref().unwrap();
    assert_eq!(active.top_card(), froakie());
}

/// A used Supporter is the attack's effect, not a card played from the hand: a Pokémon with Mist
/// Energy (against attacks) is out of reach of a used Boss's Orders, but their Fraxure (against
/// Items and Supporters the opponent plays from their hand) is not.
#[test]
fn a_used_supporter_is_stopped_by_attack_shields_only() {
    let mut misty = InPlay::new(froakie(), 0);
    misty.energy = vec![mist_energy()];
    let both = vec![attack_theirs(Slot::Bench(0)), attack_theirs(Slot::Bench(1))];
    let cases = [
        (misty, vec![attack_theirs(Slot::Bench(1))]),
        (InPlay::new(print("SFA", "45"), 0), both),
    ];
    for (shielded, targets) in cases {
        let mut s = look_alike(&[boss()], false);
        s.players[1].bench = vec![shielded, InPlay::new(froakie(), 0)];
        let mut game = attacked(s);
        game.step(&Action::ChooseCard(boss())).unwrap();
        assert_eq!(game.legal_actions(), targets);
    }
}

/// A used Supporter whose gust moves nothing (every Benched Pokémon shielded) stops there, like a
/// played one; the attack that used it goes on and ends the turn.
#[test]
fn a_used_supporter_stops_after_a_gust_that_moves_nothing() {
    let mut misty = InPlay::new(froakie(), 0);
    misty.energy = vec![mist_energy()];
    // Look-Alike Show with Boss's Orders: nothing is asked or switched.
    let mut s = look_alike(&[boss()], false);
    s.players[1].bench = vec![misty.clone()];
    let mut game = attacked(s);
    game.step(&Action::ChooseCard(boss())).unwrap();
    assert!(logged(&game, EventKind::Switch).is_empty());
    assert_eq!(logged(&game, EventKind::Attack).len(), 1);
    assert!(game.state.effects.is_empty());
    assert_eq!(game.state.turn, 4);
    let active = game.state.players[1].active.as_ref().unwrap();
    assert_eq!(active.top_card(), charmander());

    // Supernatural Shapeshifter with Lisia's Appeal: the Active that stays is not Confused.
    let mut s = shapeshift(Some(print("SSP", "179")));
    s.players[1].bench = vec![misty];
    let game = attacked(s);
    assert!(logged(&game, EventKind::Switch).is_empty());
    assert_eq!(game.state.turn, 4);
    let active = game.state.players[1].active.as_ref().unwrap();
    assert_eq!((active.top_card(), active.rotation), (charmander(), None));
}

/// Persian ex attacks `defender`; the opponent's deck is 10 Water under `top` (the last card on
/// top).
fn haughty(top: &[CardId], defender: InPlay) -> State {
    let attacker = with_energy(persian(), &[EnergyType::Water; 2]);
    let mut s = setup(attacker, defender);
    s.players[1].deck.extend_from_slice(top);
    s
}

#[test]
fn haughty_order_uses_an_attack_from_the_opponents_top_ten() {
    // The top 10: Slowking, Dragapult ex and 8 Water; 2 Water stay in the deck.
    let state = haughty(&[slowking(), dragapult()], InPlay::new(kangaskhan(), 0));
    let mut game = attacked(state.clone());
    assert_eq!(logged(&game, EventKind::Reveal).len(), 10);
    assert_eq!(game.state.players[1].deck.len(), 2);
    assert_eq!(
        effect_prompt(&game.state).unwrap().kind,
        PromptKind::LookTop
    );
    assert_eq!(
        trainer_options(&game),
        (sorted(vec![slowking(), dragapult()]), true)
    );
    game.step(&Action::ChooseCard(slowking())).unwrap();
    // Seek Inspiration (it copies an attack itself) and Super Psy Bolt, without their cost.
    assert_eq!(
        effect_prompt(&game.state).unwrap().kind,
        PromptKind::ChooseAttack
    );
    assert_eq!(
        game.legal_actions(),
        vec![Action::Attack(0), Action::Attack(1)]
    );
    game.step(&Action::Attack(1)).unwrap();
    // One hit, the used attack's 120 (Haughty Order does no damage of its own).
    assert_eq!(
        logged(&game, EventKind::Damage),
        vec![(1, Some(kangaskhan()), 120)]
    );
    assert_eq!(
        logged(&game, EventKind::Attack),
        vec![(0, Some(persian()), 0), (0, Some(slowking()), 1)]
    );
    assert_eq!(persian_energy(&game), 2);
    // Then the revealed cards are shuffled into their deck, and the turn ends once.
    assert_eq!(logged(&game, EventKind::Shuffle), vec![(1, None, 0)]);
    let them = &game.state.players[1];
    assert_eq!(them.deck.len() + them.hand.len(), 12);
    assert_eq!((game.state.turn, game.state.current), (4, 1));
    assert_eq!(logged(&game, EventKind::Draw), vec![(1, None, 1)]);

    // Done uses nothing; the cards still go back.
    let mut game = attacked(state);
    game.step(&Action::Done).unwrap();
    assert!(logged(&game, EventKind::Damage).is_empty());
    assert_eq!(logged(&game, EventKind::Attack).len(), 1);
    assert_eq!(logged(&game, EventKind::Shuffle), vec![(1, None, 0)]);
    assert_eq!(game.state.turn, 4);

    // No Pokémon among them: no question.
    let game = attacked(haughty(&[], InPlay::new(kangaskhan(), 0)));
    assert_eq!(game.state.turn, 4);
    assert_eq!(logged(&game, EventKind::Shuffle), vec![(1, None, 0)]);
    assert_eq!(game.state.players[1].deck.len(), 9);
}

/// Haughty Order may use an attack that copies an attack (Clefable's Metronome): it copies by its
/// own text, here an attack of the opponent's Active (https://compendium.pokegym.net/ruling/656/).
#[test]
fn haughty_order_may_use_an_attack_that_copies() {
    let clefable = print("TWM", "79");
    let mut game = attacked(haughty(&[clefable], InPlay::new(dragapult(), 0)));
    game.step(&Action::ChooseCard(clefable)).unwrap();
    assert_eq!(
        game.legal_actions(),
        vec![Action::Attack(0), Action::Attack(1)]
    );
    game.step(&Action::Attack(0)).unwrap(); // Metronome
    assert_eq!(
        effect_prompt(&game.state).unwrap().kind,
        PromptKind::ChooseAttack
    );
    game.step(&Action::Attack(0)).unwrap(); // Jet Headbutt
    assert_eq!(
        logged(&game, EventKind::Damage),
        vec![(1, Some(dragapult()), 70)]
    );
    assert_eq!(
        logged(&game, EventKind::Attack),
        vec![
            (0, Some(persian()), 0),
            (0, Some(clefable), 0),
            (0, Some(dragapult()), 0)
        ]
    );
    assert_eq!(game.state.turn, 4);
}

/// The used attack's own question comes while the revealed cards wait in Haughty Order; Haughty
/// Order then goes on (the cards go back) before the Knock Outs are resolved.
#[test]
fn a_used_attack_hands_back_to_the_attack_that_used_it() {
    let mut s = haughty(&[kyurem()], InPlay::new(charmander(), 0));
    s.players[1].bench = vec![InPlay::new(froakie(), 0), InPlay::new(kangaskhan(), 0)];
    let mut game = attacked(s);
    game.step(&Action::ChooseCard(kyurem())).unwrap();
    game.step(&Action::Attack(0)).unwrap(); // Trifrost
    assert_eq!(persian_energy(&game), 0);
    assert_eq!(
        effect_prompt(&game.state).unwrap().kind,
        PromptKind::DamageTo
    );
    game.step(&attack_theirs(Slot::Active)).unwrap();
    game.step(&attack_theirs(Slot::Bench(0))).unwrap();
    assert_eq!(game.state.players[1].deck.len(), 1);
    assert!(logged(&game, EventKind::Shuffle).is_empty());
    game.step(&attack_theirs(Slot::Bench(1))).unwrap();
    let kinds: Vec<EventKind> = game.state.events.iter().map(|e| e.kind).collect();
    let shuffled = kinds.iter().position(|&k| k == EventKind::Shuffle).unwrap();
    let knocked_out = kinds
        .iter()
        .position(|&k| k == EventKind::KnockOut)
        .unwrap();
    assert!(shuffled < knocked_out);
    assert_eq!(game.state.players[1].deck.len(), 11);
    assert_eq!(logged(&game, EventKind::KnockOut).len(), 2);
    assert_eq!(game.state.players[0].prizes.len(), 4);
    assert_eq!(
        game.state.pending.last().unwrap().decision,
        Decision::PromoteActive
    );
    game.step(&choose_slot(Side::Mine, Slot::Bench(0))).unwrap();
    assert_eq!(game.state.turn, 4);
}

#[test]
fn a_used_effect_may_end_the_game() {
    // Haughty Order uses N's Sigilyph's Victory Symbol with 1 Prize card left: the game is won,
    // and the revealed cards are not lost.
    let mut s = haughty(&[sigilyph()], InPlay::new(charmander(), 0));
    s.players[0].prizes = vec![water()];
    let cards = s.cards_of(1).len();
    let mut game = attacked(s);
    game.step(&Action::ChooseCard(sigilyph())).unwrap();
    assert_eq!(
        game.legal_actions(),
        vec![Action::Attack(0), Action::Attack(1)]
    );
    game.step(&Action::Attack(1)).unwrap();
    assert_eq!(game.result(), Some(GameResult::Win(0)));
    assert!(game.state.effects.is_empty() && game.state.pending.is_empty());
    assert_eq!(game.state.cards_of(1).len(), cards);

    // Supernatural Shapeshifter uses Lt. Surge's Bargain: the opponent answers, and Ninetales's
    // owner taking their last Prize card wins.
    let mut s = shapeshift(Some(lt_surge()));
    s.players[0].prizes = vec![water()];
    let mut game = attacked(s);
    assert_eq!(game.decision_player(), 1);
    assert_eq!(effect_prompt(&game.state).unwrap().source, lt_surge());
    assert_eq!(game.legal_actions(), vec![Action::Yes, Action::Done]);
    game.step(&Action::Yes).unwrap();
    assert_eq!(game.result(), Some(GameResult::Win(0)));
    assert!(game.state.effects.is_empty() && game.state.pending.is_empty());
}

/// A used Supporter is not played, so "instead of discarding it" does not apply: Tate & Liza's
/// Training stays in the discard pile (Supernatural Shapeshifter), and Caretaker stays in their
/// hand while the attacker's own copy in the discard pile does not move (Look-Alike Show).
#[test]
fn a_used_supporter_does_not_keep_itself() {
    let (tate, pyroduct) = (print("DLR", "102"), print("DLR", "94"));
    let mut s = shapeshift(Some(tate));
    s.stadium = Some((pyroduct, 1));
    let game = attacked(s);
    let me = &game.state.players[0];
    assert_eq!(me.hand.len(), 2);
    assert_eq!(me.discard, vec![tate]);

    let (caretaker, center) = (print("TWM", "144"), print("TWM", "146"));
    let mut s = look_alike(&[caretaker], false);
    s.stadium = Some((center, 1));
    s.players[0].discard = vec![caretaker];
    let mut game = attacked(s);
    game.step(&Action::ChooseCard(caretaker)).unwrap();
    let me = &game.state.players[0];
    assert_eq!(me.hand.len(), 2);
    assert_eq!(me.discard, vec![caretaker]);
    assert!(game.state.players[1].hand.contains(&caretaker));
    assert_eq!(game.state.turn, 4);
}

#[test]
fn skill_thief_copies_any_attack_of_theirs_when_the_hand_is_empty() {
    // Thievul PBL 54 Skill Thief ([C, C], no damage): with an empty hand, an attack of any of
    // their Pokémon in play is used as this attack, without paying its cost.
    let thievul = print("PBL", "54");
    let attacker = || with_energy(thievul, &[EnergyType::Water; 2]);
    let mut s = setup(attacker(), InPlay::new(charmander(), 0));
    // Team Rocket's Mimikyu's only attack copies an attack itself; it is offered too.
    s.players[1].bench = vec![
        InPlay::new(dragapult(), 0),
        InPlay::new(thievul, 0),
        InPlay::new(mimikyu(), 0),
    ];
    let mut game = Game::from_state(s.clone(), 1);
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(effect_prompt(&game.state).unwrap().kind, PromptKind::Heal);
    assert_eq!(
        game.legal_actions(),
        vec![
            choose_slot(Side::Theirs, Slot::Active),
            choose_slot(Side::Theirs, Slot::Bench(0)),
            choose_slot(Side::Theirs, Slot::Bench(1)),
            choose_slot(Side::Theirs, Slot::Bench(2)),
        ]
    );
    // Another Thievul: its own Skill Thief and Sharp Fang.
    game.step(&choose_slot(Side::Theirs, Slot::Bench(1)))
        .unwrap();
    assert_eq!(
        effect_prompt(&game.state).unwrap().kind,
        PromptKind::ChooseAttack
    );
    assert_eq!(
        game.legal_actions(),
        vec![Action::Attack(0), Action::Attack(1)]
    );

    let mut game = Game::from_state(s.clone(), 1);
    game.step(&Action::Attack(0)).unwrap();
    game.step(&choose_slot(Side::Theirs, Slot::Bench(0)))
        .unwrap();
    assert_eq!(
        game.legal_actions(),
        vec![Action::Attack(0), Action::Attack(1)]
    );
    game.step(&Action::Attack(0)).unwrap(); // Jet Headbutt, cost not paid
    assert_eq!(
        logged(&game, EventKind::Damage),
        vec![(1, Some(charmander()), 70)]
    );
    assert_eq!(
        logged(&game, EventKind::Attack),
        vec![(0, Some(thievul), 0), (0, Some(dragapult()), 0)]
    );
    assert_eq!(game.state.turn, 4);

    // A card in hand: the attack does nothing.
    let mut full = s.clone();
    full.players[0].hand = vec![water()];
    let mut game = Game::from_state(full, 1);
    game.step(&Action::Attack(0)).unwrap();
    assert!(effect_prompt(&game.state).is_none());
    assert!(logged(&game, EventKind::Damage).is_empty());
    assert_eq!(game.state.turn, 4);

    // Nothing to copy (only Giratina in play, and a Giratina of Thievul's owner used Chaos
    // Crawler last turn): nothing is asked.
    let mut bare = s;
    bare.players[1].active = Some(InPlay::new(print("DLR", "45"), 0));
    bare.players[1].bench.clear();
    bare.attack_names_last[0] = vec!["Chaos Crawler"];
    let mut game = Game::from_state(bare, 1);
    game.step(&Action::Attack(0)).unwrap();
    assert!(effect_prompt(&game.state).is_none());
    assert_eq!(logged(&game, EventKind::Attack).len(), 1);
    assert_eq!(game.state.turn, 4);
}
