//! Pokémon Checkup: special conditions between turns.

use rand::RngExt;
use rand_chacha::ChaCha8Rng;

use super::effect::{counters_blocked_by, heal, put_counters};
use super::marker::has;
use super::passive::{
    abilities_on, bench_counters_blocked, checkup_extra, has_passive, has_working_ability,
    passives, plays_as_basic, recover_immune,
};
use crate::effects::{MarkerKind, Passive};
use crate::state::{EventKind, Rotation, Slot, State, public_event, push_event};

/// One coin, logged as a CoinFlip event by `owner`; true = heads. A replay can force the result (`State::forced_coins`, consumed first; the RNG is not drawn then). Every coin
/// of the game goes through here (attacks, Confusion, Pokémon Checkup), except the opening coin
/// toss in `Game::new`, which is not logged.
pub(crate) fn flip_coin(state: &mut State, rng: &mut ChaCha8Rng, owner: usize) -> bool {
    let heads = match state.forced_coins.pop_front() {
        Some(h) => h,
        None => rng.random_bool(0.5),
    };
    let event = public_event(EventKind::CoinFlip, owner, None, heads as i16);
    push_event(state, event);
    heads
}

/// Applies poison, burn, sleep and paralysis to both active Pokémon (current player first).
/// The owner flips for burn, then for sleep.
pub(crate) fn pokemon_checkup(state: &mut State, rng: &mut ChaCha8Rng) {
    // Festival Grounds: a Pokémon that became immune first recovers, so it takes no poison or burn.
    recover_immune(state);
    let (current, turn) = (state.current, state.turn);
    // The extras first: Magmortar reads `burned` before the burn coin can clear it. Every damage
    // of the checkup is logged as a Counters event (extras are whole damage counters).
    for owner in [current, 1 - current] {
        let extra = checkup_extra(state, owner);
        if extra > 0 {
            put_counters(state, owner, Slot::Active, extra / 10);
        }
    }
    for owner in [current, 1 - current] {
        let Some(mon) = &state.players[owner].active else {
            continue;
        };
        let (poisoned, burned) = (mon.poisoned, mon.burned);
        let poison = u16::from(mon.poison_counters.max(1));
        let asleep = mon.rotation == Some(Rotation::Asleep);
        let burn_ends = burned && flip_coin(state, rng, owner);
        let wakes_up = asleep && flip_coin(state, rng, owner);
        if poisoned {
            put_counters(state, owner, Slot::Active, poison);
        }
        if burned {
            put_counters(state, owner, Slot::Active, 2);
        }
        let mon = state.players[owner].active.as_mut().expect("checked above");
        if burned {
            mon.burned = !burn_ends;
        }
        match mon.rotation {
            Some(Rotation::Asleep) if wakes_up => mon.set_rotation(None),
            Some(Rotation::Paralyzed { since_turn }) if owner == current && since_turn < turn => {
                mon.set_rotation(None)
            }
            _ => {}
        }
    }
    // The player whose turn is next orders the rest: Snorlax's heal against the Ability counters.
    // Theirs is healed after the counters, the other one before them.
    // ponytail: that order is the best one for them whatever the board, so there is no decision;
    // a `PromptKind::ChooseNextEffect` decision if a card makes it a real choice
    good_sleep(state, current);
    freezing_shroud(state);
    sand_stream(state);
    good_sleep(state, 1 - current);
}

/// Snorlax's Good Sleep: `owner`'s Active, still Asleep after the coin, heals all damage.
fn good_sleep(state: &mut State, owner: usize) {
    if state.absent.checkup_extras {
        return;
    }
    let asleep = state.players[owner]
        .active
        .as_ref()
        .is_some_and(|m| m.rotation == Some(Rotation::Asleep));
    // Not one that Slow Crunch will Knock Out: it is not healed away.
    let doomed = state.players[owner]
        .active
        .as_ref()
        .is_some_and(|m| has(m, state.turn, MarkerKind::KnockOutAtEnd));
    if asleep && !doomed && has_passive(state, owner, Slot::Active, Passive::HealAllIfAsleep) {
        heal(state, owner, Slot::Active, u16::MAX);
    }
}

/// The Pokémon in play of `player`, Active first.
fn slots(state: &State, player: usize) -> Vec<Slot> {
    let p = &state.players[player];
    let bench = (0..p.bench.len()).map(|i| Slot::Bench(i as u8));
    p.active.iter().map(|_| Slot::Active).chain(bench).collect()
}

/// Team Rocket's Tyranitar's Sand Stream: its working Active holder puts damage counters on each
/// Basic Pokémon of the opponent. Stopped like the counters of any Ability (`counters_blocked_by`:
/// Battle Cage on the Bench, a shield against Abilities).
fn sand_stream(state: &mut State) {
    if state.absent.checkup_extras {
        return;
    }
    for victim in 0..2 {
        let holder = 1 - victim;
        let Some(active) = &state.players[holder].active else {
            continue;
        };
        let counters: u16 = passives(active)
            .iter()
            .map(|p| match p {
                Passive::CheckupCountersOnOppBasics(n) => *n as u16,
                _ => 0,
            })
            .sum();
        if counters == 0 || !abilities_on(state, holder, Slot::Active) {
            continue;
        }
        for s in slots(state, victim) {
            let mon = state.players[victim].slot(s).expect("in play");
            if plays_as_basic(mon) && !counters_blocked_by(state, holder, true, victim, s) {
                put_counters(state, victim, s, counters);
            }
        }
    }
}

/// Froslass's Freezing Shroud: 1 damage counter per working holder (either player's) on each
/// Pokémon in play with a working Ability, except ones named like the holder. Battle Cage stops
/// the counters of the opponent's holders on a Benched Pokémon.
fn freezing_shroud(state: &mut State) {
    if state.absent.checkup_extras {
        return;
    }
    let mut holders = [0u16; 2];
    let mut name = None;
    for (p, count) in holders.iter_mut().enumerate() {
        for s in slots(state, p) {
            let mon = state.players[p].slot(s).expect("in play");
            if passives(mon).contains(&Passive::CheckupCountersOnAbilities)
                && abilities_on(state, p, s)
            {
                *count += 1;
                name = Some(mon.top().name.clone());
            }
        }
    }
    let Some(name) = name else {
        return;
    };
    for p in 0..2 {
        for s in slots(state, p) {
            let mon = state.players[p].slot(s).expect("in play");
            if mon.top().name == name || !has_working_ability(state, p, s) {
                continue;
            }
            let theirs = if bench_counters_blocked(state, 1 - p, p, s) {
                0
            } else {
                holders[1 - p]
            };
            let n = holders[p] + theirs;
            if n > 0 {
                put_counters(state, p, s, n);
            }
        }
    }
}
