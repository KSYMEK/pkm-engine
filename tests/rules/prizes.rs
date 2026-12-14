//! Face-up Prize cards: turning them up (Team Rocket's Bother-Bot, Crescent Purge), taking them,
//! and the effects that move or look at Prize cards.

use pkm_engine::actions::Action;
use pkm_engine::cards::CardId;
use pkm_engine::cards::EnergyType::{Psychic, Water};
use pkm_engine::effects::PromptKind;
use pkm_engine::game::Game;
use pkm_engine::observe::effect_prompt;
use pkm_engine::state::{EventKind, InPlay, State};
use pkm_engine::testing::{in_main, logged, print};

use crate::common::{
    can_play, charmander, dragapult, fezandipiti, froakie, hits, kangaskhan, latias, play_trainer,
    setup, sorted, trainer_base, water, with_energy,
};

fn bother_bot() -> CardId {
    print("DRI", "172")
}

/// Cresselia SFA 21: Crescent Purge (index 1, 80+) for [P, P, P].
fn cresselia() -> CardId {
    print("SFA", "21")
}

fn ultra_ball() -> CardId {
    print("MEG", "131")
}

/// Player 0 holds Team Rocket's Bother-Bot; player 1 has 3 different face-down Prize cards and
/// `hand`.
fn bother_bot_state(hand: Vec<CardId>) -> State {
    let mut s = trainer_base(3);
    s.players[0].hand = vec![bother_bot()];
    s.players[1].prizes = vec![froakie(), latias(), fezandipiti()];
    s.players[1].hand = hand;
    s
}

/// The Prize card Bother-Bot turned up (the one face-up card of player 1).
fn turned_up(game: &Game) -> CardId {
    let up = game.state.players[1].face_up_prizes();
    assert_eq!(up.len(), 1);
    up[0]
}

#[test]
fn bother_bot_turns_up_a_prize_and_may_switch_it_with_a_random_hand_card() {
    let h = dragapult();
    let mut game = Game::from_state(bother_bot_state(vec![h]), 1);
    play_trainer(&mut game, bother_bot());
    // The player of Bother-Bot decides: Yes / Done.
    assert_eq!(game.decision_player(), 0);
    assert_eq!(game.legal_actions(), vec![Action::Yes, Action::Done]);
    let prompt = effect_prompt(&game.state).unwrap();
    assert_eq!(prompt.kind as i32 + 1, 1);
    assert_eq!(prompt.kind, PromptKind::UseAbility);
    let p = turned_up(&game);
    assert!([froakie(), latias(), fezandipiti()].contains(&p));
    game.step(&Action::Yes).unwrap();
    let opp = &game.state.players[1];
    assert_eq!(opp.face_up_prizes(), [h]);
    assert_eq!(opp.prizes_up, 1);
    assert_eq!(opp.prizes.len(), 3);
    assert_eq!(opp.hand, vec![p]);
    let down: Vec<CardId> = [froakie(), latias(), fezandipiti()]
        .into_iter()
        .filter(|&c| c != p)
        .collect();
    assert_eq!(sorted(opp.prizes[..2].to_vec()), sorted(down));
    assert_eq!(
        logged(&game, EventKind::Reveal),
        vec![(1, Some(p), 0), (1, Some(h), 0)]
    );
    assert_eq!(logged(&game, EventKind::ToHand), vec![(1, Some(p), 0)]);
    assert!(in_main(&game));
    assert_eq!(game.state.players[0].discard, vec![bother_bot()]);
}

#[test]
fn bother_bot_done_keeps_the_prize_face_up_and_the_card_in_hand() {
    let h = dragapult();
    let mut game = Game::from_state(bother_bot_state(vec![h]), 1);
    play_trainer(&mut game, bother_bot());
    let p = turned_up(&game);
    game.step(&Action::Done).unwrap();
    let opp = &game.state.players[1];
    assert_eq!(opp.face_up_prizes(), [p]);
    assert_eq!(opp.prizes.len(), 3);
    assert_eq!(opp.hand, vec![h]);
    assert_eq!(
        logged(&game, EventKind::Reveal),
        vec![(1, Some(p), 0), (1, Some(h), 0)]
    );
    assert!(logged(&game, EventKind::ToHand).is_empty());
    assert!(in_main(&game));
}

#[test]
fn bother_bot_with_an_empty_opponent_hand_only_turns_up_a_prize() {
    let mut game = Game::from_state(bother_bot_state(Vec::new()), 1);
    play_trainer(&mut game, bother_bot());
    // Nothing to switch: no question.
    assert!(in_main(&game));
    let opp = &game.state.players[1];
    assert_eq!(opp.prizes_up, 1);
    assert_eq!(opp.prizes.len(), 3);
    assert!(opp.hand.is_empty());
    let p = turned_up(&game);
    assert_eq!(logged(&game, EventKind::Reveal), vec![(1, Some(p), 0)]);
    assert!(logged(&game, EventKind::ToHand).is_empty());
}

#[test]
fn bother_bot_with_a_prize_already_face_up_switches_the_new_one() {
    // Fezandipiti is already face up; Bother-Bot turns up another and switches it with the hand card.
    let h = dragapult();
    let mut s = bother_bot_state(vec![h]);
    s.players[1].prizes_up = 1;
    let mut game = Game::from_state(s, 1);
    play_trainer(&mut game, bother_bot());
    let up = game.state.players[1].face_up_prizes().to_vec();
    assert_eq!(up.len(), 2);
    let p = up[0];
    assert!([froakie(), latias()].contains(&p));
    assert_eq!(up[1], fezandipiti());
    game.step(&Action::Yes).unwrap();
    let opp = &game.state.players[1];
    assert_eq!(opp.face_up_prizes(), [h, fezandipiti()]);
    assert_eq!(opp.prizes_up, 2);
    assert_eq!(opp.hand, vec![p]);
}

/// Bother-Bot is played unless the opponent has neither a face-down Prize card nor a hand card;
/// with only one of them it looks at a card and switches nothing
/// (https://compendium.pokegym.net/ruling/2167/).
#[test]
fn bother_bot_needs_a_face_down_prize_or_a_hand_card() {
    let h = dragapult();
    let mut s = bother_bot_state(vec![h]);
    s.players[1].prizes_up = 3;
    let mut game = Game::from_state(s.clone(), 1);
    assert!(can_play(&game, bother_bot()));
    play_trainer(&mut game, bother_bot());
    // Only the hand card is revealed; no switch with an older face-up Prize card.
    assert!(in_main(&game));
    assert_eq!(logged(&game, EventKind::Reveal), vec![(1, Some(h), 0)]);
    let opp = &game.state.players[1];
    assert_eq!(opp.hand, vec![h]);
    assert_eq!((opp.prizes_up, opp.prizes.len()), (3, 3));

    s.players[1].hand.clear();
    assert!(!can_play(&Game::from_state(s.clone(), 1), bother_bot()));
    s.players[1].prizes_up = 2;
    assert!(can_play(&Game::from_state(s, 1), bother_bot()));
}

/// Cresselia with [P, P, P] against Mega Kangaskhan ex (no Weakness or Resistance to Psychic);
/// player 0 has 3 different Prize cards, `up` of them face up.
fn crescent_purge_state(up: u8) -> State {
    let mut s = setup(
        with_energy(cresselia(), &[Psychic; 3]),
        InPlay::new(kangaskhan(), 0),
    );
    s.players[0].prizes = vec![froakie(), latias(), fezandipiti()];
    s.players[0].prizes_up = up;
    s
}

#[test]
fn crescent_purge_turns_up_a_prize_for_eighty_more() {
    let mut game = Game::from_state(crescent_purge_state(0), 1);
    game.step(&Action::Attack(1)).unwrap();
    assert_eq!(game.legal_actions(), vec![Action::Yes, Action::Done]);
    assert_eq!(
        effect_prompt(&game.state).unwrap().kind,
        PromptKind::UseAbility
    );
    assert!(hits(&game, 1).is_empty());
    game.step(&Action::Yes).unwrap();
    assert_eq!(hits(&game, 1), vec![(Some(kangaskhan()), 160)]);
    let me = &game.state.players[0];
    assert_eq!(me.prizes_up, 1);
    assert_eq!(me.prizes.len(), 3);
    let p = me.face_up_prizes()[0];
    assert_eq!(logged(&game, EventKind::Reveal), vec![(0, Some(p), 0)]);
    assert_eq!(game.state.turn, 4);
    // Done: no Prize card turns up, the printed damage.
    let mut game = Game::from_state(crescent_purge_state(0), 1);
    game.step(&Action::Attack(1)).unwrap();
    game.step(&Action::Done).unwrap();
    assert_eq!(hits(&game, 1), vec![(Some(kangaskhan()), 80)]);
    assert_eq!(game.state.players[0].prizes_up, 0);
    assert!(logged(&game, EventKind::Reveal).is_empty());
}

#[test]
fn crescent_purge_with_a_prize_already_face_up_turns_up_another() {
    let mut game = Game::from_state(crescent_purge_state(1), 1);
    game.step(&Action::Attack(1)).unwrap();
    game.step(&Action::Yes).unwrap();
    assert_eq!(hits(&game, 1), vec![(Some(kangaskhan()), 160)]);
    let me = &game.state.players[0];
    assert_eq!(me.prizes_up, 2);
    let up = me.face_up_prizes();
    assert!([froakie(), latias()].contains(&up[0]));
    assert_eq!(up[1], fezandipiti());
    assert_eq!(logged(&game, EventKind::Reveal), vec![(0, Some(up[0]), 0)]);
}

#[test]
fn crescent_purge_does_not_ask_without_a_face_down_prize() {
    let mut game = Game::from_state(crescent_purge_state(3), 1);
    game.step(&Action::Attack(1)).unwrap();
    assert_eq!(game.state.turn, 4);
    assert_eq!(hits(&game, 1), vec![(Some(kangaskhan()), 80)]);
    assert_eq!(game.state.players[0].prizes_up, 3);
    assert!(logged(&game, EventKind::Reveal).is_empty());
}

#[test]
fn a_face_up_prize_card_is_taken_when_picked() {
    // Dragapult ex Jet Headbutt (70) Knocks Out a Froakie (60 HP) twice; I pick the face-up
    // Prize card first.
    let mut s = setup(
        with_energy(dragapult(), &[Water]),
        InPlay::new(froakie(), 0),
    );
    s.players[1].bench = vec![InPlay::new(froakie(), 0)];
    s.players[0].prizes = vec![water(), water(), ultra_ball()];
    s.players[0].prizes_up = 1;
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(0)).unwrap();
    game.step(&Action::ChooseCard(ultra_ball())).unwrap();
    let me = &game.state.players[0];
    assert!(me.hand.contains(&ultra_ball()));
    assert_eq!(me.prizes, vec![water(), water()]);
    assert_eq!(me.prizes_up, 0);
    // The face-up card comes from a public place: a ToHand, before the Prizes event.
    assert_eq!(
        logged(&game, EventKind::ToHand),
        vec![(0, Some(ultra_ball()), 0)]
    );
    assert_eq!(logged(&game, EventKind::Prizes), vec![(0, None, 1)]);
    let at = |kind: EventKind| game.state.events.iter().position(|e| e.kind == kind);
    assert!(at(EventKind::ToHand) < at(EventKind::Prizes));
    // Player 1 promotes and ends their turn; the second Knock Out takes a face-down card.
    let promote = game.legal_actions()[0].clone();
    game.step(&promote).unwrap();
    game.step(&Action::EndTurn).unwrap();
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(game.state.players[0].prizes, vec![water()]);
    assert_eq!(
        logged(&game, EventKind::ToHand),
        vec![(0, Some(ultra_ball()), 0)]
    );
    assert_eq!(
        logged(&game, EventKind::Prizes),
        vec![(0, None, 1), (0, None, 1)]
    );
}

#[test]
fn redeemable_ticket_turns_every_prize_face_down() {
    let ticket = print("JTG", "156");
    let mut s = trainer_base(3);
    s.players[0].hand = vec![ticket];
    s.players[0].prizes = vec![charmander(), froakie(), latias()];
    s.players[0].prizes_up = 2;
    let mut game = Game::from_state(s, 1);
    play_trainer(&mut game, ticket);
    assert!(in_main(&game));
    let me = &game.state.players[0];
    assert_eq!(me.prizes_up, 0);
    assert!(me.face_up_prizes().is_empty());
    assert_eq!(me.prizes.len(), 3);
    assert_eq!(me.deck.len(), 10);
}

#[test]
fn searching_eyes_looks_only_at_face_down_prizes() {
    // Team Rocket's Blipbug DRI 15 Searching Eyes: look at 1 of their face-down Prize cards.
    let blipbug = print("DRI", "15");
    let state = |up: u8| {
        let mut s = setup(with_energy(blipbug, &[Water]), InPlay::new(kangaskhan(), 0));
        s.players[1].prizes = vec![charmander(), froakie(), latias(), fezandipiti()];
        s.players[1].prizes_up = up;
        s
    };
    let mut game = Game::from_state(state(1), 1);
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(
        game.legal_actions(),
        (0..3).map(Action::ChooseNumber).collect::<Vec<_>>()
    );
    // Every Prize card face up: nothing to look at, no question.
    let mut game = Game::from_state(state(4), 1);
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(game.state.turn, 4);
}
