//! Damage reactions on the Attacking Pokémon (Spiky Energy, Handheld Fan, Abilities like Poison
//! Point) and the prize hooks of a Knocked Out Pokémon (Lillie's Pearl, Shedinja, ...).

use crate::common::*;
use pkm_engine::actions::Action;
use pkm_engine::cards::CardId;
use pkm_engine::cards::EnergyType::{Darkness, Fire, Grass, Lightning, Metal, Psychic, Water};
use pkm_engine::effects::PromptKind;
use pkm_engine::game::Game;
use pkm_engine::observe::effect_prompt;
use pkm_engine::state::{EventKind, GameResult, InPlay, Slot, Special, State};
use pkm_engine::testing::{coin_seed, energy, in_main, logged, options, print};

fn spiky() -> CardId {
    print("JTG", "159")
}

fn fan() -> CardId {
    print("TWM", "150")
}

fn helmet() -> CardId {
    print("TWM", "158")
}

fn pearl() -> CardId {
    print("JTG", "151")
}

fn lillies_clefairy() -> CardId {
    print("JTG", "56")
}

fn shedinja() -> CardId {
    print("MEG", "61")
}

fn pecharunt() -> CardId {
    print("SFA", "39")
}

fn mega_gengar() -> CardId {
    print("PFL", "56")
}

fn munkidori() -> CardId {
    print("SFA", "37")
}

fn hydreigon() -> CardId {
    print("WHT", "67")
}

fn roselia() -> CardId {
    print("TEF", "8")
}

fn numel() -> CardId {
    print("ASC", "27")
}

fn bruxish() -> CardId {
    print("SSP", "49")
}

fn scrafty() -> CardId {
    print("ASC", "135")
}

fn turtonator() -> CardId {
    print("POR", "17")
}

fn pincurchin() -> CardId {
    print("ASC", "68")
}

fn iron_thorns() -> CardId {
    print("TWM", "77")
}

fn abra() -> CardId {
    print("MEG", "54")
}

fn battle_cage() -> CardId {
    print("PFL", "85")
}

fn legendary_summit() -> CardId {
    print("DLR", "96")
}

/// Charmander ready to use Fire Claws (30).
fn claws() -> InPlay {
    with_energy(charmander(), &[Fire, Fire])
}

/// Dragapult ex ready to use Jet Headbutt (70).
fn jet() -> InPlay {
    with_energy(dragapult(), &[Water])
}

/// Latias ex ready to use Eon Blade (200).
fn blade() -> InPlay {
    with_energy(latias(), &[Psychic; 3])
}

fn holding(card: CardId, tool: CardId) -> InPlay {
    let mut mon = InPlay::new(card, 0);
    mon.tools = vec![tool];
    mon
}

fn with_cards(mut mon: InPlay, cards: &[CardId]) -> InPlay {
    mon.energy.extend(cards);
    mon
}

/// Player 0 attacks with attack `index`; player 1 keeps a Froakie on the Bench.
fn attack(attacker: InPlay, index: u8, defender: InPlay) -> Game {
    let mut s = setup(attacker, defender);
    s.players[1].bench.push(InPlay::new(froakie(), 0));
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(index)).unwrap();
    game
}

fn counters(game: &Game) -> Vec<(u8, Option<CardId>, i16)> {
    logged(game, EventKind::Counters)
}

fn prizes_left(game: &Game, player: usize) -> usize {
    game.state.players[player].prizes.len()
}

#[test]
fn spiky_energy_puts_counters_on_the_attacker() {
    let defender = with_cards(InPlay::new(charmander(), 0), &[spiky(), energy(Fire)]);
    let game = attack(jet(), 0, defender);
    assert_eq!(hits(&game, 1), vec![(Some(charmander()), 70)]);
    assert_eq!(counters(&game), vec![(0, Some(dragapult()), 20)]);
    assert_eq!(game.state.players[0].active.as_ref().unwrap().damage, 20);

    // Latias ex knocks Charmander out; the counters still land.
    let defender = with_cards(InPlay::new(charmander(), 0), &[spiky(), energy(Fire)]);
    let game = attack(blade(), 0, defender);
    assert_eq!(logged(&game, EventKind::KnockOut).len(), 1);
    assert_eq!(counters(&game), vec![(0, Some(latias()), 20)]);

    // Two Spiky Energy: two events.
    let defender = with_cards(InPlay::new(froakie(), 0), &[spiky(), spiky()]);
    let game = attack(jet(), 0, defender);
    assert_eq!(counters(&game), vec![(0, Some(dragapult()), 20); 2]);
    assert_eq!(game.state.players[0].active.as_ref().unwrap().damage, 40);

    // Only the Active reacts: Cruel Arrow hits a Benched Pokémon with Spiky Energy.
    let mut s = setup(
        with_energy(fezandipiti(), &[Water; 3]),
        InPlay::new(froakie(), 0),
    );
    s.players[1]
        .bench
        .push(with_cards(InPlay::new(froakie(), 0), &[spiky()]));
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(0)).unwrap();
    game.step(&theirs(Slot::Bench(0))).unwrap();
    assert!(counters(&game).is_empty());
}

#[test]
fn reactions_follow_an_attacker_that_switched_out() {
    let mut s = setup(
        with_energy(abra(), &[Psychic]),
        with_cards(InPlay::new(charmander(), 0), &[spiky()]),
    );
    s.players[0].bench.push(InPlay::new(froakie(), 0));
    s.players[1].bench.push(InPlay::new(froakie(), 0));
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(0)).unwrap();
    game.step(&mine(Slot::Bench(0))).unwrap();
    let me = &game.state.players[0];
    assert_eq!(me.active.as_ref().unwrap().top_card(), froakie());
    assert_eq!(me.bench[0].top_card(), abra());
    assert_eq!(me.bench[0].damage, 20);
    assert_eq!(me.active.as_ref().unwrap().damage, 0);
    assert_eq!(counters(&game), vec![(0, Some(abra()), 20)]);

    // Poison Point: a Benched Pokémon has no Special Conditions.
    let mut s = setup(with_energy(abra(), &[Psychic]), InPlay::new(roselia(), 0));
    s.players[0].bench.push(InPlay::new(froakie(), 0));
    s.players[1].bench.push(InPlay::new(froakie(), 0));
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(0)).unwrap();
    game.step(&mine(Slot::Bench(0))).unwrap();
    assert!(!game.state.players[0].bench[0].poisoned);
    assert!(logged(&game, EventKind::Condition).is_empty());
}

#[test]
fn damage_reaction_abilities_hit_the_attacker() {
    // Roselia: Poison Point. It is Knocked Out (weak to Fire); the reaction still happens.
    let game = attack(claws(), 0, InPlay::new(roselia(), 0));
    assert!(game.state.players[0].active.as_ref().unwrap().poisoned);
    assert_eq!(
        logged(&game, EventKind::Condition),
        vec![(0, Some(charmander()), Special::Poisoned as i16)]
    );
    // Numel: Burned.
    let game = attack(claws(), 0, InPlay::new(numel(), 0));
    // (the Checkup coin may heal it at once, so read the log)
    assert_eq!(
        logged(&game, EventKind::Condition),
        vec![(0, Some(charmander()), Special::Burned as i16)]
    );
    // Bruxish: 3 counters.
    let game = attack(claws(), 0, InPlay::new(bruxish(), 0));
    assert_eq!(counters(&game), vec![(0, Some(charmander()), 30)]);

    // Mega Scrafty ex: 5 counters Knock Out a Kangaskhan ex with 260 damage, after the attack.
    let mut attacker = with_energy(kangaskhan(), &[Water; 3]);
    attacker.damage = 260;
    let s = setup(attacker, InPlay::new(scrafty(), 0));
    let seed = coin_seed(&s, &Action::Attack(0), false);
    let mut s = s;
    s.players[1].bench.push(InPlay::new(froakie(), 0));
    s.players[0].bench.push(InPlay::new(froakie(), 0));
    let mut game = Game::from_state(s, seed);
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(counters(&game), vec![(0, Some(kangaskhan()), 50)]);
    assert_eq!(
        logged(&game, EventKind::KnockOut),
        vec![(0, Some(kangaskhan()), 0)]
    );

    // Turtonator: the owner of the Ability chooses the Energy.
    let mut s = setup(
        with_energy(charmander(), &[Fire, Water]),
        InPlay::new(turtonator(), 0),
    );
    s.players[1].bench.push(InPlay::new(froakie(), 0));
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(game.decision_player(), 1);
    assert_eq!(
        game.legal_actions(),
        sorted(vec![energy(Fire), energy(Water)])
            .into_iter()
            .map(Action::ChooseCard)
            .collect::<Vec<_>>()
    );
    game.step(&Action::ChooseCard(energy(Water))).unwrap();
    let me = &game.state.players[0];
    assert_eq!(me.discard, vec![energy(Water)]);
    assert_eq!(me.active.as_ref().unwrap().energy, vec![energy(Fire)]);

    // Hop's Pincurchin ex has no Ability under my Active Iron Thorns ex (Initialization).
    let thorns = with_energy(iron_thorns(), &[Lightning; 3]);
    let game = attack(thorns, 0, InPlay::new(pincurchin(), 0));
    assert!(!hits(&game, 1).is_empty());
    assert!(counters(&game).is_empty());
    // The same Ability works against anyone else.
    let game = attack(claws(), 0, InPlay::new(pincurchin(), 0));
    assert_eq!(counters(&game), vec![(0, Some(charmander()), 30)]);
}

#[test]
fn handheld_fan_moves_an_energy_of_the_attacker() {
    let mut s = setup(
        with_energy(charmander(), &[Fire, Water]),
        holding(froakie(), fan()),
    );
    s.players[0].bench.push(InPlay::new(froakie(), 0));
    s.players[1].bench.push(InPlay::new(froakie(), 0));
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(game.decision_player(), 1);
    assert_eq!(
        effect_prompt(&game.state).unwrap().kind,
        PromptKind::MoveEnergy
    );
    assert_eq!(
        game.legal_actions(),
        sorted(vec![energy(Fire), energy(Water)])
            .into_iter()
            .map(Action::ChooseCard)
            .collect::<Vec<_>>()
    );
    game.step(&Action::ChooseCard(energy(Water))).unwrap();
    assert_eq!(game.legal_actions(), vec![theirs(Slot::Bench(0))]);
    game.step(&theirs(Slot::Bench(0))).unwrap();
    let me = &game.state.players[0];
    assert_eq!(me.bench[0].energy, vec![energy(Water)]);
    assert_eq!(me.active.as_ref().unwrap().energy, vec![energy(Fire)]);
    assert_eq!(
        logged(&game, EventKind::Attach),
        vec![(0, Some(energy(Water)), 0)]
    );
    assert!(game.state.pending.is_empty() && game.state.effects.is_empty());

    // No Bench for the attacker's side: nothing to decide.
    let mut s = setup(
        with_energy(charmander(), &[Fire, Water]),
        holding(froakie(), fan()),
    );
    s.players[1].bench.push(InPlay::new(froakie(), 0));
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(0)).unwrap();
    assert!(game.state.pending.is_empty() && game.state.effects.is_empty());
    assert_eq!(
        game.state.players[0].active.as_ref().unwrap().energy.len(),
        2
    );
}

#[test]
fn reactions_run_in_order_after_the_attack() {
    let mut defender = with_cards(holding(bruxish(), helmet()), &[spiky()]);
    defender.energy.push(energy(Water));
    let game = attack(jet(), 0, defender.clone());
    let events: Vec<(EventKind, i16)> = game
        .state
        .events
        .iter()
        .skip_while(|e| e.kind != EventKind::Damage)
        .map(|e| (e.kind, e.value))
        .collect();
    assert_eq!(
        events[..4],
        [
            (EventKind::Damage, 70),
            (EventKind::Draw, 2),
            (EventKind::Counters, 20),
            (EventKind::Counters, 30)
        ]
    );
    assert_eq!(game.state.players[0].active.as_ref().unwrap().damage, 50);

    // Battle Cage and my attacker on the Bench: the Ability's counters are blocked, Spiky's land.
    let mut s = setup(with_energy(abra(), &[Psychic]), defender);
    s.players[0].bench.push(InPlay::new(froakie(), 0));
    s.players[1].bench.push(InPlay::new(froakie(), 0));
    s.stadium = Some((battle_cage(), 1));
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(0)).unwrap();
    game.step(&mine(Slot::Bench(0))).unwrap();
    assert_eq!(counters(&game), vec![(0, Some(abra()), 20)]);
    assert_eq!(game.state.players[0].bench[0].damage, 20);
}

/// Player 0's `attacker` (Active) KOs player 1's Active `defender`, which has damage `damage`;
/// both have a Bench so the game goes on. Returns (their Prize cards left, mine left).
fn knock_out(
    attacker: InPlay,
    defender: InPlay,
    damage: u16,
    bench: Vec<InPlay>,
    stadium: Option<CardId>,
) -> usize {
    let mut defender = defender;
    defender.damage = damage;
    let mut s: State = setup(attacker, defender);
    s.players[0].bench.push(InPlay::new(froakie(), 0));
    s.players[1].bench = bench;
    s.players[1].bench.push(InPlay::new(froakie(), 0));
    s.stadium = stadium.map(|c| (c, 1));
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(logged(&game, EventKind::KnockOut).len(), 1);
    prizes_left(&game, 0)
}

#[test]
fn prize_hooks_change_the_prizes_taken() {
    // Lillie's Pearl on a Lillie's Pokémon ex: 2 - 1.
    let clefairy = InPlay::new(lillies_clefairy(), 0);
    assert_eq!(knock_out(blade(), clefairy.clone(), 150, vec![], None), 4);
    assert_eq!(
        knock_out(
            blade(),
            holding(lillies_clefairy(), pearl()),
            150,
            vec![],
            None
        ),
        5
    );
    // Not a Lillie's Pokémon: the Pearl does nothing.
    assert_eq!(
        knock_out(blade(), holding(pecharunt(), pearl()), 0, vec![], None),
        4
    );

    // Shedinja: nothing for an ex attacker, 1 for anyone else.
    assert_eq!(
        knock_out(blade(), InPlay::new(shedinja(), 0), 0, vec![], None),
        6
    );
    assert_eq!(
        knock_out(claws(), InPlay::new(shedinja(), 0), 40, vec![], None),
        5
    );

    // Shadowy Concealment does not stack: Pecharunt ex (Darkness ex) with two Mega Gengar ex.
    let gengars = vec![InPlay::new(mega_gengar(), 0), InPlay::new(mega_gengar(), 0)];
    assert_eq!(
        knock_out(blade(), InPlay::new(pecharunt(), 0), 0, gengars, None),
        5
    );
    // Only against an ex attacker.
    let gengar = vec![InPlay::new(mega_gengar(), 0)];
    assert_eq!(
        knock_out(claws(), InPlay::new(pecharunt(), 0), 190, gengar, None),
        4
    );

    // Munkidori ex: 1 fewer with Pecharunt ex in play.
    let ally = vec![InPlay::new(pecharunt(), 0)];
    assert_eq!(
        knock_out(claws(), InPlay::new(munkidori(), 0), 190, ally, None),
        5
    );
    assert_eq!(
        knock_out(claws(), InPlay::new(munkidori(), 0), 190, vec![], None),
        4
    );

    // Legendary Summit: Colorless Pokémon, both sides.
    let summit = Some(legendary_summit());
    assert_eq!(
        knock_out(blade(), InPlay::new(kangaskhan(), 0), 150, vec![], summit),
        4
    );
    assert_eq!(
        knock_out(blade(), InPlay::new(kangaskhan(), 0), 150, vec![], None),
        3
    );

    // Hydreigon ex: 1 more for a Basic.
    let bite = with_energy(hydreigon(), &[Darkness; 5]);
    assert_eq!(
        knock_out(bite.clone(), InPlay::new(charmander(), 0), 0, vec![], None),
        4
    );
    // Not for an evolved Pokémon.
    assert_eq!(
        knock_out(bite, InPlay::new(dragapult(), 0), 300, vec![], None),
        4
    );
}

#[test]
fn ko_prizes_are_counted_before_anyone_leaves_play() {
    // Latias ex (190 damage) Knocks Out Shedinja; its Spiky Energy Knocks Latias out.
    let mut attacker = blade();
    attacker.damage = 190;
    let defender = with_cards(InPlay::new(shedinja(), 0), &[spiky()]);
    let mut s = setup(attacker, defender);
    s.players[0].bench.push(InPlay::new(froakie(), 0));
    s.players[1].bench.push(InPlay::new(froakie(), 0));
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(logged(&game, EventKind::KnockOut).len(), 2);
    assert_eq!(prizes_left(&game, 0), 6);
    assert_eq!(prizes_left(&game, 1), 4);
    assert!(!game.is_over());
}

#[test]
fn a_reaction_that_takes_both_last_prizes_ties_the_game() {
    // Latias ex (190 damage) Knocks Out Charmander; its Spiky Energy Knocks Latias out. Each
    // player takes their last Prize card at once.
    let mut attacker = blade();
    attacker.damage = 190;
    let defender = with_cards(InPlay::new(charmander(), 0), &[spiky()]);
    let mut s = setup(attacker, defender);
    s.players[0].bench.push(InPlay::new(froakie(), 0));
    s.players[1].bench.push(InPlay::new(froakie(), 0));
    s.players[0].prizes.truncate(1);
    s.players[1].prizes.truncate(2);
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(game.result(), Some(GameResult::Tie));
    assert_eq!(prizes_left(&game, 0), 0);
    assert_eq!(prizes_left(&game, 1), 0);
}

#[test]
fn effect_shields_do_not_stop_spiky_energy_or_a_poison_ability() {
    // Mist Energy stops the effects of attacks only: Spiky Energy is not an attack, and Poison
    // Point is an Ability.
    let mist = print("TEF", "161");
    let defender = with_cards(InPlay::new(roselia(), 0), &[spiky()]);
    let game = attack(with_cards(claws(), &[mist]), 0, defender);
    let me = game.state.players[0].active.as_ref().unwrap();
    assert!(me.poisoned);
    assert_eq!(me.damage, 20);
}

#[test]
fn a_mega_ex_with_a_fewer_prize_hook_gives_two() {
    // Mega Kangaskhan ex is worth 3 Prize cards; Legendary Summit (Colorless) takes 1 away.
    let summit = Some(legendary_summit());
    assert_eq!(
        knock_out(blade(), InPlay::new(kangaskhan(), 0), 150, vec![], summit),
        4
    );
}

#[test]
fn several_knock_outs_in_one_attack_each_use_their_hooks() {
    // Regice Blizzard: 90 to the Active, 10 to each Benched Pokémon. The Active Kangaskhan (3
    // Prizes) and a Benched one both fall, and so does a Froakie; Legendary Summit takes 1 off
    // each Colorless Pokémon: 2 + 2 + 1.
    let regice = with_energy(print("JTG", "42"), &[Water; 3]);
    let mut s = setup(regice, InPlay::new(kangaskhan(), 0));
    s.players[1].active.as_mut().unwrap().damage = 220;
    let mut bench_ex = InPlay::new(kangaskhan(), 0);
    bench_ex.damage = 290;
    let mut bench_froakie = InPlay::new(froakie(), 0);
    bench_froakie.damage = 50;
    s.players[1].bench = vec![bench_ex, bench_froakie, InPlay::new(froakie(), 0)];
    s.players[0].bench.push(InPlay::new(froakie(), 0));
    s.stadium = Some((legendary_summit(), 1));
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(1)).unwrap();
    assert_eq!(logged(&game, EventKind::KnockOut).len(), 3);
    assert_eq!(prizes_left(&game, 0), 1);
    // Without the Stadium the same attack takes 3 + 3 + 1.
    let mut s = setup(
        with_energy(print("JTG", "42"), &[Water; 3]),
        InPlay::new(kangaskhan(), 0),
    );
    s.players[1].active.as_mut().unwrap().damage = 220;
    let mut bench_ex = InPlay::new(kangaskhan(), 0);
    bench_ex.damage = 290;
    s.players[1].bench = vec![bench_ex, InPlay::new(froakie(), 0)];
    s.players[0].bench.push(InPlay::new(froakie(), 0));
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(1)).unwrap();
    assert_eq!(prizes_left(&game, 0), 0);
}

#[test]
fn lillies_pearl_does_nothing_when_counters_from_a_reaction_knock_out() {
    // Lillie's Clefairy ex with the Pearl hits a Spiky Energy Pokémon; the counters (not attack
    // damage) Knock it out, so the Pearl takes no Prize card away.
    let mut attacker = holding(lillies_clefairy(), pearl());
    attacker.energy = vec![energy(Psychic), energy(Water)];
    attacker.damage = 180;
    let defender = with_cards(InPlay::new(charmander(), 0), &[spiky()]);
    let mut s = setup(attacker, defender);
    s.players[0].bench.push(InPlay::new(froakie(), 0));
    s.players[1].bench.push(InPlay::new(froakie(), 0));
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(logged(&game, EventKind::KnockOut).len(), 1);
    assert_eq!(prizes_left(&game, 1), 4);
}

fn punk_helmet() -> CardId {
    print("PFL", "92")
}

fn spiritomb() -> CardId {
    print("MEG", "87")
}

/// Zorua: a Basic Darkness Pokémon without an Ability.
fn zorua() -> CardId {
    print("SFA", "31")
}

fn jamming_tower() -> CardId {
    print("TWM", "153")
}

#[test]
fn punk_helmet_hits_back_for_darkness() {
    // Dragapult ex hits a Darkness holder: 4 counters on it.
    let game = attack(jet(), 0, holding(zorua(), punk_helmet()));
    assert_eq!(counters(&game), vec![(0, Some(dragapult()), 40)]);
    // Also when the holder is Knocked Out.
    let game = attack(blade(), 0, holding(zorua(), punk_helmet()));
    assert_eq!(logged(&game, EventKind::KnockOut).len(), 1);
    assert_eq!(counters(&game), vec![(0, Some(latias()), 40)]);
    // Not a Darkness Pokémon: nothing.
    let game = attack(jet(), 0, holding(charmander(), punk_helmet()));
    assert!(counters(&game).is_empty());
    // Jamming Tower turns the Tool off.
    let mut s = setup(jet(), holding(zorua(), punk_helmet()));
    s.stadium = Some((jamming_tower(), 1));
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(0)).unwrap();
    assert!(counters(&game).is_empty());
}

#[test]
fn spiteful_swirl_adds_a_counter_per_spiritomb() {
    let swirl = |active: InPlay, bench: Vec<InPlay>, attacker: InPlay| {
        let mut s = setup(attacker, active);
        s.players[1].bench = bench;
        let mut game = Game::from_state(s, 1);
        game.step(&Action::Attack(0)).unwrap();
        game
    };
    let mon = |c| InPlay::new(c, 0);
    // Darkness Active, two Spiritombs on the Bench: 2 counters, put together after the attack.
    let game = swirl(
        mon(fezandipiti()),
        vec![mon(spiritomb()), mon(spiritomb())],
        jet(),
    );
    assert_eq!(counters(&game), vec![(0, Some(dragapult()), 20)]);
    // The Active Spiritomb counts too (one Active, one Benched), even Knocked Out.
    let game = swirl(mon(spiritomb()), vec![mon(spiritomb())], blade());
    assert_eq!(logged(&game, EventKind::KnockOut).len(), 1);
    assert_eq!(counters(&game), vec![(0, Some(latias()), 20)]);
    // A non-Darkness Active: nothing.
    let game = swirl(
        mon(charmander()),
        vec![mon(spiritomb()), mon(spiritomb())],
        jet(),
    );
    assert!(counters(&game).is_empty());
}

fn hypnotizer() -> CardId {
    print("ASC", "206")
}

/// Team Rocket's Mewtwo ex: Basic Psychic ex, 280 HP.
fn rocket_mewtwo() -> CardId {
    print("DRI", "81")
}

#[test]
fn team_rockets_hypnotizer_puts_the_attacker_to_sleep() {
    let asleep = |game: &Game| logged(game, EventKind::Condition);
    // A Team Rocket's holder hit by Dragapult ex: the attacker falls Asleep.
    let game = attack(jet(), 0, holding(rocket_mewtwo(), hypnotizer()));
    assert_eq!(
        asleep(&game),
        vec![(0, Some(dragapult()), Special::Asleep as i16)]
    );
    // Also when the holder is Knocked Out (Mewtwo ex with 270 damage already).
    let mut weak = holding(rocket_mewtwo(), hypnotizer());
    weak.damage = 270;
    let game = attack(jet(), 0, weak);
    assert_eq!(logged(&game, EventKind::KnockOut).len(), 1);
    assert_eq!(asleep(&game).len(), 1);
    // Not a Team Rocket's Pokémon: nothing.
    let game = attack(jet(), 0, holding(charmander(), hypnotizer()));
    assert!(asleep(&game).is_empty());
    // Jamming Tower turns the Tool off.
    let mut s = setup(jet(), holding(rocket_mewtwo(), hypnotizer()));
    s.stadium = Some((jamming_tower(), 1));
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(0)).unwrap();
    assert!(asleep(&game).is_empty());
}

#[test]
fn damage_reaction_abilities_scale_with_energy() {
    // Orthworm ex SCR 110: 2 per Metal Energy; Chesnaught CRI 7: 3 per Grass Energy (Active only).
    let orthworm = print("SCR", "110");
    let chesnaught = print("CRI", "7");
    // 3 Metal Energy and a Water: 6 counters; the Water does not count.
    let defender = with_energy(orthworm, &[Metal, Metal, Metal, Water]);
    let game = attack(claws(), 0, defender);
    assert_eq!(counters(&game), vec![(0, Some(charmander()), 60)]);
    // Chesnaught: 3 counters for each of 2 Grass Energy.
    let defender = with_energy(chesnaught, &[Grass, Grass, Fire]);
    let game = attack(claws(), 0, defender);
    assert_eq!(counters(&game), vec![(0, Some(charmander()), 60)]);
    // No matching Energy: nothing is put.
    let game = attack(claws(), 0, with_energy(chesnaught, &[Fire]));
    assert!(counters(&game).is_empty());
    let game = attack(claws(), 0, with_energy(orthworm, &[Water]));
    assert!(counters(&game).is_empty());
    // One Energy: 2 and 3 counters.
    let game = attack(claws(), 0, with_energy(orthworm, &[Metal]));
    assert_eq!(counters(&game), vec![(0, Some(charmander()), 20)]);
    let game = attack(claws(), 0, with_energy(chesnaught, &[Grass]));
    assert_eq!(counters(&game), vec![(0, Some(charmander()), 30)]);
}

#[test]
fn pummeling_payback_answers_on_the_bench_too() {
    // Fezandipiti ex's Cruel Arrow (100) hits their Benched Orthworm ex SCR 110 with 2 Metal
    // Energy: 2 counters for each on Fezandipiti ex.
    let mut s = setup(
        with_energy(fezandipiti(), &[Water; 3]),
        InPlay::new(charmander(), 0),
    );
    s.players[1].bench = vec![with_energy(print("SCR", "110"), &[Metal, Metal])];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(0)).unwrap();
    game.step(&theirs(Slot::Bench(0))).unwrap();
    assert_eq!(counters(&game), vec![(0, Some(fezandipiti()), 40)]);

    // Bayleef MEG 9's Push Down (50) Knocks Out their Active Orthworm ex, then switches it out:
    // Pummeling Payback still counts its own 2 Metal Energy on the Bench.
    let bayleef = print("MEG", "9");
    let mut worm = with_energy(print("SCR", "110"), &[Metal, Metal]);
    worm.damage = pkm_engine::max_hp(&State::default(), &worm) - 40;
    let mut s = setup(with_energy(bayleef, &[Grass, Water]), worm);
    s.players[1].bench = vec![InPlay::new(froakie(), 0)];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(0)).unwrap();
    game.step(&mine(Slot::Bench(0))).unwrap();
    assert_eq!(counters(&game), vec![(0, Some(bayleef), 40)]);
}

/// Team Rocket's Koffing DRI 125 (70 HP): Smog Signals.
fn tr_koffing() -> CardId {
    print("DRI", "125")
}

/// Koffing JTG 91 (Basic, 60 HP): "Koffing" in its name too.
fn koffing() -> CardId {
    print("JTG", "91")
}

#[test]
fn smog_signals_searches_koffing_onto_the_bench_when_damaged_in_the_active_spot() {
    let weezing = print("DRI", "126");
    // Their deck: 2 Koffing printings, a Team Rocket's Koffing, a Weezing (no "Koffing" in its name).
    let deck = || {
        vec![
            water(),
            weezing,
            tr_koffing(),
            koffing(),
            koffing(),
            water(),
        ]
    };
    let hit = |defender: InPlay, bench: usize, deck: Vec<CardId>| {
        let mut s = setup(claws(), defender);
        s.players[1].bench = vec![InPlay::new(froakie(), 0); bench];
        s.players[1].deck = deck;
        let mut game = Game::from_state(s, 1);
        game.step(&Action::Attack(0)).unwrap();
        game
    };
    let koffing_mon = || InPlay::new(tr_koffing(), 0);

    // Fire Claws 30: up to 2 Pokémon with "Koffing" in the name, chosen one by one.
    let mut game = hit(koffing_mon(), 0, deck());
    assert_eq!(
        options(&game),
        (sorted(vec![tr_koffing(), koffing()]), true)
    );
    game.step(&Action::ChooseCard(koffing())).unwrap();
    game.step(&Action::ChooseCard(tr_koffing())).unwrap();
    assert!(in_main(&game));
    let me = &game.state.players[1];
    let benched: Vec<CardId> = me.bench.iter().map(|m| m.top_card()).collect();
    assert_eq!(benched, vec![koffing(), tr_koffing()]);
    // 6 cards, 2 found, 1 drawn for their turn.
    assert_eq!(me.deck.len(), 3);
    assert_eq!(logged(&game, EventKind::Shuffle).len(), 1);
    assert_eq!(game.state.players[1].active.as_ref().unwrap().damage, 30);

    // Stopping early is fine ("up to 2").
    let mut game = hit(koffing_mon(), 0, deck());
    game.step(&Action::Done).unwrap();
    assert!(in_main(&game));
    assert!(game.state.players[1].bench.is_empty());

    // The Bench limit holds: 4 Benched Pokémon leave room for 1.
    let mut game = hit(koffing_mon(), 4, deck());
    game.step(&Action::ChooseCard(koffing())).unwrap();
    assert!(in_main(&game));
    assert_eq!(game.state.players[1].bench.len(), 5);

    // Knocked Out by the attack, the Ability still answers (Eon Blade 200).
    let mut s = setup(blade(), koffing_mon());
    s.players[1].bench = vec![InPlay::new(froakie(), 0)];
    s.players[1].deck = deck();
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(0)).unwrap();
    game.step(&Action::ChooseCard(koffing())).unwrap();
    game.step(&Action::Done).unwrap();
    assert_eq!(game.state.players[1].bench.len(), 2);

    // Nothing to find: only `Done` is offered (the deck is hidden), and nothing is Benched.
    let mut game = hit(koffing_mon(), 0, vec![water(), weezing]);
    assert_eq!(game.legal_actions(), vec![Action::Done]);
    game.step(&Action::Done).unwrap();
    assert!(in_main(&game));
    assert!(game.state.players[1].bench.is_empty());
    // A Benched Koffing hit by Cruel Arrow does not search: only "in the Active Spot".
    let arrow = with_energy(fezandipiti(), &[Water; 3]);
    let mut s = setup(arrow, InPlay::new(froakie(), 0));
    // (With Hero's Cape's +100 HP it survives the 100 damage.)
    s.players[1].bench = vec![holding(tr_koffing(), print("TEF", "152"))];
    s.players[1].deck = deck();
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(0)).unwrap();
    game.step(&theirs(Slot::Bench(0))).unwrap();
    assert!(in_main(&game));
    assert_eq!(game.state.players[1].bench.len(), 1);
}

/// Wishiwashi 30C 22 (Basic Water, 30 HP): Counterattack Grouping. Wishiwashi ex DLR 29 has no such Ability.
fn wishiwashi() -> CardId {
    print("30C", "22")
}

fn wishiwashi_ex() -> CardId {
    print("DLR", "29")
}

#[test]
fn wishiwashi_puts_three_counters_on_the_attacking_pokemon() {
    // Charmander ASC 20 Fire Claws 30 for [F, C].
    let fire_claws = || with_energy(charmander(), &[Fire; 2]);
    let go = |active: CardId, bench: Vec<CardId>, mine: Vec<CardId>| {
        let mut s = setup(fire_claws(), InPlay::new(active, 0));
        s.players[1].bench = bench.into_iter().map(|c| InPlay::new(c, 0)).collect();
        s.players[0].bench = mine.into_iter().map(|c| InPlay::new(c, 0)).collect();
        let mut game = Game::from_state(s, 1);
        game.step(&Action::Attack(0)).unwrap();
        game
    };
    // Wishiwashi (30 HP) is Knocked Out by the 30 damage, and still hits back with 30.
    let game = go(wishiwashi(), vec![froakie()], vec![]);
    assert_eq!(logged(&game, EventKind::KnockOut).len(), 1);
    assert_eq!(counters(&game), vec![(0, Some(charmander()), 30)]);
    assert_eq!(game.state.players[0].active.as_ref().unwrap().damage, 30);
    // A Wishiwashi ex in the Active Spot counts as "Wishiwashi"; the Benched one holds the Ability.
    let game = go(wishiwashi_ex(), vec![wishiwashi()], vec![]);
    assert_eq!(counters(&game), vec![(0, Some(charmander()), 30)]);
    // One more per Wishiwashi that holds it.
    let game = go(wishiwashi(), vec![wishiwashi(), froakie()], vec![]);
    assert_eq!(counters(&game), vec![(0, Some(charmander()), 60)]);
    // Without a Wishiwashi in the Active Spot, or on the attacker's side only: nothing.
    let game = go(charmander(), vec![wishiwashi()], vec![]);
    assert!(counters(&game).is_empty());
    let game = go(charmander(), vec![], vec![wishiwashi()]);
    assert!(counters(&game).is_empty());
    // The ex has no such Ability of its own.
    let game = go(wishiwashi_ex(), vec![froakie()], vec![]);
    assert!(counters(&game).is_empty());
}
