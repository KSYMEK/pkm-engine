//! Trainers that search the deck for cards: Ultra Ball, Buddy-Buddy Poffin, Dawn, Cyrano, Brock's Scouting,
//! Team Rocket's Petrel, Pokégear.

use pkm_engine::actions::Action;
use pkm_engine::cards::{CardId, EnergyType};
use pkm_engine::deck::Deck;
use pkm_engine::game::Game;
use pkm_engine::state::{EventKind, InPlay};
use pkm_engine::testing::{energy, finish_setup, in_main, logged, print};
use std::fs;

use crate::common::{
    can_play, charmander, froakie, last_kind, play_trainer, sorted, trainer_base, trainer_options,
    water,
};

fn ultra_ball() -> CardId {
    print("MEG", "131")
}

fn poke_pad() -> CardId {
    print("ASC", "198")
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

fn dawn() -> CardId {
    print("PFL", "87")
}

/// Stage 1.
fn charmeleon() -> CardId {
    print("PFL", "12")
}

/// Stage 2.
fn blaziken() -> CardId {
    print("DRI", "42")
}

#[test]
fn ultra_ball_discards_two_then_searches() {
    let fire = energy(EnergyType::Fire);
    let mut s = trainer_base(3);
    s.players[0].hand = vec![ultra_ball(), fire, fire, charmander()];
    s.players[0].deck.push(charmeleon());
    let mut game = Game::from_state(s, 1);

    game.step(&Action::PlayTrainer(ultra_ball())).unwrap();
    assert_eq!(game.state.events[0].kind, EventKind::PlayTrainer);
    assert_eq!(
        trainer_options(&game),
        (sorted(vec![fire, charmander()]), false)
    );
    game.step(&Action::ChooseCard(fire)).unwrap();
    game.step(&Action::ChooseCard(fire)).unwrap();
    assert_eq!(
        game.legal_actions(),
        vec![Action::ChooseCard(charmeleon()), Action::Done]
    );
    game.step(&Action::ChooseCard(charmeleon())).unwrap();

    assert!(in_main(&game));
    let p = &game.state.players[0];
    assert_eq!(p.hand, vec![charmander(), charmeleon()]);
    assert_eq!(
        sorted(p.discard.clone()),
        sorted(vec![ultra_ball(), fire, fire])
    );
    assert_eq!(p.deck.len(), 10);
    // "reveal it": the found card is public.
    let reveal = game
        .state
        .events
        .iter()
        .find(|e| e.kind == EventKind::Reveal)
        .unwrap();
    assert_eq!((reveal.card, reveal.private_to), (Some(charmeleon()), None));
    assert_eq!(last_kind(&game), EventKind::Shuffle);
}

#[test]
fn ultra_ball_needs_two_other_cards() {
    let mut s = trainer_base(3);
    s.players[0].hand = vec![ultra_ball(), charmander()];
    assert!(!can_play(&Game::from_state(s.clone(), 1), ultra_ball()));
    // A second copy counts as another card.
    s.players[0].hand.push(ultra_ball());
    assert!(can_play(&Game::from_state(s.clone(), 1), ultra_ball()));
    // No Items under an Item lock.
    s.item_lock_turn[0] = 3;
    assert!(!can_play(&Game::from_state(s, 1), ultra_ball()));
}

#[test]
fn search_with_no_candidates_finishes() {
    // A Pokémon ex has a Rule Box, so Poké Pad cannot find it either.
    let lucario_ex = print("SCR", "82");
    for deck in [vec![water(); 10], vec![water(), lucario_ex, water()]] {
        let mut s = trainer_base(3);
        s.players[0].hand = vec![poke_pad(), charmander()];
        s.players[0].deck = deck.clone();
        let mut game = Game::from_state(s, 1);
        game.step(&Action::PlayTrainer(poke_pad())).unwrap();
        // The deck is hidden: the search still asks, with only `Done`, so a match is not leaked.
        assert_eq!(game.legal_actions(), vec![Action::Done]);
        game.step(&Action::Done).unwrap();
        assert!(in_main(&game));
        let p = &game.state.players[0];
        assert_eq!(p.hand, vec![charmander()]);
        assert_eq!(sorted(p.deck.clone()), sorted(deck));
        assert_eq!(last_kind(&game), EventKind::Shuffle);
    }
}

#[test]
fn poffin_respects_bench_space() {
    let mut s = trainer_base(3);
    s.players[0].hand = vec![poffin()];
    s.players[0].bench = vec![InPlay::new(charmander(), 0); 4];
    s.players[0]
        .deck
        .extend([froakie(), froakie(), charmander()]);
    let mut game = Game::from_state(s, 1);
    game.step(&Action::PlayTrainer(poffin())).unwrap();
    // Charmander has 80 HP.
    assert_eq!(
        game.legal_actions(),
        vec![Action::ChooseCard(froakie()), Action::Done]
    );
    game.step(&Action::ChooseCard(froakie())).unwrap();
    assert!(in_main(&game));
    let p = &game.state.players[0];
    assert_eq!(p.bench.len(), 5);
    assert_eq!(p.bench[4].cards, vec![froakie()]);
    assert_eq!(p.bench[4].turn_played, 3);
    assert!(p.deck.contains(&froakie()));

    // With room, up to 2.
    let mut s = trainer_base(3);
    s.players[0].hand = vec![poffin()];
    s.players[0].deck.extend([froakie(), froakie(), froakie()]);
    let mut game = Game::from_state(s, 1);
    game.step(&Action::PlayTrainer(poffin())).unwrap();
    game.step(&Action::ChooseCard(froakie())).unwrap();
    game.step(&Action::ChooseCard(froakie())).unwrap();
    assert!(in_main(&game));
    assert_eq!(game.state.players[0].bench.len(), 2);

    // A full bench cannot play it at all.
    let mut s = trainer_base(3);
    s.players[0].hand = vec![poffin()];
    s.players[0].bench = vec![InPlay::new(charmander(), 0); 5];
    assert!(!can_play(&Game::from_state(s, 1), poffin()));
}

#[test]
fn dawn_takes_one_of_each_stage() {
    let mut s = trainer_base(3);
    s.players[0].hand = vec![dawn()];
    s.players[0]
        .deck
        .extend([charmander(), froakie(), charmeleon(), blaziken()]);
    let mut game = Game::from_state(s, 1);
    game.step(&Action::PlayTrainer(dawn())).unwrap();
    assert_eq!(
        trainer_options(&game),
        (
            sorted(vec![charmander(), froakie(), charmeleon(), blaziken()]),
            true
        )
    );
    game.step(&Action::ChooseCard(charmeleon())).unwrap();
    assert_eq!(
        trainer_options(&game),
        (sorted(vec![charmander(), froakie(), blaziken()]), true)
    );
    game.step(&Action::ChooseCard(froakie())).unwrap();
    assert_eq!(
        game.legal_actions(),
        vec![Action::ChooseCard(blaziken()), Action::Done]
    );
    game.step(&Action::ChooseCard(blaziken())).unwrap();

    assert!(in_main(&game));
    let p = &game.state.players[0];
    assert_eq!(
        sorted(p.hand.clone()),
        sorted(vec![charmeleon(), froakie(), blaziken()])
    );
    assert!(p.deck.contains(&charmander()));
    let reveals = game
        .state
        .events
        .iter()
        .filter(|e| e.kind == EventKind::Reveal && e.private_to.is_none())
        .count();
    assert_eq!(reveals, 3);
    assert_eq!(last_kind(&game), EventKind::Shuffle);
}

#[test]
fn cards_conserved_during_effect() {
    let text = fs::read_to_string("decks/vanilla-fire.txt").unwrap();
    let mut deck = Deck::parse(&text).unwrap();
    let fire = energy(EnergyType::Fire);
    for _ in 0..4 {
        let pos = deck.cards.iter().position(|&c| c == fire).unwrap();
        deck.cards[pos] = ultra_ball();
    }
    let mut game = Game::new(&deck, &deck, 7).unwrap();
    finish_setup(&mut game);
    let me = game.state.current;
    {
        // Ultra Ball and two other cards in hand; moving cards between zones keeps the total.
        let pl = &mut game.state.players[me];
        if !pl.hand.contains(&ultra_ball()) {
            let pos = pl.deck.iter().position(|&c| c == ultra_ball()).unwrap();
            let c = pl.deck.remove(pos);
            pl.hand.push(c);
        }
        while pl.hand.len() < 3 {
            let c = pl.deck.pop().unwrap();
            pl.hand.push(c);
        }
    }
    let conserved = |g: &Game| (0..2).all(|p| g.state.cards_of(p).len() == 60);
    game.step(&Action::PlayTrainer(ultra_ball())).unwrap();
    let mut decisions = 0;
    while !game.state.effects.is_empty() {
        assert!(conserved(&game));
        let action = game.legal_actions()[0].clone();
        game.step(&action).unwrap();
        decisions += 1;
    }
    assert!(conserved(&game));
    assert_eq!(decisions, 3); // two discards and the search
}

#[test]
fn cyrano_finds_up_to_three_pokemon_ex() {
    let cyrano = print("SSP", "170");
    let (latias, kangaskhan, meowth) =
        (print("SSP", "76"), print("MEG", "104"), print("POR", "62"));
    let mut s = trainer_base(3);
    s.players[0].hand = vec![cyrano];
    s.players[0].deck = vec![latias, kangaskhan, charmander(), meowth];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::PlayTrainer(cyrano)).unwrap();
    assert_eq!(
        trainer_options(&game),
        (sorted(vec![latias, kangaskhan, meowth]), true)
    );
    for c in [latias, kangaskhan, meowth] {
        game.step(&Action::ChooseCard(c)).unwrap();
    }
    assert!(in_main(&game));
    let p = &game.state.players[0];
    assert_eq!(p.hand, vec![latias, kangaskhan, meowth]);
    assert_eq!(p.deck, vec![charmander()]);
    let reveals: Vec<_> = game
        .state
        .events
        .iter()
        .filter(|e| e.kind == EventKind::Reveal && e.private_to.is_none())
        .map(|e| e.card)
        .collect();
    assert_eq!(reveals, vec![Some(latias), Some(kangaskhan), Some(meowth)]);
    assert_eq!(logged(&game, EventKind::Shuffle), vec![(0, None, 0)]);
}

fn fire() -> CardId {
    energy(EnergyType::Fire)
}

fn brocks_scouting() -> CardId {
    print("JTG", "146")
}

fn petrel() -> CardId {
    print("DRI", "176")
}

fn hilda() -> CardId {
    print("WHT", "84")
}

fn pokegear() -> CardId {
    print("SVI", "186")
}

fn public_reveals(game: &Game) -> Vec<CardId> {
    let events = game.state.events.iter();
    let public = events.filter(|e| e.kind == EventKind::Reveal && e.private_to.is_none());
    sorted(public.filter_map(|e| e.card).collect())
}

#[test]
fn brocks_scouting_two_basics_or_one_evolution() {
    let mut s = trainer_base(3);
    s.players[0].hand = vec![brocks_scouting()];
    s.players[0].deck = vec![
        water(),
        charmeleon(),
        froakie(),
        blaziken(),
        charmander(),
        water(),
    ];
    let deck = sorted(s.players[0].deck.clone());

    // Mode 0: up to two Basic Pokémon.
    let mut game = Game::from_state(s.clone(), 1);
    play_trainer(&mut game, brocks_scouting());
    assert_eq!(game.legal_actions().len(), 2);
    game.step(&Action::ChooseNumber(0)).unwrap();
    assert_eq!(
        trainer_options(&game),
        (sorted(vec![froakie(), charmander()]), true)
    );
    game.step(&Action::ChooseCard(froakie())).unwrap();
    assert_eq!(trainer_options(&game), (vec![charmander()], true));
    game.step(&Action::ChooseCard(charmander())).unwrap();
    // The mode took its two: the other mode never ran and the deck was shuffled.
    assert!(in_main(&game));
    let p = &game.state.players[0];
    assert_eq!(
        sorted(p.hand.clone()),
        sorted(vec![froakie(), charmander()])
    );
    assert_eq!(p.deck.len(), 4);
    assert_eq!(public_reveals(&game), sorted(vec![froakie(), charmander()]));
    assert_eq!(logged(&game, EventKind::Shuffle).len(), 1);

    // Mode 1: one Evolution Pokémon (Stage 1 or Stage 2), no Basic.
    let mut game = Game::from_state(s.clone(), 1);
    play_trainer(&mut game, brocks_scouting());
    game.step(&Action::ChooseNumber(1)).unwrap();
    assert_eq!(
        trainer_options(&game),
        (sorted(vec![charmeleon(), blaziken()]), true)
    );
    game.step(&Action::ChooseCard(blaziken())).unwrap();
    assert!(in_main(&game));
    let p = &game.state.players[0];
    assert_eq!(p.hand, vec![blaziken()]);
    assert_eq!(p.deck.len(), 5);
    assert_eq!(public_reveals(&game), vec![blaziken()]);

    // Done takes nothing, and still shuffles.
    let mut game = Game::from_state(s.clone(), 1);
    play_trainer(&mut game, brocks_scouting());
    game.step(&Action::ChooseNumber(1)).unwrap();
    game.step(&Action::Done).unwrap();
    assert!(in_main(&game));
    assert!(game.state.players[0].hand.is_empty());
    assert_eq!(sorted(game.state.players[0].deck.clone()), deck);

    // The deck is hidden: with no match both modes are still offered, with only `Done`.
    s.players[0].deck = vec![water(); 3];
    let mut game = Game::from_state(s.clone(), 1);
    play_trainer(&mut game, brocks_scouting());
    assert_eq!(game.legal_actions().len(), 2);
    game.step(&Action::ChooseNumber(0)).unwrap();
    assert_eq!(game.legal_actions(), vec![Action::Done]);
    // An empty deck: no mode does anything, the card is just spent.
    s.players[0].deck.clear();
    let mut game = Game::from_state(s, 1);
    assert!(can_play(&game, brocks_scouting()));
    play_trainer(&mut game, brocks_scouting());
    assert!(in_main(&game));
}

#[test]
fn petrel_and_hilda_search() {
    let mut s = trainer_base(3);
    s.players[0].hand = vec![petrel(), hilda()];
    s.players[0].deck = vec![
        water(),
        judge(),
        charmeleon(),
        ultra_ball(),
        fire(),
        charmander(),
    ];
    // Petrel: a Trainer card, revealed.
    let mut game = Game::from_state(s.clone(), 1);
    play_trainer(&mut game, petrel());
    assert_eq!(
        trainer_options(&game),
        (sorted(vec![judge(), ultra_ball()]), true)
    );
    game.step(&Action::ChooseCard(judge())).unwrap();
    assert!(in_main(&game));
    assert_eq!(game.state.players[0].hand, vec![hilda(), judge()]);
    assert_eq!(public_reveals(&game), vec![judge()]);
    assert_eq!(logged(&game, EventKind::Shuffle).len(), 1);

    // Hilda: one Evolution and one Energy, each once.
    let mut game = Game::from_state(s.clone(), 1);
    play_trainer(&mut game, hilda());
    assert_eq!(
        trainer_options(&game),
        (sorted(vec![charmeleon(), fire(), water()]), true)
    );
    game.step(&Action::ChooseCard(charmeleon())).unwrap();
    assert_eq!(
        trainer_options(&game),
        (sorted(vec![fire(), water()]), true)
    );
    game.step(&Action::ChooseCard(fire())).unwrap();
    assert!(in_main(&game));
    let p = &game.state.players[0];
    assert_eq!(
        sorted(p.hand.clone()),
        sorted(vec![petrel(), charmeleon(), fire()])
    );
    assert_eq!(p.deck.len(), 4);
    assert_eq!(public_reveals(&game), sorted(vec![charmeleon(), fire()]));
    assert_eq!(logged(&game, EventKind::Shuffle).len(), 1);
}

#[test]
fn pokegear_finds_a_supporter_in_the_top_seven() {
    let mut s = trainer_base(3);
    s.players[0].hand = vec![pokegear()];
    // Bottom..top: the Lillie lies below the seven cards looked at.
    s.players[0].deck = vec![
        lillie(),
        fire(),
        charmander(),
        froakie(),
        judge(),
        water(),
        fire(),
        dawn(),
    ];
    let reveal = EventKind::Reveal as i32 + 1;
    let seen = |game: &Game, player: usize| {
        let rows = game.observe(player).events;
        rows.iter().filter(|r| r[0] == reveal).count()
    };
    let mut game = Game::from_state(s.clone(), 1);
    play_trainer(&mut game, pokegear());
    // Seven private Reveals: mine only.
    let private = game.state.events.iter();
    let private = private.filter(|e| e.kind == EventKind::Reveal && e.private_to == Some(0));
    assert_eq!(private.count(), 7);
    assert_eq!((seen(&game, 0), seen(&game, 1)), (7, 0));
    assert_eq!(game.observe(1).choices, [0; 64]);
    assert_eq!(
        trainer_options(&game),
        (sorted(vec![judge(), dawn()]), true)
    );
    game.step(&Action::ChooseCard(dawn())).unwrap();
    assert!(in_main(&game));
    let p = &game.state.players[0];
    assert_eq!(p.hand, vec![dawn()]);
    assert_eq!(p.deck.len(), 7);
    assert_eq!(public_reveals(&game), vec![dawn()]);
    assert_eq!(logged(&game, EventKind::Shuffle).len(), 1);
    // The card below the top seven stayed in the deck.
    assert!(p.deck.contains(&lillie()));

    // "May": Done takes nothing, and the cards are shuffled back.
    let mut game = Game::from_state(s.clone(), 1);
    play_trainer(&mut game, pokegear());
    game.step(&Action::Done).unwrap();
    assert!(in_main(&game));
    assert_eq!(game.state.players[0].deck.len(), 8);
    assert!(public_reveals(&game).is_empty());

    // An empty deck: it can't be played.
    s.players[0].deck.clear();
    assert!(!can_play(&Game::from_state(s, 1), pokegear()));
}
