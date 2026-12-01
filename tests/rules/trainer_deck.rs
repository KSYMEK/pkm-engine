//! Trainers that look at the top of the deck or recover cards from the discard pile: Ciphermaniac, Secret Box,
//! Night Stretcher, Lana's Aid and the deck Items.

use pkm_engine::actions::Action;
use pkm_engine::cards::{CardId, EnergyType};
use pkm_engine::game::Game;
use pkm_engine::state::{EventKind, InPlay, Slot};
use pkm_engine::testing::{energy, in_main, logged, print};

use crate::common::{can_play, charmander, froakie, sorted, trainer_base, trainer_options, water};

fn ultra_ball() -> CardId {
    print("MEG", "131")
}

fn night_stretcher() -> CardId {
    print("SFA", "61")
}

fn judge() -> CardId {
    print("SVI", "176")
}

#[test]
fn night_stretcher_requires_target() {
    let mut s = trainer_base(3);
    s.players[0].hand = vec![night_stretcher()];
    s.players[0].discard = vec![judge()];
    assert!(!can_play(
        &Game::from_state(s.clone(), 1),
        night_stretcher()
    ));

    s.players[0].discard.extend([charmander(), water()]);
    let mut game = Game::from_state(s, 1);
    game.step(&Action::PlayTrainer(night_stretcher())).unwrap();
    // The discard pile is public: a card must be taken, so no Done.
    assert_eq!(
        trainer_options(&game),
        (sorted(vec![charmander(), water()]), false)
    );
    game.step(&Action::ChooseCard(charmander())).unwrap();
    assert!(in_main(&game));
    let p = &game.state.players[0];
    assert_eq!(p.hand, vec![charmander()]);
    assert_eq!(
        sorted(p.discard.clone()),
        sorted(vec![judge(), water(), night_stretcher()])
    );
    let back = vec![(0, Some(charmander()), 0)];
    assert_eq!(logged(&game, EventKind::ToHand), back);
}

/// Lana's Aid: up to 3 of Pokémon without a Rule Box and Basic Energy from the discard pile. It
/// needs one; the pile is public, so `Done` only after the first.
#[test]
fn lanas_aid_takes_up_to_three_without_rule_box_or_basic_energy() {
    let (lana, latias, mist) = (print("TWM", "155"), print("SSP", "76"), print("TEF", "161"));
    let mut s = trainer_base(3);
    s.players[0].hand = vec![lana];
    s.players[0].discard = vec![latias, mist, judge()];
    assert!(!can_play(&Game::from_state(s.clone(), 1), lana));

    s.players[0]
        .discard
        .extend([froakie(), water(), water(), charmander()]);
    let all = sorted(vec![froakie(), water(), charmander()]);
    let mut game = Game::from_state(s.clone(), 1);
    game.step(&Action::PlayTrainer(lana)).unwrap();
    assert_eq!(trainer_options(&game), (all.clone(), false));
    game.step(&Action::ChooseCard(water())).unwrap();
    assert_eq!(trainer_options(&game), (all, true));
    game.step(&Action::ChooseCard(water())).unwrap();
    game.step(&Action::ChooseCard(froakie())).unwrap();
    // Three taken: done.
    assert!(in_main(&game));
    let p = &game.state.players[0];
    assert_eq!(
        sorted(p.hand.clone()),
        sorted(vec![water(), water(), froakie()])
    );
    let left = vec![latias, mist, judge(), charmander(), lana];
    assert_eq!(sorted(p.discard.clone()), sorted(left));
    assert_eq!(logged(&game, EventKind::ToHand).len(), 3);

    // Done after the first.
    let mut game = Game::from_state(s, 1);
    game.step(&Action::PlayTrainer(lana)).unwrap();
    game.step(&Action::ChooseCard(charmander())).unwrap();
    game.step(&Action::Done).unwrap();
    assert!(in_main(&game));
    assert_eq!(game.state.players[0].hand, vec![charmander()]);
}

fn academy() -> CardId {
    print("SFA", "54")
}

fn ciphermaniac() -> CardId {
    print("TEF", "145")
}

fn secret_box() -> CardId {
    print("TWM", "163")
}

/// Psychic, Basic.
fn slowpoke() -> CardId {
    print("SCR", "57")
}

/// Pokémon Tool.
fn helmet() -> CardId {
    print("TWM", "158")
}

/// Special Energy providing Psychic.
fn telepathic() -> CardId {
    print("POR", "88")
}

#[test]
fn ciphermaniac_puts_two_chosen_cards_on_top() {
    let mut s = trainer_base(3);
    s.players[0].hand = vec![ciphermaniac()];
    s.players[0].deck = vec![water(), water(), slowpoke(), ultra_ball(), water()];
    let mut game = Game::from_state(s, 1);
    let before = game.state.cards_of(0).len();
    game.step(&Action::PlayTrainer(ciphermaniac())).unwrap();
    assert_eq!(
        trainer_options(&game),
        (sorted(vec![water(), slowpoke(), ultra_ball()]), false)
    );
    game.step(&Action::ChooseCard(ultra_ball())).unwrap();
    assert_eq!(game.state.cards_of(0).len(), before); // the held card is counted
    game.step(&Action::ChooseCard(slowpoke())).unwrap();
    let deck = &game.state.players[0].deck;
    assert_eq!(
        (deck.len(), deck[4], deck[3]),
        (5, slowpoke(), ultra_ball())
    );
    assert!(game.state.flags.supporter.is_some());
    assert!(in_main(&game));
}

#[test]
fn ciphermaniac_with_one_card_takes_it() {
    let mut s = trainer_base(3);
    s.players[0].hand = vec![ciphermaniac()];
    s.players[0].deck = vec![water()];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::PlayTrainer(ciphermaniac())).unwrap();
    assert_eq!(trainer_options(&game), (vec![water()], false));
    game.step(&Action::ChooseCard(water())).unwrap();
    assert!(in_main(&game));
    assert_eq!(game.state.players[0].deck, vec![water()]);
}

#[test]
fn ciphermaniac_with_an_empty_deck_does_nothing() {
    let mut s = trainer_base(3);
    s.players[0].hand = vec![ciphermaniac()];
    s.players[0].deck = vec![];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::PlayTrainer(ciphermaniac())).unwrap();
    assert!(in_main(&game));
    assert!(game.state.players[0].deck.is_empty());
}

#[test]
fn secret_box_takes_one_card_of_each_kind() {
    let mut s = trainer_base(3);
    s.players[0].hand = vec![secret_box(), water(), water(), water()];
    s.players[0].deck = vec![helmet(), ultra_ball(), ciphermaniac(), academy(), water()];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::PlayTrainer(secret_box())).unwrap();
    for _ in 0..3 {
        game.step(&Action::ChooseCard(water())).unwrap();
    }
    assert_eq!(
        trainer_options(&game),
        (
            sorted(vec![helmet(), ultra_ball(), ciphermaniac(), academy()]),
            true
        )
    );
    for c in [helmet(), ultra_ball(), ciphermaniac(), academy()] {
        game.step(&Action::ChooseCard(c)).unwrap();
    }
    assert!(in_main(&game));
    assert_eq!(
        sorted(game.state.players[0].hand.clone()),
        sorted(vec![helmet(), ultra_ball(), ciphermaniac(), academy()])
    );
    assert_eq!(game.state.players[0].deck, vec![water()]);
    assert_eq!(logged(&game, EventKind::Reveal).len(), 4);
    assert_eq!(logged(&game, EventKind::Shuffle).len(), 1);
}

#[test]
fn secret_box_second_tool_cannot_fill_the_item_slot() {
    let mut s = trainer_base(3);
    s.players[0].hand = vec![secret_box(), water(), water(), water()];
    s.players[0].deck = vec![helmet(), helmet()];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::PlayTrainer(secret_box())).unwrap();
    for _ in 0..3 {
        game.step(&Action::ChooseCard(water())).unwrap();
    }
    game.step(&Action::ChooseCard(helmet())).unwrap();
    // No Item, Supporter or Stadium left in the deck: only `Done` (the second Helmet is not offered).
    assert_eq!(game.legal_actions(), vec![Action::Done]);
    game.step(&Action::Done).unwrap();
    assert!(in_main(&game));
    assert_eq!(game.state.players[0].hand, vec![helmet()]);
    assert_eq!(game.state.players[0].deck, vec![helmet()]);
}

#[test]
fn secret_box_skips_missing_categories_and_allows_done() {
    let mut s = trainer_base(3);
    s.players[0].hand = vec![secret_box(), water(), water(), water()];
    s.players[0].deck = vec![helmet(), ultra_ball(), water()];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::PlayTrainer(secret_box())).unwrap();
    for _ in 0..3 {
        game.step(&Action::ChooseCard(water())).unwrap();
    }
    game.step(&Action::ChooseCard(helmet())).unwrap();
    assert_eq!(trainer_options(&game), (vec![ultra_ball()], true));
    game.step(&Action::ChooseCard(ultra_ball())).unwrap();
    // The deck has no Supporter or Stadium: only `Done` is left.
    assert_eq!(game.legal_actions(), vec![Action::Done]);
    game.step(&Action::Done).unwrap();
    assert!(in_main(&game));
    assert_eq!(game.state.players[0].hand, vec![helmet(), ultra_ball()]);
    assert_eq!(game.state.players[0].deck, vec![water()]);
}

#[test]
fn secret_box_needs_three_other_cards() {
    let mut s = trainer_base(3);
    s.players[0].hand = vec![secret_box(), water(), water()];
    assert!(!can_play(&Game::from_state(s, 1), secret_box()));
    let mut s = trainer_base(3);
    s.players[0].hand = vec![secret_box(), water(), water(), water()];
    assert!(can_play(&Game::from_state(s, 1), secret_box()));
}

#[test]
fn the_next_draw_takes_the_card_academy_placed_on_top() {
    let mut s = trainer_base(3);
    s.stadium = Some((academy(), 1));
    s.players[0].hand = vec![charmander(), water()];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::UseStadium).unwrap();
    game.step(&Action::ChooseCard(charmander())).unwrap();
    game.step(&Action::EndTurn).unwrap();
    game.step(&Action::EndTurn).unwrap();
    assert_eq!(game.state.current, 0);
    assert_eq!(game.state.players[0].hand, vec![water(), charmander()]);
}

fn fire() -> CardId {
    energy(EnergyType::Fire)
}

/// ACE SPEC Item: any number of Basic Pokémon from the deck onto the Bench.
fn precious_trolley() -> CardId {
    print("SSP", "185")
}

/// Item: up to 5 Basic Energy from the discard pile into the deck.
fn energy_recycler() -> CardId {
    print("DRI", "164")
}

/// Item: up to 5 Pokémon from the discard pile into the deck.
fn sacred_ash() -> CardId {
    print("DRI", "168")
}

/// ACE SPEC Special Energy: Colorless; draw 4 when attached from the hand.
fn enriching() -> CardId {
    print("SSP", "191")
}

fn genesect() -> CardId {
    print("SFA", "40")
}

fn attach(card: CardId) -> Action {
    Action::AttachEnergy {
        card,
        target: Slot::Active,
    }
}

#[test]
fn trolley_recycler_sacred_ash_and_enriching_energy() {
    // Precious Trolley: Bench 2 of 5, so three picks at most; Done any time; one Shuffle.
    let mut s = trainer_base(3);
    s.players[0].hand = vec![precious_trolley()];
    s.players[0].bench = vec![InPlay::new(charmander(), 0); 2];
    s.players[0].deck = vec![
        froakie(),
        froakie(),
        froakie(),
        charmander(),
        charmander(),
        water(),
    ];
    let mut game = Game::from_state(s.clone(), 1);
    game.step(&Action::PlayTrainer(precious_trolley())).unwrap();
    assert_eq!(
        trainer_options(&game),
        (sorted(vec![charmander(), froakie()]), true)
    );
    game.step(&Action::ChooseCard(froakie())).unwrap();
    game.step(&Action::ChooseCard(charmander())).unwrap();
    assert!(!game.state.effects.is_empty());
    game.step(&Action::ChooseCard(froakie())).unwrap();
    assert!(in_main(&game), "the Bench is full");
    assert_eq!(game.state.players[0].bench.len(), 5);
    assert_eq!(game.state.players[0].deck.len(), 3);
    assert_eq!(logged(&game, EventKind::Bench).len(), 3);
    assert_eq!(logged(&game, EventKind::Shuffle).len(), 1);
    // Done after one pick; a full Bench cannot play it.
    let mut game = Game::from_state(s.clone(), 1);
    game.step(&Action::PlayTrainer(precious_trolley())).unwrap();
    game.step(&Action::ChooseCard(froakie())).unwrap();
    game.step(&Action::Done).unwrap();
    assert!(in_main(&game));
    assert_eq!(game.state.players[0].bench.len(), 3);
    assert_eq!(logged(&game, EventKind::Shuffle).len(), 1);
    s.players[0].bench = vec![InPlay::new(charmander(), 0); 5];
    assert!(!can_play(&Game::from_state(s, 1), precious_trolley()));

    // Energy Recycler: the discard pile is public, so one card must be taken, then Done.
    let mut s = trainer_base(3);
    s.players[0].hand = vec![energy_recycler()];
    s.players[0].discard = vec![water(), water(), water(), fire(), fire(), fire()];
    let mut game = Game::from_state(s.clone(), 1);
    game.step(&Action::PlayTrainer(energy_recycler())).unwrap();
    assert_eq!(
        trainer_options(&game),
        (sorted(vec![fire(), water()]), false)
    );
    game.step(&Action::ChooseCard(water())).unwrap();
    assert_eq!(
        trainer_options(&game),
        (sorted(vec![fire(), water()]), true)
    );
    for c in [fire(), water(), fire()] {
        game.step(&Action::ChooseCard(c)).unwrap();
    }
    assert!(
        !game.state.effects.is_empty(),
        "four picked, one more allowed"
    );
    game.step(&Action::ChooseCard(water())).unwrap();
    assert!(in_main(&game), "at most 5");
    let me = &game.state.players[0];
    assert_eq!(me.deck.len(), 15);
    // The sixth Energy and the Item itself.
    assert_eq!(me.discard.len(), 2);
    assert_eq!(logged(&game, EventKind::Shuffle).len(), 1);
    // Done after the first pick.
    let mut game = Game::from_state(s.clone(), 1);
    game.step(&Action::PlayTrainer(energy_recycler())).unwrap();
    game.step(&Action::ChooseCard(fire())).unwrap();
    game.step(&Action::Done).unwrap();
    assert!(in_main(&game));
    assert_eq!(game.state.players[0].deck.len(), 11);
    // Without a Basic Energy in the discard pile it cannot be played.
    s.players[0].discard = vec![charmander()];
    assert!(!can_play(&Game::from_state(s, 1), energy_recycler()));

    // Sacred Ash: the same for Pokémon.
    let mut s = trainer_base(3);
    s.players[0].hand = vec![sacred_ash()];
    s.players[0].discard = vec![
        froakie(),
        froakie(),
        froakie(),
        charmander(),
        charmander(),
        charmander(),
        water(),
    ];
    let mut game = Game::from_state(s.clone(), 1);
    game.step(&Action::PlayTrainer(sacred_ash())).unwrap();
    assert_eq!(
        trainer_options(&game),
        (sorted(vec![charmander(), froakie()]), false)
    );
    for c in [froakie(), froakie(), froakie(), charmander()] {
        game.step(&Action::ChooseCard(c)).unwrap();
    }
    assert!(
        !game.state.effects.is_empty(),
        "four picked, one more allowed"
    );
    game.step(&Action::ChooseCard(charmander())).unwrap();
    assert!(in_main(&game));
    let me = &game.state.players[0];
    assert_eq!(me.deck.len(), 15);
    assert_eq!(logged(&game, EventKind::Shuffle).len(), 1);
    s.players[0].discard = vec![water()];
    assert!(!can_play(&Game::from_state(s, 1), sacred_ash()));

    // Enriching Energy: draws 4 when attached from the hand to any Pokémon.
    let mut s = trainer_base(3);
    s.players[0].hand = vec![enriching()];
    let mut game = Game::from_state(s.clone(), 1);
    game.step(&attach(enriching())).unwrap();
    assert!(in_main(&game));
    assert_eq!(game.state.players[0].hand.len(), 4);
    assert_eq!(logged(&game, EventKind::Draw), vec![(0, None, 4)]);
    assert_eq!(
        game.state.players[0].active.as_ref().unwrap().energy,
        vec![enriching()]
    );
    // Telepathic Psychic Energy still searches only for a Psychic Pokémon.
    s.players[0].hand = vec![telepathic()];
    let mut game = Game::from_state(s.clone(), 1);
    game.step(&attach(telepathic())).unwrap();
    assert!(in_main(&game));
    assert_eq!(game.state.players[0].deck.len(), 10);
    // ACE SPEC lock: their Genesect with a Tool.
    s.players[0].hand = vec![enriching()];
    s.players[1].active = Some(InPlay::new(genesect(), 0));
    let game = Game::from_state(s.clone(), 1);
    assert!(game.legal_actions().contains(&attach(enriching())));
    s.players[1].active.as_mut().unwrap().tool = Some(print("TWM", "158"));
    let game = Game::from_state(s, 1);
    assert!(!game.legal_actions().contains(&attach(enriching())));
}

fn dusk_ball() -> CardId {
    print("SSP", "175")
}

#[test]
fn dusk_ball_finds_pokemon_at_the_bottom() {
    let fire = energy(EnergyType::Fire);
    let mut s = trainer_base(3);
    s.players[0].hand = vec![dusk_ball()];
    // Bottom..top: the bottom 7 hold a Charmander; the Froakie one card above them and the
    // Froakie on top are out of reach.
    s.players[0].deck = vec![
        fire,
        charmander(),
        water(),
        water(),
        water(),
        water(),
        water(),
        froakie(),
        water(),
        froakie(),
    ];
    let mut game = Game::from_state(s.clone(), 1);
    game.step(&Action::PlayTrainer(dusk_ball())).unwrap();
    // Seven private Reveals, mine only.
    let private = game.state.events.iter();
    let private = private.filter(|e| e.kind == EventKind::Reveal && e.private_to == Some(0));
    assert_eq!(private.count(), 7);
    assert_eq!(game.observe(1).choices, [0; 64]);
    assert_eq!(trainer_options(&game), (vec![charmander()], true));
    game.step(&Action::ChooseCard(charmander())).unwrap();
    assert!(in_main(&game));
    let p = &game.state.players[0];
    assert_eq!(p.hand, vec![charmander()]);
    assert_eq!(p.deck.len(), 9);
    assert!(!p.deck.contains(&charmander()));
    // The card found is revealed to both.
    let events = game.state.events.iter();
    let public = events.filter(|e| e.kind == EventKind::Reveal && e.private_to.is_none());
    assert_eq!(
        public.filter_map(|e| e.card).collect::<Vec<_>>(),
        [charmander()]
    );
    assert_eq!(logged(&game, EventKind::Shuffle).len(), 1);

    // "May": Done takes nothing; everything goes back and the deck is shuffled.
    let mut game = Game::from_state(s.clone(), 1);
    game.step(&Action::PlayTrainer(dusk_ball())).unwrap();
    game.step(&Action::Done).unwrap();
    assert!(in_main(&game));
    assert_eq!(game.state.players[0].deck.len(), 10);
    assert!(game.state.players[0].hand.is_empty());
    assert_eq!(logged(&game, EventKind::Shuffle).len(), 1);

    // No Pokémon in the bottom 7: only Done.
    s.players[0].deck[1] = water();
    let mut game = Game::from_state(s, 1);
    game.step(&Action::PlayTrainer(dusk_ball())).unwrap();
    assert_eq!(game.legal_actions(), vec![Action::Done]);
}
