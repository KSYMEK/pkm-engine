//! Attack templates that leave a marker: next-turn locks, shields, bonuses and what the damage ignores.

use super::{discards, heals, mark, small};
use crate::effects::{Cond, Filter, Ignore, MarkerKind, Op, Target, When};
use crate::state::Special;
use crate::state::Special::{Burned, Confused, Poisoned};

/// Attack: the damage, then a marker on this Pokémon.
fn marks_this(kind: MarkerKind, when: When) -> Vec<Op> {
    vec![Op::AttackDamage, mark(Target::This, kind, when)]
}

/// Attack: the damage, then a marker on the Defending Pokémon for the opponent's next turn.
fn marks_defending(kind: MarkerKind) -> Vec<Op> {
    vec![
        Op::AttackDamage,
        mark(Target::OppActive, kind, When::OppNext),
    ]
}

/// Attack: the damage, then their Active gets `special` and can't retreat next turn.
fn inflicts_and_binds(special: Special) -> Vec<Op> {
    vec![
        Op::AttackDamage,
        Op::Inflict(special, Target::OppActive),
        mark(Target::OppActive, MarkerKind::CantRetreat, When::OppNext),
    ]
}

/// Attack: the damage ignores `what`.
fn ignores(what: Ignore) -> Vec<Op> {
    vec![Op::Ignore(what), Op::AttackDamage]
}

/// The tests of the marker and damage-step templates (`tests/rules/markers.rs`).
const LOCKS: &str = "named_and_full_attack_locks";

const CANT_ATTACK: &str = "snotted_up_stops_the_defending_pokemon_attacking";

const IGNORE: &str = "damage_mods_ignore_resistance_weakness_or_defender_effects";

const BINDS: &str = "poison_and_retreat_lock";

/// The tests of the next-turn marker templates (`tests/rules/next_turn.rs`).
const BOOSTS: &str = "next_turn_damage_boosts";

const STEPS: &str = "next_turn_markers_follow_the_damage_steps";

const RETALIATION: &str = "retaliation_counters_on_the_attacker";

const PROTECTION: &str = "next_turn_protection_and_locks";

const KO_SHIELD: &str = "a_knock_out_by_critical_slash_or_shadowy_side_kick_shields_this_pokemon";

/// Attack: the damage, then no damage to this Pokémon from attackers passing the filter during
/// the opponent's next turn.
fn prevents_from(filter: Filter) -> Vec<Op> {
    marks_this(MarkerKind::PreventDamage(Some(filter)), When::OppNext)
}

/// Attack: the damage, then on heads a marker on the Defending Pokémon for their next turn.
fn binds_on_heads(kind: MarkerKind) -> Vec<Op> {
    let bind = mark(Target::OppActive, kind, When::OppNext);
    vec![Op::AttackDamage, Op::FlipOrStop, bind]
}

/// The attack program of a key of this family, and the test that checks it; `None` when
/// no arm fits.
pub(super) fn template(key: &str, p: &[u16]) -> Option<(&'static str, Vec<Op>)> {
    let dmg = Op::AttackDamage;
    let found = match (key, p) {
        // Turn markers on this Pokémon. "Takes N less" applies after Weakness and Resistance.
        (
            "During your opponent's next turn, this Pokémon takes # less damage from attacks (after applying Weakness and Resistance).",
            [n],
        ) => (
            "rigidify_takes_less_after_weakness",
            marks_this(MarkerKind::TakesLess(*n), When::OppNext),
        ),
        // `@` is this attack's own name, so the lock is always on the attack being used.
        ("During your next turn, this Pokémon can't use @.", [])
        | ("During your next turn, this Pokémon can't use @", []) => {
            (LOCKS, vec![dmg, Op::LockThisAttack])
        }
        ("During your next turn, this Pokémon can't use attacks.", []) => {
            (LOCKS, marks_this(MarkerKind::CantAttack, When::MyNext))
        }
        ("Flip a coin. If tails, during your next turn, this Pokémon can't use attacks.", []) => (
            "power_rush_locks_attacks_on_tails",
            vec![
                dmg,
                Op::FlipOrStopOnHeads,
                mark(Target::This, MarkerKind::CantAttack, When::MyNext),
            ],
        ),
        (
            "Flip a coin. If heads, during your opponent's next turn, prevent all damage from and effects of attacks done to this Pokémon.",
            [],
        ) => (
            "hide_prevents_damage_and_effects_on_heads",
            vec![
                dmg,
                Op::FlipOrStop,
                mark(Target::This, MarkerKind::PreventDamage(None), When::OppNext),
                mark(Target::This, MarkerKind::PreventEffects, When::OppNext),
            ],
        ),
        (
            "Flip a coin. If heads, during your opponent's next turn, prevent all damage done to this Pokémon by attacks.",
            [],
        ) => (
            "iron_defense_prevents_damage_but_not_effects",
            vec![
                dmg,
                Op::FlipOrStop,
                mark(Target::This, MarkerKind::PreventDamage(None), When::OppNext),
            ],
        ),
        (
            "During your opponent's next turn, prevent all damage done to this Pokémon by attacks from Basic Pokémon.",
            [],
        ) => (
            "coated_attack_stops_only_basic_attackers",
            marks_this(
                MarkerKind::PreventDamage(Some(Filter::BasicPokemon)),
                When::OppNext,
            ),
        ),
        // Turn markers on the Defending Pokémon (their Active when the attack is used).
        ("During your opponent's next turn, the Defending Pokémon can't retreat.", []) => (
            "bind_down_stops_retreat_for_one_turn",
            marks_defending(MarkerKind::CantRetreat),
        ),
        (
            "During your opponent's next turn, attacks used by the Defending Pokémon do # less damage (before applying Weakness and Resistance).",
            [n],
        ) => (
            "growl_deals_less_before_weakness",
            marks_defending(MarkerKind::DealsLess(*n)),
        ),
        ("During your opponent's next turn, the Defending Pokémon can't use attacks.", [])
        | ("During your opponent's next turn, the Defending Pokémon can't attack.", []) => {
            (CANT_ATTACK, marks_defending(MarkerKind::CantAttack))
        }
        (
            "During your opponent's next turn, if the Defending Pokémon tries to use an attack, your opponent flips a coin. If tails, that attack doesn't happen.",
            [],
        ) => (
            "sand_attack_can_stop_the_defending_attack",
            marks_defending(MarkerKind::AttackFlip),
        ),
        (
            "Your opponent's Active Pokémon is now Poisoned. During your opponent's next turn, that Pokémon can't retreat.",
            [],
        ) => (BINDS, inflicts_and_binds(Poisoned)),
        (
            "Your opponent's Active Pokémon is now Burned. During your opponent's next turn, that Pokémon can't retreat.",
            [],
        ) => (BINDS, inflicts_and_binds(Burned)),
        (
            "Your opponent's Active Pokémon is now Confused. During your opponent's next turn, that Pokémon can't retreat.",
            [],
        ) => (BINDS, inflicts_and_binds(Confused)),
        // What the damage ignores ("effects on your opponent's Active Pokémon" = its markers).
        ("This attack's damage isn't affected by Resistance.", []) => {
            (IGNORE, ignores(Ignore::Resistance))
        }
        ("This attack's damage isn't affected by Weakness or Resistance.", []) => {
            (IGNORE, ignores(Ignore::WeaknessResistance))
        }
        (
            "This attack's damage isn't affected by any effects on your opponent's Active Pokémon.",
            [],
        ) => (IGNORE, ignores(Ignore::DefenderEffects)),
        (
            "This attack's damage isn't affected by Weakness or Resistance, or by any effects on your opponent's Active Pokémon.",
            [],
        ) => (IGNORE, ignores(Ignore::All)),
        // Next-turn markers: "more" before Weakness is step 2, "more" after it step 4.
        (
            "During your next turn, attacks used by this Pokémon do # more damage to your opponent's Active Pokémon (before applying Weakness and Resistance).",
            [n],
        ) => (BOOSTS, marks_this(MarkerKind::DealsMore(*n), When::MyNext)),
        // `@` is this attack's own name: the boost is for the attack being used.
        (
            "During your next turn, this Pokémon's @ attack does # more damage (before applying Weakness and Resistance).",
            [n],
        ) => (BOOSTS, vec![Op::AttackDamage, Op::BoostThisAttack(*n)]),
        (
            "During your next turn, the Defending Pokémon takes # more damage from attacks (after applying Weakness and Resistance).",
            [n],
        ) => {
            let more = mark(Target::OppActive, MarkerKind::TakesMore(*n), When::MyNext);
            (STEPS, vec![Op::AttackDamage, more])
        }
        (
            "During your opponent's next turn, this Pokémon takes # more damage from attacks (after applying Weakness and Resistance).",
            [n],
        ) => (STEPS, marks_this(MarkerKind::TakesMore(*n), When::OppNext)),
        (
            "During your opponent's next turn, prevent all damage done to this Pokémon by attacks if that damage is # or less.",
            [n],
        ) => (
            STEPS,
            marks_this(MarkerKind::PreventDamageUpTo(*n), When::OppNext),
        ),
        (
            "During your opponent's next turn, if this Pokémon is damaged by an attack (even if this Pokémon is Knocked Out), put # damage counters on the Attacking Pokémon."
            | "During your opponent's next turn, if this Pokémon is damaged by an attack (even if this Pokémon is Knocked Out), place # damage counters on the Attacking Pokémon."
            | "During your opponent's next turn, if this Pokémon is damaged by an attack (even if it is Knocked Out), put # damage counters on the Attacking Pokémon.",
            [n],
        ) => (
            RETALIATION,
            marks_this(MarkerKind::Retaliate(small(n)?), When::OppNext),
        ),
        // Next-turn shields and locks.
        (
            "During your opponent's next turn, prevent all damage done to this Pokémon by attacks from Evolution Pokémon.",
            [],
        ) => (PROTECTION, prevents_from(Filter::Evolution)),
        (
            "During your opponent's next turn, prevent all damage done to this Pokémon by attacks from Ancient Pokémon.",
            [],
        ) => (
            "ancient_pokemon_cant_damage_iron_moth_next_turn",
            prevents_from(Filter::HasSubtype("Ancient")),
        ),
        (
            "During your opponent's next turn, prevent all damage done to this Pokémon by attacks from Pokémon that have an Ability.",
            [],
        ) => (PROTECTION, prevents_from(Filter::PokemonWithAbility)),
        (
            "Flip a coin. If heads, during your opponent's next turn, the Defending Pokémon can't attack.",
            [],
        ) => (PROTECTION, binds_on_heads(MarkerKind::CantAttack)),
        (
            "Flip a coin. If heads, during your opponent's next turn, the Defending Pokémon can't retreat.",
            [],
        ) => (PROTECTION, binds_on_heads(MarkerKind::CantRetreat)),
        ("Flip a coin. If tails, during your next turn, this Pokémon can't attack.", []) => {
            let lock = mark(Target::This, MarkerKind::CantAttack, When::MyNext);
            (
                PROTECTION,
                vec![Op::AttackDamage, Op::FlipOrStopOnHeads, lock],
            )
        }
        // The coin decides the damage too, so it comes first.
        (
            "Flip a coin. If tails, this attack does nothing. If heads, during your opponent's next turn, prevent all damage from and effects of attacks done to this Pokémon.",
            [],
        ) => {
            let ops = vec![
                Op::FlipOrStop,
                Op::AttackDamage,
                mark(Target::This, MarkerKind::PreventDamage(None), When::OppNext),
                mark(Target::This, MarkerKind::PreventEffects, When::OppNext),
            ];
            (PROTECTION, ops)
        }
        // The Knock Out is checked after the damage, before it resolves (Golisopod, Marshadow).
        (
            "If your opponent's Pokémon is Knocked Out by damage from this attack, during your opponent's next turn, prevent all damage from and effects of attacks done to this Pokémon.",
            [],
        ) => {
            let ops = vec![
                Op::AttackDamage,
                Op::StopUnless(Cond::OppActiveKnockedOut),
                mark(Target::This, MarkerKind::PreventDamage(None), When::OppNext),
                mark(Target::This, MarkerKind::PreventEffects, When::OppNext),
            ];
            (KO_SHIELD, ops)
        }
        (
            "Heal # damage from this Pokémon. During your next turn, this Pokémon can't retreat.",
            [n],
        ) => {
            let mut ops = heals(n, Target::This);
            ops.push(mark(Target::This, MarkerKind::CantRetreat, When::MyNext));
            (PROTECTION, ops)
        }
        (
            "Your opponent's Active Pokémon is now Poisoned. During your opponent's next turn, the Defending Pokémon can't retreat.",
            [],
        ) => (PROTECTION, inflicts_and_binds(Special::Poisoned)),
        (
            "Discard # Energy from this Pokémon. During your opponent's next turn, this Pokémon takes # less damage from attacks (after applying Weakness and Resistance).",
            [e, n],
        ) => {
            let mut ops = discards(small(e)?, Filter::Energy);
            ops.push(mark(Target::This, MarkerKind::TakesLess(*n), When::OppNext));
            (PROTECTION, ops)
        }
        _ => return None,
    };
    Some(found)
}
