//! Trainers that search the deck for cards: Ultra Ball, Buddy-Buddy Poffin, Dawn, Cyrano, Brock's Scouting,
//! Team Rocket's Petrel, Pokégear.

use pkm_engine::actions::Action;
use pkm_engine::cards::{CardId, EnergyType};
use pkm_engine::deck::Deck;
use pkm_engine::game::Game;
use pkm_engine::observe::token;
use pkm_engine::state::{EventKind, InPlay, Slot};
use pkm_engine::testing::{coin_seed, energy, finish_setup, in_main, logged, print};
use std::fs;

use crate::common::{
    can_play, charmander, froakie, kangaskhan, last_kind, mine, play_trainer, sorted, trainer_base,
    trainer_options, water,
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

fn adventure_lantern() -> CardId {
    print("DLR", "90")
}

fn fighting_gong() -> CardId {
    print("MEG", "116")
}

fn colress_tenacity() -> CardId {
    print("SFA", "57")
}

fn ethans_adventure() -> CardId {
    print("DRI", "165")
}

fn energy_search() -> CardId {
    print("SVI", "172")
}

fn energy_retrieval() -> CardId {
    print("SVI", "171")
}

#[test]
fn adventure_lantern_finds_fire_and_lightning() {
    let (fire, lightning, wat) = (
        energy(EnergyType::Fire),
        energy(EnergyType::Lightning),
        energy(EnergyType::Water),
    );
    let mut s = trainer_base(3);
    s.players[0].hand = vec![adventure_lantern()];
    s.players[0].deck = vec![fire, fire, lightning, wat];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::PlayTrainer(adventure_lantern()))
        .unwrap();
    assert_eq!(
        trainer_options(&game),
        (sorted(vec![fire, lightning]), true)
    );
    game.step(&Action::ChooseCard(fire)).unwrap();
    game.step(&Action::ChooseCard(lightning)).unwrap();
    assert!(in_main(&game));
    assert_eq!(game.state.players[0].hand, vec![fire, lightning]);
    assert_eq!(public_reveals(&game), sorted(vec![fire, lightning]));
    assert_eq!(last_kind(&game), EventKind::Shuffle);
}

#[test]
fn fighting_gong_finds_energy_or_basic() {
    let (fighting, wat) = (energy(EnergyType::Fighting), water());
    let (meditite, medicham) = (print("TEF", "82"), print("TEF", "83"));
    let mut s = trainer_base(3);
    s.players[0].hand = vec![fighting_gong()];
    s.players[0].deck = vec![fighting, meditite, medicham, wat, froakie()];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::PlayTrainer(fighting_gong())).unwrap();
    assert_eq!(
        trainer_options(&game),
        (sorted(vec![fighting, meditite]), true)
    );
    game.step(&Action::ChooseCard(meditite)).unwrap();
    assert!(in_main(&game));
    assert_eq!(game.state.players[0].hand, vec![meditite]);
    assert_eq!(public_reveals(&game), vec![meditite]);
}

#[test]
fn colress_tenacity_finds_stadium_and_energy() {
    let (jamming_tower, neo_upper) = (print("TWM", "153"), print("TEF", "162"));
    let fire = energy(EnergyType::Fire);
    let mut s = trainer_base(3);
    s.players[0].hand = vec![colress_tenacity()];
    s.players[0].deck = vec![jamming_tower, jamming_tower, neo_upper, fire, charmander()];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::PlayTrainer(colress_tenacity())).unwrap();
    assert_eq!(
        trainer_options(&game),
        (sorted(vec![jamming_tower, neo_upper, fire]), true)
    );
    game.step(&Action::ChooseCard(jamming_tower)).unwrap();
    // The Stadium slot is used: only Energy is left.
    assert_eq!(
        trainer_options(&game),
        (sorted(vec![neo_upper, fire]), true)
    );
    game.step(&Action::ChooseCard(neo_upper)).unwrap();
    assert!(in_main(&game));
    assert_eq!(game.state.players[0].hand, vec![jamming_tower, neo_upper]);
    assert_eq!(
        public_reveals(&game),
        sorted(vec![jamming_tower, neo_upper])
    );
    assert_eq!(last_kind(&game), EventKind::Shuffle);
}

#[test]
fn ethans_adventure_finds_three() {
    let (pinsir, cyndaquil) = (print("DRI", "1"), print("DRI", "32"));
    let (fire, wat) = (energy(EnergyType::Fire), water());
    let mut s = trainer_base(3);
    s.players[0].hand = vec![ethans_adventure()];
    // Not found: another Ethan's card that is no Pokémon, Water, a Pokémon of another name.
    s.players[0].deck = vec![
        pinsir,
        cyndaquil,
        fire,
        fire,
        wat,
        charmander(),
        ethans_adventure(),
    ];
    let mut game = Game::from_state(s.clone(), 1);
    game.step(&Action::PlayTrainer(ethans_adventure())).unwrap();
    assert_eq!(
        trainer_options(&game),
        (sorted(vec![pinsir, cyndaquil, fire]), true)
    );
    game.step(&Action::ChooseCard(pinsir)).unwrap();
    game.step(&Action::Done).unwrap();
    assert!(in_main(&game));
    assert_eq!(game.state.players[0].hand, vec![pinsir]);
    assert_eq!(public_reveals(&game), vec![pinsir]);

    // Three cards fill the search.
    let mut game = Game::from_state(s, 1);
    game.step(&Action::PlayTrainer(ethans_adventure())).unwrap();
    for c in [pinsir, cyndaquil, fire] {
        game.step(&Action::ChooseCard(c)).unwrap();
    }
    assert!(in_main(&game));
    assert_eq!(game.state.players[0].hand, vec![pinsir, cyndaquil, fire]);
}

#[test]
fn energy_search_finds_basic_energy() {
    let (fire, neo_upper) = (energy(EnergyType::Fire), print("TEF", "162"));
    let mut s = trainer_base(3);
    s.players[0].hand = vec![energy_search()];
    s.players[0].deck = vec![fire, neo_upper, charmander()];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::PlayTrainer(energy_search())).unwrap();
    assert_eq!(trainer_options(&game), (vec![fire], true));
    game.step(&Action::ChooseCard(fire)).unwrap();
    assert!(in_main(&game));
    assert_eq!(game.state.players[0].hand, vec![fire]);
    assert_eq!(public_reveals(&game), vec![fire]);
    assert_eq!(last_kind(&game), EventKind::Shuffle);
}

#[test]
fn energy_retrieval_takes_two_from_discard() {
    let (fire, neo_upper) = (energy(EnergyType::Fire), print("TEF", "162"));
    let mut s = trainer_base(3);
    s.players[0].hand = vec![energy_retrieval()];
    s.players[0].discard = vec![neo_upper, charmander()];
    assert!(!can_play(
        &Game::from_state(s.clone(), 1),
        energy_retrieval()
    ));

    s.players[0].discard = vec![fire, fire, water(), neo_upper];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::PlayTrainer(energy_retrieval())).unwrap();
    assert_eq!(trainer_options(&game), (sorted(vec![fire, water()]), false));
    game.step(&Action::ChooseCard(fire)).unwrap();
    game.step(&Action::ChooseCard(water())).unwrap();
    assert!(in_main(&game));
    assert_eq!(
        sorted(game.state.players[0].hand.clone()),
        sorted(vec![fire, water()])
    );
}

fn tera_orb() -> CardId {
    print("SSP", "189")
}

fn tarragon() -> CardId {
    print("POR", "85")
}

fn salvatore() -> CardId {
    print("TEF", "160")
}

#[test]
fn tera_orb_finds_a_tera_pokemon() {
    let lapras = print("PR-SV", "164");
    let dragapult = print("TWM", "130");
    let mut s = trainer_base(3);
    s.players[0].hand = vec![tera_orb()];
    s.players[0].deck = vec![water(), lapras, charmander(), dragapult, kangaskhan()];
    let mut game = Game::from_state(s, 1);
    play_trainer(&mut game, tera_orb());
    // Only Tera Pokémon (ex or not), and the deck is hidden: Done is always there.
    assert_eq!(
        trainer_options(&game),
        (sorted(vec![lapras, dragapult]), true)
    );
    game.step(&Action::ChooseCard(lapras)).unwrap();
    assert!(in_main(&game));
    assert_eq!(game.state.players[0].hand, vec![lapras]);
    assert_eq!(logged(&game, EventKind::Reveal), vec![(0, Some(lapras), 0)]);
    assert_eq!(logged(&game, EventKind::Shuffle).len(), 1);
}

#[test]
fn tarragon_takes_four_fighting_cards() {
    let (gible, gabite) = (print("DRI", "102"), print("DRI", "103"));
    let fighting = energy(EnergyType::Fighting);
    let mut s = trainer_base(3);
    s.players[0].hand = vec![tarragon()];
    s.players[0].discard = vec![
        gible,
        gabite,
        fighting,
        fighting,
        fighting,
        energy(EnergyType::Fire),
        charmander(),
    ];
    let mut game = Game::from_state(s.clone(), 1);
    play_trainer(&mut game, tarragon());
    assert_eq!(
        trainer_options(&game),
        (sorted(vec![gible, gabite, fighting]), false)
    );
    for c in [gible, fighting] {
        game.step(&Action::ChooseCard(c)).unwrap();
    }
    // "Up to": stop any time after the first.
    assert_eq!(
        trainer_options(&game),
        (sorted(vec![gabite, fighting]), true)
    );
    for c in [fighting, fighting] {
        game.step(&Action::ChooseCard(c)).unwrap();
    }
    // Four taken: the effect is over.
    assert!(in_main(&game));
    assert_eq!(
        game.state.players[0].hand,
        vec![gible, fighting, fighting, fighting]
    );
    // Two Fighting Energy, the Fire Energy and Charmander stay, and Tarragon itself.
    assert_eq!(game.state.players[0].discard.len(), 4);

    // No Fighting card in the discard pile: not playable.
    s.players[0].discard = vec![energy(EnergyType::Fire), charmander()];
    assert!(!can_play(&Game::from_state(s, 1), tarragon()));
}

#[test]
fn salvatore_evolves_with_a_card_without_abilities() {
    let (charmeleon, drakloak, dreepy) =
        (print("PFL", "12"), print("TWM", "129"), print("TWM", "128"));
    // Turn 2 is the owner's first turn, and Charmander was put into play this turn.
    let mut s = trainer_base(2);
    s.players[0].hand = vec![salvatore()];
    s.players[0].active = Some(InPlay::new(charmander(), 2));
    s.players[0].bench = vec![InPlay::new(dreepy, 2)];
    s.players[0].deck = vec![water(), charmeleon, drakloak];
    let mut game = Game::from_state(s.clone(), 1);
    assert!(can_play(&game, salvatore()));
    play_trainer(&mut game, salvatore());
    // Drakloak has an Ability: only Charmeleon (and Done, the deck is hidden).
    assert_eq!(trainer_options(&game), (vec![charmeleon], true));
    game.step(&Action::ChooseCard(charmeleon)).unwrap();
    // Only Charmander is a Pokémon it evolves from.
    assert_eq!(game.legal_actions(), vec![mine(Slot::Active)]);
    game.step(&mine(Slot::Active)).unwrap();
    assert!(in_main(&game));
    assert_eq!(
        game.state.players[0].active.as_ref().unwrap().top_card(),
        charmeleon
    );
    assert_eq!(
        logged(&game, EventKind::Evolve),
        vec![(0, Some(charmeleon), 0)]
    );
    assert_eq!(logged(&game, EventKind::Shuffle).len(), 1);

    // Nothing to evolve into: only Done.
    s.players[0].deck = vec![water(), drakloak];
    let mut game = Game::from_state(s, 1);
    play_trainer(&mut game, salvatore());
    assert_eq!(trainer_options(&game), (vec![], true));
}

#[test]
fn salvatore_cannot_evolve_a_pokemon_twice_in_a_turn() {
    let (dreepy, drakloak, dragapult) = (
        print("TWM", "128"),
        print("TWM", "129"),
        print("TWM", "130"),
    );
    let board = |turn: u16, played: u16, stack: &[CardId]| {
        let mut s = trainer_base(turn);
        s.players[0].hand = vec![salvatore()];
        s.players[0].deck = vec![water(), dragapult];
        let mut mon = InPlay::new(stack[stack.len() - 1], played);
        mon.cards = stack.to_vec();
        s.players[0].active = Some(mon);
        let mut game = Game::from_state(s, 1);
        play_trainer(&mut game, salvatore());
        trainer_options(&game)
    };
    // Drakloak evolved this turn: Dragapult ex is not offered. Evolved last turn: it is.
    assert_eq!(board(3, 3, &[dreepy, drakloak]), (vec![], true));
    assert_eq!(board(3, 2, &[dreepy, drakloak]), (vec![dragapult], true));
    // A Basic put into play this turn, and one from setup on the owner's first turn, are offered.
    let mut s = trainer_base(2);
    s.players[0].hand = vec![salvatore()];
    s.players[0].deck = vec![print("PFL", "12")];
    s.players[0].active = Some(InPlay::new(charmander(), 0));
    s.players[0].bench = vec![InPlay::new(froakie(), 2)];
    let mut game = Game::from_state(s, 1);
    play_trainer(&mut game, salvatore());
    assert_eq!(trainer_options(&game), (vec![print("PFL", "12")], true));
}

fn mega_signal() -> CardId {
    print("MEG", "121")
}

/// Mega Evolution ex, Lightning.
fn mega_manectric() -> CardId {
    print("MEG", "50")
}

/// Basic Lightning.
fn mareep() -> CardId {
    print("PR-SV", "107")
}

fn larrys_skill() -> CardId {
    print("PRE", "115")
}

fn boxed_order() -> CardId {
    print("TEF", "143")
}

fn call_bell() -> CardId {
    print("SSP", "165")
}

fn max_rod() -> CardId {
    print("PRE", "116")
}

fn canari() -> CardId {
    print("ASC", "185")
}

fn hops_bag() -> CardId {
    print("JTG", "147")
}

fn waitress() -> CardId {
    print("ASC", "215")
}

fn drayton() -> CardId {
    print("SSP", "174")
}

#[test]
fn mega_signal_finds_a_mega_evolution_ex() {
    let mut s = trainer_base(3);
    s.players[0].hand = vec![mega_signal()];
    s.players[0].deck = vec![
        water(),
        charmander(),
        kangaskhan(),
        mega_manectric(),
        water(),
    ];
    let mut game = Game::from_state(s, 1);
    play_trainer(&mut game, mega_signal());
    assert_eq!(
        trainer_options(&game),
        (sorted(vec![kangaskhan(), mega_manectric()]), true)
    );
    game.step(&Action::ChooseCard(kangaskhan())).unwrap();
    assert!(in_main(&game));
    let p = &game.state.players[0];
    assert_eq!(p.hand, vec![kangaskhan()]);
    assert_eq!(p.deck.len(), 4);
    assert_eq!(public_reveals(&game), vec![kangaskhan()]);
    assert_eq!(logged(&game, EventKind::Shuffle).len(), 1);
}

#[test]
fn larrys_skill_discards_the_hand_then_finds_three_kinds() {
    let mut s = trainer_base(3);
    s.players[0].hand = vec![larrys_skill(), froakie(), judge()];
    s.players[0].deck = vec![water(), charmander(), judge(), energy(EnergyType::Fire)];
    let mut game = Game::from_state(s, 1);
    play_trainer(&mut game, larrys_skill());
    assert_eq!(logged(&game, EventKind::Discard).len(), 2);
    // A Pokémon, a Supporter and a Basic Energy card: one of each, the deck is hidden.
    let all = sorted(vec![
        water(),
        charmander(),
        judge(),
        energy(EnergyType::Fire),
    ]);
    assert_eq!(trainer_options(&game), (all, true));
    for c in [charmander(), judge(), water()] {
        game.step(&Action::ChooseCard(c)).unwrap();
    }
    assert!(in_main(&game));
    let p = &game.state.players[0];
    let found = sorted(vec![charmander(), judge(), water()]);
    assert_eq!(sorted(p.hand.clone()), found);
    assert_eq!(p.deck, vec![energy(EnergyType::Fire)]);
    assert_eq!(public_reveals(&game), found);
    assert_eq!(
        sorted(p.discard.clone()),
        sorted(vec![larrys_skill(), froakie(), judge()])
    );
}

#[test]
fn boxed_order_finds_two_items_and_ends_the_turn() {
    let mut s = trainer_base(3);
    s.players[0].hand = vec![boxed_order()];
    s.players[0].deck = vec![water(), poffin(), ultra_ball(), judge(), poffin()];
    let mut game = Game::from_state(s, 1);
    play_trainer(&mut game, boxed_order());
    assert_eq!(
        trainer_options(&game),
        (sorted(vec![poffin(), ultra_ball()]), true)
    );
    game.step(&Action::ChooseCard(poffin())).unwrap();
    game.step(&Action::ChooseCard(ultra_ball())).unwrap();
    let found = sorted(vec![poffin(), ultra_ball()]);
    assert_eq!(sorted(game.state.players[0].hand.clone()), found);
    assert_eq!(public_reveals(&game), found);
    assert_eq!(logged(&game, EventKind::Shuffle).len(), 1);
    // The turn is over: the opponent plays turn 4.
    assert_eq!((game.state.turn, game.state.current), (4, 1));
}

#[test]
fn call_bell_only_on_the_first_turn_of_the_second_player() {
    let mut s = trainer_base(2);
    s.players[0].hand = vec![call_bell()];
    s.players[0].deck = vec![water(), judge(), charmander()];
    let mut game = Game::from_state(s, 1);
    play_trainer(&mut game, call_bell());
    assert_eq!(trainer_options(&game), (vec![judge()], true));
    game.step(&Action::ChooseCard(judge())).unwrap();
    assert!(in_main(&game));
    assert_eq!(game.state.players[0].hand, vec![judge()]);
    assert_eq!(public_reveals(&game), vec![judge()]);
    assert_eq!(logged(&game, EventKind::Shuffle).len(), 1);
    // Not on the first player's turns, and not on the second player's later turns.
    for turn in [1, 3, 4] {
        let mut s = trainer_base(turn);
        s.players[0].hand = vec![call_bell()];
        s.players[0].deck = vec![judge()];
        let game = Game::from_state(s, 1);
        assert!(!can_play(&game, call_bell()), "turn {turn}");
    }
}

#[test]
fn max_rod_takes_up_to_five_pokemon_and_basic_energy() {
    let fire = energy(EnergyType::Fire);
    let mut s = trainer_base(3);
    s.players[0].hand = vec![max_rod()];
    s.players[0].discard = vec![judge(), poffin()];
    assert!(!can_play(&Game::from_state(s.clone(), 1), max_rod()));

    s.players[0]
        .discard
        .extend([charmander(), froakie(), water(), water(), fire, fire]);
    let mut game = Game::from_state(s.clone(), 1);
    play_trainer(&mut game, max_rod());
    assert_eq!(
        trainer_options(&game),
        (sorted(vec![charmander(), froakie(), water(), fire]), false)
    );
    for c in [charmander(), froakie(), water(), water(), fire] {
        game.step(&Action::ChooseCard(c)).unwrap();
    }
    // Five taken: done.
    assert!(in_main(&game));
    let p = &game.state.players[0];
    let taken = vec![charmander(), froakie(), water(), water(), fire];
    assert_eq!(sorted(p.hand.clone()), sorted(taken));
    let left = vec![judge(), poffin(), fire, max_rod()];
    assert_eq!(sorted(p.discard.clone()), sorted(left));

    // "Up to": Done after the first.
    let mut game = Game::from_state(s, 1);
    play_trainer(&mut game, max_rod());
    game.step(&Action::ChooseCard(fire)).unwrap();
    game.step(&Action::Done).unwrap();
    assert_eq!(game.state.players[0].hand, vec![fire]);
}

#[test]
fn canari_discards_a_card_then_finds_four_lightning_pokemon() {
    let mut s = trainer_base(3);
    s.players[0].hand = vec![canari()];
    s.players[0].deck = vec![charmander(), mareep(), water(), mega_manectric()];
    // It needs another card to discard.
    assert!(!can_play(&Game::from_state(s.clone(), 1), canari()));

    s.players[0].hand = vec![canari(), froakie(), charmander()];
    let mut game = Game::from_state(s, 1);
    play_trainer(&mut game, canari());
    assert_eq!(
        trainer_options(&game),
        (sorted(vec![froakie(), charmander()]), false)
    );
    game.step(&Action::ChooseCard(froakie())).unwrap();
    let lightning = sorted(vec![mareep(), mega_manectric()]);
    assert_eq!(trainer_options(&game), (lightning.clone(), true));
    game.step(&Action::ChooseCard(mareep())).unwrap();
    game.step(&Action::ChooseCard(mega_manectric())).unwrap();
    // "Up to 4": Done is still there after two (the deck is hidden).
    assert_eq!(trainer_options(&game), (Vec::new(), true));
    game.step(&Action::Done).unwrap();
    assert!(in_main(&game));
    let p = &game.state.players[0];
    let hand = vec![charmander(), mareep(), mega_manectric()];
    assert_eq!(sorted(p.hand.clone()), sorted(hand));
    assert_eq!(sorted(p.discard.clone()), sorted(vec![froakie(), canari()]));
    assert_eq!(public_reveals(&game), lightning);
}

#[test]
fn hops_bag_benches_up_to_two_basic_hops_pokemon() {
    let silicobra = print("JTG", "86");
    let snorlax = print("JTG", "117");
    let zacian = print("JTG", "111");
    let mut s = trainer_base(3);
    s.players[0].hand = vec![hops_bag()];
    s.players[0].deck = vec![charmander(), silicobra, snorlax, zacian, water()];
    let mut game = Game::from_state(s.clone(), 1);
    play_trainer(&mut game, hops_bag());
    assert_eq!(
        trainer_options(&game),
        (sorted(vec![silicobra, snorlax, zacian]), true)
    );
    game.step(&Action::ChooseCard(zacian)).unwrap();
    game.step(&Action::ChooseCard(silicobra)).unwrap();
    assert!(in_main(&game));
    let p = &game.state.players[0];
    let bench: Vec<CardId> = p.bench.iter().map(|m| m.top_card()).collect();
    assert_eq!(bench, vec![zacian, silicobra]);
    assert_eq!(p.deck.len(), 3);
    assert_eq!(logged(&game, EventKind::Shuffle).len(), 1);
    // The text does not say "reveal".
    assert!(public_reveals(&game).is_empty());

    // Done after the first; a full Bench can't play it.
    let mut game = Game::from_state(s.clone(), 1);
    play_trainer(&mut game, hops_bag());
    game.step(&Action::ChooseCard(snorlax)).unwrap();
    game.step(&Action::Done).unwrap();
    assert_eq!(game.state.players[0].bench.len(), 1);
    s.players[0].bench = vec![InPlay::new(froakie(), 0); 5];
    assert!(!can_play(&Game::from_state(s, 1), hops_bag()));
}

#[test]
fn waitress_attaches_a_basic_energy_from_the_top_six_privately() {
    let fire = energy(EnergyType::Fire);
    let mut s = trainer_base(3);
    s.players[0].hand = vec![waitress()];
    s.players[0].bench = vec![InPlay::new(froakie(), 0)];
    // Bottom..top: the Judge lies below the six cards looked at.
    s.players[0].deck = vec![
        judge(),
        charmander(),
        fire,
        froakie(),
        water(),
        judge(),
        charmander(),
    ];
    let seen = |game: &Game, player: usize| {
        let reveal = EventKind::Reveal as i32 + 1;
        let rows = game.observe(player).events;
        rows.iter().filter(|r| r[0] == reveal).count()
    };
    let mut game = Game::from_state(s.clone(), 1);
    play_trainer(&mut game, waitress());
    // Six private Reveals: mine only, and the choices too.
    assert_eq!((seen(&game, 0), seen(&game, 1)), (6, 0));
    assert_eq!(game.observe(1).choices, [0; 64]);
    assert_eq!(trainer_options(&game), (sorted(vec![fire, water()]), true));
    game.step(&Action::ChooseCard(fire)).unwrap();
    assert_eq!(
        game.legal_actions(),
        vec![mine(Slot::Active), mine(Slot::Bench(0))]
    );
    game.step(&mine(Slot::Bench(0))).unwrap();
    assert!(in_main(&game));
    let p = &game.state.players[0];
    assert_eq!(p.bench[0].energy, vec![fire]);
    // One attached: the other five went back and the deck was shuffled.
    assert_eq!(p.deck.len(), 6);
    assert!(p.hand.is_empty());
    assert!(public_reveals(&game).is_empty());
    assert_eq!(logged(&game, EventKind::Shuffle).len(), 1);
    assert_eq!(logged(&game, EventKind::Attach), vec![(0, Some(fire), 0)]);

    // No Basic Energy in the top six: only Done, like any other look.
    s.players[0].deck = vec![
        fire,
        charmander(),
        froakie(),
        judge(),
        judge(),
        charmander(),
        judge(),
    ];
    let mut game = Game::from_state(s, 1);
    play_trainer(&mut game, waitress());
    assert_eq!(trainer_options(&game), (Vec::new(), true));
    game.step(&Action::Done).unwrap();
    assert!(in_main(&game));
    assert_eq!(game.state.players[0].deck.len(), 7);
}

#[test]
fn drayton_takes_a_pokemon_and_a_trainer_from_the_top_seven() {
    let mut s = trainer_base(3);
    s.players[0].hand = vec![drayton()];
    // Bottom..top: the Lillie lies below the seven cards looked at.
    s.players[0].deck = vec![
        lillie(),
        water(),
        charmander(),
        froakie(),
        judge(),
        ultra_ball(),
        water(),
        poffin(),
    ];
    let mut game = Game::from_state(s.clone(), 1);
    play_trainer(&mut game, drayton());
    assert_eq!(game.observe(1).choices, [0; 64]);
    assert_eq!(
        trainer_options(&game),
        (sorted(vec![charmander(), froakie()]), true)
    );
    game.step(&Action::ChooseCard(froakie())).unwrap();
    assert_eq!(
        trainer_options(&game),
        (sorted(vec![judge(), ultra_ball(), poffin()]), true)
    );
    game.step(&Action::ChooseCard(judge())).unwrap();
    assert!(in_main(&game));
    let p = &game.state.players[0];
    let found = sorted(vec![froakie(), judge()]);
    assert_eq!(sorted(p.hand.clone()), found);
    assert_eq!(p.deck.len(), 6);
    assert!(p.deck.contains(&lillie()));
    assert_eq!(public_reveals(&game), found);
    assert_eq!(logged(&game, EventKind::Shuffle).len(), 1);

    // Both are optional: Done on the first still asks for the Trainer.
    let mut game = Game::from_state(s, 1);
    play_trainer(&mut game, drayton());
    game.step(&Action::Done).unwrap();
    game.step(&Action::ChooseCard(poffin())).unwrap();
    assert_eq!(game.state.players[0].hand, vec![poffin()]);
}

fn firebreather() -> CardId {
    print("PFL", "89")
}

#[test]
fn firebreather_takes_up_to_seven_fire() {
    let fire = energy(EnergyType::Fire);
    let mut s = trainer_base(3);
    s.players[0].hand = vec![firebreather()];
    s.players[0].deck = [vec![water()], vec![fire; 8]].concat();
    let mut game = Game::from_state(s, 1);
    // Fire Energy in the deck, but the Supporter needs a deck at all.
    play_trainer(&mut game, firebreather());
    assert_eq!(trainer_options(&game), (vec![fire], true));
    for _ in 0..7 {
        game.step(&Action::ChooseCard(fire)).unwrap();
    }
    // The seventh find ends the search; the 8th Energy stays in the deck.
    assert!(in_main(&game));
    let p = &game.state.players[0];
    assert_eq!(p.hand, vec![fire; 7]);
    assert_eq!(p.deck.len(), 2);
    assert_eq!(logged(&game, EventKind::Shuffle), vec![(0, None, 0)]);
    // "Reveal": the opponent sees all seven.
    let reveal = EventKind::Reveal as i32 + 1;
    let seen = game
        .observe(1)
        .events
        .iter()
        .filter(|r| r[0] == reveal && r[2] == token(fire))
        .count();
    assert_eq!(seen, 7);

    // An empty deck: not playable.
    let mut s = trainer_base(3);
    s.players[0].hand = vec![firebreather()];
    s.players[0].deck = Vec::new();
    assert!(!can_play(&Game::from_state(s, 1), firebreather()));
}

/// Stage 1 Darkness, evolves from Pawniard.
fn bisharp() -> CardId {
    print("PR-SV", "112")
}

fn grimsleys_move() -> CardId {
    print("PFL", "90")
}

fn pawniard() -> CardId {
    print("PR-SV", "111")
}

/// Basic Metal, 90 HP.
fn mawile() -> CardId {
    print("TEF", "112")
}

#[test]
fn grimsleys_move_benches_darkness_from_top_seven() {
    let fire = energy(EnergyType::Fire);
    let below = vec![fire; 3];
    let looked = vec![
        fire,
        water(),
        mawile(),
        froakie(),
        pawniard(),
        bisharp(),
        charmander(),
    ];
    let mut s = trainer_base(3);
    s.players[0].hand = vec![grimsleys_move()];
    s.players[0].deck = [below.clone(), looked.clone()].concat();
    let mut game = Game::from_state(s.clone(), 1);
    play_trainer(&mut game, grimsleys_move());
    // Only the Darkness Pokémon among the 7 looked at (and Done).
    // Evolutions too; other types are not offered.
    assert_eq!(
        trainer_options(&game),
        (sorted(vec![pawniard(), bisharp()]), true)
    );
    game.step(&Action::ChooseCard(bisharp())).unwrap();
    assert!(in_main(&game));
    let p = &game.state.players[0];
    assert_eq!(p.bench.len(), 1);
    assert_eq!(p.bench[0].top_card(), bisharp());
    assert_eq!(
        logged(&game, EventKind::Bench),
        vec![(0, Some(bisharp()), 0)]
    );
    // The same with the Basic one.
    let mut game = Game::from_state(s.clone(), 1);
    play_trainer(&mut game, grimsleys_move());
    game.step(&Action::ChooseCard(pawniard())).unwrap();
    let p = &game.state.players[0];
    assert_eq!(p.bench.len(), 1);
    assert_eq!(p.bench[0].top_card(), pawniard());
    assert_eq!(
        logged(&game, EventKind::Bench),
        vec![(0, Some(pawniard()), 0)]
    );
    // The other 6 went to the bottom, shuffled; the cards below them are untouched.
    let rest: Vec<CardId> = looked
        .iter()
        .copied()
        .filter(|&c| c != pawniard())
        .collect();
    assert_eq!(sorted(p.deck[..6].to_vec()), sorted(rest.clone()));
    assert_eq!(p.deck[6..], below[..]);

    // Nothing to bench: Done, and all 7 go to the bottom.
    s.players[0].deck = [below.clone(), vec![fire; 7]].concat();
    let mut game = Game::from_state(s.clone(), 1);
    play_trainer(&mut game, grimsleys_move());
    assert_eq!(trainer_options(&game), (Vec::new(), true));
    game.step(&Action::Done).unwrap();
    assert!(in_main(&game));
    assert_eq!(game.state.players[0].deck, vec![fire; 10]);
    assert!(game.state.players[0].bench.is_empty());

    // The Bench is full: not playable.
    let mut full = s.clone();
    full.players[0].bench = vec![InPlay::new(froakie(), 0); 5];
    assert!(!can_play(&Game::from_state(full, 1), grimsleys_move()));
    // An empty deck: not playable.
    let mut empty = s.clone();
    empty.players[0].deck = Vec::new();
    assert!(!can_play(&Game::from_state(empty, 1), grimsleys_move()));
    // The player who goes first has turn 1 as their first turn; the other one turn 2.
    for turn in [1, 2] {
        let mut first = trainer_base(turn);
        first.players[0].hand = vec![grimsleys_move()];
        assert!(!can_play(&Game::from_state(first, 1), grimsleys_move()));
    }
    // Their second turn (turn 4 for the player who went second) works.
    let mut second = trainer_base(4);
    second.players[0].hand = vec![grimsleys_move()];
    assert!(can_play(&Game::from_state(second, 1), grimsleys_move()));
}

fn poke_ball() -> CardId {
    print("CRZ", "137")
}

fn master_ball() -> CardId {
    print("TEF", "153")
}

fn hyper_aroma() -> CardId {
    print("TWM", "152")
}

fn cassiopeia() -> CardId {
    print("SFA", "56")
}

fn energy_search_pro() -> CardId {
    print("SSP", "176")
}

fn treasure_tracker() -> CardId {
    print("PRE", "131")
}

fn tm_machine() -> CardId {
    print("DRI", "181")
}

#[test]
fn poke_ball_searches_only_on_heads() {
    let mut s = trainer_base(3);
    s.players[0].hand = vec![poke_ball()];
    s.players[0].deck = vec![water(), charmander(), froakie()];
    let play = Action::PlayTrainer(poke_ball());
    let mut game = Game::from_state(s.clone(), coin_seed(&s, &play, true));
    game.step(&play).unwrap();
    assert_eq!(
        trainer_options(&game),
        (sorted(vec![charmander(), froakie()]), true)
    );
    game.step(&Action::ChooseCard(froakie())).unwrap();
    assert!(in_main(&game));
    assert_eq!(game.state.players[0].hand, vec![froakie()]);
    assert_eq!(logged(&game, EventKind::Shuffle).len(), 1);

    // Tails: no search and no shuffle.
    let mut game = Game::from_state(s.clone(), coin_seed(&s, &play, false));
    game.step(&play).unwrap();
    assert!(in_main(&game));
    assert!(game.state.players[0].hand.is_empty());
    assert_eq!(game.state.players[0].deck.len(), 3);
    assert!(logged(&game, EventKind::Shuffle).is_empty());
}

#[test]
fn master_ball_searches_any_pokemon() {
    let mut s = trainer_base(3);
    s.players[0].hand = vec![master_ball()];
    s.players[0].deck = vec![water(), charmander(), froakie(), water()];
    let mut game = Game::from_state(s.clone(), 1);
    play_trainer(&mut game, master_ball());
    assert_eq!(
        trainer_options(&game),
        (sorted(vec![charmander(), froakie()]), true)
    );
    game.step(&Action::ChooseCard(charmander())).unwrap();
    assert!(in_main(&game));
    assert_eq!(game.state.players[0].hand, vec![charmander()]);
    assert_eq!(logged(&game, EventKind::Shuffle).len(), 1);

    // No Pokémon in the deck: nothing is found.
    s.players[0].deck = vec![water(); 3];
    let mut game = Game::from_state(s, 1);
    play_trainer(&mut game, master_ball());
    assert!(game.state.players[0].hand.is_empty());
}

#[test]
fn hyper_aroma_takes_up_to_three_stage_one_pokemon() {
    let rapidash = print("TEF", "27");
    let magcargo = print("TEF", "29");
    let mut s = trainer_base(3);
    s.players[0].hand = vec![hyper_aroma()];
    s.players[0].deck = vec![
        charmeleon(),
        rapidash,
        magcargo,
        charmeleon(),
        charmander(),
        blaziken(),
        water(),
    ];
    let mut game = Game::from_state(s, 1);
    play_trainer(&mut game, hyper_aroma());
    assert_eq!(
        trainer_options(&game),
        (sorted(vec![charmeleon(), rapidash, magcargo]), true)
    );
    for c in [rapidash, magcargo, charmeleon()] {
        game.step(&Action::ChooseCard(c)).unwrap();
    }
    // Three found: the search is over, the fourth Stage 1 stays.
    assert!(in_main(&game));
    assert_eq!(game.state.players[0].hand.len(), 3);
    assert!(game.state.players[0].deck.contains(&charmeleon()));
    assert_eq!(logged(&game, EventKind::Shuffle).len(), 1);
}

#[test]
fn cassiopeia_needs_to_be_the_last_card_and_takes_two() {
    let mut s = trainer_base(3);
    s.players[0].hand = vec![cassiopeia()];
    s.players[0].deck = vec![charmander(), froakie(), water()];
    let mut game = Game::from_state(s.clone(), 1);
    play_trainer(&mut game, cassiopeia());
    game.step(&Action::ChooseCard(charmander())).unwrap();
    game.step(&Action::ChooseCard(froakie())).unwrap();
    assert!(in_main(&game));
    assert_eq!(
        sorted(game.state.players[0].hand.clone()),
        sorted(vec![charmander(), froakie()])
    );
    assert_eq!(logged(&game, EventKind::Shuffle).len(), 1);

    s.players[0].hand = vec![cassiopeia(), charmander()];
    assert!(!can_play(&Game::from_state(s, 1), cassiopeia()));
}

#[test]
fn energy_search_pro_takes_one_energy_of_each_type() {
    let (fire, grass) = (energy(EnergyType::Fire), energy(EnergyType::Grass));
    let mut s = trainer_base(3);
    s.players[0].hand = vec![energy_search_pro()];
    s.players[0].deck = vec![water(), water(), fire, fire, grass, charmander()];
    let mut game = Game::from_state(s.clone(), 1);
    play_trainer(&mut game, energy_search_pro());
    assert_eq!(
        trainer_options(&game),
        (sorted(vec![water(), fire, grass]), true)
    );
    game.step(&Action::ChooseCard(water())).unwrap();
    // A second Water is no longer offered.
    assert_eq!(trainer_options(&game), (sorted(vec![fire, grass]), true));
    game.step(&Action::ChooseCard(fire)).unwrap();
    game.step(&Action::Done).unwrap();
    assert!(in_main(&game));
    assert_eq!(
        sorted(game.state.players[0].hand.clone()),
        sorted(vec![water(), fire])
    );
    assert_eq!(logged(&game, EventKind::Shuffle).len(), 1);

    // No Basic Energy in the deck: nothing is found.
    s.players[0].deck = vec![charmander()];
    let mut game = Game::from_state(s, 1);
    play_trainer(&mut game, energy_search_pro());
    game.step(&Action::Done).unwrap();
    assert!(in_main(&game));
    assert!(game.state.players[0].hand.is_empty());
}

#[test]
fn treasure_tracker_takes_up_to_five_tools() {
    let (board, helmet) = (print("TEF", "159"), print("TWM", "158"));
    let (cape, balloon, tm) = (print("TEF", "152"), print("BLK", "79"), print("SSP", "188"));
    let mut s = trainer_base(3);
    s.players[0].hand = vec![treasure_tracker()];
    s.players[0].deck = vec![board, board, helmet, cape, balloon, tm, water()];
    let mut game = Game::from_state(s, 1);
    play_trainer(&mut game, treasure_tracker());
    assert_eq!(
        trainer_options(&game),
        (sorted(vec![board, helmet, cape, balloon, tm]), true)
    );
    for c in [board, board, helmet, cape, balloon] {
        game.step(&Action::ChooseCard(c)).unwrap();
    }
    assert!(in_main(&game));
    assert_eq!(game.state.players[0].hand.len(), 5);
    assert!(game.state.players[0].deck.contains(&tm));
}

#[test]
fn tm_machine_takes_only_technical_machines() {
    let tm = print("SSP", "188");
    let board = print("TEF", "159");
    let mut s = trainer_base(3);
    s.players[0].hand = vec![tm_machine()];
    s.players[0].deck = vec![board, tm, water()];
    let mut game = Game::from_state(s.clone(), 1);
    play_trainer(&mut game, tm_machine());
    assert_eq!(trainer_options(&game), (vec![tm], true));
    game.step(&Action::ChooseCard(tm)).unwrap();
    game.step(&Action::Done).unwrap();
    assert!(in_main(&game));
    assert_eq!(game.state.players[0].hand, vec![tm]);

    s.players[0].deck = vec![board];
    let mut game = Game::from_state(s, 1);
    play_trainer(&mut game, tm_machine());
    game.step(&Action::Done).unwrap();
    assert!(in_main(&game));
    assert!(game.state.players[0].hand.is_empty());
}

fn love_ball() -> CardId {
    print("TWM", "156")
}

#[test]
fn love_ball_finds_a_pokemon_named_like_one_of_theirs() {
    // Their Pokémon in play: Charmander (Active) and Froakie (Bench).
    let mut s = trainer_base(3);
    s.players[1].bench = vec![InPlay::new(froakie(), 0)];
    s.players[0].hand = vec![love_ball()];
    s.players[0].deck = vec![kangaskhan(), water(), froakie(), charmander()];
    let mut game = Game::from_state(s.clone(), 1);
    play_trainer(&mut game, love_ball());
    // Only the Pokémon that share a name with one of theirs; Done is offered (the deck is hidden).
    assert_eq!(
        trainer_options(&game),
        (sorted(vec![froakie(), charmander()]), true)
    );
    game.step(&Action::ChooseCard(froakie())).unwrap();
    assert!(in_main(&game));
    let me = &game.state.players[0];
    assert_eq!(me.hand, vec![froakie()]);
    assert_eq!(me.deck.len(), 3);
    assert!(!me.deck.contains(&froakie()));
    assert_eq!(
        logged(&game, EventKind::Reveal),
        vec![(0, Some(froakie()), 0)]
    );
    assert_eq!(logged(&game, EventKind::Shuffle).len(), 1);

    // No Pokémon in the deck shares a name: still asked, Done only, and the deck is shuffled.
    s.players[0].deck = vec![kangaskhan(), water()];
    let mut game = Game::from_state(s.clone(), 1);
    play_trainer(&mut game, love_ball());
    assert_eq!(trainer_options(&game), (vec![], true));
    game.step(&Action::Done).unwrap();
    assert!(in_main(&game));
    assert!(game.state.players[0].hand.is_empty());
    assert_eq!(logged(&game, EventKind::Shuffle).len(), 1);

    // An empty deck: the Item can't be played.
    s.players[0].deck.clear();
    assert!(!can_play(&Game::from_state(s, 1), love_ball()));
}
