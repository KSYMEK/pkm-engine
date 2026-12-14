//! Next-turn markers from attack templates: "do N more" (step 2), "takes N more" (step 4),
//! Harden ("prevent damage of N or less"), retaliation counters, and the locks and shields.

use crate::common::*;
use pkm_engine::actions::Action;
use pkm_engine::cards::EnergyType::{
    Darkness, Fighting, Fire, Grass, Lightning, Metal, Psychic, Water,
};
use pkm_engine::cards::{CardId, EnergyType};
use pkm_engine::effects::{Filter, MarkerKind};
use pkm_engine::game::Game;
use pkm_engine::state::{EventKind, GameResult, InPlay, Marker, Rotation, Slot, State};
use pkm_engine::testing::{blank_state, coin_seed, energy, in_main, logged, print};

fn mon(card: CardId) -> InPlay {
    InPlay::new(card, 0)
}

fn switch() -> CardId {
    print("MEG", "130")
}

fn vibrava() -> CardId {
    print("SSP", "206")
}

fn kilowattrel() -> CardId {
    print("TWM", "76")
}

fn metagross() -> CardId {
    print("TEF", "178")
}

/// Player 0 uses attack `i` from `s` (turn 3); it is then turn 4, player 1.
fn attack(s: State, i: u8) -> Game {
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(i)).unwrap();
    assert_eq!((game.state.turn, game.state.current), (4, 1));
    game
}

/// Plays `action` from `s` with a seed whose first coin lands on `heads`.
fn flipped(s: &State, action: &Action, heads: bool) -> Game {
    let mut game = Game::from_state(s.clone(), coin_seed(s, action, heads));
    game.step(action).unwrap();
    game
}

fn active(game: &Game, player: usize) -> &InPlay {
    game.state.players[player].active.as_ref().unwrap()
}

fn kinds(game: &Game, player: usize) -> Vec<MarkerKind> {
    active(game, player)
        .markers
        .iter()
        .map(|m| m.kind)
        .collect()
}

fn markers(game: &Game) -> Vec<(u8, Option<CardId>, i16)> {
    logged(game, EventKind::Marker)
}

fn end_turn(game: &mut Game) {
    game.step(&Action::EndTurn).unwrap();
}

/// Column `col` of `player`'s Active, seen by both players (markers are public).
fn feat(game: &Game, player: usize, col: usize) -> f32 {
    let mine = game.observe(player).pokemon_feats[0][0][col];
    let theirs = game.observe(1 - player).pokemon_feats[1][0][col];
    assert_eq!(mine, theirs);
    mine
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

#[test]
fn next_turn_damage_boosts() {
    // Kilowattrel TWM 76 Wind Power Charge (10): 120 more in my next turn, on every attack.
    let charge = |defender: InPlay| {
        let mut s = setup(
            with_energy(kilowattrel(), &[Lightning, Lightning]),
            defender,
        );
        s.players[0].bench = vec![mon(charmander())];
        s.players[0].hand = vec![switch(), switch()];
        attack(s, 0)
    };
    let mut game = charge(mon(dragapult()));
    assert_eq!(hits(&game, 1), vec![(Some(dragapult()), 10)]);
    // Marker value 5 = column 24 (deals more), the sum of the "more" markers.
    assert_eq!(markers(&game), vec![(0, Some(kilowattrel()), 5)]);
    assert_eq!(feat(&game, 0, 24), 120.0);
    end_turn(&mut game);
    assert_eq!(game.state.turn, 5);
    assert_eq!(feat(&game, 0, 24), 120.0);
    // Strong Volt (index 1): 100 + 120.
    game.step(&Action::Attack(1)).unwrap();
    assert_eq!(hits(&game, 1)[1], (Some(dragapult()), 220));
    game.step(&Action::ChooseCard(energy(Lightning))).unwrap();
    assert_eq!(game.state.turn, 6);
    assert_eq!(feat(&game, 0, 24), 0.0);

    // Switched out and back in turn 5: the marker is gone, Strong Volt does 100.
    let mut game = charge(mon(dragapult()));
    end_turn(&mut game);
    for _ in 0..2 {
        game.step(&Action::PlayTrainer(switch())).unwrap();
        game.step(&mine(Slot::Bench(0))).unwrap();
    }
    assert_eq!(active(&game, 0).top_card(), kilowattrel());
    assert!(kinds(&game, 0).is_empty());
    game.step(&Action::Attack(1)).unwrap();
    assert_eq!(hits(&game, 1)[1], (Some(dragapult()), 100));

    // Before Weakness: Froakie (weak to Lightning) takes (100 + 120) x 2.
    let mut game = charge(mon(froakie()));
    end_turn(&mut game);
    game.step(&Action::Attack(1)).unwrap();
    assert_eq!(
        hits(&game, 1),
        vec![(Some(froakie()), 20), (Some(froakie()), 440)]
    );

    // All "more" before any "less": Chikorita's Growl (20 less) in turn 4, then Wind Power
    // Charge again in turn 5: 10 + 120 - 20 = 110 (not 0 + 120).
    let chikorita = print("ASC", "8");
    let mut game = charge(with_energy(chikorita, &[Water]));
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(game.state.turn, 5);
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(
        hits(&game, 1),
        vec![(Some(chikorita), 10), (Some(chikorita), 110)]
    );
    // ... whatever the order of the markers on the attacker.
    let mut charged = with_energy(kilowattrel(), &[Lightning]);
    let kinds = [MarkerKind::DealsLess(20), MarkerKind::DealsMore(120)];
    charged.markers = kinds.iter().map(|&kind| Marker { kind, turn: 3 }).collect();
    let game = attack(setup(charged, mon(dragapult())), 0);
    assert_eq!(hits(&game, 1), vec![(Some(dragapult()), 110)]);

    // Metagross TEF 178 Meteor Mash (60): 60 more, only for Meteor Mash.
    let mash = || {
        attack(
            setup(with_energy(metagross(), &[Metal; 4]), mon(dragapult())),
            0,
        )
    };
    let mut game = mash();
    assert_eq!(hits(&game, 1), vec![(Some(dragapult()), 60)]);
    assert_eq!(markers(&game), vec![(0, Some(metagross()), 5)]);
    assert_eq!(feat(&game, 0, 24), 60.0);
    end_turn(&mut game);
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(hits(&game, 1)[1], (Some(dragapult()), 120));
    // Luster Blast (index 1) keeps its printed 200.
    let mut game = mash();
    end_turn(&mut game);
    game.step(&Action::Attack(1)).unwrap();
    assert_eq!(hits(&game, 1)[1], (Some(dragapult()), 200));

    // Lucario ex PRE 51 Tornado Rush (index 1): 100, then 200.
    let lucario = with_energy(print("PRE", "51"), &[Fighting, Fighting]);
    let mut game = attack(setup(lucario, mon(dragapult())), 1);
    end_turn(&mut game);
    game.step(&Action::Attack(1)).unwrap();
    let both = vec![(Some(dragapult()), 100), (Some(dragapult()), 200)];
    assert_eq!(hits(&game, 1), both);
}

/// Vibrava (Screech) against their `defender`, my `attacker` on the Bench (turn 3).
fn screech_state(defender: InPlay, attacker: InPlay) -> State {
    let mut s = setup(with_energy(vibrava(), &[Water, Water]), defender);
    s.players[0].bench = vec![attacker];
    s
}

/// Vibrava's Screech (turn 3) on their `defender`; turn 4 is theirs.
fn screech(defender: InPlay, attacker: InPlay) -> Game {
    attack(screech_state(defender, attacker), 0)
}

/// They end turn 4; in turn 5 Vibrava retreats and my new Active uses attack `i`.
fn swap_and_attack(game: &mut Game, i: u8) {
    end_turn(game);
    game.step(&Action::Retreat { to: 0 }).unwrap();
    game.step(&Action::Attack(i)).unwrap();
}

#[test]
fn next_turn_markers_follow_the_damage_steps() {
    let claws = || with_energy(charmander(), &[Fire, Fire]);
    // Screech (Vibrava SSP 206): their Kangaskhan takes 50 more in my next turn, after W/R.
    let mut game = screech(mon(kangaskhan()), claws());
    // Marker value 10 = column 29 (takes more damage).
    assert_eq!(markers(&game), vec![(1, Some(kangaskhan()), 10)]);
    assert_eq!(feat(&game, 1, 29), 50.0);
    swap_and_attack(&mut game, 0);
    assert_eq!(hits(&game, 1), vec![(Some(kangaskhan()), 80)]);
    // Dudunsparce ex JTG 121 Destructive Drill ignores effects on their Active: no 50 more.
    let drill = with_energy(print("JTG", "121"), &[Water; 3]);
    let mut game = screech(mon(kangaskhan()), drill);
    swap_and_attack(&mut game, 1);
    assert_eq!(hits(&game, 1), vec![(Some(kangaskhan()), 150)]);
    // Kangaskhan retreats in turn 4: the marker leaves with it, the new Active takes 30.
    let mut s = screech_state(with_energy(kangaskhan(), &[Water; 3]), claws());
    s.players[1].bench = vec![mon(kangaskhan())];
    let mut game = attack(s, 0);
    game.step(&Action::Retreat { to: 0 }).unwrap();
    assert!(game.state.players[1].bench[0].markers.is_empty());
    swap_and_attack(&mut game, 0);
    assert_eq!(hits(&game, 1), vec![(Some(kangaskhan()), 30)]);

    // "Takes N more" comes before the reductions: Cetitan SSP 54 (Solid Body, 30 less) takes
    // 20 + 50 - 30 = 40 from my Froakie's Rain Splash.
    let cetitan = print("SSP", "54");
    let mut game = screech(mon(cetitan), with_energy(froakie(), &[Water, Water]));
    swap_and_attack(&mut game, 0);
    assert_eq!(hits(&game, 1), vec![(Some(cetitan), 40)]);
    // ... and adds only to damage that is there: Chikorita's Seed Bomb (30) on Metagross
    // (resists Grass 30) stays 0, no Damage event.
    let chikorita = with_energy(print("ASC", "8"), &[Grass, Grass]);
    let mut game = screech(mon(metagross()), chikorita);
    swap_and_attack(&mut game, 1);
    assert!(hits(&game, 1).is_empty());
    assert_eq!(game.state.turn, 6);

    // Mabosstiff PBL 58 Plunging Headbutt (index 1): it takes 100 more in their next turn.
    let mabosstiff = print("PBL", "58");
    let s = setup(
        with_energy(mabosstiff, &[Darkness; 3]),
        with_energy(dragapult(), &[Water]),
    );
    let mut game = attack(s, 1);
    assert_eq!(hits(&game, 1), vec![(Some(dragapult()), 210)]);
    assert_eq!(markers(&game), vec![(0, Some(mabosstiff), 10)]);
    assert_eq!(feat(&game, 0, 29), 100.0);
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(hits(&game, 0), vec![(Some(mabosstiff), 170)]);

    // Metapod JTG 2 Harden: the final damage of 60 or less, after Weakness, Resistance and every
    // defender-side modifier, is prevented.
    let metapod = print("JTG", "2");
    let harden = |their: InPlay| attack(setup(with_energy(metapod, &[Grass]), their), 0);
    let mut game = harden(with_energy(dragapult(), &[Water]));
    // Marker value 11 = column 30 (damage up to this much is prevented).
    assert_eq!(markers(&game), vec![(0, Some(metapod), 11)]);
    assert_eq!(feat(&game, 0, 30), 60.0);
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(hits(&game, 0), vec![(Some(metapod), 70)]);
    let mut game = harden(with_energy(froakie(), &[Water, Water]));
    game.step(&Action::Attack(0)).unwrap();
    assert!(hits(&game, 0).is_empty());
    // Fire Claws 30 x 2 (Metapod is weak to Fire) = 60: prevented.
    let mut game = harden(with_energy(charmander(), &[Fire, Fire]));
    game.step(&Action::Attack(0)).unwrap();
    assert!(hits(&game, 0).is_empty());
    assert_eq!(game.state.turn, 5);
    // Jet Headbutt's 70 is over 60, but a "takes 30 less" marker lowers it to 40: prevented.
    let with_marker = |kind: MarkerKind, their: InPlay| {
        let mut game = harden(their);
        let marker = Marker { kind, turn: 4 };
        let metapod = game.state.players[0].active.as_mut().unwrap();
        metapod.markers.push(marker);
        game.step(&Action::Attack(0)).unwrap();
        game
    };
    let game = with_marker(
        MarkerKind::TakesLess(30),
        with_energy(dragapult(), &[Water]),
    );
    assert!(hits(&game, 0).is_empty());
    // "Takes more" counts too: Froakie's 20 + 50 = 70 is over 60 (dealt), 20 + 40 = 60 is not.
    let froakie_pair = || with_energy(froakie(), &[Water, Water]);
    let game = with_marker(MarkerKind::TakesMore(50), froakie_pair());
    assert_eq!(hits(&game, 0), vec![(Some(metapod), 70)]);
    let game = with_marker(MarkerKind::TakesMore(40), froakie_pair());
    assert!(hits(&game, 0).is_empty());
    // Both: 70 + 50 - 30 = 90 is dealt.
    let mut game = harden(with_energy(dragapult(), &[Water]));
    let metapod_mon = game.state.players[0].active.as_mut().unwrap();
    metapod_mon.markers.push(Marker {
        kind: MarkerKind::TakesMore(50),
        turn: 4,
    });
    metapod_mon.markers.push(Marker {
        kind: MarkerKind::TakesLess(30),
        turn: 4,
    });
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(hits(&game, 0), vec![(Some(metapod), 90)]);
    // The Tool too: 70 - 60 (Haban Berry PRE 111, from Dragon) = 10 is prevented. Nothing was
    // dealt, so the Berry stays.
    let haban = print("PRE", "111");
    let mut holder = with_energy(metapod, &[Grass]);
    holder.tools = vec![haban];
    let mut game = attack(setup(holder, with_energy(dragapult(), &[Water])), 0);
    game.step(&Action::Attack(0)).unwrap();
    assert!(hits(&game, 0).is_empty());
    assert!(game.state.players[0].discard.is_empty());
    assert_eq!(
        game.state.players[0].active.as_ref().unwrap().tools,
        vec![haban]
    );
}

#[test]
fn retaliation_counters_on_the_attacker() {
    // `maker` uses attack `i` (turn 3); their Dragapult ex hits it with Jet Headbutt (turn 4).
    let rammed = |maker: InPlay, i: u8, attacker: InPlay| {
        let mut s = setup(maker, attacker);
        s.players[0].bench = vec![mon(charmander())];
        let mut game = attack(s, i);
        game.step(&Action::Attack(0)).unwrap();
        game
    };
    let jet = || with_energy(dragapult(), &[Water]);
    let counters = |game: &Game| logged(game, EventKind::Counters);

    // Bouffalant SSP 151 Ready to Ram: 6 counters on the Attacking Pokémon, right after the hit.
    let bouffalant = print("SSP", "151");
    let game = rammed(with_energy(bouffalant, &[Water, Water]), 0, jet());
    assert_eq!(hits(&game, 0), vec![(Some(bouffalant), 70)]);
    assert_eq!(counters(&game), vec![(1, Some(dragapult()), 60)]);
    assert_eq!(active(&game, 1).damage, 40 + 60);
    // Turn 3's hit, the hit on Bouffalant, then the counters.
    let order: Vec<EventKind> = game
        .state
        .events
        .iter()
        .map(|e| e.kind)
        .filter(|k| matches!(k, EventKind::Damage | EventKind::Counters))
        .collect();
    let (hit, counted) = (EventKind::Damage, EventKind::Counters);
    assert_eq!(order, vec![hit, hit, counted]);
    // Iron Boulder ex TEF 217 Repulsor Axe: 8; Mega Slowbro ex PBL 31 Shellnado Spin: 12.
    let boulder = with_energy(print("TEF", "217"), &[Fighting, Water]);
    let game = rammed(boulder, 0, jet());
    assert_eq!(counters(&game), vec![(1, Some(dragapult()), 80)]);
    let slowbro = with_energy(print("PBL", "31"), &[Psychic; 3]);
    let game = rammed(slowbro, 0, jet());
    assert_eq!(counters(&game), vec![(1, Some(dragapult()), 120)]);

    // Knocked Out by the hit (60 + 70 = 130 HP): the counters still land.
    let mut hurt = with_energy(bouffalant, &[Water, Water]);
    hurt.damage = 60;
    let game = rammed(hurt, 0, jet());
    assert_eq!(counters(&game), vec![(1, Some(dragapult()), 60)]);
    assert_eq!(
        logged(&game, EventKind::KnockOut),
        vec![(0, Some(bouffalant), 0)]
    );

    // The counters land after the attack ends. Torterra ex TEF 12 (40 damage from turn 3) uses
    // Jungle Hammer, which Knocks Bouffalant Out and then heals 50: 40 - 50 -> 0, then the 60
    // counters = 60 (counters first would leave 100 - 50 = 50).
    let torterra = with_energy(print("TEF", "12"), &[Grass, Water, Water]);
    let mut s = setup(with_energy(bouffalant, &[Water, Water]), torterra);
    s.players[0].bench = vec![mon(charmander())];
    let mut game = attack(s, 0);
    game.step(&Action::Attack(1)).unwrap();
    assert_eq!(active(&game, 1).damage, 60);
    assert_eq!(counters(&game), vec![(1, Some(print("TEF", "12")), 60)]);
    assert_eq!(
        logged(&game, EventKind::KnockOut),
        vec![(0, Some(bouffalant), 0)]
    );

    // Hit, then switched to the Bench by the same attack (Mightyena TEF 106, 50 damage then
    // "switch out"): the counters were earned at the hit and still land.
    let mightyena = with_energy(print("TEF", "106"), &[Darkness, Water]);
    let mut s = setup(with_energy(bouffalant, &[Water, Water]), mightyena);
    s.players[0].bench = vec![mon(charmander())];
    let mut game = attack(s, 0);
    game.step(&Action::Attack(0)).unwrap();
    let choose = game.legal_actions()[0].clone();
    game.step(&choose).unwrap();
    assert_eq!(counters(&game), vec![(1, Some(print("TEF", "106")), 60)]);
    assert_eq!(active(&game, 0).top_card(), charmander());
    let benched: Vec<CardId> = game.state.players[0]
        .bench
        .iter()
        .map(|m| m.top_card())
        .collect();
    assert_eq!(benched, vec![bouffalant]);

    // Mist Energy on the attacker stops the counters (an effect of my attack).
    let mist = print("TEF", "161");
    let mut misty = mon(dragapult());
    misty.energy = vec![mist];
    let game = rammed(with_energy(bouffalant, &[Water, Water]), 0, misty);
    assert_eq!(hits(&game, 0), vec![(Some(bouffalant), 70)]);
    assert!(counters(&game).is_empty());
}

#[test]
fn next_turn_protection_and_locks() {
    // Manectric PBL 89 Flashing Barrier: no damage from Evolution Pokémon in their next turn.
    let manectric = print("PBL", "89");
    let barrier = |their: InPlay| attack(setup(with_energy(manectric, &[Lightning; 2]), their), 0);
    let mut game = barrier(with_energy(dragapult(), &[Water]));
    game.step(&Action::Attack(0)).unwrap();
    assert!(hits(&game, 0).is_empty());
    let mut game = barrier(with_energy(charmander(), &[Fire, Fire]));
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(hits(&game, 0), vec![(Some(manectric), 30)]);

    // Deoxys CRI 33 Psy Protection: no damage from Pokémon with an Ability (Latias ex).
    let deoxys = print("CRI", "33");
    let shield = |their: InPlay| attack(setup(with_energy(deoxys, &[Psychic; 3]), their), 0);
    let mut game = shield(with_energy(latias(), &[Psychic; 3]));
    game.step(&Action::Attack(0)).unwrap();
    assert!(hits(&game, 0).is_empty());
    let mut game = shield(with_energy(dragapult(), &[Water]));
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(hits(&game, 0), vec![(Some(deoxys), 70)]);

    // Oinkologne JTG 140 Aromatic Stomps: heads, their Active can't attack (value 0).
    let oinkologne = with_energy(print("JTG", "140"), &[Water, Water]);
    let s = setup(oinkologne, with_energy(kangaskhan(), &[Water; 3]));
    let game = flipped(&s, &Action::Attack(0), true);
    assert_eq!(markers(&game), vec![(1, Some(kangaskhan()), 0)]);
    assert!(!can_attack(&game));
    let game = flipped(&s, &Action::Attack(0), false);
    assert!(markers(&game).is_empty());
    assert_eq!(hits(&game, 1), vec![(Some(kangaskhan()), 50)]);
    assert!(can_attack(&game));
    // Murkrow 30C 93 Clumsily Clutch: heads, their Active can't retreat (value 2).
    let murkrow = with_energy(print("30C", "93"), &[Darkness]);
    let s = setup(murkrow, mon(kangaskhan()));
    let game = flipped(&s, &Action::Attack(0), true);
    assert_eq!(markers(&game), vec![(1, Some(kangaskhan()), 2)]);
    let game = flipped(&s, &Action::Attack(0), false);
    assert!(markers(&game).is_empty());

    // Nosepass TWM 101 Power Rush: tails, it can't attack in my next turn.
    let nosepass = print("TWM", "101");
    let s = setup(with_energy(nosepass, &[Water; 3]), mon(kangaskhan()));
    let mut game = flipped(&s, &Action::Attack(0), false);
    assert_eq!(markers(&game), vec![(0, Some(nosepass), 0)]);
    end_turn(&mut game);
    assert_eq!(game.state.turn, 5);
    assert!(!can_attack(&game));
    let mut game = flipped(&s, &Action::Attack(0), true);
    assert!(markers(&game).is_empty());
    end_turn(&mut game);
    assert!(can_attack(&game));

    // Tranquill BLK 149 Fly: tails, nothing at all; heads, 40 and full protection.
    let tranquill = print("BLK", "149");
    let s = setup(with_energy(tranquill, &[Water]), mon(kangaskhan()));
    let game = flipped(&s, &Action::Attack(0), false);
    assert!(hits(&game, 1).is_empty());
    assert!(markers(&game).is_empty());
    let game = flipped(&s, &Action::Attack(0), true);
    assert_eq!(hits(&game, 1), vec![(Some(kangaskhan()), 40)]);
    let both = vec![(0, Some(tranquill), 6), (0, Some(tranquill), 7)];
    assert_eq!(markers(&game), both);

    // Slakoth SSP 212 Take It Easy: heals 60 (all of its 50), then can't retreat next turn.
    let slakoth = print("SSP", "212");
    let mut lazy = with_energy(slakoth, &[Water, Water]);
    lazy.damage = 50;
    let mut s = setup(lazy, mon(kangaskhan()));
    s.players[0].bench = vec![mon(charmander())];
    let mut game = attack(s, 0);
    assert_eq!(active(&game, 0).damage, 0);
    assert_eq!(markers(&game), vec![(0, Some(slakoth), 2)]);
    end_turn(&mut game);
    assert_eq!(game.state.turn, 5);
    assert!(!can_retreat(&game));

    // Whirlipede TWM 116 Poison Ring: Poisoned and can't retreat.
    let whirlipede = with_energy(print("TWM", "116"), &[Darkness]);
    let game = attack(setup(whirlipede, mon(kangaskhan())), 0);
    assert!(active(&game, 1).poisoned);
    assert_eq!(kinds(&game, 1), vec![MarkerKind::CantRetreat]);

    // Donphan SSP 103 Guarded Rolling (index 1): 120, 2 Energy chosen, then 100 less next turn.
    let donphan = print("SSP", "103");
    let s = setup(
        with_energy(donphan, &[Fighting, Fighting, Water, Water]),
        mon(dragapult()),
    );
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(1)).unwrap();
    assert_eq!(hits(&game, 1), vec![(Some(dragapult()), 120)]);
    game.step(&Action::ChooseCard(energy(Water))).unwrap();
    game.step(&Action::ChooseCard(energy(Water))).unwrap();
    assert_eq!(game.state.turn, 4);
    assert_eq!(active(&game, 0).energy.len(), 2);
    assert_eq!(kinds(&game, 0), vec![MarkerKind::TakesLess(100)]);
    assert_eq!(markers(&game), vec![(0, Some(donphan), 3)]);
}

#[test]
fn quaking_fist_trainer_coin() {
    // Seismitoad 30C 84 Quaking Fist (index 0, [F]): in their next turn every Trainer they try to
    // play from their hand starts with a coin; tails, it is discarded instead of used.
    let seismitoad = print("30C", "84");
    let (boss, lillie) = (print("MEG", "114"), print("MEG", "119"));
    let (cape, ball, fossil) = (
        print("TEF", "152"),
        print("MEG", "131"),
        print("SCR", "129"),
    );
    let mut s = setup(with_energy(seismitoad, &[Fighting]), mon(charmander()));
    s.players[0].bench = vec![mon(froakie())];
    s.players[1].hand = vec![boss, lillie, cape, ball, fossil];
    let game = attack(s, 0);
    assert_eq!(hits(&game, 1), vec![(Some(charmander()), 60)]);
    assert!(can_play(&game, boss) && can_play(&game, lillie));
    let go = |action: Action, heads: bool| flipped(&game.state, &action, heads);

    // A Supporter, tails: discarded, no effect, and not played: the turn's Supporter is not used
    // up, so another one may be tried, with its own coin
    // (https://compendium.pokegym.net/ruling/410/).
    let mut tails = go(Action::PlayTrainer(lillie), false);
    assert_eq!(logged(&tails, EventKind::CoinFlip), vec![(1, None, 0)]);
    assert!(in_main(&tails));
    // They drew a Water Energy for the turn.
    let rest = vec![boss, cape, ball, fossil, water()];
    assert_eq!(tails.state.players[1].hand, rest);
    assert_eq!(tails.state.players[1].discard, vec![lillie]);
    assert!(logged(&tails, EventKind::PlayTrainer).is_empty());
    assert_eq!(
        logged(&tails, EventKind::Discard),
        vec![(1, Some(lillie), 0)]
    );
    assert!(can_play(&tails, boss));
    tails.step(&Action::PlayTrainer(boss)).unwrap();
    assert_eq!(logged(&tails, EventKind::CoinFlip).len(), 2);
    // Heads: it works (Boss's Orders asks which Benched Pokémon).
    let mut heads = go(Action::PlayTrainer(boss), true);
    assert_eq!(logged(&heads, EventKind::CoinFlip), vec![(1, None, 1)]);
    assert_eq!(heads.legal_actions(), vec![theirs(Slot::Bench(0))]);
    heads.step(&theirs(Slot::Bench(0))).unwrap();
    assert_eq!(active(&heads, 0).top_card(), froakie());

    // An Item, tails: discarded, the deck is not searched.
    let tails = go(Action::PlayTrainer(ball), false);
    assert_eq!(tails.state.players[1].discard, vec![ball]);
    assert_eq!(tails.state.players[1].hand.len(), 5);
    assert!(in_main(&tails));
    // A Tool, tails: not attached. Heads: attached.
    let attach = Action::AttachTool {
        card: cape,
        target: Slot::Active,
    };
    let tails = go(attach.clone(), false);
    assert_eq!(tails.state.players[1].discard, vec![cape]);
    assert!(active(&tails, 1).tools.is_empty());
    assert_eq!(active(&go(attach, true), 1).tools, vec![cape]);
    // A fossil, tails: not benched. Heads: benched.
    let tails = go(Action::PlayBasic(fossil), false);
    assert_eq!(tails.state.players[1].discard, vec![fossil]);
    assert!(tails.state.players[1].bench.is_empty());
    let heads = go(Action::PlayBasic(fossil), true);
    assert_eq!(heads.state.players[1].bench.len(), 1);

    // The turn after (mine, then theirs again): no coin.
    let mut later = Game::from_state(game.state.clone(), 1);
    later.step(&Action::EndTurn).unwrap();
    later.step(&Action::EndTurn).unwrap();
    assert_eq!((later.state.turn, later.state.current), (6, 1));
    later.step(&Action::PlayTrainer(lillie)).unwrap();
    assert!(logged(&later, EventKind::CoinFlip).is_empty());
    assert!(!can_play(&later, boss));
}

fn roxies_performance() -> CardId {
    print("CRI", "81")
}

#[test]
fn roxies_performance_stops_their_poisoned_pokemon_from_retreating() {
    let can_retreat = |game: &Game| game.legal_actions().contains(&Action::Retreat { to: 0 });
    let mut s = blank_state_for_roxie();
    s.players[0].hand = vec![roxies_performance()];
    // Their Active is already Poisoned, with the Energy to pay for a retreat.
    s.players[1].active.as_mut().unwrap().poisoned = true;
    let mut game = Game::from_state(s.clone(), 1);
    game.step(&Action::PlayTrainer(roxies_performance()))
        .unwrap();
    end_turn(&mut game);
    assert_eq!((game.state.turn, game.state.current), (4, 1));
    assert!(!can_retreat(&game));
    // Their next turn only: after it, in turn 6, they can retreat again.
    end_turn(&mut game);
    end_turn(&mut game);
    assert_eq!((game.state.turn, game.state.current), (6, 1));
    assert!(can_retreat(&game));

    // A Pokémon Poisoned later in that turn can't retreat either.
    let mut s2 = s.clone();
    s2.players[1].active.as_mut().unwrap().poisoned = false;
    let mut game = Game::from_state(s2, 1);
    game.step(&Action::PlayTrainer(roxies_performance()))
        .unwrap();
    end_turn(&mut game);
    assert!(can_retreat(&game));
    game.state.players[1].active.as_mut().unwrap().poisoned = true;
    assert!(!can_retreat(&game));

    // Without the card they retreat while Poisoned.
    s.players[0].hand.clear();
    let mut game = Game::from_state(s, 1);
    end_turn(&mut game);
    assert!(can_retreat(&game));
}

/// Turn 3, player 0 to act; player 1's Charmander has 1 Energy and a Froakie waits on the Bench.
fn blank_state_for_roxie() -> State {
    let mut s = setup(mon(charmander()), with_energy(charmander(), &[Water]));
    s.players[1].bench = vec![mon(froakie())];
    s
}

/// Player 0 uses attack `first` in turn 3, passes turn 4, then uses attack `second` in turn 5
/// against Dragapult ex; the damage of the second one.
fn two_turns(card: CardId, types: &[EnergyType], first: u8, second: u8) -> Option<i16> {
    let s = setup(with_energy(card, types), mon(dragapult()));
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(first)).unwrap();
    if game.state.turn == 3 {
        // Form Ranks asks which Basic Pokémon to bench: there is none, so only `Done`.
        assert_eq!(game.legal_actions(), vec![Action::Done]);
        game.step(&Action::Done).unwrap();
    }
    game.step(&Action::EndTurn).unwrap();
    assert_eq!((game.state.turn, game.state.current), (5, 0));
    let before = hits(&game, 1).len();
    game.step(&Action::Attack(second)).unwrap();
    hits(&game, 1).get(before).map(|d| d.1)
}

#[test]
fn all_out_attack_needs_form_ranks_last_turn() {
    // Falinks SCR 88: All-Out Attack (30, +90 if it used Form Ranks during my last turn).
    let falinks = print("SCR", "88");
    assert_eq!(two_turns(falinks, &[Water; 2], 0, 1), Some(120));
    // Another attack (itself) last turn: no bonus. Same attack twice in a row: no bonus either.
    assert_eq!(two_turns(falinks, &[Water; 2], 1, 1), Some(30));
    // Only my own last turn counts: the opponent's Form Ranks does nothing for me.
    let mut s = setup(with_energy(falinks, &[Water; 2]), mon(dragapult()));
    s.attack_names_last[1] = vec!["Form Ranks"];
    let game = attack(s, 1);
    assert_eq!(hits(&game, 1), vec![(Some(dragapult()), 30)]);
}

/// "This Pokémon used Form Ranks" is this Falinks only, not another Falinks.
#[test]
fn all_out_attack_counts_only_this_falinks() {
    let falinks = print("SCR", "88");
    let mut s = setup(with_energy(falinks, &[Water; 3]), mon(dragapult()));
    s.players[0].bench = vec![with_energy(falinks, &[Water; 2])];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(0)).unwrap();
    game.step(&Action::Done).unwrap();
    end_turn(&mut game);
    assert_eq!((game.state.turn, game.state.current), (5, 0));
    game.step(&Action::Retreat { to: 0 }).unwrap();
    game.step(&Action::Attack(1)).unwrap();
    assert_eq!(hits(&game, 1), vec![(Some(dragapult()), 30)]);
}

/// An attack a coin stopped (Confusion tails) was not used: Giratina may use Chaos Crawler again
/// in its next turn (https://compendium.pokegym.net/ruling/2087/).
#[test]
fn a_coin_stopped_chaos_crawler_was_not_used() {
    let giratina = print("DLR", "45");
    let mut confused = with_energy(giratina, &[Psychic; 3]);
    confused.rotation = Some(Rotation::Confused);
    let s = setup(confused, mon(kangaskhan()));
    let seed = coin_seed(&s, &Action::Attack(0), false);
    let mut game = Game::from_state(s, seed);
    game.step(&Action::Attack(0)).unwrap();
    end_turn(&mut game);
    assert_eq!((game.state.turn, game.state.current), (5, 0));
    assert!(game.legal_actions().contains(&Action::Attack(0)));
}

#[test]
fn crazy_blast_needs_pervasive_gas_last_turn() {
    // Weezing JTG 92: Crazy Blast (50, +120 if it used Pervasive Gas during my last turn).
    let weezing = print("JTG", "92");
    assert_eq!(two_turns(weezing, &[Darkness; 2], 0, 1), Some(170));
    assert_eq!(two_turns(weezing, &[Darkness; 2], 1, 1), Some(50));
}

#[test]
fn spiky_rolling_needs_itself_last_turn() {
    // Togedemaru ex ASC 149: Spiky Rolling (80, +80 if it used Spiky Rolling during my last turn).
    let togedemaru = print("ASC", "149");
    assert_eq!(two_turns(togedemaru, &[Metal; 2], 1, 1), Some(160));
    assert_eq!(two_turns(togedemaru, &[Metal; 2], 0, 1), Some(80));
}

/// Markers on player 0's Active after attack 0 against `defender` (with a Benched Charmander).
fn markers_after(attacker: InPlay, defender: InPlay) -> Vec<Marker> {
    let mut s = setup(attacker, defender);
    s.players[1].bench = vec![mon(charmander())];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(0)).unwrap();
    game.state.players[0]
        .active
        .as_ref()
        .unwrap()
        .markers
        .clone()
}

#[test]
fn a_knock_out_by_critical_slash_or_shadowy_side_kick_shields_this_pokemon() {
    let shield = vec![
        Marker {
            kind: MarkerKind::PreventDamage(None),
            turn: 4,
        },
        Marker {
            kind: MarkerKind::PreventEffects,
            turn: 4,
        },
    ];
    let hurt = |card: CardId, damage: u16| {
        let mut target = mon(card);
        target.damage = damage;
        target
    };
    // Golisopod CRI 26 Critical Slash (30 for [W]) against a Froakie with 30 HP left.
    let golisopod = || with_energy(print("CRI", "26"), &[Water]);
    assert_eq!(markers_after(golisopod(), hurt(froakie(), 30)), shield);
    // It survives at full HP, or with Hero's Cape (the Knock Out counts the raised HP): no shield.
    assert!(markers_after(golisopod(), mon(froakie())).is_empty());
    let mut caped = hurt(froakie(), 30);
    caped.tools = vec![print("TEF", "152")];
    assert!(markers_after(golisopod(), caped).is_empty());
    // Marshadow MEG 80 Shadowy Side Kick (60 for [F, F]) against a Charmander with 50 HP left.
    let marshadow = || with_energy(print("MEG", "80"), &[Fighting; 2]);
    assert_eq!(markers_after(marshadow(), hurt(charmander(), 30)), shield);
    assert!(markers_after(marshadow(), mon(charmander())).is_empty());
}

#[test]
fn scream_stops_supporters_from_the_hand_during_their_next_turn() {
    // Scream Tail ex TWM 94 Scream [C]: only when I go second, in my first turn (turn 2); the
    // opponent can't play Supporters from their hand during their next turn (turn 3). Items
    // still work; the lock is over in turn 5.
    let scream_tail = print("TWM", "94");
    let (boss, lillie) = (print("MEG", "114"), print("MEG", "119"));
    let mut s = blank_state(2, 1);
    s.players[1].active = Some(with_energy(scream_tail, &[Water]));
    s.players[0].active = Some(mon(kangaskhan()));
    s.players[0].bench = vec![mon(charmander())];
    s.players[1].bench = vec![mon(charmander())];
    s.players[0].hand = vec![boss, lillie, switch()];
    for pl in &mut s.players {
        pl.deck = vec![water(); 10];
        pl.prizes = vec![water(); 6];
    }
    let mut game = Game::from_state(s.clone(), 1);
    // Before the attack the Supporter would be playable for player 0 (checked by turn 5 below).
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!((game.state.turn, game.state.current), (3, 0));
    assert!(game.state.pending.is_empty());
    assert!(!can_play(&game, boss));
    assert!(!can_play(&game, lillie));
    assert!(can_play(&game, switch()));
    game.step(&Action::EndTurn).unwrap();
    end_turn(&mut game);
    assert_eq!(game.state.turn, 5);
    assert!(can_play(&game, boss));
    assert!(can_play(&game, lillie));

    // Not offered later than my first turn as the second player, nor as the first player.
    let mut late = s.clone();
    late.turn = 4;
    assert!(!can_attack(&Game::from_state(late, 1)));
    let mut first = blank_state(3, 0);
    first.players[0].active = Some(with_energy(scream_tail, &[Water]));
    first.players[1].active = Some(mon(kangaskhan()));
    first.players[0].deck = vec![water(); 10];
    assert!(!can_attack(&Game::from_state(first, 1)));
}

#[test]
fn slumbering_smack_puts_both_to_sleep_and_boosts_my_next_turn() {
    let komala = print("JTG", "129");
    let game = attack(setup(with_energy(komala, &[Water]), mon(dragapult())), 0);
    assert_eq!(hits(&game, 1), vec![(Some(dragapult()), 30)]);
    // Both Active Pokémon fell Asleep (a Checkup coin may have woken them since), and the boost
    // is for my next turn (turn 5).
    let conditions: Vec<u8> = logged(&game, EventKind::Condition)
        .iter()
        .map(|c| c.0)
        .collect();
    assert_eq!(conditions, vec![1, 0]);
    assert_eq!(
        active(&game, 0).markers,
        vec![Marker {
            kind: MarkerKind::DealsMore(100),
            turn: 5
        }]
    );
    assert!(active(&game, 1).markers.is_empty());

    // The boost counts when Komala has woken up: 30 + 100.
    let mut s = setup(with_energy(komala, &[Water]), mon(dragapult()));
    s.players[0].active.as_mut().unwrap().markers = vec![Marker {
        kind: MarkerKind::DealsMore(100),
        turn: 3,
    }];
    let game = attack(s, 0);
    assert_eq!(hits(&game, 1)[0], (Some(dragapult()), 130));

    // Mist Energy keeps the defender awake; Komala still falls asleep and keeps its boost.
    let mist = print("TEF", "161");
    let mut defender = mon(dragapult());
    defender.energy = vec![mist];
    let game = attack(setup(with_energy(komala, &[Water]), defender), 0);
    assert_eq!(active(&game, 1).rotation, None);
    let conditions: Vec<u8> = logged(&game, EventKind::Condition)
        .iter()
        .map(|c| c.0)
        .collect();
    assert_eq!(conditions, vec![0]);
    assert_eq!(kinds(&game, 0), vec![MarkerKind::DealsMore(100)]);
}

#[test]
fn ancient_pokemon_cant_damage_iron_moth_next_turn() {
    // Iron Moth SFA 9 Anachronism Repulsor (index 1): 120, then no damage from Ancient attackers.
    let moth = print("SFA", "9");
    let tusk = print("TEF", "97");
    let repulse = |their: InPlay| {
        let s = setup(with_energy(moth, &[Fire, Fire, Fire]), their);
        attack(s, 1)
    };
    // Great Tusk (Ancient) Giant Tusk (index 1, 160) does nothing to it.
    let mut game = repulse(with_energy(tusk, &[Fighting; 4]));
    assert_eq!(hits(&game, 1), vec![(Some(tusk), 120)]);
    assert_eq!(
        kinds(&game, 0),
        vec![MarkerKind::PreventDamage(Some(Filter::HasSubtype(
            "Ancient"
        )))]
    );
    game.step(&Action::Attack(1)).unwrap();
    assert!(hits(&game, 0).is_empty());
    assert_eq!(game.state.turn, 5);
    assert!(kinds(&game, 0).is_empty());
    // A Pokémon that is not Ancient (Dragapult ex) still hits for 70.
    let mut game = repulse(with_energy(dragapult(), &[Water]));
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(hits(&game, 0), vec![(Some(moth), 70)]);
}

#[test]
fn watchog_focus_energy_makes_hyper_fang_240_next_turn() {
    // Watchog WHT 73: Focus Energy (index 0) now, Hyper Fang (index 1, 80, a coin) next turn.
    let watchog = print("WHT", "73");
    let s = setup(with_energy(watchog, &[Water, Water]), mon(dragapult()));
    let mut game = attack(s.clone(), 0);
    assert!(hits(&game, 1).is_empty());
    assert_eq!(feat(&game, 0, 24), 160.0);
    end_turn(&mut game);
    assert_eq!(game.state.turn, 5);
    let seed = coin_seed(&game.state, &Action::Attack(1), true);
    let mut heads = Game::from_state(game.state.clone(), seed);
    heads.step(&Action::Attack(1)).unwrap();
    assert_eq!(hits(&heads, 1), vec![(Some(dragapult()), 240)]);
    // Tails: the attack does nothing, the marker is spent with the turn.
    let seed = coin_seed(&game.state, &Action::Attack(1), false);
    let mut tails = Game::from_state(game.state.clone(), seed);
    tails.step(&Action::Attack(1)).unwrap();
    assert!(hits(&tails, 1).is_empty());
    assert_eq!(feat(&tails, 0, 24), 0.0);
    // Without Focus Energy Hyper Fang does its printed 80.
    let mut plain = s;
    plain.turn = 5;
    let seed = coin_seed(&plain, &Action::Attack(1), true);
    let mut game = Game::from_state(plain, seed);
    game.step(&Action::Attack(1)).unwrap();
    assert_eq!(hits(&game, 1), vec![(Some(dragapult()), 80)]);
}

fn hero_cape() -> CardId {
    print("TEF", "152")
}

fn mist_energy() -> CardId {
    print("TEF", "161")
}

#[test]
fn intense_kiss_discards_the_defending_pokemon_and_all_attached_cards_at_the_end_of_their_next_turn()
 {
    // Jynx PBL 32 Intense Kiss ([P], 0) and Team Rocket's Grimer DRI 123 Corrosive Sludge
    // ([D][C], 0) print the same text.
    let jynx = || with_energy(print("PBL", "32"), &[Psychic]);
    let grimer = || with_energy(print("DRI", "123"), &[Darkness, Darkness]);
    let defender = || {
        let mut d = with_energy(dragapult(), &[Fire]);
        d.tools = vec![hero_cape()];
        d
    };
    for attacker in [jynx(), grimer()] {
        let mut s = setup(attacker, defender());
        s.players[1].bench = vec![mon(charmander())];
        let mut game = attack(s.clone(), 0);
        // The marker is public (column 28 "other"); the Defending Pokémon is still there.
        assert_eq!(markers(&game), vec![(1, Some(dragapult()), 9)]);
        assert!(active(&game, 1).top_card() == dragapult());
        end_turn(&mut game);
        // At the end of their turn the stack, Energy and Tool are discarded: not a Knock Out,
        // so no Prize card.
        let opp = &game.state.players[1];
        assert!(opp.active.is_none());
        for c in [dragapult(), energy(Fire), hero_cape()] {
            assert!(opp.discard.contains(&c));
        }
        assert_eq!(opp.discard.len(), 3);
        assert_eq!(logged(&game, EventKind::Discard).len(), 3);
        assert!(logged(&game, EventKind::KnockOut).is_empty());
        assert_eq!(game.state.players[0].prizes.len(), 6);
        // Their Bench is promoted.
        assert_eq!(game.legal_actions(), vec![mine(Slot::Bench(0))]);
        game.step(&mine(Slot::Bench(0))).unwrap();
        assert_eq!(active(&game, 1).top_card(), charmander());
        assert_eq!(game.state.turn, 5);
    }

    // The Defending Pokémon retreated: it is not discarded.
    let mut s = setup(jynx(), defender());
    s.players[1].bench = vec![mon(charmander())];
    let mut game = attack(s, 0);
    game.step(&Action::Retreat { to: 0 }).unwrap();
    end_turn(&mut game);
    assert!(!game.state.players[1].discard.contains(&dragapult()));
    assert_eq!(game.state.players[1].bench[0].top_card(), dragapult());

    // Mist Energy: the attack's effect does not reach it.
    let mut shielded = defender();
    shielded.energy = vec![mist_energy()];
    let mut game = attack(setup(jynx(), shielded), 0);
    assert!(markers(&game).is_empty());
    end_turn(&mut game);
    assert_eq!(active(&game, 1).top_card(), dragapult());

    // Their only Pokémon: discarding it loses them the game.
    let mut game = attack(setup(jynx(), defender()), 0);
    end_turn(&mut game);
    assert_eq!(game.state.result, Some(GameResult::Win(0)));
}

#[test]
fn permeating_chill_puts_9_damage_counters_on_the_defending_pokemon_at_the_end_of_their_next_turn()
{
    // Glaceon TWM 54 Permeating Chill ([W], 30).
    let glaceon = || with_energy(print("TWM", "54"), &[Water]);
    let mut s = setup(glaceon(), mon(dragapult()));
    s.players[1].bench = vec![mon(charmander())];
    let mut game = attack(s, 0);
    assert_eq!(active(&game, 1).damage, 30);
    assert_eq!(markers(&game), vec![(1, Some(dragapult()), 9)]);
    end_turn(&mut game);
    assert_eq!(active(&game, 1).damage, 120);
    assert!(
        logged(&game, EventKind::Counters)
            .iter()
            .any(|c| c.0 == 1 && c.1 == Some(dragapult()) && c.2 == 90)
    );

    // Enough to Knock Out (Froakie, 60 HP): a normal Knock Out, 1 Prize card, no attack Knock Out.
    let mut s = setup(glaceon(), mon(froakie()));
    s.players[1].bench = vec![mon(charmander())];
    let mut game = attack(s, 0);
    end_turn(&mut game);
    assert_eq!(logged(&game, EventKind::KnockOut).len(), 1);
    assert_eq!(game.state.players[0].prizes.len(), 5);
    assert!(game.state.players[1].discard.contains(&froakie()));

    // Retreated: the counters stay off it.
    let mut s = setup(glaceon(), with_energy(dragapult(), &[Fire]));
    s.players[1].bench = vec![mon(charmander())];
    let mut game = attack(s, 0);
    game.step(&Action::Retreat { to: 0 }).unwrap();
    end_turn(&mut game);
    assert_eq!(game.state.players[1].bench[0].damage, 30);
    assert_eq!(active(&game, 1).damage, 0);

    // Mist Energy: no marker, no counters.
    let mut shielded = mon(dragapult());
    shielded.energy = vec![mist_energy()];
    let mut game = attack(setup(glaceon(), shielded), 0);
    assert!(markers(&game).is_empty());
    end_turn(&mut game);
    assert_eq!(active(&game, 1).damage, 30);
}

fn prizes_taken(game: &Game, player: u8) -> Vec<i16> {
    let all = logged(game, EventKind::Prizes);
    all.iter().filter(|e| e.0 == player).map(|e| e.2).collect()
}

#[test]
fn plentiful_pollen_takes_2_more_prizes_if_the_defending_pokemon_is_knocked_out_next_turn() {
    // Ribombee TEF 76 Plentiful Pollen ([C], 30).
    let pollen = |defender: InPlay, bench: InPlay| {
        let mut s = setup(with_energy(print("TEF", "76"), &[Water]), defender);
        s.players[0].bench = vec![mon(charmander())];
        s.players[1].bench = vec![bench];
        attack(s, 0)
    };
    // The marker is on the Defending Pokémon (a Marker event, column 9) for my next turn.
    let mut game = pollen(mon(froakie()), mon(froakie()));
    assert_eq!(kinds(&game, 1), vec![MarkerKind::ExtraPrizes(2)]);
    assert_eq!(active(&game, 1).markers[0].turn, 5);
    assert_eq!(markers(&game), vec![(1, Some(froakie()), 9)]);
    // Its second hit (30 + 30 = 60 HP) Knocks it Out: 1 + 2 Prize cards.
    end_turn(&mut game);
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(logged(&game, EventKind::KnockOut).len(), 1);
    assert_eq!(prizes_taken(&game, 0), vec![3]);

    // Not Knocked Out: no Prize card.
    let mut game = pollen(mon(dragapult()), mon(froakie()));
    end_turn(&mut game);
    game.step(&Action::Attack(0)).unwrap();
    assert!(prizes_taken(&game, 0).is_empty());

    // It retreated: the Pokémon that is Active now is not the Defending Pokémon, the usual 1.
    let mut hurt = mon(froakie());
    hurt.damage = 30;
    let mut game = pollen(with_energy(froakie(), &[Water, Water]), hurt);
    game.step(&Action::Retreat { to: 0 }).unwrap();
    end_turn(&mut game);
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(prizes_taken(&game, 0), vec![1]);

    // Mist Energy: no marker.
    let mut shielded = mon(froakie());
    shielded.energy = vec![mist_energy()];
    let game = pollen(shielded, mon(froakie()));
    assert!(markers(&game).is_empty());

    // Any Knock Out of it during that turn counts: Dusknoir SFA 20's Cursed Blast (13 counters,
    // an Ability) from my Bench, 1 + 2 Prize cards. Dusknoir is Knocked Out too: 1 for them.
    let mut game = pollen(mon(froakie()), mon(froakie()));
    end_turn(&mut game);
    game.state.players[0].bench.push(mon(print("SFA", "20")));
    game.step(&use_ability(Slot::Bench(1))).unwrap();
    game.step(&theirs(Slot::Active)).unwrap();
    assert_eq!(logged(&game, EventKind::KnockOut).len(), 2);
    assert_eq!(prizes_taken(&game, 0), vec![3]);
    assert_eq!(prizes_taken(&game, 1), vec![1]);

    // Knocked Out by Poison at the Pokémon Checkup after that turn: between turns, the usual 1.
    let mut game = pollen(mon(froakie()), mon(froakie()));
    end_turn(&mut game);
    let marked = game.state.players[1].active.as_mut().unwrap();
    marked.damage = 50;
    marked.set_poisoned(true);
    game.step(&Action::EndTurn).unwrap();
    assert_eq!(logged(&game, EventKind::KnockOut).len(), 1);
    assert_eq!(prizes_taken(&game, 0), vec![1]);
}

#[test]
fn unleash_lightning_stops_all_my_pokemon_attacking_during_my_next_turn() {
    // Electivire SCR 47 Unleash Lightning (index 1, [L][L], 220).
    let mut s = setup(
        with_energy(print("SCR", "47"), &[Lightning, Lightning]),
        with_energy(dragapult(), &[Water]),
    );
    s.players[0].bench = vec![with_energy(charmander(), &[Fire, Fire])];
    s.players[0].hand = vec![switch()];
    let mut game = attack(s, 1);
    assert_eq!(hits(&game, 1), vec![(Some(dragapult()), 220)]);
    // Their Pokémon attack as usual.
    assert!(can_attack(&game));
    end_turn(&mut game);
    // Turn 5: none of mine can, also not the one that comes into play now.
    assert_eq!(game.state.turn, 5);
    assert!(!can_attack(&game));
    game.step(&Action::PlayTrainer(switch())).unwrap();
    game.step(&mine(Slot::Bench(0))).unwrap();
    assert_eq!(active(&game, 0).top_card(), charmander());
    assert!(!can_attack(&game));
    // Turn 7: free again.
    end_turn(&mut game);
    end_turn(&mut game);
    assert_eq!(game.state.turn, 7);
    assert!(can_attack(&game));
}

#[test]
fn frigid_fangs_stops_their_pokemon_with_2_or_less_energy_attacking_next_turn() {
    // Walrein SSP 45 Frigid Fangs ([W], 60).
    let walrein = || with_energy(print("SSP", "45"), &[Water]);
    let mut s = setup(walrein(), with_energy(dragapult(), &[Fire, Fire]));
    s.players[1].bench = vec![with_energy(charmander(), &[Fire, Fire, Fire])];
    let mut game = attack(s.clone(), 0);
    assert!(!can_attack(&game));
    // A Pokémon with 3 Energy attacks (a retreat is not stopped).
    game.step(&Action::Retreat { to: 0 }).unwrap();
    assert!(can_attack(&game));
    // 3 Energy on the Active Pokémon: no lock.
    let three = setup(walrein(), with_energy(dragapult(), &[Fire; 3]));
    assert!(can_attack(&attack(three, 0)));
    // The lock ends with turn 4.
    let mut game = attack(s, 0);
    end_turn(&mut game);
    end_turn(&mut game);
    assert_eq!(game.state.turn, 6);
    assert!(can_attack(&game));
}

/// Player 1's attack 0 (turn 4) from `game`, with a seed whose first two coins are `coins`.
fn two_coins(game: &Game, coins: [bool; 2]) -> Game {
    let action = Action::Attack(0);
    (0..512)
        .find_map(|seed| {
            let mut tried = Game::from_state(game.state.clone(), seed);
            tried.step(&action).ok()?;
            let new = (tried.state.event_count - game.state.event_count) as usize;
            let events = &tried.state.events;
            let flips: Vec<bool> = events[events.len().saturating_sub(new)..]
                .iter()
                .filter(|e| e.kind == EventKind::CoinFlip)
                .map(|e| e.value == 1)
                .collect();
            (flips.len() == 2 && flips == coins).then_some(tried)
        })
        .expect("a seed below 512 flips those coins")
}

#[test]
fn jet_of_ink_makes_the_defending_pokemon_flip_2_coins_to_attack_next_turn() {
    // Octillery CRI 17 Jet of Ink ([W], 30).
    let octillery = print("CRI", "17");
    let s = setup(
        with_energy(octillery, &[Water]),
        with_energy(dragapult(), &[Water]),
    );
    let game = attack(s, 0);
    assert_eq!(kinds(&game, 1), vec![MarkerKind::AttackFlipBoth]);
    // Both heads: Jet Headbutt happens (70).
    let done = two_coins(&game, [true, true]);
    assert_eq!(hits(&done, 0), vec![(Some(octillery), 70)]);
    // Any tails: the attack doesn't happen, but both coins were flipped.
    for coins in [[true, false], [false, true], [false, false]] {
        let done = two_coins(&game, coins);
        assert!(hits(&done, 0).is_empty());
        assert_eq!(logged(&done, EventKind::CoinFlip).len(), 2);
        assert_eq!(done.state.turn, 5);
    }
    // Mist Energy: no marker, no coins.
    let mut shielded = with_energy(dragapult(), &[Water]);
    shielded.energy.push(mist_energy());
    let game = attack(setup(with_energy(octillery, &[Water]), shielded), 0);
    assert!(markers(&game).is_empty());
}

#[test]
fn cursed_roots_stops_energy_attached_from_their_hand_to_the_defending_pokemon() {
    // Trevenant CRI 39 Cursed Roots ([P], 30).
    let (water, grass) = (energy(Water), energy(Grass));
    let trevenant = || with_energy(print("CRI", "39"), &[Psychic]);
    let attach = |target| Action::AttachEnergy {
        card: water,
        target,
    };
    let mut s = setup(trevenant(), mon(dragapult()));
    s.players[1].bench = vec![mon(charmander())];
    s.players[1].hand = vec![water];
    let mut game = attack(s, 0);
    assert_eq!(kinds(&game, 1), vec![MarkerKind::NoEnergyFromHand]);
    assert_eq!(markers(&game), vec![(1, Some(dragapult()), 9)]);
    // The Defending Pokémon gets none; the Benched one may.
    let legal = game.legal_actions();
    assert!(!legal.contains(&attach(Slot::Active)));
    assert!(legal.contains(&attach(Slot::Bench(0))));
    // It ends with their turn.
    end_turn(&mut game);
    end_turn(&mut game);
    assert_eq!(game.state.turn, 6);
    assert!(game.legal_actions().contains(&attach(Slot::Active)));

    // An effect that attaches from the hand (Hydrapple ex's Ripening Charge) can't pick it either.
    let hydrapple = print("SCR", "14");
    let mut s = setup(trevenant(), mon(hydrapple));
    s.players[1].bench = vec![mon(charmander())];
    s.players[1].hand = vec![grass];
    let mut game = attack(s, 0);
    let ability = Action::UseAbility {
        slot: Slot::Active,
        index: 0,
    };
    game.step(&ability).unwrap();
    assert_eq!(game.legal_actions(), vec![mine(Slot::Bench(0))]);

    // Mist Energy: no marker.
    let mut shielded = mon(dragapult());
    shielded.energy = vec![mist_energy()];
    let game = attack(setup(trevenant(), shielded), 0);
    assert!(markers(&game).is_empty());
}

#[test]
fn cursed_roots_hides_an_ability_with_no_open_target() {
    // Emboar WHT 13 (Inferno Fandango, as often as you like) is alone in play and carries the
    // marker: its only target is stopped, so the Ability is not offered (no endless no-op).
    let mut emboar = mon(print("WHT", "13"));
    emboar.markers.push(Marker {
        kind: MarkerKind::NoEnergyFromHand,
        turn: 3,
    });
    let mut s = setup(emboar, mon(dragapult()));
    s.players[0].hand = vec![energy(Fire)];
    let game = Game::from_state(s.clone(), 1);
    assert!(!can_use(&game, Slot::Active));
    // With a Benched Pokémon it may attach there.
    s.players[0].bench = vec![mon(charmander())];
    assert!(can_use(&Game::from_state(s, 1), Slot::Active));
}

/// Teal Mask Ogerpon ex TWM 25 (Teal Dance, once during your turn) with the marker: another effect
/// blocks the attach, so the Ability is still used (https://compendium.pokegym.net/ruling/2393/,
/// https://compendium.pokegym.net/ruling/307/). Nothing is attached, so no card is drawn.
#[test]
fn cursed_roots_lets_a_once_per_turn_ability_be_used_for_nothing() {
    let mut ogerpon = mon(print("TWM", "25"));
    ogerpon.markers.push(Marker {
        kind: MarkerKind::NoEnergyFromHand,
        turn: 3,
    });
    let mut s = setup(ogerpon, mon(dragapult()));
    s.players[0].hand = vec![energy(Grass)];
    s.players[0].deck = vec![energy(Water)];
    let mut game = Game::from_state(s, 1);
    game.step(&use_ability(Slot::Active)).unwrap();
    assert!(in_main(&game));
    let me = &game.state.players[0];
    assert!(me.active.as_ref().unwrap().energy.is_empty());
    assert_eq!(me.hand, vec![energy(Grass)]);
    assert_eq!(me.deck, vec![energy(Water)]);
    assert!(!can_use(&game, Slot::Active));
}

#[test]
fn daydream_ends_their_turn_when_they_attach_energy_from_hand_to_the_defending_pokemon() {
    // Hypno SFA 17 Daydream ([P][C], 80).
    let (water, fire) = (energy(Water), energy(Fire));
    let attach = |card, target| Action::AttachEnergy { card, target };
    let daydream = || {
        let hypno = with_energy(print("SFA", "17"), &[Psychic, Water]);
        let mut s = setup(hypno, with_energy(dragapult(), &[Water]));
        s.players[1].bench = vec![mon(charmander())];
        s.players[1].hand = vec![water, fire];
        attack(s, 0)
    };
    assert_eq!(kinds(&daydream(), 1), vec![MarkerKind::HandAttachEndsTurn]);
    // To a Benched Pokémon: the turn goes on, and they can still attack.
    let mut game = daydream();
    game.step(&attach(water, Slot::Bench(0))).unwrap();
    assert_eq!((game.state.turn, game.state.current), (4, 1));
    assert!(can_attack(&game));
    // To the Defending Pokémon: it gets the card and their turn ends.
    let mut game = daydream();
    game.step(&attach(water, Slot::Active)).unwrap();
    assert_eq!(active(&game, 1).energy.len(), 2);
    assert_eq!((game.state.turn, game.state.current), (5, 0));
    // The marker lasts for turn 4 only.
    let mut game = daydream();
    end_turn(&mut game);
    end_turn(&mut game);
    game.step(&attach(fire, Slot::Active)).unwrap();
    assert_eq!((game.state.turn, game.state.current), (6, 1));
}

#[test]
fn strong_bash_puts_counters_equal_to_the_damage_done_on_the_attacking_pokemon() {
    // Zamazenta DRI 146 Strong Bash ([M][M][C], 70); weak to Fire.
    let zamazenta = print("DRI", "146");
    let bash = || with_energy(zamazenta, &[Metal, Metal, Water]);
    // `maker` is hit by `attacker`'s attack 0 in turn 4.
    let rammed = |maker: InPlay, attacker: InPlay| {
        let mut game = attack(setup(maker, attacker), 0);
        game.step(&Action::Attack(0)).unwrap();
        game
    };
    let counters = |game: &Game| logged(game, EventKind::Counters);
    let jet = || with_energy(dragapult(), &[Water]);
    // Jet Headbutt 70: 7 counters on Dragapult ex (70 from Strong Bash, 70 from the counters).
    let game = rammed(bash(), jet());
    assert_eq!(hits(&game, 0), vec![(Some(zamazenta), 70)]);
    assert_eq!(counters(&game), vec![(1, Some(dragapult()), 70)]);
    assert_eq!(active(&game, 1).damage, 140);
    // Fire Claws 30, doubled by Weakness: the damage done is 60, so 6 counters.
    let claws = with_energy(charmander(), &[Fire, Fire]);
    let game = rammed(bash(), claws);
    assert_eq!(hits(&game, 0), vec![(Some(zamazenta), 60)]);
    assert_eq!(counters(&game), vec![(1, Some(charmander()), 60)]);
    // Knocked Out by the hit: the counters still land.
    let mut hurt = bash();
    hurt.damage = 100;
    let game = rammed(hurt, jet());
    assert_eq!(logged(&game, EventKind::KnockOut).len(), 1);
    assert_eq!(counters(&game), vec![(1, Some(dragapult()), 70)]);
    // No damage done: no counters (Mist Energy on the attacker stops the effect).
    let mut misty = mon(dragapult());
    misty.energy = vec![mist_energy()];
    let game = rammed(bash(), misty);
    assert!(counters(&game).is_empty());
    // The marker is gone in turn 6.
    let mut game = attack(setup(bash(), jet()), 0);
    end_turn(&mut game);
    end_turn(&mut game);
    assert!(kinds(&game, 0).is_empty());
}

#[test]
fn electrified_incisors_puts_eight_counters_when_energy_is_attached_from_their_hand_to_the_defending_pokemon()
 {
    // Pachirisu MEG 51 Electrified Incisors ([L], 10).
    let (water, fire) = (energy(Water), energy(Fire));
    let attach = |card, target| Action::AttachEnergy { card, target };
    let incisors = |defender: InPlay| {
        let pachirisu = with_energy(print("MEG", "51"), &[Lightning]);
        let mut s = setup(pachirisu, defender);
        s.players[1].bench = vec![mon(charmander())];
        s.players[1].hand = vec![water, fire];
        attack(s, 0)
    };
    assert_eq!(
        kinds(&incisors(mon(dragapult())), 1),
        vec![MarkerKind::HandAttachCounters(8)]
    );
    // To the Defending Pokémon: 8 damage counters (80) on top of the 10 from the attack.
    let mut game = incisors(mon(dragapult()));
    game.step(&attach(water, Slot::Active)).unwrap();
    assert_eq!(active(&game, 1).energy, vec![water]);
    assert_eq!(active(&game, 1).damage, 90);
    assert_eq!(
        logged(&game, EventKind::Counters),
        vec![(1, Some(dragapult()), 80)]
    );
    // To a Benched Pokémon: no counters.
    let mut game = incisors(mon(dragapult()));
    game.step(&attach(water, Slot::Bench(0))).unwrap();
    assert_eq!(game.state.players[1].bench[0].damage, 0);
    assert!(logged(&game, EventKind::Counters).is_empty());
    // The counters can Knock it Out, after the attach.
    let mut weak = mon(charmander());
    weak.damage = 40;
    let mut game = incisors(weak);
    game.step(&attach(water, Slot::Active)).unwrap();
    assert_eq!(logged(&game, EventKind::KnockOut).len(), 1);
    // The marker's counters are an attack effect: a shield against attack effects stops them,
    // while Ability shields (Gnawing Curse's kind) do not apply to them.
    let mut game = incisors(mon(dragapult()));
    let shield = Marker {
        kind: MarkerKind::PreventEffects,
        turn: 4,
    };
    game.state.players[1]
        .active
        .as_mut()
        .unwrap()
        .markers
        .push(shield);
    game.step(&attach(water, Slot::Active)).unwrap();
    assert_eq!(active(&game, 1).damage, 10);
    assert!(logged(&game, EventKind::Counters).is_empty());
    // The marker lasts for turn 4 only.
    let mut game = incisors(mon(dragapult()));
    end_turn(&mut game);
    end_turn(&mut game);
    game.step(&attach(fire, Slot::Active)).unwrap();
    assert_eq!(active(&game, 1).damage, 10);
}
