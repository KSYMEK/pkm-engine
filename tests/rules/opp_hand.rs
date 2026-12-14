//! The opponent's hand: reveal, random discard, "your opponent discards" (they choose), and
//! looking at the revealed hand to choose a card. Trainers and the Ability are in `trainer_hand.rs`
//! and `ability_hand.rs`.

use crate::common::*;
use pkm_engine::actions::Action;
use pkm_engine::cards::EnergyType::{Colorless, Fire, Lightning, Metal, Water};
use pkm_engine::cards::{CardId, card, find_by_name};
use pkm_engine::effects::PromptKind;
use pkm_engine::game::Game;
use pkm_engine::observe::effect_prompt;
use pkm_engine::state::{EventKind, InPlay, Slot};
use pkm_engine::testing::{energy, in_main, logged, options, print};

fn ultra_ball() -> CardId {
    print("MEG", "131")
}

fn fire() -> CardId {
    energy(Fire)
}

/// `card` with three Energy of its own type, enough for every attack used here.
fn armed(c: CardId) -> InPlay {
    let t = card(c).types.first().copied().unwrap_or(Water);
    let t = if t == Colorless { Water } else { t };
    with_energy(c, &[t; 3])
}

/// Player 0 is about to attack with `attacker` into a Kangaskhan; player 1 holds `theirs`.
fn before(attacker: CardId, theirs: &[CardId]) -> Game {
    let mut s = setup(armed(attacker), InPlay::new(kangaskhan(), 0));
    s.players[1].hand = theirs.to_vec();
    // An attack ends the turn, and they draw: a Metal Energy, so it can be told apart.
    s.players[1].deck = vec![metal(); 10];
    Game::from_state(s, 1)
}

/// The same, after player 0 used attack `index`.
fn attacked(attacker: CardId, index: u8, theirs: &[CardId]) -> Game {
    let mut game = before(attacker, theirs);
    game.step(&Action::Attack(index)).unwrap();
    game
}

fn mienfoo() -> CardId {
    print("SCR", "83")
}

fn hoothoot() -> CardId {
    print("TEF", "126")
}

fn krokorok() -> CardId {
    print("BLK", "58")
}

fn luxray() -> CardId {
    print("TWM", "68")
}

fn porygon() -> CardId {
    print("DRI", "153")
}

fn metal() -> CardId {
    energy(Metal)
}

/// The hand of `player`, without the Metal Energy they drew when their turn began.
fn hand_of(game: &Game, player: usize) -> Vec<CardId> {
    let mut hand = game.state.players[player].hand.clone();
    if player == 1 {
        let drawn = hand.iter().position(|&c| c == metal()).expect("they drew");
        hand.remove(drawn);
    }
    sorted(hand)
}

fn discards(game: &Game, player: u8) -> Vec<CardId> {
    logged(game, EventKind::Discard)
        .into_iter()
        .filter(|d| d.0 == player)
        .map(|d| d.1.unwrap())
        .collect()
}

fn prompt(game: &Game) -> (PromptKind, u8, u8) {
    let p = effect_prompt(&game.state).expect("an effect decision is open");
    (p.kind, p.count, p.max)
}

#[test]
fn random_hand_discards() {
    // Mienfoo Knock Off: one card of their hand, public, from the game RNG.
    let theirs = [water(), fire(), ultra_ball()];
    let game = attacked(mienfoo(), 0, &theirs);
    let gone = logged(&game, EventKind::Discard);
    assert_eq!(gone.len(), 1);
    let c = gone[0].1.unwrap();
    assert!(gone[0].0 == 1 && gone[0].2 == 0 && theirs.contains(&c));
    assert_eq!(hand_of(&game, 1).len(), 2);
    assert!(game.state.players[1].discard == vec![c]);
    // Same seed, same card.
    let again = attacked(mienfoo(), 0, &theirs);
    assert_eq!(logged(&again, EventKind::Discard), gone);
    // Uniform over cards, not over ids: two Water and one Fire.
    let mut waters = 0;
    for seed in 0..60 {
        let mut s = before(mienfoo(), &[water(), water(), fire()]).state;
        s.players[1].hand = vec![water(), water(), fire()];
        let mut game = Game::from_state(s, seed);
        game.step(&Action::Attack(0)).unwrap();
        waters += (discards(&game, 1)[0] == water()) as u32;
    }
    assert!(waters > 30, "two of three cards are Water, saw {waters}/60");
    // An empty hand: nothing happens.
    let game = attacked(mienfoo(), 0, &[]);
    assert!(logged(&game, EventKind::Discard).is_empty());

    // Scovillain ex TEF 22: a random card, then the top card of their deck.
    let mut s = setup(armed(print("TEF", "22")), InPlay::new(kangaskhan(), 0));
    s.players[1].hand = vec![water(), fire()];
    s.players[1].deck = vec![water(), ultra_ball()];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(1)).unwrap();
    let gone = discards(&game, 1);
    assert_eq!(gone.len(), 2);
    assert_eq!(gone[1], ultra_ball());
    assert_eq!(game.state.players[1].hand.len(), 2); // one left, plus the card drawn at the start of their turn

    // Furfrou POR 67 Hand Trim: down to 5 cards; with 5 or fewer nothing is discarded.
    let hand = [
        water(),
        fire(),
        water(),
        fire(),
        water(),
        fire(),
        ultra_ball(),
    ];
    let game = attacked(print("POR", "67"), 0, &hand);
    assert_eq!(hand_of(&game, 1).len(), 5);
    assert_eq!(discards(&game, 1).len(), 2);
    let game = attacked(print("POR", "67"), 0, &hand[..5]);
    assert!(discards(&game, 1).is_empty());
}

#[test]
fn reveal_hand_attacks_show_their_hand() {
    // Hoothoot TEF 126: a public Reveal per card, sorted by id (the hand's order doesn't leak).
    let theirs = [ultra_ball(), fire(), water()];
    let game = attacked(hoothoot(), 0, &theirs);
    let shown: Vec<_> = logged(&game, EventKind::Reveal);
    let want: Vec<_> = sorted(theirs.to_vec())
        .into_iter()
        .map(|c| (1, Some(c), 0))
        .collect();
    assert_eq!(shown, want);
    assert_eq!(hand_of(&game, 1), sorted(theirs.to_vec()));
    let reveal = EventKind::Reveal as i32 + 1;
    for viewer in 0..2 {
        let rows = game.observe(viewer).events;
        let n = rows.iter().filter(|r| r[0] == reveal).count();
        assert_eq!(n, 3, "viewer {viewer}");
    }

    // Beautifly ASC 13 Energy Straw: 80 per Energy card in their hand, after the Reveals.
    let game = attacked(print("ASC", "13"), 1, &theirs);
    assert_eq!(logged(&game, EventKind::Reveal).len(), 3);
    assert_eq!(hits(&game, 1), vec![(Some(kangaskhan()), 160)]);
    let kinds: Vec<EventKind> = game.state.events.iter().map(|e| e.kind).collect();
    let last_reveal = kinds.iter().rposition(|&k| k == EventKind::Reveal).unwrap();
    let damage = kinds.iter().position(|&k| k == EventKind::Damage).unwrap();
    assert!(last_reveal < damage);

    // Whimsicott ex WHT 5 Wondrous Cotton: 50 per Trainer card.
    let theirs = [ultra_ball(), ultra_ball(), fire()];
    let game = attacked(print("WHT", "5"), 1, &theirs);
    assert_eq!(hits(&game, 1), vec![(Some(kangaskhan()), 100)]);

    // An empty hand reveals nothing.
    let game = attacked(hoothoot(), 0, &[]);
    assert!(logged(&game, EventKind::Reveal).is_empty());
}

#[test]
fn random_card_goes_back_into_their_deck() {
    // Snorunt TWM 51: reveal the card, shuffle it into their deck.
    let game = attacked(print("TWM", "51"), 0, &[ultra_ball()]);
    assert_eq!(
        logged(&game, EventKind::Reveal),
        vec![(1, Some(ultra_ball()), 0)]
    );
    assert_eq!(logged(&game, EventKind::Shuffle), vec![(1, None, 0)]);
    assert!(hand_of(&game, 1).is_empty());
    assert_eq!(game.state.players[1].deck.len(), 10);
    assert!(game.state.players[1].deck.contains(&ultra_ball()));
    // Two cards: only one goes back.
    let game = attacked(print("TWM", "51"), 0, &[water(), fire()]);
    assert_eq!(hand_of(&game, 1).len(), 1);
    assert_eq!(game.state.players[1].deck.len(), 10);
    // Aipom PFL 78 says the same thing with a comma.
    let game = attacked(print("PFL", "78"), 0, &[ultra_ball()]);
    assert!(hand_of(&game, 1).is_empty());
    // Nothing in hand: nothing happens.
    let game = attacked(print("TWM", "51"), 0, &[]);
    assert!(logged(&game, EventKind::Reveal).is_empty());
    assert!(logged(&game, EventKind::Shuffle).is_empty());
}

#[test]
fn opponent_discards_attacks_let_them_choose() {
    // Krokorok BLK 58 Tighten Up: THEY pick 2 cards of their own hand.
    let theirs = [water(), fire(), ultra_ball()];
    let mut game = attacked(krokorok(), 0, &theirs);
    assert_eq!(game.decision_player(), 1);
    assert_eq!(prompt(&game), (PromptKind::OppDiscardsFromHand, 0, 2));
    assert_eq!(options(&game), (sorted(theirs.to_vec()), false));
    game.step(&Action::ChooseCard(fire())).unwrap();
    assert_eq!(game.decision_player(), 1);
    assert_eq!(prompt(&game), (PromptKind::OppDiscardsFromHand, 1, 2));
    assert_eq!(options(&game), (sorted(vec![water(), ultra_ball()]), false));
    game.step(&Action::ChooseCard(ultra_ball())).unwrap();
    assert!(game.state.pending.is_empty() && game.state.effects.is_empty());
    assert_eq!(discards(&game, 1), vec![fire(), ultra_ball()]);
    assert_eq!(hand_of(&game, 1), vec![water()]);

    // A hand of 1: that card, and no second decision.
    let mut game = attacked(krokorok(), 0, &[fire()]);
    assert_eq!(options(&game), (vec![fire()], false));
    game.step(&Action::ChooseCard(fire())).unwrap();
    assert!(game.state.pending.is_empty() && game.state.effects.is_empty());
    // An empty hand: no decision at all.
    let game = attacked(krokorok(), 0, &[]);
    assert!(game.state.pending.is_empty() && game.state.effects.is_empty());

    // Sandile BLK 57: one card.
    let mut game = attacked(print("BLK", "57"), 0, &theirs);
    assert_eq!(prompt(&game), (PromptKind::OppDiscardsFromHand, 0, 1));
    game.step(&Action::ChooseCard(water())).unwrap();
    assert!(game.state.pending.is_empty() && game.state.effects.is_empty());
    assert_eq!(hand_of(&game, 1).len(), 2);

    // Team Rocket's Porygon DRI 153: with my hand empty nothing happens to anyone.
    let game = attacked(porygon(), 0, &theirs);
    assert!(game.state.pending.is_empty() && game.state.effects.is_empty());
    assert_eq!(hand_of(&game, 1).len(), 3);
    // With a card in my hand, I discard first; then they choose.
    let mut s = setup(armed(porygon()), InPlay::new(kangaskhan(), 0));
    s.players[0].hand = vec![water()];
    s.players[1].hand = theirs.to_vec();
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(game.decision_player(), 0);
    assert_eq!(prompt(&game).0, PromptKind::DiscardFromHand);
    game.step(&Action::ChooseCard(water())).unwrap();
    assert_eq!(game.decision_player(), 1);
    assert_eq!(prompt(&game), (PromptKind::OppDiscardsFromHand, 0, 1));
    game.step(&Action::ChooseCard(ultra_ball())).unwrap();
    assert!(game.state.pending.is_empty() && game.state.effects.is_empty());
    assert_eq!(discards(&game, 0), vec![water()]);
    assert_eq!(discards(&game, 1), vec![ultra_ball()]);
}

#[test]
fn revealed_card_to_discard_or_deck_bottom() {
    let theirs = [water(), fire(), ultra_ball()];
    // Luxray ex TWM 68 Piercing Gaze: Reveal x3, then I choose one to discard (no Done).
    let mut game = attacked(luxray(), 0, &theirs);
    assert_eq!(logged(&game, EventKind::Reveal).len(), 3);
    assert_eq!(game.decision_player(), 0);
    assert_eq!(prompt(&game), (PromptKind::ChooseFromOppHand, 0, 1));
    assert_eq!(options(&game), (sorted(theirs.to_vec()), false));
    game.step(&Action::ChooseCard(ultra_ball())).unwrap();
    assert!(game.state.pending.is_empty() && game.state.effects.is_empty());
    assert_eq!(
        logged(&game, EventKind::Discard),
        vec![(1, Some(ultra_ball()), 0)]
    );
    assert_eq!(game.state.players[1].discard, vec![ultra_ball()]);
    assert_eq!(hand_of(&game, 1).len(), 2);

    // N's Purrloin JTG 96: the card goes under their deck; no new event for it.
    let mut game = attacked(print("JTG", "96"), 0, &theirs);
    game.step(&Action::ChooseCard(fire())).unwrap();
    let deck = &game.state.players[1].deck;
    assert_eq!((deck.len(), deck[0]), (10, fire()));
    assert_eq!(hand_of(&game, 1), sorted(vec![water(), ultra_ball()]));
    assert!(logged(&game, EventKind::Discard).is_empty());
    assert_eq!(logged(&game, EventKind::Reveal).len(), 3);

    // Eevee 30C 116 Fetch and Hide: an Item only.
    let mut game = attacked(print("30C", "116"), 0, &theirs);
    assert_eq!(options(&game), (vec![ultra_ball()], false));
    game.step(&Action::ChooseCard(ultra_ball())).unwrap();
    assert_eq!(game.state.players[1].deck[0], ultra_ball());
    // No Item in their hand: no decision.
    let game = attacked(print("30C", "116"), 0, &[water(), fire()]);
    assert!(game.state.pending.is_empty() && game.state.effects.is_empty());
    // An empty hand with Luxray ex: no decision either.
    let game = attacked(luxray(), 0, &[]);
    assert!(game.state.pending.is_empty() && game.state.effects.is_empty());
}

/// `Game::determinize` keeps the hand the decider is shown; the opponent's deck and Prize cards
/// still get a new deal.
#[test]
fn determinize_keeps_a_revealed_hand() {
    let game = attacked(luxray(), 0, &[water(), fire(), ultra_ball()]);
    let mut copy = game.clone();
    copy.determinize(0, 7).unwrap();
    assert_eq!(copy.state.players[1].hand, game.state.players[1].hand);
    assert_eq!(copy.legal_actions(), game.legal_actions());
    assert_ne!(copy.state.players[1].prizes, game.state.players[1].prizes);
}

#[test]
fn hand_size_attacks_count_their_hand() {
    let four = [water(), fire(), water(), ultra_ball()];
    // Hypno DLR 44 Mind Ruler: 20 per card.
    let game = attacked(print("DLR", "44"), 0, &four);
    assert_eq!(hits(&game, 1), vec![(Some(kangaskhan()), 80)]);
    // Mega Froslass ex ASC 47: 50 per card.
    let game = attacked(print("ASC", "47"), 0, &four[..2]);
    assert_eq!(hits(&game, 1), vec![(Some(kangaskhan()), 100)]);

    // Mienshao SCR 84 Gale Roundhouse (Fighting): 60 more with 5 or fewer cards.
    let mienshao = print("SCR", "84");
    let play = |n: usize| {
        let mut s = setup(armed(mienshao), InPlay::new(dragapult(), 0));
        s.players[1].hand = vec![water(); n];
        let mut game = Game::from_state(s, 1);
        game.step(&Action::Attack(0)).unwrap();
        hits(&game, 1)
    };
    assert_eq!(play(5), vec![(Some(dragapult()), 90)]);
    assert_eq!(play(6), vec![(Some(dragapult()), 30)]);

    // Scraggy 30C 94 Nitpick: their hand into their deck, they draw 4.
    let game = attacked(print("30C", "94"), 0, &[water(), fire(), ultra_ball()]);
    assert_eq!(logged(&game, EventKind::Shuffle), vec![(1, None, 0)]);
    // Then the draw that starts their turn.
    assert_eq!(logged(&game, EventKind::Draw)[0], (1, None, 4));
    assert_eq!(game.state.players[1].hand.len(), 5);
    assert_eq!(game.state.players[1].deck.len(), 8);

    // Mr. Mime JTG 58 Mimic: my hand into my deck, I draw a card per card of theirs.
    let mut s = setup(armed(print("JTG", "58")), InPlay::new(kangaskhan(), 0));
    s.players[0].hand = vec![water(), fire()];
    s.players[1].hand = vec![water(), fire(), ultra_ball()];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(logged(&game, EventKind::Draw)[0], (0, None, 3));
    assert_eq!(game.state.players[0].hand.len(), 3);
    assert_eq!(game.state.players[0].deck.len(), 9);
}

#[test]
fn their_hand_size_condition() {
    // Krookodile BLK 59 Cursed Slug: 120 more with 3 or fewer cards in their hand.
    let krookodile = print("BLK", "59");
    for (n, damage) in [(3, 240), (4, 120)] {
        let game = attacked(krookodile, 1, &vec![water(); n]);
        assert_eq!(hits(&game, 1), vec![(Some(kangaskhan()), damage)], "{n}");
    }
}

fn meddling_memo() -> CardId {
    print("SSP", "181")
}

#[test]
fn meddling_memo_sends_their_hand_under_their_deck_and_they_draw_as_many() {
    let old = vec![fire(), ultra_ball(), mienfoo()];
    let mut s = trainer_base(3);
    s.players[0].hand = vec![meddling_memo()];
    s.players[1].hand = old.clone();
    s.players[1].deck = vec![metal(); 10];
    let mut game = Game::from_state(s.clone(), 1);
    game.step(&Action::PlayTrainer(meddling_memo())).unwrap();
    let opp = &game.state.players[1];
    // They drew 3 cards from the top; the old hand is the bottom of the deck, shuffled.
    assert_eq!(opp.hand, vec![metal(); 3]);
    assert_eq!(opp.deck.len(), 10);
    assert_eq!(sorted(opp.deck[0..3].to_vec()), sorted(old));
    assert_eq!(logged(&game, EventKind::Draw), vec![(1, None, 3)]);
    assert_eq!(logged(&game, EventKind::Shuffle), vec![(1, None, 0)]);
    assert!(game.state.players[0].discard.contains(&meddling_memo()));

    // An empty hand: nothing is shuffled, so nothing is drawn.
    s.players[1].hand.clear();
    let mut game = Game::from_state(s, 1);
    game.step(&Action::PlayTrainer(meddling_memo())).unwrap();
    assert!(logged(&game, EventKind::Draw).is_empty());
    assert!(logged(&game, EventKind::Shuffle).is_empty());
    assert_eq!(game.state.players[1].deck.len(), 10);
}

#[test]
fn tongue_pull_benches_up_to_two_basic_pokemon_from_their_hand() {
    // Lickitung TEF 124 Tongue Pull: their hand is revealed; up to 2 Basic Pokémon found there go
    // onto THEIR Bench (public Bench events); the rest stays.
    let theirs = [
        charmander(),
        froakie(),
        ultra_ball(),
        luxray(),
        charmander(),
    ];
    let mut game = before(print("TEF", "124"), &theirs);
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(logged(&game, EventKind::Reveal).len(), 5);
    assert_eq!(
        options(&game),
        (sorted(vec![charmander(), froakie()]), true)
    );
    assert_eq!(prompt(&game).0, PromptKind::ChooseFromOppHand);
    game.step(&Action::ChooseCard(froakie())).unwrap();
    game.step(&Action::ChooseCard(charmander())).unwrap();
    // Two taken: the attack is over.
    let bench: Vec<_> = game.state.players[1]
        .bench
        .iter()
        .map(|m| m.top_card())
        .collect();
    assert_eq!(bench, vec![froakie(), charmander()]);
    assert_eq!(
        hand_of(&game, 1),
        sorted(vec![charmander(), ultra_ball(), luxray()])
    );
    assert_eq!(logged(&game, EventKind::Bench).len(), 2);
    assert_eq!(game.state.turn, 4);
    // Done takes fewer; no Basic Pokémon in their hand: nothing is asked.
    let mut game = before(print("TEF", "124"), &theirs);
    game.step(&Action::Attack(0)).unwrap();
    game.step(&Action::ChooseCard(charmander())).unwrap();
    game.step(&Action::Done).unwrap();
    assert_eq!(game.state.players[1].bench.len(), 1);
    let game = attacked(print("TEF", "124"), 0, &[ultra_ball(), luxray()]);
    assert!(game.state.players[1].bench.is_empty());
    assert_eq!(game.state.turn, 4);
    // A Bench with one free spot takes one card only.
    let mut s = setup(armed(print("TEF", "124")), InPlay::new(kangaskhan(), 0));
    s.players[1].hand = vec![charmander(), froakie()];
    s.players[1].bench = vec![InPlay::new(charmander(), 0); 4];
    s.players[1].deck = vec![metal(); 10];
    let mut game = Game::from_state(s.clone(), 1);
    game.step(&Action::Attack(0)).unwrap();
    game.step(&Action::ChooseCard(froakie())).unwrap();
    assert_eq!(game.state.players[1].bench.len(), 5);
    assert_eq!(game.state.turn, 4);
    assert!(hand_of(&game, 1).contains(&charmander()));
    // A full Bench: nothing is asked (the hand is only revealed).
    s.players[1].bench = vec![InPlay::new(charmander(), 0); 5];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(game.state.turn, 4);
    assert_eq!(game.state.players[1].bench.len(), 5);
}

fn banette() -> CardId {
    print("JTG", "60")
}

fn boss() -> CardId {
    print("MEG", "114")
}

fn rescue_board() -> CardId {
    print("TEF", "159")
}

/// Everything of player 1's, hand and deck, ascending.
fn all_theirs(game: &Game) -> Vec<CardId> {
    let p = &game.state.players[1];
    sorted([p.hand.clone(), p.deck.clone()].concat())
}

#[test]
fn cursed_words_shuffles_three_cards_of_their_choice_into_their_deck() {
    // Banette JTG 60: THEY pick 3 cards of their own hand; they go into their deck, which is
    // shuffled. Nobody sees which (no Discard or Reveal), and only they see the choices.
    let lightning = energy(Lightning);
    let theirs = [water(), fire(), ultra_ball(), boss(), lightning];
    let mut game = attacked(banette(), 0, &theirs);
    assert_eq!(game.decision_player(), 1);
    assert_eq!(prompt(&game), (PromptKind::OppDiscardsFromHand, 0, 3));
    assert_eq!(options(&game), (sorted(theirs.to_vec()), false));
    assert_eq!(game.observe(0).choices, [0; 64]);
    assert_ne!(game.observe(1).choices, [0; 64]);
    game.step(&Action::ChooseCard(water())).unwrap();
    game.step(&Action::ChooseCard(fire())).unwrap();
    assert_eq!(prompt(&game), (PromptKind::OppDiscardsFromHand, 2, 3));
    assert_eq!(
        options(&game),
        (sorted(vec![ultra_ball(), boss(), lightning]), false)
    );
    // Not shuffled before the last card.
    assert!(logged(&game, EventKind::Shuffle).is_empty());
    game.step(&Action::ChooseCard(ultra_ball())).unwrap();
    assert!(game.state.pending.is_empty() && game.state.effects.is_empty());
    assert_eq!(logged(&game, EventKind::Shuffle), vec![(1, None, 0)]);
    assert!(logged(&game, EventKind::Discard).is_empty());
    assert!(logged(&game, EventKind::Reveal).is_empty());
    // The two cards they kept are still in the hand (one more card came with their turn).
    let hand = &game.state.players[1].hand;
    assert!(hand.contains(&boss()) && hand.contains(&lightning) && hand.len() == 3);
    let mut want = [theirs.to_vec(), vec![metal(); 10]].concat();
    want.sort();
    assert_eq!(all_theirs(&game), want);

    // A hand of 2: both go, and the question ends by itself.
    let mut game = attacked(banette(), 0, &[water(), fire()]);
    game.step(&Action::ChooseCard(fire())).unwrap();
    game.step(&Action::ChooseCard(water())).unwrap();
    assert!(game.state.pending.is_empty() && game.state.effects.is_empty());
    assert_eq!(logged(&game, EventKind::Shuffle).len(), 1);
    assert_eq!(all_theirs(&game).len(), 12);
    // An empty hand: nothing is asked, nothing is shuffled.
    let game = attacked(banette(), 0, &[]);
    assert!(game.state.pending.is_empty() && game.state.effects.is_empty());
    assert!(logged(&game, EventKind::Shuffle).is_empty());
}

fn salazzle() -> CardId {
    print("SCR", "24")
}

fn salandit() -> CardId {
    print("SCR", "23")
}

/// Player 0 attacks with a Salazzle on a Salandit, put on it in turn `played`.
fn sudden_scorching(salandit: CardId, played: u16, theirs: &[CardId]) -> Game {
    let mut mon = evolved(&[salandit, salazzle()], &[fire(), fire()]);
    mon.turn_played = played;
    let mut s = setup(mon, InPlay::new(kangaskhan(), 0));
    s.players[1].hand = theirs.to_vec();
    s.players[1].deck = vec![metal(); 10];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(0)).unwrap();
    game
}

#[test]
fn sudden_scorching_discards_two_more_when_evolved_from_salandit_this_turn() {
    // Salazzle SCR 24: they discard 1 card of their choice; if it evolved from Salandit this
    // turn (turn 3), 2 more.
    let theirs = [water(), fire(), ultra_ball(), boss(), energy(Lightning)];
    let mut game = sudden_scorching(salandit(), 3, &theirs);
    assert_eq!(game.decision_player(), 1);
    assert_eq!(prompt(&game), (PromptKind::OppDiscardsFromHand, 0, 1));
    game.step(&Action::ChooseCard(water())).unwrap();
    assert_eq!(game.decision_player(), 1);
    assert_eq!(prompt(&game), (PromptKind::OppDiscardsFromHand, 0, 2));
    assert_eq!(options(&game).0.len(), 4);
    game.step(&Action::ChooseCard(boss())).unwrap();
    game.step(&Action::ChooseCard(fire())).unwrap();
    assert!(game.state.pending.is_empty() && game.state.effects.is_empty());
    assert_eq!(discards(&game, 1), vec![water(), boss(), fire()]);
    assert_eq!(hand_of(&game, 1).len(), 2);

    // The other Salandit print counts as well; a hand of 2 ends after both.
    let mut game = sudden_scorching(print("POR", "15"), 3, &[water(), fire()]);
    game.step(&Action::ChooseCard(water())).unwrap();
    game.step(&Action::ChooseCard(fire())).unwrap();
    assert!(game.state.pending.is_empty() && game.state.effects.is_empty());
    assert_eq!(discards(&game, 1).len(), 2);

    // Evolved in an earlier turn: only 1 card.
    let mut game = sudden_scorching(salandit(), 1, &theirs);
    game.step(&Action::ChooseCard(water())).unwrap();
    assert!(game.state.pending.is_empty() && game.state.effects.is_empty());
    assert_eq!(discards(&game, 1), vec![water()]);
    // Evolved this turn from something else: 1 card.
    let mut game = sudden_scorching(charmander(), 3, &theirs);
    game.step(&Action::ChooseCard(water())).unwrap();
    assert!(game.state.pending.is_empty() && game.state.effects.is_empty());
    // An empty hand: nothing happens.
    let game = sudden_scorching(salandit(), 3, &[]);
    assert!(game.state.pending.is_empty() && game.state.effects.is_empty());
    assert!(discards(&game, 1).is_empty());
}

#[test]
fn crushing_pulse_reveals_the_hand_and_discards_every_item_and_tool() {
    // Rotom SSP 61: Reveal, then every Item and Pokémon Tool they hold is discarded.
    let theirs = [
        ultra_ball(),
        rescue_board(),
        boss(),
        water(),
        ultra_ball(),
        fire(),
    ];
    let game = attacked(print("SSP", "61"), 0, &theirs);
    assert!(game.state.pending.is_empty() && game.state.effects.is_empty());
    assert_eq!(logged(&game, EventKind::Reveal).len(), 6);
    assert_eq!(
        sorted(discards(&game, 1)),
        sorted(vec![ultra_ball(), ultra_ball(), rescue_board()])
    );
    assert_eq!(hand_of(&game, 1), sorted(vec![boss(), water(), fire()]));
    // The discards are public.
    assert_eq!(logged(&game, EventKind::Discard).len(), 3);
    // Nothing to discard: the hand is still revealed.
    let game = attacked(print("SSP", "61"), 0, &[boss(), water()]);
    assert_eq!(logged(&game, EventKind::Reveal).len(), 2);
    assert!(discards(&game, 1).is_empty());
    assert_eq!(hand_of(&game, 1).len(), 2);
    // An empty hand: nothing happens.
    let game = attacked(print("SSP", "61"), 0, &[]);
    assert!(logged(&game, EventKind::Reveal).is_empty());
    assert!(discards(&game, 1).is_empty());
}

#[test]
fn gothitelle_reshuffles_the_opponents_hand_and_draws_three() {
    let gothitelle = print("WHT", "43");
    let mut s = ability_base();
    s.players[0].active = Some(InPlay::new(gothitelle, 0));
    s.players[0].bench = vec![InPlay::new(gothitelle, 0)];
    s.players[0].hand = vec![fire()];
    s.players[1].hand = vec![fire(), energy(Water), fire(), energy(Water), fire()];
    let mut game = Game::from_state(s.clone(), 1);
    assert!(!can_use(&game, Slot::Bench(0)));
    game.step(&use_ability(Slot::Active)).unwrap();
    // Their 5 cards went into the deck (10 + 5), then 3 were drawn.
    assert_eq!(game.state.players[1].hand.len(), 3);
    assert_eq!(game.state.players[1].deck.len(), 12);
    assert_eq!(game.state.players[0].hand, vec![fire()]);
    assert!(!can_use(&game, Slot::Active));
    // An empty hand still draws 3.
    s.players[1].hand.clear();
    let mut game = Game::from_state(s, 1);
    game.step(&use_ability(Slot::Active)).unwrap();
    assert_eq!(game.state.players[1].hand.len(), 3);
}

/// Tyranitar JTG 95 (Stage 2): Daunting Gaze.
fn tyranitar() -> CardId {
    print("JTG", "95")
}

/// Team Rocket's Arbok DRI 113 (Stage 1): Potent Glare.
fn arbok() -> CardId {
    print("DRI", "113")
}

#[test]
fn daunting_gaze_stops_items_from_the_hand() {
    let (ultra_ball, boss, helmet, cover, lively) = (
        ultra_ball(),
        print("MEG", "114"),
        print("TWM", "158"),
        print("SCR", "129"),
        print("SSP", "180"),
    );
    let board = |active: CardId, bench: Vec<InPlay>| {
        let mut s = ability_base();
        s.players[0].hand = vec![ultra_ball, boss, helmet, cover, lively, water(), water()];
        s.players[1].active = Some(InPlay::new(active, 0));
        s.players[1].bench = bench;
        Game::from_state(s, 1)
    };
    let playable = |game: &Game| {
        let acts = game.legal_actions();
        [
            acts.contains(&Action::PlayTrainer(ultra_ball)),
            acts.contains(&Action::PlayBasic(cover)),
            acts.contains(&Action::PlayTrainer(boss)),
            acts.contains(&Action::PlayTrainer(lively)),
            acts.contains(&Action::AttachTool {
                card: helmet,
                target: Slot::Active,
            }),
        ]
    };
    let bench = || vec![InPlay::new(froakie(), 0)];
    assert_eq!(playable(&board(charmander(), bench())), [true; 5]);
    // Tyranitar in the Active Spot: no Item, fossils included; Supporter, Stadium and Tool yes.
    assert_eq!(
        playable(&board(tyranitar(), bench())),
        [false, false, true, true, true]
    );
    // On the Bench, or with its Ability off (Pyroduct switches off Evolution Pokémon): no lock.
    let game = board(charmander(), vec![InPlay::new(tyranitar(), 0)]);
    assert_eq!(playable(&game), [true; 5]);
    let mut game = board(tyranitar(), bench());
    game.state.stadium = Some((print("DLR", "94"), 1));
    assert!(playable(&game)[0]);
    // Their own Tyranitar does not stop them.
    let mut s = ability_base();
    s.players[0].active = Some(InPlay::new(tyranitar(), 0));
    s.players[0].hand = vec![ultra_ball, water(), water()];
    let game = Game::from_state(s, 1);
    assert!(
        game.legal_actions()
            .contains(&Action::PlayTrainer(ultra_ball))
    );
}

#[test]
fn potent_glare_stops_pokemon_with_abilities_except_team_rockets() {
    // Meowth ex POR 62 (Basic, Ability), Froakie (no Ability), Drakloak TWM 129 (Stage 1, Ability)
    // onto Dreepy TWM 128, Team Rocket's Mewtwo ex DRI 81 (Basic, Ability, Team Rocket's), Torracat
    // TEF 33 (Stage 1, no Ability) onto Litten TEF 32.
    let (meowth, drakloak, mewtwo, torracat) = (
        print("POR", "62"),
        print("TWM", "129"),
        print("DRI", "81"),
        print("TEF", "33"),
    );
    let (dreepy, litten) = (print("TWM", "128"), print("TEF", "32"));
    let board = |active: CardId| {
        let mut s = ability_base();
        s.players[0].hand = vec![meowth, froakie(), drakloak, mewtwo, torracat];
        s.players[0].bench = vec![InPlay::new(dreepy, 0), InPlay::new(litten, 0)];
        s.players[1].active = Some(InPlay::new(active, 0));
        Game::from_state(s, 1)
    };
    let offered = |game: &Game| {
        let acts = game.legal_actions();
        [
            acts.contains(&Action::PlayBasic(meowth)),
            acts.contains(&Action::PlayBasic(froakie())),
            acts.contains(&Action::Evolve {
                card: drakloak,
                target: Slot::Bench(0),
            }),
            acts.contains(&Action::PlayBasic(mewtwo)),
            acts.contains(&Action::Evolve {
                card: torracat,
                target: Slot::Bench(1),
            }),
        ]
    };
    assert_eq!(offered(&board(charmander())), [true; 5]);
    // Arbok in the Active Spot: nothing with an Ability, except Team Rocket's Mewtwo ex.
    assert_eq!(offered(&board(arbok())), [false, true, false, true, true]);
    // On the Bench it does nothing.
    let mut game = board(charmander());
    game.state.players[1].bench = vec![InPlay::new(arbok(), 0)];
    assert_eq!(offered(&game), [true; 5]);
}

/// Player 0 attacks with `attack` of `attacker`, the coins forced to `coins` (true = heads); their
/// hand is `theirs`.
fn flipped(attacker: CardId, attack: u8, theirs: &[CardId], coins: &[bool]) -> Game {
    let mut s = setup(armed(attacker), InPlay::new(kangaskhan(), 0));
    s.players[1].hand = theirs.to_vec();
    s.players[1].deck = vec![metal(); 10];
    let mut game = Game::from_state(s, 0);
    game.force_coins(coins);
    game.step(&Action::Attack(attack)).unwrap();
    game
}

/// `n` coins, the first `heads` of them heads.
fn heads_first(n: usize, heads: usize) -> Vec<bool> {
    (0..n).map(|i| i < heads).collect()
}

fn hand_of_three() -> Vec<CardId> {
    vec![ultra_ball(), fire(), energy(Lightning)]
}

#[test]
fn flip_three_coins_discards_random_cards_from_their_hand_per_heads() {
    // Sharpedo TEF 43 Chew Off (index 0, 50): each heads, a random card of their hand is discarded.
    let sharpedo = print("TEF", "43");
    for h in 0..=3 {
        let game = flipped(sharpedo, 0, &hand_of_three(), &heads_first(3, h));
        let pl = &game.state.players[1];
        assert_eq!(pl.discard.len(), h, "{h} heads");
        // They drew a Metal Energy at the start of their turn.
        assert_eq!(pl.hand.len(), 3 - h + 1);
        assert_eq!(logged(&game, EventKind::Discard).len(), h);
    }
    // An empty hand: nothing to discard.
    let game = flipped(sharpedo, 0, &[], &[true; 3]);
    assert!(game.state.players[1].discard.is_empty());
}

#[test]
fn flip_three_coins_shuffles_chosen_cards_of_their_revealed_hand_into_their_deck() {
    // Watchog CRI 71 Snap Inspection (index 0): any heads reveals their hand, then per heads I
    // choose one of its cards and it is shuffled into their deck.
    let watchog = print("CRI", "71");
    for h in 0..=3 {
        let mut game = flipped(watchog, 0, &hand_of_three(), &heads_first(3, h));
        let mut chosen = Vec::new();
        for _ in 0..h {
            assert_eq!(game.decision_player(), 0);
            // Any card of their hand; a card is a must, no `Done`.
            let hand = sorted(game.state.players[1].hand.clone());
            assert_eq!(options(&game), (hand.clone(), false));
            game.step(&Action::ChooseCard(hand[0])).unwrap();
            chosen.push(hand[0]);
        }
        let pl = &game.state.players[1];
        assert_eq!(pl.hand.len(), 3 - h + 1, "{h} heads");
        assert_eq!(pl.deck.len(), 10 + h - 1);
        assert_eq!(game.state.turn, 4);
        // The chosen cards went into their deck, then they drew its top card for their turn.
        let mut deck_before_draw = pl.deck.clone();
        deck_before_draw.push(*pl.hand.last().unwrap());
        let mut want = vec![metal(); 10];
        want.extend(&chosen);
        assert_eq!(sorted(deck_before_draw), sorted(want));
        // Nothing is revealed on no heads.
        assert_eq!(logged(&game, EventKind::Reveal).is_empty(), h == 0);
    }
    // Fewer cards than heads: the hand is emptied, nothing more is asked.
    let mut game = flipped(watchog, 0, &[fire()], &[true; 3]);
    assert_eq!(options(&game), (vec![fire()], false));
    game.step(&Action::ChooseCard(fire())).unwrap();
    assert_eq!(game.state.turn, 4);
    assert_eq!(game.state.players[1].hand.len(), 1);
}

#[test]
fn flip_until_tails_shuffles_random_cards_of_their_hand_into_their_deck() {
    // Houndstone MEG 66 Horrifying Bite (index 0, 30): each heads, a random card of their hand is
    // revealed and shuffled into their deck.
    let houndstone = print("MEG", "66");
    for h in 0..=2 {
        let game = flipped(houndstone, 0, &hand_of_three(), &heads_first(h + 1, h));
        let pl = &game.state.players[1];
        assert_eq!(pl.hand.len(), 3 - h + 1, "{h} heads");
        assert_eq!(pl.deck.len(), 10 + h - 1);
        assert_eq!(logged(&game, EventKind::Reveal).len(), h);
    }
    // An empty hand: nothing is revealed.
    let game = flipped(houndstone, 0, &[], &[true, true, false]);
    assert!(logged(&game, EventKind::Reveal).is_empty());
}

fn tyme() -> CardId {
    print("SSP", "190")
}

/// Froakie CRI 20 has 70 HP; the first card named Froakie (TWM 56) has 60.
fn froakie_70() -> CardId {
    print("CRI", "20")
}

/// Tyme: the owner names a Pokémon of their hand (face down: only the name is public), then the
/// OPPONENT guesses its HP; right, they draw 4, wrong, the owner draws 4. It goes back to the hand.
#[test]
fn tyme_lets_the_opponent_guess_the_named_pokemons_hp() {
    // No Pokémon in the hand: it can't be played.
    let mut s = trainer_base(3);
    s.players[0].hand = vec![tyme(), water()];
    assert!(!can_play(&Game::from_state(s.clone(), 1), tyme()));

    s.players[0].hand = vec![tyme(), froakie_70(), charmander(), water()];
    let make = || Game::from_state(s.clone(), 1);
    let mut game = make();
    play_trainer(&mut game, tyme());
    // The owner picks one of their Pokémon.
    assert_eq!(game.state.pending.last().map(|p| p.player), Some(0));
    assert_eq!(prompt(&game).0, PromptKind::HandToDeckTop);
    assert_eq!(
        options(&game),
        (sorted(vec![froakie_70(), charmander()]), false)
    );
    game.step(&Action::ChooseCard(froakie_70())).unwrap();
    // It leaves the hand; the opponent guesses the HP in tens (10 to 600).
    assert_eq!(
        sorted(game.state.players[0].hand.clone()),
        sorted(vec![charmander(), water()])
    );
    assert_eq!(game.state.pending.last().map(|p| p.player), Some(1));
    assert_eq!(prompt(&game), (PromptKind::ChooseMode, 0, 1));
    let guesses: Vec<Action> = (1..=60).map(Action::ChooseNumber).collect();
    assert_eq!(game.legal_actions(), guesses);
    game.step(&Action::ChooseNumber(7)).unwrap();
    // Right: they draw 4; it is revealed and goes back to the hand.
    assert!(in_main(&game));
    assert_eq!(game.state.players[1].hand.len(), 4);
    assert_eq!(
        sorted(game.state.players[0].hand.clone()),
        sorted(vec![froakie_70(), charmander(), water()])
    );
    let named = find_by_name("Froakie");
    assert_ne!(named, Some(froakie_70()));
    assert_eq!(
        logged(&game, EventKind::Reveal),
        vec![(0, named, 0), (0, Some(froakie_70()), 0)]
    );
    assert_eq!(logged(&game, EventKind::Draw), vec![(1, None, 4)]);
    assert_eq!(
        logged(&game, EventKind::ToHand),
        vec![(0, Some(froakie_70()), 0)]
    );
    assert_eq!(game.state.players[0].discard, vec![tyme()]);

    // Wrong (60, the first Froakie's HP): the owner draws 4, the opponent nothing.
    let mut game = make();
    play_trainer(&mut game, tyme());
    game.step(&Action::ChooseCard(froakie_70())).unwrap();
    game.step(&Action::ChooseNumber(6)).unwrap();
    assert!(in_main(&game));
    assert_eq!(game.state.players[0].hand.len(), 3 + 4);
    assert!(game.state.players[1].hand.is_empty());
    assert_eq!(logged(&game, EventKind::Draw), vec![(0, None, 4)]);
}
