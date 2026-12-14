//! Bonuses and "does nothing" conditions on the opponent's Active Pokémon (attack templates).

use crate::common::*;
use pkm_engine::actions::Action;
use pkm_engine::cards::EnergyType::{
    Darkness, Fighting, Fire, Grass, Lightning, Metal, Psychic, Water,
};
use pkm_engine::cards::{CardId, EnergyType, all_cards};
use pkm_engine::game::Game;
use pkm_engine::state::{EventKind, InPlay, Rotation, Slot, State};
use pkm_engine::testing::{energy, in_play};
use pkm_engine::testing::{logged, print};

/// The attacker (with `types` attached) against `defender`.
fn vs(card: CardId, types: &[EnergyType], defender: InPlay) -> State {
    setup(with_energy(card, types), defender)
}

/// The attacker against Mega Kangaskhan ex.
fn duel(card: CardId, types: &[EnergyType]) -> State {
    vs(card, types, with_energy(kangaskhan(), &[]))
}

fn attack(s: &State, index: u8) -> Game {
    let mut game = Game::from_state(s.clone(), 1);
    game.step(&Action::Attack(index)).unwrap();
    game
}

/// Damage player 1's Active took from attack `index` (`None`: no Damage event on player 1).
fn hit(s: &State, index: u8) -> Option<i16> {
    let game = attack(s, index);
    hits(&game, 1).first().map(|d| d.1)
}

/// Boss's Orders: a Supporter that no bonus here counts.
fn boss() -> CardId {
    print("MEG", "114")
}

fn mon(card: CardId) -> InPlay {
    InPlay::new(card, 0)
}

fn dragapult_ex() -> InPlay {
    mon(dragapult())
}

fn swanna() -> InPlay {
    mon(print("TWM", "140"))
}

#[test]
fn bonus_against_ex_evolution_stage_and_type() {
    // Koraidon SCR 90 Resolute Fang (50+70 vs ex).
    let koraidon = print("SCR", "90");
    assert_eq!(
        hit(&vs(koraidon, &[Fighting; 2], dragapult_ex()), 0),
        Some(120)
    );
    assert_eq!(
        hit(&vs(koraidon, &[Fighting; 2], mon(charmander())), 0),
        Some(50)
    );
    // Chien-Pao POR 54 Rising Blade (80+80).
    let chien_pao = print("POR", "54");
    let cost = [Darkness, Darkness, Water];
    assert_eq!(hit(&vs(chien_pao, &cost, dragapult_ex()), 1), Some(160));
    // Iron Hands TEF 61 Superalloy Hands ("ex or V").
    let hands = print("TEF", "61");
    let cost = [Lightning, Lightning, Water];
    assert_eq!(hit(&vs(hands, &cost, dragapult_ex()), 1), Some(160));
    assert_eq!(hit(&vs(hands, &cost, mon(charmander())), 1), Some(80));
    // Toxicroak SFA 24 Clean Hit (90+90 Evolution).
    let toxicroak = print("SFA", "24");
    let cost = [Fighting, Water, Water];
    assert_eq!(hit(&vs(toxicroak, &cost, dragapult_ex()), 1), Some(180));
    assert_eq!(hit(&vs(toxicroak, &cost, mon(charmander())), 1), Some(90));
    // Tauros DRI 152 Clean Hit (50+50).
    let tauros = print("DRI", "152");
    assert_eq!(hit(&vs(tauros, &[Water; 2], dragapult_ex()), 1), Some(100));
    // Paldean Tauros SSP 18 Spirited Tackle (90+90 Stage 1).
    let paldean = print("SSP", "18");
    let cost = [Fire, Water, Water];
    assert_eq!(hit(&vs(paldean, &cost, swanna()), 1), Some(180));
    assert_eq!(hit(&vs(paldean, &cost, dragapult_ex()), 1), Some(90));
    // Regirock ex ASC 107 Giant Rock (140+140 Stage 2); Swanna resists Fighting.
    let rock = print("ASC", "107");
    let cost = [Fighting, Water, Water, Water];
    assert_eq!(hit(&vs(rock, &cost, dragapult_ex()), 1), Some(280));
    assert_eq!(hit(&vs(rock, &cost, swanna()), 1), Some(110));
    // Arcanine DRI 28 Punishing Fang (100+100 Darkness).
    let arcanine = print("DRI", "28");
    let cost = [Fire, Water, Water];
    let chien = mon(print("POR", "54"));
    assert_eq!(hit(&vs(arcanine, &cost, chien), 1), Some(200));
    assert_eq!(hit(&vs(arcanine, &cost, mon(charmander())), 1), Some(100));
    // Bronzor PBL 63 (Metal) against Bronzor PBL 63; TEF 170 (Psychic) against Latias ex.
    let metal = print("PBL", "63");
    let one = [EnergyType::Metal];
    assert_eq!(hit(&vs(metal, &one, mon(metal)), 0), Some(40));
    let psychic = print("TEF", "170");
    assert_eq!(hit(&vs(psychic, &[Psychic], mon(latias())), 0), Some(40));
    assert_eq!(
        hit(&vs(psychic, &[Psychic], mon(charmander())), 0),
        Some(10)
    );
    // Hearthflame Mask Ogerpon ex TWM 212 Dynamic Blaze: the bonus, then all Energy is discarded.
    let ogerpon = print("TWM", "212");
    let fire = [Fire; 3];
    let game = attack(&vs(ogerpon, &fire, dragapult_ex()), 1);
    assert_eq!(hits(&game, 1).first().map(|d| d.1), Some(280));
    assert_eq!(logged(&game, EventKind::Discard).len(), 3);
    assert!(
        game.state.players[0]
            .active
            .as_ref()
            .unwrap()
            .energy
            .is_empty()
    );
    let game = attack(&duel(ogerpon, &fire), 1);
    assert_eq!(hits(&game, 1).first().map(|d| d.1), Some(140));
    let kept = game.state.players[0].active.as_ref().unwrap().energy.len();
    assert_eq!(kept, 3);
    // The pool has no Pokémon V, so "ex or V" means ex.
    for c in all_cards().iter().filter(|c| c.legal) {
        assert!(!c.has_subtype("V"), "{}", c.name);
    }
}

#[test]
fn bonus_against_a_damaged_or_affected_active() {
    // Miraidon ex TEF 122 Repulsion Bolt (60+100): damage counters on their Active.
    let miraidon = print("TEF", "122");
    let mut s = duel(miraidon, &[Lightning, Psychic]);
    assert_eq!(hit(&s, 0), Some(60));
    s.players[1].active.as_mut().unwrap().damage = 10;
    assert_eq!(hit(&s, 0), Some(160));
    // Granbull PFL 38 Finishing Blow (90+90).
    let mut s = duel(print("PFL", "38"), &[Psychic, Psychic, Water]);
    s.players[1].active.as_mut().unwrap().damage = 10;
    assert_eq!(hit(&s, 1), Some(180));
    // Glimmora TWM 109 Venoshock (30+100) and Qwilfish CRI 52 Venoshock (30+50): Poisoned.
    let mut s = vs(print("TWM", "109"), &[Fighting], mon(charmander()));
    assert_eq!(hit(&s, 1), Some(30));
    s.players[1].active.as_mut().unwrap().poisoned = true;
    assert_eq!(hit(&s, 1), Some(130));
    let mut s = vs(print("CRI", "52"), &[Darkness], mon(charmander()));
    s.players[1].active.as_mut().unwrap().poisoned = true;
    assert_eq!(hit(&s, 0), Some(80));
    // Slugma TEF 28 (10+40) and Mega Camerupt ex MEG 156 (80+160): Burned.
    let mut s = duel(print("TEF", "28"), &[Fire]);
    s.players[1].active.as_mut().unwrap().burned = true;
    assert_eq!(hit(&s, 0), Some(50));
    let mut s = duel(print("MEG", "156"), &[Fire]);
    assert_eq!(hit(&s, 0), Some(80));
    s.players[1].active.as_mut().unwrap().burned = true;
    assert_eq!(hit(&s, 0), Some(240));
    // Tapu Lele SSP 92 Mental Crush (90+90): Confused, not Asleep.
    let cost = [Psychic, Water, Water];
    let mut s = duel(print("SSP", "92"), &cost);
    s.players[1].active.as_mut().unwrap().rotation = Some(Rotation::Confused);
    assert_eq!(hit(&s, 1), Some(180));
    s.players[1].active.as_mut().unwrap().rotation = Some(Rotation::Asleep);
    assert_eq!(hit(&s, 1), Some(90));
    // Walking Wake ex PRE 178 (120+120) and Amoonguss BLK 96 (30+120): any Special Condition.
    let mut s = duel(print("PRE", "178"), &[Grass, Water, Water]);
    s.players[1].active.as_mut().unwrap().rotation = Some(Rotation::Asleep);
    assert_eq!(hit(&s, 0), Some(240));
    let mut s = duel(print("BLK", "96"), &[Grass]);
    assert_eq!(hit(&s, 0), Some(30));
    s.players[1].active.as_mut().unwrap().poisoned = true;
    assert_eq!(hit(&s, 0), Some(150));
}

#[test]
fn attacks_that_do_nothing_unless_the_active_qualifies() {
    // Centiskorch TEF 37 Charring Breath (180): needs Burned; the attack is still used.
    let mut s = duel(print("TEF", "37"), &[Fire, Fire]);
    assert_eq!(hit(&s, 1), None);
    assert_eq!(attack(&s, 1).state.current, 1);
    s.players[1].active.as_mut().unwrap().burned = true;
    assert_eq!(hit(&s, 1), Some(180));
    // Malamar PBL 52 Brain Crush (130): needs Confused.
    let mut s = duel(print("PBL", "52"), &[Darkness]);
    assert_eq!(hit(&s, 1), None);
    s.players[1].active.as_mut().unwrap().rotation = Some(Rotation::Confused);
    assert_eq!(hit(&s, 1), Some(130));
    // Sawk WHT 130 Rising Chop (90): only against ex, and Weakness doesn't apply.
    let sawk = print("WHT", "130");
    assert_eq!(hit(&duel(sawk, &[Fighting]), 1), Some(90));
    assert_eq!(hit(&vs(sawk, &[Fighting], mon(charmander())), 1), None);
    // Basculin WHT 108 Bared Fangs (50): needs damage counters.
    let mut s = duel(print("WHT", "108"), &[EnergyType::Water]);
    assert_eq!(hit(&s, 1), None);
    s.players[1].active.as_mut().unwrap().damage = 10;
    assert_eq!(hit(&s, 1), Some(50));
}

#[test]
fn bonus_from_energy_compared_with_their_active() {
    let kanga = |n: usize| with_energy(kangaskhan(), &vec![Water; n]);
    // Flamigo ex SSP 160 Precise Beak (30+100): the same Energy count.
    let flamigo = print("SSP", "160");
    assert_eq!(hit(&vs(flamigo, &[Water; 2], kanga(2)), 0), Some(130));
    assert_eq!(hit(&vs(flamigo, &[Water; 2], kanga(1)), 0), Some(30));
    // Medicham DRI 100 (50+120) with 1 Energy.
    let medicham = print("DRI", "100");
    let one = with_energy(charmander(), &[Fire]);
    assert_eq!(hit(&vs(medicham, &[Fighting], one), 0), Some(170));
    let none = mon(charmander());
    assert_eq!(hit(&vs(medicham, &[Fighting], none), 0), Some(50));
    // Swalot SCR 92 Devouring Mouth (10+160) with 2 Energy: more than theirs.
    let swalot = print("SCR", "92");
    assert_eq!(hit(&vs(swalot, &[Darkness; 2], kanga(1)), 0), Some(170));
    assert_eq!(hit(&vs(swalot, &[Darkness; 2], kanga(2)), 0), Some(10));
}

/// `s` with `mons` on `player`'s Bench.
fn benched(mut s: State, player: usize, mons: Vec<InPlay>) -> State {
    s.players[player].bench = mons;
    s
}

/// `s` with `n` cards in `player`'s hand.
fn hand(mut s: State, player: usize, n: usize) -> State {
    s.players[player].hand = vec![water(); n];
    s
}

fn prizes(mut s: State, player: usize, n: usize) -> State {
    s.players[player].prizes = vec![water(); n];
    s
}

#[test]
fn bonus_from_my_board_and_hand() {
    // Absol SFA 30 Darkfall (20+50): Darkness Energy in play 3 (Active 1 + Bench 2); 2 → 20.
    let absol = print("SFA", "30");
    let on_bench = |n: usize| vec![with_energy(charmander(), &vec![Darkness; n])];
    let s = vs(absol, &[Darkness], mon(kangaskhan()));
    assert_eq!(hit(&benched(s.clone(), 0, on_bench(2)), 0), Some(70));
    assert_eq!(hit(&benched(s, 0, on_bench(1)), 0), Some(20));
    // Raikou MEG 48 Electro Fall (30+90): 4 Lightning in play.
    let s = duel(print("MEG", "48"), &[Lightning; 2]);
    let bench = vec![with_energy(charmander(), &[Lightning; 2])];
    assert_eq!(hit(&benched(s.clone(), 0, bench), 0), Some(120));
    assert_eq!(hit(&s, 0), Some(30));
    // Abomasnow DRI 60 Frozen Wood (index 1, 120+120): 2 or more Grass on it.
    let wood = print("DRI", "60");
    let five = [Water, Water, Water, Grass, Grass];
    assert_eq!(hit(&duel(wood, &five), 1), Some(240));
    assert_eq!(hit(&duel(wood, &five[..4]), 1), Some(120));
    // Reshiram 30C 14 Laser Flame (index 1): any Lightning; Zekrom 30C 56 ("attaches"): any Fire.
    let reshiram = print("30C", "14");
    assert_eq!(hit(&duel(reshiram, &[Fire, Fire, Lightning]), 1), Some(160));
    assert_eq!(hit(&duel(reshiram, &[Fire, Fire, Fire]), 1), Some(80));
    let zekrom = print("30C", "56");
    let cost = [Lightning, Lightning, Fire];
    assert_eq!(hit(&duel(zekrom, &cost), 1), Some(160));
    // Stoutland WHT 76 Special Fang (index 1): a Special Energy attached.
    let mist = print("TEF", "161");
    let stoutland = print("WHT", "76");
    let cost = [Water; 4];
    assert_eq!(hit(&duel(stoutland, &cost), 1), Some(100));
    let mut m = with_energy(stoutland, &cost[..3]);
    m.energy.push(mist);
    assert_eq!(hit(&setup(m, with_energy(kangaskhan(), &[])), 1), Some(200));
    // Mega Sharpedo ex PFL 61 (index 1) and Mega Gallade ex CRI 48: damage counters on this Pokémon.
    let sharpedo = print("PFL", "61");
    let mut s = duel(sharpedo, &[Darkness; 3]);
    assert_eq!(hit(&s, 1), Some(120));
    s.players[0].active.as_mut().unwrap().damage = 10;
    assert_eq!(hit(&s, 1), Some(270));
    let gallade = print("CRI", "48");
    let mut s = vs(gallade, &[Fighting], dragapult_ex());
    assert_eq!(hit(&s, 0), Some(200));
    s.players[0].active.as_mut().unwrap().damage = 10;
    assert_eq!(hit(&s, 0), Some(50));
    // Chandelure WHT 18 (50+100): 10 Basic Fire Energy in my discard pile; 9 → 50.
    let mut s = duel(print("WHT", "18"), &[Fire, Fire]);
    s.players[0].discard = vec![energy(Fire); 10];
    assert_eq!(hit(&s, 0), Some(150));
    s.players[0].discard.pop();
    assert_eq!(hit(&s, 0), Some(50));
    // Rabsca SSP 14 Counterturn (index 1): deck 3 → 240; deck 4 → 40.
    let mut s = duel(print("SSP", "14"), &[Grass, Psychic]);
    s.players[0].deck = vec![water(); 3];
    assert_eq!(hit(&s, 1), Some(240));
    s.players[0].deck.push(water());
    assert_eq!(hit(&s, 1), Some(40));
    // Slowbro PBL 30 All Out: empty hand → 210; 1 card → 50.
    let s = duel(print("PBL", "30"), &[Psychic]);
    assert_eq!(hit(&hand(s.clone(), 0, 0), 0), Some(210));
    assert_eq!(hit(&hand(s, 0, 1), 0), Some(50));
    // Great Tusk TEF 96 (index 1) vs Dragapult ex: a damaged Benched Pokémon of mine.
    let s = vs(print("TEF", "96"), &[Fighting; 3], dragapult_ex());
    let mut hurt = mon(charmander());
    hurt.damage = 10;
    assert_eq!(hit(&benched(s.clone(), 0, vec![hurt]), 1), Some(160));
    assert_eq!(hit(&benched(s, 0, vec![mon(charmander())]), 1), Some(80));
    // Dhelmise TEF 19 Steel Anchor (index 1): a Metal Pokémon on my Bench (Bronzor PBL 63).
    let s = duel(print("TEF", "19"), &[Grass; 3]);
    let bronzor = mon(print("PBL", "63"));
    assert_eq!(hit(&benched(s.clone(), 0, vec![bronzor]), 1), Some(160));
    assert_eq!(hit(&s, 1), Some(80));
    // Electivire TEF 54 (40+120): their Benched Froakie (Water).
    let s = duel(print("TEF", "54"), &[Lightning; 2]);
    let froakie_bench = benched(s.clone(), 1, vec![mon(froakie())]);
    assert_eq!(hit(&froakie_bench, 0), Some(160));
    assert_eq!(hit(&s, 0), Some(40));
    // Iron Crown SSP 132 (40+80): their Bench 3 → 120; 2 → 40.
    let s = duel(print("SSP", "132"), &[EnergyType::Metal; 2]);
    let three = vec![mon(froakie()); 3];
    assert_eq!(hit(&benched(s.clone(), 1, three), 0), Some(120));
    assert_eq!(hit(&benched(s, 1, vec![mon(froakie()); 2]), 0), Some(40));
    // Gothitelle WHT 43 Synchro Shot: hands 3 and 3 → 180; 3 and 4 → 90.
    let s = duel(print("WHT", "43"), &[Psychic, Psychic]);
    let s = hand(hand(s, 0, 3), 1, 3);
    assert_eq!(hit(&s, 0), Some(180));
    assert_eq!(hit(&hand(s, 1, 4), 0), Some(90));
}

#[test]
fn bonus_from_prize_counts() {
    // Gouging Fire PR-SV 151 Blazing Charge (index 1, 100+70): their prizes 4 → 170; 5 → 100.
    let s = duel(print("PR-SV", "151"), &[Fire, Fire, Fire]);
    assert_eq!(hit(&prizes(s.clone(), 1, 4), 1), Some(170));
    assert_eq!(hit(&prizes(s, 1, 5), 1), Some(100));
    // Zacian PFL 45 Limit Break (50+90): their prizes 3 → 140.
    let s = duel(print("PFL", "45"), &[Psychic; 2]);
    assert_eq!(hit(&prizes(s.clone(), 1, 3), 0), Some(140));
    assert_eq!(hit(&s, 0), Some(50));
    // Palafin PBL 22 Knuckle Justice (80+200): their prizes 1 → 280; 2 → 80.
    let s = duel(print("PBL", "22"), &[Water, Water]);
    assert_eq!(hit(&prizes(s.clone(), 1, 1), 0), Some(280));
    assert_eq!(hit(&prizes(s, 1, 2), 0), Some(80));
    // Steelix MEG 93 Welcoming Tail (40+200): my prizes 6 → 240; 5 → 40.
    let s = duel(print("MEG", "93"), &[EnergyType::Metal, EnergyType::Metal]);
    assert_eq!(hit(&s, 0), Some(240));
    assert_eq!(hit(&prizes(s, 0, 5), 0), Some(40));
    // Hawlucha TWM 107 Prize Count (50+90) vs Dragapult ex: mine 6, theirs 5 → 140; 6 and 6 → 50.
    let s = vs(print("TWM", "107"), &[Fighting; 2], dragapult_ex());
    assert_eq!(hit(&prizes(s.clone(), 1, 5), 0), Some(140));
    assert_eq!(hit(&s, 0), Some(50));
}

#[test]
fn attacks_that_do_nothing_without_their_condition() {
    // Fan Rotom SCR 118 Assault Landing 70: no Stadium → no Damage event; a Stadium → 70.
    let mut s = duel(print("SCR", "118"), &[Water]);
    assert_eq!(hit(&s, 0), None);
    assert_eq!(attack(&s, 0).state.current, 1);
    s.stadium = Some((print("PR-SV", "45"), 1));
    assert_eq!(hit(&s, 0), Some(70));
    // Alolan Dugtrio SSP 123 Trio-Cheehoo 120: hand 3 → 120; hand 2 → none.
    let s = duel(print("SSP", "123"), &[Fighting]);
    assert_eq!(hit(&hand(s.clone(), 0, 3), 0), Some(120));
    assert_eq!(hit(&hand(s, 0, 2), 0), None);
    // Medicham ASC 104 Seventh Kick vs Dragapult ex: hand 7 → 150; hand 8 → none.
    let s = vs(print("ASC", "104"), &[Fighting], dragapult_ex());
    assert_eq!(hit(&hand(s.clone(), 0, 7), 0), Some(150));
    assert_eq!(hit(&hand(s, 0, 8), 0), None);
    // Iron Boulder SCR 71 Adjusted Horn: hands 2 and 2 → 170; 2 and 3 → none.
    let s = duel(print("SCR", "71"), &[Psychic, Psychic]);
    let s = hand(hand(s, 0, 2), 1, 2);
    assert_eq!(hit(&s, 0), Some(170));
    assert_eq!(hit(&hand(s, 1, 3), 0), None);
    // Victini WHT 172 V-Force: Bench 5 → 120; Bench 4 → none.
    let s = duel(print("WHT", "172"), &[Fire; 2]);
    let five = vec![mon(froakie()); 5];
    assert_eq!(hit(&benched(s.clone(), 0, five), 0), Some(120));
    assert_eq!(hit(&benched(s, 0, vec![mon(froakie()); 4]), 0), None);
    // Solrock MEG 75 Cosmic Beam (Fighting) vs Kangaskhan ex: Lunatone MEG 74 on my Bench → 70
    // (no Weakness); none → none.
    let s = duel(print("MEG", "75"), &[Fighting]);
    let lunatone = mon(print("MEG", "74"));
    assert_eq!(hit(&benched(s.clone(), 0, vec![lunatone]), 0), Some(70));
    assert_eq!(hit(&s, 0), None);
    // Mesprit SSP 79 Guardian Burst (index 1): Uxie SSP 78 and Azelf SSP 80 → 160; only Uxie → none.
    let s = duel(print("SSP", "79"), &[Psychic, Psychic]);
    let (uxie, azelf) = (mon(print("SSP", "78")), mon(print("SSP", "80")));
    assert_eq!(
        hit(&benched(s.clone(), 0, vec![uxie.clone(), azelf]), 1),
        Some(160)
    );
    assert_eq!(hit(&benched(s, 0, vec![uxie]), 1), None);
    // Hop's Cramorant JTG 138 Fickle Spitting: their prizes 3 or 4 → 120.
    let s = duel(print("JTG", "138"), &[Water]);
    for (left, expected) in [(3, Some(120)), (4, Some(120)), (2, None), (5, None)] {
        assert_eq!(hit(&prizes(s.clone(), 1, left), 0), expected, "{left}");
    }
    // Exactly one legal card name starts with each of these prefixes.
    for prefix in ["Lunatone", "Uxie", "Azelf"] {
        let mut names: Vec<&str> = all_cards()
            .iter()
            .filter(|c| c.legal && c.name.starts_with(prefix))
            .map(|c| c.name.as_str())
            .collect();
        names.dedup();
        assert_eq!(names.len(), 1, "{prefix}");
    }
}

fn gladion() -> CardId {
    print("PBL", "77")
}

fn premium_power_pro() -> CardId {
    print("MEG", "124")
}

#[test]
fn gladion_final_battle_boosts_non_rule_box() {
    let game_with = |attacker: InPlay, defender: InPlay, hand: Vec<CardId>| {
        let mut s = setup(attacker, defender);
        s.players[0].hand = hand;
        Game::from_state(s, 1)
    };
    let claws = || with_energy(charmander(), &[Fire, Fire]);
    // Playable only as the last card of the hand.
    let two = game_with(claws(), mon(dragapult()), vec![gladion(), water()]);
    assert!(!can_play(&two, gladion()));
    let mut game = game_with(claws(), mon(dragapult()), vec![gladion()]);
    assert!(can_play(&game, gladion()));
    // Charmander has no Rule Box: 30 + 80.
    game.step(&Action::PlayTrainer(gladion())).unwrap();
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(hits(&game, 1), vec![(Some(dragapult()), 110)]);
    // The next turn of the owner has no bonus.
    game.step(&Action::EndTurn).unwrap();
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(hits(&game, 1).last(), Some(&(Some(dragapult()), 30)));
    // Dragapult ex has a Rule Box: 70.
    let attacker = with_energy(dragapult(), &[Water]);
    let mut game = game_with(attacker, mon(kangaskhan()), vec![gladion()]);
    game.step(&Action::PlayTrainer(gladion())).unwrap();
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(hits(&game, 1), vec![(Some(kangaskhan()), 70)]);
}

#[test]
fn premium_power_pro_boosts_fighting() {
    // Annihilape DRI 92 Impact Blow (160, Fighting) and Froakie SCR 39 Rain Splash (20, Water).
    let ape = with_energy(print("DRI", "92"), &[Fighting, Fighting]);
    let splash = with_energy(froakie(), &[Water, Water]);
    let boosted = |attacker: &InPlay, defender: CardId, copies: usize| {
        let mut s = setup(attacker.clone(), mon(defender));
        s.players[0].hand = vec![premium_power_pro(); copies];
        let mut game = Game::from_state(s, 1);
        for _ in 0..copies {
            game.step(&Action::PlayTrainer(premium_power_pro()))
                .unwrap();
        }
        game.step(&Action::Attack(0)).unwrap();
        hits(&game, 1)[0].1
    };
    assert_eq!(boosted(&ape, dragapult(), 1), 190);
    // Two cards add up.
    assert_eq!(boosted(&ape, dragapult(), 2), 220);
    // Weakness doubles the boosted damage: Mega Kangaskhan ex is weak to Fighting.
    assert_eq!(boosted(&ape, kangaskhan(), 0), 320);
    assert_eq!(boosted(&ape, kangaskhan(), 2), 440);
    // A Water Pokémon gets nothing.
    assert_eq!(boosted(&splash, dragapult(), 2), 20);
}

/// Mega Lopunny ex PFL 84: Gale Thrust (Colorless) does 60, +170 if it moved to the Active Spot this turn.
fn mega_lopunny() -> InPlay {
    with_energy(print("PFL", "84"), &[EnergyType::Water])
}

/// Turn 3: Charmander (1 Water) is Active, Mega Lopunny ex is on the Bench, Kangaskhan defends.
fn lopunny_on_bench() -> State {
    let mut s = setup(
        with_energy(charmander(), &[EnergyType::Water]),
        mon(kangaskhan()),
    );
    s.players[0].bench.push(mega_lopunny());
    s
}

/// Damage the opponent of the current player takes from attack 0.
fn gale_thrust_after(game: &mut Game) -> Option<i16> {
    let victim = 1 - game.state.current as u8;
    game.step(&Action::Attack(0)).unwrap();
    hits(game, victim).last().map(|d| d.1)
}

#[test]
fn gale_thrust_needs_a_move_to_active() {
    // Active since the start of the turn: no bonus.
    let s = setup(mega_lopunny(), mon(kangaskhan()));
    assert_eq!(hit(&s, 0), Some(60));

    // Retreat: +170.
    let mut game = Game::from_state(lopunny_on_bench(), 1);
    game.step(&Action::Retreat { to: 0 }).unwrap();
    assert_eq!(gale_thrust_after(&mut game), Some(230));

    // Switch (a Trainer): +170.
    let switch = print("SVI", "194");
    let mut s = lopunny_on_bench();
    s.players[0].hand = vec![switch];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::PlayTrainer(switch)).unwrap();
    game.step(&mine(Slot::Bench(0))).unwrap();
    assert_eq!(gale_thrust_after(&mut game), Some(230));

    // Promoted during the opponent's turn: on its own next turn it was not moved "this turn".
    let mut s = setup(
        with_energy(dragapult(), &[EnergyType::Water]),
        mon(froakie()),
    );
    s.players[1].bench.push(mega_lopunny());
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(0)).unwrap();
    game.step(&mine(Slot::Bench(0))).unwrap();
    assert_eq!(game.state.current, 1);
    assert_eq!(gale_thrust_after(&mut game), Some(60));
}

/// Dusknoir (Active) Knocks itself Out in my turn; the Mega Lopunny ex I promote then moved to
/// the Active Spot this turn.
#[test]
fn gale_thrust_after_own_turn_promotion() {
    let mut s = setup(mon(print("SFA", "20")), mon(kangaskhan()));
    s.players[0].bench.push(mega_lopunny());
    let mut game = Game::from_state(s, 1);
    game.step(&Action::UseAbility {
        slot: Slot::Active,
        index: 0,
    })
    .unwrap();
    game.step(&theirs(Slot::Active)).unwrap();
    game.step(&mine(Slot::Bench(0))).unwrap();
    assert_eq!(game.state.current, 0);
    assert_eq!(gale_thrust_after(&mut game), Some(230));
}

/// Buneary retreats in, then evolves into Mega Lopunny ex: the move was Buneary's, so Gale Thrust
/// gets no bonus (https://compendium.pokegym.net/ruling/2265/).
#[test]
fn gale_thrust_not_after_evolving() {
    let lopunny = print("PFL", "84");
    let mut s = setup(
        with_energy(charmander(), &[EnergyType::Water]),
        mon(kangaskhan()),
    );
    s.players[0]
        .bench
        .push(with_energy(print("PFL", "83"), &[EnergyType::Water]));
    s.players[0].hand = vec![lopunny];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Retreat { to: 0 }).unwrap();
    game.step(&Action::Evolve {
        card: lopunny,
        target: Slot::Active,
    })
    .unwrap();
    assert_eq!(gale_thrust_after(&mut game), Some(60));
}

#[test]
fn love_resonance_bonus_on_shared_type() {
    // Enamorus TWM 93 Love Resonance: 80, +120 when any of my Pokémon shares a type with any of theirs.
    let enamorus = || with_energy(print("TWM", "93"), &[Psychic, Water, Water]);
    // Psychic against Colorless: nothing shared.
    let s = setup(enamorus(), mon(kangaskhan()));
    assert_eq!(hit(&s, 1), Some(80));
    // My Fire Bench against their Fire Bench: shared.
    let mut s = setup(enamorus(), mon(kangaskhan()));
    s.players[0].bench.push(mon(charmander()));
    s.players[1].bench.push(mon(charmander()));
    assert_eq!(hit(&s, 1), Some(200));
    // Their Psychic Pokémon against my Psychic Active: shared.
    let mut s = setup(enamorus(), mon(kangaskhan()));
    s.players[1].bench.push(mon(latias()));
    assert_eq!(hit(&s, 1), Some(200));
}

#[test]
fn whirling_envy_ignores_only_weakness() {
    // Chi-Yu PBL 59 Whirling Envy (index 0, [D]): 20, +90 with 2 or more damage counters on it,
    // and Weakness doesn't apply (Resistance does). Alakazam TWM 82 is weak to Darkness.
    let alakazam = print("TWM", "82");
    let dealt = |damage: u16, defender: InPlay| {
        let mut chi_yu = with_energy(print("PBL", "59"), &[Darkness]);
        chi_yu.damage = damage;
        hit(&setup(chi_yu, defender), 0)
    };
    assert_eq!(dealt(0, mon(alakazam)), Some(20));
    assert_eq!(dealt(10, mon(alakazam)), Some(20));
    assert_eq!(dealt(20, mon(alakazam)), Some(110));
    assert_eq!(dealt(60, mon(alakazam)), Some(110));
    // Other Pokémon are hit the same way.
    assert_eq!(dealt(20, mon(charmander())), Some(110));
}

#[test]
fn coordinated_strike_needs_illumise_on_the_bench() {
    // Volbeat TWM 9 Coordinated Strike (index 1, [C, C]): 20, +60 if Illumise is on your Bench.
    let illumise = print("TWM", "10");
    let mut s = duel(print("TWM", "9"), &[Grass, Grass]);
    assert_eq!(hit(&s, 1), Some(20));
    s.players[0].bench = vec![mon(charmander())];
    assert_eq!(hit(&s, 1), Some(20));
    s.players[0].bench.push(mon(illumise));
    assert_eq!(hit(&s, 1), Some(80));
    // Not when Illumise is the Active Pokémon.
    let mut s = duel(illumise, &[Grass, Grass]);
    s.players[0].bench = vec![mon(print("TWM", "9"))];
    assert_ne!(hit(&s, 1), Some(80));
}

#[test]
fn legendary_stadium_bonus_and_bench_hit() {
    let pyroduct = (print("DLR", "94"), print("DLR", "95"));
    let gravity_mountain = print("SSP", "177");
    // Groudon DLR 53 Brutal Lands (index 1): 100, +170 with a Stadium that has "Legendary" in its name.
    let groudon = || duel_dragapult(print("DLR", "53"), &[Fighting; 3]);
    let mut s = groudon();
    assert_eq!(hit(&s, 1), Some(100));
    // Either player's Stadium, either half of the card.
    s.stadium = Some((pyroduct.0, 0));
    assert_eq!(hit(&s, 1), Some(270));
    s.stadium = Some((pyroduct.0, 1));
    assert_eq!(hit(&s, 1), Some(270));
    s.stadium = Some((pyroduct.1, 1));
    assert_eq!(hit(&s, 1), Some(270));
    // Another Stadium: no bonus.
    s.stadium = Some((gravity_mountain, 0));
    assert_eq!(hit(&s, 1), Some(100));

    // Kyogre DLR 26 Brutal Whirlpool (index 1): 100, and 50 to each of their Benched Pokémon only
    // with a Legendary Stadium (no Weakness: Charmander is weak to Water).
    let kyogre = || {
        let mut s = duel_dragapult(print("DLR", "26"), &[Water; 3]);
        s.players[1].bench = vec![mon(charmander()), mon(froakie())];
        s
    };
    let mut s = kyogre();
    s.stadium = Some((pyroduct.0, 1));
    let game = attack(&s, 1);
    assert_eq!(
        hits(&game, 1),
        vec![
            (Some(dragapult()), 100),
            (Some(charmander()), 50),
            (Some(froakie()), 50)
        ]
    );
    for stadium in [None, Some((gravity_mountain, 0))] {
        let mut s = kyogre();
        s.stadium = stadium;
        let game = attack(&s, 1);
        assert_eq!(hits(&game, 1), vec![(Some(dragapult()), 100)]);
        assert_eq!(game.state.players[1].bench[0].damage, 0);
    }
}

#[test]
fn huge_bite_base_thirty_on_damaged() {
    // Mega Mawile ex MEG 94 Huge Bite (index 1): 260, but 30 when the Active has damage counters.
    let mawile = || with_energy(print("MEG", "94"), &[Metal, Metal, Metal]);
    let mut hurt = mon(dragapult());
    hurt.damage = 10;
    assert_eq!(hit(&setup(mawile(), mon(dragapult())), 1), Some(260));
    assert_eq!(hit(&setup(mawile(), hurt), 1), Some(30));
    // Bonuses and Weakness work from 30: Sylveon ex SSP 86 is weak to Metal.
    let mut sylveon = mon(print("SSP", "86"));
    assert_eq!(hit(&setup(mawile(), sylveon.clone()), 1), Some(520));
    sylveon.damage = 10;
    assert_eq!(hit(&setup(mawile(), sylveon), 1), Some(60));
}

#[test]
fn cocky_claw_needs_stage_two_darkness_bench() {
    // Sableye PFL 59 Cocky Claw: 20, +70 with a Stage 2 Darkness Pokémon on my Bench.
    let kingambit = print("PR-SV", "113");
    let with_bench = |bench: Vec<InPlay>| {
        let mut s = duel_dragapult(print("PFL", "59"), &[Darkness]);
        s.players[0].bench = bench;
        hit(&s, 0)
    };
    assert_eq!(with_bench(vec![mon(kingambit)]), Some(90));
    assert_eq!(
        with_bench(vec![mon(charmander()), mon(kingambit)]),
        Some(90)
    );
    assert_eq!(with_bench(vec![]), Some(20));
    // A Stage 2 of another type, a Basic Darkness Pokémon and a Stage 1 Darkness one do not count.
    assert_eq!(with_bench(vec![mon(dragapult())]), Some(20));
    assert_eq!(with_bench(vec![mon(fezandipiti())]), Some(20));
    assert_eq!(with_bench(vec![mon(print("SFA", "29"))]), Some(90));
    assert_eq!(with_bench(vec![mon(print("SFA", "28"))]), Some(20));
}

#[test]
fn chain_crazed_poisoned_bonus() {
    // Okidogi ex SFA 36 Chain-Crazed (index 1): 130, +130 while Okidogi is Poisoned.
    let okidogi = |poisoned: bool| {
        let mut m = with_energy(print("SFA", "36"), &[Darkness, Darkness, Darkness]);
        m.poisoned = poisoned;
        setup(m, mon(dragapult()))
    };
    assert_eq!(hit(&okidogi(true), 1), Some(260));
    assert_eq!(hit(&okidogi(false), 1), Some(130));
    // Only Okidogi's own Poison counts, not the defender's.
    let mut s = okidogi(false);
    s.players[1].active.as_mut().unwrap().poisoned = true;
    assert_eq!(hit(&s, 1), Some(130));
}

/// The attacker (with `types` attached) against Dragapult ex, which has no Weakness.
fn duel_dragapult(card: CardId, types: &[EnergyType]) -> State {
    vs(card, types, mon(dragapult()))
}

/// Plays `potion` (heals the Active) and then attack `index` of the Active; the damage the
/// opponent took.
fn after_a_heal(mut s: State, index: u8) -> Option<i16> {
    let potion = print("TWM", "147");
    s.players[0].hand = vec![potion];
    s.players[0].active.as_mut().unwrap().damage = 30;
    let mut game = Game::from_state(s, 1);
    game.step(&Action::PlayTrainer(potion)).unwrap();
    game.step(&Action::Attack(index)).unwrap();
    hits(&game, 1).first().map(|d| d.1)
}

#[test]
fn healed_this_turn_template_adds_the_bonus() {
    // Vileplume PFL 3 Lively Flower (60 + 120) and Lurantis ex PBL 4 Lively Cutter (60 + 200).
    for (card, index, base, more) in [
        (print("PFL", "3"), 1, 60, 120),
        (print("PBL", "4"), 0, 60, 200),
    ] {
        let s = duel(card, &[Grass]);
        assert_eq!(after_a_heal(s.clone(), index), Some(base + more));
        // Damaged but not healed: no bonus.
        let mut hurt = s;
        hurt.players[0].active.as_mut().unwrap().damage = 30;
        assert_eq!(hit(&hurt, index), Some(base));
    }
}

/// Attack 0 of `card` (with `types`) after it retreated from the Bench into the Active Spot;
/// `None`: not moved, the Active Spot was its already.
fn after_a_move(card: CardId, types: &[EnergyType], moved: bool) -> Option<i16> {
    let mut s = setup(
        with_energy(charmander(), &[EnergyType::Water]),
        mon(kangaskhan()),
    );
    s.players[0].bench.push(with_energy(card, types));
    let mut game = Game::from_state(s, 1);
    if moved {
        game.step(&Action::Retreat { to: 0 }).unwrap();
    } else {
        let mut s = duel(card, types);
        s.players[0].bench.push(mon(charmander()));
        game = Game::from_state(s, 1);
    }
    game.step(&Action::Attack(0)).unwrap();
    hits(&game, 1).first().map(|d| d.1)
}

#[test]
fn moved_to_active_template_adds_the_bonus() {
    // Revavroom ex SFA 15 Accelerator Flash (20 + 120), Keldeo ex WHT 30 Gale Thrust (30 + 90) and
    // Rayquaza ASC 153 Breakthrough Assault (20 + 90).
    let cases = [
        (print("SFA", "15"), vec![EnergyType::Metal], 20, 120),
        (print("WHT", "30"), vec![Water, Water], 30, 90),
        (print("ASC", "153"), vec![Lightning, Lightning], 20, 90),
    ];
    for (card, types, base, more) in cases {
        assert_eq!(after_a_move(card, &types, true), Some(base + more));
        assert_eq!(after_a_move(card, &types, false), Some(base));
    }
}

#[test]
fn bite_together_needs_a_named_pokemon_on_the_bench() {
    // Durant WHT 70 Bite Together (20, +20 with a Durant on the Bench).
    let durant = print("WHT", "70");
    let mut s = duel(durant, &[Water]);
    assert_eq!(hit(&s, 0), Some(20));
    s.players[0].bench = vec![mon(charmander())];
    assert_eq!(hit(&s, 0), Some(20));
    s.players[0].bench.push(mon(durant));
    assert_eq!(hit(&s, 0), Some(40));
}

#[test]
fn hunting_pack_needs_a_named_pokemon_on_the_bench() {
    // Mightyena TWM 114 Hunting Pack (30, +90 with a Mightyena on the Bench).
    let mightyena = print("TWM", "114");
    let mut s = duel(mightyena, &[Darkness]);
    assert_eq!(hit(&s, 0), Some(30));
    s.players[0].bench = vec![mon(print("TWM", "113"))];
    assert_eq!(hit(&s, 0), Some(30));
    s.players[0].bench.push(mon(mightyena));
    assert_eq!(hit(&s, 0), Some(120));
}

#[test]
fn solar_coiling_needs_rosas_encouragement_in_the_discard() {
    // Serperior POR 6 Solar Coiling (100, +150 with Rosa's Encouragement POR 84 in my discard pile).
    let rosa = print("POR", "84");
    let mut s = duel(print("POR", "6"), &[Grass, Grass, Grass]);
    assert_eq!(hit(&s, 1), Some(100));
    s.players[1].discard = vec![rosa];
    assert_eq!(hit(&s, 1), Some(100)); // only mine counts
    s.players[0].hand = vec![rosa];
    assert_eq!(hit(&s, 1), Some(100)); // in the hand is not in the discard pile
    s.players[0].hand = Vec::new();
    s.players[0].discard = vec![charmander(), rosa];
    assert_eq!(hit(&s, 1), Some(250));
}

#[test]
fn rallying_horn_needs_an_ethans_pokemon_ko_by_attack() {
    // Ethan's Pinsir DRI 1 Rallying Horn (70, +100 when an Ethan's Pokémon (Cyndaquil DRI 32) was
    // Knocked Out by damage from an attack during the opponent's last turn).
    let cyndaquil = print("DRI", "32");
    let mut s = duel(print("DRI", "1"), &[Water; 3]);
    assert_eq!(hit(&s, 1), Some(70));
    s.ko_attack_cards_last[0] = vec![charmander()];
    assert_eq!(hit(&s, 1), Some(70));
    s.ko_attack_cards_last[0] = vec![cyndaquil];
    assert_eq!(hit(&s, 1), Some(170));
    s.ko_attack_cards_last[0] = Vec::new();
    s.ko_cards_last[0] = vec![cyndaquil];
    assert_eq!(hit(&s, 1), Some(70));
}

#[test]
fn aero_chase_needs_a_retreat_cost_of_two() {
    // Talonflame SCR 123 Aero Chase (110, +110 when their Active's Retreat Cost is 2 or more).
    let talonflame = print("SCR", "123");
    let falinks = print("SCR", "88"); // Retreat Cost 2
    assert_eq!(
        hit(&vs(talonflame, &[Water; 2], mon(falinks)), 0),
        Some(220)
    );
    assert_eq!(
        hit(&vs(talonflame, &[Water; 2], mon(charmander())), 0),
        Some(110)
    );
}

#[test]
fn giga_railgun_needs_voltaic_energy() {
    // Vikavolt PBL 26 Giga Railgun (260): nothing without a Voltaic Lightning Energy PBL 84 attached.
    let vikavolt = print("PBL", "26");
    let voltaic = print("PBL", "84");
    let none = duel(vikavolt, &[Lightning, Lightning]);
    assert_eq!(hit(&none, 1), None);
    let with_voltaic = setup(
        in_play(vikavolt, &[voltaic, energy(Lightning)]),
        mon(kangaskhan()),
    );
    // Voltaic Lightning Energy adds 20 for Lightning Pokémon.
    assert_eq!(hit(&with_voltaic, 1), Some(280));
    // Voltaic Lightning Energy on the Bench does not count.
    let mut bench = duel(vikavolt, &[Lightning, Lightning]);
    bench.players[0].bench = vec![in_play(charmander(), &[voltaic])];
    assert_eq!(hit(&bench, 1), None);
}

#[test]
fn magnetic_burst_counts_energy_in_play_and_skips_weakness() {
    // Sandy Shocks TEF 98 Magnetic Burst (0, [F]): 20, +70 with 3 or more Energy in play (any
    // of my Pokémon); Weakness is ignored. Tapu Koko ASC 67 is weak to Fighting.
    let koko = || mon(print("ASC", "67"));
    let mut s = vs(print("TEF", "98"), &[Fighting], koko());
    // 1 Energy in play: 20, with no Weakness either.
    assert_eq!(hit(&s, 0), Some(20));
    // 2 Energy: still 20.
    s.players[0].bench = vec![in_play(charmander(), &[water()])];
    assert_eq!(hit(&s, 0), Some(20));
    // 3 Energy (the third on the Bench): 90, not doubled.
    s.players[0].bench = vec![in_play(charmander(), &[water(), water()])];
    assert_eq!(hit(&s, 0), Some(90));
    // The opponent's Energy do not count.
    let mut s = vs(print("TEF", "98"), &[Fighting], koko());
    s.players[1].active.as_mut().unwrap().energy = vec![water(), water(), water()];
    assert_eq!(hit(&s, 0), Some(20));
}

#[test]
fn buddy_attack_needs_emma_played_this_turn() {
    // Espurr CRI 36 Buddy Attack (0, [P]): 10, +60 after playing Emma CRI 77 from the hand.
    let dealt = |played: Option<CardId>| {
        let mut s = duel(print("CRI", "36"), &[Psychic]);
        s.flags.supporter = played;
        hit(&s, 0)
    };
    assert_eq!(dealt(None), Some(10));
    assert_eq!(dealt(Some(print("CRI", "77"))), Some(70));
    // Another Supporter does not count.
    assert_eq!(dealt(Some(boss())), Some(10));
}

#[test]
fn majestic_sword_needs_a_future_supporter_played_this_turn() {
    // Iron Valiant TEF 80 Majestic Sword (1, [P, P, C]): 100, +100 after a Future Supporter
    // (Ciphermaniac's Codebreaking TEF 145).
    let dealt = |played: Option<CardId>| {
        let mut s = duel(print("TEF", "80"), &[Psychic, Psychic, Water]);
        s.flags.supporter = played;
        hit(&s, 1)
    };
    assert_eq!(dealt(None), Some(100));
    assert_eq!(dealt(Some(print("TEF", "145"))), Some(200));
    assert_eq!(dealt(Some(boss())), Some(100));
}

#[test]
fn shadowy_whip_counts_shadowy_darkness_energy_on_the_bench() {
    // Zarude PBL 56 Shadowy Whip (1, [D, D, D]): 100, +70 when a Benched Pokémon holds a
    // Shadowy Darkness Energy (PBL 83). On the Active it does not count.
    let shadowy = print("PBL", "83");
    let zarude = print("PBL", "56");
    let mut s = duel(zarude, &[Darkness; 3]);
    assert_eq!(hit(&s, 1), Some(100));
    s.players[0].bench = vec![in_play(zarude, &[shadowy])];
    assert_eq!(hit(&s, 1), Some(170));
    // Another Energy on the Bench: no bonus.
    s.players[0].bench = vec![in_play(zarude, &[energy(Darkness)])];
    assert_eq!(hit(&s, 1), Some(100));
    // The Active alone holding it: no bonus.
    let mut s = duel(zarude, &[Darkness, Darkness]);
    s.players[0].active.as_mut().unwrap().energy.push(shadowy);
    s.players[0].bench = vec![mon(zarude)];
    assert_eq!(hit(&s, 1), Some(100));
}

#[test]
fn iron_smasher_needs_a_future_pokemon_of_theirs_in_play() {
    // Slither Wing SFA 26 Iron Smasher (0, [F, C]): 20, +120 when the opponent has a Future
    // Pokémon in play (Iron Valiant TEF 80). Dragapult has no Weakness.
    let valiant = || mon(print("TEF", "80"));
    let mut s = vs(print("SFA", "26"), &[Fighting, Water], dragapult_ex());
    assert_eq!(hit(&s, 0), Some(20));
    // On their Bench.
    s.players[1].bench = vec![valiant()];
    assert_eq!(hit(&s, 0), Some(140));
    // As their Active (Iron Valiant is weak to Metal, not Fighting).
    let s2 = vs(print("SFA", "26"), &[Fighting, Water], valiant());
    assert_eq!(hit(&s2, 0), Some(140));
    // A Future Pokémon of mine does not count.
    let mut s = vs(print("SFA", "26"), &[Fighting, Water], dragapult_ex());
    s.players[0].bench = vec![valiant()];
    assert_eq!(hit(&s, 0), Some(20));
    // A non-Future Pokémon of theirs does not count.
    s.players[1].bench = vec![mon(charmander())];
    assert_eq!(hit(&s, 0), Some(20));
}

#[test]
fn chomp_whole_needs_their_active_to_have_no_retreat_cost() {
    // Carnivine CRI 4 Chomp Whole (0, [C, C, C]): 80, +80 when their Active has no Retreat
    // Cost (Cinderace ex PR-SV 163); Mega Kangaskhan ex retreats for 3.
    let cinderace = mon(print("PR-SV", "163"));
    let s = vs(print("CRI", "4"), &[Water; 3], cinderace);
    assert_eq!(hit(&s, 0), Some(160));
    let s = duel(print("CRI", "4"), &[Water; 3]);
    assert_eq!(hit(&s, 0), Some(80));
}

#[test]
fn unrelenting_onslaught_after_another_ancient_attacked() {
    // Koraidon SSP 116 Unrelenting Onslaught (30+, [C, C]): +150 if 1 of your other Ancient
    // Pokémon attacked during your last turn (turn 3 now, so turn 1).
    let koraidon = print("SSP", "116");
    let base = || vs(koraidon, &[Water; 2], dragapult_ex());
    // The Pokémon that attacked during my last turn (`State::attacker_last`).
    let after = |card: CardId| {
        let mut s = base();
        s.attacker_last[0] = Some(card);
        s
    };
    let scream_tail = print("TEF", "77");
    assert_eq!(hit(&after(scream_tail), 0), Some(180));
    // Another Koraidon counts as well (https://compendium.pokegym.net/ruling/2060/).
    assert_eq!(hit(&after(koraidon), 0), Some(180));
    // Not an Ancient Pokémon, or no attack.
    assert_eq!(hit(&after(charmander()), 0), Some(30));
    assert_eq!(
        hit(&benched(base(), 0, vec![mon(scream_tail)]), 0),
        Some(30)
    );
    // This Pokémon itself attacking last turn does not count.
    let mut s = after(koraidon);
    s.players[0].active.as_mut().unwrap().used_attacks = vec![(1, "Unrelenting Onslaught")];
    assert_eq!(hit(&s, 0), Some(30));
}

/// Scream Tail attacks, then is Knocked Out in the opponent's turn: it still used an attack
/// during my last turn (https://compendium.pokegym.net/ruling/1703/). Koraidon's own attack in
/// my last turn does not count.
#[test]
fn unrelenting_onslaught_counts_an_ancient_that_left_play() {
    let koraidon = print("SSP", "116");
    let mut scream_tail = with_energy(print("TEF", "77"), &[Water; 2]);
    scream_tail.damage = 30;
    let mut s = setup(scream_tail, with_energy(dragapult(), &[Water]));
    s.players[0].bench = vec![with_energy(koraidon, &[Water; 2])];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(1)).unwrap(); // Hyper Voice
    game.step(&Action::Attack(0)).unwrap(); // Jet Headbutt Knocks Out Scream Tail
    game.step(&mine(Slot::Bench(0))).unwrap();
    assert_eq!((game.state.turn, game.state.current), (5, 0));
    // Unrelenting Onslaught is attack 0 (`gale_thrust_after` uses attack 0).
    assert_eq!(gale_thrust_after(&mut game), Some(180));

    let s = setup(with_energy(koraidon, &[Water; 2]), dragapult_ex());
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(0)).unwrap();
    game.step(&Action::EndTurn).unwrap();
    assert_eq!(gale_thrust_after(&mut game), Some(30));
}

#[test]
fn conjoined_beams_needs_beldum_and_metang_on_the_bench() {
    // Metagross JTG 63 Conjoined Beams (130+, [P, P]): +150 with Beldum and Metang on the Bench.
    let (beldum, metang) = (print("JTG", "61"), print("JTG", "62"));
    let base = || vs(print("JTG", "63"), &[Psychic; 2], dragapult_ex());
    assert_eq!(
        hit(&benched(base(), 0, vec![mon(beldum), mon(metang)]), 1),
        Some(280)
    );
    // Either one alone, or neither, or other Pokémon: the printed damage.
    assert_eq!(hit(&benched(base(), 0, vec![mon(beldum)]), 1), Some(130));
    assert_eq!(hit(&benched(base(), 0, vec![mon(metang)]), 1), Some(130));
    assert_eq!(
        hit(&benched(base(), 0, vec![mon(charmander())]), 1),
        Some(130)
    );
    assert_eq!(hit(&base(), 1), Some(130));
}

#[test]
fn love_impact_counts_nidoking_anywhere_in_the_name() {
    // Team Rocket's Nidoqueen DRI 116 Love Impact (60+, [D]): +120 with a Pokémon with "Nidoking"
    // in its name on the Bench; "Team Rocket's Nidoking ex" is one.
    let nidoking = print("DRI", "119");
    let base = || vs(print("DRI", "116"), &[Darkness], dragapult_ex());
    assert_eq!(hit(&benched(base(), 0, vec![mon(nidoking)]), 0), Some(180));
    let nidorino = print("DRI", "118");
    assert_eq!(hit(&benched(base(), 0, vec![mon(nidorino)]), 0), Some(60));
    assert_eq!(hit(&base(), 0), Some(60));
}

#[test]
fn raging_cannon_needs_every_benched_pokemon_damaged() {
    // Drampa TEF 138 Raging Cannon (100+, [C, C, C]): +120 when all your Benched Pokémon have a
    // damage counter; an empty Bench is not "all".
    let base = || duel(print("TEF", "138"), &[Water; 3]);
    let hurt = |card: CardId| {
        let mut m = mon(card);
        m.damage = 10;
        m
    };
    let s = benched(base(), 0, vec![hurt(charmander()), hurt(froakie())]);
    assert_eq!(hit(&s, 1), Some(220));
    let s = benched(base(), 0, vec![hurt(charmander()), mon(froakie())]);
    assert_eq!(hit(&s, 1), Some(100));
    assert_eq!(hit(&base(), 1), Some(100));
}

#[test]
fn bone_vengeance_needs_a_damaged_benched_cubone() {
    // Marowak SCR 73 Bone Vengeance (60+, [C, C]): +120 if any Benched Cubone has damage counters.
    let cubone = print("SCR", "72");
    let base = || vs(print("SCR", "73"), &[Water; 2], dragapult_ex());
    let hurt = |card: CardId| {
        let mut m = mon(card);
        m.damage = 10;
        m
    };
    assert_eq!(hit(&benched(base(), 0, vec![hurt(cubone)]), 1), Some(180));
    // Another Cubone printing is Cubone too; one damaged is enough.
    let other = print("JTG", "76");
    assert_eq!(
        hit(&benched(base(), 0, vec![mon(cubone), hurt(other)]), 1),
        Some(180)
    );
    // An undamaged Cubone, or a damaged Pokémon that is not Cubone.
    assert_eq!(hit(&benched(base(), 0, vec![mon(cubone)]), 1), Some(60));
    assert_eq!(
        hit(&benched(base(), 0, vec![hurt(charmander())]), 1),
        Some(60)
    );
    assert_eq!(hit(&base(), 1), Some(60));
}

#[test]
fn masters_punch_needs_a_damaged_benched_pancham() {
    // Pangoro ASC 140 Master's Punch (80+, [D, D, C]): +120 if any Benched Pancham has damage
    // counters.
    let pancham = print("SCR", "85");
    let cost = [Darkness, Darkness, Water];
    let base = || vs(print("ASC", "140"), &cost, dragapult_ex());
    let hurt = |card: CardId| {
        let mut m = mon(card);
        m.damage = 20;
        m
    };
    assert_eq!(hit(&benched(base(), 0, vec![hurt(pancham)]), 1), Some(200));
    assert_eq!(hit(&benched(base(), 0, vec![mon(pancham)]), 1), Some(80));
    assert_eq!(
        hit(&benched(base(), 0, vec![hurt(charmander())]), 1),
        Some(80)
    );
    assert_eq!(hit(&base(), 1), Some(80));
}

#[test]
fn facade_adds_100_while_burned_or_poisoned() {
    // Larry's Staraptor ASC 170 Facade (60+100): Burned or Poisoned, once even with both.
    let staraptor = print("ASC", "170");
    let board = |poisoned: bool, burned: bool| {
        let mut attacker = with_energy(staraptor, &[Water]);
        attacker.poisoned = poisoned;
        attacker.burned = burned;
        setup(attacker, with_energy(kangaskhan(), &[]))
    };
    assert_eq!(hit(&board(false, false), 0), Some(60));
    assert_eq!(hit(&board(true, false), 0), Some(160));
    assert_eq!(hit(&board(false, true), 0), Some(160));
    assert_eq!(hit(&board(true, true), 0), Some(160));
}

#[test]
fn smack_down_adds_50_against_fighting_resistance() {
    // Boldore WHT 47 Smack Down (30+50, before Resistance): Swanna resists Fighting.
    let boldore = print("WHT", "47");
    let against = |defender: CardId| hit(&vs(boldore, &[Fighting], mon(defender)), 0);
    assert_eq!(against(print("TWM", "140")), Some(50));
    // No Resistance, or a Resistance to another type (Metang resists Grass): no bonus.
    assert_eq!(against(charmander()), Some(30));
    assert_eq!(against(print("PR-SV", "90")), Some(30));
}

/// Revavroom ex SFA 15: Accelerator Flash ([M]) does 20, +120 if it moved to the Active Spot this turn.
#[test]
fn accelerator_flash_needs_a_move_to_active() {
    let revavroom = || with_energy(print("SFA", "15"), &[EnergyType::Metal]);
    // Active since the start of the turn: no bonus.
    let s = setup(revavroom(), mon(kangaskhan()));
    assert_eq!(hit(&s, 0), Some(20));
    // Retreat: +120.
    let mut s = setup(
        with_energy(charmander(), &[EnergyType::Water]),
        mon(kangaskhan()),
    );
    s.players[0].bench.push(revavroom());
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Retreat { to: 0 }).unwrap();
    assert_eq!(gale_thrust_after(&mut game), Some(140));
}

#[test]
fn retaliatory_claw_needs_50_or_less_hp_left() {
    // Weavile MEP 21 (90 HP): 20, +170 when its remaining HP is 50 or less.
    let hit_with = |damage: u16| {
        let mut s = duel(print("MEP", "21"), &[Darkness, Darkness]);
        s.players[0].active.as_mut().unwrap().damage = damage;
        hit(&s, 0)
    };
    assert_eq!(hit_with(0), Some(20));
    assert_eq!(hit_with(30), Some(20)); // 60 left
    assert_eq!(hit_with(40), Some(190)); // exactly 50 left
    assert_eq!(hit_with(70), Some(190));

    // Hero's Cape (+100 HP) counts: 100 damage leaves 90, 140 leaves 50.
    let capped = |damage: u16| {
        let mut s = duel(print("MEP", "21"), &[Darkness, Darkness]);
        let weavile = s.players[0].active.as_mut().unwrap();
        weavile.damage = damage;
        weavile.tools = vec![print("TEF", "152")];
        hit(&s, 0)
    };
    assert_eq!(capped(100), Some(20));
    assert_eq!(capped(140), Some(190));
}
