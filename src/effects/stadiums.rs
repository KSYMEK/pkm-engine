//! Stadium rules of the effect table. Keys are copied verbatim from data/cards.json.

use super::{
    Cond, Count, Dest, Filter, Op, Passive, Table, Target, Who, Zone, add, passive_rule, play,
    search, stadium_action,
};
use crate::cards::EnergyType;
use crate::cards::EnergyType::{Darkness, Grass};

/// Mystery Garden: the Psychic Pokémon of the player who uses it.
const PSYCHIC_IN_PLAY: Count =
    Count::Pokemon(Target::MyAny, Filter::PokemonOfType(EnergyType::Psychic));

pub(super) fn add_all(m: &mut Table) {
    // Community Center
    add(
        m,
        "community_center_heals_after_a_supporter",
        "Once during each player's turn, if they played a Supporter card from their hand this turn, they may heal 10 damage from each of their Pokémon.",
        stadium_action(vec![
            Op::Require(Cond::SupporterPlayed("")),
            Op::Require(Cond::MyPokemonHasDamage),
            Op::HealEach {
                amount: 10,
                target: Target::MyAny,
            },
        ]),
    );
    // Celebratory Fanfare
    add(
        m,
        "celebratory_fanfare_heals_the_user_and_ends_their_turn",
        "Once during each player's turn, that player may heal 10 damage from each of their Pokémon. If a player healed any damage in this way, their turn ends.",
        stadium_action(vec![
            Op::Require(Cond::MyPokemonHasDamage),
            Op::HealEach {
                amount: 10,
                target: Target::MyAny,
            },
            Op::EndTurn,
        ]),
    );
    // Lively Stadium (the hook is `passive::max_hp`)
    add(
        m,
        "lively_stadium_adds_hp_to_basics",
        "Each Basic Pokémon in play (both yours and your opponent's) gets +30 HP.",
        passive_rule(Passive::BasicHpPlus(30), vec![]),
    );
    // Spikemuth Gym
    add(
        m,
        "spikemuth_gym_finds_a_marnies_pokemon",
        "Once during each player's turn, that player may search their deck for a Marnie's Pokémon, reveal it, and put it into their hand. Then, that player shuffles their deck.",
        stadium_action(vec![
            Op::Require(Cond::DeckNotEmpty),
            search(
                Zone::Deck,
                Filter::AllOf(&[Filter::Pokemon, Filter::NamePrefix("Marnie's ")]),
                1,
                Dest::Hand,
            ),
            Op::ShuffleDeck,
        ]),
    );
    // Area Zero Underdepths (the hook is `passive::bench_limit`; leaving play runs the program)
    add(
        m,
        "area_zero_allows_eight_benched_with_a_tera",
        "Each player who has any Tera Pokémon in play can have up to 8 Pokémon on their Bench. If a player no longer has any Tera Pokémon in play, that player discards Pokémon from their Bench until they have 5. When this card leaves play, both players discard Pokémon from their Bench until they have 5, and the player who played this card discards first.",
        passive_rule(Passive::TeraBenchEight, vec![Op::DiscardBenchToLimit]),
    );
    // Risky Ruins: the benching trigger lives in `put_on_bench`; playing it does nothing.
    add(
        m,
        "risky_ruins_damages_non_dark_basics_on_bench",
        "Whenever any player puts a Basic non-Darkness Pokémon onto their Bench during their turn, place 2 damage counters on that Pokémon.",
        play(vec![]),
    );
    // Academy at Night: nothing is played from the hand, so "OtherCardsInHand(0)" is "hand not empty".
    add(
        m,
        "academy_at_night_puts_a_hand_card_on_top_once_per_turn",
        "Once during each player's turn, that player may put a card from their hand on top of their deck.",
        stadium_action(vec![
            Op::Require(Cond::OtherCardsInHand(0)),
            Op::HandToDeckTop,
        ]),
    );
    // Nighttime Mine (the hook is `passive::attack_cost`)
    add(
        m,
        "nighttime_mine_raises_tera_costs",
        "Attacks used by each Tera Pokémon in play (both yours and your opponent's) cost Colorless more.",
        passive_rule(Passive::TeraAttacksCostMore(1), vec![]),
    );
    // Legendary Trench (the hook is `effect::heal`)
    add(
        m,
        "legendary_trench_doubles_healing",
        "Whenever a Pokémon (yours or your opponent's) is healed, double the amount of damage healed.",
        passive_rule(Passive::HealsDouble, vec![]),
    );
    // Legendary Pyroduct
    add(
        m,
        "legendary_pyroduct_turns_off_evolution_abilities",
        "Evolution Pokémon in play (both yours and your opponent's) have no Abilities.",
        passive_rule(Passive::EvolutionsNoAbilities, vec![]),
    );
    // Team Rocket's Watchtower (the hook is `passive::abilities_on`)
    add(
        m,
        "watchtower_turns_off_colorless_abilities",
        "Colorless Pokémon in play (both yours and your opponent's) have no Abilities.",
        passive_rule(Passive::ColorlessNoAbilities, vec![]),
    );
    // Jamming Tower (the hook is `passive::tools_work`)
    add(
        m,
        "jamming_tower_turns_off_tools",
        "Pokémon Tools attached to each Pokémon (both yours and your opponent's) have no effect.",
        passive_rule(Passive::ToolsOff, vec![]),
    );
    // Gravity Mountain
    add(
        m,
        "gravity_mountain_knocks_out_a_weakened_stage_2",
        "Each Stage 2 Pokémon in play (both yours and your opponent's) gets -30 HP.",
        passive_rule(Passive::Stage2HpMinus(30), vec![]),
    );
    // N's Castle (the hook is `passive::retreat_cost`)
    add(
        m,
        "ns_castle_frees_the_retreat_of_ns_pokemon",
        "N's Pokémon in play (both yours and your opponent's) have no Retreat Cost.",
        passive_rule(Passive::NamedNoRetreat("N's "), vec![]),
    );
    // Legendary Summit
    add(
        m,
        "prize_hooks_change_the_prizes_taken",
        "Whenever a Colorless Pokémon (yours or your opponent's) is Knocked Out by damage from an attack from the opponent's Pokémon, that player takes 1 fewer Prize card.",
        passive_rule(Passive::FewerPrizesForType(EnergyType::Colorless), vec![]),
    );
    // Festival Grounds (the hooks are `passive::condition_immune` and `recover_immune`)
    add(
        m,
        "festival_grounds_energized_pokemon_ignore_conditions",
        "Each Pokémon that has any Energy attached (both yours and your opponent's) recovers from all Special Conditions and can't be affected by any Special Conditions.",
        passive_rule(Passive::EnergizedNoConditions, vec![]),
    );
    // Team Rocket's Factory
    add(
        m,
        "team_rockets_factory_draws_after_a_team_rocket_supporter",
        "Once during each player's turn, if they played a Supporter card that has \"Team Rocket\" in its name from their hand this turn, they may draw 2 cards.",
        stadium_action(vec![
            Op::Require(Cond::SupporterPlayed("Team Rocket")),
            Op::Draw(Who::Me, 2),
        ]),
    );
    // Lumiose City
    add(
        m,
        "lumiose_city_benches_a_basic_and_ends_the_turn",
        "Once during each player's turn, that player may search their deck for a Basic Pokémon and put it onto their Bench. Then, that player shuffles their deck. If a player searches their deck in this way, their turn ends.",
        stadium_action(vec![
            Op::Require(Cond::DeckNotEmpty),
            Op::Require(Cond::MyBenchSpace),
            search(Zone::Deck, Filter::BasicPokemon, 1, Dest::Bench),
            Op::ShuffleDeck,
            Op::EndTurn,
        ]),
    );
    // Grand Tree
    add(
        m,
        "grand_tree_evolves_twice",
        "Once during each player's turn, that player may search their deck for a Stage 1 Pokémon that evolves from 1 of their Basic Pokémon and put it onto that Pokémon to evolve it. If that Pokémon was evolved in this way, that player may search their deck for a Stage 2 Pokémon that evolves from that Pokémon and put it onto that Pokémon to evolve it. Then, that player shuffles their deck. (Players can't evolve a Basic Pokémon during their first turn or a Basic Pokémon that was put into play this turn.)",
        stadium_action(vec![
            Op::Require(Cond::DeckNotEmpty),
            Op::Require(Cond::MyBasicMayEvolve),
            Op::EvolveFromDeck(Target::MyBasic),
            Op::EvolveAgainFromDeck,
            Op::ShuffleDeck,
        ]),
    );
    // Battle Cage
    add(
        m,
        "battle_cage_stops_counters_on_benched_pokemon",
        "Prevent all damage counters from being placed on Benched Pokémon (both yours and your opponent's) by effects of attacks and Abilities from the opponent's Pokémon. (Damage from attacks is still taken.)",
        passive_rule(Passive::BenchNoCounters, vec![]),
    );
    // Full Metal Lab
    add(
        m,
        "stadiums_lower_damage_by_type_or_name",
        "Metal Pokémon (both yours and your opponent's) take 30 less damage from attacks from the opponent's Pokémon (after applying Weakness and Resistance).",
        passive_rule(
            Passive::StadiumTakesLess(Filter::PokemonOfType(EnergyType::Metal), 30),
            vec![],
        ),
    );
    // Granite Cave
    add(
        m,
        "stadiums_lower_damage_by_type_or_name",
        "Steven's Pokémon (both yours and your opponent's) take 30 less damage from attacks from the opponent's Pokémon (after applying Weakness and Resistance).",
        passive_rule(
            Passive::StadiumTakesLess(Filter::NamePrefix("Steven's "), 30),
            vec![],
        ),
    );
    // Neutralization Zone (its second sentence: no implemented effect returns a Stadium from the
    // discard pile)
    add(
        m,
        "neutralization_zone_stops_ex_damage_to_pokemon_without_a_rule_box",
        "Prevent all damage done to Pokémon that don't have a Rule Box (both yours and your opponent's) by attacks from the opponent's Pokémon ex and Pokémon V. (Pokémon ex, Pokémon V, etc. have Rule Boxes.) This card can't be put into your hand or deck from the discard pile.",
        passive_rule(Passive::NoRuleBoxSafeFromEx, vec![]),
    );
    // Hydrapple deck: Forest of Vitality (the hook is `passive::may_evolve_now`)
    add(
        m,
        "forest_of_vitality_evolves_grass_the_turn_they_are_played",
        "Each player's Grass Pokémon can evolve into Grass Pokémon during the turn they play those Pokémon, except during their first turn.",
        passive_rule(Passive::EvolveSameTurn(Grass), vec![]),
    );
    add(
        m,
        "checkup_extras_add_after_poison_and_burn",
        "During Pokémon Checkup, put 2 more damage counters on each Poisoned non-Darkness Pokémon (both yours and your opponent's).",
        passive_rule(Passive::PoisonedNonTypeMore(Darkness, 20), vec![]),
    );
    // Paradise Resort
    add(
        m,
        "retreat_cost_sources_add_up",
        "The Retreat Cost of each Psyduck in play (both yours and your opponent's) is Colorless less.",
        passive_rule(
            Passive::StadiumRetreatLess(Filter::NamePrefix("Psyduck"), 1),
            vec![],
        ),
    );
    // Prism Tower CRI 80
    add(
        m,
        "prism_tower_discards_two_to_draw_one",
        "Once during each player's turn, that player may discard 2 cards from their hand in order to draw a card.",
        stadium_action(vec![
            Op::Require(Cond::OtherCardsInHand(1)),
            Op::DiscardFromHand {
                count: 2,
                filter: Filter::Any,
            },
            Op::Draw(Who::Me, 1),
        ]),
    );
    // Surfing Beach
    add(
        m,
        "surfing_beach_switches_water_pokemon",
        "Once during each player's turn, that player may switch their Active Water Pokémon with 1 of their Benched Water Pokémon.",
        stadium_action(vec![
            Op::Require(Cond::ActiveOfType(EnergyType::Water)),
            Op::Require(Cond::HasTarget(Target::MyBenchOfType(EnergyType::Water))),
            Op::SwitchMine(Target::MyBenchOfType(EnergyType::Water)),
        ]),
    );
    // Levincia
    add(
        m,
        "levincia_takes_lightning_energy_from_the_discard",
        "Once during each player's turn, that player may put up to 2 Basic Lightning Energy cards from their discard pile into their hand.",
        stadium_action(vec![
            Op::Require(Cond::InZone(
                Zone::Discard,
                Filter::BasicEnergyOfType(EnergyType::Lightning),
            )),
            search(
                Zone::Discard,
                Filter::BasicEnergyOfType(EnergyType::Lightning),
                2,
                Dest::Hand,
            ),
        ]),
    );
    // Postwick
    add(
        m,
        "postwick_adds_thirty_to_hops_pokemon",
        "Attacks used by Hop's Pokémon (both yours and your opponent's) do 30 more damage to the opponent's Active Pokémon (before applying Weakness and Resistance).",
        passive_rule(Passive::StadiumNamedDealsMore("Hop's ", 30), vec![]),
    );
    // Mystery Garden: offered only when the player then draws at least 1 card (hand - 1 <
    // Psychic Pokémon, that is hand <= Psychic Pokémon).
    add(
        m,
        "mystery_garden_draws_to_psychic_count",
        "Once during each player's turn, that player may discard an Energy card from their hand in order to draw cards until they have as many cards in their hand as they have Psychic Pokémon in play.",
        stadium_action(vec![
            Op::Require(Cond::InZone(Zone::Hand, Filter::Energy)),
            Op::Require(Cond::HandAtMostCount(PSYCHIC_IN_PLAY)),
            Op::Require(Cond::DeckNotEmpty),
            Op::DiscardFromHand {
                count: 1,
                filter: Filter::Energy,
            },
            Op::DrawUntilCount(PSYCHIC_IN_PLAY),
        ]),
    );
    // Fossil Quarry
    add(
        m,
        "fossil_quarry_benches_up_to_two_antique_items",
        "Once during each player's turn, that player may search their deck for up to 2 Item cards that have \"Antique\" in their name and put them onto their Bench. Then, that player shuffles their deck.",
        stadium_action(vec![
            Op::Require(Cond::DeckNotEmpty),
            Op::Require(Cond::MyBenchSpace),
            search(
                Zone::Deck,
                Filter::AllOf(&[Filter::Item, Filter::NamePrefix("Antique ")]),
                2,
                Dest::Bench,
            ),
            Op::ShuffleDeck,
        ]),
    );
    // Dizzying Valley (the hook is `passive::keeps_confusion`)
    add(
        m,
        "dizzying_valley_keeps_confusion_when_evolving_or_devolving",
        "Confused Pokémon (both yours and your opponent's) don't recover from that Special Condition when they evolve or devolve.",
        passive_rule(Passive::ConfusionStaysOnEvolve, vec![]),
    );
    // Ange Floette (the hooks are `turn::can_play_trainer` and `passive::max_hp`)
    add(
        m,
        "ange_floette_replaces_a_prism_tower_and_gives_mega_floette_ex_150_hp",
        "You can put this card into play only if you discard a Prism Tower in play, and you can put this card into play during the same turn you play Prism Tower. Each Mega Floette ex in play (both yours and your opponent's) gets +150 HP.",
        passive_rule(
            Passive::StadiumReplaces {
                replaces: "Prism Tower",
                hp_name: "Mega Floette ex",
                hp: 150,
            },
            vec![],
        ),
    );
}
