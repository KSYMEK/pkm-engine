//! Bench limit changes (Area Zero Underdepths). The limit itself is `passive::bench_limit`; this
//! module makes a player who is over it discard Benched Pokémon. The discard is no Knock Out:
//! no Prize cards, no KO flags.

use super::MAX_BENCH;
use super::effect::push_frame;
use super::passive::bench_limit;
use crate::cards::{CardId, find_by_name};
use crate::state::{EventKind, Source, State, public_event, push_event};

/// Most Pokémon a Bench can ever hold (Area Zero Underdepths); the observation has this many
/// Bench slots.
pub const MAX_BENCH_SLOTS: usize = 8;

pub(crate) fn area_zero() -> CardId {
    find_by_name("Area Zero Underdepths").expect("Area Zero Underdepths is a card")
}

/// Does `player` have more Benched Pokémon than the limit allows?
pub(crate) fn over_limit(state: &State, player: usize) -> bool {
    state.players[player].bench.len() > bench_limit(state, player)
}

/// Opens one discard frame per player over the limit. `first` is pushed last, so it answers first.
/// The frame runs the program of Area Zero Underdepths (`DiscardBenchToLimit`).
pub(crate) fn enforce_bench_limits(state: &mut State, first: usize) {
    if state.is_over() {
        return;
    }
    for player in [1 - first, first] {
        if over_limit(state, player) {
            push_frame(state, player, Source::Trainer(area_zero()));
        }
    }
}

/// Discards Bench `i` of `player` with every card on it.
pub(crate) fn discard_from_bench(state: &mut State, player: usize, i: usize) {
    let mon = state.players[player].bench.remove(i);
    let mut all = mon.cards;
    all.extend(mon.energy);
    all.extend(mon.tool);
    state.players[player].discard.extend(&all);
    for c in all {
        push_event(state, public_event(EventKind::Discard, player, Some(c), 0));
    }
}

/// Used by `advance`: only a player above the normal limit can be over any limit.
pub(crate) fn any_above_normal(state: &State) -> bool {
    state.players.iter().any(|p| p.bench.len() > MAX_BENCH)
}
