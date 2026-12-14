//! Attack templates whose damage depends on a count or a condition.

use super::{at_least, at_most, energy_type, on_this, small, times};
use crate::cards::EnergyType;
use crate::effects::{Cond, Count, Filter, Ignore, Op, Target, Who, Zone};
use crate::state::Special;

/// Attack: `n` more damage per `count`.
fn bonus(n: &u16, count: Count) -> Vec<Op> {
    vec![Op::BonusPer(*n, count), Op::AttackDamage]
}

/// The tests of the count and multi-target families (`tests/rules/counts.rs`).
const TIMES: &str = "times_counts_set_the_damage";

const BONUS: &str = "bonus_per_count_adds_to_printed_damage";

/// The tests of the opponent's-Active bonus templates (`tests/rules/bonus_conditions.rs`).
const BONUS_TYPES: &str = "bonus_against_ex_evolution_stage_and_type";

const BONUS_AFFECTED: &str = "bonus_against_a_damaged_or_affected_active";

const NOTHING: &str = "attacks_that_do_nothing_unless_the_active_qualifies";

const ENERGY_COMPARED: &str = "bonus_from_energy_compared_with_their_active";

/// The tests of the board, hand and prize templates.
const BOARD: &str = "bonus_from_my_board_and_hand";

const PRIZES: &str = "bonus_from_prize_counts";

const NOTHING_IF: &str = "attacks_that_do_nothing_without_their_condition";

/// The tests of the damage-count templates (`tests/rules/damage_per_count.rs`).
const TIMES_MORE: &str = "times_counts_on_both_sides_set_the_damage";

const MORE: &str = "more_damage_per_count";

const LESS: &str = "less_damage_per_count";

const COINS: &str = "coin_per_count_attacks";

const DISCARD_ALL: &str = "discard_all_of_a_type_for_damage";

const DISCARD_UP_TO: &str = "discard_up_to_energy_from_this_pokemon_counts_for_damage";

const DISCARD_BACK: &str = "discard_pile_energy_counts_then_goes_back";

/// Attack: `n` more damage when `cond` holds.
fn bonus_if(n: &u16, cond: Cond) -> Vec<Op> {
    vec![Op::BonusDamage(*n, cond), Op::AttackDamage]
}

/// Attack: does nothing unless every condition holds.
fn nothing_unless(conds: &[Cond]) -> Vec<Op> {
    let mut ops: Vec<Op> = conds.iter().map(|&c| Op::StopUnless(c)).collect();
    ops.push(Op::AttackDamage);
    ops
}

/// Attack: `n` less damage per `count`.
fn less(n: &u16, count: Count) -> Vec<Op> {
    vec![Op::LessPer(*n, count), Op::AttackDamage]
}

/// Attack: a coin per `count`, the printed damage per heads.
fn coin_per(count: Count) -> Vec<Op> {
    vec![Op::FlipPerTimes(count), Op::AttackDamage]
}

/// My Pokémon in play passing the filter.
fn mine(filter: Filter) -> Count {
    Count::Pokemon(Target::MyAny, filter)
}

/// Energy cards passing the filter on the Pokémon of `target`.
fn energy_of(target: Target, filter: Filter) -> Count {
    Count::Energy(target, filter)
}

/// My Benched Pokémon whose name starts with `prefix` (one card name does, see the test).
fn on_bench(prefix: &'static str) -> Count {
    Count::Pokemon(Target::MyBench, Filter::NamePrefix(prefix))
}

/// The Special Condition a text names (only the ones the count texts use).
fn named(name: &str) -> Option<Special> {
    match name {
        "Poisoned" => Some(Special::Poisoned),
        "Burned" => Some(Special::Burned),
        "Confused" => Some(Special::Confused),
        _ => None,
    }
}

/// The opponent's Active Pokémon has damage counters.
const DAMAGED: Cond = Cond::CountAtLeast(Count::DamageCounters(Target::OppActive), 1);

/// The attack program of a key of this family, and the test that checks it; `None` when
/// no arm fits.
pub(super) fn template(key: &str, p: &[u16]) -> Option<(&'static str, Vec<Op>)> {
    let fits = Cond::OppActiveFits;
    let of_type = |t: EnergyType| Cond::OppActiveFits(Filter::PokemonOfType(t));
    let found = match (key, p) {
        // Counts. "N damage for each" prints "N×" (the text's number) and "N more damage for
        // each" prints "N+" (pinned by `data_shapes_match_the_templates`).
        ("This attack does # damage for each of your Pokémon in play.", [_]) => {
            (TIMES, times(Count::InPlay(Who::Me)))
        }
        ("This attack does # damage for each of your Benched Pokémon.", [_]) => {
            (TIMES, times(Count::Benched(Who::Me)))
        }
        ("This attack does # damage for each of your opponent's Benched Pokémon.", [_]) => {
            (TIMES, times(Count::Benched(Who::Opp)))
        }
        ("This attack does # damage for each of your opponent's Pokémon ex in play.", [_]) => {
            (TIMES, times(Count::OppExInPlay))
        }
        ("This attack does # damage for each card in your hand.", [_]) => {
            (TIMES, times(Count::Hand(Who::Me)))
        }
        ("This attack does # damage for each Prize card you have taken.", [_]) => {
            (TIMES, times(Count::PrizesTaken(Who::Me)))
        }
        ("This attack does # damage for each Prize card your opponent has taken.", [_]) => {
            (TIMES, times(Count::PrizesTaken(Who::Opp)))
        }
        ("This attack does # damage for each damage counter on this Pokémon.", [_]) => {
            (TIMES, times(Count::DamageCounters(Target::This)))
        }
        (
            "This attack does # damage for each damage counter on your opponent's Active Pokémon.",
            [_],
        ) => (TIMES, times(Count::DamageCounters(Target::OppActive))),
        ("This attack does # damage for each Energy attached to this Pokémon.", [_]) => {
            (TIMES, times(Count::Energy(Target::This, Filter::Energy)))
        }
        ("This attack does # damage for each Basic Energy attached to this Pokémon.", [_]) => (
            TIMES,
            times(Count::Energy(Target::This, Filter::BasicEnergy)),
        ),
        (
            "This attack does # damage for each Energy attached to your opponent's Active Pokémon.",
            [_],
        ) => (
            TIMES,
            times(Count::Energy(Target::OppActive, Filter::Energy)),
        ),
        (
            "This attack does # damage for each Energy attached to all of your opponent's Pokémon.",
            [_],
        ) => (TIMES, times(Count::Energy(Target::OppAny, Filter::Energy))),
        ("This attack does # damage for each % Energy attached to this Pokémon.", [_, t]) => {
            let filter = Filter::EnergyOfType(energy_type(t)?);
            (TIMES, times(Count::Energy(Target::This, filter)))
        }
        (
            "This attack does # damage for each % Energy attached to all of your Pokémon.",
            [_, t],
        ) => {
            let filter = Filter::EnergyOfType(energy_type(t)?);
            (TIMES, times(Count::Energy(Target::MyAny, filter)))
        }
        ("This attack does # more damage for each of your Benched Pokémon.", [n]) => {
            (BONUS, bonus(n, Count::Benched(Who::Me)))
        }
        ("This attack does # more damage for each of your opponent's Benched Pokémon.", [n]) => {
            (BONUS, bonus(n, Count::Benched(Who::Opp)))
        }
        ("This attack does # more damage for each Prize card your opponent has taken.", [n]) => {
            (BONUS, bonus(n, Count::PrizesTaken(Who::Opp)))
        }
        ("This attack does # more damage for each damage counter on this Pokémon.", [n]) => {
            (BONUS, bonus(n, Count::DamageCounters(Target::This)))
        }
        (
            "This attack does # more damage for each damage counter on your opponent's Active Pokémon.",
            [n],
        ) => (BONUS, bonus(n, Count::DamageCounters(Target::OppActive))),
        (
            "This attack does # more damage for each damage counter on all of your opponent's Pokémon.",
            [n],
        ) => (BONUS, bonus(n, Count::DamageCounters(Target::OppAny))),
        ("This attack does # more damage for each Energy attached to this Pokémon.", [n]) => {
            (BONUS, bonus(n, Count::Energy(Target::This, Filter::Energy)))
        }
        (
            "This attack does # more damage for each Energy attached to your opponent's Active Pokémon.",
            [n],
        ) => (
            BONUS,
            bonus(n, Count::Energy(Target::OppActive, Filter::Energy)),
        ),
        (
            "This attack does # more damage for each Energy attached to both Active Pokémon.",
            [n],
        ) => (
            BONUS,
            bonus(n, Count::Energy(Target::BothActive, Filter::Energy)),
        ),
        ("This attack does # more damage for each % Energy attached to this Pokémon.", [n, t]) => {
            let filter = Filter::EnergyOfType(energy_type(t)?);
            (BONUS, bonus(n, Count::Energy(Target::This, filter)))
        }
        (
            "This attack does # more damage for each % Energy attached to all of your Pokémon.",
            [n, t],
        ) => {
            let filter = Filter::EnergyOfType(energy_type(t)?);
            (BONUS, bonus(n, Count::Energy(Target::MyAny, filter)))
        }
        (
            "If your opponent's Active Pokémon is a Pokémon ex, this attack does # more damage.",
            [n],
        )
        | (
            "If your opponent's Active Pokémon is a Pokémon ex or Pokémon V, this attack does # more damage.",
            [n],
        ) => (BONUS_TYPES, bonus_if(n, Cond::OppActiveIsEx)),
        (
            "If your opponent's Active Pokémon is an Evolution Pokémon, this attack does # more damage.",
            [n],
        ) => (BONUS_TYPES, bonus_if(n, fits(Filter::Evolution))),
        (
            "If your opponent's Active Pokémon is an Evolution Pokémon, this attack does # more damage, and discard all Energy from this Pokémon.",
            [n],
        ) => {
            let evolution = fits(Filter::Evolution);
            let ops = vec![
                Op::BonusDamage(*n, evolution),
                Op::AttackDamage,
                Op::StopUnless(evolution),
                Op::DiscardAllEnergyThis,
            ];
            (BONUS_TYPES, ops)
        }
        (
            "If your opponent's Active Pokémon is a Stage # Pokémon, this attack does # more damage.",
            [1, n],
        ) => (BONUS_TYPES, bonus_if(n, fits(Filter::Stage1))),
        (
            "If your opponent's Active Pokémon is a Stage # Pokémon, this attack does # more damage.",
            [2, n],
        ) => (BONUS_TYPES, bonus_if(n, fits(Filter::Stage2))),
        (
            "If your opponent's Active Pokémon is a Darkness Pokémon, this attack does # more damage.",
            [n],
        ) => (BONUS_TYPES, bonus_if(n, of_type(EnergyType::Darkness))),
        (
            "If your opponent's Active Pokémon is a Metal Pokémon, this attack does # more damage.",
            [n],
        ) => (BONUS_TYPES, bonus_if(n, of_type(EnergyType::Metal))),
        (
            "If your opponent's Active Pokémon is a Psychic Pokémon, this attack does # more damage.",
            [n],
        ) => (BONUS_TYPES, bonus_if(n, of_type(EnergyType::Psychic))),
        (
            "If your opponent's Active Pokémon already has any damage counters on it, this attack does # more damage.",
            [n],
        ) => (BONUS_AFFECTED, bonus_if(n, DAMAGED)),
        ("If your opponent's Active Pokémon is Poisoned, this attack does # more damage.", [n]) => {
            let poisoned = Cond::OppActiveAffected(named("Poisoned"));
            (BONUS_AFFECTED, bonus_if(n, poisoned))
        }
        ("If your opponent's Active Pokémon is Burned, this attack does # more damage.", [n]) => {
            let burned = Cond::OppActiveAffected(named("Burned"));
            (BONUS_AFFECTED, bonus_if(n, burned))
        }
        ("If your opponent's Active Pokémon is Confused, this attack does # more damage.", [n]) => {
            let confused = Cond::OppActiveAffected(named("Confused"));
            (BONUS_AFFECTED, bonus_if(n, confused))
        }
        (
            "If your opponent's Active Pokémon is affected by a Special Condition, this attack does # more damage.",
            [n],
        ) => (BONUS_AFFECTED, bonus_if(n, Cond::OppActiveAffected(None))),
        ("If your opponent's Active Pokémon isn't Burned, this attack does nothing.", []) => {
            let burned = Cond::OppActiveAffected(named("Burned"));
            (NOTHING, nothing_unless(&[burned]))
        }
        ("If your opponent's Active Pokémon isn't Confused, this attack does nothing.", []) => {
            let confused = Cond::OppActiveAffected(named("Confused"));
            (NOTHING, nothing_unless(&[confused]))
        }
        (
            "If your opponent's Active Pokémon isn't a Pokémon ex, this attack does nothing. This attack's damage isn't affected by Weakness or Resistance.",
            [],
        ) => {
            let ops = vec![
                Op::StopUnless(Cond::OppActiveIsEx),
                Op::Ignore(Ignore::WeaknessResistance),
                Op::AttackDamage,
            ];
            (NOTHING, ops)
        }
        (
            "If your opponent's Active Pokémon has no damage counters on it before this attack does damage, this attack does nothing.",
            [],
        ) => (NOTHING, nothing_unless(&[DAMAGED])),
        (
            "If this Pokémon and your opponent's Active Pokémon have the same amount of Energy attached, this attack does # more damage.",
            [n],
        ) => (ENERGY_COMPARED, bonus_if(n, Cond::SameEnergyAsOppActive)),
        (
            "If this Pokémon has more Energy attached than your opponent's Active Pokémon, this attack does # more damage.",
            [n],
        ) => (ENERGY_COMPARED, bonus_if(n, Cond::MoreEnergyThanOppActive)),
        // Conditions on the board, the hand and the Prize cards.
        ("If you have at least # % Energy in play, this attack does # more damage.", [k, t, n]) => {
            let energy = Count::Energy(Target::MyAny, Filter::EnergyOfType(energy_type(t)?));
            (BOARD, bonus_if(n, at_least(energy, k)?))
        }
        (
            "If this Pokémon has # or more % Energy attached, this attack does # more damage.",
            [k, t, n],
        ) => {
            let energy = on_this(Filter::EnergyOfType(energy_type(t)?));
            (BOARD, bonus_if(n, at_least(energy, k)?))
        }
        ("If this Pokémon has any % Energy attached, this attack does # more damage.", [t, n])
        | ("If this Pokémon has any % Energy attaches, this attack does # more damage.", [t, n]) => {
            (BOARD, bonus_if(n, Cond::ThisHasEnergy(energy_type(t)?)))
        }
        (
            "If this Pokémon has any Special Energy attached, this attack does # more damage.",
            [n],
        ) => {
            let special = at_least(on_this(Filter::SpecialEnergy), &1)?;
            (BOARD, bonus_if(n, special))
        }
        ("If this Pokémon has any damage counters on it, this attack does # more damage.", [n]) => {
            let damaged = at_least(Count::DamageCounters(Target::This), &1)?;
            (BOARD, bonus_if(n, damaged))
        }
        ("If this Pokémon has no damage counters on it, this attack does # more damage.", [n]) => {
            let clean = at_most(Count::DamageCounters(Target::This), &0)?;
            (BOARD, bonus_if(n, clean))
        }
        (
            "If you have # or more Basic % Energy cards in your discard pile, this attack does # more damage.",
            [k, t, n],
        ) => {
            let filter = Filter::BasicEnergyOfType(energy_type(t)?);
            let cards = Count::InZone(Who::Me, Zone::Discard, filter);
            (BOARD, bonus_if(n, at_least(cards, k)?))
        }
        ("If there are # or fewer cards in your deck, this attack does # more damage.", [k, n]) => {
            let deck = Count::InZone(Who::Me, Zone::Deck, Filter::Any);
            (BOARD, bonus_if(n, at_most(deck, k)?))
        }
        ("If you have no cards in your hand, this attack does # more damage.", [n]) => {
            (BOARD, bonus_if(n, at_most(Count::Hand(Who::Me), &0)?))
        }
        (
            "If your Benched Pokémon have any damage counters on them, this attack does # more damage.",
            [n],
        ) => {
            let hurt = at_least(Count::Damaged(Target::MyBench), &1)?;
            (BOARD, bonus_if(n, hurt))
        }
        (
            "If the Retreat Cost of your opponent's Active Pokémon is ColorlessColorless or more, this attack does # more damage.",
            [n],
        ) => (
            "aero_chase_needs_a_retreat_cost_of_two",
            bonus_if(n, at_least(Count::OppRetreatCost, &2)?),
        ),
        (
            "If this Pokémon moved from your Bench to the Active Spot this turn, this attack does # more damage.",
            [n],
        ) => (
            "moved_to_active_template_adds_the_bonus",
            bonus_if(n, Cond::ThisMovedToActiveThisTurn),
        ),
        ("If this Pokémon was healed during this turn, this attack does # more damage.", [n]) => (
            "healed_this_turn_template_adds_the_bonus",
            bonus_if(n, Cond::ThisHealedThisTurn),
        ),
        ("If you have any Metal Pokémon on your Bench, this attack does # more damage.", [n]) => {
            let metal = Count::Pokemon(Target::MyBench, Filter::PokemonOfType(EnergyType::Metal));
            (BOARD, bonus_if(n, at_least(metal, &1)?))
        }
        (
            "If your opponent has any Future Pokémon in play, this attack does # more damage.",
            [n],
        ) => {
            let future = Count::Pokemon(Target::OppAny, Filter::HasSubtype("Future"));
            (
                "iron_smasher_needs_a_future_pokemon_of_theirs_in_play",
                bonus_if(n, at_least(future, &1)?),
            )
        }
        (
            "If your opponent's Active Pokémon has no Retreat Cost, this attack does # more damage.",
            [n],
        ) => (
            "chomp_whole_needs_their_active_to_have_no_retreat_cost",
            bonus_if(n, at_most(Count::OppRetreatCost, &0)?),
        ),
        (
            "If your opponent has any Water Pokémon in play, this attack does # more damage.",
            [n],
        ) => {
            let water = Count::Pokemon(Target::OppAny, Filter::PokemonOfType(EnergyType::Water));
            (BOARD, bonus_if(n, at_least(water, &1)?))
        }
        (
            "If your opponent has # or more Benched Pokémon, this attack does # more damage.",
            [k, n],
        ) => (BOARD, bonus_if(n, at_least(Count::Benched(Who::Opp), k)?)),
        (
            "If you have the same number of cards in your hand as your opponent, this attack does # more damage.",
            [n],
        ) => (BOARD, bonus_if(n, Cond::SameHandSize)),
        (
            "If your opponent has # or fewer Prize cards remaining, this attack does # more damage.",
            [k, n],
        ) => (PRIZES, bonus_if(n, Cond::OppPrizesAtMost(small(k)?))),
        (
            "If your opponent has exactly # Prize card remaining, this attack does # more damage.",
            [1, n],
        ) => (PRIZES, bonus_if(n, Cond::OppPrizesAtMost(1))),
        (
            "If you have exactly # Prize cards remaining, this attack does # more damage.",
            [6, n],
        ) => {
            let all_six = at_least(Count::PrizesLeft(Who::Me), &6)?;
            (PRIZES, bonus_if(n, all_six))
        }
        (
            "If you have more Prize cards remaining than your opponent, this attack does # more damage.",
            [n],
        ) => (PRIZES, bonus_if(n, Cond::MorePrizesThanOpp)),
        ("If there is no Stadium in play, this attack does nothing.", []) => {
            (NOTHING_IF, nothing_unless(&[Cond::StadiumInPlay]))
        }
        ("If you don't have exactly # cards in your hand, this attack does nothing.", [k]) => {
            let conds = [
                at_least(Count::Hand(Who::Me), k)?,
                at_most(Count::Hand(Who::Me), k)?,
            ];
            (NOTHING_IF, nothing_unless(&conds))
        }
        (
            "If you don't have the same number of cards in your hand as your opponent, this attack does nothing.",
            [],
        ) => (NOTHING_IF, nothing_unless(&[Cond::SameHandSize])),
        ("If you have # or fewer Benched Pokémon, this attack does nothing.", [k]) => {
            let more = at_least(Count::Benched(Who::Me), &(k + 1))?;
            (NOTHING_IF, nothing_unless(&[more]))
        }
        (
            "If you don't have Lunatone on your Bench, this attack does nothing. This attack's damage isn't affected by Weakness or Resistance.",
            [],
        ) => {
            let lunatone = on_bench("Lunatone");
            let ops = vec![
                Op::StopUnless(at_least(lunatone, &1)?),
                Op::Ignore(Ignore::WeaknessResistance),
                Op::AttackDamage,
            ];
            (NOTHING_IF, ops)
        }
        ("If you don't have Uxie and Azelf on your Bench, this attack does nothing.", []) => {
            let both = [
                at_least(on_bench("Uxie"), &1)?,
                at_least(on_bench("Azelf"), &1)?,
            ];
            (NOTHING_IF, nothing_unless(&both))
        }
        (
            "If your opponent doesn't have exactly # or # Prize cards remaining, this attack does nothing.",
            [a, b],
        ) if *b == a + 1 => {
            let conds = [
                at_least(Count::PrizesLeft(Who::Opp), a)?,
                at_most(Count::PrizesLeft(Who::Opp), b)?,
            ];
            (NOTHING_IF, nothing_unless(&conds))
        }
        // Damage counts.
        (
            "This attack does # damage for each Colorless in your opponent's Active Pokémon's Retreat Cost.",
            [_],
        ) => (TIMES_MORE, times(Count::OppRetreatCost)),
        ("This attack does # damage for each Energy attached to all Pokémon.", [_]) => {
            (TIMES_MORE, times(energy_of(Target::Any, Filter::Energy)))
        }
        (
            "This attack does # damage for each % Energy attached to all of your opponent's Pokémon.",
            [_, t],
        ) => {
            let filter = Filter::EnergyOfType(energy_type(t)?);
            (TIMES_MORE, times(energy_of(Target::OppAny, filter)))
        }
        (
            "This attack does # damage for each Special Energy attached to all of your opponent's Pokémon.",
            [_],
        ) => (
            TIMES_MORE,
            times(energy_of(Target::OppAny, Filter::SpecialEnergy)),
        ),
        (
            "This attack does # damage for each Special Energy card attached to this Pokémon.",
            [_],
        ) => (TIMES_MORE, times(on_this(Filter::SpecialEnergy))),
        ("This attack does # damage for each Item card in your opponent's discard pile.", [_]) => (
            TIMES_MORE,
            times(Count::InZone(Who::Opp, Zone::Discard, Filter::Item)),
        ),
        (
            "This attack does # damage for each Special Condition affecting your opponent's Active Pokémon.",
            [_],
        ) => (TIMES_MORE, times(Count::OppActiveConditions)),
        (
            "This attack does # damage for each damage counter on all of your Benched Fighting Pokémon.",
            [_],
        ) => {
            let fighting = Target::MyBenchOfType(EnergyType::Fighting);
            (TIMES_MORE, times(Count::DamageCounters(fighting)))
        }
        ("This attack does # damage for each of your Basic Pokémon in play.", [_]) => {
            (TIMES_MORE, times(mine(Filter::BasicPokemon)))
        }
        ("This attack does # damage for each of your Grass Pokémon in play.", [_]) => (
            TIMES_MORE,
            times(mine(Filter::PokemonOfType(EnergyType::Grass))),
        ),
        ("This attack does # damage for each of your Stage # Pokémon in play.", [_, 1]) => {
            (TIMES_MORE, times(mine(Filter::Stage1)))
        }
        ("This attack does # damage for each of your Stage # Pokémon in play.", [_, 2]) => {
            (TIMES_MORE, times(mine(Filter::Stage2)))
        }
        (
            "This attack does # damage for each of your Pokémon in play that has the @ attack.",
            [_],
        ) => (TIMES_MORE, times(Count::WithThisAttack)),
        (
            "This attack does # damage for each of your Pokémon that has any damage counters on it.",
            [_],
        ) => (TIMES_MORE, times(Count::Damaged(Target::MyAny))),
        (
            "This attack does # damage for each of your opponent's Pokémon ex and Pokémon V in play.",
            [_],
        ) => (TIMES_MORE, times(Count::OppExInPlay)),
        (
            "This attack does # more damage for each Colorless in your opponent's Active Pokémon's Retreat Cost.",
            [n],
        ) => (MORE, bonus(n, Count::OppRetreatCost)),
        ("This attack does # more damage for each Energy card in your discard pile.", [n]) => (
            MORE,
            bonus(n, Count::InZone(Who::Me, Zone::Discard, Filter::Energy)),
        ),
        ("This attack does # more damage for each Stage # Pokémon on your Bench.", [n, 1]) => (
            MORE,
            bonus(n, Count::Pokemon(Target::MyBench, Filter::Stage1)),
        ),
        ("This attack does # more damage for each Stage # Pokémon on your Bench.", [n, 2]) => (
            MORE,
            bonus(n, Count::Pokemon(Target::MyBench, Filter::Stage2)),
        ),
        (
            "This attack does # more damage for each of your Benched Pokémon that has any % Energy attached.",
            [n, t],
        ) => {
            let filter = Filter::EnergyOfType(energy_type(t)?);
            (MORE, bonus(n, Count::HasEnergy(Target::MyBench, filter)))
        }
        (
            "This attack does # more damage for each of your Benched Pokémon that has any damage counters on it.",
            [n],
        ) => (MORE, bonus(n, Count::Damaged(Target::MyBench))),
        ("This attack does # more damage for each of your Evolution Pokémon in play.", [n]) => {
            (MORE, bonus(n, mine(Filter::Evolution)))
        }
        (
            "This attack does # more damage for each of your opponent's Pokémon in play that has an Ability.",
            [n],
        ) => {
            let abilities = Count::Pokemon(Target::OppAny, Filter::PokemonWithAbility);
            (MORE, bonus(n, abilities))
        }
        (
            "This attack does # more damage for each Prize card your opponent has taken. Discard an Energy from this Pokémon.",
            [n],
        ) => {
            let ops = vec![
                Op::BonusPer(*n, Count::PrizesTaken(Who::Opp)),
                Op::AttackDamage,
                Op::DiscardEnergyThis {
                    count: 1,
                    filter: Filter::Energy,
                },
            ];
            (MORE, ops)
        }
        (
            "This attack does # more damage for each Prize card your opponent has taken. This Pokémon also does # damage to itself.",
            [n, hurt],
        ) => {
            let ops = vec![
                Op::BonusPer(*n, Count::PrizesTaken(Who::Opp)),
                Op::AttackDamage,
                Op::DamageEach {
                    amount: *hurt,
                    target: Target::This,
                },
            ];
            (MORE, ops)
        }
        (
            "This attack does # less damage for each Colorless in your opponent's Active Pokémon's Retreat Cost.",
            [n],
        ) => (LESS, less(n, Count::OppRetreatCost)),
        (
            "This attack does # less damage for each Energy attached to your opponent's Active Pokémon.",
            [n],
        ) => (LESS, less(n, energy_of(Target::OppActive, Filter::Energy))),
        ("This attack does # less damage for each damage counter on this Pokémon.", [n]) => {
            (LESS, less(n, Count::DamageCounters(Target::This)))
        }
        (
            "Flip a coin for each Energy attached to this Pokémon. This attack does # damage for each heads.",
            [_],
        ) => (COINS, coin_per(on_this(Filter::Energy))),
        (
            "Flip a coin for each % Energy attached to this Pokémon. This attack does # damage for each heads.",
            [t, _],
        ) => (
            COINS,
            coin_per(on_this(Filter::EnergyOfType(energy_type(t)?))),
        ),
        (
            "Flip a coin for each Energy attached to both Active Pokémon. This attack does # damage for each heads.",
            [_],
        ) => (
            COINS,
            coin_per(energy_of(Target::BothActive, Filter::Energy)),
        ),
        (
            "Flip a coin for each Darkness Pokémon you have in play. This attack does # damage for each heads.",
            [_],
        ) => {
            let dark = Filter::PokemonOfType(EnergyType::Darkness);
            (COINS, coin_per(mine(dark)))
        }
        (
            "Discard all % Energy from this Pokémon. This attack does # damage for each card you discarded in this way.",
            [t, _],
        ) => {
            let filter = Filter::EnergyOfType(energy_type(t)?);
            let discard = Op::DiscardAllThis {
                filter,
                times: true,
            };
            (DISCARD_ALL, vec![discard, Op::AttackDamage])
        }
        (
            "Discard up to # % Energy from this Pokémon. This attack does # damage for each card you discarded in this way.",
            [n, t, _],
        ) => {
            let discard = Op::MayDiscardEnergyThis {
                max: small(n)?,
                filter: Filter::EnergyOfType(energy_type(t)?),
            };
            (DISCARD_UP_TO, vec![discard, Op::AttackDamage])
        }
        (
            "Discard any amount of Basic Energy from this Pokémon, and this attack does # damage for each card you discarded in this way.",
            [_],
        ) => {
            let discard = Op::MayDiscardEnergyThis {
                max: u8::MAX,
                filter: Filter::BasicEnergy,
            };
            (
                "voltaic_hammer_discards_any_basic_energy_for_damage",
                vec![discard, Op::AttackDamage],
            )
        }
        (
            "This attack does # damage for each Basic % Energy card in your discard pile. Then, shuffle those cards into your deck.",
            [_, t],
        ) => {
            let filter = Filter::BasicEnergyOfType(energy_type(t)?);
            let ops = vec![
                Op::Times(Count::InZone(Who::Me, Zone::Discard, filter)),
                Op::AttackDamage,
                Op::DiscardIntoDeck(filter),
            ];
            (DISCARD_BACK, ops)
        }
        _ => return None,
    };
    Some(found)
}
