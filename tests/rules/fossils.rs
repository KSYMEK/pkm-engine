//! Antique fossils: Items played as Basic Pokémon (60 HP, no type), discarded from play at will.
//! Cover SCR 129, Skull PBL 73, Plume WHT 79, Armor PBL 72, Tirtouga SCR 37.

use crate::common::*;
use pkm_engine::actions::Action;
use pkm_engine::cards::CardId;
use pkm_engine::cards::EnergyType::{Fire, Psychic, Water};
use pkm_engine::game::Game;
use pkm_engine::max_hp;
use pkm_engine::state::{Decision, EventKind, GameResult, InPlay, Slot};
use pkm_engine::testing::{energy, logged, print};

fn cover() -> CardId {
    print("SCR", "129")
}
fn skull() -> CardId {
    print("PBL", "73")
}
fn plume() -> CardId {
    print("WHT", "79")
}
fn armor() -> CardId {
    print("PBL", "72")
}
fn tirtouga() -> CardId {
    print("SCR", "37")
}
fn munkidori() -> CardId {
    print("TWM", "95")
}

/// Cruel Arrow, ready to use.
fn arrow_mon() -> InPlay {
    with_energy(fezandipiti(), &[Water; 3])
}

/// Turn 3, player 0 to move with `hand`; both Actives are Charmander and Froakie.
fn main_phase(hand: Vec<CardId>) -> Game {
    let mut s = setup(InPlay::new(charmander(), 0), InPlay::new(froakie(), 0));
    s.players[0].hand = hand;
    Game::from_state(s, 1)
}

#[test]
fn fossil_plays_to_the_bench_as_a_basic() {
    let mut game = main_phase(vec![cover()]);
    let actions = game.legal_actions();
    assert!(actions.contains(&Action::PlayBasic(cover())));
    assert!(!actions.contains(&Action::PlayTrainer(cover())));
    game.step(&Action::PlayBasic(cover())).unwrap();
    assert_eq!(logged(&game, EventKind::Bench), vec![(0, Some(cover()), 0)]);
    assert!(logged(&game, EventKind::PlayTrainer).is_empty());
    assert!(game.state.players[0].hand.is_empty());
    let mon = &game.state.players[0].bench[0];
    assert_eq!(mon.top_card(), cover());
    assert_eq!(max_hp(&game.state, mon), 60);

    // Itchy Pollen: it is an Item, so it cannot be played; a Basic still can.
    let mut game = main_phase(vec![cover(), froakie()]);
    game.state.item_lock_turn[0] = game.state.turn;
    let actions = game.legal_actions();
    assert!(!actions.contains(&Action::PlayBasic(cover())));
    assert!(actions.contains(&Action::PlayBasic(froakie())));

    // A full Bench has no room.
    let mut game = main_phase(vec![cover()]);
    game.state.players[0].bench = vec![InPlay::new(charmander(), 0); 5];
    assert!(!game.legal_actions().contains(&Action::PlayBasic(cover())));

    // Next turn Tirtouga evolves from it.
    let mut game = main_phase(vec![tirtouga()]);
    game.state.players[0].bench = vec![InPlay::new(cover(), 2)];
    let evolve = Action::Evolve {
        card: tirtouga(),
        target: Slot::Bench(0),
    };
    assert!(game.legal_actions().contains(&evolve));
    game.step(&evolve).unwrap();
    assert_eq!(
        game.state.players[0].bench[0].cards,
        vec![cover(), tirtouga()]
    );
}

#[test]
fn fossil_cannot_retreat_or_be_afflicted() {
    let mut s = setup(InPlay::new(charmander(), 0), InPlay::new(froakie(), 0));
    s.players[0].active = Some(with_energy(cover(), &[Water, Water]));
    s.players[0].bench = vec![InPlay::new(charmander(), 0)];
    let game = Game::from_state(s, 1);
    assert!(
        !game
            .legal_actions()
            .iter()
            .any(|a| matches!(a, Action::Retreat { .. }))
    );

    // Mind Bend (60) into a fossil with a Hero's Cape: no Confusion.
    let mut fossil = InPlay::new(cover(), 0);
    fossil.tools = vec![print("TEF", "152")];
    let attacker = with_energy(munkidori(), &[Psychic, Water]);
    let mut game = Game::from_state(setup(attacker, fossil), 1);
    game.step(&Action::Attack(0)).unwrap();
    assert!(logged(&game, EventKind::Condition).is_empty());
    let hurt = game.state.players[1].active.as_ref().unwrap();
    assert_eq!((hurt.damage, hurt.rotation), (60, None));
}

#[test]
fn fossil_can_be_discarded_from_play() {
    let discard = Action::UseAbility {
        slot: Slot::Bench(0),
        index: 1,
    };
    let mut game = main_phase(vec![]);
    let mut fossil = InPlay::new(cover(), 0);
    fossil.energy = vec![energy(Water)];
    game.state.players[0].bench = vec![fossil];
    assert!(game.legal_actions().contains(&discard));
    game.step(&discard).unwrap();
    assert_eq!(
        logged(&game, EventKind::Discard),
        vec![(0, Some(cover()), 0), (0, Some(energy(Water)), 0)]
    );
    assert!(logged(&game, EventKind::KnockOut).is_empty());
    assert!(logged(&game, EventKind::Ability).is_empty());
    assert!(game.state.players[0].bench.is_empty());
    assert_eq!(game.state.players[0].discard, vec![cover(), energy(Water)]);
    assert_eq!(game.state.players[1].prizes.len(), 6);
    assert!(game.state.result.is_none());

    // Active fossil with a Bench: I promote, nobody takes a Prize card.
    let mut s = setup(InPlay::new(cover(), 0), InPlay::new(froakie(), 0));
    s.players[0].bench = vec![InPlay::new(charmander(), 0)];
    let mut game = Game::from_state(s, 1);
    let active = Action::UseAbility {
        slot: Slot::Active,
        index: 1,
    };
    assert!(game.legal_actions().contains(&active));
    game.step(&active).unwrap();
    let pending = game.state.pending.last().unwrap();
    assert_eq!(
        (pending.player, pending.decision),
        (0, Decision::PromoteActive)
    );
    assert_eq!(game.state.players[1].prizes.len(), 6);

    // My only Pokémon: I lose.
    let s = setup(InPlay::new(cover(), 0), InPlay::new(froakie(), 0));
    let mut game = Game::from_state(s, 1);
    game.step(&active).unwrap();
    assert_eq!(game.state.result, Some(GameResult::Win(1)));

    // Not a fossil any more once evolved: no discard offered.
    let mut s = setup(InPlay::new(charmander(), 0), InPlay::new(froakie(), 0));
    let mut evolved = InPlay::new(cover(), 0);
    evolved.cards.push(tirtouga());
    s.players[0].bench = vec![evolved];
    assert!(!Game::from_state(s, 1).legal_actions().contains(&discard));
}

#[test]
fn fossil_abilities_protect() {
    // Plume (prints 0 HP) on the Bench: 60 HP, no damage from Cruel Arrow.
    let mut s = setup(arrow_mon(), InPlay::new(froakie(), 0));
    s.players[1].bench = vec![InPlay::new(plume(), 0)];
    assert_eq!(max_hp(&s, &s.players[1].bench[0]), 60);
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(0)).unwrap();
    game.step(&theirs(Slot::Bench(0))).unwrap();
    assert!(hits(&game, 1).is_empty());
    // Active, it takes the damage.
    let mut s = setup(arrow_mon(), InPlay::new(plume(), 0));
    s.players[1].bench = vec![InPlay::new(charmander(), 0)];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(0)).unwrap();
    game.step(&theirs(Slot::Active)).unwrap();
    assert_eq!(hits(&game, 1), vec![(Some(plume()), 100)]);

    // Armor as the Active: their Benched Charmander takes 10 less (100 → 90).
    let mut s = setup(arrow_mon(), InPlay::new(armor(), 0));
    s.players[1].bench = vec![InPlay::new(charmander(), 0)];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(0)).unwrap();
    game.step(&theirs(Slot::Bench(0))).unwrap();
    assert_eq!(hits(&game, 1), vec![(Some(charmander()), 90)]);
    // Armor on the Bench protects nobody.
    let mut s = setup(arrow_mon(), InPlay::new(froakie(), 0));
    s.players[1].bench = vec![InPlay::new(charmander(), 0), InPlay::new(armor(), 0)];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(0)).unwrap();
    game.step(&theirs(Slot::Bench(0))).unwrap();
    assert_eq!(hits(&game, 1), vec![(Some(charmander()), 100)]);

    // Skull as the Active: Spiny Skull puts 3 damage counters on the attacker.
    let mut s = setup(
        with_energy(charmander(), &[Fire, Fire]),
        InPlay::new(skull(), 0),
    );
    s.players[1].bench = vec![InPlay::new(charmander(), 0)];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(game.state.players[0].active.as_ref().unwrap().damage, 30);
}

/// Glass Trumpet: attaches to up to 2 Benched Colorless Pokémon; a fossil in play is Colorless.
#[test]
fn a_fossil_in_play_is_a_colorless_pokemon() {
    let trumpet = print("SCR", "135");
    let tera = |bench: InPlay| {
        let mut s = setup(InPlay::new(dragapult(), 0), InPlay::new(froakie(), 0));
        s.players[0].hand = vec![trumpet];
        s.players[0].discard = vec![energy(Water)];
        s.players[0].bench = vec![bench];
        Game::from_state(s, 1)
    };
    let can_play = |game: &Game| game.legal_actions().contains(&Action::PlayTrainer(trumpet));
    assert!(can_play(&tera(InPlay::new(cover(), 0))));
    assert!(!can_play(&tera(InPlay::new(charmander(), 0))));
}

/// Team Rocket's Watchtower: a fossil in play is Colorless, so Antique Armor Fossil has no
/// Ability under it (their Benched Charmander takes the full 100).
#[test]
fn watchtower_turns_off_fossil_abilities() {
    let hit = |stadium: Option<(CardId, usize)>| {
        let mut s = setup(arrow_mon(), InPlay::new(armor(), 0));
        s.players[1].bench = vec![InPlay::new(charmander(), 0)];
        s.stadium = stadium;
        let mut game = Game::from_state(s, 1);
        game.step(&Action::Attack(0)).unwrap();
        game.step(&theirs(Slot::Bench(0))).unwrap();
        hits(&game, 1)
    };
    assert_eq!(hit(None), vec![(Some(charmander()), 90)]);
    let watchtower = print("DRI", "180");
    assert_eq!(hit(Some((watchtower, 0))), vec![(Some(charmander()), 100)]);
}

#[test]
fn fossil_quarry_puts_fossils_on_the_bench_as_basics() {
    let mut s = setup(InPlay::new(charmander(), 0), InPlay::new(froakie(), 0));
    s.stadium = Some((print("PBL", "76"), 1));
    s.players[0].deck = vec![cover(), skull(), plume()];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::UseStadium).unwrap();
    game.step(&Action::ChooseCard(cover())).unwrap();
    game.step(&Action::ChooseCard(skull())).unwrap();
    let bench = &game.state.players[0].bench;
    assert_eq!(bench.len(), 2);
    assert_eq!(max_hp(&game.state, &bench[1]), 60);
    assert_eq!(logged(&game, EventKind::Bench).len(), 2);
}

/// Antique Root Fossil SCR 130: Primal Root.
fn root() -> CardId {
    print("SCR", "130")
}

#[test]
fn root_fossil_makes_opponent_basic_attacks_cost_more() {
    // Player 0 attacks with `attacker`; player 1 has `active` and `bench`.
    let can_attack = |attacker: InPlay, active: InPlay, bench: Vec<InPlay>| {
        let mut s = setup(attacker, active);
        s.players[1].bench = bench;
        Game::from_state(s, 1)
            .legal_actions()
            .contains(&Action::Attack(0))
    };
    let fossil = || InPlay::new(root(), 0);
    let froakie_mon = || InPlay::new(froakie(), 0);
    // Fire Claws costs 2 Energy: with the fossil Active it costs a Colorless more.
    assert!(can_attack(
        with_energy(charmander(), &[Fire; 2]),
        froakie_mon(),
        vec![]
    ));
    assert!(!can_attack(
        with_energy(charmander(), &[Fire; 2]),
        fossil(),
        vec![]
    ));
    assert!(can_attack(
        with_energy(charmander(), &[Fire; 3]),
        fossil(),
        vec![]
    ));
    // On the Bench it does nothing.
    assert!(can_attack(
        with_energy(charmander(), &[Fire; 2]),
        froakie_mon(),
        vec![fossil()]
    ));
    // An Evolution (Dragapult ex) is not a Basic Pokémon: no extra cost.
    assert!(can_attack(
        with_energy(dragapult(), &[Water]),
        fossil(),
        vec![]
    ));
    // Its Ability off (Watchtower: Colorless Pokémon have no Abilities): no extra cost.
    let mut s = setup(with_energy(charmander(), &[Fire; 2]), fossil());
    s.stadium = Some((print("DRI", "180"), 1));
    assert!(
        Game::from_state(s, 1)
            .legal_actions()
            .contains(&Action::Attack(0))
    );
}
