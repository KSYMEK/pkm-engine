//! Trainer (Item and Supporter) rules of the effect table. Keys are copied verbatim from data/cards.json.

use super::{
    Cond, Count, Dest, Filter, MarkerKind, Op, Passive, Table, Target, When, Who, Zone, add,
    passive_rule, play, search,
};
use crate::cards::EnergyType;
use crate::cards::EnergyType::Grass;
use crate::state::Special;

/// "Has Team Rocket in its name": every current card uses the "Team Rocket's " prefix.
const TR: &str = "Team Rocket's ";
const TR_SUPPORTER: Filter = Filter::AllOf(&[Filter::Supporter, Filter::NamePrefix(TR)]);

/// Tarragon: Fighting Pokémon and Basic Fighting Energy cards.
const TARRAGON: Filter = Filter::AnyOf(&[
    Filter::PokemonOfType(EnergyType::Fighting),
    Filter::BasicEnergyOfType(EnergyType::Fighting),
]);

/// Ogre's Mask: a Pokémon ex that has "Ogerpon" in its name.
const OGERPON_EX: Filter = Filter::AllOf(&[Filter::PokemonEx, Filter::NameContains("Ogerpon")]);

pub(super) fn add_all(m: &mut Table) {
    // Cook
    add(
        m,
        "cook_heals_the_active",
        "Heal 70 damage from your Active Pokémon.",
        play(vec![
            Op::Require(Cond::HasHealTarget(Target::MyActive, false)),
            Op::Heal {
                amount: 70,
                target: Target::MyActive,
            },
        ]),
    );
    // Jacinthe
    add(
        m,
        "jacinthe_heals_a_psychic_pokemon",
        "Heal 150 damage from 1 of your Psychic Pokémon.",
        play(vec![
            Op::Require(Cond::HasHealTarget(
                Target::MyAnyOfType(EnergyType::Psychic),
                false,
            )),
            Op::HealChosen {
                amount: 150,
                target: Target::MyAnyOfType(EnergyType::Psychic),
                recover: false,
                energy_to_hand: false,
            },
        ]),
    );
    // Poké Vital A (the discard pile never offers it: `effect::recoverable`)
    add(
        m,
        "poke_vital_a_heals_and_never_leaves_the_discard_pile",
        "Heal 150 damage from 1 of your Pokémon. This card can't be put into your hand or deck from the discard pile.",
        play(vec![
            Op::Require(Cond::HasHealTarget(Target::MyAny, false)),
            Op::HealChosen {
                amount: 150,
                target: Target::MyAny,
                recover: false,
                energy_to_hand: false,
            },
        ]),
    );
    // Morty's Conviction
    add(
        m,
        "mortys_conviction_discards_then_draws_per_benched",
        "You can use this card only if you discard another card from your hand. Draw a card for each of your opponent's Benched Pokémon.",
        play(vec![
            Op::Require(Cond::OtherCardsInHand(1)),
            Op::DiscardFromHand {
                count: 1,
                filter: Filter::Any,
            },
            Op::DrawPer(Count::Benched(Who::Opp)),
        ]),
    );
    // Team Rocket's Venture Bomb
    add(
        m,
        "venture_bomb_puts_counters_by_the_coin",
        "Flip a coin. If heads, put 2 damage counters on 1 of your opponent's Pokémon. If tails, put 2 damage counters on your Active Pokémon.",
        play(vec![
            Op::FlipBranch { heads: 1, tails: 1 },
            Op::CountersOn {
                n: 2,
                per: None,
                target: Target::OppAny,
            },
            Op::CountersOn {
                n: 2,
                per: None,
                target: Target::MyActive,
            },
        ]),
    );
    // Tera Orb
    add(
        m,
        "tera_orb_finds_a_tera_pokemon",
        "Search your deck for a Tera Pokémon, reveal it, and put it into your hand. Then, shuffle your deck.",
        play(vec![
            search(Zone::Deck, Filter::HasSubtype("Tera"), 1, Dest::Hand),
            Op::ShuffleDeck,
        ]),
    );
    // Tarragon
    add(
        m,
        "tarragon_takes_four_fighting_cards",
        "Put up to 4 in any combination of Fighting Pokémon and Basic Fighting Energy cards from your discard pile into your hand.",
        play(vec![
            Op::Require(Cond::InZone(Zone::Discard, TARRAGON)),
            search(Zone::Discard, TARRAGON, 4, Dest::Hand),
        ]),
    );
    // Harlequin
    add(
        m,
        "harlequin_draws_five_and_three_by_the_coin",
        "Each player shuffles their hand into their deck. Then, flip a coin. If heads, you draw 5 cards, and your opponent draws 3 cards. If tails, you draw 3 cards, and your opponent draws 5 cards.",
        play(vec![
            Op::ShuffleHandIntoDeck(Who::Both),
            Op::FlipBranch { heads: 1, tails: 1 },
            Op::DrawEach { me: 5, opp: 3 },
            Op::DrawEach { me: 3, opp: 5 },
        ]),
    );
    // N's Plan
    add(
        m,
        "ns_plan_moves_up_to_two_energy_to_the_active",
        "Move up to 2 Energy from your Benched Pokémon to your Active Pokémon.",
        play(vec![
            Op::Require(Cond::BenchEnergyFitsActive),
            Op::MoveEnergyToActive(2),
        ]),
    );
    // Lisia's Appeal
    add(
        m,
        "lisias_appeal_gusts_a_basic_and_confuses_it",
        "Switch in 1 of your opponent's Benched Basic Pokémon to the Active Spot. If you do, the new Active Pokémon is now Confused.",
        play(vec![
            Op::Require(Cond::HasTarget(Target::OppBenchBasic)),
            Op::GustBasic,
            Op::Inflict(Special::Confused, Target::OppActive),
        ]),
    );
    // Salvatore
    add(
        m,
        "salvatore_evolves_with_a_card_without_abilities",
        "Search your deck for a card that has no Abilities and evolves from 1 of your Pokémon, and put it onto that Pokémon to evolve it. Then, shuffle your deck. You can use this card on a Pokémon you put down when you were setting up to play or on a Pokémon that was put into play this turn.",
        play(vec![
            Op::Require(Cond::DeckNotEmpty),
            Op::EvolveFromDeckWith(Filter::PokemonNoAbility),
            Op::ShuffleDeck,
        ]),
    );
    // AZ's Tranquility
    add(
        m,
        "az_tranquility_heals_the_ex_it_benches",
        "Switch your Active Pokémon with 1 of your Benched Pokémon. If you moved a Pokémon ex to your Bench in this way, heal 80 damage from that Pokémon.",
        play(vec![Op::Require(Cond::MyHasBench), Op::SwitchHealEx(80)]),
    );
    // Dark Bell
    add(
        m,
        "dark_bell_confuses_non_darkness_actives",
        "Both Active non-Darkness Pokémon are now Confused.",
        play(vec![Op::InflictActives {
            special: Special::Confused,
            except: EnergyType::Darkness,
        }]),
    );
    // Ultra Ball
    add(
        m,
        "ultra_ball_discards_two_then_searches",
        "You can use this card only if you discard 2 other cards from your hand. Search your deck for a Pokémon, reveal it, and put it into your hand. Then, shuffle your deck.",
        play(vec![
            Op::Require(Cond::OtherCardsInHand(2)),
            Op::DiscardFromHand {
                count: 2,
                filter: Filter::Any,
            },
            search(Zone::Deck, Filter::Pokemon, 1, Dest::Hand),
            Op::ShuffleDeck,
        ]),
    );
    // Poké Pad
    add(
        m,
        "search_with_no_candidates_finishes",
        "Search your deck for a Pokémon that doesn't have a Rule Box, reveal it, and put it into your hand. Then, shuffle your deck. (Pokémon ex, Pokémon V, etc. have Rule Boxes.)",
        play(vec![
            search(Zone::Deck, Filter::PokemonNoRuleBox, 1, Dest::Hand),
            Op::ShuffleDeck,
        ]),
    );
    // Buddy-Buddy Poffin
    add(
        m,
        "poffin_respects_bench_space",
        "Search your deck for up to 2 Basic Pokémon with 70 HP or less and put them onto your Bench. Then, shuffle your deck.",
        play(vec![
            Op::Require(Cond::MyBenchSpace),
            search(Zone::Deck, Filter::BasicPokemonMaxHp(70), 2, Dest::Bench),
            Op::ShuffleDeck,
        ]),
    );
    // Night Stretcher
    add(
        m,
        "night_stretcher_requires_target",
        "Put a Pokémon or a Basic Energy card from your discard pile into your hand.",
        play(vec![
            Op::Require(Cond::InZone(Zone::Discard, Filter::PokemonOrBasicEnergy)),
            search(Zone::Discard, Filter::PokemonOrBasicEnergy, 1, Dest::Hand),
        ]),
    );
    // Lana's Aid
    add(
        m,
        "lanas_aid_takes_up_to_three_without_rule_box_or_basic_energy",
        "Put up to 3 in any combination of Pokémon that don't have a Rule Box and Basic Energy cards from your discard pile into your hand. (Pokémon ex, Pokémon V, etc. have Rule Boxes.)",
        play(vec![
            Op::Require(Cond::InZone(
                Zone::Discard,
                Filter::PokemonNoRuleBoxOrBasicEnergy,
            )),
            search(
                Zone::Discard,
                Filter::PokemonNoRuleBoxOrBasicEnergy,
                3,
                Dest::Hand,
            ),
        ]),
    );
    // Lillie's Determination
    add(
        m,
        "lillies_draws_eight_with_six_prizes",
        "Shuffle your hand into your deck. Then, draw 6 cards. If you have exactly 6 Prize cards remaining, draw 8 cards instead.",
        play(vec![
            Op::ShuffleHandIntoDeck(Who::Me),
            Op::DrawPrizeBonus {
                count: 6,
                prizes: 6,
                bonus: 8,
            },
        ]),
    );
    // Judge
    add(
        m,
        "judge_both_draw_four",
        "Each player shuffles their hand into their deck and draws 4 cards.",
        play(vec![
            Op::ShuffleHandIntoDeck(Who::Both),
            Op::Draw(Who::Both, 4),
        ]),
    );
    // Dawn
    add(
        m,
        "dawn_takes_one_of_each_stage",
        "Search your deck for a Basic Pokémon, a Stage 1 Pokémon, and a Stage 2 Pokémon, reveal them, and put them into your hand. Then, shuffle your deck.",
        play(vec![
            Op::SearchEach(&[Filter::BasicPokemon, Filter::Stage1, Filter::Stage2]),
            Op::ShuffleDeck,
        ]),
    );
    // Unfair Stamp
    add(
        m,
        "unfair_stamp_needs_ko_last_turn",
        "You can use this card only if any of your Pokémon were Knocked Out during your opponent's last turn. Each player shuffles their hand into their deck. Then, you draw 5 cards, and your opponent draws 2 cards.",
        play(vec![
            Op::Require(Cond::KoDuringOppLastTurn),
            Op::ShuffleHandIntoDeck(Who::Both),
            Op::Draw(Who::Me, 5),
            Op::Draw(Who::Opp, 2),
        ]),
    );
    // Glass Trumpet
    add(
        m,
        "glass_trumpet_attaches_to_up_to_two_benched_colorless",
        "You can use this card only if you have any Tera Pokémon in play. Choose up to 2 of your Benched Colorless Pokémon and attach a Basic Energy card from your discard pile to each of them.",
        play(vec![
            Op::Require(Cond::MyTeraInPlay),
            Op::Require(Cond::InZone(Zone::Discard, Filter::BasicEnergy)),
            Op::Require(Cond::HasTarget(Target::MyBenchOfType(
                EnergyType::Colorless,
            ))),
            Op::AttachToEach {
                targets: 2,
                min: 0,
                filter: Filter::BasicEnergy,
                target: Target::MyBenchOfType(EnergyType::Colorless),
                zone: Zone::Discard,
            },
        ]),
    );
    // Ciphermaniac's Codebreaking
    add(
        m,
        "ciphermaniac_puts_two_chosen_cards_on_top",
        "Search your deck for 2 cards, shuffle your deck, then put those cards on top of it in any order.",
        play(vec![
            Op::Search {
                zone: Zone::Deck,
                filter: Filter::Any,
                max: 2,
                dest: Dest::Held,
                distinct_types: false,
                up_to: false,
            },
            Op::ShuffleDeck,
            Op::HeldBackInOrder(Who::Me),
        ]),
    );
    // Wondrous Patch
    add(
        m,
        "wondrous_patch_attaches_psychic_energy_to_a_benched_psychic_pokemon",
        "Attach a Basic Psychic Energy card from your discard pile to 1 of your Benched Psychic Pokémon.",
        play(vec![
            Op::Require(Cond::InZone(
                Zone::Discard,
                Filter::BasicEnergyOfType(EnergyType::Psychic),
            )),
            Op::Require(Cond::HasTarget(Target::MyBenchOfType(EnergyType::Psychic))),
            Op::AttachFromDiscard {
                max: 1,
                min: 1,
                filter: Filter::BasicEnergyOfType(EnergyType::Psychic),
                target: Target::MyBenchOfType(EnergyType::Psychic),
            },
        ]),
    );
    // Secret Box: Tool and Item are separate searches; a second Tool cannot fill the Item slot.
    add(
        m,
        "secret_box_takes_one_card_of_each_kind",
        "You can use this card only if you discard 3 other cards from your hand. Search your deck for an Item card, a Pokémon Tool card, a Supporter card, and a Stadium card, reveal them, and put them into your hand. Then, shuffle your deck.",
        play(vec![
            Op::Require(Cond::OtherCardsInHand(3)),
            Op::DiscardFromHand {
                count: 3,
                filter: Filter::Any,
            },
            Op::SearchEach(&[
                Filter::Tool,
                Filter::Item,
                Filter::Supporter,
                Filter::Stadium,
            ]),
            Op::ShuffleDeck,
        ]),
    );
    // Boss's Orders
    add(
        m,
        "boss_orders_gusts_chosen_bench",
        "Switch in 1 of your opponent's Benched Pokémon to the Active Spot.",
        play(vec![Op::Require(Cond::OppHasBench), Op::Gust]),
    );
    // Switch
    add(
        m,
        "switch_swaps_and_clears_conditions",
        "Switch your Active Pokémon with 1 of your Benched Pokémon.",
        play(vec![
            Op::Require(Cond::MyHasBench),
            Op::SwitchMine(Target::MyBench),
        ]),
    );
    // Crushing Hammer
    add(
        m,
        "crushing_hammer_heads_and_tails",
        "Flip a coin. If heads, discard an Energy from 1 of your opponent's Pokémon.",
        play(vec![
            Op::FlipOrStop,
            Op::DiscardEnergyFrom(Target::OppAny, Filter::Energy),
        ]),
    );
    // Crispin
    add(
        m,
        "crispin_one_to_hand_one_attached",
        "Search your deck for up to 2 Basic Energy cards of different types, reveal them, and put 1 of them into your hand. Attach the other to 1 of your Pokémon. Then, shuffle your deck.",
        play(vec![
            Op::Search {
                zone: Zone::Deck,
                filter: Filter::BasicEnergy,
                max: 2,
                dest: Dest::Held,
                distinct_types: true,
                up_to: true,
            },
            Op::HeldOneToHand,
            Op::HeldAttachTo(Target::MyAny),
            Op::ShuffleDeck,
        ]),
    );
    // Rosa's Encouragement
    add(
        m,
        "rosa_needs_more_prizes",
        "You can use this card only if you have more Prize cards remaining than your opponent. Attach up to 2 Basic Energy cards from your discard pile to 1 of your Stage 2 Pokémon.",
        play(vec![
            Op::Require(Cond::MorePrizesThanOpp),
            Op::Require(Cond::MyStage2InPlay),
            Op::AttachFromDiscard {
                max: 2,
                min: 0,
                filter: Filter::BasicEnergy,
                target: Target::MyStage2,
            },
        ]),
    );
    // Tool Scrapper
    add(
        m,
        "discard_up_to_two_tools",
        "Choose up to 2 Pokémon Tools attached to Pokémon (yours or your opponent's) and discard them.",
        play(vec![
            Op::Require(Cond::ToolInPlay),
            Op::DiscardTools {
                max: 2,
                target: Target::Any,
            },
        ]),
    );
    // Enhanced Hammer
    add(
        m,
        "enhanced_hammer_and_megaton_blower",
        "Discard a Special Energy from 1 of your opponent's Pokémon.",
        play(vec![
            Op::Require(Cond::OppPokemonHasEnergyOf(Filter::SpecialEnergy)),
            Op::DiscardEnergyFrom(Target::OppAny, Filter::SpecialEnergy),
        ]),
    );
    // Megaton Blower
    add(
        m,
        "enhanced_hammer_and_megaton_blower",
        "Discard all Pokémon Tools and Special Energy from all of your opponent's Pokémon, and discard a Stadium in play.",
        play(vec![
            Op::Require(Cond::OppToolSpecialOrStadium),
            Op::DiscardAttached {
                target: Target::OppAny,
                filter: Filter::ToolOrSpecialEnergy,
            },
            Op::DiscardStadium,
        ]),
    );
    // Eri
    add(
        m,
        "eri_discards_up_to_two_items",
        "Your opponent reveals their hand, and you discard up to 2 Item cards you find there.",
        play(vec![
            Op::RevealHand(Who::Opp),
            Op::FromOppHand {
                max: 2,
                min: 0,
                filter: Filter::Item,
                dest: Dest::Discard,
            },
        ]),
    );
    // Xerosic's Machinations
    add(
        m,
        "xerosic_discards_down_to_three",
        "Your opponent discards cards from their hand until they have 3 cards in their hand.",
        play(vec![Op::OppDiscardsDownTo(3)]),
    );
    // Energy Swatter
    add(
        m,
        "energy_swatter_puts_an_energy_under_their_deck",
        "Your opponent reveals their hand, and you choose an Energy card you find there and put it on the bottom of their deck.",
        play(vec![
            Op::RevealHand(Who::Opp),
            Op::FromOppHand {
                max: 1,
                min: 1,
                filter: Filter::Energy,
                dest: Dest::DeckBottom,
            },
        ]),
    );
    // Emma
    add(
        m,
        "emma_draws_per_pokemon_in_their_hand",
        "Your opponent reveals their hand, and you draw a card for each Pokémon you find there.",
        play(vec![
            Op::RevealHand(Who::Opp),
            Op::DrawPer(Count::InZone(Who::Opp, Zone::Hand, Filter::Pokemon)),
        ]),
    );
    // Hand Trimmer
    add(
        m,
        "hand_trimmer_both_discard_to_five",
        "Each player discards cards from their hand until they have 5 cards in their hand. Your opponent discards first. (If a player has 5 or fewer cards in their hand, they do not discard.)",
        play(vec![Op::OppDiscardsDownTo(5), Op::DiscardDownTo(5)]),
    );
    // Special Red Card
    add(
        m,
        "special_red_card_sends_the_opponents_hand_under_their_deck",
        "You can use this card only if your opponent has 3 or fewer Prize cards remaining. Your opponent shuffles their hand and puts it on the bottom of their deck. If they put any cards on the bottom of their deck in this way, they draw 3 cards.",
        play(vec![
            Op::Require(Cond::OppPrizesAtMost(3)),
            Op::HandToDeckBottom(Who::Opp),
            Op::Draw(Who::Opp, 3),
        ]),
    );
    // Acerola's Mischief
    add(
        m,
        "acerola_mischief_shields_from_ex",
        "You can use this card only if your opponent has 2 or fewer Prize cards remaining. Choose 1 of your Pokémon in play. During your opponent's next turn, prevent all damage from and effects of attacks done to that Pokémon by your opponent's Pokémon ex.",
        play(vec![
            Op::Require(Cond::OppPrizesAtMost(2)),
            Op::MarkChosen {
                target: Target::MyAny,
                kind: MarkerKind::SafeFromEx,
                when: When::OppNext,
            },
        ]),
    );
    // N's PP Up
    add(
        m,
        "ns_pp_up_attaches_to_a_benched_ns_pokemon",
        "Attach a Basic Energy card from your discard pile to 1 of your Benched N's Pokémon.",
        play(vec![
            Op::Require(Cond::InZone(Zone::Discard, Filter::BasicEnergy)),
            Op::Require(Cond::HasTarget(Target::MyBenchNamed("N's "))),
            Op::AttachFromDiscard {
                max: 1,
                min: 1,
                filter: Filter::BasicEnergy,
                target: Target::MyBenchNamed("N's "),
            },
        ]),
    );
    // Blowtorch
    add(
        m,
        "blowtorch_discards_a_tool_a_special_energy_or_the_stadium",
        "You can use this card only if you discard a Basic Fire Energy card from your hand. Discard a Pokémon Tool or Special Energy card from 1 of your opponent's Pokémon, or discard a Stadium in play.",
        play(vec![
            Op::Require(Cond::InZone(
                Zone::Hand,
                Filter::BasicEnergyOfType(EnergyType::Fire),
            )),
            Op::Require(Cond::OppToolSpecialOrStadium),
            Op::DiscardFromHand {
                count: 1,
                filter: Filter::BasicEnergyOfType(EnergyType::Fire),
            },
            Op::DiscardToolSpecialOrStadium,
        ]),
    );
    // Transformation Tome
    add(
        m,
        "transformation_tome_swaps_a_basic_from_the_discard",
        "You must play 2 Transformation Tome cards at once. (This effect works one time for 2 cards.) Choose a Basic Pokémon in your discard pile and switch it with 1 of your Basic Pokémon in play. Any attached cards, damage counters, Special Conditions, turns in play, and any other effects remain on the new Pokémon.",
        play(vec![
            Op::Require(Cond::CopiesInHand(2)),
            Op::Require(Cond::InZone(Zone::Discard, Filter::BasicPokemon)),
            Op::Require(Cond::HasTarget(Target::MyBasic)),
            Op::DiscardOtherCopy,
            Op::SwapWithDiscard(Filter::BasicPokemon),
        ]),
    );
    // Precious Trolley
    add(
        m,
        "trolley_recycler_sacred_ash_and_enriching_energy",
        "Search your deck for any number of Basic Pokémon and put them onto your Bench. Then, shuffle your deck.",
        play(vec![
            Op::Require(Cond::MyBenchSpace),
            search(Zone::Deck, Filter::BasicPokemon, 8, Dest::Bench),
            Op::ShuffleDeck,
        ]),
    );
    // Energy Recycler
    add(
        m,
        "trolley_recycler_sacred_ash_and_enriching_energy",
        "Shuffle up to 5 Basic Energy cards from your discard pile into your deck.",
        play(vec![
            Op::Require(Cond::InZone(Zone::Discard, Filter::BasicEnergy)),
            search(Zone::Discard, Filter::BasicEnergy, 5, Dest::Held),
            Op::HeldIntoDeck,
            Op::ShuffleDeck,
        ]),
    );
    // Sacred Ash
    add(
        m,
        "trolley_recycler_sacred_ash_and_enriching_energy",
        "Shuffle up to 5 Pokémon from your discard pile into your deck.",
        play(vec![
            Op::Require(Cond::InZone(Zone::Discard, Filter::Pokemon)),
            search(Zone::Discard, Filter::Pokemon, 5, Dest::Held),
            Op::HeldIntoDeck,
            Op::ShuffleDeck,
        ]),
    );
    // Cyrano
    add(
        m,
        "cyrano_finds_up_to_three_pokemon_ex",
        "Search your deck for up to 3 Pokémon ex, reveal them, and put them into your hand. Then, shuffle your deck.",
        play(vec![
            search(Zone::Deck, Filter::PokemonEx, 3, Dest::Hand),
            Op::ShuffleDeck,
        ]),
    );
    // Energy Switch
    add(
        m,
        "energy_switch_moves_a_basic_energy",
        "Move a Basic Energy from 1 of your Pokémon to another of your Pokémon.",
        play(vec![
            Op::Require(Cond::MyHasBench),
            Op::Require(Cond::MyPokemonHasEnergy(Filter::BasicEnergy)),
            Op::MoveEnergy {
                from: Target::MyAny,
                to: Target::MyAny,
                filter: Filter::BasicEnergy,
            },
        ]),
    );
    // Black Belt's Training (the hook is `damage::deal_attack_damage`)
    add(
        m,
        "black_belts_training_adds_forty_to_an_active_ex_this_turn",
        "During this turn, attacks used by your Pokémon do 40 more damage to your opponent's Active Pokémon ex (before applying Weakness and Resistance).",
        play(vec![Op::ExAttackBonus(40)]),
    );
    // Gladion's Final Battle (the hook is `passive::attack_bonus`)
    add(
        m,
        "gladion_final_battle_boosts_non_rule_box",
        "You can use this card only when it is the last card in your hand. During this turn, attacks used by your Pokémon that don't have a Rule Box do 80 more damage to your opponent's Active Pokémon (before applying Weakness and Resistance). (Pokémon ex, Pokémon V, etc. have Rule Boxes.)",
        play(vec![
            Op::Require(Cond::CountAtMost(Count::Hand(Who::Me), 1)),
            Op::TurnAttackBonus(Filter::PokemonNoRuleBox, 80),
        ]),
    );
    // Briar
    add(
        m,
        "briar_takes_one_more_prize_with_tera",
        "You can use this card only if your opponent has exactly 2 Prize cards remaining. During this turn, if your opponent's Active Pokémon is Knocked Out by damage from an attack used by your Tera Pokémon, take 1 more Prize card.",
        play(vec![
            Op::Require(Cond::CountAtLeast(Count::PrizesLeft(Who::Opp), 2)),
            Op::Require(Cond::CountAtMost(Count::PrizesLeft(Who::Opp), 2)),
            Op::TeraExtraPrize,
        ]),
    );
    // Premium Power Pro (the hook is `passive::attack_bonus`)
    add(
        m,
        "premium_power_pro_boosts_fighting",
        "During this turn, attacks used by your Fighting Pokémon do 30 more damage to your opponent's Active Pokémon (before applying Weakness and Resistance).",
        play(vec![Op::TurnAttackBonus(
            Filter::PokemonOfType(EnergyType::Fighting),
            30,
        )]),
    );
    // Kieran
    add(
        m,
        "kieran_chooses_switch_or_ex_bonus",
        "Choose 1: • Switch your Active Pokémon with 1 of your Benched Pokémon. • During this turn, attacks used by your Pokémon do 30 more damage to your opponent's Active Pokémon ex and Active Pokémon V (before applying Weakness and Resistance).",
        play(vec![
            Op::ChooseMode(2),
            Op::SwitchMine(Target::MyBench),
            Op::ExAttackBonus(30),
        ]),
    );
    // Brock's Scouting
    add(
        m,
        "brocks_scouting_two_basics_or_one_evolution",
        "Search your deck for up to 2 Basic Pokémon or 1 Evolution Pokémon, reveal them, and put them into your hand. Then, shuffle your deck.",
        play(vec![
            Op::ChooseMode(2),
            search(Zone::Deck, Filter::BasicPokemon, 2, Dest::Hand),
            search(Zone::Deck, Filter::Evolution, 1, Dest::Hand),
            Op::ShuffleDeck,
        ]),
    );
    // Team Rocket's Petrel
    add(
        m,
        "petrel_and_hilda_search",
        "Search your deck for a Trainer card, reveal it, and put it into your hand. Then, shuffle your deck.",
        play(vec![
            search(Zone::Deck, Filter::Trainer, 1, Dest::Hand),
            Op::ShuffleDeck,
        ]),
    );
    // Hilda
    add(
        m,
        "petrel_and_hilda_search",
        "Search your deck for an Evolution Pokémon and an Energy card, reveal them, and put them into your hand. Then, shuffle your deck.",
        play(vec![
            Op::SearchEach(&[Filter::Evolution, Filter::Energy]),
            Op::ShuffleDeck,
        ]),
    );
    // Pokégear 3.0
    add(
        m,
        "pokegear_finds_a_supporter_in_the_top_seven",
        "Look at the top 7 cards of your deck. You may reveal a Supporter card you find there and put it into your hand. Shuffle the other cards back into your deck.",
        play(vec![
            Op::Require(Cond::DeckNotEmpty),
            Op::LookTop(7),
            Op::HeldSearch {
                filter: Filter::Supporter,
                max: 1,
                dest: Dest::Hand,
            },
            Op::HeldIntoDeck,
            Op::ShuffleDeck,
        ]),
    );
    // Jumbo Ice Cream
    add(
        m,
        "active_heal_items",
        "Heal 80 damage from your Active Pokémon that has 3 or more Energy attached.",
        play(vec![
            Op::Require(Cond::ActiveEnergyAtLeast(3)),
            Op::Require(Cond::HasHealTarget(Target::MyActive, false)),
            Op::Heal {
                amount: 80,
                target: Target::MyActive,
            },
        ]),
    );
    // Tasty Rice Ball
    add(
        m,
        "active_heal_items",
        "Heal 30 damage from your Active Pokémon. For each Tasty Rice Ball card (not including this card) in your discard pile, heal 30 more damage.",
        play(vec![Op::HealPer {
            amount: 30,
            per: 30,
            count: Count::OtherCopiesInDiscard,
        }]),
    );
    // Pokémon Center Lady
    add(
        m,
        "pokemon_center_lady_heals_and_recovers",
        "Heal 60 damage from 1 of your Pokémon, and it recovers from all Special Conditions.",
        play(vec![
            Op::Require(Cond::HasHealTarget(Target::MyAny, true)),
            Op::HealChosen {
                amount: 60,
                target: Target::MyAny,
                recover: true,
                energy_to_hand: false,
            },
        ]),
    );
    // Bianca's Devotion
    add(
        m,
        "bianca_devotion_heals_low_hp_only",
        "Heal all damage from 1 of your Pokémon that has 30 HP or less remaining.",
        play(vec![
            Op::Require(Cond::HasHealTarget(Target::MyHpAtMost(30), false)),
            Op::HealChosen {
                amount: u16::MAX,
                target: Target::MyHpAtMost(30),
                recover: false,
                energy_to_hand: false,
            },
        ]),
    );
    // Wally's Compassion
    add(
        m,
        "wally_compassion_heals_mega_and_returns_energy",
        "Heal all damage from 1 of your Mega Evolution Pokémon ex. If you healed any damage in this way, put all Energy attached to that Pokémon into your hand.",
        play(vec![
            Op::Require(Cond::HasHealTarget(Target::MyMegaEx, false)),
            Op::HealChosen {
                amount: u16::MAX,
                target: Target::MyMegaEx,
                recover: false,
                energy_to_hand: true,
            },
        ]),
    );
    // Antique Cover, Root, Plume, Jaw, Armor, Skull, Sail Fossil
    add(
        m,
        "fossil_plays_to_the_bench_as_a_basic",
        "Play this card as if it were a 60-HP Basic Colorless Pokémon. This card can't be affected by any Special Conditions and can't retreat. At any time during your turn, you may discard this card from play.",
        passive_rule(Passive::PlayAsBasic(60), vec![]),
    );
    // Rare Candy
    add(
        m,
        "rare_candy_skips_the_stage_1",
        "Choose 1 of your Basic Pokémon in play. If you have a Stage 2 card in your hand that evolves from that Pokémon, put that card onto the Basic Pokémon to evolve it, skipping the Stage 1. You can't use this card during your first turn or on a Basic Pokémon that was put into play this turn.",
        play(vec![Op::Require(Cond::RareCandyTarget), Op::RareCandy]),
    );
    add(
        m,
        "grass_searches_take_grass_pokemon_energy_and_stadiums",
        "Look at the top 7 cards of your deck. You may reveal up to 2 in any combination of Grass Pokémon and Basic Grass Energy cards you find there and put them into your hand. Shuffle the other cards back into your deck.",
        play(vec![
            Op::Require(Cond::DeckNotEmpty),
            Op::LookTop(7),
            Op::HeldSearch {
                filter: Filter::AnyOf(&[
                    Filter::PokemonOfType(Grass),
                    Filter::BasicEnergyOfType(Grass),
                ]),
                max: 2,
                dest: Dest::Hand,
            },
            Op::HeldIntoDeck,
            Op::ShuffleDeck,
        ]),
    );
    add(
        m,
        "dangerous_laser_burns_and_confuses",
        "Your opponent's Active Pokémon is now Burned and Confused.",
        play(vec![
            Op::Inflict(Special::Burned, Target::OppActive),
            Op::Inflict(Special::Confused, Target::OppActive),
        ]),
    );
    // Gwynn PBL 78
    add(
        m,
        "gwynn_discards_pokemon_without_a_rule_box_to_draw",
        "Discard up to 2 Pokémon that don't have a Rule Box from your hand, and draw 3 cards for each card you discarded in this way. (Pokémon ex, Pokémon V, etc. have Rule Boxes.)",
        play(vec![
            Op::Require(Cond::InZone(Zone::Hand, Filter::PokemonNoRuleBox)),
            Op::DiscardUpTo {
                max: 2,
                min: 0,
                filter: Filter::PokemonNoRuleBox,
            },
            Op::DrawTimes(3),
        ]),
    );
    // Explorer's Guidance TEF 147: the two cards go to the hand privately, the rest is discarded
    add(
        m,
        "explorers_guidance_keeps_two_and_discards_the_rest",
        "Look at the top 6 cards of your deck and put 2 of them into your hand. Discard the other cards.",
        play(vec![
            Op::Require(Cond::DeckNotEmpty),
            Op::LookTop(6),
            Op::HeldOneToHand,
            Op::HeldOneToHand,
            Op::HeldToDiscard,
        ]),
    );
    // Honchkrow deck: Trainers
    add(
        m,
        "ariana_draws_to_five_or_eight",
        "Draw cards until you have 5 cards in your hand. If all of your Pokémon in play are Team Rocket's Pokémon, draw cards until you have 8 cards in your hand instead.",
        play(vec![
            Op::DrawUntil {
                hand: 5,
                may: false,
            },
            Op::StopUnless(Cond::AllInPlay(Filter::NamePrefix(TR))),
            Op::DrawUntil {
                hand: 8,
                may: false,
            },
        ]),
    );
    add(
        m,
        "archer_needs_a_team_rockets_knock_out",
        "You can use this card only if any of your Team Rocket's Pokémon were Knocked Out during your opponent's last turn. Each player shuffles their hand into their deck. Then, you draw 5 cards, and your opponent draws 3 cards.",
        play(vec![
            Op::Require(Cond::KoNamedLastTurn(TR)),
            Op::ShuffleHandIntoDeck(Who::Both),
            Op::Draw(Who::Me, 5),
            Op::Draw(Who::Opp, 3),
        ]),
    );
    add(
        m,
        "giovanni_switches_rockets_then_gusts",
        "Switch your Active Team Rocket's Pokémon with 1 of your Benched Team Rocket's Pokémon. If you do, switch in 1 of your opponent's Benched Pokémon to the Active Spot.",
        play(vec![
            Op::Require(Cond::ActiveIs(Filter::NamePrefix(TR))),
            Op::Require(Cond::HasTarget(Target::MyBenchNamed(TR))),
            Op::SwitchMine(Target::MyBenchNamed(TR)),
            Op::Gust,
        ]),
    );
    add(
        m,
        "proton_may_be_played_on_the_first_turn",
        "If you go first, you may use this card during your first turn. Search your deck for up to 3 Basic Team Rocket's Pokémon, reveal them, and put them into your hand. Then, shuffle your deck.",
        play(vec![
            Op::FirstTurnSupporter,
            search(
                Zone::Deck,
                Filter::AllOf(&[Filter::BasicPokemon, Filter::NamePrefix(TR)]),
                3,
                Dest::Hand,
            ),
            Op::ShuffleDeck,
        ]),
    );
    add(
        m,
        "rocket_and_supporter_searches",
        "Search your deck for a Supporter card that has \"Team Rocket\" in its name, reveal it, and put it into your hand. Then, shuffle your deck.",
        play(vec![
            search(Zone::Deck, TR_SUPPORTER, 1, Dest::Hand),
            Op::ShuffleDeck,
        ]),
    );
    add(
        m,
        "rocket_and_supporter_searches",
        "Search your deck for up to 3 in any combination of Supporter and Stadium cards, reveal them, and put them into your hand. Then, shuffle your deck.",
        play(vec![
            search(
                Zone::Deck,
                Filter::AnyOf(&[Filter::Supporter, Filter::Stadium]),
                3,
                Dest::Hand,
            ),
            Op::ShuffleDeck,
        ]),
    );
    add(
        m,
        "rocket_and_supporter_searches",
        "Look at the top 4 cards of your deck. You may reveal any number of Supporter cards you find there and put them into your hand. Shuffle the other cards back into your deck.",
        play(vec![
            Op::Require(Cond::DeckNotEmpty),
            Op::LookTop(4),
            Op::HeldSearch {
                filter: Filter::Supporter,
                max: 4,
                dest: Dest::Hand,
            },
            Op::HeldIntoDeck,
            Op::ShuffleDeck,
        ]),
    );
    add(
        m,
        "rocket_and_supporter_searches",
        "Put up to 2 Supporter cards from your discard pile into your hand.",
        play(vec![
            Op::Require(Cond::InZone(Zone::Discard, Filter::Supporter)),
            search(Zone::Discard, Filter::Supporter, 2, Dest::Hand),
        ]),
    );
    // Adventure Lantern
    add(
        m,
        "adventure_lantern_finds_fire_and_lightning",
        "Search your deck for a Basic Fire Energy card and a Basic Lightning Energy card, reveal them, and put them into your hand. Then, shuffle your deck.",
        play(vec![
            Op::SearchEach(&[
                Filter::BasicEnergyOfType(EnergyType::Fire),
                Filter::BasicEnergyOfType(EnergyType::Lightning),
            ]),
            Op::ShuffleDeck,
        ]),
    );
    // Fighting Gong
    add(
        m,
        "fighting_gong_finds_energy_or_basic",
        "Search your deck for a Basic Fighting Energy card or a Basic Fighting Pokémon, reveal it, and put it into your hand. Then, shuffle your deck.",
        play(vec![
            search(
                Zone::Deck,
                Filter::AnyOf(&[
                    Filter::BasicEnergyOfType(EnergyType::Fighting),
                    Filter::BasicPokemonOfType(EnergyType::Fighting),
                ]),
                1,
                Dest::Hand,
            ),
            Op::ShuffleDeck,
        ]),
    );
    // Colress's Tenacity
    add(
        m,
        "colress_tenacity_finds_stadium_and_energy",
        "Search your deck for a Stadium card and an Energy card, reveal them, and put them into your hand. Then, shuffle your deck.",
        play(vec![
            Op::SearchEach(&[Filter::Stadium, Filter::Energy]),
            Op::ShuffleDeck,
        ]),
    );
    // Ethan's Adventure
    add(
        m,
        "ethans_adventure_finds_three",
        "Search your deck for up to 3 in any combination of Ethan's Pokémon and Basic Fire Energy cards, reveal them, and put them into your hand. Then, shuffle your deck.",
        play(vec![
            search(
                Zone::Deck,
                Filter::AnyOf(&[
                    Filter::AllOf(&[Filter::Pokemon, Filter::NamePrefix("Ethan's ")]),
                    Filter::BasicEnergyOfType(EnergyType::Fire),
                ]),
                3,
                Dest::Hand,
            ),
            Op::ShuffleDeck,
        ]),
    );
    // Energy Search
    add(
        m,
        "energy_search_finds_basic_energy",
        "Search your deck for a Basic Energy card, reveal it, and put it into your hand. Then, shuffle your deck.",
        play(vec![
            search(Zone::Deck, Filter::BasicEnergy, 1, Dest::Hand),
            Op::ShuffleDeck,
        ]),
    );
    // Energy Retrieval
    add(
        m,
        "energy_retrieval_takes_two_from_discard",
        "Put up to 2 Basic Energy cards from your discard pile into your hand.",
        play(vec![
            Op::Require(Cond::InZone(Zone::Discard, Filter::BasicEnergy)),
            search(Zone::Discard, Filter::BasicEnergy, 2, Dest::Hand),
        ]),
    );
    // Prime Catcher
    add(
        m,
        "prime_catcher_gusts_then_switches",
        "Switch in 1 of your opponent's Benched Pokémon to the Active Spot. If you do, switch your Active Pokémon with 1 of your Benched Pokémon.",
        play(vec![
            Op::Require(Cond::OppHasBench),
            Op::Gust,
            Op::StopUnless(Cond::MyHasBench),
            Op::SwitchMine(Target::MyBench),
        ]),
    );
    // Pokémon Catcher
    add(
        m,
        "pokemon_catcher_gusts_on_heads",
        "Flip a coin. If heads, switch in 1 of your opponent's Benched Pokémon to the Active Spot.",
        play(vec![
            Op::Require(Cond::OppHasBench),
            Op::FlipOrStop,
            Op::Gust,
        ]),
    );
    // Surfer
    add(
        m,
        "surfer_switches_then_draws_to_five",
        "Switch your Active Pokémon with 1 of your Benched Pokémon. If you do, draw cards until you have 5 cards in your hand.",
        play(vec![
            Op::Require(Cond::MyHasBench),
            Op::SwitchMine(Target::MyBench),
            Op::DrawUntil {
                hand: 5,
                may: false,
            },
        ]),
    );
    // Dusk Ball
    add(
        m,
        "dusk_ball_finds_pokemon_at_the_bottom",
        "Look at the bottom 7 cards of your deck. You may reveal a Pokémon you find there and put it into your hand. Shuffle the other cards back into your deck.",
        play(vec![
            Op::Require(Cond::DeckNotEmpty),
            Op::LookBottom(7),
            Op::HeldSearch {
                filter: Filter::Pokemon,
                max: 1,
                dest: Dest::Hand,
            },
            Op::HeldIntoDeck,
            Op::ShuffleDeck,
        ]),
    );
    // Hassel
    add(
        m,
        "hassel_takes_three_of_top_eight",
        "You can use this card only if any of your Pokémon were Knocked Out during your opponent's last turn. Look at the top 8 cards of your deck and put up to 3 of them into your hand. Shuffle the other cards back into your deck.",
        play(vec![
            Op::Require(Cond::KoDuringOppLastTurn),
            Op::Require(Cond::DeckNotEmpty),
            Op::LookTop(8),
            Op::HeldSearch {
                filter: Filter::Any,
                max: 3,
                dest: Dest::Hand,
            },
            Op::HeldIntoDeck,
            Op::ShuffleDeck,
        ]),
    );
    // Janine's Secret Art
    add(
        m,
        "janine_secret_art_attaches_to_two_darkness",
        "Choose up to 2 of your Darkness Pokémon. For each of those Pokémon, search your deck for a Basic Darkness Energy card and attach it to that Pokémon. Then, shuffle your deck. If you attached Energy to your Active Pokémon in this way, it is now Poisoned.",
        play(vec![
            Op::Require(Cond::HasTarget(Target::MyAnyOfType(EnergyType::Darkness))),
            Op::AttachToEach {
                targets: 2,
                min: 0,
                filter: Filter::BasicEnergyOfType(EnergyType::Darkness),
                target: Target::MyAnyOfType(EnergyType::Darkness),
                zone: Zone::Deck,
            },
            Op::ShuffleDeck,
            Op::StopUnless(Cond::AttachedToActive),
            Op::Inflict(Special::Poisoned, Target::MyActive),
        ]),
    );
    // Strange Timepiece
    add(
        m,
        "strange_timepiece_devolves_psychic",
        "Devolve 1 of your evolved Psychic Pokémon by putting any number of Evolution cards on it into your hand. (That Pokémon can't evolve this turn.)",
        play(vec![
            Op::Require(Cond::HasEvolved(Filter::PokemonOfType(EnergyType::Psychic))),
            Op::Devolve(Filter::PokemonOfType(EnergyType::Psychic)),
        ]),
    );
    // Naveen: it must draw at least 1 card, so a hand of more than 4 is discarded down to 4 first.
    add(
        m,
        "naveen_discards_then_draws_to_five",
        "Draw cards until you have 5 cards in your hand. Before drawing cards, you may discard any number of cards from your hand. (If you can't draw any cards in this way, you can't use this card.)",
        play(vec![
            Op::Require(Cond::DeckNotEmpty),
            Op::DiscardDownTo(4),
            Op::DiscardUpTo {
                max: u8::MAX,
                min: 0,
                filter: Filter::Any,
            },
            Op::DrawUntil {
                hand: 5,
                may: false,
            },
        ]),
    );
    // Mega Signal
    add(
        m,
        "mega_signal_finds_a_mega_evolution_ex",
        "Search your deck for a Mega Evolution Pokémon ex, reveal it, and put it into your hand. Then, shuffle your deck.",
        play(vec![
            search(
                Zone::Deck,
                Filter::AllOf(&[Filter::HasSubtype("MEGA"), Filter::PokemonEx]),
                1,
                Dest::Hand,
            ),
            Op::ShuffleDeck,
        ]),
    );
    // Carmine
    add(
        m,
        "carmine_discards_the_hand_and_draws_five_also_on_turn_one",
        "If you go first, you may use this card during your first turn. Discard your hand and draw 5 cards.",
        play(vec![
            Op::FirstTurnSupporter,
            Op::DiscardHand,
            Op::Draw(Who::Me, 5),
        ]),
    );
    // Super Potion
    add(
        m,
        "super_potion_heals_sixty_then_discards_an_energy",
        "Heal 60 damage from 1 of your Pokémon. If you healed any damage in this way, discard an Energy from that Pokémon.",
        play(vec![
            Op::Require(Cond::HasHealTarget(Target::MyAny, false)),
            Op::HealChosen {
                amount: 60,
                target: Target::MyAny,
                recover: false,
                energy_to_hand: false,
            },
            Op::DiscardEnergyFromHealed,
        ]),
    );
    // Cheren, Urbain
    add(
        m,
        "cheren_and_urbain_draw_three_cards",
        "Draw 3 cards.",
        play(vec![Op::Draw(Who::Me, 3)]),
    );
    // Larry's Skill
    add(
        m,
        "larrys_skill_discards_the_hand_then_finds_three_kinds",
        "Discard your hand and search your deck for a Pokémon, a Supporter card, and a Basic Energy card, reveal them, and put them into your hand. Then, shuffle your deck.",
        play(vec![
            Op::DiscardHand,
            Op::SearchEach(&[Filter::Pokemon, Filter::Supporter, Filter::BasicEnergy]),
            Op::ShuffleDeck,
        ]),
    );
    // Lumiose Galette
    add(
        m,
        "lumiose_galette_heals_twenty_and_removes_one_condition",
        "Heal 20 damage and remove a Special Condition from your Active Pokémon.",
        play(vec![
            Op::Require(Cond::HasHealTarget(Target::MyActive, true)),
            Op::Heal {
                amount: 20,
                target: Target::MyActive,
            },
            Op::RecoverOne,
        ]),
    );
    // Fennel
    add(
        m,
        "fennel_heals_forty_from_each_of_your_pokemon",
        "Heal 40 damage from each of your Pokémon.",
        play(vec![
            Op::Require(Cond::MyPokemonHasDamage),
            Op::HealEach {
                amount: 40,
                target: Target::MyAny,
            },
        ]),
    );
    // Boxed Order
    add(
        m,
        "boxed_order_finds_two_items_and_ends_the_turn",
        "Search your deck for up to 2 Item cards, reveal them, and put them into your hand. Then, shuffle your deck. Your turn ends.",
        play(vec![
            search(Zone::Deck, Filter::Item, 2, Dest::Hand),
            Op::ShuffleDeck,
            Op::EndTurn,
        ]),
    );
    // Scoop Up Cyclone
    add(
        m,
        "scoop_up_cyclone_returns_a_pokemon_and_everything_attached",
        "Put 1 of your Pokémon and all attached cards into your hand.",
        play(vec![Op::ScoopUpChosen]),
    );
    // Call Bell
    add(
        m,
        "call_bell_only_on_the_first_turn_of_the_second_player",
        "You can use this card only if you go second, and only during your first turn. Search your deck for a Supporter card, reveal it, and put it into your hand. Then, shuffle your deck.",
        play(vec![
            Op::Require(Cond::WentSecond),
            Op::Require(Cond::MyFirstTurn),
            search(Zone::Deck, Filter::Supporter, 1, Dest::Hand),
            Op::ShuffleDeck,
        ]),
    );
    // Max Rod
    add(
        m,
        "max_rod_takes_up_to_five_pokemon_and_basic_energy",
        "Put up to 5 in any combination of Pokémon and Basic Energy cards from your discard pile into your hand.",
        play(vec![
            Op::Require(Cond::InZone(Zone::Discard, Filter::PokemonOrBasicEnergy)),
            search(Zone::Discard, Filter::PokemonOrBasicEnergy, 5, Dest::Hand),
        ]),
    );
    // Canari
    add(
        m,
        "canari_discards_a_card_then_finds_four_lightning_pokemon",
        "You can use this card only if you discard another card from your hand. Search your deck for up to 4 Lightning Pokémon, reveal them, and put them into your hand. Then, shuffle your deck.",
        play(vec![
            Op::Require(Cond::OtherCardsInHand(1)),
            Op::DiscardFromHand {
                count: 1,
                filter: Filter::Any,
            },
            search(
                Zone::Deck,
                Filter::PokemonOfType(EnergyType::Lightning),
                4,
                Dest::Hand,
            ),
            Op::ShuffleDeck,
        ]),
    );
    // Lacey
    add(
        m,
        "lacey_draws_four_or_eight_by_the_opponents_prizes",
        "Shuffle your hand into your deck. Then, draw 4 cards. If your opponent has 3 or fewer Prize cards remaining, draw 8 cards instead.",
        play(vec![
            Op::ShuffleHandIntoDeck(Who::Me),
            Op::Draw(Who::Me, 4),
            // The other 4 of the 8.
            Op::StopUnless(Cond::OppPrizesAtMost(3)),
            Op::Draw(Who::Me, 4),
        ]),
    );
    // Hop's Bag
    add(
        m,
        "hops_bag_benches_up_to_two_basic_hops_pokemon",
        "Search your deck for up to 2 Basic Hop's Pokémon and put them onto your Bench. Then, shuffle your deck.",
        play(vec![
            Op::Require(Cond::MyBenchSpace),
            search(
                Zone::Deck,
                Filter::AllOf(&[Filter::BasicPokemon, Filter::NamePrefix("Hop's ")]),
                2,
                Dest::Bench,
            ),
            Op::ShuffleDeck,
        ]),
    );
    // Waitress
    add(
        m,
        "waitress_attaches_a_basic_energy_from_the_top_six_privately",
        "Look at the top 6 cards of your deck and attach a Basic Energy card you find there to 1 of your Pokémon. Shuffle the other cards back into your deck.",
        play(vec![
            Op::Require(Cond::DeckNotEmpty),
            Op::LookTop(6),
            Op::HeldAttachAny {
                filter: Filter::BasicEnergy,
                target: Target::MyAny,
                max: 1,
            },
            Op::HeldIntoDeck,
            Op::ShuffleDeck,
        ]),
    );
    // Drayton
    add(
        m,
        "drayton_takes_a_pokemon_and_a_trainer_from_the_top_seven",
        "Look at the top 7 cards of your deck. You may reveal a Pokémon and a Trainer card you find there and put them into your hand. Shuffle the other cards back into your deck.",
        play(vec![
            Op::Require(Cond::DeckNotEmpty),
            Op::LookTop(7),
            Op::HeldSearch {
                filter: Filter::Pokemon,
                max: 1,
                dest: Dest::Hand,
            },
            Op::HeldSearch {
                filter: Filter::Trainer,
                max: 1,
                dest: Dest::Hand,
            },
            Op::HeldIntoDeck,
            Op::ShuffleDeck,
        ]),
    );
    // Lucian
    add(
        m,
        "lucian_sends_hands_under_the_decks_then_flips_to_draw",
        "Each player shuffles their hand and puts it on the bottom of their deck. If either player put any cards on the bottom of their deck in this way, each player flips a coin. If heads, that player draws 6 cards. If tails, they draw 3 cards.",
        play(vec![Op::HandsBottomThenCoinDraw]),
    );
    // Lt. Surge's Bargain
    add(
        m,
        "lt_surges_bargain_asks_the_opponent_about_prizes",
        "Ask your opponent if each player may take a Prize card. If yes, each player takes a Prize card. If no, you draw 4 cards.",
        play(vec![Op::AskOppPrizes]),
    );
    // Tyme
    add(
        m,
        "tyme_lets_the_opponent_guess_the_named_pokemons_hp",
        "Tell your opponent the name of a Pokémon in your hand and put that Pokémon face down in front of you. Your opponent guesses that Pokémon's HP, and then you reveal it. If your opponent guessed right, they draw 4 cards. If they guessed wrong, you draw 4 cards. Then, return the Pokémon to your hand.",
        play(vec![
            Op::Require(Cond::InZone(Zone::Hand, Filter::Pokemon)),
            Op::TymeGuess,
        ]),
    );
    // Perrin
    add(
        m,
        "perrin_trades_revealed_pokemon_for_as_many_from_the_deck",
        "Reveal up to 2 Pokémon in your hand and put them into your deck. If you do, search your deck for up to that many Pokémon, reveal them, and put them into your hand. Then, shuffle your deck.",
        play(vec![
            Op::Require(Cond::InZone(Zone::Hand, Filter::Pokemon)),
            Op::HandIntoDeckUpTo {
                max: 2,
                filter: Filter::Pokemon,
            },
            Op::SearchTimes {
                zone: Zone::Deck,
                filter: Filter::Pokemon,
                dest: Dest::Hand,
            },
            Op::ShuffleDeck,
        ]),
    );
    // Redeemable Ticket
    add(
        m,
        "redeemable_ticket_swaps_the_prizes_for_the_top_of_the_deck",
        "Count your Prize cards, shuffle them, and put them on the bottom of your deck. Then, take that many cards from the top of your deck and put them face down as your Prize cards.",
        play(vec![
            Op::Require(Cond::CountAtLeast(Count::PrizesLeft(Who::Me), 1)),
            Op::PrizesToDeckAndBack,
        ]),
    );
    // Team Rocket's Bother-Bot
    add(
        m,
        "bother_bot_turns_up_a_prize_and_may_switch_it_with_a_random_hand_card",
        "Turn 1 of your opponent's face-down Prize cards face up and choose a random card from your opponent's hand. Your opponent reveals that card. You may have your opponent switch those cards. (That Prize card remains face up for the rest of the game.)",
        play(vec![
            Op::Require(Cond::AnyOf(&[
                Cond::OppHasFaceDownPrize,
                Cond::CountAtLeast(Count::Hand(Who::Opp), 1),
            ])),
            Op::TurnOppPrizeUp,
            Op::RevealRandomOppHand,
            Op::MaySwapHeldWithOppPrize,
        ]),
    );
    // Accompanying Flute
    add(
        m,
        "accompanying_flute_benches_basics_from_the_opponents_top_five",
        "Reveal the top 5 cards of your opponent's deck. You may choose any number of Basic Pokémon you find there and put those Pokémon onto their Bench. Your opponent shuffles the other cards back into their deck.",
        play(vec![
            Op::RevealOppTop(5),
            Op::HeldBasicsToOppBench,
            Op::HeldIntoOppDeck,
        ]),
    );
    // Ruffian
    add(
        m,
        "ruffian_discards_a_tool_and_a_special_energy",
        "Discard a Pokémon Tool and a Special Energy from 1 of your opponent's Pokémon.",
        play(vec![
            Op::Require(Cond::OppPokemonHasToolOrSpecial),
            Op::DiscardToolAndSpecialChosen,
        ]),
    );
    // Kofu
    add(
        m,
        "kofu_puts_two_cards_under_the_deck_and_draws_four",
        "Put 2 cards from your hand on the bottom of your deck in any order. If you put 2 cards on the bottom of your deck in this way, draw 4 cards. (If you can't put 2 cards from your hand on the bottom of your deck, you can't use this card.)",
        play(vec![
            Op::Require(Cond::OtherCardsInHand(2)),
            Op::HandToDeckBottomOne,
            Op::HandToDeckBottomOne,
            Op::Draw(Who::Me, 4),
        ]),
    );
    // Brilliant Blender: a private search; the discarded cards are public
    add(
        m,
        "brilliant_blender_discards_up_to_five",
        "Search your deck for up to 5 cards and discard them. Then, shuffle your deck.",
        play(vec![
            Op::Require(Cond::DeckNotEmpty),
            search(Zone::Deck, Filter::Any, 5, Dest::Held),
            Op::HeldToDiscard,
            Op::ShuffleDeck,
        ]),
    );
    // Philippe
    add(
        m,
        "philippe_attaches_two_metal_from_discard",
        "Attach up to 2 Basic Metal Energy cards from your discard pile to 1 of your Metal Pokémon.",
        play(vec![
            Op::Require(Cond::InZone(
                Zone::Discard,
                Filter::BasicEnergyOfType(EnergyType::Metal),
            )),
            Op::Require(Cond::HasTarget(Target::MyAnyOfType(EnergyType::Metal))),
            Op::AttachFromDiscard {
                max: 2,
                min: 0,
                filter: Filter::BasicEnergyOfType(EnergyType::Metal),
                target: Target::MyAnyOfType(EnergyType::Metal),
            },
        ]),
    );
    // Zinnia's Trust
    add(
        m,
        "zinnias_trust_switches_and_moves_energy",
        "Switch your Active Pokémon with 1 of your Benched Pokémon. If you do, move an Energy from the Pokémon you moved to your Bench to the new Active Pokémon.",
        play(vec![
            Op::Require(Cond::MyHasBench),
            Op::SwitchMoveEnergy(false),
        ]),
    );
    // Firebreather
    add(
        m,
        "firebreather_takes_up_to_seven_fire",
        "Search your deck for up to 7 Basic Fire Energy cards, reveal them, and put them into your hand. Then, shuffle your deck.",
        play(vec![
            Op::Require(Cond::DeckNotEmpty),
            search(
                Zone::Deck,
                Filter::BasicEnergyOfType(EnergyType::Fire),
                7,
                Dest::Hand,
            ),
            Op::ShuffleDeck,
        ]),
    );
    // Iris's Fighting Spirit
    add(
        m,
        "iris_fighting_spirit_discards_then_draws_to_six",
        "You can use this card only if you discard another card from your hand. Draw cards until you have 6 cards in your hand.",
        play(vec![
            Op::Require(Cond::OtherCardsInHand(1)),
            Op::DiscardFromHand {
                count: 1,
                filter: Filter::Any,
            },
            Op::DrawUntil {
                hand: 6,
                may: false,
            },
        ]),
    );
    // Grisham
    add(
        m,
        "grisham_heals_both_sides",
        "Heal 50 damage from each Pokémon (both yours and your opponent's).",
        play(vec![
            Op::Require(Cond::CountAtLeast(Count::Damaged(Target::Any), 1)),
            Op::HealEach {
                amount: 50,
                target: Target::Any,
            },
        ]),
    );
    // Rust Syndicate Grunt
    add(
        m,
        "rust_syndicate_grunt_discards_opponent_energy",
        "You can use this card only if any of your Pokémon were Knocked Out during your opponent's last turn. Discard an Energy from 1 of your opponent's Pokémon.",
        play(vec![
            Op::Require(Cond::KoDuringOppLastTurn),
            Op::Require(Cond::OppPokemonHasEnergy),
            Op::DiscardEnergyFrom(Target::OppAny, Filter::Energy),
        ]),
    );
    // Grimsley's Move
    add(
        m,
        "grimsleys_move_benches_darkness_from_top_seven",
        "Look at the top 7 cards of your deck and put a Darkness Pokémon you find there onto your Bench. Shuffle the other cards and put them on the bottom of your deck. You can't use this card during your first turn.",
        play(vec![
            Op::Require(Cond::NotMyFirstTurn),
            Op::Require(Cond::DeckNotEmpty),
            Op::Require(Cond::MyBenchSpace),
            Op::LookTop(7),
            Op::HeldSearch {
                filter: Filter::PokemonOfType(EnergyType::Darkness),
                max: 1,
                dest: Dest::Bench,
            },
            Op::HeldToDeckBottom,
        ]),
    );
    // Great Haul Net
    add(
        m,
        "great_haul_net_shuffles_water_back",
        "Choose 1 or both: • Shuffle up to 3 Water Pokémon from your discard pile into your deck. • Shuffle up to 3 Basic Water Energy cards from your discard pile into your deck.",
        play(vec![
            Op::Require(Cond::InZone(
                Zone::Discard,
                Filter::AnyOf(&[
                    Filter::PokemonOfType(EnergyType::Water),
                    Filter::BasicEnergyOfType(EnergyType::Water),
                ]),
            )),
            Op::ChooseOneOrBoth,
            search(
                Zone::Discard,
                Filter::PokemonOfType(EnergyType::Water),
                3,
                Dest::Held,
            ),
            search(
                Zone::Discard,
                Filter::BasicEnergyOfType(EnergyType::Water),
                3,
                Dest::Held,
            ),
            Op::HeldIntoDeck,
            Op::ShuffleDeck,
        ]),
    );
    // Energy Coin
    add(
        m,
        "energy_coin_needs_two_heads",
        "Flip 2 coins. If both of them are heads, search your deck for a Basic Energy card and attach it to 1 of your Pokémon. Then, shuffle your deck.",
        play(vec![
            Op::FlipAllOrStop(2),
            Op::AttachAny {
                zone: Zone::Deck,
                max: 1,
                min: 0,
                filter: Filter::BasicEnergy,
                target: Target::MyAny,
            },
            Op::ShuffleDeck,
        ]),
    );
    // Scramble Switch
    add(
        m,
        "scramble_switch_moves_any_energy",
        "Switch your Active Pokémon with 1 of your Benched Pokémon. If you do, you may move any amount of Energy from the Pokémon you moved to your Bench to the new Active Pokémon.",
        play(vec![
            Op::Require(Cond::MyHasBench),
            Op::SwitchMoveEnergy(true),
        ]),
    );
    // Iron Defender
    add(
        m,
        "iron_defender_shields_metal_next_turn",
        "During your opponent's next turn, all of your Metal Pokémon take 30 less damage from attacks from your opponent's Pokémon (after applying Weakness and Resistance). (This includes new Pokémon that come into play.)",
        play(vec![Op::TeamTakesLessNextTurn(
            Filter::PokemonOfType(EnergyType::Metal),
            30,
        )]),
    );
    // Jasmine's Gaze
    add(
        m,
        "iron_defender_shields_metal_next_turn",
        "During your opponent's next turn, all of your Pokémon take 30 less damage from attacks from your opponent's Pokémon (after applying Weakness and Resistance). (This includes new Pokémon that come into play.)",
        play(vec![Op::TeamTakesLessNextTurn(Filter::Pokemon, 30)]),
    );
    // Picnicker
    add(
        m,
        "picnicker_draws_four_or_two_by_the_coin",
        "Flip a coin. If heads, draw 4 cards. If tails, draw 2 cards.",
        play(vec![
            Op::FlipBranch { heads: 1, tails: 1 },
            Op::Draw(Who::Me, 4),
            Op::Draw(Who::Me, 2),
        ]),
    );
    // Poké Ball
    add(
        m,
        "poke_ball_searches_only_on_heads",
        "Flip a coin. If heads, search your deck for a Pokémon, reveal it, and put it into your hand. Then, shuffle your deck.",
        play(vec![
            Op::FlipOrStop,
            search(Zone::Deck, Filter::Pokemon, 1, Dest::Hand),
            Op::ShuffleDeck,
        ]),
    );
    // Potion
    add(
        m,
        "potion_heals_30_from_a_chosen_pokemon",
        "Heal 30 damage from 1 of your Pokémon.",
        play(vec![
            Op::Require(Cond::HasHealTarget(Target::MyAny, false)),
            Op::HealChosen {
                amount: 30,
                target: Target::MyAny,
                recover: false,
                energy_to_hand: false,
            },
        ]),
    );
    // Awakening Drum
    add(
        m,
        "awakening_drum_draws_per_ancient_pokemon",
        "Draw a card for each of your Ancient Pokémon in play.",
        play(vec![Op::DrawPer(Count::Pokemon(
            Target::MyAny,
            Filter::HasSubtype("Ancient"),
        ))]),
    );
    // Master Ball
    add(
        m,
        "master_ball_searches_any_pokemon",
        "Search your deck for a Pokémon, reveal it, and put it into your hand. Then, shuffle your deck.",
        play(vec![
            search(Zone::Deck, Filter::Pokemon, 1, Dest::Hand),
            Op::ShuffleDeck,
        ]),
    );
    // Hyper Aroma
    add(
        m,
        "hyper_aroma_takes_up_to_three_stage_one_pokemon",
        "Search your deck for up to 3 Stage 1 Pokémon, reveal them, and put them into your hand. Then, shuffle your deck.",
        play(vec![
            search(Zone::Deck, Filter::Stage1, 3, Dest::Hand),
            Op::ShuffleDeck,
        ]),
    );
    // Cassiopeia
    add(
        m,
        "cassiopeia_needs_to_be_the_last_card_and_takes_two",
        "You can use this card only when it is the last card in your hand. Search your deck for up to 2 cards and put them into your hand. Then, shuffle your deck.",
        play(vec![
            Op::Require(Cond::CountAtMost(Count::Hand(Who::Me), 1)),
            search(Zone::Deck, Filter::Any, 2, Dest::Hand),
            Op::ShuffleDeck,
        ]),
    );
    // Deduction Kit
    add(
        m,
        "deduction_kit_orders_the_top_three_or_puts_them_under",
        "Look at the top 3 cards of your deck and put them back in any order, or shuffle them and put them on the bottom of your deck.",
        play(vec![
            Op::Require(Cond::DeckNotEmpty),
            Op::LookTop(3),
            Op::ChooseMode(2),
            Op::HeldBackInOrder(Who::Me),
            Op::HeldToDeckBottom,
        ]),
    );
    // Dragon Elixir
    add(
        m,
        "dragon_elixir_heals_60_from_an_active_dragon",
        "Heal 60 damage from your Active Dragon Pokémon.",
        play(vec![
            Op::Require(Cond::ActiveOfType(EnergyType::Dragon)),
            Op::Require(Cond::HasHealTarget(Target::MyActive, false)),
            Op::Heal {
                amount: 60,
                target: Target::MyActive,
            },
        ]),
    );
    // Drasna
    add(
        m,
        "drasna_shuffles_the_hand_then_draws_eight_or_three",
        "Shuffle your hand into your deck. Then, flip a coin. If heads, draw 8 cards. If tails, draw 3 cards.",
        play(vec![
            Op::ShuffleHandIntoDeck(Who::Me),
            Op::FlipBranch { heads: 1, tails: 1 },
            Op::Draw(Who::Me, 8),
            Op::Draw(Who::Me, 3),
        ]),
    );
    // Energy Search Pro
    add(
        m,
        "energy_search_pro_takes_one_energy_of_each_type",
        "Search your deck for any number of Basic Energy cards of different types, reveal them, and put them into your hand. Then, shuffle your deck.",
        play(vec![
            Op::Search {
                zone: Zone::Deck,
                filter: Filter::BasicEnergy,
                max: 8,
                dest: Dest::Held,
                distinct_types: true,
                up_to: true,
            },
            Op::HeldAllToHand,
            Op::ShuffleDeck,
        ]),
    );
    // Treasure Tracker
    add(
        m,
        "treasure_tracker_takes_up_to_five_tools",
        "Search your deck for up to 5 Pokémon Tool cards, reveal them, and put them into your hand. Then, shuffle your deck.",
        play(vec![
            search(Zone::Deck, Filter::Tool, 5, Dest::Hand),
            Op::ShuffleDeck,
        ]),
    );
    // Billy & O'Nare
    add(
        m,
        "billy_and_onare_draws_two_more_with_ten_cards",
        "Draw 2 cards. Then, if you have 10 or more cards in your hand, draw 2 more cards.",
        play(vec![
            Op::Draw(Who::Me, 2),
            Op::StopUnless(Cond::CountAtLeast(Count::Hand(Who::Me), 10)),
            Op::Draw(Who::Me, 2),
        ]),
    );
    // Arven's Sandwich
    add(
        m,
        "arvens_sandwich_heals_100_from_an_arvens_pokemon",
        "Heal 30 damage from your Active Pokémon. If that Pokémon is an Arven's Pokémon, heal 100 damage from it instead.",
        play(vec![
            Op::Require(Cond::HasHealTarget(Target::MyActive, false)),
            Op::Heal {
                amount: 30,
                target: Target::MyActive,
            },
            Op::StopUnless(Cond::ActiveIs(Filter::NamePrefix("Arven's "))),
            Op::Heal {
                amount: 70,
                target: Target::MyActive,
            },
        ]),
    );
    // Emcee's Hype
    add(
        m,
        "emcees_hype_draws_four_when_they_have_three_prizes",
        "Draw 2 cards. If your opponent has 3 or fewer Prize cards remaining, draw 2 more cards.",
        play(vec![
            Op::Draw(Who::Me, 2),
            Op::StopUnless(Cond::OppPrizesAtMost(3)),
            Op::Draw(Who::Me, 2),
        ]),
    );
    // Team Rocket's Great Ball
    add(
        m,
        "team_rockets_great_ball_finds_an_evolution_or_a_basic_by_the_coin",
        "Flip a coin. If heads, search your deck for an Evolution Team Rocket's Pokémon, reveal it, and put it into your hand. If tails, search your deck for a Basic Team Rocket's Pokémon, reveal it, and put it into your hand. Then, shuffle your deck.",
        play(vec![
            Op::FlipBranch { heads: 1, tails: 1 },
            search(
                Zone::Deck,
                Filter::AllOf(&[Filter::Evolution, Filter::NamePrefix(TR)]),
                1,
                Dest::Hand,
            ),
            search(
                Zone::Deck,
                Filter::AllOf(&[Filter::BasicPokemon, Filter::NamePrefix(TR)]),
                1,
                Dest::Hand,
            ),
            Op::ShuffleDeck,
        ]),
    );
    // TM Machine
    add(
        m,
        "tm_machine_takes_only_technical_machines",
        "Search your deck for up to 3 Pokémon Tool cards that have \"Technical Machine\" in their name, reveal them, and put them into your hand. Then, shuffle your deck.",
        play(vec![
            search(
                Zone::Deck,
                Filter::AllOf(&[Filter::Tool, Filter::NamePrefix("Technical Machine")]),
                3,
                Dest::Hand,
            ),
            Op::ShuffleDeck,
        ]),
    );
    // Repel
    add(
        m,
        "repel_lets_the_opponent_choose_the_new_active",
        "Switch out your opponent's Active Pokémon to the Bench. (Your opponent chooses the new Active Pokémon.)",
        play(vec![
            Op::Require(Cond::OppHasBench),
            Op::OppChoosesNewActive,
        ]),
    );
    // Hole-Digging Shovel
    add(
        m,
        "hole_digging_shovel_discards_the_top_two",
        "Discard the top 2 cards of your deck.",
        play(vec![Op::DiscardDeckTop, Op::DiscardDeckTop]),
    );
    // Jett
    add(
        m,
        "jett_draws_per_opponents_mega_pokemon",
        "Draw a card for each of your opponent's Mega Evolution Pokémon ex in play.",
        play(vec![Op::DrawPer(Count::Pokemon(
            Target::OppAny,
            Filter::HasSubtype("MEGA"),
        ))]),
    );
    // Misty's Vitality
    add(
        m,
        "misty_vitality_attaches_water_energy_and_ends_the_turn",
        "Search your deck for up to 4 Basic Water Energy cards and attach them to 1 of your Pokémon. Then, shuffle your deck. Your turn ends.",
        play(vec![
            search(
                Zone::Deck,
                Filter::BasicEnergyOfType(EnergyType::Water),
                4,
                Dest::Held,
            ),
            Op::HeldAttachTo(Target::MyAny),
            Op::ShuffleDeck,
            Op::EndTurn,
        ]),
    );
    // Reboot Pod
    add(
        m,
        "reboot_pod_attaches_an_energy_to_each_future_pokemon",
        "Attach a Basic Energy card from your discard pile to each of your Future Pokémon.",
        play(vec![
            Op::Require(Cond::InZone(Zone::Discard, Filter::BasicEnergy)),
            Op::Require(Cond::HasTarget(Target::MySubtype("Future"))),
            // "Each": every Future Pokémon gets one, so no `Done` (8 is more than any Bench).
            Op::AttachToEach {
                targets: 8,
                min: 8,
                filter: Filter::BasicEnergy,
                target: Target::MySubtype("Future"),
                zone: Zone::Discard,
            },
        ]),
    );
    // Caretaker
    add(
        m,
        "caretaker_shuffles_into_the_deck_under_community_center",
        "Draw 2 cards. If you drew any cards in this way and if Community Center is in play, shuffle this Caretaker into your deck instead of discarding it.",
        play(vec![Op::DrawKeepTrainer {
            n: 2,
            stadium: "Community Center",
            to_deck: true,
        }]),
    );
    // Tate & Liza's Training
    add(
        m,
        "tate_and_lizas_training_returns_to_the_hand_under_a_legendary_stadium",
        "Draw 2 cards. If you drew any cards in this way, and if a Stadium that has \"Legendary\" in its name is in play, put this Tate & Liza's Training into your hand instead of the discard pile.",
        play(vec![Op::DrawKeepTrainer {
            n: 2,
            stadium: "Legendary",
            to_deck: false,
        }]),
    );
    // Love Ball
    add(
        m,
        "love_ball_finds_a_pokemon_named_like_one_of_theirs",
        "Search your deck for a Pokémon with the same name as 1 of your opponent's Pokémon in play, reveal it, and put it into your hand. Then, shuffle your deck.",
        play(vec![
            Op::Require(Cond::DeckNotEmpty),
            Op::SearchNamedLikeOpp,
            Op::ShuffleDeck,
        ]),
    );
    // Ogre's Mask
    add(
        m,
        "ogres_mask_swaps_an_ogerpon_ex_with_one_from_the_discard_pile",
        "Choose a Pokémon ex in your discard pile that has \"Ogerpon\" in its name, and switch it with 1 of your Pokémon ex in play that has \"Ogerpon\" in its name. Any attached cards, damage counters, Special Conditions, turns in play, and any other effects remain on the new Pokémon.",
        play(vec![
            Op::Require(Cond::InZone(Zone::Discard, OGERPON_EX)),
            Op::Require(Cond::InPlay(OGERPON_EX)),
            Op::SwapWithDiscard(OGERPON_EX),
        ]),
    );
    // Raifort
    add(
        m,
        "raifort_discards_some_of_the_top_five_and_reorders_the_rest",
        "Look at the top 5 cards of your deck and discard any number of them. Put the other cards back in any order.",
        play(vec![
            Op::Require(Cond::DeckNotEmpty),
            Op::LookTop(5),
            Op::HeldSearch {
                filter: Filter::Any,
                max: u8::MAX,
                dest: Dest::Discard,
            },
            Op::HeldBackInOrder(Who::Me),
        ]),
    );
    // Chill Teaser Toy
    add(
        m,
        "chill_teaser_toy_returns_their_energy_in_my_first_turn_going_second",
        "You can use this card only if you go second, and only during your first turn. Put an Energy attached to 1 of your opponent's Pokémon into their hand.",
        play(vec![
            Op::Require(Cond::WentSecond),
            Op::Require(Cond::MyFirstTurn),
            Op::Require(Cond::OppPokemonHasEnergy),
            Op::EnergyToHandFrom(Target::OppAny, Filter::Energy),
        ]),
    );
    // Clemont's Quick Wit
    add(
        m,
        "clemonts_quick_wit_heals_60_from_each_lightning_pokemon",
        "Heal 60 damage from each of your Lightning Pokémon.",
        play(vec![
            Op::Require(Cond::HasHealTarget(
                Target::MyAnyOfType(EnergyType::Lightning),
                false,
            )),
            Op::HealEach {
                amount: 60,
                target: Target::MyAnyOfType(EnergyType::Lightning),
            },
        ]),
    );
    // Meddling Memo
    add(
        m,
        "meddling_memo_sends_their_hand_under_their_deck_and_they_draw_as_many",
        "Your opponent counts the cards in their hand, shuffles those cards, and puts them on the bottom of their deck. If they do, they draw that many cards.",
        play(vec![Op::HandToDeckBottomRedraw]),
    );
    // Amarys
    add(
        m,
        "amarys_draws_four_and_discards_a_hand_of_five_at_the_end_of_the_turn",
        "Draw 4 cards. At the end of this turn, if you have 5 or more cards in your hand, discard your hand.",
        play(vec![Op::Draw(Who::Me, 4), Op::DiscardHandAtEnd(5)]),
    );
    // Anthea & Concordia
    add(
        m,
        "anthea_and_concordia_takes_3_more_prizes_for_a_knock_out_by_an_ns_pokemon",
        "You can use this card only if you have N's Darmanitan, N's Zoroark ex, N's Vanilluxe, N's Klinklang, N's Reshiram, and N's Zekrom in play. During this turn, if your opponent's Active Pokémon is Knocked Out by damage from an attack used by your N's Pokémon, take 3 more Prize cards.",
        play(vec![
            Op::Require(Cond::CountAtLeast(Count::InPlayNamed("N's Darmanitan"), 1)),
            Op::Require(Cond::CountAtLeast(Count::InPlayNamed("N's Zoroark ex"), 1)),
            Op::Require(Cond::CountAtLeast(Count::InPlayNamed("N's Vanilluxe"), 1)),
            Op::Require(Cond::CountAtLeast(Count::InPlayNamed("N's Klinklang"), 1)),
            Op::Require(Cond::CountAtLeast(Count::InPlayNamed("N's Reshiram"), 1)),
            Op::Require(Cond::CountAtLeast(Count::InPlayNamed("N's Zekrom"), 1)),
            Op::NamedExtraPrize("N's ", 3),
        ]),
    );
    // Roxie's Performance
    add(
        m,
        "roxies_performance_stops_their_poisoned_pokemon_from_retreating",
        "During your opponent's next turn, their Poisoned Pokémon can't retreat. (This includes newly Poisoned Pokémon.)",
        play(vec![Op::LockPoisonedRetreatNextTurn]),
    );
}
