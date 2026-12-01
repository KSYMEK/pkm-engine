//! Helpers shared by the newer rules test files (`use crate::common::*;`).

use pkm_engine::actions::{Action, Side};
use pkm_engine::cards::{CardId, EnergyType};
use pkm_engine::effects::MarkerKind;
use pkm_engine::game::Game;
use pkm_engine::state::{EventKind, InPlay, Marker, Slot, State};
use pkm_engine::testing::{blank_state, energy, in_play, logged, print};

/// Dragapult ex: Stage 2 Dragon ex, Jet Headbutt 70 for [Colorless].
pub fn dragapult() -> CardId {
    print("TWM", "130")
}

/// Latias ex: Basic Psychic ex with an Ability (Skyliner), Eon Blade 200 for [P, P, C].
pub fn latias() -> CardId {
    print("SSP", "76")
}

/// Fezandipiti ex: Basic Darkness ex, Cruel Arrow 100 to 1 chosen Pokémon for [C, C, C].
pub fn fezandipiti() -> CardId {
    print("ASC", "142")
}

/// Mega Kangaskhan ex: Colorless, 300 HP, weak to Fighting.
pub fn kangaskhan() -> CardId {
    print("MEG", "104")
}

/// Basic Fire, 80 HP, weak to Water.
pub fn charmander() -> CardId {
    print("ASC", "20")
}

/// Basic Water, 60 HP.
pub fn froakie() -> CardId {
    print("SCR", "39")
}

pub fn water() -> CardId {
    energy(EnergyType::Water)
}

pub fn with_energy(card: CardId, types: &[EnergyType]) -> InPlay {
    let mut mon = InPlay::new(card, 0);
    mon.energy = types.iter().map(|&t| energy(t)).collect();
    mon
}

/// Turn 3, player 0 attacks with `attacker`; player 1 defends with `defender`. Both decks hold
/// 10 Water, both have 6 Prize cards.
pub fn setup(attacker: InPlay, defender: InPlay) -> State {
    let mut s = blank_state(3, 0);
    s.players[0].active = Some(attacker);
    s.players[1].active = Some(defender);
    for pl in &mut s.players {
        pl.deck = vec![water(); 10];
        pl.prizes = vec![water(); 6];
    }
    s
}

/// Choose one of the deciding player's own Pokémon.
pub fn mine(slot: Slot) -> Action {
    Action::ChooseSlot {
        side: Side::Mine,
        slot,
    }
}

/// Choose one of the opponent's Pokémon.
pub fn theirs(slot: Slot) -> Action {
    Action::ChooseSlot {
        side: Side::Theirs,
        slot,
    }
}

/// Damage events against player `player`'s Pokémon, as (card, value).
pub fn hits(game: &Game, player: u8) -> Vec<(Option<CardId>, i16)> {
    logged(game, EventKind::Damage)
        .into_iter()
        .filter(|d| d.0 == player)
        .map(|d| (d.1, d.2))
        .collect()
}

pub fn sorted(mut cards: Vec<CardId>) -> Vec<CardId> {
    cards.sort();
    cards
}

/// Turn `turn`, player 0 to act; both have an active Charmander and 10 Water in the deck.
pub fn trainer_base(turn: u16) -> State {
    let mut s = blank_state(turn, 0);
    for pl in &mut s.players {
        pl.active = Some(InPlay::new(charmander(), 0));
        pl.deck = vec![water(); 10];
    }
    s
}

/// Turn 3, player 0 to act; both have an active Charmander and 10 Water in the deck.
pub fn ability_base() -> State {
    let mut s = blank_state(3, 0);
    for pl in &mut s.players {
        pl.active = Some(InPlay::new(charmander(), 0));
        pl.deck = vec![water(); 10];
    }
    s
}

/// Both players have an Active, a 10-card deck and 6 prizes.
pub fn observe_base(turn: u16) -> State {
    let mut s = blank_state(turn, 0);
    s.players[0].active = Some(InPlay::new(charmander(), 0));
    s.players[1].active = Some(InPlay::new(froakie(), 0));
    for pl in &mut s.players {
        pl.deck = vec![energy(EnergyType::Water); 10];
        pl.prizes = vec![energy(EnergyType::Water); 6];
    }
    s
}

pub fn can_play(game: &Game, c: CardId) -> bool {
    game.legal_actions().contains(&Action::PlayTrainer(c))
}

/// Card trainer_options of the open decision (ascending) and whether `Done` is offered.
pub fn trainer_options(game: &Game) -> (Vec<CardId>, bool) {
    let mut cards = Vec::new();
    let mut done = false;
    for action in game.legal_actions() {
        match action {
            Action::ChooseCard(c) => cards.push(c),
            Action::Done => done = true,
            other => panic!("unexpected option {other:?}"),
        }
    }
    cards.sort();
    (cards, done)
}

pub fn last_kind(game: &Game) -> EventKind {
    game.state.events.last().unwrap().kind
}

pub fn choose_slot(side: Side, slot: Slot) -> Action {
    Action::ChooseSlot { side, slot }
}

pub fn play_trainer(game: &mut Game, c: CardId) {
    game.step(&Action::PlayTrainer(c)).unwrap();
}

pub fn damage_on(game: &Game, p: usize, slot: Slot) -> u16 {
    game.state.players[p].slot(slot).unwrap().damage
}

/// Eon Blade's marker: can't attack during `turn`.
pub fn cant_attack_marker(turn: u16) -> Marker {
    Marker {
        kind: MarkerKind::CantAttack,
        turn,
    }
}

pub fn attack_theirs(slot: Slot) -> Action {
    choose_slot(Side::Theirs, slot)
}

pub fn use_ability(slot: Slot) -> Action {
    Action::UseAbility { slot, index: 0 }
}

pub fn can_use(game: &Game, slot: Slot) -> bool {
    game.legal_actions().contains(&use_ability(slot))
}

pub fn mine_slot(slot: Slot) -> Action {
    choose_slot(Side::Mine, slot)
}

/// A Pokémon whose stack is `cards` (last = top), with these Energy attached.
pub fn evolved(cards: &[CardId], attached: &[CardId]) -> InPlay {
    let mut mon = in_play(cards[cards.len() - 1], attached);
    mon.cards = cards.to_vec();
    mon
}
