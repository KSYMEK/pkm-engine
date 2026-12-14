//! `Game::determinize`: a new deal of the hidden cards that keeps what the player sees.

use std::collections::BTreeSet;
use std::fs;

use crate::common::{play_trainer, trainer_base, water};
use pkm_engine::actions::Action;
use pkm_engine::deck::Deck;
use pkm_engine::game::Game;
use pkm_engine::observe::effect_prompt;
use pkm_engine::testing::print;
use rand::{RngExt, SeedableRng};
use rand_chacha::ChaCha8Rng;

const META: [&str; 16] = [
    "alakazam",
    "basic-box",
    "crustle",
    "dhelmise",
    "dragapult-blaziken",
    "dragapult",
    "festival-lead",
    "honchkrow",
    "hydrapple",
    "lopunny-dudunsparce",
    "mega-excadrill",
    "mega-lucario",
    "mega-rayquaza",
    "ns-zoroark",
    "slowking",
    "talonflame-dusknoir",
];

fn meta(name: &str) -> Deck {
    let text = fs::read_to_string(format!("decks/meta/{name}.txt")).unwrap();
    Deck::parse(&text).unwrap()
}

fn sorted(mut cards: Vec<u16>) -> Vec<u16> {
    cards.sort();
    cards
}

/// The opponent's hidden cards in order: hand, deck, Prize cards.
fn hidden_of(game: &Game, player: usize) -> Vec<u16> {
    let (hand, prizes, deck) = game.hidden(player);
    [hand, deck, prizes].concat()
}

/// 1000 random mid-game positions of the meta decks: the decider's observation (hand, known deck
/// top, a searched deck, revealed cards, zone sizes) and legal actions stay; each player keeps
/// their cards; the opponent's hidden cards get a new deal; the same seed gives the same deal.
#[test]
fn determinize_keeps_what_the_decider_sees() {
    let mut rng = ChaCha8Rng::seed_from_u64(0);
    let (mut checked, mut redealt) = (0, 0);
    let mut prompts = BTreeSet::new();
    let mut g = 0;
    while checked < 1000 {
        let (a, b) = (meta(META[g % 16]), meta(META[(g * 7 + 3) % 16]));
        let mut game = Game::new(&a, &b, g as u64).unwrap();
        g += 1;
        while !game.is_over() {
            let legal = game.legal_actions();
            if game.state.turn > 0 && rng.random_bool(0.05) {
                let p = game.decision_player();
                let mut copy = game.clone();
                copy.determinize(p, checked).unwrap();
                assert_eq!(copy.legal_actions(), legal, "game {g}");
                assert_eq!(copy.observe(p), game.observe(p), "game {g}");
                for q in 0..2 {
                    let cards = |x: &Game| sorted(x.state.cards_of(q));
                    assert_eq!(cards(&copy), cards(&game));
                }
                let mut again = game.clone();
                again.determinize(p, checked).unwrap();
                assert_eq!(again.state, copy.state);
                redealt += (hidden_of(&copy, 1 - p) != hidden_of(&game, 1 - p)) as u32;
                prompts.insert(format!("{:?}", effect_prompt(&game.state).map(|q| q.kind)));
                // The new deal plays on.
                let next = &legal[rng.random_range(0..legal.len())];
                copy.step(next).unwrap();
                checked += 1;
            }
            game.step(&legal[rng.random_range(0..legal.len())]).unwrap();
        }
    }
    assert!(
        redealt > 900,
        "only {redealt} new deals of the opponent's cards"
    );
    for kind in ["Some(Search)", "Some(LookTop)"] {
        assert!(prompts.contains(kind), "never checked {kind}: {prompts:?}");
    }
}

#[test]
fn determinize_refuses_the_setup_and_a_bad_player() {
    let deck = meta("dragapult");
    let mut game = Game::new(&deck, &deck, 1).unwrap();
    assert!(game.determinize(0, 1).is_err());
    let before = game.state.clone();
    assert!(game.determinize(2, 1).is_err());
    assert_eq!(game.state, before);
}

/// Tyme: while the opponent guesses, the named Pokémon is face down and only its name is known, so
/// a new deal for the guesser may swap it with a hidden card of the same name; the owner, who saw
/// it, keeps it. The guesser's legal actions and observation stay.
#[test]
fn determinize_deals_tymes_face_down_pokemon_again_for_the_guesser() {
    let (tyme, froakie_70, froakie_60) =
        (print("SSP", "190"), print("CRI", "20"), print("TWM", "56"));
    let mut s = trainer_base(3);
    s.players[0].hand = vec![tyme, froakie_70];
    s.players[0].deck = vec![water(), froakie_60, water()];
    let mut game = Game::from_state(s, 1);
    play_trainer(&mut game, tyme);
    game.step(&Action::ChooseCard(froakie_70)).unwrap();
    assert_eq!(game.decision_player(), 1);
    let held = |g: &Game| g.state.effects.last().unwrap().held.clone();
    let mut seen = BTreeSet::new();
    for seed in 0..20 {
        let mut copy = game.clone();
        copy.determinize(1, seed).unwrap();
        assert_eq!(copy.legal_actions(), game.legal_actions());
        assert_eq!(copy.observe(1), game.observe(1));
        assert_eq!(
            sorted(copy.state.cards_of(0)),
            sorted(game.state.cards_of(0))
        );
        seen.insert(held(&copy)[0]);
        let mut owner = game.clone();
        owner.determinize(0, seed).unwrap();
        assert_eq!(held(&owner), vec![froakie_70]);
    }
    assert_eq!(seen, BTreeSet::from([froakie_70, froakie_60]));
}
