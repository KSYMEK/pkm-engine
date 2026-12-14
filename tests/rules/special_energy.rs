//! Special Energy cards.

use pkm_engine::actions::Action;
use pkm_engine::cards::{CardId, EnergyType};
use pkm_engine::game::Game;
use pkm_engine::state::{EventKind, InPlay, Rotation, Slot, State};
use pkm_engine::testing::{self, energy, in_play, logged, print};

use crate::common::{
    charmander, dragapult, evolved, fezandipiti, froakie, hits, kangaskhan, setup, theirs, water,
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

fn grass() -> CardId {
    energy(EnergyType::Grass)
}

fn meganium_line() -> Vec<CardId> {
    vec![print("MEG", "8"), print("MEG", "9"), meganium()]
}

/// Is `Attack(i)` legal for player 0's Active `mon` against a Mega Kangaskhan ex?
fn can_attack(mon: InPlay, i: u8) -> bool {
    let s = setup(mon, InPlay::new(kangaskhan(), 0));
    Game::from_state(s, 1)
        .legal_actions()
        .contains(&Action::Attack(i))
}

#[test]
fn special_energy_shapes_pay_costs() {
    // Prism Energy: every type x1 on a Basic Pokémon, Colorless otherwise.
    assert!(can_attack(in_play(charmander(), &[prism(), water()]), 0));
    let charmeleon_line = [charmander(), charmeleon()];
    assert!(!can_attack(evolved(&charmeleon_line, &[prism()]), 0));
    // Neo Upper Energy: every type x2 on a Stage 2 Pokémon, Colorless otherwise.
    let dragapult_line = [
        print("TWM", "128"),
        print("TWM", "129"),
        print("TWM", "130"),
    ];
    assert!(can_attack(evolved(&dragapult_line, &[neo_upper()]), 1));
    assert!(!can_attack(
        evolved(&dragapult_line[..2], &[neo_upper()]),
        0
    ));
    // The observation shows the same units: each type column, n at a time (Water also +1).
    let columns = |mon: InPlay| {
        let s = setup(mon, InPlay::new(kangaskhan(), 0));
        let f = Game::from_state(s, 1).observe(0).pokemon_feats[0][0];
        f[10..18].to_vec()
    };
    let prism_water = columns(in_play(charmander(), &[prism(), water()]));
    assert_eq!(prism_water, [1.0, 1.0, 2.0, 1.0, 1.0, 1.0, 1.0, 1.0]);
    let neo_upper_on = columns(evolved(&dragapult_line, &[neo_upper()]));
    assert_eq!(neo_upper_on, [2.0; 8]);
    let neo_upper_off = columns(evolved(&dragapult_line[..2], &[neo_upper()]));
    assert_eq!(neo_upper_off, [0.0; 8]);
    // Luminous Energy: every type x1, Colorless with another Special Energy (also another
    // Luminous).
    assert!(can_attack(in_play(charmander(), &[luminous(), water()]), 0));
    assert!(!can_attack(in_play(charmander(), &[luminous(), mist()]), 0));
    assert!(!can_attack(
        in_play(charmander(), &[luminous(), luminous()]),
        0
    ));
}

#[test]
fn wild_growth_doubles_basic_grass() {
    let meganium_active = || evolved(&meganium_line(), &[grass(), grass()]);
    assert!(can_attack(meganium_active(), 0));
    // Flutter Mane turns Wild Growth off: two Grass units pay no [G, G, C, C].
    let s = setup(meganium_active(), InPlay::new(print("TEF", "78"), 0));
    let game = Game::from_state(s, 1);
    assert!(!game.legal_actions().contains(&Action::Attack(0)));

    // My Meganium doubles my Basic Grass only, not the opponent's.
    let mut s = setup(
        in_play(ogerpon(), &[grass(), grass(), grass()]),
        in_play(charmander(), &[grass()]),
    );
    s.players[0].bench = vec![InPlay::new(meganium(), 0)];
    let mut game = Game::from_state(s, 1);
    assert_eq!(game.observe(0).pokemon_feats[0][0][10], 6.0);
    assert_eq!(game.observe(0).pokemon_feats[1][0][10], 1.0);
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(
        hits(&game, 1),
        vec![(Some(charmander()), 30 + 30 * (6 + 1))]
    );
}

fn rocket_energy() -> CardId {
    print("DRI", "182")
}

fn ignition() -> CardId {
    print("WHT", "86")
}

fn jet() -> CardId {
    print("SSP", "252")
}

/// Team Rocket's Honchkrow: Stage 1 Darkness, Rocket Feathers [C, C], Hammer In [D, C, C].
fn honchkrow() -> CardId {
    print("ASC", "127")
}

fn dunsparce() -> CardId {
    print("JTG", "120")
}

fn handheld_fan() -> CardId {
    print("TWM", "150")
}

#[test]
fn rocket_energy_attaches_only_to_team_rockets_pokemon() {
    let mut s = setup(in_play(honchkrow(), &[]), InPlay::new(kangaskhan(), 0));
    s.players[0].bench = vec![InPlay::new(charmander(), 0)];
    s.players[0].hand = vec![rocket_energy()];
    let game = Game::from_state(s, 1);
    let attaches: Vec<Action> = game
        .legal_actions()
        .into_iter()
        .filter(|a| matches!(a, Action::AttachEnergy { .. }))
        .collect();
    assert_eq!(
        attaches,
        vec![Action::AttachEnergy {
            card: rocket_energy(),
            target: Slot::Active
        }]
    );

    // Two units of Psychic or Darkness: [TRE] pays Rocket Feathers but not Hammer In.
    let psychic = energy(EnergyType::Psychic);
    let attacks = |attached: &[CardId]| {
        let s = setup(in_play(honchkrow(), attached), InPlay::new(kangaskhan(), 0));
        let game = Game::from_state(s, 1);
        let legal = game.legal_actions();
        (
            legal.contains(&Action::Attack(0)),
            legal.contains(&Action::Attack(1)),
        )
    };
    assert_eq!(attacks(&[rocket_energy()]), (true, false));
    assert_eq!(attacks(&[rocket_energy(), psychic]), (true, true));

    let s = setup(
        in_play(honchkrow(), &[rocket_energy()]),
        InPlay::new(kangaskhan(), 0),
    );
    let feats = Game::from_state(s, 1).observe(0).pokemon_feats[0][0];
    assert_eq!(feats[14], 2.0);
    assert_eq!(feats[16], 2.0);
}

#[test]
fn rocket_energy_is_moved_only_to_a_team_rockets_pokemon() {
    // Their Handheld Fan moves one of my Honchkrow's Energy to 1 of my Benched Pokémon. Team
    // Rocket's Energy goes only onto a Team Rocket's Pokémon: not to Charmander.
    let mut defender = InPlay::new(kangaskhan(), 0);
    defender.tools = vec![handheld_fan()];
    let psychic = energy(EnergyType::Psychic);
    let dark = energy(EnergyType::Darkness);
    let attacker = || in_play(honchkrow(), &[rocket_energy(), dark, psychic]);
    let mut s = setup(attacker(), defender.clone());
    s.players[0].bench = vec![InPlay::new(charmander(), 0)];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(1)).unwrap();
    let mut cards = vec![dark, psychic];
    cards.sort();
    let offered: Vec<Action> = cards.into_iter().map(Action::ChooseCard).collect();
    assert_eq!(game.legal_actions(), offered);
    game.step(&Action::ChooseCard(dark)).unwrap();
    game.step(&theirs(Slot::Bench(0))).unwrap();
    let me = &game.state.players[0];
    assert_eq!(me.bench[0].energy, vec![dark]);
    assert_eq!(
        me.active.as_ref().unwrap().energy,
        vec![rocket_energy(), psychic]
    );
    assert!(me.discard.is_empty());

    // With a Team Rocket's Pokémon on the Bench it may go there, and only there.
    let mut s = setup(attacker(), defender);
    s.players[0].bench = vec![InPlay::new(charmander(), 0), InPlay::new(honchkrow(), 0)];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(1)).unwrap();
    game.step(&Action::ChooseCard(rocket_energy())).unwrap();
    assert_eq!(game.legal_actions(), vec![theirs(Slot::Bench(1))]);
    game.step(&theirs(Slot::Bench(1))).unwrap();
    let me = &game.state.players[0];
    assert_eq!(me.bench[1].energy, vec![rocket_energy()]);
    assert!(me.discard.is_empty());
}

#[test]
fn one_ignition_energy_pays_a_discard_of_two_energy() {
    // Camerupt (Stage 1) Power Stomp [R, C, C, C]: "Discard 2 Energy from this Pokémon." Ignition
    // Energy provides 3 on an Evolution, so discarding it alone pays the 2 (like a Retreat Cost).
    let fire = energy(EnergyType::Fire);
    let camerupt = [print("ASC", "27"), print("ASC", "28")];
    let board = || {
        let attacker = evolved(&camerupt, &[fire, ignition()]);
        setup(attacker, InPlay::new(kangaskhan(), 0))
    };
    let mut game = Game::from_state(board(), 1);
    game.step(&Action::Attack(1)).unwrap();
    game.step(&Action::ChooseCard(ignition())).unwrap();
    assert!(game.state.effects.is_empty());
    let me = &game.state.players[0];
    assert_eq!(me.active.as_ref().unwrap().energy, vec![fire]);
    assert_eq!(me.discard, vec![ignition()]);

    // A one-unit card first: a second card is still asked, and Ignition Energy may overpay.
    let mut game = Game::from_state(board(), 1);
    game.step(&Action::Attack(1)).unwrap();
    game.step(&Action::ChooseCard(fire)).unwrap();
    assert_eq!(game.legal_actions(), vec![Action::ChooseCard(ignition())]);
    game.step(&Action::ChooseCard(ignition())).unwrap();
    assert!(game.state.effects.is_empty());
    let me = &game.state.players[0];
    assert!(me.active.as_ref().unwrap().energy.is_empty());
    assert_eq!(me.discard, vec![fire, ignition()]);
}

#[test]
fn ignition_energy_triples_on_evolutions_and_leaves_at_end_of_turn() {
    let attacks = |mon: InPlay, i: u8| {
        let game = Game::from_state(setup(mon, InPlay::new(kangaskhan(), 0)), 1);
        game.legal_actions().contains(&Action::Attack(i))
    };
    let stage1 = [print("TEF", "128"), dudunsparce()];
    assert!(attacks(evolved(&stage1, &[ignition()]), 0)); // Land Crush [C, C, C]
    assert!(attacks(in_play(dunsparce(), &[ignition()]), 0)); // Trading Places [C]
    assert!(!attacks(in_play(dunsparce(), &[ignition()]), 1)); // Ram [C, C]

    // Attached from the hand, then the turn ends: mine is discarded before their Draw, theirs stays.
    let mut s = setup(
        in_play(dunsparce(), &[]),
        in_play(dunsparce(), &[ignition()]),
    );
    s.players[0].hand = vec![ignition()];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::AttachEnergy {
        card: ignition(),
        target: Slot::Active,
    })
    .unwrap();
    game.step(&Action::EndTurn).unwrap();
    assert_eq!(game.state.players[0].discard, vec![ignition()]);
    assert!(
        game.state.players[0]
            .active
            .as_ref()
            .unwrap()
            .energy
            .is_empty()
    );
    assert_eq!(
        game.state.players[1].active.as_ref().unwrap().energy,
        vec![ignition()]
    );
    let kinds: Vec<(EventKind, u8)> = game
        .state
        .events
        .iter()
        .map(|e| (e.kind, e.player))
        .collect();
    let discard = kinds
        .iter()
        .position(|&k| k == (EventKind::Discard, 0))
        .unwrap();
    let draw = kinds
        .iter()
        .position(|&k| k == (EventKind::Draw, 1))
        .unwrap();
    assert!(discard < draw);

    // Attacking with it: after the turn passes it is in the discard pile.
    let mon = evolved(&stage1, &[ignition()]);
    let mut game = Game::from_state(setup(mon, InPlay::new(kangaskhan(), 0)), 1);
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(game.state.players[0].discard, vec![ignition()]);
    assert_eq!(game.state.current, 1);
}

#[test]
fn jet_energy_switches_a_benched_pokemon_in() {
    let mut active = InPlay::new(dunsparce(), 0);
    active.rotation = Some(Rotation::Paralyzed { since_turn: 2 });
    let mut s = setup(active, InPlay::new(kangaskhan(), 0));
    s.players[0].bench = vec![InPlay::new(charmander(), 0)];
    s.players[0].hand = vec![jet(), jet()];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::AttachEnergy {
        card: jet(),
        target: Slot::Bench(0),
    })
    .unwrap();
    let me = &game.state.players[0];
    assert_eq!(me.active.as_ref().unwrap().top_card(), charmander());
    assert_eq!(me.active.as_ref().unwrap().energy, vec![jet()]);
    assert_eq!(me.bench[0].top_card(), dunsparce());
    assert_eq!(me.bench[0].rotation, None);
    assert!(game.state.flags.energy_attached);
    assert_eq!(
        logged(&game, EventKind::Switch),
        vec![(0, Some(charmander()), 0)]
    );

    // Attached to the Active Spot: no switch.
    let mut s = setup(InPlay::new(dunsparce(), 0), InPlay::new(kangaskhan(), 0));
    s.players[0].bench = vec![InPlay::new(charmander(), 0)];
    s.players[0].hand = vec![jet()];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::AttachEnergy {
        card: jet(),
        target: Slot::Active,
    })
    .unwrap();
    assert!(logged(&game, EventKind::Switch).is_empty());
    assert_eq!(
        game.state.players[0].active.as_ref().unwrap().top_card(),
        dunsparce()
    );
}

fn legacy() -> CardId {
    print("TWM", "167")
}

/// My Active Charmander (80 HP, 30 damage) holds Legacy Energy; their Dragapult ex Jet Headbutt
/// (70) Knocks it Out. `used`: my Legacy Energy was already applied this game.
fn legacy_knock_out(used: bool) -> Game {
    let mut mine = in_play(charmander(), &[legacy(), water()]);
    mine.damage = 30;
    let mut s = setup(in_play(dragapult(), &[water()]), mine);
    s.players[1].bench = vec![InPlay::new(charmander(), 0)];
    s.legacy_used[1] = used;
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(0)).unwrap();
    game
}

#[test]
fn legacy_energy_pays_any_type_and_saves_one_prize_once() {
    // One unit of every type: Fire Claws [Fire, Colorless] with Legacy + Water, not Legacy alone.
    assert!(can_attack(in_play(charmander(), &[legacy(), water()]), 0));
    assert!(!can_attack(in_play(charmander(), &[legacy()]), 0));
    let s = setup(
        in_play(charmander(), &[legacy()]),
        InPlay::new(kangaskhan(), 0),
    );
    let feats = Game::from_state(s, 1).observe(0).pokemon_feats[0][0];
    assert_eq!(feats[10..18], [1.0; 8]);

    // Knocked Out by their attack: 1 − 1 Prize cards, the cut is spent.
    let game = legacy_knock_out(false);
    assert!(logged(&game, EventKind::Prizes).is_empty());
    assert_eq!(game.state.legacy_used, [false, true]);
    assert_eq!(game.state.players[0].prizes.len(), 6);

    // Already spent: the full Prize card.
    let game = legacy_knock_out(true);
    assert_eq!(logged(&game, EventKind::Prizes), vec![(0, None, 1)]);
    assert_eq!(game.state.legacy_used, [false, true]);

    // Poison at Checkup is not damage from an attack: full Prize, nothing spent.
    let mut mine = in_play(charmander(), &[legacy()]);
    mine.damage = 70;
    mine.poisoned = true;
    let mut s = setup(in_play(dragapult(), &[]), mine);
    s.players[1].bench = vec![InPlay::new(charmander(), 0)];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::EndTurn).unwrap();
    assert_eq!(logged(&game, EventKind::Prizes), vec![(0, None, 1)]);
    assert_eq!(game.state.legacy_used, [false, false]);
}

fn rocky() -> CardId {
    print("POR", "87")
}

fn bubbly() -> CardId {
    print("CRI", "84")
}

fn nitro() -> CardId {
    print("CRI", "86")
}

fn shadowy() -> CardId {
    print("PBL", "83")
}

fn voltaic() -> CardId {
    print("PBL", "84")
}

/// Player 0 attacks with `Attack(0)`; a choice that follows is answered with `then`.
fn attack(mut s: State, then: Option<Action>) -> Game {
    s.players[1].bench.push(InPlay::new(kangaskhan(), 0));
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(0)).unwrap();
    if let Some(a) = then {
        game.step(&a).unwrap();
    }
    game
}

fn defender(game: &Game) -> &InPlay {
    game.state.players[1].active.as_ref().unwrap()
}

#[test]
fn typed_special_energy_hooks() {
    let munkidori = print("TWM", "95");
    let haunter = print("TEF", "103");
    let golurk = print("TEF", "88");
    let psychic = energy(EnergyType::Psychic);
    let fighting = energy(EnergyType::Fighting);
    let dark = energy(EnergyType::Darkness);
    let fire = energy(EnergyType::Fire);
    let lightning = energy(EnergyType::Lightning);

    // Rocky Fighting: a Fighting Pokémon takes the damage but not the Confusion; Charmander does.
    let bend = |mon: InPlay| attack(setup(in_play(munkidori, &[psychic, water()]), mon), None);
    let game = bend(in_play(golurk, &[rocky()]));
    assert_eq!(hits(&game, 1), vec![(Some(golurk), 60)]);
    assert_eq!(defender(&game).rotation, None);
    let game = bend(in_play(charmander(), &[rocky()]));
    assert_eq!(defender(&game).rotation, Some(Rotation::Confused));

    // Bubbly Water: no Poison for a Water Pokémon; Charmander is poisoned.
    let breath = |mon: InPlay| attack(setup(in_play(haunter, &[dark, dark]), mon), None);
    assert!(!defender(&breath(in_play(froakie(), &[bubbly()]))).poisoned);
    assert!(defender(&breath(in_play(charmander(), &[bubbly()]))).poisoned);
    // Attached to a Poisoned Water Active: it recovers at the end of the step.
    let mut sick = InPlay::new(froakie(), 0);
    sick.poisoned = true;
    let mut s = setup(sick, InPlay::new(kangaskhan(), 0));
    s.players[0].hand = vec![bubbly()];
    let mut game = Game::from_state(s, 1);
    let card = bubbly();
    let target = Slot::Active;
    game.step(&Action::AttachEnergy { card, target }).unwrap();
    assert!(!game.state.players[0].active.as_ref().unwrap().poisoned);

    // Shadowy Darkness: a Benched Darkness Pokémon takes no damage, the Active does.
    let zorua = print("SFA", "31");
    let arrow = |slot: Slot, mon: InPlay| {
        let mut s = setup(
            in_play(fezandipiti(), &[dark, dark, dark]),
            InPlay::new(kangaskhan(), 0),
        );
        s.players[1].bench = vec![mon];
        let mut game = Game::from_state(s, 1);
        game.step(&Action::Attack(0)).unwrap();
        game.step(&theirs(slot)).unwrap();
        game
    };
    let game = arrow(Slot::Bench(0), in_play(zorua, &[shadowy()]));
    assert!(hits(&game, 1).is_empty());
    let game = arrow(Slot::Bench(0), in_play(charmander(), &[shadowy()]));
    assert_eq!(hits(&game, 1), vec![(Some(charmander()), 100)]);
    let mut s = setup(
        in_play(fezandipiti(), &[dark, dark, dark]),
        in_play(zorua, &[shadowy()]),
    );
    s.players[1].bench = vec![InPlay::new(kangaskhan(), 0)];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(0)).unwrap();
    game.step(&theirs(Slot::Active)).unwrap();
    assert_eq!(hits(&game, 1), vec![(Some(zorua), 100)]);

    // Voltaic Lightning: Mareep's Headbutt 10 → 30 → 50; Charmander's attack stays printed.
    let mareep = print("PR-SV", "107");
    let headbutt = |attached: &[CardId], mon: CardId| {
        let s = setup(in_play(mon, attached), InPlay::new(kangaskhan(), 0));
        hits(&attack(s, None), 1)
    };
    let hit = |d: i16| vec![(Some(kangaskhan()), d)];
    assert_eq!(headbutt(&[lightning], mareep), hit(10));
    assert_eq!(headbutt(&[voltaic()], mareep), hit(30));
    assert_eq!(headbutt(&[voltaic(), voltaic()], mareep), hit(50));
    assert_eq!(headbutt(&[fire, voltaic()], charmander()), hit(30));

    // Nitro Fire: Salandit's Ember discards it, it comes back to the hand after the attack;
    // Glimmet is not Fire, so its Nitro stays in the discard pile.
    let ember = |mon: InPlay| {
        let s = setup(mon, InPlay::new(kangaskhan(), 0));
        let mut game = Game::from_state(s, 1);
        game.step(&Action::Attack(0)).unwrap();
        if game.state.current == 0 {
            game.step(&Action::ChooseCard(nitro())).unwrap();
        }
        game
    };
    let game = ember(in_play(print("SCR", "23"), &[nitro()]));
    assert_eq!(game.state.players[0].hand, vec![nitro()]);
    assert!(game.state.players[0].discard.is_empty());
    assert_eq!(
        logged(&game, EventKind::ToHand),
        vec![(0, Some(nitro()), 0)]
    );
    let game = ember(in_play(print("TWM", "108"), &[nitro(), fighting]));
    assert_eq!(game.state.players[0].discard, vec![nitro()]);
    assert!(game.state.players[0].hand.is_empty());
}

/// My Pokémon `mons` (Active first) are all Knocked Out by their attack when player 0 ends the
/// turn: each is marked as hit by an attack, with damage past its HP. Legacy spent: `used`.
fn legacy_double_knock_out(mut mons: Vec<InPlay>, used: bool) -> Game {
    for m in &mut mons {
        m.damage = 999;
        m.hit_by_attack = true;
    }
    let mut s = setup(in_play(dragapult(), &[]), mons.remove(0));
    s.players[1].bench = mons;
    s.players[1].bench.push(InPlay::new(kangaskhan(), 0));
    s.legacy_used[1] = used;
    let mut game = Game::from_state(s, 1);
    game.step(&Action::EndTurn).unwrap();
    game
}

#[test]
fn legacy_cuts_one_prize_of_one_pokemon_only() {
    let holder = |card| in_play(card, &[legacy()]);
    let prizes = |g: &Game| logged(g, EventKind::Prizes);

    // Two holders Knocked Out together: 1 + 1 Prize cards, only one cut; the other pays in full.
    let game = legacy_double_knock_out(vec![holder(charmander()), holder(charmander())], false);
    assert_eq!(prizes(&game), vec![(0, None, 1)]);
    assert_eq!(game.state.legacy_used, [false, true]);

    // A Pokémon ex gives 2 Prize cards, 1 after the cut.
    let ex = print("TWM", "130");
    let game = legacy_double_knock_out(vec![holder(ex)], false);
    assert_eq!(prizes(&game), vec![(0, None, 1)]);
    assert_eq!(game.state.legacy_used, [false, true]);

    // Spent earlier in the game: no cut for a later Knock Out.
    let game = legacy_double_knock_out(vec![holder(ex)], true);
    assert_eq!(prizes(&game), vec![(0, None, 2)]);

    // The first Knock Out of a holder by their attack spends it, even when the cut
    // removes nothing. A Knock Out worth 0 Prize cards (Lillie's Pearl on a Lillie's Pokémon) in
    // the Active Spot comes first in slot order: it uses Legacy up, the Benched holder pays 1.
    let comfey = print("JTG", "68");
    let mut pearl = holder(comfey);
    pearl.tools = vec![print("JTG", "151")];
    let game = legacy_double_knock_out(vec![pearl.clone(), holder(charmander())], false);
    assert_eq!(prizes(&game), vec![(0, None, 1)]);
    assert_eq!(game.state.legacy_used, [false, true]);

    // Alone, the 0-Prize Knock Out spends Legacy too.
    let game = legacy_double_knock_out(vec![pearl], false);
    assert!(prizes(&game).is_empty());
    assert_eq!(game.state.legacy_used, [false, true]);
}

/// Player 0's Active `mon` uses `Attack(index)` against a Mega Kangaskhan ex.
fn attack_with(mon: InPlay, index: u8) -> Game {
    let mut s = setup(mon, InPlay::new(kangaskhan(), 0));
    s.players[1].bench = vec![InPlay::new(charmander(), 0)];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(index)).unwrap();
    game
}

fn my_active(game: &Game) -> &InPlay {
    game.state.players[0].active.as_ref().unwrap()
}

#[test]
fn every_type_energy_is_a_typed_energy_for_discards() {
    // Energy whose units pay a type IS "a <Type> Energy" for a typed discard.
    // Deerling's Leaf Litter Tackle [G, C, C]: Prism Energy on a Basic pays the Grass and is the
    // only Grass Energy, so it is the one discarded.
    let mut game = attack_with(in_play(print("TEF", "16"), &[prism(), water(), water()]), 1);
    assert_eq!(testing::options(&game), (vec![prism()], false));
    game.step(&Action::ChooseCard(prism())).unwrap();
    assert_eq!(my_active(&game).energy, vec![water(), water()]);
    assert_eq!(game.state.players[0].discard, vec![prism()]);

    // Pikachu's Lightning Crash [L, L, L] ("Discard all Lightning Energy"): Prism on a Basic goes
    // with the two Lightning.
    let lightning = energy(EnergyType::Lightning);
    let mut game = attack_with(
        in_play(print("30C", "51"), &[prism(), lightning, lightning]),
        0,
    );
    assert!(my_active(&game).energy.is_empty());
    assert_eq!(logged(&game, EventKind::Discard).len(), 3);
    game.step(&theirs(Slot::Active)).unwrap();
    assert_eq!(hits(&game, 1), vec![(Some(kangaskhan()), 90)]);

    // Galvantula (Stage 1) Discharge, 50 per card discarded: Prism on an Evolution is only
    // Colorless and stays; Luminous alone is every type and goes too.
    let galvantula = print("WHT", "34");
    let game = attack_with(in_play(galvantula, &[prism(), lightning]), 0);
    assert_eq!(my_active(&game).energy, vec![prism()]);
    assert_eq!(hits(&game, 1), vec![(Some(kangaskhan()), 50)]);
    let game = attack_with(in_play(galvantula, &[luminous(), lightning]), 0);
    assert!(my_active(&game).energy.is_empty());
    assert_eq!(hits(&game, 1), vec![(Some(kangaskhan()), 100)]);
}
