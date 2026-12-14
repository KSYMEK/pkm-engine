//! Turn markers: an attack's effect on one Pokémon during one turn ("during your opponent's next
//! turn, ..."). A marker lives on its `InPlay`, so it follows that Pokémon. It ends after its
//! turn (`expire`), or earlier when the Pokémon leaves the Active Spot or evolves
//! (`InPlay::clear_conditions`).

use super::effect::{discard_in_play, put_counters};
use super::passive;
use crate::effects::MarkerKind;
use crate::state::{EventKind, InPlay, Marker, Slot, State, public_event, push_event};

/// The `turn` of a marker that lasts until its Pokémon leaves the Active Spot (`now` always
/// applies it, `expire` never drops it).
pub(crate) const FOREVER: u16 = u16::MAX;

/// The one path for a marker: on the Pokémon at (`player`, `slot`), applying during `turn`. Logs
/// a Marker event (who = the Pokémon's owner, value = `column`).
pub(crate) fn place(state: &mut State, player: usize, slot: Slot, kind: MarkerKind, turn: u16) {
    let Some(mon) = state.players[player].slot_mut(slot) else {
        return;
    };
    mon.markers.push(Marker { kind, turn });
    let event = public_event(
        EventKind::Marker,
        player,
        Some(mon.top_card()),
        column(kind),
    );
    push_event(state, event);
}

/// The kinds of the markers on `mon` that apply during `turn` (an iterator: no allocation).
pub(crate) fn now(mon: &InPlay, turn: u16) -> impl Iterator<Item = MarkerKind> {
    mon.markers
        .iter()
        .filter(move |m| m.turn == turn || m.turn == FOREVER)
        .map(|m| m.kind)
}

/// Does a marker of `kind` on `mon` apply during `turn`?
pub(crate) fn has(mon: &InPlay, turn: u16, kind: MarkerKind) -> bool {
    now(mon, turn).any(|k| k == kind)
}

/// At the end of the current player's turn, the markers of their Active for this turn that act
/// then. `KnockOutAtEnd`: damage counters up to its HP (a Counters event, so replays see it); the
/// Checkup resolves the Knock Out (Pinsir's Slow Crunch). `CountersAtEnd(n)`: `n` damage counters
/// (Glaceon's Permeating Chill). `DiscardAtEnd`: the Pokémon and every card on it are discarded
/// (Jynx's Intense Kiss); the Checkup fills the empty Active Spot. None is an attack Knock Out: no
/// `hit_by_attack`, not in `ko_last_turn`, so Maractus does not react (the same as a Checkup Knock
/// Out), and a discard gives no Prize card.
pub(crate) fn knock_out_at_end(state: &mut State) {
    let player = state.current;
    let Some(mon) = state.players[player].active.as_ref() else {
        return;
    };
    let kinds: Vec<MarkerKind> = now(mon, state.turn).collect();
    for kind in kinds {
        match kind {
            MarkerKind::KnockOutAtEnd => {
                let mon = state.players[player].active.as_ref().expect("still Active");
                let left = passive::max_hp(state, mon).saturating_sub(mon.damage);
                if left > 0 {
                    put_counters(state, player, Slot::Active, left / 10);
                }
            }
            MarkerKind::CountersAtEnd(n) => put_counters(state, player, Slot::Active, n as u16),
            MarkerKind::DiscardAtEnd => {
                discard_in_play(state, player, Slot::Active);
                return;
            }
            _ => {}
        }
    }
}

/// At the start of turn `state.turn`: drops the markers of earlier turns.
pub(crate) fn expire(state: &mut State) {
    let turn = state.turn;
    for p in &mut state.players {
        for mon in p.active.iter_mut().chain(p.bench.iter_mut()) {
            mon.markers.retain(|m| m.turn >= turn);
        }
    }
}

/// The Marker event value: the marker's observation column minus 19 (docs/interface.md,
/// "Turn markers"). A new kind takes the existing column with its meaning, else 9 ("other").
pub(crate) fn column(kind: MarkerKind) -> i16 {
    match kind {
        MarkerKind::CantAttack => 0,
        MarkerKind::CantUseAttack(_) => 1,
        MarkerKind::CantRetreat => 2,
        MarkerKind::TakesLess(_) | MarkerKind::TakesLessFrom(..) => 3,
        MarkerKind::DealsLess(_) => 4,
        MarkerKind::DealsMore(_) | MarkerKind::AttackDealsMore(..) => 5,
        MarkerKind::PreventDamage(_)
        | MarkerKind::SafeFromEx
        | MarkerKind::PreventDamageFromBasicNonColorless
        | MarkerKind::PreventDamageFromBurned
        | MarkerKind::TeamPreventFrom(..) => 6,
        MarkerKind::PreventEffects => 7,
        MarkerKind::AttackFlip | MarkerKind::AttackFlipBoth => 8,
        MarkerKind::Retaliate(_)
        | MarkerKind::AttackAndRetreatCostMore(_)
        | MarkerKind::NoWeakness
        | MarkerKind::KnockOutAtEnd
        | MarkerKind::NoEnergyFromHand
        | MarkerKind::DiscardAtEnd
        | MarkerKind::CountersAtEnd(_)
        | MarkerKind::ExtraPrizes(_)
        | MarkerKind::HandAttachEndsTurn
        | MarkerKind::RetaliateEqual
        | MarkerKind::HandAttachCounters(_) => 9,
        MarkerKind::TakesMore(_) => 10,
        MarkerKind::PreventDamageUpTo(_) => 11,
        MarkerKind::WeaknessIs(_) => 12,
    }
}
