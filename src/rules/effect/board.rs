//! Board ops: switching Pokémon, Special Conditions, markers, Pokémon leaving play, Tools and the Stadium.

use std::iter::once;
use std::mem;

use rand_chacha::ChaCha8Rng;

use super::super::knockout::{check_prize_win, take_prizes};
use super::{
    EffectFrame, attack_name, attacker_slot, bench, blocked, choose, close_frames, discard_card,
    discard_tool, discard_tools, distinct, draw_cards, end_conditions_on_stage_change, energy,
    fits, floor, frame, heal, marker, next_op, over_tool_limit, passive, public_event, push_event,
    reachable, removable_cards, shuffle_deck, side_player, slot_actions, stadium_to_discard,
    swap_active, take, target_slots, this_slot,
};
use crate::actions::{Action, Side};
use crate::cards::{CardId, card};
use crate::effects::{Filter, MarkerKind, Op, Target, When, Zone};
use crate::state::{EventKind, Rotation, Slot, Source, Special, State, private_event};

/// The Benched Pokémon a gust op (`Gust`, `GustBasic`, `GustHpAtMost`) may switch in, before
/// shields.
fn gust_target(op: Op) -> Target {
    match op {
        Op::GustBasic => Target::OppBenchBasic,
        Op::GustHpAtMost(hp) => Target::OppBenchHpAtMost(hp),
        _ => Target::OppBench,
    }
}

/// Options of a board choice op right now.
pub(super) fn options(state: &State, f: &EffectFrame, op: Op) -> Vec<Action> {
    let me = &state.players[f.owner];
    match op {
        // The opponent's Active attacks, unless the attack's effects can't reach it.
        Op::LockOppAttack if f.count == 0 && !blocked(state, f, 1 - f.owner, Slot::Active) => {
            let top = state.players[1 - f.owner].active.as_ref().map(|m| m.top());
            let count = top.map_or(0, |d| d.attacks.len() as u8);
            (0..count).map(Action::Attack).collect()
        }
        Op::LockOppAttack => Vec::new(),
        Op::MarkChosen { target, .. } if f.count == 0 => {
            slot_actions(target_slots(state, f.owner, target, |_| true))
        }
        // "Switch in 1 of your opponent's Benched Pokémon" is an effect on the chosen Pokémon
        // only: no shield on the Active stops it. A Trainer card may choose a Benched Pokémon its
        // shield covers, and is then blocked (`apply`); an attack or an Ability can't choose one
        // it can't reach.
        Op::Gust | Op::GustBasic | Op::GustHpAtMost(_) if f.count == 0 => {
            let slots = target_slots(state, f.owner, gust_target(op), |_| true);
            if matches!(f.source, Source::Trainer(_)) && !f.by_attack {
                slot_actions(slots)
            } else {
                slot_actions(reachable(state, f, slots))
            }
        }
        // A Benched Pokémon the attack's effects reach.
        Op::ShuffleOppBenchedIntoDeck if f.count == 0 => {
            let slots = target_slots(state, f.owner, Target::OppBench, |_| true);
            slot_actions(reachable(state, f, slots))
        }
        // One of my Benched Pokémon.
        Op::ShuffleMyBenchedIntoDeck if f.count == 0 => {
            slot_actions(target_slots(state, f.owner, Target::MyBench, |_| true))
        }
        // Any Pokémon of the target the attack's effects reach.
        Op::ShuffleOppIntoDeck(t) if f.count == 0 => {
            let slots = target_slots(state, f.owner, t, |_| true);
            slot_actions(reachable(state, f, slots))
        }
        // A forced choice: every Pokémon of the target, a shielded one too (it then stays).
        Op::KnockOutChosen(t) if f.count == 0 => {
            slot_actions(target_slots(state, f.owner, t, |_| true))
        }
        // The Benched Pokémon not chosen yet. A Bench of `n` or fewer: nothing to choose.
        Op::KeepOppBench(n) if f.chosen.len() < n as usize => {
            let bench = state.players[1 - f.owner].bench.len();
            let left = (0..bench as u8).map(Slot::Bench);
            let free = left.filter(|&s| !f.chosen.contains(&(1 - f.owner, s)));
            if bench <= n as usize {
                return Vec::new();
            }
            slot_actions(free.map(|s| (Side::Theirs, s)).collect())
        }
        Op::KeepOppBench(_) => Vec::new(),
        Op::SwitchMine(t) if f.count == 0 => {
            slot_actions(target_slots(state, f.owner, t, |_| true))
        }
        Op::SwitchHealEx(_) if f.count == 0 => {
            slot_actions(target_slots(state, f.owner, Target::MyBench, |_| true))
        }
        // The Benched Pokémon to switch in, then an Energy card of the one that went to the Bench.
        Op::SwitchMoveEnergy(any) => match f.target {
            None => slot_actions(target_slots(state, f.owner, Target::MyBench, |_| true)),
            Some((p, s)) if any || f.count == 0 => {
                let benched = state.players[p].slot(s).expect("in play");
                let active = state.players[p].active.as_ref().expect("switched in");
                // Team Rocket's Energy goes only onto a Team Rocket's Pokémon.
                let onto_active = |e| energy::can_attach(e, active);
                choose(distinct(&benched.energy, onto_active), any)
            }
            Some(_) => Vec::new(),
        },
        Op::MaySwitchMine if f.count == 0 => {
            let mut out = slot_actions(target_slots(state, f.owner, Target::MyBench, |_| true));
            if !out.is_empty() {
                out.push(Action::Done);
            }
            out
        }
        // After a knockout the opponent promotes anyway, so nothing is asked.
        Op::OppChoosesNewActive if f.count == 0 => {
            let opp = &state.players[1 - f.owner];
            if opp
                .active
                .as_ref()
                .is_some_and(|a| !passive::knocked_out(state, a))
                && !blocked(state, f, 1 - f.owner, Slot::Active)
            {
                slot_actions(target_slots(state, 1 - f.owner, Target::MyBench, |_| true))
            } else {
                Vec::new()
            }
        }
        // The Pokémon in the discard pile first, then the Pokémon it replaces (of the same kind).
        Op::SwapWithDiscard(filter) => match f.discarded {
            None => choose(
                distinct(&me.discard, |c| {
                    fits(filter, c) && passive::may_enter_play(c, Some(f.source))
                }),
                false,
            ),
            Some(_) if filter == Filter::BasicPokemon => {
                slot_actions(target_slots(state, f.owner, Target::MyBasic, |_| true))
            }
            Some(_) => slot_actions(target_slots(state, f.owner, Target::MyAny, |m| {
                passive::fits_mon(state, filter, m)
            })),
        },
        // A Pokémon with a Tool or Special Energy, then one of those cards; or the Stadium.
        Op::DiscardToolSpecialOrStadium => match f.target {
            None => {
                let slots = target_slots(state, f.owner, Target::OppAny, |m| {
                    !removable_cards(m).is_empty()
                });
                let mut out = slot_actions(reachable(state, f, slots));
                if let Some((stadium, _)) = state.stadium {
                    out.push(Action::ChooseCard(stadium));
                }
                out
            }
            Some((p, s)) => match state.players[p].slot(s) {
                Some(mon) => choose(distinct(&removable_cards(mon), |_| true), false),
                None => Vec::new(),
            },
        },
        // A Pokémon with a Tool, a pick at a time (then which Tool, if it has two); `Done` before
        // each pick, none left ends the op.
        Op::DiscardTools { max, target } if f.count < max => {
            if let Some((p, s)) = f.target {
                let tools = state.players[p].slot(s).map_or(&[][..], |m| &m.tools[..]);
                return choose(distinct(tools, |_| true), false);
            }
            // `Any` is both sides, mine first.
            let sides: &[Target] = match target {
                Target::Any => &[Target::MyAny, Target::OppAny],
                _ => &[target],
            };
            let mut slots = Vec::new();
            for &side in sides {
                slots.extend(target_slots(state, f.owner, side, |m| !m.tools.is_empty()));
            }
            // "Up to": `Done` once the floor of its source is discarded (`floor`).
            let mut out = slot_actions(reachable(state, f, slots));
            if !out.is_empty() && f.count >= floor(f, 0, max) {
                out.push(Action::Done);
            }
            out
        }
        Op::DiscardTools { .. } => Vec::new(),
        // The opponent answers (`chooser`).
        Op::AskOppPrizes if f.count == 0 => vec![Action::Yes, Action::Done],
        // A Pokémon of the opponent with a Tool or Special Energy, then which Tool if it has two
        // (`count` 0: no Tool discarded yet), then one of its Special Energy.
        Op::DiscardToolAndSpecialChosen => match f.target {
            None => {
                let slots = target_slots(state, f.owner, Target::OppAny, |m| {
                    !removable_cards(m).is_empty()
                });
                slot_actions(reachable(state, f, slots))
            }
            Some((p, s)) => match state.players[p].slot(s) {
                Some(mon) if f.count == 0 => choose(distinct(&mon.tools, |_| true), false),
                Some(mon) => {
                    let special = |&c: &CardId| fits(Filter::SpecialEnergy, c);
                    choose(distinct(&mon.energy, |c| special(&c)), false)
                }
                None => Vec::new(),
            },
        },
        Op::MayDiscardStadium | Op::MayDiscardStadiumBonus(_) if state.stadium.is_some() => {
            vec![Action::Yes, Action::Done]
        }
        Op::MayShuffleThisIntoDeck if f.count == 0 => vec![Action::Yes, Action::Done],
        // Milotic: none of the owner's Pokémon may go into their hand.
        Op::ScoopUpChosen | Op::ScoopUpBench
            if f.count == 0 && !passive::in_play_to_hand_locked(state, f.owner) =>
        {
            let target = match op {
                Op::ScoopUpBench => Target::MyBench,
                _ => Target::MyAny,
            };
            slot_actions(target_slots(state, f.owner, target, |_| true))
        }
        // The Active's Special Conditions: 0 Poisoned, 1 Burned, 2 Asleep / Confused / Paralyzed.
        Op::RecoverOne if f.count == 0 => match me.active.as_ref() {
            Some(m) => [m.poisoned, m.burned, m.rotation.is_some()]
                .iter()
                .enumerate()
                .filter(|&(_, &has)| has)
                .map(|(i, _)| Action::ChooseNumber(i as u8))
                .collect(),
            None => Vec::new(),
        },
        Op::DiscardBenchToLimit if bench::over_limit(state, f.owner) => {
            let slots = (0..me.bench.len()).map(|i| (Side::Mine, Slot::Bench(i as u8)));
            slot_actions(slots.collect())
        }
        // The Tools of the first Pokémon over its Tool limit; none: the op is done.
        Op::DiscardToolsToLimit => match over_tool_limit(state, f.owner).and_then(|s| me.slot(s)) {
            Some(mon) => choose(distinct(&mon.tools, |_| true), false),
            None => Vec::new(),
        },
        _ => Vec::new(),
    }
}

/// The Stadium in play goes to its owner's discard pile (a Discard event). Returns its owner.
fn take_stadium(state: &mut State) -> Option<usize> {
    let (c, owner) = state.stadium.take()?;
    stadium_to_discard(state, c, owner);
    Some(owner)
}

/// Swaps Bench `i` of `player` into the Active Spot and logs the new Active.
fn switch_in(state: &mut State, player: usize, i: u8) {
    swap_active(state, player, i);
    let top = state.players[player].active.as_ref().expect("swapped in");
    let event = public_event(EventKind::Switch, player, Some(top.top_card()), 0);
    push_event(state, event);
}

/// The one path for a Pokémon that leaves play to the discard pile without a Knock Out (no Prize
/// card): its Tools first (`discard_tool`), then its stack and Energy, a Discard event each. An
/// empty Active Spot is filled by `resolve_knockouts` (Jynx, Evil Incineration, a fossil, a Bench
/// over its limit).
pub(crate) fn discard_in_play(state: &mut State, player: usize, slot: Slot) {
    discard_tools(state, player, slot);
    let p = &mut state.players[player];
    let mon = match slot {
        Slot::Active => p.active.take(),
        Slot::Bench(i) => Some(p.bench.remove(i as usize)),
    };
    let Some(mon) = mon else {
        return;
    };
    let mut cards = mon.cards;
    cards.extend(mon.energy);
    for c in cards {
        discard_card(state, player, c);
    }
}

/// After the last choice of `KeepOppBench`: every Benched Pokémon of the opponent that was not
/// chosen and that the effect reaches, with everything on it, goes into their deck, which is
/// shuffled once (only when something moved).
fn shuffle_rest_of_opp_bench(state: &mut State, rng: &mut ChaCha8Rng, owner: usize) {
    let opp = 1 - owner;
    let f = state.effects.last().expect("an effect is running");
    let gone: Vec<usize> = (0..state.players[opp].bench.len())
        .filter(|&i| {
            let slot = Slot::Bench(i as u8);
            !f.chosen.contains(&(opp, slot)) && !blocked(state, f, opp, slot)
        })
        .collect();
    for &i in gone.iter().rev() {
        let mon = state.players[opp].bench.remove(i);
        let deck = &mut state.players[opp].deck;
        deck.extend(mon.cards);
        deck.extend(mon.energy);
        deck.extend(mon.tools);
    }
    if !gone.is_empty() {
        shuffle_deck(state, rng, opp);
    }
}

/// This Pokémon (the attacker, or the one with the Ability) and every card attached to it go into
/// the owner's deck, which is shuffled. An empty Active Spot is filled when the effect is over.
fn shuffle_this_into_deck(state: &mut State, rng: &mut ChaCha8Rng, owner: usize) {
    let slot = this_slot(state.effects.last().expect("an effect is running"));
    let me = &mut state.players[owner];
    let mon = match slot {
        Slot::Active => me.active.take(),
        Slot::Bench(i) => Some(me.bench.remove(i as usize)),
    };
    let mon = mon.expect("this Pokémon is in play");
    me.deck.extend(mon.cards);
    me.deck.extend(mon.energy);
    me.deck.extend(mon.tools);
    shuffle_deck(state, rng, owner);
}

/// This Pokémon (the Ability's holder) leaves play: its Energy, Tool and any cards under its top
/// card go to the owner's discard pile, and its top card goes on top of the owner's deck, where
/// the owner knows it is. An empty Active Spot is filled when the effect is over.
fn this_to_deck_top(state: &mut State, owner: usize) {
    let slot = this_slot(state.effects.last().expect("an effect is running"));
    discard_tools(state, owner, slot);
    let me = &mut state.players[owner];
    let mon = match slot {
        Slot::Active => me.active.take(),
        Slot::Bench(i) => Some(me.bench.remove(i as usize)),
    };
    let mon = mon.expect("this Pokémon is in play");
    let mut cards = mon.cards;
    let top = cards.pop().expect("a Pokémon has a card");
    for c in mon.energy.into_iter().chain(cards) {
        discard_card(state, owner, c);
    }
    state.players[owner].put_known_on_top(top);
    push_event(state, private_event(owner, top));
}

/// Each of the opponent's evolved Pokémon the effect reaches loses its top card into their deck
/// (one shuffle, only when a card moved). Like `Op::Devolve`: damage, Energy and Tool stay,
/// conditions and markers end, and a Pokémon with too much damage is Knocked Out after the effect.
fn devolve_opp(state: &mut State, rng: &mut ChaCha8Rng, owner: usize) {
    let opp = 1 - owner;
    let f = state.effects.last().expect("an effect is running");
    let bench = (0..state.players[opp].bench.len()).map(|i| Slot::Bench(i as u8));
    let slots: Vec<Slot> = once(Slot::Active)
        .chain(bench)
        .filter(|&slot| {
            let evolved = state.players[opp]
                .slot(slot)
                .is_some_and(|m| m.cards.len() > 1);
            evolved && !blocked(state, f, opp, slot)
        })
        .collect();
    for &slot in &slots {
        let mon = state.players[opp].slot_mut(slot).expect("in play");
        let top = mon.cards.pop().expect("an evolved Pokémon");
        // A different top card: its Abilities have not been used yet this turn.
        mon.ability_used_turn = [0; 2];
        state.players[opp].deck.push(top);
        end_conditions_on_stage_change(state, opp, slot, true);
    }
    if !slots.is_empty() {
        shuffle_deck(state, rng, opp);
    }
}

/// Each of the opponent's Pokémon the effect reaches with at most `n` HP left (also one that
/// already has none) is Knocked Out by the effect: damage = max HP, the Knock Out resolves after
/// the frame, like `Op::KnockOut`.
fn knock_out_each_hp_at_most(state: &mut State, owner: usize, n: u16) {
    let opp = 1 - owner;
    let f = state.effects.last().expect("an effect is running");
    let bench = (0..state.players[opp].bench.len()).map(|i| Slot::Bench(i as u8));
    let slots: Vec<Slot> = once(Slot::Active)
        .chain(bench)
        .filter(|&slot| {
            let left = state.players[opp]
                .slot(slot)
                .map(|m| passive::max_hp(state, m).saturating_sub(m.damage));
            left.is_some_and(|hp| hp <= n) && !blocked(state, f, opp, slot)
        })
        .collect();
    for slot in slots {
        let mon = state.players[opp].slot(slot).expect("in play");
        let hp = passive::max_hp(state, mon);
        state.players[opp].slot_mut(slot).expect("in play").damage = hp;
    }
}

/// The one path for a Special Condition. Asleep, Confused and Paralyzed replace each other;
/// Poisoned and Burned are independent and a second one changes nothing. A Condition event (who
/// = the Pokémon's owner) only when the Pokémon did not have that condition yet.
pub(crate) fn inflict(state: &mut State, player: usize, slot: Slot, s: Special) {
    // Only the Active Spot has Special Conditions (a Benched Attacking Pokémon: nothing).
    if slot != Slot::Active || passive::immune_to(state, player, slot, s) {
        return;
    }
    let turn = state.turn;
    let Some(mon) = state.players[player].slot_mut(slot) else {
        return;
    };
    let had = match s {
        Special::Poisoned => mon.poisoned,
        Special::Burned => mon.burned,
        Special::Asleep => mon.rotation == Some(Rotation::Asleep),
        Special::Confused => mon.rotation == Some(Rotation::Confused),
        Special::Paralyzed => matches!(mon.rotation, Some(Rotation::Paralyzed { .. })),
    };
    // A plain Poison or Confusion replaces one with more counters (`Op::ConditionCounters` sets
    // them again after its `Inflict`).
    match s {
        Special::Poisoned => {
            mon.poisoned = true;
            mon.poison_counters = 0;
        }
        Special::Burned => mon.burned = true,
        Special::Asleep => mon.set_rotation(Some(Rotation::Asleep)),
        Special::Confused => {
            mon.set_rotation(Some(Rotation::Confused));
            mon.confusion_counters = 0;
        }
        Special::Paralyzed => mon.set_rotation(Some(Rotation::Paralyzed { since_turn: turn })),
    }
    if !had {
        let event = public_event(EventKind::Condition, player, Some(mon.top_card()), s as i16);
        push_event(state, event);
    }
}

/// The turn `when` names, seen from the current turn.
fn marker_turn(state: &State, when: When) -> u16 {
    match when {
        When::OppNext => state.turn + 1,
        When::MyNext => state.turn + 2,
        When::ThisTurn => state.turn,
    }
}

/// After an effect took Prize cards: the shared win check; a finished game closes every frame
/// (`close_frames`).
fn end_if_won(state: &mut State, took: [bool; 2]) -> bool {
    if check_prize_win(state, took) {
        close_frames(state);
    }
    state.is_over()
}

/// A board op that needs no choice.
pub(super) fn execute(state: &mut State, rng: &mut ChaCha8Rng, owner: usize, op: Op) {
    match op {
        // Up to `n` Prize cards (one public Prizes event, like a Knock Out); the last one wins.
        Op::TakePrizes(n) => {
            let mut took = [false; 2];
            took[owner] = take_prizes(state, owner, n as usize);
            end_if_won(state, took);
        }
        Op::Mark { target, kind, when } => {
            let (player, slot) = match target {
                Target::This => (owner, this_slot(frame(state))),
                Target::OppActive => (1 - owner, Slot::Active),
                other => panic!("{other:?} gets no marker"),
            };
            let f = state.effects.last().expect("an effect is running");
            if !blocked(state, f, player, slot) {
                let turn = marker_turn(state, when);
                marker::place(state, player, slot, kind, turn);
            }
        }
        Op::InflictActives { special, except } => {
            for p in [owner, 1 - owner] {
                let hit = (state.players[p].active.as_ref())
                    .is_some_and(|a| !passive::types(state, a).contains(&except));
                if hit {
                    inflict(state, p, Slot::Active, special);
                }
            }
        }
        Op::RecoverThis => {
            let slot = this_slot(frame(state));
            if let Some(mon) = state.players[owner].slot_mut(slot) {
                mon.recover_all();
            }
        }
        Op::LockThisAttack | Op::LockThisAttackUntilLeaves => {
            let f = frame(state);
            let Source::Attack { card: c, index } = f.source else {
                panic!("only an attack locks itself")
            };
            let name = card(c).attacks[index as usize].name.as_str();
            let slot = this_slot(f);
            let turn = match op {
                Op::LockThisAttackUntilLeaves => marker::FOREVER,
                _ => marker_turn(state, When::MyNext),
            };
            marker::place(state, owner, slot, MarkerKind::CantUseAttack(name), turn);
        }
        Op::Inflict(special, target) => {
            let (player, slot) = match target {
                Target::OppActive => (1 - owner, Slot::Active),
                Target::This => (owner, this_slot(frame(state))),
                Target::MyActive => (owner, Slot::Active),
                Target::Attacker => match attacker_slot(state, owner) {
                    Some(found) => found,
                    None => return,
                },
                _ => panic!("only the Active Pokémon is afflicted"),
            };
            let f = state.effects.last().expect("an effect is running");
            if !blocked(state, f, player, slot) {
                inflict(state, player, slot, special);
            }
        }
        Op::ConditionCounters(special, n) => {
            let f = state.effects.last().expect("an effect is running");
            if blocked(state, f, 1 - owner, Slot::Active) {
                return;
            }
            let Some(mon) = state.players[1 - owner].active.as_mut() else {
                return;
            };
            match special {
                Special::Poisoned if mon.poisoned => mon.poison_counters = n,
                Special::Confused if mon.rotation == Some(Rotation::Confused) => {
                    mon.confusion_counters = n
                }
                _ => {}
            }
        }
        Op::InflictTwo(first, second) => {
            let f = state.effects.last().expect("an effect is running");
            if !blocked(state, f, 1 - owner, Slot::Active) {
                inflict(state, 1 - owner, Slot::Active, first);
                inflict(state, 1 - owner, Slot::Active, second);
            }
        }
        Op::LockItemsNextTurn => {
            let (opp, turn) = (1 - owner, state.turn + 1);
            state.item_lock_turn[opp] = turn;
            let event = public_event(EventKind::ItemLock, opp, None, turn as i16);
            push_event(state, event);
        }
        // No event: the observation shows these locks (`global` 25-28; the Poisoned retreat lock in
        // column 21).
        Op::LockStadiumsNextTurn => state.stadium_lock_turn[1 - owner] = state.turn + 1,
        Op::LockEvolveNextTurn => state.evolve_lock_turn[1 - owner] = state.turn + 1,
        Op::LockPoisonedRetreatNextTurn => {
            state.poison_retreat_lock_turn[1 - owner] = state.turn + 1;
        }
        Op::TrainerCoinNextTurn => state.trainer_coin_turn[1 - owner] = state.turn + 1,
        Op::LockSupportersNextTurn => state.supporter_lock_turn[1 - owner] = state.turn + 1,
        // No event: the observation shows it in column 22.
        Op::TeamTakesLessNextTurn(filter, n) => {
            let turn = state.turn;
            let mine = &mut state.team_takes_less[owner];
            mine.retain(|&(t, ..)| t > turn);
            mine.push((turn + 1, filter, n));
        }
        // Read by `passive::attack_cost`.
        Op::NoCostWhenAffected | Op::CostIfDamaged(_) => {}
        // Read by `attack::blocker`.
        Op::AttackFirstTurn | Op::CantUseIf(_) | Op::CantUseUnless(_) => {}
        Op::DevolveOpp => devolve_opp(state, rng, owner),
        // ponytail: only the opponent's Active and this Pokémon; the next card names its target.
        Op::DiscardPokemon(Target::OppActive) => {
            let f = state.effects.last().expect("an effect is running");
            if !blocked(state, f, 1 - owner, Slot::Active) {
                discard_in_play(state, 1 - owner, Slot::Active);
            }
        }
        Op::DiscardPokemon(Target::This) => {
            let slot = this_slot(frame(state));
            discard_in_play(state, owner, slot);
        }
        Op::DiscardPokemon(other) => panic!("{other:?} is not discarded from play"),
        // No event: the observation shows it in column 19.
        Op::TeamAttackLock { opp, max_energy } => {
            // The opponent's next turn is turn + 1, mine is turn + 2.
            let (player, turn) = if opp {
                (1 - owner, state.turn + 1)
            } else {
                (owner, state.turn + 2)
            };
            let locks = &mut state.attack_locks[player];
            locks.retain(|&(t, _)| t >= state.turn);
            locks.push((turn, max_energy));
        }
        Op::ShuffleThisIntoDeck => shuffle_this_into_deck(state, rng, owner),
        Op::ThisToDeckTop => this_to_deck_top(state, owner),
        // Milotic: the attacker stays.
        Op::ReturnThisToHand if passive::in_play_to_hand_locked(state, owner) => {}
        Op::ReturnThisToHand => {
            let me = &mut state.players[owner];
            let mon = me.active.take().expect("the attacker is Active");
            let mut cards = mon.cards;
            cards.extend(mon.energy);
            cards.extend(mon.tools);
            for c in cards {
                state.players[owner].hand.push(c);
                push_event(state, public_event(EventKind::ToHand, owner, Some(c), 0));
            }
        }
        Op::DiscardStadium => {
            take_stadium(state);
        }
        Op::SwitchThisToActive => {
            if let Slot::Bench(i) = this_slot(frame(state)) {
                switch_in(state, owner, i);
                // The Ability's Pokémon is in the Active Spot now.
                if let Source::Ability { slot, .. } = &mut frame(state).source {
                    *slot = Slot::Active;
                }
            }
        }
        Op::KnockOut(target) => {
            let (player, slot) = match target {
                Target::This => (owner, this_slot(frame(state))),
                Target::OppActive | Target::OppActiveBasic => (1 - owner, Slot::Active),
                Target::Attacker => match attacker_slot(state, owner) {
                    Some(found) => found,
                    None => return,
                },
                other => panic!("{other:?} is not Knocked Out by an effect"),
            };
            let f = state.effects.last().expect("an effect is running");
            let Some(mon) = state.players[player].slot(slot) else {
                return;
            };
            if blocked(state, f, player, slot)
                || (target == Target::OppActiveBasic && !passive::plays_as_basic(mon))
            {
                return;
            }
            let hp = passive::max_hp(state, mon);
            state.players[player]
                .slot_mut(slot)
                .expect("in play")
                .damage = hp;
        }
        Op::KnockOutEachHpAtMost(n) => knock_out_each_hp_at_most(state, owner, n),
        // Like `LockThisAttack`: the frame's attack, by name, on this Pokémon.
        Op::BoostThisAttack(n) => {
            let name = attack_name(state).expect("only an attack boosts itself");
            let (slot, turn) = (this_slot(frame(state)), marker_turn(state, When::MyNext));
            let kind = MarkerKind::AttackDealsMore(name, n);
            marker::place(state, owner, slot, kind, turn);
        }
        other => panic!("{other:?} is not interpreted yet"),
    }
}

/// An answer to a board choice op.
pub(super) fn apply(
    state: &mut State,
    rng: &mut ChaCha8Rng,
    owner: usize,
    op: Op,
    action: &Action,
) {
    match (op, action) {
        (Op::MarkChosen { kind, when, .. }, Action::ChooseSlot { side, slot }) => {
            let turn = marker_turn(state, when);
            marker::place(state, side_player(*side, owner), *slot, kind, turn);
            next_op(state);
        }
        (
            Op::Gust | Op::GustBasic | Op::GustHpAtMost(_),
            Action::ChooseSlot {
                slot: Slot::Bench(i),
                ..
            },
        ) => {
            let f = state.effects.last().expect("an effect is running");
            if blocked(state, f, 1 - owner, Slot::Bench(*i)) {
                // A Trainer chose a shielded Benched Pokémon: blocked, nothing moved, so the
                // effect ends like a gust with no target.
                frame(state).stopped = true;
            } else {
                switch_in(state, 1 - owner, *i);
            }
            frame(state).count += 1;
        }
        (
            Op::OppChoosesNewActive,
            Action::ChooseSlot {
                slot: Slot::Bench(i),
                ..
            },
        ) => {
            switch_in(state, 1 - owner, *i);
            frame(state).count += 1;
        }
        (
            Op::SwitchHealEx(amount),
            Action::ChooseSlot {
                slot: Slot::Bench(i),
                ..
            },
        ) => {
            switch_in(state, owner, *i);
            // The Pokémon that just went to the Bench sits where the new Active was.
            let benched = Slot::Bench(*i);
            let ex = state.players[owner]
                .slot(benched)
                .is_some_and(|m| m.top().has_subtype("ex"));
            if ex {
                heal(state, owner, benched, amount);
            }
            frame(state).count += 1;
        }
        (
            Op::SwitchMoveEnergy(_),
            Action::ChooseSlot {
                slot: Slot::Bench(i),
                ..
            },
        ) => {
            switch_in(state, owner, *i);
            // The Pokémon that just went to the Bench sits where the new Active was.
            frame(state).target = Some((owner, Slot::Bench(*i)));
        }
        (Op::SwitchMoveEnergy(_), Action::ChooseCard(e)) => {
            let (p, s) = frame(state).target.expect("the switch came first");
            let me = &mut state.players[p];
            let benched = me.slot_mut(s).expect("in play");
            let pos = benched.energy.iter().position(|x| x == e);
            benched.energy.remove(pos.expect("energy is attached"));
            me.active.as_mut().expect("new Active").energy.push(*e);
            push_event(state, public_event(EventKind::Attach, p, Some(*e), 0));
            frame(state).count += 1;
        }
        (
            Op::SwitchMine(_) | Op::MaySwitchMine,
            Action::ChooseSlot {
                slot: Slot::Bench(i),
                ..
            },
        ) => {
            switch_in(state, owner, *i);
            // The attacker left the Active Spot: what it discarded stays discarded.
            // ponytail: no card both discards Energy and switches itself yet; a copying
            // attack that does would need the attacker's identity recorded per card.
            state.reattach.clear();
            frame(state).count += 1;
        }
        (
            Op::DiscardBenchToLimit,
            Action::ChooseSlot {
                slot: Slot::Bench(i),
                ..
            },
        ) => {
            discard_in_play(state, owner, Slot::Bench(*i));
            frame(state).count += 1;
        }
        (Op::LockOppAttack, Action::Attack(i)) => {
            let opp = 1 - owner;
            let top = state.players[opp].active.as_ref().expect("an Active").top();
            let name = top.attacks[*i as usize].name.as_str();
            let turn = marker_turn(state, When::OppNext);
            marker::place(
                state,
                opp,
                Slot::Active,
                MarkerKind::CantUseAttack(name),
                turn,
            );
            next_op(state);
        }
        (Op::SwapWithDiscard(_), Action::ChooseCard(c)) => frame(state).discarded = Some(*c),
        (Op::SwapWithDiscard(_), Action::ChooseSlot { slot, .. }) => {
            // The card leaves the discard pile first; everything else on the Pokémon stays.
            let new = frame(state).discarded.expect("a Pokémon was chosen");
            take(state, owner, Zone::Discard, new);
            let mon = state.players[owner].slot_mut(*slot).expect("in play");
            let old = mem::replace(&mut mon.cards, vec![new])[0];
            state.players[owner].discard.push(old);
            push_event(state, public_event(EventKind::Discard, owner, Some(old), 0));
            next_op(state);
        }
        (Op::DiscardTools { .. }, Action::ChooseSlot { side, slot }) => {
            let p = side_player(*side, owner);
            match only_tool(state, p, *slot) {
                Some(t) => {
                    discard_tool(state, p, *slot, t);
                    frame(state).count += 1;
                }
                // Two Tools: which one goes is the next choice.
                None => frame(state).target = Some((p, *slot)),
            }
        }
        (Op::DiscardTools { .. }, Action::ChooseCard(c)) => {
            let (p, s) = frame(state).target.take().expect("a Pokémon was chosen");
            discard_tool(state, p, s, *c);
            frame(state).count += 1;
        }
        (Op::DiscardToolsToLimit, Action::ChooseCard(c)) => {
            let slot = over_tool_limit(state, owner).expect("a Pokémon is over its Tool limit");
            discard_tool(state, owner, slot, *c);
        }
        (Op::KnockOutChosen(_), Action::ChooseSlot { side, slot }) => {
            // Like `Op::KnockOut`: damage equal to its max HP; the Knock Out resolves after the frame.
            // A shielded Pokémon stays.
            let p = side_player(*side, owner);
            let mon = state.players[p]
                .slot(*slot)
                .expect("the chosen Pokémon is in play");
            let hp = passive::max_hp(state, mon);
            let f = state.effects.last().expect("an effect is running");
            if !blocked(state, f, p, *slot) {
                state.players[p].slot_mut(*slot).expect("in play").damage = hp;
            }
            next_op(state);
        }
        (Op::KeepOppBench(n), Action::ChooseSlot { slot, .. }) => {
            frame(state).chosen.push((1 - owner, *slot));
            if frame(state).chosen.len() == n as usize {
                shuffle_rest_of_opp_bench(state, rng, owner);
                next_op(state);
            }
        }
        (
            Op::ShuffleOppBenchedIntoDeck
            | Op::ShuffleOppIntoDeck(_)
            | Op::ShuffleMyBenchedIntoDeck,
            Action::ChooseSlot { slot, .. },
        ) => {
            // The Pokémon and every card on it, like `shuffle_this_into_deck`.
            let player = match op {
                Op::ShuffleMyBenchedIntoDeck => owner,
                _ => 1 - owner,
            };
            let mon = match slot {
                Slot::Active => state.players[player].active.take(),
                Slot::Bench(i) => Some(state.players[player].bench.remove(*i as usize)),
            };
            let mon = mon.expect("the chosen Pokémon is in play");
            let deck = &mut state.players[player].deck;
            deck.extend(mon.cards);
            deck.extend(mon.energy);
            deck.extend(mon.tools);
            shuffle_deck(state, rng, player);
            next_op(state);
        }
        (Op::ScoopUpChosen | Op::ScoopUpBench, Action::ChooseSlot { slot, .. }) => {
            let me = &mut state.players[owner];
            let mon = match slot {
                Slot::Active => me.active.take(),
                Slot::Bench(i) => Some(me.bench.remove(*i as usize)),
            };
            let mon = mon.expect("the chosen Pokémon is in play");
            let mut cards = mon.cards;
            cards.extend(mon.energy);
            cards.extend(mon.tools);
            for c in cards {
                state.players[owner].hand.push(c);
                push_event(state, public_event(EventKind::ToHand, owner, Some(c), 0));
            }
            next_op(state);
        }
        (Op::RecoverOne, Action::ChooseNumber(i)) => {
            let mon = state.players[owner]
                .active
                .as_mut()
                .expect("the Active exists");
            match i {
                0 => mon.set_poisoned(false),
                1 => mon.burned = false,
                _ => mon.set_rotation(None),
            }
            next_op(state);
        }
        (Op::AskOppPrizes, Action::Yes) => {
            for p in [owner, 1 - owner] {
                take_prizes(state, p, 1);
            }
            if !end_if_won(state, [true; 2]) {
                next_op(state);
            }
        }
        (Op::AskOppPrizes, Action::Done) => {
            draw_cards(state, owner, 4);
            next_op(state);
        }
        (Op::DiscardToolAndSpecialChosen, Action::ChooseSlot { side, slot }) => {
            let p = side_player(*side, owner);
            frame(state).target = Some((p, *slot));
            // One Tool goes at once (two: which one is the next choice); a Special Energy is picked
            // next (or nothing is left to do).
            let two = state.players[p]
                .slot(*slot)
                .is_some_and(|m| m.tools.len() > 1);
            if !two {
                discard_tools(state, p, *slot);
                frame(state).count = 1;
            }
        }
        (Op::DiscardToolAndSpecialChosen, Action::ChooseCard(c)) if frame(state).count == 0 => {
            let (p, s) = frame(state).target.expect("a Pokémon was chosen");
            discard_tool(state, p, s, *c);
            frame(state).count = 1;
        }
        (Op::DiscardToolAndSpecialChosen, Action::ChooseCard(c)) => {
            let (p, s) = frame(state).target.expect("a Pokémon was chosen");
            let mon = state.players[p].slot_mut(s).expect("in play");
            let pos = mon.energy.iter().position(|x| x == c);
            mon.energy.remove(pos.expect("energy is attached"));
            state.players[p].discard.push(*c);
            push_event(state, public_event(EventKind::Discard, p, Some(*c), 0));
            next_op(state);
        }
        (Op::MayShuffleThisIntoDeck, Action::Yes) => {
            shuffle_this_into_deck(state, rng, owner);
            next_op(state);
        }
        (Op::MayDiscardStadium | Op::MayDiscardStadiumBonus(_), Action::Yes) => {
            if let Op::MayDiscardStadiumBonus(more) = op {
                frame(state).bonus += more;
            }
            // The Stadium's owner may have to fit their Bench to the new limit (after this op).
            let stadium_owner = take_stadium(state);
            next_op(state);
            if let Some(p) = stadium_owner {
                bench::enforce_bench_limits(state, p);
            }
        }
        (Op::DiscardToolSpecialOrStadium, Action::ChooseSlot { side, slot }) => {
            frame(state).target = Some((side_player(*side, owner), *slot));
        }
        (Op::DiscardToolSpecialOrStadium, Action::ChooseCard(c)) => {
            match frame(state).target {
                None => {
                    // The Stadium: its owner may have to fit their Bench to the new limit.
                    let (_, stadium_owner) = state.stadium.take().expect("a Stadium is in play");
                    stadium_to_discard(state, *c, stadium_owner);
                    next_op(state);
                    bench::enforce_bench_limits(state, stadium_owner);
                }
                Some((p, s)) => {
                    // A lower HP (Hero's Cape) knocks out at the end of the effect (`finish`).
                    let mon = state.players[p].slot_mut(s).expect("in play");
                    if mon.tools.contains(c) {
                        discard_tool(state, p, s, *c);
                    } else {
                        let pos = mon.energy.iter().position(|x| x == c);
                        mon.energy.remove(pos.expect("energy is attached"));
                        state.players[p].discard.push(*c);
                        push_event(state, public_event(EventKind::Discard, p, Some(*c), 0));
                    }
                    next_op(state);
                }
            }
        }
        (_, Action::Done) => next_op(state),
        (_, other) => unreachable!("{other:?} is not an option of {op:?}"),
    }
}

/// The Tool of the Pokémon at (`player`, `slot`) when it has exactly one.
fn only_tool(state: &State, player: usize, slot: Slot) -> Option<CardId> {
    match state.players[player].slot(slot).map(|m| &m.tools[..]) {
        Some(&[t]) => Some(t),
        _ => None,
    }
}

/// Choices this step took so far, and the most it takes, for a board op.
pub(super) fn prompt(state: &State, f: &EffectFrame, op: Op) -> (u8, u8) {
    let chosen = |t: Option<(usize, Slot)>| t.is_some() as u8;
    match op {
        Op::DiscardTools { max, .. } => (f.count, max),
        Op::KeepOppBench(n) => (f.chosen.len() as u8, n),
        Op::DiscardToolSpecialOrStadium => (chosen(f.target), 2),
        Op::SwapWithDiscard(_) => (f.discarded.is_some() as u8, 2),
        // Pokémon discarded so far; the Bench still above the limit follows.
        Op::DiscardBenchToLimit => {
            let over = state.players[f.owner]
                .bench
                .len()
                .saturating_sub(passive::bench_limit(state, f.owner));
            (f.count, f.count + over as u8)
        }
        _ => (0, 1),
    }
}
