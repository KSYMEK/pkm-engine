//! The replay API: forced coins and random picks, imposed hidden zones and a recorded opening.

use crate::common::*;
use pkm_engine::PRIZE_COUNT;
use pkm_engine::actions::Action;
use pkm_engine::cards::EnergyType::{Fire, Psychic, Water};
use pkm_engine::cards::{CardId, card};
use pkm_engine::deck::Deck;
use pkm_engine::game::Game;
use pkm_engine::state::{Decision, EventKind, InPlay, Pending, State};
use pkm_engine::testing::{energy, finish_setup, logged, print};
use std::fs;

fn decks() -> (Deck, Deck) {
    let fire = fs::read_to_string("decks/vanilla-fire.txt").unwrap();
    let water = fs::read_to_string("decks/vanilla-water.txt").unwrap();
    (Deck::parse(&fire).unwrap(), Deck::parse(&water).unwrap())
}

/// Azumarill TEF 65 (Play Rough: 30, 30 more on heads) with Energy against Mega Kangaskhan ex.
fn azumarill_duel() -> State {
    setup(
        with_energy(print("TEF", "65"), &[Psychic]),
        InPlay::new(kangaskhan(), 0),
    )
}

/// Shroomish TEF 6 Double Headbutt: 2 coins, 10 damage for each heads.
fn shroomish_duel() -> State {
    setup(
        with_energy(print("TEF", "6"), &[Water]),
        InPlay::new(kangaskhan(), 0),
    )
}

fn flips(game: &Game) -> Vec<i16> {
    logged(game, EventKind::CoinFlip)
        .into_iter()
        .map(|f| f.2)
        .collect()
}

fn damage_dealt(game: &Game) -> Option<i16> {
    logged(game, EventKind::Damage)
        .into_iter()
        .find(|d| d.0 == 1)
        .map(|d| d.2)
}

#[test]
fn forced_coins_decide_the_flip_for_any_seed() {
    for seed in 0..12 {
        for (result, damage) in [(true, 60), (false, 30)] {
            let mut game = Game::from_state(azumarill_duel(), seed);
            game.force_coins(&[result]);
            game.step(&Action::Attack(0)).unwrap();
            assert_eq!(flips(&game), vec![result as i16]);
            assert_eq!(damage_dealt(&game), Some(damage));
        }
    }
}

#[test]
fn flips_are_seeded_again_after_the_forced_coins() {
    for seed in 0..12 {
        let mut plain = Game::from_state(shroomish_duel(), seed);
        plain.step(&Action::Attack(0)).unwrap();
        let mut forced = Game::from_state(shroomish_duel(), seed);
        forced.force_coins(&[false]);
        forced.step(&Action::Attack(0)).unwrap();
        // The first coin was forced and drew nothing from the RNG: the second coin is the
        // first coin of the unforced game.
        assert_eq!(flips(&forced), vec![0, flips(&plain)[0]]);
    }
}

#[test]
fn empty_queues_play_exactly_like_a_twin_game() {
    let (a, b) = decks();
    for seed in 0..5 {
        let mut plain = Game::new(&a, &b, seed).unwrap();
        let mut twin = Game::new(&a, &b, seed).unwrap();
        twin.force_coins(&[]);
        twin.force_random_cards(&[]);
        let mut step = 0;
        while !plain.is_over() && step < 400 {
            let actions = plain.legal_actions();
            assert_eq!(actions, twin.legal_actions());
            let action = actions[(step * 7) % actions.len()].clone();
            plain.step(&action).unwrap();
            twin.step(&action).unwrap();
            assert_eq!(plain.state, twin.state);
            step += 1;
        }
    }
}

#[test]
fn forced_random_pick_takes_the_chosen_card() {
    // Mienfoo SCR 83 Knock Off: discards a random card of their hand.
    let (fire, ultra) = (energy(Fire), print("MEG", "131"));
    for seed in 0..12 {
        let mut s = setup(
            with_energy(print("SCR", "83"), &[card(print("SCR", "83")).types[0]; 3]),
            InPlay::new(kangaskhan(), 0),
        );
        s.players[1].hand = vec![water(), fire, ultra];
        let mut game = Game::from_state(s.clone(), seed);
        game.force_random_cards(&[ultra]);
        game.step(&Action::Attack(0)).unwrap();
        assert_eq!(game.state.players[1].discard, vec![ultra]);
        // A card that is not in the hand falls back to the seeded pick.
        let mut plain = Game::from_state(s.clone(), seed);
        plain.step(&Action::Attack(0)).unwrap();
        let mut fallback = Game::from_state(s, seed);
        fallback.force_random_cards(&[print("TEF", "126")]);
        fallback.step(&Action::Attack(0)).unwrap();
        assert_eq!(fallback.state, plain.state);
    }
}

#[test]
fn forced_random_pick_turns_up_the_chosen_prize() {
    // Cresselia SFA 21 Crescent Purge: Yes turns 1 of my face-down Prize cards face up (Fezandipiti
    // is face up already).
    let mut s = setup(
        with_energy(print("SFA", "21"), &[Psychic; 3]),
        InPlay::new(kangaskhan(), 0),
    );
    s.players[0].prizes = vec![froakie(), latias(), fezandipiti()];
    s.players[0].prizes_up = 1;
    for seed in 0..12 {
        let purge = |forced: &[CardId]| {
            let mut game = Game::from_state(s.clone(), seed);
            game.force_random_cards(forced);
            game.step(&Action::Attack(1)).unwrap();
            game.step(&Action::Yes).unwrap();
            game
        };
        for c in [froakie(), latias()] {
            let game = purge(&[c]);
            assert_eq!(game.state.players[0].face_up_prizes(), [c, fezandipiti()]);
        }
        // A face-up card, or one that is not a Prize card, falls back to the seeded pick.
        let plain = purge(&[]);
        assert_eq!(purge(&[fezandipiti()]).state, plain.state);
        assert_eq!(purge(&[water()]).state, plain.state);
    }
}

#[test]
fn set_hidden_orders_the_deck_and_moves_cards_between_zones() {
    let (fire, ultra) = (energy(Fire), print("MEG", "131"));
    let mut s = azumarill_duel();
    s.players[1].hand = vec![water(), water()];
    s.players[1].deck = vec![water(), water(), fire];
    s.players[1].prizes = vec![ultra];
    s.players[1].known_top = 3;
    let mut game = Game::from_state(s, 1);
    // Fire to the top, a hand card into the deck, the prize into the hand.
    game.set_hidden(1, &[water(), ultra], &[water()], &[fire, water(), water()])
        .unwrap();
    assert_eq!(
        game.hidden(1),
        (
            vec![water(), ultra],
            vec![water()],
            vec![fire, water(), water()]
        )
    );
    assert_eq!(game.state.players[1].known_top, 3);
    // Player 1 draws the chosen card when their turn begins.
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(game.state.players[1].hand.last(), Some(&fire));
}

#[test]
fn set_hidden_clamps_known_top_to_the_new_deck() {
    let mut s = azumarill_duel();
    s.players[0].deck = vec![water(); 5];
    s.players[0].known_top = 5;
    let mut game = Game::from_state(s, 1);
    game.set_hidden(0, &[water(); 4], &[water(); 6], &[water()])
        .unwrap();
    assert_eq!(game.state.players[0].known_top, 1);
}

#[test]
fn set_hidden_rejects_foreign_cards_and_wrong_counts() {
    let ultra = print("MEG", "131");
    let mut s = azumarill_duel();
    s.players[0].hand = vec![water()];
    s.players[0].deck = vec![water(); 2];
    let mut game = Game::from_state(s, 1);
    let before = game.state.clone();
    let err = game
        .set_hidden(0, &[ultra], &[], &[water(), water()])
        .unwrap_err();
    assert!(err.contains(&card(ultra).name) && err.contains("Water"));
    assert!(game.set_hidden(0, &[water()], &[], &[water()]).is_err());
    assert!(game.set_hidden(0, &[water(); 4], &[], &[water()]).is_err());
    assert!(game.set_hidden(2, &[], &[], &[]).is_err());
    assert_eq!(game.state, before);
}

/// The first Basic Pokémon of the deck and six more cards, top first.
fn opening_hand(game: &Game, player: usize) -> Vec<CardId> {
    let deck = game.hidden(player).2;
    let basic = deck
        .iter()
        .position(|&c| card(c).is_basic_pokemon())
        .unwrap();
    let mut hand = vec![deck[basic]];
    for (i, &c) in deck.iter().enumerate() {
        if hand.len() < 7 && i != basic {
            hand.push(c);
        }
    }
    hand
}

/// Puts `hand` on top of `player`'s deck, keeping the other cards in order.
fn put_on_top(game: &mut Game, player: usize, hand: &[CardId]) {
    let mut deck = hand.to_vec();
    let mut rest = game.hidden(player).2;
    for c in hand {
        let at = rest.iter().position(|x| x == c).unwrap();
        rest.remove(at);
    }
    deck.extend(rest);
    game.set_hidden(player, &[], &[], &deck).unwrap();
}

fn sorted_cards(mut cards: Vec<CardId>) -> Vec<CardId> {
    cards.sort();
    cards
}

#[test]
fn recorded_opening_is_dealt_with_mulligans_and_prizes() {
    let (a, b) = decks();
    let mut game = Game::new(&a, &b, 5).unwrap();
    let hands = [opening_hand(&game, 0), opening_hand(&game, 1)];
    game.set_toss_winner(1).unwrap();
    for (p, hand) in hands.iter().enumerate() {
        put_on_top(&mut game, p, hand);
    }
    game.set_mulligans(0, 2).unwrap();
    game.set_mulligans(1, 0).unwrap();
    assert_eq!(game.decision_player(), 1);
    game.step(&Action::GoSecond).unwrap();
    assert_eq!(game.state.first_player, 0);
    for (p, hand) in hands.iter().enumerate() {
        assert_eq!(&game.hidden(p).0, hand);
    }
    // The toss and the mulligans can no longer be changed.
    assert!(game.set_toss_winner(0).is_err());
    assert!(game.set_mulligans(0, 1).is_err());
    // Prizes imposed during setup: the last six cards of the deck.
    let mut imposed = [Vec::new(), Vec::new()];
    for (p, prizes) in imposed.iter_mut().enumerate() {
        let (hand, _, mut deck) = game.hidden(p);
        *prizes = deck.split_off(deck.len() - PRIZE_COUNT);
        game.set_hidden(p, &hand, prizes, &deck).unwrap();
    }
    // Player 0 took two more mulligans: player 1 may draw up to two cards, after both set up.
    while game.state.pending.len() > 1 {
        let action = game.legal_actions()[0].clone();
        game.step(&action).unwrap();
    }
    assert_eq!(
        game.state.pending,
        vec![Pending {
            player: 1,
            decision: Decision::MulliganDraw { max: 2 }
        }]
    );
    finish_setup(&mut game);
    for (p, prizes) in imposed.iter().enumerate() {
        assert_eq!(game.state.players[p].prizes.len(), PRIZE_COUNT);
        assert_eq!(
            sorted_cards(game.state.players[p].prizes.clone()),
            sorted_cards(prizes.clone())
        );
        assert_eq!(game.state.cards_of(p).len(), 60);
    }
}

#[test]
fn set_hidden_keeps_face_up_prizes() {
    let ultra = print("MEG", "131");
    let mut s = azumarill_duel();
    s.players[1].hand = vec![water()];
    s.players[1].prizes = vec![water(), ultra];
    s.players[1].prizes_up = 1;
    s.players[1].deck = vec![water(); 3];
    let mut game = Game::from_state(s, 1);
    let before = game.state.clone();
    // The face-up Ultra Ball must stay the last Prize card.
    assert!(
        game.set_hidden(1, &[ultra], &[water(), water()], &[water(); 3])
            .is_err()
    );
    assert!(
        game.set_hidden(1, &[water()], &[ultra, water()], &[water(); 3])
            .is_err()
    );
    assert!(
        game.set_hidden(1, &[water(), ultra], &[], &[water(); 4])
            .is_err()
    );
    assert_eq!(game.state, before);
    // Kept last, the other zones may change.
    game.set_hidden(1, &[], &[water(), water(), ultra], &[water(); 3])
        .unwrap();
    assert_eq!(game.state.players[1].face_up_prizes(), [ultra]);
    assert_eq!(game.state.players[1].prizes_up, 1);
    assert_eq!(game.state.players[1].prizes.len(), 3);
}
