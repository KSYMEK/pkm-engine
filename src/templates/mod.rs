//! Text templates: one program for every attack or Ability text of the same shape.
//! `template_key` turns a text into a key (numbers become `#`, "`<Type> Energy`" becomes
//! "% Energy", the attack's or Ability's own name becomes `@`) plus its parameters in order;
//! `template` (attacks) and `ability_template` map a key to a program. The effect table
//! (`effects/`) runs them once per text while it is built, so lookups stay exact. A key matches
//! only as a whole text, and an arm accepts only the parameters it understands, so a text with
//! another meaning gets no program (a card without one never plays, see CONTRIBUTING.md).

use crate::cards::EnergyType;
use crate::effects::{Cond, Count, Filter, MarkerKind, Op, Passive, Target, Trigger, When};

use abilities::{
    ACT_MAY, ENERGIZED_TAKES_LESS, EVOLVE_ONCE, EVOLVE_WHEN, REACTION, REACTION_ANY, TAKES_LESS,
};

mod abilities;
mod board;
mod coins;
mod counts;
mod damage;
mod deck_hand;
mod energy;
mod markers;
mod special_conditions;

/// The types "% Energy" stands for, as printed (Dragon and Colorless have no Basic Energy).
const TYPES: [(&str, EnergyType); 8] = [
    ("Grass", EnergyType::Grass),
    ("Fire", EnergyType::Fire),
    ("Water", EnergyType::Water),
    ("Lightning", EnergyType::Lightning),
    ("Psychic", EnergyType::Psychic),
    ("Fighting", EnergyType::Fighting),
    ("Darkness", EnergyType::Darkness),
    ("Metal", EnergyType::Metal),
];

/// The key of `text` and its parameters (numbers, then `EnergyType as u16`, in reading order).
/// `own` is the name of the attack whose text this is.
pub(crate) fn template_key(text: &str, own: &str) -> (String, Vec<u16>) {
    let mut key = String::new();
    let mut params = Vec::new();
    let mut rest = text;
    while let Some(c) = rest.chars().next() {
        let energy = TYPES.iter().find(|(name, _)| {
            rest.strip_prefix(name)
                .is_some_and(|r| r.starts_with(" Energy"))
        });
        if let Some((name, t)) = energy {
            // " Energy" stays in the key.
            key.push('%');
            params.push(*t as u16);
            rest = &rest[name.len()..];
        } else if !own.is_empty() && rest.starts_with(own) {
            key.push('@');
            rest = &rest[own.len()..];
        } else if c.is_ascii_digit() {
            let len = rest
                .find(|d: char| !d.is_ascii_digit())
                .unwrap_or(rest.len());
            key.push('#');
            params.push(rest[..len].parse().expect("a card number fits in u16"));
            rest = &rest[len..];
        } else {
            key.push(c);
            rest = &rest[c.len_utf8()..];
        }
    }
    (key, params)
}

/// A count that fits an op (`None` rejects the text).
fn small(n: &u16) -> Option<u8> {
    u8::try_from(*n).ok()
}

/// The Energy type a template parameter stands for.
fn energy_type(n: &u16) -> Option<EnergyType> {
    TYPES.iter().map(|(_, t)| *t).find(|t| *t as u16 == *n)
}

/// Attack: the printed damage counts once per `count`.
fn times(count: Count) -> Vec<Op> {
    vec![Op::Times(count), Op::AttackDamage]
}

/// Attack: the damage, then heal `amount` damage from `target`.
fn heals(amount: &u16, target: Target) -> Vec<Op> {
    let amount = *amount;
    vec![Op::AttackDamage, Op::Heal { amount, target }]
}

/// Attack: the damage, then discard `count` Energy passing the filter from this Pokémon.
fn discards(count: u8, filter: Filter) -> Vec<Op> {
    vec![Op::AttackDamage, Op::DiscardEnergyThis { count, filter }]
}

/// A marker on `target` for the turn `when` names.
fn mark(target: Target, kind: MarkerKind, when: When) -> Op {
    Op::Mark { target, kind, when }
}

/// The tests of the "You may ..." templates (`tests/rules/optional.rs`).
const MAY_COST: &str = "optional_costs_for_more_damage";

/// The tests of the "You may ..." templates (`tests/rules/optional.rs`).
const MAY_AFTER: &str = "optional_effects_after_the_damage";

/// The tests of the compositions of existing operations (`tests/rules/composed_attacks.rs`).
const COMPOSED: &str = "composed_condition_and_draw_attacks";

/// Attack: the damage, then `ops`.
fn then(mut ops: Vec<Op>) -> Vec<Op> {
    ops.insert(0, Op::AttackDamage);
    ops
}

/// Attack: the damage, then a question guarding the next `ops` ops (listed in `then`).
fn may_after(then: Vec<Op>) -> Vec<Op> {
    let ops = then.len() as u8;
    let mut all = vec![Op::AttackDamage, Op::MayFor { bonus: 0, ops }];
    all.extend(then);
    all
}

/// `count >= k`.
fn at_least(count: Count, k: &u16) -> Option<Cond> {
    Some(Cond::CountAtLeast(count, small(k)?))
}

/// `count <= k`.
fn at_most(count: Count, k: &u16) -> Option<Cond> {
    Some(Cond::CountAtMost(count, small(k)?))
}

/// This Pokémon's Energy cards passing the filter.
fn on_this(filter: Filter) -> Count {
    Count::Energy(Target::This, filter)
}

/// The sentence that lets an attack be used in the first turn of the player who goes first.
const FIRST_TURN: &str = "If you go first, you can use this attack during your first turn. ";

/// The tests of the first-turn attacks (`tests/rules/attack.rs`, `tests/rules/evolution.rs`).
const FIRST_TURN_DRAWS: &str = "if_you_go_first_attacks_work_on_the_first_turn";

const FIRST_TURN_EVOLVES: &str =
    "precocious_evolution_evolves_in_the_first_turn_of_the_player_who_goes_first";

/// Attack: the program of the rest of the text, usable in the first turn too. Only the shapes
/// the tests above play have a program.
fn first_turn(rest: &str, p: &[u16]) -> Option<(&'static str, Vec<Op>)> {
    let (_, mut ops) = template(rest, p)?;
    let any_card = |op: &Op| {
        matches!(
            op,
            Op::Search {
                filter: Filter::Any,
                ..
            }
        )
    };
    let test = if ops.contains(&Op::DiscardHand) || ops.iter().any(any_card) {
        FIRST_TURN_DRAWS
    } else if ops.contains(&Op::EvolveFromDeck(Target::This)) {
        FIRST_TURN_EVOLVES
    } else {
        return None;
    };
    ops.insert(0, Op::AttackFirstTurn);
    Some((test, ops))
}

/// The attack program of a key with its parameters, and the test in `tests/rules/` that checks
/// it; `None` when no template fits. The families have no key in common, so the order of
/// the chain does not matter.
pub(crate) fn template(key: &str, p: &[u16]) -> Option<(&'static str, Vec<Op>)> {
    if let Some(rest) = key.strip_prefix(FIRST_TURN) {
        return first_turn(rest, p);
    }
    deck_hand::template(key, p)
        .or_else(|| coins::template(key, p))
        .or_else(|| special_conditions::template(key, p))
        .or_else(|| counts::template(key, p))
        .or_else(|| damage::template(key, p))
        .or_else(|| energy::template(key, p))
        .or_else(|| markers::template(key, p))
        .or_else(|| board::template(key, p))
}

/// The Ability program of a key with its parameters: the test that checks it, the trigger and
/// the ops; `None` when no template fits. The key's `@` is the Ability's own name.
pub(crate) fn ability_template(key: &str, p: &[u16]) -> Option<(&'static str, Trigger, Vec<Op>)> {
    let found = match (key, p) {
        (
            "This Pokémon takes # less damage from attacks (after applying Weakness and Resistance).",
            [n],
        ) => (TAKES_LESS, Trigger::Passive(Passive::TakesLess(*n)), vec![]),
        (
            "All of your Pokémon that have any % Energy attached take # less damage from attacks from your opponent's Pokémon (after applying Weakness and Resistance).",
            [t, n],
        ) => (
            ENERGIZED_TAKES_LESS,
            Trigger::Passive(Passive::TeamTakesLessWithEnergy(energy_type(t)?, *n, true)),
            vec![],
        ),
        (
            "All of your Pokémon that have any % Energy attached take # less damage from attacks from your opponent's Pokémon (after applying Weakness and Resistance). The effect of @ doesn't stack.",
            [t, n],
        ) => (
            ENERGIZED_TAKES_LESS,
            Trigger::Passive(Passive::TeamTakesLessWithEnergy(energy_type(t)?, *n, false)),
            vec![],
        ),
        (
            "As long as this Pokémon is in the Active Spot, attacks used by your opponent's Active Pokémon do # less damage (before applying Weakness and Resistance).",
            [n],
        ) => {
            let less = Trigger::Passive(Passive::OppActiveDealsLess(*n));
            ("opponent_active_deals_less_before_weakness", less, vec![])
        }
        // The reaction texts share this prefix; the key keeps it whole.
        (k, p) if k.starts_with(REACTION) => {
            return abilities::reaction_template(&k[REACTION.len()..], p);
        }
        (k, p) if k.starts_with(REACTION_ANY) => {
            // No "in the Active Spot": it reacts on the Bench too.
            let found = abilities::reaction_template(&k[REACTION_ANY.len()..], p);
            return found.map(|(test, _, ops)| (test, Trigger::OnDamaged, ops));
        }
        (k, [1, rest @ ..]) if k.starts_with(EVOLVE_ONCE) => {
            return abilities::evolve_template(&k[EVOLVE_ONCE.len()..], rest);
        }
        (k, [1, rest @ ..]) if k.starts_with(EVOLVE_WHEN) => {
            return abilities::evolve_template(&k[EVOLVE_WHEN.len()..], rest);
        }
        (k, p) if k.starts_with(ACT_MAY) => {
            return abilities::activated_template(&k[ACT_MAY.len()..], p);
        }
        _ => return None,
    };
    Some(found)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cards::all_cards;

    /// A template reads the printed damage in a fixed way. Pin the shape of every templated
    /// attack, so a data refresh cannot change the meaning silently: "x" attacks print the
    /// text's number, "+" attacks print a base above 0, a gust with damage prints 0, and every
    /// other templated attack prints no suffix.
    #[test]
    fn data_shapes_match_the_templates() {
        let mut templated = 0;
        for c in all_cards().iter().filter(|c| c.legal) {
            for a in &c.attacks {
                let (key, p) = template_key(&a.text, &a.name);
                let Some((_, ops)) = template(&key, &p) else {
                    continue;
                };
                templated += 1;
                let has = |f: fn(&Op) -> bool| ops.iter().any(f);
                let what = format!("{} {}: {}", c.name, a.name, a.text);
                // `FlipPerTimes`, `DiscardAllThis { times }`, `MayDiscardEnergyThis` and a
                // `DiscardUpTo` with printed damage end in the text's damage.
                if has(|op| {
                    matches!(
                        op,
                        Op::FlipCoinsTimes(_)
                            | Op::FlipUntilTailsTimes
                            | Op::FlipPerTimes(_)
                            | Op::DiscardAllThis { times: true, .. }
                            | Op::MayDiscardEnergyThis { .. }
                    )
                }) || (has(|op| matches!(op, Op::DiscardUpTo { .. })) && a.damage > 0)
                {
                    assert_eq!(a.damage_suffix, "×", "{what}");
                    assert!(a.damage > 0, "{what}");
                    assert_eq!(Some(&a.damage), p.last(), "{what}");
                } else if has(|op| matches!(op, Op::LessPer(..))) {
                    assert_eq!(a.damage_suffix, "-", "{what}");
                    assert!(a.damage > 0, "{what}");
                } else if has(|op| matches!(op, Op::Times(_))) {
                    assert_eq!(a.damage_suffix, "×", "{what}");
                    assert!(a.damage > 0, "{what}");
                    assert_eq!(Some(&a.damage), p.first(), "{what}");
                } else if has(|op| {
                    matches!(
                        op,
                        Op::FlipCoins { .. }
                            | Op::FlipBonusByHeads { .. }
                            | Op::FlipUntilTailsBonus(_)
                            | Op::BonusPer(..)
                            | Op::BonusDamage(..)
                            // "You may do N more damage" and its costs.
                            | Op::MayFor { bonus: 1.., .. }
                    )
                }) {
                    assert_eq!(a.damage_suffix, "+", "{what}");
                    assert!(a.damage > 0, "{what}");
                } else {
                    assert_eq!(a.damage_suffix, "", "{what}");
                }
                // Giga Drain heals what it dealt, so it must deal something.
                if has(|op| matches!(op, Op::HealDealt)) {
                    assert!(a.damage > 0, "{what}");
                }
                if has(|op| matches!(op, Op::AddDamage(_))) {
                    assert_eq!(a.damage, 0, "{what}");
                }
                // "This attack's damage isn't affected by ..." needs printed damage.
                // Unless the damage goes to chosen Pokémon (`Ignore` with `DamageTo`).
                if has(|op| matches!(op, Op::Ignore(_)))
                    && !has(|op| matches!(op, Op::DamageTo { .. }))
                {
                    assert!(a.damage > 0, "{what}");
                }
                // "Takes / do N less damage" counts whole damage counters.
                for op in &ops {
                    if let Op::Mark {
                        kind:
                            MarkerKind::TakesLess(n)
                            | MarkerKind::DealsLess(n)
                            // "More" and Harden too.
                            | MarkerKind::DealsMore(n)
                            | MarkerKind::TakesMore(n)
                            | MarkerKind::PreventDamageUpTo(n),
                        ..
                    } = op
                    {
                        assert!(*n > 0 && n % 10 == 0, "{what}");
                    }
                }
                // A coin before a marker comes after the damage: the damage never depends on it.
                // Unless the coin decides the damage too ("this attack does nothing").
                if has(|op| {
                    matches!(
                        op,
                        Op::Mark { .. } | Op::LockThisAttack | Op::BoostThisAttack(_)
                    )
                }) && !a.text.contains("this attack does nothing")
                    && !matches!(ops.first(), Some(Op::MayFor { .. }))
                {
                    assert_eq!(ops.first(), Some(&Op::AttackDamage), "{what}");
                }
                // "This attack also does N damage to ..." adds to a printed damage; "This
                // attack does N damage to ..." is the only damage, so nothing is printed.
                let also = a.text.starts_with("This attack also does");
                // Damage to this Pokémon itself (Zekrom ex) is a side cost, not an addition.
                let own = |op: &Op| {
                    matches!(
                        op,
                        Op::DamageEach {
                            target: Target::This,
                            ..
                        }
                    )
                };
                if has(own) {
                    // Only "This attack does N more ... This Pokémon also does M damage to
                    // itself": a printed damage, and the text does not say "also does" first.
                    assert!(!also && a.damage > 0, "{what}");
                } else if has(|op| {
                    matches!(
                        op,
                        Op::DamageTo { .. } | Op::DamageToPer { .. } | Op::DamageEach { .. }
                    )
                }) && a.text.starts_with("This attack")
                {
                    assert_eq!(a.damage > 0, also, "{what}");
                }
            }
        }
        assert!(
            templated > 400,
            "templates matched only {templated} attacks"
        );

        // Ability templates (any supertype: Antique fossils print Abilities): passive ones have no
        // ops, and "takes / do N less damage" counts whole damage counters; reactions and
        // evolve-from-hand offers have ops.
        let (mut abilities, mut reactions, mut evolving) = (0, 0, 0);
        for c in all_cards().iter().filter(|c| c.legal) {
            for a in &c.abilities {
                let (key, p) = template_key(&a.text, &a.name);
                let Some((_, trigger, ops)) = ability_template(&key, &p) else {
                    continue;
                };
                abilities += 1;
                let what = format!("{} {}: {}", c.name, a.name, a.text);
                match trigger {
                    // Reactions: one op each, aimed at the Attacking Pokémon.
                    Trigger::OnDamagedActive | Trigger::OnDamaged => {
                        reactions += 1;
                        assert_eq!(ops.len(), 1, "{what}");
                        let aimed = match ops[0] {
                            Op::Inflict(_, t) | Op::DiscardEnergyFrom(t, _) => t,
                            Op::CountersOn { n, target, .. } => {
                                assert!(n > 0, "{what}");
                                target
                            }
                            _ => panic!("not a reaction op: {what}"),
                        };
                        assert_eq!(aimed, Target::Attacker, "{what}");
                    }
                    Trigger::Passive(Passive::TakesLess(n) | Passive::OppActiveDealsLess(n)) => {
                        assert!(ops.is_empty(), "{what}");
                        assert!(n > 0 && n % 10 == 0, "{what}");
                    }
                    Trigger::Passive(Passive::TeamTakesLessWithEnergy(_, n, _)) => {
                        assert!(ops.is_empty(), "{what}");
                        assert!(n > 0 && n % 10 == 0, "{what}");
                    }
                    // Evolve-from-hand Abilities: the text says when, the ops say what.
                    Trigger::OnEvolveFromHand { name_limit: None } => {
                        evolving += 1;
                        assert!(a.text.contains("from your hand to evolve 1 of"), "{what}");
                        assert!(!ops.is_empty(), "{what}");
                    }
                    // Once-per-turn Abilities: leading `Require`s, then the heal.
                    Trigger::Activated { .. } => {
                        assert!(matches!(ops.first(), Some(Op::Require(_))), "{what}");
                        match ops.last() {
                            Some(Op::Heal { amount, .. }) => assert!(*amount > 0, "{what}"),
                            Some(Op::Gust) => {}
                            _ => panic!("not an activated template op: {what}"),
                        }
                    }
                    _ => panic!("not a templated Ability: {what}"),
                }
            }
        }
        assert!(
            evolving >= 8,
            "evolve-from-hand templates matched only {evolving} Abilities"
        );
        assert!(
            reactions >= 12,
            "reaction templates matched only {reactions} Abilities"
        );
        assert!(
            abilities >= 25,
            "Ability templates matched only {abilities} Abilities"
        );
    }

    #[test]
    fn template_keys_replace_numbers_types_and_own_attack_name() {
        assert_eq!(
            template_key(
                "Flip 2 coins. This attack does 10 damage for each heads.",
                "Double Headbutt"
            ),
            (
                "Flip # coins. This attack does # damage for each heads.".to_string(),
                vec![2, 10]
            )
        );
        assert_eq!(
            template_key("Discard a Fire Energy from this Pokémon.", "Armor Cannon"),
            (
                "Discard a % Energy from this Pokémon.".to_string(),
                vec![EnergyType::Fire as u16]
            )
        );
        assert_eq!(
            template_key(
                "During your next turn, this Pokémon can't use Impact Blow.",
                "Impact Blow"
            ),
            (
                "During your next turn, this Pokémon can't use @.".to_string(),
                vec![]
            )
        );
        assert_eq!(
            template_key("Draw a card.", "Collect"),
            ("Draw a card.".to_string(), vec![])
        );
    }

    /// No arm of one family hides an arm of another: for every attack text a family matches, the
    /// full `template` gives the same program.
    #[test]
    fn template_arms_are_reached() {
        let mut matched = 0;
        for c in all_cards().iter().filter(|c| c.legal) {
            for a in &c.attacks {
                let (key, p) = template_key(&a.text, &a.name);
                let found = [
                    deck_hand::template(&key, &p),
                    coins::template(&key, &p),
                    special_conditions::template(&key, &p),
                    counts::template(&key, &p),
                    damage::template(&key, &p),
                    energy::template(&key, &p),
                    markers::template(&key, &p),
                    board::template(&key, &p),
                ];
                for mine in found.into_iter().flatten() {
                    matched += 1;
                    assert_eq!(template(&key, &p), Some(mine), "{}: {}", c.name, a.text);
                }
            }
        }
        assert!(matched > 0, "no attack text reaches a family template");
    }
}
