//! Main phase: draw at turn start, bench, Trainers, energy, evolution, retreat, end of turn.

use std::iter;
use std::mem::{replace, take};

use rand_chacha::ChaCha8Rng;

use super::checkup::flip_coin;
use super::effect::{
    ability_trigger, active_benched, attach_from_hand, can_start, counters_on_evolve,
    discard_in_play, discard_tool, knocks_itself_out, mark_used, offer, program, push_frame, start,
    trainer_trigger,
};
use super::knockout::resolve_knockouts;
use super::{MAX_TURNS, attack, bench, energy, marker, passive, setup::remove_from_hand};
use crate::actions::Action;
use crate::cards::{CardId, EnergyType, Half, Stage, Supertype, card, other_half};
use crate::effects::{Filter, MarkerKind, Op, Passive, Trigger, rule_effect};
use crate::state::{
    Decision, EventKind, GameResult, InPlay, Pending, Rotation, RuleStep, Slot, Source, State,
    TurnFlags, TurnStep, public_event, push_event,
};

/// The turn ends (before the Pokémon Checkup, a phase of its own): its Knock Outs are what "during
/// your opponent's last turn" means for the next player.
pub(crate) fn close_turn(state: &mut State) {
    end_of_turn_discards(state);
    // Ruling: Prizes taken at the Pokémon Checkup (after this) are not "during the turn": they
    // count for neither `prizes_taken_last` (Okidogi's Settle the Score) nor `ko_last_turn`.
    state.ko_last_turn = state.ko_this_turn;
    state.ko_cards_last = take(&mut state.ko_cards);
    state.ko_by_attack_last = state.ko_by_attack;
    state.ko_attack_cards_last = take(&mut state.ko_attack_cards);
    state.prizes_taken_last = state.prizes_taken_this_turn;
    state.attack_names_last[state.current] = take(&mut state.flags.attack_names);
    state.attacker_last[state.current] = state.flags.attacker.take();
    // Team damage cuts (Iron Defender) of this turn or earlier are spent.
    let turn = state.turn;
    for list in &mut state.team_takes_less {
        list.retain(|&(t, ..)| t > turn);
    }
}

/// "At the end of your turn" discards of the current player: a Technical Machine on their Pokémon
/// (its Tool effect works), and the hand when Amarys asked for it and it holds enough cards.
fn end_of_turn_discards(state: &mut State) {
    let cur = state.current;
    let bench = state.players[cur].bench.len();
    let slots = iter::once(Slot::Active).chain((0..bench).map(|i| Slot::Bench(i as u8)));
    for slot in slots.collect::<Vec<Slot>>() {
        let Some(mon) = state.players[cur].slot(slot) else {
            continue;
        };
        let tools = passive::tool_passives(state, mon);
        let gone: Vec<CardId> = (0..mon.tools.len())
            .filter(|&i| tools[i] == Some(Passive::ToolAttackUntilEndOfTurn))
            .map(|i| mon.tools[i])
            .collect();
        for t in gone {
            discard_tool(state, cur, slot, t);
        }
    }
    if let Some(n) = state.flags.discard_hand_at_end
        && state.players[cur].hand.len() >= n as usize
    {
        for c in take(&mut state.players[cur].hand) {
            state.players[cur].discard.push(c);
            push_event(state, public_event(EventKind::Discard, cur, Some(c), 0));
        }
    }
}

/// Next turn: swap players, reset flags, drop old markers, draw. An empty deck loses.
pub(crate) fn start_turn(state: &mut State) {
    state.turn += 1;
    if state.turn > MAX_TURNS {
        state.result = Some(GameResult::Tie);
        state.truncated = true;
        return;
    }
    state.current = 1 - state.current;
    state.flags = TurnFlags::default();
    marker::expire(state);
    // Knock Outs at the Checkup were not during the turn: `close_turn` already took the record.
    state.ko_this_turn = [false; 2];
    state.ko_cards = Default::default();
    state.ko_by_attack = [false; 2];
    state.ko_attack_cards = Default::default();
    state.prizes_taken_this_turn = [0; 2];
    state.actions_this_turn = 0;
    state.step = TurnStep::Main;
    let me = state.current;
    match state.players[me].take_top() {
        Some(c) => {
            state.players[me].hand.push(c);
            push_event(state, public_event(EventKind::Draw, me, None, 1));
        }
        None => state.result = Some(GameResult::Win(1 - me)),
    }
}

/// The only way a Pokemon reaches the bench after setup. Returns false if Risky Ruins knocked it out.
pub(crate) fn put_on_bench(state: &mut State, player: usize, mon: InPlay) -> bool {
    let top = *mon.cards.last().expect("in-play stack is never empty");
    state.players[player].bench.push(mon);
    push_event(state, public_event(EventKind::Bench, player, Some(top), 0));
    // Risky Ruins: 2 damage counters (no Weakness/Resistance) on a Basic non-Darkness Pokémon
    // benched during its owner's turn. Knockouts are resolved before anything else can trigger.
    let mut survived = true;
    let new = state.players[player].bench.last().expect("just pushed");
    if state
        .stadium
        .is_some_and(|(s, _)| card(s).name == "Risky Ruins")
        && state.turn > 0
        && player == state.current
        && passive::plays_as_basic(new)
        && !passive::types(state, new).contains(&EnergyType::Darkness)
    {
        let mon = state.players[player].bench.last_mut().expect("just pushed");
        mon.damage += 20;
        let mon = state.players[player].bench.last().expect("just pushed");
        survived = !passive::knocked_out(state, mon);
        // Only for a Knock Out: the process clears what an attack's hits recorded so far.
        if !survived {
            resolve_knockouts(state);
        }
    }
    survived
}

/// After card `c` was played from the hand to `slot`: offers each of its Abilities that triggers
/// then (`OnEvolveFromHand` when it evolved a Pokémon, else `OnBenchFromHand`), if the Ability
/// works there, its name limit is free and its conditions hold.
fn offer_abilities(state: &mut State, player: usize, slot: Slot, c: CardId, evolved: bool) {
    for index in 0..card(c).abilities.len() as u8 {
        let name_limit = match ability_trigger(c, index) {
            Some(Trigger::OnBenchFromHand { name_limit }) if !evolved => name_limit,
            Some(Trigger::OnEvolveFromHand { name_limit }) if evolved => name_limit,
            Some(Trigger::OnEvolveOrKnockedOut) if evolved => None,
            _ => continue,
        };
        if name_limit.is_some_and(|n| state.flags.ability_names_used.iter().any(|u| u == n))
            || !passive::abilities_on(state, player, slot)
        {
            continue;
        }
        let source = Source::Ability {
            slot,
            card: c,
            index,
        };
        let ops = program(&source).expect("an offered Ability has a program");
        if can_start(state, player, &source, ops) {
            offer(state, player, source);
        }
    }
}

/// Does the evolution card `c` evolve from the Pokémon `mon` (by name), and may it be put into
/// play so (`passive::may_enter_play`)?
pub(crate) fn evolves_onto(c: CardId, mon: &InPlay) -> bool {
    card(c).evolves_from.as_deref() == Some(mon.top().name.as_str())
        && passive::may_enter_play(c, None)
}

/// The one path for evolving (the Evolve action, Rare Candy, effects that evolve from the deck):
/// `c` goes on top of the Pokémon at (`player`, `slot`), which keeps its damage, Energy and Tool,
/// counts as put into play this turn, has fresh Abilities and loses its Special Conditions and
/// attack effects (`end_conditions_on_stage_change`); an Evolve event. `from_hand` offers the `OnEvolveFromHand` Abilities of `c` (unless
/// the lower HP knocks it out). Knockouts are the caller's: the Evolve action resolves them at
/// once, an effect at the end of its frame.
pub(crate) fn evolve(state: &mut State, player: usize, slot: Slot, c: CardId, from_hand: bool) {
    let turn = state.turn;
    let mon = state.players[player]
        .slot_mut(slot)
        .expect("evolves a Pokémon in play");
    mon.cards.push(c);
    mon.turn_played = turn;
    // A new card: its Abilities have not been used yet this turn, and an earlier move to the
    // Active Spot was the old card's (Gale Thrust).
    mon.ability_used_turn = [0; 2];
    mon.to_active_turn = 0;
    end_conditions_on_stage_change(state, player, slot, false);
    push_event(state, public_event(EventKind::Evolve, player, Some(c), 0));
    if from_hand {
        counters_on_evolve(state, player, slot);
    }
    let mon = state.players[player].slot(slot).expect("just evolved");
    if from_hand && !passive::knocked_out(state, mon) {
        offer_abilities(state, player, slot, c, true);
    }
}

/// The one path for what ends when the Pokémon at (`player`, `slot`) evolves or devolves (its top
/// card already changed): its Special Conditions, its markers, and the attacks it used (a new
/// Pokémon used none, "during your last turn" included). Evolving keeps a Trainer's
/// protection (`InPlay::end_attack_effects`); devolving (`devolve`) ends every marker
/// (`InPlay::clear_conditions`). Under Dizzying Valley (`passive::keeps_confusion`) a Confused
/// Pokémon stays Confused, with its Confusion damage counters. Every evolve and devolve path
/// calls this instead of clearing the conditions itself.
pub(crate) fn end_conditions_on_stage_change(
    state: &mut State,
    player: usize,
    slot: Slot,
    devolve: bool,
) {
    let keeps = passive::keeps_confusion(state);
    let mon = state.players[player].slot_mut(slot).expect("in play");
    let confused = keeps && mon.rotation == Some(Rotation::Confused);
    let counters = mon.confusion_counters;
    mon.used_attacks.clear();
    if devolve {
        mon.clear_conditions();
    } else {
        mon.end_attack_effects();
    }
    if confused {
        mon.set_rotation(Some(Rotation::Confused));
        mon.confusion_counters = counters;
    }
}

/// The index of the `FromHand` Ability of `c` the current player can use now (Talonflame ex):
/// its name limit is free and its conditions hold for the Bench slot it would take.
fn from_hand_ability(state: &State, c: CardId) -> Option<u8> {
    let player = state.current;
    let slot = Slot::Bench(state.players[player].bench.len() as u8);
    (0..card(c).abilities.len() as u8).find(|&index| {
        let Some(Trigger::FromHand { name_limit }) = ability_trigger(c, index) else {
            return false;
        };
        let source = Source::Ability {
            slot,
            card: c,
            index,
        };
        let ops = program(&source).expect("a FromHand Ability has a program");
        name_limit.is_none_or(|n| !state.flags.ability_names_used.iter().any(|u| u == n))
            && can_start(state, player, &source, ops)
    })
}

/// Distinct cards of the current player's hand that satisfy `keep`, in hand order (an iterator:
/// legal actions are listed on every decision, and an allocation costs more than the scan).
fn unique_in_hand(state: &State, keep: impl Fn(CardId) -> bool) -> impl Iterator<Item = CardId> {
    let hand = &state.players[state.current].hand;
    hand.iter()
        .enumerate()
        .filter(move |&(i, &c)| keep(c) && !hand[..i].contains(&c))
        .map(|(_, &c)| c)
}

/// Item, Supporter and Stadium rules plus the card's leading `Require`s.
/// A Pokémon Tool is attached (`AttachTool`), never played.
fn can_play_trainer(state: &State, c: CardId) -> bool {
    let Some(e) = rule_effect(c) else {
        return false;
    };
    let (d, me) = (card(c), state.current);
    // A fossil (an Item with a passive rule) is played with `PlayBasic`, not as a Trainer.
    let allowed = if d.has_subtype("Item") {
        e.trigger == Trigger::Play
            && state.item_lock_turn[me] != state.turn
            && !passive::hand_locked(state, me, c)
    } else if d.has_subtype("Supporter") {
        e.trigger == Trigger::Play
            && state.flags.supporter.is_none()
            && state.supporter_lock_turn[me] != state.turn
            && (state.turn != 1 || e.ops.first() == Some(&Op::FirstTurnSupporter))
    } else if d.has_subtype("Stadium") {
        // A Legendary Stadium is played from its left half, together with a right half in hand.
        let halves = match d.half {
            None => true,
            Some(Half::Left) => other_half(c).is_some_and(|r| state.players[me].hand.contains(&r)),
            Some(Half::Right) => false,
        };
        // Ange Floette goes over a Prism Tower, also right after another Stadium was played.
        let replaced = match e.trigger {
            Trigger::Passive(Passive::StadiumReplaces { replaces, .. }) => Some(replaces),
            _ => None,
        };
        let room = match replaced {
            Some(name) => state.stadium.is_some_and(|(s, _)| card(s).name == name),
            None => {
                !state.flags.stadium_played
                    && state.stadium.is_none_or(|(s, _)| card(s).name != d.name)
            }
        };
        halves
            && !passive::hand_locked(state, me, c)
            && state.stadium_lock_turn[me] != state.turn
            && room
    } else {
        false
    };
    // A Stadium with an action runs nothing when played, so it has no play condition.
    let on_play = e.trigger != Trigger::StadiumAction;
    allowed && (!on_play || can_start(state, me, &Source::Trainer(c), &e.ops))
}

/// `UseStadium` is legal once per player per turn when the Stadium in play has an action
/// whose conditions hold for the current player (the Stadium's owner does not matter).
fn can_use_stadium(state: &State) -> bool {
    let Some((s, _)) = state.stadium else {
        return false;
    };
    if state.flags.stadium_used {
        return false;
    }
    match rule_effect(s) {
        Some(e) if e.trigger == Trigger::StadiumAction => {
            can_start(state, state.current, &Source::Trainer(s), &e.ops)
        }
        _ => false,
    }
}

/// The current player's Active (if any), then the Bench slots.
fn in_play_slots(state: &State) -> impl Iterator<Item = Slot> {
    let p = &state.players[state.current];
    let active = p.active.as_ref().map(|_| Slot::Active);
    let bench = (0..p.bench.len()).map(|i| Slot::Bench(i as u8));
    active.into_iter().chain(bench)
}

/// Distinct energy ids attached to the active Pokémon.
fn attached_energy(state: &State) -> Vec<CardId> {
    let mut out: Vec<CardId> = Vec::new();
    if let Some(active) = &state.players[state.current].active {
        for &e in &active.energy {
            if !out.contains(&e) {
                out.push(e);
            }
        }
    }
    out
}

pub(super) fn legal_actions(state: &State) -> Vec<Action> {
    // Room for a typical main phase, so the list rarely grows.
    let mut out = Vec::with_capacity(32);
    if state.step != TurnStep::Main || state.turn == 0 {
        return out;
    }
    if state.flags.attacks > 0 {
        // Festival Lead's second attack (`attack::attack_again`): the attacks and EndTurn only.
        attack::legal_actions(state, &mut out);
        out.push(Action::EndTurn);
        return out;
    }
    let me = &state.players[state.current];

    if me.bench.len() < passive::bench_limit(state, state.current) {
        // A Basic Pokémon, or a Pokémon whose Ability puts it onto the Bench (Talonflame ex).
        let benchable = |c| {
            (card(c).is_basic_pokemon() || from_hand_ability(state, c).is_some())
                && !passive::hand_locked(state, state.current, c)
                && passive::may_enter_play(c, None)
        };
        for c in unique_in_hand(state, benchable) {
            out.push(Action::PlayBasic(c));
        }
        // An Antique fossil is an Item: Itchy Pollen and Oceanic Curse stop it.
        let item_ok = state.item_lock_turn[state.current] != state.turn;
        let fossil = |c| {
            item_ok
                && passive::is_fossil(state, c)
                && !passive::hand_locked(state, state.current, c)
        };
        for c in unique_in_hand(state, fossil) {
            out.push(Action::PlayBasic(c));
        }
    }
    // Genesect's ACE Nullifier: no ACE SPEC card leaves the hand (play or attach).
    let locked = passive::ace_spec_locked(state, state.current);
    let allowed = |c: CardId| !(locked && card(c).is_ace_spec());
    for c in unique_in_hand(state, |c| {
        card(c).supertype == Supertype::Trainer && allowed(c)
    }) {
        if can_play_trainer(state, c) {
            out.push(Action::PlayTrainer(c));
        }
    }
    if !state.flags.energy_attached {
        for c in unique_in_hand(state, |c| {
            card(c).supertype == Supertype::Energy && allowed(c)
        }) {
            for target in in_play_slots(state) {
                let ok = me.slot(target).is_some_and(|m| energy::can_attach(c, m));
                if !ok || energy::hand_attach_blocked(state, state.current, target) {
                    continue;
                }
                out.push(Action::AttachEnergy { card: c, target });
            }
        }
    }
    // A Pokémon Tool is not an Item: Itchy Pollen does not stop it, Oceanic Curse does.
    let tool = |c: CardId| {
        card(c).has_subtype("Pokémon Tool")
            && allowed(c)
            && !passive::hand_locked(state, state.current, c)
    };
    for c in unique_in_hand(state, tool) {
        for target in in_play_slots(state) {
            let room = me.slot(target).is_some_and(|m| {
                m.tools.is_empty()
                    || m.tools.len() < passive::tool_limit(state, state.current, target)
            });
            if room {
                out.push(Action::AttachTool { card: c, target });
            }
        }
    }
    let evolutions = unique_in_hand(state, |c| {
        // `evolves_onto` checks it too; Rainbow DNA does not go through it.
        matches!(card(c).stage(), Some(Stage::Stage1 | Stage::Stage2))
            && passive::may_enter_play(c, None)
    });
    for c in evolutions {
        for target in in_play_slots(state) {
            let mon = me.slot(target).expect("slot is in play");
            if state.evolve_lock_turn[state.current] != state.turn
                && !passive::hand_locked(state, state.current, c)
                && passive::evolve_window(state, mon)
                && (evolves_onto(c, mon) || passive::rainbow_dna(state, state.current, target, c))
                && passive::may_evolve_now(state, mon, c)
            {
                out.push(Action::Evolve { card: c, target });
            }
        }
    }
    ability_actions(state, &mut out);
    // A fossil alone in its stack may be discarded from play (`UseAbility` index 1).
    for slot in in_play_slots(state) {
        let mon = me.slot(slot).expect("slot is in play");
        if mon.cards.len() == 1 && passive::is_fossil(state, mon.top_card()) {
            out.push(Action::UseAbility { slot, index: 1 });
        }
    }
    if can_use_stadium(state) {
        out.push(Action::UseStadium);
    }
    if let Some(active) = &me.active
        && !state.flags.retreated
        && active.rotation != Some(Rotation::Asleep)
        && !matches!(active.rotation, Some(Rotation::Paralyzed { .. }))
        && !marker::has(active, state.turn, MarkerKind::CantRetreat)
        && !(active.poisoned && state.poison_retreat_lock_turn[state.current] == state.turn)
        && !passive::is_fossil(state, active.top_card())
        && energy::count(state, state.current, active, Filter::Energy)
            >= passive::retreat_cost(state, state.current, Slot::Active) as u16
    {
        for to in 0..me.bench.len() {
            out.push(Action::Retreat { to: to as u8 });
        }
    }
    attack::legal_actions(state, &mut out);
    out.push(Action::EndTurn);
    out
}

pub(super) fn payment_actions(state: &State) -> Vec<Action> {
    attached_energy(state)
        .into_iter()
        .map(Action::ChooseCard)
        .collect()
}

/// Main-phase action (no decision is open).
pub(super) fn apply(state: &mut State, rng: &mut ChaCha8Rng, action: &Action) {
    let cur = state.current;
    // A Trainer card from the hand: Seismitoad's coin may discard it instead.
    let trainer = match action {
        Action::PlayTrainer(c) | Action::AttachTool { card: c, .. } => Some(*c),
        Action::PlayBasic(c) if passive::fossil_hp(*c).is_some() => Some(*c),
        _ => None,
    };
    if let Some(c) = trainer
        && trainer_coin_stops(state, rng, c)
    {
        return;
    }
    match action {
        Action::PlayBasic(c) => {
            let from_hand = from_hand_ability(state, *c).filter(|_| !card(*c).is_basic_pokemon());
            remove_from_hand(state, cur, *c);
            let survived = put_on_bench(state, cur, InPlay::new(*c, state.turn));
            if let Some(index) = from_hand {
                // Using the Ability benches the card: no offer, the card is shown (public events).
                let slot = Slot::Bench(state.players[cur].bench.len() as u8 - 1);
                mark_used(state, cur, slot, *c, index);
            } else if survived && !state.is_over() {
                let slot = Slot::Bench(state.players[cur].bench.len() as u8 - 1);
                offer_abilities(state, cur, slot, *c, false);
            }
        }
        Action::UseAbility { slot, index } => use_ability(state, rng, *slot, *index),
        Action::PlayTrainer(c) => play_trainer(state, rng, *c),
        Action::UseStadium => {
            let (s, _) = state.stadium.expect("UseStadium needs a Stadium");
            state.flags.stadium_used = true;
            push_event(state, public_event(EventKind::UseStadium, cur, Some(s), 0));
            start(state, rng, cur, Source::Trainer(s));
        }
        Action::AttachEnergy { card, target } => {
            attach_from_hand(state, cur, *card, *target);
            state.flags.energy_attached = true;
            attach_trigger(state, rng, *card, *target);
            // Jet Energy: attached to a Benched Pokémon, it switches in.
            let jet = matches!(
                rule_effect(*card).map(|e| e.trigger),
                Some(Trigger::Passive(Passive::SwitchOnBenchAttach))
            );
            if let (true, Slot::Bench(i)) = (jet, *target) {
                swap_active(state, cur, i);
                let top = state.players[cur].active.as_ref().map(|m| m.top_card());
                push_event(state, public_event(EventKind::Switch, cur, top, 0));
            }
            // Gnawing Curse may have Knocked it Out.
            if state.effects.is_empty() {
                resolve_knockouts(state);
            }
        }
        Action::AttachTool { card, target } => {
            remove_from_hand(state, cur, *card);
            if let Some(mon) = state.players[cur].slot_mut(*target) {
                mon.tools.push(*card);
            }
            push_event(state, public_event(EventKind::Attach, cur, Some(*card), 0));
        }
        Action::Evolve { card, target } => {
            remove_from_hand(state, cur, *card);
            evolve(state, cur, *target, *card, true);
            // A Stage 2 under Gravity Mountain may have less HP than the damage it carries.
            resolve_knockouts(state);
        }
        Action::Retreat { to } => start_retreat(state, rng, *to),
        Action::Attack(i) => {
            let active = state.players[cur].active.as_ref().expect("attacker exists");
            let (text_card, index) = attack::attack_list(state, cur, active)[*i as usize];
            attack::begin_attack(state, rng, text_card, index)
        }
        Action::AttackWith { bench, index } => attack::apply_with(state, rng, *bench, *index),
        Action::EndTurn => state.step = TurnStep::Checkup,
        _ => {}
    }
}

/// A Special Energy attached from the hand runs its `OnAttach` program when the Pokémon has
/// that type.
fn attach_trigger(state: &mut State, rng: &mut ChaCha8Rng, c: CardId, target: Slot) {
    let cur = state.current;
    let Some(Trigger::OnAttach(t)) = rule_effect(c).map(|e| e.trigger) else {
        return;
    };
    let mon = state.players[cur].slot(target);
    let typed = mon.is_some_and(|m| t.is_none_or(|t| passive::types(state, m).contains(&t)));
    if typed {
        start(state, rng, cur, Source::Trainer(c));
    }
}

fn use_ability(state: &mut State, rng: &mut ChaCha8Rng, slot: Slot, index: u8) {
    let cur = state.current;
    let c = *state.players[cur]
        .slot(slot)
        .expect("in play")
        .cards
        .last()
        .expect("non-empty");
    if index == 1 && passive::fossil_hp(c).is_some() {
        // The fossil leaves play by its owner's choice, then promotion or a loss.
        discard_in_play(state, cur, slot);
        resolve_knockouts(state);
        return;
    }
    mark_used(state, cur, slot, c, index);
    start(
        state,
        rng,
        cur,
        Source::Ability {
            slot,
            card: c,
            index,
        },
    );
}

/// `UseAbility` for every Activated Ability of the current player's Pokémon that can be used now.
fn ability_actions(state: &State, out: &mut Vec<Action>) {
    let me = &state.players[state.current];
    for slot in in_play_slots(state) {
        let mon = me.slot(slot).expect("slot is in play");
        let c = *mon.cards.last().expect("non-empty");
        for index in 0..mon.top().abilities.len().min(2) as u8 {
            let Some(Trigger::Activated {
                once_per_turn,
                name_limit,
            }) = ability_trigger(c, index)
            else {
                continue;
            };
            if !passive::abilities_on(state, state.current, slot) {
                continue;
            }
            let source = Source::Ability {
                slot,
                card: c,
                index,
            };
            let fresh = !once_per_turn || mon.ability_used_turn[index as usize] != state.turn;
            let free =
                name_limit.is_none_or(|n| !state.flags.ability_names_used.iter().any(|u| u == n));
            let ops = program(&source).expect("an Activated Ability has a program");
            // Damp: an Ability that Knocks its own Pokémon Out is off.
            if knocks_itself_out(ops) && passive::self_ko_blocked(state) {
                continue;
            }
            if fresh && free && can_start(state, state.current, &source, ops) {
                out.push(Action::UseAbility { slot, index });
            }
        }
    }
}

/// The Stadium `c` of `owner` leaves play: it goes to their discard pile with its other half, if it
/// has one (a Legendary Stadium), a Discard event each.
pub(crate) fn stadium_to_discard(state: &mut State, c: CardId, owner: usize) {
    for half in iter::once(c).chain(other_half(c)) {
        state.players[owner].discard.push(half);
        push_event(
            state,
            public_event(EventKind::Discard, owner, Some(half), 0),
        );
    }
}

/// Seismitoad's Quaking Fist (`State::trainer_coin_turn`): in the turn it covers, a Trainer card
/// the current player tries to play from their hand costs a coin. Tails: it goes to the discard
/// pile instead (a Legendary Stadium with its other half), with no effect, and it was not played:
/// the turn's Supporter or Stadium is not used up, so another one may be tried. Returns true then.
fn trainer_coin_stops(state: &mut State, rng: &mut ChaCha8Rng, c: CardId) -> bool {
    let cur = state.current;
    if state.trainer_coin_turn[cur] != state.turn || flip_coin(state, rng, cur) {
        return false;
    }
    for half in iter::once(c).chain(other_half(c)) {
        remove_from_hand(state, cur, half);
        state.players[cur].discard.push(half);
        push_event(state, public_event(EventKind::Discard, cur, Some(half), 0));
    }
    true
}

/// Items and Supporters go to the discard at once, a Stadium replaces the one in play.
fn play_trainer(state: &mut State, rng: &mut ChaCha8Rng, c: CardId) {
    let cur = state.current;
    // A Legendary Stadium's left half brings its right half from the hand.
    for half in iter::once(c).chain(other_half(c)) {
        remove_from_hand(state, cur, half);
        push_event(
            state,
            public_event(EventKind::PlayTrainer, cur, Some(half), 0),
        );
    }
    let mut old_owner = None;
    if card(c).has_subtype("Stadium") {
        old_owner = state.stadium.take().map(|(old, owner)| {
            stadium_to_discard(state, old, owner);
            owner
        });
        state.stadium = Some((c, cur));
        state.flags.stadium_played = true;
        // "Once during each player's turn" counts per Stadium: the new one is unused.
        state.flags.stadium_used = false;
    } else {
        state.players[cur].discard.push(c);
        if card(c).has_subtype("Supporter") {
            state.flags.supporter = Some(c);
        }
    }
    // An activated Stadium runs its program on `UseStadium`; a passive one is read from the board.
    // A Stadium that lowers HP can knock Pokémon out at once (a different Stadium may have lifted it).
    if trainer_trigger(c) == Some(Trigger::Play) {
        start(state, rng, cur, Source::Trainer(c));
    } else if card(c).has_subtype("Stadium") {
        resolve_knockouts(state);
    }
    // The Bench limit may have dropped (Area Zero Underdepths left play): its owner discards first.
    if let Some(owner) = old_owner {
        bench::enforce_bench_limits(state, owner);
    }
}

/// Retreat Cost is paid in units, card by card; a card may pay more than is left. Nothing to
/// choose with a cost of 0, one distinct card, or exactly as many units as the cost.
fn start_retreat(state: &mut State, rng: &mut ChaCha8Rng, to: u8) {
    let cur = state.current;
    // Slimy Sliding: on tails nothing is paid and nobody is switched, but the retreat is used.
    if passive::any_in_play(state, 1 - cur, Passive::OppRetreatCoin) && !flip_coin(state, rng, cur)
    {
        state.flags.retreated = true;
        return;
    }
    let active = state.players[cur].active.as_ref().expect("active exists");
    let cost = passive::retreat_cost(state, cur, Slot::Active);
    let units = energy::count(state, cur, active, Filter::Energy);
    if cost == 0 || attached_energy(state).len() == 1 || units == cost as u16 {
        // Discard the first cards until the cost is paid, each counted before it leaves.
        let mut left = cost;
        while left > 0 {
            let active = state.players[cur].active.as_ref().expect("active exists");
            let Some(&e) = active.energy.first() else {
                break;
            };
            left = left.saturating_sub(energy::card_units(state, cur, active, e).1);
            discard_energy(state, None);
        }
        finish_retreat(state, to);
    } else {
        state.pending.push(Pending {
            player: cur,
            decision: Decision::RetreatPayment {
                remaining: cost,
                to,
            },
        });
    }
}

/// Discards the active's energy `which`, or its first one when `None`.
fn discard_energy(state: &mut State, which: Option<CardId>) {
    let p = &mut state.players[state.current];
    let Some(active) = p.active.as_mut() else {
        return;
    };
    let pos = match which {
        Some(e) => active.energy.iter().position(|&x| x == e),
        None => Some(0),
    };
    if let Some(pos) = pos
        && pos < active.energy.len()
    {
        let e = active.energy.remove(pos);
        p.discard.push(e);
        let cur = state.current;
        push_event(state, public_event(EventKind::Discard, cur, Some(e), 0));
    }
}

/// Swaps the player's Active with Bench `to`; the one going to the Bench loses its conditions and
/// attack effects (`InPlay::end_attack_effects`).
pub(super) fn swap_active(state: &mut State, player: usize, to: u8) {
    let turn = state.turn;
    let p = &mut state.players[player];
    let mut old = p.active.take().expect("active exists");
    old.end_attack_effects();
    let mut new = replace(&mut p.bench[to as usize], old);
    new.to_active_turn = turn;
    p.active = Some(new);
    // An Ability waiting for the attack to end (`damage::react`) follows its Pokémon.
    for (owner, source) in &mut state.queued {
        if *owner == player
            && let Source::Ability { slot, .. } = source
        {
            *slot = match *slot {
                Slot::Active => Slot::Bench(to),
                Slot::Bench(i) if i == to => Slot::Active,
                other => other,
            };
        }
    }
    after_swap(state, player, Some(to));
}

/// The one hook of a move between the Bench and the Active Spot, called by its only two paths
/// (`swap_active`, and `knockout::apply_promote` with `benched` = `None`): `player`'s new Active,
/// and the old one now at Bench `benched`. Only during `player`'s turn: the opponent's Team
/// Rocket's Dugtrio and Magcargo answer the Active that went to the Bench at once, and each
/// `OnMove` Ability the move triggers is noted (`InPlay::move_offer`) to be offered after the frame
/// or action that moved it (`offer_on_move`), never in the middle of it.
pub(super) fn after_swap(state: &mut State, player: usize, benched: Option<u8>) {
    if state.current != player {
        return;
    }
    note_move(state, player, Slot::Active, true);
    if let Some(i) = benched {
        note_move(state, player, Slot::Bench(i), false);
        active_benched(state, player, Slot::Bench(i));
    }
}

/// Notes on `player`'s Pokémon the `OnMove` Abilities that the move of the Pokémon at `moved` (to
/// the Active Spot when `to_active`) triggers: its own, or one waiting for its name (Latios).
fn note_move(state: &mut State, player: usize, moved: Slot, to_active: bool) {
    let name = state.players[player]
        .slot(moved)
        .expect("moved")
        .top()
        .name
        .as_str();
    let bench = state.players[player].bench.len();
    for slot in iter::once(Slot::Active).chain((0..bench).map(|i| Slot::Bench(i as u8))) {
        let mon = state.players[player].slot_mut(slot).expect("in play");
        let c = mon.top_card();
        for index in 0..card(c).abilities.len().min(2) {
            if let Some(Trigger::OnMove {
                to_active: t,
                named,
            }) = ability_trigger(c, index as u8)
                && t == to_active
                && named.map_or(slot == moved, |n| n == name)
            {
                mon.move_offer[index] = true;
            }
        }
    }
}

/// The `OnMove` Abilities of the current player a move noted (`InPlay::move_offer`) that can be
/// used now: in its owner's turn, the Main step or right after the attack that ended it (its
/// Knock Outs over, before the end of the turn), while it works, unused this turn and its
/// conditions hold. Active first.
pub(crate) fn move_offers(state: &State) -> Vec<Source> {
    let me = state.current;
    let mut out = Vec::new();
    let after_attack = state.step == TurnStep::Checkup && state.flags.attacks > 0;
    if state.step != TurnStep::Main && !after_attack {
        return out;
    }
    let bench = state.players[me].bench.len();
    for slot in iter::once(Slot::Active).chain((0..bench).map(|i| Slot::Bench(i as u8))) {
        let Some(mon) = state.players[me].slot(slot) else {
            continue;
        };
        for index in 0..2u8 {
            let (c, used) = (mon.top_card(), mon.ability_used_turn[index as usize]);
            let source = Source::Ability {
                slot,
                card: c,
                index,
            };
            if mon.move_offer[index as usize]
                && used != state.turn
                && matches!(ability_trigger(c, index), Some(Trigger::OnMove { .. }))
                && passive::abilities_on(state, me, slot)
                && can_start(state, me, &source, program(&source).expect("has a program"))
            {
                out.push(source);
            }
        }
    }
    out
}

/// Forgets every `OnMove` Ability a move noted for the current player.
pub(crate) fn clear_move_offers(state: &mut State) {
    let p = &mut state.players[state.current];
    for mon in p.active.iter_mut().chain(&mut p.bench) {
        mon.move_offer = [false; 2];
    }
}

/// Forgets the noted `OnMove` Ability `source` (it is being used).
pub(crate) fn take_move_offer(state: &mut State, source: Source) {
    if let Source::Ability { slot, index, .. } = source
        && let Some(mon) = state.players[state.current].slot_mut(slot)
    {
        mon.move_offer[index as usize] = false;
    }
}

/// The one place an `OnMove` Ability is offered: from `rules::advance` once no effect or decision
/// is open, so after the frame or action that moved its Pokémon, never between turns (a promotion
/// after Pokémon Checkup). One that can be used is offered (`Yes` / `Done`); several go into one
/// decision where the owner picks the next one, or `Done` for none (`RuleStep::NextOnMove`). The
/// rest are forgotten. True if it asked.
pub(super) fn offer_on_move(state: &mut State) -> bool {
    let me = state.current;
    let offers = move_offers(state);
    match offers[..] {
        [] => {
            clear_move_offers(state);
            false
        }
        [source] => {
            clear_move_offers(state);
            offer(state, me, source);
            true
        }
        [first, ..] => {
            push_frame(state, me, Source::Rule(first.card(), RuleStep::NextOnMove));
            true
        }
    }
}

fn finish_retreat(state: &mut State, to: u8) {
    swap_active(state, state.current, to);
    state.flags.retreated = true;
    let cur = state.current;
    push_event(
        state,
        public_event(EventKind::Retreat, cur, None, to as i16),
    );
    // The Retreat Cost may have been Growing Grass Energy: less HP can Knock the Pokémon Out.
    resolve_knockouts(state);
}

/// Answer to `RetreatPayment`; the decision is already popped. The chosen card pays its units,
/// counted before it leaves.
pub(super) fn apply_payment(state: &mut State, remaining: u8, to: u8, action: &Action) {
    if let Action::ChooseCard(e) = action {
        let cur = state.current;
        let active = state.players[cur].active.as_ref().expect("active exists");
        let remaining = remaining.saturating_sub(energy::card_units(state, cur, active, *e).1);
        discard_energy(state, Some(*e));
        if remaining > 0 {
            state.pending.push(Pending {
                player: state.current,
                decision: Decision::RetreatPayment { remaining, to },
            });
        } else {
            finish_retreat(state, to);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::Game;
    use crate::testing::{blank_state, energy, print};

    /// A pre-damaged Pokémon benched under Risky Ruins during a running Poffin search is
    /// Knocked Out, the search finishes normally, and then the opponent takes the prize.
    #[test]
    fn risky_ruins_ko_during_an_effect_frame() {
        let (poffin, froakie) = (print("TEF", "144"), print("SCR", "39"));
        let water = energy(EnergyType::Water);
        let mut s = blank_state(3, 0);
        for pl in &mut s.players {
            pl.active = Some(InPlay::new(print("ASC", "20"), 0));
        }
        s.stadium = Some((print("MEG", "127"), 1));
        s.players[0].hand = vec![poffin];
        s.players[0].deck = vec![water, froakie, froakie, froakie];
        s.players[1].prizes = vec![water; 3];
        let before = s.cards_of(0).len();
        let mut game = Game::from_state(s, 1);

        game.step(&Action::PlayTrainer(poffin)).unwrap();
        game.step(&Action::ChooseCard(froakie)).unwrap();
        // Mid-frame: bench a Pokémon with 20 HP left (taken from the deck, so no card is added).
        let mut hurt = InPlay::new(game.state.players[0].deck.pop().unwrap(), 3);
        hurt.damage = hurt.printed_hp() - 20;
        assert!(!put_on_bench(&mut game.state, 0, hurt));
        assert_eq!(game.state.players[0].bench.len(), 1);
        assert_eq!(game.state.players[1].prizes.len(), 3);

        // The frame is still open and finishes normally; then the Prize card is taken.
        assert_eq!(game.state.effects.len(), 1);
        game.step(&Action::Done).unwrap();
        assert!(game.state.effects.is_empty() && game.state.pending.is_empty());
        assert_eq!(game.state.players[1].prizes.len(), 2);
        assert_eq!(game.state.players[0].bench.len(), 1);
        assert_eq!(game.state.cards_of(0).len(), before);
        assert_eq!(game.state.cards_of(1).len(), 1 + 3 + 1); // active, prizes, stadium
    }
}
