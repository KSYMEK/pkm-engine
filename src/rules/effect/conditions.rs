//! What a program asks the board: conditions (`holds`) and counts (`count`, `counted`).

use std::iter::once;

use super::targets::{has_subtype, hurt_slots, reachable_counters};
use super::{
    PRIZE_COUNT, attacker_slot, candy_slots, energy, evolve, evolves_onto, fits, has_energy,
    passive, players, recoverable, removable_cards, target_slots, zone,
};
use crate::cards::{CardId, EnergyType, Stage, card, provides};
use crate::effects::{Cond, Count, Filter, Target};
use crate::state::{InPlay, PlayerState, Rotation, Slot, Source, Special, State};

/// Is `m` an evolved Pokémon (more than one card) passing `filter` (a type reads `passive::types`)?
pub(super) fn evolved_fits(state: &State, filter: Filter, m: &InPlay) -> bool {
    m.cards.len() > 1 && passive::fits_mon(state, filter, m)
}

fn in_play(p: &PlayerState) -> Vec<&InPlay> {
    p.active.iter().chain(&p.bench).collect()
}

/// The Pokémon whose attack or Ability started the effect; none for a Trainer.
fn this_pokemon(state: &State, owner: usize, source: Source) -> Option<&InPlay> {
    let me = &state.players[owner];
    match source {
        Source::Trainer(_) | Source::Retaliate(..) | Source::Rule(..) => None,
        Source::Attack { .. } => me.active.as_ref(),
        Source::Ability { slot, .. } => me.slot(slot),
    }
}

pub(super) fn holds(state: &State, owner: usize, source: &Source, cond: Cond) -> bool {
    let (me, opp) = (&state.players[owner], &state.players[1 - owner]);
    match cond {
        Cond::AllInPlay(f) => in_play(me).iter().all(|m| passive::fits_mon(state, f, m)),
        Cond::All(conds) => conds.iter().all(|&c| holds(state, owner, source, c)),
        Cond::AnyOf(conds) => conds.iter().any(|&c| holds(state, owner, source, c)),
        // The card under the top one, in the turn it was put on.
        Cond::ThisEvolvedFrom(name) => this_pokemon(state, owner, *source).is_some_and(|m| {
            let under = m.cards.len().checked_sub(2).map(|i| m.cards[i]);
            m.turn_played == state.turn && under.is_some_and(|c| card(c).name == name)
        }),
        Cond::OppActiveKnockedOut => opp
            .active
            .as_ref()
            .is_some_and(|m| passive::knocked_out(state, m)),
        Cond::AllBenchDamaged => !me.bench.is_empty() && me.bench.iter().all(|m| m.damage > 0),
        Cond::BonusAdded => state.effects.last().is_some_and(|f| f.bonus > 0),
        // One Pokémon attacks in a turn: the last one, unless it is this one.
        Cond::OtherAttackedLastTurn(f) => {
            let this = this_pokemon(state, owner, *source)
                .is_some_and(|m| m.used_attacks.iter().any(|&(t, _)| t + 2 == state.turn));
            !this && state.attacker_last[owner].is_some_and(|c| fits(f, c))
        }
        Cond::ThisUsedAttackLastTurn(name) => this_pokemon(state, owner, *source)
            .is_some_and(|m| m.used_attacks.contains(&(state.turn.wrapping_sub(2), name))),
        Cond::CountersReach(t) => state.effects.last().is_some_and(|f| {
            !reachable_counters(state, f, target_slots(state, owner, t, |_| true)).is_empty()
        }),
        Cond::KoNamedLastTurn(prefix) => state.ko_cards_last[owner]
            .iter()
            .any(|&c| card(c).name.starts_with(prefix)),
        Cond::ActiveOfType(t) => me
            .active
            .as_ref()
            .is_some_and(|m| passive::types(state, m).contains(&t)),
        Cond::ActiveIs(f) => me
            .active
            .as_ref()
            .is_some_and(|m| passive::fits_mon(state, f, m)),
        Cond::CountAtLeast(c, n) => count(state, owner, source, c) >= n as u16,
        // Checked while the played card is still in hand, so "other" is one fewer.
        Cond::OtherCardsInHand(n) => me.hand.len() > n as usize,
        Cond::HandEvolvesThis => this_pokemon(state, owner, *source)
            .is_some_and(|m| me.hand.iter().any(|&c| evolves_onto(c, m))),
        Cond::InZone(z, f) => zone(state, owner, z)
            .iter()
            .any(|&c| fits(f, c) && recoverable(z, c)),
        Cond::OppHasBench => !opp.bench.is_empty(),
        Cond::OppHasFaceDownPrize => opp.face_down_prizes() > 0,
        Cond::MyHasBench => !me.bench.is_empty(),
        Cond::MyBenchSpace => me.bench.len() < passive::bench_limit(state, owner),
        Cond::MyTeraInPlay => passive::tera_in_play(state, owner),
        Cond::InPlay(f) => in_play(me).iter().any(|m| passive::fits_mon(state, f, m)),
        Cond::StadiumInPlay => state.stadium.is_some(),
        Cond::MorePrizesThanOpp => me.prizes.len() > opp.prizes.len(),
        Cond::MyStage2InPlay => in_play(me)
            .iter()
            .any(|m| m.top().stage() == Some(Stage::Stage2)),
        Cond::KoDuringOppLastTurn => state.ko_last_turn[owner],
        Cond::KoByAttackLastTurn => state.ko_by_attack_last[owner],
        Cond::UsedAttackLastTurn(name) => state.attack_names_last[owner].contains(&name),
        Cond::KoNamedByAttackLastTurn(prefix) => state.ko_attack_cards_last[owner]
            .iter()
            .any(|&c| card(c).name.starts_with(prefix)),
        Cond::ThisHealedThisTurn => {
            this_pokemon(state, owner, *source).is_some_and(|m| m.healed_turn == state.turn)
        }
        Cond::OppPrizesAtMost(n) => opp.prizes.len() <= n as usize,
        Cond::CopiesInHand(n) => match source {
            Source::Trainer(c) => {
                let copies = me.hand.iter().filter(|&&h| card(h).name == card(*c).name);
                copies.count() >= n as usize
            }
            _ => false,
        },
        Cond::OppToolSpecialOrStadium => {
            state.stadium.is_some() || in_play(opp).iter().any(|m| !removable_cards(m).is_empty())
        }
        Cond::OppPokemonHasToolOrSpecial => {
            in_play(opp).iter().any(|m| !removable_cards(m).is_empty())
        }
        Cond::OppHandAtMost(n) => opp.hand.len() <= n as usize,
        Cond::ActiveEnergyAtLeast(n) => me
            .active
            .as_ref()
            .is_some_and(|a| energy::count(state, owner, a, Filter::Energy) >= n as u16),
        Cond::SupporterPlayed(name) => {
            // The turn flags are the current player's.
            let played = state.flags.supporter;
            state.current == owner && played.is_some_and(|c| card(c).name.contains(name))
        }
        Cond::SupporterPlayedSubtype(subtype) => {
            let played = state.flags.supporter;
            state.current == owner && played.is_some_and(|c| card(c).has_subtype(subtype))
        }
        Cond::ExtraEnergy(n) => match (source, this_pokemon(state, owner, *source)) {
            (Source::Attack { card, index }, Some(mon)) => {
                let cost = passive::attack_cost(state, owner, *card, *index).len();
                energy::count(state, owner, mon, Filter::Energy) as usize >= cost + n as usize
            }
            _ => false,
        },
        Cond::ThisHasTool => {
            this_pokemon(state, owner, *source).is_some_and(|m| !m.tools.is_empty())
        }
        Cond::OppActiveHasTool => opp.active.as_ref().is_some_and(|m| !m.tools.is_empty()),
        Cond::OppStadiumInPlay => state.stadium.is_some_and(|(_, p)| p != owner),
        Cond::MyStadiumInPlay => state.stadium.is_some_and(|(_, p)| p == owner),
        Cond::ToolInPlay => in_play(me)
            .iter()
            .chain(&in_play(opp))
            .any(|m| !m.tools.is_empty()),
        Cond::OppPokemonHasEnergyOf(f) => in_play(opp)
            .iter()
            .any(|m| has_energy(state, 1 - owner, m, f)),
        Cond::ThisHasEnergyCard(f) => this_pokemon(state, owner, *source)
            .is_some_and(|m| m.energy.iter().any(|&e| fits(f, e))),
        Cond::ThisHasEnergy(t) => this_pokemon(state, owner, *source)
            .is_some_and(|m| energy::count(state, owner, m, Filter::EnergyOfType(t)) > 0),
        Cond::OppActiveIsEx => opp
            .active
            .as_ref()
            .is_some_and(|m| m.top().has_subtype("ex")),
        Cond::OppPokemonHasEnergy => in_play(opp).iter().any(|m| !m.energy.is_empty()),
        Cond::MyPokemonHasDamage => in_play(me).iter().any(|m| m.damage > 0),
        Cond::DeckNotEmpty => !me.deck.is_empty(),
        Cond::HasTarget(t) => !target_slots(state, owner, t, |_| true).is_empty(),
        Cond::MyBasicMayEvolve => evolve::basic_may_evolve(state, owner),
        Cond::HasHealTarget(t, recover) => !hurt_slots(state, owner, t, recover).is_empty(),
        Cond::MyPokemonHasEnergy(f) => in_play(me).iter().any(|m| has_energy(state, owner, m, f)),
        Cond::ThisIsActive => match source {
            Source::Trainer(_) | Source::Retaliate(..) | Source::Rule(..) => false,
            Source::Attack { .. } => true,
            Source::Ability { slot, .. } => *slot == Slot::Active,
        },
        Cond::OtherPokemonHasEnergy(f) => {
            let own = match source {
                Source::Ability { slot, .. } => Some(*slot),
                _ => None,
            };
            let slots = once(Slot::Active).chain((0..me.bench.len() as u8).map(Slot::Bench));
            slots
                .filter(|s| Some(*s) != own)
                .filter_map(|s| me.slot(s))
                .any(|m| has_energy(state, owner, m, f))
        }
        Cond::ThisHpAtMost(n) => this_pokemon(state, owner, *source)
            .is_some_and(|m| passive::max_hp(state, m).saturating_sub(m.damage) <= n),
        Cond::ThisOnBench => {
            matches!(
                source,
                Source::Ability {
                    slot: Slot::Bench(_),
                    ..
                }
            )
        }
        // "Your first turn": turn 1 for the first player, turn 2 for the second.
        Cond::RareCandyTarget => {
            state.turn > 2
                && state.evolve_lock_turn[owner] != state.turn
                && me
                    .hand
                    .iter()
                    .any(|&c| !candy_slots(state, owner, c).is_empty())
        }
        Cond::MayYes => state.effects.last().is_some_and(|f| f.may),
        // `DiscardAttached` remembers the Tool it discarded.
        Cond::HeadsBetween(lo, hi) => {
            let heads = state.effects.last().and_then(|f| f.times).unwrap_or(0);
            (lo as u16..=hi as u16).contains(&heads)
        }
        Cond::OppHasEvolved => in_play(opp)
            .iter()
            .any(|m| evolved_fits(state, Filter::Pokemon, m)),
        Cond::DiscardedTool => state.effects.last().is_some_and(|f| f.discarded.is_some()),
        Cond::BenchEnergyFitsActive => me.active.as_ref().is_some_and(|a| {
            let gives = |m: &InPlay| m.energy.iter().any(|&e| energy::can_attach(e, a));
            me.bench.iter().any(gives)
        }),
        Cond::HandEnergyFitsActive => me.active.as_ref().is_some_and(|a| {
            let goes = |&c: &CardId| fits(Filter::Energy, c) && energy::can_attach(c, a);
            me.hand.iter().any(goes)
        }),
        Cond::HasEvolved(f) => in_play(me).iter().any(|m| evolved_fits(state, f, m)),
        Cond::AttachedToActive => state
            .effects
            .last()
            .is_some_and(|f| f.attached == Some((owner, Slot::Active))),
        Cond::CountAtMost(c, n) => count(state, owner, source, c) <= n as u16,
        Cond::OppActiveFits(f) => opp.active.as_ref().is_some_and(|m| match f {
            Filter::BasicPokemon => passive::plays_as_basic(m),
            _ => passive::fits_mon(state, f, m),
        }),
        Cond::OppActiveAffected(s) => opp.active.as_ref().is_some_and(|m| affected(m, s)),
        Cond::ThisAffected(s) => {
            this_pokemon(state, owner, *source).is_some_and(|m| affected(m, s))
        }
        Cond::StadiumNamed(name) => state
            .stadium
            .is_some_and(|(c, _)| card(c).name.contains(name)),
        Cond::SameEnergyAsOppActive => {
            let (mine, theirs) = energies(state, owner, source);
            mine == theirs
        }
        Cond::MoreEnergyThanOppActive => {
            let (mine, theirs) = energies(state, owner, source);
            mine > theirs
        }
        Cond::SameHandSize => state.players[owner].hand.len() == opp.hand.len(),
        Cond::HandAtMostCount(c) => me.hand.len() as u16 <= count(state, owner, source, c),
        Cond::ThisMovedToActiveThisTurn => {
            this_pokemon(state, owner, *source).is_some_and(|m| m.to_active_turn == state.turn)
        }
        Cond::WentSecond => state.first_player != owner,
        Cond::NotMyFirstTurn => state.turn != if state.first_player == owner { 1 } else { 2 },
        // What the attack's hit was, recorded when it was dealt (`damage::deal_attack_damage`).
        // Latent: any of the owner's Pokémon, not the holder. The same while an attack damages one
        // Active Pokémon of theirs (`hit_in_active`), which every current attack does.
        Cond::HitForWeakness => in_play(me).iter().any(|m| m.hit_in_active && m.hit_weak),
        Cond::HitForAtLeast(n) => in_play(me)
            .iter()
            .any(|m| m.hit_in_active && m.hit_damage >= n),
        Cond::AttackerFits(f) => attacker_slot(state, owner)
            .and_then(|(p, s)| state.players[p].slot(s))
            .is_some_and(|m| passive::fits_mon(state, f, m)),
        Cond::MyFirstTurn => state.turn == if state.first_player == owner { 1 } else { 2 },
        Cond::ActiveHasWorkingAbility(name) => {
            me.active
                .as_ref()
                .is_some_and(|m| fits(Filter::AbilityNamed(name), m.top_card()))
                && passive::abilities_on(state, owner, Slot::Active)
        }
        Cond::SharedTypeInPlay => in_play(me).iter().any(|m| {
            let theirs = in_play(opp);
            let shared =
                |t: &EnergyType| theirs.iter().any(|o| passive::types(state, o).contains(t));
            passive::types(state, m).iter().any(shared)
        }),
    }
}

/// The Pokémon `target` names, each with its owner, for counting (never a choice).
pub(super) fn counted(
    state: &State,
    owner: usize,
    source: Source,
    target: Target,
) -> Vec<(usize, &InPlay)> {
    let (me, opp) = (&state.players[owner], &state.players[1 - owner]);
    let them = 1 - owner;
    match target {
        Target::This => {
            let mon = this_pokemon(state, owner, source);
            mon.into_iter().map(|m| (owner, m)).collect()
        }
        Target::OppActive => opp.active.iter().map(|m| (them, m)).collect(),
        Target::OppAny => in_play(opp).into_iter().map(|m| (them, m)).collect(),
        Target::MyAny => in_play(me).into_iter().map(|m| (owner, m)).collect(),
        Target::MyNamed(prefix) => {
            let named = in_play(me)
                .into_iter()
                .filter(|m| m.top().name.starts_with(prefix));
            named.map(|m| (owner, m)).collect()
        }
        Target::BothActive => {
            let mine = me.active.iter().map(|m| (owner, m));
            mine.chain(opp.active.iter().map(|m| (them, m))).collect()
        }
        // Benches and both sides.
        Target::MyBench => me.bench.iter().map(|m| (owner, m)).collect(),
        Target::OppBench => opp.bench.iter().map(|m| (them, m)).collect(),
        Target::Any => {
            let mine = in_play(me).into_iter().map(|m| (owner, m));
            mine.chain(in_play(opp).into_iter().map(|m| (them, m)))
                .collect()
        }
        Target::MyBenchOfType(t) => {
            let of_type = me
                .bench
                .iter()
                .filter(|m| passive::types(state, m).contains(&t));
            of_type.map(|m| (owner, m)).collect()
        }
        Target::MyBenchNamed(prefix) => {
            let named = me.bench.iter().filter(|m| m.top().name.starts_with(prefix));
            named.map(|m| (owner, m)).collect()
        }
        Target::MySubtype(s) => {
            let with = in_play(me).into_iter().filter(|m| has_subtype(m, s));
            with.map(|m| (owner, m)).collect()
        }
        Target::MyBenchDamaged => {
            let damaged = me.bench.iter().filter(|m| m.damage > 0);
            damaged.map(|m| (owner, m)).collect()
        }
        Target::MyBenchSubtype(subtype) => {
            let fits = me.bench.iter().filter(|m| has_subtype(m, subtype));
            fits.map(|m| (owner, m)).collect()
        }
        Target::OppAnyDamaged => {
            let damaged = in_play(opp).into_iter().filter(|m| m.damage > 0);
            damaged.map(|m| (them, m)).collect()
        }
        Target::OppActiveBasic => {
            let basic = opp.active.iter().filter(|m| passive::plays_as_basic(m));
            basic.map(|m| (them, m)).collect()
        }
        Target::OppCounters(n) => {
            let exact = in_play(opp)
                .into_iter()
                .filter(|m| m.damage == n as u16 * 10);
            exact.map(|m| (them, m)).collect()
        }
        Target::OppAnyEx => {
            let ex = in_play(opp)
                .into_iter()
                .filter(|m| m.top().has_subtype("ex"));
            ex.map(|m| (them, m)).collect()
        }
        Target::OppWithSpecialEnergy => {
            let special = in_play(opp)
                .into_iter()
                .filter(|m| passive::fits_mon(state, Filter::WithSpecialEnergy, m));
            special.map(|m| (them, m)).collect()
        }
        other => panic!("{other:?} is not counted"),
    }
}

/// What `c` counts right now, for the effect's owner.
pub(super) fn count(state: &State, owner: usize, source: &Source, c: Count) -> u16 {
    let opp = &state.players[1 - owner];
    let n = match c {
        Count::Benched(who) => players(who, owner)
            .map(|p| state.players[p].bench.len())
            .sum(),
        Count::InPlay(who) => players(who, owner)
            .map(|p| in_play(&state.players[p]).len())
            .sum(),
        Count::DamageCounters(t) => counted(state, owner, *source, t)
            .iter()
            .map(|(_, m)| m.damage as usize / 10)
            .sum(),
        // Units, each Pokémon with its own owner's (Wild Growth is the owner's).
        Count::Energy(t, filter) => counted(state, owner, *source, t)
            .iter()
            .map(|&(p, m)| energy::count(state, p, m, filter) as usize)
            .sum(),
        Count::PrizesTaken(who) => players(who, owner)
            .map(|p| PRIZE_COUNT.saturating_sub(state.players[p].prizes.len()))
            .sum(),
        Count::OppExInPlay => in_play(opp)
            .iter()
            .filter(|m| m.top().has_subtype("ex"))
            .count(),
        Count::Hand(who) => players(who, owner)
            .map(|p| state.players[p].hand.len())
            .sum(),
        // Every Tool attached: two on one Pokémon count as two.
        Count::Tools(who) => players(who, owner)
            .map(|p| {
                let mons = in_play(&state.players[p]);
                mons.iter().map(|m| m.tools.len()).sum::<usize>()
            })
            .sum(),
        // The played Trainer is already in the discard pile.
        Count::OtherCopiesInDiscard => match source {
            Source::Trainer(c) => {
                let copies = state.players[owner].discard.iter();
                copies
                    .filter(|&&d| card(d).name == card(*c).name)
                    .count()
                    .saturating_sub(1)
            }
            _ => 0,
        },
        Count::InZone(who, z, filter) => players(who, owner)
            .map(|p| {
                zone(state, p, z)
                    .iter()
                    .filter(|&&c| fits(filter, c))
                    .count()
            })
            .sum(),
        Count::BenchedWithMaxHp(hp) => state.players[owner]
            .bench
            .iter()
            .filter(|m| passive::max_hp(state, m) == hp)
            .count(),
        Count::Damaged(_)
        | Count::Pokemon(..)
        | Count::PrizesLeft(_)
        | Count::OppRetreatCost
        | Count::OppActiveConditions
        | Count::WithThisAttack
        | Count::OppPrizesTakenLastTurn
        | Count::DamageTakenLastTurn
        | Count::DamagedNamed(_)
        | Count::InPlayNamed(_)
        | Count::HasEnergy(..)
        | Count::BasicEnergyTypes(_)
        | Count::DiscardedThisAttack => count_more(state, owner, source, c) as usize,
    };
    n as u16
}

/// Does `mon` have the Special Condition `s` (`None`: any of the five)?
fn affected(mon: &InPlay, s: Option<Special>) -> bool {
    match s {
        Some(s) => has_special(mon, s),
        None => [
            Special::Poisoned,
            Special::Burned,
            Special::Asleep,
            Special::Confused,
            Special::Paralyzed,
        ]
        .iter()
        .any(|&s| has_special(mon, s)),
    }
}

/// Does `mon` have the Special Condition `s`?
fn has_special(mon: &InPlay, s: Special) -> bool {
    match s {
        Special::Poisoned => mon.poisoned,
        Special::Burned => mon.burned,
        Special::Asleep => mon.rotation == Some(Rotation::Asleep),
        Special::Confused => mon.rotation == Some(Rotation::Confused),
        Special::Paralyzed => matches!(mon.rotation, Some(Rotation::Paralyzed { .. })),
    }
}

/// The Energy cards attached to this Pokémon and to the opponent's Active, in that order.
fn energies(state: &State, owner: usize, source: &Source) -> (u16, u16) {
    let mine = count(
        state,
        owner,
        source,
        Count::Energy(Target::This, Filter::Energy),
    );
    let theirs = count(
        state,
        owner,
        source,
        Count::Energy(Target::OppActive, Filter::Energy),
    );
    (mine, theirs)
}

/// Pokémon of the target that print an Ability and have it working (`abilities_on`).
fn with_ability(state: &State, owner: usize, target: Target) -> u16 {
    let sides = match target {
        Target::OppAny => vec![1 - owner],
        Target::MyAny => vec![owner],
        other => panic!("{other:?} is not counted for Pokémon with an Ability"),
    };
    let mut n = 0;
    for p in sides {
        let bench = state.players[p].bench.len() as u8;
        let slots = once(Slot::Active).chain((0..bench).map(Slot::Bench));
        for slot in slots {
            let Some(m) = state.players[p].slot(slot) else {
                continue;
            };
            if fits(Filter::PokemonWithAbility, m.top_card())
                && passive::abilities_on(state, p, slot)
            {
                n += 1;
            }
        }
    }
    n
}

/// The counts `count` hands over (the rest are its own).
fn count_more(state: &State, owner: usize, source: &Source, c: Count) -> u16 {
    match c {
        Count::Damaged(t) => {
            let mons = counted(state, owner, *source, t);
            mons.iter().filter(|(_, m)| m.damage > 0).count() as u16
        }
        Count::Pokemon(t, f) => {
            if f == Filter::PokemonWithAbility {
                return with_ability(state, owner, t);
            }
            let mons = counted(state, owner, *source, t);
            let passes = |&&(_, m): &&(usize, &InPlay)| match f {
                Filter::PokemonOfType(ty) => passive::types(state, m).contains(&ty),
                Filter::BasicPokemon => passive::plays_as_basic(m),
                Filter::Evolution
                | Filter::Stage1
                | Filter::Stage2
                | Filter::NamePrefix(_)
                | Filter::NameContains(_)
                | Filter::HasSubtype(_)
                // Several names ("Drifloon and Drifblim"): `fits` tries each filter on the card.
                | Filter::AnyOf(_) => passive::fits_mon(state, f, m),
                other => panic!("{other:?} is not counted for Pokémon"),
            };
            mons.iter().filter(passes).count() as u16
        }
        Count::DamagedNamed(name) => {
            let mons = counted(state, owner, *source, Target::MyAny);
            let has = |&&(_, m): &&(usize, &InPlay)| m.damage > 0 && m.top().name.contains(name);
            mons.iter().filter(has).count() as u16
        }
        Count::InPlayNamed(name) => {
            let mons = counted(state, owner, *source, Target::MyAny);
            let has = |&&(_, m): &&(usize, &InPlay)| m.top().name.contains(name);
            mons.iter().filter(has).count() as u16
        }
        Count::PrizesLeft(who) => players(who, owner)
            .map(|p| state.players[p].prizes.len() as u16)
            .sum(),
        Count::OppPrizesTakenLastTurn => state.prizes_taken_last[1 - owner] as u16,
        // The running frame is the attack that discarded.
        Count::DiscardedThisAttack => state.effects.last().and_then(|f| f.times).unwrap_or(0),
        Count::DamageTakenLastTurn => this_pokemon(state, owner, *source)
            .filter(|m| m.attack_damage_turn + 1 == state.turn)
            .map_or(0, |m| m.attack_damage),
        Count::OppRetreatCost => passive::retreat_cost(state, 1 - owner, Slot::Active) as u16,
        Count::OppActiveConditions => {
            let opp = &state.players[1 - owner];
            opp.active.as_ref().map_or(0, |m| {
                m.poisoned as u16 + m.burned as u16 + m.rotation.is_some() as u16
            })
        }
        Count::WithThisAttack => {
            let Source::Attack { card: c, index } = *source else {
                panic!("only an attack names its own attack")
            };
            let name = &card(c).attacks[index as usize].name;
            let mons = counted(state, owner, *source, Target::MyAny);
            let has =
                |&&(_, m): &&(usize, &InPlay)| m.top().attacks.iter().any(|a| a.name == *name);
            mons.iter().filter(has).count() as u16
        }
        Count::HasEnergy(t, f) => {
            let mons = counted(state, owner, *source, t);
            let has = |&&(p, m): &&(usize, &InPlay)| energy::count(state, p, m, f) > 0;
            mons.iter().filter(has).count() as u16
        }
        Count::BasicEnergyTypes(t) => {
            let mons = counted(state, owner, *source, t);
            let mut types: Vec<EnergyType> = mons
                .iter()
                .flat_map(|(_, m)| m.energy.iter())
                .filter(|&&e| card(e).is_basic_energy())
                .flat_map(|&e| provides(e).iter().copied())
                .collect();
            types.sort();
            types.dedup();
            types.len() as u16
        }
        other => panic!("{other:?} is counted by `count` itself"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{blank_state, energy, in_play, print};

    /// Counts over the subtype, ex and Special Energy targets go through `counted`, not a panic.
    #[test]
    fn subtype_ex_and_special_energy_targets_can_be_counted() {
        let (water, prism) = (energy(EnergyType::Water), print("BLK", "86"));
        let mut s = blank_state(3, 0);
        // Mine: Miraidon (Future) Active with 2 Water, Charmander on the Bench with 1.
        s.players[0].active = Some(in_play(print("TEF", "121"), &[water, water]));
        s.players[0].bench = vec![in_play(print("ASC", "20"), &[water])];
        // Theirs: Dragapult ex Active with Prism, Charmander on the Bench.
        s.players[1].active = Some(in_play(print("TWM", "130"), &[prism]));
        s.players[1].bench = vec![in_play(print("ASC", "20"), &[])];
        let src = Source::Trainer(print("MEG", "131"));
        let c = |count: Count| count_of(&s, &src, count);
        let future = Target::MySubtype("Future");
        assert_eq!(c(Count::Energy(future, Filter::Energy)), 2);
        assert_eq!(c(Count::Pokemon(future, Filter::HasSubtype("Basic"))), 1);
        assert_eq!(c(Count::DamageCounters(Target::MySubtype("Basic"))), 0);
        assert_eq!(
            c(Count::Pokemon(Target::OppAnyEx, Filter::HasSubtype("ex"))),
            1
        );
        assert_eq!(
            c(Count::Pokemon(
                Target::OppWithSpecialEnergy,
                Filter::HasSubtype("ex")
            )),
            1
        );
    }

    /// The other counted targets: damaged, exactly n counters, Basic subtype on the Bench, and the
    /// Active Basic.
    #[test]
    fn damaged_counters_bench_subtype_and_active_basic_targets_can_be_counted() {
        let src = Source::Trainer(print("MEG", "131"));
        let mut s = blank_state(3, 0);
        s.players[0].bench = vec![in_play(print("ASC", "20"), &[])];
        s.players[1].active = Some(in_play(print("ASC", "20"), &[]));
        s.players[1].bench = vec![in_play(print("TWM", "130"), &[])];
        s.players[1].active.as_mut().unwrap().damage = 60;
        let c = |count: Count| count_of(&s, &src, count);
        let any = Filter::HasSubtype("Basic");
        assert_eq!(c(Count::Pokemon(Target::OppAnyDamaged, any)), 1);
        assert_eq!(c(Count::Pokemon(Target::OppCounters(6), any)), 1);
        assert_eq!(c(Count::Pokemon(Target::OppCounters(5), any)), 0);
        assert_eq!(c(Count::Pokemon(Target::MyBenchSubtype("Basic"), any)), 1);
        assert_eq!(c(Count::Pokemon(Target::OppActiveBasic, any)), 1);
    }

    /// Facade's "Burned or Poisoned" is not met by Asleep, Confused or Paralyzed.
    #[test]
    fn burned_or_poisoned_ignores_the_rotation_conditions() {
        let staraptor = print("ASC", "170");
        let src = Source::Attack {
            card: staraptor,
            index: 0,
        };
        let facade = Cond::AnyOf(&[
            Cond::ThisAffected(Some(Special::Burned)),
            Cond::ThisAffected(Some(Special::Poisoned)),
        ]);
        let mut s = blank_state(3, 0);
        s.players[0].active = Some(in_play(staraptor, &[]));
        for rotation in [
            Rotation::Asleep,
            Rotation::Confused,
            Rotation::Paralyzed { since_turn: 3 },
        ] {
            s.players[0].active.as_mut().unwrap().rotation = Some(rotation);
            assert!(!holds(&s, 0, &src, facade), "{rotation:?} is not Burned");
        }
        s.players[0].active.as_mut().unwrap().burned = true;
        assert!(holds(&s, 0, &src, facade));
    }

    fn count_of(s: &State, src: &Source, c: Count) -> u16 {
        count(s, 0, src, c)
    }
}
