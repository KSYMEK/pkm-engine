//! Attack damage ops: printed damage and bonuses, coin flips, damage to chosen Pokémon, copying
//! attacks and using another card's effect as an attack's (`effect::use_effect`).

use rand_chacha::ChaCha8Rng;

use super::count as total;
use super::{
    EffectFrame, attacker_slot, can_use_trainer, cant_use, choose, count, deal_attack_damage,
    deal_own_damage, discard_attacker_energy, distinct, energy, fits, flip_coin, flip_coins, frame,
    holds, next_op, passive, program, put_counters, shielded, side_player, slot_actions,
    target_slots, this_slot, top, units_of, use_effect,
};
use crate::actions::{Action, Side};
use crate::cards::{CardId, EnergyType, card};
use crate::effects::{Filter, Op, Target};
use crate::rules::damage::deals_less;
use crate::state::{InPlay, Slot, Source, State};

/// Bench slots of `owner` with an attack `Op::CopyBenchAttack(prefix)` may use, as `AttackWith`.
fn bench_attacks(state: &State, owner: usize, prefix: &str) -> Vec<Action> {
    let mut out = Vec::new();
    for (b, mon) in state.players[owner].bench.iter().enumerate() {
        if !mon.top().name.starts_with(prefix) {
            continue;
        }
        for i in 0..mon.top().attacks.len() {
            if !locked_attack(state, owner, mon.top_card(), i as u8, program) {
                out.push(Action::AttackWith {
                    bench: b as u8,
                    index: i as u8,
                });
            }
        }
    }
    out
}

/// Attacks of the opponent's Active Pokémon (when it passes `filter`) `Op::CopyOppActiveAttack`
/// may use (`copyable_attacks`).
fn opp_attacks(state: &State, owner: usize, filter: Filter) -> Vec<Action> {
    match state.players[1 - owner].active.as_ref() {
        Some(active) if passive::fits_mon(state, filter, active) => {
            copyable_attacks(state, owner, active.top_card())
        }
        _ => Vec::new(),
    }
}

/// `Attack(i)` for each attack of card `c` the owner may use as their attack (`locked_attack`).
/// An attack that copies an attack may be copied too; it copies by its own text (`MAX_COPIES`
/// ends the chain).
fn copyable_attacks(state: &State, owner: usize, c: CardId) -> Vec<Action> {
    copyable_with(state, owner, c, program)
}

/// `copyable_attacks` with the program lookup passed in (tests leave a text without a program).
fn copyable_with(
    state: &State,
    owner: usize,
    c: CardId,
    program: impl Fn(&Source) -> Option<&'static [Op]>,
) -> Vec<Action> {
    (0..card(c).attacks.len() as u8)
        .filter(|&i| !locked_attack(state, owner, c, i, &program))
        .map(Action::Attack)
        .collect()
}

/// May attack `i` of `text_card` not be copied now? It has no program (`program` finds it; rule
/// 6: never played as vanilla), or its text forbids using it now (`Op::CantUseIf`, as in
/// `attack::blocker`). A lock on the copier (a `CantUseAttack` marker) doesn't count: the
/// copier's attack is the copying one (https://compendium.pokegym.net/ruling/545/).
fn locked_attack(
    state: &State,
    owner: usize,
    text_card: CardId,
    i: u8,
    program: impl Fn(&Source) -> Option<&'static [Op]>,
) -> bool {
    let source = Source::Attack {
        card: text_card,
        index: i,
    };
    program(&source).is_none_or(|ops| cant_use(state, owner, &source, ops))
}

/// Engine guard, not a rule: the most copies one attack may nest (a copy of an attack that
/// copies, and so on). A copying op that many deep does nothing, so a chain of copies always
/// ends.
const MAX_COPIES: usize = 3;

/// How many copies the running attack is nested in (`use_effect`'s attack frames).
fn copies(state: &State) -> usize {
    let copy = |f: &&EffectFrame| f.by_attack && matches!(f.source, Source::Attack { .. });
    state.effects.iter().filter(copy).count()
}

/// Options of an attack damage choice op right now.
pub(super) fn options(state: &State, f: &EffectFrame, op: Op) -> Vec<Action> {
    match op {
        Op::CopyBenchAttack(_)
        | Op::CopyOppActiveAttack(_)
        | Op::CopyHeldAttack
        | Op::CopyOppAnyAttack
        | Op::CopyAttack
            if copies(state) >= MAX_COPIES =>
        {
            Vec::new()
        }
        Op::DamageTo {
            targets, target, ..
        } if f.chosen.len() < targets as usize => {
            let mut slots = target_slots(state, f.owner, target, |_| true);
            slots.retain(|&(side, slot)| !f.chosen.contains(&(side_player(side, f.owner), slot)));
            slot_actions(slots)
        }
        // The attack's own Pokémon needs all `count` Energy for the bonus. A copied attack (Seek
        // Inspiration, Memory Helix) may take it with as many as the copier has, even none: the
        // official Q&A ruling provided by the owner (Rulings Compendium #2352).
        Op::MayDiscardEnergyForBonus { energy, count, .. } if f.count == 0 => {
            let copied = match f.source {
                Source::Attack { card: c, .. } => {
                    (state.players[f.owner].active.as_ref()).is_some_and(|a| a.top_card() != c)
                }
                _ => false,
            };
            if copied || units_providing(state, f.owner, energy) >= count as usize {
                vec![Action::Yes, Action::Done]
            } else {
                Vec::new()
            }
        }
        Op::CopyBenchAttack(prefix) => bench_attacks(state, f.owner, prefix),
        Op::CopyOppActiveAttack(filter) => opp_attacks(state, f.owner, filter),
        // A revealed Pokémon with an attack to use, then that attack (`discarded` remembers the
        // Pokémon). `Done` first: "you may".
        Op::CopyHeldAttack => match f.discarded {
            None => {
                let usable =
                    |c| fits(Filter::Pokemon, c) && !copyable_attacks(state, f.owner, c).is_empty();
                choose(distinct(&f.held, usable), true)
            }
            Some(c) => copyable_attacks(state, f.owner, c),
        },
        // The hand was revealed (public). `Done`: "you may".
        Op::UseOppSupporter => {
            let usable = |c| fits(Filter::Supporter, c) && can_use_trainer(state, f.owner, c);
            choose(distinct(&state.players[1 - f.owner].hand, usable), true)
        }
        // A Pokémon of theirs with an attack to copy, then which one.
        Op::CopyOppAnyAttack => match f.target {
            None => {
                let has_one =
                    |m: &InPlay| !copyable_attacks(state, f.owner, m.top_card()).is_empty();
                slot_actions(target_slots(state, f.owner, Target::OppAny, has_one))
            }
            Some((p, s)) => {
                let top = state.players[p].slot(s).expect("in play").top_card();
                copyable_attacks(state, f.owner, top)
            }
        },
        // Even a single attack is a question (the card is public, so is the choice).
        Op::CopyAttack => match f.discarded {
            Some(c) if fits(Filter::PokemonNoRuleBox, c) => (0..card(c).attacks.len() as u8)
                .filter(|&i| !locked_attack(state, f.owner, c, i, program))
                .map(Action::Attack)
                .collect(),
            _ => Vec::new(),
        },
        // The same Pokémon may be chosen again.
        Op::DamageRepeat { times, target, .. } if f.chosen.len() < times as usize => {
            slot_actions(target_slots(state, f.owner, target, |_| true))
        }
        Op::DamageToByCounters(_, target) if f.chosen.is_empty() => {
            slot_actions(target_slots(state, f.owner, target, |_| true))
        }
        Op::DamageToFlips { per, .. } => {
            if !f.chosen.is_empty() || total(state, f.owner, &f.source, per) == 0 {
                return Vec::new();
            }
            slot_actions(target_slots(state, f.owner, Target::OppAny, |_| true))
        }
        Op::DamageToPer { per, target, .. } => {
            // A snipe per count: the one target, unless the count is 0.
            if !f.chosen.is_empty() || total(state, f.owner, &f.source, per) == 0 {
                return Vec::new();
            }
            slot_actions(target_slots(state, f.owner, target, |_| true))
        }
        _ => Vec::new(),
    }
}

/// The owner's Active's attached Energy providing `t`, in attach order.
// ponytail: no choice of which; it only matters once the Energy differ (Special Energy)
fn energy_providing(state: &State, owner: usize, t: EnergyType) -> Vec<CardId> {
    let filter = Filter::EnergyOfType(t);
    match state.players[owner].active.as_ref() {
        Some(a) => a
            .energy
            .iter()
            .copied()
            .filter(|&e| energy::attached_fits(state, owner, a, filter, e))
            .collect(),
        None => Vec::new(),
    }
}

/// The units of `t` the owner's Active's Energy provides (`units_of`): Neo Upper Energy on a
/// Stage 2 Pokémon is 2.
fn units_providing(state: &State, owner: usize, t: EnergyType) -> usize {
    let units = |e| units_of(state, owner, Slot::Active, e) as usize;
    energy_providing(state, owner, t)
        .into_iter()
        .map(units)
        .sum()
}

/// The coin ops whose coins change only their frame (`CoinStart`), so Backtrack Badge may undo and
/// flip them again (`offer_reflip`; `FlipBranch`, `DamageFlipEach` and `DamageToFlips` are the run
/// loop's own: `flip_then_damage`).
pub(super) fn frame_coins(op: Op) -> bool {
    matches!(
        op,
        Op::FlipOrStop
            | Op::FlipOrStopOnHeads
            | Op::FlipAllOrStop(_)
            | Op::FlipCoins { .. }
            | Op::FlipCoinsTimes(_)
            | Op::FlipUntilTailsBonus(_)
            | Op::FlipUntilTailsTimes
            | Op::FlipPerTimes(_)
            | Op::FlipAfter(_)
            | Op::FlipAfterPer(_)
            | Op::FlipUntilTailsHeads
    )
}

/// Attack damage to the owner's own Pokémon: only "attacks do N less damage" changes it
/// (`damage::deals_less`).
fn hurt_own(state: &mut State, owner: usize, slot: Slot, amount: u16) {
    let less = deals_less(state, owner);
    deal_own_damage(state, owner, slot, amount.saturating_sub(less));
}

/// `amount` damage to each Pokémon of `target`: `This`, `MyBench`, `MyBenchDamaged` and `MyNamed`
/// hurt the owner's own side (`hurt_own`); `OppBench`, `OppBenchDamaged`, `OppAny`,
/// `OppAnyDamaged` and `OppAnyEx` hit the opponent's (the Active takes Weakness and Resistance, a
/// Benched Pokémon neither).
fn damage_each(state: &mut State, rng: &mut ChaCha8Rng, owner: usize, amount: u16, target: Target) {
    let ignore = frame(state).ignore;
    let (mine, theirs) = (&state.players[owner], &state.players[1 - owner]);
    let (my_bench, their_bench) = (mine.bench.len() as u8, theirs.bench.len() as u8);
    let their_active = theirs.active.is_some();
    // The damaged ones only, or the ex only, among their Pokémon of the target.
    let hurt = |m: &InPlay| match target {
        Target::OppBenchDamaged | Target::OppAnyDamaged => m.damage > 0,
        Target::OppAnyEx => m.top().has_subtype("ex"),
        _ => true,
    };
    match target {
        Target::This => {
            let slot = this_slot(state, top(state));
            hurt_own(state, owner, slot, amount);
        }
        Target::MyBench => {
            for i in 0..my_bench {
                hurt_own(state, owner, Slot::Bench(i), amount);
            }
        }
        Target::MyBenchDamaged => {
            let damaged: Vec<u8> = (0..my_bench)
                .filter(|&i| mine.bench[i as usize].damage > 0)
                .collect();
            for i in damaged {
                hurt_own(state, owner, Slot::Bench(i), amount);
            }
        }
        Target::OppBench
        | Target::OppBenchDamaged
        | Target::OppAny
        | Target::OppAnyDamaged
        | Target::OppAnyEx => {
            let with_active = matches!(
                target,
                Target::OppAny | Target::OppAnyDamaged | Target::OppAnyEx
            );
            if with_active && their_active && theirs.active.as_ref().is_some_and(hurt) {
                deal_attack_damage(state, rng, owner, Slot::Active, amount, ignore);
            }
            for i in 0..their_bench {
                let theirs = &state.players[1 - owner];
                if hurt(&theirs.bench[i as usize]) {
                    deal_attack_damage(state, rng, owner, Slot::Bench(i), amount, ignore);
                }
            }
        }
        // Every own Pokémon (Active or Bench) whose name starts with the prefix.
        Target::MyNamed(prefix) => {
            let mut slots = Vec::new();
            if mine
                .active
                .as_ref()
                .is_some_and(|m| m.top().name.starts_with(prefix))
            {
                slots.push(Slot::Active);
            }
            for (i, m) in mine.bench.iter().enumerate() {
                if m.top().name.starts_with(prefix) {
                    slots.push(Slot::Bench(i as u8));
                }
            }
            for slot in slots {
                hurt_own(state, owner, slot, amount);
            }
        }
        other => panic!("{other:?} is not hurt by DamageEach"),
    }
}

/// An attack damage op that needs no choice.
pub(super) fn execute(state: &mut State, rng: &mut ChaCha8Rng, owner: usize, op: Op) {
    match op {
        Op::FlipOrStop => {
            let heads = flip_coin(state, rng, owner);
            frame(state).stopped = !heads;
        }
        Op::FlipAllOrStop(n) => {
            let heads = flip_coins(state, rng, owner, n);
            frame(state).stopped = heads < n as u16;
        }
        Op::FlipOrStopOnHeads => {
            let heads = flip_coin(state, rng, owner);
            frame(state).stopped = heads;
        }
        Op::AttackDamage => {
            let f = frame(state);
            let Source::Attack { card: c, index } = f.source else {
                panic!("only an attack deals attack damage")
            };
            let printed = card(c).attacks[index as usize].damage;
            let total = printed * f.times.unwrap_or(1) + f.bonus;
            let ignore = f.ignore;
            if state.players[1 - owner].active.is_some() {
                let dealt = deal_attack_damage(state, rng, owner, Slot::Active, total, ignore);
                frame(state).dealt = dealt;
            }
        }
        Op::Ignore(what) => frame(state).ignore = Some(what),
        Op::ExAttackBonus(n) => state.flags.ex_attack_bonus += n,
        Op::TurnAttackBonus(filter, n) => state.flags.attack_bonuses.push((filter, n)),
        Op::TeraExtraPrize => state.flags.tera_extra_prize = true,
        Op::NamedExtraPrize(prefix, n) => state.flags.named_extra_prize = Some((prefix, n)),
        Op::ExtraPrizeThisAttack => state.flags.attack_extra_prize = true,
        Op::BonusDamage(n, cond) => {
            let source = frame(state).source;
            if holds(state, owner, &source, cond) {
                frame(state).bonus += n;
            }
        }
        Op::FlipUntilTailsBonus(n) => {
            while flip_coin(state, rng, owner) {
                frame(state).bonus += n;
            }
        }
        Op::FlipCoins { coins, per } => {
            let heads = flip_coins(state, rng, owner, coins);
            frame(state).bonus += per * heads;
        }
        Op::FlipBonusByHeads { coins, bonus } => {
            debug_assert!(coins <= 3, "bonus has 4 entries: 0..=3 heads");
            let heads = flip_coins(state, rng, owner, coins);
            frame(state).bonus += bonus[(heads as usize).min(3)];
        }
        // `FlipAfter` counts the same heads, but stands after the damage.
        Op::FlipCoinsTimes(coins) | Op::FlipAfter(coins) => {
            let heads = flip_coins(state, rng, owner, coins);
            frame(state).times = Some(heads);
        }
        // `FlipUntilTailsHeads` counts the same heads, but stands after the damage.
        Op::FlipUntilTailsTimes | Op::FlipUntilTailsHeads => {
            let mut heads = 0;
            while flip_coin(state, rng, owner) {
                heads += 1;
            }
            frame(state).times = Some(heads);
        }
        Op::DamageEach { amount, target } => damage_each(state, rng, owner, amount, target),
        // The same damage `n` times: `amount` for each thing `per` counts.
        Op::DamageEachPer {
            amount,
            target,
            per,
        } => {
            let source = frame(state).source;
            let n = count(state, owner, &source, per);
            if n > 0 {
                damage_each(state, rng, owner, amount * n, target);
            }
        }
        Op::Times(c) => {
            let source = frame(state).source;
            let n = count(state, owner, &source, c);
            frame(state).times = Some(n);
        }
        // The count is used up: the printed damage stays as it is.
        Op::TimesToBonus(n) => {
            let f = frame(state);
            f.bonus += n * f.times.take().unwrap_or(0);
        }
        Op::BonusPer(n, c) => {
            let source = frame(state).source;
            let per = count(state, owner, &source, c);
            frame(state).bonus += n * per;
        }
        Op::AddDamage(n) => frame(state).bonus += n,
        Op::LessPer(n, c) => {
            let source = frame(state).source;
            let Source::Attack { card: id, index } = source else {
                panic!("only an attack does less damage")
            };
            let printed = card(id).attacks[index as usize].damage;
            let less = n * total(state, owner, &source, c);
            let f = frame(state);
            f.times = Some(0);
            f.bonus += printed.saturating_sub(less);
        }
        // `FlipAfterPer` counts the same heads, but stands after the damage.
        Op::FlipPerTimes(c) | Op::FlipAfterPer(c) => {
            let source = frame(state).source;
            let coins = total(state, owner, &source, c).min(u8::MAX as u16) as u8;
            let heads = flip_coins(state, rng, owner, coins);
            frame(state).times = Some(heads);
        }
        Op::UseDiscardedSupporter => {
            if let Some(c) = frame(state).discarded
                && fits(Filter::Supporter, c)
                && can_use_trainer(state, owner, c)
            {
                use_effect(state, owner, Source::Trainer(c));
            }
        }
        // The opponent flips: `times` is the number of tails.
        Op::FlipPerTails(c) => {
            let source = frame(state).source;
            let coins = total(state, owner, &source, c).min(u8::MAX as u16) as u8;
            let heads = flip_coins(state, rng, 1 - owner, coins);
            frame(state).times = Some(coins as u16 - heads);
        }
        Op::Retaliate => {
            // The counters were counted when the Pokémon was hit. A shield against this side's
            // attack effects stops them.
            let f = state.effects.last().expect("an effect is running");
            let Source::Retaliate(_, n) = f.source else {
                unreachable!("only a Retaliate frame runs this op");
            };
            if let Some((opp, slot)) = attacker_slot(state, owner)
                && !shielded(state, owner, opp, slot, false)
            {
                put_counters(state, opp, slot, n);
            }
        }
        other => panic!("{other:?} is not interpreted yet"),
    }
}

/// The opponent's Pokémon, the Active first, then the Bench in order.
fn opp_slots(state: &State, owner: usize) -> Vec<Slot> {
    let theirs = &state.players[1 - owner];
    let mut slots = Vec::new();
    if theirs.active.is_some() {
        slots.push(Slot::Active);
    }
    slots.extend((0..theirs.bench.len() as u8).map(Slot::Bench));
    slots
}

/// `DamageFlipEach`, and `DamageToFlips` once its Pokémon is chosen: all coins first, then the
/// damage, so Backtrack Badge may ask in between. With no coins in `times` yet, it flips them into
/// `times` (the heads; for `DamageFlipEach` one bit per Pokémon of `opp_slots`) and returns `true`:
/// the op stays for the Badge's question (`offer_reflip`). Then it deals the damage and returns
/// `false`.
pub(super) fn flip_then_damage(
    state: &mut State,
    rng: &mut ChaCha8Rng,
    owner: usize,
    op: Op,
) -> bool {
    let f = frame(state);
    let (ignore, source, times) = (f.ignore, f.source, f.times.take());
    match (op, times) {
        (Op::DamageFlipEach(_), None) => {
            let mut heads = 0;
            for i in 0..opp_slots(state, owner).len() {
                if flip_coin(state, rng, owner) {
                    heads |= 1 << i;
                }
            }
            frame(state).times = Some(heads);
            true
        }
        (Op::DamageFlipEach(amount), Some(heads)) => {
            for (i, slot) in opp_slots(state, owner).into_iter().enumerate() {
                if heads & (1 << i) != 0 {
                    deal_attack_damage(state, rng, owner, slot, amount, ignore);
                }
            }
            false
        }
        (Op::DamageToFlips { per, .. }, None) => {
            let coins = total(state, owner, &source, per).min(u8::MAX as u16) as u8;
            frame(state).times = Some(flip_coins(state, rng, owner, coins));
            true
        }
        (Op::DamageToFlips { amount, .. }, Some(heads)) => {
            let (_, slot) = frame(state).chosen[0];
            deal_attack_damage(state, rng, owner, slot, amount * heads, ignore);
            false
        }
        _ => unreachable!("only the two flip-then-damage ops"),
    }
}

/// An answer to an attack damage choice op.
pub(super) fn apply(
    state: &mut State,
    rng: &mut ChaCha8Rng,
    owner: usize,
    op: Op,
    action: &Action,
) {
    match (op, action) {
        (Op::DamageToPer { amount, per, .. }, Action::ChooseSlot { slot, .. }) => {
            let owner = frame(state).owner;
            let f = frame(state);
            let (ignore, source) = (f.ignore, f.source);
            let damage = amount * total(state, owner, &source, per);
            deal_attack_damage(state, rng, owner, *slot, damage, ignore);
            frame(state).chosen.push((1 - owner, *slot));
        }
        // The coins and the damage follow in the run loop (`flip_then_damage`).
        (Op::DamageToFlips { .. }, Action::ChooseSlot { slot, .. }) => {
            frame(state).chosen.push((1 - owner, *slot));
        }
        (Op::DamageToByCounters(amount, _), Action::ChooseSlot { slot, .. }) => {
            let (ignore, owner) = (frame(state).ignore, frame(state).owner);
            let target = state.players[1 - owner]
                .slot(*slot)
                .expect("a Pokémon was chosen");
            let damage = amount * (target.damage / 10);
            deal_attack_damage(state, rng, owner, *slot, damage, ignore);
            frame(state).chosen.push((1 - owner, *slot));
        }
        (Op::DamageRepeat { amount, times, .. }, Action::ChooseSlot { slot, .. }) => {
            frame(state).chosen.push((1 - owner, *slot));
            if frame(state).chosen.len() == times as usize {
                // One portion per Pokémon: 20 for each time it was chosen, in the order first chosen.
                let ignore = frame(state).ignore;
                let chosen = frame(state).chosen.clone();
                let mut slots: Vec<Slot> = Vec::new();
                for &(_, s) in &chosen {
                    if !slots.contains(&s) {
                        slots.push(s);
                    }
                }
                for s in slots {
                    let hits = chosen.iter().filter(|&&(_, c)| c == s).count() as u16;
                    deal_attack_damage(state, rng, owner, s, amount * hits, ignore);
                }
            }
        }
        (Op::DamageTo { amount, .. }, Action::ChooseSlot { side, slot }) => {
            // Their Pokémon take attack damage; the owner's own Benched Pokémon take none of its modifiers.
            if *side == Side::Mine {
                hurt_own(state, owner, *slot, amount);
            } else {
                let ignore = frame(state).ignore;
                deal_attack_damage(state, rng, owner, *slot, amount, ignore);
            }
            frame(state).chosen.push((side_player(*side, owner), *slot));
        }
        (
            Op::MayDiscardEnergyForBonus {
                energy,
                count,
                bonus,
            },
            Action::Yes,
        ) => {
            // The first ones attached, until their units reach `count` (`units_of`).
            let mut paid = 0;
            for e in energy_providing(state, owner, energy) {
                if paid >= count {
                    break;
                }
                paid += units_of(state, owner, Slot::Active, e);
                discard_attacker_energy(state, owner, Slot::Active, e);
            }
            frame(state).bonus += bonus;
            next_op(state);
        }
        // A copy runs as a nested attack frame of the same attacker (`use_effect`).
        (Op::CopyAttack, Action::Attack(i)) => {
            let copied = frame(state).discarded.expect("a Pokémon was discarded");
            let source = Source::Attack {
                card: copied,
                index: *i,
            };
            use_effect(state, owner, source);
        }
        (Op::CopyOppActiveAttack(_), Action::Attack(i)) => {
            let copied = state.players[1 - owner]
                .active
                .as_ref()
                .expect("the opponent has an Active")
                .top_card();
            let source = Source::Attack {
                card: copied,
                index: *i,
            };
            use_effect(state, owner, source);
        }
        (Op::CopyOppAnyAttack, Action::ChooseSlot { slot, .. }) => {
            frame(state).target = Some((1 - owner, *slot));
        }
        (Op::CopyOppAnyAttack, Action::Attack(i)) => {
            let (p, slot) = frame(state).target.expect("a Pokémon was chosen");
            let copied = state.players[p].slot(slot).expect("in play").top_card();
            let source = Source::Attack {
                card: copied,
                index: *i,
            };
            use_effect(state, owner, source);
        }
        (Op::CopyBenchAttack(_), Action::AttackWith { bench, index }) => {
            let copied = state.players[owner].bench[*bench as usize].top_card();
            let source = Source::Attack {
                card: copied,
                index: *index,
            };
            use_effect(state, owner, source);
        }
        (Op::CopyHeldAttack, Action::ChooseCard(c)) => frame(state).discarded = Some(*c),
        (Op::CopyHeldAttack, Action::Attack(i)) => {
            let copied = frame(state).discarded.take().expect("a Pokémon was chosen");
            let source = Source::Attack {
                card: copied,
                index: *i,
            };
            use_effect(state, owner, source);
        }
        // The card stays in their hand.
        (Op::UseOppSupporter, Action::ChooseCard(c)) => {
            use_effect(state, owner, Source::Trainer(*c));
        }
        (_, Action::Done) => next_op(state),
        (_, other) => unreachable!("{other:?} is not an option of {op:?}"),
    }
}

/// Choices this step took so far, and the most it takes, for an attack damage op.
pub(super) fn prompt(f: &EffectFrame, op: Op) -> (u8, u8) {
    match op {
        Op::DamageTo { targets, .. } => (f.chosen.len() as u8, targets),
        Op::DamageToPer { .. } | Op::DamageToFlips { .. } | Op::DamageToByCounters(..) => {
            (f.chosen.len() as u8, 1)
        }
        Op::DamageRepeat { times, .. } => (f.chosen.len() as u8, times),
        // The Pokémon, then the attack.
        Op::CopyOppAnyAttack => (f.target.is_some() as u8, 2),
        _ => (0, 1),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{blank_state, print};

    /// A copied attack without a program is never offered (rule 6: no vanilla play).
    #[test]
    fn a_copied_attack_without_a_program_is_never_offered() {
        let s = blank_state(3, 0);
        // Cresselia SFA 21: Healing Pirouette and Crescent Purge.
        let cresselia = print("SFA", "21");
        let both = vec![Action::Attack(0), Action::Attack(1)];
        assert_eq!(copyable_attacks(&s, 0, cresselia), both);
        let second_missing = |source: &Source| match source {
            Source::Attack { index: 1, .. } => None,
            _ => program(source),
        };
        assert_eq!(
            copyable_with(&s, 0, cresselia, second_missing),
            vec![Action::Attack(0)]
        );
        assert!(copyable_with(&s, 0, cresselia, |_| None).is_empty());
    }
}
