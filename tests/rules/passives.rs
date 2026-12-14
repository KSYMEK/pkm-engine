//! Passive effects: Ability shut-offs, Tools and Stadiums that change HP, retreat cost or Knock Outs.

use pkm_engine::actions::Action;
use pkm_engine::cards::{CardId, EnergyType};
use pkm_engine::effects::Filter;
use pkm_engine::game::Game;
use pkm_engine::state::{EventKind, InPlay, Rotation, Slot, State};
use pkm_engine::testing::{blank_state, energy, logged, print};
use pkm_engine::{knocked_out, max_hp};

use crate::common::{
    charmander, dragapult, fezandipiti, froakie, hits, kangaskhan, setup, theirs, water,
    with_energy,
};

/// Basic Future ex, retreat 4: Initialization.
fn iron_thorns() -> CardId {
    print("TWM", "77")
}

/// Basic ex, retreat 2: Skyliner.
fn latias() -> CardId {
    print("SSP", "76")
}

fn drakloak() -> CardId {
    print("TWM", "129")
}

/// Meowth ex: Last-Ditch Catch.
fn meowth() -> CardId {
    print("POR", "62")
}

/// Stage 2, 170 HP.
fn blaziken() -> CardId {
    print("DRI", "42")
}

fn pyroduct() -> CardId {
    print("DLR", "94")
}

fn gravity() -> CardId {
    print("SSP", "177")
}

fn heros_cape() -> CardId {
    print("TEF", "152")
}

fn castle() -> CardId {
    print("JTG", "152")
}

/// N's Zekrom: Basic, retreat 2.
fn zekrom() -> CardId {
    print("ASC", "155")
}

fn ursaluna() -> CardId {
    print("TWM", "141")
}

/// `current` acts on `turn`; both Actives are Charmander, decks hold Water, 6 Prize cards.
fn board(turn: u16, current: usize) -> State {
    let mut s = blank_state(turn, current);
    for pl in &mut s.players {
        pl.active = Some(InPlay::new(charmander(), 0));
        pl.deck = vec![water(); 10];
        pl.prizes = vec![water(); 6];
    }
    s
}

fn can_retreat(s: &State) -> bool {
    let game = Game::from_state(s.clone(), 1);
    game.legal_actions().contains(&Action::Retreat { to: 0 })
}

#[test]
fn iron_thorns_turns_off_rule_box_abilities_on_both_sides() {
    // Their Active Charmander (no Energy), their Bench [Latias ex]; my Active Iron Thorns ex.
    let mut s = board(4, 1);
    s.players[0].active = Some(InPlay::new(iron_thorns(), 0));
    s.players[1].bench = vec![InPlay::new(latias(), 0)];
    assert!(!can_retreat(&s)); // passive off: Skyliner
    // Iron Thorns on my Bench instead: Skyliner works.
    s.players[0].bench = vec![InPlay::new(iron_thorns(), 0)];
    s.players[0].active = Some(InPlay::new(charmander(), 0));
    assert!(can_retreat(&s));

    // Own side: my Active Iron Thorns ex (retreat 4, no Energy), my Bench [Latias ex, Charmander].
    let mut s = board(3, 0);
    s.players[0].active = Some(InPlay::new(iron_thorns(), 0));
    s.players[0].bench = vec![InPlay::new(latias(), 0), InPlay::new(charmander(), 0)];
    let game = Game::from_state(s.clone(), 1);
    assert!(
        !game
            .legal_actions()
            .iter()
            .any(|a| matches!(a, Action::Retreat { .. }))
    );

    // A triggered Ability is off too: Meowth ex benched from the hand makes no offer.
    s.players[0].bench.clear();
    s.players[0].hand = vec![meowth()];
    s.players[0].deck = vec![print("MEG", "119"); 3];
    let mut game = Game::from_state(s.clone(), 1);
    game.step(&Action::PlayBasic(meowth())).unwrap();
    assert!(game.state.pending.is_empty() && game.state.effects.is_empty());
    // Control: without Iron Thorns the offer appears.
    s.players[0].active = Some(InPlay::new(charmander(), 0));
    let mut game = Game::from_state(s, 1);
    game.step(&Action::PlayBasic(meowth())).unwrap();
    assert!(game.legal_actions().contains(&Action::Yes));
}

#[test]
fn future_pokemon_keep_their_abilities() {
    // Both Actives are Iron Thorns ex (no Energy); player 1's Bench [Latias ex]: Skyliner is
    // off, and neither Initialization turns the other off (both Future).
    let mut s = board(4, 1);
    s.players[0].active = Some(InPlay::new(iron_thorns(), 0));
    s.players[1].active = Some(InPlay::new(iron_thorns(), 0));
    s.players[1].bench = vec![InPlay::new(latias(), 0)];
    assert!(!can_retreat(&s));
    // Iron Thorns keeps Initialization: Latias stays off even with a Charmander Active.
    s.players[1].active = Some(InPlay::new(charmander(), 0));
    assert!(!can_retreat(&s));
}

fn watchtower() -> CardId {
    print("DRI", "180")
}

/// Dubwool: Colorless Stage 1, Soft Wool (takes 30 less damage).
fn dubwool() -> CardId {
    print("SCR", "125")
}

/// Team Rocket's Watchtower: Colorless Pokémon in play, both players', have no Abilities
/// (activated, triggered and passive); other types keep theirs; leaving play restores them.
#[test]
fn watchtower_turns_off_colorless_abilities() {
    let errand = Action::UseAbility {
        slot: Slot::Active,
        index: 0,
    };
    let recon = Action::UseAbility {
        slot: Slot::Bench(0),
        index: 0,
    };
    let mut s = board(3, 0);
    s.players[0].active = Some(InPlay::new(kangaskhan(), 0));
    s.players[0].bench = vec![InPlay::new(drakloak(), 0)];
    s.players[0].hand = vec![gravity()];
    let legal = Game::from_state(s.clone(), 1).legal_actions();
    assert!(legal.contains(&errand) && legal.contains(&recon));
    // Activated: Colorless Mega Kangaskhan ex loses Run Errand, Dragon Drakloak keeps Recon.
    s.stadium = Some((watchtower(), 1));
    let mut game = Game::from_state(s, 1);
    let legal = game.legal_actions();
    assert!(!legal.contains(&errand) && legal.contains(&recon));
    // Another Stadium replaces it: Run Errand is back.
    game.step(&Action::PlayTrainer(gravity())).unwrap();
    assert!(game.legal_actions().contains(&errand));

    // Triggered: Meowth ex (Colorless) benched from the hand makes no offer.
    let mut s = board(3, 0);
    s.stadium = Some((watchtower(), 1));
    s.players[0].hand = vec![meowth()];
    s.players[0].deck = vec![print("MEG", "119"); 3];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::PlayBasic(meowth())).unwrap();
    assert!(game.state.pending.is_empty() && game.state.effects.is_empty());

    // Passive, on the opponent's side: their Active Dubwool takes the full 100 of Cruel Arrow.
    let hit = |stadium: Option<CardId>| {
        let attacker = with_energy(fezandipiti(), &[EnergyType::Water; 3]);
        let mut s = setup(attacker, InPlay::new(dubwool(), 0));
        s.stadium = stadium.map(|c| (c, 0));
        let mut game = Game::from_state(s, 1);
        game.step(&Action::Attack(0)).unwrap();
        game.step(&theirs(Slot::Active)).unwrap();
        hits(&game, 1)
    };
    assert_eq!(hit(None), vec![(Some(dubwool()), 70)]);
    assert_eq!(hit(Some(watchtower())), vec![(Some(dubwool()), 100)]);
}

#[test]
fn legendary_pyroduct_turns_off_evolution_abilities() {
    let mut s = board(3, 0);
    s.players[0].active = Some(InPlay::new(drakloak(), 0));
    let game = Game::from_state(s.clone(), 1);
    let recon = Action::UseAbility {
        slot: Slot::Active,
        index: 0,
    };
    assert!(game.legal_actions().contains(&recon));
    s.stadium = Some((pyroduct(), 1));
    let game = Game::from_state(s, 1);
    assert!(!game.legal_actions().contains(&recon));

    // A Basic (Meowth ex) keeps its Ability.
    let mut s = board(3, 0);
    s.stadium = Some((pyroduct(), 1));
    s.players[0].hand = vec![meowth()];
    s.players[0].deck = vec![print("MEG", "119"); 3];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::PlayBasic(meowth())).unwrap();
    assert!(game.legal_actions().contains(&Action::Yes));
}

#[test]
fn heros_cape_adds_hp() {
    let mut s = board(3, 0);
    let mut mon = InPlay::new(charmander(), 0);
    mon.tools = vec![heros_cape()];
    mon.damage = 150;
    s.players[0].active = Some(mon);
    let game = Game::from_state(s, 1);
    let mon = game.state.players[0].active.as_ref().unwrap();
    assert_eq!(max_hp(&game.state, mon), 180);
    assert!(!knocked_out(&game.state, mon));
}

#[test]
fn gravity_mountain_knocks_out_a_weakened_stage_2() {
    let mut s = board(3, 0);
    let mut hurt = InPlay::new(blaziken(), 0);
    hurt.damage = 150;
    s.players[1].bench = vec![hurt, InPlay::new(blaziken(), 0)];
    s.players[0].hand = vec![gravity()];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::PlayTrainer(gravity())).unwrap();
    assert_eq!(
        logged(&game, EventKind::KnockOut),
        vec![(1, Some(blaziken()), 0)]
    );
    assert_eq!(game.state.players[0].prizes.len(), 5);
    // The undamaged one lives with 140 HP.
    let mon = &game.state.players[1].bench[0];
    assert_eq!(max_hp(&game.state, mon), 140);
    // A Basic is not weakened.
    let basic = InPlay::new(charmander(), 0);
    assert_eq!(max_hp(&game.state, &basic), 80);
}

#[test]
fn ns_castle_frees_the_retreat_of_ns_pokemon() {
    let mut s = board(3, 0);
    s.players[0].active = Some(InPlay::new(zekrom(), 0));
    s.players[0].bench = vec![InPlay::new(charmander(), 0)];
    assert!(!can_retreat(&s));
    s.stadium = Some((castle(), 1));
    assert!(can_retreat(&s));
    s.players[0].active = Some(InPlay::new(charmander(), 0));
    s.players[0].bench = vec![InPlay::new(zekrom(), 0)];
    assert!(!can_retreat(&s));
}

#[test]
fn blood_moon_costs_one_colorless_less_per_prize_taken() {
    let attack = |prizes: usize, thorns: bool| {
        let mut s = board(3, 0);
        s.players[0].active = Some(with_energy(ursaluna(), &[EnergyType::Water; 3]));
        s.players[1].prizes.truncate(prizes);
        if thorns {
            s.players[1].active = Some(InPlay::new(iron_thorns(), 0));
        }
        Game::from_state(s, 1)
            .legal_actions()
            .contains(&Action::Attack(0))
    };
    assert!(!attack(6, false));
    assert!(attack(4, false));
    assert!(!attack(4, true));
}

#[test]
fn evolving_into_a_weakened_stage_2_can_knock_it_out() {
    let combusken = print("DRI", "41");
    let mut s = board(3, 0);
    let mut mon = InPlay::new(combusken, 0);
    mon.damage = 150; // below Blaziken's 170, above 140
    s.players[0].active = Some(InPlay::new(charmander(), 0));
    s.players[0].bench = vec![mon];
    s.players[0].hand = vec![blaziken()];
    s.stadium = Some((gravity(), 1));
    s.players[1].prizes = vec![water(); 6];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Evolve {
        card: blaziken(),
        target: Slot::Bench(0),
    })
    .unwrap();
    assert!(game.state.players[0].bench.is_empty());
    assert_eq!(game.state.players[1].prizes.len(), 5);
}

#[test]
fn iron_crown_boosts_other_future_pokemon() {
    // Iron Crown SSP 132 (Future) Deleting Slash 40; Iron Crown ex TEF 81 Cobalt Command.
    let (crown, crown_ex) = (print("SSP", "132"), print("TEF", "81"));
    let metal = [EnergyType::Metal; 3];
    let dealt = |attacker: CardId, bench: &[CardId]| {
        let mut s = setup(with_energy(attacker, &metal), InPlay::new(dragapult(), 0));
        for &c in bench {
            s.players[0].bench.push(InPlay::new(c, 0));
        }
        let mut game = Game::from_state(s, 1);
        game.step(&Action::Attack(0)).unwrap();
        hits(&game, 1)[0].1
    };
    assert_eq!(dealt(crown, &[]), 40);
    assert_eq!(dealt(crown, &[crown_ex]), 60);
    // Every Iron Crown ex adds its own 20.
    assert_eq!(dealt(crown, &[crown_ex, crown_ex]), 80);
    // Not a Future Pokémon: no bonus.
    let fire = with_energy(charmander(), &[EnergyType::Fire; 2]);
    let mut s = setup(fire, InPlay::new(dragapult(), 0));
    s.players[0].bench.push(InPlay::new(crown_ex, 0));
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(hits(&game, 1)[0].1, 30);
    // Iron Crown ex itself, even with a second one Benched: Twin Shotels 50 stays 50.
    let psychic = [EnergyType::Psychic, EnergyType::Water, EnergyType::Water];
    let mut s = setup(with_energy(crown_ex, &psychic), InPlay::new(dragapult(), 0));
    s.players[0].bench.push(InPlay::new(crown_ex, 0));
    s.players[1].bench.push(InPlay::new(charmander(), 0));
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(0)).unwrap();
    game.step(&theirs(Slot::Active)).unwrap();
    game.step(&theirs(Slot::Bench(0))).unwrap();
    assert_eq!(hits(&game, 1)[0].1, 50);
}

#[test]
fn lose_cool_needs_two_counters() {
    // Annihilape DRI 92 Impact Blow (160) on Dragapult ex.
    let dealt = |damage: u16| {
        let mut ape = with_energy(print("DRI", "92"), &[EnergyType::Fighting; 2]);
        ape.damage = damage;
        let mut game = Game::from_state(setup(ape, InPlay::new(dragapult(), 0)), 1);
        game.step(&Action::Attack(0)).unwrap();
        hits(&game, 1)[0].1
    };
    assert_eq!(dealt(0), 160);
    assert_eq!(dealt(10), 160);
    assert_eq!(dealt(20), 280);
}

fn conkeldurr() -> CardId {
    print("BLK", "49")
}

fn fighting() -> CardId {
    energy(EnergyType::Fighting)
}

#[test]
fn conkeldurr_gets_hp_per_fighting_energy() {
    // BLK 49: 140 HP, +40 per Fighting Energy attached.
    let hp = |s: State| {
        let game = Game::from_state(s, 1);
        let mon = game.state.players[0].active.as_ref().unwrap();
        (max_hp(&game.state, mon), knocked_out(&game.state, mon))
    };
    let mut s = board(3, 0);
    s.players[0].active = Some(with_energy(conkeldurr(), &[EnergyType::Fighting; 2]));
    assert_eq!(hp(s.clone()), (220, false));
    // Other Energy adds nothing.
    let mon = s.players[0].active.as_mut().unwrap();
    mon.energy.push(water());
    assert_eq!(hp(s.clone()), (220, false));
    // 150 damage would Knock it Out at 140 HP, not at 180.
    let mon = s.players[0].active.as_mut().unwrap();
    mon.energy = vec![fighting()];
    mon.damage = 150;
    assert_eq!(hp(s.clone()), (180, false));
    // Its Ability off (Legendary Pyroduct, Evolution Pokémon): printed HP.
    s.stadium = Some((pyroduct(), 1));
    assert_eq!(hp(s), (140, true));
}

fn okidogi() -> CardId {
    print("TWM", "111")
}

#[test]
fn okidogi_gets_hp_and_damage_with_darkness_energy() {
    // TWM 111: 130 HP, Good Punch 70 for [F, F]; with Darkness attached +100 HP, +100 damage.
    let dark = EnergyType::Darkness;
    let fight = EnergyType::Fighting;
    let attacked = |energy: &[EnergyType]| {
        let mut game = Game::from_state(
            setup(with_energy(okidogi(), energy), InPlay::new(dragapult(), 0)),
            1,
        );
        let hp = max_hp(&game.state, game.state.players[0].active.as_ref().unwrap());
        game.step(&Action::Attack(0)).unwrap();
        (hp, hits(&game, 1)[0].1)
    };
    assert_eq!(attacked(&[fight, fight]), (130, 70));
    assert_eq!(attacked(&[fight, fight, dark]), (230, 170));
    let mut s = setup(
        with_energy(okidogi(), &[fight, fight, dark]),
        InPlay::new(dragapult(), 0),
    );
    s.stadium = Some((pyroduct(), 1));
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(0)).unwrap();
    // Okidogi is a Basic: Pyroduct does not turn its Ability off.
    assert_eq!(hits(&game, 1)[0].1, 170);
}

fn eevee() -> CardId {
    print("SSP", "143")
}

fn vaporeon_ex() -> CardId {
    print("PRE", "23")
}

#[test]
fn eevee_evolves_on_the_first_turn_and_the_turn_it_is_played() {
    let evolve = |target| Action::Evolve {
        card: vaporeon_ex(),
        target,
    };
    let can = |s: State, target| {
        Game::from_state(s, 1)
            .legal_actions()
            .contains(&evolve(target))
    };
    // Player 0's first turn (turn 1): the Active Eevee evolves; a plain Eevee does not.
    let mut s = board(1, 0);
    s.players[0].hand = vec![vaporeon_ex()];
    s.players[0].active = Some(InPlay::new(eevee(), 0));
    assert!(can(s.clone(), Slot::Active));
    s.players[0].active = Some(InPlay::new(print("TWM", "135"), 0));
    assert!(!can(s.clone(), Slot::Active));
    // The second player's first turn (turn 2).
    let mut s = board(2, 1);
    s.players[1].hand = vec![vaporeon_ex()];
    s.players[1].active = Some(InPlay::new(eevee(), 0));
    assert!(
        Game::from_state(s, 1)
            .legal_actions()
            .contains(&evolve(Slot::Active))
    );
    // The turn it was played (turn 5), in the Active Spot only.
    let mut s = board(5, 0);
    s.players[0].hand = vec![vaporeon_ex()];
    s.players[0].active = Some(InPlay::new(eevee(), 5));
    s.players[0].bench = vec![InPlay::new(eevee(), 5)];
    assert!(can(s.clone(), Slot::Active));
    assert!(!can(s.clone(), Slot::Bench(0)));
    // Its Ability off (Flutter Mane's Midnight Fluttering on the opposing Active): no.
    s.players[1].active = Some(InPlay::new(print("TEF", "78"), 0));
    s.players[0].active = Some(InPlay::new(eevee(), 5));
    assert!(!can(s, Slot::Active));
}

fn kofu() -> CardId {
    print("SCR", "138")
}

fn crabominable() -> CardId {
    print("SCR", "42")
}

#[test]
fn crabominable_attacks_cost_colorless_less_per_kofu() {
    // Haymaker costs [W, C, C, C, C]; 3 Water Energy attached.
    let can_haymaker = |kofus: usize| {
        let mut s = setup(
            with_energy(crabominable(), &[EnergyType::Water; 3]),
            InPlay::new(dragapult(), 0),
        );
        s.players[0].discard = vec![kofu(); kofus];
        // Other cards in the discard pile do not count.
        s.players[0].discard.push(water());
        Game::from_state(s, 1)
            .legal_actions()
            .contains(&Action::Attack(0))
    };
    assert!(!can_haymaker(0));
    assert!(!can_haymaker(1));
    assert!(can_haymaker(2));
    assert!(can_haymaker(4));
    // The Water in the cost stays: 1 Water Energy never pays for it with 4 Kofu.
    let mut s = setup(
        with_energy(crabominable(), &[EnergyType::Fire]),
        InPlay::new(dragapult(), 0),
    );
    s.players[0].discard = vec![kofu(); 6];
    assert!(
        !Game::from_state(s, 1)
            .legal_actions()
            .contains(&Action::Attack(0))
    );
}

fn roserade() -> CardId {
    print("DRI", "8")
}

#[test]
fn cynthias_roserade_adds_30_for_each_cynthias_attacker() {
    // Cynthia's Gible DRI 102 Rock Hurl 20 for [F].
    let gible = print("DRI", "102");
    let dealt = |attacker: InPlay, bench: Vec<InPlay>| {
        let mut s = setup(attacker, InPlay::new(dragapult(), 0));
        s.players[0].bench = bench;
        let mut game = Game::from_state(s, 1);
        game.step(&Action::Attack(0)).unwrap();
        hits(&game, 1)[0].1
    };
    let gible_ready = || with_energy(gible, &[EnergyType::Fighting]);
    assert_eq!(dealt(gible_ready(), vec![]), 20);
    assert_eq!(dealt(gible_ready(), vec![InPlay::new(roserade(), 0)]), 50);
    // Each working Roserade adds its own 30.
    let two = vec![InPlay::new(roserade(), 0), InPlay::new(roserade(), 0)];
    assert_eq!(dealt(gible_ready(), two), 80);
    // Not a Cynthia's Pokémon: no bonus.
    let fire = with_energy(charmander(), &[EnergyType::Fire; 2]);
    assert_eq!(dealt(fire, vec![InPlay::new(roserade(), 0)]), 30);
    // Its Ability off (Legendary Pyroduct: Roserade is a Stage 1): no bonus.
    let mut s = setup(gible_ready(), InPlay::new(dragapult(), 0));
    s.players[0].bench = vec![InPlay::new(roserade(), 0)];
    s.stadium = Some((pyroduct(), 1));
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(hits(&game, 1)[0].1, 20);
}

#[test]
fn gutsy_swing_ignores_the_cost_while_affected() {
    use crate::common::{damage_on, dragapult, setup};
    use pkm_engine::state::Rotation;
    // Conkeldurr TWM 105 Gutsy Swing (index 1): 250 for [F, C, C, C].
    let conkeldurr = print("TWM", "105");
    let board = |edit: fn(&mut InPlay)| {
        let mut attacker = InPlay::new(conkeldurr, 0);
        edit(&mut attacker);
        setup(attacker, InPlay::new(dragapult(), 0))
    };
    let can_swing = |s: State| {
        Game::from_state(s, 1)
            .legal_actions()
            .contains(&Action::Attack(1))
    };
    assert!(!can_swing(board(|_| {})));
    assert!(can_swing(board(|m| m.poisoned = true)));
    assert!(can_swing(board(|m| m.burned = true)));
    assert!(can_swing(board(|m| m.rotation = Some(Rotation::Confused))));

    let mut game = Game::from_state(board(|m| m.poisoned = true), 1);
    game.step(&Action::Attack(1)).unwrap();
    assert_eq!(damage_on(&game, 1, Slot::Active), 250);
}

/// Damage of attack 0 of `attacker` (with `types` attached) against a Froakie, with `bench` on
/// the attacker's Bench.
fn dealt_with_bench(card: CardId, types: &[EnergyType], bench: Vec<InPlay>) -> i16 {
    let froakie = InPlay::new(print("SCR", "39"), 0);
    let mut s = setup(with_energy(card, types), froakie);
    s.players[0].bench = bench;
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(0)).unwrap();
    hits(&game, 1)[0].1
}

#[test]
fn garganacl_adds_thirty_for_fighting_pokemon() {
    let garganacl = || InPlay::new(print("MEG", "84"), 0);
    // Mudbray TEF 91 (Fighting): Smash Kick 10.
    let mudbray = print("TEF", "91");
    let fighting = [EnergyType::Fighting];
    assert_eq!(dealt_with_bench(mudbray, &fighting, vec![]), 10);
    assert_eq!(dealt_with_bench(mudbray, &fighting, vec![garganacl()]), 40);
    // Stacks with a second Garganacl.
    assert_eq!(
        dealt_with_bench(mudbray, &fighting, vec![garganacl(), garganacl()]),
        70
    );
    // A Grass Pokémon (Scyther TEF 1, Cut Up 10) gets nothing.
    let scyther = print("TEF", "1");
    assert_eq!(
        dealt_with_bench(scyther, &[EnergyType::Grass], vec![garganacl()]),
        10
    );
}

#[test]
fn serperior_adds_twenty_for_every_pokemon() {
    let serperior = || InPlay::new(print("BLK", "3"), 0);
    let mudbray = print("TEF", "91");
    let scyther = print("TEF", "1");
    assert_eq!(
        dealt_with_bench(mudbray, &[EnergyType::Fighting], vec![serperior()]),
        30
    );
    assert_eq!(
        dealt_with_bench(scyther, &[EnergyType::Grass], vec![serperior()]),
        30
    );
    assert_eq!(
        dealt_with_bench(
            scyther,
            &[EnergyType::Grass],
            vec![serperior(), serperior()]
        ),
        50
    );
    assert_eq!(dealt_with_bench(scyther, &[EnergyType::Grass], vec![]), 10);
}

/// Ludicolo JTG 37 (Stage 2, 140 HP): Vibrant Dance.
fn ludicolo() -> CardId {
    print("JTG", "37")
}

#[test]
fn vibrant_dance_adds_40_hp_to_every_pokemon_once() {
    // Max HP of player `player`'s Active Charmander (80), with `bench` on player 0's Bench.
    let hp = |bench: Vec<InPlay>, stadium: Option<CardId>, player: usize| {
        let mut s = board(3, 0);
        s.players[0].bench = bench;
        s.stadium = stadium.map(|c| (c, 1));
        let game = Game::from_state(s, 1);
        max_hp(
            &game.state,
            game.state.players[player].active.as_ref().unwrap(),
        )
    };
    let one = || vec![InPlay::new(ludicolo(), 0)];
    assert_eq!(hp(vec![], None, 0), 80);
    assert_eq!(hp(one(), None, 0), 120);
    // Another Ludicolo does not stack, and the opponent's Pokémon get nothing.
    let two = vec![InPlay::new(ludicolo(), 0), InPlay::new(ludicolo(), 0)];
    assert_eq!(hp(two, None, 0), 120);
    assert_eq!(hp(one(), None, 1), 80);
    // Its Ability off (Legendary Pyroduct switches off Evolution Pokémon): no bonus.
    assert_eq!(hp(one(), Some(pyroduct()), 0), 80);
    // The holder gets it too, and a damaged Pokémon is Knocked Out only past the new HP.
    let mut s = board(3, 0);
    s.players[0].active = Some(InPlay::new(ludicolo(), 0));
    let game = Game::from_state(s, 1);
    let mon = game.state.players[0].active.as_ref().unwrap();
    assert_eq!(max_hp(&game.state, mon), 180);
}

/// Gastrodon SSP 107 (Stage 1): Sticky Bind.
fn gastrodon() -> CardId {
    print("SSP", "107")
}

#[test]
fn sticky_bind_turns_off_benched_stage_2_abilities_of_both_players() {
    // Benched Ludicolo's Vibrant Dance shows whether its Ability works.
    let hp = |mine: Vec<InPlay>, theirs: Vec<InPlay>| {
        let mut s = board(3, 0);
        s.players[0].bench = mine;
        s.players[1].bench = theirs;
        let game = Game::from_state(s, 1);
        max_hp(&game.state, game.state.players[0].active.as_ref().unwrap())
    };
    let ludicolo = || InPlay::new(ludicolo(), 0);
    let gastrodon = || InPlay::new(gastrodon(), 0);
    assert_eq!(hp(vec![ludicolo()], vec![]), 120);
    // Mine on the Bench, or the opponent's: the benched Stage 2 loses its Ability.
    assert_eq!(hp(vec![ludicolo(), gastrodon()], vec![]), 80);
    assert_eq!(hp(vec![ludicolo()], vec![gastrodon()]), 80);
    // Gastrodon in the Active Spot does nothing ("on your Bench").
    let mut s = board(3, 1);
    s.players[1].active = Some(gastrodon());
    s.players[0].bench = vec![ludicolo()];
    let game = Game::from_state(s, 1);
    let mon = game.state.players[0].active.as_ref().unwrap();
    assert_eq!(max_hp(&game.state, mon), 120);
    // A Stage 2 in the Active Spot keeps it.
    let mut s = board(3, 0);
    s.players[0].active = Some(ludicolo());
    s.players[1].bench = vec![gastrodon()];
    let game = Game::from_state(s, 1);
    let mon = game.state.players[0].active.as_ref().unwrap();
    assert_eq!(max_hp(&game.state, mon), 180);
    // A benched Stage 1 (Drakloak's Recon Directive) is not affected.
    let mut s = board(3, 0);
    s.players[0].bench = vec![InPlay::new(drakloak(), 0), gastrodon()];
    let game = Game::from_state(s, 1);
    let recon = Action::UseAbility {
        slot: Slot::Bench(0),
        index: 0,
    };
    assert!(game.legal_actions().contains(&recon));
}

/// Incineroar ex TEF 34 (Stage 2): Hustle Play; Blaze Blast costs [R, C, C, C, C].
fn incineroar() -> CardId {
    print("TEF", "34")
}

#[test]
fn hustle_play_removes_colorless_per_opponent_benched_pokemon() {
    let can_blast = |benched: usize, attached: &[EnergyType]| {
        let mut s = setup(
            with_energy(incineroar(), attached),
            InPlay::new(dragapult(), 0),
        );
        s.players[1].bench = vec![InPlay::new(charmander(), 0); benched];
        Game::from_state(s, 1)
            .legal_actions()
            .contains(&Action::Attack(0))
    };
    let fire3 = [EnergyType::Fire; 3];
    assert!(!can_blast(0, &fire3));
    assert!(!can_blast(1, &fire3));
    assert!(can_blast(2, &fire3));
    assert!(can_blast(5, &fire3));
    // Only Colorless leaves the cost: the Fire symbol stays.
    assert!(!can_blast(5, &[EnergyType::Water; 3]));
    assert!(can_blast(4, &[EnergyType::Fire]));
    // The opponent's own Bench is the one that counts, not mine.
    let mut s = setup(
        with_energy(incineroar(), &fire3),
        InPlay::new(dragapult(), 0),
    );
    s.players[0].bench = vec![InPlay::new(charmander(), 0); 3];
    assert!(
        !Game::from_state(s, 1)
            .legal_actions()
            .contains(&Action::Attack(0))
    );
}

/// Kingambit ASC 148 (Stage 2, Metal): Double-Edged Slash 180 for [M, M]; Supreme Overlord.
fn kingambit() -> CardId {
    print("ASC", "148")
}

#[test]
fn kingambit_adds_thirty_per_prize_card_the_opponent_took() {
    let dealt = |left: usize, stadium: Option<CardId>| {
        let attacker = with_energy(kingambit(), &[EnergyType::Metal; 2]);
        let mut s = setup(attacker, InPlay::new(dragapult(), 0));
        s.players[1].prizes.truncate(left);
        s.stadium = stadium.map(|c| (c, 1));
        let mut game = Game::from_state(s, 1);
        game.step(&Action::Attack(0)).unwrap();
        hits(&game, 1)[0].1
    };
    assert_eq!(dealt(6, None), 180);
    assert_eq!(dealt(4, None), 240);
    assert_eq!(dealt(2, None), 300);
    // Its Ability off (Legendary Pyroduct switches off Evolution Pokémon): the printed 180.
    assert_eq!(dealt(4, Some(pyroduct())), 180);
    // A Benched Kingambit boosts nobody: only "attacks used by this Pokémon".
    let mut s = setup(
        with_energy(charmander(), &[EnergyType::Fire; 2]),
        InPlay::new(dragapult(), 0),
    );
    s.players[0].bench = vec![InPlay::new(kingambit(), 0)];
    s.players[1].prizes.truncate(2);
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(hits(&game, 1)[0].1, 30);
    // The attacker's own Prize cards don't count either.
    let attacker = with_energy(kingambit(), &[EnergyType::Metal; 2]);
    let mut s = setup(attacker, InPlay::new(dragapult(), 0));
    s.players[0].prizes.truncate(2);
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(hits(&game, 1)[0].1, 180);
}

/// Carracosta SCR 38 (Stage 2): Primal Knowledge.
fn carracosta() -> CardId {
    print("SCR", "38")
}

#[test]
fn carracosta_adds_thirty_against_an_evolution_active() {
    // Mudbray TEF 91 Smash Kick 10 for [F] hits the Active `defender`.
    let mudbray = print("TEF", "91");
    let dealt =
        |defender: CardId, mine: Vec<InPlay>, theirs: Vec<InPlay>, stadium: Option<CardId>| {
            let mut s = setup(
                with_energy(mudbray, &[EnergyType::Fighting]),
                InPlay::new(defender, 0),
            );
            s.players[0].bench = mine;
            s.players[1].bench = theirs;
            s.stadium = stadium.map(|c| (c, 1));
            let mut game = Game::from_state(s, 1);
            game.step(&Action::Attack(0)).unwrap();
            hits(&game, 1).first().map_or(0, |h| h.1)
        };
    let one = || vec![InPlay::new(carracosta(), 0)];
    // Dragapult ex is a Stage 2; Charmander a Basic.
    assert_eq!(dealt(dragapult(), vec![], vec![], None), 10);
    assert_eq!(dealt(dragapult(), one(), vec![], None), 40);
    assert_eq!(dealt(charmander(), one(), vec![], None), 10);
    // Every working Carracosta adds its own 30.
    let two = vec![InPlay::new(carracosta(), 0), InPlay::new(carracosta(), 0)];
    assert_eq!(dealt(dragapult(), two, vec![], None), 70);
    // The opponent's Carracosta boosts only their own attacks.
    assert_eq!(dealt(dragapult(), vec![], one(), None), 10);
    // Its Ability off (Legendary Pyroduct): no bonus.
    assert_eq!(dealt(dragapult(), one(), vec![], Some(pyroduct())), 10);
}

/// Garbodor CRI 57 (Stage 1): Gloomy Garbage.
fn garbodor() -> CardId {
    print("CRI", "57")
}

#[test]
fn garbodor_cuts_twenty_from_an_opposing_active_with_a_tool() {
    let jamming_tower = print("TWM", "153");
    // Player 0's Dragapult ex (Jet Headbutt 70) hits Charmander; `tool` is attached to the attacker.
    let dealt = |tool: bool, garbodors: Vec<(usize, Slot)>, stadium: Option<CardId>| {
        let mut attacker = with_energy(dragapult(), &[EnergyType::Water]);
        attacker.tools = tool.then(heros_cape).into_iter().collect();
        let mut s = setup(attacker, InPlay::new(charmander(), 0));
        for (owner, slot) in garbodors {
            match slot {
                Slot::Active => s.players[owner].active = Some(InPlay::new(garbodor(), 0)),
                Slot::Bench(_) => s.players[owner].bench.push(InPlay::new(garbodor(), 0)),
            }
        }
        s.stadium = stadium.map(|c| (c, 1));
        let mut game = Game::from_state(s, 1);
        game.step(&Action::Attack(0)).unwrap();
        hits(&game, 1).first().map_or(0, |h| h.1)
    };
    let bench = Slot::Bench(0);
    assert_eq!(dealt(true, vec![], None), 70);
    // On the defender's Bench or Active it works all the same, once per Garbodor.
    assert_eq!(dealt(true, vec![(1, bench)], None), 50);
    assert_eq!(dealt(true, vec![(1, bench), (1, bench)], None), 30);
    // The attacker needs a Tool; the opponent's Garbodor is the only one that counts.
    assert_eq!(dealt(false, vec![(1, bench)], None), 70);
    assert_eq!(dealt(true, vec![(0, bench)], None), 70);
    // Counted under Jamming Tower too: the Tool is still attached.
    assert_eq!(dealt(true, vec![(1, bench)], Some(jamming_tower)), 50);
    // Its Ability off (Legendary Pyroduct): no cut.
    assert_eq!(dealt(true, vec![(1, bench)], Some(pyroduct())), 70);
    // Never below 0: Mudbray's 10 disappears.
    let mut mudbray = with_energy(print("TEF", "91"), &[EnergyType::Fighting]);
    mudbray.tools = vec![heros_cape()];
    let mut s = setup(mudbray, InPlay::new(charmander(), 0));
    s.players[1].bench = vec![InPlay::new(garbodor(), 0)];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(0)).unwrap();
    assert!(hits(&game, 1).is_empty());
}

/// "Attacks do N less damage" cuts all damage of the attack, also to the Bench and to the
/// attacker itself (https://compendium.pokegym.net/ruling/2345/, /1822/, /158/).
#[test]
fn deals_less_cuts_bench_damage_and_self_damage() {
    // Keldeo CRI 19 Shoot Through (20, and 20 to 1 Benched Pokémon) with a Tool, against
    // Garbodor's Gloomy Garbage (20 less): nothing to the Bench either.
    let mut keldeo = with_energy(print("CRI", "19"), &[EnergyType::Water]);
    keldeo.tools = vec![heros_cape()];
    let mut s = setup(keldeo, InPlay::new(kangaskhan(), 0));
    s.players[1].bench = vec![InPlay::new(garbodor(), 0), InPlay::new(charmander(), 0)];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(0)).unwrap();
    game.step(&theirs(Slot::Bench(1))).unwrap();
    assert!(hits(&game, 1).is_empty());
    assert_eq!(game.state.turn, 4);

    // Rapidash TEF 27 Inferno Onrush (120, and 30 to itself) against Pyroar MEG 24's
    // Intimidating Fang (30 less): 90 to Pyroar, nothing to Rapidash.
    let rapidash = with_energy(print("TEF", "27"), &[EnergyType::Fire, EnergyType::Fire]);
    let s = setup(rapidash, InPlay::new(print("MEG", "24"), 0));
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(1)).unwrap();
    assert_eq!(hits(&game, 1), vec![(Some(print("MEG", "24")), 90)]);
    assert!(hits(&game, 0).is_empty());
    assert_eq!(game.state.players[0].active.as_ref().unwrap().damage, 0);
}

/// Walking Wake ex TEF 50: Azure Seas; Catharsis Roar 120 for [W, C, C].
fn walking_wake() -> CardId {
    print("TEF", "50")
}

#[test]
fn walking_wake_damage_ignores_effects_on_the_opposing_active() {
    let roar = || with_energy(walking_wake(), &[EnergyType::Water; 3]);
    let dealt = |attacker: InPlay, defender: InPlay, tax: bool| {
        let mut s = setup(attacker, defender);
        if tax {
            s.team_takes_less[1].push((s.turn, Filter::Pokemon, 30));
        }
        let mut game = Game::from_state(s, 1);
        game.step(&Action::Attack(0)).unwrap();
        hits(&game, 1).first().map_or(0, |h| h.1)
    };
    // Cetitan's Solid Body (30 less) and a "takes 30 less" effect on the Active are skipped...
    assert_eq!(dealt(roar(), InPlay::new(print("SSP", "54"), 0), true), 120);
    // ...but Weakness still applies: Charmander is weak to Water.
    assert_eq!(dealt(roar(), InPlay::new(charmander(), 0), true), 240);
    // Its Ability off (Initialization of Iron Thorns ex switches off Pokémon ex): the 30 less count.
    assert_eq!(dealt(roar(), InPlay::new(print("TWM", "77"), 0), true), 90);
    assert_eq!(
        dealt(roar(), InPlay::new(print("TWM", "77"), 0), false),
        120
    );
    // Another Pokémon ex of the same kind of attack gets no such help: Jet Headbutt 70 − 30.
    let jet = with_energy(dragapult(), &[EnergyType::Water]);
    assert_eq!(dealt(jet, InPlay::new(charmander(), 0), true), 40);
}

fn exeggutor() -> CardId {
    print("30C", "2")
}

fn tyrantrum() -> CardId {
    print("POR", "45")
}

#[test]
fn enough_energy_adds_hp_to_alolan_exeggutor_and_tyrantrum() {
    let hp = |mon: InPlay, stadium: Option<CardId>| {
        let mut s = board(3, 0);
        s.players[0].active = Some(mon);
        s.stadium = stadium.map(|c| (c, 1));
        let game = Game::from_state(s, 1);
        let mon = game.state.players[0].active.as_ref().unwrap();
        (max_hp(&game.state, mon), knocked_out(&game.state, mon))
    };
    let grass = energy(EnergyType::Grass);
    // Alolan Exeggutor (150 HP): +250 HP from 6 Grass Energy, not from 5 or other types.
    assert_eq!(
        hp(with_energy(exeggutor(), &[EnergyType::Grass; 6]), None).0,
        400
    );
    assert_eq!(
        hp(with_energy(exeggutor(), &[EnergyType::Grass; 5]), None).0,
        150
    );
    let mut mixed = with_energy(exeggutor(), &[EnergyType::Grass; 5]);
    mixed.energy.push(water());
    assert_eq!(hp(mixed, None).0, 150);
    // 200 damage Knocks it Out at 150 HP, not at 400.
    let mut hurt = with_energy(exeggutor(), &[EnergyType::Grass; 6]);
    hurt.damage = 200;
    assert_eq!(hp(hurt.clone(), None), (400, false));
    hurt.energy.pop();
    hurt.energy.push(water());
    assert_eq!(hp(hurt, None), (150, true));
    // Its Ability off (Legendary Pyroduct, Exeggutor is a Stage 1): printed HP.
    let six = with_energy(exeggutor(), &[EnergyType::Grass; 6]);
    assert_eq!(hp(six, Some(pyroduct())).0, 150);

    // Tyrantrum (180 HP): +150 HP with any Special Energy, not with Basic Energy.
    let mist = print("TEF", "161");
    let mut special = InPlay::new(tyrantrum(), 0);
    special.energy = vec![mist];
    assert_eq!(hp(special.clone(), None).0, 330);
    assert_eq!(hp(special.clone(), Some(pyroduct())).0, 180);
    let mut basic = InPlay::new(tyrantrum(), 0);
    basic.energy = vec![grass, grass];
    assert_eq!(hp(basic, None).0, 180);
}

/// Illumise 30C 4 (Basic Grass, weak to Fire): Supereffective Pheromones.
fn illumise() -> CardId {
    print("30C", "4")
}

/// Volbeat TWM 9 (Basic Grass).
fn volbeat() -> CardId {
    print("TWM", "9")
}

#[test]
fn illumise_makes_weakness_times_three_for_both_active_pokemon() {
    // Charmander PFL 11 Live Coal 20 for [Fire] hits Illumise (80 HP, weak to Fire).
    let hits_illumise = |mine: Vec<InPlay>, theirs: Vec<InPlay>| {
        let mut s = setup(
            with_energy(print("PFL", "11"), &[EnergyType::Fire]),
            InPlay::new(illumise(), 0),
        );
        s.players[0].bench = mine;
        s.players[1].bench = theirs;
        let mut game = Game::from_state(s, 1);
        game.step(&Action::Attack(0)).unwrap();
        hits(&game, 1)[0].1
    };
    let mon = |c| InPlay::new(c, 0);
    assert_eq!(hits_illumise(vec![], vec![]), 40);
    assert_eq!(hits_illumise(vec![], vec![mon(volbeat())]), 60);
    // Once however many: a second Illumise adds nothing.
    assert_eq!(
        hits_illumise(vec![], vec![mon(volbeat()), mon(illumise())]),
        60
    );
    // Only the Volbeat of the holder's owner counts.
    assert_eq!(hits_illumise(vec![mon(volbeat())], vec![]), 40);

    // Both Active Pokémon: Froakie's Rain Splash 20 hits Charmander ASC 20 (weak to Water);
    // Illumise and Volbeat are on the attacker's Bench.
    let hits_charmander = |bench: Vec<InPlay>| {
        let mut s = setup(
            with_energy(froakie(), &[EnergyType::Water; 2]),
            InPlay::new(charmander(), 0),
        );
        s.players[0].bench = bench;
        let mut game = Game::from_state(s, 1);
        game.step(&Action::Attack(0)).unwrap();
        hits(&game, 1)[0].1
    };
    assert_eq!(hits_charmander(vec![mon(illumise()), mon(volbeat())]), 60);
    assert_eq!(hits_charmander(vec![mon(illumise())]), 40);
    assert_eq!(hits_charmander(vec![mon(volbeat())]), 40);
}

/// Azumarill SSP 74 (Stage 1 Psychic): Double-Edge 230 for [P, P, P, P], Glistening Bubbles.
fn azumarill() -> CardId {
    print("SSP", "74")
}

/// Terapagos ex PR-SV 165: a Basic Tera Pokémon.
fn terapagos() -> CardId {
    print("PR-SV", "165")
}

#[test]
fn azumarill_pays_double_edge_with_one_psychic_while_a_tera_pokemon_is_in_play() {
    let go = |energy: &[EnergyType], mine: Vec<InPlay>, theirs: Vec<InPlay>| {
        let mut s = setup(
            with_energy(azumarill(), energy),
            InPlay::new(kangaskhan(), 0),
        );
        s.players[0].bench = mine;
        s.players[1].bench = theirs;
        Game::from_state(s, 1)
    };
    let tera = || vec![InPlay::new(terapagos(), 0)];
    let psychic = [EnergyType::Psychic];
    assert!(
        go(&psychic, tera(), vec![])
            .legal_actions()
            .contains(&Action::Attack(0))
    );
    // No Tera Pokémon, a Tera Pokémon of the opponent, or an Energy of another type: not payable.
    assert!(
        !go(&psychic, vec![], vec![])
            .legal_actions()
            .contains(&Action::Attack(0))
    );
    assert!(
        !go(&psychic, vec![], tera())
            .legal_actions()
            .contains(&Action::Attack(0))
    );
    assert!(
        !go(&[EnergyType::Fire], tera(), vec![])
            .legal_actions()
            .contains(&Action::Attack(0))
    );
    assert!(
        !go(&[], tera(), vec![])
            .legal_actions()
            .contains(&Action::Attack(0))
    );
    // Without a Tera Pokémon the printed cost still works.
    assert!(
        go(&[EnergyType::Psychic; 4], vec![], vec![])
            .legal_actions()
            .contains(&Action::Attack(0))
    );
    // The attack itself is unchanged: 230, and 50 damage to itself.
    let mut game = go(&psychic, tera(), vec![]);
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(hits(&game, 1)[0].1, 230);
    assert_eq!(game.state.players[0].active.as_ref().unwrap().damage, 50);
}

/// Team Rocket's Ampharos is another card: this is Ampharos CRI 29 (Stage 2).
fn ampharos() -> CardId {
    print("CRI", "29")
}

#[test]
fn ampharos_does_eighty_more_with_the_same_number_of_cards_in_hand() {
    // Flashing Bolt 140 for [L, C] against a Mega Kangaskhan ex (weak to Fighting).
    let dealt = |attacker: InPlay, mine: usize, theirs: usize, bench: Vec<InPlay>| {
        let mut s = setup(attacker, InPlay::new(kangaskhan(), 0));
        s.players[0].hand = vec![water(); mine];
        s.players[1].hand = vec![water(); theirs];
        s.players[0].bench = bench;
        let mut game = Game::from_state(s, 1);
        game.step(&Action::Attack(0)).unwrap();
        hits(&game, 1)[0].1
    };
    let bolt = || with_energy(ampharos(), &[EnergyType::Lightning; 2]);
    assert_eq!(dealt(bolt(), 3, 3, vec![]), 220);
    assert_eq!(dealt(bolt(), 0, 0, vec![]), 220);
    assert_eq!(dealt(bolt(), 3, 4, vec![]), 140);
    assert_eq!(dealt(bolt(), 2, 0, vec![]), 140);
    // Only "attacks used by this Pokémon": a Benched Ampharos adds nothing.
    let fire = with_energy(charmander(), &[EnergyType::Fire; 2]);
    assert_eq!(dealt(fire, 3, 3, vec![InPlay::new(ampharos(), 0)]), 30);
}

/// Noivern JTG 128 (Stage 1): Frightening Howl 110 for [C, C, C], Tuning Echo.
fn noivern() -> CardId {
    print("JTG", "128")
}

#[test]
fn noivern_ignores_the_cost_of_frightening_howl_with_equal_hands() {
    let can = |energy: &[EnergyType], mine: usize, theirs: usize| {
        let mut s = setup(with_energy(noivern(), energy), InPlay::new(kangaskhan(), 0));
        s.players[0].hand = vec![water(); mine];
        s.players[1].hand = vec![water(); theirs];
        Game::from_state(s, 1)
    };
    let attack = Action::Attack(0);
    assert!(can(&[], 2, 2).legal_actions().contains(&attack));
    assert!(can(&[], 0, 0).legal_actions().contains(&attack));
    assert!(!can(&[], 2, 3).legal_actions().contains(&attack));
    assert!(
        !can(&[EnergyType::Water], 3, 2)
            .legal_actions()
            .contains(&attack)
    );
    // Paid for as usual with different hands.
    assert!(
        can(&[EnergyType::Water; 3], 2, 3)
            .legal_actions()
            .contains(&attack)
    );
    // Played for free: 110 damage and the opponent's Active is Confused.
    let mut game = can(&[], 2, 2);
    game.step(&attack).unwrap();
    assert_eq!(hits(&game, 1)[0].1, 110);
    assert!(game.state.players[1].active.as_ref().unwrap().rotation == Some(Rotation::Confused));
}

/// Decidueye ex POR 12 (Stage 2 Grass): Crushing Arrow 240 for [G, C, C, C], Sniper's Eye.
fn decidueye() -> CardId {
    print("POR", "12")
}

#[test]
fn decidueye_ex_ignores_colorless_energy_while_the_opponent_has_four_cards() {
    let can = |energy: &[EnergyType], theirs: usize| {
        let mut s = setup(
            with_energy(decidueye(), energy),
            InPlay::new(kangaskhan(), 0),
        );
        s.players[1].hand = vec![water(); theirs];
        Game::from_state(s, 1)
    };
    let attack = Action::Attack(0);
    let grass = [EnergyType::Grass];
    assert!(can(&grass, 4).legal_actions().contains(&attack));
    // Exactly 4 cards: more or fewer, the full cost is due.
    assert!(!can(&grass, 3).legal_actions().contains(&attack));
    assert!(!can(&grass, 5).legal_actions().contains(&attack));
    // Only Colorless is ignored: the Grass is still due.
    assert!(
        !can(&[EnergyType::Water], 4)
            .legal_actions()
            .contains(&attack)
    );
    assert!(
        can(&[EnergyType::Grass; 4], 3)
            .legal_actions()
            .contains(&attack)
    );
    let mut game = can(&grass, 4);
    game.step(&attack).unwrap();
    assert_eq!(hits(&game, 1)[0].1, 240);
}

/// Slaking ex SSP 147 (Stage 2 ex): Great Swing 280 for [C, C], Born to Slack.
fn slaking() -> CardId {
    print("SSP", "147")
}

#[test]
fn slaking_ex_cannot_attack_without_an_opposing_pokemon_ex() {
    let go = |theirs: CardId, bench: Vec<InPlay>| {
        let mut s = setup(
            with_energy(slaking(), &[EnergyType::Water; 2]),
            InPlay::new(theirs, 0),
        );
        s.players[1].bench = bench;
        Game::from_state(s, 1)
    };
    let attack = Action::Attack(0);
    // Charmander is no ex.
    let game = go(charmander(), vec![]);
    assert!(!game.legal_actions().contains(&attack));
    assert!(game.attack_blockers(0)[0].1.is_some());
    // An ex Active, or an ex on their Bench, lets it attack.
    assert!(go(kangaskhan(), vec![]).legal_actions().contains(&attack));
    let bench = vec![InPlay::new(dragapult(), 0)];
    assert!(go(charmander(), bench).legal_actions().contains(&attack));
    // Their ex is the only thing that counts: my own does not.
    let mut s = setup(
        with_energy(slaking(), &[EnergyType::Water; 2]),
        InPlay::new(charmander(), 0),
    );
    s.players[0].bench = vec![InPlay::new(dragapult(), 0)];
    assert!(!Game::from_state(s, 1).legal_actions().contains(&attack));
}

/// Player 0 attacks in `s` with attack `attack`; the damage player 1's Active takes.
fn hit_for(s: State, attack: u8) -> i16 {
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(attack)).unwrap();
    hits(&game, 1)[0].1
}

// Carbink, Scovillain ex and Iron Treads: the Weakness of the defender reads the attacker's types
// through `passive::types`.
fn carbink() -> CardId {
    print("ASC", "117")
}
fn scovillain() -> CardId {
    print("SSP", "37")
}
fn iron_treads() -> CardId {
    print("TEF", "118")
}
fn booster_capsule() -> CardId {
    print("TEF", "149")
}
/// Basic ex, Fighting, Weakness Psychic, 230 HP.
fn koraidon() -> CardId {
    print("ASC", "121")
}
/// Basic ex, Lightning, Weakness Fighting, 190 HP.
fn pikachu_ex() -> CardId {
    print("PRE", "28")
}

#[test]
fn carbink_is_fighting_and_psychic_type() {
    let carbink = with_energy(carbink(), &[EnergyType::Fighting; 3]);
    // Printed Fighting only; the Ability adds Psychic: Weakness to Psychic applies (70 x 2).
    let s = setup(carbink.clone(), InPlay::new(koraidon(), 0));
    assert_eq!(hit_for(s, 0), 140);
    // Weakness to Fighting still applies, Weakness to another type (Water) does not.
    let s = setup(carbink.clone(), InPlay::new(pikachu_ex(), 0));
    assert_eq!(hit_for(s, 0), 140);
    let s = setup(carbink, InPlay::new(charmander(), 0));
    assert_eq!(hit_for(s, 0), 70);
}

#[test]
fn scovillain_ex_is_grass_and_fire_type_unless_its_ability_is_off() {
    let attacker = with_energy(scovillain(), &[EnergyType::Fire; 2]);
    // Printed Fire; Grass is added, so a Grass-weak Carbink takes double (10 x 2)...
    let s = setup(attacker.clone(), InPlay::new(carbink(), 0));
    assert_eq!(hit_for(s, 0), 20);
    // ...and a Fire-weak defender still does (Sprigatito ex is Grass, Weakness Fire).
    let s = setup(attacker.clone(), InPlay::new(print("PR-SV", "87"), 0));
    assert_eq!(hit_for(s, 0), 20);
    // Legendary Pyroduct turns off the Abilities of Evolution Pokémon: Fire only.
    let mut s = setup(attacker, InPlay::new(carbink(), 0));
    s.stadium = Some((pyroduct(), 1));
    assert_eq!(hit_for(s, 0), 10);
}

#[test]
fn iron_treads_is_fighting_and_metal_with_a_future_booster_capsule() {
    let bare = with_energy(iron_treads(), &[EnergyType::Metal; 2]);
    let mut capsule = bare.clone();
    capsule.tools = vec![booster_capsule()];
    // 60 + 20 (the capsule), doubled by Weakness to Fighting.
    let s = setup(capsule.clone(), InPlay::new(pikachu_ex(), 0));
    assert_eq!(hit_for(s, 0), 160);
    // Without the capsule Iron Treads is Metal only.
    let s = setup(bare, InPlay::new(pikachu_ex(), 0));
    assert_eq!(hit_for(s, 0), 60);
    // Under Jamming Tower the capsule's +20 is off, but "has it attached" still holds: the type
    // stays (60 x 2).
    let mut s = setup(capsule, InPlay::new(pikachu_ex(), 0));
    s.stadium = Some((print("TWM", "153"), 1));
    assert_eq!(hit_for(s, 0), 120);
}
