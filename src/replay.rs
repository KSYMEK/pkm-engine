//! Records a game step by step into the replay JSON (format version 1) for the browser viewer.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

use crate::actions::Action;
use crate::cards::{CardId, card};
use crate::deck::Deck;
use crate::effects::{EffectPrompt, Op, PromptKind};
use crate::encode;
use crate::game::Game;
use crate::rules::{deck_search_owner, effect_prompt, program};
use crate::state::{Event, GameResult, InPlay, Rotation, RuleStep, Source, State};

/// How many recent events a player view shows.
const VIEW_EVENTS: usize = 32;

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct MonView {
    pub cards: Vec<CardId>,
    pub energy: Vec<CardId>,
    /// The first (oldest) Pokémon Tool.
    pub tool: Option<CardId>,
    /// The second Pokémon Tool (Rotom ex's Multi Adapter).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tool2: Option<CardId>,
    pub damage: u16,
    pub hp: u16,
    pub conditions: Vec<String>,
    pub ability_used: bool,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct PlayerView {
    pub deck: usize,
    pub prizes: usize,
    /// The face-up Prize cards (public), the most recently turned up first.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub prizes_up: Vec<CardId>,
    pub hand: Vec<CardId>,
    /// Cards in hand (a player view leaves `hand` empty for the opponent).
    #[serde(default)]
    pub hand_count: usize,
    pub discard: Vec<CardId>,
    pub active: Option<MonView>,
    pub bench: Vec<MonView>,
    /// The whole deck, sorted by id so its order stays hidden. A player view fills it only for the
    /// viewer while they search their own deck; otherwise it is left out.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub deck_cards: Option<Vec<CardId>>,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct StadiumView {
    pub card: CardId,
    pub owner: usize,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct EventView {
    /// The `EventKind` variant name.
    pub kind: String,
    pub player: u8,
    pub card: Option<CardId>,
    pub value: i16,
    pub private_to: Option<u8>,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct Step {
    pub turn: u16,
    pub current: usize,
    /// Who decides next; `None` when the game is over.
    pub decider: Option<usize>,
    /// The action that led to this state (`None` for the first step).
    pub action: Option<String>,
    /// Its index in the current encoding.
    pub index: Option<usize>,
    pub actor: Option<usize>,
    /// The open decision (Debug text of `Decision`); `None` in the plain main phase.
    pub pending: Option<String>,
    pub players: [PlayerView; 2],
    pub stadium: Option<StadiumView>,
    /// Events added by the action.
    pub events: Vec<EventView>,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct CardInfo {
    pub name: String,
    pub supertype: String,
    pub subtypes: Vec<String>,
    pub hp: u16,
    pub types: Vec<String>,
    pub image: String,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct ReplayResult {
    pub winner: Option<usize>,
    pub tie: bool,
    pub truncated: bool,
    pub turns: u16,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct Replay {
    pub format: String,
    pub version: u32,
    pub seed: u64,
    pub labels: [String; 2],
    pub result: Option<ReplayResult>,
    pub cards: BTreeMap<CardId, CardInfo>,
    pub steps: Vec<Step>,
}

impl Replay {
    pub fn to_json(&self) -> String {
        serde_json::to_string(self).expect("a replay always serializes")
    }
}

/// `ability_used`: some ability was used on the current `turn`.
fn mon_view(state: &State, mon: &InPlay) -> MonView {
    let turn = state.turn;
    let mut conditions = Vec::new();
    if mon.poisoned {
        conditions.push("Poisoned".to_string());
    }
    if mon.burned {
        conditions.push("Burned".to_string());
    }
    match mon.rotation {
        Some(Rotation::Asleep) => conditions.push("Asleep".to_string()),
        Some(Rotation::Confused) => conditions.push("Confused".to_string()),
        Some(Rotation::Paralyzed { .. }) => conditions.push("Paralyzed".to_string()),
        None => {}
    }
    MonView {
        cards: mon.cards.clone(),
        energy: mon.energy.clone(),
        tool: mon.tools.first().copied(),
        tool2: mon.tools.get(1).copied(),
        damage: mon.damage,
        hp: crate::max_hp(state, mon),
        conditions,
        ability_used: mon.ability_used_turn.contains(&turn),
    }
}

fn side_view(state: &State, i: usize) -> PlayerView {
    let p = &state.players[i];
    PlayerView {
        deck: p.deck.len(),
        prizes: p.prizes.len(),
        prizes_up: p.face_up_prizes().to_vec(),
        hand: p.hand.clone(),
        hand_count: p.hand.len(),
        discard: p.discard.clone(),
        active: p.active.as_ref().map(|m| mon_view(state, m)),
        bench: p.bench.iter().map(|m| mon_view(state, m)).collect(),
        deck_cards: None,
    }
}

fn event_view(e: &Event) -> EventView {
    EventView {
        kind: format!("{:?}", e.kind),
        player: e.player,
        card: e.card,
        value: e.value,
        private_to: e.private_to,
    }
}

fn is_attack_frame(state: &State) -> bool {
    matches!(state.effects.last(), Some(f) if matches!(f.source, Source::Attack { .. }))
}

fn is_move_offer_frame(state: &State) -> bool {
    matches!(state.effects.last(), Some(f) if matches!(f.source, Source::Rule(_, RuleStep::NextOnMove)))
}

/// The open decision picks a face-down Prize card by position (Searching Eyes, Team Rocket's
/// Bother-Bot).
fn is_prize_choice(state: &State) -> bool {
    let Some(f) = state.effects.last() else {
        return false;
    };
    let op = program(&f.source).and_then(|ops| ops.get(f.pc as usize));
    matches!(op, Some(Op::LookOppPrize | Op::TurnOppPrizeUp))
}

/// A readable line for an open effect decision: the card and what it asks for.
fn prompt_text(state: &State, prompt: &EffectPrompt) -> String {
    let name = &card(prompt.source).name;
    let ask = match prompt.kind {
        // An optional attack effect (Metallic Hammer) reuses this kind.
        PromptKind::UseAbility if is_attack_frame(state) => {
            "use the optional effect of this attack?"
        }
        PromptKind::UseAbility => "use its Ability?",
        PromptKind::DiscardFromHand => "discard cards from your hand",
        PromptKind::Search => "search your deck",
        PromptKind::SearchEach => "search your deck for one of each",
        PromptKind::Gust => "choose an opponent's Benched Pokémon",
        PromptKind::SwitchMine => "choose a Benched Pokémon to switch in",
        PromptKind::HeldToHand => "choose a card to put in your hand",
        PromptKind::HeldAttach => "choose a Pokémon to attach to",
        PromptKind::DiscardEnergy => "choose energy to discard",
        PromptKind::LookTop => "choose a card from the top of your deck",
        PromptKind::MoveCounters => "move damage counters",
        PromptKind::AttachFromDiscard => "attach from your discard pile",
        PromptKind::PlaceCounters => "place damage counters",
        PromptKind::DamageTo => "choose a Pokémon to damage",
        PromptKind::ChooseAttack => "choose an attack to use",
        PromptKind::HandToDeckTop => "choose a card to put on top of your deck",
        PromptKind::Heal => "choose a Pokémon to heal",
        PromptKind::MoveEnergy => "move an Energy",
        PromptKind::DiscardBench => "discard a Benched Pokémon",
        PromptKind::AttachFromHand => "attach from your hand",
        PromptKind::SwapPokemon => "switch a Pokémon from your discard pile",
        PromptKind::ChooseMode if is_prize_choice(state) => {
            "choose a face-down Prize card (0 = the first)"
        }
        PromptKind::ChooseMode => "choose an effect",
        PromptKind::ChooseFromOppHand => "choose cards from your opponent's hand",
        PromptKind::OppDiscardsFromHand => "discard cards from your hand",
        PromptKind::LockOppAttack => "choose an attack to lock",
        PromptKind::ChooseNextEffect if is_move_offer_frame(state) => {
            "choose which Ability to use next (Done: none)"
        }
        PromptKind::ChooseNextEffect => "choose which effect resolves next",
        PromptKind::TakePrize => "take a Prize card (Done: a face-down one)",
    };
    if prompt.max > 1 {
        format!("{name}: {ask} ({}/{})", prompt.count, prompt.max)
    } else {
        format!("{name}: {ask}")
    }
}

/// What `viewer` may see: the opponent's hand, prizes and deck order stay hidden, so does the
/// opponent's setup placement in turn 0, and only the viewer's own private events are shown.
pub fn player_view(state: &State, viewer: usize) -> Step {
    let mut players = [side_view(state, 0), side_view(state, 1)];
    if deck_search_owner(state) == Some(viewer) {
        let mut deck = state.players[viewer].deck.clone();
        deck.sort();
        players[viewer].deck_cards = Some(deck);
    }
    let opp = &mut players[1 - viewer];
    opp.hand = Vec::new();
    if state.turn == 0 {
        opp.active = None;
        opp.bench = Vec::new();
    }
    let visible: Vec<EventView> = state
        .events
        .iter()
        .filter(|e| e.private_to.is_none_or(|p| p as usize == viewer))
        .map(event_view)
        .collect();
    let events = visible[visible.len().saturating_sub(VIEW_EVENTS)..].to_vec();
    let over = state.is_over();
    let my_decision = state.decision_player() == viewer;
    let pending = match state.pending.last() {
        Some(p) if !over && my_decision => Some(match effect_prompt(state) {
            Some(prompt) => prompt_text(state, &prompt),
            None => format!("{:?}", p.decision),
        }),
        _ => None,
    };
    Step {
        turn: state.turn,
        current: state.current,
        decider: if over {
            None
        } else {
            Some(state.decision_player())
        },
        action: None,
        index: None,
        actor: None,
        pending,
        players,
        stadium: state
            .stadium
            .map(|(c, owner)| StadiumView { card: c, owner }),
        events,
    }
}

/// The step for `state`; `last` = (actor, action, index) that led here, `new_events` = events
/// added since the previous step.
fn make_step(state: &State, last: Option<(usize, &Action, usize)>, new_events: usize) -> Step {
    let skip = state.events.len().saturating_sub(new_events);
    let events = state.events[skip..].iter().map(event_view).collect();
    let over = state.is_over();
    let pending = match state.pending.last() {
        Some(p) if !over => Some(format!("{:?}", p.decision)),
        _ => None,
    };
    Step {
        turn: state.turn,
        current: state.current,
        decider: if over {
            None
        } else {
            Some(state.decision_player())
        },
        action: last.map(|(_, a, _)| encode::action_text(a)),
        index: last.map(|(_, _, i)| i),
        actor: last.map(|(actor, _, _)| actor),
        pending,
        players: [side_view(state, 0), side_view(state, 1)],
        stadium: state
            .stadium
            .map(|(c, owner)| StadiumView { card: c, owner }),
        events,
    }
}

fn card_info(id: CardId) -> CardInfo {
    let c = card(id);
    CardInfo {
        name: c.name.clone(),
        supertype: format!("{:?}", c.supertype),
        subtypes: c.subtypes.clone(),
        hp: c.hp,
        types: c.types.iter().map(|t| format!("{t:?}")).collect(),
        image: c.image.clone(),
    }
}

#[derive(Clone)]
pub struct Recorder {
    replay: Replay,
    last_event_count: u32,
}

impl Recorder {
    /// Call on the fresh game; records `steps[0]`.
    pub fn new(game: &Game, seed: u64, labels: [String; 2], decks: [&Deck; 2]) -> Recorder {
        let mut cards = BTreeMap::new();
        for deck in decks {
            for &id in &deck.cards {
                cards.insert(id, card_info(id));
            }
        }
        let first = make_step(&game.state, None, game.state.event_count as usize);
        Recorder {
            replay: Replay {
                format: "pkm-engine-replay".to_string(),
                version: 1,
                seed,
                labels,
                result: None,
                cards,
                steps: vec![first],
            },
            last_event_count: game.state.event_count,
        }
    }

    /// Call AFTER `game.step`. `index` = `encode::encode_action(&state_before, action)`,
    /// computed before stepping. The action text is `encode::action_text(action)`, which
    /// needs no state, so the caller does not pass a name.
    pub fn record(&mut self, game_after: &Game, actor: usize, action: &Action, index: usize) {
        let state = &game_after.state;
        let new_events = (state.event_count - self.last_event_count) as usize;
        self.last_event_count = state.event_count;
        let step = make_step(state, Some((actor, action, index)), new_events);
        self.replay.steps.push(step);
    }

    /// The card info map (both decks) as JSON, same shape as the replay `cards`.
    pub fn cards_json(&self) -> String {
        serde_json::to_string(&self.replay.cards).expect("cards always serialize")
    }

    /// The replay so far, without consuming the recorder.
    pub fn snapshot(&self, game: &Game) -> Replay {
        self.clone().finish(game)
    }

    pub fn finish(mut self, game: &Game) -> Replay {
        let state = &game.state;
        self.replay.result = state.result.map(|r| ReplayResult {
            winner: match r {
                GameResult::Win(p) => Some(p),
                GameResult::Tie => None,
            },
            tie: r == GameResult::Tie,
            truncated: state.truncated,
            turns: state.turn,
        });
        self.replay
    }
}
