//! Fixed action space (docs/interface.md, "Action space"): every legal `Action` has one index
//! in 0..ACTION_SPACE.

use crate::actions::{Action, MAX_NUMBER, Side};
use crate::cards::{CardId, card};
use crate::effects::PromptKind;
use crate::observe::{MAX_CHOICES, MAX_HAND, SLOTS, choice_cards, choices_from, sorted_hand};
use crate::rules::{self, MAX_BENCH_SLOTS, attack_list, effect_prompt};
use crate::state::{Slot, State};

pub const ENCODING_VERSION: u32 = 6;
pub const ACTION_SPACE: usize = 1951;
pub const GO_FIRST: usize = 0;
pub const GO_SECOND: usize = 1;
pub const DONE: usize = 2;
pub const END_TURN: usize = 3;
pub const YES: usize = 4;
/// The Stadium in play has an action (Academy at Night).
pub const USE_STADIUM: usize = 5;
pub const CHOOSE_NUMBER: usize = 6;
/// + side · SLOTS + slot (side 0 = the decider's, 1 = the opponent's).
pub const CHOOSE_SLOT: usize = 67;
pub const RETREAT: usize = 85;
/// + attack index (the Active's, or the discarded card's in a `ChooseAttack` decision).
pub const ATTACK: usize = 93;
/// + bench · 4 + attack: the Active uses a Benched Pokémon's attack (Memory Helix).
pub const ATTACK_WITH: usize = 97;
/// + slot · 2 + ability index.
pub const USE_ABILITY: usize = 129;
pub const PLAY_BASIC: usize = 147;
pub const PLAY_TRAINER: usize = 207;
pub const ATTACH_ENERGY: usize = 267;
/// + pos · 9 + slot: attach the Pokémon Tool at `hand[pos]` to a Pokémon.
pub const ATTACH_TOOL: usize = 807;
pub const EVOLVE: usize = 1347;
pub const CHOOSE_CARD: usize = 1887;

const MAX_ATTACKS: usize = 4;
const MAX_ABILITIES: usize = 2;
const BENCH_SLOTS: usize = SLOTS - 1;
// The observation and the action space have as many Bench slots as a Bench can ever hold.
const _: () = assert!(MAX_BENCH_SLOTS == BENCH_SLOTS);

// Every range starts where the previous one ends, and the last ends exactly at ACTION_SPACE.
const _: () = assert!(
    CHOOSE_SLOT == CHOOSE_NUMBER + MAX_NUMBER as usize + 1
        && RETREAT == CHOOSE_SLOT + 2 * SLOTS
        && ATTACK == RETREAT + BENCH_SLOTS
        && ATTACK_WITH == ATTACK + MAX_ATTACKS
        && USE_ABILITY == ATTACK_WITH + BENCH_SLOTS * MAX_ATTACKS
        && PLAY_BASIC == USE_ABILITY + SLOTS * MAX_ABILITIES
        && PLAY_TRAINER == PLAY_BASIC + MAX_HAND
        && ATTACH_ENERGY == PLAY_TRAINER + MAX_HAND
        && ATTACH_TOOL == ATTACH_ENERGY + MAX_HAND * SLOTS
        && EVOLVE == ATTACH_TOOL + MAX_HAND * SLOTS
        && CHOOSE_CARD == EVOLVE + MAX_HAND * SLOTS
        && ACTION_SPACE == CHOOSE_CARD + MAX_CHOICES
);

fn slot_index(slot: Slot) -> usize {
    match slot {
        Slot::Active => 0,
        Slot::Bench(i) => {
            assert!((i as usize) < BENCH_SLOTS, "Bench({i}) is outside 0..8");
            i as usize + 1
        }
    }
}

fn side_index(side: Side) -> usize {
    match side {
        Side::Mine => 0,
        Side::Theirs => 1,
    }
}

/// First position of `card` in the sorted hand.
fn hand_position(hand: &[CardId], card: CardId) -> usize {
    match hand.iter().position(|&c| c == card) {
        Some(pos) => pos,
        None => panic!("card {card} is not in the deciding player's hand"),
    }
}

/// Index of `action`, given the deciding player's sorted hand and the sorted choice list.
fn code_of(action: &Action, hand: &[CardId], choices: &[CardId]) -> usize {
    match action {
        Action::GoFirst => GO_FIRST,
        Action::GoSecond => GO_SECOND,
        Action::Done => DONE,
        Action::EndTurn => END_TURN,
        Action::Yes => YES,
        Action::UseStadium => USE_STADIUM,
        Action::ChooseNumber(n) => {
            assert!(*n <= MAX_NUMBER, "ChooseNumber({n}) is outside 0..=60");
            CHOOSE_NUMBER + *n as usize
        }
        Action::ChooseSlot { side, slot } => {
            CHOOSE_SLOT + side_index(*side) * SLOTS + slot_index(*slot)
        }
        Action::Retreat { to } => {
            assert!(
                (*to as usize) < BENCH_SLOTS,
                "Retreat to {to} is outside 0..8"
            );
            RETREAT + *to as usize
        }
        Action::Attack(i) => {
            assert!((*i as usize) < MAX_ATTACKS, "Attack({i}) is outside 0..4");
            ATTACK + *i as usize
        }
        Action::AttackWith { bench, index } => {
            assert!(
                (*bench as usize) < BENCH_SLOTS,
                "AttackWith bench {bench} is outside 0..8"
            );
            assert!(
                (*index as usize) < MAX_ATTACKS,
                "AttackWith attack {index} is outside 0..4"
            );
            ATTACK_WITH + *bench as usize * MAX_ATTACKS + *index as usize
        }
        Action::UseAbility { slot, index } => {
            assert!(
                (*index as usize) < MAX_ABILITIES,
                "Ability {index} is outside 0..2"
            );
            USE_ABILITY + slot_index(*slot) * MAX_ABILITIES + *index as usize
        }
        Action::PlayBasic(c) => PLAY_BASIC + hand_position(hand, *c),
        Action::PlayTrainer(c) => PLAY_TRAINER + hand_position(hand, *c),
        Action::AttachEnergy { card, target } => {
            ATTACH_ENERGY + hand_position(hand, *card) * SLOTS + slot_index(*target)
        }
        Action::AttachTool { card, target } => {
            ATTACH_TOOL + hand_position(hand, *card) * SLOTS + slot_index(*target)
        }
        Action::Evolve { card, target } => {
            EVOLVE + hand_position(hand, *card) * SLOTS + slot_index(*target)
        }
        Action::ChooseCard(c) => match choices.iter().position(|x| x == c) {
            Some(pos) => CHOOSE_CARD + pos,
            None => panic!("card {c} is not among the current choices"),
        },
    }
}

/// Index of `action` in the action space. Panics if the action does not fit the layout.
pub fn encode_action(state: &State, action: &Action) -> usize {
    let hand = sorted_hand(state, state.decision_player());
    let choices = match action {
        Action::ChooseCard(_) => choice_cards(state),
        _ => Vec::new(),
    };
    code_of(action, &hand, &choices)
}

/// The legal actions of a decision and their indices, in the same order.
#[derive(Clone, Debug, Default)]
pub struct Codes {
    pub actions: Vec<Action>,
    pub codes: Vec<usize>,
}

/// Legal actions with their indices; calls `legal_actions` once. Empty when the game is over.
pub fn codes(state: &State) -> Codes {
    if state.is_over() {
        return Codes::default();
    }
    let actions = rules::legal_actions(state);
    let hand = sorted_hand(state, state.decision_player());
    let choices = choices_from(&actions);
    let codes = actions
        .iter()
        .map(|a| code_of(a, &hand, &choices))
        .collect();
    Codes { actions, codes }
}

/// `true` at every index in `codes`.
pub fn mask_from(codes: &Codes) -> Vec<bool> {
    let mut mask = vec![false; ACTION_SPACE];
    for &code in &codes.codes {
        mask[code] = true;
    }
    mask
}

/// The legal action with this code, or `None`.
pub fn decode_action(state: &State, index: usize) -> Option<Action> {
    let c = codes(state);
    let pos = c.codes.iter().position(|&code| code == index)?;
    Some(c.actions[pos].clone())
}

/// `true` at every index that is a legal action.
pub fn action_mask(state: &State) -> Vec<bool> {
    mask_from(&codes(state))
}

fn slot_name(slot: Slot) -> String {
    match slot {
        Slot::Active => "Active".to_string(),
        Slot::Bench(i) => format!("Bench{}", i + 1),
    }
}

/// Readable text of an action, e.g. "PlayBasic(Charmander)". Bench slots are 1-based (Bench1..Bench8), like the viewer board.
pub fn action_text(action: &Action) -> String {
    let name = |c| card(c).name.clone();
    match action {
        Action::GoFirst => "GoFirst".to_string(),
        Action::GoSecond => "GoSecond".to_string(),
        Action::Done => "Done".to_string(),
        Action::EndTurn => "EndTurn".to_string(),
        Action::Yes => "Yes".to_string(),
        Action::ChooseNumber(n) => format!("ChooseNumber({n})"),
        Action::ChooseSlot { side, slot } => format!("ChooseSlot({side:?}, {})", slot_name(*slot)),
        Action::Retreat { to } => format!("Retreat(Bench{})", to + 1),
        Action::Attack(i) => format!("Attack({i})"),
        Action::AttackWith { bench, index } => format!("AttackWith(Bench{}, {index})", bench + 1),
        Action::UseAbility { slot, index } => format!("UseAbility({}, {index})", slot_name(*slot)),
        Action::PlayBasic(c) => format!("PlayBasic({})", name(*c)),
        Action::PlayTrainer(c) => format!("PlayTrainer({})", name(*c)),
        Action::AttachEnergy { card, target } => {
            format!("AttachEnergy({}, {})", name(*card), slot_name(*target))
        }
        Action::AttachTool { card, target } => {
            format!("AttachTool({}, {})", name(*card), slot_name(*target))
        }
        Action::Evolve { card, target } => {
            format!("Evolve({}, {})", name(*card), slot_name(*target))
        }
        Action::ChooseCard(c) => format!("ChooseCard({})", name(*c)),
        other => format!("{other:?}"),
    }
}

/// Human-facing label of an action: attacks and abilities use their real names.
fn label(state: &State, action: &Action) -> String {
    let mon = |slot| state.players[state.decision_player()].slot(slot);
    match action {
        Action::Attack(i) => {
            // In a `ChooseAttack` decision the attacks are the discarded card's; in a
            // `LockOppAttack` decision they are the opponent's Active's.
            let copied = match effect_prompt(state) {
                Some(p) if p.kind == PromptKind::ChooseAttack => {
                    state.effects.last().and_then(|f| f.discarded)
                }
                _ => None,
            };
            let locked = match effect_prompt(state) {
                Some(p) if p.kind == PromptKind::LockOppAttack => state.players
                    [1 - state.decision_player()]
                .active
                .as_ref()
                .map(|m| m.top()),
                _ => None,
            };
            let from = match (copied, locked) {
                (Some(c), _) => Some(card(c)),
                (None, Some(d)) => Some(d),
                (None, None) => mon(Slot::Active).map(|m| m.top()),
            };
            // The Active's own list may hold attacks of its previous Evolutions (Relicanth).
            let own = match (copied, locked, mon(Slot::Active)) {
                (None, None, Some(m)) if effect_prompt(state).is_none() => {
                    attack_list(state, state.decision_player(), m)
                        .get(*i as usize)
                        .copied()
                }
                _ => None,
            };
            match own {
                Some((c, j)) => format!("Attack: {}", card(c).attacks[j as usize].name),
                None => match from.and_then(|d| d.attacks.get(*i as usize)) {
                    Some(a) => format!("Attack: {}", a.name),
                    None => action_text(action),
                },
            }
        }
        Action::AttackWith { bench, index } => {
            let attack =
                mon(Slot::Bench(*bench)).and_then(|m| m.top().attacks.get(*index as usize));
            match attack {
                Some(a) => format!("Attack: {} (Bench{})", a.name, bench + 1),
                None => action_text(action),
            }
        }
        Action::UseAbility { slot, index } => {
            let ability = mon(*slot).and_then(|m| m.top().abilities.get(*index as usize));
            match ability {
                Some(a) => format!("Ability: {} ({})", a.name, slot_name(*slot)),
                None => action_text(action),
            }
        }
        other => action_text(other),
    }
}

/// Readable name of a legal action (see `label`); `None` if illegal.
pub fn action_name(state: &State, index: usize) -> Option<String> {
    Some(label(state, &decode_action(state, index)?))
}

/// Every legal action as (index, label), in the engine's order.
pub fn legal_action_names(state: &State) -> Vec<(usize, String)> {
    let c = codes(state);
    let labels = c.actions.iter().map(|a| label(state, a));
    c.codes.iter().copied().zip(labels).collect()
}
