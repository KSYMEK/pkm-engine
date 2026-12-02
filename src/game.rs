//! The public game handle: state plus RNG.

use rand::{RngExt, SeedableRng};
use rand_chacha::ChaCha8Rng;

use crate::actions::Action;
use crate::cards::CardId;
use std::error::Error;
use std::fmt;

use crate::deck::{Deck, InvalidDecks};
use crate::encode;
use crate::observe::{self, Observation};
use crate::rules;
use crate::state::{Decision, GameResult, Pending, PlayerState, State};

#[derive(Debug, PartialEq, Eq)]
pub struct IllegalAction(pub Action);

impl fmt::Display for IllegalAction {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "illegal action: {:?}", self.0)
    }
}

impl Error for IllegalAction {}

#[derive(Clone, Debug)]
pub struct Game {
    pub state: State,
    rng: ChaCha8Rng,
}

impl Game {
    /// Player 0 plays `deck_a`. `InvalidDecks` holds the problems of each deck.
    pub fn new(deck_a: &Deck, deck_b: &Deck, seed: u64) -> Result<Game, InvalidDecks> {
        let problems = [deck_a.problems(), deck_b.problems()];
        if problems.iter().any(|p| !p.is_empty()) {
            return Err(InvalidDecks { problems });
        }
        let mut rng = ChaCha8Rng::seed_from_u64(seed);
        let mut state = State::default();
        let both: Vec<CardId> = deck_a.cards.iter().chain(&deck_b.cards).copied().collect();
        state.absent = rules::absent(&both);
        for (i, deck) in [deck_a, deck_b].into_iter().enumerate() {
            let mut cards = deck.cards.clone();
            rules::shuffle(&mut rng, &mut cards);
            state.players[i] = PlayerState {
                deck: cards,
                ..PlayerState::default()
            };
        }
        let winner = if rng.random_bool(0.5) { 0 } else { 1 };
        state.pending.push(Pending {
            player: winner,
            decision: Decision::ChooseTurnOrder,
        });
        Ok(Game { state, rng })
    }

    pub fn from_state(state: State, seed: u64) -> Game {
        Game {
            state,
            rng: ChaCha8Rng::seed_from_u64(seed),
        }
    }

    pub fn legal_actions(&self) -> Vec<Action> {
        if self.state.is_over() {
            return Vec::new();
        }
        rules::legal_actions(&self.state)
    }

    /// On `Err` the state is unchanged.
    pub fn step(&mut self, action: &Action) -> Result<(), IllegalAction> {
        if !self.legal_actions().contains(action) {
            return Err(IllegalAction(action.clone()));
        }
        self.step_trusted(action);
        Ok(())
    }

    /// `step` without the legality check; the caller guarantees `action` is legal.
    pub(crate) fn step_trusted(&mut self, action: &Action) {
        self.state.actions_this_turn += 1;
        if self.state.actions_this_turn > rules::MAX_ACTIONS_PER_TURN {
            self.state.result = Some(GameResult::Tie);
            self.state.truncated = true;
            return;
        }
        rules::apply(&mut self.state, &mut self.rng, action);
        rules::advance(&mut self.state, &mut self.rng);
    }

    /// `true` at every index of the action space (`encode::ACTION_SPACE`) that is legal now.
    pub fn action_mask(&self) -> Vec<bool> {
        encode::action_mask(&self.state)
    }

    pub fn action_from_index(&self, index: usize) -> Option<Action> {
        encode::decode_action(&self.state, index)
    }

    pub fn decision_player(&self) -> usize {
        self.state.decision_player()
    }

    pub fn is_over(&self) -> bool {
        self.state.is_over()
    }

    pub fn result(&self) -> Option<GameResult> {
        self.state.result
    }

    /// What `player` may see; no hidden information.
    /// Each attack of `player`'s Active with why it can't be used now (`None`: it can).
    pub fn attack_blockers(&self, player: usize) -> Vec<(String, Option<String>)> {
        rules::attack_blockers(&self.state, player)
    }

    pub fn observe(&self, player: usize) -> Observation {
        observe::observe(&self.state, player)
    }
}
