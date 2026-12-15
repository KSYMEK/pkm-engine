//! Effect interpreter. Runs the program of the top `EffectFrame` one op at a time.
//! An op that needs a choice pushes `Decision::Effect` and pauses; its options are always
//! recomputed from the frame and the op at `pc`, so the state holds no closures or candidate lists.
//!
//! This file has the frame machine, one dispatcher arm per family in `options`, `execute`, `apply`
//! and `effect_prompt`, and the ops that steer the program (`Require`, `StopUnless`, `ChooseMode`,
//! `MayFor`, `EndTurn`, `WinGame`). The ops live in one file per family:
//! - `conditions.rs`: `holds`, `count` and `counted`, the questions a program asks the board.
//! - `targets.rs`: the helpers that pick and filter target Pokémon.
//! - `deck.rs`: searching and looking at the deck, putting cards on it, milling, and Prize cards
//!   (turning them face up, looking at them, swapping them with the deck or a hand card).
//! - `hand.rs`: drawing, discarding from either hand, and random cards of the opponent's hand.
//! - `attach.rs`: attaching, moving, discarding and returning Energy.
//! - `attack_damage.rs`: attack damage, bonuses, coin flips, damage to chosen Pokémon, copying attacks
//!   and using another card's effect as an attack's.
//! - `counters.rs`: putting and moving damage counters, healing.
//! - `board.rs`: switching, Special Conditions, markers, leaving play, Tools and the Stadium.
//! - `evolve.rs`: evolving from the deck and Rare Candy.

use std::mem;

use rand_chacha::ChaCha8Rng;

use super::attack::{end_attack, log_attack};
use super::checkup::flip_coin;
use super::damage::{attack_name, deal_attack_damage, deal_own_damage, shielded};
use super::energy;
use super::knockout::{
    apply_next_reaction, apply_take_prize, next_reactions, prize_options, resolve_knockouts,
};
use super::marker;
use super::passive;
use super::setup::{draw, remove_from_hand};
use super::turn::{
    clear_move_offers, end_conditions_on_stage_change, evolve, evolves_onto, move_offers,
    put_on_bench, stadium_to_discard, swap_active, take_move_offer,
};
use super::{PRIZE_COUNT, bench, shuffle};
use crate::actions::{Action, Side};
use crate::cards::{CardId, EnergyType, Stage, Supertype, basics_of, card, find_by_name, provides};
use crate::effects::{
    EffectPrompt, Filter, MarkerKind, Op, Passive, PromptKind, Target, Trigger, Who, Zone,
    ability_effect, attack_effect_at, choice_kind, effect, rule_effect,
};
use crate::state::{
    CoinStart, Decision, EffectFrame, EventKind, GameResult, InPlay, Pending, RuleStep, Slot,
    Source, Special, State, TurnStep, private_event, public_event, push_event,
};

mod attach;
mod attack_damage;
mod board;
mod conditions;
mod counters;
mod deck;
mod evolve;
mod hand;
mod targets;

pub(super) use board::discard_in_play;
use conditions::{count, counted, evolved_fits, holds};
pub(super) use targets::counters_blocked_by;
use targets::{
    blocked, counters_blocked, energy_owner, heal_slots, move_source, reachable,
    reachable_counters, slot_actions, target_slots,
};

/// The card text whose program `source` runs.
fn text(source: &Source) -> Option<&'static str> {
    let t = match *source {
        Source::Trainer(c) => {
            let rules = &card(c).rules;
            rules
                .iter()
                .find(|r| effect(r).is_some())
                .or(rules.first())?
        }
        Source::Attack { card: c, index } => &card(c).attacks.get(index as usize)?.text,
        Source::Ability { card: c, index, .. } => &card(c).abilities.get(index as usize)?.text,
        Source::Retaliate(..) | Source::Rule(..) => return None,
    };
    Some(t.as_str())
}

/// The program of the queued `Retaliate` reaction.
static RETALIATE: [Op; 1] = [Op::Retaliate];

/// The program of a `Source::Rule` frame that orders effects waiting at the same time.
static CHOOSE_NEXT: [Op; 1] = [Op::ChooseNextEffect];

/// The program of a `RuleStep::TakePrize` frame.
static TAKE_PRIZE: [Op; 1] = [Op::TakePrize];

/// The program of an attack without text: just its printed damage.
static VANILLA_ATTACK: [Op; 1] = [Op::AttackDamage];

/// The program `source` runs; `None` if its text has no program. A table lookup: this runs for
/// every op, so it never hashes the text.
pub(crate) fn program(source: &Source) -> Option<&'static [Op]> {
    match source {
        Source::Retaliate(..) => return Some(&RETALIATE),
        Source::Rule(_, RuleStep::TakePrize) => return Some(&TAKE_PRIZE),
        Source::Rule(..) => return Some(&CHOOSE_NEXT),
        _ => {}
    }
    match *source {
        Source::Trainer(c) => rule_effect(c),
        Source::Attack { card: c, index } => {
            if card(c).attacks.get(index as usize)?.text.is_empty() {
                return Some(&VANILLA_ATTACK);
            }
            attack_effect_at(c, index)
        }
        Source::Ability { card: c, index, .. } => ability_effect(c, index),
        Source::Retaliate(..) | Source::Rule(..) => None,
    }
    .map(|e| e.ops.as_slice())
}

/// When the Ability `index` of `card` triggers; `None` if its text has no program.
pub(crate) fn ability_trigger(card_id: CardId, index: u8) -> Option<Trigger> {
    ability_effect(card_id, index).map(|e| e.trigger)
}

/// When the trainer card's text triggers; `None` if it has no program.
pub(crate) fn trainer_trigger(c: CardId) -> Option<Trigger> {
    rule_effect(c).map(|e| e.trigger)
}

fn ops(source: &Source) -> &'static [Op] {
    program(source).expect("a started effect has a program")
}

/// Cards found by an effect whose text says "reveal" are shown to both players.
fn reveals(source: &Source) -> bool {
    text(source).is_some_and(|t| t.contains("reveal"))
}

fn frame(state: &mut State) -> &mut EffectFrame {
    state.effects.last_mut().expect("an effect is running")
}

/// The running frame, read-only.
fn top(state: &State) -> &EffectFrame {
    state.effects.last().expect("an effect is running")
}

/// The op the top frame is at.
fn current_op(state: &State) -> Op {
    let f = state.effects.last().expect("an effect is running");
    ops(&f.source)[f.pc as usize]
}

/// Players an op applies to, the owner first.
fn players(who: Who, owner: usize) -> impl Iterator<Item = usize> {
    let (both, n) = match who {
        Who::Me => ([owner, owner], 1),
        Who::Opp => ([1 - owner, owner], 1),
        Who::Both => ([owner, 1 - owner], 2),
    };
    both.into_iter().take(n)
}

pub(super) fn fits(filter: Filter, c: CardId) -> bool {
    let d = card(c);
    let pokemon = d.supertype == Supertype::Pokemon;
    match filter {
        Filter::AbilityNamed(name) => pokemon && d.abilities.iter().any(|a| a.name == name),
        Filter::AnyOf(list) => list.iter().any(|&f| fits(f, c)),
        Filter::AllOf(list) => list.iter().all(|&f| fits(f, c)),
        Filter::Pokemon => pokemon,
        Filter::BasicPokemon => d.is_basic_pokemon(),
        Filter::BasicPokemonMaxHp(hp) => d.is_basic_pokemon() && d.hp <= hp,
        Filter::BasicPokemonOfType(t) => d.is_basic_pokemon() && d.types.contains(&t),
        // In regulation H and later, only Pokémon ex have a Rule Box.
        Filter::PokemonNoRuleBox => pokemon && !d.has_subtype("ex"),
        Filter::Stage1 => d.stage() == Some(Stage::Stage1),
        Filter::Stage2 => d.stage() == Some(Stage::Stage2),
        Filter::Evolution => matches!(d.stage(), Some(Stage::Stage1 | Stage::Stage2)),
        Filter::BasicEnergy => d.is_basic_energy(),
        Filter::PokemonOrBasicEnergy => pokemon || d.is_basic_energy(),
        Filter::PokemonNoRuleBoxOrBasicEnergy => {
            fits(Filter::PokemonNoRuleBox, c) || d.is_basic_energy()
        }
        Filter::Supporter => d.has_subtype("Supporter"),
        Filter::Trainer => d.supertype == Supertype::Trainer,
        Filter::Any => true,
        Filter::Item => d.has_subtype("Item"),
        Filter::Tool => d.has_subtype("Pokémon Tool"),
        Filter::Stadium => d.has_subtype("Stadium"),
        Filter::BasicEnergyOfType(t) => d.is_basic_energy() && provides(c).contains(&t),
        Filter::Energy => d.supertype == Supertype::Energy,
        Filter::SpecialEnergy => d.supertype == Supertype::Energy && !d.is_basic_energy(),
        Filter::PokemonEx => pokemon && d.has_subtype("ex"),
        Filter::EnergyOfType(t) => d.supertype == Supertype::Energy && provides(c).contains(&t),
        Filter::EvolutionOfType(t) => {
            matches!(d.stage(), Some(Stage::Stage1 | Stage::Stage2)) && d.types.contains(&t)
        }
        Filter::MegaExOfType(t) => {
            pokemon && d.has_subtype("MEGA") && d.has_subtype("ex") && d.types.contains(&t)
        }
        Filter::EnergyOfEither(a, b) => {
            d.supertype == Supertype::Energy
                && (provides(c).contains(&a) || provides(c).contains(&b))
        }
        Filter::BasicPokemonEx => d.is_basic_pokemon() && d.has_subtype("ex"),
        Filter::PokemonWithAbility => pokemon && !d.abilities.is_empty(),
        Filter::PokemonOfType(t) => pokemon && d.types.contains(&t),
        Filter::NamePrefix(p) => d.name.starts_with(p),
        Filter::ToolOrSpecialEnergy => {
            d.has_subtype("Pokémon Tool")
                || (d.supertype == Supertype::Energy && !d.is_basic_energy())
        }
        Filter::PokemonMaxHp(hp) => pokemon && d.hp <= hp,
        Filter::HasSubtype(s) => d.has_subtype(s),
        Filter::PokemonNoAbility => pokemon && d.abilities.is_empty(),
        Filter::NameContains(s) => d.name.contains(s),
        Filter::NotSubtype(s) => !d.has_subtype(s),
        // Only a Pokémon in play has Energy attached: see `passive::fits_mon`.
        Filter::WithSpecialEnergy => false,
        Filter::ResistanceTo(t) => {
            pokemon && d.resistance.as_ref().is_some_and(|r| r.energy_type == t)
        }
        Filter::HasAttack(name) => pokemon && d.attacks.iter().any(|a| a.name == name),
        // Needs the board: `deck::options` answers it.
        Filter::OfThisEnergyTypes => false,
    }
}

/// The one path for a Tool leaving play on its own: the Tool `tool` of the Pokémon at (`player`,
/// `slot`) goes to its owner's discard pile, with a Discard event. Not attached there: nothing
/// happens.
pub(crate) fn discard_tool(state: &mut State, player: usize, slot: Slot, tool: CardId) {
    let Some(mon) = state.players[player].slot_mut(slot) else {
        return;
    };
    let Some(i) = mon.tools.iter().rposition(|&t| t == tool) else {
        return;
    };
    mon.tools.remove(i);
    state.players[player].discard.push(tool);
    push_event(
        state,
        public_event(EventKind::Discard, player, Some(tool), 0),
    );
}

/// Every Tool of the Pokémon at (`player`, `slot`) goes through `discard_tool`, oldest first.
pub(crate) fn discard_tools(state: &mut State, player: usize, slot: Slot) {
    let tools = match state.players[player].slot(slot) {
        Some(mon) => mon.tools.clone(),
        None => return,
    };
    for t in tools {
        discard_tool(state, player, slot, t);
    }
}

/// The first Pokémon of `player`, in slot order, with more Tools than `passive::tool_limit`.
pub(crate) fn over_tool_limit(state: &State, player: usize) -> Option<Slot> {
    let pl = &state.players[player];
    let active = pl.active.iter().map(|m| (Slot::Active, m));
    let bench = pl.bench.iter().enumerate();
    let bench = bench.map(|(i, m)| (Slot::Bench(i as u8), m));
    let over = |&(slot, m): &(Slot, &InPlay)| {
        m.tools.len() > 1 && m.tools.len() > passive::tool_limit(state, player, slot)
    };
    active.chain(bench).find(over).map(|(slot, _)| slot)
}

/// "If this Ability goes away, discard Pokémon Tools ... until only 1 remains" (Rotom ex's Multi
/// Adapter left play or lost its Ability): opens a frame of Multi Adapter (`DiscardToolsToLimit`)
/// for each player with a Pokémon over its Tool limit, where its owner picks the Tools to discard;
/// the current player answers first. Asked by `rules::advance_steps` once no frame or decision is
/// open, like a Bench over its limit; a lower HP (Hero's Cape) Knocks Out when the frame ends. True
/// if a frame opened.
pub(crate) fn discard_extra_tools(state: &mut State) -> bool {
    if state.is_over() {
        return false;
    }
    let mut opened = false;
    for player in [1 - state.current, state.current] {
        if let Some(slot) = over_tool_limit(state, player) {
            let card = find_by_name("Rotom ex").expect("Rotom ex is a card");
            let index = 0;
            push_frame(state, player, Source::Ability { slot, card, index });
            opened = true;
        }
    }
    opened
}

/// The Tools and the Special Energy cards attached to `mon` (Blowtorch can discard them).
fn removable_cards(mon: &InPlay) -> Vec<CardId> {
    let special = mon
        .energy
        .iter()
        .filter(|&&e| fits(Filter::SpecialEnergy, e));
    mon.tools.iter().chain(special).copied().collect()
}

fn zone(state: &State, player: usize, z: Zone) -> &Vec<CardId> {
    let p = &state.players[player];
    match z {
        Zone::Deck => &p.deck,
        Zone::Discard => &p.discard,
        Zone::Hand => &p.hand,
    }
}

/// Removes one copy of `c` from the zone.
fn take(state: &mut State, player: usize, z: Zone, c: CardId) {
    let p = &mut state.players[player];
    let cards = match z {
        Zone::Deck => &mut p.deck,
        Zone::Discard => &mut p.discard,
        Zone::Hand => &mut p.hand,
    };
    let pos = cards
        .iter()
        .position(|&x| x == c)
        .expect("card is in the zone");
    if z == Zone::Deck {
        p.take_from_deck(pos);
    } else {
        cards.remove(pos);
    }
}

/// May card `c` be put into the hand or deck from the zone `z`? Poké Vital A may not leave the
/// discard pile that way.
fn recoverable(z: Zone, c: CardId) -> bool {
    z != Zone::Discard || card(c).name != "Poké Vital A"
}

/// Distinct cards that pass `keep`, ascending by id (so the deck order stays hidden).
fn distinct(cards: &[CardId], keep: impl Fn(CardId) -> bool) -> Vec<CardId> {
    let mut out: Vec<CardId> = cards.iter().copied().filter(|&c| keep(c)).collect();
    out.sort();
    out.dedup();
    out
}

/// The owner's Basic Pokémon (a stack of one Basic card) put into play before this turn that the
/// Stage 2 card `c` evolves from by skipping the Stage 1 (Rare Candy). None for any other card.
fn candy_slots(state: &State, owner: usize, c: CardId) -> Vec<(Side, Slot)> {
    let Some(basic) = basics_of(c) else {
        return Vec::new();
    };
    // Potent Glare: a Pokémon with an Ability can't be played from the hand, Rare Candy included.
    if passive::hand_locked(state, owner, c) || !passive::may_enter_play(c, None) {
        return Vec::new();
    }
    target_slots(state, owner, Target::MyBasic, |m| {
        m.turn_played < state.turn && m.top().name == basic
    })
}

/// The player a `ChooseSlot` side refers to for the effect's owner.
fn side_player(side: Side, owner: usize) -> usize {
    match side {
        Side::Mine => owner,
        Side::Theirs => 1 - owner,
    }
}

/// The player who answers the decision of `op` in frame `f`: the frame owner, except when the
/// opponent chooses (`OppChoosesNewActive`, `OppDiscards`, `OppDiscardsDownTo`, ...; Tyme's guess
/// once the Pokémon is face down).
fn chooser(f: &EffectFrame, op: Op) -> usize {
    match op {
        Op::OppChoosesNewActive
        | Op::OppDiscards(_)
        | Op::OppDiscardsDownTo(_)
        | Op::OppHandToDeck(_)
        | Op::AskOppPrizes
        | Op::OppAttachFromHand { .. } => 1 - f.owner,
        Op::TymeGuess if !f.held.is_empty() => 1 - f.owner,
        _ => f.owner,
    }
}

/// Is every Pokémon an attach from the hand could go to stopped by `NoEnergyFromHand`?
fn hand_targets_closed(state: &State, owner: usize, source: &Source, target: Target) -> bool {
    match (target, source) {
        (Target::This, Source::Ability { slot, .. }) => {
            energy::hand_attach_blocked(state, owner, *slot)
        }
        (Target::This, _) => false,
        _ => {
            let slots = target_slots(state, owner, target, |_| true);
            !slots.is_empty() && open_to_hand_energy(state, owner, slots).is_empty()
        }
    }
}

/// True when every leading `Require` holds: the game state allows the effect. Another effect that
/// blocks it (a shield, Milotic, Patrat, Cursed Roots) does not stop a card or an Ability from
/// being used: the blocked part does nothing, and the Ability counts as used.
/// Engine guard, not a rule: an Ability usable as often as you like whose whole effect another
/// effect blocks is not offered, as a use that changes nothing could repeat without end.
// ponytail: the guard knows the two blocks an unlimited Ability in the pool meets (every hand
// target closed, Patrat); a new unlimited Ability another effect can block needs an arm here.
pub(crate) fn can_start(state: &State, owner: usize, source: &Source, ops: &[Op]) -> bool {
    let unlimited = match *source {
        Source::Ability { card, index, .. } => matches!(
            ability_trigger(card, index),
            Some(Trigger::Activated {
                once_per_turn: false,
                ..
            })
        ),
        _ => false,
    };
    for op in ops {
        match op {
            Op::Require(cond) if !holds(state, owner, source, *cond) => return false,
            Op::Require(_) | Op::FirstTurnSupporter => {}
            // Emboar, Iono's Bellibolt ex, Oricorio ex: every Pokémon they could attach to from
            // the hand is stopped (Cursed Roots, Glimmora).
            Op::AttachFromHand { target, .. }
            | Op::AttachAny {
                zone: Zone::Hand,
                target,
                ..
            } if unlimited && hand_targets_closed(state, owner, source, *target) => {
                return false;
            }
            // Team Rocket's Orbeetle: Patrat stops it moving damage counters.
            Op::MoveCounters { .. } if unlimited && passive::counters_cant_move(state) => {
                return false;
            }
            _ => break,
        }
    }
    true
}

/// Does this program Knock Out its own Pokémon (Dusclops, Dusknoir)? Damp switches such an
/// Ability off, and Cursed Blast may target a Pokémon its counters can't reach.
pub(crate) fn knocks_itself_out(ops: &[Op]) -> bool {
    ops.contains(&Op::KnockOut(Target::This))
}

/// Would `op` put cards from play into a hand Milotic locks (`passive::in_play_to_hand_locked`)?
/// For a `MayFor` with no bonus, which is then not asked; the ops check the lock themselves too.
// ponytail: only the ops a `MayFor` covers or could cover today; `DevolveToHand`,
// `HealChosen { energy_to_hand }`, `MayHeldToHand` and the `My*` targets of `EnergyToHandFrom` /
// `DevolveChosenToHand` are gated only in their own op. Add an arm when a program needs one.
fn to_locked_hand(state: &State, owner: usize, op: Op) -> bool {
    let locked = |p| passive::in_play_to_hand_locked(state, p);
    match op {
        Op::ScoopUpChosen
        | Op::ScoopUpBench
        | Op::ReturnThisToHand
        | Op::Devolve(_)
        | Op::EnergyToHand(_)
        | Op::EnergyThisTo(Zone::Hand) => locked(owner),
        Op::DevolveChosenToHand(Target::OppAny | Target::OppActive)
        | Op::EnergyToHandFrom(Target::OppAny | Target::OppActive, _)
        | Op::OppEnergyToHand(_) => locked(1 - owner),
        _ => false,
    }
}

/// True when an attack's text forbids it now: every condition of one of its `CantUseIf` holds, or
/// not every condition of one of its `CantUseUnless` does (`attack::blocker`).
pub(crate) fn cant_use(state: &State, owner: usize, source: &Source, ops: &[Op]) -> bool {
    ops.iter().any(|op| match op {
        Op::CantUseIf(conds) => conds.iter().all(|&c| holds(state, owner, source, c)),
        Op::CantUseUnless(conds) => !conds.iter().all(|&c| holds(state, owner, source, c)),
        _ => false,
    })
}

/// `ChooseCard` per card, then `Done` if allowed; nothing at all when there are no cards.
fn choose(cards: Vec<CardId>, done: bool) -> Vec<Action> {
    if cards.is_empty() {
        return Vec::new();
    }
    let mut out: Vec<Action> = cards.into_iter().map(Action::ChooseCard).collect();
    if done {
        out.push(Action::Done);
    }
    out
}

/// The fewest picks before `Done` of an "up to" op (rulebook update of February 2026; Rulings
/// Compendium #2301): `min`, the printed floor ("up to" is 0), raised to 1 for a Trainer, a Tool or
/// an Ability; with nothing to pick, `choose` asks nothing anyway. An attack, and a Supporter an
/// attack uses (`by_attack`), may pick none. `max: u8::MAX` is "any number" / "any amount": none
/// is allowed from every source.
fn floor(f: &EffectFrame, min: u8, max: u8) -> u8 {
    if min == 0 && max != u8::MAX && !is_attack(f) && !f.by_attack {
        1
    } else {
        min
    }
}

/// The floor of an "up to" search of the deck or the discard pile: at least 1 when it names no
/// kind of card, from every source (rulebook update of February 2026); a named kind has the floor
/// of its source (`floor`).
fn search_floor(f: &EffectFrame, filter: Filter, max: u8) -> u8 {
    if filter == Filter::Any && max != u8::MAX {
        1
    } else {
        floor(f, 0, max)
    }
}

/// Like `choose` with `Done`, for a hidden zone: a search that may fail still opens its decision
/// with only `Done` when nothing matches, so the open decision tells observers nothing about it.
fn choose_or_done(cards: Vec<CardId>, hidden_cards: bool) -> Vec<Action> {
    if cards.is_empty() && hidden_cards {
        return vec![Action::Done];
    }
    choose(cards, true)
}

/// The top `n` cards of a deck (the deck's last card is its top).
fn top_cards(deck: &[CardId], n: u8) -> &[CardId] {
    &deck[deck.len().saturating_sub(n as usize)..]
}

/// The Attacking Pokémon from the point of view of `owner`'s effect: the opponent's Pokémon that
/// attacked this turn (`attacked_turn`), wherever it is now. `None` when it left play.
pub(crate) fn attacker_slot(state: &State, owner: usize) -> Option<(usize, Slot)> {
    let opp = 1 - owner;
    let p = &state.players[opp];
    if p.active
        .as_ref()
        .is_some_and(|m| m.attacked_turn == state.turn)
    {
        return Some((opp, Slot::Active));
    }
    let i = p.bench.iter().position(|m| m.attacked_turn == state.turn)?;
    Some((opp, Slot::Bench(i as u8)))
}

/// The units the Energy `e` attached to player `p`'s Pokémon at `slot` provides
/// (`energy::card_units`). "Discard / move / shuffle N Energy" is paid like a Retreat Cost: a card
/// that provides 2 pays 2 of the N, and one more card may overpay (Rulings Compendium #652, #1673,
/// #2340).
fn units_of(state: &State, p: usize, slot: Slot, e: CardId) -> u8 {
    let mon = state.players[p].slot(slot).expect("in play");
    energy::card_units(state, p, mon, e).1
}

/// Does `mon`, a Pokémon of player `p`, have an attached Energy passing `filter`
/// (`energy::attached_fits`: a type filter reads the units)?
fn has_energy(state: &State, p: usize, mon: &InPlay, filter: Filter) -> bool {
    let passes = |&e: &CardId| energy::attached_fits(state, p, mon, filter, e);
    mon.energy.iter().any(passes)
}

/// An op that asks its owner to choose (the list is `choice_kind` in `effects/mod.rs`).
fn is_choice(op: Op) -> bool {
    choice_kind(op).is_some()
}

/// Options of a choice op right now; empty means the op is finished.
fn options(state: &State, f: &EffectFrame, op: Op) -> Vec<Action> {
    if !is_choice(op) {
        return Vec::new();
    }
    match op {
        // The owner's `OnMove` Abilities (one per card), or `Done` for none; else the waiting
        // Knock Out reactions.
        Op::ChooseNextEffect if matches!(f.source, Source::Rule(_, RuleStep::NextOnMove)) => {
            let mut cards: Vec<CardId> = Vec::new();
            for s in move_offers(state) {
                if !cards.contains(&s.card()) {
                    cards.push(s.card());
                }
            }
            choose(cards, true)
        }
        Op::ChooseNextEffect => next_reactions(state),
        Op::TakePrize => prize_options(state, f.owner),
        Op::LockOppAttack
        | Op::Gust
        | Op::GustBasic
        | Op::GustHpAtMost(_)
        | Op::SwitchMine(_)
        | Op::MaySwitchMine
        | Op::OppChoosesNewActive
        | Op::SwapWithDiscard(_)
        | Op::DiscardToolSpecialOrStadium
        | Op::DiscardTools { .. }
        | Op::MayDiscardStadium
        | Op::MayDiscardStadiumBonus(_)
        | Op::MayShuffleThisIntoDeck
        | Op::DiscardBenchToLimit
        | Op::DiscardToolsToLimit
        | Op::MarkChosen { .. }
        | Op::ShuffleOppBenchedIntoDeck
        | Op::ShuffleMyBenchedIntoDeck
        | Op::ShuffleOppIntoDeck(_)
        | Op::KnockOutChosen(_)
        | Op::SwitchHealEx(_)
        | Op::SwitchMoveEnergy(_)
        | Op::ScoopUpChosen
        | Op::ScoopUpBench
        | Op::RecoverOne
        | Op::AskOppPrizes
        | Op::KeepOppBench(_)
        | Op::DiscardToolAndSpecialChosen => board::options(state, f, op),
        Op::DiscardUpTo { .. }
        | Op::DiscardFromHand { .. }
        | Op::HandToDeckTop
        | Op::SwitchHandWithTop
        | Op::HandToDeckBottomOne
        | Op::OppDiscards(_)
        | Op::OppDiscardsDownTo(_)
        | Op::OppHandToDeck(_)
        | Op::DiscardDownTo(_)
        | Op::FromOppHand { .. }
        | Op::RevealFromHand { .. }
        | Op::HandIntoDeckUpTo { .. }
        | Op::TymeGuess
        | Op::MayDiscardHandForBonus(_)
        | Op::DrawUntil { .. } => hand::options(state, f, op),
        Op::HeldSearch { .. }
        | Op::Search { .. }
        | Op::SearchTimes { .. }
        | Op::SearchEach(_)
        | Op::LookTopTakeOne(_)
        | Op::SearchNamedLikeOpp
        | Op::LookOppPrize
        | Op::TurnOppPrizeUp
        | Op::HeldBasicsToOppBench
        | Op::HeldBackInOrder(_)
        | Op::HeldOneToHand
        | Op::DiscardedOneToHand
        | Op::MayHeldToHand(_)
        | Op::MaySwapHeldWithOppPrize
        | Op::MayPrizeUpBonus(_) => deck::options(state, f, op),
        Op::AttachFromHand { .. }
        | Op::MayDiscardEnergyFromMine(_)
        | Op::MayDiscardEnergyMineUpTo { .. }
        | Op::MayDiscardEnergyThis { .. }
        | Op::MayDiscardBenchEnergy { .. }
        | Op::DiscardEnergyThis { .. }
        | Op::EnergyToHand(_)
        | Op::MayShuffleEnergyThis(_)
        | Op::MoveEnergy { .. }
        | Op::MoveEnergyAnyToThis(_)
        | Op::MoveEnergyAny(_)
        | Op::MoveEnergyToActive(_)
        | Op::MoveEnergyToOne { .. }
        | Op::MoveEnergyThisToNew
        | Op::MoveEnergySpreadToBench
        | Op::HeldAttachTo(_)
        | Op::DiscardEnergyFrom(..)
        | Op::DiscardEnergyFromTimes(..)
        | Op::HeldAttachAny { .. }
        | Op::HeldAttachToOne { .. }
        | Op::AttachFromDiscard { .. }
        | Op::AttachToEach { .. }
        | Op::AttachAny { .. }
        | Op::AttachAnyTimes { .. }
        | Op::AttachToEachFromDeck(..)
        | Op::DiscardEnergyFromHealed
        | Op::EnergyToHandFrom(..)
        | Op::AttachOppDiscard { .. }
        | Op::OppAttachFromHand { .. }
        | Op::OppEnergyToHand(_) => attach::options(state, f, op),
        Op::PlaceCounters(..)
        | Op::Heal { .. }
        | Op::HealChosen { .. }
        | Op::MoveCounters { .. }
        | Op::CountersOn { .. }
        | Op::MultiplyCounters { .. }
        | Op::CountersOnChosen { .. }
        | Op::PlaceOwnCountersForDamage(_) => counters::options(state, f, op),
        Op::DamageTo { .. }
        | Op::MayDiscardEnergyForBonus { .. }
        | Op::CopyBenchAttack(_)
        | Op::CopyOppActiveAttack(_)
        | Op::CopyOppAnyAttack
        | Op::CopyAttack
        | Op::CopyHeldAttack
        | Op::UseOppSupporter
        | Op::DamageToPer { .. }
        | Op::DamageToFlips { .. }
        | Op::DamageToByCounters(..)
        | Op::DamageRepeat { .. } => attack_damage::options(state, f, op),
        Op::RareCandy
        | Op::EvolveFromDeck(_)
        | Op::EvolveFromDeckWith(_)
        | Op::EvolveThisSkipFromDeck(_)
        | Op::EvolveEachFromDeck
        | Op::EvolveAgainFromDeck
        | Op::EvolveThisFromHand
        | Op::Devolve(_)
        | Op::DevolveChosenToHand(_) => evolve::options(state, f, op),
        // The modes that can do something: an op without a choice always can, a choice op when
        // it has options.
        Op::ChooseMode(n) => (0..n)
            .filter(|&i| {
                let mode = ops(&f.source)[f.pc as usize + 1 + i as usize];
                !is_choice(mode) || !options(state, f, mode).is_empty()
            })
            .map(Action::ChooseNumber)
            .collect(),
        // The first op (0), the second (1), or both (2), each when it can do something.
        Op::ChooseOneOrBoth => {
            let can = |i: usize| {
                let mode = ops(&f.source)[f.pc as usize + 1 + i];
                !is_choice(mode) || !options(state, f, mode).is_empty()
            };
            let mut out = Vec::new();
            for (n, ok) in [(0, can(0)), (1, can(1)), (2, can(0) && can(1))] {
                if ok {
                    out.push(Action::ChooseNumber(n));
                }
            }
            out
        }
        // "You may ...", not when it has no bonus and an op it covers would put cards into a hand
        // Milotic locks: `Yes` would change nothing (Crobat ex keeps its cards), so `run` skips
        // the covered ops. With a bonus it is asked: `Yes` gives the damage, the cards stay.
        Op::MayFor { bonus: 0, ops: n }
            if ops(&f.source)
                .get(f.pc as usize + 1..=f.pc as usize + n as usize)
                .is_some_and(|covered| {
                    covered.iter().any(|&o| to_locked_hand(state, f.owner, o))
                }) =>
        {
            Vec::new()
        }
        Op::MayFor { .. } => vec![Action::Yes, Action::Done],
        _ => Vec::new(),
    }
}

/// Options of the open `Decision::Effect`.
pub(crate) fn legal_actions(state: &State, _player: usize) -> Vec<Action> {
    let f = state.effects.last().expect("an effect is running");
    if f.offer || f.reflip.is_some() {
        return vec![Action::Yes, Action::Done];
    }
    options(state, f, current_op(state))
}

/// The player who may look through their whole deck right now: the owner of an effect decision
/// that searches their own deck. `None` otherwise.
pub fn deck_search_owner(state: &State) -> Option<usize> {
    let f = open_frame(state)?;
    match current_op(state) {
        Op::Search {
            zone: Zone::Deck, ..
        }
        | Op::SearchTimes {
            zone: Zone::Deck, ..
        }
        | Op::SearchEach(_)
        | Op::SearchNamedLikeOpp
        | Op::EvolveFromDeck(_)
        | Op::EvolveFromDeckWith(_)
        | Op::EvolveThisSkipFromDeck(_)
        | Op::EvolveEachFromDeck
        | Op::EvolveAgainFromDeck
        | Op::AttachAny {
            zone: Zone::Deck, ..
        }
        | Op::AttachAnyTimes {
            zone: Zone::Deck, ..
        }
        | Op::AttachToEachFromDeck(..) => Some(f.owner),
        // Janine: the Pokémon are chosen from the board; only the deck card choice is private.
        Op::AttachToEach {
            zone: Zone::Deck, ..
        } if f.target.is_some() => Some(f.owner),
        _ => None,
    }
}

/// The frame whose op the open decision answers; `None` for a decision that is not an effect's
/// choice, an Ability offer or Backtrack Badge's question.
fn open_frame(state: &State) -> Option<&EffectFrame> {
    let p = state.pending.last()?;
    if p.decision != Decision::Effect || state.is_over() {
        return None;
    }
    state
        .effects
        .last()
        .filter(|f| !f.offer && f.reflip.is_none())
}

/// Hidden cards the open decision shows its decider, besides a deck search (`deck_search_owner`):
/// how many top cards of their own deck (`LookTopTakeOne`), and whether the opponent's hand
/// (`FromOppHand`). `Game::determinize` keeps them where they are.
pub fn shown_hidden(state: &State) -> (usize, bool) {
    if open_frame(state).is_none() {
        return (0, false);
    }
    match current_op(state) {
        Op::LookTopTakeOne(n) => (n as usize, false),
        Op::FromOppHand { .. } | Op::UseOppSupporter => (0, true),
        _ => (0, false),
    }
}

/// The face-down card of the open decision and its owner: Tyme's named Pokémon while the
/// opponent guesses its HP. Only its name is known, so `Game::determinize` may swap it with a
/// hidden card of the same name for a player who is not its owner.
pub fn face_down(state: &State) -> Option<(usize, CardId)> {
    let f = open_frame(state)?;
    match current_op(state) {
        Op::TymeGuess => f.held.first().map(|&c| (f.owner, c)),
        _ => None,
    }
}

/// What the open effect decision asks for; `None` when the next decision is not an effect's.
pub fn effect_prompt(state: &State) -> Option<EffectPrompt> {
    let p = state.pending.last()?;
    if p.decision != Decision::Effect || state.is_over() {
        return None;
    }
    let f = state.effects.last().expect("an effect is running");
    let source = f.source.card();
    if f.offer || f.reflip.is_some() {
        // Backtrack Badge asks as itself, the Tool of the attacking Active.
        let badge = state.players[f.owner].active.as_ref().and_then(|a| {
            let tools = passive::tool_passives(state, a);
            let i = tools
                .iter()
                .position(|&p| p == Some(Passive::ReflipAttackCoins))?;
            Some(a.tools[i])
        });
        let badge = f.reflip.and(badge);
        let kind = PromptKind::UseAbility;
        return Some(EffectPrompt {
            kind,
            count: 0,
            max: 1,
            source: badge.unwrap_or(source),
        });
    }
    let op = current_op(state);
    let mut kind = choice_kind(op).expect("an effect decision is at a choice op");
    if matches!(op, Op::MayShuffleEnergyThis(_)) && f.count > 0 {
        kind = PromptKind::DiscardEnergy;
    }
    // Devolve: the Pokémon first, then how many cards.
    if matches!(op, Op::Devolve(_)) && f.target.is_some() {
        kind = PromptKind::ChooseMode;
    }
    // Skill Thief: the Pokémon first, then which of its attacks.
    if matches!(op, Op::CopyOppAnyAttack) && f.target.is_some() {
        kind = PromptKind::ChooseAttack;
    }
    // Zinnia's Trust: the switch first, then the Energy that moves.
    if matches!(op, Op::SwitchMoveEnergy(_)) && f.target.is_some() {
        kind = PromptKind::MoveEnergy;
    }
    // Haughty Order: the Pokémon first, then its attack.
    if matches!(op, Op::CopyHeldAttack) && f.discarded.is_some() {
        kind = PromptKind::ChooseAttack;
    }
    // Tyme: the Pokémon first, then the opponent's guess.
    if matches!(op, Op::TymeGuess) && !f.held.is_empty() {
        kind = PromptKind::ChooseMode;
    }
    // Choices this step took so far, and the most it takes.
    let (count, max) = match op {
        Op::PlaceCounters(..)
        | Op::MoveCounters { .. }
        | Op::MultiplyCounters { .. }
        | Op::CountersOnChosen { .. } => counters::prompt(f, op),
        Op::DiscardFromHand { .. }
        | Op::DiscardUpTo { .. }
        | Op::HandIntoDeckUpTo { .. }
        | Op::OppDiscards(_)
        | Op::OppHandToDeck(_)
        | Op::FromOppHand { .. }
        | Op::OppDiscardsDownTo(_)
        | Op::DiscardDownTo(_) => hand::prompt(state, f, op),
        Op::DiscardTools { .. }
        | Op::KeepOppBench(_)
        | Op::DiscardToolSpecialOrStadium
        | Op::DiscardToolAndSpecialChosen
        | Op::SwapWithDiscard(_)
        | Op::DiscardBenchToLimit => board::prompt(state, f, op),
        Op::AttachFromHand { .. }
        | Op::DiscardEnergyFrom(..)
        | Op::DiscardEnergyFromTimes(..)
        | Op::AttachFromDiscard { .. }
        | Op::AttachToEach { .. }
        | Op::MayDiscardEnergyFromMine(_)
        | Op::MayDiscardEnergyMineUpTo { .. }
        | Op::MayDiscardEnergyThis { .. }
        | Op::MayDiscardBenchEnergy { .. }
        | Op::DiscardEnergyThis { .. }
        | Op::MayShuffleEnergyThis(_)
        | Op::MoveEnergy { .. }
        | Op::MoveEnergyAnyToThis(_)
        | Op::MoveEnergyAny(_)
        | Op::MoveEnergyToActive(_)
        | Op::MoveEnergyToOne { .. }
        | Op::HeldAttachToOne { .. }
        | Op::AttachAny { .. }
        | Op::AttachAnyTimes { .. }
        | Op::AttachToEachFromDeck(..)
        | Op::DiscardEnergyFromHealed
        | Op::EnergyToHandFrom(..)
        | Op::AttachOppDiscard { .. }
        | Op::OppAttachFromHand { .. }
        | Op::OppEnergyToHand(_) => attach::prompt(f, op),
        Op::Search { .. } | Op::SearchTimes { .. } | Op::SearchEach(_) => deck::prompt(f, op),
        Op::DamageTo { .. }
        | Op::DamageToPer { .. }
        | Op::DamageToFlips { .. }
        | Op::DamageToByCounters(..)
        | Op::DamageRepeat { .. }
        | Op::CopyOppAnyAttack => attack_damage::prompt(f, op),
        Op::RareCandy
        | Op::EvolveFromDeck(_)
        | Op::EvolveFromDeckWith(_)
        | Op::EvolveThisSkipFromDeck(_)
        | Op::EvolveEachFromDeck
        | Op::EvolveAgainFromDeck
        | Op::Devolve(_)
        | Op::DevolveChosenToHand(_) => evolve::prompt(state, f, op),
        Op::TakePrize => (f.count, f.times.unwrap_or(1) as u8),
        _ => (0, 1),
    };
    Some(EffectPrompt {
        kind,
        count,
        max,
        source,
    })
}

/// Logs damage counters (in HP) put on (`hp > 0`) or moved off a Pokémon of `player`.
fn log_counters(state: &mut State, player: usize, slot: Slot, hp: i16) {
    let top = state.players[player]
        .slot(slot)
        .expect("in play")
        .top_card();
    push_event(
        state,
        public_event(EventKind::Counters, player, Some(top), hp),
    );
}

/// `slots` (of the frame owner's choice, sides relative to `owner`) without the Pokémon that may
/// not get Energy from the hand.
pub(super) fn open_to_hand_energy(
    state: &State,
    owner: usize,
    slots: Vec<(Side, Slot)>,
) -> Vec<(Side, Slot)> {
    let open = |&(side, slot): &(Side, Slot)| {
        !energy::hand_attach_blocked(state, side_player(side, owner), slot)
    };
    slots.into_iter().filter(open).collect()
}

/// The only path for an Energy card `c` that `player` attaches from their hand to their Pokémon
/// at `slot`, as the turn's attachment or by an effect (public). A Pokémon that may not get
/// Energy from the hand (`energy::hand_attach_blocked`) gets nothing and the card stays in the hand.
/// Then the opponent's Gnawing Curse puts its damage counters on that Pokémon (not on a Benched
/// one under Battle Cage), and the owner's Active Magearna heals it; a Knock Out resolves after
/// the action.
pub(crate) fn attach_from_hand(state: &mut State, player: usize, c: CardId, slot: Slot) {
    if energy::hand_attach_blocked(state, player, slot) {
        return;
    }
    remove_from_hand(state, player, c);
    let mon = state.players[player].slot_mut(slot).expect("in play");
    mon.energy.push(c);
    push_event(state, public_event(EventKind::Attach, player, Some(c), 0));
    // Hypno's Daydream: the turn ends; the frames this attach started finish first.
    let mon = state.players[player].slot(slot).expect("in play");
    if marker::has(mon, state.turn, MarkerKind::HandAttachEndsTurn) {
        state.step = TurnStep::Checkup;
    }
    let opp = 1 - player;
    // Gnawing Curse is an Ability; Pachirisu's Mega Static marker on the Pokémon itself is an
    // attack effect, so each is stopped by its own kind of shield.
    let mut marked = 0;
    if let Some(mon) = state.players[player].slot(slot) {
        for kind in marker::now(mon, state.turn) {
            if let MarkerKind::HandAttachCounters(c) = kind {
                marked += c as u16;
            }
        }
    }
    let curse = passive::hand_attach_counters(state, player);
    let ability = if counters_blocked_by(state, opp, true, player, slot) {
        0
    } else {
        curse
    };
    let attack = if counters_blocked_by(state, opp, false, player, slot) {
        0
    } else {
        marked
    };
    if ability + attack > 0 {
        put_counters(state, player, slot, ability + attack);
    }
    // Magearna's Auto Heal, after the counters.
    let healed = passive::hand_attach_heal(state, player);
    if healed > 0 {
        heal(state, player, slot, healed);
    }
}

/// Team Rocket's Ampharos: the counters a Pokémon of `player` gets when it evolves from the hand
/// (stopped by a shield like an Ability's counters).
pub(crate) fn counters_on_evolve(state: &mut State, player: usize, slot: Slot) {
    let n = passive::evolve_counters(state, player);
    if n > 0 && !counters_blocked_by(state, 1 - player, true, player, slot) {
        put_counters(state, player, slot, n);
    }
}

/// `player`'s Active Pokémon moved to the Bench (now at `slot`) during their turn: the opponent's
/// working Team Rocket's Dugtrio put their counters on it, a working Magcargo Burns the new
/// Active and a working Active Mismagius ex Confuses it (each stopped by a shield like an
/// Ability's effect; Battle Cage stops the counters). A Knock Out resolves after the action or
/// frame.
pub(crate) fn active_benched(state: &mut State, player: usize, slot: Slot) {
    let opp = 1 - player;
    let n = passive::benched_counters(state, opp);
    if n > 0 && !counters_blocked_by(state, opp, true, player, slot) {
        put_counters(state, player, slot, n);
    }
    if shielded(state, opp, player, Slot::Active, true) {
        return;
    }
    if passive::any_in_play(state, opp, Passive::OppNewActiveBurned) {
        board::inflict(state, player, Slot::Active, Special::Burned);
    }
    if passive::has_passive(state, opp, Slot::Active, Passive::ConfuseOppNewActive) {
        board::inflict(state, player, Slot::Active, Special::Confused);
    }
}

/// Puts `counters` damage counters on a Pokémon of `player` at once (one Counters event).
pub(crate) fn put_counters(state: &mut State, player: usize, slot: Slot, counters: u16) {
    state.players[player]
        .slot_mut(slot)
        .expect("in play")
        .damage += counters * 10;
    log_counters(state, player, slot, counters as i16 * 10);
}

fn next_op(state: &mut State) {
    let f = frame(state);
    f.pc += 1;
    // The chosen "Choose 1:" mode is done: skip the other modes.
    if f.mode_end != 0 {
        f.pc = f.mode_end;
        f.mode_end = 0;
    }
    f.count = 0;
    f.target = None;
    f.target2 = None;
    f.chosen.clear();
}

/// A card already out of `player`'s hand goes to their discard pile (public Discard).
fn discard_card(state: &mut State, player: usize, c: CardId) {
    state.players[player].discard.push(c);
    push_event(state, public_event(EventKind::Discard, player, Some(c), 0));
}

/// Cards of `player` out of every zone go to their discard pile, a public Discard each.
pub(crate) fn discard_cards(state: &mut State, player: usize, cards: Vec<CardId>) {
    for c in cards {
        discard_card(state, player, c);
    }
}

fn shuffle_deck(state: &mut State, rng: &mut ChaCha8Rng, player: usize) {
    shuffle(rng, &mut state.players[player].deck);
    state.players[player].forget_top();
    push_event(state, public_event(EventKind::Shuffle, player, None, 0));
}

/// Draws up to `n`; an effect drawing from an empty deck does not lose the game.
fn draw_cards(state: &mut State, player: usize, n: u8) {
    let n = (n as usize).min(state.players[player].deck.len());
    draw(state, player, n);
    push_event(state, public_event(EventKind::Draw, player, None, n as i16));
}

/// The one path for an attack effect discarding the attacker's Energy, the attacker being at
/// `slot` (Discard event).
fn discard_attacker_energy(state: &mut State, owner: usize, slot: Slot, e: CardId) {
    let mon = state.players[owner]
        .slot_mut(slot)
        .expect("attacker exists");
    let pos = mon
        .energy
        .iter()
        .position(|&x| x == e)
        .expect("energy is attached");
    mon.energy.remove(pos);
    state.players[owner].discard.push(e);
    push_event(state, public_event(EventKind::Discard, owner, Some(e), 0));
    // Boomerang Energy's passive (see passive.rs: it has no board-reading hook there).
    let mon = state.players[owner].slot(slot).expect("attacker exists");
    let goes_back = match rule_effect(e).map(|x| x.trigger) {
        Some(Trigger::Passive(Passive::ReturnAfterAttack)) => true,
        // Nitro Fire Energy: only when its Pokémon is of that type.
        Some(Trigger::Passive(Passive::ToHandAfterAttack(t))) => {
            passive::types(state, mon).contains(&t)
        }
        _ => false,
    };
    if goes_back {
        state.reattach.push(e);
    }
}

/// Can (`player`, `slot`) be healed at all? Yveltal's Life-Locked: the Active Pokémon of its
/// owner's opponent can't be. `heal` and the heal targets (`heal_slots`) both ask this; a play
/// condition (`Cond::HasHealTarget`) does not.
pub(crate) fn can_heal(state: &State, player: usize, slot: Slot) -> bool {
    slot != Slot::Active || !passive::any_in_play(state, 1 - player, Passive::OppActiveCantHeal)
}

/// The one path for healing: removes up to `amount` damage (never below 0) and logs a Heal event
/// when something was healed. Special Conditions stay. Returns the HP healed.
pub(crate) fn heal(state: &mut State, player: usize, slot: Slot, amount: u16) -> u16 {
    // Legendary Trench: twice as much (never more than the damage there is).
    let amount = if passive::stadium_passive(state) == Some(Passive::HealsDouble) {
        amount.saturating_mul(2)
    } else {
        amount
    };
    if !can_heal(state, player, slot) {
        return 0;
    }
    let Some(mon) = state.players[player].slot_mut(slot) else {
        return 0;
    };
    let healed = amount.min(mon.damage);
    mon.damage -= healed;
    if healed > 0 {
        mon.healed_turn = state.turn;
    }
    let card = mon.top_card();
    if healed > 0 {
        let event = public_event(EventKind::Heal, player, Some(card), healed as i16);
        push_event(state, event);
    }
    healed
}

/// After the outermost attack: Energy its effects discarded that return go back, if still in the
/// discard pile: Boomerang Energy to the attacker, Nitro Fire Energy to the hand.
fn reattach_energy(state: &mut State, owner: usize) {
    for e in mem::take(&mut state.reattach) {
        let me = &mut state.players[owner];
        let Some(pos) = me.discard.iter().position(|&x| x == e) else {
            continue;
        };
        // Nitro Fire Energy goes to the hand, Boomerang Energy back to the attacker.
        if matches!(
            rule_effect(e).map(|x| x.trigger),
            Some(Trigger::Passive(Passive::ToHandAfterAttack(_)))
        ) {
            me.discard.remove(pos);
            me.hand.push(e);
            push_event(state, public_event(EventKind::ToHand, owner, Some(e), 0));
        } else if let Some(active) = me.active.as_mut() {
            me.discard.remove(pos);
            active.energy.push(e);
            push_event(state, public_event(EventKind::Attach, owner, Some(e), 0));
        }
    }
}

/// Flips all `coins` coins (also after a tails); returns the number of heads.
fn flip_coins(state: &mut State, rng: &mut ChaCha8Rng, owner: usize, coins: u8) -> u16 {
    let mut heads = 0;
    for _ in 0..coins {
        if flip_coin(state, rng, owner) {
            heads += 1;
        }
    }
    heads
}

/// The slot of the Pokémon whose attack or Ability started `owner`'s effect from `source`, the one
/// path for "this Pokémon": an Ability's Pokémon, or the attacking Pokémon wherever it is now
/// (`attacked_turn`: Kilowattrel ex's Return Charge switches it to the Bench first, then attaches
/// to it), else the Active. `None` for a Trainer, a reaction or a rule.
fn source_slot(state: &State, owner: usize, source: Source) -> Option<Slot> {
    match source {
        Source::Ability { slot, .. } => Some(slot),
        Source::Attack { .. } => {
            Some(attacker_slot(state, 1 - owner).map_or(Slot::Active, |(_, s)| s))
        }
        _ => None,
    }
}

/// The slot of the frame's own Pokémon (`Target::This`, `source_slot`); the Active for a Trainer.
fn this_slot(state: &State, f: &EffectFrame) -> Slot {
    source_slot(state, f.owner, f.source).unwrap_or(Slot::Active)
}

/// An op that needs no choice.
fn execute(state: &mut State, rng: &mut ChaCha8Rng, owner: usize, op: Op) {
    match op {
        // `start` skips the leading ones, which `can_start` already checked.
        Op::Require(_) | Op::FirstTurnSupporter => {
            panic!("Require and FirstTurnSupporter are only allowed at the start of a program")
        }
        Op::ShuffleDeck
        | Op::HeldToDiscard
        | Op::HeldAllToHand
        | Op::MillOpp(_)
        | Op::MillOppTimes
        | Op::DiscardDeckTop
        | Op::DiscardTopTimes(..)
        | Op::DiscardDeckBottom
        | Op::LookTop(_)
        | Op::LookBottom(_)
        | Op::HeldToDeckBottom
        | Op::HeldIntoDeck
        | Op::HeldToDeckTop
        | Op::PrizesToDeckAndBack
        | Op::RevealOppTop(_)
        | Op::LookOppTop(_)
        | Op::HeldIntoOppDeck
        | Op::RevealTopTimes { .. }
        | Op::RevealBottomTimes { .. }
        | Op::DiscardTopBothForBonus { .. }
        | Op::DiscardIntoDeck(_) => deck::execute(state, rng, owner, op),
        Op::ShuffleHandIntoDeck(_)
        | Op::Draw(..)
        | Op::DrawPer(_)
        | Op::DrawEach { .. }
        | Op::DrawTimes(_)
        | Op::RevealHand(_)
        | Op::DiscardRandom(_)
        | Op::DiscardRandomDownTo(_)
        | Op::RandomToDeck(_)
        | Op::RandomToDeckTimes
        | Op::DrawPrizeBonus { .. }
        | Op::DrawUntil { .. }
        | Op::DrawUntilCount(_)
        | Op::DiscardHand
        | Op::HandToDeckBottom(_)
        | Op::HandsBottomThenCoinDraw
        | Op::DrawKeepTrainer { .. }
        | Op::HandToDeckBottomRedraw
        | Op::DiscardHandAtEnd(_)
        | Op::OppHandDiscardAll(_)
        | Op::DiscardOtherCopy
        | Op::RevealRandomOppHand => hand::execute(state, rng, owner, op),
        Op::CountersEach { .. }
        | Op::Heal { .. }
        | Op::HealEach { .. }
        | Op::HealMineThenEndTurn(_)
        | Op::HealPer { .. }
        | Op::HealAttached(_)
        | Op::CountersOnAttached(_)
        | Op::CountersUntilHp { .. }
        | Op::HealDealt
        | Op::CountersOnAttackerThenDiscardTool(_)
        | Op::CountersOn { .. }
        | Op::MultiplyCountersEach { .. }
        | Op::HealAllDiscardEnergy { .. }
        | Op::CountersOnAbilities(_) => counters::execute(state, owner, op),
        Op::FlipOrStop
        | Op::FlipOrStopOnHeads
        | Op::FlipAllOrStop(_)
        | Op::AttackDamage
        | Op::Ignore(_)
        | Op::ExAttackBonus(_)
        | Op::TurnAttackBonus(..)
        | Op::TeraExtraPrize
        | Op::NamedExtraPrize(..)
        | Op::ExtraPrizeThisAttack
        | Op::BonusDamage(..)
        | Op::FlipUntilTailsBonus(_)
        | Op::FlipCoins { .. }
        | Op::FlipCoinsTimes(_)
        | Op::FlipUntilTailsTimes
        | Op::FlipUntilTailsHeads
        | Op::FlipBonusByHeads { .. }
        | Op::FlipAfter(_)
        | Op::FlipAfterPer(_)
        | Op::DamageEach { .. }
        | Op::DamageEachPer { .. }
        | Op::Times(_)
        | Op::TimesToBonus(_)
        | Op::BonusPer(..)
        | Op::AddDamage(_)
        | Op::LessPer(..)
        | Op::FlipPerTimes(_)
        | Op::FlipPerTails(_)
        | Op::Retaliate
        | Op::UseDiscardedSupporter => attack_damage::execute(state, rng, owner, op),
        Op::Mark { .. }
        | Op::LockThisAttack
        | Op::LockThisAttackUntilLeaves
        | Op::Inflict(..)
        | Op::InflictTwo(..)
        | Op::ConditionCounters(..)
        | Op::LockItemsNextTurn
        | Op::LockStadiumsNextTurn
        | Op::TrainerCoinNextTurn
        | Op::LockEvolveNextTurn
        | Op::LockPoisonedRetreatNextTurn
        | Op::LockSupportersNextTurn
        | Op::TeamTakesLessNextTurn(..)
        | Op::NoCostWhenAffected
        | Op::AttackFirstTurn
        | Op::CantUseIf(_)
        | Op::CantUseUnless(_)
        | Op::CostIfDamaged(_)
        | Op::DevolveOpp
        | Op::ShuffleThisIntoDeck
        | Op::ThisToDeckTop
        | Op::ReturnThisToHand
        | Op::DiscardStadium
        | Op::KnockOut(_)
        | Op::KnockOutEachHpAtMost(_)
        | Op::DiscardPokemon(_)
        | Op::TeamAttackLock { .. }
        | Op::SwitchThisToActive
        | Op::RecoverThis
        | Op::InflictActives { .. }
        | Op::TakePrizes(_)
        | Op::BoostThisAttack(_) => board::execute(state, rng, owner, op),
        Op::DevolveToHand(_) => evolve::execute(state, owner, op),
        Op::EndTurn => state.step = TurnStep::Checkup,
        // `WinGame` clears the frames.
        Op::WinGame => {
            state.result = Some(GameResult::Win(owner));
            close_frames(state);
        }
        Op::DiscardAllEnergyThis
        | Op::DiscardAttached { .. }
        | Op::DiscardAllThis { .. }
        | Op::HeldToolToThis
        | Op::EnergyThisTo(_) => attach::execute(state, rng, owner, op),
        Op::StopUnless(cond) => {
            let source = frame(state).source;
            if !holds(state, owner, &source, cond) {
                frame(state).stopped = true;
            }
        }
        other => panic!("{other:?} is not interpreted yet"),
    }
}

fn is_attack(f: &EffectFrame) -> bool {
    matches!(f.source, Source::Attack { .. })
}

/// A reaction to a Knocked Out Pokémon's cards (`Trigger::OnKnockedOutCards`): its `held` are
/// those cards (`knockout::resolve_knockouts`).
pub(crate) fn takes_ko_cards(f: &EffectFrame) -> bool {
    let trigger = match f.source {
        Source::Trainer(c) => trainer_trigger(c),
        Source::Ability { card, index, .. } => ability_trigger(card, index),
        _ => None,
    };
    matches!(trigger, Some(Trigger::OnKnockedOutCards(_)))
}

/// Pops the finished frame. The outermost attack frame ends the attack (`end_attack`);
/// knockouts wait until no frame is left.
fn finish(state: &mut State) {
    let mut f = state.effects.pop().expect("an effect is running");
    if takes_ko_cards(&f) {
        // The Knocked Out Pokémon's cards it left go to the next reaction to them (the nearest
        // not started, holding nothing, with the same owner and `pile`), else to the discard
        // pile (`knockout::resolve_knockouts` gives them to one of those frames).
        let held = mem::take(&mut f.held);
        let next = state.effects.iter_mut().rev().find(|n| {
            takes_ko_cards(n)
                && n.owner == f.owner
                && n.pile == f.pile
                && n.pc == 0
                && n.held.is_empty()
        });
        match next {
            Some(next) => next.held = held,
            None => discard_cards(state, f.held_owner, held),
        }
    }
    assert!(f.held.is_empty(), "an effect ended while holding cards");
    if is_attack(&f) && !state.effects.iter().any(is_attack) {
        reattach_energy(state, f.owner);
        end_attack(state);
    }
    if state.effects.is_empty() {
        if !state.queued.is_empty() {
            // Triggered effects (Lucky Helmet) run after the attack, before knockouts.
            let (owner, source) = state.queued.remove(0);
            push_frame(state, owner, source);
            return;
        }
        resolve_knockouts(state);
    }
}

/// Runs the top frame until an op needs a decision or no frame is left.
pub(crate) fn run(state: &mut State, rng: &mut ChaCha8Rng) {
    while state.pending.is_empty() && !state.is_over() {
        let Some(f) = state.effects.last() else {
            return;
        };
        let (owner, pc, prog) = (f.owner, f.pc as usize, ops(&f.source));
        if f.stopped || pc >= prog.len() {
            finish(state);
            continue;
        }
        let op = prog[pc];
        let before = coin_start(f);
        if let Op::FlipBranch { heads, tails } = op {
            // Heads runs the first block, tails the second; both end at `mode_end`.
            let flipped = flip_coin(state, rng, owner);
            let f = frame(state);
            f.mode_end = f.pc + 1 + heads + tails;
            f.pc += 1 + if flipped { 0 } else { heads };
            offer_reflip(state, before);
            continue;
        }
        let flips_then_hits = match op {
            Op::DamageFlipEach(_) => true,
            Op::DamageToFlips { .. } => !f.chosen.is_empty(),
            _ => false,
        };
        if flips_then_hits {
            // The coins (Backtrack Badge may ask), then the damage on the next visit.
            if attack_damage::flip_then_damage(state, rng, owner, op) {
                offer_reflip(state, before);
            } else {
                next_op(state);
            }
            continue;
        }
        if !is_choice(op) {
            let (stadium_owner, events) = (state.stadium.map(|(_, p)| p), state.event_count);
            let depth = state.effects.len();
            execute(state, rng, owner, op);
            if state.effects.len() != depth {
                // `WinGame` cleared the frames, or the op started another card's effect above
                // this frame, which moved on first (`use_effect`).
                continue;
            }
            next_op(state);
            // The Bench limit may have dropped (Area Zero Underdepths left play). The discard
            // frames go on top, so the frame that discarded the Stadium has moved on first.
            if let (Op::DiscardStadium, Some(p)) = (op, stadium_owner) {
                bench::enforce_bench_limits(state, p);
            }
            // A coin op logs only its coins: a new event means it flipped at least one.
            if attack_damage::frame_coins(op) && state.event_count > events {
                offer_reflip(state, before);
            }
        } else if options(state, f, op).is_empty() {
            if let Op::DiscardFromHand { count, .. } = op
                && f.count < count
            {
                // "Discard a card. If you do, ...": too few cards to discard stops the rest.
                frame(state).stopped = true;
            } else if let Op::EvolveThisFromHand = op {
                // Every card a hand lock stops (Potent Glare): nothing evolved, so "If you do"
                // stops the rest.
                frame(state).stopped = true;
            } else if matches!(
                op,
                Op::MayDiscardEnergyFromMine(_)
                    | Op::MayDiscardEnergyMineUpTo { .. }
                    | Op::MayDiscardEnergyThis { .. }
                    | Op::DiscardUpTo { .. }
                    | Op::HandIntoDeckUpTo { .. }
            ) {
                // Nothing left to discard (or put in): the cards so far are the count.
                let f = frame(state);
                f.times = Some(f.count as u16);
            } else if let Op::RevealFromHand { .. } = op {
                // An empty hand: nothing revealed (the cards revealed so far go back).
                hand::finish_reveal(state);
            } else if let Op::HeldBackInOrder(who) = op {
                // The last held card (or none) goes back without a question.
                deck::put_back_rest(state, who);
            } else if let Op::TurnOppPrizeUp = op {
                // At most one face-down Prize card: it turns up without a question.
                deck::turn_lone_prize_up(state, owner);
            } else if let Op::ChooseMode(n) = op {
                // No mode can do anything: none runs.
                frame(state).pc += n;
            } else if let Op::MayFor { ops, .. } = op {
                // A "you may" that is not asked (Milotic): like `Done`, its ops don't run.
                frame(state).pc += ops;
            } else if matches!(op, Op::AttachFromHand { .. })
                && f.count == 0
                && matches!(f.source, Source::Ability { .. })
            {
                // An Ability's attach from the hand that another effect stopped (Cursed Roots):
                // its "If you attached Energy in this way" steps don't run (Teal Dance).
                frame(state).stopped = true;
            } else if matches!(op, Op::MayShuffleEnergyThis(_)) {
                // Too few Energy to pay: the rest of the attack does not happen.
                frame(state).stopped = true;
            } else if matches!(
                op,
                Op::Gust | Op::GustBasic | Op::GustHpAtMost(_) | Op::OppChoosesNewActive
            ) && f.count == 0
            {
                // A gust or switch-out that moved nothing (no Bench, or every target shielded)
                // ends this frame, whatever its source: "If you do" and "the new Active Pokémon"
                // steps don't run. A Supporter an attack uses ends, and the attack goes on.
                frame(state).stopped = true;
            }
            next_op(state);
        } else {
            let player = chooser(f, op);
            if let Op::LookTopTakeOne(n) = op {
                // Private: only the owner sees the cards looked at.
                for c in top_cards(&state.players[owner].deck, n).to_vec() {
                    push_event(state, private_event(owner, c));
                }
            }
            state.pending.push(Pending {
                player,
                decision: Decision::Effect,
            });
        }
    }
}

fn coin_start(f: &EffectFrame) -> CoinStart {
    CoinStart {
        pc: f.pc,
        stopped: f.stopped,
        bonus: f.bonus,
        times: f.times,
        mode_end: f.mode_end,
    }
}

/// Backtrack Badge: right after a coin op of the top frame flipped coins, `before` being the frame
/// from before that op. If the frame is an attack, its Pokémon (the owner's Active) is Colorless
/// with a working Badge, and no Badge flipped again this turn, the owner answers `Yes` (flip those
/// coins again, `apply`) or `Done`. The Confusion coin and an `AttackFlip` marker's coin come
/// before the frame, so they are never asked about.
fn offer_reflip(state: &mut State, before: CoinStart) {
    let f = state.effects.last().expect("an effect is running");
    let owner = f.owner;
    let badge = state.players[owner].active.as_ref().is_some_and(|a| {
        passive::tool_passives(state, a).contains(&Some(Passive::ReflipAttackCoins))
            && passive::types(state, a).contains(&EnergyType::Colorless)
    });
    if !is_attack(f) || !badge || state.flags.coins_reflipped {
        return;
    }
    frame(state).reflip = Some(before);
    state.pending.push(Pending {
        player: owner,
        decision: Decision::Effect,
    });
}

/// Pushes a new frame for `source` at its first op, without running it.
pub(crate) fn push_frame(state: &mut State, owner: usize, source: Source) {
    state.effects.push(EffectFrame {
        owner,
        source,
        pc: 0,
        held: Vec::new(),
        held_owner: owner,
        count: 0,
        target: None,
        target2: None,
        stopped: false,
        offer: false,
        bonus: 0,
        times: None,
        chosen: Vec::new(),
        discarded: None,
        dealt: 0,
        attached: None,
        ignore: None,
        mode_end: 0,
        may: false,
        reflip: None,
        by_attack: false,
        pile: None,
    });
}

/// Uses the program of another card, `source`, as the effect of the running attack, from the top
/// frame's op: that frame moves past the op, and `source` runs in a frame of `owner` above it,
/// past its leading `Require`s (`can_use_trainer` checked them; attacks have none). When that
/// frame ends, the attack goes on from there (`finish`: only the outermost attack ends the attack,
/// and Knock Outs wait for it). A used attack logs its Attack event (`log_attack`), but its name
/// is not one the attacker used (`TurnFlags::attack_names`); no cost is paid and no Confusion coin
/// is flipped. A used Trainer card stays where it is and is not played.
pub(crate) fn use_effect(state: &mut State, owner: usize, source: Source) {
    next_op(state);
    if let Source::Attack { card: c, index } = source {
        log_attack(state, owner, c, index);
    }
    push_frame(state, owner, source);
    let f = frame(state);
    f.pc = requires(&source);
    f.by_attack = true;
}

/// Can `owner` use the effect of the Trainer card `c` as the effect of an attack (`use_effect`)?
/// Its leading `Require`s are checked as when it is played: with the card in the owner's hand
/// ("another card from your hand", "the last card in your hand").
pub(crate) fn can_use_trainer(state: &State, owner: usize, c: CardId) -> bool {
    let Some(e) = rule_effect(c).filter(|e| e.trigger == Trigger::Play) else {
        return false;
    };
    let mut played = state.clone();
    played.players[owner].hand.push(c);
    can_start(&played, owner, &Source::Trainer(c), &e.ops)
}

/// The game ended inside an effect: every frame closes, and the cards they hold go to their
/// owners' discard piles.
pub(crate) fn close_frames(state: &mut State) {
    for f in mem::take(&mut state.effects) {
        discard_cards(state, f.held_owner, f.held);
    }
    state.pending.clear();
    state.queued.clear();
}

/// The number of leading `Require`s (`can_start` checks them before the effect starts).
fn requires(source: &Source) -> u8 {
    ops(source)
        .iter()
        .take_while(|op| matches!(op, Op::Require(_) | Op::FirstTurnSupporter))
        .count() as u8
}

/// Powerglass: at the end of the current player's turn, each working Tool of their Active with an
/// `EndOfTurnActive` program that can start runs, one frame at a time in the order attached
/// (`TurnFlags::end_of_turn_tools` counts the Tools already asked). True if one started.
pub(crate) fn end_of_turn_tool(state: &mut State, rng: &mut ChaCha8Rng) -> bool {
    let owner = state.current;
    if !passive::tools_work(state) {
        return false;
    }
    loop {
        let i = state.flags.end_of_turn_tools as usize;
        let active = state.players[owner].active.as_ref();
        let Some(tool) = active.and_then(|m| m.tools.get(i).copied()) else {
            return false;
        };
        state.flags.end_of_turn_tools += 1;
        let Some(e) = rule_effect(tool).filter(|e| e.trigger == Trigger::EndOfTurnActive) else {
            continue;
        };
        let source = Source::Trainer(tool);
        if can_start(state, owner, &source, &e.ops) {
            start(state, rng, owner, source);
            return true;
        }
    }
}

/// Pushes a new frame for `source` and runs it, past the `Require`s `can_start` checked.
pub(crate) fn start(state: &mut State, rng: &mut ChaCha8Rng, owner: usize, source: Source) {
    push_frame(state, owner, source);
    frame(state).pc = requires(&source);
    run(state, rng);
}

/// Records an Ability use: the turn it was used (the once-per-turn check reads it), its name
/// limit and the log event.
pub(crate) fn mark_used(state: &mut State, owner: usize, slot: Slot, c: CardId, index: u8) {
    let turn = state.turn;
    let mon = state.players[owner].slot_mut(slot).expect("in play");
    mon.ability_used_turn[index as usize] = turn;
    let limit = match ability_trigger(c, index) {
        Some(
            Trigger::Activated { name_limit, .. }
            | Trigger::OnBenchFromHand { name_limit }
            | Trigger::OnEvolveFromHand { name_limit }
            | Trigger::FromHand { name_limit },
        ) => name_limit,
        _ => None,
    };
    if let Some(name) = limit {
        state.flags.ability_names_used.push(name.to_string());
    }
    push_event(
        state,
        public_event(EventKind::Ability, owner, Some(c), index as i16),
    );
}

/// Pushes a paused frame for an `OnBenchFromHand` / `OnEvolveFromHand` / `OnMove` Ability; the
/// owner answers `Yes` or `Done`.
pub(crate) fn offer(state: &mut State, owner: usize, source: Source) {
    push_frame(state, owner, source);
    frame(state).offer = true;
    state.pending.push(Pending {
        player: owner,
        decision: Decision::Effect,
    });
}

/// `Yes` to the Ability offered by the top frame: like `start`, its leading `Require`s were
/// checked when it was offered; it is marked used and starts.
fn accept_offer(state: &mut State) {
    let f = frame(state);
    let (owner, source) = (f.owner, f.source);
    let Source::Ability { slot, card, index } = source else {
        unreachable!("only Abilities are offered")
    };
    f.offer = false;
    f.pc = requires(&source);
    // Flygon: the offer was the "you may"; its program's leading `MayFor` asks only on its Knock
    // Out frame.
    if ability_trigger(card, index) == Some(Trigger::OnEvolveOrKnockedOut) {
        f.pc += 1;
    }
    mark_used(state, owner, slot, card, index);
}

/// Answer to `Decision::Effect` (already popped), then the program continues.
pub(crate) fn apply(state: &mut State, rng: &mut ChaCha8Rng, action: &Action) {
    let f = state.effects.last().expect("an effect is running");
    let (owner, source) = (f.owner, f.source);
    if let Some(before) = f.reflip {
        // Backtrack Badge: `Yes` puts the frame back before the coin op, which then flips again
        // (no new question: the Badge is used for the turn); `Done` goes on.
        let f = frame(state);
        f.reflip = None;
        if *action == Action::Yes {
            f.pc = before.pc;
            f.stopped = before.stopped;
            f.bonus = before.bonus;
            f.times = before.times;
            f.mode_end = before.mode_end;
            state.flags.coins_reflipped = true;
        }
        run(state, rng);
        return;
    }
    if f.offer {
        // `Done` declines; `Yes` uses the Ability (marks it used, then runs it).
        if *action == Action::Yes {
            accept_offer(state);
            run(state, rng);
        } else {
            state.effects.pop();
        }
        return;
    }
    if let Source::Rule(_, RuleStep::NextOnMove) = source {
        // The owner's pick among their `OnMove` Abilities: it is used at once, in place of this
        // frame (the others are offered again once it is over); `Done` uses none.
        state.effects.pop();
        let picked = move_offers(state)
            .into_iter()
            .find(|s| Action::ChooseCard(s.card()) == *action);
        match picked {
            Some(source) => {
                take_move_offer(state, source);
                push_frame(state, owner, source);
                accept_offer(state);
            }
            None => clear_move_offers(state),
        }
        run(state, rng);
        return;
    }
    let op = current_op(state);
    match (op, action) {
        // The chosen Knock Out reaction moves above this frame, which asks again after it.
        (Op::ChooseNextEffect, _) => apply_next_reaction(state, action),
        (Op::TakePrize, _) => {
            if apply_take_prize(state, action) {
                next_op(state);
            }
        }
        (
            Op::DiscardFromHand { .. }
            | Op::DiscardUpTo { .. }
            | Op::OppDiscards(_)
            | Op::OppDiscardsDownTo(_)
            | Op::OppHandToDeck(_)
            | Op::DiscardDownTo(_)
            | Op::FromOppHand { .. }
            | Op::HandToDeckTop
            | Op::SwitchHandWithTop
            | Op::HandToDeckBottomOne
            | Op::RevealFromHand { .. }
            | Op::HandIntoDeckUpTo { .. }
            | Op::TymeGuess
            | Op::MayDiscardHandForBonus(_)
            | Op::DrawUntil { .. },
            _,
        ) => hand::apply(state, rng, owner, op, action),
        (
            Op::Search { .. }
            | Op::SearchTimes { .. }
            | Op::SearchEach(_)
            | Op::HeldSearch { .. }
            | Op::HeldOneToHand
            | Op::DiscardedOneToHand
            | Op::HeldBasicsToOppBench
            | Op::SearchNamedLikeOpp
            | Op::HeldBackInOrder(_)
            | Op::LookTopTakeOne(_)
            | Op::MayHeldToHand(_)
            | Op::LookOppPrize
            | Op::TurnOppPrizeUp
            | Op::MaySwapHeldWithOppPrize
            | Op::MayPrizeUpBonus(_),
            _,
        ) => deck::apply(state, rng, owner, source, op, action),
        (
            Op::Gust
            | Op::GustBasic
            | Op::GustHpAtMost(_)
            | Op::OppChoosesNewActive
            | Op::SwitchMine(_)
            | Op::MaySwitchMine
            | Op::DiscardBenchToLimit
            | Op::DiscardToolsToLimit
            | Op::LockOppAttack
            | Op::SwapWithDiscard(_)
            | Op::DiscardTools { .. }
            | Op::MayShuffleThisIntoDeck
            | Op::MayDiscardStadium
            | Op::MayDiscardStadiumBonus(_)
            | Op::DiscardToolSpecialOrStadium
            | Op::MarkChosen { .. }
            | Op::ShuffleOppBenchedIntoDeck
            | Op::ShuffleMyBenchedIntoDeck
            | Op::ShuffleOppIntoDeck(_)
            | Op::KnockOutChosen(_)
            | Op::SwitchHealEx(_)
            | Op::SwitchMoveEnergy(_)
            | Op::ScoopUpChosen
            | Op::ScoopUpBench
            | Op::RecoverOne
            | Op::AskOppPrizes
            | Op::KeepOppBench(_)
            | Op::DiscardToolAndSpecialChosen,
            _,
        ) => board::apply(state, rng, owner, op, action),
        (
            Op::AttachFromHand { .. }
            | Op::HeldAttachTo(_)
            | Op::DiscardEnergyFrom(..)
            | Op::DiscardEnergyFromTimes(..)
            | Op::AttachFromDiscard { .. }
            | Op::AttachToEach { .. }
            | Op::DiscardEnergyThis { .. }
            | Op::EnergyToHand(_)
            | Op::EnergyToHandFrom(..)
            | Op::MayShuffleEnergyThis(_)
            | Op::MoveEnergy { .. }
            | Op::MoveEnergyAnyToThis(_)
            | Op::MoveEnergyAny(_)
            | Op::MoveEnergyToActive(_)
            | Op::MoveEnergyToOne { .. }
            | Op::MoveEnergyThisToNew
            | Op::MoveEnergySpreadToBench
            | Op::HeldAttachAny { .. }
            | Op::HeldAttachToOne { .. }
            | Op::MayDiscardEnergyFromMine(_)
            | Op::MayDiscardEnergyMineUpTo { .. }
            | Op::MayDiscardEnergyThis { .. }
            | Op::MayDiscardBenchEnergy { .. }
            | Op::OppEnergyToHand(_)
            | Op::DiscardEnergyFromHealed
            | Op::AttachAny { .. }
            | Op::AttachAnyTimes { .. }
            | Op::AttachOppDiscard { .. }
            | Op::OppAttachFromHand { .. }
            | Op::AttachToEachFromDeck(..),
            _,
        ) => attach::apply(state, rng, owner, op, action),
        (
            Op::Heal { .. }
            | Op::HealChosen { .. }
            | Op::MoveCounters { .. }
            | Op::PlaceCounters(..)
            | Op::CountersOn { .. }
            | Op::MultiplyCounters { .. }
            | Op::CountersOnChosen { .. }
            | Op::PlaceOwnCountersForDamage(_),
            _,
        ) => counters::apply(state, owner, op, action),
        (
            Op::DamageTo { .. }
            | Op::MayDiscardEnergyForBonus { .. }
            | Op::CopyAttack
            | Op::CopyBenchAttack(_)
            | Op::CopyOppActiveAttack(_)
            | Op::CopyHeldAttack
            | Op::UseOppSupporter
            | Op::CopyOppAnyAttack
            | Op::DamageToPer { .. }
            | Op::DamageToFlips { .. }
            | Op::DamageToByCounters(..)
            | Op::DamageRepeat { .. },
            _,
        ) => attack_damage::apply(state, rng, owner, op, action),
        (Op::MayFor { bonus, .. }, Action::Yes) => {
            let f = frame(state);
            f.bonus += bonus;
            f.may = true;
            next_op(state);
        }
        (Op::MayFor { ops, .. }, Action::Done) => {
            frame(state).pc += ops;
            next_op(state);
        }
        // Mode `i` runs, then `next_op` jumps past the last mode.
        (Op::ChooseMode(n), Action::ChooseNumber(i)) => {
            let f = frame(state);
            f.mode_end = f.pc + 1 + n;
            f.pc += 1 + i;
        }
        // 0: the first op, then a jump past the second; 1: the second only; 2: both in turn.
        (Op::ChooseOneOrBoth, Action::ChooseNumber(i)) => {
            let f = frame(state);
            if *i == 0 {
                f.mode_end = f.pc + 3;
            }
            f.pc += if *i == 1 { 2 } else { 1 };
        }
        (
            Op::RareCandy
            | Op::EvolveFromDeck(_)
            | Op::EvolveFromDeckWith(_)
            | Op::EvolveThisSkipFromDeck(_)
            | Op::EvolveEachFromDeck
            | Op::EvolveAgainFromDeck
            | Op::EvolveThisFromHand
            | Op::Devolve(_)
            | Op::DevolveChosenToHand(_),
            _,
        ) => evolve::apply(state, owner, op, action),
        (_, Action::Done) => next_op(state),
        (_, other) => unreachable!("{other:?} is not an option of {op:?}"),
    }
    run(state, rng);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cards::EnergyType;
    use crate::effects::{Cond, Count, MarkerKind};
    use crate::state::{Marker, Rotation, Slot};
    use crate::testing::{blank_state, energy, print};
    use rand::SeedableRng;

    /// A condition, the effect source, and a change that makes the condition hold.
    type Case = (Cond, Source, fn(&mut State));

    fn mon(set: &str, number: &str) -> InPlay {
        InPlay::new(print(set, number), 0)
    }

    /// Both players have only an active Charmander; player 0 owns the effect.
    fn base() -> State {
        let mut s = blank_state(3, 0);
        for pl in &mut s.players {
            pl.active = Some(mon("ASC", "20"));
        }
        s
    }

    fn active(s: &mut State, p: usize) -> &mut InPlay {
        s.players[p].active.as_mut().unwrap()
    }

    #[test]
    fn each_condition_turns_true_with_its_state() {
        let trainer = Source::Trainer(print("MEG", "131"));
        let attack = Source::Attack {
            card: print("ASC", "20"),
            index: 0,
        };
        let ability = Source::Ability {
            slot: Slot::Bench(0),
            card: print("ASC", "20"),
            index: 0,
        };
        let dark = Cond::ThisHasEnergy(EnergyType::Darkness);
        let tera_damaged = Cond::CountAtLeast(Count::DamageCounters(Target::MySubtype("Tera")), 1);
        // No condition holds on `base()`.
        let cases: Vec<Case> = vec![
            (Cond::MyHasBench, trainer, |s| {
                s.players[0].bench.push(mon("ASC", "20"))
            }),
            (Cond::OppHasBench, trainer, |s| {
                s.players[1].bench.push(mon("ASC", "20"))
            }),
            (Cond::MorePrizesThanOpp, trainer, |s| {
                s.players[0].prizes = vec![energy(EnergyType::Water); 2];
                s.players[1].prizes = vec![energy(EnergyType::Water); 1];
            }),
            (Cond::MyStage2InPlay, trainer, |s| {
                s.players[0].bench.push(mon("DRI", "42")) // Blaziken
            }),
            (Cond::OppActiveIsEx, trainer, |s| {
                s.players[1].active = Some(mon("SCR", "82")) // Lucario ex
            }),
            (Cond::OppPokemonHasEnergy, trainer, |s| {
                active(s, 1).energy.push(energy(EnergyType::Water))
            }),
            (Cond::MyPokemonHasDamage, trainer, |s| {
                active(s, 0).damage = 10
            }),
            (Cond::DeckNotEmpty, ability, |s| {
                s.players[0].deck.push(energy(EnergyType::Water))
            }),
            (dark, attack, |s| {
                active(s, 0).energy.push(energy(EnergyType::Darkness))
            }),
            (dark, ability, |s| {
                let mut m = mon("ASC", "20");
                m.energy.push(energy(EnergyType::Darkness));
                s.players[0].bench.push(m);
            }),
            (Cond::ThisHpAtMost(50), attack, |s| active(s, 0).damage = 30), // 80 HP Charmander
            (tera_damaged, trainer, |s| {
                let mut m = mon("TWM", "130"); // Dragapult ex, a Tera Pokémon
                m.damage = 10;
                s.players[0].bench.push(m);
            }),
        ];
        for (cond, source, make_true) in cases {
            let mut s = base();
            assert!(!holds(&s, 0, &source, cond), "{cond:?} holds too early");
            make_true(&mut s);
            assert!(holds(&s, 0, &source, cond), "{cond:?} does not hold");
        }

        // The wrong energy type, or a Trainer (no Pokémon of its own), never counts.
        let mut s = base();
        active(&mut s, 0).energy.push(energy(EnergyType::Fire));
        assert!(!holds(&s, 0, &attack, dark));
        active(&mut s, 0).energy.push(energy(EnergyType::Darkness));
        assert!(!holds(&s, 0, &trainer, dark));
    }

    /// Poké Vital A is not moved by `DiscardIntoDeck` and does not satisfy an `InZone` condition
    /// of the discard pile by itself; other Items do.
    #[test]
    fn poke_vital_a_stays_in_the_discard_pile() {
        let (vital, ball) = (print("SFA", "62"), print("MEG", "131"));
        let source = Source::Trainer(ball);
        let mut s = base();
        s.players[0].discard = vec![vital];
        let in_discard = Cond::InZone(Zone::Discard, Filter::Item);
        assert!(!holds(&s, 0, &source, in_discard));
        s.players[0].discard.push(ball);
        assert!(holds(&s, 0, &source, in_discard));

        let mut rng = ChaCha8Rng::seed_from_u64(0);
        deck::execute(&mut s, &mut rng, 0, Op::DiscardIntoDeck(Filter::Item));
        assert_eq!(s.players[0].discard, vec![vital]);
        assert_eq!(s.players[0].deck, vec![ball]);
    }

    /// No Colorless Pokémon prints a `FlipBranch` attack, so a Badge-holding Mega Kangaskhan ex runs
    /// Lilligant's Bemusing Aroma here as a copied attack would: `Yes` puts back `pc` and
    /// `mode_end`, and only the new coin's branch runs.
    #[test]
    fn backtrack_badge_reflips_a_flip_branch() {
        let mut s = base();
        let mut kangaskhan = mon("MEG", "104");
        kangaskhan.tools = vec![print("PBL", "74")];
        s.players[0].active = Some(kangaskhan);
        s.forced_coins = [true, false].into();
        let mut rng = ChaCha8Rng::seed_from_u64(0);
        let aroma = Source::Attack {
            card: print("BLK", "7"),
            index: 0,
        };
        start(&mut s, &mut rng, 0, aroma);
        assert_eq!(legal_actions(&s, 0), vec![Action::Yes, Action::Done]);
        s.pending.pop();
        apply(&mut s, &mut rng, &Action::Yes);
        assert!(s.effects.is_empty() && s.flags.coins_reflipped);
        // Tails: Confused, not the heads branch's Paralyzed and Poisoned.
        let theirs = s.players[1].active.as_ref().unwrap();
        assert_eq!(theirs.rotation, Some(Rotation::Confused));
        assert!(!theirs.poisoned);
    }

    #[test]
    #[should_panic(expected = "only allowed at the start")]
    fn require_after_other_ops_panics() {
        let mut rng = ChaCha8Rng::seed_from_u64(0);
        execute(&mut base(), &mut rng, 0, Op::Require(Cond::MyHasBench));
    }

    /// The backstop of `attach_from_hand`: a marked Pokémon gets nothing and the card stays.
    #[test]
    fn attach_from_hand_leaves_the_card_with_a_marked_target() {
        let mut s = base();
        let water = energy(EnergyType::Water);
        s.players[0].hand = vec![water];
        let turn = s.turn;
        active(&mut s, 0).markers.push(Marker {
            kind: MarkerKind::NoEnergyFromHand,
            turn,
        });
        attach_from_hand(&mut s, 0, water, Slot::Active);
        assert_eq!(s.players[0].hand, vec![water]);
        assert!(active(&mut s, 0).energy.is_empty());
        // Unmarked, it attaches.
        active(&mut s, 0).markers.clear();
        attach_from_hand(&mut s, 0, water, Slot::Active);
        assert!(s.players[0].hand.is_empty());
        assert_eq!(active(&mut s, 0).energy, vec![water]);
    }
}
