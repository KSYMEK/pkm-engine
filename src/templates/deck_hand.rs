//! Attack templates about the deck, the hands and the discard pile: draws, searches, discards, mills, evolving from the deck.

use super::{COMPOSED, MAY_AFTER, energy_type, may_after, small, then, times};
use crate::cards::EnergyType;
use crate::effects::{Cond, Count, Dest, Filter, Op, Target, Who, Zone, search, search_all};

/// Attack: the damage, then up to `max` deck cards into the hand, then a shuffle.
fn to_hand(filter: Filter, max: u8) -> Vec<Op> {
    let find = search(Zone::Deck, filter, max, Dest::Hand);
    vec![Op::AttackDamage, find, Op::ShuffleDeck]
}

/// Attack: the damage, then "you may" search the deck for up to `max` cards of any kind (at least
/// one once searching) into the hand, and a shuffle.
fn may_search_any(max: u8) -> Vec<Op> {
    may_after(vec![
        search(Zone::Deck, Filter::Any, max, Dest::Hand),
        Op::ShuffleDeck,
    ])
}

/// Attack: the damage, then up to `max` Basic Pokémon from the deck onto the Bench, a shuffle.
fn to_bench(max: u8) -> Vec<Op> {
    let find = search(Zone::Deck, Filter::BasicPokemon, max, Dest::Bench);
    vec![Op::AttackDamage, find, Op::ShuffleDeck]
}

/// The tests of the opponent's hand templates (`tests/rules/opp_hand.rs`).
const RANDOM: &str = "random_hand_discards";

const REVEAL: &str = "reveal_hand_attacks_show_their_hand";

const OPP_DISCARDS: &str = "opponent_discards_attacks_let_them_choose";

const PICK: &str = "revealed_card_to_discard_or_deck_bottom";

/// Attack: reveal their hand; the printed damage counts once per card passing the filter there.
fn reveal_times(filter: Filter) -> Vec<Op> {
    let count = Count::InZone(Who::Opp, Zone::Hand, filter);
    vec![Op::RevealHand(Who::Opp), Op::Times(count), Op::AttackDamage]
}

/// Attack: the damage, reveal their hand, then take one card passing the filter from it.
fn reveal_pick(filter: Filter, dest: Dest) -> Vec<Op> {
    let pick = Op::FromOppHand {
        max: 1,
        min: 1,
        filter,
        dest,
    };
    vec![Op::AttackDamage, Op::RevealHand(Who::Opp), pick]
}

/// The tests of the "You may ..." templates (`tests/rules/optional.rs`).
const DISCARD_ANY: &str = "discard_any_number_from_hand";

const DISCARD_FOR_DAMAGE: &str = "discard_up_to_energy_from_hand_counts_for_damage";

/// Attack: discard up to `max` cards passing `filter` from the hand; the printed damage counts
/// once per card discarded.
fn discards_for_damage(max: u8, filter: Filter) -> Vec<Op> {
    let discard = Op::DiscardUpTo {
        max,
        min: 0,
        filter,
    };
    vec![discard, Op::AttackDamage]
}

/// The tests of the compositions of existing operations (`tests/rules/composed_attacks.rs`).
const COMPOSED_SEARCH: &str = "composed_search_and_recovery_attacks";

/// Attack: the damage, then up to `max` cards passing `filter` from the discard pile to `dest`.
fn from_discard(filter: Filter, max: u8, dest: Dest) -> Vec<Op> {
    then(vec![search(Zone::Discard, filter, max, dest)])
}

/// Attack: the damage, then a card passing `filter` from the discard pile into the hand ("a":
/// taken when there is one).
fn one_from_discard(filter: Filter) -> Vec<Op> {
    then(vec![search_all(Zone::Discard, filter, 1, Dest::Hand)])
}

/// Attack: the damage, then (when the deck has cards) the top `n` cards are looked at and any
/// number of the Pokémon among them go to `dest`; the rest are shuffled back into the deck.
fn look_for_pokemon(n: u8, dest: Dest) -> Vec<Op> {
    let take = Op::HeldSearch {
        filter: Filter::Pokemon,
        max: n,
        dest,
    };
    let look = [Op::StopUnless(Cond::DeckNotEmpty), Op::LookTop(n), take];
    then([&look[..], &[Op::HeldIntoDeck, Op::ShuffleDeck]].concat())
}

/// The tests of the hand-cost and mill templates (`tests/rules/optional.rs`,
/// `tests/rules/attack_effects.rs`).
const HAND_COST: &str = "discard_basic_energy_from_hand_or_the_attack_does_nothing";

const HAND_COST_ONE: &str = "discard_a_basic_energy_from_hand_or_the_attack_does_nothing";

const MILL_MINE: &str = "dragon_pulse_discards_the_top_cards_of_your_deck";

/// Attack: discard `n` Basic Energy cards of the type from the hand before the damage; with fewer
/// the attack does nothing (the guard comes first, so nothing is discarded).
fn hand_cost(n: u8, t: EnergyType) -> Vec<Op> {
    let filter = Filter::BasicEnergyOfType(t);
    let count = Count::InZone(Who::Me, Zone::Hand, filter);
    vec![
        Op::StopUnless(Cond::CountAtLeast(count, n)),
        Op::DiscardFromHand { count: n, filter },
        Op::AttackDamage,
    ]
}

/// Attack: the damage, then the top `n` cards of my own deck are discarded.
fn mill_mine(n: u8) -> Vec<Op> {
    let mut ops = vec![Op::AttackDamage];
    ops.extend(vec![Op::DiscardDeckTop; n as usize]);
    ops
}

/// The attack program of a key of this family, and the test that checks it; `None` when
/// no arm fits.
pub(super) fn template(key: &str, p: &[u16]) -> Option<(&'static str, Vec<Op>)> {
    let dmg = Op::AttackDamage;
    let found = match (key, p) {
        (
            "Look at the top # cards of your opponent's deck and put them back in any order.",
            [n],
        ) => (
            "look_at_opponents_top_cards_and_put_them_back_in_any_order",
            vec![
                dmg,
                Op::LookOppTop(small(n)?),
                Op::HeldBackInOrder(Who::Opp),
            ],
        ),
        ("Draw a card.", []) => ("draw_attacks_draw", vec![dmg, Op::Draw(Who::Me, 1)]),
        ("Draw # cards.", [n]) => ("draw_attacks_draw", vec![dmg, Op::Draw(Who::Me, small(n)?)]),
        ("You may draw cards until you have # cards in your hand.", [n]) => {
            let draw = Op::DrawUntil {
                hand: small(n)?,
                may: true,
            };
            ("draw_until_may_be_declined", vec![dmg, draw])
        }
        ("Draw cards until you have # cards in your hand.", [n]) => {
            let draw = Op::DrawUntil {
                hand: small(n)?,
                may: false,
            };
            ("draw_until_draws_without_asking", vec![dmg, draw])
        }
        ("Shuffle your hand into your deck. Then, draw # cards.", [n]) => (
            "flippity_flap_shuffles_the_hand_in_then_draws_six",
            vec![
                dmg,
                Op::ShuffleHandIntoDeck(Who::Me),
                Op::Draw(Who::Me, small(n)?),
            ],
        ),
        ("Discard your hand and draw # cards.", [n]) => (
            "burst_roar_discards_the_hand_then_draws_six",
            vec![dmg, Op::DiscardHand, Op::Draw(Who::Me, small(n)?)],
        ),
        (
            "Search your deck for up to # Basic Pokémon and put them onto your Bench. Then, shuffle your deck.",
            [n],
        ) => (
            "bench_search_attack_puts_basics_on_the_bench",
            to_bench(small(n)?),
        ),
        (
            "Search your deck for a Basic Pokémon and put it onto your Bench. Then, shuffle your deck.",
            [],
        ) => ("bench_search_attack_puts_basics_on_the_bench", to_bench(1)),
        (
            "Search your deck for up to # Basic Energy cards, reveal them, and put them into your hand. Then, shuffle your deck.",
            [n],
        ) => (
            "hand_search_attacks_find_by_kind",
            to_hand(Filter::BasicEnergy, small(n)?),
        ),
        (
            "Search your deck for a Pokémon, reveal it, and put it into your hand. Then, shuffle your deck.",
            [],
        ) => (
            "hand_search_attacks_find_by_kind",
            to_hand(Filter::Pokemon, 1),
        ),
        (
            "Search your deck for up to # Pokémon, reveal them, and put them into your hand. Then, shuffle your deck.",
            [n],
        ) => (
            "hand_search_attacks_find_by_kind",
            to_hand(Filter::Pokemon, small(n)?),
        ),
        (
            "Search your deck for an Item card, reveal it, and put it into your hand. Then, shuffle your deck.",
            [],
        ) => ("hand_search_attacks_find_by_kind", to_hand(Filter::Item, 1)),
        (
            "Search your deck for a Supporter card, reveal it, and put it into your hand. Then, shuffle your deck.",
            [],
        ) => (
            "hand_search_attacks_find_by_kind",
            to_hand(Filter::Supporter, 1),
        ),
        (
            "Search your deck for a Pokémon Tool card, reveal it, and put it into your hand. Then, shuffle your deck.",
            [],
        ) => ("hand_search_attacks_find_by_kind", to_hand(Filter::Tool, 1)),
        (
            "You may search your deck for up to # cards and put them into your hand. Then, shuffle your deck.",
            [n],
        ) => (
            "talon_hunt_may_take_up_to_two_cards",
            may_search_any(small(n)?),
        ),
        (
            "You may search your deck for a card and put it into your hand. Then, shuffle your deck.",
            [],
        ) => ("talon_hunt_may_take_up_to_two_cards", may_search_any(1)),
        (
            "Discard # Basic % Energy cards from your hand. If you can't discard # cards in this way, this attack does nothing.",
            [n, t, m],
        ) if n == m => (HAND_COST, hand_cost(small(n)?, energy_type(t)?)),
        (
            "Discard a Basic % Energy card from your hand. If you can't, this attack does nothing.",
            [t],
        ) => (HAND_COST_ONE, hand_cost(1, energy_type(t)?)),
        ("Discard the top card of your deck.", []) => (MILL_MINE, mill_mine(1)),
        ("Discard the top # cards of your deck.", [n]) => (MILL_MINE, mill_mine(small(n)?)),
        ("Discard the top card of your opponent's deck.", []) => (
            "mill_attacks_discard_the_opponents_top_cards",
            vec![dmg, Op::MillOpp(1)],
        ),
        ("Discard the top # cards of your opponent's deck.", [n]) => (
            "mill_attacks_discard_the_opponents_top_cards",
            vec![dmg, Op::MillOpp(small(n)?)],
        ),
        // The opponent's hand (`tests/rules/opp_hand.rs`).
        ("Discard a random card from your opponent's hand.", []) => {
            (RANDOM, vec![dmg, Op::DiscardRandom(1)])
        }
        (
            "Discard a random card from your opponent's hand. Discard the top card of your opponent's deck.",
            [],
        ) => (RANDOM, vec![dmg, Op::DiscardRandom(1), Op::MillOpp(1)]),
        (
            "Discard random cards from your opponent's hand until they have # cards in their hand.",
            [n],
        ) => (RANDOM, vec![dmg, Op::DiscardRandomDownTo(small(n)?)]),
        ("Your opponent reveals their hand.", []) => (REVEAL, vec![dmg, Op::RevealHand(Who::Opp)]),
        (
            "Your opponent reveals their hand, and this attack does # damage for each Energy card you find there.",
            [_],
        ) => (REVEAL, reveal_times(Filter::Energy)),
        (
            "Your opponent reveals their hand. This attack does # damage for each Trainer card you find there.",
            [_],
        ) => (REVEAL, reveal_times(Filter::Trainer)),
        (
            "Choose a random card from your opponent's hand. Your opponent reveals that card and shuffles it into their deck.",
            [],
        )
        | (
            "Choose a random card from your opponent's hand, and your opponent reveals that card and shuffles it into their deck.",
            [],
        ) => (
            "random_card_goes_back_into_their_deck",
            vec![dmg, Op::RandomToDeck(1)],
        ),
        ("Your opponent discards # cards from their hand.", [n]) => {
            (OPP_DISCARDS, vec![dmg, Op::OppDiscards(small(n)?)])
        }
        ("Your opponent discards a card from their hand.", []) => {
            (OPP_DISCARDS, vec![dmg, Op::OppDiscards(1)])
        }
        (
            "Discard a card from your hand. If you do, your opponent discards a card from their hand.",
            [],
        ) => {
            let mine = Op::DiscardFromHand {
                count: 1,
                filter: Filter::Any,
            };
            (OPP_DISCARDS, vec![dmg, mine, Op::OppDiscards(1)])
        }
        ("Your opponent reveals their hand, and you discard a card you find there.", [])
        | ("Your opponent reveals their hand. Discard a card you find there.", []) => {
            (PICK, reveal_pick(Filter::Any, Dest::Discard))
        }
        (
            "Your opponent reveals their hand, and you choose a card you find there and put it on the bottom of their deck.",
            [],
        ) => (PICK, reveal_pick(Filter::Any, Dest::DeckBottom)),
        (
            "Your opponent reveals their hand, and you put an Item card you find there on the bottom of your opponent's deck.",
            [],
        ) => (PICK, reveal_pick(Filter::Item, Dest::DeckBottom)),
        ("This attack does # damage for each card in your opponent's hand.", [_]) => (
            "hand_size_attacks_count_their_hand",
            times(Count::Hand(Who::Opp)),
        ),
        (
            "If your opponent has # or fewer cards in their hand, this attack does # more damage.",
            [n, d],
        ) => (
            "hand_size_attacks_count_their_hand",
            vec![Op::BonusDamage(*d, Cond::OppHandAtMost(small(n)?)), dmg],
        ),
        ("Your opponent shuffles their hand into their deck and draws # cards.", [n]) => (
            "hand_size_attacks_count_their_hand",
            vec![
                dmg,
                Op::ShuffleHandIntoDeck(Who::Opp),
                Op::Draw(Who::Opp, small(n)?),
            ],
        ),
        (
            "Shuffle your hand into your deck. Then, draw a card for each card in your opponent's hand.",
            [],
        ) => (
            "hand_size_attacks_count_their_hand",
            vec![
                dmg,
                Op::ShuffleHandIntoDeck(Who::Me),
                Op::DrawPer(Count::Hand(Who::Opp)),
            ],
        ),
        (
            "Search your deck for a card that evolves from this Pokémon and put it onto this Pokémon to evolve it. Then, shuffle your deck.",
            [],
        ) => (
            "ascension_evolves_from_the_deck",
            vec![dmg, Op::EvolveFromDeck(Target::This), Op::ShuffleDeck],
        ),
        (
            "Search your deck for a card that evolves from # of your Pokémon and put it onto that Pokémon to evolve it. Then, shuffle your deck.",
            [1],
        ) => (
            "cellular_evolution_picks_card_then_pokemon",
            vec![dmg, Op::EvolveFromDeck(Target::MyAny), Op::ShuffleDeck],
        ),
        (
            "For each of your Benched Pokémon, search your deck for a card that evolves from that Pokémon and put it onto that Pokémon to evolve it. Then, shuffle your deck.",
            [],
        ) => (
            "evo_powder_evolves_each_benched_pokemon",
            vec![dmg, Op::EvolveEachFromDeck, Op::ShuffleDeck],
        ),
        ("You may draw # cards.", [n]) => {
            (MAY_AFTER, may_after(vec![Op::Draw(Who::Me, small(n)?)]))
        }
        ("You may discard any number of cards from your hand.", []) => {
            let discard = Op::DiscardUpTo {
                max: 60,
                min: 0,
                filter: Filter::Any,
            };
            (DISCARD_ANY, vec![discard, Op::AttackDamage])
        }
        (
            "Discard up to # Basic % Energy cards from your hand, and this attack does # damage for each card you discarded in this way.",
            [n, t, _],
        ) => {
            let filter = Filter::BasicEnergyOfType(energy_type(t)?);
            (DISCARD_FOR_DAMAGE, discards_for_damage(small(n)?, filter))
        }
        (
            "Discard up to # Energy cards from your hand, and this attack does # damage for each card you discarded in this way.",
            [n, _],
        ) => (
            DISCARD_FOR_DAMAGE,
            discards_for_damage(small(n)?, Filter::Energy),
        ),
        ("Each player draws # cards.", [n]) => {
            (COMPOSED, then(vec![Op::Draw(Who::Both, small(n)?)]))
        }
        ("Each player shuffles their hand into their deck and draws # cards.", [n]) => {
            let shuffle = Op::ShuffleHandIntoDeck(Who::Both);
            (
                COMPOSED,
                then(vec![shuffle, Op::Draw(Who::Both, small(n)?)]),
            )
        }
        ("Discard a card from your hand. If you do, draw # cards.", [n]) => {
            let discard = Op::DiscardFromHand {
                count: 1,
                filter: Filter::Any,
            };
            (COMPOSED, then(vec![discard, Op::Draw(Who::Me, small(n)?)]))
        }
        (
            "Search your deck for a Basic Energy card, reveal it, and put it into your hand. Then, shuffle your deck.",
            [],
        ) => (COMPOSED_SEARCH, to_hand(Filter::BasicEnergy, 1)),
        (
            "Search your deck for a Stadium card, reveal it, and put it into your hand. Then, shuffle your deck.",
            [],
        ) => (COMPOSED_SEARCH, to_hand(Filter::Stadium, 1)),
        (
            "Search your deck for an Energy card, reveal it, and put it into your hand. Then, shuffle your deck.",
            [],
        ) => (COMPOSED_SEARCH, to_hand(Filter::Energy, 1)),
        (
            "Search your deck for up to # Energy cards, reveal them, and put them into your hand. Then, shuffle your deck.",
            [n],
        ) => (COMPOSED_SEARCH, to_hand(Filter::Energy, small(n)?)),
        (
            "Search your deck for up to # Darkness Pokémon, reveal them, and put them into your hand. Then, shuffle your deck.",
            [n],
        ) => {
            let dark = Filter::PokemonOfType(EnergyType::Darkness);
            (COMPOSED_SEARCH, to_hand(dark, small(n)?))
        }
        (
            "Search your deck for up to # Lightning Pokémon, reveal them, and put them into your hand. Then, shuffle your deck.",
            [n],
        ) => {
            let spark = Filter::PokemonOfType(EnergyType::Lightning);
            (COMPOSED_SEARCH, to_hand(spark, small(n)?))
        }
        (
            "Search your deck for up to # cards and put them into your hand. Then, shuffle your deck.",
            [n],
        ) => (COMPOSED_SEARCH, to_hand(Filter::Any, small(n)?)),
        (
            "Search your deck for any number of Basic Pokémon and put them onto your Bench. Then, shuffle your deck.",
            [],
        ) => (COMPOSED_SEARCH, to_bench(8)),
        (
            "Search your deck for up to # Basic Psychic Pokémon and put them onto your Bench. Then, shuffle your deck.",
            [n],
        ) => {
            let psychic = Filter::BasicPokemonOfType(EnergyType::Psychic);
            let find = search(Zone::Deck, psychic, small(n)?, Dest::Bench);
            (COMPOSED_SEARCH, then(vec![find, Op::ShuffleDeck]))
        }
        ("Put a Basic % Energy card from your discard pile into your hand.", [t]) => {
            let filter = Filter::BasicEnergyOfType(energy_type(t)?);
            (COMPOSED_SEARCH, one_from_discard(filter))
        }
        ("Shuffle up to # Basic % Energy cards from your discard pile into your deck.", [n, t]) => {
            let filter = Filter::BasicEnergyOfType(energy_type(t)?);
            let found = Cond::InZone(Zone::Discard, filter);
            let take = search(Zone::Discard, filter, small(n)?, Dest::Held);
            let ops = [Op::AttackDamage, Op::StopUnless(found), take];
            // None taken: no shuffle.
            let back = [
                Op::StopUnless(Cond::HoldsCards),
                Op::HeldIntoDeck,
                Op::ShuffleDeck,
            ];
            (
                "scoop_water_shuffles_basic_water_energy_from_the_discard_pile",
                [&ops[..], &back[..]].concat(),
            )
        }
        ("Put a Supporter card from your discard pile into your hand.", []) => {
            (COMPOSED_SEARCH, one_from_discard(Filter::Supporter))
        }
        ("Put a Trainer card from your discard pile into your hand.", []) => {
            (COMPOSED_SEARCH, one_from_discard(Filter::Trainer))
        }
        ("Put up to # Pokémon from your discard pile into your hand.", [n]) => {
            let ops = from_discard(Filter::Pokemon, small(n)?, Dest::Hand);
            (COMPOSED_SEARCH, ops)
        }
        ("Put up to # Basic Pokémon from your discard pile onto your Bench.", [n]) => {
            let ops = from_discard(Filter::BasicPokemon, small(n)?, Dest::Bench);
            (COMPOSED_SEARCH, ops)
        }
        ("Put up to # Water Pokémon from your discard pile onto your Bench.", [n]) => {
            let water = Filter::PokemonOfType(EnergyType::Water);
            (COMPOSED_SEARCH, from_discard(water, small(n)?, Dest::Bench))
        }
        ("Put up to # Basic Energy cards from your discard pile into your hand.", [n]) => (
            "store_up_takes_up_to_two_basic_energy_from_the_discard_pile",
            from_discard(Filter::BasicEnergy, small(n)?, Dest::Hand),
        ),
        ("Put up to # Dragon Pokémon from your discard pile onto your Bench.", [n]) => {
            let dragon = Filter::PokemonOfType(EnergyType::Dragon);
            (
                "booming_call_benches_up_to_three_dragon_pokemon_from_the_discard_pile",
                from_discard(dragon, small(n)?, Dest::Bench),
            )
        }
        // Look at the top of the deck, take the Pokémon found, shuffle the rest back.
        (
            "Look at the top # cards of your deck. You may put any number of Pokémon you find there onto your Bench. Shuffle the other cards back into your deck.",
            [n],
        )
        | (
            "Look at the top # cards of your deck, and you may put any number of Pokémon you find there onto your Bench. Shuffle the other cards back into your deck.",
            [n],
        ) => (
            "look_at_the_top_and_bench_the_pokemon_found",
            look_for_pokemon(small(n)?, Dest::Bench),
        ),
        (
            "Look at the top # cards of your deck, and you may reveal any number of Pokémon you find there and put them into your hand. Shuffle the other cards back into your deck.",
            [n],
        ) => (
            "look_at_the_top_and_reveal_pokemon_into_the_hand",
            look_for_pokemon(small(n)?, Dest::Hand),
        ),
        ("Search your deck for a card and put it into your hand. Then, shuffle your deck.", []) => {
            (
                "if_you_go_first_attacks_work_on_the_first_turn",
                to_hand(Filter::Any, 1),
            )
        }
        ("Put up to # Duskull from your discard pile onto your Bench.", [n]) => {
            let duskull = Filter::NamePrefix("Duskull");
            (
                COMPOSED_SEARCH,
                from_discard(duskull, small(n)?, Dest::Bench),
            )
        }
        _ => return None,
    };
    Some(found)
}
