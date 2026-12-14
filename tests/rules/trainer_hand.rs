//! Trainers that work on the hand: Lillie's Determination, Judge, Unfair Stamp, Special Red Card, Eri,
//! Xerosic's Machinations, Hand Trimmer, Energy Swatter, Emma.

use pkm_engine::actions::Action;
use pkm_engine::cards::{CardId, EnergyType};
use pkm_engine::game::Game;
use pkm_engine::state::{EventKind, GameResult, InPlay};
use pkm_engine::testing::{coin_seed, energy, in_main, logged, print};

use crate::common::{
    can_play, charmander, froakie, play_trainer, sorted, trainer_base, trainer_options, water,
};

fn ultra_ball() -> CardId {
    print("MEG", "131")
}

fn poffin() -> CardId {
    print("TEF", "144")
}

fn lillie() -> CardId {
    print("MEG", "119")
}

fn judge() -> CardId {
    print("SVI", "176")
}

fn unfair_stamp() -> CardId {
    print("TWM", "165")
}

#[test]
fn supporter_once_per_turn_and_not_turn_one() {
    let mut s = trainer_base(1);
    s.players[0].hand = vec![judge()];
    assert!(!can_play(&Game::from_state(s, 1), judge()));

    // Turn 2 is the second player's first turn: allowed, but only once.
    let mut s = trainer_base(2);
    s.players[0].hand = vec![judge()];
    s.players[0].deck = vec![judge(); 10];
    let mut game = Game::from_state(s, 1);
    assert!(can_play(&game, judge()));
    game.step(&Action::PlayTrainer(judge())).unwrap();
    assert!(in_main(&game));
    assert_eq!(game.state.players[0].hand, vec![judge(); 4]);
    assert!(!can_play(&game, judge()));
}

#[test]
fn lillies_draws_eight_with_six_prizes() {
    for (prizes, drawn) in [(6, 8), (5, 6)] {
        let mut s = trainer_base(3);
        s.players[0].hand = vec![lillie(), charmander(), charmander()];
        s.players[0].prizes = vec![water(); prizes];
        let mut game = Game::from_state(s, 1);
        game.step(&Action::PlayTrainer(lillie())).unwrap();
        assert!(in_main(&game));
        let p = &game.state.players[0];
        assert_eq!(p.hand.len(), drawn);
        assert_eq!(p.deck.len(), 12 - drawn);
        assert_eq!(p.discard, vec![lillie()]);
    }
    // Nothing else in the hand: no card goes into the deck, so it is not shuffled (rulebook
    // update of February 2026); the cards are still drawn.
    let mut s = trainer_base(3);
    s.players[0].hand = vec![lillie()];
    s.players[0].prizes = vec![water(); 5];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::PlayTrainer(lillie())).unwrap();
    assert!(in_main(&game));
    assert_eq!(game.state.players[0].hand.len(), 6);
    assert!(logged(&game, EventKind::Shuffle).is_empty());
}

#[test]
fn judge_both_draw_four() {
    let mut s = trainer_base(3);
    s.players[0].hand = vec![judge(), charmander()];
    s.players[1].hand = vec![charmander(); 6];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::PlayTrainer(judge())).unwrap();
    assert!(in_main(&game));
    for (p, deck) in [(0, 7), (1, 12)] {
        assert_eq!(game.state.players[p].hand.len(), 4);
        assert_eq!(game.state.players[p].deck.len(), deck);
    }
    // Draws never show the cards.
    let draws: Vec<_> = game
        .state
        .events
        .iter()
        .filter(|e| e.kind == EventKind::Draw)
        .collect();
    assert_eq!(draws.len(), 2);
    assert!(draws.iter().all(|e| e.card.is_none() && e.value == 4));
}

#[test]
fn unfair_stamp_needs_ko_last_turn() {
    let mut s = trainer_base(3);
    s.players[0].hand = vec![unfair_stamp()];
    s.players[1].hand = vec![charmander(); 5];
    assert!(!can_play(&Game::from_state(s.clone(), 1), unfair_stamp()));
    // Only a KO of my own Pokémon counts.
    s.ko_last_turn = [false, true];
    assert!(!can_play(&Game::from_state(s.clone(), 1), unfair_stamp()));
    s.ko_last_turn = [true, false];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::PlayTrainer(unfair_stamp())).unwrap();
    assert!(in_main(&game));
    assert_eq!(game.state.players[0].hand.len(), 5);
    assert_eq!(game.state.players[1].hand.len(), 2);
}

fn special_red_card() -> CardId {
    print("CRI", "82")
}

#[test]
fn special_red_card_sends_the_opponents_hand_under_their_deck() {
    let old = vec![charmander(), froakie(), ultra_ball(), poffin(), judge()];
    let mut s = trainer_base(3);
    s.players[0].hand = vec![special_red_card()];
    s.players[1].hand = old.clone();
    s.players[1].prizes = vec![water(); 3];
    s.players[1].deck = vec![water(); 4];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::PlayTrainer(special_red_card())).unwrap();
    let opp = &game.state.players[1];
    assert_eq!(opp.hand, vec![water(); 3]);
    assert_eq!(opp.deck.len(), 6);
    assert_eq!(sorted(opp.deck[0..5].to_vec()), sorted(old));
    assert_eq!(logged(&game, EventKind::Draw), vec![(1, None, 3)]);
    assert!(in_main(&game));
}

#[test]
fn special_red_card_needs_three_or_fewer_opponent_prizes() {
    let mut s = trainer_base(3);
    s.players[0].hand = vec![special_red_card()];
    s.players[1].prizes = vec![water(); 4];
    let game = Game::from_state(s.clone(), 1);
    assert!(!can_play(&game, special_red_card()));
    // An empty hand: nothing goes under the deck, so nothing is drawn.
    s.players[1].prizes = vec![water(); 3];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::PlayTrainer(special_red_card())).unwrap();
    assert!(logged(&game, EventKind::Draw).is_empty());
    assert_eq!(game.state.players[1].deck.len(), 10);
}

fn eri() -> CardId {
    print("TEF", "146")
}

fn switch_item() -> CardId {
    print("SVI", "194")
}

fn fire() -> CardId {
    energy(EnergyType::Fire)
}

fn discards_of(game: &Game, player: u8) -> Vec<CardId> {
    logged(game, EventKind::Discard)
        .into_iter()
        .filter(|d| d.0 == player)
        .map(|d| d.1.unwrap())
        .collect()
}

#[test]
fn eri_discards_up_to_two_items() {
    let mut s = trainer_base(3);
    s.players[0].hand = vec![eri()];
    s.players[1].hand = vec![ultra_ball(), ultra_ball(), switch_item(), water()];
    let mut game = Game::from_state(s.clone(), 1);
    game.step(&Action::PlayTrainer(eri())).unwrap();
    // The whole hand is revealed to both players, sorted by id.
    let shown: Vec<_> = logged(&game, EventKind::Reveal);
    let want: Vec<_> = sorted(s.players[1].hand.clone())
        .into_iter()
        .map(|c| (1, Some(c), 0))
        .collect();
    assert_eq!(shown, want);
    assert_eq!(game.decision_player(), 0);
    // A Trainer's "up to" takes at least one (rulebook update of February 2026): no `Done` yet.
    let items = sorted(vec![switch_item(), ultra_ball()]);
    assert_eq!(trainer_options(&game), (items.clone(), false));
    game.step(&Action::ChooseCard(ultra_ball())).unwrap();
    // The second copy is still offered; the second pick ends the decision.
    assert_eq!(trainer_options(&game), (items.clone(), true));
    game.step(&Action::ChooseCard(ultra_ball())).unwrap();
    assert!(in_main(&game));
    assert_eq!(discards_of(&game, 1), vec![ultra_ball(), ultra_ball()]);
    assert_eq!(
        sorted(game.state.players[1].hand.clone()),
        sorted(vec![switch_item(), water()])
    );

    // `Done` ends it early.
    let mut game = Game::from_state(s.clone(), 1);
    game.step(&Action::PlayTrainer(eri())).unwrap();
    game.step(&Action::ChooseCard(switch_item())).unwrap();
    game.step(&Action::Done).unwrap();
    assert!(in_main(&game));
    assert_eq!(discards_of(&game, 1), vec![switch_item()]);

    // No Item in their hand: nothing to choose.
    s.players[1].hand = vec![water()];
    let mut game = Game::from_state(s.clone(), 1);
    game.step(&Action::PlayTrainer(eri())).unwrap();
    assert!(in_main(&game));
    // An empty hand: still playable, nothing revealed.
    s.players[1].hand.clear();
    let mut game = Game::from_state(s, 1);
    assert!(can_play(&game, eri()));
    game.step(&Action::PlayTrainer(eri())).unwrap();
    assert!(in_main(&game));
    assert!(logged(&game, EventKind::Reveal).is_empty());
}

#[test]
fn xerosic_discards_down_to_three() {
    let xerosic = print("SFA", "64");
    let mut s = trainer_base(3);
    s.players[0].hand = vec![xerosic];
    s.players[1].hand = vec![water(), fire(), ultra_ball(), water(), fire()];
    let mut game = Game::from_state(s.clone(), 1);
    game.step(&Action::PlayTrainer(xerosic)).unwrap();
    assert_eq!(game.decision_player(), 1);
    assert_eq!(
        trainer_options(&game),
        (sorted(vec![water(), fire(), ultra_ball()]), false)
    );
    game.step(&Action::ChooseCard(water())).unwrap();
    assert_eq!(game.decision_player(), 1);
    game.step(&Action::ChooseCard(ultra_ball())).unwrap();
    assert!(in_main(&game));
    assert_eq!(game.state.players[1].hand.len(), 3);
    assert_eq!(discards_of(&game, 1), vec![water(), ultra_ball()]);
    // 3 or fewer cards: no decision, and playable with any hand size.
    for n in [0, 3] {
        s.players[1].hand = vec![water(); n];
        let mut game = Game::from_state(s.clone(), 1);
        assert!(can_play(&game, xerosic));
        game.step(&Action::PlayTrainer(xerosic)).unwrap();
        assert!(in_main(&game));
        assert_eq!(game.state.players[1].hand.len(), n);
    }
}

#[test]
fn hand_trimmer_both_discard_to_five() {
    let trimmer = print("TEF", "150");
    let mut s = trainer_base(3);
    s.players[0].hand = [vec![trimmer], vec![water(); 7]].concat();
    s.players[1].hand = vec![fire(); 7];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::PlayTrainer(trimmer)).unwrap();
    // They discard first, then I do.
    for _ in 0..2 {
        assert_eq!(game.decision_player(), 1);
        game.step(&Action::ChooseCard(fire())).unwrap();
    }
    for _ in 0..2 {
        assert_eq!(game.decision_player(), 0);
        game.step(&Action::ChooseCard(water())).unwrap();
    }
    assert!(in_main(&game));
    assert_eq!(game.state.players[0].hand.len(), 5);
    assert_eq!(game.state.players[1].hand.len(), 5);
    assert_eq!(discards_of(&game, 1).len(), 2);
    assert_eq!(discards_of(&game, 0).len(), 2);
}

#[test]
fn energy_swatter_puts_an_energy_under_their_deck() {
    let swatter = print("POR", "73");
    let mut s = trainer_base(3);
    s.players[0].hand = vec![swatter];
    s.players[1].hand = vec![water(), fire(), ultra_ball()];
    let mut game = Game::from_state(s.clone(), 1);
    game.step(&Action::PlayTrainer(swatter)).unwrap();
    assert_eq!(
        trainer_options(&game),
        (sorted(vec![water(), fire()]), false)
    );
    game.step(&Action::ChooseCard(fire())).unwrap();
    assert!(in_main(&game));
    assert_eq!(game.state.players[1].deck.len(), 11);
    assert_eq!(game.state.players[1].deck[0], fire());
    assert_eq!(
        sorted(game.state.players[1].hand.clone()),
        sorted(vec![water(), ultra_ball()])
    );
    // No Energy card in their hand: nothing to choose.
    s.players[1].hand = vec![ultra_ball()];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::PlayTrainer(swatter)).unwrap();
    assert!(in_main(&game));
}

#[test]
fn emma_draws_per_pokemon_in_their_hand() {
    let emma = print("CRI", "77");
    let mut s = trainer_base(3);
    s.players[0].hand = vec![emma];
    s.players[1].hand = vec![charmander(), froakie(), water(), ultra_ball()];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::PlayTrainer(emma)).unwrap();
    assert!(in_main(&game));
    assert_eq!(logged(&game, EventKind::Reveal).len(), 4);
    assert_eq!(logged(&game, EventKind::Draw), vec![(0, None, 2)]);
    assert_eq!(game.state.players[0].hand.len(), 2);
    assert_eq!(game.state.players[1].hand.len(), 4);
}

// ---- "Choose 1" and the Crustle deck's Trainers ----

fn hassel() -> CardId {
    print("TWM", "151")
}

fn naveen() -> CardId {
    print("POR", "79")
}

#[test]
fn hassel_takes_three_of_top_eight() {
    let mut s = trainer_base(3);
    s.players[0].hand = vec![hassel()];
    // The last pushed card is the top: the top 8 are Froakie, 3 Charmander lie below.
    s.players[0].deck = vec![charmander(); 3];
    s.players[0].deck.extend([froakie(); 8]);
    // Without a Knock Out during the opponent's last turn the card cannot be played.
    assert!(!can_play(&Game::from_state(s.clone(), 1), hassel()));

    s.ko_last_turn[0] = true;
    let mut game = Game::from_state(s, 1);
    game.step(&Action::PlayTrainer(hassel())).unwrap();
    // A Supporter's "up to 3" of any cards takes at least 1 (rulebook update of February 2026).
    assert_eq!(trainer_options(&game), (vec![froakie()], false));
    game.step(&Action::ChooseCard(froakie())).unwrap();
    assert_eq!(trainer_options(&game), (vec![froakie()], true));
    for _ in 0..2 {
        game.step(&Action::ChooseCard(froakie())).unwrap();
    }
    assert!(in_main(&game));
    let p = &game.state.players[0];
    assert_eq!(p.hand, vec![froakie(); 3]);
    assert_eq!(p.deck.len(), 8);
    assert_eq!(game.state.events.last().unwrap().kind, EventKind::Shuffle);
}

#[test]
fn naveen_discards_then_draws_to_five() {
    let mut s = trainer_base(3);
    s.players[0].hand = vec![
        naveen(),
        charmander(),
        charmander(),
        charmander(),
        froakie(),
        froakie(),
        froakie(),
    ];
    s.players[0].deck.clear();
    assert!(!can_play(&Game::from_state(s.clone(), 1), naveen()));

    // 6 cards after Naveen: it must draw at least 1, so 2 discards come before `Done`.
    s.players[0].deck = vec![water(); 10];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::PlayTrainer(naveen())).unwrap();
    let both = sorted(vec![charmander(), froakie()]);
    assert_eq!(trainer_options(&game), (both.clone(), false));
    game.step(&Action::ChooseCard(charmander())).unwrap();
    assert_eq!(trainer_options(&game), (both.clone(), false));
    game.step(&Action::ChooseCard(froakie())).unwrap();
    // More may go ("any number"), or none.
    assert_eq!(trainer_options(&game), (both, true));
    game.step(&Action::ChooseCard(froakie())).unwrap();
    game.step(&Action::Done).unwrap();
    assert!(in_main(&game));
    let p = &game.state.players[0];
    assert_eq!(p.hand.len(), 5);
    assert_eq!(
        sorted(p.discard.clone()),
        sorted(vec![naveen(), charmander(), froakie(), froakie()])
    );
    assert_eq!(p.deck.len(), 8);
}

fn mortys_conviction() -> CardId {
    print("TEF", "155")
}

fn harlequin() -> CardId {
    print("WHT", "83")
}

#[test]
fn mortys_conviction_discards_then_draws_per_benched() {
    let mut s = trainer_base(3);
    s.players[0].hand = vec![mortys_conviction(), charmander()];
    s.players[1].bench = vec![InPlay::new(froakie(), 0), InPlay::new(froakie(), 0)];
    let mut game = Game::from_state(s.clone(), 1);
    play_trainer(&mut game, mortys_conviction());
    assert_eq!(trainer_options(&game), (vec![charmander()], false));
    game.step(&Action::ChooseCard(charmander())).unwrap();
    assert!(in_main(&game));
    // Discarded 1, drew 2 (their Bench).
    assert_eq!(game.state.players[0].hand, vec![water(), water()]);
    assert_eq!(
        game.state.players[0].discard,
        vec![mortys_conviction(), charmander()]
    );

    // No other card to discard: it can't be played.
    s.players[0].hand = vec![mortys_conviction()];
    assert!(!can_play(&Game::from_state(s, 1), mortys_conviction()));
}

#[test]
fn harlequin_draws_five_and_three_by_the_coin() {
    let mut s = trainer_base(3);
    s.players[0].hand = vec![harlequin(), charmander(), charmander()];
    s.players[1].hand = vec![froakie(); 4];
    let play = Action::PlayTrainer(harlequin());
    // Heads: I draw 5, they draw 3. Tails: the other way round.
    for (heads, mine, theirs) in [(true, 5, 3), (false, 3, 5)] {
        let mut game = Game::from_state(s.clone(), coin_seed(&s, &play, heads));
        game.step(&play).unwrap();
        assert!(in_main(&game));
        assert_eq!(game.state.players[0].hand.len(), mine);
        assert_eq!(game.state.players[1].hand.len(), theirs);
        // Both hands went into the decks first: 10 + 2 and 10 + 4 cards, minus the draws.
        assert_eq!(game.state.players[0].deck.len(), 12 - mine);
        assert_eq!(game.state.players[1].deck.len(), 14 - theirs);
        assert_eq!(logged(&game, EventKind::CoinFlip).len(), 1);
    }
}

fn carmine() -> CardId {
    print("TWM", "145")
}

fn cheren() -> CardId {
    print("WHT", "81")
}

fn urbain() -> CardId {
    print("ASC", "214")
}

fn lacey() -> CardId {
    print("SCR", "139")
}

/// Carmine may be played on the first player's first turn: the hand is discarded, then 5 are drawn.
#[test]
fn carmine_discards_the_hand_and_draws_five_also_on_turn_one() {
    for turn in [1, 3] {
        let mut s = trainer_base(turn);
        s.players[0].hand = vec![carmine(), charmander(), froakie(), water()];
        let mut game = Game::from_state(s, 1);
        play_trainer(&mut game, carmine());
        assert!(in_main(&game));
        let p = &game.state.players[0];
        assert_eq!(p.hand, vec![water(); 5]);
        assert_eq!(p.deck.len(), 5);
        assert_eq!(
            sorted(p.discard.clone()),
            sorted(vec![carmine(), charmander(), froakie(), water()])
        );
        assert_eq!(logged(&game, EventKind::Discard).len(), 3);
        assert_eq!(logged(&game, EventKind::Draw), vec![(0, None, 5)]);
    }
    // Another Supporter can't be played on turn 1.
    let mut s = trainer_base(1);
    s.players[0].hand = vec![judge()];
    assert!(!can_play(&Game::from_state(s, 1), judge()));
}

/// Cheren and Urbain print the same text: "Draw 3 cards."
#[test]
fn cheren_and_urbain_draw_three_cards() {
    for card in [cheren(), urbain()] {
        let mut s = trainer_base(3);
        s.players[0].hand = vec![card, charmander()];
        s.players[0].deck = vec![water(); 2];
        let mut game = Game::from_state(s, 1);
        play_trainer(&mut game, card);
        assert!(in_main(&game));
        // Only 2 cards were left to draw.
        assert_eq!(
            game.state.players[0].hand,
            vec![charmander(), water(), water()]
        );
        assert!(game.state.players[0].deck.is_empty());
    }
    let mut s = trainer_base(3);
    s.players[0].hand = vec![cheren()];
    let mut game = Game::from_state(s, 1);
    play_trainer(&mut game, cheren());
    assert_eq!(game.state.players[0].hand, vec![water(); 3]);
    assert_eq!(game.state.players[0].deck.len(), 7);
}

#[test]
fn lacey_draws_four_or_eight_by_the_opponents_prizes() {
    let mut s = trainer_base(3);
    s.players[0].hand = vec![lacey(), charmander(), froakie()];
    s.players[1].prizes = vec![water(); 4];
    let mut game = Game::from_state(s.clone(), 1);
    play_trainer(&mut game, lacey());
    assert!(in_main(&game));
    let p = &game.state.players[0];
    // 2 hand cards went into the deck (10 + 2), then 4 were drawn.
    assert_eq!(p.hand.len(), 4);
    assert_eq!(p.deck.len(), 8);
    assert_eq!(logged(&game, EventKind::Shuffle).len(), 1);

    s.players[1].prizes = vec![water(); 3];
    let mut game = Game::from_state(s, 1);
    play_trainer(&mut game, lacey());
    assert_eq!(game.state.players[0].hand.len(), 8);
    assert_eq!(game.state.players[0].deck.len(), 4);
}

fn lucian() -> CardId {
    print("TWM", "157")
}

fn lt_surges_bargain() -> CardId {
    print("MEG", "120")
}

fn kofu() -> CardId {
    print("SCR", "138")
}

/// Lucian: both hands go under the decks; either having put cards, each player flips for 6 or 3.
#[test]
fn lucian_sends_hands_under_the_decks_then_flips_to_draw() {
    for seed in 0..6 {
        let mut s = trainer_base(3);
        s.players[0].hand = vec![lucian(), charmander(), froakie()];
        s.players[1].hand = vec![froakie(), froakie(), charmander()];
        let mut game = Game::from_state(s, seed);
        play_trainer(&mut game, lucian());
        assert!(in_main(&game));
        let flips = logged(&game, EventKind::CoinFlip);
        assert_eq!(flips.len(), 2);
        for (player, _, heads) in flips {
            let drawn = if heads == 1 { 6 } else { 3 };
            let p = &game.state.players[player as usize];
            assert_eq!(p.hand.len(), drawn);
            assert!(p.hand.iter().all(|&c| c == water()));
        }
        // The old hands sit under the decks (the draws came off the top).
        let p0 = &game.state.players[0];
        assert_eq!(
            sorted(p0.deck[..2].to_vec()),
            sorted(vec![charmander(), froakie()])
        );
        let p1 = &game.state.players[1];
        assert_eq!(
            sorted(p1.deck[..3].to_vec()),
            sorted(vec![froakie(), froakie(), charmander()])
        );
        assert_eq!(logged(&game, EventKind::Shuffle).len(), 2);
    }
    // Only the opponent put cards there: both still flip and draw.
    let mut s = trainer_base(3);
    s.players[0].hand = vec![lucian()];
    s.players[1].hand = vec![froakie()];
    let mut game = Game::from_state(s, 1);
    play_trainer(&mut game, lucian());
    assert_eq!(logged(&game, EventKind::CoinFlip).len(), 2);
    assert!(game.state.players[0].hand.len() >= 3);
    assert!(game.state.players[1].hand.len() >= 3);
    // Both hands empty: nobody flips or draws.
    let mut s = trainer_base(3);
    s.players[0].hand = vec![lucian()];
    let mut game = Game::from_state(s, 1);
    play_trainer(&mut game, lucian());
    assert!(logged(&game, EventKind::CoinFlip).is_empty());
    assert!(logged(&game, EventKind::Draw).is_empty());
}

/// Lt. Surge's Bargain: the OPPONENT says yes (each takes a Prize card) or no (the owner draws 4).
#[test]
fn lt_surges_bargain_asks_the_opponent_about_prizes() {
    let make = |mine: usize, theirs: usize| {
        let mut s = trainer_base(3);
        s.players[0].hand = vec![lt_surges_bargain()];
        s.players[0].prizes = vec![water(); mine];
        s.players[1].prizes = vec![froakie(); theirs];
        Game::from_state(s, 1)
    };
    let mut game = make(6, 6);
    play_trainer(&mut game, lt_surges_bargain());
    // The opponent decides (a Yes / Done question: no card tokens in `choices`).
    assert_eq!(game.state.pending.last().map(|p| p.player), Some(1));
    assert_eq!(game.legal_actions(), vec![Action::Yes, Action::Done]);
    game.step(&Action::Yes).unwrap();
    assert!(in_main(&game));
    for p in 0..2 {
        assert_eq!(game.state.players[p].prizes.len(), 5);
        assert_eq!(game.state.players[p].hand.len(), 1);
    }
    assert_eq!(game.state.players[1].hand, vec![froakie()]);
    assert_eq!(logged(&game, EventKind::Prizes).len(), 2);

    // No: the owner draws 4 and nobody takes a Prize card.
    let mut game = make(6, 6);
    play_trainer(&mut game, lt_surges_bargain());
    game.step(&Action::Done).unwrap();
    assert!(in_main(&game));
    assert_eq!(game.state.players[0].hand.len(), 4);
    assert_eq!(game.state.players[0].prizes.len(), 6);
    assert_eq!(game.state.players[1].prizes.len(), 6);
    assert!(logged(&game, EventKind::Prizes).is_empty());

    // The last Prize card wins; both players taking their last one at once is a tie.
    let mut game = make(1, 6);
    play_trainer(&mut game, lt_surges_bargain());
    game.step(&Action::Yes).unwrap();
    assert_eq!(game.state.result, Some(GameResult::Win(0)));
    let mut game = make(6, 1);
    play_trainer(&mut game, lt_surges_bargain());
    game.step(&Action::Yes).unwrap();
    assert_eq!(game.state.result, Some(GameResult::Win(1)));
    let mut game = make(1, 1);
    play_trainer(&mut game, lt_surges_bargain());
    game.step(&Action::Yes).unwrap();
    assert_eq!(game.state.result, Some(GameResult::Tie));
}

/// Kofu: 2 hand cards go under the deck (picked one at a time), then draw 4; needs 2 other cards.
#[test]
fn kofu_puts_two_cards_under_the_deck_and_draws_four() {
    let mut s = trainer_base(3);
    s.players[0].hand = vec![kofu(), charmander()];
    assert!(!can_play(&Game::from_state(s.clone(), 1), kofu()));

    s.players[0].hand = vec![kofu(), charmander(), froakie(), water()];
    let mut game = Game::from_state(s, 1);
    play_trainer(&mut game, kofu());
    assert_eq!(
        trainer_options(&game),
        (sorted(vec![charmander(), froakie(), water()]), false)
    );
    game.step(&Action::ChooseCard(charmander())).unwrap();
    game.step(&Action::ChooseCard(froakie())).unwrap();
    assert!(in_main(&game));
    let p = &game.state.players[0];
    // The second pick is the very bottom; the 4 drawn came off the top.
    assert_eq!(&p.deck[..2], &[froakie(), charmander()]);
    assert_eq!(p.deck.len(), 8);
    assert_eq!(p.hand, vec![water(); 5]);

    // Exactly 2 other cards is enough.
    let mut s = trainer_base(3);
    s.players[0].hand = vec![kofu(), charmander(), froakie()];
    let mut game = Game::from_state(s, 1);
    assert!(can_play(&game, kofu()));
    play_trainer(&mut game, kofu());
    game.step(&Action::ChooseCard(froakie())).unwrap();
    game.step(&Action::ChooseCard(charmander())).unwrap();
    assert_eq!(game.state.players[0].hand.len(), 4);
}

fn iris_fighting_spirit() -> CardId {
    print("JTG", "149")
}

#[test]
fn iris_fighting_spirit_discards_then_draws_to_six() {
    let fire = energy(EnergyType::Fire);
    let mut s = trainer_base(3);
    s.players[0].hand = vec![iris_fighting_spirit(), fire, froakie(), charmander()];
    let mut game = Game::from_state(s.clone(), 1);
    play_trainer(&mut game, iris_fighting_spirit());
    // The cost comes first: any other card of the hand.
    assert_eq!(
        trainer_options(&game),
        (sorted(vec![fire, froakie(), charmander()]), false)
    );
    game.step(&Action::ChooseCard(fire)).unwrap();
    assert!(in_main(&game));
    let p = &game.state.players[0];
    assert_eq!(p.hand.len(), 6);
    assert_eq!(p.discard, vec![iris_fighting_spirit(), fire]);
    assert_eq!(p.deck.len(), 6);

    // A hand that is still 6 or more after the discard draws nothing.
    s.players[0].hand = [vec![iris_fighting_spirit()], vec![fire; 7]].concat();
    let mut game = Game::from_state(s.clone(), 1);
    play_trainer(&mut game, iris_fighting_spirit());
    game.step(&Action::ChooseCard(fire)).unwrap();
    assert!(in_main(&game));
    assert_eq!(game.state.players[0].hand.len(), 6);
    assert_eq!(game.state.players[0].deck.len(), 10);

    // Alone in the hand there is nothing to discard: not playable.
    s.players[0].hand = vec![iris_fighting_spirit()];
    assert!(!can_play(&Game::from_state(s, 1), iris_fighting_spirit()));
}

fn picnicker() -> CardId {
    print("PR-SV", "114")
}

fn drasna() -> CardId {
    print("SSP", "173")
}

fn billy_and_onare() -> CardId {
    print("JTG", "142")
}

fn emcees_hype() -> CardId {
    print("DRI", "163")
}

fn awakening_drum() -> CardId {
    print("TEF", "141")
}

fn jett() -> CardId {
    print("PBL", "79")
}

#[test]
fn picnicker_draws_four_or_two_by_the_coin() {
    let mut s = trainer_base(3);
    s.players[0].hand = vec![picnicker(), charmander()];
    let play = Action::PlayTrainer(picnicker());
    for (heads, hand) in [(true, 5), (false, 3)] {
        let mut game = Game::from_state(s.clone(), coin_seed(&s, &play, heads));
        game.step(&play).unwrap();
        assert!(in_main(&game));
        assert_eq!(game.state.players[0].hand.len(), hand);
        assert_eq!(game.state.players[0].deck.len(), 10 - (hand - 1));
        assert_eq!(logged(&game, EventKind::CoinFlip).len(), 1);
    }
    // A Supporter can't be played on the first turn.
    s.turn = 1;
    assert!(!can_play(&Game::from_state(s, 1), picnicker()));
}

#[test]
fn drasna_shuffles_the_hand_then_draws_eight_or_three() {
    let mut s = trainer_base(3);
    s.players[0].hand = vec![drasna(), charmander(), froakie()];
    let play = Action::PlayTrainer(drasna());
    for (heads, hand) in [(true, 8), (false, 3)] {
        let mut game = Game::from_state(s.clone(), coin_seed(&s, &play, heads));
        game.step(&play).unwrap();
        assert!(in_main(&game));
        assert_eq!(game.state.players[0].hand.len(), hand);
        // 10 + 2 cards in the deck, minus the draws.
        assert_eq!(game.state.players[0].deck.len(), 12 - hand);
        assert_eq!(logged(&game, EventKind::Shuffle).len(), 1);
    }
    s.turn = 1;
    assert!(!can_play(&Game::from_state(s, 1), drasna()));
}

#[test]
fn billy_and_onare_draws_two_more_with_ten_cards() {
    for (others, hand) in [(7, 9), (8, 12)] {
        let mut s = trainer_base(3);
        let mut cards = vec![billy_and_onare()];
        cards.extend(vec![charmander(); others]);
        s.players[0].hand = cards;
        let mut game = Game::from_state(s, 1);
        play_trainer(&mut game, billy_and_onare());
        assert!(in_main(&game));
        assert_eq!(game.state.players[0].hand.len(), hand);
    }
}

#[test]
fn emcees_hype_draws_four_when_they_have_three_prizes() {
    let mut s = trainer_base(3);
    s.players[0].hand = vec![emcees_hype()];
    for (prizes, hand) in [(4, 2), (3, 4)] {
        s.players[1].prizes = vec![water(); prizes];
        let mut game = Game::from_state(s.clone(), 1);
        play_trainer(&mut game, emcees_hype());
        assert!(in_main(&game));
        assert_eq!(game.state.players[0].hand.len(), hand);
    }
}

#[test]
fn awakening_drum_draws_per_ancient_pokemon() {
    let koraidon = print("PR-SV", "91");
    let flutter_mane = print("PR-SV", "97");
    let mut s = trainer_base(3);
    s.players[0].hand = vec![awakening_drum()];
    s.players[0].active = Some(InPlay::new(koraidon, 0));
    s.players[0].bench = vec![InPlay::new(flutter_mane, 0), InPlay::new(froakie(), 0)];
    let mut game = Game::from_state(s.clone(), 1);
    play_trainer(&mut game, awakening_drum());
    assert_eq!(game.state.players[0].hand.len(), 2);

    // No Ancient Pokémon: nothing is drawn.
    s.players[0].active = Some(InPlay::new(charmander(), 0));
    s.players[0].bench = vec![];
    let mut game = Game::from_state(s, 1);
    play_trainer(&mut game, awakening_drum());
    assert!(game.state.players[0].hand.is_empty());
}

#[test]
fn jett_draws_per_opponents_mega_pokemon() {
    let mut s = trainer_base(3);
    s.players[0].hand = vec![jett()];
    s.players[1].active = Some(InPlay::new(print("MEG", "22"), 0));
    s.players[1].bench = vec![
        InPlay::new(print("MEG", "36"), 0),
        InPlay::new(froakie(), 0),
    ];
    let mut game = Game::from_state(s.clone(), 1);
    play_trainer(&mut game, jett());
    assert_eq!(game.state.players[0].hand.len(), 2);

    s.players[1].active = Some(InPlay::new(charmander(), 0));
    s.players[1].bench = vec![];
    let mut game = Game::from_state(s, 1);
    play_trainer(&mut game, jett());
    assert!(game.state.players[0].hand.is_empty());
}

fn caretaker() -> CardId {
    print("TWM", "144")
}
fn community_center() -> CardId {
    print("TWM", "146")
}
fn tate_and_liza() -> CardId {
    print("DLR", "102")
}
fn legendary_pyroduct() -> CardId {
    print("DLR", "94")
}
fn amarys() -> CardId {
    print("PRE", "93")
}

#[test]
fn caretaker_shuffles_into_the_deck_under_community_center() {
    let mut s = trainer_base(3);
    s.players[0].hand = vec![caretaker()];
    s.stadium = Some((community_center(), 1));
    let mut game = Game::from_state(s.clone(), 1);
    play_trainer(&mut game, caretaker());
    let me = &game.state.players[0];
    assert_eq!(me.hand.len(), 2);
    assert!(me.deck.contains(&caretaker()));
    assert!(!me.discard.contains(&caretaker()));
    assert_eq!(me.deck.len(), 9);
    assert_eq!(logged(&game, EventKind::Shuffle).len(), 1);

    // No Community Center: it is discarded as usual.
    s.stadium = None;
    let mut game = Game::from_state(s.clone(), 1);
    play_trainer(&mut game, caretaker());
    let me = &game.state.players[0];
    assert_eq!((me.hand.len(), me.deck.len()), (2, 8));
    assert!(me.discard.contains(&caretaker()));

    // Another Stadium does not count.
    s.stadium = Some((legendary_pyroduct(), 1));
    let mut game = Game::from_state(s.clone(), 1);
    play_trainer(&mut game, caretaker());
    assert!(game.state.players[0].discard.contains(&caretaker()));

    // Nothing drawn (empty deck): the card is discarded even under Community Center.
    s.stadium = Some((community_center(), 1));
    s.players[0].deck.clear();
    let mut game = Game::from_state(s, 1);
    play_trainer(&mut game, caretaker());
    let me = &game.state.players[0];
    assert!(me.hand.is_empty() && me.deck.is_empty());
    assert!(me.discard.contains(&caretaker()));
}

#[test]
fn tate_and_lizas_training_returns_to_the_hand_under_a_legendary_stadium() {
    let mut s = trainer_base(3);
    s.players[0].hand = vec![tate_and_liza()];
    s.stadium = Some((legendary_pyroduct(), 1));
    let mut game = Game::from_state(s.clone(), 1);
    play_trainer(&mut game, tate_and_liza());
    let me = &game.state.players[0];
    assert_eq!(me.hand.len(), 3);
    assert!(me.hand.contains(&tate_and_liza()));
    assert!(!me.discard.contains(&tate_and_liza()));
    // It is a Supporter: the hand copy can't be played again this turn.
    assert!(!can_play(&game, tate_and_liza()));

    // A Stadium without "Legendary" in its name, or none: discarded.
    for stadium in [Some((community_center(), 1)), None] {
        s.stadium = stadium;
        let mut game = Game::from_state(s.clone(), 1);
        play_trainer(&mut game, tate_and_liza());
        let me = &game.state.players[0];
        assert_eq!(me.hand.len(), 2);
        assert!(me.discard.contains(&tate_and_liza()));
    }

    // Nothing drawn: discarded even under a Legendary Stadium.
    s.stadium = Some((legendary_pyroduct(), 1));
    s.players[0].deck.clear();
    let mut game = Game::from_state(s, 1);
    play_trainer(&mut game, tate_and_liza());
    let me = &game.state.players[0];
    assert!(me.hand.is_empty());
    assert!(me.discard.contains(&tate_and_liza()));
}

#[test]
fn amarys_draws_four_and_discards_a_hand_of_five_at_the_end_of_the_turn() {
    // 4 drawn + 1 other card = 5: the whole hand is discarded when the turn ends.
    let mut s = trainer_base(3);
    s.players[0].hand = vec![amarys(), ultra_ball()];
    let mut game = Game::from_state(s.clone(), 1);
    play_trainer(&mut game, amarys());
    assert_eq!(game.state.players[0].hand.len(), 5);
    assert_eq!(game.state.players[0].deck.len(), 6);
    // Still there during the turn.
    assert!(logged(&game, EventKind::Discard).is_empty());
    game.step(&Action::EndTurn).unwrap();
    let me = &game.state.players[0];
    assert!(me.hand.is_empty());
    assert_eq!(me.discard.len(), 6);
    assert_eq!(logged(&game, EventKind::Discard).len(), 5);

    // Fewer than 5 cards at the end of the turn: nothing is discarded.
    s.players[0].hand = vec![amarys()];
    let mut game = Game::from_state(s.clone(), 1);
    play_trainer(&mut game, amarys());
    game.step(&Action::EndTurn).unwrap();
    assert_eq!(game.state.players[0].hand.len(), 4);

    // Playing cards from the hand during the turn counts: 5 - 1 = 4 at the end.
    s.players[0].hand = vec![amarys(), froakie()];
    let mut game = Game::from_state(s, 1);
    play_trainer(&mut game, amarys());
    game.step(&Action::PlayBasic(froakie())).unwrap();
    game.step(&Action::EndTurn).unwrap();
    assert_eq!(game.state.players[0].hand.len(), 4);
}

#[test]
fn store_up_takes_up_to_two_basic_energy_from_the_discard_pile() {
    // Pikachu 30C 48 Store Up (0, [C]): up to 2 Basic Energy cards from my discard pile go to
    // my hand.
    let (fire, grass) = (energy(EnergyType::Fire), energy(EnergyType::Grass));
    let mut s = trainer_base(3);
    let mut pikachu = InPlay::new(print("30C", "48"), 0);
    pikachu.energy = vec![water()];
    s.players[0].active = Some(pikachu);
    s.players[0].discard = vec![fire, grass, water(), charmander(), unfair_stamp()];
    let mut game = Game::from_state(s.clone(), 1);
    game.step(&Action::Attack(0)).unwrap();
    // Only Basic Energy cards; an attack's "up to" may take none.
    assert_eq!(
        trainer_options(&game),
        (sorted(vec![fire, grass, water()]), true)
    );
    game.step(&Action::ChooseCard(grass)).unwrap();
    assert_eq!(trainer_options(&game), (sorted(vec![fire, water()]), true));
    game.step(&Action::ChooseCard(fire)).unwrap();
    // Two taken: the effect ends.
    assert!(in_main(&game));
    assert_eq!(game.state.players[0].hand, vec![grass, fire]);
    assert_eq!(game.state.players[0].discard.len(), 3);
    assert_eq!((game.state.turn, game.state.current), (4, 1));
    // Done after the first one.
    let mut game = Game::from_state(s.clone(), 1);
    game.step(&Action::Attack(0)).unwrap();
    game.step(&Action::ChooseCard(fire)).unwrap();
    game.step(&Action::Done).unwrap();
    assert_eq!(game.state.players[0].hand, vec![fire]);
    // No Basic Energy in the discard pile: nothing happens.
    s.players[0].discard = vec![charmander(), unfair_stamp()];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(0)).unwrap();
    assert!(game.state.players[0].hand.is_empty());
    assert_eq!((game.state.turn, game.state.current), (4, 1));
}

#[test]
fn booming_call_benches_up_to_three_dragon_pokemon_from_the_discard_pile() {
    // Salamence ex 30C 109 Booming Call (0, [C]): up to 3 Dragon Pokémon from my discard pile
    // go onto my Bench.
    let dragapult = print("TWM", "130");
    let mut s = trainer_base(3);
    let mut salamence = InPlay::new(print("30C", "109"), 0);
    salamence.energy = vec![water()];
    s.players[0].active = Some(salamence);
    s.players[0].discard = vec![dragapult, froakie(), dragapult, charmander()];
    let mut game = Game::from_state(s.clone(), 1);
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(trainer_options(&game), (vec![dragapult], true));
    game.step(&Action::ChooseCard(dragapult)).unwrap();
    assert_eq!(trainer_options(&game), (vec![dragapult], true));
    game.step(&Action::ChooseCard(dragapult)).unwrap();
    // No more Dragon Pokémon: the effect ends.
    assert!(in_main(&game));
    assert_eq!(game.state.players[0].bench.len(), 2);
    assert_eq!(game.state.players[0].bench[0].top_card(), dragapult);
    assert_eq!(game.state.players[0].discard.len(), 2);
    // The Bench is full: nothing happens.
    s.players[0].bench = vec![InPlay::new(froakie(), 0); 5];
    let mut game = Game::from_state(s.clone(), 1);
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(game.state.players[0].bench.len(), 5);
    assert_eq!(game.state.players[0].discard.len(), 4);
    // No Dragon Pokémon in the discard pile: nothing happens.
    s.players[0].bench.clear();
    s.players[0].discard = vec![froakie(), charmander()];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(0)).unwrap();
    assert!(game.state.players[0].bench.is_empty());
}

fn perrin() -> CardId {
    print("TWM", "160")
}

/// Perrin: up to 2 Pokémon of the hand are revealed and go into the deck (at least 1), then up to
/// as many Pokémon of the deck are revealed and go into the hand, and the deck is shuffled.
#[test]
fn perrin_trades_revealed_pokemon_for_as_many_from_the_deck() {
    let (dragapult, charmeleon) = (print("TWM", "130"), print("PFL", "12"));
    // No Pokémon in the hand: it can't be played.
    let mut s = trainer_base(3);
    s.players[0].hand = vec![perrin(), water()];
    assert!(!can_play(&Game::from_state(s.clone(), 1), perrin()));

    s.players[0].hand = vec![perrin(), charmander(), froakie(), water()];
    s.players[0].deck = vec![water(), dragapult, water(), charmeleon];
    let mut game = Game::from_state(s.clone(), 1);
    play_trainer(&mut game, perrin());
    // The first Pokémon must go in (no `Done` yet), then one more may.
    assert_eq!(
        trainer_options(&game),
        (sorted(vec![charmander(), froakie()]), false)
    );
    game.step(&Action::ChooseCard(charmander())).unwrap();
    assert_eq!(trainer_options(&game), (vec![froakie()], true));
    game.step(&Action::ChooseCard(froakie())).unwrap();
    // Up to 2 Pokémon from the deck, the ones just put there too; `Done` any time.
    assert_eq!(
        trainer_options(&game),
        (
            sorted(vec![charmander(), froakie(), dragapult, charmeleon]),
            true
        )
    );
    game.step(&Action::ChooseCard(dragapult)).unwrap();
    game.step(&Action::ChooseCard(charmeleon)).unwrap();
    assert!(in_main(&game));
    let p = &game.state.players[0];
    assert_eq!(
        sorted(p.hand.clone()),
        sorted(vec![water(), dragapult, charmeleon])
    );
    assert_eq!(
        sorted(p.deck.clone()),
        sorted(vec![water(), water(), charmander(), froakie()])
    );
    assert_eq!(p.discard, vec![perrin()]);
    // Every card that moved was revealed: the 2 put into the deck, then the 2 found.
    let revealed: Vec<CardId> = logged(&game, EventKind::Reveal)
        .into_iter()
        .map(|e| e.1.unwrap())
        .collect();
    assert_eq!(
        revealed,
        vec![charmander(), froakie(), dragapult, charmeleon]
    );
    assert_eq!(logged(&game, EventKind::Shuffle).len(), 1);

    // One Pokémon in: at most one comes back.
    let mut game = Game::from_state(s, 1);
    play_trainer(&mut game, perrin());
    game.step(&Action::ChooseCard(charmander())).unwrap();
    game.step(&Action::Done).unwrap();
    game.step(&Action::ChooseCard(dragapult)).unwrap();
    assert!(in_main(&game));
    let p = &game.state.players[0];
    assert_eq!(
        sorted(p.hand.clone()),
        sorted(vec![froakie(), water(), dragapult])
    );
    assert_eq!(p.deck.len(), 4);
}
