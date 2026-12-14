//! The two paths for damage dealt by an effect: `deal_attack_damage` (to the opponent) and
//! `deal_own_damage` (to the owner's own Pokémon).

use super::effect::{ability_trigger, discard_tool};
use super::marker::{has, now};
use rand_chacha::ChaCha8Rng;

use super::checkup::flip_coin;
use super::passive;
use crate::cards::card;
use crate::effects::{Filter, Ignore, MarkerKind, Passive, Trigger, rule_effect};
use crate::state::{EventKind, Slot, Source, State, public_event, push_event};

/// The only path for attack damage. Target: player `1 - owner`, `slot`; the attacker is the
/// owner's Active. Returns the damage dealt. The steps, in the order of the rules:
/// 1. `base` (printed × times + bonus); 0 stays 0 (no bonus, no event);
/// 2. only on the Active: the attacker's side (+ Black Belt's Training against an ex, + Binding
///    Mochi while Poisoned, + Voltaic Energy, + `passive::attack_bonus`: this turn's Gladion's
///    Final Battle and Premium Power Pro, Brave Bangle and Maximum Belt against an ex, Iron Crown
///    ex, Lose Cool; + its `DealsMore` / `AttackDealsMore` markers, then − `deals_less`: its
///    `DealsLess` markers and the opponent's "do N less" Abilities); on the Bench only `deals_less`;
/// 3. only on the Active: Weakness ×2 (×3 under Illumise, `passive::weakness_factor`), then Resistance;
/// 4. the defender's side, all in `passive::damage_taken`: markers, Abilities, Tool, Bench
///    shields, Stadium;
/// 5. a Benched Tera Pokémon takes nothing (so step 4 is not run for it: no Berry is used up);
/// 6. Knocked Out: 10 HP are left (`passive::survives`) at full HP by Sturdy, else on heads by
///    Durable Body's coin (`rng`), else at full HP by Survival Brace.
///
/// A used-up Tool (Berry, Survival Brace) is discarded after the Damage event.
/// `ignore` skips Weakness and/or Resistance (step 3) or the whole defender's side (step 4).
pub(crate) fn deal_attack_damage(
    state: &mut State,
    rng: &mut ChaCha8Rng,
    owner: usize,
    slot: Slot,
    base: u16,
    ignore: Option<Ignore>,
) -> u16 {
    if base == 0 {
        return 0;
    }
    // Azure Seas: the Active attacker isn't affected by any effects on the defending Active, so
    // Weakness and Resistance stay unless the attack ignores them anyway (then everything).
    // ponytail: an attack with `Ignore::Resistance` or `Ignore::Weakness` has no way to also skip
    // the defender's effects; no holder prints one.
    let ignore = if slot == Slot::Active
        && passive::has_passive(state, owner, Slot::Active, Passive::IgnoresDefenderEffects)
    {
        match ignore {
            Some(Ignore::WeaknessResistance | Ignore::All) => Some(Ignore::All),
            Some(Ignore::Resistance | Ignore::Weakness) => ignore,
            _ => Some(Ignore::DefenderEffects),
        }
    } else {
        ignore
    };
    let (opp, turn) = (1 - owner, state.turn);
    let attacker = state.players[owner].active.as_ref();
    let target = state.players[opp].slot(slot).expect("target is in play");
    let defender = target.top();
    let mut d = base;
    if slot == Slot::Active
        && let Some(atk) = attacker
    {
        if state.flags.ex_attack_bonus > 0 && defender.has_subtype("ex") {
            d += state.flags.ex_attack_bonus;
        }
        if atk.poisoned {
            for tool in passive::tool_passives(state, atk) {
                if let Some(Passive::PoisonedDealsMore(n)) = tool {
                    d += n;
                }
            }
        }
        for p in passive::typed_passives(state, atk) {
            if let Passive::DealsMoreForType(_, n) = p {
                d += n;
            }
        }
        d += passive::attack_bonus(state, owner, target);
        // Every "more" adds before any "less" subtracts.
        for kind in now(atk, turn) {
            match kind {
                // "Do N more damage" during the next turn (all attacks, or one by name).
                MarkerKind::DealsMore(n) => d += n,
                MarkerKind::AttackDealsMore(name, n) if attack_name(state) == Some(name) => d += n,
                _ => {}
            }
        }
        d = d.saturating_sub(deals_less(state, owner));
        let types = passive::types(state, atk);
        // Effects that change Weakness still count when the attack ignores the defender's effects:
        // they are not "any effects" (ruling 876).
        let weak = passive::weakness(state, opp, target, true);
        if !matches!(
            ignore,
            Some(Ignore::WeaknessResistance | Ignore::All | Ignore::Weakness)
        ) && weak.is_some_and(|w| types.contains(&w))
        {
            d *= passive::weakness_factor(state);
        }
        if matches!(
            ignore,
            None | Some(Ignore::DefenderEffects | Ignore::Weakness)
        ) && let Some(r) = &defender.resistance
            && types.contains(&r.energy_type)
        {
            d = d.saturating_sub(r.amount);
        }
    } else {
        // "Attacks do N less damage" cuts the damage to the Bench too (rulings 158, 2345).
        d = d.saturating_sub(deals_less(state, owner));
    }
    let tera_on_bench = matches!(slot, Slot::Bench(_)) && defender.has_subtype("Tera");
    let mut used = Vec::new();
    if !tera_on_bench && !matches!(ignore, Some(Ignore::DefenderEffects | Ignore::All)) {
        (d, used) = passive::damage_taken(state, owner, opp, slot, d);
        if d > 0 && passive::coin_prevents(state, opp, slot) && flip_coin(state, rng, opp) {
            d = 0;
        }
    }
    if tera_on_bench {
        d = 0;
    }
    let (d, brace) = passive::survives(state, rng, opp, slot, d);
    // The damage reactions read the hit as it is now, even once the attacker has moved.
    let weak = state.players[owner].active.as_ref().is_some_and(|a| {
        let mon = state.players[opp].slot(slot).expect("target is in play");
        passive::weakness(state, opp, mon, true)
            .is_some_and(|w| passive::types(state, a).contains(&w))
    });
    let target = state.players[opp]
        .slot_mut(slot)
        .expect("target is in play");
    target.damage += d;
    let hit = target.top_card();
    if d > 0 {
        target.hit_by_attack = true;
        target.hit_in_active |= slot == Slot::Active;
        target.hit_weak |= weak;
        target.hit_damage += d;
        if target.attack_damage_turn != turn {
            target.attack_damage_turn = turn;
            target.attack_damage = 0;
        }
        target.attack_damage += d;
        let event = public_event(EventKind::Damage, opp, Some(hit), d as i16);
        push_event(state, event);
        // It reacts, even if it is Knocked Out afterwards.
        react(state, opp, slot, d);
    }
    // The Berries and the Survival Brace that worked.
    for t in used.into_iter().chain(brace) {
        discard_tool(state, opp, slot, t);
    }
    d
}

/// Queues the damage reactions of `player`'s Pokémon at `slot`, hit by an attack. On the Active:
/// its Tools, then its Special Energy, each in the order attached, then its Abilities by number,
/// then its `Retaliate` markers; on the Bench only its `OnDamaged` Abilities. They run after the
/// attack, before Knock Outs, each against the Attacking Pokémon (`effect::attacker_slot`). An
/// Ability reacts only while it works (`damage` is what the hit did, for `RetaliateEqual`).
/// ponytail: queued per damage instance, so an attack hitting the Active twice reacts twice; no
/// current card does that.
pub(crate) fn react(state: &mut State, player: usize, slot: Slot, damage: u16) {
    let Some(mon) = state.players[player].slot(slot) else {
        return;
    };
    let active = slot == Slot::Active;
    let reacts = |c| rule_effect(c).is_some_and(|e| e.trigger == Trigger::OnDamagedActive);
    // Jamming Tower: a Tool does not react (the Special Energy still does).
    let tools = if active && passive::tools_work(state) {
        &mon.tools[..]
    } else {
        &[]
    };
    let energy = if active { &mon.energy[..] } else { &[] };
    for c in tools.iter().chain(energy) {
        if reacts(*c) {
            state.queued.push((player, Source::Trainer(*c)));
        }
    }
    let top = mon.top();
    if !top.abilities.is_empty() && passive::abilities_on(state, player, slot) {
        let card = mon.top_card();
        for index in 0..top.abilities.len() as u8 {
            let fits = match ability_trigger(card, index) {
                Some(Trigger::OnDamaged) => true,
                Some(Trigger::OnDamagedActive) => active,
                _ => false,
            };
            if fits {
                state
                    .queued
                    .push((player, Source::Ability { slot, card, index }));
            }
        }
    }
    if !active {
        return;
    }
    // "Put N damage counters on the Attacking Pokémon" markers react after the attack too
    // (even if this Pokémon is Knocked Out).
    let marked: u16 = now(mon, state.turn)
        .map(|k| match k {
            MarkerKind::Retaliate(n) => n as u16,
            // As many counters as the damage was tens of HP.
            MarkerKind::RetaliateEqual => damage / 10,
            _ => 0,
        })
        .sum();
    // Spiteful Swirl and Counterattack Grouping counters land the same way.
    let n = marked
        + passive::team_dark_retaliate(state, player)
        + passive::named_active_retaliate(state, player);
    if n > 0 {
        let card = mon.top_card();
        state.queued.push((player, Source::Retaliate(card, n)));
    }
}

/// The name of the attack whose frame is the top attack frame (`None` outside an attack).
pub(crate) fn attack_name(state: &State) -> Option<&'static str> {
    state.effects.iter().rev().find_map(|f| match f.source {
        Source::Attack { card: c, index } => Some(card(c).attacks[index as usize].name.as_str()),
        _ => None,
    })
}

/// Is the Pokémon at (`player`, `slot`) shielded from the effects of player `by`'s attack
/// (`ability == false`) or Ability (`ability == true`)? Damage is not an effect. Both kinds are
/// stopped by `PreventEffectsAndAbilities` and by the Abilities `passive::effects_prevented`
/// checks (Carracosta and Milotic ex against attacks, Mega Clefable ex against Abilities). An
/// attack's effects are also stopped by a `PreventEffects` marker, Ability or attached Special
/// Energy, by a `SafeFromEx` marker (against a Pokémon ex's attack), and on the Bench by Bench
/// shields. A Trainer's effects are not checked here: `blocked` (`effect/targets.rs`) asks
/// `passive::trainer_effects_prevented` for them.
pub(crate) fn shielded(state: &State, by: usize, player: usize, slot: Slot, ability: bool) -> bool {
    let Some(mon) = state.players[player].slot(slot) else {
        return false;
    };
    if player == by {
        return false;
    }
    let both = Passive::PreventEffectsAndAbilities;
    if passive::has_passive(state, player, slot, both)
        || passive::effects_prevented(state, by, player, slot, ability)
    {
        return true;
    }
    !ability
        && (has(mon, state.turn, MarkerKind::PreventEffects)
            || (has(mon, state.turn, MarkerKind::SafeFromEx)
                && passive::attacker_fits(state, by, Filter::PokemonEx))
            || passive::has_passive(state, player, slot, Passive::PreventEffects)
            || passive::energy_passives(mon).any(|p| p == Passive::PreventEffects)
            || passive::typed_passives(state, mon)
                .any(|p| matches!(p, Passive::PreventEffectsForType(_)))
            || passive::team_prevents_effects(state, player, slot)
            || passive::bench_safe(state, player, slot))
}

/// How much less damage every attack of `owner`'s Active does, to any Pokémon (rulings 158, 1822,
/// 2345): its `DealsLess` markers and the opponent's "do N less" Abilities
/// (`passive::opp_deals_less`).
pub(crate) fn deals_less(state: &State, owner: usize) -> u16 {
    let markers: u16 = state.players[owner].active.as_ref().map_or(0, |atk| {
        now(atk, state.turn)
            .map(|kind| match kind {
                MarkerKind::DealsLess(n) => n,
                _ => 0,
            })
            .sum()
    });
    markers + passive::opp_deals_less(state, owner)
}

/// Where every hurt to the attacker's own side lands (self-damage, Confusion). Target: player
/// `owner`, `slot`. It applies no Weakness, Resistance or modifier itself: an attack's damage to
/// its own side comes through `attack_damage::hurt_own`, which first takes off "attacks do N less
/// damage" (`deals_less`); Confusion's counters are no attack damage and change nowhere. A
/// Benched Tera Pokémon takes nothing (its text protects both players' Bench). A Damage event
/// (who = owner) when more than 0. Returns the damage dealt.
pub(crate) fn deal_own_damage(state: &mut State, owner: usize, slot: Slot, amount: u16) -> u16 {
    let Some(target) = state.players[owner].slot_mut(slot) else {
        return 0;
    };
    let tera_on_bench = matches!(slot, Slot::Bench(_)) && target.top().has_subtype("Tera");
    let d = if tera_on_bench { 0 } else { amount };
    target.damage += d;
    let card = target.top_card();
    if d > 0 {
        push_event(
            state,
            public_event(EventKind::Damage, owner, Some(card), d as i16),
        );
    }
    d
}
