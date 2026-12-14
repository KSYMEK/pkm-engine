//! Snipe attacks paid with Energy, per attached Energy, or ignoring Weakness (attack templates).

use crate::common::*;
use pkm_engine::actions::Action;
use pkm_engine::cards::CardId;
use pkm_engine::cards::EnergyType::{
    self, Darkness, Fighting, Fire, Grass, Lightning, Metal, Psychic, Water,
};
use pkm_engine::game::Game;
use pkm_engine::state::{EventKind, InPlay, Slot, State};
use pkm_engine::testing::{energy, logged, options, print};

fn mon(card: CardId) -> InPlay {
    InPlay::new(card, 0)
}

/// `attacker` (with `types` attached) against a Dragapult ex (no Weakness), their Bench `bench`.
fn duel(attacker: CardId, types: &[EnergyType], bench: Vec<InPlay>) -> State {
    let mut s = setup(with_energy(attacker, types), mon(dragapult()));
    s.players[1].bench = bench;
    s
}

fn go(s: State, index: u8) -> Game {
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(index)).unwrap();
    game
}

/// Discards the Energy `e` the attack asks for.
fn discard(game: &mut Game, e: CardId) {
    game.step(&Action::ChooseCard(e)).unwrap();
}

fn attached(game: &Game) -> Vec<CardId> {
    game.state.players[0]
        .active
        .as_ref()
        .unwrap()
        .energy
        .clone()
}

#[test]
fn snipes_paid_with_energy() {
    // Mega Skarmory ex POR 106 Sonic Ripper: all Energy into the deck, one shuffle, then 220.
    let bench = vec![mon(charmander())];
    let mut game = go(duel(print("POR", "106"), &[Metal, Metal, Water], bench), 0);
    assert!(attached(&game).is_empty());
    assert_eq!(game.state.players[0].deck.len(), 13);
    assert_eq!(logged(&game, EventKind::Shuffle).len(), 1);
    assert_eq!(
        game.legal_actions(),
        vec![theirs(Slot::Active), theirs(Slot::Bench(0))]
    );
    game.step(&theirs(Slot::Bench(0))).unwrap();
    assert_eq!(hits(&game, 1), vec![(Some(charmander()), 220)]);

    // Bombirdier JTG 101 Drop Shot (index 1): all 3 Energy go, then 120 on the chosen Pokémon.
    let bench = vec![mon(charmander())];
    let types = [Darkness, Darkness, Water];
    let mut game = go(duel(print("JTG", "101"), &types, bench), 1);
    assert_eq!(logged(&game, EventKind::Discard).len(), 3);
    assert!(attached(&game).is_empty());
    game.step(&theirs(Slot::Active)).unwrap();
    assert_eq!(hits(&game, 1), vec![(Some(dragapult()), 120)]);

    // Mega Charizard Y ex ASC 294 Explosion Y: 3 chosen discards, then 280; one Fire stays.
    let fire = energy(Fire);
    let bench = vec![mon(charmander())];
    let mut game = go(duel(print("ASC", "294"), &[Fire; 4], bench), 0);
    for _ in 0..3 {
        assert_eq!(game.legal_actions(), vec![Action::ChooseCard(fire)]);
        discard(&mut game, fire);
    }
    assert_eq!(attached(&game), vec![fire]);
    assert_eq!(logged(&game, EventKind::Discard).len(), 3);
    game.step(&theirs(Slot::Active)).unwrap();
    assert_eq!(hits(&game, 1), vec![(Some(dragapult()), 280)]);

    // Greninja ex TWM 214 Mirage Barrage (index 1): 2 discarded, then two different targets.
    let bench = vec![mon(kangaskhan())];
    let mut game = go(duel(print("TWM", "214"), &[Water; 3], bench), 1);
    discard(&mut game, water());
    discard(&mut game, water());
    assert_eq!(attached(&game).len(), 1);
    assert_eq!(
        game.legal_actions(),
        vec![theirs(Slot::Active), theirs(Slot::Bench(0))]
    );
    game.step(&theirs(Slot::Bench(0))).unwrap();
    assert_eq!(game.legal_actions(), vec![theirs(Slot::Active)]);
    game.step(&theirs(Slot::Active)).unwrap();
    assert_eq!(
        hits(&game, 1),
        vec![(Some(kangaskhan()), 120), (Some(dragapult()), 120)]
    );

    // N's Darmanitan JTG 27 Flamebody Cannon (index 1): 90 to the Active, all Energy go, then
    // 90 to 1 Benched Pokémon (the Active is not offered).
    let bench = vec![mon(kangaskhan())];
    let mut game = go(duel(print("JTG", "27"), &[Fire, Fire, Water], bench), 1);
    assert_eq!(hits(&game, 1), vec![(Some(dragapult()), 90)]);
    assert!(attached(&game).is_empty());
    assert_eq!(logged(&game, EventKind::Discard).len(), 3);
    assert_eq!(game.legal_actions(), vec![theirs(Slot::Bench(0))]);
    game.step(&theirs(Slot::Bench(0))).unwrap();
    assert_eq!(
        hits(&game, 1),
        vec![(Some(dragapult()), 90), (Some(kangaskhan()), 90)]
    );

    // Pikachu 30C 51 Lightning Crash ("Discard all % Energy", any Pokémon): the 3 Lightning
    // go, the Water stays, then 90 to the chosen one.
    let bench = vec![mon(kangaskhan())];
    let types = [Lightning, Lightning, Lightning, Water];
    let mut game = go(duel(print("30C", "51"), &types, bench), 0);
    assert_eq!(attached(&game), vec![water()]);
    assert_eq!(logged(&game, EventKind::Discard).len(), 3);
    assert_eq!(
        game.legal_actions(),
        vec![theirs(Slot::Active), theirs(Slot::Bench(0))]
    );
    game.step(&theirs(Slot::Active)).unwrap();
    assert_eq!(hits(&game, 1), vec![(Some(dragapult()), 90)]);

    // Armarouge SSP 34 Crimson Blaster (index 1, "Discard all % Energy", Bench only): the 2 Fire
    // go, the Water stays.
    let bench = vec![mon(kangaskhan())];
    let mut game = go(duel(print("SSP", "34"), &[Fire, Fire, Water], bench), 1);
    assert_eq!(attached(&game), vec![water()]);
    assert_eq!(logged(&game, EventKind::Discard).len(), 2);
    assert_eq!(game.legal_actions(), vec![theirs(Slot::Bench(0))]);
    game.step(&theirs(Slot::Bench(0))).unwrap();
    assert_eq!(hits(&game, 1), vec![(Some(kangaskhan()), 180)]);
    // An empty Bench: no decision, no damage.
    let game = go(duel(print("SSP", "34"), &[Fire, Fire, Water], vec![]), 1);
    assert_eq!(attached(&game), vec![water()]);
    assert!(hits(&game, 1).is_empty());
    assert_eq!(game.state.turn, 4);

    // Blaziken DRI 192 Inferno Kick Flurry (index 1): 120 to the Active, 2 discarded, 120 more.
    let bench = vec![mon(kangaskhan())];
    let mut game = go(duel(print("DRI", "192"), &[Fire; 3], bench), 1);
    assert_eq!(hits(&game, 1), vec![(Some(dragapult()), 120)]);
    discard(&mut game, fire);
    discard(&mut game, fire);
    assert_eq!(game.legal_actions(), vec![theirs(Slot::Bench(0))]);
    game.step(&theirs(Slot::Bench(0))).unwrap();
    assert_eq!(
        hits(&game, 1),
        vec![(Some(dragapult()), 120), (Some(kangaskhan()), 120)]
    );
    assert_eq!(attached(&game), vec![fire]);
}

#[test]
fn bench_snipes_and_deck_condition() {
    // Turtonator TEF 35 Spit-Out Shot: only their Bench, nothing on the Active.
    let bench = vec![mon(charmander())];
    let mut game = go(duel(print("TEF", "35"), &[Fire, Fire], bench), 0);
    assert_eq!(game.legal_actions(), vec![theirs(Slot::Bench(0))]);
    game.step(&theirs(Slot::Bench(0))).unwrap();
    assert_eq!(hits(&game, 1), vec![(Some(charmander()), 40)]);
    // Lopunny MEG 108 Dashing Kick: 50.
    let bench = vec![mon(kangaskhan())];
    let mut game = go(duel(print("MEG", "108"), &[Water], bench), 0);
    game.step(&theirs(Slot::Bench(0))).unwrap();
    assert_eq!(hits(&game, 1), vec![(Some(kangaskhan()), 50)]);

    // Wo-Chien SSP 15 Hazardous Greed: with 3 cards in the deck, 2 Benched Pokémon take 120.
    let bench = vec![mon(kangaskhan()), mon(kangaskhan())];
    let mut s = duel(print("SSP", "15"), &[Grass, Water], bench);
    s.players[0].deck = vec![water(); 3];
    let mut game = go(s.clone(), 0);
    assert_eq!(hits(&game, 1), vec![(Some(dragapult()), 20)]);
    game.step(&theirs(Slot::Bench(0))).unwrap();
    game.step(&theirs(Slot::Bench(1))).unwrap();
    let all = vec![
        (Some(dragapult()), 20),
        (Some(kangaskhan()), 120),
        (Some(kangaskhan()), 120),
    ];
    assert_eq!(hits(&game, 1), all);
    // 4 cards: only the printed 20, no decision.
    s.players[0].deck = vec![water(); 4];
    let game = go(s, 0);
    assert_eq!(hits(&game, 1), vec![(Some(dragapult()), 20)]);
    assert_eq!(game.state.turn, 4);
}

#[test]
fn snipes_per_attached_energy() {
    // Raging Bolt SCR 111 Thunderburst Storm [L, F, F]: 30 per Energy = 90 to the chosen one.
    let bench = vec![mon(kangaskhan())];
    let types = [Lightning, Fighting, Fighting];
    let mut game = go(duel(print("SCR", "111"), &types, bench.clone()), 0);
    assert_eq!(
        game.legal_actions(),
        vec![theirs(Slot::Active), theirs(Slot::Bench(0))]
    );
    game.step(&theirs(Slot::Bench(0))).unwrap();
    assert_eq!(hits(&game, 1), vec![(Some(kangaskhan()), 90)]);
    // Seaking PBL 14 Hydro Jet [W, W, F]: 30 per Water Energy = 60.
    let types = [Water, Water, Fighting];
    let mut game = go(duel(print("PBL", "14"), &types, bench.clone()), 0);
    game.step(&theirs(Slot::Active)).unwrap();
    assert_eq!(hits(&game, 1), vec![(Some(dragapult()), 60)]);
    // No Water Energy: no decision, no Damage event.
    let game = go(duel(print("PBL", "14"), &[Fighting; 3], bench), 0);
    assert!(logged(&game, EventKind::Damage).is_empty());
    assert_eq!(game.state.turn, 4);
}

#[test]
fn snipes_that_ignore_weakness_and_effects() {
    let toxicroak = print("SFA", "24");
    let cetitan = print("SSP", "54");
    // Iron Crown ex PRE 158 Twin Shotels: Toxicroak (weak to Psychic) takes 50, Benched Cetitan
    // (takes 30 less) 50.
    let types = [Psychic, Water, Water];
    let mut s = duel(print("PRE", "158"), &types, vec![mon(cetitan)]);
    s.players[1].active = Some(mon(toxicroak));
    let mut game = go(s, 0);
    game.step(&theirs(Slot::Active)).unwrap();
    game.step(&theirs(Slot::Bench(0))).unwrap();
    assert_eq!(
        hits(&game, 1),
        vec![(Some(toxicroak), 50), (Some(cetitan), 50)]
    );

    // Sigilyph WHT 121 Telekinesis (index 1): only Weakness and Resistance are ignored.
    let mut s = duel(print("WHT", "121"), &types, vec![]);
    s.players[1].active = Some(mon(toxicroak));
    let mut game = go(s, 1);
    game.step(&theirs(Slot::Active)).unwrap();
    assert_eq!(hits(&game, 1), vec![(Some(toxicroak), 70)]);
    let mut s = duel(print("WHT", "121"), &types, vec![]);
    s.players[1].active = Some(mon(cetitan));
    let mut game = go(s, 1);
    game.step(&theirs(Slot::Active)).unwrap();
    assert_eq!(hits(&game, 1), vec![(Some(cetitan), 40)]);
}

#[test]
fn stealthy_slash_damages_by_the_counters_on_the_chosen_pokemon() {
    // Greninja ex 30C 21: 30 for each damage counter on 1 of their Pokémon; no Weakness for the Bench.
    // (A Benched Tera Pokémon such as Dragapult ex takes no damage from attacks.)
    let mut hurt = mon(kangaskhan());
    hurt.damage = 40;
    let mut s = duel(print("30C", "21"), &[Water], vec![hurt, mon(kangaskhan())]);
    s.players[1].active.as_mut().unwrap().damage = 20;
    let mut game = go(s.clone(), 0);
    assert_eq!(
        game.legal_actions(),
        vec![
            theirs(Slot::Active),
            theirs(Slot::Bench(0)),
            theirs(Slot::Bench(1))
        ]
    );
    game.step(&theirs(Slot::Bench(0))).unwrap();
    assert_eq!(damage_on(&game, 1, Slot::Bench(0)), 160);
    assert_eq!(damage_on(&game, 1, Slot::Active), 20);
    let mut game = go(s, 0);
    game.step(&theirs(Slot::Active)).unwrap();
    assert_eq!(damage_on(&game, 1, Slot::Active), 80);
}

#[test]
fn tar_cannon_needs_ten_basic_fighting_energy_in_the_discard_pile() {
    // Coalossal ASC 120 Tar Cannon: 140 to 1 chosen Pokémon (a Benched one takes no Weakness), but
    // only with 10 or more Basic Fighting Energy cards in my discard pile.
    let bench = vec![mon(charmander())];
    let mut s = duel(print("ASC", "120"), &[Fighting], bench);
    s.players[0].discard = vec![energy(Fighting); 10];
    let mut game = go(s.clone(), 0);
    assert_eq!(
        game.legal_actions(),
        vec![theirs(Slot::Active), theirs(Slot::Bench(0))]
    );
    game.step(&theirs(Slot::Bench(0))).unwrap();
    assert_eq!(hits(&game, 1), vec![(Some(charmander()), 140)]);
    assert_eq!(game.state.players[0].discard.len(), 10);
    // The Active takes 140 too.
    let mut game = go(s.clone(), 0);
    game.step(&theirs(Slot::Active)).unwrap();
    assert_eq!(hits(&game, 1), vec![(Some(dragapult()), 140)]);
    // 9 of them, or 10 cards where one is not a Basic Fighting Energy: nothing happens.
    s.players[0].discard[0] = energy(Water);
    let game = go(s.clone(), 0);
    assert!(hits(&game, 1).is_empty());
    assert!(
        game.legal_actions()
            .iter()
            .all(|a| *a != theirs(Slot::Active))
    );
    assert_eq!(game.state.turn, 4);
    s.players[0].discard = vec![energy(Fighting); 9];
    let game = go(s, 0);
    assert!(hits(&game, 1).is_empty());
    assert_eq!(game.state.turn, 4);
}

#[test]
fn sonic_peridot_hits_each_pokemon_ex_and_ignores_weakness() {
    // Flygon ex SSP 106 attack 2 (Fighting): 100 to each of their Pokémon ex, even a Benched
    // one, and Mega Kangaskhan ex's Fighting Weakness doesn't count. Charmander is no ex.
    let flygon = print("SSP", "106");
    let attacker = || with_energy(flygon, &[Water, Fighting, Metal]);
    let mut s = setup(attacker(), mon(kangaskhan()));
    s.players[1].bench = vec![mon(fezandipiti()), mon(charmander()), mon(latias())];
    let game = go(s.clone(), 1);
    assert_eq!(
        hits(&game, 1),
        vec![
            (Some(kangaskhan()), 100),
            (Some(fezandipiti()), 100),
            (Some(latias()), 100)
        ]
    );
    // An Active that is no ex takes nothing; the Benched ex still does.
    s.players[1].active = Some(mon(charmander()));
    let game = go(s.clone(), 1);
    assert_eq!(
        hits(&game, 1),
        vec![(Some(fezandipiti()), 100), (Some(latias()), 100)]
    );
    // No Pokémon ex at all: nothing happens.
    s.players[1].bench = vec![mon(froakie())];
    let game = go(s, 1);
    assert!(hits(&game, 1).is_empty());
    assert_eq!(game.state.turn, 4);
}

#[test]
fn severe_squall_hits_each_pokemon_ex_and_ignores_weakness() {
    // Vaporeon ex PRE 23 attack 1 [W, C]: 60 to each of their Pokémon ex. Gouging Fire ex
    // (PR-SV 144) is weak to Water, but the damage ignores Weakness. Charmander is no ex.
    let vaporeon = print("PRE", "23");
    let gouging_fire = print("PR-SV", "144");
    let mut s = setup(with_energy(vaporeon, &[Water, Water]), mon(gouging_fire));
    s.players[1].bench = vec![mon(fezandipiti()), mon(charmander()), mon(latias())];
    let game = go(s.clone(), 0);
    assert_eq!(
        hits(&game, 1),
        vec![
            (Some(gouging_fire), 60),
            (Some(fezandipiti()), 60),
            (Some(latias()), 60)
        ]
    );
    // No Pokémon ex at all: nothing happens.
    s.players[1].active = Some(mon(charmander()));
    s.players[1].bench = vec![mon(froakie())];
    let game = go(s, 0);
    assert!(hits(&game, 1).is_empty());
    assert_eq!(game.state.turn, 4);
}

#[test]
fn dual_tail_pays_two_energy_then_hits_two_pokemon() {
    // Ambipom PFL 79 Dual Tail (index 1): 2 chosen Energy go, then 60 to each of 2 Pokémon.
    let bench = vec![mon(kangaskhan())];
    let mut game = go(duel(print("PFL", "79"), &[Fire, Water, Water], bench), 1);
    discard(&mut game, water());
    discard(&mut game, water());
    assert_eq!(attached(&game), vec![energy(Fire)]);
    assert_eq!(logged(&game, EventKind::Discard).len(), 2);
    assert_eq!(
        game.legal_actions(),
        vec![theirs(Slot::Active), theirs(Slot::Bench(0))]
    );
    game.step(&theirs(Slot::Bench(0))).unwrap();
    // A different Pokémon each time; the Benched one takes no Weakness.
    assert_eq!(game.legal_actions(), vec![theirs(Slot::Active)]);
    game.step(&theirs(Slot::Active)).unwrap();
    assert_eq!(
        hits(&game, 1),
        vec![(Some(kangaskhan()), 60), (Some(dragapult()), 60)]
    );
    assert_eq!(game.state.turn, 4);

    // Only their Active in play: it is the one target.
    let mut game = go(duel(print("PFL", "79"), &[Fire, Water, Water], vec![]), 1);
    discard(&mut game, water());
    discard(&mut game, water());
    assert_eq!(attached(&game).len(), 1);
    assert_eq!(game.legal_actions(), vec![theirs(Slot::Active)]);
    game.step(&theirs(Slot::Active)).unwrap();
    assert_eq!(hits(&game, 1), vec![(Some(dragapult()), 60)]);
}

#[test]
fn tricolor_pump_does_60_to_one_pokemon_for_each_energy_discarded_from_my_hand() {
    // Wugtrio ex TEF 60 Tricolor Pump ([W], 0 printed).
    let (water, fire, spiky) = (energy(Water), energy(Fire), print("JTG", "159"));
    let mut s = duel(print("TEF", "60"), &[Water], vec![mon(charmander())]);
    s.players[0].hand = vec![water, fire, spiky, charmander()];
    let mut game = go(s.clone(), 0);
    // Any Energy card of the hand, and `Done`; no damage yet.
    assert_eq!(options(&game), (sorted(vec![water, fire, spiky]), true));
    discard(&mut game, water);
    discard(&mut game, fire);
    game.step(&Action::Done).unwrap();
    assert_eq!(game.state.players[0].discard, vec![water, fire]);
    assert_eq!(
        game.legal_actions(),
        vec![theirs(Slot::Active), theirs(Slot::Bench(0))]
    );
    // 2 cards: 120 to a chosen Benched Pokémon, no Weakness (Charmander is weak to Water).
    game.step(&theirs(Slot::Bench(0))).unwrap();
    assert_eq!(hits(&game, 1), vec![(Some(charmander()), 120)]);
    assert_eq!(game.state.turn, 4);
    // 3 cards reach the limit at once; the Active takes 180.
    let mut game = go(s.clone(), 0);
    for c in [water, fire, spiky] {
        discard(&mut game, c);
    }
    game.step(&theirs(Slot::Active)).unwrap();
    assert_eq!(hits(&game, 1), vec![(Some(dragapult()), 180)]);
    // `Done` at once: nothing is discarded and nobody is asked or hit.
    let mut game = go(s.clone(), 0);
    game.step(&Action::Done).unwrap();
    assert!(hits(&game, 1).is_empty());
    assert_eq!(game.state.players[0].hand.len(), 4);
    assert_eq!(game.state.turn, 4);
    // No Energy card in the hand: nothing is asked.
    s.players[0].hand = vec![charmander()];
    let game = go(s, 0);
    assert!(hits(&game, 1).is_empty());
    assert_eq!(game.state.turn, 4);
}
