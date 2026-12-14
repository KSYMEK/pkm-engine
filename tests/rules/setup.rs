//! Game setup: turn order, opening hands, bench placement and rejected decks.

use pkm_engine::PRIZE_COUNT;
use pkm_engine::actions::Action;
use pkm_engine::cards::card;
use pkm_engine::deck::Deck;
use pkm_engine::encode::encode_action;
use pkm_engine::game::Game;
use pkm_engine::state::{Decision, EventKind, Pending};
use pkm_engine::testing::{finish_setup, print};
use std::fs;

fn decks() -> (Deck, Deck) {
    let fire = fs::read_to_string("decks/vanilla-fire.txt").unwrap();
    let water = fs::read_to_string("decks/vanilla-water.txt").unwrap();
    (Deck::parse(&fire).unwrap(), Deck::parse(&water).unwrap())
}

#[test]
fn new_game_starts_with_turn_order_choice() {
    let (a, b) = decks();
    let game = Game::new(&a, &b, 1).unwrap();
    assert_eq!(game.state.turn, 0);
    assert_eq!(
        game.legal_actions(),
        vec![Action::GoFirst, Action::GoSecond]
    );
}

#[test]
fn going_second_makes_opponent_first() {
    let (a, b) = decks();
    let mut game = Game::new(&a, &b, 7).unwrap();
    let chooser = game.decision_player();
    game.step(&Action::GoSecond).unwrap();
    assert_eq!(game.state.first_player, 1 - chooser);
}

#[test]
fn setup_completes_into_turn_one() {
    let (a, b) = decks();
    for seed in 0..20 {
        let mut game = Game::new(&a, &b, seed).unwrap();
        finish_setup(&mut game);
        let s = &game.state;
        assert_eq!((s.turn, s.current), (1, s.first_player));
        for p in 0..2 {
            assert_eq!(s.players[p].prizes.len(), PRIZE_COUNT);
            assert!(s.players[p].active.is_some());
            assert_eq!(s.cards_of(p).len(), 60);
        }
    }
}

/// A mulligan difference larger than the deck: the bonus draw offers at most the deck's cards,
/// so every option fits the action layout (ChooseNumber 0..=60).
#[test]
fn huge_mulligan_difference_offers_at_most_the_deck() {
    let (fire, water) = decks();
    let mut game = Game::new(&fire, &water, 3).unwrap();
    let chooser = game.decision_player();
    game.state.players[chooser].mulligans = 70;
    game.step(&Action::GoFirst).unwrap();
    let bonus = 1 - chooser;
    let deck = game.state.players[bonus].deck.len() as u8;
    assert!(matches!(
        game.state.pending.first(),
        Some(Pending {
            decision: Decision::MulliganDraw { max },
            ..
        }) if *max == deck
    ));
    while game.decision_player() != bonus
        || !matches!(game.legal_actions()[0], Action::ChooseNumber(_))
    {
        let first = game.legal_actions()[0].clone();
        game.step(&first).unwrap();
    }
    let options = game.legal_actions();
    assert_eq!(options.last(), Some(&Action::ChooseNumber(deck)));
    for a in &options {
        encode_action(&game.state, a);
    }
}

#[test]
fn one_basic_deck_finishes_setup() {
    let one_basic = Deck::parse("1 Charmander ASC 20\n59 Basic Fire Energy SVE 2").unwrap();
    let (_, water) = decks();
    let mut saw_bonus = false;
    for seed in 0..20 {
        let mut game = Game::new(&one_basic, &water, seed).unwrap();
        game.step(&Action::GoFirst).unwrap();
        let m = [
            game.state.players[0].mulligans,
            game.state.players[1].mulligans,
        ];
        if let Some(Pending {
            player: 1,
            decision: Decision::MulliganDraw { max },
        }) = game.state.pending.first()
        {
            assert_eq!(*max, m[0] - m[1]);
            saw_bonus = true;
        }
        finish_setup(&mut game);
        assert_eq!(game.state.turn, 1);
        assert_eq!(
            game.state.players[0].active.as_ref().unwrap().top().name,
            "Charmander"
        );
    }
    assert!(saw_bonus);
}

#[test]
fn illegal_action_is_rejected_without_change() {
    let (a, b) = decks();
    let mut game = Game::new(&a, &b, 3).unwrap();
    let before = game.state.clone();
    assert!(game.step(&Action::EndTurn).is_err());
    assert_eq!(game.state, before);
}

#[test]
fn deck_with_a_problem_is_rejected() {
    // 5 copies of Ultra Ball.
    let bad = Deck::parse(&fs::read_to_string("tests/fixtures/bad-deck.txt").unwrap()).unwrap();
    let (a, _) = decks();
    let err = Game::new(&bad, &a, 0).unwrap_err();
    assert!(!err.problems[0].is_empty());
    assert!(err.problems[1].is_empty());
    assert!(err.to_string().starts_with("deck A:"));
}

#[test]
fn setup_bench_events_are_private() {
    let (a, b) = decks();
    let mut seen = 0;
    for seed in 0..20 {
        let mut game = Game::new(&a, &b, seed).unwrap();
        finish_setup(&mut game);
        for e in &game.state.events {
            if e.kind == EventKind::Bench {
                assert_eq!(e.private_to, Some(e.player));
                seen += 1;
            }
        }
    }
    assert!(seen > 0);
}

#[test]
fn cinderace_never_replaces_the_basic_for_the_mulligan() {
    let cinderace = print("MEG", "28");
    let deck =
        Deck::parse("1 Charmander ASC 20\n1 Cinderace MEG 28\n58 Basic Fire Energy SVE 2").unwrap();
    let (_, water) = decks();
    let mut saw_both = false;
    for seed in 0..60 {
        let mut game = Game::new(&deck, &water, seed).unwrap();
        game.step(&Action::GoFirst).unwrap();
        // After the mulligans every opening hand has a real Basic Pokémon.
        let hand = &game.state.players[0].hand;
        let basic = hand.iter().any(|&c| card(c).is_basic_pokemon());
        assert!(basic, "seed {seed}: opening hand without a Basic");
        saw_both |= hand.contains(&cinderace);
        // Every player's first decision offers Cinderace only when it is in hand.
        while game.state.turn == 0 {
            let acts = game.legal_actions();
            if game.decision_player() == 0
                && acts.contains(&Action::ChooseCard(cinderace))
                && !game.state.players[0].hand.contains(&cinderace)
            {
                panic!("Cinderace offered but not in hand");
            }
            game.step(&acts[0]).unwrap();
        }
    }
    assert!(saw_both);
}

/// Palafin ex is a Stage 1, so it is no Basic even without `setup::is_basic`'s
/// `may_enter_play`: this guards that a deck holding it plays and mulligans like any other.
#[test]
fn a_deck_with_palafin_ex_mulligans_to_a_real_basic() {
    let palafin_ex = print("TWM", "61");
    let deck = Deck::parse("1 Charmander ASC 20\n4 Palafin ex TWM 61\n55 Basic Fire Energy SVE 2")
        .unwrap();
    let (_, water) = decks();
    let (mut saw_it, mut mulligans) = (false, 0);
    for seed in 0..30 {
        let mut game = Game::new(&deck, &water, seed).unwrap();
        game.step(&Action::GoFirst).unwrap();
        // A hand with Palafin ex but no Charmander is a mulligan: every opening hand has it.
        let me = &game.state.players[0];
        assert!(me.hand.contains(&print("ASC", "20")), "seed {seed}");
        saw_it |= me.hand.contains(&palafin_ex);
        mulligans += me.mulligans;
        while game.state.turn == 0 {
            let acts = game.legal_actions();
            assert!(
                !acts.contains(&Action::ChooseCard(palafin_ex)),
                "seed {seed}"
            );
            game.step(&acts[0]).unwrap();
        }
        let me = &game.state.players[0];
        assert_eq!(me.active.as_ref().unwrap().top_card(), print("ASC", "20"));
        assert!(me.bench.is_empty());
    }
    assert!(saw_it && mulligans > 0);
}
