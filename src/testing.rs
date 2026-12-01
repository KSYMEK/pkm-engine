//! Helpers for tests (also usable from other crates' tests).

use crate::actions::Action;
use rand::{RngExt, SeedableRng};
use rand_chacha::ChaCha8Rng;

use crate::cards::{
    CardDef, CardId, EnergyType, Supertype, all_cards, card, find_basic_energy, find_print,
    is_implemented,
};
use crate::deck::Deck;
use crate::game::Game;
use crate::state::{EventKind, InPlay, State};

/// Empty zones, step Main, `first_player` consistent with turn parity.
pub fn blank_state(turn: u16, current: usize) -> State {
    let first_player = if turn % 2 == 1 { current } else { 1 - current };
    State {
        turn,
        current,
        first_player,
        ..State::default()
    }
}

pub fn print(set: &str, number: &str) -> CardId {
    find_print(set, number).expect("unknown print")
}

pub fn energy(t: EnergyType) -> CardId {
    find_basic_energy(t)
}

/// Answers with the first legal action until turn 1 starts.
pub fn finish_setup(game: &mut Game) {
    while game.state.turn < 1 {
        let action = game.legal_actions()[0].clone();
        game.step(&action).expect("first legal action is legal");
    }
}

/// (player, card, value) of every logged event of this kind, oldest first.
pub fn logged(game: &Game, kind: EventKind) -> Vec<(u8, Option<CardId>, i16)> {
    game.state
        .events
        .iter()
        .filter(|e| e.kind == kind)
        .map(|e| (e.player, e.card, e.value))
        .collect()
}

/// A Pokémon in play with these Energy attached.
pub fn in_play(card: CardId, energy: &[CardId]) -> InPlay {
    let mut mon = InPlay::new(card, 0);
    mon.energy = energy.to_vec();
    mon
}

/// The `ChooseCard` options (ascending) and whether `Done` is offered; panics on other actions.
pub fn options(game: &Game) -> (Vec<CardId>, bool) {
    let mut cards = Vec::new();
    let mut done = false;
    for action in game.legal_actions() {
        match action {
            Action::ChooseCard(c) => cards.push(c),
            Action::Done => done = true,
            other => panic!("not a card choice: {other:?}"),
        }
    }
    cards.sort();
    (cards, done)
}

/// The first seed in 0..256 for which `step(action)` from `state` logs its first CoinFlip as
/// `heads`.
pub fn coin_seed(state: &State, action: &Action, heads: bool) -> u64 {
    (0..256)
        .find(|&seed| {
            let mut game = Game::from_state(state.clone(), seed);
            game.step(action).expect("the action is legal");
            // Only the events this step logged (the log keeps its last `MAX_EVENTS`).
            let new = (game.state.event_count - state.event_count) as usize;
            let events = &game.state.events;
            events[events.len().saturating_sub(new)..]
                .iter()
                .find(|e| e.kind == EventKind::CoinFlip)
                .is_some_and(|e| e.value == heads as i16)
        })
        .expect("a seed below 256 flips that side")
}

/// No pending decision and no open effect frame: the player is back in the Main phase.
pub fn in_main(game: &Game) -> bool {
    game.state.pending.is_empty() && game.state.effects.is_empty()
}

/// Adds up to `want` copies of `id` (at most 4 per name, 1 ACE SPEC card in total).
fn add_copies(cards: &mut Vec<CardId>, id: CardId, want: usize) {
    let c = card(id);
    let named = cards.iter().filter(|&&x| card(x).name == c.name).count();
    let aces = cards.iter().filter(|&&x| card(x).is_ace_spec()).count();
    let room = if c.is_ace_spec() && aces > 0 {
        0
    } else if c.is_ace_spec() {
        1
    } else {
        4usize.saturating_sub(named)
    };
    for _ in 0..want.min(room) {
        cards.push(id);
    }
}

/// A legal 60-card deck drawn from every implemented legal card, the same for the same seed.
pub fn random_deck(seed: u64) -> Deck {
    let mut rng = ChaCha8Rng::seed_from_u64(seed);
    let pool: Vec<&CardDef> = all_cards()
        .iter()
        .filter(|c| c.legal && is_implemented(c.id))
        .collect();
    let pokemon: Vec<&CardDef> = pool
        .iter()
        .copied()
        .filter(|c| c.supertype == Supertype::Pokemon)
        .collect();
    // Trainers and Special Energy; Basic Energy is only the filler.
    let others: Vec<&CardDef> = pool
        .iter()
        .copied()
        .filter(|c| c.supertype != Supertype::Pokemon && !c.is_basic_energy())
        .collect();

    let mut cards: Vec<CardId> = Vec::new();
    let lines = rng.random_range(2..=4);
    let mut found = 0;
    while found < lines {
        // The picked Pokémon and the chain it evolves from; a missing link drops the line.
        let mut chain = vec![pokemon[rng.random_range(0..pokemon.len())]];
        while let Some(name) = &chain[chain.len() - 1].evolves_from {
            match pokemon.iter().find(|c| c.name == *name) {
                Some(&base) if chain.len() < 3 => chain.push(base),
                _ => break,
            }
        }
        if chain[chain.len() - 1].evolves_from.is_some() {
            continue;
        }
        for c in chain {
            let want = rng.random_range(1..=4);
            add_copies(&mut cards, c.id, want);
        }
        found += 1;
    }
    let trainers = rng.random_range(6..=12);
    for _ in 0..trainers {
        let c = others[rng.random_range(0..others.len())];
        let want = rng.random_range(1..=4);
        add_copies(&mut cards, c.id, want);
    }
    // Over 60: drop the last cards added (Trainers come last).
    cards.truncate(60);
    let types: Vec<EnergyType> = cards
        .iter()
        .flat_map(|&id| card(id).types.clone())
        .filter(|t| !matches!(t, EnergyType::Colorless | EnergyType::Dragon))
        .collect();
    const BASIC: [EnergyType; 8] = [
        EnergyType::Grass,
        EnergyType::Fire,
        EnergyType::Water,
        EnergyType::Lightning,
        EnergyType::Psychic,
        EnergyType::Fighting,
        EnergyType::Darkness,
        EnergyType::Metal,
    ];
    while cards.len() < 60 {
        let t = if types.is_empty() || rng.random_bool(0.1) {
            BASIC[rng.random_range(0..BASIC.len())]
        } else {
            types[rng.random_range(0..types.len())]
        };
        cards.push(find_basic_energy(t));
    }
    let deck = Deck { cards };
    assert!(deck.problems().is_empty(), "{:?}", deck.problems());
    deck
}
