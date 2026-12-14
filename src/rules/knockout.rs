//! Knockouts, prizes, win conditions and promotion of a new active Pokémon.

use rand_chacha::ChaCha8Rng;

use super::checkup::flip_coin;
use super::effect::{ability_trigger, attacker_slot, push_frame};
use super::passive::{self, knocked_out};
use super::turn::after_swap;
use crate::actions::{Action, Side};
use crate::cards::CardId;
use crate::effects::{Passive, Trigger, rule_effect};
use crate::state::{
    Decision, EventKind, GameResult, InPlay, Pending, Slot, Source, State, public_event, push_event,
};

/// Prize cards the Knocked Out Pokémon `mon` (of `player`, at `slot`) gives. The printed value;
/// then, only when attack damage Knocked it Out, 1 fewer for each different source (its Tool,
/// the owner's Ability, the Stadium) and 1 more for each of: the attacker's Ability, Briar
/// (`TurnFlags::tera_extra_prize`: the Active, by a Tera attacker) and Unown's Mysterious Signal
/// (`TurnFlags::attack_extra_prize`), never below 0; "can't take any" gives 0.
fn prizes_for(state: &State, player: usize, slot: Slot, mon: &InPlay, legacy: bool) -> usize {
    let base = mon.top().prize_value as usize;
    if !mon.hit_by_attack {
        return base;
    }
    let attacker = attacker_slot(state, player).and_then(|(p, s)| {
        let a = state.players[p].slot(s)?;
        Some((p, s, a))
    });
    let by_ex = attacker.is_some_and(|(_, _, a)| a.top().has_subtype("ex"));
    let own = |p: Passive| passive::has_passive(state, player, slot, p);
    if by_ex && own(Passive::NoPrizesVsEx) {
        return 0;
    }
    let mut fewer = usize::from(legacy);
    if let Some(Passive::FewerPrizesNamed(prefix)) = passive::tool_passive(state, mon)
        && mon.top().name.starts_with(prefix)
    {
        fewer += 1;
    }
    let named = passive::passives(mon).iter().find_map(|p| match p {
        Passive::FewerPrizesWithInPlay(name) => Some(*name),
        _ => None,
    });
    if let Some(name) = named
        && passive::abilities_on(state, player, slot)
        && state.players[player]
            .active
            .iter()
            .chain(&state.players[player].bench)
            .any(|m| m.top().name == name)
    {
        fewer += 1;
    }
    let types = passive::types(mon);
    if by_ex
        && types
            .iter()
            .any(|&t| passive::any_in_play(state, player, Passive::FewerPrizesTypeVsEx(t)))
    {
        fewer += 1;
    }
    if let Some(Passive::FewerPrizesForType(t)) = passive::stadium_passive(state)
        && types.contains(&t)
    {
        fewer += 1;
    }
    let mut more = match attacker {
        Some((p, s, _))
            if passive::plays_as_basic(mon)
                && passive::has_passive(state, p, s, Passive::MorePrizesVsBasic) =>
        {
            1
        }
        _ => 0,
    };
    // The turn's flags belong to the player whose turn it is; the Knocked Out Pokémon is the
    // opponent's.
    if state.current != player {
        let tera_hit = attacker.is_some_and(|(_, _, a)| a.top().has_subtype("Tera"));
        if state.flags.tera_extra_prize && slot == Slot::Active && tera_hit {
            more += 1;
        }
        if state.flags.attack_extra_prize {
            more += 1;
        }
        if let Some((prefix, n)) = state.flags.named_extra_prize
            && slot == Slot::Active
            && attacker.is_some_and(|(_, _, a)| a.top().name.starts_with(prefix))
        {
            more += n as usize;
        }
    }
    (base + more).saturating_sub(fewer)
}

/// Legacy Energy: the Knocked Out Pokémon of `player` whose Legacy Energy applies now. Not once
/// the owner has used it; of several, the first in slot order (Active, then Bench). The first
/// Knock Out of a holder by damage from an attack spends it, even when the cut removes
/// nothing (a Pokémon worth 0 Prize cards).
fn legacy_pick(state: &State, player: usize) -> Option<Slot> {
    if state.absent.unit_changers || state.legacy_used[player] {
        return None;
    }
    let p = &state.players[player];
    let legacy = |&e: &CardId| {
        rule_effect(e).is_some_and(|x| x.trigger == Trigger::Passive(Passive::LegacyEnergy))
    };
    let applies =
        |m: &InPlay| m.hit_by_attack && knocked_out(state, m) && m.energy.iter().any(legacy);
    if p.active.as_ref().is_some_and(applies) {
        return Some(Slot::Active);
    }
    let i = p.bench.iter().position(applies)?;
    Some(Slot::Bench(i as u8))
}

/// The prizes every Knocked Out Pokémon of `player` is worth, counted while all of them are
/// still in play (so a Pokémon Knocked Out together with the attacker still sees it).
fn prizes_of_knocked_out(state: &State, player: usize) -> usize {
    let p = &state.players[player];
    let legacy = legacy_pick(state, player);
    let mut value = 0;
    if let Some(m) = &p.active
        && knocked_out(state, m)
    {
        value += prizes_for(state, player, Slot::Active, m, legacy == Some(Slot::Active));
    }
    for (i, m) in p.bench.iter().enumerate() {
        if knocked_out(state, m) {
            let slot = Slot::Bench(i as u8);
            value += prizes_for(state, player, slot, m, legacy == Some(slot));
        }
    }
    value
}

/// The `OnKnockedOut` Tools and Abilities of the Pokémon Knocked Out by damage from an attack,
/// while they work (Amulet of Hope; Maractus, Pecharunt), as (owner, source), found before any
/// Pokémon leaves play.
fn knocked_out_reactions(state: &State) -> Vec<(usize, Source)> {
    let mut found = Vec::new();
    for owner in 0..2 {
        let p = &state.players[owner];
        let bench = p.bench.iter().enumerate();
        let bench = bench.map(|(i, m)| (Slot::Bench(i as u8), m));
        for (slot, mon) in p.active.iter().map(|m| (Slot::Active, m)).chain(bench) {
            if !mon.hit_by_attack || !knocked_out(state, mon) {
                continue;
            }
            // Jamming Tower: a Tool does not react.
            let tool = mon.tool.filter(|_| passive::tools_work(state));
            if let Some(t) = tool
                && let Some(Trigger::OnKnockedOut { active_only }) =
                    rule_effect(t).map(|e| e.trigger)
                && (!active_only || slot == Slot::Active)
            {
                found.push((owner, Source::Trainer(t)));
            }
            if !passive::abilities_on(state, owner, slot) {
                continue;
            }
            let card = mon.top_card();
            for index in 0..mon.top().abilities.len() as u8 {
                if let Some(Trigger::OnKnockedOut { active_only }) = ability_trigger(card, index)
                    && (!active_only || slot == Slot::Active)
                {
                    found.push((owner, Source::Ability { slot, card, index }));
                }
            }
        }
    }
    found
}

/// Wonder Kiss: the players who take a Prize card for a Knocked Out Active Pokémon while they
/// have a working Togekiss in play get a coin (`coin_prizes`), once however many Togekiss.
fn mark_coin_prizes(state: &mut State) {
    for owner in 0..2 {
        let taker = 1 - owner;
        let active_out = state.players[owner]
            .active
            .as_ref()
            .is_some_and(|m| knocked_out(state, m));
        if active_out && passive::any_in_play(state, taker, Passive::ExtraPrizeOnKoCoin) {
            state.coin_prizes[taker] = true;
        }
    }
}

/// Wonder Kiss: flips the owed coins (the current player's first); heads takes 1 more Prize
/// card, and the last one wins. Runs before every automatic step (`rules::advance`), the first
/// place after a Knock Out that has the game RNG.
pub(crate) fn coin_prizes(state: &mut State, rng: &mut ChaCha8Rng) {
    for taker in [state.current, 1 - state.current] {
        if !state.coin_prizes[taker] {
            continue;
        }
        state.coin_prizes[taker] = false;
        if state.is_over() || state.players[taker].prizes.is_empty() {
            continue;
        }
        if flip_coin(state, rng, taker) {
            take_prize(state, taker);
            push_event(state, public_event(EventKind::Prizes, taker, None, 1));
            if state.players[taker].prizes.is_empty() {
                state.result = Some(GameResult::Win(taker));
                state.effects.clear();
                state.pending.clear();
                state.queued.clear();
            }
        }
    }
}

/// Discards every Pokémon of `player` that is knocked out.
fn discard_knocked_out(state: &mut State, player: usize) {
    let mut gone: Vec<InPlay> = Vec::new();
    if let Some(m) = &state.players[player].active
        && knocked_out(state, m)
    {
        gone.extend(state.players[player].active.take());
    }
    let mut i = 0;
    while i < state.players[player].bench.len() {
        if knocked_out(state, &state.players[player].bench[i]) {
            gone.push(state.players[player].bench.remove(i));
        } else {
            i += 1;
        }
    }
    for mon in gone {
        let top = *mon.cards.last().expect("in-play stack is never empty");
        if mon.hit_by_attack {
            state.ko_by_attack[player] = true;
            state.ko_attack_cards[player].push(top);
        }
        let mut all = mon.cards;
        all.extend(mon.energy);
        all.extend(mon.tool);
        state.players[player].discard.extend(&all);
        state.ko_this_turn[player] = true;
        state.ko_cards[player].push(top);
        push_event(
            state,
            public_event(EventKind::KnockOut, player, Some(top), 0),
        );
        for c in all {
            push_event(state, public_event(EventKind::Discard, player, Some(c), 0));
        }
    }
}

/// The one path for taking a Prize card: the last one goes into the hand (no event).
pub(crate) fn take_prize(state: &mut State, player: usize) {
    let p = &mut state.players[player];
    let prize = p
        .prizes
        .pop()
        .expect("a player with no Prize cards has won");
    p.hand.push(prize);
    state.prizes_taken_this_turn[player] += 1;
}

/// Any change that can lower HP (Tool removal, evolving, playing a Stadium) must call this.
/// Removes knocked-out Pokémon, awards prizes, decides the game or asks for promotions.
pub(crate) fn resolve_knockouts(state: &mut State) {
    let mut took = [false; 2];
    let mut reactions = Vec::new();
    // Most calls find nothing Knocked Out: then no prize count and no discard pass. The rest
    // still runs (a fossil discarded from play leaves no Pokémon or an empty Active).
    let any_ko = state.players.iter().any(|p| {
        let mut all = p.active.iter().chain(&p.bench);
        all.any(|m| knocked_out(state, m))
    });
    if any_ko {
        reactions = knocked_out_reactions(state);
        mark_coin_prizes(state);
        // Prizes first, for everyone: no Pokémon leaves play before all values are known.
        let values = [
            prizes_of_knocked_out(state, 0),
            prizes_of_knocked_out(state, 1),
        ];
        // Legacy Energy is spent when it applied, even if it cut no Prize card.
        for player in 0..2 {
            if legacy_pick(state, player).is_some() {
                state.legacy_used[player] = true;
            }
        }
        for (owner, &value) in values.iter().enumerate() {
            discard_knocked_out(state, owner);
            let taker = 1 - owner;
            let n = value.min(state.players[taker].prizes.len());
            for _ in 0..n {
                take_prize(state, taker);
                took[taker] = true;
            }
            if n > 0 {
                push_event(
                    state,
                    public_event(EventKind::Prizes, taker, None, n as i16),
                );
            }
        }
    }

    for player in &mut state.players {
        for mon in player.active.iter_mut().chain(&mut player.bench) {
            mon.hit_by_attack = false;
        }
    }

    let wins = |p: usize| {
        let me = &state.players[p];
        (took[p] && me.prizes.is_empty()) || !state.players[1 - p].has_pokemon_in_play()
    };
    match (wins(0), wins(1)) {
        (true, true) => state.result = Some(GameResult::Tie),
        (true, false) => state.result = Some(GameResult::Win(0)),
        (false, true) => state.result = Some(GameResult::Win(1)),
        (false, false) => {}
    }
    if state.is_over() {
        state.pending.clear();
        return;
    }

    // Maractus and Pecharunt answer once the Knocked Out Pokémon are gone. The current player's
    // frames are pushed last, so they resolve first (the same priority as the promotions below).
    reactions.sort_by_key(|(owner, _)| *owner == state.current);
    for (owner, source) in reactions {
        push_frame(state, owner, source);
    }

    // The current player is pushed last, so that player promotes first. A promotion already
    // pending (a second call in the same action) is not asked again.
    for player in [1 - state.current, state.current] {
        let p = &state.players[player];
        let asked = state
            .pending
            .iter()
            .any(|d| d.player == player && matches!(d.decision, Decision::PromoteActive));
        if p.active.is_none() && !p.bench.is_empty() && !asked {
            state.pending.push(Pending {
                player,
                decision: Decision::PromoteActive,
            });
        }
    }
}

pub(super) fn promote_actions(state: &State, player: usize) -> Vec<Action> {
    (0..state.players[player].bench.len())
        .map(|i| Action::ChooseSlot {
            side: Side::Mine,
            slot: Slot::Bench(i as u8),
        })
        .collect()
}

/// Answer to `PromoteActive`; the decision is already popped.
pub(super) fn apply_promote(state: &mut State, player: usize, action: &Action) {
    if let Action::ChooseSlot {
        side: Side::Mine,
        slot: Slot::Bench(i),
    } = action
    {
        let turn = state.turn;
        let p = &mut state.players[player];
        let mut mon = p.bench.remove(*i as usize);
        mon.to_active_turn = turn;
        let top = mon.top_card();
        p.active = Some(mon);
        push_event(state, public_event(EventKind::Switch, player, Some(top), 0));
        after_swap(state, player, None);
    }
}
