//! Attack templates that put Special Conditions on a Pokémon.

use super::{COMPOSED, at_least, at_most, small, then};
use crate::cards::EnergyType;
use crate::effects::{Cond, Count, Filter, Op, Target, Who};
use crate::state::Special;
use crate::state::Special::{Asleep, Burned, Confused, Paralyzed, Poisoned};

/// Attack: the damage, then each condition on `target`.
fn inflicts(specials: &[Special], target: Target) -> Vec<Op> {
    let mut ops = vec![Op::AttackDamage];
    ops.extend(specials.iter().map(|&s| Op::Inflict(s, target)));
    ops
}

const POISON_COUNTERS: &str = "poison_counters_replace_the_one_counter_of_the_checkup";
const CONFUSION_COUNTERS: &str = "confusion_counters_replace_the_thirty_damage_of_a_tails";

/// Attack: the damage, their Active gets the condition and `n` damage counters from it.
fn with_counters(special: Special, n: &u16) -> Option<Vec<Op>> {
    let mut ops = inflicts(&[special], Target::OppActive);
    ops.push(Op::ConditionCounters(special, small(n)?));
    Some(ops)
}

/// Attack: the damage, a coin that stops the attack on tails, then each condition on their Active.
fn inflicts_on_heads(specials: &[Special]) -> Vec<Op> {
    let mut ops = vec![Op::AttackDamage, Op::FlipOrStop];
    ops.extend(specials.iter().map(|&s| Op::Inflict(s, Target::OppActive)));
    ops
}

/// Attack: the damage, the conditions on their Active, then I switch my Active with a Benched one.
fn inflicts_and_switches(specials: &[Special]) -> Vec<Op> {
    let mut ops = inflicts(specials, Target::OppActive);
    ops.push(Op::SwitchMine(Target::MyBench));
    ops
}

/// The test of the Paralysis templates with a cost (`tests/rules/composed_attacks.rs`).
const PARALYZE_PAID: &str = "discard_energy_then_paralyze_their_active";

/// Attack: the damage, the `pay` op, then their Active is Paralyzed.
fn paralyzes_after(pay: Op) -> Vec<Op> {
    let paralyzed = Op::Inflict(Paralyzed, Target::OppActive);
    vec![Op::AttackDamage, pay, paralyzed]
}

/// The attack program of a key of this family, and the test that checks it; `None` when
/// no arm fits.
pub(super) fn template(key: &str, p: &[u16]) -> Option<(&'static str, Vec<Op>)> {
    let found = match (key, p) {
        // Special Conditions on their Active, one arm per text.
        ("Your opponent's Active Pokémon is now Poisoned.", []) => (
            "attack_conditions_hit_their_targets",
            inflicts(&[Poisoned], Target::OppActive),
        ),
        ("Your opponent's Active Pokémon is now Burned.", []) => (
            "attack_conditions_hit_their_targets",
            inflicts(&[Burned], Target::OppActive),
        ),
        ("Your opponent's Active Pokémon is now Asleep.", []) => (
            "attack_conditions_hit_their_targets",
            inflicts(&[Asleep], Target::OppActive),
        ),
        ("Your opponent's Active Pokémon is now Burned and Confused.", []) => (
            "attack_conditions_hit_their_targets",
            inflicts(&[Burned, Confused], Target::OppActive),
        ),
        ("Your opponent's Active Pokémon is now Asleep and Poisoned.", []) => (
            "attack_conditions_hit_their_targets",
            inflicts(&[Asleep, Poisoned], Target::OppActive),
        ),
        ("Your opponent's Active Pokémon is now Confused and Poisoned.", []) => (
            "attack_conditions_hit_their_targets",
            inflicts(&[Confused, Poisoned], Target::OppActive),
        ),
        ("Flip a coin. If heads, your opponent's Active Pokémon is now Paralyzed.", []) => (
            "fake_out_paralyzes_on_heads_only",
            inflicts_on_heads(&[Paralyzed]),
        ),
        ("Flip a coin. If heads, your opponent's Active Pokémon is now Burned.", []) => (
            "fake_out_paralyzes_on_heads_only",
            inflicts_on_heads(&[Burned]),
        ),
        (
            "Flip a coin. If heads, your opponent's Active Pokémon is now Paralyzed and Poisoned.",
            [],
        ) => (
            "fake_out_paralyzes_on_heads_only",
            inflicts_on_heads(&[Paralyzed, Poisoned]),
        ),
        (
            "Flip a coin. If heads, your opponent's Active Pokémon is now Confused and Poisoned.",
            [],
        ) => (
            "fake_out_paralyzes_on_heads_only",
            inflicts_on_heads(&[Confused, Poisoned]),
        ),
        // Poison and Confusion with more damage counters (`tests/rules/conditions.rs`).
        (
            "Your opponent's Active Pokémon is now Poisoned. During Pokémon Checkup, place # damage counters on that Pokémon instead of #.",
            [n, 1],
        ) => (POISON_COUNTERS, with_counters(Poisoned, n)?),
        (
            "Your opponent's Active Pokémon is now Poisoned. During Pokémon Checkup, put # damage counters on that Pokémon instead of #.",
            [n, 1],
        ) => (POISON_COUNTERS, with_counters(Poisoned, n)?),
        (
            "Your opponent's Active Pokémon is now Confused. Put # damage counters instead of # on that Pokémon for this Special Condition.",
            [n, 3],
        ) => (CONFUSION_COUNTERS, with_counters(Confused, n)?),
        // A condition that must hold after the damage.
        (
            "If you have exactly # Prize card remaining, your opponent's Active Pokémon is now Paralyzed.",
            [1],
        ) => {
            let left = Count::PrizesLeft(Who::Me);
            let ops = vec![
                Op::AttackDamage,
                Op::StopUnless(at_least(left, &1)?),
                Op::StopUnless(at_most(left, &1)?),
                Op::Inflict(Paralyzed, Target::OppActive),
            ];
            (
                "electrifying_chance_paralyzes_with_exactly_one_prize_left",
                ops,
            )
        }
        ("If your opponent's Active Pokémon is a Dragon Pokémon, it is now Paralyzed.", []) => {
            let dragon = Filter::PokemonOfType(EnergyType::Dragon);
            let ops = vec![
                Op::AttackDamage,
                Op::StopUnless(Cond::OppActiveFits(dragon)),
                Op::Inflict(Paralyzed, Target::OppActive),
            ];
            ("ice_age_paralyzes_a_dragon_pokemon", ops)
        }
        // The attacker itself.
        ("This Pokémon is now Confused.", []) => (
            "attack_conditions_hit_their_targets",
            inflicts(&[Confused], Target::This),
        ),
        ("This Pokémon is now Asleep.", []) => (
            "attack_conditions_hit_their_targets",
            inflicts(&[Asleep], Target::This),
        ),
        (
            "Discard # Energy from this Pokémon, and your opponent's Active Pokémon is now Paralyzed.",
            [n],
        ) => {
            let pay = Op::DiscardEnergyThis {
                count: small(n)?,
                filter: Filter::Energy,
            };
            (PARALYZE_PAID, paralyzes_after(pay))
        }
        (
            "Discard all Energy from this Pokémon. Your opponent's Active Pokémon is now Paralyzed.",
            [],
        ) => (PARALYZE_PAID, paralyzes_after(Op::DiscardAllEnergyThis)),
        // Compositions of existing operations (`tests/rules/composed_attacks.rs`).
        ("Your opponent's Active Pokémon is now Burned, Confused, and Poisoned.", []) => {
            let all = [Special::Burned, Special::Confused, Special::Poisoned];
            (COMPOSED, inflicts(&all, Target::OppActive))
        }
        ("Flip a coin. If heads, your opponent's Active Pokémon is now paralyzed.", []) => {
            (COMPOSED, inflicts_on_heads(&[Special::Paralyzed]))
        }
        (
            "Your opponent's Active Pokémon is now Confused and Poisoned. Switch this Pokémon with # of your Benched Pokémon.",
            [1],
        ) => {
            let both = [Special::Confused, Special::Poisoned];
            (COMPOSED, inflicts_and_switches(&both))
        }
        (
            "Your opponent's Active Pokémon is now Burned and Poisoned. Switch this Pokémon with # of your Benched Pokémon.",
            [1],
        ) => {
            let both = [Special::Burned, Special::Poisoned];
            (COMPOSED, inflicts_and_switches(&both))
        }
        (
            "This Pokémon also does # damage to itself. Your opponent's Active Pokémon is now Paralyzed and Poisoned.",
            [n],
        ) => {
            let hurt = Op::DamageEach {
                amount: *n,
                target: Target::This,
            };
            let paralyzed = Op::Inflict(Special::Paralyzed, Target::OppActive);
            let poisoned = Op::Inflict(Special::Poisoned, Target::OppActive);
            (COMPOSED, then(vec![hurt, paralyzed, poisoned]))
        }
        ("This Pokémon is now Asleep. Heal # damage from it.", [n]) => {
            let heal = Op::Heal {
                amount: *n,
                target: Target::This,
            };
            (
                COMPOSED,
                then(vec![Op::Inflict(Special::Asleep, Target::This), heal]),
            )
        }
        ("This Pokémon is now Asleep. Draw # cards.", [n]) => {
            let draw = Op::Draw(Who::Me, small(n)?);
            (
                COMPOSED,
                then(vec![Op::Inflict(Special::Asleep, Target::This), draw]),
            )
        }
        ("This Pokémon is now Asleep. Draw cards until you have # cards in your hand.", [n]) => {
            let draw = Op::DrawUntil {
                hand: small(n)?,
                may: false,
            };
            (
                COMPOSED,
                then(vec![Op::Inflict(Special::Asleep, Target::This), draw]),
            )
        }
        _ => return None,
    };
    Some(found)
}
