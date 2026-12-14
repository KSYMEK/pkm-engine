//! Damage counts, multipliers and multi-target damage (templates in `src/templates/`).

use crate::common::*;
use pkm_engine::actions::Action;
use pkm_engine::cards::EnergyType::{
    Darkness, Fighting, Fire, Grass, Lightning, Metal, Psychic, Water,
};
use pkm_engine::cards::{CardId, EnergyType};
use pkm_engine::effects::PromptKind;
use pkm_engine::game::Game;
use pkm_engine::observe::effect_prompt;
use pkm_engine::state::{EventKind, InPlay, Slot, State};
use pkm_engine::testing::{energy, logged, options, print};

/// The attacker (with `types` attached) in the Active Spot against Mega Kangaskhan ex.
fn duel(card: CardId, types: &[EnergyType]) -> State {
    setup(with_energy(card, types), with_energy(kangaskhan(), &[]))
}

/// Plays attack `attack`; returns the game.
fn attack(s: &State, attack: u8) -> Game {
    let mut game = Game::from_state(s.clone(), 1);
    game.step(&Action::Attack(attack)).unwrap();
    game
}

/// The damage player 1's Active took from attack `index` (`None`: no Damage event on player 1).
fn hit(s: &State, index: u8) -> Option<i16> {
    let game = attack(s, index);
    let hits = logged(&game, EventKind::Damage);
    hits.iter().find(|d| d.0 == 1).map(|d| d.2)
}

fn ultra_ball() -> CardId {
    print("SVI", "196")
}

fn two_benched(s: &mut State) {
    s.players[0].bench = vec![InPlay::new(charmander(), 0), InPlay::new(charmander(), 0)];
}

#[test]
fn times_counts_set_the_damage() {
    // Beheeyem TEF 74 Cosmic Beatdown (20x) and Espeon ex 30C 70 Solar Beatdown (30x): 3 in play.
    let mut s = duel(print("TEF", "74"), &[Psychic]);
    two_benched(&mut s);
    assert_eq!(hit(&s, 0), Some(60));
    let mut s = duel(print("30C", "70"), &[Psychic, Water]);
    two_benched(&mut s);
    assert_eq!(hit(&s, 0), Some(90));
    // Glalie TWM 52 Damage Beat (20x) and Galarian Obstagoon ASC 132 Scarring Shout (70x): 5 counters.
    let mut s = duel(print("TWM", "52"), &[Water]);
    s.players[1].active.as_mut().unwrap().damage = 50;
    assert_eq!(hit(&s, 0), Some(100));
    let mut s = duel(print("ASC", "132"), &[Darkness, Water]);
    s.players[1].active.as_mut().unwrap().damage = 50;
    assert_eq!(hit(&s, 0), Some(350));
    // Dudunsparce ex JTG 121 Tenacious Tail: two of their Pokémon are ex.
    let mut s = duel(print("JTG", "121"), &[Water]);
    s.players[1].bench = vec![
        InPlay::new(print("SSP", "76"), 0),
        InPlay::new(charmander(), 0),
    ];
    assert_eq!(hit(&s, 0), Some(120));
    // Pecharunt ex SFA 39 Irritated Outburst: the opponent took 2 of THEIR prizes.
    let mut s = duel(print("SFA", "39"), &[Darkness, Darkness]);
    s.players[1].prizes.truncate(4);
    assert_eq!(hit(&s, 0), Some(120));
    // Mega Rayquaza ex DLR 84 Storm Emerald: Fire x3 and Lightning x1 on all of my Pokémon.
    let mut s = duel(print("DLR", "84"), &[Fire, Fire, Lightning]);
    s.players[0].bench = vec![with_energy(charmander(), &[Fire, Water])];
    assert_eq!(hit(&s, 0), Some(200));
    // N's Darmanitan JTG 27 Back Draft: 2 Basic Energy in their discard pile.
    let mut s = duel(print("JTG", "27"), &[Water, Water]);
    s.players[1].discard = vec![water(), water(), ultra_ball()];
    assert_eq!(hit(&s, 0), Some(60));
}

#[test]
fn zero_times_does_no_damage() {
    // Back Draft with no Basic Energy in the opponent's discard pile.
    let mut s = duel(print("JTG", "27"), &[Water, Water]);
    s.players[1].discard = vec![ultra_ball()];
    let game = attack(&s, 0);
    assert!(logged(&game, EventKind::Damage).is_empty());
    assert_eq!(game.state.turn, 4);
}

#[test]
fn bonus_per_count_adds_to_printed_damage() {
    // Teal Mask Ogerpon ex TWM 25 Myriad Leaf Shower: 3 + 2 Energy on both Active Pokémon.
    let s = setup(
        with_energy(print("TWM", "25"), &[Grass, Grass, Grass]),
        with_energy(kangaskhan(), &[Water, Water]),
    );
    assert_eq!(hit(&s, 0), Some(180));
    // Rabsca TEF 24 Psychic: 10 + 30 per Energy on their Active (Rabsca ex would add 90).
    let s = setup(
        with_energy(print("TEF", "24"), &[Grass]),
        with_energy(kangaskhan(), &[Water, Water]),
    );
    assert_eq!(hit(&s, 0), Some(70));
    // Koraidon ex TEF 120 Retribution Strike: 20 + 10 per damage counter on itself.
    let mut s = duel(print("TEF", "120"), &[Fire, Fighting]);
    s.players[0].active.as_mut().unwrap().damage = 50;
    assert_eq!(hit(&s, 0), Some(70));
    // Cinccino BLK 76 Do the Wave: 20 + 20 per Benched Pokémon of mine.
    let mut s = duel(print("BLK", "76"), &[Water]);
    two_benched(&mut s);
    assert_eq!(hit(&s, 0), Some(60));
}

#[test]
fn bellowing_thunder_discards_any_amount_of_basic_energy() {
    let make = || {
        let mut s = duel(print("TEF", "123"), &[Lightning, Fighting]);
        s.players[0].bench = vec![with_energy(charmander(), &[Fire])];
        Game::from_state(s, 1)
    };
    let mut game = make();
    game.step(&Action::Attack(1)).unwrap();
    assert_eq!(
        game.legal_actions(),
        vec![mine(Slot::Active), mine(Slot::Bench(0)), Action::Done]
    );
    assert_eq!(
        effect_prompt(&game.state).unwrap().kind,
        PromptKind::DiscardEnergy
    );
    game.step(&mine(Slot::Active)).unwrap();
    let mut both = vec![energy(Lightning), energy(Fighting)];
    both.sort();
    let choices: Vec<Action> = both.into_iter().map(Action::ChooseCard).collect();
    assert_eq!(game.legal_actions(), choices);
    game.step(&Action::ChooseCard(energy(Lightning))).unwrap();
    game.step(&mine(Slot::Bench(0))).unwrap();
    game.step(&Action::ChooseCard(energy(Fire))).unwrap();
    game.step(&Action::Done).unwrap();
    assert_eq!(hits(&game, 1), vec![(Some(kangaskhan()), 140)]);
    assert_eq!(game.state.players[0].discard.len(), 2);
    assert_eq!(game.state.turn, 4);

    // Done at once: nothing is discarded and no damage is dealt.
    let mut game = make();
    game.step(&Action::Attack(1)).unwrap();
    game.step(&Action::Done).unwrap();
    assert!(logged(&game, EventKind::Damage).is_empty());
    assert!(game.state.players[0].discard.is_empty());
    assert_eq!(
        game.state.players[0].active.as_ref().unwrap().energy.len(),
        2
    );
    assert_eq!(game.state.turn, 4);
}

#[test]
fn extra_target_templates() {
    // Iron Valiant TEF 79 Gemini Laser: 20, then 20 to a chosen Benched Pokémon of theirs.
    let mut s = duel(print("TEF", "79"), &[Water]);
    s.players[1].bench = vec![InPlay::new(charmander(), 0), InPlay::new(froakie(), 0)];
    let mut game = attack(&s, 0);
    assert_eq!(
        game.legal_actions(),
        vec![theirs(Slot::Bench(0)), theirs(Slot::Bench(1))]
    );
    game.step(&theirs(Slot::Bench(0))).unwrap();
    assert_eq!(
        hits(&game, 1),
        vec![(Some(kangaskhan()), 20), (Some(charmander()), 20)]
    );
    // Regice JTG 42 Blizzard: 90, then 10 to each of their Benched Pokémon.
    let mut s = duel(print("JTG", "42"), &[Water, Water, Water]);
    s.players[1].bench = vec![InPlay::new(charmander(), 0), InPlay::new(froakie(), 0)];
    let game = attack(&s, 1);
    assert_eq!(
        hits(&game, 1),
        vec![
            (Some(kangaskhan()), 90),
            (Some(charmander()), 10),
            (Some(froakie()), 10)
        ]
    );
    // Sandslash TWM 98 Earthquake: 10 to each of my Benched Pokémon; Tera takes nothing.
    let mut s = duel(print("TWM", "98"), &[Fighting, Water]);
    s.players[0].bench = vec![
        InPlay::new(charmander(), 0),
        InPlay::new(print("TWM", "25"), 0),
    ];
    let game = attack(&s, 1);
    assert_eq!(hits(&game, 0), vec![(Some(charmander()), 10)]);
    // Cinderace ex PR-SV 163 Garnet Volley: 180 to any one of their Pokémon.
    let ogerpon = print("TWM", "25");
    let scyther = print("TEF", "1"); // Grass, weak to Fire; no Ability (Rabsca would shield its Bench)
    let mut s = duel(print("PR-SV", "163"), &[Fire, Fighting, Darkness]);
    s.players[1].bench = vec![InPlay::new(scyther, 0), InPlay::new(ogerpon, 0)];
    let mut game = attack(&s, 1);
    assert_eq!(
        game.legal_actions(),
        vec![
            theirs(Slot::Active),
            theirs(Slot::Bench(0)),
            theirs(Slot::Bench(1))
        ]
    );
    // A Benched Pokémon weak to Fire takes no Weakness; a Benched Tera takes nothing.
    game.step(&theirs(Slot::Bench(0))).unwrap();
    assert_eq!(hits(&game, 1), vec![(Some(scyther), 180)]);
    let mut game = attack(&s, 1);
    game.step(&theirs(Slot::Bench(1))).unwrap();
    assert!(hits(&game, 1).is_empty());
    // Articuno 30C 18 Hail: 30 to each of their Pokémon; Charmander (Active, weak to Water) takes
    // Weakness, the Benched Froakie does not.
    let mut s = setup(
        with_energy(print("30C", "18"), &[Water, Water, Water]),
        InPlay::new(charmander(), 0),
    );
    s.players[1].bench = vec![InPlay::new(froakie(), 0)];
    let game = attack(&s, 0);
    assert_eq!(
        hits(&game, 1),
        vec![(Some(charmander()), 60), (Some(froakie()), 30)]
    );
}

#[test]
fn flamebody_cannon_discards_and_hits_the_bench() {
    // N's Darmanitan JTG 27: 90, discard all Energy, 90 to a chosen Benched Pokémon.
    let mut s = duel(print("JTG", "27"), &[Fire, Fire, Water]);
    s.players[1].bench = vec![InPlay::new(froakie(), 0)];
    let mut game = attack(&s, 1);
    assert_eq!(game.legal_actions(), vec![theirs(Slot::Bench(0))]);
    game.step(&theirs(Slot::Bench(0))).unwrap();
    assert_eq!(
        hits(&game, 1),
        vec![(Some(kangaskhan()), 90), (Some(froakie()), 90)]
    );
    assert!(
        game.state.players[0]
            .active
            .as_ref()
            .unwrap()
            .energy
            .is_empty()
    );
}

fn bench_of(s: &mut State, mons: Vec<InPlay>) {
    s.players[0].bench = mons;
}

#[test]
fn rocket_rush_counts_team_rocket_pokemon() {
    // Team Rocket's Spidops DRI 20 (30x), Team Rocket's Zubat DRI 120 on the Bench; a Charmander does not count.
    let mut s = duel(print("DRI", "20"), &[Grass, Water]);
    bench_of(
        &mut s,
        vec![
            InPlay::new(print("DRI", "120"), 0),
            InPlay::new(charmander(), 0),
        ],
    );
    assert_eq!(hit(&s, 0), Some(60));
}

#[test]
fn erasure_ball_discards_bench_energy_for_bonus() {
    // Team Rocket's Mewtwo ex DRI 81: 160 + 60 for each Energy card discarded from the Bench (up to 2).
    // Power Saver: it can't attack without 4 Team Rocket's Pokémon in play (Zubat DRI 120).
    let zubat = print("DRI", "120");
    let make = || {
        let mut s = duel(print("DRI", "81"), &[Psychic, Psychic, Water]);
        bench_of(
            &mut s,
            vec![
                with_energy(zubat, &[Fire, Fire]),
                with_energy(zubat, &[Water]),
                with_energy(zubat, &[]),
            ],
        );
        Game::from_state(s, 1)
    };
    let mut game = make();
    game.step(&Action::Attack(0)).unwrap();
    // Only the Benched Pokémon are offered, never the Active.
    assert_eq!(
        game.legal_actions(),
        vec![mine(Slot::Bench(0)), mine(Slot::Bench(1)), Action::Done]
    );
    game.step(&mine(Slot::Bench(0))).unwrap();
    game.step(&Action::ChooseCard(energy(Fire))).unwrap();
    game.step(&mine(Slot::Bench(1))).unwrap();
    game.step(&Action::ChooseCard(energy(Water))).unwrap();
    // The cap of 2 ends the question without a Done.
    assert_eq!(hits(&game, 1), vec![(Some(kangaskhan()), 280)]);
    assert_eq!(game.state.players[0].discard.len(), 2);
    assert_eq!(game.state.turn, 4);

    // One card, then Done: 220. Done at once: 160.
    let mut game = make();
    game.step(&Action::Attack(0)).unwrap();
    game.step(&mine(Slot::Bench(0))).unwrap();
    game.step(&Action::ChooseCard(energy(Fire))).unwrap();
    game.step(&Action::Done).unwrap();
    assert_eq!(hits(&game, 1), vec![(Some(kangaskhan()), 220)]);
    let mut game = make();
    game.step(&Action::Attack(0)).unwrap();
    game.step(&Action::Done).unwrap();
    assert_eq!(hits(&game, 1), vec![(Some(kangaskhan()), 160)]);
    assert!(game.state.players[0].discard.is_empty());

    // No Energy on the Bench: no question.
    let mut s = duel(print("DRI", "81"), &[Psychic, Psychic, Water]);
    bench_of(&mut s, vec![InPlay::new(zubat, 0); 3]);
    assert_eq!(hit(&s, 0), Some(160));
}

#[test]
fn fossil_beatdown_counts_antique_pokemon_on_the_bench() {
    // Relicanth PBL 17: 10 + 30 for each Benched Pokémon with "Antique" in its name (Cover Fossil SCR 129).
    let mut s = duel(print("PBL", "17"), &[Lightning]);
    bench_of(
        &mut s,
        vec![
            InPlay::new(print("SCR", "129"), 0),
            InPlay::new(charmander(), 0),
        ],
    );
    assert_eq!(hit(&s, 0), Some(40));
}

#[test]
fn jewel_breaker_needs_a_tera_defender() {
    // Regigigas PRE 86: 100, +230 against a Tera Active (Terapagos ex PRE 92).
    let attacker = with_energy(print("PRE", "86"), &[Water, Water, Water, Water]);
    let mut s = setup(attacker.clone(), InPlay::new(print("PRE", "92"), 0));
    s.players[1].bench = vec![InPlay::new(froakie(), 0)];
    let game = attack(&s, 0);
    assert_eq!(hits(&game, 1), vec![(Some(print("PRE", "92")), 330)]);
    let s = setup(attacker, with_energy(kangaskhan(), &[]));
    assert_eq!(hit(&s, 0), Some(100));
}

#[test]
fn shining_blaze_needs_a_tera_pokemon_on_the_bench() {
    // Ho-Oh SSP 19: 100, +100 with a Tera Pokémon on your Bench (Terapagos ex PRE 92).
    let mut s = duel(print("SSP", "19"), &[Fire, Fire, Water]);
    bench_of(&mut s, vec![InPlay::new(print("PRE", "92"), 0)]);
    assert_eq!(hit(&s, 1), Some(200));
    bench_of(&mut s, vec![InPlay::new(charmander(), 0)]);
    assert_eq!(hit(&s, 1), Some(100));
}

#[test]
fn voltaic_chain_counts_lightning_on_iono_pokemon() {
    // Iono's Voltorb JTG 47: 20 + 20 for each Lightning Energy on your Iono's Pokémon (Iono's Wattrel JTG 54).
    let mut s = duel(print("JTG", "47"), &[Lightning, Lightning]);
    bench_of(
        &mut s,
        vec![
            with_energy(print("JTG", "54"), &[Lightning, Water]),
            with_energy(charmander(), &[Lightning, Lightning]),
        ],
    );
    assert_eq!(hit(&s, 0), Some(80));
}

#[test]
fn horrifying_revenge_needs_a_hop_pokemon_ko_by_attack() {
    // Hop's Trevenant ASC 96: 30, +100 when a Hop's Pokémon (Hop's Wooloo JTG 135) was Knocked Out by
    // damage from an attack during the opponent's last turn.
    let wooloo = print("JTG", "135");
    let mut s = duel(print("ASC", "96"), &[Water]);
    assert_eq!(hit(&s, 0), Some(30));
    s.ko_attack_cards_last[0] = vec![charmander()];
    assert_eq!(hit(&s, 0), Some(30));
    s.ko_attack_cards_last[0] = vec![wooloo];
    assert_eq!(hit(&s, 0), Some(130));
    s.ko_attack_cards_last[0] = Vec::new();
    s.ko_cards_last[0] = vec![wooloo];
    assert_eq!(hit(&s, 0), Some(30));
}

#[test]
fn raging_charge_counts_damaged_tauros() {
    // Paldean Tauros PFL 48 (40x): itself and a Tauros SCR 112 on the Bench, both damaged; a damaged
    // Charmander and an undamaged Tauros do not count.
    let mut s = setup(
        with_energy(print("PFL", "48"), &[Fighting]),
        with_energy(dragapult(), &[]),
    );
    s.players[0].active.as_mut().unwrap().damage = 10;
    let mut tauros = InPlay::new(print("SCR", "112"), 0);
    tauros.damage = 20;
    let mut hurt = InPlay::new(charmander(), 0);
    hurt.damage = 20;
    bench_of(
        &mut s,
        vec![tauros, hurt, InPlay::new(print("DRI", "152"), 0)],
    );
    assert_eq!(hit(&s, 0), Some(80));
}

#[test]
fn lively_needles_after_a_heal_this_turn() {
    // Maractus BLK 8: 20, +100 if it was healed during this turn (Cook TWM 147 heals the Active).
    let potion = print("TWM", "147");
    let mut s = duel(print("BLK", "8"), &[Grass]);
    s.players[0].hand = vec![potion];
    s.players[0].active.as_mut().unwrap().damage = 30;
    let mut game = Game::from_state(s.clone(), 1);
    game.step(&Action::PlayTrainer(potion)).unwrap();
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(hits(&game, 1), vec![(Some(kangaskhan()), 120)]);
    // Damaged but not healed.
    assert_eq!(hit(&s, 0), Some(20));
}

#[test]
fn both_benches_take_damage_from_sky_wave_and_disperse_drool() {
    // Emolga TWM 69 Sky Wave (10 + 10) and Gloom PFL 2 Disperse Drool (20 + 20): every Benched
    // Pokémon of both players, no Weakness; a Benched Tera takes nothing.
    let tera = print("TWM", "25");
    for (card, main, extra) in [(print("TWM", "69"), 10, 10), (print("PFL", "2"), 20, 20)] {
        let mut s = duel(card, &[Lightning, Grass]);
        s.players[0].bench = vec![InPlay::new(charmander(), 0), InPlay::new(tera, 0)];
        s.players[1].bench = vec![InPlay::new(charmander(), 0), InPlay::new(froakie(), 0)];
        let game = attack(&s, 0);
        assert_eq!(
            hits(&game, 1),
            vec![
                (Some(kangaskhan()), main),
                (Some(charmander()), extra),
                (Some(froakie()), extra)
            ]
        );
        assert_eq!(hits(&game, 0), vec![(Some(charmander()), extra)]);
        assert_eq!(game.state.turn, 4);

        // No Benched Pokémon anywhere: just the attack's damage.
        s.players[0].bench.clear();
        s.players[1].bench.clear();
        let game = attack(&s, 0);
        assert_eq!(hits(&game, 1), vec![(Some(kangaskhan()), main)]);
        assert!(hits(&game, 0).is_empty());
    }
}

#[test]
fn wide_blast_hits_each_benched_pokemon_without_weakness() {
    // Salamence ex JTG 114 Wide Blast: 50 to each of their Benched Pokémon (Charmander is weak to
    // Water, a Benched Tera takes nothing), none to the Active, which stays unhurt.
    let mut s = duel(print("JTG", "114"), &[Fire, Water, Water]);
    s.players[1].bench = vec![
        InPlay::new(charmander(), 0),
        InPlay::new(froakie(), 0),
        InPlay::new(print("TWM", "25"), 0),
    ];
    let game = attack(&s, 0);
    assert_eq!(
        hits(&game, 1),
        vec![(Some(charmander()), 50), (Some(froakie()), 50)]
    );
    assert!(hits(&game, 0).is_empty());
    assert_eq!(game.state.turn, 4);
    // No Benched Pokémon: nothing happens.
    s.players[1].bench.clear();
    let game = attack(&s, 0);
    assert!(hits(&game, 1).is_empty());
    assert_eq!(game.state.turn, 4);
}

#[test]
fn voltaic_hammer_discards_any_basic_energy_for_damage() {
    // Electivire DLR 31 Voltaic Hammer (index 1): 60 for each Basic Energy card discarded.
    let spiky = print("JTG", "159");
    let mut s = duel(print("DLR", "31"), &[Lightning, Lightning, Fire, Water]);
    s.players[0].active.as_mut().unwrap().energy.push(spiky);
    let mut game = attack(&s, 1);
    // Basic Energy only (the Special Energy is not offered); `Done` is always there.
    let mut basics = vec![energy(Lightning), energy(Fire), energy(Water)];
    basics.sort();
    assert_eq!(options(&game), (basics, true));
    assert_eq!(
        effect_prompt(&game.state).map(|p| (p.kind, p.count)),
        Some((PromptKind::DiscardEnergy, 0))
    );
    game.step(&Action::ChooseCard(energy(Fire))).unwrap();
    game.step(&Action::ChooseCard(energy(Lightning))).unwrap();
    assert_eq!(
        effect_prompt(&game.state).map(|p| (p.kind, p.count)),
        Some((PromptKind::DiscardEnergy, 2))
    );
    game.step(&Action::Done).unwrap();
    assert_eq!(hits(&game, 1), vec![(Some(kangaskhan()), 120)]);
    assert_eq!(game.state.players[0].discard.len(), 2);
    let left = game.state.players[0]
        .active
        .as_ref()
        .unwrap()
        .energy
        .clone();
    assert_eq!(left.len(), 3);
    assert!(left.contains(&spiky));
    assert_eq!(game.state.turn, 4);

    // Every Basic Energy: 4 x 60; the Special Energy stays.
    let mut game = attack(&s, 1);
    for e in [
        energy(Fire),
        energy(Water),
        energy(Lightning),
        energy(Lightning),
    ] {
        game.step(&Action::ChooseCard(e)).unwrap();
    }
    // Nothing left to discard ends the question by itself.
    assert_eq!(hit_of(&game), Some(240));
    assert_eq!(game.state.turn, 4);

    // `Done` at once: nothing is discarded and no damage is dealt.
    let mut game = attack(&s, 1);
    game.step(&Action::Done).unwrap();
    assert_eq!(hit_of(&game), None);
    assert!(game.state.players[0].discard.is_empty());
    assert_eq!(game.state.turn, 4);
}

/// The damage player 1's Active took (`None`: no Damage event on player 1).
fn hit_of(game: &Game) -> Option<i16> {
    let hits = logged(game, EventKind::Damage);
    hits.iter().find(|d| d.0 == 1).map(|d| d.2)
}

#[test]
fn discard_up_to_energy_from_this_pokemon_counts_for_damage() {
    // Scizor ex TEF 111 Cross Breaker (index 1): up to 2 Metal Energy, 120 for each.
    let mut s = duel(print("TEF", "111"), &[Metal, Metal, Metal, Fire]);
    let game = attack(&s, 1);
    // Only Metal Energy is offered; `Done` always.
    assert_eq!(options(&game), (vec![energy(Metal)], true));
    assert_eq!(
        effect_prompt(&game.state).map(|p| (p.kind, p.count)),
        Some((PromptKind::DiscardEnergy, 0))
    );
    let mut game = attack(&s, 1);
    game.step(&Action::ChooseCard(energy(Metal))).unwrap();
    game.step(&Action::Done).unwrap();
    assert_eq!(hits(&game, 1), vec![(Some(kangaskhan()), 120)]);
    assert_eq!(game.state.players[0].discard, vec![energy(Metal)]);
    // The limit of 2 ends the question by itself: 240.
    let mut game = attack(&s, 1);
    game.step(&Action::ChooseCard(energy(Metal))).unwrap();
    game.step(&Action::ChooseCard(energy(Metal))).unwrap();
    assert_eq!(hits(&game, 1), vec![(Some(kangaskhan()), 240)]);
    let left = game.state.players[0]
        .active
        .as_ref()
        .unwrap()
        .energy
        .clone();
    assert_eq!(left, vec![energy(Metal), energy(Fire)]);
    assert_eq!(game.state.turn, 4);
    // `Done` at once: nothing is discarded, no damage.
    let mut game = attack(&s, 1);
    game.step(&Action::Done).unwrap();
    assert_eq!(hit_of(&game), None);
    assert!(game.state.players[0].discard.is_empty());
    assert_eq!(game.state.turn, 4);

    // Ethan's Magcargo DRI 36 Lava Burst (index 0): up to 5 Fire Energy, 70 for each.
    s = duel(print("DRI", "36"), &[Fire, Fire, Fire, Fire, Water]);
    let mut game = attack(&s, 0);
    assert_eq!(options(&game), (vec![energy(Fire)], true));
    for _ in 0..3 {
        game.step(&Action::ChooseCard(energy(Fire))).unwrap();
    }
    game.step(&Action::Done).unwrap();
    assert_eq!(hits(&game, 1), vec![(Some(kangaskhan()), 210)]);
    let left = game.state.players[0]
        .active
        .as_ref()
        .unwrap()
        .energy
        .clone();
    assert_eq!(left, vec![energy(Fire), energy(Water)]);
    // Every Fire Energy goes (4 x 70); the Water stays and nothing more is asked.
    let mut game = attack(&s, 0);
    for _ in 0..4 {
        game.step(&Action::ChooseCard(energy(Fire))).unwrap();
    }
    assert_eq!(hit_of(&game), Some(280));
    assert_eq!(game.state.turn, 4);
}

#[test]
fn spill_the_tea_discards_up_to_3_grass_energy_from_my_pokemon_for_70_each() {
    // Sinistcha TWM 22 Spill the Tea (index 1, [G], 70 for each).
    let grass = energy(Grass);
    let mut s = duel(print("TWM", "22"), &[Grass, Grass]);
    s.players[0].bench = vec![with_energy(charmander(), &[Grass, Grass, Fire])];
    let mut game = attack(&s, 1);
    // A Pokémon with Grass Energy, then one of its cards; `Done` between cards.
    assert_eq!(
        game.legal_actions(),
        vec![mine(Slot::Active), mine(Slot::Bench(0)), Action::Done]
    );
    game.step(&mine(Slot::Bench(0))).unwrap();
    assert_eq!(options(&game), (vec![grass], false));
    game.step(&Action::ChooseCard(grass)).unwrap();
    game.step(&mine(Slot::Active)).unwrap();
    game.step(&Action::ChooseCard(grass)).unwrap();
    assert_eq!(
        effect_prompt(&game.state).map(|p| (p.kind, p.count, p.max)),
        Some((PromptKind::DiscardEnergy, 2, 3))
    );
    game.step(&Action::Done).unwrap();
    assert_eq!(hits(&game, 1), vec![(Some(kangaskhan()), 140)]);
    assert_eq!(game.state.players[0].discard, vec![grass, grass]);
    let left = &game.state.players[0].bench[0].energy;
    assert_eq!(left, &vec![grass, energy(Fire)]);
    // The third card ends the question: 210, with no `Done`.
    let mut game = attack(&s, 1);
    game.step(&mine(Slot::Active)).unwrap();
    game.step(&Action::ChooseCard(grass)).unwrap();
    game.step(&mine(Slot::Active)).unwrap();
    game.step(&Action::ChooseCard(grass)).unwrap();
    game.step(&mine(Slot::Bench(0))).unwrap();
    game.step(&Action::ChooseCard(grass)).unwrap();
    assert_eq!(hits(&game, 1), vec![(Some(kangaskhan()), 210)]);
    assert_eq!(game.state.turn, 4);
    // `Done` at once: nothing is discarded, no damage.
    let mut game = attack(&s, 1);
    game.step(&Action::Done).unwrap();
    assert!(hits(&game, 1).is_empty());
    assert!(game.state.players[0].discard.is_empty());
    // Only one Grass Energy in play: it is asked once, then nothing is left to ask.
    let mut one = s.clone();
    one.players[0].active.as_mut().unwrap().energy = vec![grass];
    one.players[0].bench.clear();
    let mut game = attack(&one, 1);
    game.step(&mine(Slot::Active)).unwrap();
    game.step(&Action::ChooseCard(grass)).unwrap();
    assert_eq!(hits(&game, 1), vec![(Some(kangaskhan()), 70)]);
    assert_eq!(game.state.turn, 4);
}
