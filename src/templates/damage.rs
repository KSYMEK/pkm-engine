//! Attack templates about damage to other Pokémon, damage counters, healing and self-damage.

use super::{MAY_AFTER, MAY_COST, at_most, energy_type, heals, mark, may_after, on_this, small};
use crate::effects::{Cond, Count, Filter, Ignore, MarkerKind, Op, Target, When, Who, Zone};
use crate::state::Special;

/// Attack: the damage, then `amount` to each Pokémon of `target`.
fn hits_each(amount: &u16, target: Target) -> Vec<Op> {
    let amount = *amount;
    vec![Op::AttackDamage, Op::DamageEach { amount, target }]
}

/// Attack: the damage, then `amount` to `targets` different Pokémon of `target`.
fn hits_some(amount: &u16, targets: &u16, target: Target) -> Option<Vec<Op>> {
    let hit = Op::DamageTo {
        amount: *amount,
        targets: small(targets)?,
        target,
    };
    Some(vec![Op::AttackDamage, hit])
}

/// The tests of the count and multi-target families (`tests/rules/counts.rs`).
const EXTRA: &str = "extra_target_templates";

const COUNTERS: &str = "counter_placing_attacks";

const SHUFFLE_THIS: &str = "shuffle_this_into_the_deck";

/// The tests of the healing and Energy templates (`tests/rules/heal_energy.rs`).
const HEAL: &str = "heal_templates";

/// The tests of the damage-counter templates (`tests/rules/counters.rs`).
const COUNTERS_ONE: &str = "counter_attacks_pick_one_target";

const COUNTERS_EACH: &str = "counters_on_each_pokemon";

const COUNTERS_UNTIL: &str = "counters_until_remaining_hp";

const DAMAGED_BENCH: &str = "damage_to_a_damaged_benched_pokemon";

/// The tests of the snipe templates (`tests/rules/snipes.rs`).
const PAID: &str = "snipes_paid_with_energy";

const BENCH_SNIPES: &str = "bench_snipes_and_deck_condition";

const PER_ENERGY: &str = "snipes_per_attached_energy";

const IGNORING: &str = "snipes_that_ignore_weakness_and_effects";

/// Attack: the damage, then `n` counters on one chosen Pokémon of `target`.
fn counters_on(n: &u16, target: Target) -> Option<Vec<Op>> {
    let counters = Op::CountersOn {
        n: small(n)?,
        per: None,
        target,
    };
    Some(vec![Op::AttackDamage, counters])
}

/// Attack: the damage, then `n` counters on each Pokémon of `target`.
fn counters_each(n: &u16, target: Target) -> Option<Vec<Op>> {
    let counters = Op::CountersEach {
        n: small(n)?,
        target,
    };
    Some(vec![Op::AttackDamage, counters])
}

/// Attack: the damage, then counters until the remaining HP is `hp`.
fn counters_until(hp: &u16, target: Target) -> Vec<Op> {
    vec![Op::AttackDamage, Op::CountersUntilHp { hp: *hp, target }]
}

/// Every Energy of the type, discarded from this Pokémon.
fn discard_all(t: &u16) -> Option<Op> {
    let filter = Filter::EnergyOfType(energy_type(t)?);
    Some(Op::DiscardAllThis {
        filter,
        times: false,
    })
}

/// Attack: the damage, the `pay` ops, then `amount` damage to 1 of the Pokémon of `target`.
fn snipe(pay: Op, amount: &u16, target: Target) -> Vec<Op> {
    let hit = Op::DamageTo {
        amount: *amount,
        targets: 1,
        target,
    };
    vec![Op::AttackDamage, pay, hit]
}

/// Attack: `amount` damage to 1 of their Pokémon for each card of `count`.
fn snipe_per(amount: &u16, count: Count) -> Vec<Op> {
    let hit = Op::DamageToPer {
        amount: *amount,
        per: count,
        target: Target::OppAny,
    };
    vec![Op::AttackDamage, hit]
}

/// Attack: the damage ignores `what`, then `amount` damage to `targets` of their Pokémon.
fn snipe_ignoring(what: Ignore, amount: &u16, targets: &u16) -> Option<Vec<Op>> {
    let hit = Op::DamageTo {
        amount: *amount,
        targets: small(targets)?,
        target: Target::OppAny,
    };
    Some(vec![Op::Ignore(what), Op::AttackDamage, hit])
}

/// The attack program of a key of this family, and the test that checks it; `None` when
/// no arm fits.
pub(super) fn template(key: &str, p: &[u16]) -> Option<(&'static str, Vec<Op>)> {
    let dmg = Op::AttackDamage;
    let found = match (key, p) {
        ("This Pokémon also does # damage to itself.", [n]) => (
            "self_damage_hits_the_attacker_without_weakness",
            vec![
                dmg,
                Op::DamageEach {
                    amount: *n,
                    target: Target::This,
                },
            ],
        ),
        // Damage to other Pokémon, on top of the printed damage (which is 0 when the text's
        // damage is the only one).
        (
            "This attack also does # damage to # of your opponent's Benched Pokémon. (Don't apply Weakness and Resistance for Benched Pokémon.)",
            [n, k],
        ) => (EXTRA, hits_some(n, k, Target::OppBench)?),
        (
            "This attack does # damage to # of your opponent's Pokémon. (Don't apply Weakness and Resistance for Benched Pokémon.)",
            [n, k],
        ) => (EXTRA, hits_some(n, k, Target::OppAny)?),
        // Damage counters are put on, not damage: no Weakness, Resistance or defender effects.
        ("Put # damage counters on your opponent's Benched Pokémon in any way you like.", [n]) => {
            (
                COUNTERS,
                vec![dmg, Op::PlaceCounters(small(n)?, Target::OppBench)],
            )
        }
        ("Put # damage counters on your opponent's Pokémon in any way you like.", [n]) => (
            COUNTERS,
            vec![dmg, Op::PlaceCounters(small(n)?, Target::OppAny)],
        ),
        ("Place # damage counters on your opponent's Active Pokémon.", [n]) => {
            let counters = Op::CountersOn {
                n: small(n)?,
                per: None,
                target: Target::OppActive,
            };
            (COUNTERS, vec![dmg, counters])
        }
        (
            "Place # damage counters on your opponent's Active Pokémon for each card in your hand.",
            [n],
        ) => {
            let counters = Op::CountersOn {
                n: small(n)?,
                per: Some(Count::Hand(Who::Me)),
                target: Target::OppActive,
            };
            (COUNTERS, vec![dmg, counters])
        }
        ("Shuffle this Pokémon and all attached cards into your deck.", []) => {
            (SHUFFLE_THIS, vec![dmg, Op::ShuffleThisIntoDeck])
        }
        ("You may shuffle this Pokémon and all attached cards into your deck.", []) => {
            (SHUFFLE_THIS, vec![dmg, Op::MayShuffleThisIntoDeck])
        }
        (
            "This attack also does # damage to # of your Benched Pokémon. (Don't apply Weakness and Resistance for Benched Pokémon.)",
            [n, k],
        ) => (
            "damage_to_one_of_my_benched_pokemon_is_chosen_without_weakness",
            hits_some(n, k, Target::MyBench)?,
        ),
        (
            "This attack also does # damage to each Benched Pokémon (both yours and your opponent's). (Don't apply Weakness and Resistance for Benched Pokémon.)",
            [n],
        ) => {
            let mut ops = hits_each(n, Target::OppBench);
            ops.push(Op::DamageEach {
                amount: *n,
                target: Target::MyBench,
            });
            (
                "both_benches_take_damage_from_sky_wave_and_disperse_drool",
                ops,
            )
        }
        (
            "This attack also does # damage to each of your Benched Pokémon. (Don't apply Weakness and Resistance for Benched Pokémon.)",
            [n],
        ) => (EXTRA, hits_each(n, Target::MyBench)),
        (
            "This attack also does # damage to each of your opponent's Benched Pokémon. (Don't apply Weakness and Resistance for Benched Pokémon.)",
            [n],
        ) => (EXTRA, hits_each(n, Target::OppBench)),
        (
            "This attack does # damage to each of your opponent's Benched Pokémon. (Don't apply Weakness and Resistance for Benched Pokémon.)",
            [n],
        ) => (
            "wide_blast_hits_each_benched_pokemon_without_weakness",
            hits_each(n, Target::OppBench),
        ),
        (
            "This attack does # damage to each of your opponent's Pokémon. (Don't apply Weakness and Resistance for Benched Pokémon.)",
            [n],
        ) => (EXTRA, hits_each(n, Target::OppAny)),
        // Healing. "this Pokémon" never asks; "1 of your Pokémon" asks which (damaged) one.
        ("Heal # damage from this Pokémon." | "Heal # damage from this Pokémon", [n]) => {
            (HEAL, heals(n, Target::This))
        }
        ("Heal # damage from # of your Pokémon.", [n, 1]) => (HEAL, heals(n, Target::MyAny)),
        ("Heal # damage from each of your Pokémon.", [n]) => (
            "shining_feathers_heals_each_of_my_pokemon",
            vec![
                dmg,
                Op::HealEach {
                    amount: *n,
                    target: Target::MyAny,
                },
            ],
        ),
        (
            "Heal from this Pokémon the same amount of damage you did to your opponent's Active Pokémon.",
            [],
        ) => ("giga_drain_heals_what_it_dealt", vec![dmg, Op::HealDealt]),
        // Damage counters (not damage): on one chosen Pokémon, on each, or until remaining HP.
        (
            "Place # damage counters on # of your opponent's Pokémon."
            | "Put # damage counters on # of your opponent's Pokémon."
            | "Place # damage counter on # of your opponent's Pokémon.",
            [n, 1],
        ) => (COUNTERS_ONE, counters_on(n, Target::OppAny)?),
        ("Place # damage counters on # of your opponent's Benched Pokémon.", [n, 1]) => {
            (COUNTERS_ONE, counters_on(n, Target::OppBench)?)
        }
        (
            "Discard all Energy from this Pokémon and place # damage counters on # of your opponent's Pokémon.",
            [n, 1],
        ) => {
            let mut ops = counters_on(n, Target::OppAny)?;
            ops.insert(1, Op::DiscardAllEnergyThis);
            (COUNTERS_ONE, ops)
        }
        (
            "If your opponent's Active Pokémon is affected by a Special Condition, place # damage counters on # of your opponent's Benched Pokémon.",
            [n, 1],
        ) => {
            let mut ops = counters_on(n, Target::OppBench)?;
            // The damage comes first, the condition only guards the counters.
            ops.insert(1, Op::StopUnless(Cond::OppActiveAffected(None)));
            (COUNTERS_ONE, ops)
        }
        (
            "Put # damage counters on # of your opponent's Pokémon for each Basic % Energy card in your discard pile. Then, shuffle those Energy cards into your deck.",
            [n, 1, t],
        ) => {
            let filter = Filter::BasicEnergyOfType(energy_type(t)?);
            let counters = Op::CountersOn {
                n: small(n)?,
                per: Some(Count::InZone(Who::Me, Zone::Discard, filter)),
                target: Target::OppAny,
            };
            // No counter placed (every target shielded): the Energy is not shuffled in either.
            let reach = Op::StopUnless(Cond::CountersReach(Target::OppAny));
            let ops = vec![
                Op::AttackDamage,
                reach,
                counters,
                Op::DiscardIntoDeck(filter),
            ];
            (COUNTERS_ONE, ops)
        }
        ("Put # damage counters on each of your opponent's Pokémon.", [n]) => {
            (COUNTERS_EACH, counters_each(n, Target::OppAny)?)
        }
        (
            "Put # damage counters on each of your opponent's Pokémon that has any damage counters on it.",
            [n],
        ) => (COUNTERS_EACH, counters_each(n, Target::OppAnyDamaged)?),
        (
            "Put damage counters on your opponent's Active Pokémon until its remaining HP is #."
            | "Place damage counters on your opponent's Active Pokémon until its remaining HP is #.",
            [hp],
        ) => (COUNTERS_UNTIL, counters_until(hp, Target::OppActive)),
        (
            "Put damage counters on each of your opponent's Benched Pokémon until its remaining HP is #.",
            [hp],
        ) => (COUNTERS_UNTIL, counters_until(hp, Target::OppBench)),
        (
            "This attack also does # damage to # of your opponent's Benched Pokémon that has any damage counters on it. (Don't apply Weakness and Resistance for Benched Pokémon.)",
            [d, 1],
        ) => (DAMAGED_BENCH, hits_some(d, &1, Target::OppBenchDamaged)?),
        // Snipes paid with Energy. Both "and this attack does" and "This attack does" forms.
        (
            "Discard # Energy from this Pokémon, and this attack does # damage to # of your opponent's Pokémon. (Don't apply Weakness and Resistance for Benched Pokémon.)",
            [e, d, 1],
        ) => {
            let pay = Op::DiscardEnergyThis {
                count: small(e)?,
                filter: Filter::Energy,
            };
            (PAID, snipe(pay, d, Target::OppAny))
        }
        (
            "Discard # Energy from this Pokémon, and this attack does # damage to each of # of your opponent's Pokémon. (Don't apply Weakness and Resistance for Benched Pokémon.)",
            [e, d, k],
        ) => {
            let pay = Op::DiscardEnergyThis {
                count: small(e)?,
                filter: Filter::Energy,
            };
            let hit = Op::DamageTo {
                amount: *d,
                targets: small(k)?,
                target: Target::OppAny,
            };
            (
                "dual_tail_pays_two_energy_then_hits_two_pokemon",
                vec![Op::AttackDamage, pay, hit],
            )
        }
        (
            "Discard # Energy from this Pokémon. This attack does # damage to # of your opponent's Pokémon. (Don't apply Weakness and Resistance for Benched Pokémon.)",
            [e, d, k],
        ) => {
            let pay = Op::DiscardEnergyThis {
                count: small(e)?,
                filter: Filter::Energy,
            };
            let hit = Op::DamageTo {
                amount: *d,
                targets: small(k)?,
                target: Target::OppAny,
            };
            let ops = vec![Op::AttackDamage, pay, hit];
            (PAID, ops)
        }
        (
            "Discard # Energy from this Pokémon, and this attack also does # damage to # of your opponent's Benched Pokémon. (Don't apply Weakness and Resistance for Benched Pokémon.)"
            | "Discard # Energy from this Pokémon. This attack also does # damage to # of your opponent's Benched Pokémon. (Don't apply Weakness and Resistance for Benched Pokémon.)",
            [e, d, 1],
        ) => {
            let pay = Op::DiscardEnergyThis {
                count: small(e)?,
                filter: Filter::Energy,
            };
            (PAID, snipe(pay, d, Target::OppBench))
        }
        (
            "Discard all Energy from this Pokémon, and this attack does # damage to # of your opponent's Pokémon. (Don't apply Weakness and Resistance for Benched Pokémon.)"
            | "Discard all Energy from this Pokémon. This attack does # damage to # of your opponent's Pokémon. (Don't apply Weakness and Resistance for Benched Pokémon.)",
            [d, 1],
        ) => (PAID, snipe(Op::DiscardAllEnergyThis, d, Target::OppAny)),
        (
            "Discard all Energy from this Pokémon, and this attack also does # damage to # of your opponent's Benched Pokémon. (Don't apply Weakness and Resistance for Benched Pokémon.)",
            [d, 1],
        ) => (PAID, snipe(Op::DiscardAllEnergyThis, d, Target::OppBench)),
        (
            "Discard all % Energy from this Pokémon, and this attack does # damage to # of your opponent's Pokémon. (Don't apply Weakness and Resistance for Benched Pokémon.)",
            [t, d, 1],
        ) => (PAID, snipe(discard_all(t)?, d, Target::OppAny)),
        (
            "Discard all % Energy from this Pokémon, and this attack does # damage to # of your opponent's Benched Pokémon. (Don't apply Weakness and Resistance for Benched Pokémon.)",
            [t, d, 1],
        ) => (PAID, snipe(discard_all(t)?, d, Target::OppBench)),
        (
            "Shuffle all Energy attached to this Pokémon into your deck, and this attack does # damage to # of your opponent's Pokémon. (Don't apply Weakness and Resistance for Benched Pokémon.)",
            [d, 1],
        ) => (PAID, snipe(Op::EnergyThisTo(Zone::Deck), d, Target::OppAny)),
        // Benched Pokémon only, and the same behind a deck-size condition.
        (
            "This attack does # damage to # of your opponent's Benched Pokémon. (Don't apply Weakness and Resistance for Benched Pokémon.)",
            [d, k],
        ) => (BENCH_SNIPES, hits_some(d, k, Target::OppBench)?),
        (
            "If there are # or fewer cards in your deck, this attack also does # damage to # of your opponent's Benched Pokémon. (Don't apply Weakness and Resistance for Benched Pokémon.)",
            [c, d, k],
        ) => {
            let deck = Count::InZone(Who::Me, Zone::Deck, Filter::Any);
            let mut ops = hits_some(d, k, Target::OppBench)?;
            ops.insert(1, Op::StopUnless(at_most(deck, c)?));
            (BENCH_SNIPES, ops)
        }
        // Damage per Energy attached to this Pokémon.
        (
            "This attack does # damage to # of your opponent's Pokémon for each Energy attached to this Pokémon. (Don't apply Weakness and Resistance for Benched Pokémon.)",
            [d, 1],
        ) => (PER_ENERGY, snipe_per(d, on_this(Filter::Energy))),
        (
            "This attack does # damage to # of your opponent's Pokémon for each % Energy attached to this Pokémon. (Don't apply Weakness and Resistance for Benched Pokémon.)",
            [d, 1, t],
        ) => {
            let filter = Filter::EnergyOfType(energy_type(t)?);
            (PER_ENERGY, snipe_per(d, on_this(filter)))
        }
        // Damage that ignores Weakness and Resistance (and effects on the defenders).
        (
            "This attack does # damage to # of your opponent's Pokémon. This attack's damage isn't affected by Weakness or Resistance, or by any effects on those Pokémon.",
            [d, k],
        ) => (IGNORING, snipe_ignoring(Ignore::All, d, k)?),
        (
            "This attack does # damage to # of your opponent's Pokémon. This attack's damage isn't affected by Weakness or Resistance.",
            [d, k],
        ) => (IGNORING, snipe_ignoring(Ignore::WeaknessResistance, d, k)?),
        // The self-damage comes after the attack's damage: `MayYes` remembers Yes.
        (
            "You may do # more damage. If you do, this Pokémon also does # damage to itself.",
            [n, s],
        ) => {
            let hurt = Op::DamageEach {
                amount: *s,
                target: Target::This,
            };
            let ops = vec![
                Op::MayFor { bonus: *n, ops: 0 },
                Op::AttackDamage,
                Op::StopUnless(Cond::MayYes),
                hurt,
            ];
            (MAY_COST, ops)
        }
        (
            "You may do # more damage. If you do, during your next turn, this Pokémon can't attack.",
            [n],
        ) => {
            let lock = mark(Target::This, MarkerKind::CantAttack, When::MyNext);
            let ops = vec![Op::MayFor { bonus: *n, ops: 1 }, lock, Op::AttackDamage];
            (MAY_COST, ops)
        }
        (
            "You may have this Pokémon also do # damage to itself and make your opponent's Active Pokémon Paralyzed.",
            [s],
        ) => {
            let hurt = Op::DamageEach {
                amount: *s,
                target: Target::This,
            };
            let paralyze = Op::Inflict(Special::Paralyzed, Target::OppActive);
            (MAY_AFTER, may_after(vec![hurt, paralyze]))
        }
        _ => return None,
    };
    Some(found)
}
