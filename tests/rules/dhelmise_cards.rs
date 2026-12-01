//! Dhelmise deck cards: Hide 'n' Sneak counts (Dhelmise, Sinistcha), Furtive Drop, Gwynn,
//! Explorer's Guidance and Prism Tower.

use pkm_engine::actions::Action;
use pkm_engine::cards::{CardId, EnergyType};
use pkm_engine::game::Game;
use pkm_engine::state::{EventKind, InPlay, State};
use pkm_engine::testing::{blank_state, energy, in_main, in_play, logged, options, print};

use crate::common::{charmander, froakie, hits, kangaskhan, latias, setup, sorted, water};

fn poltchageist() -> CardId {
    print("PBL", "5")
}

fn sinistcha() -> CardId {
    print("PBL", "6")
}

fn dhelmise() -> CardId {
    print("PBL", "39")
}

fn shuppet() -> CardId {
    print("PBL", "33")
}

fn banette() -> CardId {
    print("PBL", "34")
}

fn gwynn() -> CardId {
    print("PBL", "78")
}

fn explorers_guidance() -> CardId {
    print("TEF", "147")
}

fn prism_tower() -> CardId {
    print("CRI", "80")
}

fn battle_cage() -> CardId {
    print("PFL", "85")
}

fn mist() -> CardId {
    print("TEF", "161")
}

fn psychic() -> CardId {
    energy(EnergyType::Psychic)
}

/// `n` cards with the Ability Hide 'n' Sneak, mixed over the three printings.
fn hiders(n: usize) -> Vec<CardId> {
    let all = [
        shuppet(),
        banette(),
        poltchageist(),
        shuppet(),
        banette(),
        poltchageist(),
    ];
    all[..n].to_vec()
}

fn counters(game: &Game) -> Vec<(u8, Option<CardId>, i16)> {
    logged(game, EventKind::Counters)
}

#[test]
fn hide_n_sneak_count_powers_dhelmise_and_sinistcha() {
    // Vengeful Anchor: 30, and 140 more with 4 Hide 'n' Sneak Pokémon in MY discard pile.
    for (mine, theirs, expected) in [(3, 0, 30), (4, 0, 170), (3, 6, 30), (0, 6, 30)] {
        let mut s = setup(
            in_play(dhelmise(), &[psychic()]),
            InPlay::new(kangaskhan(), 0),
        );
        s.players[0].discard = hiders(mine);
        s.players[1].discard = hiders(theirs);
        let mut game = Game::from_state(s, 1);
        game.step(&Action::Attack(0)).unwrap();
        assert_eq!(
            hits(&game, 1),
            vec![(Some(kangaskhan()), expected)],
            "mine {mine}, theirs {theirs}"
        );
    }
    // A Pokémon with other Abilities or none does not count.
    let mut s = setup(
        in_play(dhelmise(), &[psychic()]),
        InPlay::new(kangaskhan(), 0),
    );
    s.players[0].discard = vec![
        dhelmise(),
        kangaskhan(),
        latias(),
        banette(),
        shuppet(),
        water(),
    ];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(hits(&game, 1), vec![(Some(kangaskhan()), 30)]);

    // Matcha Spin: nothing with 5, 40 counters on each of their Pokémon with 6.
    let matcha = |discard: usize, bench: Vec<InPlay>, stadium: bool, active: InPlay| {
        let mut s = setup(in_play(sinistcha(), &[water()]), active);
        s.players[0].discard = hiders(discard);
        s.players[1].bench = bench;
        if stadium {
            s.stadium = Some((battle_cage(), 1));
        }
        let mut game = Game::from_state(s, 1);
        game.step(&Action::Attack(0)).unwrap();
        game
    };
    let benched = || vec![InPlay::new(froakie(), 0), InPlay::new(charmander(), 0)];
    let game = matcha(5, benched(), false, InPlay::new(kangaskhan(), 0));
    assert!(counters(&game).is_empty());
    let game = matcha(6, benched(), false, InPlay::new(kangaskhan(), 0));
    assert_eq!(
        counters(&game),
        vec![
            (1, Some(kangaskhan()), 40),
            (1, Some(froakie()), 40),
            (1, Some(charmander()), 40)
        ]
    );
    let p = &game.state.players[1];
    assert_eq!(p.active.as_ref().unwrap().damage, 40);
    assert_eq!(p.bench[0].damage, 40);
    assert_eq!(p.bench[1].damage, 40);
    // Hide 'n' Sneak on the Bench shields from the counters.
    let bench = vec![InPlay::new(shuppet(), 0), InPlay::new(froakie(), 0)];
    let game = matcha(6, bench, false, InPlay::new(kangaskhan(), 0));
    assert_eq!(
        counters(&game),
        vec![(1, Some(kangaskhan()), 40), (1, Some(froakie()), 40)]
    );
    assert_eq!(game.state.players[1].bench[0].damage, 0);
    // Battle Cage: none on the Bench, the Active still gets them.
    let game = matcha(6, benched(), true, InPlay::new(kangaskhan(), 0));
    assert_eq!(counters(&game), vec![(1, Some(kangaskhan()), 40)]);
    assert!(game.state.players[1].bench.iter().all(|m| m.damage == 0));
    // Mist Energy shields the Active from the effects of attacks, not the Bench.
    let game = matcha(6, benched(), false, in_play(kangaskhan(), &[mist()]));
    assert_eq!(
        counters(&game),
        vec![(1, Some(froakie()), 40), (1, Some(charmander()), 40)]
    );
    assert_eq!(game.state.players[1].active.as_ref().unwrap().damage, 0);
}

#[test]
fn furtive_drop_places_one_counter() {
    let attack = |active: InPlay| {
        let s = setup(in_play(poltchageist(), &[water()]), active);
        let mut game = Game::from_state(s, 1);
        game.step(&Action::Attack(0)).unwrap();
        game
    };
    let game = attack(InPlay::new(kangaskhan(), 0));
    assert_eq!(counters(&game), vec![(1, Some(kangaskhan()), 10)]);
    assert_eq!(game.state.players[1].active.as_ref().unwrap().damage, 10);
    // Mist Energy stops the effect of the attack.
    let game = attack(in_play(kangaskhan(), &[mist()]));
    assert!(counters(&game).is_empty());
    assert_eq!(game.state.players[1].active.as_ref().unwrap().damage, 0);
}

/// Turn 3, player 0's Main phase with a Kangaskhan Active and ten Water in the deck.
fn board() -> State {
    let mut s = blank_state(3, 0);
    for p in 0..2 {
        s.players[p].active = Some(InPlay::new(kangaskhan(), 0));
        s.players[p].deck = vec![water(); 10];
        s.players[p].prizes = vec![water(); 6];
    }
    s
}

#[test]
fn gwynn_discards_pokemon_without_a_rule_box_to_draw() {
    let play = |hand: Vec<CardId>| {
        let mut s = board();
        s.players[0].hand = hand;
        Game::from_state(s, 1)
    };
    let hand = vec![gwynn(), shuppet(), dhelmise(), latias()];
    let draws = |game: &Game| logged(game, EventKind::Draw);
    // Two picks: six cards, no Done needed.
    let mut game = play(hand.clone());
    game.step(&Action::PlayTrainer(gwynn())).unwrap();
    assert_eq!(options(&game), (sorted(vec![shuppet(), dhelmise()]), false));
    game.step(&Action::ChooseCard(shuppet())).unwrap();
    assert_eq!(options(&game), (vec![dhelmise()], true));
    game.step(&Action::ChooseCard(dhelmise())).unwrap();
    assert!(in_main(&game));
    assert_eq!(draws(&game), vec![(0, None, 6)]);
    let discard = &game.state.players[0].discard;
    assert!(discard.contains(&shuppet()) && discard.contains(&dhelmise()));
    assert_eq!(game.state.players[0].hand.len(), 1 + 6);
    // One pick, then Done: three cards.
    let mut game = play(hand);
    game.step(&Action::PlayTrainer(gwynn())).unwrap();
    game.step(&Action::ChooseCard(dhelmise())).unwrap();
    game.step(&Action::Done).unwrap();
    assert!(in_main(&game));
    assert_eq!(draws(&game), vec![(0, None, 3)]);
    // No Pokémon without a Rule Box in hand: Gwynn is not playable.
    let game = play(vec![gwynn(), latias(), water()]);
    assert!(!game.legal_actions().contains(&Action::PlayTrainer(gwynn())));
}

#[test]
fn explorers_guidance_keeps_two_and_discards_the_rest() {
    let top_six = [
        energy(EnergyType::Fire),
        energy(EnergyType::Grass),
        psychic(),
        charmander(),
        froakie(),
        shuppet(),
    ];
    let play = |deck: Vec<CardId>| {
        let mut s = board();
        s.players[0].hand = vec![explorers_guidance()];
        s.players[0].deck = deck;
        let mut game = Game::from_state(s, 1);
        game.step(&Action::PlayTrainer(explorers_guidance()))
            .unwrap();
        game
    };
    let mut deck = vec![water(); 4];
    deck.extend(top_six);
    let mut game = play(deck.clone());
    // Two decisions, no Done; the four water below the top six are not offered.
    assert_eq!(options(&game), (sorted(top_six.to_vec()), false));
    // Hidden information: the decider alone sees the six cards.
    let mut other = deck.clone();
    other[4..].reverse();
    other[5] = water();
    let twin = play(other);
    assert_eq!(game.observe(1), twin.observe(1));
    game.step(&Action::ChooseCard(charmander())).unwrap();
    game.step(&Action::ChooseCard(psychic())).unwrap();
    assert!(in_main(&game));
    let p = &game.state.players[0];
    assert_eq!(p.hand, vec![charmander(), psychic()]);
    assert_eq!(p.deck, vec![water(); 4]);
    let mut thrown = p.discard.clone();
    thrown.retain(|&c| c != explorers_guidance());
    let rest = sorted(vec![
        energy(EnergyType::Fire),
        energy(EnergyType::Grass),
        froakie(),
        shuppet(),
    ]);
    assert_eq!(sorted(thrown), rest);
    let seen: Vec<_> = logged(&game, EventKind::Discard)
        .into_iter()
        .filter_map(|d| d.1)
        .filter(|&c| c != explorers_guidance())
        .collect();
    assert_eq!(seen.len(), 4);
    // The two kept cards were never shown to the opponent.
    let reveal = EventKind::Reveal as i32 + 1;
    assert!(game.observe(1).events.iter().all(|r| r[0] != reveal));
    assert!(
        game.state
            .events
            .iter()
            .all(|e| e.kind != EventKind::Reveal || e.private_to.is_some())
    );
    // A deck of one: that card goes to the hand, nothing is discarded, the effect is over.
    let mut game = play(vec![energy(EnergyType::Fire)]);
    assert_eq!(options(&game), (vec![energy(EnergyType::Fire)], false));
    game.step(&Action::ChooseCard(energy(EnergyType::Fire)))
        .unwrap();
    assert!(in_main(&game));
    let p = &game.state.players[0];
    assert_eq!(p.hand, vec![energy(EnergyType::Fire)]);
    assert_eq!(p.discard, vec![explorers_guidance()]);
    // An empty deck: not playable.
    let mut s = board();
    s.players[0].hand = vec![explorers_guidance()];
    s.players[0].deck = Vec::new();
    let game = Game::from_state(s, 1);
    assert!(
        !game
            .legal_actions()
            .contains(&Action::PlayTrainer(explorers_guidance()))
    );
}

#[test]
fn prism_tower_discards_two_to_draw_one() {
    let main = |hand: Vec<CardId>, owner: usize| {
        let mut s = board();
        s.stadium = Some((prism_tower(), owner));
        s.players[0].hand = hand;
        Game::from_state(s, 1)
    };
    let three = vec![water(), energy(EnergyType::Fire), charmander()];
    // Either player's Stadium: the current player uses it.
    for owner in [0, 1] {
        let mut game = main(three.clone(), owner);
        assert!(game.legal_actions().contains(&Action::UseStadium));
        game.step(&Action::UseStadium).unwrap();
        // Exactly two cards, no Done.
        assert!(!options(&game).1);
        game.step(&Action::ChooseCard(charmander())).unwrap();
        assert!(!options(&game).1);
        game.step(&Action::ChooseCard(water())).unwrap();
        assert!(in_main(&game));
        assert_eq!(logged(&game, EventKind::Draw), vec![(0, None, 1)]);
        let p = &game.state.players[0];
        assert_eq!(p.hand.len(), 2);
        assert_eq!(p.discard.len(), 2);
        // Once per turn.
        assert!(!game.legal_actions().contains(&Action::UseStadium));
    }
    // Two cards in hand are enough, one is not.
    let game = main(vec![water(), charmander()], 0);
    assert!(game.legal_actions().contains(&Action::UseStadium));
    let game = main(vec![water()], 0);
    assert!(!game.legal_actions().contains(&Action::UseStadium));
}
