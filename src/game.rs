//! The public game handle: state plus RNG.

use rand::{RngExt, SeedableRng};
use rand_chacha::ChaCha8Rng;

use crate::actions::Action;
use crate::cards::{CardId, card};
use std::error::Error;
use std::fmt;
use std::mem;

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

    /// Replay: replaces `player`'s hand, prizes and deck (`deck_top_first`: first = next draw).
    /// The three zones together must hold exactly the cards they hold now; sizes may change.
    /// The face-up Prize cards are public and stay: `prizes` must end with them, in their order
    /// (`prizes_up` is kept). On `Err` the state is unchanged. `known_top` is clamped to the new
    /// deck length.
    pub fn set_hidden(
        &mut self,
        player: usize,
        hand: &[CardId],
        prizes: &[CardId],
        deck_top_first: &[CardId],
    ) -> Result<(), String> {
        if player > 1 {
            return Err("player must be 0 or 1".to_string());
        }
        if self.state.is_over() {
            return Err("the game is over".to_string());
        }
        let p = &self.state.players[player];
        let mut now: Vec<CardId> = [&p.hand, &p.prizes, &p.deck]
            .into_iter()
            .flatten()
            .copied()
            .collect();
        let mut new: Vec<CardId> = [hand, prizes, deck_top_first]
            .into_iter()
            .flatten()
            .copied()
            .collect();
        now.sort();
        new.sort();
        if now != new {
            let missing = multiset_minus(&now, &new);
            let extra = multiset_minus(&new, &now);
            return Err(format!(
                "cards differ from hand+prizes+deck: missing {missing:?}, extra {extra:?}"
            ));
        }
        let up = p.face_up_prizes();
        if !prizes.ends_with(up) {
            return Err(format!(
                "the face-up Prize cards must stay the last Prize cards: {:?}",
                up.iter().map(|&c| &card(c).name).collect::<Vec<_>>()
            ));
        }
        let p = &mut self.state.players[player];
        p.hand = hand.to_vec();
        p.prizes = prizes.to_vec();
        p.deck = deck_top_first.iter().rev().copied().collect();
        p.known_top = p.known_top.min(p.deck.len().min(u8::MAX as usize) as u8);
        Ok(())
    }

    /// Replay: the next coin flips give these results (true = heads), before any seeded flip.
    pub fn force_coins(&mut self, results: &[bool]) {
        self.state.forced_coins.extend(results);
    }

    /// Replay: the next random picks from a hand or from face-down Prize cards take these cards
    /// (a card not there falls back to the seeded pick).
    pub fn force_random_cards(&mut self, cards: &[CardId]) {
        self.state.forced_picks.extend(cards);
    }

    /// Replay: the player who won the opening toss and chooses to go first or second. Only right
    /// after `Game::new`, while the turn order is still to be chosen.
    pub fn set_toss_winner(&mut self, player: usize) -> Result<(), String> {
        if player > 1 {
            return Err("player must be 0 or 1".to_string());
        }
        match self.state.pending.last_mut() {
            Some(p) if p.decision == Decision::ChooseTurnOrder => {
                p.player = player;
                Ok(())
            }
            _ => Err("the turn order is already chosen".to_string()),
        }
    }

    /// Replay: how many mulligans `player` took, set before the deal (while the turn order is
    /// still to be chosen). To impose a recorded opening: `set_hidden(p, &[], &[], deck)` with the
    /// recorded 7-card opening hand on top (top first), then `set_mulligans`, then answer the turn
    /// order. The deal draws that hand (it has a Basic, so no mulligan happens) and the
    /// `MulliganDraw` bonus comes from the preset counts. Prizes may be imposed with `set_hidden`
    /// at any later setup decision; setup only tops them up to 6.
    pub fn set_mulligans(&mut self, player: usize, n: u8) -> Result<(), String> {
        if player > 1 {
            return Err("player must be 0 or 1".to_string());
        }
        match self.state.pending.last() {
            Some(p) if p.decision == Decision::ChooseTurnOrder => {
                self.state.players[player].mulligans = n;
                Ok(())
            }
            _ => Err("the cards are already dealt".to_string()),
        }
    }

    /// Search: deals again, from `seed`, what `player` cannot see. The opponent's hand, deck and
    /// face-down Prize cards are shuffled together, and so are `player`'s deck and face-down Prize
    /// cards; every zone keeps its size. Kept where they are: `player`'s hand, the top of their
    /// deck they know (`known_top`), both players' face-up Prize cards, and what their open
    /// decision shows (their deck in a search, the top cards they look at, the opponent's revealed
    /// hand), so that decision keeps its legal actions.
    /// The opponent's face-down card (`rules::face_down`: the Pokémon Tyme names, known only by
    /// its name) may change places with a card of that name among their hidden cards (never a
    /// face-up Prize card).
    /// The game's RNG is seeded again too: the coin flips and shuffles to come are not the real
    /// ones. Not in turn 0, whose setup is face down. On `Err` the state is unchanged.
    pub fn determinize(&mut self, player: usize, seed: u64) -> Result<(), String> {
        if player > 1 {
            return Err("player must be 0 or 1".to_string());
        }
        if self.state.is_over() {
            return Err("the game is over".to_string());
        }
        if self.state.turn == 0 {
            return Err("the setup (turn 0) is face down".to_string());
        }
        let deciding = self.state.decision_player() == player;
        let (top, opp_hand) = if deciding {
            rules::shown_hidden(&self.state)
        } else {
            (0, false)
        };
        let search = deciding && rules::deck_search_owner(&self.state) == Some(player);
        // A face-down card of the opponent (Tyme): `player` knows only its name.
        let face_down = rules::face_down(&self.state).filter(|&(owner, _)| owner != player);
        let mut rng = ChaCha8Rng::seed_from_u64(seed);
        let [a, b] = &mut self.state.players;
        let (me, opp) = if player == 0 { (a, b) } else { (b, a) };
        // The deck top `player` knows or looks at stays; in a search they see the whole deck, so
        // only its order changes.
        let known = (me.known_top as usize).max(top).min(me.deck.len());
        let known_top = me.deck.split_off(me.deck.len() - known);
        // Face-up Prize cards are public: only the face-down ones are dealt again.
        let my_up = me.prizes.split_off(me.face_down_prizes());
        let opp_up = opp.prizes.split_off(opp.face_down_prizes());
        if search {
            redeal(&mut rng, &mut [&mut me.deck]);
        } else {
            redeal(&mut rng, &mut [&mut me.deck, &mut me.prizes]);
        }
        me.deck.extend(known_top);
        if opp_hand {
            redeal(&mut rng, &mut [&mut opp.deck, &mut opp.prizes]);
        } else {
            redeal(
                &mut rng,
                &mut [&mut opp.hand, &mut opp.deck, &mut opp.prizes],
            );
        }
        // It may be any of the same-name cards the opponent hides, itself included. Their face-up
        // Prize cards are still split off here, so they never swap.
        if let Some((_, c)) = face_down {
            let name = &card(c).name;
            let mut same: Vec<&mut CardId> = (opp.hand.iter_mut())
                .chain(opp.deck.iter_mut())
                .chain(opp.prizes.iter_mut())
                .filter(|x| card(**x).name == *name)
                .collect();
            let k = rng.random_range(0..=same.len());
            if k < same.len() {
                let frame = self
                    .state
                    .effects
                    .last_mut()
                    .expect("a face-down card's frame");
                mem::swap(&mut frame.held[0], same[k]);
            }
        }
        me.prizes.extend(my_up);
        opp.prizes.extend(opp_up);
        self.rng = rng;
        self.state.forced_coins.clear();
        self.state.forced_picks.clear();
        Ok(())
    }

    /// Replay: `(hand, prizes, deck top first)` of `player`, to compare with a record.
    pub fn hidden(&self, player: usize) -> (Vec<CardId>, Vec<CardId>, Vec<CardId>) {
        let p = &self.state.players[player];
        (
            p.hand.clone(),
            p.prizes.clone(),
            p.deck.iter().rev().copied().collect(),
        )
    }
}

/// Shuffles the cards of `zones` together and deals them back; each zone keeps its size.
fn redeal(rng: &mut ChaCha8Rng, zones: &mut [&mut Vec<CardId>]) {
    let mut pool: Vec<CardId> = zones.iter().flat_map(|z| z.iter().copied()).collect();
    rules::shuffle(rng, &mut pool);
    for zone in zones.iter_mut() {
        let n = zone.len();
        zone.clear();
        zone.extend(pool.drain(..n));
    }
}

/// Names of the cards in sorted `a` that sorted `b` lacks (multiset difference).
fn multiset_minus(a: &[CardId], b: &[CardId]) -> Vec<String> {
    let mut rest = b.to_vec();
    let mut out = Vec::new();
    for c in a {
        match rest.iter().position(|x| x == c) {
            Some(i) => {
                rest.remove(i);
            }
            None => out.push(card(*c).name.clone()),
        }
    }
    out
}
