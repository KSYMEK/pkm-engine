//! Festival Lead: with Festival Grounds in play, the Pokémon may attack twice in a turn.
//! The second attack is a second Main decision of the same turn offering only the attacks and
//! `EndTurn`; it is never offered when no attack is legal.

use pkm_engine::actions::Action;
use pkm_engine::cards::{CardId, EnergyType, card};
use pkm_engine::effects::MarkerKind;
use pkm_engine::game::Game;
use pkm_engine::state::{
    Decision, EventKind, GameResult, InPlay, Marker, Pending, Rotation, Slot, State,
};
use pkm_engine::testing::{coin_seed, energy, in_main, in_play, logged, print};

use crate::common::{charmander, froakie, hits, kangaskhan, mine, setup};

/// Stage 1 Grass, 80 HP, Festival Lead; Do the Wave [G]: 20 for each of my Benched Pokémon.
fn dipplin() -> CardId {
    print("TWM", "18")
}

/// Stage 1 Water, 110 HP, Festival Lead; Rapid Draw [C]: 60, draw 2 cards.
fn seaking() -> CardId {
    print("PRE", "21")
}

fn festival_grounds() -> CardId {
    print("TWM", "149")
}

fn grass() -> CardId {
    energy(EnergyType::Grass)
}

fn ignition() -> CardId {
    print("WHT", "86")
}

fn spiky() -> CardId {
    print("JTG", "159")
}

fn handheld_fan() -> CardId {
    print("TWM", "150")
}

/// Ancient Basic, Midnight Fluttering: my Active has no Abilities while it is their Active.
fn flutter_mane() -> CardId {
    print("TEF", "78")
}

/// Turn 3, player 0 attacks with `attacker` (2 Benched Froakie: Do the Wave does 40) against
/// `defender`; Festival Grounds is in play.
fn festival(attacker: InPlay, defender: InPlay) -> State {
    let mut s = setup(attacker, defender);
    s.players[0].bench = vec![InPlay::new(froakie(), 0), InPlay::new(froakie(), 0)];
    s.stadium = Some((festival_grounds(), 0));
    s
}

fn damaged(card: CardId, damage: u16, attached: &[CardId]) -> InPlay {
    let mut mon = in_play(card, attached);
    mon.damage = damage;
    mon
}

/// The turn passed: player 1's turn 4, they drew a card.
fn turn_passed(game: &Game) -> bool {
    let s = &game.state;
    (s.turn, s.current) == (4, 1) && logged(game, EventKind::Draw).last() == Some(&(1, None, 1))
}

#[test]
fn festival_lead_attacks_twice_under_festival_grounds() {
    let mut s = festival(in_play(dipplin(), &[grass()]), InPlay::new(kangaskhan(), 0));
    // A playable Basic: the second decision still offers only the attack and EndTurn.
    s.players[0].hand = vec![froakie()];
    let mut game = Game::from_state(s.clone(), 1);
    assert!(game.legal_actions().contains(&Action::PlayBasic(froakie())));
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(hits(&game, 1), vec![(Some(kangaskhan()), 40)]);
    assert_eq!((game.state.turn, game.decision_player()), (3, 0));
    assert!(in_main(&game));
    assert_eq!(
        game.legal_actions(),
        vec![Action::Attack(0), Action::EndTurn]
    );
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(
        hits(&game, 1),
        vec![(Some(kangaskhan()), 40), (Some(kangaskhan()), 40)]
    );
    assert!(turn_passed(&game));

    // No Festival Grounds: one attack, then the turn passes.
    s.stadium = None;
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(hits(&game, 1), vec![(Some(kangaskhan()), 40)]);
    assert!(turn_passed(&game));
}

#[test]
fn festival_lead_waits_for_the_new_active_after_a_knock_out() {
    // Their Active has 40 HP left; Froakie waits on their Bench. A Knocked Out Flutter Mane no
    // longer switches Festival Lead off: the second attack is decided after the promotion.
    for (defender, damage) in [(charmander(), 40), (flutter_mane(), 50)] {
        let mut s = festival(
            in_play(dipplin(), &[grass()]),
            damaged(defender, damage, &[]),
        );
        s.players[1].bench = vec![InPlay::new(froakie(), 0)];
        let mut game = Game::from_state(s, 1);
        game.step(&Action::Attack(0)).unwrap();
        // The Knock Out resolves first: I took my Prize card, THEY choose their new Active.
        assert_eq!(
            logged(&game, EventKind::KnockOut),
            vec![(1, Some(defender), 0)]
        );
        assert_eq!(game.state.players[0].prizes.len(), 5);
        assert_eq!(
            game.state.pending,
            vec![Pending {
                player: 1,
                decision: Decision::PromoteActive
            }]
        );
        assert_eq!(game.decision_player(), 1);
        assert_eq!(game.legal_actions(), vec![mine(Slot::Bench(0))]);
        game.step(&mine(Slot::Bench(0))).unwrap();
        // Then my second attack, on the new Active.
        assert_eq!((game.state.turn, game.decision_player()), (3, 0));
        assert!(in_main(&game));
        assert_eq!(
            game.legal_actions(),
            vec![Action::Attack(0), Action::EndTurn]
        );
        game.step(&Action::Attack(0)).unwrap();
        assert_eq!(hits(&game, 1).last(), Some(&(Some(froakie()), 40)));
        assert!(turn_passed(&game));
    }
}

#[test]
fn festival_lead_ends_without_a_second_chance() {
    // (a) Spiky Energy's 2 counters Knock Out my Dipplin (20 HP left): I promote, the turn passes.
    let s = festival(
        damaged(dipplin(), 60, &[grass()]),
        in_play(kangaskhan(), &[spiky()]),
    );
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(
        logged(&game, EventKind::KnockOut),
        vec![(0, Some(dipplin()), 0)]
    );
    assert_eq!(game.decision_player(), 0);
    assert_eq!(
        game.legal_actions(),
        vec![mine(Slot::Bench(0)), mine(Slot::Bench(1))]
    );
    game.step(&mine(Slot::Bench(0))).unwrap();
    assert!(turn_passed(&game));

    // (b) Their Active Flutter Mane: Festival Lead is off, one attack.
    let s = festival(
        in_play(dipplin(), &[grass()]),
        InPlay::new(flutter_mane(), 0),
    );
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(hits(&game, 1), vec![(Some(flutter_mane()), 40)]);
    assert!(turn_passed(&game));

    // (c) EndTurn in the second decision: one Pokémon Checkup (their Poisoned Active takes 10 once).
    let mut poisoned = InPlay::new(kangaskhan(), 0);
    poisoned.poisoned = true;
    let s = festival(in_play(dipplin(), &[grass()]), poisoned);
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(0)).unwrap();
    let their_damage = |game: &Game| game.state.players[1].active.as_ref().unwrap().damage;
    assert_eq!(their_damage(&game), 40);
    game.step(&Action::EndTurn).unwrap();
    assert_eq!(their_damage(&game), 50);
    assert!(turn_passed(&game));

    // (d) The first attack Knocks Out their last Pokémon, or takes my last Prize card: I win.
    let s = festival(
        in_play(dipplin(), &[grass()]),
        damaged(charmander(), 40, &[]),
    );
    let mut last_prize = s.clone();
    last_prize.players[0].prizes.truncate(1);
    last_prize.players[1].bench = vec![InPlay::new(froakie(), 0)];
    for s in [s, last_prize] {
        let mut game = Game::from_state(s, 1);
        game.step(&Action::Attack(0)).unwrap();
        assert_eq!(game.result(), Some(GameResult::Win(0)));
        assert!(game.state.pending.is_empty());
        assert!(game.legal_actions().is_empty());
    }

    // (e) Handheld Fan moves my only Energy to my Bench: no attack is legal, so no second
    // decision with only EndTurn; the turn passes once they placed the Energy.
    let mut fan = InPlay::new(kangaskhan(), 0);
    fan.tools = vec![handheld_fan()];
    let s = festival(in_play(dipplin(), &[grass()]), fan);
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(0)).unwrap();
    while game.state.turn == 3 {
        assert_eq!(game.decision_player(), 1, "only the Fan's choices are left");
        let first = game.legal_actions()[0].clone();
        game.step(&first).unwrap();
    }
    assert!(
        game.state.players[0]
            .active
            .as_ref()
            .unwrap()
            .energy
            .is_empty()
    );
    assert!(turn_passed(&game));
}

/// A first try a coin stopped (Sand Attack's marker, Confusion) is not an attack, but Festival
/// Lead still gives a second try, which flips again
/// (https://compendium.pokegym.net/ruling/2430/).
#[test]
fn festival_lead_tries_again_after_a_coin_stopped_attack() {
    let mut flip = in_play(dipplin(), &[grass()]);
    flip.markers.push(Marker {
        kind: MarkerKind::AttackFlip,
        turn: 3,
    });
    let s = festival(flip, InPlay::new(kangaskhan(), 0));
    // Tails, then heads.
    let seed = (0..256)
        .find(|&seed| {
            let mut game = Game::from_state(s.clone(), seed);
            game.step(&Action::Attack(0)).unwrap();
            let coins = logged(&game, EventKind::CoinFlip);
            game.state.turn == 3
                && coins == [(0, None, 0)]
                && game.step(&Action::Attack(0)).is_ok()
                && logged(&game, EventKind::CoinFlip)[1..] == [(0, None, 1)]
        })
        .expect("a seed flips tails, then heads");
    let mut game = Game::from_state(s, seed);
    game.step(&Action::Attack(0)).unwrap();
    assert!(hits(&game, 1).is_empty());
    assert_eq!(
        game.legal_actions(),
        vec![Action::Attack(0), Action::EndTurn]
    );
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(logged(&game, EventKind::CoinFlip).len(), 2);
    assert_eq!(hits(&game, 1), vec![(Some(kangaskhan()), 40)]);
    assert!(turn_passed(&game));

    // Confusion tails: 3 damage counters, then a second try (Festival Grounds cured it after
    // the first one, so no coin this time).
    let mut confused = in_play(dipplin(), &[grass()]);
    confused.rotation = Some(Rotation::Confused);
    let s = festival(confused, InPlay::new(kangaskhan(), 0));
    let seed = coin_seed(&s, &Action::Attack(0), false);
    let mut game = Game::from_state(s, seed);
    game.step(&Action::Attack(0)).unwrap();
    assert!(hits(&game, 1).is_empty());
    assert_eq!(
        game.legal_actions(),
        vec![Action::Attack(0), Action::EndTurn]
    );
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(hits(&game, 1), vec![(Some(kangaskhan()), 40)]);
    assert!(turn_passed(&game));
}

#[test]
fn festival_lead_and_ignition_end_the_turn_once() {
    // Seaking (Stage 1) with Ignition Energy (3 units) uses Rapid Draw twice.
    let s = festival(
        in_play(seaking(), &[ignition()]),
        InPlay::new(kangaskhan(), 0),
    );
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(0)).unwrap();
    let seaking_energy = |game: &Game| {
        game.state.players[0]
            .active
            .as_ref()
            .unwrap()
            .energy
            .clone()
    };
    let ignition_discards = |game: &Game| {
        logged(game, EventKind::Discard)
            .into_iter()
            .filter(|&e| e == (0, Some(ignition()), 0))
            .count()
    };
    // Still attached between the two attacks.
    assert_eq!(seaking_energy(&game), vec![ignition()]);
    assert_eq!(ignition_discards(&game), 0);
    assert_eq!(
        game.legal_actions(),
        vec![Action::Attack(0), Action::EndTurn]
    );
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(hits(&game, 1).len(), 2);
    assert_eq!(game.state.players[0].hand.len(), 4);
    // One discard at the end of the turn.
    assert_eq!(ignition_discards(&game), 1);
    assert_eq!(game.state.players[0].discard, vec![ignition()]);
    assert!(seaking_energy(&game).is_empty());
    assert!(turn_passed(&game));
}

#[test]
fn boomerang_energy_pays_both_festival_lead_attacks() {
    // Rapid Draw costs [C]: Boomerang Energy (Colorless) pays it twice and stays attached; no
    // discard puts it in the `reattach` list between the attacks.
    let boomerang = print("TWM", "166");
    let s = festival(
        in_play(seaking(), &[boomerang]),
        InPlay::new(kangaskhan(), 0),
    );
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(0)).unwrap();
    assert!(game.state.reattach.is_empty());
    assert_eq!(
        game.legal_actions(),
        vec![Action::Attack(0), Action::EndTurn]
    );
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(
        game.state.players[0].active.as_ref().unwrap().energy,
        vec![boomerang]
    );
    assert!(turn_passed(&game));
}

#[test]
fn nitro_fire_energy_does_not_pay_a_grass_festival_lead_attack() {
    // Nitro Fire provides Fire only on a Fire Pokémon, so Dipplin cannot pay Do the Wave with it,
    // and no second decision is offered after an attack it never made.
    let nitro = print("CRI", "86");
    let s = festival(in_play(dipplin(), &[nitro]), InPlay::new(kangaskhan(), 0));
    let game = Game::from_state(s, 1);
    assert!(!game.legal_actions().contains(&Action::Attack(0)));
}

#[test]
fn a_next_turn_attack_lock_does_not_block_the_second_attack() {
    // No Festival Lead attack places a lock on itself, so the marker a "can't use this attack
    // during your next turn" attack would leave (turn + 2 = 5) is placed by hand. First prove the
    // marker semantics: the same marker for the current turn (3) DOES block the attack.
    let name = card(dipplin()).attacks[0].name.as_str();
    let with_marker = |turn: u16| {
        let mut s = festival(in_play(dipplin(), &[grass()]), InPlay::new(kangaskhan(), 0));
        s.players[0].active.as_mut().unwrap().markers.push(Marker {
            kind: MarkerKind::CantUseAttack(name),
            turn,
        });
        s
    };
    let blocked = Game::from_state(with_marker(3), 1);
    assert!(!blocked.legal_actions().contains(&Action::Attack(0)));

    let mut game = Game::from_state(with_marker(5), 1);
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(
        game.legal_actions(),
        vec![Action::Attack(0), Action::EndTurn]
    );
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(hits(&game, 1).len(), 2);
    // The lock survives the turn change, for my next turn.
    let active = game.state.players[0].active.as_ref().unwrap();
    assert!(active.markers.iter().any(|m| m.turn == 5));
}
