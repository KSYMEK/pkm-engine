//! Trainers that work on the hand: Lillie's Determination, Judge, Unfair Stamp, Special Red Card, Eri,
//! Xerosic's Machinations, Hand Trimmer, Energy Swatter, Emma.

use pkm_engine::actions::Action;
use pkm_engine::cards::{CardId, EnergyType};
use pkm_engine::game::Game;
use pkm_engine::state::{EventKind, InPlay};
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
    let items = sorted(vec![switch_item(), ultra_ball()]);
    assert_eq!(trainer_options(&game), (items.clone(), true));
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
    assert_eq!(trainer_options(&game), (vec![froakie()], true));
    for _ in 0..3 {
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
        froakie(),
        froakie(),
        froakie(),
    ];
    s.players[0].deck.clear();
    assert!(!can_play(&Game::from_state(s.clone(), 1), naveen()));

    s.players[0].deck = vec![water(); 10];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::PlayTrainer(naveen())).unwrap();
    game.step(&Action::ChooseCard(charmander())).unwrap();
    game.step(&Action::ChooseCard(froakie())).unwrap();
    game.step(&Action::Done).unwrap();
    assert!(in_main(&game));
    let p = &game.state.players[0];
    assert_eq!(p.hand.len(), 5);
    assert_eq!(
        sorted(p.discard.clone()),
        sorted(vec![naveen(), charmander(), froakie()])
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
