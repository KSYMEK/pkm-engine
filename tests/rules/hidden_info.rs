//! What each side can and cannot see: hidden cards, looked-at cards and the opponent's choices.

use pkm_engine::actions::{Action, Side};
use pkm_engine::cards::{CardId, EnergyType, find_by_name};
use pkm_engine::deck::Deck;
use pkm_engine::deck_search_owner;
use pkm_engine::effects::PromptKind;
use pkm_engine::encode::action_mask;
use pkm_engine::game::Game;
use pkm_engine::observe::{EVENT_ROWS, observe, token};
use pkm_engine::replay::player_view;
use pkm_engine::state::{Decision, EventKind, InPlay, Pending, Slot, State};
use pkm_engine::testing::{blank_state, energy, in_play, print};
use rand::{RngExt, SeedableRng};
use rand_chacha::ChaCha8Rng;
use std::fs;

use crate::common::{charmander, dragapult, froakie, hits, observe_base, water};

fn charmeleon() -> CardId {
    print("PFL", "12")
}

#[test]
fn seek_inspiration_discard_and_choice_are_public() {
    let (slowking, zeraora) = (print("SCR", "58"), print("DRI", "78"));
    let mut s = observe_base(3);
    let mut attacker = InPlay::new(slowking, 0);
    attacker.energy = vec![energy(EnergyType::Psychic), energy(EnergyType::Water)];
    s.players[0].active = Some(attacker);
    s.players[0].deck.push(zeraora);
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(0)).unwrap();

    let (mine, theirs) = (game.observe(0), game.observe(1));
    // The discarded top card is public: both logs and both views of the discard pile.
    let discard = EventKind::Discard as i32 + 1;
    assert_eq!(mine.events[EVENT_ROWS - 1], [discard, 0, token(zeraora), 0]);
    assert_eq!(
        theirs.events[EVENT_ROWS - 1],
        [discard, 1, token(zeraora), 0]
    );
    assert_eq!(mine.discard[0][0], token(zeraora));
    assert_eq!(theirs.discard[1][0], token(zeraora));
    // Effect decision of Slowking's attack, kind ChooseAttack (decision[2] = 15).
    assert_eq!(mine.decision, [8, token(slowking), 15]);
    assert_eq!(PromptKind::ChooseAttack as i32 + 1, 15);
    assert_eq!(theirs.decision, mine.decision);
    // Attacks are chosen by action, not by card: no `choices` for anyone.
    assert!(mine.choices.iter().chain(&theirs.choices).all(|&c| c == 0));
}

/// Recon Directive looks at the top 2 cards for its owner only; Ultra Ball's find is public.
#[test]
fn reveal_visibility() {
    let (drakloak, ultra_ball) = (print("TWM", "129"), print("MEG", "131"));
    let fire = energy(EnergyType::Fire);
    let reveal = EventKind::Reveal as i32 + 1;
    let reveals = |rows: &[[i32; 4]; 32]| -> Vec<i32> {
        rows.iter()
            .filter(|r| r[0] == reveal)
            .map(|r| r[2])
            .collect()
    };

    let mut s = observe_base(3);
    s.players[0].bench.push(InPlay::new(drakloak, 0));
    s.players[0].deck = vec![fire, charmeleon(), froakie()];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::UseAbility {
        slot: Slot::Bench(0),
        index: 0,
    })
    .unwrap();
    let (mine, theirs) = (game.observe(0), game.observe(1));
    let mut top = [token(charmeleon()), token(froakie())];
    top.sort();
    assert_eq!(
        reveals(&mine.events),
        vec![token(charmeleon()), token(froakie())]
    );
    assert_eq!(reveals(&theirs.events), Vec::<i32>::new());
    // Both see that the Ability was used, and what is being resolved.
    let ability = [EventKind::Ability as i32 + 1, 0, token(drakloak), 0];
    assert_eq!(mine.events[31 - 2], ability);
    assert_eq!(theirs.events[31], [ability[0], 1, token(drakloak), 0]);
    // Prompt kind LookTop (9) + 1.
    assert_eq!(mine.decision, [8, token(drakloak), 10]);
    assert_eq!(theirs.decision, [8, token(drakloak), 10]);
    assert_eq!(mine.choices[..3], [top[0], top[1], 0]);
    assert_eq!(theirs.choices, [0; 64]);

    // Ultra Ball: the discard choice and the search candidates are the decider's only;
    // the card found is revealed to both.
    let mut s = observe_base(3);
    s.players[0].hand = vec![ultra_ball, fire, fire, charmander()];
    s.players[0].deck.push(charmeleon());
    let mut game = Game::from_state(s, 1);
    game.step(&Action::PlayTrainer(ultra_ball)).unwrap();
    game.step(&Action::ChooseCard(fire)).unwrap();
    game.step(&Action::ChooseCard(fire)).unwrap();
    let (mine, theirs) = (game.observe(0), game.observe(1));
    assert_eq!(mine.choices[..2], [token(charmeleon()), 0]);
    assert_eq!(theirs.choices, [0; 64]);
    // Prompt kind Search (2) + 1: the discards are done.
    assert_eq!(theirs.decision, [8, token(ultra_ball), 3]);
    game.step(&Action::ChooseCard(charmeleon())).unwrap();
    for player in [0, 1] {
        let obs = game.observe(player);
        assert_eq!(reveals(&obs.events), vec![token(charmeleon())]);
        assert_eq!(obs.decision, [0, 0, 0]);
    }
}

#[test]
fn observation_ignores_hidden_information() {
    let mut a = observe_base(3);
    a.players[0].deck[0] = charmander();
    a.players[1].hand = vec![charmander(), charmander()];
    let mut b = a.clone();
    // My own cards (my decklist) are known, not where they lie: Charmander moves to my prizes.
    b.players[0].deck[0] = energy(EnergyType::Water);
    b.players[0].prizes[0] = charmander();
    // The opponent's hidden cards may be anything.
    b.players[1].hand = vec![froakie(), energy(EnergyType::Fire)];
    b.players[1].prizes = vec![froakie(); 6];
    b.players[1].deck = vec![froakie(); 10];
    assert_eq!(
        Game::from_state(a, 1).observe(0),
        Game::from_state(b, 1).observe(0)
    );

    // A pending decision of the opponent shows no choices to the observer.
    let mut s = blank_state(0, 0);
    s.players[1].hand = vec![charmander(), froakie()];
    s.pending.push(Pending {
        player: 1,
        decision: Decision::SetupActive,
    });
    let game = Game::from_state(s, 1);
    assert_eq!(game.observe(0).choices, [0; 64]);
    assert_eq!(game.observe(0).decision, [3, 0, 0]);
    assert_ne!(game.observe(1).choices, [0; 64]);
}

#[test]
fn setup_placement_is_hidden_in_turn_zero() {
    let fire = Deck::parse(&fs::read_to_string("decks/vanilla-fire.txt").unwrap()).unwrap();
    let water = Deck::parse(&fs::read_to_string("decks/vanilla-water.txt").unwrap()).unwrap();
    let mut game = Game::new(&fire, &water, 3).unwrap();
    let first = loop {
        let first = game.state.first_player;
        let placed = game.state.players[first].active.is_some();
        if game.state.turn == 0 && placed && game.state.decision_player() != first {
            break first;
        }
        assert_eq!(
            game.state.turn, 0,
            "setup ended before the opponent decided"
        );
        let action = game.legal_actions()[0].clone();
        game.step(&action).unwrap();
    };
    let other = 1 - first;
    let seen = game.observe(other);
    assert_eq!(seen.pokemon[1], [[0; 5]; 9]);
    assert_eq!(seen.energy[1], [[0; 16]; 9]);
    assert_eq!(seen.pokemon_feats[1], [[0.0; 34]; 9]);
    // Setup Bench events of `first` are private too.
    let bench = EventKind::Bench as i32 + 1;
    assert!(!seen.events.iter().any(|r| r[0] == bench && r[1] == 1));
    assert_ne!(game.observe(first).pokemon[0][0][0], 0);
}

#[test]
fn academy_top_card_is_private_to_its_owner() {
    let academy = print("SFA", "54");
    let mut s = observe_base(3);
    s.stadium = Some((academy, 1));
    s.players[0].hand = vec![charmander(), froakie()];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::UseStadium).unwrap();
    // The candidates are the decider's only; kind HandToDeckTop (15) + 1.
    assert_eq!(game.observe(0).decision[2], 16);
    assert_eq!(PromptKind::HandToDeckTop as i32 + 1, 16);
    assert_eq!(game.observe(1).choices, [0; 64]);

    game.step(&Action::ChooseCard(charmander())).unwrap();
    let used = EventKind::UseStadium as i32 + 1;
    let reveal = EventKind::Reveal as i32 + 1;
    assert_eq!(
        game.observe(0).events[31],
        [reveal, 0, token(charmander()), 0]
    );
    assert_eq!(game.observe(0).events[30], [used, 0, token(academy), 0]);
    // The opponent sees the use, not the card.
    assert_eq!(game.observe(1).events[31], [used, 1, token(academy), 0]);
}

#[test]
fn ciphermaniac_top_cards_are_private_to_their_owner() {
    let ciphermaniac = print("TEF", "145");
    let ultra_ball = print("MEG", "131");
    let mut s = observe_base(3);
    s.players[0].hand = vec![ciphermaniac];
    s.players[0].deck = vec![
        energy(EnergyType::Water),
        froakie(),
        ultra_ball,
        energy(EnergyType::Water),
    ];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::PlayTrainer(ciphermaniac)).unwrap();
    // The candidates are the decider's only.
    assert_eq!(game.observe(1).choices, [0; 64]);
    game.step(&Action::ChooseCard(ultra_ball)).unwrap();
    game.step(&Action::ChooseCard(froakie())).unwrap();
    // Ordering: Froakie first, so it ends on top (known only to its owner).
    game.step(&Action::ChooseCard(froakie())).unwrap();

    // Oldest to newest: the first card put back (the top card), then the one under it.
    let reveal = EventKind::Reveal as i32 + 1;
    let rows = |player: usize| -> Vec<[i32; 4]> {
        let obs = game.observe(player);
        obs.events
            .iter()
            .copied()
            .filter(|e| e[0] == reveal)
            .collect()
    };
    assert_eq!(
        rows(0),
        vec![
            [reveal, 0, token(froakie()), 0],
            [reveal, 0, token(ultra_ball), 0]
        ]
    );
    assert!(rows(1).is_empty());
}

#[test]
fn deduction_kit_ordering_is_private_to_its_owner() {
    let kit = print("SSP", "171");
    let mut s = observe_base(3);
    s.players[0].hand = vec![kit];
    s.players[0].deck = vec![
        energy(EnergyType::Water),
        froakie(),
        charmander(),
        energy(EnergyType::Water),
    ];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::PlayTrainer(kit)).unwrap();
    game.step(&Action::ChooseNumber(0)).unwrap();
    // The cards to order are shown to the decider only.
    assert_ne!(game.observe(0).choices, [0; 64]);
    assert_eq!(game.observe(1).choices, [0; 64]);
    game.step(&Action::ChooseCard(froakie())).unwrap();

    // Froakie went on top first (the first card chosen is the top); Water and Charmander are left.
    let reveal = EventKind::Reveal as i32 + 1;
    let rows = |player: usize| -> Vec<[i32; 4]> {
        let obs = game.observe(player);
        obs.events
            .iter()
            .copied()
            .filter(|e| e[0] == reveal)
            .collect()
    };
    assert!(!rows(0).is_empty());
    assert!(rows(1).is_empty());
    assert_ne!(game.observe(0).deck_top, 0);
    assert_eq!(game.observe(1).deck_top, 0);
}

/// Shuffles the hidden cards of `opp` (deck, hand, prizes) among themselves and scrambles its
/// private events, keeping the zone sizes.
fn scramble_hidden(s: &State, opp: usize, rng: &mut ChaCha8Rng) -> State {
    let mut t = s.clone();
    let p = &mut t.players[opp];
    let (d, h) = (p.deck.len(), p.hand.len());
    let mut pool: Vec<CardId> = [p.deck.clone(), p.hand.clone(), p.prizes.clone()].concat();
    for i in (1..pool.len()).rev() {
        pool.swap(i, rng.random_range(0..=i));
    }
    p.deck = pool[..d].to_vec();
    p.hand = pool[d..d + h].to_vec();
    p.prizes = pool[d + h..].to_vec();
    for e in t.events.iter_mut() {
        if e.private_to == Some(opp as u8) {
            e.card = e.card.map(|c| if c == 0 { 1 } else { c - 1 });
            e.value = e.value.wrapping_add(77);
        }
    }
    t
}

#[test]
fn views_and_mask_do_not_depend_on_the_opponents_hidden_cards() {
    let read = |p: &str| Deck::parse(&fs::read_to_string(p).unwrap()).unwrap();
    let slowking = read("decks/meta/slowking.txt");
    let dragapult = read("decks/meta/dragapult.txt");
    for (a, b) in [(&slowking, &slowking), (&slowking, &dragapult)] {
        for seed in 0..4 {
            let mut game = Game::new(a, b, seed).unwrap();
            let mut rng = ChaCha8Rng::seed_from_u64(seed);
            let mut step = 0;
            while !game.is_over() {
                // Sampled steps only: the check is quadratic in the game length.
                if game.state.turn > 0 && step % 5 == 0 {
                    for viewer in 0..2 {
                        let s = &game.state;
                        let t = scramble_hidden(s, 1 - viewer, &mut rng);
                        assert_eq!(observe(s, viewer), observe(&t, viewer));
                        assert_eq!(player_view(s, viewer), player_view(&t, viewer));
                        if s.decision_player() == viewer {
                            assert_eq!(action_mask(s), action_mask(&t));
                        }
                    }
                }
                let legal = game.legal_actions();
                game.step(&legal[rng.random_range(0..legal.len())]).unwrap();
                step += 1;
            }
        }
    }
}

/// Ruler's Roar looks at the top 4 cards: only the owner sees them, in the log and as choices.
#[test]
fn looked_at_cards_are_private_to_their_owner() {
    let rayquaza = print("DLR", "84");
    let (fire, lightning) = (energy(EnergyType::Fire), energy(EnergyType::Lightning));
    let reveal = EventKind::Reveal as i32 + 1;
    let reveals = |rows: &[[i32; 4]; 32]| rows.iter().filter(|r| r[0] == reveal).count();

    let mut s = observe_base(3);
    s.players[0].hand = vec![rayquaza];
    s.players[0].deck = vec![charmander(), fire, lightning, froakie(), charmeleon()];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::PlayBasic(rayquaza)).unwrap();
    game.step(&Action::Yes).unwrap();
    let (mine, theirs) = (game.observe(0), game.observe(1));
    assert_eq!(reveals(&mine.events), 4);
    assert_eq!(reveals(&theirs.events), 0);
    let mut found = [token(fire), token(lightning)];
    found.sort();
    assert_eq!(mine.choices[..3], [found[0], found[1], 0]);
    assert_eq!(theirs.choices, [0; 64]);
    // Prompt kind LookTop (9) + 1, for both: the question is public, the cards are not.
    assert_eq!(mine.decision, [8, token(rayquaza), 10]);
    assert_eq!(theirs.decision, [8, token(rayquaza), 10]);
}

/// Attract Customers opens its decision even when the top 6 hold no Supporter, so the opponent's
/// observation is the same with or without a match.
#[test]
fn a_look_without_a_match_looks_the_same_to_the_opponent() {
    let (tatsugiri, judge) = (print("TWM", "131"), print("SVI", "176"));
    let fire = energy(EnergyType::Fire);
    let build = |deck: Vec<CardId>| {
        let mut s = observe_base(3);
        s.players[0].active = Some(InPlay::new(tatsugiri, 0));
        s.players[0].deck = deck;
        let mut game = Game::from_state(s, 1);
        game.step(&Action::UseAbility {
            slot: Slot::Active,
            index: 0,
        })
        .unwrap();
        game
    };
    let hit = build(vec![fire, fire, fire, fire, fire, judge]);
    let miss = build(vec![fire; 6]);
    assert_eq!(miss.legal_actions(), vec![Action::Done]);
    assert_eq!(hit.observe(1).decision, miss.observe(1).decision);
    assert_eq!(hit.observe(1).events, miss.observe(1).events);
    assert_eq!(hit.observe(1).choices, [0; 64]);
    assert_eq!(miss.observe(1).choices, [0; 64]);
    assert_eq!(miss.observe(0).choices, [0; 64]);
}

/// Sorted tokens of `cards`.
fn tokens(cards: &[CardId]) -> Vec<i32> {
    let mut out: Vec<i32> = cards.iter().map(|&c| token(c)).collect();
    out.sort();
    out
}

#[test]
fn decklist_is_my_own_sorted_list_for_the_whole_game() {
    let read = |p: &str| Deck::parse(&fs::read_to_string(p).unwrap()).unwrap();
    let (fire, water) = (
        read("decks/vanilla-fire.txt"),
        read("decks/vanilla-water.txt"),
    );
    let (mine, theirs) = (tokens(&fire.cards), tokens(&water.cards));
    assert_ne!(mine, theirs);
    let mut game = Game::new(&fire, &water, 5).unwrap();
    let mut rng = ChaCha8Rng::seed_from_u64(5);
    while !game.is_over() {
        assert_eq!(game.observe(0).decklist.to_vec(), mine);
        assert_eq!(game.observe(1).decklist.to_vec(), theirs);
        let legal = game.legal_actions();
        game.step(&legal[rng.random_range(0..legal.len())]).unwrap();
    }
}

#[test]
fn deck_cards_show_my_whole_deck_only_while_i_search_it() {
    let ultra_ball = print("MEG", "131");
    let (fire, water) = (energy(EnergyType::Fire), energy(EnergyType::Water));
    // Ultra Ball: discard 2, then search the deck for a Pokémon.
    let play = |deck: Vec<CardId>| {
        let mut s = observe_base(3);
        s.players[0].hand = vec![ultra_ball, fire, fire, charmander()];
        s.players[0].deck = deck;
        let mut game = Game::from_state(s, 1);
        game.step(&Action::PlayTrainer(ultra_ball)).unwrap();
        game
    };
    let deck = vec![water, charmeleon(), water, froakie()];
    let mut game = play(deck.clone());
    assert_eq!(game.observe(0).deck_cards, [0; 60]);
    game.step(&Action::ChooseCard(fire)).unwrap();
    game.step(&Action::ChooseCard(fire)).unwrap();
    // The search: my whole deck, sorted, for me only.
    let seen = game.observe(0).deck_cards;
    assert_eq!(seen[..4], tokens(&deck)[..]);
    assert_eq!(seen[4..], [0; 56]);
    assert_eq!(game.observe(1).deck_cards, [0; 60]);
    // The deck order does not leak.
    let mut reversed = play(deck.iter().rev().copied().collect());
    reversed.step(&Action::ChooseCard(fire)).unwrap();
    reversed.step(&Action::ChooseCard(fire)).unwrap();
    assert_eq!(reversed.observe(0), game.observe(0));
    assert_eq!(reversed.observe(1), game.observe(1));
    // After the search: hidden again.
    game.step(&Action::ChooseCard(charmeleon())).unwrap();
    assert_eq!(game.observe(0).deck_cards, [0; 60]);
}

/// The non-zero choices of an observation.
fn shown(choices: &[i32]) -> Vec<i32> {
    choices.iter().copied().filter(|&c| c != 0).collect()
}

/// Evolving from the deck (Cellular Evolution) is a deck search: its decision opens even when
/// nothing matches, and only the searcher sees the deck and the candidates.
#[test]
fn evolving_from_the_deck_shows_the_deck_to_the_searcher_only() {
    let (duosion, abra, kadabra) = (print("BLK", "38"), print("MEG", "54"), print("MEG", "55"));
    let water = energy(EnergyType::Water);
    let attack = |deck: Vec<CardId>| {
        let mut s = observe_base(3);
        let mut attacker = InPlay::new(duosion, 0);
        attacker.energy = vec![water];
        s.players[0].active = Some(attacker);
        s.players[0].bench = vec![InPlay::new(abra, 0)];
        s.players[0].deck = deck;
        let mut game = Game::from_state(s, 1);
        game.step(&Action::Attack(0)).unwrap();
        game
    };
    let mut hit = attack(vec![water, kadabra, water]);
    let miss = attack(vec![water, water, water]);
    assert_eq!(
        hit.legal_actions(),
        vec![Action::ChooseCard(kadabra), Action::Done]
    );
    assert_eq!(miss.legal_actions(), vec![Action::Done]);
    let seen = hit.observe(0);
    assert_eq!(seen.deck_cards[..3], tokens(&[water, kadabra, water])[..]);
    assert_eq!(shown(&seen.choices), vec![token(kadabra)]);
    // The opponent sees the same in both games: no deck, no candidates.
    assert_eq!(hit.observe(1), miss.observe(1));
    assert_eq!(hit.observe(1).deck_cards, [0; 60]);
    assert!(shown(&hit.observe(1).choices).is_empty());
    // While the found card waits for its Pokémon, the deck stays the searcher's only.
    hit.step(&Action::ChooseCard(kadabra)).unwrap();
    assert_eq!(hit.observe(0).deck_cards[..2], tokens(&[water, water])[..]);
    assert_eq!(hit.observe(1).deck_cards, [0; 60]);
}

/// The opponent's hand: a reveal is public, the candidates are the decider's only, and when
/// the opponent discards, THEY decide from their own hand.
#[test]
fn opponents_hand_choices_are_private_to_the_decider() {
    let (eri, xerosic, ball) = (print("TEF", "146"), print("SFA", "64"), print("MEG", "131"));
    let (fire, water) = (energy(EnergyType::Fire), energy(EnergyType::Water));
    let reveal = EventKind::Reveal as i32 + 1;

    // Eri: both see the Reveal rows, only the player choosing sees the Items.
    let mut s = observe_base(3);
    s.players[0].hand = vec![eri];
    s.players[1].hand = vec![ball, ball, fire, water];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::PlayTrainer(eri)).unwrap();
    let (mine, theirs) = (game.observe(0), game.observe(1));
    assert_eq!(shown(&mine.choices), vec![token(ball)]);
    assert_eq!(theirs.choices, [0; 64]);
    // Prompt kind ChooseFromOppHand (22) + 1.
    assert_eq!(mine.decision, [8, token(eri), 23]);
    assert_eq!(theirs.decision, [8, token(eri), 23]);
    for obs in [&mine, &theirs] {
        assert_eq!(obs.events.iter().filter(|r| r[0] == reveal).count(), 4);
    }
    // Their own hand is as before; mine doesn't show it.
    assert_eq!(shown(&theirs.hand), tokens(&[ball, ball, fire, water]));
    assert!(shown(&mine.hand).is_empty());
    let (view0, view1) = (player_view(&game.state, 0), player_view(&game.state, 1));
    assert!(view0.players[1].hand.is_empty());
    assert!(view0.pending.is_some() && view1.pending.is_none());
    assert_eq!(
        view1.events.iter().filter(|e| e.kind == "Reveal").count(),
        4
    );
    assert_eq!(
        view0.events.iter().filter(|e| e.kind == "Reveal").count(),
        4
    );

    // Xerosic: the opponent decides, from their own hand; I see nothing.
    let mut s = observe_base(3);
    s.players[0].hand = vec![xerosic];
    s.players[1].hand = vec![ball, fire, water, water, fire];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::PlayTrainer(xerosic)).unwrap();
    let (mine, theirs) = (game.observe(0), game.observe(1));
    assert_eq!(shown(&theirs.choices), tokens(&[ball, fire, water]));
    assert_eq!(mine.choices, [0; 64]);
    // Prompt kind OppDiscardsFromHand (23) + 1, the same code for both.
    assert_eq!(theirs.decision, [8, token(xerosic), 24]);
    assert_eq!(mine.decision, [8, token(xerosic), 24]);
    assert_eq!(theirs.global[2], 1.0);
    assert_eq!(mine.global[2], 0.0);
    assert!(shown(&mine.hand).is_empty());
    assert_eq!(shown(&theirs.hand).len(), 5);
    let (view0, view1) = (player_view(&game.state, 0), player_view(&game.state, 1));
    assert!(view0.pending.is_none() && view1.pending.is_some());
    assert!(view0.players[1].hand.is_empty());
    assert_eq!(view1.players[1].hand.len(), 5);
    // Their discard is public once it happens.
    game.step(&Action::ChooseCard(ball)).unwrap();
    game.step(&Action::ChooseCard(fire)).unwrap();
    let discard = EventKind::Discard as i32 + 1;
    for viewer in 0..2 {
        let rows = game.observe(viewer).events;
        let seen = rows.iter().filter(|r| r[0] == discard).count();
        assert_eq!(seen, 2, "viewer {viewer}");
    }
    assert_eq!(game.observe(0).discard[1][..2], tokens(&[ball, fire])[..]);

    // A random discard (Mienfoo Knock Off) is public once discarded; the hand stays hidden.
    let mut s = observe_base(3);
    let mut mon = InPlay::new(print("SCR", "83"), 0);
    mon.energy = vec![energy(EnergyType::Fighting)];
    s.players[0].active = Some(mon);
    s.players[1].hand = vec![ball, fire];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(0)).unwrap();
    let gone = game.state.players[1].discard[0];
    for viewer in 0..2 {
        let rows = game.observe(viewer).events;
        let row = rows
            .iter()
            .find(|r| r[0] == discard)
            .expect("public Discard");
        assert_eq!(row[2], token(gone));
        assert_eq!(game.observe(viewer).decision[2], 0);
    }
    assert!(shown(&game.observe(0).hand).is_empty());
}

/// Hassel looks at the top 8 cards for its owner only: no choices and no card events for the opponent.
#[test]
fn hassel_top_cards_are_private() {
    let hassel = print("TWM", "151");
    let reveal = EventKind::Reveal as i32 + 1;
    let mut s = observe_base(3);
    s.players[0].hand = vec![hassel];
    s.players[0].deck = vec![energy(EnergyType::Fire); 8];
    s.ko_last_turn[0] = true;
    let mut game = Game::from_state(s, 1);
    game.step(&Action::PlayTrainer(hassel)).unwrap();
    let (mine, theirs) = (game.observe(0), game.observe(1));
    let fire = token(energy(EnergyType::Fire));
    assert_eq!(mine.choices[..2], [fire, 0]);
    assert_eq!(theirs.choices, [0; 64]);
    let reveals = |rows: &[[i32; 4]; 32]| rows.iter().filter(|r| r[0] == reveal).count();
    assert_eq!(reveals(&mine.events), 8);
    assert_eq!(reveals(&theirs.events), 0);
}

/// Dusk Ball looks at the bottom 7 cards for its owner only; the Pokémon found is revealed to both.
#[test]
fn dusk_ball_bottom_cards_are_private() {
    let dusk_ball = print("SSP", "175");
    let reveal = EventKind::Reveal as i32 + 1;
    let reveals = |rows: &[[i32; 4]; 32]| -> Vec<i32> {
        rows.iter()
            .filter(|r| r[0] == reveal)
            .map(|r| r[2])
            .collect()
    };
    let mut s = observe_base(3);
    s.players[0].hand = vec![dusk_ball];
    s.players[0].deck = vec![charmeleon(), froakie(), energy(EnergyType::Fire)];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::PlayTrainer(dusk_ball)).unwrap();
    let (mine, theirs) = (game.observe(0), game.observe(1));
    let fire = token(energy(EnergyType::Fire));
    let mut seen = [token(charmeleon()), token(froakie()), fire];
    seen.sort();
    let mut mine_reveals = reveals(&mine.events);
    mine_reveals.sort();
    // All three cards are in the bottom 7.
    assert_eq!(mine_reveals, seen.to_vec());
    assert_eq!(reveals(&theirs.events), Vec::<i32>::new());
    // Both cards and Done are offered to the owner only.
    assert!(
        mine.choices[..3].contains(&token(charmeleon()))
            && mine.choices[..3].contains(&token(froakie()))
    );
    assert_eq!(theirs.choices, [0; 64]);
    // Prompt kind LookTop (9) + 1: the question is public, the cards are not.
    assert_eq!(mine.decision, [8, token(dusk_ball), 10]);
    assert_eq!(theirs.decision, [8, token(dusk_ball), 10]);
    game.step(&Action::ChooseCard(froakie())).unwrap();
    for player in [0, 1] {
        assert!(reveals(&game.observe(player).events).contains(&token(froakie())));
    }
}

/// Janine's Secret Art and Grand Tree search the deck: the open decision looks the same to the
/// opponent whether or not the deck holds a match, and they never see the choices.
#[test]
fn janine_and_grand_tree_searches_look_the_same_to_the_opponent() {
    let (janine, tree) = (print("SFA", "59"), print("SCR", "136"));
    let (ekans, dreepy, drakloak) = (
        print("TEF", "100"),
        print("TWM", "128"),
        print("TWM", "129"),
    );
    let (dark, water) = (energy(EnergyType::Darkness), energy(EnergyType::Water));
    let janine_card_step = |deck: Vec<CardId>| {
        let mut s = observe_base(3);
        s.players[0].active = Some(InPlay::new(ekans, 0));
        s.players[0].hand = vec![janine];
        s.players[0].deck = deck;
        let mut game = Game::from_state(s, 1);
        game.step(&Action::PlayTrainer(janine)).unwrap();
        // Choosing the Pokémon is a board choice: the deck is not exposed yet.
        assert_eq!(deck_search_owner(&game.state), None);
        game.step(&Action::ChooseSlot {
            side: Side::Mine,
            slot: Slot::Active,
        })
        .unwrap();
        assert_eq!(deck_search_owner(&game.state), Some(0));
        game
    };
    let (hit, miss) = (
        janine_card_step(vec![water, dark]),
        janine_card_step(vec![water; 2]),
    );
    assert_eq!(miss.legal_actions(), vec![Action::Done]);
    assert_eq!(hit.observe(1), miss.observe(1));

    let tree_step = |deck: Vec<CardId>| {
        let mut s = observe_base(3);
        s.stadium = Some((tree, 1));
        s.players[0].active = Some(InPlay::new(dreepy, 1));
        s.players[0].deck = deck;
        let mut game = Game::from_state(s, 1);
        game.step(&Action::UseStadium).unwrap();
        game
    };
    let (hit, miss) = (tree_step(vec![water, drakloak]), tree_step(vec![water; 2]));
    assert_eq!(miss.legal_actions(), vec![Action::Done]);
    assert_eq!(hit.observe(1).decision, miss.observe(1).decision);
    assert_eq!(hit.observe(1).events, miss.observe(1).events);
    assert_eq!(shown(&hit.observe(1).choices), Vec::<i32>::new());
    assert_eq!(shown(&hit.observe(0).choices).len(), 1);
}

#[test]
fn brilliant_blender_choices_are_private() {
    let blender = print("SSP", "164");
    let mut s = observe_base(3);
    s.players[0].hand = vec![blender];
    s.players[0].deck = vec![charmander(), froakie()];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::PlayTrainer(blender)).unwrap();
    // The cards of the deck are the decider's only.
    assert_ne!(game.observe(0).choices, [0; 64]);
    assert_eq!(game.observe(1).choices, [0; 64]);
    game.step(&Action::ChooseCard(froakie())).unwrap();
    game.step(&Action::Done).unwrap();
    // The discarded card is public.
    let discard = EventKind::Discard as i32 + 1;
    let row = [discard, 1, token(froakie()), 0];
    assert!(game.observe(1).events.contains(&row));
}

#[test]
fn drilbur_search_is_private() {
    let drilbur = print("TEF", "85");
    let f = energy(EnergyType::Fighting);
    let mut s = observe_base(3);
    s.players[0].hand = vec![drilbur];
    s.players[0].deck = vec![f, froakie()];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::PlayBasic(drilbur)).unwrap();
    game.step(&Action::Yes).unwrap();
    // The cards of the deck are the decider's only.
    assert_ne!(game.observe(0).choices, [0; 64]);
    assert_eq!(game.observe(1).choices, [0; 64]);
    game.step(&Action::ChooseCard(f)).unwrap();
    game.step(&Action::Done).unwrap();
    // The discarded card is public.
    let discard = EventKind::Discard as i32 + 1;
    let row = [discard, 1, token(f), 0];
    assert!(game.observe(1).events.contains(&row));
}

/// Grimsley's Move looks at the top 7 cards for its owner only, and the Pokémon it benches is public.
#[test]
fn grimsleys_move_look_is_private() {
    let (grimsley, pawniard) = (print("PFL", "90"), print("PR-SV", "111"));
    let fire = energy(EnergyType::Fire);
    let reveal = EventKind::Reveal as i32 + 1;
    let reveals = |rows: &[[i32; 4]; 32]| -> Vec<i32> {
        rows.iter()
            .filter(|r| r[0] == reveal)
            .map(|r| r[2])
            .collect()
    };
    let mut s = observe_base(3);
    s.players[0].hand = vec![grimsley];
    s.players[0].deck = vec![
        fire,
        fire,
        pawniard,
        charmander(),
        froakie(),
        fire,
        fire,
        fire,
    ];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::PlayTrainer(grimsley)).unwrap();
    let (mine, theirs) = (game.observe(0), game.observe(1));
    // The owner sees the 7 cards and may pick the Darkness Pokémon; the opponent sees nothing.
    assert_eq!(reveals(&mine.events).len(), 7);
    assert!(reveals(&mine.events).contains(&token(pawniard)));
    assert_eq!(reveals(&theirs.events), Vec::<i32>::new());
    assert_eq!(mine.choices[..2], [token(pawniard), 0]);
    assert_eq!(theirs.choices, [0; 64]);
    // The benched Pokémon is public.
    game.step(&Action::ChooseCard(pawniard)).unwrap();
    let bench = EventKind::Bench as i32 + 1;
    for view in [game.observe(0), game.observe(1)] {
        let benched: Vec<i32> = view
            .events
            .iter()
            .filter(|r| r[0] == bench)
            .map(|r| r[2])
            .collect();
        assert_eq!(benched, vec![token(pawniard)]);
    }
}

#[test]
fn x_boot_search_is_private() {
    let metagross = print("DRI", "145");
    let (psychic, metal) = (energy(EnergyType::Psychic), energy(EnergyType::Metal));
    let mut s = observe_base(3);
    s.players[0].bench.push(InPlay::new(metagross, 0));
    s.players[0].bench.push(InPlay::new(froakie(), 0));
    s.players[0].deck = vec![psychic, metal, froakie()];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::UseAbility {
        slot: Slot::Bench(0),
        index: 0,
    })
    .unwrap();
    let (mine, theirs) = (game.observe(0), game.observe(1));
    // The searcher sees the candidates and the deck; the opponent sees neither.
    assert_eq!(mine.choices[0], token(psychic));
    assert!(mine.deck_cards.iter().any(|&c| c != 0));
    assert_eq!(theirs.choices, [0; 64]);
    assert!(theirs.deck_cards.iter().all(|&c| c == 0));
    // Nothing is revealed: the search does not say "reveal".
    let reveal = EventKind::Reveal as i32 + 1;
    assert!(mine.events.iter().all(|r| r[0] != reveal));
    assert!(theirs.events.iter().all(|r| r[0] != reveal));
}

/// Love Ball searches the deck for a Pokémon named like one of theirs: the opponent sees no
/// choices, and the deck gives the same question whether or not a match is in it.
#[test]
fn love_ball_search_is_private() {
    let love_ball = print("TWM", "156");
    let reveal = EventKind::Reveal as i32 + 1;
    let build = |deck: Vec<CardId>| {
        let mut s = observe_base(3);
        s.players[0].hand = vec![love_ball];
        s.players[0].deck = deck;
        let mut game = Game::from_state(s, 1);
        game.step(&Action::PlayTrainer(love_ball)).unwrap();
        game
    };
    // Their Active is Froakie (observe_base).
    let hit = build(vec![energy(EnergyType::Fire), froakie()]);
    let miss = build(vec![energy(EnergyType::Fire), charmander()]);
    for game in [&hit, &miss] {
        let (mine, theirs) = (game.observe(0), game.observe(1));
        assert_eq!(theirs.choices, [0; 64]);
        assert_eq!(mine.decision, theirs.decision);
        let seen = |rows: &[[i32; 4]; 32]| rows.iter().filter(|r| r[0] == reveal).count();
        assert_eq!(seen(&theirs.events), 0);
    }
    assert_eq!(hit.observe(0).choices[..2], [token(froakie()), 0]);
    assert_eq!(miss.observe(0).choices[0], 0);
    // The card found is revealed to both.
    let mut hit = hit;
    hit.step(&Action::ChooseCard(froakie())).unwrap();
    for player in [0, 1] {
        let rows = hit.observe(player).events;
        assert!(
            rows.iter()
                .any(|r| r[0] == reveal && r[2] == token(froakie()))
        );
    }
}

/// Snack Seek looks at the top card for its owner only; the card it discards is public.
#[test]
fn snack_seek_top_card_is_private_until_discarded() {
    let morpeko = print("TWM", "72");
    let fire = energy(EnergyType::Fire);
    let reveal = EventKind::Reveal as i32 + 1;
    let reveals = |rows: &[[i32; 4]; 32]| rows.iter().filter(|r| r[0] == reveal).count();
    let mut s = observe_base(3);
    s.players[0].bench.push(InPlay::new(morpeko, 0));
    s.players[0].deck = vec![froakie(), fire];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::UseAbility {
        slot: Slot::Bench(0),
        index: 0,
    })
    .unwrap();
    let (mine, theirs) = (game.observe(0), game.observe(1));
    assert_eq!(reveals(&mine.events), 1);
    assert_eq!(reveals(&theirs.events), 0);
    assert_eq!(theirs.choices, [0; 64]);

    game.step(&Action::Yes).unwrap();
    let discard = EventKind::Discard as i32 + 1;
    assert_eq!(game.observe(0).events[31], [discard, 0, token(fire), 0]);
    assert_eq!(game.observe(1).events[31], [discard, 1, token(fire), 0]);
}

/// Sawsbuck's search candidates are the owner's only; the Stadium found is revealed to both.
#[test]
fn changing_seasons_find_is_public() {
    let (sawsbuck, tower) = (print("TEF", "17"), print("TWM", "153"));
    let reveal = EventKind::Reveal as i32 + 1;
    let reveals = |rows: &[[i32; 4]; 32]| -> Vec<i32> {
        rows.iter()
            .filter(|r| r[0] == reveal)
            .map(|r| r[2])
            .collect()
    };
    let mut s = observe_base(3);
    s.players[0].bench.push(InPlay::new(sawsbuck, 0));
    s.players[0].deck = vec![froakie(), tower];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::UseAbility {
        slot: Slot::Bench(0),
        index: 0,
    })
    .unwrap();
    assert_eq!(game.observe(0).choices[..2], [token(tower), 0]);
    assert_eq!(game.observe(1).choices, [0; 64]);
    game.step(&Action::ChooseCard(tower)).unwrap();
    for player in [0, 1] {
        assert_eq!(reveals(&game.observe(player).events), vec![token(tower)]);
    }
}

/// Beat Scales looks at the top six cards for its owner only; the rest go back shuffled.
#[test]
fn beat_scales_top_cards_are_private() {
    let kommo_o = print("DLR", "75");
    let fire = energy(EnergyType::Fire);
    let reveal = EventKind::Reveal as i32 + 1;
    let reveals = |rows: &[[i32; 4]; 32]| rows.iter().filter(|r| r[0] == reveal).count();
    let mut s = observe_base(3);
    s.players[0].bench.push(InPlay::new(kommo_o, 0));
    s.players[0].deck = vec![froakie(), fire, froakie()];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::UseAbility {
        slot: Slot::Bench(0),
        index: 0,
    })
    .unwrap();
    let (mine, theirs) = (game.observe(0), game.observe(1));
    assert_eq!(reveals(&mine.events), 3);
    assert_eq!(reveals(&theirs.events), 0);
    assert_eq!(mine.choices[..2], [token(fire), 0]);
    assert_eq!(theirs.choices, [0; 64]);
    // Declining to attach shows the opponent nothing about those cards either.
    game.step(&Action::Done).unwrap();
    assert_eq!(reveals(&game.observe(1).events), 0);
}

/// Gumshoos swaps a card of the hand with the top card of the deck: the card drawn is private to
/// its owner, and the card put on top is a known top card for the owner only.
#[test]
fn gumshoos_swap_shows_the_new_hand_card_to_its_owner_only() {
    let gumshoos = print("MEG", "110");
    let (fire, grass, lightning) = (
        energy(EnergyType::Fire),
        energy(EnergyType::Grass),
        energy(EnergyType::Lightning),
    );
    let mut s = observe_base(3);
    s.players[0].bench.push(InPlay::new(gumshoos, 0));
    s.players[0].hand = vec![fire, grass];
    s.players[0].deck = vec![energy(EnergyType::Water), lightning];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::UseAbility {
        slot: Slot::Bench(0),
        index: 0,
    })
    .unwrap();
    game.step(&Action::ChooseCard(fire)).unwrap();
    let (mine, theirs) = (game.observe(0), game.observe(1));
    let shows = |rows: &[[i32; 4]; 32], c: CardId| rows.iter().any(|r| r.contains(&token(c)));
    // The new hand card and the card put on top are in my events, not in theirs.
    assert!(shows(&mine.events, lightning));
    assert!(shows(&mine.events, fire));
    assert!(!shows(&theirs.events, lightning));
    assert!(!shows(&theirs.events, fire));
    // My view knows the card on top of my deck; theirs knows nothing about it.
    assert_eq!(mine.deck_top, token(fire));
    assert_eq!(theirs.deck_top, 0);
    assert!(mine.hand.contains(&token(lightning)));
    assert!(!theirs.hand.contains(&token(lightning)));
}

/// Haughty Order: the 10 revealed cards are public, the Pokémon to choose are the decider's only,
/// and a new deal keeps the decision (the revealed cards are out of the deck).
#[test]
fn haughty_order_reveals_to_both_and_offers_to_the_decider() {
    let (persian, slowking, dragapult) =
        (print("DRI", "150"), print("SCR", "58"), print("TWM", "130"));
    let reveal = EventKind::Reveal as i32 + 1;
    let mut s = observe_base(3);
    let mut attacker = InPlay::new(persian, 0);
    attacker.energy = vec![energy(EnergyType::Water); 2];
    s.players[0].active = Some(attacker);
    s.players[1].deck.extend([slowking, dragapult]);
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(0)).unwrap();
    let (mine, theirs) = (game.observe(0), game.observe(1));
    for obs in [&mine, &theirs] {
        assert_eq!(obs.events.iter().filter(|r| r[0] == reveal).count(), 10);
        // Prompt kind LookTop (9) + 1.
        assert_eq!(obs.decision, [8, token(persian), 10]);
    }
    assert_eq!(shown(&mine.choices), tokens(&[slowking, dragapult]));
    assert!(shown(&theirs.choices).is_empty());
    let mut copy = game.clone();
    copy.determinize(0, 7).unwrap();
    assert_eq!(copy.legal_actions(), game.legal_actions());

    game.step(&Action::ChooseCard(slowking)).unwrap();
    // Prompt kind ChooseAttack (14) + 1 for both; attacks are chosen by action, not by card.
    for player in [0, 1] {
        let obs = game.observe(player);
        assert_eq!(obs.decision, [8, token(persian), 15]);
        assert!(shown(&obs.choices).is_empty());
    }
    let mut copy = game.clone();
    copy.determinize(0, 7).unwrap();
    assert_eq!(copy.legal_actions(), game.legal_actions());
}

/// Look-Alike Show: both see the revealed hand, only the decider sees the Supporters to choose,
/// and a new deal keeps that hand.
#[test]
fn look_alike_show_choices_are_the_deciders() {
    let (mr_mime, cheren, ball) = (print("TEF", "63"), print("WHT", "81"), print("MEG", "131"));
    let reveal = EventKind::Reveal as i32 + 1;
    let mut s = observe_base(3);
    let mut attacker = InPlay::new(mr_mime, 0);
    attacker.energy = vec![energy(EnergyType::Psychic)];
    s.players[0].active = Some(attacker);
    s.players[1].hand = vec![cheren, ball];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(0)).unwrap();
    let (mine, theirs) = (game.observe(0), game.observe(1));
    for obs in [&mine, &theirs] {
        assert_eq!(obs.events.iter().filter(|r| r[0] == reveal).count(), 2);
        // Prompt kind ChooseFromOppHand (22) + 1.
        assert_eq!(obs.decision, [8, token(mr_mime), 23]);
    }
    assert_eq!(shown(&mine.choices), vec![token(cheren)]);
    assert!(shown(&theirs.choices).is_empty());
    let mut copy = game.clone();
    copy.determinize(0, 7).unwrap();
    assert_eq!(copy.state.players[1].hand, game.state.players[1].hand);
    assert_eq!(copy.legal_actions(), game.legal_actions());
}

/// Fruity Aroma looks at the top 6 for its owner only; the Pokémon taken are revealed.
#[test]
fn fruity_aroma_looks_privately_and_reveals_what_it_takes() {
    let tropius = print("PBL", "1");
    let reveal = EventKind::Reveal as i32 + 1;
    let reveals = |rows: &[[i32; 4]; 32]| -> Vec<i32> {
        rows.iter()
            .filter(|r| r[0] == reveal)
            .map(|r| r[2])
            .collect()
    };
    let mut s = observe_base(3);
    let mut attacker = InPlay::new(tropius, 0);
    attacker.energy = vec![energy(EnergyType::Water)];
    s.players[0].active = Some(attacker);
    s.players[0].deck = vec![froakie(), energy(EnergyType::Fire), charmeleon()];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(0)).unwrap();
    let (mine, theirs) = (game.observe(0), game.observe(1));
    // Only the owner sees the cards looked at, and what they may take.
    let mut seen = reveals(&mine.events);
    seen.sort();
    let mut all = vec![
        token(froakie()),
        token(energy(EnergyType::Fire)),
        token(charmeleon()),
    ];
    all.sort();
    assert_eq!(seen, all);
    assert_eq!(reveals(&theirs.events), Vec::<i32>::new());
    assert_eq!(theirs.choices, [0; 64]);
    let mut pokemon = [token(froakie()), token(charmeleon())];
    pokemon.sort();
    assert_eq!(mine.choices[..3], [pokemon[0], pokemon[1], 0]);
    // Taking one reveals that card to both.
    game.step(&Action::ChooseCard(froakie())).unwrap();
    let theirs = game.observe(1);
    assert_eq!(reveals(&theirs.events), vec![token(froakie())]);
}

#[test]
fn all_you_can_grab_search_is_private_to_its_owner() {
    // Gholdengo MEG 99: after the coins the owner searches their deck; only they see the
    // candidates, and the other player sees the same whatever the deck holds.
    let gholdengo = print("MEG", "99");
    let state = |deck: Vec<CardId>| {
        let mut s = observe_base(3);
        let mut mon = InPlay::new(gholdengo, 0);
        mon.energy = vec![energy(EnergyType::Water)];
        s.players[0].active = Some(mon);
        s.players[0].deck = deck;
        s
    };
    let water = energy(EnergyType::Water);
    let hit = state(vec![water, charmeleon(), froakie()]);
    let seed = (0..64)
        .find(|&seed| {
            let mut game = Game::from_state(hit.clone(), seed);
            game.step(&Action::Attack(0)).unwrap();
            deck_search_owner(&game.state).is_some()
        })
        .expect("a seed with heads");
    let mut a = Game::from_state(hit, seed);
    a.step(&Action::Attack(0)).unwrap();
    let mut b = Game::from_state(state(vec![water; 3]), seed);
    b.step(&Action::Attack(0)).unwrap();
    assert_eq!(deck_search_owner(&a.state), Some(0));
    assert_eq!(deck_search_owner(&b.state), Some(0));
    let (mine, theirs) = (a.observe(0), a.observe(1));
    let mut found = [token(water), token(charmeleon()), token(froakie())];
    found.sort();
    assert_eq!(mine.choices[..4], [found[0], found[1], found[2], 0]);
    assert_eq!(theirs.choices, [0; 64]);
    assert_eq!(a.observe(1), b.observe(1));
}

#[test]
fn searching_eyes_shows_the_chosen_prize_card_to_its_owner_only() {
    // Team Rocket's Blipbug DRI 15 Searching Eyes: look at 1 of their face-down Prize cards.
    let blipbug = print("DRI", "15");
    let types = [
        EnergyType::Fire,
        EnergyType::Water,
        EnergyType::Grass,
        EnergyType::Psychic,
        EnergyType::Darkness,
        EnergyType::Metal,
    ];
    let prizes: Vec<CardId> = types.iter().map(|&t| energy(t)).collect();
    let reveal = EventKind::Reveal as i32 + 1;
    let reveals = |rows: &[[i32; 4]; 32]| -> Vec<i32> {
        rows.iter()
            .filter(|r| r[0] == reveal)
            .map(|r| r[2])
            .collect()
    };
    let mut s = observe_base(3);
    let mut attacker = InPlay::new(blipbug, 0);
    attacker.energy = vec![energy(EnergyType::Water)];
    s.players[0].active = Some(attacker);
    s.players[1].prizes = prizes.clone();
    let mut game = Game::from_state(s.clone(), 1);
    game.step(&Action::Attack(0)).unwrap();
    // Any of the 6 positions, asked as a "choose 1" (kind ChooseMode); no card is shown yet.
    assert_eq!(
        game.legal_actions(),
        (0..6).map(Action::ChooseNumber).collect::<Vec<_>>()
    );
    let (mine, theirs) = (game.observe(0), game.observe(1));
    assert_eq!(mine.decision[2], PromptKind::ChooseMode as i32 + 1);
    assert_eq!(theirs.decision, mine.decision);
    assert_eq!(mine.choices, [0; 64]);
    assert_eq!(theirs.choices, [0; 64]);
    assert!(reveals(&mine.events).is_empty() && reveals(&theirs.events).is_empty());

    game.step(&Action::ChooseNumber(2)).unwrap();
    let (mine, theirs) = (game.observe(0), game.observe(1));
    assert_eq!(reveals(&mine.events), vec![token(prizes[2])]);
    assert!(reveals(&theirs.events).is_empty());
    // The Prize cards stay where they were.
    assert_eq!(game.state.players[1].prizes, prizes);
    assert_eq!(game.state.turn, 4);

    // No Prize cards left to look at: nothing is asked.
    let mut none = s;
    none.players[1].prizes.clear();
    let mut game = Game::from_state(none, 1);
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(game.state.turn, 4);
    assert!(reveals(&game.observe(0).events).is_empty());
}

/// Searching Eyes's private Reveal carries the position it looked at (position + 1), so a later
/// Team Rocket's Bother-Bot of the same player can turn up the very card they saw.
#[test]
fn bother_bot_turns_up_the_prize_searching_eyes_saw() {
    let (blipbug, bother_bot) = (print("DRI", "15"), print("DRI", "172"));
    let prizes = vec![charmander(), froakie(), dragapult(), print("SSP", "76")];
    let reveal = EventKind::Reveal as i32 + 1;
    for k in 0..4 {
        let mut s = observe_base(3);
        let mut attacker = InPlay::new(blipbug, 0);
        attacker.energy = vec![energy(EnergyType::Water)];
        s.players[0].active = Some(attacker);
        s.players[0].hand = vec![bother_bot];
        s.players[1].prizes = prizes.clone();
        let mut game = Game::from_state(s, 1);
        game.step(&Action::Attack(0)).unwrap();
        game.step(&Action::ChooseNumber(k)).unwrap();
        let seen = |viewer: usize| -> Vec<[i32; 4]> {
            let events = game.observe(viewer).events;
            events.into_iter().filter(|r| r[0] == reveal).collect()
        };
        let p = prizes[k as usize];
        assert_eq!(seen(0), vec![[reveal, 0, token(p), k as i32 + 1]]);
        assert!(seen(1).is_empty());
        // Player 1's turn passes; player 0 plays Bother-Bot and chooses that position.
        game.step(&Action::EndTurn).unwrap();
        game.step(&Action::PlayTrainer(bother_bot)).unwrap();
        game.step(&Action::ChooseNumber(k)).unwrap();
        assert_eq!(game.state.players[1].face_up_prizes(), [p]);
    }
}

/// Tokens of the Reveal events in an observation (what the observer sees of looked-at cards).
fn seen_reveals(rows: &[[i32; 4]; 32]) -> Vec<i32> {
    let reveal = EventKind::Reveal as i32 + 1;
    let mut tokens: Vec<i32> = rows
        .iter()
        .filter(|r| r[0] == reveal)
        .map(|r| r[2])
        .collect();
    tokens.sort();
    tokens
}

/// `card` with these Energy attached, as player 0's Active.
fn attacker_with(card: CardId, attached: &[EnergyType]) -> InPlay {
    let mut mon = InPlay::new(card, 0);
    mon.energy = attached.iter().map(|&t| energy(t)).collect();
    mon
}

fn sorted_tokens(cards: &[CardId]) -> Vec<i32> {
    let mut tokens: Vec<i32> = cards.iter().map(|&c| token(c)).collect();
    tokens.sort();
    tokens
}

#[test]
fn calculation_puts_the_top_four_back_in_any_order() {
    // Iron Valiant TEF 80: look at the top 4 cards of your deck, put them back in any order.
    let valiant = print("TEF", "80");
    let [fire, grass, psychic, dark] = [
        EnergyType::Fire,
        EnergyType::Grass,
        EnergyType::Psychic,
        EnergyType::Darkness,
    ]
    .map(energy);
    let water = energy(EnergyType::Water);
    let mut s = observe_base(3);
    s.players[0].active = Some(attacker_with(valiant, &[EnergyType::Psychic]));
    s.players[0].deck = vec![water, fire, grass, psychic, dark];
    let mut game = Game::from_state(s.clone(), 1);
    game.step(&Action::Attack(0)).unwrap();

    // Only the owner sees the four cards and the choices (kind LookTop).
    let four = [fire, grass, psychic, dark];
    let (mine, theirs) = (game.observe(0), game.observe(1));
    assert_eq!(seen_reveals(&mine.events), sorted_tokens(&four));
    assert!(seen_reveals(&theirs.events).is_empty());
    assert_eq!(mine.decision[2], PromptKind::LookTop as i32 + 1);
    assert_eq!(theirs.decision, mine.decision);
    let mut offered = mine.choices[..4].to_vec();
    offered.sort();
    assert_eq!(offered, sorted_tokens(&four));
    assert_eq!(theirs.choices, [0; 64]);
    let mut options = four.to_vec();
    options.sort();
    let expected: Vec<Action> = options.iter().map(|&c| Action::ChooseCard(c)).collect();
    assert_eq!(game.legal_actions(), expected);

    // The first card chosen ends on top; the last one is placed without a question.
    game.step(&Action::ChooseCard(grass)).unwrap();
    assert_eq!(game.legal_actions().len(), 3);
    game.step(&Action::ChooseCard(dark)).unwrap();
    assert_eq!(game.legal_actions().len(), 2);
    game.step(&Action::ChooseCard(fire)).unwrap();
    assert_eq!(game.state.turn, 4);
    assert_eq!(
        game.state.players[0].deck,
        vec![water, psychic, fire, dark, grass]
    );
    assert!(game.state.effects.is_empty());
    let (mine, theirs) = (game.observe(0), game.observe(1));
    assert_eq!(mine.deck_top, token(grass));
    assert_eq!(mine.deck_top_2, token(dark));
    assert_eq!(theirs.deck_top, 0);

    // Two cards: one question. One card: none. An empty deck: nothing to look at.
    let mut two = s.clone();
    two.players[0].deck = vec![fire, grass];
    let mut game = Game::from_state(two, 1);
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(game.legal_actions().len(), 2);
    game.step(&Action::ChooseCard(fire)).unwrap();
    assert_eq!(game.state.players[0].deck, vec![grass, fire]);
    assert_eq!(game.state.turn, 4);

    let mut one = s.clone();
    one.players[0].deck = vec![fire];
    let mut game = Game::from_state(one, 1);
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(game.state.turn, 4);
    assert_eq!(game.state.players[0].deck, vec![fire]);

    let mut none = s;
    none.players[0].deck.clear();
    let mut game = Game::from_state(none, 1);
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(game.state.turn, 4);
    assert!(game.state.players[0].deck.is_empty());
}

#[test]
fn look_at_opponents_top_cards_and_put_them_back_in_any_order() {
    // Gothorita WHT 42 and Team Rocket's Dottler DRI 88: the same text, the opponent's deck.
    let [fire, grass, psychic, dark, metal] = [
        EnergyType::Fire,
        EnergyType::Grass,
        EnergyType::Psychic,
        EnergyType::Darkness,
        EnergyType::Metal,
    ]
    .map(energy);
    let water = energy(EnergyType::Water);
    for (attacker, paid) in [
        (print("WHT", "42"), EnergyType::Psychic),
        (print("DRI", "88"), EnergyType::Water),
    ] {
        let mut s = observe_base(3);
        s.players[0].active = Some(attacker_with(attacker, &[paid]));
        s.players[1].deck = vec![water, fire, grass, psychic, dark, metal];
        s.players[1].known_top = 2;
        let mine_before = s.players[0].deck.clone();
        let mut game = Game::from_state(s.clone(), 1);
        game.step(&Action::Attack(0)).unwrap();

        // Only the attacker sees the cards and the choices.
        let five = [fire, grass, psychic, dark, metal];
        let (mine, theirs) = (game.observe(0), game.observe(1));
        assert_eq!(seen_reveals(&mine.events), sorted_tokens(&five));
        assert!(seen_reveals(&theirs.events).is_empty());
        assert_eq!(mine.decision[2], PromptKind::LookTop as i32 + 1);
        let mut offered = mine.choices[..5].to_vec();
        offered.sort();
        assert_eq!(offered, sorted_tokens(&five));
        assert_eq!(theirs.choices, [0; 64]);

        // The attacker orders them: dark ends on top, then metal, fire, grass; psychic is last.
        for c in [dark, metal, fire, grass] {
            game.step(&Action::ChooseCard(c)).unwrap();
        }
        assert_eq!(game.state.turn, 4);
        // Their next turn began with a draw: dark, the card put on top first.
        assert_eq!(game.state.players[1].hand, vec![dark]);
        assert_eq!(
            game.state.players[1].deck,
            vec![water, psychic, grass, fire, metal]
        );
        assert_eq!(game.state.players[0].deck, mine_before);
        // The opponent knows nothing about the new order.
        assert_eq!(game.observe(1).deck_top, 0);
        assert!(game.state.effects.is_empty());
    }

    // Fewer than 5 cards: all of them are looked at; none: nothing is asked.
    let mut s = observe_base(3);
    s.players[0].active = Some(attacker_with(print("WHT", "42"), &[EnergyType::Psychic]));
    s.players[1].deck = vec![fire, grass];
    let mut game = Game::from_state(s.clone(), 1);
    game.step(&Action::Attack(0)).unwrap();
    game.step(&Action::ChooseCard(fire)).unwrap();
    // The card put on top first is the one they draw.
    assert_eq!(game.state.players[1].hand, vec![fire]);
    assert_eq!(game.state.players[1].deck, vec![grass]);
    assert_eq!(game.state.turn, 4);

    s.players[1].deck.clear();
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(game.state.turn, 4);
}

#[test]
fn mischievous_tentacles_looks_at_the_top_card_and_may_shuffle_their_deck() {
    // Inkay SFA 33: look at the top card of the opponent's deck; you may have them shuffle.
    let inkay = print("SFA", "33");
    let [fire, grass] = [EnergyType::Fire, EnergyType::Grass].map(energy);
    let water = energy(EnergyType::Water);
    let mut s = observe_base(3);
    s.players[0].active = Some(attacker_with(inkay, &[EnergyType::Water]));
    s.players[1].deck = vec![water, fire, grass, water, fire, grass, water];
    s.players[1].deck.push(grass);

    // Only the attacker sees the card.
    let mut game = Game::from_state(s.clone(), 1);
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(game.legal_actions(), vec![Action::Yes, Action::Done]);
    assert_eq!(seen_reveals(&game.observe(0).events), vec![token(grass)]);
    assert!(seen_reveals(&game.observe(1).events).is_empty());

    // Done: the card stays on top (they draw it next turn), and nothing was shuffled.
    game.step(&Action::Done).unwrap();
    assert_eq!(game.state.players[1].hand, vec![grass]);
    assert_eq!(game.state.players[1].deck, s.players[1].deck[..7]);
    assert!(
        !game
            .state
            .events
            .iter()
            .any(|e| e.kind == EventKind::Shuffle)
    );
    assert_eq!(game.state.turn, 4);

    // Yes: their deck is shuffled (the same cards, a Shuffle event for them).
    let mut game = Game::from_state(s.clone(), 1);
    game.step(&Action::Attack(0)).unwrap();
    game.step(&Action::Yes).unwrap();
    assert_eq!(game.state.turn, 4);
    let mut after = game.state.players[1].deck.clone();
    after.extend(game.state.players[1].hand.clone());
    after.sort();
    let mut before = s.players[1].deck.clone();
    before.sort();
    assert_eq!(after, before);
    assert!(
        game.state
            .events
            .iter()
            .any(|e| e.kind == EventKind::Shuffle && e.player == 1)
    );
    assert!(game.state.effects.is_empty());
    assert_eq!(game.observe(1).deck_top, 0);

    // Their deck is empty: nothing to look at, no question.
    s.players[1].deck.clear();
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(game.state.turn, 4);
}

/// Iron Thorns's Destructo-Press reveals the top 5 cards to both players, does 70 damage for each
/// Future card there and discards those; the other cards are shuffled back into the deck.
#[test]
fn destructo_press_reveals_the_top_five_and_discards_the_future_cards() {
    let (thorns, miraidon) = (print("TEF", "62"), print("TEF", "121"));
    let (water, lightning) = (energy(EnergyType::Water), energy(EnergyType::Lightning));
    let mut s = observe_base(3);
    s.players[0].active = Some(in_play(thorns, &[lightning, water]));
    s.players[1].active = Some(InPlay::new(dragapult(), 0));
    // The top 5 (the last ones): Miraidon, Iron Thorns, Charmander, Water, Miraidon.
    s.players[0].deck = vec![
        water,
        water,
        miraidon,
        water,
        charmander(),
        thorns,
        miraidon,
    ];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(0)).unwrap();

    // 3 Future cards: 210 damage; they are discarded, the 2 others and the 2 below are the deck.
    assert_eq!(hits(&game, 1), vec![(Some(dragapult()), 210)]);
    let me = &game.state.players[0];
    let mut discard = me.discard.clone();
    discard.sort();
    let mut future = vec![miraidon, miraidon, thorns];
    future.sort();
    assert_eq!(discard, future);
    let mut deck = me.deck.clone();
    deck.sort();
    let mut rest = vec![water, water, water, charmander()];
    rest.sort();
    assert_eq!(deck, rest);
    assert_eq!(
        game.state
            .events
            .iter()
            .filter(|e| e.kind == EventKind::Shuffle)
            .count(),
        1
    );

    // All 5 cards were revealed to both players, in the same way.
    let reveal = EventKind::Reveal as i32 + 1;
    let revealed = |who: usize| -> Vec<i32> {
        let mut v: Vec<i32> = (game.observe(who).events.iter())
            .filter(|r| r[0] == reveal)
            .map(|r| r[2])
            .collect();
        v.sort();
        v
    };
    let mut want: Vec<i32> = [miraidon, thorns, charmander(), water, miraidon]
        .iter()
        .map(|&c| token(c))
        .collect();
    want.sort();
    assert_eq!(revealed(0), want);
    assert_eq!(revealed(1), want);

    // No Future card (and fewer than 5 cards): no damage, nothing discarded, still shuffled.
    let mut s = observe_base(3);
    s.players[0].active = Some(in_play(thorns, &[lightning, water]));
    s.players[1].active = Some(InPlay::new(dragapult(), 0));
    s.players[0].deck = vec![water, charmander()];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(0)).unwrap();
    assert!(hits(&game, 1).is_empty());
    assert!(game.state.players[0].discard.is_empty());
    assert_eq!(game.state.players[0].deck.len(), 2);
    let events = &game.state.events;
    assert_eq!(
        events
            .iter()
            .filter(|e| e.kind == EventKind::Reveal)
            .count(),
        2
    );
    assert_eq!(
        events
            .iter()
            .filter(|e| e.kind == EventKind::Shuffle)
            .count(),
        1
    );
}

/// Delibird looks at the top 6 cards for its owner only; the Energy it takes is revealed.
#[test]
fn delibird_finds_an_energy_in_the_top_six() {
    let delibird = print("DLR", "79");
    let (fire, water) = (energy(EnergyType::Fire), energy(EnergyType::Water));
    let reveal = EventKind::Reveal as i32 + 1;
    let reveals = |rows: &[[i32; 4]; 32]| -> Vec<i32> {
        rows.iter()
            .filter(|r| r[0] == reveal)
            .map(|r| r[2])
            .collect()
    };
    let mut s = observe_base(3);
    s.players[0].active = Some(InPlay::new(delibird, 0));
    // Bottom..top: the Fire lies below the six cards looked at.
    s.players[0].deck = vec![
        fire,
        froakie(),
        charmander(),
        water,
        charmeleon(),
        froakie(),
        charmander(),
    ];
    let mut game = Game::from_state(s.clone(), 1);
    game.step(&Action::UseAbility {
        slot: Slot::Active,
        index: 0,
    })
    .unwrap();
    let (mine, theirs) = (game.observe(0), game.observe(1));
    // The six cards are looked at privately.
    assert_eq!(reveals(&mine.events).len(), 6);
    assert_eq!(reveals(&theirs.events), Vec::<i32>::new());
    assert_eq!(theirs.choices, [0; 64]);
    // Only the Energy among them can be taken: the Water.
    assert_eq!(mine.choices[..2], [token(water), 0]);
    game.step(&Action::ChooseCard(water)).unwrap();
    let me = &game.state.players[0];
    assert_eq!(me.hand, vec![water]);
    // The 5 others go under the deck, below the Fire.
    assert_eq!(me.deck.len(), 6);
    assert!(me.deck[..5].iter().all(|&c| c != water));
    assert_eq!(me.deck[5], fire);
    for player in [0, 1] {
        let obs = game.observe(player);
        assert_eq!(obs.decision, [0, 0, 0]);
    }
    assert_eq!(reveals(&game.observe(1).events), vec![token(water)]);

    // An empty deck: not offered.
    let mut empty = s;
    empty.players[0].deck.clear();
    let game = Game::from_state(empty, 1);
    assert!(!game.legal_actions().contains(&Action::UseAbility {
        slot: Slot::Active,
        index: 0
    }));
}

/// Morpeko's Select a Snack: the top 3 cards are discarded in public, then the one put into the
/// hand leaves a public zone, so both players see it (https://compendium.pokegym.net/ruling/787/).
#[test]
fn select_a_snack_discards_three_in_public_then_one_goes_to_the_hand() {
    let morpeko = print("30C", "61");
    let (fire, water, grass) = (
        energy(EnergyType::Fire),
        energy(EnergyType::Water),
        energy(EnergyType::Grass),
    );
    let rows = |rows: &[[i32; 4]; 32], kind: EventKind| -> Vec<i32> {
        let mut found: Vec<i32> = rows
            .iter()
            .filter(|r| r[0] == kind as i32 + 1)
            .map(|r| r[2])
            .collect();
        found.sort();
        found
    };
    let mut s = observe_base(3);
    s.players[0].active = Some(InPlay::new(morpeko, 0));
    s.players[0].active.as_mut().unwrap().energy = vec![energy(EnergyType::Lightning)];
    // Bottom..top: the three on top are Fire, Water, Grass.
    s.players[0].deck = vec![froakie(), grass, water, fire];
    let mut game = Game::from_state(s.clone(), 1);
    game.step(&Action::Attack(0)).unwrap();
    let mut seen = vec![token(fire), token(water), token(grass)];
    seen.sort();
    // Both players see the three discarded cards; nothing is looked at privately.
    for player in [0, 1] {
        let obs = game.observe(player);
        assert_eq!(rows(&obs.events, EventKind::Discard), seen);
        assert!(rows(&obs.events, EventKind::Reveal).is_empty());
    }
    assert_eq!(game.state.players[0].discard, vec![fire, water, grass]);
    // The three cards are the owner's choices (one each, no `Done`); the opponent sees none.
    let (mine, theirs) = (game.observe(0), game.observe(1));
    let mut offered = mine.choices[..3].to_vec();
    offered.sort();
    assert_eq!(offered, seen);
    assert_eq!(mine.choices[3], 0);
    assert_eq!(theirs.choices, [0; 64]);
    game.step(&Action::ChooseCard(water)).unwrap();
    let me = &game.state.players[0];
    assert_eq!(me.hand, vec![water]);
    assert_eq!(me.deck, vec![froakie()]);
    assert_eq!(me.discard, vec![fire, grass]);
    // Both players see which card went to the hand.
    for player in [0, 1] {
        assert_eq!(
            rows(&game.observe(player).events, EventKind::ToHand),
            vec![token(water)]
        );
    }

    // Fewer than 3 cards: the whole deck is discarded and one card taken.
    let mut one = s.clone();
    one.players[0].deck = vec![fire, water];
    let mut game = Game::from_state(one, 1);
    game.step(&Action::Attack(0)).unwrap();
    game.step(&Action::ChooseCard(fire)).unwrap();
    assert_eq!(game.state.players[0].hand, vec![fire]);
    assert_eq!(game.state.players[0].discard, vec![water]);
    assert!(game.state.players[0].deck.is_empty());
    assert_eq!(game.state.turn, 4);

    // An empty deck: nothing is discarded, nothing happens.
    let mut empty = s;
    empty.players[0].deck.clear();
    let mut game = Game::from_state(empty, 1);
    game.step(&Action::Attack(0)).unwrap();
    assert!(game.state.players[0].hand.is_empty());
    assert!(game.state.players[0].discard.is_empty());
    assert_eq!(game.state.turn, 4);
}

/// Rabsca ex's Upside-Down Draw: the 3 cards from the bottom of the deck are private to their owner.
#[test]
fn upside_down_draw_takes_the_bottom_cards_privately() {
    let rabsca = print("DRI", "25");
    let (fire, water) = (energy(EnergyType::Fire), energy(EnergyType::Water));
    let reveal = EventKind::Reveal as i32 + 1;
    let reveals = |rows: &[[i32; 4]; 32]| -> Vec<i32> {
        rows.iter()
            .filter(|r| r[0] == reveal)
            .map(|r| r[2])
            .collect()
    };
    let mut s = observe_base(3);
    s.players[0].active = Some(InPlay::new(rabsca, 0));
    s.players[0].active.as_mut().unwrap().energy = vec![energy(EnergyType::Grass)];
    // Bottom..top: Fire, Water, Froakie are the bottom 3.
    s.players[0].deck = vec![fire, water, froakie(), charmander(), charmeleon()];
    let mut game = Game::from_state(s.clone(), 1);
    game.step(&Action::Attack(0)).unwrap();
    let me = &game.state.players[0];
    assert_eq!(
        sorted_cards(&me.hand),
        sorted_cards(&[fire, water, froakie()])
    );
    assert_eq!(me.deck, vec![charmander(), charmeleon()]);
    assert_eq!(game.state.turn, 4);
    let (mine, theirs) = (game.observe(0), game.observe(1));
    let mut seen = vec![token(fire), token(water), token(froakie())];
    seen.sort();
    let mut mine_reveals = reveals(&mine.events);
    mine_reveals.sort();
    assert_eq!(mine_reveals, seen);
    assert!(reveals(&theirs.events).is_empty());
    assert_eq!(theirs.choices, [0; 64]);

    // A deck of 2 cards: both come; an empty deck: nothing.
    let mut two = s.clone();
    two.players[0].deck = vec![fire, water];
    let mut game = Game::from_state(two, 1);
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(game.state.players[0].hand.len(), 2);
    assert!(game.state.players[0].deck.is_empty());
    let mut none = s;
    none.players[0].deck.clear();
    let mut game = Game::from_state(none, 1);
    game.step(&Action::Attack(0)).unwrap();
    assert!(game.state.players[0].hand.is_empty());
    assert_eq!(game.state.turn, 4);
}

fn sorted_cards(cards: &[CardId]) -> Vec<CardId> {
    let mut v = cards.to_vec();
    v.sort();
    v
}

/// The tokens of the Reveal rows `player` sees, oldest first.
fn reveal_rows(game: &Game, player: usize) -> Vec<i32> {
    let reveal = EventKind::Reveal as i32 + 1;
    (game.observe(player).events.iter())
        .filter(|r| r[0] == reveal)
        .map(|r| r[2])
        .collect()
}

/// Tyme: the owner picks from their own hand (their choices only); the named Pokémon is face
/// down, so both players see only its name (the first card with that name) until the guess
/// reveals the print. The opponent guesses with numbers: no card choices for anyone.
#[test]
fn tyme_tells_only_the_name_until_the_guess() {
    let (tyme, froakie_70) = (print("SSP", "190"), print("CRI", "20"));
    let mut s = observe_base(3);
    s.players[0].hand = vec![tyme, froakie_70];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::PlayTrainer(tyme)).unwrap();
    assert_eq!(game.observe(0).choices[..2], [token(froakie_70), 0]);
    assert_eq!(game.observe(1).choices, [0; 64]);
    game.step(&Action::ChooseCard(froakie_70)).unwrap();
    let name = token(find_by_name("Froakie").unwrap());
    assert_ne!(name, token(froakie_70));
    for player in [0, 1] {
        assert_eq!(reveal_rows(&game, player), vec![name]);
    }
    let (mine, theirs) = (game.observe(0), game.observe(1));
    let guess = PromptKind::ChooseMode as i32 + 1;
    assert_eq!(theirs.decision, [8, token(tyme), guess]);
    assert_eq!((mine.global[2], theirs.global[2]), (0.0, 1.0));
    assert!(mine.choices.iter().chain(&theirs.choices).all(|&c| c == 0));
    game.step(&Action::ChooseNumber(6)).unwrap();
    for player in [0, 1] {
        assert_eq!(reveal_rows(&game, player), vec![name, token(froakie_70)]);
    }
}

/// Perrin: the Pokémon put into the deck and the ones found are revealed to both players; only the
/// owner sees the deck and the choices while searching.
#[test]
fn perrin_reveals_the_pokemon_put_in_and_the_pokemon_found() {
    let perrin = print("TWM", "160");
    let mut s = observe_base(3);
    s.players[0].hand = vec![perrin, froakie()];
    s.players[0].deck.push(dragapult());
    let mut game = Game::from_state(s, 1);
    game.step(&Action::PlayTrainer(perrin)).unwrap();
    assert_eq!(game.observe(0).choices[..2], [token(froakie()), 0]);
    assert_eq!(game.observe(1).choices, [0; 64]);
    game.step(&Action::ChooseCard(froakie())).unwrap();
    for player in [0, 1] {
        assert_eq!(reveal_rows(&game, player), vec![token(froakie())]);
    }
    // The search: the owner's deck and choices, nothing for the opponent.
    let (mine, theirs) = (game.observe(0), game.observe(1));
    assert_eq!(mine.deck_cards.iter().filter(|&&t| t != 0).count(), 12);
    assert_eq!(theirs.deck_cards, [0; 60]);
    assert_eq!(theirs.choices, [0; 64]);
    game.step(&Action::ChooseCard(dragapult())).unwrap();
    for player in [0, 1] {
        assert_eq!(
            reveal_rows(&game, player),
            vec![token(froakie()), token(dragapult())]
        );
    }

    // After the first Pokémon, a hand with another Pokémon and one without look the same to the
    // opponent: the question stays open (only `Done` without one).
    let after_first = |other: CardId| {
        let mut s = observe_base(3);
        s.players[0].hand = vec![perrin, froakie(), other];
        let mut game = Game::from_state(s, 1);
        game.step(&Action::PlayTrainer(perrin)).unwrap();
        game.step(&Action::ChooseCard(froakie())).unwrap();
        game
    };
    let (with, without) = (after_first(charmander()), after_first(water()));
    assert_eq!(without.legal_actions(), vec![Action::Done]);
    assert_eq!(with.observe(1), without.observe(1));
}

/// Bug Out reveals the bottom 7 cards of the attacker's deck to both players alike.
#[test]
fn bug_out_reveals_the_bottom_seven_to_both_players() {
    let combee = print("DLR", "6");
    let water = energy(EnergyType::Water);
    let mut s = observe_base(3);
    s.players[0].active = Some(in_play(combee, &[water; 3]));
    // Bottom..top: Combee and 6 Water are the bottom 7; Froakie on top stays hidden.
    s.players[0].deck = vec![combee, water, water, water, water, water, water, froakie()];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(1)).unwrap();
    let want = sorted_tokens(&[combee, water, water, water, water, water, water]);
    for player in [0, 1] {
        let mut seen = reveal_rows(&game, player);
        seen.sort();
        assert_eq!(seen, want);
    }
}

/// Pleasing Present: the opponent attaches from their own hidden hand, so its Basic Energy are only
/// in their `choices`; a hand without one still gets a question (only `Done`), so whether they had
/// any is not shown to the attacker.
#[test]
fn pleasing_present_shows_the_opponents_hand_only_to_them() {
    let delibird = print("CRI", "18");
    let (fire, water) = (energy(EnergyType::Fire), energy(EnergyType::Water));
    let mut s = observe_base(3);
    s.players[0].active = Some(in_play(delibird, &[water]));
    s.players[1].hand = vec![fire, charmeleon()];
    let mut game = Game::from_state(s.clone(), 1);
    game.step(&Action::Attack(0)).unwrap();
    let (mine, theirs) = (game.observe(0), game.observe(1));
    assert_eq!(theirs.choices[..2], [token(fire), 0]);
    assert_eq!(mine.choices, [0; 64]);
    assert_eq!((mine.global[2], theirs.global[2]), (0.0, 1.0));
    let attach = PromptKind::AttachFromHand as i32 + 1;
    assert_eq!(theirs.decision, [8, token(delibird), attach]);
    // No Basic Energy: the same question, with only `Done`.
    s.players[1].hand = vec![charmeleon()];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(game.decision_player(), 1);
    assert_eq!(game.legal_actions(), vec![Action::Done]);
    assert_eq!(game.observe(0).decision, [8, token(delibird), attach]);
}

#[test]
fn zero_to_hero_search_is_private_until_palafin_ex_is_on_the_board() {
    let (finizen, palafin, palafin_ex) =
        (print("TWM", "59"), print("TWM", "60"), print("TWM", "61"));
    let water = energy(EnergyType::Water);
    let reveal = EventKind::Reveal as i32 + 1;
    // Palafin (Retreat Cost 1) retreats to the Bench, and its Ability is used.
    let step = |deck: Vec<CardId>| {
        let mut s = observe_base(3);
        let mut mon = in_play(palafin, &[water]);
        mon.cards = vec![finizen, palafin];
        s.players[0].active = Some(mon);
        s.players[0].bench = vec![InPlay::new(charmander(), 0)];
        s.players[0].deck = deck;
        let mut game = Game::from_state(s, 1);
        game.step(&Action::Retreat { to: 0 }).unwrap();
        game.step(&Action::Yes).unwrap();
        game
    };
    let (mut hit, miss) = (step(vec![water, palafin_ex]), step(vec![water, water]));
    assert_eq!(deck_search_owner(&hit.state), Some(0));
    assert_eq!(hit.observe(0).choices[..2], [token(palafin_ex), 0]);
    // The opponent can't tell a deck with Palafin ex from one without.
    assert_eq!(hit.observe(1), miss.observe(1));
    hit.step(&Action::ChooseCard(palafin_ex)).unwrap();
    // On the board, both players see it.
    for player in [0, 1] {
        let obs = hit.observe(player);
        let shown: Vec<i32> = obs
            .events
            .iter()
            .filter(|r| r[0] == reveal)
            .map(|r| r[2])
            .collect();
        assert_eq!(shown, vec![token(palafin_ex)]);
    }
}

/// Team Rocket's Bother-Bot and Cresselia's Crescent Purge: the Prize card turned up, the random
/// hand card and the switch are public; the face-down Prize cards never show.
#[test]
fn prize_turned_up_and_bother_bot_reveals_are_public() {
    let (bother_bot, cresselia, ultra) =
        (print("DRI", "172"), print("SFA", "21"), print("MEG", "131"));
    let prizes = vec![print("SSP", "76"), print("ASC", "142"), dragapult()];
    let (reveal, to_hand) = (EventKind::Reveal as i32 + 1, EventKind::ToHand as i32 + 1);
    // The Reveal and ToHand rows of `viewer`, with the side as player 0 sees it.
    let rows = |game: &Game, viewer: usize| -> Vec<[i32; 4]> {
        let side = |s: i32| if viewer == 0 { s } else { 1 - s };
        let events = game.observe(viewer).events;
        let shown = events.iter().filter(|r| r[0] == reveal || r[0] == to_hand);
        shown.map(|r| [r[0], side(r[1]), r[2], r[3]]).collect()
    };
    // No face-down Prize card of `player` in any event or choice of either view.
    let hidden = |game: &Game, player: usize| {
        let p = &game.state.players[player];
        let down: Vec<i32> = p.prizes[..p.face_down_prizes()]
            .iter()
            .map(|&c| token(c))
            .collect();
        for viewer in 0..2 {
            let obs = game.observe(viewer);
            let mut seen = obs.events.iter().map(|r| r[2]).chain(obs.choices);
            assert!(!seen.any(|t| down.contains(&t)), "viewer {viewer}");
        }
    };

    let mut s = observe_base(3);
    s.players[0].hand = vec![bother_bot];
    s.players[1].prizes = prizes.clone();
    s.players[1].hand = vec![ultra];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::PlayTrainer(bother_bot)).unwrap();
    // Which face-down Prize card: asked by position, the same decision in both views.
    let (mine, theirs) = (game.observe(0), game.observe(1));
    assert_eq!(mine.decision[2], PromptKind::ChooseMode as i32 + 1);
    assert_eq!(theirs.decision, mine.decision);
    assert_eq!((mine.choices, theirs.choices), ([0; 64], [0; 64]));
    hidden(&game, 1);
    assert!(rows(&game, 0).is_empty() && rows(&game, 1).is_empty());
    game.step(&Action::ChooseNumber(1)).unwrap();
    hidden(&game, 1);
    let p = prizes[1];
    assert_eq!(
        rows(&game, 0),
        vec![[reveal, 1, token(p), 0], [reveal, 1, token(ultra), 0]]
    );
    assert_eq!(rows(&game, 1), rows(&game, 0));
    game.step(&Action::Yes).unwrap();
    hidden(&game, 1);
    assert_eq!(
        rows(&game, 0),
        vec![
            [reveal, 1, token(p), 0],
            [reveal, 1, token(ultra), 0],
            [to_hand, 1, token(p), 0]
        ]
    );
    assert_eq!(rows(&game, 1), rows(&game, 0));

    let mut s = observe_base(3);
    let mut attacker = InPlay::new(cresselia, 0);
    attacker.energy = vec![energy(EnergyType::Psychic); 3];
    s.players[0].active = Some(attacker);
    s.players[0].prizes = prizes;
    // Mega Kangaskhan ex survives the hit, so no Prize card is taken.
    s.players[1].active = Some(InPlay::new(print("MEG", "104"), 0));
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(1)).unwrap();
    game.step(&Action::Yes).unwrap();
    hidden(&game, 0);
    let p = game.state.players[0].face_up_prizes()[0];
    assert_eq!(rows(&game, 0), vec![[reveal, 0, token(p), 0]]);
    assert_eq!(rows(&game, 1), rows(&game, 0));
}

/// Face-up Prize cards are in the `prizes` key of both observations (row 0 mine, row 1 the
/// opponent's, tokens ascending): after Team Rocket's Bother-Bot and Cresselia's Crescent Purge.
/// Face-down Prize cards never are.
#[test]
fn face_up_prizes_show_in_both_observations() {
    let (bother_bot, cresselia, ultra) =
        (print("DRI", "172"), print("SFA", "21"), print("MEG", "131"));
    let prizes = vec![print("SSP", "76"), print("ASC", "142"), dragapult()];
    let none = [0; 6];
    // The row of `cards`: tokens ascending, then zeros.
    let row = |cards: &[CardId]| {
        let mut r = [0; 6];
        for (o, &c) in r.iter_mut().zip(cards) {
            *o = token(c);
        }
        r[..cards.len()].sort();
        r
    };
    // Both rows of both views, as player 0 sees them; no face-down Prize card in any row.
    let rows = |game: &Game| {
        let (mine, theirs) = (game.observe(0).prizes, game.observe(1).prizes);
        assert_eq!(mine, [theirs[1], theirs[0]]);
        for p in &game.state.players {
            for &c in &p.prizes[..p.face_down_prizes()] {
                assert!(!mine.as_flattened().contains(&token(c)));
            }
        }
        mine
    };

    let mut s = observe_base(3);
    s.players[0].hand = vec![bother_bot];
    s.players[1].prizes = prizes.clone();
    s.players[1].hand = vec![ultra];
    let mut game = Game::from_state(s, 1);
    assert_eq!(rows(&game), [none; 2]);
    game.step(&Action::PlayTrainer(bother_bot)).unwrap();
    assert_eq!(rows(&game), [none; 2]);
    game.step(&Action::ChooseNumber(0)).unwrap();
    assert_eq!(rows(&game), [none, row(&[prizes[0]])]);
    // Switched: the hand card is the face-up Prize card now.
    game.step(&Action::Yes).unwrap();
    assert_eq!(rows(&game), [none, row(&[ultra])]);

    // Crescent Purge turns up a second Prize card of the attacker.
    let mut s = observe_base(3);
    let mut attacker = InPlay::new(cresselia, 0);
    attacker.energy = vec![energy(EnergyType::Psychic); 3];
    s.players[0].active = Some(attacker);
    s.players[0].prizes = prizes;
    s.players[0].prizes_up = 1;
    s.players[1].active = Some(InPlay::new(print("MEG", "104"), 0));
    let mut game = Game::from_state(s, 1);
    assert_eq!(rows(&game), [row(&[dragapult()]), none]);
    game.step(&Action::Attack(1)).unwrap();
    game.step(&Action::Yes).unwrap();
    let up = game.state.players[0].face_up_prizes().to_vec();
    assert_eq!(up.len(), 2);
    assert_eq!(rows(&game), [row(&up), none]);
}
