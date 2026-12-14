//! Energy units: an attached Energy provides units, each paying one or more types. Costs,
//! counts, Retreat and the observation all read the same units, recomputed from the board.

use pkm_engine::actions::Action;
use pkm_engine::cards::{CardId, EnergyType, provides};
use pkm_engine::game::Game;
use pkm_engine::state::{Decision, EventKind, InPlay, Slot, State};
use pkm_engine::testing::{energy, in_main, in_play, logged, options, print};

use crate::common::{
    charmander, dragapult, evolved, fezandipiti, froakie, hits, kangaskhan, mine, setup, sorted,
    theirs, water,
};

fn prism() -> CardId {
    print("BLK", "86")
}

fn neo_upper() -> CardId {
    print("TEF", "162")
}

fn luminous() -> CardId {
    print("TWM", "226")
}

fn mist() -> CardId {
    print("TEF", "161")
}

/// Stage 2 Grass, Wild Growth; Solar Beam 140 for [G, G, C, C]; 160 HP.
fn meganium() -> CardId {
    print("MEG", "10")
}

/// Teal Mask Ogerpon ex: Myriad Leaf Shower 30+ for [G, G, G], +30 per Energy on both Actives.
fn ogerpon() -> CardId {
    print("TWM", "25")
}

/// Charmeleon: Stage 1 Fire, Steady Firebreathing 40 for [Fire].
fn charmeleon() -> CardId {
    print("PFL", "12")
}

/// Dudunsparce: Stage 1, Retreat Cost 3.
fn dudunsparce() -> CardId {
    print("TEF", "129")
}

/// Heal 80 from the Active with 3 or more Energy attached.
fn jumbo_ice_cream() -> CardId {
    print("PFL", "91")
}

fn grass() -> CardId {
    energy(EnergyType::Grass)
}

/// Ogerpon Active with `attached` (30 damage, so Jumbo Ice Cream heals), Meganium on the Bench,
/// Jumbo Ice Cream in the hand; their Active is Mega Kangaskhan ex.
fn ogerpon_board(attached: &[CardId]) -> State {
    let mut mon = in_play(ogerpon(), attached);
    mon.damage = 30;
    let mut s = setup(mon, InPlay::new(kangaskhan(), 0));
    s.players[0].bench = vec![InPlay::new(meganium(), 0)];
    s.players[0].hand = vec![jumbo_ice_cream()];
    s
}

#[test]
fn units_drive_costs_counts_retreat_and_observation() {
    let board = || ogerpon_board(&[grass(), grass()]);
    // Without Meganium the same two Grass pay nothing of [G, G, G] and fail the "3 or more".
    let mut alone = board();
    alone.players[0].bench.clear();
    let alone = Game::from_state(alone, 1);
    assert!(!alone.legal_actions().contains(&Action::Attack(0)));
    assert!(
        !alone
            .legal_actions()
            .contains(&Action::PlayTrainer(jumbo_ice_cream()))
    );

    // With it: one board, four units for the cost, the count, the Retreat and the observation.
    let game = Game::from_state(board(), 1);
    assert!(game.legal_actions().contains(&Action::Attack(0)));
    assert!(
        game.legal_actions()
            .contains(&Action::PlayTrainer(jumbo_ice_cream()))
    );
    assert_eq!(game.observe(0).pokemon_feats[0][0][10], 4.0);

    let mut game = Game::from_state(board(), 1);
    game.step(&Action::PlayTrainer(jumbo_ice_cream())).unwrap();
    assert_eq!(game.state.players[0].active.as_ref().unwrap().damage, 0);

    // Retreat Cost 1, one distinct card: no decision, one Grass (2 units) pays it.
    let mut game = Game::from_state(board(), 1);
    game.step(&Action::Retreat { to: 0 }).unwrap();
    assert!(in_main(&game));
    assert_eq!(
        logged(&game, EventKind::Discard),
        vec![(0, Some(grass()), 0)]
    );
    assert_eq!(game.state.players[0].bench[0].energy, vec![grass()]);

    let mut game = Game::from_state(board(), 1);
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(hits(&game, 1), vec![(Some(kangaskhan()), 30 + 30 * 4)]);
}

#[test]
fn retreat_pays_with_units() {
    let board = |attached: &[CardId], meganium_on_bench: bool| {
        let mut s = setup(
            in_play(dudunsparce(), attached),
            InPlay::new(kangaskhan(), 0),
        );
        s.players[0].bench = vec![InPlay::new(charmander(), 0)];
        if meganium_on_bench {
            s.players[0].bench.push(InPlay::new(meganium(), 0));
        }
        Game::from_state(s, 1)
    };
    let retreats = |game: &Game| {
        game.legal_actions()
            .iter()
            .any(|a| matches!(a, Action::Retreat { .. }))
    };
    // Two Grass: 2 units without Meganium, 4 with it (Retreat Cost 3).
    assert!(!retreats(&board(&[grass(), grass()], false)));
    assert!(!retreats(&board(&[grass()], true)));

    // 2 + 2 + 1 units for a cost of 3: the player picks, by units.
    let mut game = board(&[grass(), grass(), water()], true);
    game.step(&Action::Retreat { to: 0 }).unwrap();
    let decision = game.state.pending.last().map(|p| p.decision);
    assert_eq!(
        decision,
        Some(Decision::RetreatPayment {
            remaining: 3,
            to: 0
        })
    );
    assert_eq!(game.observe(0).global[15], 3.0);
    game.step(&Action::ChooseCard(grass())).unwrap();
    assert_eq!(game.observe(0).global[15], 1.0);
    game.step(&Action::ChooseCard(water())).unwrap();
    assert!(in_main(&game));
    assert_eq!(logged(&game, EventKind::Retreat).len(), 1);
    assert_eq!(game.state.players[0].bench[0].energy, vec![grass()]);

    // Two Grass, 4 units for a cost of 3: one distinct card, no decision, both discarded.
    let mut game = board(&[grass(), grass()], true);
    game.step(&Action::Retreat { to: 0 }).unwrap();
    assert!(in_main(&game));
    assert_eq!(logged(&game, EventKind::Discard).len(), 2);
    assert!(game.state.players[0].bench[0].energy.is_empty());
}

#[test]
fn jumbo_ice_cream_is_played_under_life_locked_and_heals_nothing() {
    // Yveltal 30C 100 (Life-Locked) on their Bench: another effect stops the heal, not the game
    // state, so the card is played and the damage stays.
    let mut s = ogerpon_board(&[grass(), grass(), grass()]);
    s.players[1].bench = vec![InPlay::new(print("30C", "100"), 0)];
    let jumbo = Action::PlayTrainer(jumbo_ice_cream());
    let mut game = Game::from_state(s, 1);
    assert!(game.legal_actions().contains(&jumbo));
    game.step(&jumbo).unwrap();
    assert!(in_main(&game));
    let me = &game.state.players[0];
    assert_eq!(me.active.as_ref().unwrap().damage, 30);
    assert!(me.hand.is_empty());
    assert_eq!(me.discard, vec![jumbo_ice_cream()]);
}

#[test]
fn units_follow_the_board() {
    // Meganium Knocked Out: the same two Grass are two units again.
    let mut s = ogerpon_board(&[grass(), grass()]);
    s.players[0].bench[0].damage = 100;
    s.players[1].active = Some(in_play(fezandipiti(), &[water(), water(), water()]));
    let mut game = Game::from_state(s, 1);
    assert!(
        game.legal_actions()
            .contains(&Action::PlayTrainer(jumbo_ice_cream()))
    );
    game.step(&Action::EndTurn).unwrap();
    game.step(&Action::Attack(0)).unwrap(); // Cruel Arrow: 100 to 1 chosen Pokémon
    game.step(&theirs(Slot::Bench(0))).unwrap();
    assert_eq!((game.state.turn, game.state.current), (5, 0));
    assert!(game.state.players[0].bench.is_empty());
    assert!(
        !game
            .legal_actions()
            .contains(&Action::PlayTrainer(jumbo_ice_cream()))
    );

    // Prism Energy on Charmander pays Fire; after evolving into Charmeleon it is Colorless.
    let mut s = setup(
        in_play(charmander(), &[prism(), water()]),
        InPlay::new(kangaskhan(), 0),
    );
    s.players[0].hand = vec![charmeleon()];
    let mut game = Game::from_state(s, 1);
    assert!(game.legal_actions().contains(&Action::Attack(0)));
    let evolve = Action::Evolve {
        card: charmeleon(),
        target: Slot::Active,
    };
    game.step(&evolve).unwrap();
    assert!(!game.legal_actions().contains(&Action::Attack(0)));

    // Luminous Energy turns Colorless once another Special Energy is attached.
    let mut s = setup(
        in_play(charmander(), &[luminous(), water()]),
        InPlay::new(kangaskhan(), 0),
    );
    s.players[0].hand = vec![mist()];
    let mut game = Game::from_state(s, 1);
    assert!(game.legal_actions().contains(&Action::Attack(0)));
    let attach = Action::AttachEnergy {
        card: mist(),
        target: Slot::Active,
    };
    game.step(&attach).unwrap();
    assert!(!game.legal_actions().contains(&Action::Attack(0)));
}

/// Energy columns 10-17 of every Energy card without a unit rule: one per printed type (Dragon and
/// Colorless untracked), exactly as before units existed.
#[test]
fn energy_columns_unchanged_for_older_energy() {
    let mut older: Vec<CardId> = [
        EnergyType::Grass,
        EnergyType::Fire,
        EnergyType::Water,
        EnergyType::Lightning,
        EnergyType::Psychic,
        EnergyType::Fighting,
        EnergyType::Darkness,
        EnergyType::Metal,
    ]
    .into_iter()
    .map(energy)
    .collect();
    for (set, number) in [
        ("POR", "88"),  // Telepathic Psychic Energy
        ("TWM", "166"), // Boomerang Energy
        ("TEF", "161"), // Mist Energy
        ("JTG", "159"), // Spiky Energy
        ("POR", "86"),  // Growing Grass Energy
        ("SSP", "191"), // Enriching Energy
    ] {
        older.push(print(set, number));
    }
    for e in older {
        let s = setup(in_play(charmander(), &[e, e]), InPlay::new(kangaskhan(), 0));
        let f = Game::from_state(s, 1).observe(0).pokemon_feats[0][0];
        let mut want = [0.0; 8];
        for &t in provides(e) {
            if (t as usize) < 8 {
                want[t as usize] += 2.0;
            }
        }
        assert_eq!(f[10..18], want, "{e}");
    }
}

/// "For each Fire Energy and each Lightning Energy" counts units: a unit that can be either type
/// is one Energy, counted once (Mega Rayquaza ex Storm Emerald, 50 per unit, all my Pokémon).
#[test]
fn either_type_filters_count_units_once() {
    let fire = energy(EnergyType::Fire);
    let lightning = energy(EnergyType::Lightning);
    let storm = |attached: &[CardId], bench: Option<InPlay>| {
        let mut s = setup(
            in_play(print("DLR", "84"), attached),
            InPlay::new(kangaskhan(), 0),
        );
        s.players[0].bench.extend(bench);
        let mut game = Game::from_state(s, 1);
        game.step(&Action::Attack(0)).unwrap();
        hits(&game, 1)
    };
    let hit = |d: i16| vec![(Some(kangaskhan()), d)];
    assert_eq!(storm(&[fire, lightning, water()], None), hit(100));
    // Prism Energy on a Basic and Luminous Energy alone pay every type: each counts once.
    assert_eq!(storm(&[prism(), lightning, water()], None), hit(100));
    assert_eq!(storm(&[luminous(), lightning, water()], None), hit(100));
    // With Prism there, Luminous is Colorless: Prism and Lightning count.
    assert_eq!(storm(&[prism(), luminous(), lightning], None), hit(100));
    // Neo Upper Energy on a Benched Stage 2: two units of every type; on a Stage 1, Colorless.
    let dragapult_line = [
        print("TWM", "128"),
        print("TWM", "129"),
        print("TWM", "130"),
    ];
    let stage2 = evolved(&dragapult_line, &[neo_upper()]);
    let stage1 = evolved(&dragapult_line[..2], &[neo_upper()]);
    assert_eq!(storm(&[fire, lightning, water()], Some(stage2)), hit(200));
    assert_eq!(storm(&[fire, lightning, water()], Some(stage1)), hit(100));
}

#[test]
fn sunny_assist_moves_all_energy_to_a_chosen_benched_pokemon() {
    // Castform Sunny Form SSP 20 Sunny Assist (1, [R, C]): 50, then all its Energy go to 1 of
    // my Benched Pokémon.
    let castform = print("SSP", "20");
    let (fire, grass) = (energy(EnergyType::Fire), energy(EnergyType::Grass));
    let mut s = setup(
        in_play(castform, &[fire, fire, grass]),
        InPlay::new(charmander(), 0),
    );
    s.players[0].bench = vec![InPlay::new(charmander(), 0), InPlay::new(froakie(), 0)];
    let mut game = Game::from_state(s.clone(), 1);
    game.step(&Action::Attack(1)).unwrap();
    assert_eq!(game.state.players[1].active.as_ref().unwrap().damage, 50);
    // Which Benched Pokémon: the Active is not an option.
    assert_eq!(game.legal_actions().len(), 2);
    assert!(game.legal_actions().contains(&mine(Slot::Bench(1))));
    game.step(&mine(Slot::Bench(1))).unwrap();
    // Then its cards, one at a time, no `Done`, until none is left (`n: u8::MAX`: all).
    for (card, left) in [
        (fire, vec![fire, grass]),
        (grass, vec![fire, grass]),
        (fire, vec![fire]),
    ] {
        assert_eq!(options(&game), (sorted(left), false));
        game.step(&Action::ChooseCard(card)).unwrap();
    }
    let me = &game.state.players[0];
    assert!(me.active.as_ref().unwrap().energy.is_empty());
    assert!(me.bench[0].energy.is_empty());
    assert_eq!(
        sorted(me.bench[1].energy.clone()),
        sorted(vec![fire, fire, grass])
    );
    assert_eq!(logged(&game, EventKind::Attach).len(), 3);
    assert_eq!((game.state.turn, game.state.current), (4, 1));
    // No Bench: only the damage.
    s.players[0].bench.clear();
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(1)).unwrap();
    assert_eq!(
        game.state.players[0].active.as_ref().unwrap().energy.len(),
        3
    );
    assert!(logged(&game, EventKind::Attach).is_empty());
    assert_eq!(game.state.turn, 4);
}

#[test]
fn backfire_puts_two_fire_energy_into_the_hand() {
    // Volcanion MEG 25 Backfire (1, [R, R, C]): 130, then 2 Fire Energy attached to it go to
    // the hand, one choice at a time; the Water stays.
    let (fire, water) = (energy(EnergyType::Fire), energy(EnergyType::Water));
    let s = setup(
        in_play(print("MEG", "25"), &[fire, fire, water]),
        in_play(print("MEG", "104"), &[]),
    );
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(1)).unwrap();
    assert_eq!(game.legal_actions(), vec![Action::ChooseCard(fire)]);
    game.step(&Action::ChooseCard(fire)).unwrap();
    assert_eq!(game.legal_actions(), vec![Action::ChooseCard(fire)]);
    game.step(&Action::ChooseCard(fire)).unwrap();
    assert_eq!(game.state.players[0].hand, vec![fire, fire]);
    assert_eq!(
        game.state.players[0].active.as_ref().unwrap().energy,
        vec![water]
    );
    assert_eq!(logged(&game, EventKind::ToHand).len(), 2);
    assert_eq!((game.state.turn, game.state.current), (4, 1));
}

#[test]
fn storm_bolt_moves_all_energy_to_the_bench_in_any_way() {
    // Kilowattrel SSP 67 (Storm Bolt, 160): move all Energy from this Pokémon to the Bench.
    let kilowattrel = print("SSP", "67");
    let (lightning, fire) = (energy(EnergyType::Lightning), energy(EnergyType::Fire));
    let mut s = setup(
        in_play(kilowattrel, &[lightning, lightning, fire]),
        InPlay::new(dragapult(), 0),
    );
    s.players[0].bench = vec![InPlay::new(charmander(), 0), InPlay::new(froakie(), 0)];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(1)).unwrap();
    assert_eq!(hits(&game, 1), vec![(Some(dragapult()), 160)]);

    // One Energy at a time, in the order they are attached: each goes to a Benched Pokémon.
    let options = vec![mine(Slot::Bench(0)), mine(Slot::Bench(1))];
    assert_eq!(game.legal_actions(), options);
    game.step(&mine(Slot::Bench(1))).unwrap();
    assert_eq!(game.legal_actions(), options);
    game.step(&mine(Slot::Bench(0))).unwrap();
    game.step(&mine(Slot::Bench(1))).unwrap();
    assert!(
        game.state.players[0]
            .active
            .as_ref()
            .unwrap()
            .energy
            .is_empty()
    );
    assert_eq!(game.state.players[0].bench[0].energy, vec![lightning]);
    assert_eq!(game.state.players[0].bench[1].energy, vec![lightning, fire]);
    assert_eq!(logged(&game, EventKind::Attach).len(), 3);
    assert!(logged(&game, EventKind::Attach).iter().all(|a| a.0 == 0));
    assert_eq!(game.state.turn, 4);
    assert!(game.state.effects.is_empty());

    // No Benched Pokémon: the damage is dealt and the Energy stays.
    let mut s = setup(
        in_play(kilowattrel, &[lightning, lightning, fire]),
        InPlay::new(dragapult(), 0),
    );
    s.players[0].bench.clear();
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(1)).unwrap();
    assert_eq!(hits(&game, 1), vec![(Some(dragapult()), 160)]);
    assert_eq!(game.state.turn, 4);
    let energy_left = game.state.players[0].active.as_ref().unwrap().energy.len();
    assert_eq!(energy_left, 3);
}
