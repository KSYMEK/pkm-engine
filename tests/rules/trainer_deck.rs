//! Trainers that look at the top of the deck or recover cards from the discard pile: Ciphermaniac, Secret Box,
//! Night Stretcher, Lana's Aid and the deck Items.

use pkm_engine::actions::Action;
use pkm_engine::cards::{CardId, EnergyType};
use pkm_engine::game::Game;
use pkm_engine::observe::token;
use pkm_engine::state::{EventKind, InPlay, Slot};
use pkm_engine::testing::{energy, in_main, logged, print};

use crate::common::{
    can_play, charmander, froakie, play_trainer, sorted, trainer_base, trainer_options, water,
};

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
    // Ordering: Slowpoke first, so it ends on top.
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
    s.players[1].active.as_mut().unwrap().tools = vec![print("TWM", "158")];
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

fn redeemable_ticket() -> CardId {
    print("JTG", "156")
}

fn accompanying_flute() -> CardId {
    print("TWM", "142")
}

/// Redeemable Ticket: the Prize cards go under the deck (shuffled), the same number from the top
/// become the new Prize cards, face down.
#[test]
fn redeemable_ticket_swaps_the_prizes_for_the_top_of_the_deck() {
    let mut s = trainer_base(3);
    s.players[0].hand = vec![redeemable_ticket()];
    s.players[0].prizes = vec![charmander(), froakie(), charmander()];
    let before = s.players[0].deck.len() + s.players[0].prizes.len();
    let mut game = Game::from_state(s, 1);
    play_trainer(&mut game, redeemable_ticket());
    assert!(in_main(&game));
    let p = &game.state.players[0];
    assert_eq!(p.prizes, vec![water(); 3]);
    assert_eq!(p.deck.len() + p.prizes.len(), before);
    assert_eq!(
        sorted(p.deck[..3].to_vec()),
        sorted(vec![charmander(), froakie(), charmander()])
    );
    assert_eq!(logged(&game, EventKind::Shuffle), vec![(0, None, 0)]);
    // Nobody sees the cards move.
    assert!(logged(&game, EventKind::Reveal).is_empty());
    assert_eq!(game.state.players[0].discard, vec![redeemable_ticket()]);

    // With no Prize cards left there is nothing to count: the card can't be played.
    let mut s = trainer_base(3);
    s.players[0].hand = vec![redeemable_ticket()];
    assert!(!can_play(&Game::from_state(s, 1), redeemable_ticket()));
}

/// Accompanying Flute: the top 5 of the opponent's deck are revealed; the owner benches any Basic
/// Pokémon there for them (while the Bench has room); the opponent shuffles the rest back.
#[test]
fn accompanying_flute_benches_basics_from_the_opponents_top_five() {
    let make = |bench: usize, top: [CardId; 5]| {
        let mut s = trainer_base(3);
        s.players[0].hand = vec![accompanying_flute()];
        s.players[1].deck = vec![water(); 5];
        s.players[1].deck.extend(top);
        s.players[1].bench = vec![InPlay::new(charmander(), 0); bench];
        Game::from_state(s, 1)
    };
    let top = [froakie(), water(), charmander(), water(), froakie()];
    let mut game = make(0, top);
    let cards = game.state.cards_of(1).len();
    play_trainer(&mut game, accompanying_flute());
    assert_eq!(logged(&game, EventKind::Reveal).len(), 5);
    // Only the owner decides.
    assert!(game.observe(1).choices.iter().all(|&c| c == 0));
    assert_eq!(
        trainer_options(&game),
        (sorted(vec![charmander(), froakie()]), true)
    );
    game.step(&Action::ChooseCard(froakie())).unwrap();
    game.step(&Action::ChooseCard(charmander())).unwrap();
    game.step(&Action::ChooseCard(froakie())).unwrap();
    // The last Basic was taken: nothing else to ask.
    assert!(in_main(&game));
    let opp = &game.state.players[1];
    let names: Vec<CardId> = opp.bench.iter().map(|m| m.top_card()).collect();
    assert_eq!(names, vec![froakie(), charmander(), froakie()]);
    assert_eq!(opp.deck.len(), 7);
    assert_eq!(game.state.cards_of(1).len(), cards);
    assert_eq!(logged(&game, EventKind::Shuffle), vec![(1, None, 0)]);

    // "Any number": Done stops early; the others are shuffled back.
    let mut game = make(0, top);
    play_trainer(&mut game, accompanying_flute());
    game.step(&Action::ChooseCard(charmander())).unwrap();
    game.step(&Action::Done).unwrap();
    assert!(in_main(&game));
    assert_eq!(game.state.players[1].bench.len(), 1);
    assert_eq!(game.state.players[1].deck.len(), 9);

    // A full Bench after one Pokémon ends the choice.
    let mut game = make(4, top);
    play_trainer(&mut game, accompanying_flute());
    game.step(&Action::ChooseCard(froakie())).unwrap();
    assert!(in_main(&game));
    assert_eq!(game.state.players[1].bench.len(), 5);
    assert_eq!(game.state.players[1].deck.len(), 9);

    // No Basic Pokémon in the top 5: nothing to choose, the deck is still shuffled.
    let mut game = make(0, [water(); 5]);
    play_trainer(&mut game, accompanying_flute());
    assert!(in_main(&game));
    assert!(game.state.players[1].bench.is_empty());
    assert_eq!(game.state.players[1].deck.len(), 10);
    assert_eq!(logged(&game, EventKind::Shuffle), vec![(1, None, 0)]);
}

fn brilliant_blender() -> CardId {
    print("SSP", "164")
}

#[test]
fn brilliant_blender_discards_up_to_five() {
    let fire = energy(EnergyType::Fire);
    let make = || {
        let mut s = trainer_base(3);
        s.players[0].hand = vec![brilliant_blender()];
        s.players[0].deck = vec![
            charmander(),
            froakie(),
            fire,
            water(),
            water(),
            water(),
            fire,
        ];
        Game::from_state(s, 1)
    };
    let mut game = make();
    play_trainer(&mut game, brilliant_blender());
    // Any card of the deck, at least one ("up to 5 cards" of any kind): no `Done` yet.
    assert_eq!(
        trainer_options(&game),
        (sorted(vec![charmander(), froakie(), fire, water()]), false)
    );
    let picks = [charmander(), froakie(), fire, water(), water()];
    for c in picks {
        game.step(&Action::ChooseCard(c)).unwrap();
    }
    // The fifth card ended the search; each discarded card is public, then the deck is shuffled.
    assert!(in_main(&game));
    let p = &game.state.players[0];
    assert_eq!(sorted(p.deck.clone()), sorted(vec![water(), fire]));
    let mut pile = picks.to_vec();
    pile.push(brilliant_blender());
    assert_eq!(sorted(p.discard.clone()), sorted(pile));
    let discards: Vec<_> = picks.iter().map(|&c| (0, Some(c), 0)).collect();
    assert_eq!(logged(&game, EventKind::Discard), discards);
    assert_eq!(logged(&game, EventKind::Shuffle), vec![(0, None, 0)]);

    // `Done` after 2: only those 2 are discarded.
    let mut game = make();
    play_trainer(&mut game, brilliant_blender());
    game.step(&Action::ChooseCard(fire)).unwrap();
    game.step(&Action::ChooseCard(froakie())).unwrap();
    game.step(&Action::Done).unwrap();
    assert!(in_main(&game));
    let p = &game.state.players[0];
    assert_eq!(
        sorted(p.discard.clone()),
        sorted(vec![brilliant_blender(), fire, froakie()])
    );
    assert_eq!(p.deck.len(), 5);
    assert_eq!(logged(&game, EventKind::Shuffle), vec![(0, None, 0)]);

    // An empty deck: not playable.
    let mut s = trainer_base(3);
    s.players[0].hand = vec![brilliant_blender()];
    s.players[0].deck.clear();
    assert!(!can_play(&Game::from_state(s, 1), brilliant_blender()));
}

fn great_haul_net() -> CardId {
    print("CRI", "78")
}

/// Basic Water, 70 HP.
fn totodile() -> CardId {
    print("TEF", "39")
}

/// Basic Water, 50 HP.
fn carvanha() -> CardId {
    print("TEF", "42")
}

#[test]
fn great_haul_net_shuffles_water_back() {
    let fire = energy(EnergyType::Fire);
    let waters = [froakie(), totodile(), carvanha()];
    let make = |discard: Vec<CardId>| {
        let mut s = trainer_base(3);
        s.players[0].hand = vec![great_haul_net()];
        s.players[0].discard = discard;
        Game::from_state(s, 1)
    };
    let full = [waters.to_vec(), vec![water(); 4], vec![fire, charmander()]].concat();

    // "Choose 1 or both": the Pokémon (0), the Energy (1) or both (2); never neither, and a
    // Trainer's "up to" takes at least one card of each half chosen (rulebook update of February
    // 2026). Both: 3 Water Pokémon, then 3 of the 4 Basic Water Energy.
    let modes = vec![
        Action::ChooseNumber(0),
        Action::ChooseNumber(1),
        Action::ChooseNumber(2),
    ];
    let mut game = make(full.clone());
    play_trainer(&mut game, great_haul_net());
    assert_eq!(game.legal_actions(), modes);
    game.step(&Action::ChooseNumber(2)).unwrap();
    assert_eq!(trainer_options(&game), (sorted(waters.to_vec()), false));
    for c in waters {
        game.step(&Action::ChooseCard(c)).unwrap();
    }
    assert_eq!(trainer_options(&game), (vec![water()], false));
    for _ in 0..3 {
        game.step(&Action::ChooseCard(water())).unwrap();
    }
    assert!(in_main(&game));
    let p = &game.state.players[0];
    assert_eq!(p.deck.len(), 16);
    assert_eq!(p.deck.iter().filter(|&&c| c == water()).count(), 13);
    assert!(waters.iter().all(|c| p.deck.contains(c)));
    // Fire stays, the 4th Water Energy stays, and the Item itself is discarded.
    assert_eq!(
        sorted(p.discard.clone()),
        sorted(vec![water(), fire, charmander(), great_haul_net()])
    );
    assert_eq!(logged(&game, EventKind::Shuffle), vec![(0, None, 0)]);

    // Pokémon only: the Energy half is not asked.
    let mut game = make(full.clone());
    play_trainer(&mut game, great_haul_net());
    game.step(&Action::ChooseNumber(0)).unwrap();
    for c in waters {
        game.step(&Action::ChooseCard(c)).unwrap();
    }
    assert!(in_main(&game));
    assert_eq!(game.state.players[0].deck.len(), 13);
    assert_eq!(
        game.state.players[0]
            .discard
            .iter()
            .filter(|&&c| c == water())
            .count(),
        4
    );

    // Energy only: `Done` after the first card, not before ("up to 3").
    let mut game = make(full.clone());
    play_trainer(&mut game, great_haul_net());
    game.step(&Action::ChooseNumber(1)).unwrap();
    assert_eq!(trainer_options(&game), (vec![water()], false));
    game.step(&Action::ChooseCard(water())).unwrap();
    assert_eq!(trainer_options(&game), (vec![water()], true));
    game.step(&Action::Done).unwrap();
    assert!(in_main(&game));
    assert_eq!(game.state.players[0].deck.len(), 11);

    // A half with nothing to find can't be chosen, so the other one is the only choice.
    let mut game = make(vec![froakie()]);
    play_trainer(&mut game, great_haul_net());
    assert_eq!(game.legal_actions(), vec![Action::ChooseNumber(0)]);
    game.step(&Action::ChooseNumber(0)).unwrap();
    assert_eq!(game.legal_actions(), vec![Action::ChooseCard(froakie())]);
    game.step(&Action::ChooseCard(froakie())).unwrap();
    assert!(in_main(&game));
    assert_eq!(game.state.players[0].deck.len(), 11);
    assert_eq!(game.state.players[0].discard, vec![great_haul_net()]);

    // No Water Pokémon and no Basic Water Energy in the discard pile: not playable.
    let game = make(vec![fire, charmander()]);
    assert!(!can_play(&game, great_haul_net()));
}

fn deduction_kit() -> CardId {
    print("SSP", "171")
}

fn hole_digging_shovel() -> CardId {
    print("POR", "74")
}

#[test]
fn deduction_kit_orders_the_top_three_or_puts_them_under() {
    let mut s = trainer_base(3);
    s.players[0].hand = vec![deduction_kit()];
    s.players[0].deck = vec![water(), water(), charmander(), froakie(), water()];
    // Mode 0: put them back.
    let mut game = Game::from_state(s.clone(), 1);
    play_trainer(&mut game, deduction_kit());
    assert_eq!(
        game.legal_actions(),
        vec![Action::ChooseNumber(0), Action::ChooseNumber(1)]
    );
    game.step(&Action::ChooseNumber(0)).unwrap();
    // The look order from the top is Water, Froakie, Charmander; I put them back as Froakie
    // (the first chosen, on top), Water, then Charmander (the last card, placed without asking).
    assert_eq!(
        trainer_options(&game),
        (sorted(vec![water(), froakie(), charmander()]), false)
    );
    game.step(&Action::ChooseCard(froakie())).unwrap();
    game.step(&Action::ChooseCard(water())).unwrap();
    assert!(in_main(&game));
    let deck = &game.state.players[0].deck;
    assert_eq!(deck.len(), 5);
    assert_eq!(
        (deck[4], deck[3], deck[2]),
        (froakie(), water(), charmander())
    );
    // The owner knows the new top; the opponent learns nothing.
    assert_eq!(game.observe(0).deck_top, token(froakie()));
    assert_eq!(game.observe(1).deck_top, 0);

    // Mode 1: shuffled under the deck.
    let mut game = Game::from_state(s.clone(), 1);
    play_trainer(&mut game, deduction_kit());
    game.step(&Action::ChooseNumber(1)).unwrap();
    assert!(in_main(&game));
    let deck = &game.state.players[0].deck;
    assert_eq!(deck.len(), 5);
    assert_eq!(
        sorted(deck[..3].to_vec()),
        sorted(vec![charmander(), froakie(), water()])
    );

    // An empty deck: it can't be played.
    s.players[0].deck = vec![];
    assert!(!can_play(&Game::from_state(s, 1), deduction_kit()));
}

#[test]
fn hole_digging_shovel_discards_the_top_two() {
    let mut s = trainer_base(3);
    s.players[0].hand = vec![hole_digging_shovel()];
    s.players[0].deck = vec![water(), froakie(), charmander()];
    let mut game = Game::from_state(s.clone(), 1);
    play_trainer(&mut game, hole_digging_shovel());
    assert!(in_main(&game));
    assert_eq!(game.state.players[0].deck, vec![water()]);
    assert_eq!(
        game.state.players[0].discard,
        vec![hole_digging_shovel(), charmander(), froakie()]
    );
    assert_eq!(logged(&game, EventKind::Discard).len(), 2);

    // One card left: only that one goes.
    s.players[0].deck = vec![froakie()];
    let mut game = Game::from_state(s, 1);
    play_trainer(&mut game, hole_digging_shovel());
    assert!(game.state.players[0].deck.is_empty());
    assert_eq!(logged(&game, EventKind::Discard).len(), 1);
}

fn raifort() -> CardId {
    print("TWM", "161")
}

#[test]
fn raifort_discards_some_of_the_top_five_and_reorders_the_rest() {
    let fire = energy(EnergyType::Fire);
    let mut s = trainer_base(3);
    s.players[0].hand = vec![raifort()];
    // The top 5 (the end of the vector): Charmander, Froakie, Slowpoke, Ultra Ball, Fire.
    s.players[0].deck = vec![
        water(),
        charmander(),
        froakie(),
        slowpoke(),
        ultra_ball(),
        fire,
    ];
    let mut game = Game::from_state(s.clone(), 1);
    play_trainer(&mut game, raifort());
    // Any of them, one at a time; Done stops.
    let all = sorted(vec![
        charmander(),
        froakie(),
        slowpoke(),
        ultra_ball(),
        fire,
    ]);
    assert_eq!(trainer_options(&game), (all, true));
    game.step(&Action::ChooseCard(fire)).unwrap();
    game.step(&Action::ChooseCard(froakie())).unwrap();
    game.step(&Action::Done).unwrap();
    // The other three go back on top in my order: Slowpoke first (the top), then Charmander,
    // Ultra Ball last.
    assert_eq!(trainer_options(&game).0.len(), 3);
    game.step(&Action::ChooseCard(slowpoke())).unwrap();
    game.step(&Action::ChooseCard(charmander())).unwrap();
    assert!(in_main(&game));
    let me = &game.state.players[0];
    assert_eq!(
        me.deck,
        vec![water(), ultra_ball(), charmander(), slowpoke()]
    );
    assert_eq!(
        sorted(me.discard.clone()),
        sorted(vec![raifort(), fire, froakie()])
    );
    assert_eq!(logged(&game, EventKind::Discard).len(), 2);

    // Discarding none: the deck is as it was.
    let mut game = Game::from_state(s.clone(), 1);
    play_trainer(&mut game, raifort());
    game.step(&Action::Done).unwrap();
    // Choosing from the top down restores the old order (Charmander, the last card, goes under).
    for c in [fire, ultra_ball(), slowpoke(), froakie()] {
        game.step(&Action::ChooseCard(c)).unwrap();
    }
    assert!(in_main(&game));
    assert_eq!(game.state.players[0].deck, s.players[0].deck);
    assert_eq!(game.state.players[0].discard, vec![raifort()]);

    // An empty deck: it can't be played.
    s.players[0].deck.clear();
    assert!(!can_play(&Game::from_state(s, 1), raifort()));
}

/// Player 0 attacks with `attacker` (given Energy); both decks are `deck` (top = last card).
fn look_attack(attacker: CardId, types: &[EnergyType], index: u8, deck: Vec<CardId>) -> Game {
    let mut s = trainer_base(3);
    let mut mon = InPlay::new(attacker, 0);
    mon.energy = types.iter().map(|&t| energy(t)).collect();
    s.players[0].active = Some(mon);
    s.players[0].deck = deck;
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(index)).unwrap();
    game
}

/// Ten cards, top last: the top 8 hold a Charmander and a Froakie, the 2 below hold Froakies.
fn ten_cards() -> Vec<CardId> {
    let (w, c, f) = (water(), charmander(), froakie());
    vec![f, f, w, w, c, w, w, w, w, f]
}

#[test]
fn look_at_the_top_and_bench_the_pokemon_found() {
    // Reuniclus TEF 72 Summoning Gate (0, [C], top 8), Tatsugiri ex SSP 142 Cinnabar Lure
    // (1, [R, W, D], top 10) and Mega Delphox ex PBL 8 Trick Portal (0, [R], top 9): any number
    // of the Pokémon looked at go onto the Bench, the rest back into the deck, then a shuffle.
    let (c, f) = (charmander(), froakie());
    let mut game = look_attack(print("TEF", "72"), &[EnergyType::Water], 0, ten_cards());
    // Only the top 8 are seen: the 2 Froakie at the bottom are not.
    assert_eq!(trainer_options(&game), (sorted(vec![c, f]), true));
    // Only the owner sees what was looked at.
    assert!(game.observe(1).choices.iter().all(|&t| t == 0));
    game.step(&Action::ChooseCard(f)).unwrap();
    game.step(&Action::ChooseCard(c)).unwrap();
    // The rest of the cards looked at are not Pokémon: only Done is left.
    assert_eq!(game.legal_actions(), vec![Action::Done]);
    game.step(&Action::Done).unwrap();
    assert!(in_main(&game));
    let bench: Vec<CardId> = game.state.players[0]
        .bench
        .iter()
        .map(|m| m.top_card())
        .collect();
    assert_eq!(bench, vec![f, c]);
    assert_eq!(game.state.players[0].deck.len(), 8);
    assert_eq!(logged(&game, EventKind::Shuffle).len(), 1);
    assert_eq!((game.state.turn, game.state.current), (4, 1));

    // Taking none is allowed: everything goes back.
    let mut game = look_attack(print("TEF", "72"), &[EnergyType::Water], 0, ten_cards());
    game.step(&Action::Done).unwrap();
    assert!(game.state.players[0].bench.is_empty());
    assert_eq!(game.state.players[0].deck.len(), 10);

    // Tatsugiri looks at all 10: the two Froakie below count too.
    let fire_water_dark = [EnergyType::Fire, EnergyType::Water, EnergyType::Darkness];
    let mut game = look_attack(print("SSP", "142"), &fire_water_dark, 1, ten_cards());
    game.step(&Action::ChooseCard(f)).unwrap();
    game.step(&Action::ChooseCard(f)).unwrap();
    game.step(&Action::ChooseCard(f)).unwrap();
    game.step(&Action::Done).unwrap();
    assert_eq!(game.state.players[0].bench.len(), 3);
    assert_eq!(game.state.players[0].deck.len(), 7);

    // Mega Delphox ex: top 9. The Bench holds 4: room for one more only.
    let mut s = trainer_base(3);
    let mut delphox = InPlay::new(print("PBL", "8"), 0);
    delphox.energy = vec![energy(EnergyType::Fire)];
    s.players[0].active = Some(delphox);
    s.players[0].bench = vec![InPlay::new(c, 0); 4];
    s.players[0].deck = ten_cards();
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(trainer_options(&game), (sorted(vec![c, f]), true));
    game.step(&Action::ChooseCard(c)).unwrap();
    // The Bench is full: the choice ends by itself.
    assert!(in_main(&game));
    assert_eq!(game.state.players[0].bench.len(), 5);
    assert_eq!(game.state.players[0].deck.len(), 9);

    // An empty deck: nothing is looked at and nothing is shuffled.
    let game = look_attack(print("TEF", "72"), &[EnergyType::Water], 0, vec![]);
    assert!(in_main(&game));
    assert!(logged(&game, EventKind::Shuffle).is_empty());
}

#[test]
fn look_at_the_top_and_reveal_pokemon_into_the_hand() {
    // Tropius PBL 1 Fruity Aroma (0, [C], top 6): any number of the Pokémon found are revealed
    // and go into the hand; the rest go back into the deck, then a shuffle.
    let (c, f) = (charmander(), froakie());
    let w = water();
    let deck = vec![c, f, f, w, c, w, f];
    let mut game = look_attack(print("PBL", "1"), &[EnergyType::Water], 0, deck.clone());
    // The top 6 are the last six cards: the Charmander at the very bottom is not among them.
    assert_eq!(trainer_options(&game), (sorted(vec![c, f]), true));
    game.step(&Action::ChooseCard(c)).unwrap();
    game.step(&Action::Done).unwrap();
    assert_eq!(game.state.players[0].hand, vec![c]);
    assert_eq!(game.state.players[0].deck.len(), 6);
    // The card taken is revealed (`hidden_info.rs` checks who sees it).
    assert!(logged(&game, EventKind::Reveal).contains(&(0, Some(c), 0)));
    assert_eq!(logged(&game, EventKind::Shuffle).len(), 1);
    // No Pokémon among the top 6: only Done.
    let mut game = look_attack(print("PBL", "1"), &[EnergyType::Water], 0, vec![w; 8]);
    assert_eq!(trainer_options(&game), (vec![], true));
    game.step(&Action::Done).unwrap();
    assert!(game.state.players[0].hand.is_empty());
    assert_eq!(game.state.players[0].deck.len(), 8);
}
