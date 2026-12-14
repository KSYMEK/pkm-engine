//! Damage counts (attack templates): "for each", "more for each", "less for each", a coin per count.

use crate::common::*;
use pkm_engine::actions::Action;
use pkm_engine::cards::CardId;
use pkm_engine::cards::EnergyType::{
    self, Darkness, Fighting, Fire, Grass, Lightning, Psychic, Water,
};
use pkm_engine::game::Game;
use pkm_engine::state::{EventKind, InPlay, Rotation, Slot, State};
use pkm_engine::testing::{energy, logged, options, print};

fn mon(card: CardId) -> InPlay {
    InPlay::new(card, 0)
}

/// The attacker (with `types` attached) against `defender`.
fn vs(card: CardId, types: &[EnergyType], defender: InPlay) -> State {
    setup(with_energy(card, types), defender)
}

/// The attacker against Mega Kangaskhan ex (retreat cost 3).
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
    hits(&attack(s, index), 1).first().map(|d| d.1)
}

fn dragapult_ex() -> InPlay {
    mon(dragapult())
}

fn with_cards(card: CardId, energy: Vec<CardId>) -> InPlay {
    let mut m = mon(card);
    m.energy = energy;
    m
}

fn damaged(card: CardId, damage: u16) -> InPlay {
    let mut m = mon(card);
    m.damage = damage;
    m
}

fn count_events(game: &Game, kind: EventKind) -> usize {
    logged(game, kind).len()
}

#[test]
fn times_counts_on_both_sides_set_the_damage() {
    // Grimmsnarl JTG 73 Shadowy Knot 50x: Kangaskhan (retreat 3) -> 150, Charmander (retreat 1) -> 50.
    let grim = print("JTG", "73");
    assert_eq!(hit(&duel(grim, &[Psychic]), 0), Some(150));
    assert_eq!(hit(&vs(grim, &[Psychic], mon(charmander())), 0), Some(50));
    // Marshadow PBL 40 30x -> 90.
    assert_eq!(hit(&duel(print("PBL", "40"), &[Psychic]), 0), Some(90));
    // Delphox CRI 13 30x: my Active 2 Energy + their Active 3 Energy -> 150.
    let delphox = print("CRI", "13");
    let s = vs(delphox, &[Fire; 2], with_energy(kangaskhan(), &[Water; 3]));
    assert_eq!(hit(&s, 0), Some(150));
    // Tirtouga BLK 106 30x: their discard [Ultra Ball, Ultra Ball, Hero's Cape (a Tool)] -> 60.
    let mut s = duel(print("BLK", "106"), &[Water]);
    let (ball, cape) = (print("MEG", "131"), print("TEF", "152"));
    s.players[1].discard = vec![ball, ball, cape];
    assert_eq!(hit(&s, 0), Some(60));
    // Cradily SCR 6 100x: Asleep + Poisoned + Burned -> 300; none -> no Damage event.
    let mut s = duel(print("SCR", "6"), &[Grass]);
    assert_eq!(hit(&s, 0), None);
    let their = s.players[1].active.as_mut().unwrap();
    their.rotation = Some(Rotation::Asleep);
    their.poisoned = true;
    their.burned = true;
    assert_eq!(hit(&s, 0), Some(300));
    // Diancie SCR 86 40x vs Dragapult ex [Mist Energy], their Bench [Spiky Energy] -> 80.
    let (mist, spiky) = (print("TEF", "161"), print("JTG", "159"));
    let mut s = vs(
        print("SCR", "86"),
        &[Fighting],
        with_cards(dragapult(), vec![mist]),
    );
    s.players[1]
        .bench
        .push(with_cards(charmander(), vec![spiky]));
    assert_eq!(hit(&s, 0), Some(80));
    // Cinccino TEF 183 Special Roll (index 1) [Mist Energy, Spiky Energy] -> 140.
    let mut s = duel(print("TEF", "183"), &[]);
    s.players[0].active.as_mut().unwrap().energy = vec![mist, spiky];
    assert_eq!(hit(&s, 1), Some(140));
    // Gigalith WHT 129 20x vs Dragapult ex: Bench Sawk (damage 30) + Charmander (damage 50) -> 60.
    let mut s = vs(print("WHT", "129"), &[Fighting], dragapult_ex());
    s.players[0].bench.push(damaged(print("WHT", "49"), 30));
    s.players[0].bench.push(damaged(charmander(), 50));
    assert_eq!(hit(&s, 0), Some(60));
    // Passimian SSP 111 20x: itself + 2 Benched Basics + 1 Benched Stage 1 -> 60;
    // an Antique fossil on the Bench plays as a Basic -> 80.
    let mut s = vs(print("SSP", "111"), &[Fighting, Water], dragapult_ex());
    s.players[0].bench = vec![mon(charmander()), mon(froakie()), mon(print("BLK", "104"))];
    assert_eq!(hit(&s, 0), Some(60));
    s.players[0].bench.push(mon(print("SCR", "129")));
    assert_eq!(hit(&s, 0), Some(80));
    // Torterra ex TEF 185 30x: Bench [Dhelmise TEF 19, Charmander] -> 60.
    let mut s = duel(print("TEF", "185"), &[Grass]);
    s.players[0].bench = vec![mon(print("TEF", "19")), mon(charmander())];
    assert_eq!(hit(&s, 0), Some(60));
    // Tympole BLK 103 Round 20x, Bench [Palpitoad BLK 104, Wigglytuff PFL 105, Charmander] -> 60.
    let mut s = duel(print("BLK", "103"), &[Water; 2]);
    s.players[0].bench = vec![
        mon(print("BLK", "104")),
        mon(print("PFL", "105")),
        mon(charmander()),
    ];
    assert_eq!(hit(&s, 0), Some(60));
    // Seismitoad BLK 105 Round 70x -> 210.
    let mut s = duel(print("BLK", "105"), &[Water; 3]);
    s.players[0].bench = vec![
        mon(print("BLK", "104")),
        mon(print("PFL", "105")),
        mon(charmander()),
    ];
    assert_eq!(hit(&s, 0), Some(210));
    // Aggron TWM 122 50x: itself damage 10, Bench Charmander damage 20, Froakie 0 -> 100.
    let mut s = duel(print("TWM", "122"), &[EnergyType::Metal]);
    s.players[0].active.as_mut().unwrap().damage = 10;
    s.players[0].bench = vec![damaged(charmander(), 20), mon(froakie())];
    assert_eq!(hit(&s, 0), Some(100));
    // Farigiraf TWM 84 40x: Bench [Swanna TWM 140, Charmander] -> 80.
    let mut s = duel(print("TWM", "84"), &[Psychic; 2]);
    s.players[0].bench = vec![mon(print("TWM", "140")), mon(charmander())];
    assert_eq!(hit(&s, 0), Some(80));
    // Zoroark SFA 32 60x: their Kangaskhan ex + Benched Latias ex -> 120.
    let mut s = duel(print("SFA", "32"), &[Darkness; 2]);
    s.players[1].bench = vec![mon(latias())];
    assert_eq!(hit(&s, 0), Some(120));
    // Sunflora TWM 169 60x: their Fire Energy in play (2 + 1) -> 180.
    let mut s = vs(
        print("TWM", "169"),
        &[Grass],
        with_energy(kangaskhan(), &[Fire, Fire, Water]),
    );
    s.players[1].bench = vec![with_energy(charmander(), &[Fire])];
    assert_eq!(hit(&s, 0), Some(180));
}

#[test]
fn more_damage_per_count() {
    // Ceruledge ex SSP 36 (30+20 each): 5 Energy cards in my discard -> 130.
    let mut s = duel(print("SSP", "36"), &[Fire]);
    s.players[0].discard = vec![energy(Fire); 5];
    assert_eq!(hit(&s, 0), Some(130));
    // Ariados TWM 5 String Bind (10+30 each Colorless): Kangaskhan -> 100.
    assert_eq!(hit(&duel(print("TWM", "5"), &[Grass]), 0), Some(100));
    // Reshiram ex WHT 173 Blazing Burst (index 1): their prizes 4 (2 taken) -> 230, then one
    // Energy is discarded.
    let mut s = duel(print("WHT", "173"), &[Fire, Fire, Water]);
    s.players[1].prizes = vec![water(); 4];
    let mut game = attack(&s, 1);
    assert_eq!(hits(&game, 1).first().map(|d| d.1), Some(230));
    let (cards, _) = options(&game);
    assert!(!cards.is_empty());
    game.step(&Action::ChooseCard(cards[0])).unwrap();
    let left = game.state.players[0].active.as_ref().unwrap().energy.len();
    assert_eq!(left, 2);
    // Zekrom ex BLK 172 Voltage Burst (index 1): their prizes 4 (2 taken) -> 230; it also hurts
    // itself for 30 (a Damage event on player 0).
    let zekrom = print("BLK", "172");
    let mut s = duel(zekrom, &[Lightning, Lightning, Water]);
    s.players[1].prizes = vec![water(); 4];
    let game = attack(&s, 1);
    assert_eq!(hits(&game, 1).first().map(|d| d.1), Some(230));
    assert_eq!(hits(&game, 0), vec![(Some(zekrom), 30)]);
    // Mamoswine ex JTG 174 vs Dragapult ex: Bench [Dragapult ex, Seismitoad] -> 260.
    let mut s = vs(print("JTG", "174"), &[Fighting; 2], dragapult_ex());
    s.players[0].bench = vec![dragapult_ex(), mon(print("BLK", "105"))];
    assert_eq!(hit(&s, 0), Some(260));
    // Armarouge PBL 86: Bench [Charmander [Fire], Froakie [Water], Charmander []] -> 80.
    let mut s = duel(print("PBL", "86"), &[Fire]);
    s.players[0].bench = vec![
        with_energy(charmander(), &[Fire]),
        with_energy(froakie(), &[Water]),
        mon(charmander()),
    ];
    assert_eq!(hit(&s, 0), Some(80));
    // Gourgeist ex CRI 102: Bench [Charmander damage 10, Froakie 0] -> 80.
    let mut s = duel(print("CRI", "102"), &[Psychic]);
    s.players[0].bench = vec![damaged(charmander(), 10), mon(froakie())];
    assert_eq!(hit(&s, 0), Some(80));
    // Reuniclus BLK 39 Evo-Lariat (index 1): Reuniclus + Benched Swanna + Charmander -> 120.
    let mut s = duel(print("BLK", "39"), &[Psychic]);
    s.players[0].bench = vec![mon(print("TWM", "140")), mon(charmander())];
    assert_eq!(hit(&s, 1), Some(120));
    // Cacturne DLR 5 Punishing Needles (index 1): their Kangaskhan ex (Run Errand) + Benched
    // Latias ex (Skyliner) + Charmander -> 110.
    let mut s = duel(print("DLR", "5"), &[Grass]);
    s.players[1].bench = vec![mon(latias()), mon(charmander())];
    assert_eq!(hit(&s, 1), Some(110));
    // Team Rocket's Watchtower switches off the Colorless Kangaskhan's Ability: 1 Ability -> 60.
    s.stadium = Some((print("DRI", "180"), 1));
    assert_eq!(hit(&s, 1), Some(60));
}

#[test]
fn less_damage_per_count() {
    // Iron Bundle SSP 55 (200- 50 per Colorless) vs Dragapult ex (retreat 1) -> 150.
    let s = vs(print("SSP", "55"), &[Water; 3], dragapult_ex());
    assert_eq!(hit(&s, 0), Some(150));
    // Throh BLK 128 (120- 30) -> 90.
    let s = vs(print("BLK", "128"), &[Fighting; 2], dragapult_ex());
    assert_eq!(hit(&s, 0), Some(90));
    // Tinkaton MEG 98 (240- 60 per Energy): their Kangaskhan [W] -> 180; four Energy -> nothing.
    let tinkaton = print("MEG", "98");
    let metal = &[EnergyType::Metal];
    let s = vs(tinkaton, metal, with_energy(kangaskhan(), &[Water]));
    assert_eq!(hit(&s, 0), Some(180));
    let s = vs(tinkaton, metal, with_energy(kangaskhan(), &[Water; 4]));
    let game = attack(&s, 0);
    assert!(hits(&game, 1).is_empty());
    // Tangrowth TWM 2 (150- 10 per counter): itself damage 50 -> 100; Mega Pyroar ex CRI 99 -> 190.
    let mut s = duel(print("TWM", "2"), &[Grass; 3]);
    s.players[0].active.as_mut().unwrap().damage = 50;
    assert_eq!(hit(&s, 0), Some(100));
    let mut s = duel(print("CRI", "99"), &[Fire; 3]);
    s.players[0].active.as_mut().unwrap().damage = 100;
    assert_eq!(hit(&s, 1), Some(190));
}

#[test]
fn coin_per_count_attacks() {
    // Larry's Dudunsparce ex ASC 164 Work Rush [C, C, C]: 3 CoinFlip events, 80 per heads.
    let s = duel(print("ASC", "164"), &[Water; 3]);
    let mut seen = [false; 4];
    for seed in 0..40 {
        let mut game = Game::from_state(s.clone(), seed);
        game.step(&Action::Attack(0)).unwrap();
        let flips = logged(&game, EventKind::CoinFlip);
        assert_eq!(flips.len(), 3);
        let heads = flips.iter().filter(|f| f.2 == 1).count();
        seen[heads] = true;
        let dealt = hits(&game, 1).first().map(|d| d.1);
        assert_eq!(dealt, (heads > 0).then_some(80 * heads as i16));
    }
    assert_eq!(seen, [true; 4]);
    // Exeggutor SSP 3: my 1 Energy + their 2 -> 3 CoinFlip events.
    let s = vs(
        print("SSP", "3"),
        &[Grass],
        with_energy(kangaskhan(), &[Water; 2]),
    );
    assert_eq!(count_events(&attack(&s, 0), EventKind::CoinFlip), 3);
    // Scrafty WHT 139: Scrafty + Benched Chien-Pao (Darkness) + Charmander -> 2 CoinFlip events.
    let mut s = duel(print("WHT", "139"), &[Darkness; 2]);
    s.players[0].bench = vec![mon(print("POR", "54")), mon(charmander())];
    assert_eq!(count_events(&attack(&s, 0), EventKind::CoinFlip), 2);
    // Volcanion POR 25 Powerful Steam (index 1) [W, W, R]: Water only -> 2 flips; no heads, no Damage.
    let s = duel(print("POR", "25"), &[Water, Water, Fire]);
    let mut none = false;
    for seed in 0..40 {
        let mut game = Game::from_state(s.clone(), seed);
        game.step(&Action::Attack(1)).unwrap();
        let flips = logged(&game, EventKind::CoinFlip);
        assert_eq!(flips.len(), 2);
        if flips.iter().all(|f| f.2 == 0) {
            none = true;
            assert!(hits(&game, 1).is_empty());
        }
    }
    assert!(none);
}

#[test]
fn discard_all_of_a_type_for_damage() {
    // Heatran TWM 123 [M, M, M, R] -> 3 Discard events, 150; the Fire Energy stays attached.
    let metal = EnergyType::Metal;
    let s = duel(print("TWM", "123"), &[metal, metal, metal, Fire]);
    let game = attack(&s, 0);
    assert_eq!(hits(&game, 1).first().map(|d| d.1), Some(150));
    assert_eq!(count_events(&game, EventKind::Discard), 3);
    let kept = game.state.players[0]
        .active
        .as_ref()
        .unwrap()
        .energy
        .clone();
    assert_eq!(kept, vec![energy(Fire)]);
    // Galvantula WHT 117 [L, L] -> 100.
    let s = duel(print("WHT", "117"), &[Lightning; 2]);
    assert_eq!(hit(&s, 0), Some(100));
}

#[test]
fn discard_pile_energy_counts_then_goes_back() {
    // Kyogre MEG 34 Riptide: discard [Water x4, Fire] -> 80; deck +4, discard [Fire], one Shuffle.
    let mut s = duel(print("MEG", "34"), &[Water]);
    let (w, f) = (energy(Water), energy(Fire));
    s.players[0].discard = vec![w, f, w, w, w];
    let game = attack(&s, 0);
    assert_eq!(hits(&game, 1).first().map(|d| d.1), Some(80));
    assert_eq!(game.state.players[0].deck.len(), 14);
    assert_eq!(game.state.players[0].discard, vec![f]);
    assert_eq!(count_events(&game, EventKind::Shuffle), 1);
    // Heat Rotom ex DLR 119 Rewarm: 3 Basic Fire in the discard -> 90; none -> no Damage, no Shuffle.
    let mut s = duel(print("DLR", "119"), &[Fire, Fire]);
    s.players[0].discard = vec![f; 3];
    assert_eq!(hit(&s, 0), Some(90));
    s.players[0].discard = vec![w];
    let game = attack(&s, 0);
    assert!(hits(&game, 1).is_empty());
    assert_eq!(count_events(&game, EventKind::Shuffle), 0);
    assert_eq!(game.state.players[0].deck.len(), 10);
}

#[test]
fn bouncy_circle_counts_benched_thirty_hp() {
    // Igglybuff 30C 120: 30 for each of my Benched Pokémon with a maximum HP of exactly 30.
    let cape = print("TEF", "152");
    let mut s = duel(print("30C", "120"), &[]);
    assert_eq!(hit(&s, 0), None);
    s.players[0].bench = vec![mon(print("30C", "120")), mon(print("30C", "120"))];
    // Not 30 HP: a Pokémon with more, and the opponent's Igglybuff.
    s.players[0].bench.push(mon(charmander()));
    s.players[1].bench.push(mon(print("30C", "120")));
    assert_eq!(hit(&s, 0), Some(60));
    // Hero's Cape raises its maximum HP to 130: it no longer counts.
    s.players[0].bench[1].tools = vec![cape];
    assert_eq!(hit(&s, 0), Some(30));
}

#[test]
fn settle_the_score_counts_prizes_taken_last_turn() {
    use pkm_engine::state::Slot;
    use pkm_engine::testing::blank_state;
    // Okidogi ASC 122 Settle the Score (index 1, [F, F, C]): 80, +60 for each Prize card they took
    // during their last turn. Turn 2: player 1's Dragapult ex Knocks Out player 0's Active.
    let okidogi = || with_energy(print("ASC", "122"), &[Fighting; 3]);
    let after_their_turn = |victim: CardId, damage: u16| {
        let mut s = blank_state(2, 1);
        s.players[1].active = Some(with_energy(dragapult(), &[Water]));
        let mut doomed = mon(victim);
        doomed.damage = damage;
        s.players[0].active = Some(doomed);
        s.players[0].bench = vec![okidogi()];
        for pl in &mut s.players {
            pl.deck = vec![water(); 10];
            pl.prizes = vec![water(); 6];
        }
        let mut game = Game::from_state(s, 1);
        game.step(&Action::Attack(0)).unwrap();
        game.step(&mine(Slot::Bench(0))).unwrap();
        assert_eq!((game.state.turn, game.state.current), (3, 0));
        game.step(&Action::Attack(1)).unwrap();
        hits(&game, 1)[0].1
    };
    // A Basic Pokémon: 1 Prize card. A Pokémon ex: 2.
    assert_eq!(after_their_turn(charmander(), 70), 140);
    assert_eq!(after_their_turn(latias(), 200), 200);
    // The Prize cards of an older turn do not count.
    let mut s = setup(okidogi(), mon(dragapult()));
    s.players[1].prizes = vec![water(); 3];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(1)).unwrap();
    assert_eq!(hits(&game, 1)[0].1, 80);
    // Ruling: a Prize card taken at the Pokémon Checkup (their Active dies of Poison after their
    // turn ended) was not taken "during their turn": it does not count.
    let mut s = blank_state(2, 1);
    s.players[1].active = Some(with_energy(dragapult(), &[Water]));
    let mut poisoned = mon(charmander());
    poisoned.damage = 70;
    poisoned.poisoned = true;
    s.players[0].active = Some(poisoned);
    s.players[0].bench = vec![okidogi()];
    for pl in &mut s.players {
        pl.deck = vec![water(); 10];
        pl.prizes = vec![water(); 6];
    }
    let mut game = Game::from_state(s, 1);
    game.step(&Action::EndTurn).unwrap();
    game.step(&mine(Slot::Bench(0))).unwrap();
    assert_eq!(game.state.players[1].prizes.len(), 5);
    assert_eq!((game.state.turn, game.state.current), (3, 0));
    game.step(&Action::Attack(1)).unwrap();
    assert_eq!(hits(&game, 1)[0].1, 80);
}

#[test]
fn raging_curse_counts_counters_on_benched_cynthias_pokemon_and_skips_weakness() {
    // Cynthia's Spiritomb DRI 129 Raging Curse (index 0, [C]): 10 damage for each damage counter
    // on all of your Benched Cynthia's Pokémon; Weakness does not apply.
    let spiritomb = print("DRI", "129");
    let alakazam = print("MEG", "56");
    let gible = print("DRI", "102");
    let hits_for = |bench: Vec<InPlay>, defender: InPlay| {
        let mut s = vs(spiritomb, &[Darkness], defender);
        s.players[0].bench = bench;
        hit(&s, 0)
    };
    let with_damage = |card: CardId, damage: u16| {
        let mut m = mon(card);
        m.damage = damage;
        m
    };
    // 5 counters on Cynthia's Pokémon (30 + 20); the Benched Charmander's 50 do not count.
    let bench = || {
        vec![
            with_damage(spiritomb, 30),
            with_damage(gible, 20),
            with_damage(charmander(), 50),
        ]
    };
    assert_eq!(hits_for(bench(), mon(kangaskhan())), Some(50));
    // Alakazam is weak to Darkness: no doubling.
    assert_eq!(hits_for(bench(), mon(alakazam)), Some(50));
    // The Active Spiritomb's own counters do not count; no counters, no damage.
    let mut s = vs(spiritomb, &[Darkness], mon(kangaskhan()));
    s.players[0].active.as_mut().unwrap().damage = 40;
    s.players[0].bench = vec![mon(spiritomb)];
    assert_eq!(hit(&s, 0), None);
    assert_eq!(hits_for(Vec::new(), mon(kangaskhan())), None);
}

#[test]
fn buddy_blast_counts_ethans_adventure_in_the_discard_pile() {
    // Ethan's Typhlosion DRI 34 Buddy Blast (index 0, [R]): 40, +60 for each Ethan's Adventure
    // card in your discard pile.
    let typhlosion = print("DRI", "34");
    let adventure = print("DRI", "165");
    let dealt = |discard: Vec<CardId>| {
        let mut s = vs(typhlosion, &[Fire], mon(kangaskhan()));
        s.players[0].discard = discard;
        hit(&s, 0)
    };
    assert_eq!(dealt(vec![]), Some(40));
    assert_eq!(dealt(vec![adventure]), Some(100));
    // Another print of Ethan's Adventure (DRI 221) counts too; other cards do not.
    let other = print("DRI", "221");
    assert_eq!(
        dealt(vec![adventure, other, water(), charmander()]),
        Some(160)
    );
}

#[test]
fn juggernaut_horn_adds_the_damage_taken_from_attacks_last_turn() {
    // Mega Heracross ex PFL 4 Juggernaut Horn (index 0, [G, G]): 100, plus the damage this
    // Pokémon took from attacks during the opponent's last turn. Turn 2: Dragapult ex hits it.
    use pkm_engine::state::Slot;
    use pkm_engine::testing::blank_state;
    let heracross = || with_energy(print("PFL", "4"), &[Grass, Grass]);
    let their_turn = |gap: bool| {
        let mut s = blank_state(2, 1);
        s.players[1].active = Some(with_energy(dragapult(), &[Water]));
        s.players[0].active = Some(heracross());
        for pl in &mut s.players {
            pl.deck = vec![water(); 10];
            pl.prizes = vec![water(); 6];
        }
        let mut game = Game::from_state(s, 1);
        game.step(&Action::Attack(0)).unwrap();
        assert_eq!((game.state.turn, game.state.current), (3, 0));
        assert_eq!(damage_on(&game, 0, Slot::Active), 70);
        if gap {
            // A turn without attacks on each side: the old hit no longer counts.
            game.step(&Action::EndTurn).unwrap();
            game.step(&Action::EndTurn).unwrap();
        }
        game.step(&Action::Attack(0)).unwrap();
        hits(&game, 1)[0].1
    };
    assert_eq!(their_turn(false), 170);
    assert_eq!(their_turn(true), 100);
    // Never hit: no bonus.
    let s = setup(heracross(), mon(dragapult()));
    assert_eq!(hit(&s, 0), Some(100));
}

#[test]
fn discard_top_counts_matching_cards() {
    let (w, fire, mist) = (energy(Water), energy(Fire), print("TEF", "161"));
    let ball = print("MEG", "131");
    let discarded = |game: &Game| logged(game, EventKind::Discard).len();
    // Mega Abomasnow ex MEG 36 Hammer-lanche: 6 cards, 100 for each Basic Water Energy among them.
    let abomasnow = || duel(print("MEG", "36"), &[Water, Water]);
    let mut s = abomasnow();
    s.players[0].deck = vec![fire, w, ball, w, mist, charmander(), froakie()];
    let game = attack(&s, 0);
    assert_eq!(hits(&game, 1), vec![(Some(kangaskhan()), 200)]);
    assert_eq!(discarded(&game), 6);
    assert_eq!(game.state.players[0].discard.len(), 6);
    assert_eq!(game.state.players[0].deck.len(), 1);
    // A deck of 3 cards: only 3 are discarded, and no one loses.
    let mut s = abomasnow();
    s.players[0].deck = vec![w, ball, fire];
    let game = attack(&s, 0);
    assert_eq!(hits(&game, 1), vec![(Some(kangaskhan()), 100)]);
    assert_eq!(game.state.players[0].discard.len(), 3);
    assert!(game.state.players[0].deck.is_empty());
    assert_eq!(game.state.result, None);
    // No Basic Water Energy: no damage.
    let mut s = abomasnow();
    s.players[0].deck = vec![fire; 6];
    assert_eq!(hit(&s, 0), None);
    assert_eq!(attack(&s, 0).state.players[0].discard.len(), 6);

    // Avalugg CRI 24 Iceberg Breaker: 6 cards, 60 for each Basic Water Energy.
    let mut s = duel(print("CRI", "24"), &[Water]);
    s.players[0].deck = vec![w, w, w, fire, mist, ball, w];
    assert_eq!(hit(&s, 0), Some(180));

    // Quagsire PR-SV 156 Drenched Headbutt (index 1): 3 cards, 80 for each Energy card, Special too.
    let mut s = duel(print("PR-SV", "156"), &[Water, Water, Water]);
    s.players[0].deck = vec![fire, mist, ball, w];
    let game = attack(&s, 1);
    assert_eq!(hits(&game, 1), vec![(Some(kangaskhan()), 160)]);
    assert_eq!(
        sorted(game.state.players[0].discard.clone()),
        sorted(vec![w, ball, mist])
    );
    assert_eq!(game.state.players[0].deck, vec![fire]);

    // Misty's Gyarados DRI 49 Splashing Panic: 7 cards, 70 for each Misty's Pokémon (Staryu,
    // Magikarp); Misty's Vitality is a Supporter and Charmander is no Misty's.
    let (staryu, magikarp) = (print("DRI", "46"), print("DRI", "48"));
    let vitality = print("PBL", "80");
    let mut s = duel(print("DRI", "49"), &[Water]);
    s.players[0].deck = vec![
        fire,
        staryu,
        vitality,
        magikarp,
        charmander(),
        w,
        staryu,
        ball,
    ];
    let game = attack(&s, 0);
    assert_eq!(hits(&game, 1), vec![(Some(kangaskhan()), 210)]);
    assert_eq!(game.state.players[0].discard.len(), 7);
    assert_eq!(game.state.players[0].deck, vec![fire]);
}

#[test]
fn colorful_harmony_counts_basic_types() {
    // Sylveon ex 30C 71 Colorful Harmony: 50 for each type of Basic Energy on all my Pokémon.
    let (fire, water_e, psychic) = (energy(Fire), energy(Water), energy(Psychic));
    let prism = print("BLK", "86");
    let make = |active: &[CardId], bench: Vec<InPlay>| {
        let mut s = vs(print("30C", "71"), &[], mon(dragapult()));
        s.players[0].active.as_mut().unwrap().energy = active.to_vec();
        s.players[0].bench = bench;
        s
    };
    let s = make(
        &[psychic, fire, water_e],
        vec![
            with_cards(charmander(), vec![fire, fire]),
            with_cards(froakie(), vec![fire]),
        ],
    );
    assert_eq!(hit(&s, 0), Some(150));
    // Special Energy (Prism, Mist) are no type; two cards of one type are one type.
    let s = make(
        &[psychic, prism, fire],
        vec![with_cards(charmander(), vec![prism, print("TEF", "161")])],
    );
    assert_eq!(hit(&s, 0), Some(100));
    assert_eq!(hit(&make(&[psychic; 3], vec![]), 0), Some(50));
}

#[test]
fn roaring_moon_counts_ancient_cards_in_the_discard_pile() {
    // Roaring Moon TEF 109 Vengeance Fletching 70+: 10 more per Ancient card (a Pokémon, a
    // Supporter, an Item and a Tool all carry the subtype) in MY discard pile.
    let moon = print("TEF", "109");
    let mut s = vs(moon, &[Darkness; 2], mon(dragapult()));
    assert_eq!(hit(&s, 0), Some(70));
    s.players[0].discard = vec![
        print("TEF", "119"),
        print("TEF", "147"),
        print("TEF", "141"),
        print("PAR", "159"),
        charmander(),
        water(),
    ];
    s.players[1].discard = vec![print("TEF", "119"); 3];
    assert_eq!(hit(&s, 0), Some(110));
    // The other printing reads the same text.
    let mut s = vs(print("PRE", "65"), &[Darkness; 2], mon(dragapult()));
    s.players[0].discard = vec![print("TEF", "147")];
    assert_eq!(hit(&s, 0), Some(80));
}

#[test]
fn koraidon_counts_my_ancient_pokemon_in_play() {
    // Koraidon TEF 119 Primordial Beatdown 30x: itself is Ancient, so 30 alone; a Benched
    // Scream Tail (Ancient) and Charmander (not) make it 60.
    let mut s = vs(print("TEF", "119"), &[Fighting, Water], mon(dragapult()));
    assert_eq!(hit(&s, 0), Some(30));
    s.players[0].bench = vec![mon(print("TEF", "77")), mon(charmander())];
    s.players[1].bench = vec![mon(print("TEF", "96"))];
    assert_eq!(hit(&s, 0), Some(60));
    // The promo printing with three more Ancient Pokémon: 4 x 30.
    let mut s = vs(print("PR-SV", "91"), &[Fighting, Water], mon(dragapult()));
    s.players[0].bench = vec![
        mon(print("TEF", "77")),
        mon(print("PR-SV", "97")),
        mon(print("TEF", "120")),
    ];
    assert_eq!(hit(&s, 0), Some(120));
}

#[test]
fn raticate_counts_counters_on_benched_rattata_only() {
    // Raticate POR 61 Retaliatory Incisors (index 1) 40x per damage counter on my Benched Rattata:
    // 3 + 2 counters = 200. Team Rocket's Rattata, a Benched Charmander and its own damage don't count.
    let rattata = print("POR", "60");
    let mut s = vs(print("POR", "61"), &[Water], mon(dragapult()));
    s.players[0].active.as_mut().unwrap().damage = 40;
    s.players[0].bench = vec![
        damaged(rattata, 30),
        damaged(rattata, 20),
        damaged(print("DRI", "147"), 40),
        damaged(charmander(), 30),
    ];
    assert_eq!(hit(&s, 1), Some(200));
    // No damaged Rattata: nothing to count, no damage.
    s.players[0].bench = vec![mon(rattata), damaged(charmander(), 30)];
    assert_eq!(hit(&s, 1), None);
}

#[test]
fn erikas_victreebel_counts_my_erikas_pokemon() {
    // Erika's Victreebel ASC 6 40x: itself + Erika's Oddish + Erika's Tangela = 120; Charmander no.
    let mut s = vs(print("ASC", "6"), &[Grass, Water], mon(dragapult()));
    s.players[0].bench = vec![
        mon(print("ASC", "1")),
        mon(charmander()),
        mon(print("ASC", "7")),
    ];
    s.players[1].bench = vec![mon(print("ASC", "1"))];
    assert_eq!(hit(&s, 0), Some(120));
    // Alone it still counts itself.
    s.players[0].bench.clear();
    assert_eq!(hit(&s, 0), Some(40));
}

#[test]
fn pika_chain_counts_pikachu_and_pikachu_ex() {
    // Pikachu 30C 34 Pika Chain 40x: itself + Benched Pikachu ex (two different cards) + a Pikachu.
    let mut s = vs(print("30C", "34"), &[Lightning; 3], mon(dragapult()));
    assert_eq!(hit(&s, 0), Some(40));
    s.players[0].bench = vec![
        mon(print("SSP", "57")),
        mon(charmander()),
        mon(print("30C", "34")),
        mon(print("30C", "53")),
    ];
    s.players[1].bench = vec![mon(print("SSP", "57"))];
    assert_eq!(hit(&s, 0), Some(160));
}

#[test]
fn drifblim_hurts_my_drifloon_and_drifblim_for_a_count() {
    // Drifblim SCR 61 Everyone Explode Now 50x per Drifloon and Drifblim in play (itself, two
    // Benched Drifloon = 150), then 30 damage to each of them (no Weakness); Charmander is spared.
    let drifloon = print("SCR", "60");
    let mut s = vs(print("SCR", "61"), &[Psychic], mon(dragapult()));
    s.players[0].bench = vec![mon(drifloon), mon(charmander()), mon(print("30C", "73"))];
    let game = attack(&s, 0);
    assert_eq!(hits(&game, 1), vec![(Some(dragapult()), 150)]);
    assert_eq!(damage_on(&game, 0, Slot::Active), 30);
    assert_eq!(damage_on(&game, 0, Slot::Bench(0)), 30);
    assert_eq!(damage_on(&game, 0, Slot::Bench(1)), 0);
    assert_eq!(damage_on(&game, 0, Slot::Bench(2)), 30);
    // The recoil comes after the damage to their Pokémon.
    let damage: Vec<u8> = game
        .state
        .events
        .iter()
        .filter(|e| e.kind == EventKind::Damage)
        .map(|e| e.player)
        .collect();
    assert_eq!(damage, vec![1, 0, 0, 0]);
    // A Benched Drifloon at 50 damage is Knocked Out by the 30 (70 HP), after the attack.
    let mut s2 = s.clone();
    s2.players[0].bench[0].damage = 50;
    let game = attack(&s2, 0);
    assert_eq!(hits(&game, 1), vec![(Some(dragapult()), 150)]);
    assert_eq!(game.state.players[0].bench.len(), 2);
    assert_eq!(game.state.players[0].discard, vec![drifloon]);
    // Alone (nothing else named Drifloon or Drifblim): 50 and only its own 30.
    s.players[0].bench = vec![mon(charmander())];
    let game = attack(&s, 0);
    assert_eq!(hits(&game, 1), vec![(Some(dragapult()), 50)]);
    assert_eq!(damage_on(&game, 0, Slot::Active), 30);
    assert_eq!(damage_on(&game, 0, Slot::Bench(0)), 0);
}

#[test]
fn circuit_cannon_counts_benched_charjabug() {
    // Vikavolt TEF 56 Circuit Cannon (index 1) 120+80 per Benched Charjabug (any printing): 280.
    let mut s = vs(print("TEF", "56"), &[Lightning; 2], mon(dragapult()));
    assert_eq!(hit(&s, 1), Some(120));
    s.players[0].bench = vec![
        mon(print("TEF", "55")),
        mon(charmander()),
        mon(print("SCR", "52")),
        mon(print("DRI", "75")),
    ];
    assert_eq!(hit(&s, 1), Some(280));
}

#[test]
fn vanguard_punch_hurts_this_pokemon_for_each_of_its_damage_counters() {
    // Palafin TEF 49 (150 HP): 130 damage, then 10 damage to itself for each damage counter on it.
    let hurt = |damage: u16| {
        let mut s = duel(print("TEF", "49"), &[Water]);
        s.players[0].active.as_mut().unwrap().damage = damage;
        s
    };
    let game = attack(&hurt(40), 0);
    assert_eq!(hits(&game, 1), vec![(Some(kangaskhan()), 130)]);
    assert_eq!(hits(&game, 0), vec![(Some(print("TEF", "49")), 40)]);
    assert_eq!(damage_on(&game, 0, Slot::Active), 80);
    // No damage counters: no damage to itself, no event.
    let game = attack(&hurt(0), 0);
    assert!(hits(&game, 0).is_empty());
    assert_eq!(damage_on(&game, 0, Slot::Active), 0);
    // 140 damage doubles to 280: Palafin Knocks itself Out, they take a Prize card.
    let mut s = hurt(140);
    s.players[0].bench = vec![mon(charmander())];
    let game = attack(&s, 0);
    assert!(game.state.players[0].discard.contains(&print("TEF", "49")));
    assert_eq!(game.state.players[1].prizes.len(), 5);
}

#[test]
fn blizzard_burst_hits_each_benched_pokemon_for_each_prize_card_they_took() {
    // Kyurem ex BLK 28 attack 2 (130): 10 to each of their Benched Pokémon per Prize card
    // they have taken, no Weakness (Charmander is weak to Water).
    let make = |taken: usize| {
        let mut s = duel(print("BLK", "28"), &[Water, Water, Water]);
        s.players[1].bench = vec![mon(charmander()), mon(froakie())];
        s.players[1].prizes = vec![water(); 6 - taken];
        s
    };
    let game = attack(&make(2), 1);
    assert_eq!(
        hits(&game, 1),
        vec![
            (Some(kangaskhan()), 130),
            (Some(charmander()), 20),
            (Some(froakie()), 20)
        ]
    );
    let game = attack(&make(5), 1);
    assert_eq!(hits(&game, 1)[1], (Some(charmander()), 50));
    // None taken: only the attack's own damage. Their Prize cards count, not mine.
    let mut s = make(0);
    s.players[0].prizes = vec![water(); 2];
    let game = attack(&s, 1);
    assert_eq!(hits(&game, 1), vec![(Some(kangaskhan()), 130)]);
}

#[test]
fn united_wings_counts_pokemon_with_that_attack_in_my_discard_pile() {
    // Dartrix SFA 4: 20 for each Pokémon in my discard pile that has the United Wings attack.
    let dartrix = print("SFA", "4");
    let mut s = vs(dartrix, &[Grass], dragapult_ex());
    s.players[0].discard = vec![dartrix, charmander(), dartrix, energy(Grass), froakie()];
    assert_eq!(hit(&s, 0), Some(40));
    // Only the other Dartrix cards count: the ones in play and in their discard pile don't.
    s.players[0].discard = vec![charmander(), energy(Grass)];
    s.players[1].discard = vec![dartrix];
    assert_eq!(hit(&s, 0), None);
    s.players[0].discard = vec![dartrix; 4];
    assert_eq!(hit(&s, 0), Some(80));
}

#[test]
fn explode_together_now_counts_koffing_and_weezing_of_both_players() {
    // Team Rocket's Weezing DRI 126: 40 for each Pokémon in play with "Koffing" or "Weezing"
    // in its name, the Active and the Bench of both players (itself included).
    let weezing = print("DRI", "126");
    let (koffing, galar_weezing, rocket_koffing) =
        (print("JTG", "91"), print("JTG", "92"), print("DRI", "125"));
    let mut s = vs(weezing, &[Darkness, Darkness], dragapult_ex());
    assert_eq!(hit(&s, 0), Some(40));
    s.players[0].bench = vec![mon(koffing), mon(charmander())];
    s.players[1].bench = vec![mon(rocket_koffing), mon(galar_weezing), mon(froakie())];
    assert_eq!(hit(&s, 0), Some(160));
    // The defender counts too; Pokémon in the discard pile or hand do not.
    s.players[1].active = Some(mon(koffing));
    s.players[0].discard = vec![koffing, weezing];
    s.players[0].hand = vec![koffing];
    assert_eq!(hit(&s, 0), Some(200));
    // Names without either word count nothing: the attacker alone.
    s.players[0].bench = vec![mon(charmander())];
    s.players[1].active = Some(mon(dragapult()));
    s.players[1].bench = vec![mon(froakie())];
    assert_eq!(hit(&s, 0), Some(40));
}
