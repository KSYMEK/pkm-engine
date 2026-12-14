//! Attack templates about the board: switching, Tools, Stadiums and Knock Outs by effect.

use super::{MAY_AFTER, at_least, at_most, may_after, small, times};
use crate::effects::{Cond, Count, Filter, Op, Target, Who};

/// The tests of the Tool and Stadium templates (`tests/rules/tools.rs`).
const REMOVE: &str = "tool_removal_before_damage";

const STADIUM: &str = "stadium_attacks_check_or_discard_the_stadium";

const TOOLS: &str = "tool_count_and_tool_bonus_attacks";

/// Attack: before the damage, every attached card passing the filter leaves their Active.
fn strips(filter: Filter) -> Vec<Op> {
    let strip = Op::DiscardAttached {
        target: Target::OppActive,
        filter,
    };
    vec![strip, Op::AttackDamage]
}

/// The tests of the Knock Out templates (`tests/rules/knockouts.rs`).
const KNOCK_OUT: &str = "knock_out_effects";

const BOTH_KO: &str = "both_actives_knocked_out_take_prizes_both_ways";

const VICTORY: &str = "victory_symbol_wins_at_one_prize";

/// Attack: the damage, then the opponent's Active is Knocked Out when `cond` holds.
fn knocks_out(cond: Option<Cond>) -> Vec<Op> {
    let mut ops = vec![Op::AttackDamage];
    ops.extend(cond.map(Op::StopUnless));
    ops.push(Op::KnockOut(Target::OppActive));
    ops
}

/// The attack program of a key of this family, and the test that checks it; `None` when
/// no arm fits.
pub(super) fn template(key: &str, p: &[u16]) -> Option<(&'static str, Vec<Op>)> {
    let dmg = Op::AttackDamage;
    let found = match (key, p) {
        ("Switch this Pokémon with # of your Benched Pokémon.", [1]) => (
            "switch_attack_swaps_after_damage",
            vec![dmg, Op::SwitchMine(Target::MyBench)],
        ),
        // "If you do" holds when there is a Bench to switch with; Palkia's text has a typo.
        (
            "Switch this Pokémon with # of your Benched Pokémon. If you do, switch out your opponent's Active Pokémon to the Bench. (Your opponent chooses the new Active Pokémon.)"
            | "Switch this Pokémon with # of your Benched Pokémon. If you do, switch out your oppoennt's Active Pokémon to the Bench. (Your opponent chooses the new Active Pokémon.)",
            [1],
        ) => (
            "switch_then_the_opponent_picks_the_new_active",
            vec![
                dmg,
                Op::StopUnless(Cond::HasTarget(Target::MyBench)),
                Op::SwitchMine(Target::MyBench),
                Op::OppChoosesNewActive,
            ],
        ),
        ("Switch in # of your opponent's Benched Pokémon to the Active Spot.", [1]) => {
            ("pull_only_gusts", vec![dmg, Op::Gust])
        }
        // The printed damage is 0 on every such card; the text's damage hits the new Active.
        (
            "Switch in # of your opponent's Benched Pokémon to the Active Spot. This attack does # damage to the new Active Pokémon.",
            [1, d],
        ) => (
            "gust_attack_before_damage_hits_the_new_active",
            vec![Op::Gust, Op::AddDamage(*d), dmg],
        ),
        (
            "Before doing damage, discard all Pokémon Tools from your opponent's Active Pokémon.",
            [],
        ) => (REMOVE, strips(Filter::Tool)),
        (
            "Before doing damage, discard all Pokémon Tools and Special Energy from your opponent's Active Pokémon.",
            [],
        ) => (REMOVE, strips(Filter::ToolOrSpecialEnergy)),
        (
            "Discard all Pokémon Tools and Special Energy from all of your opponent's Pokémon.",
            [],
        ) => {
            let all = Op::DiscardAttached {
                target: Target::OppAny,
                filter: Filter::ToolOrSpecialEnergy,
            };
            (REMOVE, vec![dmg, all])
        }
        ("Discard up to # Pokémon Tools from your opponent's Pokémon.", [n]) => {
            let tools = Op::DiscardTools {
                max: small(n)?,
                target: Target::OppAny,
            };
            ("discard_up_to_two_tools", vec![dmg, tools])
        }
        ("Discard a Stadium in play.", []) => (STADIUM, vec![dmg, Op::DiscardStadium]),
        ("Discard a Stadium in play. If you can't, this attack does nothing.", []) => (
            "world_ender_discards_a_stadium_or_does_nothing",
            vec![Op::StopUnless(Cond::StadiumInPlay), Op::DiscardStadium, dmg],
        ),
        ("Discard all Special Energy from all of your opponent's Pokémon.", []) => {
            let all = Op::DiscardAttached {
                target: Target::OppAny,
                filter: Filter::SpecialEnergy,
            };
            (
                "cursed_edge_discards_all_special_energy_from_their_pokemon",
                vec![dmg, all],
            )
        }
        ("You may discard a Stadium in play.", []) => (STADIUM, vec![dmg, Op::MayDiscardStadium]),
        ("If a Stadium is in play, this attack does # more damage.", [n]) => {
            (STADIUM, vec![Op::BonusDamage(*n, Cond::StadiumInPlay), dmg])
        }
        (
            "If a Stadium is in play, this attack does # more damage. Then, discard that Stadium.",
            [n],
        ) => {
            let more = Op::BonusDamage(*n, Cond::StadiumInPlay);
            (STADIUM, vec![more, dmg, Op::DiscardStadium])
        }
        ("If you have a Stadium in play, this attack does # more damage.", [n]) => (
            STADIUM,
            vec![Op::BonusDamage(*n, Cond::MyStadiumInPlay), dmg],
        ),
        ("If this Pokémon has a Pokémon Tool attached, this attack does # more damage.", [n]) => {
            (TOOLS, vec![Op::BonusDamage(*n, Cond::ThisHasTool), dmg])
        }
        (
            "If your opponent's Active Pokémon has a Pokémon Tool attached, this attack does # more damage.",
            [n],
        ) => (
            TOOLS,
            vec![Op::BonusDamage(*n, Cond::OppActiveHasTool), dmg],
        ),
        (
            "This attack does # damage for each Pokémon Tool attached to all of your Pokémon.",
            [_],
        ) => (TOOLS, times(Count::Tools(Who::Me))),
        ("This attack does # damage for each Pokémon Tool attached to all Pokémon.", [_]) => {
            (TOOLS, times(Count::Tools(Who::Both)))
        }
        (
            "You may switch out your opponent's Active Pokémon to the Bench. (Your opponent chooses the new Active Pokémon.)",
            [],
        ) => (MAY_AFTER, may_after(vec![Op::OppChoosesNewActive])),
        // Knock Out by effect and the win attack.
        ("If your opponent's Active Pokémon is a Basic Pokémon, it is Knocked Out.", []) => (
            KNOCK_OUT,
            knocks_out(Some(Cond::OppActiveFits(Filter::BasicPokemon))),
        ),
        (
            "If your opponent's Active Pokémon has any Special Energy attached, it is Knocked Out.",
            [],
        ) => {
            let special = Count::HasEnergy(Target::OppActive, Filter::SpecialEnergy);
            (
                "bring_down_the_axe_knocks_out_a_pokemon_with_special_energy",
                knocks_out(Some(at_least(special, &1)?)),
            )
        }
        (
            "If your opponent's Active Pokémon is affected by a Special Condition, it is Knocked Out.",
            [],
        ) => (KNOCK_OUT, knocks_out(Some(Cond::OppActiveAffected(None)))),
        (
            "If your opponent's Active Pokémon has exactly # damage counters on it, that Pokémon is Knocked Out.",
            [n],
        ) => {
            let counters = Count::DamageCounters(Target::OppActive);
            let mut ops = vec![Op::AttackDamage];
            ops.push(Op::StopUnless(at_least(counters, n)?));
            ops.push(Op::StopUnless(at_most(counters, n)?));
            ops.push(Op::KnockOut(Target::OppActive));
            (KNOCK_OUT, ops)
        }
        ("Both Active Pokémon are Knocked Out.", []) => {
            let ops = vec![
                Op::AttackDamage,
                Op::KnockOut(Target::OppActive),
                Op::KnockOut(Target::This),
            ];
            (BOTH_KO, ops)
        }
        (
            "If you use this attack when you have exactly # Prize card remaining, you win this game.",
            [1],
        ) => {
            let last = at_most(Count::PrizesLeft(Who::Me), &1)?;
            (
                VICTORY,
                vec![Op::AttackDamage, Op::StopUnless(last), Op::WinGame],
            )
        }
        _ => return None,
    };
    Some(found)
}
