//! Attack families whose programs come from text templates (`src/templates/`). A family is
//! tested with two cards whose numbers differ wherever the data has such cards.

use pkm_engine::actions::Action;
use pkm_engine::cards::{CardId, EnergyType};
use pkm_engine::game::Game;
use pkm_engine::state::{EventKind, GameResult, InPlay, Slot, State};
use pkm_engine::testing::{coin_seed, energy, in_main, in_play, logged, options, print};

use crate::common::*;

/// One Energy of each type: pays every cost tested here.
const ALL: [EnergyType; 8] = [
    EnergyType::Grass,
    EnergyType::Fire,
    EnergyType::Water,
    EnergyType::Lightning,
    EnergyType::Psychic,
    EnergyType::Fighting,
    EnergyType::Darkness,
    EnergyType::Metal,
];

/// Player 0's `card` (one Energy of each type) attacks Mega Kangaskhan ex.
fn duel(card: CardId) -> State {
    setup(with_energy(card, &ALL), InPlay::new(kangaskhan(), 0))
}

fn fire() -> CardId {
    energy(EnergyType::Fire)
}

fn hand_len(game: &Game) -> usize {
    game.state.players[0].hand.len()
}

#[test]
fn draw_attacks_draw() {
    // Helioptile: Collect (no damage) draws 1; Keldeo: Rapid Draw (20) draws 2.
    for (card, damage, n) in [(print("TWM", "70"), 0, 1), (print("TEF", "44"), 20, 2)] {
        let mut game = Game::from_state(duel(card), 1);
        game.step(&Action::Attack(0)).unwrap();
        let hits = match damage {
            0 => vec![],
            d => vec![(1, Some(kangaskhan()), d)],
        };
        assert_eq!(logged(&game, EventKind::Damage), hits);
        // The second Draw is player 1's draw at the start of turn 4.
        assert_eq!(
            logged(&game, EventKind::Draw),
            vec![(0, None, n), (1, None, 1)]
        );
        assert_eq!(hand_len(&game), n as usize);
        assert_eq!(game.state.turn, 4);
    }
}

#[test]
fn draw_until_may_be_declined() {
    // Blissey ex: Return (until 6); Deoxys: Psyspeed (until 5).
    let blissey = print("TWM", "134");
    for (card, until) in [(blissey, 6), (print("CRI", "34"), 5)] {
        let mut s = duel(card);
        s.players[0].hand = vec![water(); 2];
        let mut game = Game::from_state(s.clone(), 1);
        game.step(&Action::Attack(0)).unwrap();
        assert_eq!(game.legal_actions(), vec![Action::Yes, Action::Done]);
        game.step(&Action::Yes).unwrap();
        assert_eq!(hand_len(&game), until);
        assert_eq!(
            logged(&game, EventKind::Draw)[0],
            (0, None, until as i16 - 2)
        );
        assert_eq!(game.state.turn, 4);

        let mut game = Game::from_state(s, 1);
        game.step(&Action::Attack(0)).unwrap();
        game.step(&Action::Done).unwrap();
        assert_eq!(hand_len(&game), 2);
        assert_eq!(logged(&game, EventKind::Draw), vec![(1, None, 1)]);
    }
    // A hand of 6 already: nothing to ask, nothing drawn.
    let mut s = duel(blissey);
    s.players[0].hand = vec![water(); 6];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(game.state.turn, 4);
    assert_eq!(hand_len(&game), 6);
}

#[test]
fn draw_until_draws_without_asking() {
    // Decidueye: Stock Up on Feathers; Jirachi ex: Wish Granter (both until 7).
    for card in [print("SFA", "5"), print("30C", "102")] {
        let mut s = duel(card);
        s.players[0].hand = vec![water(); 3];
        let mut game = Game::from_state(s.clone(), 1);
        game.step(&Action::Attack(0)).unwrap();
        assert_eq!(game.state.turn, 4);
        assert_eq!(hand_len(&game), 7);
        assert_eq!(logged(&game, EventKind::Draw)[0], (0, None, 4));

        s.players[0].hand = vec![water(); 8];
        let mut game = Game::from_state(s, 1);
        game.step(&Action::Attack(0)).unwrap();
        assert_eq!(hand_len(&game), 8);
        assert_eq!(logged(&game, EventKind::Draw), vec![(1, None, 1)]);
    }
}

#[test]
fn burst_roar_discards_the_hand_then_draws_six() {
    let mut s = duel(print("TEF", "123")); // Raging Bolt ex
    s.players[0].hand = vec![water(); 3];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(0)).unwrap();
    let p = &game.state.players[0];
    assert_eq!((p.hand.len(), p.discard.len(), p.deck.len()), (6, 3, 4));
    assert_eq!(
        logged(&game, EventKind::Discard),
        vec![(0, Some(water()), 0); 3]
    );
    assert_eq!(logged(&game, EventKind::Draw)[0], (0, None, 6));
}

#[test]
fn flippity_flap_shuffles_the_hand_in_then_draws_six() {
    let mut s = duel(print("TEF", "30")); // Victini
    s.players[0].hand = vec![charmander(), froakie()];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(0)).unwrap();
    let p = &game.state.players[0];
    assert_eq!((p.hand.len(), p.deck.len()), (6, 6));
    assert_eq!(logged(&game, EventKind::Shuffle), vec![(0, None, 0)]);
    assert_eq!(logged(&game, EventKind::Draw)[0], (0, None, 6));
}

#[test]
fn bench_search_attack_puts_basics_on_the_bench() {
    // Chatot: A Cappella (up to 3).
    let chatot = print("TEF", "132");
    let deck = vec![water(), charmander(), froakie(), charmander(), froakie()];
    let mut s = duel(chatot);
    s.players[0].deck = deck.clone();
    let mut game = Game::from_state(s.clone(), 1);
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(
        options(&game),
        (sorted(vec![charmander(), froakie()]), true)
    );
    for c in [charmander(), froakie(), charmander()] {
        game.step(&Action::ChooseCard(c)).unwrap();
    }
    // Three picks at most, though a Froakie is left.
    assert_eq!(game.state.turn, 4);
    let bench: Vec<CardId> = game.state.players[0]
        .bench
        .iter()
        .map(|m| m.top_card())
        .collect();
    assert_eq!(bench, vec![charmander(), froakie(), charmander()]);
    assert_eq!(logged(&game, EventKind::Shuffle), vec![(0, None, 0)]);

    // Skitty: Call for Family takes one.
    let mut s2 = duel(print("TEF", "130"));
    s2.players[0].deck = deck;
    let mut game = Game::from_state(s2, 1);
    game.step(&Action::Attack(0)).unwrap();
    game.step(&Action::ChooseCard(froakie())).unwrap();
    assert_eq!(game.state.turn, 4);
    assert_eq!(game.state.players[0].bench.len(), 1);

    // A full Bench: no decision, but the deck is still shuffled.
    s.players[0].bench = vec![InPlay::new(froakie(), 0); 5];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(game.state.turn, 4);
    assert_eq!(logged(&game, EventKind::Shuffle), vec![(0, None, 0)]);
}

#[test]
fn hand_search_attacks_find_by_kind() {
    let (ultra_ball, judge, helmet) = (
        print("MEG", "131"),
        print("SVI", "176"),
        print("TWM", "158"),
    );
    let deck = vec![
        water(),
        water(),
        fire(),
        ultra_ball,
        judge,
        helmet,
        charmander(),
        charmander(),
        froakie(),
        froakie(),
    ];
    let pokemon = sorted(vec![charmander(), froakie()]);
    let cases = [
        (print("SFA", "27"), vec![judge], 1), // Zubat: Lead (Supporter)
        (print("TWM", "126"), pokemon.clone(), 1), // Applin: Find a Friend (Pokémon)
        (print("SCR", "103"), vec![helmet], 1), // Meltan: Pokémon Tool
        (print("TEF", "47"), vec![ultra_ball], 1), // Wiglett: Item (a Tool is not one)
        (print("PFL", "19"), sorted(vec![water(), fire()]), 2), // Charcadet: up to 2 Basic Energy
        (print("SFA", "11"), pokemon, 3),     // Seadra: up to 3 Pokémon
    ];
    // (attacker, the options, how many picks until the search ends: its maximum, a card is left)
    for (card, found, picks_max) in cases {
        let mut s = duel(card);
        s.players[0].deck = deck.clone();
        let mut game = Game::from_state(s, 1);
        game.step(&Action::Attack(0)).unwrap();
        assert_eq!(options(&game), (found.clone(), true), "{card}");
        let mut picks = Vec::new();
        while game.state.turn == 3 {
            let pick = options(&game).0[0];
            game.step(&Action::ChooseCard(pick)).unwrap();
            picks.push(pick);
        }
        assert_eq!(picks.len(), picks_max, "{card}");
        // Every pick is revealed to both players; the deck card reaching the hand is not
        // logged again.
        let reveals: Vec<_> = game
            .state
            .events
            .iter()
            .filter(|e| e.kind == EventKind::Reveal && e.private_to.is_none())
            .map(|e| e.card.unwrap())
            .collect();
        assert_eq!(reveals, picks, "{card}");
        assert!(logged(&game, EventKind::ToHand).is_empty());
        assert_eq!(game.state.players[0].hand, picks);
    }
}

#[test]
fn talon_hunt_may_take_up_to_two_cards() {
    let ultra_ball = print("MEG", "131");
    let deck = vec![water(), water(), ultra_ball, charmander()];
    let every = sorted(vec![water(), ultra_ball, charmander()]);
    // Talonflame ex: Talon Hunt (150, up to 2).
    let mut s = duel(print("DLR", "88"));
    s.players[0].deck = deck.clone();
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(
        logged(&game, EventKind::Damage),
        vec![(1, Some(kangaskhan()), 150)]
    );
    // "You may search": Yes or Done first; once searching, at least one card of any kind.
    assert_eq!(game.legal_actions(), vec![Action::Yes, Action::Done]);
    game.step(&Action::Yes).unwrap();
    assert_eq!(options(&game), (every.clone(), false));
    game.step(&Action::ChooseCard(water())).unwrap();
    game.step(&Action::ChooseCard(water())).unwrap();
    assert_eq!(game.state.turn, 4);
    assert_eq!(game.state.players[0].hand, vec![water(), water()]);
    // No "reveal" in the text: nothing public, and the opponent's observation shows no Reveal.
    assert!(
        game.state
            .events
            .iter()
            .all(|e| e.kind != EventKind::Reveal || e.private_to.is_some())
    );
    let reveal = EventKind::Reveal as i32 + 1;
    assert!(game.observe(1).events.iter().all(|row| row[0] != reveal));

    // Banette: Puppet Pull (80, one card), declined.
    let mut s = duel(print("PBL", "34"));
    s.players[0].deck = deck;
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(game.legal_actions(), vec![Action::Yes, Action::Done]);
    let mut taken = game.clone();
    game.step(&Action::Done).unwrap();
    assert_eq!(game.state.turn, 4);
    assert!(game.state.players[0].hand.is_empty());
    // No search, no shuffle.
    assert!(logged(&game, EventKind::Shuffle).is_empty());
    // Searching takes exactly one card.
    taken.step(&Action::Yes).unwrap();
    assert_eq!(options(&taken), (every, false));
    taken.step(&Action::ChooseCard(charmander())).unwrap();
    assert_eq!(taken.state.players[0].hand, vec![charmander()]);
    assert_eq!(logged(&taken, EventKind::Shuffle), vec![(0, None, 0)]);
    assert!(in_main(&game));
}

#[test]
fn switch_attack_swaps_after_damage() {
    let croconaw = print("TEF", "40");
    let mut s = duel(croconaw);
    s.players[0].bench = vec![InPlay::new(charmander(), 0)];
    let mut game = Game::from_state(s.clone(), 1);
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(
        logged(&game, EventKind::Damage),
        vec![(1, Some(kangaskhan()), 30)]
    );
    assert_eq!(game.legal_actions(), vec![mine(Slot::Bench(0))]);
    game.step(&mine(Slot::Bench(0))).unwrap();
    let p = &game.state.players[0];
    assert_eq!(p.active.as_ref().unwrap().top_card(), charmander());
    assert_eq!(p.bench[0].top_card(), croconaw);
    assert_eq!(
        logged(&game, EventKind::Switch),
        vec![(0, Some(charmander()), 0)]
    );
    assert_eq!(game.state.turn, 4);

    // No Bench: nothing to switch with.
    s.players[0].bench.clear();
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(game.state.turn, 4);
}

#[test]
fn gust_attack_before_damage_hits_the_new_active() {
    // Mawile: Invite and Strike (30, Metal); Cryogonal: Drag Off (20, Water: Charmander is weak).
    for (card, damage) in [(print("TEF", "112"), 30), (print("BLK", "27"), 40)] {
        let mut s = duel(card);
        s.players[1].bench = vec![InPlay::new(charmander(), 0)];
        let mut game = Game::from_state(s.clone(), 1);
        game.step(&Action::Attack(0)).unwrap();
        assert!(logged(&game, EventKind::Damage).is_empty());
        assert_eq!(game.legal_actions(), vec![theirs(Slot::Bench(0))]);
        game.step(&theirs(Slot::Bench(0))).unwrap();
        assert_eq!(
            logged(&game, EventKind::Damage),
            vec![(1, Some(charmander()), damage)]
        );
        assert_eq!(game.state.players[1].bench[0].damage, 0);

        // No opponent Bench: no new Active Pokémon, so no damage
        // (https://compendium.pokegym.net/ruling/2025/).
        s.players[1].bench.clear();
        let mut game = Game::from_state(s, 1);
        game.step(&Action::Attack(0)).unwrap();
        assert!(logged(&game, EventKind::Damage).is_empty());
        assert_eq!(game.state.turn, 4);
    }
}

#[test]
fn pull_only_gusts() {
    let mut s = duel(print("SCR", "93")); // Pangoro: Pull (no damage)
    s.players[1].bench = vec![InPlay::new(charmander(), 0)];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(0)).unwrap();
    game.step(&theirs(Slot::Bench(0))).unwrap();
    assert_eq!(
        logged(&game, EventKind::Switch),
        vec![(1, Some(charmander()), 0)]
    );
    assert!(logged(&game, EventKind::Damage).is_empty());
    assert_eq!(game.state.turn, 4);
}

#[test]
fn whimsy_tackle_does_nothing_on_tails() {
    let s = duel(print("TEF", "58")); // Yamper: Whimsy Tackle (20)
    let tails = coin_seed(&s, &Action::Attack(0), false);
    let mut game = Game::from_state(s.clone(), tails);
    game.step(&Action::Attack(0)).unwrap();
    assert!(logged(&game, EventKind::Damage).is_empty());
    assert_eq!(logged(&game, EventKind::CoinFlip), vec![(0, None, 0)]);
    assert_eq!(game.state.turn, 4);

    let heads = coin_seed(&s, &Action::Attack(0), true);
    let mut game = Game::from_state(s, heads);
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(
        logged(&game, EventKind::Damage),
        vec![(1, Some(kangaskhan()), 20)]
    );
}

#[test]
fn opponent_energy_discard_attacks() {
    let boomerang = print("TWM", "166");
    // Scream Tail ex: Crunch (120) takes any Energy, picked without a Pokémon choice.
    let mut s = duel(print("TWM", "94"));
    s.players[1].active = Some(in_play(kangaskhan(), &[water(), fire()]));
    let mut game = Game::from_state(s.clone(), 1);
    game.step(&Action::Attack(1)).unwrap();
    assert_eq!(
        logged(&game, EventKind::Damage),
        vec![(1, Some(kangaskhan()), 120)]
    );
    assert_eq!(options(&game), (sorted(vec![water(), fire()]), false));
    game.step(&Action::ChooseCard(fire())).unwrap();
    assert_eq!(
        logged(&game, EventKind::Discard),
        vec![(1, Some(fire()), 0)]
    );
    assert_eq!(
        game.state.players[1].active.as_ref().unwrap().energy,
        vec![water()]
    );
    assert_eq!(game.state.turn, 4);
    // No Energy on their Active: nothing to discard.
    s.players[1].active = Some(InPlay::new(kangaskhan(), 0));
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(1)).unwrap();
    assert_eq!(game.state.turn, 4);

    // Victini: Singe Off (30) takes only a Special Energy.
    let mut s = duel(print("TEF", "30"));
    s.players[1].active = Some(in_play(kangaskhan(), &[water(), boomerang]));
    let mut game = Game::from_state(s.clone(), 1);
    game.step(&Action::Attack(1)).unwrap();
    assert_eq!(options(&game), (vec![boomerang], false));
    game.step(&Action::ChooseCard(boomerang)).unwrap();
    assert_eq!(
        logged(&game, EventKind::Discard),
        vec![(1, Some(boomerang), 0)]
    );
    assert!(game.state.players[1].discard.contains(&boomerang));
    s.players[1].active = Some(in_play(kangaskhan(), &[water()]));
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(1)).unwrap();
    assert_eq!(game.state.turn, 4);

    // Gastly: Mysterious Beam discards only on heads.
    let mut s = duel(print("TEF", "102"));
    s.players[1].active = Some(in_play(kangaskhan(), &[water(), fire()]));
    let tails = coin_seed(&s, &Action::Attack(0), false);
    let mut game = Game::from_state(s.clone(), tails);
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(game.state.turn, 4);
    assert!(logged(&game, EventKind::Discard).is_empty());
    let heads = coin_seed(&s, &Action::Attack(0), true);
    let mut game = Game::from_state(s, heads);
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(options(&game), (sorted(vec![water(), fire()]), false));
}

#[test]
fn mill_attacks_discard_the_opponents_top_cards() {
    // Drilbur: Burrow discards the top card (the deck's last).
    let drilbur = print("SSP", "108");
    let mut s = duel(drilbur);
    s.players[1].deck.push(charmander());
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(game.state.players[1].discard, vec![charmander()]);
    assert_eq!(
        logged(&game, EventKind::Discard),
        vec![(1, Some(charmander()), 0)]
    );

    // Coalossal: Cragalanche (150) discards the top 2 (into Raging Bolt ex, so nothing is
    // Knocked Out).
    let raging_bolt = InPlay::new(print("TEF", "123"), 0);
    let mut s = setup(with_energy(print("TEF", "95"), &ALL), raging_bolt);
    s.players[1].deck.extend([froakie(), charmander()]);
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(1)).unwrap();
    assert_eq!(
        logged(&game, EventKind::Discard),
        vec![(1, Some(charmander()), 0), (1, Some(froakie()), 0)]
    );
    assert_eq!(game.state.players[1].deck.len(), 9); // 10 - 2 milled + 2 added - 1 drawn

    // An empty deck: nothing is milled. (The opponent then loses by drawing at the start of
    // their turn, as without the attack.)
    let mut s = duel(drilbur);
    s.players[1].deck.clear();
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(0)).unwrap();
    assert!(logged(&game, EventKind::Discard).is_empty());
    assert!(game.state.players[1].discard.is_empty());
    assert_eq!(game.result(), Some(GameResult::Win(0)));
}

#[test]
fn colluding_tentacles_needs_xerosic_played_this_turn() {
    // Malamar SFA 34: gust, then 120 to the new Active; nothing at all without Xerosic's Machinations.
    let xerosic = print("SFA", "64");
    let mut s = duel(print("SFA", "34"));
    s.players[1].bench = vec![InPlay::new(froakie(), 0), InPlay::new(dragapult(), 0)];
    s.flags.supporter = Some(xerosic);
    let mut game = Game::from_state(s.clone(), 1);
    game.step(&Action::Attack(0)).unwrap();
    assert!(logged(&game, EventKind::Damage).is_empty());
    assert_eq!(
        game.legal_actions(),
        vec![theirs(Slot::Bench(0)), theirs(Slot::Bench(1))]
    );
    game.step(&theirs(Slot::Bench(1))).unwrap();
    assert_eq!(
        logged(&game, EventKind::Damage),
        vec![(1, Some(dragapult()), 120)]
    );
    assert_eq!(game.state.turn, 4);

    // No other Supporter (or none) counts: no gust, no damage.
    for played in [None, Some(print("MEG", "114"))] {
        s.flags.supporter = played;
        let mut game = Game::from_state(s.clone(), 1);
        game.step(&Action::Attack(0)).unwrap();
        assert!(logged(&game, EventKind::Damage).is_empty());
        assert!(logged(&game, EventKind::Switch).is_empty());
        assert_eq!(game.state.turn, 4);
    }

    // Xerosic played but no Benched Pokémon to switch in: nothing happens.
    s.flags.supporter = Some(xerosic);
    s.players[1].bench.clear();
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(0)).unwrap();
    assert!(logged(&game, EventKind::Damage).is_empty());
    assert_eq!(game.state.turn, 4);
}

#[test]
fn goad_n_grab_lets_the_opponent_choose_then_hits_the_new_active() {
    // Grimmsnarl SCR 96: they pick the new Active, which takes 160.
    let mut s = duel(print("SCR", "96"));
    s.players[1].bench = vec![InPlay::new(froakie(), 0), InPlay::new(dragapult(), 0)];
    let mut game = Game::from_state(s.clone(), 1);
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(game.decision_player(), 1);
    assert_eq!(
        game.legal_actions(),
        vec![mine(Slot::Bench(0)), mine(Slot::Bench(1))]
    );
    assert!(logged(&game, EventKind::Damage).is_empty());
    game.step(&mine(Slot::Bench(1))).unwrap();
    assert_eq!(
        logged(&game, EventKind::Damage),
        vec![(1, Some(dragapult()), 160)]
    );
    let opp = &game.state.players[1];
    assert_eq!(opp.active.as_ref().unwrap().top_card(), dragapult());
    assert_eq!(opp.bench[1].top_card(), kangaskhan());
    assert_eq!(opp.bench[1].damage, 0);
    assert_eq!(game.state.turn, 4);

    // No Bench: no switch, so no damage.
    s.players[1].bench.clear();
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(0)).unwrap();
    assert!(logged(&game, EventKind::Damage).is_empty());
    assert_eq!(game.state.turn, 4);
}

#[test]
fn switch_then_the_opponent_picks_the_new_active() {
    // Palkia 30C 20 Wormhole (100) and Iron Bundle TWM 62 Interjet (60): the damage hits the old Active,
    // then I switch, then THEY choose their new Active.
    for (card, damage) in [(print("30C", "20"), 100), (print("TWM", "62"), 60)] {
        let mut s = setup(
            with_energy(card, &[EnergyType::Water; 3]),
            InPlay::new(kangaskhan(), 0),
        );
        s.players[0].bench = vec![InPlay::new(froakie(), 0)];
        s.players[1].bench = vec![InPlay::new(froakie(), 0), InPlay::new(dragapult(), 0)];
        let mut game = Game::from_state(s.clone(), 1);
        game.step(&Action::Attack(0)).unwrap();
        assert_eq!(game.decision_player(), 0);
        assert_eq!(game.legal_actions(), vec![mine(Slot::Bench(0))]);
        game.step(&mine(Slot::Bench(0))).unwrap();
        assert_eq!(game.decision_player(), 1);
        assert_eq!(
            game.legal_actions(),
            vec![mine(Slot::Bench(0)), mine(Slot::Bench(1))]
        );
        game.step(&mine(Slot::Bench(1))).unwrap();
        assert_eq!(
            logged(&game, EventKind::Damage),
            vec![(1, Some(kangaskhan()), damage)]
        );
        let (me, opp) = (&game.state.players[0], &game.state.players[1]);
        assert_eq!(me.active.as_ref().unwrap().top_card(), froakie());
        assert_eq!(me.bench[0].top_card(), card);
        assert_eq!(opp.active.as_ref().unwrap().top_card(), dragapult());
        assert_eq!(opp.bench[1].damage, damage as u16);
        assert_eq!(game.state.turn, 4);

        // Nothing on my Bench: no switch of either side (the damage still lands).
        s.players[0].bench.clear();
        let mut game = Game::from_state(s.clone(), 1);
        game.step(&Action::Attack(0)).unwrap();
        assert_eq!(game.state.turn, 4);
        assert!(logged(&game, EventKind::Switch).is_empty());

        // Nothing on theirs: only my own switch.
        s.players[0].bench = vec![InPlay::new(froakie(), 0)];
        s.players[1].bench.clear();
        let mut game = Game::from_state(s, 1);
        game.step(&Action::Attack(0)).unwrap();
        game.step(&mine(Slot::Bench(0))).unwrap();
        assert_eq!(
            logged(&game, EventKind::Switch),
            vec![(0, Some(froakie()), 0)]
        );
        assert_eq!(game.state.turn, 4);
    }
}
