//! Pokémon Tools and Stadiums: Jamming Tower, Tool and Stadium removal, Tool counts, the ACE
//! SPEC lock, Air Balloon and Growing Grass Energy.

use crate::common::*;
use pkm_engine::actions::Action;
use pkm_engine::cards::EnergyType::{
    Darkness, Fighting, Fire, Grass, Lightning, Metal, Psychic, Water,
};
use pkm_engine::cards::{CardId, EnergyType};
use pkm_engine::effects::{MarkerKind, PromptKind};
use pkm_engine::game::Game;
use pkm_engine::max_hp;
use pkm_engine::observe::effect_prompt;
use pkm_engine::state::{Decision, EventKind, GameResult, InPlay, Marker, Rotation, Slot, State};
use pkm_engine::testing::{energy, in_main, logged, options, print};

fn cape() -> CardId {
    print("TEF", "152")
}
fn helmet() -> CardId {
    print("TWM", "158")
}
fn fan() -> CardId {
    print("TWM", "150")
}
fn pearl() -> CardId {
    print("JTG", "151")
}
fn balloon() -> CardId {
    print("BLK", "79")
}
fn tower() -> CardId {
    print("TWM", "153")
}
fn area_zero() -> CardId {
    print("SCR", "131")
}
fn genesect() -> CardId {
    print("SFA", "40")
}
fn seaking() -> CardId {
    print("TWM", "45")
}
fn mow_rotom() -> CardId {
    print("SCR", "8")
}
fn dragalge() -> CardId {
    print("CRI", "65")
}
fn skarmory() -> CardId {
    print("TWM", "119")
}
fn wooloo() -> CardId {
    print("SCR", "124")
}
fn chi_yu() -> CardId {
    print("TWM", "39")
}
fn dhelmise() -> CardId {
    print("MEG", "18")
}
fn heat_rotom() -> CardId {
    print("DRI", "43")
}
fn bronzong() -> CardId {
    print("PFL", "72")
}
fn cobalion() -> CardId {
    print("BLK", "66")
}
fn probopass() -> CardId {
    print("TWM", "102")
}
fn minccino() -> CardId {
    print("TEF", "136")
}
fn scrapper() -> CardId {
    print("WHT", "85")
}
fn hammer() -> CardId {
    print("TWM", "148")
}
fn blower() -> CardId {
    print("SSP", "182")
}
fn grass_energy() -> CardId {
    print("POR", "86")
}
fn ogerpon() -> CardId {
    print("TWM", "25")
}
fn spiky() -> CardId {
    print("JTG", "159")
}
fn mist() -> CardId {
    print("TEF", "161")
}
fn lillies_clefairy() -> CardId {
    print("JTG", "56")
}

fn holding(mut mon: InPlay, tool: CardId) -> InPlay {
    mon.tools = vec![tool];
    mon
}

fn with_cards(mut mon: InPlay, cards: &[CardId]) -> InPlay {
    mon.energy.extend(cards);
    mon
}

/// Charmander ready to use Fire Claws (30).
fn claws() -> InPlay {
    with_energy(charmander(), &[Fire, Fire])
}

fn froakie_with(tool: CardId) -> InPlay {
    holding(InPlay::new(froakie(), 0), tool)
}

/// Player 0 attacks, player 1 defends and keeps a Froakie on the Bench.
fn board(attacker: InPlay, defender: InPlay) -> State {
    let mut s = setup(attacker, defender);
    s.players[1].bench.push(InPlay::new(froakie(), 0));
    s
}

fn attack_with(s: State, index: u8) -> Game {
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(index)).unwrap();
    game
}

fn can_play(game: &Game, c: CardId) -> bool {
    game.legal_actions().contains(&Action::PlayTrainer(c))
}

fn discards(game: &Game) -> Vec<(u8, Option<CardId>, i16)> {
    logged(game, EventKind::Discard)
}

/// The Tool and Damage events of an attack, in order.
fn log(game: &Game) -> Vec<(EventKind, Option<CardId>, i16)> {
    let kinds = [EventKind::Discard, EventKind::Damage];
    let mut out = Vec::new();
    for e in &game.state.events {
        if kinds.contains(&e.kind) {
            out.push((e.kind, e.card, e.value));
        }
    }
    out
}

fn sorted_cards(s: &State, player: usize) -> Vec<CardId> {
    sorted(s.cards_of(player))
}

#[test]
fn jamming_tower_turns_off_tools() {
    // Their Charmander with Hero's Cape carries 150 damage; the Tower lowers its HP to 80.
    let mut hurt = holding(InPlay::new(charmander(), 0), cape());
    hurt.damage = 150;
    let mut s = board(InPlay::new(charmander(), 0), hurt);
    s.players[0].hand = vec![tower()];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::PlayTrainer(tower())).unwrap();
    assert_eq!(
        logged(&game, EventKind::KnockOut),
        vec![(1, Some(charmander()), 0)]
    );
    assert_eq!(game.state.players[0].prizes.len(), 5);

    // Lucky Helmet and Handheld Fan react only without the Tower.
    for (on, draws, asks) in [(false, true, true), (true, false, false)] {
        let mut s = board(claws(), froakie_with(helmet()));
        s.stadium = on.then_some((tower(), 1));
        let game = attack_with(s, 0);
        let drew = logged(&game, EventKind::Draw).iter().any(|d| d.2 == 2);
        assert_eq!(drew, draws, "Lucky Helmet, Tower {on}");
        let mut s = board(claws(), froakie_with(fan()));
        s.players[0].bench.push(InPlay::new(froakie(), 0));
        s.stadium = on.then_some((tower(), 1));
        let game = attack_with(s, 0);
        assert_eq!(!in_main(&game), asks, "Handheld Fan, Tower {on}");
    }

    // Air Balloon: Retreat Cost 3 with 1 Energy attached.
    let mut s = board(
        with_cards(holding(InPlay::new(kangaskhan(), 0), balloon()), &[water()]),
        InPlay::new(froakie(), 0),
    );
    s.players[0].bench.push(InPlay::new(froakie(), 0));
    let game = Game::from_state(s.clone(), 1);
    assert!(game.legal_actions().contains(&Action::Retreat { to: 0 }));
    s.stadium = Some((tower(), 1));
    let game = Game::from_state(s, 1);
    assert!(!game.legal_actions().contains(&Action::Retreat { to: 0 }));

    // Lillie's Pearl: 1 Prize card fewer for Lillie's Pokémon, but not under the Tower.
    for (on, left) in [(false, 5), (true, 4)] {
        let mut clefairy = holding(InPlay::new(lillies_clefairy(), 0), pearl());
        clefairy.damage = 150;
        let mut s = board(with_energy(latias(), &[Psychic; 3]), clefairy);
        s.stadium = on.then_some((tower(), 0));
        let game = attack_with(s, 0);
        assert_eq!(game.state.players[0].prizes.len(), left, "Tower {on}");
    }

    // Genesect with a Tool still locks ACE SPEC cards: the Tool is attached, only without effect.
    let mut s = board(
        InPlay::new(charmander(), 0),
        holding(InPlay::new(genesect(), 0), helmet()),
    );
    s.players[0].hand = vec![cape()];
    s.stadium = Some((tower(), 1));
    let game = Game::from_state(s, 1);
    assert!(
        !game
            .legal_actions()
            .iter()
            .any(|a| matches!(a, Action::AttachTool { .. }))
    );
}

#[test]
fn air_balloon_lowers_the_retreat_cost_by_two() {
    let mut s = board(
        with_cards(holding(InPlay::new(kangaskhan(), 0), balloon()), &[water()]),
        InPlay::new(froakie(), 0),
    );
    s.players[0].bench.push(InPlay::new(froakie(), 0));
    let mut game = Game::from_state(s.clone(), 1);
    game.step(&Action::Retreat { to: 0 }).unwrap();
    assert_eq!(discards(&game).len(), 1);
    assert_eq!(
        game.state.players[0].active.as_ref().unwrap().top_card(),
        froakie()
    );
    // Without it the Retreat Cost of 3 is out of reach; a cost never drops below 0.
    s.players[0].active.as_mut().unwrap().tools.clear();
    let game = Game::from_state(s.clone(), 1);
    assert!(!game.legal_actions().contains(&Action::Retreat { to: 0 }));
    s.players[0].active = Some(holding(InPlay::new(froakie(), 0), balloon()));
    let game = Game::from_state(s, 1);
    assert!(game.legal_actions().contains(&Action::Retreat { to: 0 }));
}

#[test]
fn tool_removal_before_damage() {
    // Seaking: the Cape goes first, then 50 damage; Froakie (60 HP) is not Knocked Out.
    let seaking = with_energy(seaking(), &[Water]);
    let s = board(seaking, froakie_with(cape()));
    let before = sorted_cards(&s, 1);
    let game = attack_with(s, 0);
    assert_eq!(
        log(&game),
        vec![
            (EventKind::Discard, Some(cape()), 0),
            (EventKind::Damage, Some(froakie()), 50)
        ]
    );
    assert!(logged(&game, EventKind::KnockOut).is_empty());
    assert_eq!(sorted_cards(&game.state, 1), before);

    // A lower HP counts at the end of the attack: 100 damage on a Charmander that loses its Cape.
    let mut hurt = holding(InPlay::new(charmander(), 0), cape());
    hurt.damage = 100;
    let s = board(with_energy(mow_rotom(), &[Water]), hurt);
    let game = attack_with(s, 0);
    assert_eq!(logged(&game, EventKind::KnockOut).len(), 1);

    // Mow Rotom takes the Tool and the Special Energy: Spiky Energy is gone before the damage.
    let defender = with_cards(
        holding(InPlay::new(charmander(), 0), cape()),
        &[spiky(), water()],
    );
    let game = attack_with(board(with_energy(mow_rotom(), &[Water]), defender), 0);
    let defender = game.state.players[1].active.as_ref().unwrap();
    assert_eq!(
        (defender.tools.clone(), defender.energy.clone()),
        (vec![], vec![water()])
    );
    assert!(logged(&game, EventKind::Counters).is_empty());

    // Mist Energy stops the attack's effect: nothing is removed.
    let defender = with_cards(holding(InPlay::new(charmander(), 0), cape()), &[mist()]);
    let game = attack_with(board(with_energy(mow_rotom(), &[Water]), defender), 0);
    let defender = game.state.players[1].active.as_ref().unwrap();
    assert_eq!(
        (defender.tools.clone(), defender.energy.clone()),
        (vec![cape()], vec![mist()])
    );

    // Mega Dragalge ex: every Tool and Special Energy on their side, the Bench included.
    let mut s = board(
        with_energy(dragalge(), &[Water, Water]),
        with_cards(
            holding(InPlay::new(charmander(), 0), cape()),
            &[spiky(), energy(Fire)],
        ),
    );
    s.players[1].bench = vec![with_cards(froakie_with(helmet()), &[spiky()])];
    s.players[0].active.as_mut().unwrap().tools = vec![helmet()];
    let before = sorted_cards(&s, 1);
    let game = attack_with(s, 0);
    let (active, bench) = (
        game.state.players[1].active.as_ref().unwrap(),
        &game.state.players[1].bench[0],
    );
    assert_eq!(
        (active.tools.clone(), active.energy.clone()),
        (vec![], vec![energy(Fire)])
    );
    assert_eq!(
        (bench.tools.clone(), bench.energy.clone()),
        (vec![], vec![])
    );
    assert_eq!(
        game.state.players[0].active.as_ref().unwrap().tools,
        vec![helmet()]
    );
    assert_eq!(game.state.players[1].discard.len(), 4);
    assert_eq!(sorted_cards(&game.state, 1), before);
}

/// Their Active Ogerpon ex (a Tera Pokémon) with 6 Benched Pokémon under Area Zero Underdepths.
fn zero_board(attacker: InPlay) -> State {
    let mut s = setup(attacker, InPlay::new(ogerpon(), 0));
    s.players[1].bench = vec![InPlay::new(froakie(), 0); 6];
    s.stadium = Some((area_zero(), 1));
    s
}

#[test]
fn stadium_attacks_check_or_discard_the_stadium() {
    // Skarmory Big Storm: the Stadium goes, its owner fits their Bench; no Stadium: only damage.
    let skarmory = with_energy(skarmory(), &[Water; 3]);
    let s = zero_board(skarmory.clone());
    let before = sorted_cards(&s, 1);
    let mut game = attack_with(s, 1);
    assert_eq!(game.state.stadium, None);
    assert_eq!(discards(&game), vec![(1, Some(area_zero()), 0)]);
    assert_eq!(
        effect_prompt(&game.state).map(|p| p.kind),
        Some(PromptKind::DiscardBench)
    );
    assert_eq!(game.decision_player(), 1);
    game.step(&mine(Slot::Bench(0))).unwrap();
    assert_eq!(game.state.players[1].bench.len(), 5);
    assert_eq!(sorted_cards(&game.state, 1).len(), before.len());
    let mut s = setup(skarmory, InPlay::new(dragapult(), 0));
    s.players[1].bench.push(InPlay::new(froakie(), 0));
    let game = attack_with(s, 1);
    assert!(discards(&game).is_empty());
    assert_eq!(hits(&game, 1), vec![(Some(dragapult()), 90)]);

    // Wooloo: "you may" discard; Yes or Done after the damage.
    let wooloo = with_energy(wooloo(), &[Water; 2]);
    let mut s = board(wooloo.clone(), InPlay::new(dragapult(), 0));
    s.stadium = Some((area_zero(), 1));
    let mut game = attack_with(s.clone(), 0);
    assert_eq!(game.legal_actions(), vec![Action::Yes, Action::Done]);
    assert_eq!(hits(&game, 1), vec![(Some(dragapult()), 30)]);
    let mut declined = game.clone();
    game.step(&Action::Yes).unwrap();
    assert_eq!(game.state.stadium, None);
    assert_eq!(discards(&game), vec![(1, Some(area_zero()), 0)]);
    declined.step(&Action::Done).unwrap();
    assert_eq!(declined.state.stadium, Some((area_zero(), 1)));
    s.stadium = None;
    assert!(in_main(&attack_with(s, 0)));

    // Chi-Yu Ground Melter: +60 and the Stadium goes; none: 60.
    let chi_yu = with_energy(chi_yu(), &[Fire, Water]);
    let mut s = board(chi_yu, InPlay::new(dragapult(), 0));
    let none = attack_with(s.clone(), 1);
    assert_eq!(hits(&none, 1), vec![(Some(dragapult()), 60)]);
    s.stadium = Some((area_zero(), 0));
    let game = attack_with(s, 1);
    assert_eq!(hits(&game, 1), vec![(Some(dragapult()), 120)]);
    assert_eq!(game.state.stadium, None);
    assert_eq!(game.state.players[0].discard, vec![area_zero()]);

    // Dhelmise: +50 for my Stadium only.
    let dhelmise = with_energy(dhelmise(), &[Grass, Water]);
    for (owner, damage) in [(0, 80), (1, 30)] {
        let mut s = board(dhelmise.clone(), InPlay::new(dragapult(), 0));
        s.stadium = Some((area_zero(), owner));
        let game = attack_with(s, 0);
        assert_eq!(hits(&game, 1), vec![(Some(dragapult()), damage)], "{owner}");
        assert!(game.state.stadium.is_some());
    }
}

#[test]
fn tool_count_and_tool_bonus_attacks() {
    let target = || InPlay::new(dragapult(), 0);
    let damage = |s: State, index: u8| hits(&attack_with(s, index), 1)[0].1;

    // Heat Rotom: 30 per Tool on my Pokémon (their Tools do not count).
    let rotom = holding(with_energy(heat_rotom(), &[Water; 2]), helmet());
    let mut s = board(rotom, holding(target(), fan()));
    s.players[0].bench.push(froakie_with(fan()));
    s.players[0].bench.push(InPlay::new(froakie(), 0));
    assert_eq!(damage(s.clone(), 1), 60);
    // ... counted even under Jamming Tower.
    s.stadium = Some((tower(), 1));
    assert_eq!(damage(s, 1), 60);

    // Bronzong Tool Drop: 40 per Tool on all Pokémon: 1 of mine, 2 of theirs.
    let mut s = board(
        holding(with_energy(bronzong(), &[Water; 3]), helmet()),
        holding(target(), fan()),
    );
    s.players[1].bench = vec![froakie_with(helmet())];
    assert_eq!(damage(s.clone(), 1), 120);
    s.stadium = Some((tower(), 1));
    assert_eq!(damage(s, 1), 120);

    // Cobalion Metal Arms: 80, or 120 with a Tool on itself.
    let arms = with_energy(cobalion(), &[Metal, Metal, Water]);
    assert_eq!(damage(board(arms.clone(), target()), 1), 80);
    assert_eq!(damage(board(holding(arms, helmet()), target()), 1), 120);

    // Probopass Assault Laser: +80 when their Active has a Tool, not their Bench.
    let laser = with_energy(probopass(), &[Water; 3]);
    assert_eq!(
        damage(board(laser.clone(), holding(target(), fan())), 0),
        160
    );
    let mut s = board(laser, target());
    s.players[1].bench = vec![froakie_with(fan())];
    assert_eq!(damage(s, 0), 80);
}

#[test]
fn discard_up_to_two_tools() {
    // Minccino Cleaning Up: their Pokémon with a Tool, a pick at a time, at most two.
    let minccino = with_energy(minccino(), &[Water; 2]);
    let mut s = board(
        minccino.clone(),
        holding(InPlay::new(charmander(), 0), cape()),
    );
    s.players[1].bench = vec![froakie_with(helmet())];
    let before = sorted_cards(&s, 1);
    let mut game = attack_with(s, 1);
    assert_eq!(
        game.legal_actions(),
        vec![theirs(Slot::Active), theirs(Slot::Bench(0)), Action::Done]
    );
    assert_eq!(
        effect_prompt(&game.state).map(|p| (p.kind, p.count, p.max)),
        Some((PromptKind::DiscardEnergy, 0, 2))
    );
    game.step(&theirs(Slot::Bench(0))).unwrap();
    assert_eq!(
        game.legal_actions(),
        vec![theirs(Slot::Active), Action::Done]
    );
    game.step(&Action::Done).unwrap();
    assert!(in_main(&game));
    assert!(game.state.players[1].bench[0].tools.is_empty());
    assert_eq!(
        game.state.players[1].active.as_ref().unwrap().tools,
        vec![cape()]
    );
    assert_eq!(sorted_cards(&game.state, 1), before);

    // Three Tools: two picks end the effect.
    let mut s = board(minccino.clone(), froakie_with(cape()));
    s.players[1].bench = vec![froakie_with(helmet()), froakie_with(fan())];
    let mut game = attack_with(s, 1);
    game.step(&theirs(Slot::Active)).unwrap();
    game.step(&theirs(Slot::Bench(1))).unwrap();
    assert!(in_main(&game));
    assert_eq!(game.state.players[1].bench[0].tools, vec![helmet()]);
    assert!(game.state.players[1].bench[1].tools.is_empty());

    // Mist Energy: the Pokémon is not an option; with nothing to pick the effect just ends.
    let mut s = board(
        minccino.clone(),
        with_cards(froakie_with(cape()), &[mist()]),
    );
    s.players[1].bench = vec![froakie_with(helmet())];
    let game = attack_with(s, 1);
    assert_eq!(
        game.legal_actions(),
        vec![theirs(Slot::Bench(0)), Action::Done]
    );
    let s = board(minccino, InPlay::new(froakie(), 0));
    assert!(in_main(&attack_with(s, 1)));

    // Tool Scrapper: either side's Tools; not playable with none in play. A Trainer's "up to"
    // takes at least one (rulebook update of February 2026): `Done` only after the first.
    let mut s = board(InPlay::new(charmander(), 0), froakie_with(helmet()));
    s.players[0].active.as_mut().unwrap().tools = vec![cape()];
    s.players[0].hand = vec![scrapper()];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::PlayTrainer(scrapper())).unwrap();
    assert_eq!(
        game.legal_actions(),
        vec![mine(Slot::Active), theirs(Slot::Active)]
    );
    game.step(&mine(Slot::Active)).unwrap();
    assert_eq!(
        game.legal_actions(),
        vec![theirs(Slot::Active), Action::Done]
    );
    game.step(&theirs(Slot::Active)).unwrap();
    assert!(in_main(&game));
    assert_eq!(game.state.players[0].discard, vec![scrapper(), cape()]);
    assert_eq!(game.state.players[1].discard, vec![helmet()]);
    let mut s = board(InPlay::new(charmander(), 0), InPlay::new(froakie(), 0));
    s.players[0].hand = vec![scrapper()];
    assert!(!can_play(&Game::from_state(s, 1), scrapper()));

    // Taking the Cape off a Pokémon carrying 100 damage Knocks it Out.
    let mut hurt = holding(InPlay::new(charmander(), 0), cape());
    hurt.damage = 100;
    let mut s = board(InPlay::new(charmander(), 0), hurt);
    s.players[0].hand = vec![scrapper()];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::PlayTrainer(scrapper())).unwrap();
    game.step(&theirs(Slot::Active)).unwrap();
    assert_eq!(logged(&game, EventKind::KnockOut).len(), 1);
}

#[test]
fn enhanced_hammer_and_megaton_blower() {
    // Hammer: only Pokémon with Special Energy; then only the Special Energy card.
    let mut s = board(
        InPlay::new(charmander(), 0),
        with_cards(InPlay::new(charmander(), 0), &[spiky(), energy(Fire)]),
    );
    s.players[1].bench = vec![
        with_cards(InPlay::new(froakie(), 0), &[water()]),
        with_cards(InPlay::new(froakie(), 0), &[mist()]),
    ];
    s.players[0].hand = vec![hammer()];
    let mut game = Game::from_state(s.clone(), 1);
    game.step(&Action::PlayTrainer(hammer())).unwrap();
    assert_eq!(
        game.legal_actions(),
        vec![theirs(Slot::Active), theirs(Slot::Bench(1))]
    );
    game.step(&theirs(Slot::Active)).unwrap();
    assert_eq!(game.legal_actions(), vec![Action::ChooseCard(spiky())]);
    game.step(&Action::ChooseCard(spiky())).unwrap();
    assert!(in_main(&game));
    assert_eq!(game.state.players[1].discard, vec![spiky()]);
    // Only Basic Energy in play: Hammer is not playable.
    s.players[1].active.as_mut().unwrap().energy = vec![energy(Fire)];
    s.players[1].bench[1].energy = vec![];
    assert!(!can_play(&Game::from_state(s, 1), hammer()));

    // Blower: every Tool and Special Energy, and the Stadium; Basic Energy stays.
    let mut s = board(
        InPlay::new(charmander(), 0),
        with_cards(
            holding(InPlay::new(charmander(), 0), cape()),
            &[spiky(), energy(Fire)],
        ),
    );
    s.players[1].bench = vec![with_cards(froakie_with(helmet()), &[mist()])];
    s.players[0].active.as_mut().unwrap().tools = vec![fan()];
    s.stadium = Some((area_zero(), 1));
    s.players[0].hand = vec![blower()];
    let before = [sorted_cards(&s, 0), sorted_cards(&s, 1)];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::PlayTrainer(blower())).unwrap();
    assert!(in_main(&game));
    let (active, bench) = (
        game.state.players[1].active.as_ref().unwrap(),
        &game.state.players[1].bench[0],
    );
    assert_eq!(
        (active.tools.clone(), active.energy.clone()),
        (vec![], vec![energy(Fire)])
    );
    assert_eq!(
        (bench.tools.clone(), bench.energy.clone()),
        (vec![], vec![])
    );
    assert_eq!(game.state.stadium, None);
    assert_eq!(
        game.state.players[0].active.as_ref().unwrap().tools,
        vec![fan()]
    );
    assert_eq!(game.state.players[1].discard.len(), 5);
    assert_eq!(sorted_cards(&game.state, 0), before[0]);
    assert_eq!(sorted_cards(&game.state, 1), before[1]);

    // Nothing to discard: not playable.
    let mut s = board(InPlay::new(charmander(), 0), InPlay::new(froakie(), 0));
    s.players[0].hand = vec![blower()];
    assert!(!can_play(&Game::from_state(s, 1), blower()));
}

#[test]
fn growing_grass_energy_adds_hp_to_grass_pokemon() {
    let mut s = board(InPlay::new(charmander(), 0), InPlay::new(froakie(), 0));
    s.players[0].active = Some(with_cards(InPlay::new(ogerpon(), 0), &[grass_energy()]));
    s.players[1].active = Some(with_cards(InPlay::new(charmander(), 0), &[grass_energy()]));
    let game = Game::from_state(s, 1);
    let hp = |p: usize| max_hp(&game.state, game.state.players[p].active.as_ref().unwrap());
    assert_eq!((hp(0), hp(1)), (230, 80));

    // Paying it as a Retreat Cost lowers the HP: 215 damage Knocks Ogerpon ex Out on the Bench.
    let mut s = board(
        with_cards(InPlay::new(ogerpon(), 0), &[grass_energy()]),
        InPlay::new(froakie(), 0),
    );
    s.players[0].active.as_mut().unwrap().damage = 215;
    s.players[0].bench.push(InPlay::new(froakie(), 0));
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Retreat { to: 0 }).unwrap();
    assert_eq!(
        logged(&game, EventKind::KnockOut),
        vec![(0, Some(ogerpon()), 0)]
    );
    assert_eq!(game.state.players[1].prizes.len(), 4);
}

#[test]
fn ace_nullifier_blocks_ace_spec_cards() {
    let locked = |s: State| {
        let game = Game::from_state(s, 1);
        let attach = game
            .legal_actions()
            .iter()
            .any(|a| matches!(a, Action::AttachTool { card, .. } if *card == cape()));
        (attach, can_play(&game, blower()))
    };
    let mut s = board(
        InPlay::new(charmander(), 0),
        holding(InPlay::new(genesect(), 0), helmet()),
    );
    s.players[0].hand = vec![cape(), blower()];
    s.stadium = Some((area_zero(), 1));
    assert_eq!(locked(s.clone()), (false, false));

    // From the Bench too; a Tool that is not an ACE SPEC card still attaches.
    let mut bench = s.clone();
    bench.players[1].active = Some(InPlay::new(froakie(), 0));
    bench.players[1].bench = vec![holding(InPlay::new(genesect(), 0), helmet())];
    assert_eq!(locked(bench), (false, false));
    let mut other = s.clone();
    other.players[0].hand = vec![fan()];
    let game = Game::from_state(other, 1);
    assert!(game.legal_actions().contains(&Action::AttachTool {
        card: fan(),
        target: Slot::Active
    }));

    // Genesect without a Tool: both legal. The lock is on the opponent only.
    s.players[1].active.as_mut().unwrap().tools.clear();
    assert_eq!(locked(s.clone()), (true, true));
    s.players[1].active.as_mut().unwrap().tools = vec![helmet()];
    s.players[0].active = Some(holding(InPlay::new(genesect(), 0), helmet()));
    s.players[0].bench = vec![InPlay::new(froakie(), 0)];
    s.players[0].hand = vec![cape(), blower()];
    s.players[1].active = Some(with_cards(InPlay::new(charmander(), 0), &[spiky()]));
    assert_eq!(locked(s), (true, true));
}

#[test]
fn brave_bangle_and_maximum_belt_hit_ex_actives() {
    let (bangle, belt) = (print("PBL", "104"), print("TEF", "154"));
    // Damage of attack 0 of `attacker` holding `tool` (Fire Energy) on `defender`.
    let dealt = |attacker: CardId, tool: CardId, defender: CardId, jamming: bool| {
        let mut mon = with_energy(attacker, &[Fire, Fire]);
        mon.tools = vec![tool];
        let mut s = setup(mon, InPlay::new(defender, 0));
        s.stadium = jamming.then_some((tower(), 1));
        let mut game = Game::from_state(s, 1);
        game.step(&Action::Attack(0)).unwrap();
        hits(&game, 1)[0].1
    };
    // Charmander (30, no Rule Box) and Dragapult ex (70) against Mega Kangaskhan ex and Charmander.
    assert_eq!(dealt(charmander(), bangle, kangaskhan(), false), 60);
    assert_eq!(dealt(charmander(), bangle, charmander(), false), 30);
    assert_eq!(dealt(dragapult(), bangle, kangaskhan(), false), 70);
    assert_eq!(dealt(charmander(), belt, kangaskhan(), false), 80);
    assert_eq!(dealt(charmander(), belt, charmander(), false), 30);
    assert_eq!(dealt(dragapult(), belt, kangaskhan(), false), 120);
    // Jamming Tower turns both off.
    assert_eq!(dealt(charmander(), bangle, kangaskhan(), true), 30);
    assert_eq!(dealt(charmander(), belt, kangaskhan(), true), 30);
    // Only the Active takes the bonus: Cruel Arrow (100) into the Active ex or a Benched ex.
    let arrow_at = |slot: Slot| {
        let mut mon = with_energy(fezandipiti(), &[Water; 3]);
        mon.tools = vec![belt];
        let mut s = setup(mon, InPlay::new(kangaskhan(), 0));
        s.players[1].bench.push(InPlay::new(kangaskhan(), 0));
        let mut game = Game::from_state(s, 1);
        game.step(&Action::Attack(0)).unwrap();
        game.step(&theirs(slot)).unwrap();
        hits(&game, 1)[0].1
    };
    assert_eq!(arrow_at(Slot::Active), 150);
    assert_eq!(arrow_at(Slot::Bench(0)), 100);
}

fn powerglass() -> CardId {
    print("SFA", "63")
}

#[test]
fn powerglass_attaches_at_the_end_of_turn() {
    let fire = energy(Fire);
    let make = |tool_on_active: bool| {
        let mut s = board(claws(), InPlay::new(charmander(), 0));
        let glass = holding(InPlay::new(froakie(), 0), powerglass());
        if tool_on_active {
            s.players[0].active = Some(holding(claws(), powerglass()));
        }
        s.players[0].bench = vec![glass];
        s.players[0].discard = vec![fire, water()];
        s
    };
    // After the attack, the turn's end asks whether to attach ("you may"), then which Basic
    // Energy from the discard pile: a Tool's attach of "a" card, once chosen, takes one.
    let mut game = attack_with(make(true), 0);
    assert_eq!(game.legal_actions(), vec![Action::Yes, Action::Done]);
    game.step(&Action::Yes).unwrap();
    assert_eq!(
        game.legal_actions(),
        vec![Action::ChooseCard(fire), Action::ChooseCard(water())]
    );
    game.step(&Action::ChooseCard(water())).unwrap();
    let active = game.state.players[0].active.as_ref().unwrap();
    assert_eq!(active.energy, vec![fire, fire, water()]);
    assert_eq!(game.state.players[0].discard, vec![fire]);
    assert_eq!(game.state.turn, 4);

    // Ending the turn without attacking asks too; Done attaches nothing.
    let mut game = Game::from_state(make(true), 1);
    game.step(&Action::EndTurn).unwrap();
    game.step(&Action::Done).unwrap();
    assert_eq!(game.state.players[0].discard.len(), 2);
    assert_eq!(game.state.turn, 4);

    // On the Bench, with no Basic Energy in the discard pile, or under Jamming Tower: nothing.
    let mut game = Game::from_state(make(false), 1);
    game.step(&Action::EndTurn).unwrap();
    assert_eq!(game.state.turn, 4);
    let mut s = make(true);
    s.players[0].discard.clear();
    let mut game = Game::from_state(s, 1);
    game.step(&Action::EndTurn).unwrap();
    assert_eq!(game.state.turn, 4);
    let mut s = make(true);
    s.stadium = Some((tower(), 1));
    let mut game = Game::from_state(s, 1);
    game.step(&Action::EndTurn).unwrap();
    assert_eq!(game.state.turn, 4);
}

fn power_weight() -> CardId {
    print("DRI", "162")
}
fn light_ball() -> CardId {
    print("ASC", "191")
}
fn sacred_charm() -> CardId {
    print("PFL", "93")
}
fn deluxe_bomb() -> CardId {
    print("SCR", "134")
}
fn pikachu_ex() -> CardId {
    print("PR-SV", "106")
}
fn latias_ex() -> CardId {
    print("SSP", "76")
}

#[test]
fn cynthias_power_weight_adds_hp() {
    let gible = print("DRI", "102");
    let s = setup(InPlay::new(charmander(), 0), InPlay::new(charmander(), 0));
    // Cynthia's Gible has 70 HP; the Weight makes it 140. Another Pokémon gets nothing.
    assert_eq!(max_hp(&s, &InPlay::new(gible, 0)), 70);
    let weighted = holding(InPlay::new(gible, 0), power_weight());
    assert_eq!(max_hp(&s, &weighted), 140);
    let other = holding(InPlay::new(charmander(), 0), power_weight());
    assert_eq!(max_hp(&s, &other), 80);
    // Off under Jamming Tower.
    let mut jammed = s;
    jammed.stadium = Some((tower(), 1));
    assert_eq!(max_hp(&jammed, &weighted), 70);

    // 70 damage Knocks Out a plain Gible, not one with the Weight.
    for (tool, ko) in [(None, true), (Some(power_weight()), false)] {
        let mut defender = InPlay::new(gible, 0);
        defender.tools = tool.into_iter().collect();
        defender.damage = 40;
        let game = attack_with(board(claws(), defender), 0);
        assert_eq!(!logged(&game, EventKind::KnockOut).is_empty(), ko);
    }
}

#[test]
fn light_ball_boosts_pikachu_ex_against_ex() {
    // Thunderbolt (120) by a Pikachu ex into Mega Kangaskhan ex or a Charmander.
    let dealt = |tool: Option<CardId>, defender: CardId, jamming: bool| {
        let mut mon = with_energy(pikachu_ex(), &[Lightning, Lightning, Lightning]);
        mon.tools = tool.into_iter().collect();
        let mut s = setup(mon, InPlay::new(defender, 0));
        s.stadium = jamming.then_some((tower(), 1));
        let mut game = Game::from_state(s, 1);
        game.step(&Action::Attack(0)).unwrap();
        hits(&game, 1)[0].1
    };
    assert_eq!(dealt(None, kangaskhan(), false), 120);
    assert_eq!(dealt(Some(light_ball()), kangaskhan(), false), 170);
    assert_eq!(dealt(Some(light_ball()), charmander(), false), 120);
    assert_eq!(dealt(Some(light_ball()), kangaskhan(), true), 120);
    // Another Pokémon with the Tool gets nothing (Latias ex: Eon Blade 200).
    let mut mon = with_energy(latias_ex(), &[Psychic, Psychic, Psychic]);
    mon.tools = vec![light_ball()];
    let mut game = Game::from_state(setup(mon, InPlay::new(kangaskhan(), 0)), 1);
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(hits(&game, 1)[0].1, 200);
}

#[test]
fn sacred_charm_cuts_damage_from_ability_attackers() {
    // Latias ex has an Ability (Skyliner, Eon Blade 200); Charmander has none (Fire Claws 30).
    let dealt = |attacker: InPlay, charm: bool, jamming: bool| {
        let mut defender = InPlay::new(kangaskhan(), 0);
        defender.tools = charm.then(sacred_charm).into_iter().collect();
        let mut s = setup(attacker, defender);
        s.stadium = jamming.then_some((tower(), 1));
        let mut game = Game::from_state(s, 1);
        game.step(&Action::Attack(0)).unwrap();
        (hits(&game, 1)[0].1, game)
    };
    let latias = || with_energy(latias_ex(), &[Psychic, Psychic, Psychic]);
    assert_eq!(dealt(latias(), false, false).0, 200);
    let (cut, game) = dealt(latias(), true, false);
    assert_eq!(cut, 170);
    // The Charm is not used up.
    let tool = game.state.players[1]
        .active
        .as_ref()
        .unwrap()
        .tools
        .first()
        .copied();
    assert_eq!(tool, Some(sacred_charm()));
    assert_eq!(dealt(latias(), true, true).0, 200);
    // An attacker without an Ability: no cut.
    assert_eq!(dealt(claws(), true, false).0, 30);
}

#[test]
fn deluxe_bomb_puts_twelve_counters_then_goes() {
    // Dragapult ex (320 HP) hits a Froakie holding the Bomb for 70: Knocked Out, yet the reaction
    // puts 12 counters on the attacker and the Bomb is discarded.
    let game = attack_with(
        board(
            with_energy(dragapult(), &[Fire]),
            froakie_with(deluxe_bomb()),
        ),
        0,
    );
    assert_eq!(game.state.players[0].active.as_ref().unwrap().damage, 120);
    assert!(game.state.players[1].discard.contains(&deluxe_bomb()));
    assert!(!logged(&game, EventKind::KnockOut).is_empty());
    assert_eq!(
        logged(&game, EventKind::Counters),
        vec![(0, Some(dragapult()), 120)]
    );

    // A Benched holder does not react, nor does the Active one under Jamming Tower.
    for (jamming, active_holds) in [(false, false), (true, true)] {
        let attacker = with_energy(dragapult(), &[Fire]);
        let mut s = board(attacker, InPlay::new(charmander(), 0));
        if active_holds {
            s.players[1].active.as_mut().unwrap().tools = vec![deluxe_bomb()];
        } else {
            s.players[1].bench = vec![froakie_with(deluxe_bomb())];
        }
        s.stadium = jamming.then_some((tower(), 1));
        let game = attack_with(s, 0);
        assert_eq!(game.state.players[0].active.as_ref().unwrap().damage, 0);
    }
}

#[test]
fn deluxe_bomb_leaves_its_holder_after_the_attack_switched_it_out() {
    // Bayleef MEG 9's Push Down (50) hits their Froakie holding the Bomb, then switches it out:
    // the counters go on Bayleef and the Bomb is discarded from the Froakie, now on the Bench.
    let bayleef = print("MEG", "9");
    let mut s = board(
        with_energy(bayleef, &[Grass, Water]),
        froakie_with(deluxe_bomb()),
    );
    s.players[0].bench = vec![InPlay::new(charmander(), 0)];
    let mut game = attack_with(s, 0);
    game.step(&mine(Slot::Bench(0))).unwrap();
    assert_eq!(
        logged(&game, EventKind::Counters),
        vec![(0, Some(bayleef), 120)]
    );
    let theirs = &game.state.players[1];
    assert!(theirs.discard.contains(&deluxe_bomb()));
    assert!(theirs.bench.iter().all(|m| m.tools.is_empty()));
}

fn counter_gain() -> CardId {
    print("SSP", "169")
}
fn choice_band() -> CardId {
    print("JTG", "148")
}
/// Hop's Wooloo: Basic Colorless, Smash Kick 50 for [C, C, C].
fn hops_wooloo() -> CardId {
    print("JTG", "135")
}

#[test]
fn counter_gain_lowers_the_cost_while_behind_in_prizes() {
    // Dragapult ex (Jet Headbutt costs [Colorless]) has no Energy.
    let can_attack = |tool: Option<CardId>, mine: usize, theirs: usize, jamming: bool| {
        let mut s = setup(
            holding_opt(InPlay::new(dragapult(), 0), tool),
            InPlay::new(charmander(), 0),
        );
        s.players[0].prizes = vec![water(); mine];
        s.players[1].prizes = vec![water(); theirs];
        s.stadium = jamming.then_some((tower(), 1));
        let game = Game::from_state(s, 1);
        game.legal_actions().contains(&Action::Attack(0))
    };
    let gain = Some(counter_gain());
    assert!(!can_attack(None, 6, 4, false));
    assert!(can_attack(gain, 6, 4, false));
    // Equal or fewer Prize cards: no discount.
    assert!(!can_attack(gain, 4, 4, false));
    assert!(!can_attack(gain, 3, 4, false));
    // Off under Jamming Tower.
    assert!(!can_attack(gain, 6, 4, true));
}

fn holding_opt(mut mon: InPlay, tool: Option<CardId>) -> InPlay {
    mon.tools = tool.into_iter().collect();
    mon
}

#[test]
fn hops_choice_band_lowers_the_cost_and_adds_thirty() {
    // Hop's Wooloo with 2 Energy: Smash Kick (CCC, 50) is only legal with the Band.
    let attack = |card: CardId, tool: Option<CardId>, energy_n: usize, jamming: bool| {
        let mon = holding_opt(with_energy(card, &vec![Fire; energy_n]), tool);
        let mut s = setup(mon, InPlay::new(charmander(), 0));
        s.stadium = jamming.then_some((tower(), 1));
        let mut game = Game::from_state(s, 1);
        if !game.legal_actions().contains(&Action::Attack(0)) {
            return None;
        }
        game.step(&Action::Attack(0)).unwrap();
        Some(hits(&game, 1)[0].1)
    };
    let band = Some(choice_band());
    assert_eq!(attack(hops_wooloo(), None, 2, false), None);
    assert_eq!(attack(hops_wooloo(), band, 2, false), Some(80));
    assert_eq!(attack(hops_wooloo(), band, 3, false), Some(80));
    // Off under Jamming Tower: full cost, no bonus.
    assert_eq!(attack(hops_wooloo(), band, 2, true), None);
    assert_eq!(attack(hops_wooloo(), band, 3, true), Some(50));
    // Not a Hop's Pokémon: no discount and no bonus (Fire Claws 30 for 2 Fire).
    assert_eq!(attack(charmander(), band, 2, false), Some(30));
    assert_eq!(attack(charmander(), band, 1, false), None);
}

fn custom_vest() -> CardId {
    print("DLR", "91")
}
fn sparkling_crystal() -> CardId {
    print("SCR", "142")
}
/// Mega Gallade ex: Fighting, Marvelous Edge 240 for [F, F, C].
fn mega_gallade() -> CardId {
    print("CRI", "48")
}
/// Mega Absol ex: Basic Darkness, 280 HP, weak to Grass.
fn mega_absol() -> CardId {
    print("MEG", "86")
}
/// Drakloak: Stage 1, not Tera; Dragon Headbutt costs [Fire, Psychic] like Phantom Dive.
fn drakloak() -> CardId {
    print("TWM", "129")
}
/// Eevee ex: Basic Tera, Coruscating Quartz 200 for [Fire, Water, Lightning].
fn eevee_ex() -> CardId {
    print("PRE", "75")
}
fn nighttime_mine() -> CardId {
    print("ASC", "197")
}

#[test]
fn custom_vest_reduces_mega_ex_damage() {
    // Player 0's `attacker` uses attack `index` on player 1's Active `defender`.
    let dealt = |attacker: InPlay, index: u8, defender: CardId, vest: bool, jamming: bool| {
        let held = holding_opt(InPlay::new(defender, 0), vest.then(custom_vest));
        let mut s = setup(attacker, held);
        s.stadium = jamming.then_some((tower(), 1));
        let game = attack_with(s, index);
        (hits(&game, 1)[0].1, game)
    };
    let gallade = || with_energy(mega_gallade(), &[Fighting; 3]);
    // Marvelous Edge (240) into Dragapult ex: 60 less with the Vest, which stays attached.
    assert_eq!(dealt(gallade(), 1, dragapult(), false, false).0, 240);
    let (cut, game) = dealt(gallade(), 1, dragapult(), true, false);
    assert_eq!(cut, 180);
    let tool = game.state.players[1]
        .active
        .as_ref()
        .unwrap()
        .tools
        .first()
        .copied();
    assert_eq!(tool, Some(custom_vest()));
    // An ex that is not a Mega Evolution: Jet Headbutt (70) is not cut.
    let jet = with_energy(dragapult(), &[Fire]);
    assert_eq!(dealt(jet, 0, dragapult(), true, false).0, 70);
    // A Mega Evolution Pokémon ex holder gets nothing.
    assert_eq!(dealt(gallade(), 1, mega_absol(), true, false).0, 240);
    // Off under Jamming Tower.
    assert_eq!(dealt(gallade(), 1, dragapult(), true, true).0, 240);
}

#[test]
fn sparkling_crystal_lowers_tera_attack_cost() {
    // Can `card` with these Energy use attack `index`, with or without the Crystal?
    let can_attack = |card: CardId,
                      attached: &[EnergyType],
                      index: u8,
                      crystal: bool,
                      stadium: Option<CardId>| {
        let mon = holding_opt(with_energy(card, attached), crystal.then(sparkling_crystal));
        let mut s = setup(mon, InPlay::new(charmander(), 0));
        s.stadium = stadium.map(|c| (c, 1));
        let game = Game::from_state(s, 1);
        game.legal_actions().contains(&Action::Attack(index))
    };
    // Dragapult ex (Tera), Phantom Dive [Fire, Psychic]: 1 Energy of either type is enough.
    assert!(!can_attack(dragapult(), &[Fire], 1, false, None));
    assert!(can_attack(dragapult(), &[Fire], 1, true, None));
    assert!(can_attack(dragapult(), &[Psychic], 1, true, None));
    assert!(!can_attack(dragapult(), &[], 1, true, None));
    // Drakloak (not Tera) with the same cost: no discount.
    assert!(!can_attack(drakloak(), &[Fire], 0, true, None));
    // Off under Jamming Tower.
    assert!(!can_attack(dragapult(), &[Fire], 1, true, Some(tower())));
    // Nighttime Mine first adds a Colorless, then 1 symbol of any type leaves the cost.
    let mine = Some(nighttime_mine());
    assert!(!can_attack(dragapult(), &[Fire, Psychic], 1, false, mine));
    assert!(can_attack(dragapult(), &[Fire, Psychic], 1, true, mine));
    assert!(!can_attack(dragapult(), &[Fire], 1, true, mine));

    // Eevee ex (Tera) attacks with Fire and Water for [Fire, Water, Lightning].
    let mon = holding_opt(
        with_energy(eevee_ex(), &[Fire, Water]),
        Some(sparkling_crystal()),
    );
    let game = attack_with(setup(mon, InPlay::new(dragapult(), 0)), 0);
    assert_eq!(hits(&game, 1), vec![(Some(dragapult()), 200)]);
}

fn rayquaza_cap() -> CardId {
    print("DLR", "100")
}

#[test]
fn mega_rayquaza_cap_grants_delta_gift() {
    let (fire, grass) = (energy(Fire), energy(Grass));
    // Charmander (Fire Claws [Fire, Colorless]) holds the Cap with `attached`; on the Bench a
    // Froakie with a Cap and a Charmander without one.
    let game_with = |attached: &[EnergyType], stadium: Option<CardId>| {
        let active = holding(with_energy(charmander(), attached), rayquaza_cap());
        let mut s = setup(active, InPlay::new(froakie(), 0));
        let capped = froakie_with(rayquaza_cap());
        s.players[0].bench = vec![capped, InPlay::new(charmander(), 0)];
        s.players[0].deck = vec![fire, grass, water(), mist(), charmander()];
        s.stadium = stadium.map(|c| (c, 1));
        Game::from_state(s, 1)
    };
    let attacks = |game: &Game| {
        let all = game.legal_actions();
        all.into_iter()
            .filter(|a| matches!(a, Action::Attack(_)))
            .collect::<Vec<_>>()
    };
    let names = |game: &Game| {
        let all = game.attack_blockers(0);
        all.into_iter().map(|a| a.0).collect::<Vec<_>>()
    };
    // 1 Water Energy pays Delta Gift ([Colorless]), the entry after the holder's own attack.
    let mut game = game_with(&[Water], None);
    assert_eq!(attacks(&game), vec![Action::Attack(1)]);
    assert_eq!(names(&game), ["Fire Claws", "Delta Gift"]);
    game.step(&Action::Attack(1)).unwrap();
    // The Active first, then the Benched holder; a private deck search for Basic Energy.
    assert_eq!(
        trainer_options(&game),
        (sorted(vec![fire, grass, water()]), true)
    );
    assert_ne!(game.observe(0).choices[0], 0);
    assert!(game.observe(1).choices.iter().all(|&c| c == 0));
    game.step(&Action::ChooseCard(fire)).unwrap();
    assert_eq!(trainer_options(&game), (sorted(vec![grass, water()]), true));
    game.step(&Action::ChooseCard(grass)).unwrap();
    let me = &game.state.players[0];
    assert_eq!(me.active.as_ref().unwrap().energy, vec![water(), fire]);
    assert_eq!(me.bench[0].energy, vec![grass]);
    assert!(me.bench[1].energy.is_empty());
    assert_eq!(me.deck.len(), 3);
    assert_eq!(logged(&game, EventKind::Attach).len(), 2);
    assert_eq!(logged(&game, EventKind::Shuffle).len(), 1);
    assert_eq!((game.state.turn, game.state.current), (4, 1));
    // No Energy: listed, but not legal.
    let game = game_with(&[], None);
    assert!(attacks(&game).is_empty());
    let why = game.attack_blockers(0)[1].1.clone();
    assert_eq!(why.as_deref(), Some("needs 1 more Energy"));
    // Off under Jamming Tower: the holder has its own attack only.
    let game = game_with(&[Water], Some(tower()));
    assert!(attacks(&game).is_empty());
    assert_eq!(names(&game), ["Fire Claws"]);
    // With Relicanth's Memory Dive, the Tool's attack comes before the previous Evolutions'.
    let stack = [print("MEG", "26"), print("MEG", "27"), print("MEG", "28")];
    let mut s = setup(
        holding(evolved(&stack, &[water()]), rayquaza_cap()),
        InPlay::new(froakie(), 0),
    );
    s.players[0].bench = vec![InPlay::new(print("TEF", "84"), 0)];
    let game = Game::from_state(s, 1);
    let all = ["Turbo Flare", "Delta Gift", "Jumping Kick", "Wild Kick"];
    assert_eq!(names(&game), all);
}

#[test]
fn mega_rayquaza_cap_keeps_holder_prizes() {
    // The Cap prints the Mega Evolution ex Rule, but its holder is a Froakie (60 HP, no Rule
    // Box): Jet Headbutt (70) Knocks it Out for 1 Prize card.
    let defender = froakie_with(rayquaza_cap());
    let mut s = setup(with_energy(dragapult(), &[Fire]), defender);
    s.players[1].bench = vec![InPlay::new(charmander(), 0)];
    let game = attack_with(s, 0);
    assert!(game.state.players[1].active.is_none());
    assert_eq!(game.state.players[0].prizes.len(), 5);
    assert_eq!(game.state.players[0].hand.len(), 1);
}

#[test]
fn delta_gift_costs_more_under_drum_beating() {
    // Delta Gift is the holder's own attack: Rillaboom's Drum Beating marker makes it cost
    // [Colorless, Colorless] for Charmander holding the Cap.
    let can_gift = |n: usize| {
        let mut mon = holding(with_energy(charmander(), &vec![Water; n]), rayquaza_cap());
        mon.markers.push(Marker {
            kind: MarkerKind::AttackAndRetreatCostMore(1),
            turn: 3,
        });
        let game = Game::from_state(setup(mon, InPlay::new(froakie(), 0)), 1);
        game.legal_actions().contains(&Action::Attack(1))
    };
    assert!(!can_gift(1));
    assert!(can_gift(2));
}

fn amulet() -> CardId {
    print("SSP", "162")
}

#[test]
fn amulet_of_hope_searches_on_knock_out() {
    let (fire, grass) = (energy(Fire), energy(Grass));
    // Their Froakie (60 HP) holds the Amulet, a Froakie waits on their Bench; their deck is
    // Charmander, Fire, Grass and Water (the top card).
    let state = |attacker: InPlay, stadium: Option<CardId>| {
        let mut s = board(attacker, froakie_with(amulet()));
        s.players[1].deck = vec![charmander(), fire, grass, water()];
        s.stadium = stadium.map(|c| (c, 1));
        s
    };
    let jet = || with_energy(dragapult(), &[Fire]);
    // Jet Headbutt (70) Knocks it Out: its owner searches, privately, then promotes.
    let mut game = attack_with(state(jet(), None), 0);
    assert_eq!(game.state.decision_player(), 1);
    assert_eq!(game.observe(0).choices, [0; 64]);
    assert_ne!(game.observe(1).choices, [0; 64]);
    // "Up to 3 cards" of any kind: at least one, so no `Done` yet.
    let all = sorted(vec![charmander(), fire, grass, water()]);
    assert_eq!(trainer_options(&game), (all, false));
    for c in [charmander(), fire, grass] {
        game.step(&Action::ChooseCard(c)).unwrap();
    }
    game.step(&mine(Slot::Bench(0))).unwrap();
    // Three cards: the search is over, the deck is shuffled, then their turn draws the Water.
    assert!(in_main(&game));
    assert_eq!((game.state.turn, game.state.current), (4, 1));
    let them = &game.state.players[1];
    assert_eq!(them.hand, vec![charmander(), fire, grass, water()]);
    assert!(them.deck.is_empty());
    assert!(them.discard.contains(&amulet()));
    assert_eq!(logged(&game, EventKind::Shuffle), vec![(1, None, 0)]);

    // Knocked Out by damage counters (Gengar ex's Chaotic Pain): nothing.
    let gengar = with_energy(print("30C", "90"), &[Darkness, Darkness]);
    let mut game = attack_with(state(gengar, None), 0);
    game.step(&attack_theirs(Slot::Active)).unwrap();
    game.step(&mine(Slot::Bench(0))).unwrap();
    assert!(in_main(&game));
    assert_eq!(game.state.players[1].hand, vec![water()]);
    // Under Jamming Tower: nothing.
    let mut game = attack_with(state(jet(), Some(tower())), 0);
    game.step(&mine(Slot::Bench(0))).unwrap();
    assert!(in_main(&game));
    assert_eq!(game.state.players[1].hand, vec![water()]);
    // The Knock Out takes the last Prize card: the search still comes first, then the game is
    // over.
    let mut s = state(jet(), None);
    s.players[0].prizes = vec![water()];
    let mut game = attack_with(s, 0);
    assert!(!game.is_over());
    game.step(&Action::ChooseCard(water())).unwrap();
    game.step(&Action::Done).unwrap();
    assert!(game.is_over());
    assert!(game.state.effects.is_empty());
}

#[test]
fn core_memory_gives_geobuster_to_mega_zygarde() {
    let (zygarde, core_memory) = (print("POR", "47"), print("POR", "70"));
    let game_with = |holder: CardId, stadium: Option<CardId>| {
        let mon = holding(with_energy(holder, &[Fighting; 4]), core_memory);
        let mut s = board(mon, InPlay::new(charmander(), 0));
        s.stadium = stadium.map(|c| (c, 1));
        Game::from_state(s, 1)
    };
    let names = |game: &Game| {
        let all = game.attack_blockers(0);
        all.into_iter().map(|a| a.0).collect::<Vec<_>>()
    };
    // Mega Zygarde ex: its own 2 attacks, then Geobuster; 4 Fighting pay Gaia Wave and Geobuster.
    let mut game = game_with(zygarde, None);
    assert_eq!(names(&game), ["Gaia Wave", "Nullifying Zero", "Geobuster"]);
    let attacks: Vec<Action> = game
        .legal_actions()
        .into_iter()
        .filter(|a| matches!(a, Action::Attack(_)))
        .collect();
    assert_eq!(attacks, vec![Action::Attack(0), Action::Attack(2)]);
    game.step(&Action::Attack(2)).unwrap();
    // 350 to their Charmander, then every Energy of Mega Zygarde ex goes to the discard pile.
    assert_eq!(hits(&game, 1), vec![(Some(charmander()), 350)]);
    let me = &game.state.players[0];
    assert!(me.active.as_ref().unwrap().energy.is_empty());
    assert_eq!(me.discard, vec![energy(Fighting); 4]);
    // Another holder has no Geobuster.
    assert_eq!(names(&game_with(charmander(), None)), ["Fire Claws"]);
    // Under Jamming Tower, Mega Zygarde ex has its own attacks only.
    let game = game_with(zygarde, Some(tower()));
    assert_eq!(names(&game), ["Gaia Wave", "Nullifying Zero"]);
}

fn capsule() -> CardId {
    print("TEF", "149")
}
fn iron_crown() -> CardId {
    print("SSP", "132")
}
fn fluorite() -> CardId {
    print("SSP", "188")
}
fn adversity_policy() -> CardId {
    print("CRI", "74")
}
fn tremendous_bomb() -> CardId {
    print("PBL", "82")
}
fn mega_lucario() -> CardId {
    print("MEG", "77")
}

#[test]
fn future_booster_capsule_drops_the_retreat_cost_and_adds_20_damage() {
    // Iron Crown (Future, Metal) Slicing Blade (100) against a Dragapult ex, which has no Weakness.
    let blade = |holder: InPlay, index: u8, stadium: Option<CardId>| {
        let mut s = board(holder, InPlay::new(dragapult(), 0));
        s.stadium = stadium.map(|c| (c, 1));
        let game = attack_with(s, index);
        hits(&game, 1)[0].1
    };
    let crown = || with_energy(iron_crown(), &[Metal, Metal, Metal]);
    assert_eq!(blade(holding(crown(), capsule()), 1, None), 120);
    assert_eq!(blade(crown(), 1, None), 100);
    // Not a Future Pokémon: no bonus (Charmander's Fire Claws, 30).
    assert_eq!(blade(holding(claws(), capsule()), 0, None), 30);
    // Off under Jamming Tower.
    assert_eq!(blade(holding(crown(), capsule()), 1, Some(tower())), 100);

    // Iron Crown has a Retreat Cost of 2 and no Energy: only the Capsule lets it retreat.
    let can_retreat = |holder: InPlay, stadium: Option<CardId>| {
        let mut s = board(holder, InPlay::new(froakie(), 0));
        s.players[0].bench.push(InPlay::new(froakie(), 0));
        s.stadium = stadium.map(|c| (c, 1));
        let game = Game::from_state(s, 1);
        game.legal_actions().contains(&Action::Retreat { to: 0 })
    };
    let bare = || InPlay::new(iron_crown(), 0);
    assert!(can_retreat(holding(bare(), capsule()), None));
    assert!(!can_retreat(bare(), None));
    assert!(!can_retreat(holding(bare(), capsule()), Some(tower())));
    // A Charmander (Retreat Cost 1) is not Future.
    assert!(!can_retreat(
        holding(InPlay::new(charmander(), 0), capsule()),
        None
    ));
}

#[test]
fn technical_machine_fluorite_gives_its_attack_and_discards_at_end_of_turn() {
    let ready = |stadium: Option<CardId>| {
        let active = holding(
            with_energy(charmander(), &[Grass, Water, Psychic]),
            fluorite(),
        );
        let mut s = setup(active, InPlay::new(froakie(), 0));
        s.stadium = stadium.map(|c| (c, 1));
        Game::from_state(s, 1)
    };
    // Charmander has 1 attack; the Tool's is the second entry and costs [G][W][P].
    let game = ready(None);
    assert!(game.legal_actions().contains(&Action::Attack(1)));
    // Off under Jamming Tower.
    assert!(
        !ready(Some(tower()))
            .legal_actions()
            .contains(&Action::Attack(1))
    );
    // Without the Energy it needs, it is not offered.
    let mut s = setup(
        holding(with_energy(charmander(), &[Grass, Water]), fluorite()),
        InPlay::new(froakie(), 0),
    );
    s.stadium = None;
    assert!(
        !Game::from_state(s, 1)
            .legal_actions()
            .contains(&Action::Attack(1))
    );

    // The turn ends without an attack: the Tool is discarded with a Discard event.
    let mut game = ready(None);
    game.step(&Action::EndTurn).unwrap();
    let active = game.state.players[0].active.as_ref().unwrap();
    assert!(active.tools.is_empty());
    assert!(game.state.players[0].discard.contains(&fluorite()));
    assert_eq!(discards(&game), vec![(0, Some(fluorite()), 0)]);

    // On a Benched Pokémon it is discarded too.
    let mut s = setup(InPlay::new(charmander(), 0), InPlay::new(froakie(), 0));
    s.players[0].bench = vec![holding(InPlay::new(froakie(), 0), fluorite())];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::EndTurn).unwrap();
    assert!(game.state.players[0].bench[0].tools.is_empty());
    assert!(game.state.players[0].discard.contains(&fluorite()));

    // On the opponent's Pokémon it stays through my turn.
    let mut s = setup(
        InPlay::new(charmander(), 0),
        holding(InPlay::new(froakie(), 0), fluorite()),
    );
    s.players[0].hand = vec![];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::EndTurn).unwrap();
    assert_eq!(
        game.state.players[1].active.as_ref().unwrap().tools,
        vec![fluorite()]
    );
}

#[test]
fn fluorite_discards_energy_and_heals_every_tera_pokemon() {
    let mut active = holding(
        with_energy(charmander(), &[Grass, Water, Psychic]),
        fluorite(),
    );
    active.damage = 20;
    let mut s = setup(active, InPlay::new(froakie(), 0));
    let mut tera = InPlay::new(ogerpon(), 0);
    tera.damage = 90;
    let mut hurt = InPlay::new(froakie(), 0);
    hurt.damage = 30;
    s.players[0].bench = vec![tera, hurt];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(1)).unwrap();
    let me = &game.state.players[0];
    let active = me.active.as_ref().unwrap();
    // All Energy gone; the non-Tera Active keeps its damage.
    assert!(active.energy.is_empty());
    assert_eq!(active.damage, 20);
    assert_eq!(me.bench[0].damage, 0);
    assert_eq!(me.bench[1].damage, 30);
    assert_eq!(discards(&game).len(), 4);
    // The attack ended the turn, so the Tool is gone too.
    assert!(active.tools.is_empty());
    assert!(me.discard.contains(&fluorite()));
    assert_eq!(
        logged(&game, EventKind::Heal),
        vec![(0, Some(ogerpon()), 90)]
    );
}

#[test]
fn adversity_policy_draws_three_when_the_active_is_hit_for_weakness() {
    let draws = |holder: InPlay, attacker: InPlay, index: u8, stadium: Option<CardId>| {
        let mut s = board(attacker, holder);
        s.stadium = stadium.map(|c| (c, 1));
        let game = attack_with(s, index);
        logged(&game, EventKind::Draw)
            .iter()
            .any(|d| d.0 == 1 && d.2 == 3)
    };
    // Wellspring Mask Ogerpon ex Sob (Water, 20), Mega Abomasnow ex Frost Barrier (Water, 200).
    let sob = || with_energy(print("TWM", "64"), &[Water]);
    let weak = holding(InPlay::new(charmander(), 0), adversity_policy());
    assert!(draws(weak.clone(), sob(), 0, None));
    // Even if the hit Knocks it Out: Charmander (80 HP) takes 200 x 2.
    let abomasnow = || with_energy(print("MEG", "36"), &[Water; 3]);
    assert!(draws(weak.clone(), abomasnow(), 1, None));
    // Froakie is Water, not weak to it.
    let strong = holding(InPlay::new(froakie(), 0), adversity_policy());
    assert!(!draws(strong, sob(), 0, None));
    // A Fire attacker does not match Charmander's Weakness.
    assert!(!draws(weak.clone(), claws(), 0, None));
    // Off under Jamming Tower.
    assert!(!draws(weak, sob(), 0, Some(tower())));
}

#[test]
fn adversity_policy_reads_the_attacker_as_it_was_when_it_hit() {
    // Skuntank CRI 54's Smash Turn (100, x2 for Weakness) hits their Latias TEF 67 (weak to
    // Darkness), then Skuntank switches with my Benched Charmander: they still draw 3.
    // https://compendium.pokegym.net/ruling/2358/
    let skuntank = with_energy(print("CRI", "54"), &[Darkness, Darkness, Water]);
    let latias = holding(InPlay::new(print("TEF", "67"), 0), adversity_policy());
    let mut s = board(skuntank, latias);
    s.players[0].bench = vec![InPlay::new(charmander(), 0)];
    let mut game = attack_with(s, 1);
    game.step(&mine(Slot::Bench(0))).unwrap();
    let drew = logged(&game, EventKind::Draw);
    assert!(drew.iter().any(|d| d.0 == 1 && d.2 == 3), "{drew:?}");
}

#[test]
fn tremendous_bomb_answers_the_attacking_pokemon_after_it_switched_out() {
    // Mega Zeraora ex PBL 27's Zepto Turn (150, x2 for Froakie's Weakness) then switches with my
    // Benched Charmander: the 12 counters go on Mega Zeraora ex on the Bench.
    let zeraora = with_energy(print("PBL", "27"), &[Lightning; 3]);
    let mut s = board(zeraora, froakie_with(tremendous_bomb()));
    s.players[0].bench = vec![InPlay::new(charmander(), 0)];
    let mut game = attack_with(s, 1);
    game.step(&mine(Slot::Bench(0))).unwrap();
    assert_eq!(game.state.players[0].bench[0].damage, 120);
    assert!(game.state.players[1].discard.contains(&tremendous_bomb()));
}

#[test]
fn tremendous_bomb_puts_12_counters_on_a_mega_ex_that_hit_for_240() {
    let lucario = || with_energy(mega_lucario(), &[Fighting, Fighting]);
    let hit = |holder: InPlay, stadium: Option<CardId>| {
        let mut s = board(lucario(), holder);
        s.stadium = stadium.map(|c| (c, 1));
        attack_with(s, 1)
    };
    // Dragapult ex is no Mega Evolution Pokémon ex: Mega Lucario ex's Mega Brave (270) triggers the Bomb.
    let game = hit(
        holding(InPlay::new(dragapult(), 0), tremendous_bomb()),
        None,
    );
    let attacker = game.state.players[0].active.as_ref().unwrap();
    assert_eq!(attacker.damage, 120);
    assert!(
        game.state.players[1]
            .active
            .as_ref()
            .unwrap()
            .tools
            .is_empty()
    );
    assert!(game.state.players[1].discard.contains(&tremendous_bomb()));
    // A Mega Evolution Pokémon ex holder is spared.
    let game = hit(
        holding(InPlay::new(print("MEG", "100"), 0), tremendous_bomb()),
        None,
    );
    assert_eq!(game.state.players[0].active.as_ref().unwrap().damage, 0);
    assert_eq!(
        game.state.players[1].active.as_ref().unwrap().tools,
        vec![tremendous_bomb()]
    );
    // Less than 240 damage (Mega Lopunny ex's Spiky Hopper, 160).
    let lopunny = with_energy(print("PFL", "84"), &[Water; 2]);
    let s = board(
        lopunny,
        holding(InPlay::new(dragapult(), 0), tremendous_bomb()),
    );
    let game = attack_with(s, 1);
    assert_eq!(game.state.players[0].active.as_ref().unwrap().damage, 0);
    assert!(
        !game.state.players[1]
            .active
            .as_ref()
            .unwrap()
            .tools
            .is_empty()
    );
    // Not from a Mega Evolution Pokémon ex: N's Zekrom's 250 is not enough.
    let zekrom = with_energy(print("ASC", "155"), &[Fire, Lightning, Lightning, Water]);
    let s = board(
        zekrom,
        holding(InPlay::new(dragapult(), 0), tremendous_bomb()),
    );
    let game = attack_with(s, 1);
    assert_eq!(game.state.players[0].active.as_ref().unwrap().damage, 0);
    // Off under Jamming Tower.
    let game = hit(
        holding(InPlay::new(dragapult(), 0), tremendous_bomb()),
        Some(tower()),
    );
    assert_eq!(game.state.players[0].active.as_ref().unwrap().damage, 0);
}

fn heavy_baton() -> CardId {
    print("TEF", "151")
}

/// Snorlax TWM 136: Basic Colorless, 160 HP, Retreat Cost 4.
fn snorlax() -> CardId {
    print("TWM", "136")
}

fn promotes_next(game: &Game) -> bool {
    game.state.pending.last().map(|p| p.decision) == Some(Decision::PromoteActive)
}

#[test]
fn heavy_baton_moves_up_to_three_basic_energy_to_the_bench() {
    let mist = print("TEF", "161");
    // Their Snorlax (60 HP left) holds the Baton, 4 Water and a Mist Energy; 2 Froakie wait on
    // their Bench.
    let state = |holder: CardId, slot: Slot, stadium: Option<CardId>| {
        let attached = [water(), water(), water(), water(), mist];
        let mut mon = holding(with_cards(InPlay::new(holder, 0), &attached), heavy_baton());
        mon.damage = 100;
        let mut s = board(with_energy(dragapult(), &[Fire]), InPlay::new(froakie(), 0));
        s.players[1].bench.push(InPlay::new(froakie(), 0));
        match slot {
            Slot::Active => s.players[1].active = Some(mon),
            Slot::Bench(_) => s.players[1].bench.push(mon),
        }
        s.stadium = stadium.map(|c| (c, 1));
        s
    };
    // Jet Headbutt (70) Knocks it Out. Its owner moves up to 3 Basic Energy (not the Mist
    // Energy) to their Benched Pokémon; then the Prize card is taken and the owner promotes.
    let mut game = attack_with(state(snorlax(), Slot::Active, None), 0);
    assert_eq!(game.state.players[0].prizes.len(), 6);
    assert_eq!(game.state.decision_player(), 1);
    assert!(game.state.players[1].active.is_none());
    assert_eq!(
        effect_prompt(&game.state).map(|p| p.kind),
        Some(PromptKind::HeldAttach)
    );
    // A Tool's "up to" moves at least one (Rulings Compendium #2399): no `Done` before the first
    // card.
    assert_eq!(trainer_options(&game), (vec![water()], false));
    for i in [0, 1, 0] {
        game.step(&Action::ChooseCard(water())).unwrap();
        game.step(&mine(Slot::Bench(i))).unwrap();
    }
    // Three moved: the rest goes to the discard pile, then the owner promotes.
    assert_eq!(game.state.players[0].prizes.len(), 5);
    let bench = [mine(Slot::Bench(0)), mine(Slot::Bench(1))];
    assert_eq!(game.legal_actions(), bench);
    let them = &game.state.players[1];
    assert_eq!(them.bench[0].energy, vec![water(); 2]);
    assert_eq!(them.bench[1].energy, vec![water()]);
    let rest = sorted(vec![snorlax(), water(), mist, heavy_baton()]);
    assert_eq!(sorted(them.discard.clone()), rest);
    let attached: Vec<_> = logged(&game, EventKind::Attach);
    assert_eq!(attached, vec![(1, Some(water()), 0); 3]);
    // The Froakie with the 2 Water becomes the Active.
    game.step(&mine(Slot::Bench(0))).unwrap();
    assert!(in_main(&game));
    let active = game.state.players[1].active.as_ref().unwrap();
    assert_eq!(active.energy, vec![water(); 2]);

    // Team Rocket's Muk DRI 124 (Retreat Cost 4) with a Team Rocket's Energy: only the Basic
    // Energy may move; the Team Rocket's Energy goes to the discard pile.
    let rocket = print("DRI", "182");
    let mut s = state(print("DRI", "124"), Slot::Active, None);
    s.players[1].active.as_mut().unwrap().energy = vec![rocket, water()];
    let mut game = attack_with(s, 0);
    assert_eq!(trainer_options(&game), (vec![water()], false));
    game.step(&Action::ChooseCard(water())).unwrap();
    game.step(&mine(Slot::Bench(0))).unwrap();
    assert!(promotes_next(&game));
    assert!(game.state.players[1].discard.contains(&rocket));
    assert_eq!(game.state.players[1].bench[0].energy, vec![water()]);

    // `Done` after the first: one moves, the rest goes to the discard pile.
    let mut game = attack_with(state(snorlax(), Slot::Active, None), 0);
    game.step(&Action::ChooseCard(water())).unwrap();
    game.step(&mine(Slot::Bench(1))).unwrap();
    assert_eq!(trainer_options(&game), (vec![water()], true));
    game.step(&Action::Done).unwrap();
    assert!(promotes_next(&game));
    assert_eq!(game.state.players[1].discard.len(), 6);
    assert_eq!(game.state.players[1].bench[1].energy, vec![water()]);

    // Nothing is asked, the Energy goes to the discard pile:
    let nothing = |s: State| {
        let game = attack_with(s, 0);
        assert!(promotes_next(&game));
        assert_eq!(game.state.players[1].discard.len(), 7);
    };
    // under Jamming Tower;
    nothing(state(snorlax(), Slot::Active, Some(tower())));
    // with a Retreat Cost of 1 (Froakie);
    let mut s = state(froakie(), Slot::Active, None);
    s.players[1].active.as_mut().unwrap().damage = 0;
    nothing(s);
    // with no Retreat Cost (Latias ex's Skyliner: their Basic Pokémon have none).
    let mut s = state(snorlax(), Slot::Active, None);
    s.players[1].bench.push(InPlay::new(latias(), 0));
    nothing(s);
    // with no Benched Pokémon: the Knock Out ends the game, the Energy is discarded.
    let mut s = state(snorlax(), Slot::Active, None);
    s.players[1].bench.clear();
    let game = attack_with(s, 0);
    assert_eq!(game.result(), Some(GameResult::Win(0)));
    assert_eq!(game.state.players[1].discard.len(), 7);
    // On the Bench (Fezandipiti ex's Cruel Arrow, 100 to it): nothing, no promotion.
    let mut s = state(snorlax(), Slot::Bench(2), None);
    s.players[0].active = Some(with_energy(fezandipiti(), &[Water; 3]));
    let mut game = attack_with(s, 0);
    game.step(&attack_theirs(Slot::Bench(2))).unwrap();
    assert!(in_main(&game));
    assert_eq!(game.state.players[1].discard.len(), 7);
}

#[test]
fn reforged_axe_discards_its_tools_before_the_damage() {
    let melmetal = print("SCR", "104");
    let armed = || holding(with_energy(melmetal, &[Metal, Water, Water]), helmet());
    // The Helmet goes first, then 250 damage.
    let s = board(armed(), InPlay::new(dragapult(), 0));
    let before = sorted_cards(&s, 0);
    let game = attack_with(s, 1);
    assert!(
        game.state.players[0]
            .active
            .as_ref()
            .unwrap()
            .tools
            .is_empty()
    );
    assert_eq!(
        log(&game),
        vec![
            (EventKind::Discard, Some(helmet()), 0),
            (EventKind::Damage, Some(dragapult()), 250)
        ]
    );
    assert_eq!(sorted_cards(&game.state, 0), before);

    // No Tool to discard: the attack does nothing, not even damage.
    let s = board(
        with_energy(melmetal, &[Metal, Water, Water]),
        InPlay::new(dragapult(), 0),
    );
    let game = attack_with(s, 1);
    assert!(log(&game).is_empty());
    assert_eq!(damage_on(&game, 1, Slot::Active), 0);
    assert_eq!((game.state.turn, game.state.current), (4, 1));

    // Only its own Tool goes: the defender keeps theirs.
    let s = board(armed(), holding(InPlay::new(dragapult(), 0), cape()));
    let game = attack_with(s, 1);
    assert_eq!(
        game.state.players[1].active.as_ref().unwrap().tools,
        vec![cape()]
    );
}

#[test]
fn cursed_edge_discards_all_special_energy_from_their_pokemon() {
    let ceruledge = print("SSP", "35");
    let mut s = board(
        with_energy(ceruledge, &[Water]),
        with_cards(InPlay::new(dragapult(), 0), &[spiky(), water()]),
    );
    s.players[1].bench = vec![with_cards(
        InPlay::new(froakie(), 0),
        &[spiky(), energy(Fire)],
    )];
    s.players[0].bench = vec![with_cards(InPlay::new(froakie(), 0), &[spiky()])];
    let before = sorted_cards(&s, 1);
    let game = attack_with(s.clone(), 0);
    let (active, bench) = (
        game.state.players[1].active.as_ref().unwrap(),
        &game.state.players[1].bench[0],
    );
    assert_eq!(active.energy, vec![water()]);
    assert_eq!(bench.energy, vec![energy(Fire)]);
    assert_eq!(game.state.players[1].discard, vec![spiky(), spiky()]);
    // Their cards stay accounted for, and my own Special Energy stays.
    assert_eq!(sorted_cards(&game.state, 1), before);
    assert_eq!(game.state.players[0].bench[0].energy, vec![spiky()]);

    // Mist Energy stops the effect: that Pokémon keeps its Special Energy.
    s.players[1].bench[0].energy = vec![mist()];
    let game = attack_with(s.clone(), 0);
    assert_eq!(game.state.players[1].bench[0].energy, vec![mist()]);
    assert_eq!(
        game.state.players[1].active.as_ref().unwrap().energy,
        vec![water()]
    );

    // Basic Energy only: nothing is discarded.
    s.players[1].active.as_mut().unwrap().energy = vec![water()];
    s.players[1].bench[0].energy = vec![energy(Fire)];
    let game = attack_with(s, 0);
    assert!(game.state.players[1].discard.is_empty());
}

#[test]
fn zapping_short_discards_their_tools_and_paralyzes_if_it_discarded_one() {
    // N's Joltik JTG 49 Zapping Short ([C][C], 30).
    let joltik = || with_energy(print("JTG", "49"), &[Lightning, Lightning]);
    let paralyzed = |game: &Game| {
        matches!(
            game.state.players[1].active.as_ref().unwrap().rotation,
            Some(Rotation::Paralyzed { .. })
        )
    };
    // The Tool goes BEFORE the damage, then the Defending Pokémon is Paralyzed.
    let game = attack_with(
        board(joltik(), holding(InPlay::new(charmander(), 0), cape())),
        0,
    );
    assert_eq!(
        log(&game),
        vec![
            (EventKind::Discard, Some(cape()), 0),
            (EventKind::Damage, Some(charmander()), 30)
        ]
    );
    assert!(
        game.state.players[1]
            .active
            .as_ref()
            .unwrap()
            .tools
            .is_empty()
    );
    assert!(game.state.players[1].discard.contains(&cape()));
    assert!(paralyzed(&game));

    // Off under Jamming Tower the Tool is still attached, and still discarded.
    let mut s = board(joltik(), holding(InPlay::new(charmander(), 0), cape()));
    s.stadium = Some((tower(), 1));
    let game = attack_with(s, 0);
    assert!(game.state.players[1].discard.contains(&cape()));
    assert!(paralyzed(&game));

    // No Tool: the damage, no Paralysis.
    let game = attack_with(board(joltik(), InPlay::new(charmander(), 0)), 0);
    assert_eq!(hits(&game, 1), vec![(Some(charmander()), 30)]);
    assert!(!paralyzed(&game));

    // Mist Energy: the Tool stays, no Paralysis; the damage is not an effect.
    let mut shielded = holding(InPlay::new(charmander(), 0), cape());
    shielded.energy = vec![mist()];
    let game = attack_with(board(joltik(), shielded), 0);
    assert_eq!(
        game.state.players[1].active.as_ref().unwrap().tools,
        vec![cape()]
    );
    assert!(!paralyzed(&game));
    assert_eq!(hits(&game, 1), vec![(Some(charmander()), 30)]);
}

// ---- Rotom ex's Multi Adapter: a second Pokémon Tool ----

fn rotom_ex() -> CardId {
    print("PFL", "29")
}
/// Rotom DRI 77: Astonish, Gadget Show ([C][C], 30 for each Tool on all of my Pokémon).
fn gadget_rotom() -> CardId {
    print("DRI", "77")
}
fn iron_thorns() -> CardId {
    print("TWM", "77")
}
fn flutter_mane() -> CardId {
    print("TEF", "78")
}

fn holding_two(mut mon: InPlay, first: CardId, second: CardId) -> InPlay {
    mon.tools = vec![first, second];
    mon
}

fn attach(card: CardId, target: Slot) -> Action {
    Action::AttachTool { card, target }
}

#[test]
fn multi_adapter_lets_rotom_hold_two_tools() {
    // Bench: Rotom ex with Air Balloon, Rotom with Air Balloon, Froakie with Air Balloon, Rotom
    // with two Tools.
    let mut s = board(InPlay::new(charmander(), 0), InPlay::new(froakie(), 0));
    s.players[0].bench = vec![
        holding(InPlay::new(rotom_ex(), 0), balloon()),
        holding(InPlay::new(gadget_rotom(), 0), balloon()),
        froakie_with(balloon()),
        holding_two(InPlay::new(gadget_rotom(), 0), balloon(), fan()),
    ];
    s.players[0].hand = vec![helmet()];
    let mut game = Game::from_state(s.clone(), 1);
    let legal = game.legal_actions();
    for (slot, ok) in [
        (Slot::Active, true),
        (Slot::Bench(0), true),
        (Slot::Bench(1), true),
        (Slot::Bench(2), false),
        (Slot::Bench(3), false),
    ] {
        assert_eq!(legal.contains(&attach(helmet(), slot)), ok, "{slot:?}");
    }
    game.step(&attach(helmet(), Slot::Bench(1))).unwrap();
    assert_eq!(
        game.state.players[0].bench[1].tools,
        vec![balloon(), helmet()]
    );
    assert_eq!(
        logged(&game, EventKind::Attach),
        vec![(0, Some(helmet()), 0)]
    );
    assert!(in_main(&game));

    // The opponent's Rotom ex does not help my Rotom: its Ability is only for its owner's Pokémon.
    let rotom_ex = s.players[0].bench.remove(0);
    s.players[1].bench = vec![rotom_ex];
    s.players[0].bench.pop();
    let game = Game::from_state(s, 1);
    assert!(
        !game
            .legal_actions()
            .contains(&attach(helmet(), Slot::Bench(0)))
    );
}

#[test]
fn multi_adapter_needs_a_working_ability() {
    // Rotom ex and Rotom on my Bench, one Tool each.
    let state = |their_active: CardId| {
        let mut s = board(InPlay::new(charmander(), 0), InPlay::new(their_active, 0));
        s.players[0].bench = vec![
            holding(InPlay::new(rotom_ex(), 0), balloon()),
            holding(InPlay::new(gadget_rotom(), 0), balloon()),
        ];
        s.players[0].hand = vec![helmet()];
        s
    };
    let offered = |game: &Game, slot: Slot| game.legal_actions().contains(&attach(helmet(), slot));
    let game = Game::from_state(state(froakie()), 1);
    assert!(offered(&game, Slot::Bench(0)) && offered(&game, Slot::Bench(1)));
    // Their Active Iron Thorns ex (Initialization) turns off the Abilities of Pokémon ex.
    let game = Game::from_state(state(iron_thorns()), 1);
    assert!(!offered(&game, Slot::Bench(0)));
    assert!(!offered(&game, Slot::Bench(1)));
    assert!(offered(&game, Slot::Active));
}

#[test]
fn both_tools_work_and_jamming_tower_stops_both() {
    // Rotom ex (190 HP, Retreat Cost 1, no Energy) with Air Balloon and Hero's Cape.
    let state = |stadium: Option<CardId>| {
        let rotom = holding_two(InPlay::new(rotom_ex(), 0), balloon(), cape());
        let mut s = board(rotom, InPlay::new(froakie(), 0));
        s.players[0].bench = vec![InPlay::new(froakie(), 0)];
        s.stadium = stadium.map(|c| (c, 1));
        Game::from_state(s, 1)
    };
    let game = state(None);
    assert_eq!(game.observe(0).pokemon_feats[0][0][2], 290.0);
    assert!(game.legal_actions().contains(&Action::Retreat { to: 0 }));
    // Under Jamming Tower neither works, and both stay attached.
    let game = state(Some(tower()));
    assert_eq!(game.observe(0).pokemon_feats[0][0][2], 190.0);
    assert!(!game.legal_actions().contains(&Action::Retreat { to: 0 }));
    assert_eq!(
        game.state.players[0].active.as_ref().unwrap().tools,
        vec![balloon(), cape()]
    );

    // The second Tool reacts too: their Rotom ex with Air Balloon and Lucky Helmet, hit by Fire
    // Claws, draws 2 cards; not under Jamming Tower.
    for (stadium, draws) in [(None, true), (Some(tower()), false)] {
        let mut s = board(
            claws(),
            holding_two(InPlay::new(rotom_ex(), 0), balloon(), helmet()),
        );
        s.stadium = stadium.map(|c| (c, 1));
        let game = attack_with(s, 0);
        let drew = logged(&game, EventKind::Draw)
            .iter()
            .any(|d| d.0 == 1 && d.2 == 2);
        assert_eq!(drew, draws, "{stadium:?}");
    }
}

#[test]
fn losing_multi_adapter_makes_its_owner_discard_down_to_one_tool() {
    // My Active Charmander retreats to a Benched Rotom ex with Air Balloon and Hero's Cape and
    // 200 damage; their Active Flutter Mane turns off the Abilities of my Active Pokémon.
    let state = |tools: Vec<CardId>, damage: u16| {
        let mut rotom = InPlay::new(rotom_ex(), 0);
        rotom.tools = tools;
        rotom.damage = damage;
        let mut s = board(
            with_energy(charmander(), &[Fire]),
            InPlay::new(flutter_mane(), 0),
        );
        s.players[0].bench = vec![rotom];
        s
    };
    let retreat = |s: State| {
        let mut game = Game::from_state(s, 1);
        game.step(&Action::Retreat { to: 0 }).unwrap();
        game
    };
    let mut game = retreat(state(vec![balloon(), cape()], 200));
    // Its owner chooses which Tool goes (the Tool choice of Tool Scrapper).
    assert_eq!(options(&game), (sorted(vec![balloon(), cape()]), false));
    let prompt = effect_prompt(&game.state).unwrap();
    assert_eq!(
        (prompt.kind, prompt.source),
        (PromptKind::DiscardEnergy, rotom_ex())
    );
    assert_eq!(game.state.pending.last().unwrap().player, 0);
    let mut kept = game.clone();
    // Hero's Cape goes: 190 HP with 200 damage is a Knock Out in the same step.
    game.step(&Action::ChooseCard(cape())).unwrap();
    assert!(discards(&game).contains(&(0, Some(cape()), 0)));
    assert_eq!(
        logged(&game, EventKind::KnockOut),
        vec![(0, Some(rotom_ex()), 0)]
    );
    assert_eq!(game.state.players[1].prizes.len(), 4);
    assert!(game.state.players[0].discard.contains(&balloon()));
    // Air Balloon goes: Rotom ex keeps Hero's Cape and stays in play.
    kept.step(&Action::ChooseCard(balloon())).unwrap();
    let active = kept.state.players[0].active.as_ref().unwrap();
    assert_eq!(active.tools, vec![cape()]);
    assert!(logged(&kept, EventKind::KnockOut).is_empty());
    assert!(in_main(&kept));

    // With one Tool nothing is discarded.
    let game = retreat(state(vec![cape()], 0));
    assert!(in_main(&game));
    assert_eq!(
        game.state.players[0].active.as_ref().unwrap().tools,
        vec![cape()]
    );
    assert!(!discards(&game).iter().any(|d| d.1 == Some(cape())));
}

#[test]
fn gadget_show_counts_every_tool() {
    // My Active Rotom with two Tools, a Benched Froakie with one; Rotom ex on the Bench.
    let state = || {
        let rotom = holding_two(
            with_energy(gadget_rotom(), &[Water; 2]),
            balloon(),
            helmet(),
        );
        let mut s = board(rotom, InPlay::new(dragapult(), 0));
        s.players[0].bench = vec![InPlay::new(rotom_ex(), 0), froakie_with(fan())];
        s
    };
    assert_eq!(
        hits(&attack_with(state(), 1), 1),
        vec![(Some(dragapult()), 90)]
    );
    // Two Tools of one Pokémon count as two.
    let mut s = state();
    s.players[0].bench.pop();
    assert_eq!(hits(&attack_with(s, 1), 1), vec![(Some(dragapult()), 60)]);
}

#[test]
fn tool_scrapper_can_take_both_tools_of_one_pokemon() {
    // My Active Charmander has Hero's Cape; their Active Rotom has Air Balloon and Lucky Helmet,
    // and their Rotom ex is on the Bench.
    let mut s = board(
        holding(InPlay::new(charmander(), 0), cape()),
        holding_two(InPlay::new(gadget_rotom(), 0), balloon(), helmet()),
    );
    s.players[1].bench = vec![InPlay::new(rotom_ex(), 0)];
    s.players[0].hand = vec![scrapper()];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::PlayTrainer(scrapper())).unwrap();
    assert_eq!(
        game.legal_actions(),
        vec![mine(Slot::Active), theirs(Slot::Active)]
    );
    let mut mine_first = game.clone();
    // A Pokémon with two Tools: which one is the next choice.
    game.step(&theirs(Slot::Active)).unwrap();
    assert_eq!(options(&game), (sorted(vec![balloon(), helmet()]), false));
    assert_eq!(
        effect_prompt(&game.state).map(|p| p.kind),
        Some(PromptKind::DiscardEnergy)
    );
    game.step(&Action::ChooseCard(helmet())).unwrap();
    // The second pick of the same Pokémon takes its other Tool, with no question.
    game.step(&theirs(Slot::Active)).unwrap();
    assert!(in_main(&game));
    assert_eq!(game.state.players[1].discard, vec![helmet(), balloon()]);
    assert!(
        game.state.players[1]
            .active
            .as_ref()
            .unwrap()
            .tools
            .is_empty()
    );
    assert_eq!(
        game.state.players[0].active.as_ref().unwrap().tools,
        vec![cape()]
    );

    // A Pokémon with one Tool loses it at once.
    mine_first.step(&mine(Slot::Active)).unwrap();
    assert!(
        mine_first.state.players[0]
            .active
            .as_ref()
            .unwrap()
            .tools
            .is_empty()
    );
    assert_eq!(
        mine_first.legal_actions(),
        vec![theirs(Slot::Active), Action::Done]
    );
}

#[test]
fn knocked_out_rotom_discards_both_tools() {
    // Their Active Rotom ex with Air Balloon and Hero's Cape has 280 damage (290 HP); Charmander's
    // Fire Claws (30) Knocks it Out. Their Benched Rotom keeps two Tools while Rotom ex is in play.
    let mut rotom = holding_two(InPlay::new(rotom_ex(), 0), balloon(), cape());
    rotom.damage = 280;
    let mut s = board(claws(), rotom);
    s.players[1].bench = vec![
        InPlay::new(froakie(), 0),
        holding_two(InPlay::new(gadget_rotom(), 0), helmet(), fan()),
    ];
    let before = sorted_cards(&s, 1);
    let mut game = attack_with(s, 0);
    assert_eq!(
        logged(&game, EventKind::KnockOut),
        vec![(1, Some(rotom_ex()), 0)]
    );
    let discard = &game.state.players[1].discard;
    assert!(discard.contains(&balloon()) && discard.contains(&cape()));
    assert_eq!(game.state.players[0].prizes.len(), 4);
    // Their Rotom, without Multi Adapter in play, keeps 1 of its Tools, before they promote.
    assert_eq!(game.state.pending.last().unwrap().player, 1);
    assert_eq!(options(&game), (sorted(vec![helmet(), fan()]), false));
    game.step(&Action::ChooseCard(helmet())).unwrap();
    assert_eq!(
        game.state.pending.last().map(|p| p.decision),
        Some(Decision::PromoteActive)
    );
    game.step(&mine(Slot::Bench(0))).unwrap();
    assert_eq!(game.state.players[1].bench[0].tools, vec![fan()]);
    assert!(game.state.players[1].discard.contains(&helmet()));
    assert_eq!(sorted_cards(&game.state, 1), before);
}

#[test]
fn two_copies_of_a_technical_machine_give_one_attack() {
    // My Active Rotom with two TM: Fluorite (Rotom ex on the Bench): its 2 attacks and Fluorite.
    let rotom = holding_two(
        with_energy(gadget_rotom(), &[Grass, Water, Psychic]),
        fluorite(),
        fluorite(),
    );
    let mut s = setup(rotom, InPlay::new(froakie(), 0));
    s.players[0].bench = vec![InPlay::new(rotom_ex(), 0)];
    let mut game = Game::from_state(s, 1);
    let names: Vec<String> = game.attack_blockers(0).into_iter().map(|a| a.0).collect();
    assert_eq!(names, ["Astonish", "Gadget Show", "Fluorite"]);
    assert!(game.legal_actions().contains(&Action::Attack(2)));
    assert!(!game.legal_actions().contains(&Action::Attack(3)));
    // At the end of the turn both are discarded.
    game.step(&Action::EndTurn).unwrap();
    assert!(
        game.state.players[0]
            .active
            .as_ref()
            .unwrap()
            .tools
            .is_empty()
    );
    assert_eq!(
        discards(&game),
        vec![(0, Some(fluorite()), 0), (0, Some(fluorite()), 0)]
    );
}

#[test]
fn two_powerglass_on_an_active_rotom_each_attach_an_energy() {
    // My Active Rotom ex with two Powerglass ends its turn with 2 Basic Energy in the discard pile.
    let fire = energy(Fire);
    let rotom = holding_two(InPlay::new(rotom_ex(), 0), powerglass(), powerglass());
    let mut s = board(rotom, InPlay::new(charmander(), 0));
    s.players[0].discard = vec![fire, water()];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::EndTurn).unwrap();
    game.step(&Action::Yes).unwrap();
    game.step(&Action::ChooseCard(water())).unwrap();
    // The second Powerglass asks after the first is done.
    assert_eq!(game.legal_actions(), vec![Action::Yes, Action::Done]);
    game.step(&Action::Yes).unwrap();
    assert_eq!(game.legal_actions(), vec![Action::ChooseCard(fire)]);
    game.step(&Action::ChooseCard(fire)).unwrap();
    let active = game.state.players[0].active.as_ref().unwrap();
    assert_eq!(active.energy, vec![water(), fire]);
    assert_eq!(game.state.turn, 4);
}

#[test]
fn zapping_short_discards_both_tools_of_a_rotom() {
    // Their Active Rotom has Hero's Cape and Air Balloon; their Rotom ex is on the Bench.
    let joltik = with_energy(print("JTG", "49"), &[Lightning, Lightning]);
    let rotom = holding_two(InPlay::new(gadget_rotom(), 0), cape(), balloon());
    let mut s = board(joltik, rotom);
    s.players[1].bench.push(InPlay::new(rotom_ex(), 0));
    let game = attack_with(s, 0);
    assert_eq!(
        discards(&game),
        vec![(1, Some(cape()), 0), (1, Some(balloon()), 0)]
    );
    let active = game.state.players[1].active.as_ref().unwrap();
    assert!(active.tools.is_empty());
    assert!(matches!(active.rotation, Some(Rotation::Paralyzed { .. })));
}

/// Player 0 holds `trainer` and a Fire Energy; their Active Rotom has Air Balloon, Lucky Helmet
/// and Jet Energy, and their Rotom ex is on the Bench.
fn two_tools_target(trainer: CardId) -> Game {
    let mut s = trainer_base(3);
    s.players[0].hand = vec![trainer, energy(Fire)];
    let mut rotom = holding_two(InPlay::new(gadget_rotom(), 0), balloon(), helmet());
    rotom.energy = vec![energy(Fire), print("SSP", "252")];
    s.players[1].active = Some(rotom);
    s.players[1].bench = vec![InPlay::new(rotom_ex(), 0)];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::PlayTrainer(trainer)).unwrap();
    game
}

/// "Discard a Pokémon Tool" from a Pokémon with two Tools discards both
/// (https://compendium.pokegym.net/ruling/277/).
#[test]
fn blowtorch_discards_both_tools_of_a_rotom() {
    let mut game = two_tools_target(print("PFL", "86"));
    game.step(&Action::ChooseCard(energy(Fire))).unwrap();
    game.step(&theirs(Slot::Active)).unwrap();
    // One choice stands for its Tools, the other for the Special Energy.
    let jet = print("SSP", "252");
    assert_eq!(options(&game), (sorted(vec![balloon(), jet]), false));
    game.step(&Action::ChooseCard(balloon())).unwrap();
    assert!(in_main(&game));
    let active = game.state.players[1].active.as_ref().unwrap();
    assert!(active.tools.is_empty());
    assert_eq!(active.energy, vec![energy(Fire), jet]);
    assert_eq!(game.state.players[1].discard, vec![balloon(), helmet()]);
}

#[test]
fn ruffian_discards_both_tools_then_the_special_energy() {
    let jet = print("SSP", "252");
    let mut game = two_tools_target(print("JTG", "157"));
    assert_eq!(game.legal_actions(), vec![theirs(Slot::Active)]);
    game.step(&theirs(Slot::Active)).unwrap();
    // No Tool choice: both go at once; the Special Energy is next.
    assert_eq!(game.legal_actions(), vec![Action::ChooseCard(jet)]);
    assert_eq!(
        effect_prompt(&game.state).map(|p| p.kind),
        Some(PromptKind::DiscardEnergy)
    );
    game.step(&Action::ChooseCard(jet)).unwrap();
    assert!(in_main(&game));
    let active = game.state.players[1].active.as_ref().unwrap();
    assert_eq!(
        (active.tools.clone(), active.energy.clone()),
        (vec![], vec![energy(Fire)])
    );
    assert_eq!(
        game.state.players[1].discard,
        vec![balloon(), helmet(), jet]
    );
}

#[test]
fn a_berry_in_the_second_tool_slot_works() {
    // Dragapult ex's Jet Headbutt (70) against their Rotom; their Rotom ex is on the Bench.
    let haban = print("PRE", "111");
    let hit = |first: CardId| {
        let rotom = holding_two(InPlay::new(gadget_rotom(), 0), first, haban);
        let mut s = board(with_energy(dragapult(), &[Water]), rotom);
        s.players[1].bench.push(InPlay::new(rotom_ex(), 0));
        attack_with(s, 0)
    };
    // Air Balloon, then Haban Berry (Dragon): 60 less, and only the Berry goes.
    let game = hit(balloon());
    assert_eq!(hits(&game, 1), vec![(Some(gadget_rotom()), 10)]);
    assert_eq!(discards(&game), vec![(1, Some(haban), 0)]);
    let active = game.state.players[1].active.as_ref().unwrap();
    assert_eq!(active.tools, vec![balloon()]);
    // Two Haban Berries: the second is used too while there is damage left, so no damage.
    let game = hit(haban);
    assert!(hits(&game, 1).is_empty());
    assert_eq!(
        discards(&game),
        vec![(1, Some(haban), 0), (1, Some(haban), 0)]
    );
}

#[test]
fn a_survival_brace_in_the_second_tool_slot_works() {
    // Dragapult ex's Jet Headbutt (70) against their Rotom (60 HP) holding Air Balloon, then
    // Survival Brace; their Rotom ex is on the Bench.
    let brace = print("TWM", "164");
    let hit = |damage: u16| {
        let mut rotom = holding_two(InPlay::new(gadget_rotom(), 0), balloon(), brace);
        rotom.damage = damage;
        let mut s = board(with_energy(dragapult(), &[Water]), rotom);
        s.players[1].bench.push(InPlay::new(rotom_ex(), 0));
        attack_with(s, 0)
    };
    // At full HP: 10 HP left, only the Brace goes.
    let game = hit(0);
    assert_eq!(hits(&game, 1), vec![(Some(gadget_rotom()), 50)]);
    assert!(logged(&game, EventKind::KnockOut).is_empty());
    assert_eq!(discards(&game), vec![(1, Some(brace), 0)]);
    let active = game.state.players[1].active.as_ref().unwrap();
    assert_eq!((active.damage, active.tools.clone()), (50, vec![balloon()]));
    // Not at full HP: nothing saves it, and both Tools go with the Knocked Out Rotom.
    let game = hit(10);
    assert_eq!(hits(&game, 1), vec![(Some(gadget_rotom()), 70)]);
    assert_eq!(
        logged(&game, EventKind::KnockOut),
        vec![(1, Some(gadget_rotom()), 0)]
    );
    let discard = sorted(game.state.players[1].discard.clone());
    assert_eq!(discard, sorted(vec![gadget_rotom(), balloon(), brace]));
}
