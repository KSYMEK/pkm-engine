//! Ability templates: damage reactions and "when you play this Pokémon to evolve" offers.

use super::{energy_type, small};
use crate::effects::{ACT, Cond, Count, Dest, Filter, Op, Target, Trigger, Who, Zone, search};
use crate::state::Special::{Burned, Confused, Poisoned};

/// The test of the "takes N less" Ability template (`tests/rules/shields.rs`).
pub(super) const TAKES_LESS: &str = "takes_less_abilities_reduce_after_weakness";

/// The test of the "Pokémon with a % Energy attached take # less" Ability templates
/// (`tests/rules/shields.rs`).
pub(super) const ENERGIZED_TAKES_LESS: &str = "energized_pokemon_take_less_after_weakness";

/// The start of every damage-reaction Ability text (the Ability is on the Active Spot; it works
/// even when it is Knocked Out).
pub(super) const REACTION: &str = "If this Pokémon is in the Active Spot and is damaged by an attack from your opponent's Pokémon (even if this Pokémon is Knocked Out), ";

/// The start of a damage-reaction text with no "in the Active Spot": it reacts on the Bench too
/// (`Trigger::OnDamaged`).
pub(super) const REACTION_ANY: &str = "If this Pokémon is damaged by an attack from your opponent's Pokémon (even if this Pokémon is Knocked Out), ";

/// The rest of a reaction text: what happens to the Attacking Pokémon.
pub(super) fn reaction_template(rest: &str, p: &[u16]) -> Option<(&'static str, Trigger, Vec<Op>)> {
    let counters = |n: &u16| {
        let n = small(n)?;
        Some(vec![Op::CountersOn {
            n,
            per: None,
            target: Target::Attacker,
        }])
    };
    let ops = match (rest, p) {
        ("the Attacking Pokémon is now Poisoned.", []) => {
            vec![Op::Inflict(Poisoned, Target::Attacker)]
        }
        ("the Attacking Pokémon is now Burned.", []) => {
            vec![Op::Inflict(Burned, Target::Attacker)]
        }
        ("put # damage counters on the Attacking Pokémon.", [n])
        | ("place # damage counters on the Attacking Pokémon.", [n]) => counters(n)?,
        ("discard an Energy from the Attacking Pokémon.", []) => {
            vec![Op::DiscardEnergyFrom(Target::Attacker, Filter::Energy)]
        }
        (
            "put # damage counters on the Attacking Pokémon for each % Energy attached to this Pokémon.",
            [n, t],
        )
        | (
            "place # damage counters on the Attacking Pokémon for each % Energy attached to this Pokémon.",
            [n, t],
        ) => {
            let per = Count::Energy(Target::This, Filter::EnergyOfType(energy_type(t)?));
            return Some((
                PER_ENERGY_TEST,
                Trigger::OnDamagedActive,
                vec![Op::CountersOn {
                    n: small(n)?,
                    per: Some(per),
                    target: Target::Attacker,
                }],
            ));
        }
        _ => return None,
    };
    Some((REACTION_TEST, Trigger::OnDamagedActive, ops))
}

const PER_ENERGY_TEST: &str = "damage_reaction_abilities_scale_with_energy";

const REACTION_TEST: &str = "damage_reaction_abilities_hit_the_attacker";

/// The two starts of an Ability text that triggers when its Pokémon is played from the hand to
/// evolve, as keys: the "1 of your Pokémon" is the key's first parameter.
pub(super) const EVOLVE_ONCE: &str = "Once during your turn, when you play this Pokémon from your hand to evolve # of your Pokémon, you may use this Ability. ";
pub(super) const EVOLVE_WHEN: &str = "When you play this Pokémon from your hand to evolve # of your Pokémon during your turn, you may ";

/// The rest of an evolve-from-hand Ability text: what the Ability does when its owner says Yes.
pub(super) fn evolve_template(rest: &str, p: &[u16]) -> Option<(&'static str, Trigger, Vec<Op>)> {
    let (test, ops) = match (rest, p) {
        ("Draw # cards.", [n]) => (
            "psychic_draw_offers_when_evolving_from_hand",
            vec![Op::Draw(Who::Me, small(n)?)],
        ),
        ("Switch in # of your opponent's Benched Pokémon to the Active Spot.", [1])
        | ("switch in # of your opponent's Benched Pokémon to the Active Spot.", [1]) => {
            (EVOLVE_TEST, vec![Op::Require(Cond::OppHasBench), Op::Gust])
        }
        ("Make your opponent's Active Pokémon Confused.", []) => {
            (EVOLVE_TEST, vec![Op::Inflict(Confused, Target::OppActive)])
        }
        ("Flip a coin. If heads, discard an Energy from your opponent's Active Pokémon.", []) => (
            EVOLVE_TEST,
            vec![
                Op::FlipOrStop,
                Op::DiscardEnergyFrom(Target::OppActive, Filter::Energy),
            ],
        ),
        ("Heal all damage from # of your Pokémon.", [1]) => {
            let heal = Op::Heal {
                amount: u16::MAX,
                target: Target::MyAny,
            };
            (
                EVOLVE_TEST,
                vec![Op::Require(Cond::MyPokemonHasDamage), heal],
            )
        }
        ("put # damage counters on # of your opponent's Pokémon.", [n, 1]) => {
            let counters = Op::CountersOn {
                n: small(n)?,
                per: None,
                target: Target::OppAny,
            };
            (EVOLVE_TEST, vec![counters])
        }
        (
            "Search your deck for a Shedinja and put it onto your Bench. Then, shuffle your deck.",
            [],
        ) => {
            let find = search(Zone::Deck, Filter::NamePrefix("Shedinja"), 1, Dest::Bench);
            (
                "ninjask_puts_a_shedinja_onto_the_bench_when_evolving",
                vec![
                    Op::Require(Cond::MyBenchSpace),
                    Op::Require(Cond::DeckNotEmpty),
                    find,
                    Op::ShuffleDeck,
                ],
            )
        }
        (
            "Search your deck for a Silcoon or a Cascoon and put it onto your Bench. Then, shuffle your deck.",
            [],
        ) => {
            let either =
                Filter::AnyOf(&[Filter::NamePrefix("Silcoon"), Filter::NamePrefix("Cascoon")]);
            (
                "silcoon_puts_a_silcoon_or_a_cascoon_onto_the_bench_when_evolving",
                vec![
                    Op::Require(Cond::MyBenchSpace),
                    Op::Require(Cond::DeckNotEmpty),
                    search(Zone::Deck, either, 1, Dest::Bench),
                    Op::ShuffleDeck,
                ],
            )
        }
        ("attach up to # Spiky Energy cards from your discard pile to this Pokémon.", [2]) => {
            let spiky = Filter::NamePrefix("Spiky Energy");
            (
                "spike_clad_attaches_up_to_two_spiky_energy_from_the_discard_when_evolving",
                vec![
                    Op::Require(Cond::InZone(Zone::Discard, spiky)),
                    Op::AttachAny {
                        zone: Zone::Discard,
                        max: 2,
                        min: 0,
                        filter: spiky,
                        target: Target::This,
                    },
                ],
            )
        }
        ("put up to # Arven's Sandwich cards from your discard pile into your hand.", [2]) => {
            let sandwich = Filter::NamePrefix("Arven's Sandwich");
            (
                "greedy_order_returns_up_to_two_arvens_sandwich_from_the_discard_when_evolving",
                vec![
                    Op::Require(Cond::InZone(Zone::Discard, sandwich)),
                    search(Zone::Discard, sandwich, 2, Dest::Hand),
                ],
            )
        }
        _ => return None,
    };
    let trigger = Trigger::OnEvolveFromHand { name_limit: None };
    Some((test, trigger, ops))
}

const EVOLVE_TEST: &str = "evolution_ability_templates";

/// The start of the once-per-turn Ability texts that say "you may" right away. A text that says
/// "you may use this Ability." first is its own arm (the match is on the whole rest).
pub(super) const ACT_MAY: &str = "Once during your turn, you may ";

/// The rest of a once-per-turn Ability text: what the Ability does.
pub(super) fn activated_template(
    rest: &str,
    p: &[u16],
) -> Option<(&'static str, Trigger, Vec<Op>)> {
    let (test, ops) = match (rest, p) {
        ("heal # damage from your Active Pokémon.", [n]) => (
            "swadloon_heals_twenty_from_the_active",
            vec![
                Op::Require(Cond::HasHealTarget(Target::MyActive, false)),
                Op::Heal {
                    amount: *n,
                    target: Target::MyActive,
                },
            ],
        ),
        ("heal # damage from # of your Pokémon.", [n, 1]) => (
            "alcremie_ex_heals_thirty_from_one_pokemon",
            vec![
                Op::Require(Cond::MyPokemonHasDamage),
                Op::Heal {
                    amount: *n,
                    target: Target::MyAny,
                },
            ],
        ),
        ("use this Ability. Heal # damage from # of your Pokémon.", [n, 1]) => (
            "nidorina_heals_thirty_from_one_pokemon",
            vec![
                Op::Require(Cond::MyPokemonHasDamage),
                Op::Heal {
                    amount: *n,
                    target: Target::MyAny,
                },
            ],
        ),
        (
            "use this Ability. Flip a coin. If heads, switch in # of your opponent's Benched Pokémon to the Active Spot.",
            [1],
        ) => (
            "maternal_call_flips_then_switches_in_a_benched_pokemon",
            vec![Op::Require(Cond::OppHasBench), Op::FlipOrStop, Op::Gust],
        ),
        _ => return None,
    };
    Some((test, ACT, ops))
}
