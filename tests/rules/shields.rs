//! Damage shields of the defender: Abilities, Tools and Stadiums (step 4 of the damage path),
//! "do N less" of the defending Active (step 2) and surviving at full HP (step 6).

use crate::common::*;
use pkm_engine::actions::Action;
use pkm_engine::cards::EnergyType::{Darkness, Fire, Lightning, Metal, Psychic, Water};
use pkm_engine::cards::{CardId, EnergyType};
use pkm_engine::effects::{Filter, MarkerKind};
use pkm_engine::game::Game;
use pkm_engine::state::{EventKind, InPlay, Marker, Rotation, Slot, State};
use pkm_engine::testing::{blank_state, coin_seed, energy, in_main, logged, print};

fn turtwig() -> CardId {
    print("TEF", "10")
}

fn cetitan() -> CardId {
    print("SSP", "54")
}

fn pyroar() -> CardId {
    print("MEG", "24")
}

/// Crustle DRI 12: Mysterious Rock Inn (no damage from Pokémon ex).
fn rock_inn_crustle() -> CardId {
    print("DRI", "12")
}

fn metagross() -> CardId {
    print("CRI", "61")
}

fn haban() -> CardId {
    print("PRE", "111")
}

fn full_metal_lab() -> CardId {
    print("TEF", "148")
}

fn neutralization_zone() -> CardId {
    print("SFA", "60")
}

/// Dragapult ex ready to use Jet Headbutt (70).
fn jet() -> InPlay {
    with_energy(dragapult(), &[Water])
}

/// Charmander ready to use Fire Claws (30).
fn claws() -> InPlay {
    with_energy(charmander(), &[Fire, Fire])
}

/// Latias ex ready to use Eon Blade (200).
fn blade() -> InPlay {
    with_energy(latias(), &[Psychic; 3])
}

/// Fezandipiti ex ready to use Cruel Arrow (100 to 1 chosen Pokémon).
fn arrow() -> InPlay {
    with_energy(fezandipiti(), &[Water; 3])
}

fn holding(card: CardId, tool: CardId) -> InPlay {
    let mut mon = InPlay::new(card, 0);
    mon.tools = vec![tool];
    mon
}

/// Player 0's `attacker` uses attack `index` on player 1's Active `defender`, with `stadium`
/// (card, owner) in play.
fn attack(attacker: InPlay, index: u8, defender: InPlay, stadium: Option<(CardId, usize)>) -> Game {
    let mut s = setup(attacker, defender);
    s.stadium = stadium;
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(index)).unwrap();
    game
}

/// Damage events against player 1 after player 0's `attacker` hit the Active `defender`.
fn dealt(attacker: InPlay, index: u8, defender: InPlay) -> Vec<(Option<CardId>, i16)> {
    hits(&attack(attacker, index, defender, None), 1)
}

/// Player 0's Cruel Arrow at their `target` (Active `defender`, Bench `bench`).
fn arrow_at(defender: InPlay, bench: Vec<InPlay>, target: Slot) -> Game {
    let mut s = setup(arrow(), defender);
    s.players[1].bench = bench;
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(0)).unwrap();
    game.step(&theirs(target)).unwrap();
    game
}

/// Player 1's Damage and Discard events, in order, as (kind, card).
fn damage_then_discard(game: &Game) -> Vec<(EventKind, Option<CardId>)> {
    game.state
        .events
        .iter()
        .filter(|e| e.player == 1 && matches!(e.kind, EventKind::Damage | EventKind::Discard))
        .map(|e| (e.kind, e.card))
        .collect()
}

fn their_tool(game: &Game) -> Option<CardId> {
    game.state.players[1]
        .active
        .as_ref()
        .unwrap()
        .tools
        .first()
        .copied()
}

#[test]
fn takes_less_abilities_reduce_after_weakness() {
    // Turtwig TEF 10 Solid Shell (20 less), Cetitan SSP 54 Solid Body (30 less).
    let turtwig_mon = InPlay::new(turtwig(), 0);
    assert_eq!(
        dealt(jet(), 0, turtwig_mon.clone()),
        vec![(Some(turtwig()), 50)]
    );
    assert_eq!(
        dealt(jet(), 0, InPlay::new(cetitan(), 0)),
        vec![(Some(cetitan()), 40)]
    );
    // Turtwig is weak to Fire: (30 × 2) − 20.
    assert_eq!(dealt(claws(), 0, turtwig_mon), vec![(Some(turtwig()), 40)]);
}

#[test]
fn opponent_active_deals_less_before_weakness() {
    // Their Active Pyroar MEG 24 (30 less, weak to Water): Rain Splash (20 − 30 → 0) × 2.
    let pyroar_mon = InPlay::new(pyroar(), 0);
    let splash = with_energy(froakie(), &[Water, Water]);
    assert!(dealt(splash, 0, pyroar_mon.clone()).is_empty());
    assert_eq!(
        dealt(jet(), 0, pyroar_mon.clone()),
        vec![(Some(pyroar()), 40)]
    );
    // Pikachu 30C 28 Lonely Gaze (20 less).
    let pikachu = print("30C", "28");
    assert_eq!(
        dealt(jet(), 0, InPlay::new(pikachu, 0)),
        vec![(Some(pikachu), 50)]
    );
    // Cruel Arrow: 100 − 30 into Pyroar itself, and into their Benched Charmander too
    // (https://compendium.pokegym.net/ruling/158/).
    let bench = vec![InPlay::new(charmander(), 0)];
    let game = arrow_at(pyroar_mon.clone(), bench.clone(), Slot::Active);
    assert_eq!(hits(&game, 1), vec![(Some(pyroar()), 70)]);
    let game = arrow_at(pyroar_mon, bench, Slot::Bench(0));
    assert_eq!(hits(&game, 1), vec![(Some(charmander()), 70)]);
}

#[test]
fn crustle_and_friends_prevent_damage_by_attacker_kind() {
    // Crustle DRI 12 (and Sylveon PRE 40, the same text): nothing from a Pokémon ex.
    let crustle = InPlay::new(rock_inn_crustle(), 0);
    assert!(dealt(jet(), 0, crustle.clone()).is_empty());
    assert_eq!(
        dealt(claws(), 0, crustle.clone()),
        vec![(Some(rock_inn_crustle()), 60)]
    );
    let game = arrow_at(InPlay::new(charmander(), 0), vec![crustle], Slot::Bench(0));
    assert!(hits(&game, 1).is_empty());
    let sylveon = print("PRE", "40");
    assert!(dealt(jet(), 0, InPlay::new(sylveon, 0)).is_empty());
    assert_eq!(
        dealt(claws(), 0, InPlay::new(sylveon, 0)),
        vec![(Some(sylveon), 30)]
    );

    // Farigiraf ex TEF 108: nothing from a Basic Pokémon ex; a Stage 2 ex still hits.
    let farigiraf = print("TEF", "108");
    assert!(dealt(blade(), 0, InPlay::new(farigiraf, 0)).is_empty());
    assert_eq!(
        dealt(jet(), 0, InPlay::new(farigiraf, 0)),
        vec![(Some(farigiraf), 70)]
    );

    // Cornerstone Mask Ogerpon ex TWM 112: nothing from a Pokémon with an Ability (Skyliner).
    let ogerpon = print("TWM", "112");
    assert!(dealt(blade(), 0, InPlay::new(ogerpon, 0)).is_empty());
    assert_eq!(
        dealt(claws(), 0, InPlay::new(ogerpon, 0)),
        vec![(Some(ogerpon), 30)]
    );
}

#[test]
fn flower_curtain_protects_benched_pokemon_without_a_rule_box() {
    // Their Bench [Shaymin DRI 10, Charmander, Latias ex], their Active Froakie.
    let shaymin = print("DRI", "10");
    let bench = vec![
        InPlay::new(shaymin, 0),
        InPlay::new(charmander(), 0),
        InPlay::new(latias(), 0),
    ];
    let froakie_mon = InPlay::new(froakie(), 0);
    for b in [0, 1] {
        let game = arrow_at(froakie_mon.clone(), bench.clone(), Slot::Bench(b));
        assert!(hits(&game, 1).is_empty());
    }
    let game = arrow_at(froakie_mon, bench, Slot::Bench(2));
    assert_eq!(hits(&game, 1), vec![(Some(latias()), 100)]);

    // Shaymin Active still protects the Benched Charmander, but not itself.
    let shaymin_mon = InPlay::new(shaymin, 0);
    let bench = vec![InPlay::new(charmander(), 0)];
    let game = arrow_at(shaymin_mon.clone(), bench.clone(), Slot::Bench(0));
    assert!(hits(&game, 1).is_empty());
    let game = arrow_at(shaymin_mon, bench, Slot::Active);
    assert_eq!(hits(&game, 1), vec![(Some(shaymin), 100)]);
}

#[test]
fn full_hp_pokemon_survive_with_ten_hp() {
    // Crustle BLK 52 Sturdy (150 HP): Eon Blade 200 leaves it at 10 HP.
    let crustle = print("BLK", "52");
    let game = attack(blade(), 0, InPlay::new(crustle, 0), None);
    assert_eq!(hits(&game, 1), vec![(Some(crustle), 140)]);
    assert!(logged(&game, EventKind::KnockOut).is_empty());
    // Pikachu ex SSP 57 Resolute Heart (the same text, 200 HP).
    let pikachu = print("SSP", "57");
    let game = attack(blade(), 0, InPlay::new(pikachu, 0), None);
    assert_eq!(hits(&game, 1), vec![(Some(pikachu), 190)]);
    assert!(logged(&game, EventKind::KnockOut).is_empty());
    // Without full HP it is Knocked Out.
    let mut hurt = InPlay::new(crustle, 0);
    hurt.damage = 10;
    let game = attack(blade(), 0, hurt, None);
    assert_eq!(hits(&game, 1), vec![(Some(crustle), 200)]);
    assert_eq!(logged(&game, EventKind::KnockOut).len(), 1);

    // Survival Brace TWM 164 on Charmander (80 HP): 70 damage, then the Brace is discarded.
    let brace = print("TWM", "164");
    let game = attack(blade(), 0, holding(charmander(), brace), None);
    assert_eq!(hits(&game, 1), vec![(Some(charmander()), 70)]);
    assert!(logged(&game, EventKind::KnockOut).is_empty());
    assert_eq!(
        damage_then_discard(&game),
        vec![
            (EventKind::Damage, Some(charmander())),
            (EventKind::Discard, Some(brace))
        ]
    );
    assert_eq!(logged(&game, EventKind::Discard), vec![(1, Some(brace), 0)]);
    assert_eq!(their_tool(&game), None);
    assert!(game.state.players[1].discard.contains(&brace));
}

#[test]
fn berries_take_sixty_less_from_their_type_then_go() {
    // Haban Berry PRE 111 (Dragon) on Charmander: Jet Headbutt 70 − 60, then discarded.
    let game = attack(jet(), 0, holding(charmander(), haban()), None);
    assert_eq!(hits(&game, 1), vec![(Some(charmander()), 10)]);
    assert_eq!(
        damage_then_discard(&game),
        vec![
            (EventKind::Damage, Some(charmander())),
            (EventKind::Discard, Some(haban()))
        ]
    );
    assert_eq!(their_tool(&game), None);
    assert!(game.state.players[1].discard.contains(&haban()));

    // Colbur Berry SSP 168 (Darkness) does nothing against a Dragon and stays.
    let colbur = print("SSP", "168");
    let game = attack(jet(), 0, holding(charmander(), colbur), None);
    assert_eq!(hits(&game, 1), vec![(Some(charmander()), 70)]);
    assert_eq!(their_tool(&game), Some(colbur));
    assert!(logged(&game, EventKind::Discard).is_empty());

    // Passho Berry SSP 184 (Water): Froakie's Rain Splash 40 after Weakness − 60 → 0.
    let passho = print("SSP", "184");
    let splash = with_energy(froakie(), &[Water, Water]);
    let game = attack(splash, 0, holding(charmander(), passho), None);
    assert!(hits(&game, 1).is_empty());
    assert_eq!(
        logged(&game, EventKind::Discard),
        vec![(1, Some(passho), 0)]
    );
    assert_eq!(their_tool(&game), None);
}

#[test]
fn stadiums_lower_damage_by_type_or_name() {
    // Full Metal Lab (mine or theirs): Metal Pokémon take 30 less.
    let lab = Some((full_metal_lab(), 1));
    let game = attack(jet(), 0, InPlay::new(metagross(), 0), lab);
    assert_eq!(hits(&game, 1), vec![(Some(metagross()), 40)]);
    let game = attack(jet(), 0, InPlay::new(charmander(), 0), lab);
    assert_eq!(hits(&game, 1), vec![(Some(charmander()), 70)]);

    // Granite Cave DRI 166: Steven's Pokémon take 30 less.
    let cave = Some((print("DRI", "166"), 0));
    let stevens = print("DRI", "143");
    let game = attack(jet(), 0, InPlay::new(stevens, 0), cave);
    assert_eq!(hits(&game, 1), vec![(Some(stevens), 40)]);
    let beldum = print("TEF", "113");
    let game = attack(jet(), 0, InPlay::new(beldum, 0), cave);
    assert_eq!(hits(&game, 1), vec![(Some(beldum), 70)]);
}

#[test]
fn neutralization_zone_stops_ex_damage_to_pokemon_without_a_rule_box() {
    let zone = Some((neutralization_zone(), 0));
    let game = attack(jet(), 0, InPlay::new(charmander(), 0), zone);
    assert!(hits(&game, 1).is_empty());
    let game = attack(claws(), 0, InPlay::new(charmander(), 0), zone);
    assert_eq!(hits(&game, 1), vec![(Some(charmander()), 30)]);
    let game = attack(jet(), 0, InPlay::new(kangaskhan(), 0), zone);
    assert_eq!(hits(&game, 1), vec![(Some(kangaskhan()), 70)]);
}

#[test]
fn ignore_defender_effects_skips_every_defender_source() {
    // Dudunsparce ex JTG 121 Destructive Drill (150) isn't affected by any effects on the Active.
    let drill = || with_energy(print("JTG", "121"), &[Water; 3]);
    // Abilities: prevention (Crustle DRI 12) and less damage (Cetitan).
    for card in [rock_inn_crustle(), cetitan()] {
        let game = attack(drill(), 1, InPlay::new(card, 0), None);
        assert_eq!(hits(&game, 1), vec![(Some(card), 150)]);
    }
    // Curly Wall (Bouffalant SCR 119) with another Bouffalant on the Bench.
    let mut s = setup(drill(), InPlay::new(print("SCR", "119"), 0));
    s.players[1].bench = vec![InPlay::new(print("SCR", "119"), 0)];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(1)).unwrap();
    assert_eq!(hits(&game, 1), vec![(Some(print("SCR", "119")), 150)]);
    // Stadiums: Full Metal Lab and Neutralization Zone.
    for stadium in [full_metal_lab(), neutralization_zone()] {
        let game = attack(drill(), 1, InPlay::new(metagross(), 0), Some((stadium, 1)));
        assert_eq!(hits(&game, 1), vec![(Some(metagross()), 150)]);
    }
    // Tool: N's Zekrom ASC 155 Shred (70) vs Charmander with a Haban Berry; the Berry stays.
    let shred = with_energy(print("ASC", "155"), &[Water; 3]);
    let game = attack(shred, 0, holding(charmander(), haban()), None);
    assert_eq!(hits(&game, 1), vec![(Some(charmander()), 70)]);
    assert_eq!(their_tool(&game), Some(haban()));
    // Tool: Sacred Charm takes 30 less from an attacker with an Ability, except for Swift.
    let sacred = print("PFL", "93");
    // Ledian (Glittering Star Pattern, an Ability) Swift (70) is not cut by it.
    let ledian = with_energy(print("PR-SV", "133"), &[Water; 2]);
    let game = attack(ledian, 0, holding(charmander(), sacred), None);
    assert_eq!(hits(&game, 1), vec![(Some(charmander()), 70)]);
    assert_eq!(their_tool(&game), Some(sacred));
    // Tool: Custom Vest takes 60 less from a Mega Evolution Pokémon ex, except for Spiky Hopper
    // (Mega Lopunny ex PFL 84, 160).
    let hopper = with_energy(print("PFL", "84"), &[Water; 2]);
    let game = attack(hopper, 1, holding(dragapult(), print("DLR", "91")), None);
    assert_eq!(hits(&game, 1), vec![(Some(dragapult()), 160)]);
    // Acerola's Mischief: the marker stops Pokémon ex, so it is a defender-side source too.
    let mut safe = InPlay::new(charmander(), 0);
    safe.markers.push(marker(MarkerKind::SafeFromEx));
    let game = attack(drill(), 1, safe, None);
    assert_eq!(hits(&game, 1), vec![(Some(charmander()), 150)]);
    // Effects that change Weakness are not "any effects": Archaludon ex's no-Weakness marker and
    // Pikachu's Overwriting Bolt marker (Weakness is now Lightning, or here Water) still count
    // (https://compendium.pokegym.net/ruling/876/).
    let veluza = || with_energy(print("SCR", "45"), &[Water; 4]);
    let mut weak = InPlay::new(charmander(), 0);
    let game = attack(veluza(), 0, weak.clone(), None);
    assert_eq!(hits(&game, 1), vec![(Some(charmander()), 220)]);
    weak.markers.push(marker(MarkerKind::NoWeakness));
    let game = attack(veluza(), 0, weak, None);
    assert_eq!(hits(&game, 1), vec![(Some(charmander()), 110)]);
    let mut lightning_weak = InPlay::new(charmander(), 0);
    lightning_weak
        .markers
        .push(marker(MarkerKind::WeaknessIs(EnergyType::Lightning)));
    let game = attack(veluza(), 0, lightning_weak, None);
    assert_eq!(hits(&game, 1), vec![(Some(charmander()), 110)]);
    let mut water_weak = InPlay::new(kangaskhan(), 0);
    water_weak
        .markers
        .push(marker(MarkerKind::WeaknessIs(EnergyType::Water)));
    let game = attack(veluza(), 0, water_weak, None);
    assert_eq!(hits(&game, 1), vec![(Some(kangaskhan()), 220)]);
    // Bronzong's Metal Block marker is a defender effect.
    let mut blocked = InPlay::new(charmander(), 0);
    blocked
        .markers
        .push(marker(MarkerKind::TakesLessFrom(100, Filter::Evolution)));
    let game = attack(drill(), 1, blocked, None);
    assert_eq!(hits(&game, 1), vec![(Some(charmander()), 150)]);
    // Terapagos ex's Crown Opal marker stops the Basic Water Veluza, except for Sonic Edge.
    let mut opal = InPlay::new(charmander(), 0);
    opal.markers
        .push(marker(MarkerKind::PreventDamageFromBasicNonColorless));
    let game = attack(veluza(), 0, opal, None);
    assert_eq!(hits(&game, 1), vec![(Some(charmander()), 220)]);
    // Heatran's Lava Wall (Burned attackers) and Miraidon's C.O.D.E.: Protect (Pokémon ex) markers.
    let mut wall = InPlay::new(charmander(), 0);
    wall.markers
        .push(marker(MarkerKind::PreventDamageFromBurned));
    let mut burned = drill();
    burned.burned = true;
    let game = attack(burned, 1, wall, None);
    assert_eq!(hits(&game, 1), vec![(Some(charmander()), 150)]);
    let mut code = InPlay::new(charmander(), 0);
    code.markers.push(marker(MarkerKind::TeamPreventFrom(
        Filter::Pokemon,
        Filter::PokemonEx,
    )));
    let game = attack(drill(), 1, code, None);
    assert_eq!(hits(&game, 1), vec![(Some(charmander()), 150)]);
    // Cinccino ex's Smooth Coat: no coin.
    let cinccino = print("CRI", "73");
    let game = attack(drill(), 1, InPlay::new(cinccino, 0), None);
    assert_eq!(hits(&game, 1), vec![(Some(cinccino), 150)]);
    assert!(logged(&game, EventKind::CoinFlip).is_empty());
    // Iron Defender and Jasmine's Gaze: `State::team_takes_less` is a defender-side source too.
    let mut s = setup(drill(), InPlay::new(charmander(), 0));
    s.team_takes_less[1].push((s.turn, Filter::Pokemon, 30));
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(1)).unwrap();
    assert_eq!(hits(&game, 1), vec![(Some(charmander()), 150)]);
    // Klinklang's Gear Coating, Steven's Carbink's Stone Palace, Bastiodon's Ancient Bulwark.
    let mut s = setup(drill(), with_energy(charmander(), &[Metal]));
    s.players[1].bench = vec![InPlay::new(print("BLK", "63"), 0)];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(1)).unwrap();
    assert_eq!(hits(&game, 1), vec![(Some(charmander()), 150)]);
    let stevens = print("DRI", "145");
    let mut s = setup(drill(), InPlay::new(stevens, 0));
    s.players[1].bench = vec![InPlay::new(print("DRI", "86"), 0)];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(1)).unwrap();
    assert_eq!(hits(&game, 1), vec![(Some(stevens), 150)]);
    // Donphan SSP 103 Knock Flat (40) has 1 Energy attached.
    let flat = with_energy(print("SSP", "103"), &[EnergyType::Fighting]);
    let mut s = setup(flat, InPlay::new(charmander(), 0));
    s.players[1].bench = vec![InPlay::new(print("PBL", "62"), 0)];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(hits(&game, 1), vec![(Some(charmander()), 40)]);
    // Walking Wake ex TEF 50 Catharsis Roar (120): its Ability skips the Ability and Stadium sources.
    let wake = || with_energy(print("TEF", "50"), &[Water; 3]);
    for card in [rock_inn_crustle(), cetitan()] {
        let game = attack(wake(), 0, InPlay::new(card, 0), None);
        assert_eq!(hits(&game, 1), vec![(Some(card), 120)]);
    }
    let game = attack(
        wake(),
        0,
        InPlay::new(metagross(), 0),
        Some((full_metal_lab(), 1)),
    );
    assert_eq!(hits(&game, 1), vec![(Some(metagross()), 120)]);
    // Markers: `damage_mods_ignore_resistance_weakness_or_defender_effects` (markers.rs).
    // Tool: Thick Scale (Dragon takes 50 less from Grass, Fire, Water, Lightning): Ledian Swift (70).
    let ledian = with_energy(print("PR-SV", "133"), &[Water; 2]);
    let game = attack(ledian, 0, holding(dragapult(), print("ASC", "211")), None);
    assert_eq!(hits(&game, 1), vec![(Some(dragapult()), 70)]);
    // Special Energy: Mist Energy stops attack effects, not damage, so it has no case here.
    // Impervious Shell (200 or more): Drill 150 plus a 60 "deals more" marker is 210, and lands.
    let mut boosted = drill();
    boosted.markers.push(marker(MarkerKind::DealsMore(60)));
    let game = attack(boosted, 1, InPlay::new(drednaw(), 0), None);
    assert_eq!(hits(&game, 1), vec![(Some(drednaw()), 210)]);
    // Mighty Shell: Drill from a Pokémon with a Mist Energy.
    let mut special = drill();
    special.energy.push(mist_energy());
    let game = attack(special, 1, InPlay::new(carracosta(), 0), None);
    assert_eq!(hits(&game, 1), vec![(Some(carracosta()), 150)]);
    // Sparkling Scales: Tatsugiri ex SSP 142 Surprise Pump (100, a Tera Pokémon).
    let pump = with_energy(print("SSP", "142"), &[Fire, Water]);
    let game = attack(pump, 0, InPlay::new(milotic_ex(), 0), None);
    assert_eq!(hits(&game, 1), vec![(Some(milotic_ex()), 100)]);
    // Thick Fat cuts Water attackers by 30, but Veluza SCR 45 Sonic Edge (Water, 110) ignores it.
    let sonic = with_energy(print("SCR", "45"), &[Water; 4]);
    let game = attack(sonic, 0, InPlay::new(dewgong(), 0), None);
    assert_eq!(hits(&game, 1), vec![(Some(dewgong()), 110)]);
}

fn mist_energy() -> CardId {
    print("TEF", "161")
}

fn skeledirge() -> CardId {
    print("SSP", "31")
}

fn shuppet() -> CardId {
    print("PBL", "33")
}

fn poltchageist() -> CardId {
    print("TWM", "20")
}

fn rabsca() -> CardId {
    print("TEF", "24")
}

fn battle_cage() -> CardId {
    print("PFL", "85")
}

fn munkidori() -> CardId {
    print("TWM", "95")
}

/// Munkidori ready to use Mind Bend (60, the Defending Pokémon is now Confused).
fn mind_bend() -> InPlay {
    with_energy(munkidori(), &[Psychic, Psychic])
}

/// Dragapult ex ready to use Phantom Dive (200, then 6 counters on the opponent's Bench).
fn dive() -> InPlay {
    with_energy(dragapult(), &[Fire, Psychic])
}

fn conditions(game: &Game) -> usize {
    logged(game, EventKind::Condition).len()
}

/// Player 0's Benched Munkidori uses Adrena-Brain with the counters of player 0's Active.
fn adrena_brain(mut s: State) -> Game {
    s.players[0].active.as_mut().unwrap().damage = 30;
    s.players[0].bench = vec![with_energy(munkidori(), &[Darkness])];
    let mut game = Game::from_state(s, 1);
    let ability = Action::UseAbility {
        slot: Slot::Bench(0),
        index: 0,
    };
    game.step(&ability).unwrap();
    game.step(&mine(Slot::Active)).unwrap();
    game
}

#[test]
fn mist_energy_stops_attack_effects_but_not_damage() {
    let mut mist = with_energy(charmander(), &[Fire]);
    mist.energy.push(mist_energy());
    // Mind Bend: the 60 damage lands, Confusion does not.
    let game = attack(mind_bend(), 0, mist.clone(), None);
    assert_eq!(hits(&game, 1), vec![(Some(charmander()), 60)]);
    assert_eq!(conditions(&game), 0);
    assert_eq!(
        game.state.players[1].active.as_ref().unwrap().rotation,
        None
    );
    // Without the Mist Energy the same attack confuses.
    let game = attack(mind_bend(), 0, with_energy(charmander(), &[Fire]), None);
    assert_eq!(conditions(&game), 1);

    // Crushing Hammer is a Trainer: heads discards the Mist Energy itself.
    let hammer = print("POR", "71");
    let mut s = setup(mist.clone(), InPlay::new(froakie(), 0));
    s.turn = 4;
    s.current = 1;
    s.players[1].hand = vec![hammer];
    let play = Action::PlayTrainer(hammer);
    let mut game = Game::from_state(s.clone(), coin_seed(&s, &play, true));
    game.step(&play).unwrap();
    game.step(&theirs(Slot::Active)).unwrap();
    game.step(&Action::ChooseCard(mist_energy())).unwrap();
    let left = game.state.players[0]
        .active
        .as_ref()
        .unwrap()
        .energy
        .clone();
    assert_eq!(left, vec![energy(Fire)]);

    // Existing effects stay: an already Confused Pokémon is still Confused after being hit.
    let mut confused = mist;
    confused.rotation = Some(Rotation::Confused);
    let game = attack(mind_bend(), 0, confused, None);
    let held = game.state.players[1].active.as_ref().unwrap().rotation;
    assert_eq!(held, Some(Rotation::Confused));
}

#[test]
fn ability_shields_stop_effects_of_attacks_or_abilities() {
    // Adrena-Brain: Shuppet (attacks and Abilities) is not offered, Skeledirge (attacks only) is.
    let with = |active: CardId, bench: CardId| {
        let mut s = setup(InPlay::new(charmander(), 0), InPlay::new(active, 0));
        s.players[1].bench = vec![InPlay::new(bench, 0)];
        adrena_brain(s).legal_actions()
    };
    assert_eq!(with(skeledirge(), shuppet()), vec![theirs(Slot::Active)]);
    assert_eq!(with(shuppet(), skeledirge()), vec![theirs(Slot::Bench(0))]);

    // Mind Bend: no Confusion for either, the damage still lands.
    for card in [skeledirge(), shuppet()] {
        let game = attack(mind_bend(), 0, InPlay::new(card, 0), None);
        assert_eq!(conditions(&game), 0);
        assert_eq!(hits(&game, 1).len(), 1);
    }
}

#[test]
fn bench_shields_stop_damage_and_effects_on_the_bench() {
    // Cruel Arrow into the Benched Poltchageist: still an option, no damage.
    let bench = vec![InPlay::new(poltchageist(), 0), InPlay::new(charmander(), 0)];
    let mut s = setup(arrow(), InPlay::new(froakie(), 0));
    s.players[1].bench = bench.clone();
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(0)).unwrap();
    assert!(game.legal_actions().contains(&theirs(Slot::Bench(0))));
    game.step(&theirs(Slot::Bench(0))).unwrap();
    assert!(hits(&game, 1).is_empty());
    let game = arrow_at(InPlay::new(froakie(), 0), bench.clone(), Slot::Bench(1));
    assert_eq!(hits(&game, 1), vec![(Some(charmander()), 100)]);

    // Phantom Dive: the Benched Poltchageist is not a target for counters.
    let mut s = setup(dive(), InPlay::new(kangaskhan(), 0));
    s.players[1].bench = bench;
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(1)).unwrap();
    assert_eq!(game.legal_actions(), vec![theirs(Slot::Bench(1))]);

    // Rabsca in play protects the whole Bench: only the Active takes the 200.
    let mut s = setup(dive(), InPlay::new(kangaskhan(), 0));
    s.players[1].bench = vec![InPlay::new(rabsca(), 0), InPlay::new(charmander(), 0)];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(1)).unwrap();
    assert_eq!(game.state.turn, 4);
    assert_eq!(hits(&game, 1), vec![(Some(kangaskhan()), 200)]);
    assert!(logged(&game, EventKind::Counters).is_empty());

    // As the Active, Poltchageist has no such protection: Mind Bend confuses it.
    let game = attack(mind_bend(), 0, InPlay::new(poltchageist(), 0), None);
    assert_eq!(conditions(&game), 1);
}

#[test]
fn battle_cage_stops_counters_on_benched_pokemon() {
    let cage = Some((battle_cage(), 1));
    let bench = vec![InPlay::new(charmander(), 0), InPlay::new(froakie(), 0)];
    // Phantom Dive: 200 to the Active, then no decision at all.
    let mut s = setup(dive(), InPlay::new(kangaskhan(), 0));
    s.players[1].bench = bench.clone();
    s.stadium = cage;
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(1)).unwrap();
    assert_eq!(game.state.turn, 4);
    assert!(logged(&game, EventKind::Counters).is_empty());

    // Adrena-Brain: the Bench may still be chosen, the counters just don't land there
    // (adrena_brain_onto_a_bench_behind_battle_cage_only_removes_the_counters).
    let mut s = setup(InPlay::new(froakie(), 0), InPlay::new(kangaskhan(), 0));
    s.players[1].bench = bench.clone();
    s.stadium = cage;
    assert_eq!(
        adrena_brain(s).legal_actions(),
        vec![
            theirs(Slot::Active),
            theirs(Slot::Bench(0)),
            theirs(Slot::Bench(1))
        ]
    );

    // Damage is not counters: Cruel Arrow still deals 100 to a Benched Pokémon.
    let mut s = setup(arrow(), InPlay::new(froakie(), 0));
    s.players[1].bench = bench;
    s.stadium = cage;
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(0)).unwrap();
    game.step(&theirs(Slot::Bench(0))).unwrap();
    assert_eq!(hits(&game, 1), vec![(Some(charmander()), 100)]);
}

#[test]
fn damage_step_decisions_are_pinned() {
    // A Berry stays when a prevention applies: Crustle DRI 12 takes nothing from a Pokémon ex.
    let berry = haban();
    let game = attack(jet(), 0, holding(rock_inn_crustle(), berry), None);
    assert!(hits(&game, 1).is_empty());
    assert_eq!(their_tool(&game), Some(berry));

    // A Benched Tera Pokémon takes 0 and keeps its Berry.
    let colbur = print("SSP", "168");
    let mut s = setup(arrow(), InPlay::new(froakie(), 0));
    s.players[1].bench = vec![holding(dragapult(), colbur)];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(0)).unwrap();
    game.step(&theirs(Slot::Bench(0))).unwrap();
    assert!(hits(&game, 1).is_empty());
    assert_eq!(game.state.players[1].bench[0].tools, vec![colbur]);

    // Sturdy and Survival Brace on one Pokémon: the Ability saves it, the Brace stays.
    let (crustle, brace) = (print("BLK", "52"), print("TWM", "164"));
    let game = attack(blade(), 0, holding(crustle, brace), None);
    assert_eq!(hits(&game, 1), vec![(Some(crustle), 140)]);
    assert_eq!(their_tool(&game), Some(brace));
    assert!(logged(&game, EventKind::Discard).is_empty());

    // Under Ignore::DefenderEffects, Pyroar's "opponent's Active does less" (step 2) and Sturdy
    // (step 6) still apply.
    let drill = || with_energy(print("JTG", "121"), &[Water; 3]);
    let game = attack(drill(), 1, InPlay::new(pyroar(), 0), None);
    assert_eq!(hits(&game, 1), vec![(Some(pyroar()), 120)]);
    let game = attack(drill(), 1, InPlay::new(crustle, 0), None);
    assert_eq!(hits(&game, 1), vec![(Some(crustle), 140)]);
    assert!(logged(&game, EventKind::KnockOut).is_empty());
}

fn pangoro() -> CardId {
    print("SCR", "93")
}

fn marker(kind: MarkerKind) -> Marker {
    Marker { kind, turn: 3 }
}

/// Mist Energy on a Pokémon.
fn with_mist(mut mon: InPlay) -> InPlay {
    mon.energy.push(mist_energy());
    mon
}

fn florges() -> CardId {
    print("TWM", "88")
}

/// "Switch in 1 of your opponent's Benched Pokémon" is an effect on the chosen Benched Pokémon
/// only (https://compendium.pokegym.net/ruling/2154/, https://compendium.pokegym.net/ruling/1074/):
/// no shield on the Active stops it, whatever the gust's source.
#[test]
fn a_shield_on_the_active_does_not_stop_a_gust() {
    // Boss's Orders against a Mist Energy Active, an Active Cetitan ex and an Active Antique
    // Sail Fossil (both stop the effects of their opponent's Supporters).
    let cetitan_ex = print("DRI", "65");
    let actives = [
        with_mist(InPlay::new(froakie(), 0)),
        InPlay::new(cetitan_ex, 0),
        InPlay::new(sail_fossil(), 0),
    ];
    for active in actives {
        let top = active.top_card();
        let mut game = gust_card(boss(), active, false, true);
        assert_eq!(game.legal_actions(), vec![theirs(Slot::Bench(0))]);
        game.step(&theirs(Slot::Bench(0))).unwrap();
        assert!(in_main(&game));
        let opp = &game.state.players[1];
        assert_eq!(opp.active.as_ref().unwrap().top_card(), charmander());
        assert_eq!(opp.bench[0].top_card(), top);
    }
    // Pokémon Catcher (an Item) against an Active Cetitan ex.
    let mut game = gust_card(catcher(), InPlay::new(cetitan_ex, 0), false, true);
    game.step(&theirs(Slot::Bench(0))).unwrap();
    let top = game.state.players[1].active.as_ref().unwrap().top_card();
    assert_eq!(top, charmander());
    // An attack's gust (Pangoro) against a Mist Energy Active or one under Hide's marker.
    let mut hidden = InPlay::new(froakie(), 0);
    hidden.markers.push(marker(MarkerKind::PreventEffects));
    for active in [with_mist(InPlay::new(froakie(), 0)), hidden] {
        let mut s = setup(with_energy(pangoro(), &[Darkness]), active);
        s.players[1].bench = vec![InPlay::new(charmander(), 0)];
        let mut game = Game::from_state(s, 1);
        game.step(&Action::Attack(0)).unwrap();
        game.step(&theirs(Slot::Bench(0))).unwrap();
        let top = game.state.players[1].active.as_ref().unwrap().top_card();
        assert_eq!(top, charmander());
        assert_eq!(game.state.turn, 4);
    }
    // An Ability's gust (Florges, heads) against an Active Mega Clefable ex, which stops the
    // effects of Abilities.
    let florges_board = |active: CardId, bench: CardId| {
        let mut s = setup(InPlay::new(charmander(), 0), InPlay::new(active, 0));
        s.players[0].bench = vec![InPlay::new(florges(), 0)];
        s.players[1].bench = vec![InPlay::new(bench, 0)];
        s
    };
    let s = florges_board(clefable(), charmander());
    let heads = coin_seed(&s, &use_ability(Slot::Bench(0)), true);
    let mut game = Game::from_state(s, heads);
    game.step(&use_ability(Slot::Bench(0))).unwrap();
    game.step(&theirs(Slot::Bench(0))).unwrap();
    let opp = &game.state.players[1];
    assert_eq!(opp.active.as_ref().unwrap().top_card(), charmander());
    assert_eq!(opp.bench[0].top_card(), clefable());
    // With only a Benched Mega Clefable ex it is used and does nothing:
    // `abilities::florges_gusts_and_confuses_the_new_active_on_heads`.
}

/// A Trainer card may choose a Benched Pokémon its shield covers, and its effect is then blocked
/// (https://compendium.pokegym.net/ruling/2154/, https://compendium.pokegym.net/ruling/1074/):
/// nothing is switched in, and its "If you do" steps don't run.
#[test]
fn a_trainer_gust_may_choose_a_shielded_benched_pokemon_and_is_blocked() {
    let cetitan_ex = print("DRI", "65");
    // Boss's Orders and Pokémon Catcher (heads): the Benched Cetitan ex is a choice.
    for card in [boss(), catcher()] {
        let mut game = gust_card(card, InPlay::new(cetitan_ex, 0), true, true);
        assert_eq!(
            game.legal_actions(),
            vec![theirs(Slot::Bench(0)), theirs(Slot::Bench(1))]
        );
        game.step(&theirs(Slot::Bench(0))).unwrap();
        assert!(in_main(&game));
        assert_eq!(game.state.players[0].discard, vec![card]);
        assert!(logged(&game, EventKind::Switch).is_empty());
        let top = game.state.players[1].active.as_ref().unwrap().top_card();
        assert_eq!(top, froakie());
    }
    // Prime Catcher with only a Benched Cetitan ex: blocked, so my own switch doesn't happen.
    let prime_catcher = print("TEF", "157");
    let mut s = setup(InPlay::new(charmander(), 0), InPlay::new(froakie(), 0));
    s.players[0].hand = vec![prime_catcher];
    s.players[0].bench = vec![InPlay::new(froakie(), 0)];
    s.players[1].bench = vec![InPlay::new(cetitan_ex, 0)];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::PlayTrainer(prime_catcher)).unwrap();
    assert_eq!(game.legal_actions(), vec![theirs(Slot::Bench(0))]);
    game.step(&theirs(Slot::Bench(0))).unwrap();
    assert!(in_main(&game));
    assert!(logged(&game, EventKind::Switch).is_empty());
    let me = &game.state.players[0];
    assert_eq!(me.active.as_ref().unwrap().top_card(), charmander());
    // An attack can't choose one: `gust_skips_a_protected_bench_target`.
}

#[test]
fn gust_skips_a_protected_bench_target() {
    let pull = || with_energy(pangoro(), &[Darkness]);
    let mut s = setup(pull(), InPlay::new(froakie(), 0));
    s.players[1].bench = vec![InPlay::new(charmander(), 0)];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(0)).unwrap();
    game.step(&theirs(Slot::Bench(0))).unwrap();
    let top = game.state.players[1].active.as_ref().unwrap().top_card();
    assert_eq!(top, charmander());
    // A Benched Poltchageist is not offered; neither is anyone with Rabsca in play.
    let mut s = setup(pull(), InPlay::new(froakie(), 0));
    s.players[1].bench = vec![InPlay::new(poltchageist(), 0), InPlay::new(charmander(), 0)];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(game.legal_actions(), vec![theirs(Slot::Bench(1))]);
    let mut s = setup(pull(), InPlay::new(froakie(), 0));
    s.players[1].bench = vec![InPlay::new(rabsca(), 0), InPlay::new(charmander(), 0)];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(0)).unwrap();
    assert!(logged(&game, EventKind::Switch).is_empty());
    assert_eq!(game.state.turn, 4);
}

/// A gust or a switch-out that moved nothing ends its effect, an attack's too: "the new Active
/// Pokémon" damage is not dealt, as there is no new Active Pokémon
/// (https://compendium.pokegym.net/ruling/2025/). The attack is
/// still used.
#[test]
fn an_attack_whose_gust_moves_nothing_deals_no_damage_to_the_new_active() {
    let used = |game: &Game| {
        assert!(logged(game, EventKind::Switch).is_empty());
        assert!(hits(game, 1).is_empty());
        assert_eq!(logged(game, EventKind::Attack).len(), 1);
        assert!(game.state.effects.is_empty());
        assert_eq!(game.state.turn, 4);
    };
    // Grimmsnarl's Goad 'n' Grab against an Active with Mist Energy: the switch-out is stopped.
    let grimmsnarl = with_energy(print("SCR", "96"), &[Darkness, Darkness]);
    let mut s = setup(grimmsnarl, with_mist(InPlay::new(froakie(), 0)));
    s.players[1].bench = vec![InPlay::new(charmander(), 0)];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(0)).unwrap();
    used(&game);
    // Dipplin's Syrup Catcher and Mawile's Invite and Strike when every Benched Pokémon is out of
    // reach (Mist Energy, Poltchageist): the Active that stays takes nothing.
    let dipplin = with_energy(print("TWM", "127"), &[EnergyType::Grass, Fire]);
    let mawile = with_energy(print("TEF", "112"), &[Metal, Metal]);
    for attacker in [dipplin, mawile] {
        for bench in [
            with_mist(InPlay::new(charmander(), 0)),
            InPlay::new(poltchageist(), 0),
        ] {
            let mut s = setup(attacker.clone(), InPlay::new(froakie(), 0));
            s.players[1].bench = vec![bench];
            let mut game = Game::from_state(s, 1);
            game.step(&Action::Attack(0)).unwrap();
            used(&game);
        }
    }
}

#[test]
fn shields_stop_bounce_back_and_energy_discard_of_attacks() {
    // Bounce Back (targets the Active) is stopped by Mist Energy; the damage still lands.
    let mut hidden = InPlay::new(kangaskhan(), 0);
    hidden.markers.push(marker(MarkerKind::PreventEffects));
    let protected = [with_mist(InPlay::new(kangaskhan(), 0)), hidden.clone()];
    for active in protected {
        let mut s = setup(with_energy(metagross(), &[Metal]), active);
        s.players[1].bench = vec![InPlay::new(charmander(), 0)];
        let mut game = Game::from_state(s, 1);
        game.step(&Action::Attack(0)).unwrap();
        assert_eq!(game.state.turn, 4);
        assert!(logged(&game, EventKind::Switch).is_empty());
    }
    // Scream Tail ex Crunch (120, discard an Energy): the shielded Active keeps all of it.
    let crunch = || with_energy(print("TWM", "94"), &[Psychic; 3]);
    let mut shielded = with_mist(with_energy(kangaskhan(), &[Water]));
    let game = attack(crunch(), 1, shielded.clone(), None);
    assert_eq!(hits(&game, 1), vec![(Some(kangaskhan()), 120)]);
    assert!(game.state.pending.is_empty() && game.state.effects.is_empty());
    assert_eq!(
        game.state.players[1].active.as_ref().unwrap().energy.len(),
        2
    );
    shielded.energy.retain(|&e| e != mist_energy());
    let game = attack(crunch(), 1, shielded, None);
    assert!(!game.state.effects.is_empty());
    // Hide's marker stops it the same way.
    let mut hidden = with_energy(kangaskhan(), &[Water]);
    hidden.markers.push(marker(MarkerKind::PreventEffects));
    let game = attack(crunch(), 1, hidden, None);
    assert!(game.state.effects.is_empty());
    assert_eq!(
        game.state.players[1].active.as_ref().unwrap().energy.len(),
        1
    );
}

fn acerolas_mischief() -> CardId {
    print("MEG", "113")
}

#[test]
fn acerola_mischief_protection_stays_on_the_bench() {
    let mut s = blank_state(2, 1);
    s.players[0].active = Some(dive());
    s.players[0].hand = vec![print("MEG", "114")];
    s.players[1].active = Some(InPlay::new(charmander(), 0));
    s.players[1].bench = vec![InPlay::new(kangaskhan(), 0)];
    s.players[1].hand = vec![acerolas_mischief()];
    s.players[0].prizes = vec![water(); 2];
    s.players[1].prizes = vec![water(); 6];
    for pl in &mut s.players {
        pl.deck = vec![water(); 10];
    }
    let mut game = Game::from_state(s, 1);
    game.step(&Action::PlayTrainer(acerolas_mischief()))
        .unwrap();
    game.step(&mine(Slot::Active)).unwrap();
    game.step(&Action::EndTurn).unwrap();
    // Their Boss's Orders moves the protected Charmander to the Bench.
    game.step(&Action::PlayTrainer(print("MEG", "114")))
        .unwrap();
    game.step(&theirs(Slot::Bench(0))).unwrap();
    assert_eq!(game.state.players[1].bench[0].cards, vec![charmander()]);
    // Phantom Dive (ex) puts no counters on it.
    game.step(&Action::Attack(1)).unwrap();
    // No counters to place: the attack is over and the turn has passed.
    assert_eq!(game.state.turn, 4);
    assert!(logged(&game, EventKind::Counters).is_empty());
    assert_eq!(game.state.players[1].bench[0].damage, 0);
}

/// Not an attack effect: evolving keeps the protection (only attack effects and Special
/// Conditions end on evolving).
#[test]
fn acerola_mischief_protection_stays_through_evolution() {
    let charmeleon = print("ASC", "21");
    let mut s = blank_state(4, 1);
    s.players[0].active = Some(jet());
    s.players[1].active = Some(InPlay::new(charmander(), 0));
    s.players[1].hand = vec![acerolas_mischief(), charmeleon];
    s.players[0].prizes = vec![water(); 2];
    s.players[1].prizes = vec![water(); 6];
    for pl in &mut s.players {
        pl.deck = vec![water(); 10];
    }
    let mut game = Game::from_state(s, 1);
    game.step(&Action::PlayTrainer(acerolas_mischief()))
        .unwrap();
    game.step(&mine(Slot::Active)).unwrap();
    game.step(&Action::Evolve {
        card: charmeleon,
        target: Slot::Active,
    })
    .unwrap();
    game.step(&Action::EndTurn).unwrap();
    // Jet Headbutt (Dragapult ex) does nothing to the evolved Charmeleon.
    game.step(&Action::Attack(0)).unwrap();
    assert!(hits(&game, 1).is_empty());
}

#[test]
fn acerola_mischief_shields_from_ex() {
    // Player 1's turn 2: Acerola's Mischief needs the opponent (player 0) at 2 or fewer Prizes.
    let turn_two = |prizes: usize| {
        let mut s = blank_state(2, 1);
        s.players[0].active = Some(jet());
        s.players[1].active = Some(InPlay::new(charmander(), 0));
        s.players[1].bench = vec![InPlay::new(froakie(), 0)];
        s.players[1].hand = vec![acerolas_mischief()];
        s.players[0].prizes = vec![water(); prizes];
        s.players[1].prizes = vec![water(); 6];
        for pl in &mut s.players {
            pl.deck = vec![water(); 10];
        }
        Game::from_state(s, 1)
    };
    assert!(!can_play(&turn_two(3), acerolas_mischief()));
    let mut game = turn_two(2);
    assert!(can_play(&game, acerolas_mischief()));
    game.step(&Action::PlayTrainer(acerolas_mischief()))
        .unwrap();
    assert_eq!(
        game.legal_actions(),
        vec![mine(Slot::Active), mine(Slot::Bench(0))]
    );
    game.step(&mine(Slot::Active)).unwrap();
    game.step(&Action::EndTurn).unwrap();
    // Their turn 3: Jet Headbutt (Dragapult ex) does nothing to the marked Active.
    assert_eq!(game.state.turn, 3);
    game.step(&Action::Attack(0)).unwrap();
    assert!(hits(&game, 1).is_empty());
    // The marker ends with that turn.
    assert_eq!(game.state.turn, 4);
    assert!(
        game.state.players[1]
            .active
            .as_ref()
            .unwrap()
            .markers
            .is_empty()
    );

    // Turn 3 with the marker on the Active or the Bench (what the card places).
    let safe = |mon: InPlay| {
        let mut m = mon;
        m.markers.push(marker(MarkerKind::SafeFromEx));
        m
    };
    // A Pokémon that is not ex still hurts: Fire Claws (30).
    let game = attack(claws(), 0, safe(InPlay::new(charmander(), 0)), None);
    assert_eq!(hits(&game, 1), vec![(Some(charmander()), 30)]);
    // Cruel Arrow (ex) on the marked Benched Pokémon: nothing.
    let mut s = setup(arrow(), InPlay::new(charmander(), 0));
    s.players[1].bench = vec![safe(InPlay::new(froakie(), 0))];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(0)).unwrap();
    game.step(&theirs(Slot::Bench(0))).unwrap();
    assert!(hits(&game, 1).is_empty());
    // Phantom Dive (ex): the Active takes 200, the marked Bench gets no counters (an effect).
    let mut s = setup(dive(), InPlay::new(kangaskhan(), 0));
    s.players[1].bench = vec![safe(InPlay::new(froakie(), 0))];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(1)).unwrap();
    assert_eq!(hits(&game, 1), vec![(Some(kangaskhan()), 200)]);
    assert!(logged(&game, EventKind::Counters).is_empty());
    assert_eq!(game.state.players[1].bench[0].damage, 0);
}

fn bronzong() -> CardId {
    print("PRE", "67")
}

#[test]
fn bronzong_takes_10_less_for_all_of_its_owners_pokemon() {
    // Dragapult ex Jet Headbutt (70) on player 1's Active; Bronzong Benched or Active.
    let bench = |n: usize| {
        let mut s = setup(jet(), InPlay::new(charmander(), 0));
        s.players[1].bench = vec![InPlay::new(bronzong(), 0); n];
        let mut game = Game::from_state(s, 1);
        game.step(&Action::Attack(0)).unwrap();
        hits(&game, 1)
    };
    assert_eq!(bench(0), vec![(Some(charmander()), 70)]);
    assert_eq!(bench(1), vec![(Some(charmander()), 60)]);
    // Each Bronzong's Ability applies.
    assert_eq!(bench(2), vec![(Some(charmander()), 50)]);
    // Bronzong itself, Active: Metal, weak to Fire not Dragon.
    let game = attack(jet(), 0, InPlay::new(bronzong(), 0), None);
    assert_eq!(hits(&game, 1), vec![(Some(bronzong()), 60)]);
    // The attacker's own team is not shielded.
    let mut s = setup(jet(), InPlay::new(charmander(), 0));
    s.players[0].bench = vec![InPlay::new(bronzong(), 0)];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(hits(&game, 1), vec![(Some(charmander()), 70)]);
    // Legendary Pyroduct turns the Ability of the Stage 1 off.
    let mut s = setup(jet(), InPlay::new(charmander(), 0));
    s.players[1].bench = vec![InPlay::new(bronzong(), 0)];
    s.stadium = Some((print("DLR", "94"), 0));
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(hits(&game, 1), vec![(Some(charmander()), 70)]);
}

#[test]
fn bronzong_is_a_defender_side_source_ignore_defender_effects_skips() {
    // Dudunsparce ex JTG 121 Destructive Drill (150) isn't affected by any effects on the Active.
    let drill = with_energy(print("JTG", "121"), &[Water; 3]);
    let mut s = setup(drill, InPlay::new(charmander(), 0));
    s.players[1].bench = vec![InPlay::new(bronzong(), 0)];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(1)).unwrap();
    assert_eq!(hits(&game, 1), vec![(Some(charmander()), 150)]);
}

/// Fezandipiti TWM 96 (Psychic, 120 HP): Adrena-Pheromone.
fn fezandipiti_twm() -> CardId {
    print("TWM", "96")
}

#[test]
fn adrena_pheromone_flips_a_coin_to_prevent_damage() {
    let jet_attack = Action::Attack(0);
    let defender = |energy: &[EnergyType]| with_energy(fezandipiti_twm(), energy);
    let s = setup(jet(), defender(&[Darkness]));
    for (heads, dealt) in [(true, 0), (false, 70)] {
        let mut game = Game::from_state(s.clone(), coin_seed(&s, &jet_attack, heads));
        game.step(&jet_attack).unwrap();
        assert_eq!(logged(&game, EventKind::CoinFlip).len(), 1);
        let total: i16 = hits(&game, 1).iter().map(|h| h.1).sum();
        assert_eq!(total, dealt);
    }
    // No Darkness Energy: no coin, the damage lands.
    let game = attack(jet(), 0, defender(&[Water]), None);
    assert!(logged(&game, EventKind::CoinFlip).is_empty());
    assert_eq!(hits(&game, 1), vec![(Some(fezandipiti_twm()), 70)]);
    // Bronzong's 10 less comes first; a fully absorbed hit needs no coin.
    let mut s = setup(
        with_energy(charmander(), &[Fire, Fire]),
        defender(&[Darkness]),
    );
    s.players[1].bench = vec![InPlay::new(bronzong(), 0)];
    s.players[1].bench.push(InPlay::new(bronzong(), 0));
    s.players[1].bench.push(InPlay::new(bronzong(), 0));
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(0)).unwrap();
    assert!(logged(&game, EventKind::CoinFlip).is_empty());
}

#[test]
fn adrena_pheromone_is_skipped_by_ignore_defender_effects() {
    let drill = with_energy(print("JTG", "121"), &[Water; 3]);
    let game = attack(drill, 1, with_energy(fezandipiti_twm(), &[Darkness]), None);
    assert!(logged(&game, EventKind::CoinFlip).is_empty());
    assert_eq!(hits(&game, 1), vec![(Some(fezandipiti_twm()), 150)]);
}

fn thick_scale() -> CardId {
    print("ASC", "211")
}

fn jamming_tower() -> CardId {
    print("TWM", "153")
}

#[test]
fn thick_scale_takes_50_less_from_grass_fire_water_and_lightning() {
    let scaled = || holding(dragapult(), thick_scale());
    // Mega Camerupt ex Roasting Heat (Fire, 80), Mega Manectric ex Flash Ray (Lightning, 120),
    // Mega Abomasnow ex Frost Barrier (Water, 200), Mega Heracross ex Mountain Ramming (Grass, 170).
    let cases = [
        (print("MEG", "22"), vec![Fire], 0, 80),
        (print("MEG", "50"), vec![EnergyType::Lightning; 2], 0, 120),
        (print("MEG", "36"), vec![Water; 3], 1, 200),
        (print("PFL", "4"), vec![EnergyType::Grass; 3], 1, 170),
    ];
    for (card, cost, index, damage) in cases {
        let game = attack(with_energy(card, &cost), index, scaled(), None);
        assert_eq!(hits(&game, 1), vec![(Some(dragapult()), damage - 50)]);
        // Without the Tool, or on a non-Dragon Pokémon, nothing is cut.
        let game = attack(
            with_energy(card, &cost),
            index,
            InPlay::new(dragapult(), 0),
            None,
        );
        assert_eq!(hits(&game, 1), vec![(Some(dragapult()), damage)]);
        let game = attack(
            with_energy(card, &cost),
            index,
            holding(kangaskhan(), thick_scale()),
            None,
        );
        assert_eq!(hits(&game, 1)[0].1, damage);
        // Off under Jamming Tower.
        let game = attack(
            with_energy(card, &cost),
            index,
            scaled(),
            Some((jamming_tower(), 1)),
        );
        assert_eq!(hits(&game, 1), vec![(Some(dragapult()), damage)]);
    }
    // Psychic and Dragon attackers are not cut: Latias ex Eon Blade (200), Dragapult Jet Headbutt (70).
    let game = attack(blade(), 0, scaled(), None);
    assert_eq!(hits(&game, 1), vec![(Some(dragapult()), 200)]);
    let game = attack(jet(), 0, scaled(), None);
    assert_eq!(hits(&game, 1), vec![(Some(dragapult()), 70)]);
}

fn drednaw() -> CardId {
    print("SCR", "44")
}

fn carracosta() -> CardId {
    print("BLK", "23")
}

fn milotic_ex() -> CardId {
    print("SSP", "42")
}

fn clefable() -> CardId {
    print("POR", "31")
}

fn dewgong() -> CardId {
    print("PFL", "22")
}

fn sail_fossil() -> CardId {
    print("POR", "69")
}

fn boss() -> CardId {
    print("MEG", "114")
}

fn catcher() -> CardId {
    print("SVI", "187")
}

#[test]
fn impervious_shell_prevents_attack_damage_of_200_or_more() {
    // Eon Blade (200) does nothing; smaller damage lands (Drednaw is weak to Lightning only).
    assert!(dealt(blade(), 0, InPlay::new(drednaw(), 0)).is_empty());
    assert_eq!(
        dealt(jet(), 0, InPlay::new(drednaw(), 0)),
        vec![(Some(drednaw()), 70)]
    );
    // The comparison is the last step: 20 less brings 200 down to 180, which lands in full.
    let mut cut = InPlay::new(drednaw(), 0);
    cut.markers.push(marker(MarkerKind::TakesLess(20)));
    assert_eq!(dealt(blade(), 0, cut), vec![(Some(drednaw()), 180)]);
    // A Berry stays when the damage is prevented.
    let game = attack(blade(), 0, holding(drednaw(), haban()), None);
    assert!(hits(&game, 1).is_empty());
    assert_eq!(their_tool(&game), Some(haban()));
}

#[test]
fn mighty_shell_stops_damage_and_effects_from_pokemon_with_special_energy() {
    // Jet Headbutt (70) and Mind Bend (60 and Confusion) from a Pokémon with a Mist Energy.
    let mut jet_mist = jet();
    jet_mist.energy.push(mist_energy());
    assert!(dealt(jet_mist, 0, InPlay::new(carracosta(), 0)).is_empty());
    let game = attack(
        with_mist(mind_bend()),
        0,
        InPlay::new(carracosta(), 0),
        None,
    );
    assert!(hits(&game, 1).is_empty());
    assert_eq!(conditions(&game), 0);
    // Cruel Arrow into the Bench is stopped too.
    let game = arrow_at(
        InPlay::new(froakie(), 0),
        vec![InPlay::new(carracosta(), 0)],
        Slot::Bench(0),
    );
    assert_eq!(hits(&game, 1), vec![(Some(carracosta()), 100)]);
    let mut special_arrow = arrow();
    special_arrow.energy.push(mist_energy());
    let mut s = setup(special_arrow, InPlay::new(froakie(), 0));
    s.players[1].bench = vec![InPlay::new(carracosta(), 0)];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(0)).unwrap();
    game.step(&theirs(Slot::Bench(0))).unwrap();
    assert!(hits(&game, 1).is_empty());
    // Only Basic Energy: damage and Confusion land as usual.
    assert_eq!(
        dealt(jet(), 0, InPlay::new(carracosta(), 0)),
        vec![(Some(carracosta()), 70)]
    );
    let game = attack(mind_bend(), 0, InPlay::new(carracosta(), 0), None);
    assert_eq!(conditions(&game), 1);
}

#[test]
fn sparkling_scales_stops_damage_and_effects_from_tera_pokemon() {
    // Dragapult ex is a Tera Pokémon: Jet Headbutt does nothing; Charmander still hurts.
    assert!(dealt(jet(), 0, InPlay::new(milotic_ex(), 0)).is_empty());
    assert_eq!(
        dealt(claws(), 0, InPlay::new(milotic_ex(), 0)),
        vec![(Some(milotic_ex()), 30)]
    );
    // Phantom Dive: no counters on the Benched Milotic ex, so only Charmander is a target.
    let mut s = setup(dive(), InPlay::new(kangaskhan(), 0));
    s.players[1].bench = vec![InPlay::new(milotic_ex(), 0), InPlay::new(charmander(), 0)];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(1)).unwrap();
    assert_eq!(game.legal_actions(), vec![theirs(Slot::Bench(1))]);
    // Munkidori's Mind Bend confuses a Milotic ex: it is not a Tera Pokémon.
    let game = attack(mind_bend(), 0, InPlay::new(milotic_ex(), 0), None);
    assert_eq!(conditions(&game), 1);
}

#[test]
fn luminous_wing_stops_effects_of_abilities_only() {
    // Adrena-Brain (an Ability): the protected Pokémon is not offered, as Active or on the Bench.
    let with = |active: CardId, bench: CardId| {
        let mut s = setup(InPlay::new(charmander(), 0), InPlay::new(active, 0));
        s.players[1].bench = vec![InPlay::new(bench, 0)];
        adrena_brain(s).legal_actions()
    };
    assert_eq!(with(skeledirge(), clefable()), vec![theirs(Slot::Active)]);
    assert_eq!(with(clefable(), skeledirge()), vec![theirs(Slot::Bench(0))]);
    // Attack effects and damage still reach it: Mind Bend confuses and hurts.
    let game = attack(mind_bend(), 0, InPlay::new(clefable(), 0), None);
    assert_eq!(conditions(&game), 1);
    assert_eq!(hits(&game, 1), vec![(Some(clefable()), 60)]);
}

#[test]
fn thick_fat_takes_thirty_less_from_fire_and_water_attackers() {
    // Talonflame POR 14 Fire Wing (110, Fire) and Quaquaval SSP 52 Hydro Splash (120, Water).
    let fire = || with_energy(print("POR", "14"), &[Fire, Fire]);
    let wet = || with_energy(print("SSP", "52"), &[Water, Water]);
    let thick = || InPlay::new(dewgong(), 0);
    assert_eq!(dealt(fire(), 0, thick()), vec![(Some(dewgong()), 80)]);
    assert_eq!(dealt(wet(), 0, thick()), vec![(Some(dewgong()), 90)]);
    // Other types are not cut: Dragapult Jet Headbutt (Dragon).
    assert_eq!(dealt(jet(), 0, thick()), vec![(Some(dewgong()), 70)]);
}

/// Player 0 plays `card` (a gust) against player 1's `protected` Pokémon, as the Active or as
/// Bench slot 0, with a Benched Charmander as the other choice; the coin of the card flips `heads`.
fn gust_card(card: CardId, protected: InPlay, on_bench: bool, heads: bool) -> Game {
    // Only Pokémon Catcher flips a coin.
    let flips = card == catcher();
    let mut s = setup(InPlay::new(charmander(), 0), InPlay::new(froakie(), 0));
    s.players[0].hand = vec![card];
    if on_bench {
        s.players[1].bench = vec![protected, InPlay::new(charmander(), 0)];
    } else {
        s.players[1].active = Some(protected);
        s.players[1].bench = vec![InPlay::new(charmander(), 0)];
    }
    let play = Action::PlayTrainer(card);
    let seed = if flips {
        coin_seed(&s, &play, heads)
    } else {
        1
    };
    let mut game = Game::from_state(s, seed);
    game.step(&play).unwrap();
    game
}

#[test]
fn protective_sail_stops_the_effects_of_their_supporters_only() {
    let both = vec![theirs(Slot::Bench(0)), theirs(Slot::Bench(1))];
    let fossil_in = |card: CardId| {
        let mut game = gust_card(card, InPlay::new(sail_fossil(), 0), true, true);
        assert_eq!(game.legal_actions(), both);
        game.step(&theirs(Slot::Bench(0))).unwrap();
        assert!(in_main(&game));
        game.state.players[1].active.as_ref().unwrap().top_card() == sail_fossil()
    };
    // Boss's Orders may choose the Benched fossil, and is then blocked.
    assert!(!fossil_in(boss()));
    // An Item is not a Supporter: Pokémon Catcher switches the fossil in.
    assert!(fossil_in(catcher()));
    // The fossil as the Active doesn't stop it: the gust is an effect on the Benched Pokémon.
    let game = gust_card(boss(), InPlay::new(sail_fossil(), 0), false, true);
    assert_eq!(game.legal_actions(), vec![theirs(Slot::Bench(0))]);
}

#[test]
fn snow_camouflage_stops_the_effects_of_their_items_and_supporters() {
    // Cetitan ex DRI 65 and Fraxure SFA 45 print the same text.
    for card in [print("DRI", "65"), print("SFA", "45")] {
        // Chosen on the Bench, it blocks Boss's Orders and Pokémon Catcher.
        for gust in [boss(), catcher()] {
            let mut game = gust_card(gust, InPlay::new(card, 0), true, true);
            game.step(&theirs(Slot::Bench(0))).unwrap();
            assert!(in_main(&game));
            assert!(logged(&game, EventKind::Switch).is_empty());
        }
        // As the Active, it doesn't stop the gust: that is an effect on the Benched Pokémon.
        let game = gust_card(catcher(), InPlay::new(card, 0), false, true);
        assert_eq!(game.legal_actions(), vec![theirs(Slot::Bench(0))]);
        // Tails: the Item does nothing anyway.
        let game = gust_card(catcher(), InPlay::new(card, 0), true, false);
        assert!(in_main(&game));
    }
}

/// Klinklang BLK 63 Gear Coating (Metal, 20 less, stacks) and Aurorus POR 24 Tundra Wall (Water,
/// 50 less, doesn't stack).
fn klinklang() -> CardId {
    print("BLK", "63")
}

fn aurorus() -> CardId {
    print("POR", "24")
}

#[test]
fn energized_pokemon_take_less_after_weakness() {
    // Jet Headbutt (70) into player 1's `defender`, with `bench` and `stadium` (Pyroduct).
    let dealt = |defender: InPlay, bench: Vec<InPlay>, stadium: Option<(CardId, usize)>| {
        let mut s = setup(jet(), defender);
        s.players[1].bench = bench;
        s.stadium = stadium;
        let mut game = Game::from_state(s, 1);
        game.step(&Action::Attack(0)).unwrap();
        hits(&game, 1).iter().map(|h| h.1).sum::<i16>()
    };
    let metal = || with_energy(charmander(), &[Metal]);
    let wet = || with_energy(charmander(), &[Water]);
    let holder = |c: CardId| InPlay::new(c, 0);
    // Klinklang: only a Pokémon with a Metal Energy, 20 less per holder.
    assert_eq!(dealt(metal(), vec![], None), 70);
    assert_eq!(dealt(metal(), vec![holder(klinklang())], None), 50);
    assert_eq!(
        dealt(
            metal(),
            vec![holder(klinklang()), holder(klinklang())],
            None
        ),
        30
    );
    assert_eq!(dealt(wet(), vec![holder(klinklang())], None), 70);
    assert_eq!(
        dealt(
            InPlay::new(charmander(), 0),
            vec![holder(klinklang())],
            None
        ),
        70
    );
    // The holder itself, in the Active Spot, with a Metal Energy.
    assert_eq!(dealt(with_energy(klinklang(), &[Metal]), vec![], None), 50);
    // Aurorus: 50 less for a Water Energy, and two Aurorus are still 50.
    assert_eq!(dealt(wet(), vec![holder(aurorus())], None), 20);
    assert_eq!(
        dealt(wet(), vec![holder(aurorus()), holder(aurorus())], None),
        20
    );
    assert_eq!(dealt(metal(), vec![holder(aurorus())], None), 70);
    // Both on one Pokémon with both Energy: 70 - 20 - 50.
    let both = with_energy(charmander(), &[Metal, Water]);
    assert_eq!(
        dealt(both, vec![holder(klinklang()), holder(aurorus())], None),
        0
    );
    // The opponent's holder does not help, and Legendary Pyroduct switches the Ability off.
    let mut s = setup(jet(), wet());
    s.players[0].bench = vec![holder(aurorus())];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(hits(&game, 1), vec![(Some(charmander()), 70)]);
    let lab = Some((print("DLR", "94"), 0));
    assert_eq!(dealt(metal(), vec![holder(klinklang())], lab), 70);
}

/// Steven's Carbink DRI 86 (Basic): Stone Palace; Steven's Metagross ex DRI 145 is a big Steven's Pokémon.
fn carbink() -> CardId {
    print("DRI", "86")
}

#[test]
fn stone_palace_cuts_30_for_stevens_pokemon_once() {
    let dealt = |defender: CardId, bench: Vec<InPlay>| {
        let mut s = setup(jet(), InPlay::new(defender, 0));
        s.players[1].bench = bench;
        let mut game = Game::from_state(s, 1);
        game.step(&Action::Attack(0)).unwrap();
        hits(&game, 1).iter().map(|h| h.1).sum::<i16>()
    };
    let metagross = print("DRI", "145");
    let holder = || InPlay::new(carbink(), 0);
    assert_eq!(dealt(metagross, vec![]), 70);
    assert_eq!(dealt(metagross, vec![holder()]), 40);
    // A second Stone Palace does not stack.
    assert_eq!(dealt(metagross, vec![holder(), holder()]), 40);
    // Only Steven's Pokémon, and only from the Bench.
    assert_eq!(dealt(charmander(), vec![holder()]), 70);
    let mut s = setup(jet(), InPlay::new(metagross, 0));
    s.players[1].bench = vec![InPlay::new(charmander(), 0)];
    s.players[1].active = Some(InPlay::new(carbink(), 0));
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(hits(&game, 1), vec![(Some(carbink()), 70)]);
    // The attacker's own Carbink does not protect the defender.
    let mut s = setup(jet(), InPlay::new(metagross, 0));
    s.players[0].bench = vec![holder()];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(hits(&game, 1), vec![(Some(metagross), 70)]);
}

/// Bastiodon PBL 62 (Stage 2): Ancient Bulwark.
fn bastiodon() -> CardId {
    print("PBL", "62")
}

#[test]
fn ancient_bulwark_stops_damage_from_attackers_with_few_energy() {
    // Player 0's Dragapult ex has `attached` Energy and uses Jet Headbutt (70) into Charmander.
    let dealt = |attached: usize, bench: Vec<InPlay>| {
        let mut s = setup(
            with_energy(dragapult(), &vec![Water; attached]),
            InPlay::new(charmander(), 0),
        );
        s.players[1].bench = bench;
        let mut game = Game::from_state(s, 1);
        game.step(&Action::Attack(0)).unwrap();
        hits(&game, 1).iter().map(|h| h.1).sum::<i16>()
    };
    let holder = || InPlay::new(bastiodon(), 0);
    assert_eq!(dealt(1, vec![]), 70);
    assert_eq!(dealt(1, vec![holder()]), 0);
    assert_eq!(dealt(2, vec![holder()]), 0);
    assert_eq!(dealt(3, vec![holder()]), 70);
    // Bastiodon in the Active Spot is not "on your Bench": it protects nobody.
    let mut s = setup(
        with_energy(dragapult(), &[Water]),
        InPlay::new(bastiodon(), 0),
    );
    s.players[1].bench = vec![InPlay::new(charmander(), 0)];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(hits(&game, 1), vec![(Some(bastiodon()), 70)]);
    // Its own Ability off (Legendary Pyroduct): the hit lands.
    let mut s = setup(
        with_energy(dragapult(), &[Water]),
        InPlay::new(charmander(), 0),
    );
    s.players[1].bench = vec![holder()];
    s.stadium = Some((print("DLR", "94"), 0));
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(hits(&game, 1), vec![(Some(charmander()), 70)]);
}

/// Rhyperior SCR 76 (Stage 2): Wide Wall.
fn rhyperior() -> CardId {
    print("SCR", "76")
}

#[test]
fn wide_wall_stops_supporter_effects_on_its_owners_pokemon() {
    let (boss, lisia, catcher) = (
        print("MEG", "114"),
        print("SSP", "179"),
        print("TEF", "157"),
    );
    // Player 0 holds the cards; player 1 has `active` and a Benched Froakie.
    let board = |active: CardId, bench: CardId| {
        let mut s = trainer_base(3);
        s.players[0].hand = vec![boss, lisia, catcher];
        s.players[1].active = Some(InPlay::new(active, 0));
        s.players[1].bench = vec![InPlay::new(bench, 0)];
        Game::from_state(s, 1)
    };
    let their_active = |game: &Game| game.state.players[1].active.as_ref().unwrap().top_card();
    // Without Rhyperior Boss's Orders gusts.
    let mut game = board(charmander(), froakie());
    game.step(&Action::PlayTrainer(boss)).unwrap();
    game.step(&theirs(Slot::Bench(0))).unwrap();
    assert_eq!(their_active(&game), froakie());
    // Rhyperior in the Active Spot: the card can be played and the Benched Pokémon chosen, but
    // the effect is blocked and does nothing.
    for supporter in [boss, lisia] {
        let mut game = board(rhyperior(), froakie());
        assert!(can_play(&game, supporter));
        game.step(&Action::PlayTrainer(supporter)).unwrap();
        game.step(&theirs(Slot::Bench(0))).unwrap();
        assert!(in_main(&game));
        assert_eq!(their_active(&game), rhyperior());
        assert_eq!(game.state.players[1].bench[0].top_card(), froakie());
        assert!(logged(&game, EventKind::Switch).is_empty());
    }
    // An Item is not stopped (Prime Catcher still gusts).
    let mut game = board(rhyperior(), froakie());
    game.step(&Action::PlayTrainer(catcher)).unwrap();
    game.step(&theirs(Slot::Bench(0))).unwrap();
    assert_eq!(their_active(&game), froakie());
    // Rhyperior on the Bench: no shield (the Ability works in the Active Spot only).
    let mut game = board(charmander(), rhyperior());
    game.step(&Action::PlayTrainer(boss)).unwrap();
    game.step(&theirs(Slot::Bench(0))).unwrap();
    assert_eq!(their_active(&game), rhyperior());
    // The owner's own Supporter is not stopped: Rhyperior is mine, I gust.
    let mut s = trainer_base(3);
    s.players[0].active = Some(InPlay::new(rhyperior(), 0));
    s.players[0].hand = vec![boss];
    s.players[1].bench = vec![InPlay::new(froakie(), 0)];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::PlayTrainer(boss)).unwrap();
    game.step(&theirs(Slot::Bench(0))).unwrap();
    assert_eq!(their_active(&game), froakie());
}

/// Regirock JTG 82 (Basic, weak to Grass): Rock Armor.
fn regirock() -> CardId {
    print("JTG", "82")
}

#[test]
fn regirock_takes_30_less_with_any_energy_after_weakness() {
    // Exeggcute PRE 1 Ram (30 for [G, C]) is a Grass attacker: 30 × 2 − 30 = 30, not (30 − 30) × 2.
    let ram = || with_energy(print("PRE", "1"), &[EnergyType::Grass, EnergyType::Grass]);
    let rock = |energy: &[EnergyType]| with_energy(regirock(), energy);
    assert_eq!(
        dealt(ram(), 0, rock(&[Water])),
        vec![(Some(regirock()), 30)]
    );
    // No Energy attached: the full 60.
    assert_eq!(dealt(ram(), 0, rock(&[])), vec![(Some(regirock()), 60)]);
    // Jet Headbutt 70 (no Weakness): 40 with Energy, 70 without.
    assert_eq!(dealt(jet(), 0, rock(&[Fire])), vec![(Some(regirock()), 40)]);
    assert_eq!(dealt(jet(), 0, rock(&[])), vec![(Some(regirock()), 70)]);
    // A Benched Regirock takes less too: Cruel Arrow 100 − 30.
    let mut s = setup(arrow(), InPlay::new(charmander(), 0));
    s.players[1].bench = vec![rock(&[Water])];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(0)).unwrap();
    game.step(&theirs(Slot::Bench(0))).unwrap();
    assert_eq!(hits(&game, 1), vec![(Some(regirock()), 70)]);
}

/// Steelix DLR 52 (Stage 1, 190 HP, weak to Grass): High Density Armor.
fn steelix() -> CardId {
    print("DLR", "52")
}

#[test]
fn steelix_takes_60_less_while_at_full_hp() {
    // Jet Headbutt 70: 10 at full HP, 70 once it has any damage on it.
    assert_eq!(
        dealt(jet(), 0, InPlay::new(steelix(), 0)),
        vec![(Some(steelix()), 10)]
    );
    let mut hurt = InPlay::new(steelix(), 0);
    hurt.damage = 10;
    assert_eq!(dealt(jet(), 0, hurt), vec![(Some(steelix()), 70)]);
    // Eon Blade 200 (the Ability is checked before this hit): 140.
    assert_eq!(
        dealt(blade(), 0, InPlay::new(steelix(), 0)),
        vec![(Some(steelix()), 140)]
    );
    // Fire Claws 30 is cut to nothing: no Damage event at all.
    assert!(dealt(claws(), 0, InPlay::new(steelix(), 0)).is_empty());
    // Its Ability off (Legendary Pyroduct, Steelix is a Stage 1): the full 70.
    let game = attack(
        jet(),
        0,
        InPlay::new(steelix(), 0),
        Some((print("DLR", "94"), 1)),
    );
    assert_eq!(hits(&game, 1), vec![(Some(steelix()), 70)]);
}

#[test]
fn lava_wall_stops_damage_from_burned_pokemon_next_turn() {
    // Heatran PBL 7 Lava Wall (index 1, [R][R][C], 120).
    let heatran = print("PBL", "7");
    // Their Dragapult ex Jet Headbutt (70) in turn 4, Burned or not.
    let hit_by = |burned: bool| {
        let s = setup(
            with_energy(heatran, &[Fire; 3]),
            with_energy(dragapult(), &[Water]),
        );
        let mut game = Game::from_state(s, 1);
        game.step(&Action::Attack(1)).unwrap();
        // The Burn check of the Checkup is over: set the condition now.
        game.state.players[1].active.as_mut().unwrap().burned = burned;
        game.step(&Action::Attack(0)).unwrap();
        game
    };
    assert_eq!(hits(&hit_by(false), 0), vec![(Some(heatran), 70)]);
    let game = hit_by(true);
    assert!(hits(&game, 0).is_empty());
    assert_eq!(game.state.turn, 5);
    // Damage from a Burned Pokémon stops only for Heatran: its marker is on it alone.
    let mut s = setup(
        with_energy(heatran, &[Fire; 3]),
        with_energy(dragapult(), &[Water]),
    );
    s.players[0].bench = vec![InPlay::new(kangaskhan(), 0)];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(1)).unwrap();
    assert_eq!(
        game.state.players[0].active.as_ref().unwrap().markers.len(),
        1
    );
    assert!(game.state.players[0].bench[0].markers.is_empty());
}

/// Miraidon SSP 69 C.O.D.E.: Protect ([L][C], 40); the Future Miraidon TEF 121 is on the Bench.
#[test]
fn code_protect_stops_pokemon_ex_damaging_my_future_pokemon_next_turn() {
    let (miraidon, future) = (print("SSP", "69"), print("TEF", "121"));
    let setup_protect = || {
        let mut s = setup(with_energy(miraidon, &[Lightning, Water]), arrow());
        s.players[0].bench = vec![InPlay::new(future, 0), InPlay::new(kangaskhan(), 0)];
        s.players[1].hand = vec![print("MEG", "114")];
        s
    };
    // Their Cruel Arrow (an ex, 100) at `target`, after my Protect.
    let arrow_at_me = |target: Slot| {
        let mut game = Game::from_state(setup_protect(), 1);
        game.step(&Action::Attack(0)).unwrap();
        game.step(&Action::Attack(0)).unwrap();
        game.step(&theirs(target)).unwrap();
        game
    };
    // The Active and the Benched Future Pokémon take nothing; the other Pokémon ex takes 100.
    assert!(hits(&arrow_at_me(Slot::Active), 0).is_empty());
    assert!(hits(&arrow_at_me(Slot::Bench(0)), 0).is_empty());
    assert_eq!(
        hits(&arrow_at_me(Slot::Bench(1)), 0),
        vec![(Some(kangaskhan()), 100)]
    );
    // A Pokémon that is not an ex still hurts it: Charmander's Fire Claws (30).
    let mut s = setup(
        with_energy(miraidon, &[Lightning, Water]),
        with_energy(charmander(), &[Fire, Fire]),
    );
    s.players[0].bench = vec![InPlay::new(future, 0)];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(0)).unwrap();
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(hits(&game, 0), vec![(Some(miraidon), 30)]);
    // Gusted to the Bench, Miraidon is no longer Active: the effect ends for all of them.
    let mut game = Game::from_state(setup_protect(), 1);
    game.step(&Action::Attack(0)).unwrap();
    game.step(&Action::PlayTrainer(print("MEG", "114")))
        .unwrap();
    game.step(&theirs(Slot::Bench(1))).unwrap();
    assert_eq!(
        game.state.players[0].active.as_ref().unwrap().top_card(),
        kangaskhan()
    );
    game.step(&Action::Attack(0)).unwrap();
    game.step(&theirs(Slot::Bench(0))).unwrap();
    assert_eq!(hits(&game, 0), vec![(Some(future), 100)]);
}
