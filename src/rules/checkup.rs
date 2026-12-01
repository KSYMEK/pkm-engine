//! Pokémon Checkup: special conditions between turns.

use rand::RngExt;
use rand_chacha::ChaCha8Rng;

use super::effect::heal;
use super::passive::{checkup_extra, has_passive, recover_immune};
use crate::effects::Passive;
use crate::state::{EventKind, Rotation, Slot, State, public_event, push_event};

/// One coin from the game RNG, logged as a CoinFlip event by `owner`; true = heads. Every coin
/// of the game goes through here (attacks, Confusion, Pokémon Checkup), except the opening coin
/// toss in `Game::new`, which is not logged.
pub(crate) fn flip_coin(state: &mut State, rng: &mut ChaCha8Rng, owner: usize) -> bool {
    let heads = rng.random_bool(0.5);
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
    // The extras first: Magmortar reads `burned` before the burn coin can clear it.
    for owner in [current, 1 - current] {
        let extra = checkup_extra(state, owner);
        if extra > 0 {
            state.players[owner]
                .active
                .as_mut()
                .expect("has extras")
                .damage += extra;
        }
    }
    for owner in [current, 1 - current] {
        let Some(mon) = &state.players[owner].active else {
            continue;
        };
        let (burned, asleep) = (mon.burned, mon.rotation == Some(Rotation::Asleep));
        let burn_ends = burned && flip_coin(state, rng, owner);
        let wakes_up = asleep && flip_coin(state, rng, owner);
        let mon = state.players[owner].active.as_mut().expect("checked above");
        if mon.poisoned {
            mon.damage += 10;
        }
        if burned {
            mon.damage += 20;
            mon.burned = !burn_ends;
        }
        match mon.rotation {
            Some(Rotation::Asleep) if wakes_up => mon.rotation = None,
            Some(Rotation::Paralyzed { since_turn }) if owner == current && since_turn < turn => {
                mon.rotation = None
            }
            _ => {}
        }
    }
    // Snorlax: still Asleep after the coin, it heals all damage.
    if !state.absent.checkup_extras {
        for owner in [current, 1 - current] {
            let asleep = state.players[owner]
                .active
                .as_ref()
                .is_some_and(|m| m.rotation == Some(Rotation::Asleep));
            if asleep && has_passive(state, owner, Slot::Active, Passive::HealAllIfAsleep) {
                heal(state, owner, Slot::Active, u16::MAX);
            }
        }
    }
}
