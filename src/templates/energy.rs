//! Attack templates about Energy: extra Energy, discarding, moving and attaching.

use super::{MAY_AFTER, MAY_COST, discards, energy_type, may_after, small};
use crate::effects::{Cond, Dest, Filter, Op, Target, Zone, search};

/// The tests of the count and multi-target families (`tests/rules/counts.rs`).
const EXTRA_ENERGY: &str = "extra_energy_attacks";

/// The tests of the healing and Energy templates (`tests/rules/heal_energy.rs`).
const DISCARD: &str = "discard_energy_from_this_asks_which";

/// The tests of the Energy acceleration templates (`tests/rules/acceleration.rs`).
const DECK_ATTACH: &str = "deck_energy_attaches_in_any_way";

const ONE_BENCHED: &str = "deck_energy_to_one_benched_pokemon";

const FROM_ZONES: &str = "discard_and_hand_energy_attaches";

const TOP_CARDS: &str = "top_cards_energy_and_energy_moves";

/// Attack: "You may <cost> and do `n` more damage": asked and paid before the damage.
fn may_pay(n: &u16, cost: Op) -> Vec<Op> {
    vec![Op::MayFor { bonus: *n, ops: 1 }, cost, Op::AttackDamage]
}

/// Attack: the damage, then `AttachAny` (and a shuffle after a deck search).
fn attach(zone: Zone, max: &u16, min: u8, filter: Filter, target: Target) -> Option<Vec<Op>> {
    let max = small(max)?;
    let any = Op::AttachAny {
        zone,
        max,
        min,
        filter,
        target,
    };
    let mut ops = vec![Op::AttackDamage, any];
    if zone == Zone::Deck {
        ops.push(Op::ShuffleDeck);
    }
    Some(ops)
}

/// Attack: the damage, then up to `max` Basic Energy cards from the discard pile to one Pokémon
/// (none is allowed: an attack's "up to").
fn to_one_from_discard(max: &u16, target: Target) -> Option<Vec<Op>> {
    let attach = Op::AttachFromDiscard {
        max: small(max)?,
        min: 0,
        filter: Filter::BasicEnergy,
        target,
    };
    Some(vec![Op::AttackDamage, attach])
}

/// Attack: the damage, then a Basic Energy card from the hand to this Pokémon or one of mine.
fn from_hand(target: Target) -> Vec<Op> {
    let attach = Op::AttachFromHand {
        max: 1,
        min: 1,
        filter: Filter::BasicEnergy,
        target,
    };
    vec![Op::AttackDamage, attach]
}

/// Attack: the damage, then an Energy of this Pokémon moves to one Benched Pokémon.
fn moves_to_bench(filter: Filter) -> Vec<Op> {
    let from = Target::This;
    let to = Target::MyBench;
    vec![Op::AttackDamage, Op::MoveEnergy { from, to, filter }]
}

/// Attack: "to 1 of your Benched Pokémon" with no Benched Pokémon does nothing (Shaymin's form).
fn needs_bench() -> Vec<Op> {
    let bench = Cond::HasTarget(Target::MyBench);
    vec![Op::AttackDamage, Op::StopUnless(bench)]
}

/// The test of the coin-counted attaches (`tests/rules/acceleration.rs`).
const FLIP_ATTACH: &str = "flip_coins_attach_energy_up_to_the_heads_to_the_bench";

/// Attack: the damage, `coins` coins, then up to that many heads of Energy from the discard pile
/// onto the Bench in any way.
fn flip_attach(coins: &u16, filter: Filter) -> Option<Vec<Op>> {
    let attach = Op::AttachAnyTimes {
        zone: Zone::Discard,
        per: 1,
        filter,
        target: Target::MyBench,
    };
    Some(vec![Op::AttackDamage, Op::FlipAfter(small(coins)?), attach])
}

/// The attack program of a key of this family, and the test that checks it; `None` when
/// no arm fits.
pub(super) fn template(key: &str, p: &[u16]) -> Option<(&'static str, Vec<Op>)> {
    let dmg = Op::AttackDamage;
    let found = match (key, p) {
        ("Flip a coin. If heads, discard an Energy from your opponent's Active Pokémon.", []) => (
            "opponent_energy_discard_attacks",
            vec![
                dmg,
                Op::FlipOrStop,
                Op::DiscardEnergyFrom(Target::OppActive, Filter::Energy),
            ],
        ),
        // Klawf, Centiskorch (2 coins), Hydreigon (3): the damage is printed, the coins count.
        (
            "Flip # coins. For each heads, discard an Energy from your opponent's Active Pokémon.",
            [n],
        ) => (
            "flip_coins_discards_their_energy_per_heads",
            vec![
                dmg,
                Op::FlipAfter(small(n)?),
                Op::DiscardEnergyFromTimes(Target::OppActive, Filter::Energy),
            ],
        ),
        ("Discard an Energy from your opponent's Active Pokémon.", []) => (
            "opponent_energy_discard_attacks",
            vec![
                dmg,
                Op::DiscardEnergyFrom(Target::OppActive, Filter::Energy),
            ],
        ),
        ("Discard a Special Energy from your opponent's Active Pokémon.", []) => (
            "opponent_energy_discard_attacks",
            vec![
                dmg,
                Op::DiscardEnergyFrom(Target::OppActive, Filter::SpecialEnergy),
            ],
        ),
        ("Discard a % Energy from your opponent's Active Pokémon.", [t]) => (
            "firefighting_discards_a_fire_energy_from_their_active",
            vec![
                dmg,
                Op::DiscardEnergyFrom(Target::OppActive, Filter::EnergyOfType(energy_type(t)?)),
            ],
        ),
        ("Discard an Energy from your opponent's Active Pokémon ex.", []) => (
            "fully_singe_discards_an_energy_from_an_ex_active_only",
            vec![
                dmg,
                Op::StopUnless(Cond::OppActiveIsEx),
                Op::DiscardEnergyFrom(Target::OppActive, Filter::Energy),
            ],
        ),
        // Extra Energy: units of Energy beyond the attack's cost (`Cond::ExtraEnergy`).
        (
            "If this Pokémon has at least # extra Energy attached (in addition to this attack's cost), this attack does # more damage.",
            [n, d],
        ) => (
            EXTRA_ENERGY,
            vec![Op::BonusDamage(*d, Cond::ExtraEnergy(small(n)?)), dmg],
        ),
        (
            "If this Pokémon has at least # extra Energy attached (in addition to this attack's cost), this attack also does # damage to # of your opponent's Benched Pokémon. (Don't apply Weakness and Resistance for Benched Pokémon.)",
            [n, d, 1],
        ) => {
            let hit = Op::DamageTo {
                amount: *d,
                targets: 1,
                target: Target::OppBench,
            };
            (
                EXTRA_ENERGY,
                vec![dmg, Op::StopUnless(Cond::ExtraEnergy(small(n)?)), hit],
            )
        }
        // Energy of this Pokémon.
        ("Discard # Energy from this Pokémon.", [n]) => {
            (DISCARD, discards(small(n)?, Filter::Energy))
        }
        ("Discard an Energy from this Pokémon.", []) => (DISCARD, discards(1, Filter::Energy)),
        ("Discard # % Energy from this Pokémon.", [n, t]) => (
            "discard_typed_energy_from_this_pokemon_asks_which",
            discards(small(n)?, Filter::EnergyOfType(energy_type(t)?)),
        ),
        ("Discard a % Energy from this Pokémon.", [t]) => {
            (DISCARD, discards(1, Filter::EnergyOfType(energy_type(t)?)))
        }
        ("Discard all Energy from this Pokémon.", []) => (
            "discard_all_energy_from_this_takes_everything",
            vec![dmg, Op::DiscardAllEnergyThis],
        ),
        ("Move an Energy from this Pokémon to # of your Benched Pokémon.", [1]) => (
            "volt_cyclone_moves_an_energy_to_the_bench",
            vec![
                dmg,
                Op::MoveEnergy {
                    from: Target::This,
                    to: Target::MyBench,
                    filter: Filter::Energy,
                },
            ],
        ),
        ("Put # % Energy attached to this Pokémon into your hand.", [n, t]) => {
            let filter = Filter::EnergyOfType(energy_type(t)?);
            let mut ops = vec![dmg];
            ops.extend(vec![Op::EnergyToHand(filter); small(n)? as usize]);
            ("backfire_puts_two_fire_energy_into_the_hand", ops)
        }
        ("Put an Energy attached to this Pokémon into your hand.", []) => (
            "icicle_loop_puts_an_energy_into_the_hand",
            vec![dmg, Op::EnergyToHand(Filter::Energy)],
        ),
        // Energy acceleration from the deck: to any of my Pokémon, this one, my Benched ones.
        (
            "Search your deck for a Basic % Energy card and attach it to # of your Pokémon. Then, shuffle your deck.",
            [t, 1],
        ) => {
            let filter = Filter::BasicEnergyOfType(energy_type(t)?);
            (
                DECK_ATTACH,
                attach(Zone::Deck, &1, 0, filter, Target::MyAny)?,
            )
        }
        (
            "Search your deck for a Basic % Energy card and attach it to this Pokémon. Then, shuffle your deck.",
            [t],
        ) => {
            let filter = Filter::BasicEnergyOfType(energy_type(t)?);
            (
                DECK_ATTACH,
                attach(Zone::Deck, &1, 0, filter, Target::This)?,
            )
        }
        (
            "Search your deck for a Basic Energy card and attach it to this Pokémon. Then, shuffle your deck.",
            [],
        ) => (
            DECK_ATTACH,
            attach(Zone::Deck, &1, 0, Filter::BasicEnergy, Target::This)?,
        ),
        (
            "Search your deck for up to # Basic % Energy cards and attach them to this Pokémon. Then, shuffle your deck.",
            [n, t],
        ) => {
            let filter = Filter::BasicEnergyOfType(energy_type(t)?);
            (DECK_ATTACH, attach(Zone::Deck, n, 0, filter, Target::This)?)
        }
        (
            "Search your deck for up to # Basic % Energy cards and attach them to your Benched Pokémon in any way you like. Then, shuffle your deck.",
            [n, t],
        ) => {
            let filter = Filter::BasicEnergyOfType(energy_type(t)?);
            // With an empty Bench: no search, no shuffle.
            let mut ops = needs_bench();
            ops.extend(attach(Zone::Deck, n, 0, filter, Target::MyBench)?.split_off(1));
            (DECK_ATTACH, ops)
        }
        (
            "Search your deck for up to # Basic Energy cards and attach them to your Benched Pokémon in any way you like. Then, shuffle your deck.",
            [n],
        ) => {
            // With an empty Bench: no search, no shuffle.
            let mut ops = needs_bench();
            ops.extend(
                attach(Zone::Deck, n, 0, Filter::BasicEnergy, Target::MyBench)?.split_off(1),
            );
            (DECK_ATTACH, ops)
        }
        (
            "Search your deck for up to # Basic Energy cards and attach them to your Pokémon in any way you like. Then, shuffle your deck.",
            [n],
        ) => (
            DECK_ATTACH,
            attach(Zone::Deck, n, 0, Filter::BasicEnergy, Target::MyAny)?,
        ),
        (
            "Search your deck for up to # Basic % Energy cards and up to # Basic % Energy cards and attach them to your Pokémon in any way you like. Then, shuffle your deck.",
            [n1, t1, n2, t2],
        ) => {
            let first = Filter::BasicEnergyOfType(energy_type(t1)?);
            let second = Filter::BasicEnergyOfType(energy_type(t2)?);
            // The damage, both attachments, one shuffle.
            let mut ops = attach(Zone::Deck, n1, 0, first, Target::MyAny)?;
            ops.pop();
            ops.extend(attach(Zone::Deck, n2, 0, second, Target::MyAny)?.split_off(1));
            (DECK_ATTACH, ops)
        }
        // To one Pokémon: all the cards found go to it.
        (
            "Search your deck for an Energy card and attach it to # of your Benched Pokémon. Then, shuffle your deck.",
            [1],
        ) => {
            let mut ops = needs_bench();
            ops.extend(attach(Zone::Deck, &1, 0, Filter::Energy, Target::MyBench)?.split_off(1));
            (ONE_BENCHED, ops)
        }
        (
            "Search your deck for up to # Basic % Energy cards and attach them to # of your Benched Pokémon. Then, shuffle your deck.",
            [n, t, 1],
        ) => {
            let filter = Filter::BasicEnergyOfType(energy_type(t)?);
            let mut ops = needs_bench();
            ops.push(search(Zone::Deck, filter, small(n)?, Dest::Held));
            ops.push(Op::HeldAttachTo(Target::MyBench));
            ops.push(Op::ShuffleDeck);
            (ONE_BENCHED, ops)
        }
        (
            "Search your deck for up to # Basic Energy cards and attach them to # of your Pokémon. Then, shuffle your deck.",
            [n, 1],
        ) => {
            let find = search(Zone::Deck, Filter::BasicEnergy, small(n)?, Dest::Held);
            let held = Op::HeldAttachTo(Target::MyAny);
            (
                ONE_BENCHED,
                vec![Op::AttackDamage, find, held, Op::ShuffleDeck],
            )
        }
        // From the discard pile, as many as the heads of the coins flipped after the damage.
        (
            "Flip # coins. Attach a number of Basic % Energy cards up to the number of heads from your discard pile to your Benched Pokémon in any way you like.",
            [n, t],
        ) => (
            FLIP_ATTACH,
            flip_attach(n, Filter::BasicEnergyOfType(energy_type(t)?))?,
        ),
        (
            "Flip # coins. Attach an amount of Basic Energy up to the number of heads from your discard pile to your Benched Pokémon in any way you like.",
            [n],
        ) => (FLIP_ATTACH, flip_attach(n, Filter::BasicEnergy)?),
        // From the discard pile.
        ("Attach a Basic % Energy card from your discard pile to this Pokémon.", [t]) => {
            let filter = Filter::BasicEnergyOfType(energy_type(t)?);
            (
                FROM_ZONES,
                attach(Zone::Discard, &1, 1, filter, Target::This)?,
            )
        }
        ("Attach an Energy card from your discard pile to this Pokémon.", []) => (
            FROM_ZONES,
            attach(Zone::Discard, &1, 1, Filter::Energy, Target::This)?,
        ),
        ("Attach up to # Basic % Energy cards from your discard pile to this Pokémon.", [n, t]) => {
            let filter = Filter::BasicEnergyOfType(energy_type(t)?);
            (
                FROM_ZONES,
                attach(Zone::Discard, n, 0, filter, Target::This)?,
            )
        }
        (
            "Attach up to # Basic % Energy cards from your discard pile to your Benched Pokémon in any way you like.",
            [n, t],
        ) => {
            let filter = Filter::BasicEnergyOfType(energy_type(t)?);
            (
                FROM_ZONES,
                attach(Zone::Discard, n, 0, filter, Target::MyBench)?,
            )
        }
        (
            "Attach up to # Basic Energy cards from your discard pile to your Pokémon in any way you like.",
            [n],
        ) => (
            FROM_ZONES,
            attach(Zone::Discard, n, 0, Filter::BasicEnergy, Target::MyAny)?,
        ),
        (
            "Attach a Basic Energy card from your discard pile to # of your Benched Pokémon.",
            [1],
        ) => (
            FROM_ZONES,
            attach(Zone::Discard, &1, 1, Filter::BasicEnergy, Target::MyBench)?,
        ),
        (
            "Attach up to # Basic Energy cards from your discard pile to # of your Benched Pokémon.",
            [n, 1],
        ) => (FROM_ZONES, to_one_from_discard(n, Target::MyBench)?),
        (
            "Attach up to # Basic Energy cards from your discard pile to # of your Pokémon.",
            [n, 1],
        ) => (FROM_ZONES, to_one_from_discard(n, Target::MyAny)?),
        // From the hand.
        ("Attach a Basic Energy card from your hand to this Pokémon.", []) => {
            (FROM_ZONES, from_hand(Target::This))
        }
        ("Attach a Basic Energy card from your hand to # of your Pokémon.", [1]) => {
            (FROM_ZONES, from_hand(Target::MyAny))
        }
        (
            "Attach up to # Basic % Energy cards from your hand to your Pokémon in any way you like.",
            [n, t],
        ) => {
            let filter = Filter::BasicEnergyOfType(energy_type(t)?);
            (FROM_ZONES, attach(Zone::Hand, n, 0, filter, Target::MyAny)?)
        }
        (
            "You may attach any number of Basic Energy cards from your hand to your Pokémon in any way you like.",
            [],
        ) => (
            FROM_ZONES,
            attach(
                Zone::Hand,
                &(u8::MAX as u16),
                0,
                Filter::BasicEnergy,
                Target::MyAny,
            )?,
        ),
        // The top of the deck, and Energy moved to the Bench.
        (
            "Look at the top # cards of your deck and attach any number of Energy cards you find there to your Pokémon in any way you like. Shuffle the other cards back into your deck.",
            [n],
        ) => {
            let held = Op::HeldAttachAny {
                filter: Filter::Energy,
                target: Target::MyAny,
                max: u8::MAX,
            };
            let ops = vec![
                Op::AttackDamage,
                Op::LookTop(small(n)?),
                held,
                Op::HeldIntoDeck,
                Op::ShuffleDeck,
            ];
            (TOP_CARDS, ops)
        }
        ("Move a % Energy from this Pokémon to # of your Benched Pokémon.", [t, 1]) => (
            TOP_CARDS,
            moves_to_bench(Filter::EnergyOfType(energy_type(t)?)),
        ),
        ("Move a Basic Energy from this Pokémon to # of your Benched Pokémon.", [1]) => {
            (TOP_CARDS, moves_to_bench(Filter::BasicEnergy))
        }
        // "You may ..." (`Op::MayFor`): a cost for more damage comes before the damage.
        (
            "You may discard all Energy from this Pokémon and have this attack do # more damage.",
            [n],
        ) => (MAY_COST, may_pay(n, Op::DiscardAllEnergyThis)),
        (
            "You may put all Energy attached to this Pokémon into your hand to have this attack do # more damage.",
            [n],
        ) => (MAY_COST, may_pay(n, Op::EnergyThisTo(Zone::Hand))),
        (
            "You may shuffle all Energy attached to this Pokémon into your deck and have this attack do # more damage.",
            [n],
        ) => (MAY_COST, may_pay(n, Op::EnergyThisTo(Zone::Deck))),
        (
            "You may move an Energy from your opponent's Active Pokémon to # of their Benched Pokémon.",
            [1],
        ) => {
            let moves = Op::MoveEnergy {
                from: Target::OppActive,
                to: Target::OppBench,
                filter: Filter::Energy,
            };
            (MAY_AFTER, may_after(vec![moves]))
        }
        (
            "You may put # Energy attached to your opponent's Active Pokémon into their hand.",
            [n],
        ) => (MAY_AFTER, may_after(vec![Op::OppEnergyToHand(small(n)?)])),
        (
            "You may put an Energy attached to your opponent's Active Pokémon into their hand.",
            [],
        ) => (MAY_AFTER, may_after(vec![Op::OppEnergyToHand(1)])),
        _ => return None,
    };
    Some(found)
}
