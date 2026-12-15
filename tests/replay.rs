//! Replays: recording, JSON round trip, and the per-player view that hides private information.

use std::fs;

use pkm_engine::actions::Action;
use pkm_engine::cards::{EnergyType, card, find_print};
use pkm_engine::deck::Deck;
use pkm_engine::encode;
use pkm_engine::game::Game;
use pkm_engine::replay::{EventView, Recorder, Replay, Step, player_view};
use pkm_engine::state::{Event, EventKind, GameResult, InPlay, public_event, push_event};
use pkm_engine::testing::{blank_state, energy, print};
use rand::{RngExt, SeedableRng};
use rand_chacha::ChaCha8Rng;

fn deck(path: &str) -> Deck {
    Deck::parse(&fs::read_to_string(path).unwrap()).unwrap()
}

/// Plays a random vanilla game and records it; returns the replay, the game and the action count.
fn recorded_game(seed: u64) -> (Replay, Game, usize) {
    let fire = deck("decks/vanilla-fire.txt");
    let water = deck("decks/vanilla-water.txt");
    let mut game = Game::new(&fire, &water, seed).unwrap();
    let labels = ["fire".to_string(), "water".to_string()];
    let mut rec = Recorder::new(&game, seed, labels, [&fire, &water]);
    let mut rng = ChaCha8Rng::seed_from_u64(seed ^ 1);
    let mut actions = 0;
    while !game.is_over() {
        let legal = game.legal_actions();
        let action = &legal[rng.random_range(0..legal.len())];
        let actor = game.decision_player();
        let index = encode::encode_action(&game.state, action);
        game.step(action).unwrap();
        rec.record(&game, actor, action, index);
        actions += 1;
    }
    (rec.finish(&game), game, actions)
}

#[test]
fn replay_records_every_step() {
    let (replay, game, actions) = recorded_game(7);
    assert_eq!(replay.steps.len(), actions + 1);
    assert_eq!(replay.steps.last().unwrap().decider, None);
    assert_eq!(replay.steps[0].action, None);
    let result = replay.result.unwrap();
    match game.result().unwrap() {
        GameResult::Win(p) => assert_eq!((result.winner, result.tie), (Some(p), false)),
        GameResult::Tie => assert_eq!((result.winner, result.tie), (None, true)),
    }
}

#[test]
fn replay_json_roundtrip() {
    let (replay, _, _) = recorded_game(8);
    let back: Replay = serde_json::from_str(&replay.to_json()).unwrap();
    assert_eq!(back, replay);
}

#[test]
fn replay_cards_cover_all_ids() {
    let (replay, _, _) = recorded_game(9);
    for step in &replay.steps {
        for p in &step.players {
            let mons = p.active.iter().chain(p.bench.iter());
            let mut ids: Vec<u16> = p.hand.iter().chain(p.discard.iter()).copied().collect();
            for m in mons {
                ids.extend(m.cards.iter().chain(m.energy.iter()));
                ids.extend(m.tool);
            }
            for id in ids {
                assert!(replay.cards.contains_key(&id), "card {id} missing");
            }
        }
    }
}

#[test]
fn events_split_per_step() {
    let (replay, game, _) = recorded_game(10);
    let total: usize = replay.steps.iter().map(|s| s.events.len()).sum();
    assert!(
        game.state.event_count as usize > 64,
        "log should have been capped"
    );
    assert_eq!(total, game.state.event_count as usize);
}

#[test]
fn card_images_present() {
    let charmander = card(find_print("ASC", "20").unwrap());
    assert!(
        charmander.image.starts_with("https://"),
        "{}",
        charmander.image
    );
    let bulbasaur = card(find_print("MEG", "1").unwrap());
    assert!(bulbasaur.image.starts_with("https://images.pokemontcg.io/"));
}

/// Plays a random vanilla game, calling `check` on every state (before each action).
fn walk_game(seed: u64, check: impl FnMut(&Game)) {
    let fire = deck("decks/vanilla-fire.txt");
    let water = deck("decks/vanilla-water.txt");
    walk_decks(&fire, &water, seed, check);
}

/// Plays a random game of two decks, calling `check` on every state (before each action).
fn walk_decks(a: &Deck, b: &Deck, seed: u64, mut check: impl FnMut(&Game)) {
    let mut game = Game::new(a, b, seed).unwrap();
    let mut rng = ChaCha8Rng::seed_from_u64(seed ^ 1);
    while !game.is_over() {
        check(&game);
        let legal = game.legal_actions();
        game.step(&legal[rng.random_range(0..legal.len())]).unwrap();
    }
}

#[test]
fn view_hides_opponent_hand_and_counts_it() {
    walk_game(11, |game| {
        for viewer in 0..2 {
            let view = player_view(&game.state, viewer);
            let mine = &view.players[viewer];
            let theirs = &view.players[1 - viewer];
            assert_eq!(mine.hand, game.state.players[viewer].hand);
            assert!(theirs.hand.is_empty());
            assert_eq!(theirs.hand_count, game.state.players[1 - viewer].hand.len());
            assert_eq!(view.action, None);
        }
    });
}

#[test]
fn view_hides_opponent_setup_in_turn_zero() {
    let mut seen_turn0 = false;
    walk_game(12, |game| {
        if game.state.turn != 0 {
            return;
        }
        seen_turn0 = true;
        let view = player_view(&game.state, 0);
        assert!(view.players[1].active.is_none() && view.players[1].bench.is_empty());
    });
    assert!(seen_turn0);
    // Later turns show the opponent's board.
    let mut shown = false;
    walk_game(12, |game| {
        if game.state.turn > 2 {
            shown |= player_view(&game.state, 0).players[1].active.is_some();
        }
    });
    assert!(shown);
}

#[test]
fn view_shows_only_visible_events_and_pending_to_the_decider() {
    walk_game(13, check_view);
    let slowking = deck("decks/meta/slowking.txt");
    let dragapult = deck("decks/meta/dragapult.txt");
    for seed in 0..5 {
        walk_decks(&slowking, &slowking, seed, check_view);
        walk_decks(&slowking, &dragapult, seed, check_view);
    }
}

fn check_view(game: &Game) {
    {
        for viewer in 0..2usize {
            let view = player_view(&game.state, viewer);
            assert!(view.events.len() <= 32);
            for e in &view.events {
                assert!(e.private_to.is_none_or(|p| p as usize == viewer));
            }
            if game.decision_player() != viewer {
                assert_eq!(view.pending, None);
            } else if !game.state.pending.is_empty() {
                assert!(view.pending.is_some());
            }
        }
    }
}

#[test]
fn attack_label_uses_the_attack_name() {
    let mut labels = Vec::new();
    walk_game(14, |game| {
        for (_, label) in encode::legal_action_names(&game.state) {
            if label.starts_with("Attack") {
                labels.push(label);
            }
        }
    });
    assert!(!labels.is_empty());
    assert!(
        labels.iter().all(|l| l.starts_with("Attack: ")),
        "{labels:?}"
    );
}

#[test]
fn view_drops_events_private_to_the_opponent() {
    let fire = deck("decks/vanilla-fire.txt");
    let water = deck("decks/vanilla-water.txt");
    let mut game = Game::new(&fire, &water, 15).unwrap();
    let mut event = public_event(EventKind::Bench, 0, None, 1);
    event.private_to = Some(0);
    push_event(&mut game.state, event);
    assert!(
        player_view(&game.state, 0)
            .events
            .contains(&event_view_of(&event))
    );
    assert!(player_view(&game.state, 1).events.is_empty());
}

fn event_view_of(e: &Event) -> EventView {
    EventView {
        kind: format!("{:?}", e.kind),
        player: e.player,
        card: e.card,
        value: e.value,
        private_to: e.private_to,
    }
}

#[test]
fn view_names_the_card_and_choice_of_an_effect_decision() {
    let (ultra_ball, meowth) = (print("MEG", "131"), print("POR", "62"));
    let water = energy(EnergyType::Water);
    let mut s = blank_state(3, 0);
    for pl in &mut s.players {
        pl.active = Some(InPlay::new(print("ASC", "20"), 0));
        pl.deck = vec![water; 10];
        pl.prizes = vec![water; 6];
    }
    s.players[0].hand = vec![ultra_ball, water, water, meowth];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::PlayTrainer(ultra_ball)).unwrap();
    let mine = player_view(&game.state, 0).pending.unwrap();
    assert_eq!(mine, "Ultra Ball: discard cards from your hand (0/2)");
    assert_eq!(player_view(&game.state, 1).pending, None);

    // Meowth ex benched from the hand offers its Ability.
    let mut s = blank_state(3, 0);
    s.players[0].active = Some(InPlay::new(print("ASC", "20"), 0));
    s.players[0].hand = vec![meowth];
    s.players[0].deck = vec![water; 5];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::PlayBasic(meowth)).unwrap();
    let text = player_view(&game.state, 0).pending.unwrap();
    assert_eq!(text, "Meowth ex: use its Ability?");

    // Team Rocket's Bother-Bot asks which face-down Prize card, by position.
    let bother_bot = print("DRI", "172");
    let mut s = blank_state(3, 0);
    for pl in &mut s.players {
        pl.active = Some(InPlay::new(print("ASC", "20"), 0));
        pl.prizes = vec![water; 2];
    }
    s.players[0].hand = vec![bother_bot];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::PlayTrainer(bother_bot)).unwrap();
    let text = player_view(&game.state, 0).pending.unwrap();
    assert_eq!(
        text,
        "Team Rocket's Bother-Bot: choose a face-down Prize card (0 = the first)"
    );
}

/// While a player searches their own deck (Poké Pad), their view lists the whole deck, sorted so
/// its order stays hidden; the opponent never sees it, and outside a search nobody does.
#[test]
fn view_shows_whole_deck_only_during_own_deck_search() {
    let poke_pad = print("ASC", "198");
    let charmander = print("ASC", "20");
    let water = energy(EnergyType::Water);
    let fire = energy(EnergyType::Fire);
    let mut s = blank_state(3, 0);
    for pl in &mut s.players {
        pl.active = Some(InPlay::new(charmander, 0));
        pl.deck = vec![water; 6];
    }
    s.players[0].deck = vec![water, charmander, fire, water, charmander];
    s.players[0].hand = vec![poke_pad];
    let mut game = Game::from_state(s, 1);
    assert_eq!(player_view(&game.state, 0).players[0].deck_cards, None);

    game.step(&Action::PlayTrainer(poke_pad)).unwrap();
    let mut deck = game.state.players[0].deck.clone();
    deck.sort();
    let mine = player_view(&game.state, 0);
    assert_eq!(mine.players[0].deck_cards, Some(deck));
    assert_eq!(mine.players[1].deck_cards, None);
    let theirs = player_view(&game.state, 1);
    assert_eq!(theirs.players[0].deck_cards, None);
    assert_eq!(theirs.players[1].deck_cards, None);

    game.step(&Action::ChooseCard(charmander)).unwrap();
    assert_eq!(player_view(&game.state, 0).players[0].deck_cards, None);
}

/// A second Tool (Rotom ex's Multi Adapter) and face-up Prize cards are public: both views show
/// them. The fields are left out when empty, so a replay written before them still loads.
#[test]
fn views_show_a_second_tool_and_face_up_prizes() {
    let (rotom_ex, helmet, cape) = (print("PFL", "29"), print("TWM", "158"), print("TEF", "152"));
    let (ultra_ball, water) = (print("MEG", "131"), energy(EnergyType::Water));
    let mut s = blank_state(3, 0);
    for pl in &mut s.players {
        pl.active = Some(InPlay::new(print("ASC", "20"), 0));
        pl.deck = vec![water; 10];
        pl.prizes = vec![water; 5];
    }
    let mut rotom = InPlay::new(rotom_ex, 0);
    rotom.tools = vec![helmet, cape];
    s.players[0].active = Some(rotom);
    s.players[1].prizes.push(ultra_ball);
    s.players[1].prizes_up = 1;
    let game = Game::from_state(s, 1);
    for viewer in 0..2 {
        let view = player_view(&game.state, viewer);
        let rotom = view.players[0].active.as_ref().unwrap();
        assert_eq!((rotom.tool, rotom.tool2), (Some(helmet), Some(cape)));
        assert_eq!(view.players[1].active.as_ref().unwrap().tool2, None);
        assert_eq!(view.players[1].prizes_up, vec![ultra_ball]);
        assert!(view.players[0].prizes_up.is_empty());
        assert_eq!(view.players[1].prizes, 6);
    }

    let view = player_view(&game.state, 0);
    let json = serde_json::to_string(&view).unwrap();
    assert!(json.contains("\"tool2\":") && json.contains("\"prizes_up\":"));
    // Without them (an older replay): no keys, and it reads back the same.
    let mut old = view.clone();
    old.players[0].active.as_mut().unwrap().tool2 = None;
    old.players[1].prizes_up.clear();
    let text = serde_json::to_string(&old).unwrap();
    assert!(!text.contains("tool2") && !text.contains("prizes_up"));
    let back: Step = serde_json::from_str(&text).unwrap();
    assert_eq!(back, old);
}
