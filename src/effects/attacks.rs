//! Attack programs of the effect table. Keys are copied verbatim from data/cards.json.

use super::{
    Cond, Count, Dest, Effect, Filter, Ignore, MarkerKind, Op, Table, Target, When, Who, Zone, add,
    attack, search,
};
use crate::cards::EnergyType;
use crate::cards::EnergyType::{
    Colorless, Darkness, Fighting, Fire, Grass, Lightning, Metal, Psychic, Water,
};
use crate::state::Special;

/// "Has Team Rocket in its name": every current card uses the "Team Rocket's " prefix.
const TR: &str = "Team Rocket's ";
const TR_SUPPORTER: Filter = Filter::AllOf(&[Filter::Supporter, Filter::NamePrefix(TR)]);

/// A Pokémon card with "Misty's" in its name (a Trainer such as Misty's Vitality is no Pokémon).
const MISTYS_POKEMON: Filter = Filter::AllOf(&[Filter::Pokemon, Filter::NamePrefix("Misty's ")]);

/// The Pokémon with the Hide 'n' Sneak Ability in the owner's discard pile.
const HIDERS: Count = Count::InZone(
    Who::Me,
    Zone::Discard,
    Filter::AbilityNamed("Hide 'n' Sneak"),
);

/// The owner's Benched Beldum and Metang (Metagross's Conjoined Beams).
const BENCHED_BELDUM: Count = Count::Pokemon(Target::MyBench, Filter::NamePrefix("Beldum"));
const BENCHED_METANG: Count = Count::Pokemon(Target::MyBench, Filter::NamePrefix("Metang"));

/// "If this Pokémon evolved from <name> during this turn, this attack does <n> more damage."
fn evolved_bonus(name: &'static str, n: u16) -> Vec<Op> {
    vec![
        Op::BonusDamage(n, Cond::ThisEvolvedFrom(name)),
        Op::AttackDamage,
    ]
}

/// "Search your deck for up to `n` Pokémon passing `filter` and put them onto your Bench. Then, shuffle your deck."
fn bench_named(filter: Filter, n: u8) -> Effect {
    attack(vec![
        Op::AttackDamage,
        search(Zone::Deck, filter, n, Dest::Bench),
        Op::ShuffleDeck,
    ])
}

/// A marker on `target` for the turn `when` names.
fn mark(target: Target, kind: MarkerKind, when: When) -> Op {
    Op::Mark { target, kind, when }
}

pub(super) fn add_all(m: &mut Table) {
    // Elgyem
    add(
        m,
        "elgyem_moves_an_opponents_energy",
        "Move an Energy from 1 of your opponent's Pokémon to another of their Pokémon.",
        attack(vec![
            Op::AttackDamage,
            Op::MoveEnergy {
                from: Target::OppAny,
                to: Target::OppAny,
                filter: Filter::Energy,
            },
        ]),
    );
    // Dragapult ex: Phantom Dive
    add(
        m,
        "phantom_dive_distributes_six_counters",
        "Put 6 damage counters on your opponent's Benched Pokémon in any way you like.",
        attack(vec![
            Op::AttackDamage,
            Op::PlaceCounters(6, Target::OppBench),
        ]),
    );
    // Enamorus: Love Resonance
    add(
        m,
        "love_resonance_bonus_on_shared_type",
        "If any of your Pokémon in play are the same type as any of your opponent's Pokémon in play, this attack does 120 more damage.",
        attack(vec![
            Op::BonusDamage(120, Cond::SharedTypeInPlay),
            Op::AttackDamage,
        ]),
    );
    // Mega Lopunny ex: Gale Thrust
    add(
        m,
        "gale_thrust_needs_a_move_to_active",
        "If this Pokémon moved from your Bench to the Active Spot this turn, this attack does 170 more damage.",
        attack(vec![
            Op::BonusDamage(170, Cond::ThisMovedToActiveThisTurn),
            Op::AttackDamage,
        ]),
    );
    // Igglybuff: Bouncy Circle
    add(
        m,
        "bouncy_circle_counts_benched_thirty_hp",
        "This attack does 30 damage for each of your Benched Pokémon that has a maximum HP of 30.",
        attack(vec![
            Op::Times(Count::BenchedWithMaxHp(30)),
            Op::AttackDamage,
        ]),
    );
    // Unown: Mysterious Signal
    add(
        m,
        "unown_takes_one_more_prize",
        "If your opponent's Pokémon is Knocked Out by damage from this attack, take 1 more Prize card.",
        attack(vec![Op::AttackDamage, Op::ExtraPrizeThisAttack]),
    );
    // Munkidori: Mind Bend
    add(
        m,
        "mind_bend_confuses",
        "Your opponent's Active Pokémon is now Confused.",
        attack(vec![
            Op::AttackDamage,
            Op::Inflict(Special::Confused, Target::OppActive),
        ]),
    );
    // Budew: Itchy Pollen
    add(
        m,
        "itchy_pollen_locks_items_next_turn_only",
        "During your opponent's next turn, they can't play any Item cards from their hand.",
        attack(vec![Op::AttackDamage, Op::LockItemsNextTurn]),
    );
    // Fezandipiti ex: Cruel Arrow
    add(
        m,
        "cruel_arrow_knocks_out_a_benched_ex_for_two_prizes",
        "This attack does 100 damage to 1 of your opponent's Pokémon. (Don't apply Weakness and Resistance for Benched Pokémon.)",
        attack(vec![
            Op::AttackDamage,
            Op::DamageTo {
                amount: 100,
                targets: 1,
                target: Target::OppAny,
            },
        ]),
    );
    // Meowth ex: Tuck Tail
    add(
        m,
        "tuck_tail_returns_cards_and_forces_promotion",
        "Put this Pokémon and all attached cards into your hand.",
        attack(vec![Op::AttackDamage, Op::ReturnThisToHand]),
    );
    // Moltres: Fighting Wings
    add(
        m,
        "fighting_wings_bonus_only_vs_ex",
        "If your opponent's Active Pokémon is a Pokémon ex, this attack does 90 more damage.",
        attack(vec![
            Op::BonusDamage(90, Cond::OppActiveIsEx),
            Op::AttackDamage,
        ]),
    );
    // Mega Kangaskhan ex: Rapid-Fire Combo
    add(
        m,
        "rapid_fire_combo_adds_fifty_per_heads",
        "Flip a coin until you get tails. This attack does 50 more damage for each heads.",
        attack(vec![Op::FlipUntilTailsBonus(50), Op::AttackDamage]),
    );
    // Lillie's Clefairy ex: Full Moon Rondo
    add(
        m,
        "full_moon_rondo_counts_both_benches",
        "This attack does 20 more damage for each Benched Pokémon (both yours and your opponent's).",
        attack(vec![
            Op::BonusPer(20, Count::Benched(Who::Both)),
            Op::AttackDamage,
        ]),
    );
    // Latias ex: Eon Blade (also Blood Moon and every other "can't attack" of this text)
    add(
        m,
        "eon_blade_blocks_the_next_turn_only",
        "During your next turn, this Pokémon can't attack.",
        attack(vec![
            Op::AttackDamage,
            Op::Mark {
                target: Target::This,
                kind: MarkerKind::CantAttack,
                when: When::MyNext,
            },
        ]),
    );
    // Mew ex: Teleportation Burst
    add(
        m,
        "teleportation_burst_may_switch",
        "You may switch this Pokémon with 1 of your Benched Pokémon.",
        attack(vec![Op::AttackDamage, Op::MaySwitchMine]),
    );
    // Metagross: Bounce Back
    add(
        m,
        "bounce_back_lets_the_opponent_choose",
        "Switch out your opponent's Active Pokémon to the Bench. (Your opponent chooses the new Active Pokémon.)",
        attack(vec![Op::AttackDamage, Op::OppChoosesNewActive]),
    );
    // Kyurem: Trifrost
    add(
        m,
        "trifrost_hits_three_different_pokemon",
        "Discard all Energy from this Pokémon. This attack does 110 damage to 3 of your opponent's Pokémon. (Don't apply Weakness and Resistance for Benched Pokémon.)",
        attack(vec![
            Op::AttackDamage,
            Op::DiscardAllEnergyThis,
            Op::DamageTo {
                amount: 110,
                targets: 3,
                target: Target::OppAny,
            },
        ]),
    );
    // Zeraora: Thunder Raid
    add(
        m,
        "thunder_raid_targets_only_benched_ex",
        "Discard all Energy from this Pokémon, and this attack does 210 damage to 1 of your opponent's Benched Pokémon ex. (Don't apply Weakness and Resistance for Benched Pokémon.)",
        attack(vec![
            Op::AttackDamage,
            Op::DiscardAllEnergyThis,
            Op::DamageTo {
                amount: 210,
                targets: 1,
                target: Target::OppBenchEx,
            },
        ]),
    );
    // Shaymin: Pinpoint Dive (no Pokémon V is legal in Standard: "ex or V" is ex)
    add(
        m,
        "pinpoint_dive_hits_only_a_benched_ex",
        "This attack does 60 damage to 1 of your opponent's Benched Pokémon ex or Benched Pokémon V. (Don't apply Weakness and Resistance for Benched Pokémon.)",
        attack(vec![
            Op::AttackDamage,
            Op::DamageTo {
                amount: 60,
                targets: 1,
                target: Target::OppBenchEx,
            },
        ]),
    );
    // Shaymin: Send Flowers (no Benched Grass Pokémon: no search)
    add(
        m,
        "send_flowers_attaches_an_energy_to_a_benched_grass_pokemon",
        "Search your deck for an Energy card and attach it to 1 of your Benched Grass Pokémon. Then, shuffle your deck.",
        attack(vec![
            Op::AttackDamage,
            Op::StopUnless(Cond::HasTarget(Target::MyBenchOfType(EnergyType::Grass))),
            search(Zone::Deck, Filter::Energy, 1, Dest::Held),
            Op::HeldAttachTo(Target::MyBenchOfType(EnergyType::Grass)),
            Op::ShuffleDeck,
        ]),
    );
    // Metagross: Metallic Hammer
    add(
        m,
        "metallic_hammer_may_discard_three_metal",
        "You may discard 3 Metal Energy from this Pokémon and have this attack do 150 more damage.",
        attack(vec![
            Op::MayDiscardEnergyForBonus {
                energy: EnergyType::Metal,
                count: 3,
                bonus: 150,
            },
            Op::AttackDamage,
        ]),
    );
    // Slowpoke: Dangle Tail
    add(
        m,
        "dangle_tail_takes_a_pokemon_from_the_discard",
        "Put a Pokémon from your discard pile into your hand.",
        attack(vec![
            Op::AttackDamage,
            search(Zone::Discard, Filter::Pokemon, 1, Dest::Hand),
        ]),
    );
    // Slowking: Seek Inspiration
    add(
        m,
        "seek_inspiration_copies_a_discarded_attack",
        "Discard the top card of your deck, and if that card is a Pokémon that doesn't have a Rule Box, choose 1 of its attacks and use it as this attack. (Pokémon ex, Pokémon V, etc. have Rule Boxes.)",
        attack(vec![Op::AttackDamage, Op::DiscardDeckTop, Op::CopyAttack]),
    );
    // Ninetales MEG 20: Supernatural Shapeshifter
    add(
        m,
        "supernatural_shapeshifter_uses_a_discarded_supporter",
        "Discard the top card of your deck, and if that card is a Supporter card, use the effect of that card as the effect of this attack.",
        attack(vec![
            Op::AttackDamage,
            Op::DiscardDeckTop,
            Op::UseDiscardedSupporter,
        ]),
    );
    // Mr. Mime TEF 63: Look-Alike Show
    add(
        m,
        "look_alike_show_uses_a_supporter_from_the_opponents_hand",
        "Your opponent reveals their hand. You may use the effect of a Supporter card you find there as the effect of this attack.",
        attack(vec![
            Op::AttackDamage,
            Op::RevealHand(Who::Opp),
            Op::UseOppSupporter,
        ]),
    );
    // Team Rocket's Persian ex: Haughty Order
    add(
        m,
        "haughty_order_uses_an_attack_from_the_opponents_top_ten",
        "Reveal the top 10 cards of your opponent's deck. You may choose an attack from a Pokémon you find there and use it as this attack. Shuffle the revealed cards into your opponent's deck.",
        attack(vec![
            Op::AttackDamage,
            Op::RevealOppTop(10),
            Op::CopyHeldAttack,
            Op::HeldIntoOppDeck,
        ]),
    );
    // N's Zoroark ex: Night Joker
    add(
        m,
        "night_joker_uses_a_benched_ns_attack",
        "Choose 1 of your Benched N's Pokémon's attacks and use it as this attack.",
        attack(vec![Op::AttackDamage, Op::CopyBenchAttack("N's ")]),
    );
    // Koraidon ex: Orichalcum Fang (other numbers: a template in `src/templates/`)
    add(
        m,
        "orichalcum_fang_after_a_ko_by_attack_damage",
        "If any of your Pokémon were Knocked Out by damage from an attack during your opponent's last turn, this attack does 120 more damage.",
        attack(vec![
            Op::BonusDamage(120, Cond::KoByAttackLastTurn),
            Op::AttackDamage,
        ]),
    );
    // N's Darmanitan: Back Draft
    add(
        m,
        "times_counts_set_the_damage",
        "This attack does 30 damage for each Basic Energy card in your opponent's discard pile.",
        attack(vec![
            Op::Times(Count::InZone(Who::Opp, Zone::Discard, Filter::BasicEnergy)),
            Op::AttackDamage,
        ]),
    );
    // N's Darmanitan: Flamebody Cannon
    add(
        m,
        "flamebody_cannon_discards_and_hits_the_bench",
        "Discard all Energy from this Pokémon, and this attack also does 90 damage to 1 of your opponent's Benched Pokémon. (Don't apply Weakness and Resistance for Benched Pokémon.)",
        attack(vec![
            Op::AttackDamage,
            Op::DiscardAllEnergyThis,
            Op::DamageTo {
                amount: 90,
                targets: 1,
                target: Target::OppBench,
            },
        ]),
    );
    // Mega Rayquaza ex: Storm Emerald
    add(
        m,
        "times_counts_set_the_damage",
        "This attack does 50 damage for each Fire Energy and each Lightning Energy attached to all of your Pokémon.",
        attack(vec![
            Op::Times(Count::Energy(
                Target::MyAny,
                Filter::EnergyOfEither(EnergyType::Fire, EnergyType::Lightning),
            )),
            Op::AttackDamage,
        ]),
    );
    // Raging Bolt ex: Bellowing Thunder
    add(
        m,
        "bellowing_thunder_discards_any_amount_of_basic_energy",
        "You may discard any amount of Basic Energy from your Pokémon. This attack does 70 damage for each card you discarded in this way.",
        attack(vec![
            Op::MayDiscardEnergyFromMine(Filter::BasicEnergy),
            Op::AttackDamage,
        ]),
    );
    // Wellspring Mask Ogerpon ex: Torrential Pump
    add(
        m,
        "torrential_pump_may_shuffle_three_for_bench_damage",
        "You may shuffle 3 Energy attached to this Pokémon into your deck. If you do, this attack also does 120 damage to 1 of your opponent's Benched Pokémon. (Don't apply Weakness and Resistance for Benched Pokémon.)",
        attack(vec![
            Op::AttackDamage,
            Op::MayShuffleEnergyThis(3),
            Op::DamageTo {
                amount: 120,
                targets: 1,
                target: Target::OppBench,
            },
        ]),
    );
    add(
        m,
        "grass_searches_take_grass_pokemon_energy_and_stadiums",
        "Search your deck for up to 3 in any combination of Grass Pokémon and Stadium cards, reveal them, and put them into your hand. Then, shuffle your deck.",
        attack(vec![
            Op::AttackDamage,
            search(
                Zone::Deck,
                Filter::AnyOf(&[Filter::PokemonOfType(Grass), Filter::Stadium]),
                3,
                Dest::Hand,
            ),
            Op::ShuffleDeck,
        ]),
    );
    // Dhelmise deck: Hide 'n' Sneak in my discard pile counts for Dhelmise PBL 39 and Sinistcha PBL 6
    add(
        m,
        "hide_n_sneak_count_powers_dhelmise_and_sinistcha",
        "If you have 4 or more Pokémon that have the Hide 'n' Sneak Ability in your discard pile, this attack does 140 more damage.",
        attack(vec![
            Op::BonusDamage(140, Cond::CountAtLeast(HIDERS, 4)),
            Op::AttackDamage,
        ]),
    );
    add(
        m,
        "hide_n_sneak_count_powers_dhelmise_and_sinistcha",
        "If you have 6 or more Pokémon that have the Hide 'n' Sneak Ability in your discard pile, place 4 damage counters on each of your opponent's Pokémon.",
        attack(vec![
            Op::AttackDamage,
            Op::StopUnless(Cond::CountAtLeast(HIDERS, 6)),
            Op::CountersEach {
                n: 4,
                target: Target::OppAny,
            },
        ]),
    );
    // Spiritomb PBL 35: Spiritual End
    add(
        m,
        "spiritual_end_quadruples_counters",
        "If you have 13 or more Pokémon that have the Hide 'n' Sneak Ability in your discard pile, choose 2 of your opponent's Pokémon and quadruple the number of damage counters on each of them.",
        attack(vec![
            Op::AttackDamage,
            Op::StopUnless(Cond::CountAtLeast(HIDERS, 13)),
            Op::MultiplyCounters {
                factor: 4,
                targets: 2,
                target: Target::OppAny,
            },
        ]),
    );
    // Mimikyu ex JTG 69: Mischievous Hands
    add(
        m,
        "mimikyu_ex_counters_on_two",
        "Choose 2 of your opponent's Pokémon and put 3 damage counters on each of them.",
        attack(vec![
            Op::AttackDamage,
            Op::CountersOnChosen {
                n: 3,
                targets: 2,
                target: Target::OppAny,
            },
        ]),
    );
    // Arboliva ex DRI 23: Oil Salvo and Aroma Shot
    add(
        m,
        "oil_salvo_spreads_six_hits",
        "Choose 1 of your opponent's Pokémon 6 times. (You can choose the same Pokémon more than once.) For each time you chose a Pokémon, do 20 damage to it. This damage isn't affected by Weakness or Resistance.",
        attack(vec![
            Op::Ignore(Ignore::WeaknessResistance),
            Op::AttackDamage,
            Op::DamageRepeat {
                amount: 20,
                times: 6,
                target: Target::OppAny,
            },
        ]),
    );
    add(
        m,
        "aroma_shot_recovers_this",
        "This Pokémon recovers from all Special Conditions.",
        attack(vec![Op::AttackDamage, Op::RecoverThis]),
    );
    // Poltchageist PBL 5
    add(
        m,
        "furtive_drop_places_one_counter",
        "Place 1 damage counter on your opponent's Active Pokémon.",
        attack(vec![
            Op::AttackDamage,
            Op::CountersOn {
                n: 1,
                per: None,
                target: Target::OppActive,
            },
        ]),
    );
    // Honchkrow deck: Team Rocket's Pokémon
    add(
        m,
        "torment_locks_the_chosen_attack_next_turn",
        "Choose 1 of your opponent's Active Pokémon's attacks. During your opponent's next turn, that Pokémon can't use that attack.",
        attack(vec![Op::AttackDamage, Op::LockOppAttack]),
    );
    add(
        m,
        "rocket_feathers_and_r_command_count_team_rocket_supporters",
        "You may discard any number of Supporter cards that have \"Team Rocket\" in their name from your hand, and this attack does 60 damage for each card you discarded in this way.",
        attack(vec![
            Op::DiscardUpTo {
                max: 60,
                min: 0,
                filter: TR_SUPPORTER,
            },
            Op::AttackDamage,
        ]),
    );
    add(
        m,
        "rocket_feathers_and_r_command_count_team_rocket_supporters",
        "This attack does 20 damage for each Supporter card that has \"Team Rocket\" in its name in your discard pile.",
        attack(vec![
            Op::Times(Count::InZone(Who::Me, Zone::Discard, TR_SUPPORTER)),
            Op::AttackDamage,
        ]),
    );
    // Team Rocket's Mimikyu: Gemstone Mimicry
    add(
        m,
        "gemstone_mimicry_copies_tera_attack",
        "Choose 1 of your opponent's Active Tera Pokémon's attacks and use it as this attack.",
        attack(vec![
            Op::AttackDamage,
            Op::CopyOppActiveAttack(Filter::HasSubtype("Tera")),
        ]),
    );
    add(
        m,
        "repelling_veil_and_dark_frost",
        "If this Pokémon has any Team Rocket's Energy attached, this attack does 60 more damage.",
        attack(vec![
            Op::BonusDamage(
                60,
                Cond::ThisHasEnergyCard(Filter::NamePrefix("Team Rocket's Energy")),
            ),
            Op::AttackDamage,
        ]),
    );
    // Conkeldurr: Gutsy Swing (the hook is `passive::attack_cost`)
    add(
        m,
        "gutsy_swing_ignores_the_cost_while_affected",
        "If this Pokémon is affected by a Special Condition, ignore all Energy in this attack's cost.",
        attack(vec![Op::AttackDamage, Op::NoCostWhenAffected]),
    );
    // Alakazam: Strange Hacking
    add(
        m,
        "strange_hacking_confuses_then_moves_counters",
        "Your opponent's Active Pokémon is now Confused. You may move any number of damage counters from your opponent's Pokémon to their other Pokémon in any way you like.",
        attack(vec![
            Op::AttackDamage,
            Op::Inflict(Special::Confused, Target::OppActive),
            Op::MoveCounters {
                max: 255,
                from: Target::OppAny,
                to: Target::OppAny,
                repeat: true,
            },
        ]),
    );
    // Chi-Yu: Scorching Earth
    add(
        m,
        "scorching_earth_discards_a_stadium_and_locks_stadiums",
        "If your opponent has a Stadium in play, discard it. If you do, your opponent can't play any Stadium cards from their hand during their next turn.",
        attack(vec![
            Op::AttackDamage,
            Op::StopUnless(Cond::OppStadiumInPlay),
            Op::DiscardStadium,
            Op::LockStadiumsNextTurn,
        ]),
    );
    // Chi-Yu: Whirling Envy
    add(
        m,
        "whirling_envy_ignores_only_weakness",
        "If this Pokémon has 2 or more damage counters on it, this attack does 90 more damage. This attack's damage isn't affected by Weakness.",
        attack(vec![
            Op::BonusDamage(
                90,
                Cond::CountAtLeast(Count::DamageCounters(Target::This), 2),
            ),
            Op::Ignore(Ignore::Weakness),
            Op::AttackDamage,
        ]),
    );
    // Team Rocket's Kangaskhan ex: Wicked Impact
    add(
        m,
        "wicked_impact_counts_a_team_rocket_supporter",
        "If you played a Supporter card that has \"Team Rocket\" in its name from your hand during this turn, this attack does 100 more damage.",
        attack(vec![
            Op::BonusDamage(100, Cond::SupporterPlayed("Team Rocket")),
            Op::AttackDamage,
        ]),
    );
    // Bronzong: Evolution Jammer
    add(
        m,
        "evolution_jammer_stops_evolving_from_hand",
        "During your opponent's next turn, they can't play any Pokémon from their hand to evolve their Pokémon.",
        attack(vec![Op::AttackDamage, Op::LockEvolveNextTurn]),
    );
    // Bronzong: Metal Block
    add(
        m,
        "metal_block_takes_100_less_from_evolutions",
        "During your opponent's next turn, this Pokémon takes 100 less damage from attacks from Evolution Pokémon (after applying Weakness and Resistance).",
        attack(vec![
            Op::AttackDamage,
            Op::Mark {
                target: Target::This,
                kind: MarkerKind::TakesLessFrom(100, Filter::Evolution),
                when: When::OppNext,
            },
        ]),
    );
    // Rillaboom: Drum Beating (the hooks are `passive::attack_cost` and `passive::retreat_cost`)
    add(
        m,
        "drum_beating_raises_attack_and_retreat_costs",
        "During your opponent's next turn, attacks used by the Defending Pokémon cost Colorless more, and its Retreat Cost is Colorless more.",
        attack(vec![
            Op::AttackDamage,
            Op::Mark {
                target: Target::OppActive,
                kind: MarkerKind::AttackAndRetreatCostMore(1),
                when: When::OppNext,
            },
        ]),
    );
    // Eevee: Colorful Catch
    add(
        m,
        "colorful_catch_finds_different_energy_types",
        "Search your deck for up to 3 Basic Energy cards of different types, reveal them, and put them into your hand. Then, shuffle your deck.",
        attack(vec![
            Op::AttackDamage,
            Op::Search {
                zone: Zone::Deck,
                filter: Filter::BasicEnergy,
                max: 3,
                dest: Dest::Held,
                distinct_types: true,
                up_to: true,
            },
            Op::HeldAllToHand,
            Op::ShuffleDeck,
        ]),
    );
    // Okidogi: Settle the Score
    add(
        m,
        "settle_the_score_counts_prizes_taken_last_turn",
        "This attack does 60 more damage for each Prize card your opponent took during their last turn.",
        attack(vec![
            Op::BonusPer(60, Count::OppPrizesTakenLastTurn),
            Op::AttackDamage,
        ]),
    );
    // Sylveon: Mystical Return
    add(
        m,
        "mystical_return_shuffles_a_chosen_benched_pokemon_into_their_deck",
        "Flip a coin. If heads, choose 1 of your opponent's Benched Pokémon. Shuffle that Pokémon and all attached cards into their deck.",
        attack(vec![
            Op::AttackDamage,
            Op::FlipOrStop,
            Op::ShuffleOppBenchedIntoDeck,
        ]),
    );
    // Espeon ex: Amazez
    add(
        m,
        "amazez_devolves_each_evolved_pokemon_of_theirs",
        "Devolve each of your opponent's evolved Pokémon by shuffling the highest Stage Evolution card on it into your opponent's deck.",
        attack(vec![Op::AttackDamage, Op::DevolveOpp]),
    );
    // Volbeat: Quick Sign (the hook is `attack::blocker`)
    add(
        m,
        "quick_sign_can_attack_on_the_first_turn_of_the_player_who_goes_first",
        "If you go first, you can use this attack during your first turn. Search your deck for up to 2 Basic Pokémon and put them onto your Bench. Then, shuffle your deck.",
        attack(vec![
            Op::AttackFirstTurn,
            Op::AttackDamage,
            search(Zone::Deck, Filter::BasicPokemon, 2, Dest::Bench),
            Op::ShuffleDeck,
        ]),
    );
    // Volbeat: Coordinated Strike
    add(
        m,
        "coordinated_strike_needs_illumise_on_the_bench",
        "If Illumise is on your Bench, this attack does 60 more damage.",
        attack(vec![
            Op::BonusDamage(
                60,
                Cond::CountAtLeast(
                    Count::Pokemon(Target::MyBench, Filter::NamePrefix("Illumise")),
                    1,
                ),
            ),
            Op::AttackDamage,
        ]),
    );
    // Cynthia's Spiritomb: Raging Curse
    add(
        m,
        "raging_curse_counts_counters_on_benched_cynthias_pokemon_and_skips_weakness",
        "This attack does 10 damage for each damage counter on all of your Benched Cynthia's Pokémon. This attack's damage isn't affected by Weakness.",
        attack(vec![
            Op::Times(Count::DamageCounters(Target::MyBenchNamed("Cynthia's "))),
            Op::Ignore(Ignore::Weakness),
            Op::AttackDamage,
        ]),
    );
    // Mega Audino ex: Kaleidowaltz
    add(
        m,
        "kaleidowaltz_attaches_two_basic_energy_per_heads",
        "Flip 3 coins. For each heads, search your deck for up to 2 Basic Energy cards and attach them to your Pokémon in any way you like. Then, shuffle your deck.",
        attack(vec![
            Op::FlipCoinsTimes(3),
            Op::AttackDamage,
            Op::AttachAnyTimes {
                zone: Zone::Deck,
                per: 2,
                filter: Filter::BasicEnergy,
                target: Target::MyAny,
            },
            Op::ShuffleDeck,
        ]),
    );
    // Mega Heracross ex: Juggernaut Horn
    add(
        m,
        "juggernaut_horn_adds_the_damage_taken_from_attacks_last_turn",
        "If this Pokémon was damaged by an attack during your opponent's last turn, this attack does that much more damage.",
        attack(vec![
            Op::BonusPer(1, Count::DamageTakenLastTurn),
            Op::AttackDamage,
        ]),
    );
    // Dedenne: Tail Generator
    add(
        m,
        "tail_generator_attaches_up_to_the_energy_on_their_pokemon",
        "Choose Basic Lightning Energy cards from your discard pile up to the amount of Energy attached to all of your opponent's Pokémon and attach them to your Lightning Pokémon in any way you like.",
        attack(vec![
            Op::Times(Count::Energy(Target::OppAny, Filter::Energy)),
            Op::AttackDamage,
            Op::AttachAnyTimes {
                zone: Zone::Discard,
                per: 1,
                filter: Filter::BasicEnergyOfType(Lightning),
                target: Target::MyAnyOfType(Lightning),
            },
        ]),
    );
    // Mega Gardevoir ex: Overflowing Wishes
    add(
        m,
        "overflowing_wishes_attaches_a_psychic_energy_to_each_benched_pokemon",
        "For each of your Benched Pokémon, search your deck for a Basic Psychic Energy card and attach it to that Pokémon. Then, shuffle your deck.",
        attack(vec![
            Op::AttackDamage,
            Op::StopUnless(Cond::HasTarget(Target::MyBench)),
            Op::AttachToEachFromDeck(Target::MyBench, Filter::BasicEnergyOfType(Psychic)),
            Op::ShuffleDeck,
        ]),
    );
    // Mega Rayquaza Cap: Delta Gift (the holder uses it, `attack::attack_list`; it always holds a
    // Cap, so there is always a search and a shuffle)
    add(
        m,
        "mega_rayquaza_cap_grants_delta_gift",
        "For each of your Pokémon that has a Mega Rayquaza Cap attached, search your deck for a Basic Energy card and attach it to that Pokémon. Then, shuffle your deck.",
        attack(vec![
            Op::AttackDamage,
            Op::AttachToEachFromDeck(Target::MyWithTool("Mega Rayquaza Cap"), Filter::BasicEnergy),
            Op::ShuffleDeck,
        ]),
    );
    // Ethan's Typhlosion: Buddy Blast
    add(
        m,
        "buddy_blast_counts_ethans_adventure_in_the_discard_pile",
        "This attack does 60 more damage for each Ethan's Adventure card in your discard pile.",
        attack(vec![
            Op::BonusPer(
                60,
                Count::InZone(
                    Who::Me,
                    Zone::Discard,
                    Filter::NamePrefix("Ethan's Adventure"),
                ),
            ),
            Op::AttackDamage,
        ]),
    );
    // Team Rocket's Spidops: Rocket Rush
    add(
        m,
        "rocket_rush_counts_team_rocket_pokemon",
        "This attack does 30 damage for each of your Team Rocket's Pokémon in play.",
        attack(vec![
            Op::Times(Count::Pokemon(Target::MyAny, Filter::NamePrefix(TR))),
            Op::AttackDamage,
        ]),
    );
    // Team Rocket's Mewtwo ex: Erasure Ball
    add(
        m,
        "erasure_ball_discards_bench_energy_for_bonus",
        "You may discard up to 2 Energy from your Benched Pokémon. This attack does 60 more damage for each card you discarded in this way.",
        attack(vec![
            Op::MayDiscardBenchEnergy {
                max: 2,
                per: 60,
                filter: Filter::Energy,
            },
            Op::AttackDamage,
        ]),
    );
    // Relicanth: Fossil Beatdown
    add(
        m,
        "fossil_beatdown_counts_antique_pokemon_on_the_bench",
        "This attack does 30 more damage for each of your Benched Pokémon that has \"Antique\" in its name.",
        attack(vec![
            Op::BonusPer(
                30,
                Count::Pokemon(Target::MyBench, Filter::NamePrefix("Antique ")),
            ),
            Op::AttackDamage,
        ]),
    );
    // Regigigas: Jewel Breaker
    add(
        m,
        "jewel_breaker_needs_a_tera_defender",
        "If your opponent's Active Pokémon is a Tera Pokémon, this attack does 230 more damage.",
        attack(vec![
            Op::BonusDamage(230, Cond::OppActiveFits(Filter::HasSubtype("Tera"))),
            Op::AttackDamage,
        ]),
    );
    // Ho-Oh: Shining Blaze
    add(
        m,
        "shining_blaze_needs_a_tera_pokemon_on_the_bench",
        "If you have any Tera Pokémon on your Bench, this attack does 100 more damage.",
        attack(vec![
            Op::BonusDamage(
                100,
                Cond::CountAtLeast(
                    Count::Pokemon(Target::MyBench, Filter::HasSubtype("Tera")),
                    1,
                ),
            ),
            Op::AttackDamage,
        ]),
    );
    // Iono's Voltorb: Voltaic Chain
    add(
        m,
        "voltaic_chain_counts_lightning_on_iono_pokemon",
        "This attack does 20 more damage for each Lightning Energy attached to all of your Iono's Pokémon.",
        attack(vec![
            Op::BonusPer(
                20,
                Count::Energy(Target::MyNamed("Iono's "), Filter::EnergyOfType(Lightning)),
            ),
            Op::AttackDamage,
        ]),
    );
    // Hop's Trevenant: Horrifying Revenge
    add(
        m,
        "horrifying_revenge_needs_a_hop_pokemon_ko_by_attack",
        "If any of your Hop's Pokémon were Knocked Out by damage from an attack during your opponent's last turn, this attack does 100 more damage.",
        attack(vec![
            Op::BonusDamage(100, Cond::KoNamedByAttackLastTurn("Hop's ")),
            Op::AttackDamage,
        ]),
    );
    // Team Rocket's Wobbuffet: Rocket Mirror
    add(
        m,
        "rocket_mirror_moves_all_counters_from_a_benched_team_rocket_pokemon",
        "Move all damage counters from 1 of your Benched Team Rocket's Pokémon to your opponent's Active Pokémon.",
        attack(vec![
            Op::AttackDamage,
            // `max: u8::MAX` without `repeat` moves all of them.
            Op::MoveCounters {
                max: u8::MAX,
                from: Target::MyBenchNamed("Team Rocket's "),
                to: Target::OppActive,
                repeat: false,
            },
        ]),
    );
    // Stunfisk: Paralyzing Crackle
    add(
        m,
        "stunfisk_paralyzes_and_discards_an_energy_on_heads",
        "Flip a coin. If heads, your opponent's Active Pokémon is now Paralyzed, and discard an Energy from that Pokémon.",
        attack(vec![
            Op::AttackDamage,
            Op::FlipOrStop,
            Op::Inflict(Special::Paralyzed, Target::OppActive),
            Op::DiscardEnergyFrom(Target::OppActive, Filter::Energy),
        ]),
    );
    // Stunfisk: Pouncing Trap
    add(
        m,
        "pouncing_trap_binds_now_and_adds_100_next_turn",
        "During your opponent's next turn, the Defending Pokémon can't retreat. During your next turn, the Defending Pokémon takes 100 more damage from attacks (after applying Weakness and Resistance).",
        attack(vec![
            Op::AttackDamage,
            Op::Mark {
                target: Target::OppActive,
                kind: MarkerKind::CantRetreat,
                when: When::OppNext,
            },
            Op::Mark {
                target: Target::OppActive,
                kind: MarkerKind::TakesMore(100),
                when: When::MyNext,
            },
        ]),
    );
    // Pinsir: Slow Crunch
    add(
        m,
        "slow_crunch_knocks_out_the_defender_at_the_end_of_their_next_turn",
        "Discard all Energy from this Pokémon. At the end of your opponent's next turn, the Defending Pokémon will be Knocked Out.",
        attack(vec![
            Op::AttackDamage,
            Op::DiscardAllEnergyThis,
            Op::Mark {
                target: Target::OppActive,
                kind: MarkerKind::KnockOutAtEnd,
                when: When::OppNext,
            },
        ]),
    );
    // Mega Zygarde ex: Nullifying Zero
    add(
        m,
        "nullifying_zero_flips_a_coin_for_each_of_their_pokemon",
        "For each of your opponent's Pokémon, flip a coin. If heads, this attack does 150 damage to that Pokémon. (Don't apply Weakness and Resistance for Benched Pokémon.)",
        attack(vec![Op::AttackDamage, Op::DamageFlipEach(150)]),
    );
    // Lilligant: Bemusing Aroma
    add(
        m,
        "bemusing_aroma_paralyzes_and_poisons_on_heads_confuses_on_tails",
        "Flip a coin. If heads, your opponent's Active Pokémon is now Paralyzed and Poisoned. If tails, your opponent's Active Pokémon is now Confused.",
        attack(vec![
            Op::AttackDamage,
            Op::FlipBranch { heads: 1, tails: 1 },
            Op::InflictTwo(Special::Paralyzed, Special::Poisoned),
            Op::Inflict(Special::Confused, Target::OppActive),
        ]),
    );
    // Paldean Tauros: Upthrusting Horns
    add(
        m,
        "upthrusting_horns_may_put_2_energy_of_a_stage_2_into_their_hand",
        "You may put 2 Energy attached to your opponent's Active Stage 2 Pokémon into their hand.",
        attack(vec![
            Op::AttackDamage,
            Op::StopUnless(Cond::OppActiveFits(Filter::Stage2)),
            Op::MayFor { bonus: 0, ops: 1 },
            Op::OppEnergyToHand(2),
        ]),
    );
    // Paldean Tauros: Blocking Stomp
    add(
        m,
        "blocking_stomp_stops_a_basic_defender_from_attacking",
        "If the Defending Pokémon is a Basic Pokémon, it can't attack during your opponent's next turn.",
        attack(vec![
            Op::AttackDamage,
            Op::StopUnless(Cond::OppActiveFits(Filter::BasicPokemon)),
            Op::Mark {
                target: Target::OppActive,
                kind: MarkerKind::CantAttack,
                when: When::OppNext,
            },
        ]),
    );
    // Tauros: Target Together
    add(
        m,
        "target_together_flips_a_coin_for_each_tauros_in_play",
        "Choose 1 of your opponent's Pokémon and flip a coin for each of your Pokémon in play that has \"Tauros\" in its name. This attack does 50 damage to the chosen Pokémon for each heads. (Don't apply Weakness and Resistance for Benched Pokémon.)",
        attack(vec![
            Op::AttackDamage,
            Op::DamageToFlips {
                amount: 50,
                per: Count::InPlayNamed("Tauros"),
            },
        ]),
    );
    // Great Tusk: Land Collapse
    add(
        m,
        "land_collapse_discards_more_after_an_ancient_supporter",
        "Discard the top card of your opponent's deck. If you played an Ancient Supporter card from your hand during this turn, discard 3 more cards in this way.",
        attack(vec![
            Op::AttackDamage,
            Op::MillOpp(1),
            Op::StopUnless(Cond::SupporterPlayedSubtype("Ancient")),
            Op::MillOpp(3),
        ]),
    );
    // Paldean Tauros: Raging Charge
    add(
        m,
        "raging_charge_counts_damaged_tauros",
        "This attack does 40 damage for each of your Pokémon that has \"Tauros\" in its name that has any damage counters on it.",
        attack(vec![
            Op::Times(Count::DamagedNamed("Tauros")),
            Op::AttackDamage,
        ]),
    );
    // Greninja ex: Stealthy Slash
    add(
        m,
        "stealthy_slash_damages_by_the_counters_on_the_chosen_pokemon",
        "This attack does 30 damage to 1 of your opponent's Pokémon for each damage counter on that Pokémon. (Don't apply Weakness and Resistance for Benched Pokémon.)",
        attack(vec![
            Op::AttackDamage,
            Op::DamageToByCounters(30, Target::OppAny),
        ]),
    );
    // Maractus: Lively Needles
    add(
        m,
        "lively_needles_after_a_heal_this_turn",
        "If this Pokémon was healed during this turn, this attack does 100 more damage.",
        attack(vec![
            Op::BonusDamage(100, Cond::ThisHealedThisTurn),
            Op::AttackDamage,
        ]),
    );
    // Archaludon ex: Metal Defender
    add(
        m,
        "metal_defender_removes_the_weakness_for_the_next_turn",
        "During your opponent's next turn, this Pokémon has no Weakness.",
        attack(vec![
            Op::AttackDamage,
            Op::Mark {
                target: Target::This,
                kind: MarkerKind::NoWeakness,
                when: When::OppNext,
            },
        ]),
    );
    // Comfey: Comforting Aroma
    add(
        m,
        "comforting_aroma_heals_one_benched_pokemon",
        "Heal 80 damage from 1 of your Benched Pokémon.",
        attack(vec![
            Op::AttackDamage,
            Op::Heal {
                amount: 80,
                target: Target::MyBench,
            },
        ]),
    );
    // Litwick: Brighten and Burn
    add(
        m,
        "brighten_and_burn_looks_at_the_top_card_and_may_discard_it",
        "Look at the top card of your deck. You may discard that card.",
        attack(vec![
            Op::AttackDamage,
            Op::StopUnless(Cond::DeckNotEmpty),
            Op::LookTop(1),
            Op::MayFor { bonus: 0, ops: 1 },
            Op::HeldToDiscard,
            Op::HeldToDeckTop,
        ]),
    );
    // Lampent: Spreading Light
    add(
        m,
        "spreading_light_and_flock_bench_named_pokemon",
        "Search your deck for up to 3 Lampent and put them onto your Bench. Then, shuffle your deck.",
        attack(vec![
            Op::AttackDamage,
            search(Zone::Deck, Filter::NamePrefix("Lampent"), 3, Dest::Bench),
            Op::ShuffleDeck,
        ]),
    );
    // Froakie: Flock
    add(
        m,
        "spreading_light_and_flock_bench_named_pokemon",
        "Search your deck for up to 2 Froakie and put them onto your Bench. Then, shuffle your deck.",
        attack(vec![
            Op::AttackDamage,
            search(Zone::Deck, Filter::NamePrefix("Froakie"), 2, Dest::Bench),
            Op::ShuffleDeck,
        ]),
    );
    // Ho-Oh: Sacred Breath
    add(
        m,
        "sacred_breath_discards_all_energy_then_heals_a_benched_pokemon",
        "Discard all Energy from this Pokémon. Heal all damage from 1 of your Benched Pokémon.",
        attack(vec![
            Op::AttackDamage,
            Op::DiscardAllEnergyThis,
            Op::HealChosen {
                amount: u16::MAX,
                target: Target::MyBench,
                recover: false,
                energy_to_hand: false,
            },
        ]),
    );
    // Whimsicott: Healing Fluff
    add(
        m,
        "healing_fluff_heals_all_damage_from_a_benched_pokemon",
        "Heal all damage from 1 of your Benched Pokémon.",
        attack(vec![
            Op::AttackDamage,
            Op::HealChosen {
                amount: u16::MAX,
                target: Target::MyBench,
                recover: false,
                energy_to_hand: false,
            },
        ]),
    );
    // Drifloon: Pull
    add(
        m,
        "pull_switches_a_benched_pokemon_in_on_heads",
        "Flip a coin. If heads, switch 1 of your opponent's Benched Pokémon with their Active Pokémon.",
        attack(vec![Op::AttackDamage, Op::FlipOrStop, Op::Gust]),
    );
    // Weavile: Retaliatory Claw
    add(
        m,
        "retaliatory_claw_needs_50_or_less_hp_left",
        "If this Pokémon's remaining HP is 50 or less, this attack does 170 more damage.",
        attack(vec![
            Op::BonusDamage(170, Cond::ThisHpAtMost(50)),
            Op::AttackDamage,
        ]),
    );
    // Leafeon ex: Moss Agate
    add(
        m,
        "moss_agate_heals_each_benched_pokemon",
        "Heal 100 damage from each of your Benched Pokémon.",
        attack(vec![
            Op::AttackDamage,
            Op::HealEach {
                amount: 100,
                target: Target::MyBench,
            },
        ]),
    );
    // Xerneas: Geonavigation
    add(
        m,
        "geonavigation_takes_up_to_two_stadiums",
        "Search your deck for up to 2 Stadium card, reveal them, and put them into your hand. Then, shuffle your deck.",
        attack(vec![
            Op::AttackDamage,
            search(Zone::Deck, Filter::Stadium, 2, Dest::Hand),
            Op::ShuffleDeck,
        ]),
    );
    // Dialga: Time Manipulation
    add(
        m,
        "time_manipulation_puts_two_chosen_cards_on_top_known_to_the_owner",
        "Search your deck for 2 cards, shuffle your deck, then put those cards on top of it in any order.",
        attack(vec![
            Op::AttackDamage,
            search(Zone::Deck, Filter::Any, 2, Dest::Held),
            Op::ShuffleDeck,
            Op::HeldBackInOrder(Who::Me),
        ]),
    );
    // Dialga: Reversed Clock
    add(
        m,
        "reversed_clock_shuffles_pokemon_and_basic_energy_from_the_discard_pile",
        "Shuffle up to 3 in any combination of Pokémon and Basic Energy cards from your discard pile into your deck.",
        attack(vec![
            Op::AttackDamage,
            Op::StopUnless(Cond::InZone(Zone::Discard, Filter::PokemonOrBasicEnergy)),
            search(Zone::Discard, Filter::PokemonOrBasicEnergy, 3, Dest::Held),
            Op::HeldIntoDeck,
            Op::ShuffleDeck,
        ]),
    );
    // Snorlax: But First, Food
    add(
        m,
        "but_first_food_attaches_from_hand_and_heals",
        "Attach an Energy card from your hand to this Pokémon. If you do, heal 60 damage from this Pokémon.",
        attack(vec![
            Op::AttackDamage,
            Op::AttachFromHand {
                max: 1,
                min: 1,
                filter: Filter::Energy,
                target: Target::This,
            },
            Op::HealAttached(60),
        ]),
    );
    // Snorlax: Gormandizer
    add(
        m,
        "gormandizer_attaches_basic_energy_per_heads",
        "Flip a coin until you get tails. Search your deck for an amount of Basic Energy up to the number of heads and attach it to this Pokémon. Then, shuffle your deck.",
        attack(vec![
            Op::FlipUntilTailsTimes,
            Op::AttackDamage,
            Op::AttachAnyTimes {
                zone: Zone::Deck,
                per: 1,
                filter: Filter::BasicEnergy,
                target: Target::This,
            },
            Op::ShuffleDeck,
        ]),
    );
    // Mega Greninja ex: Ninja Spinner. ponytail: asked even with no Water Energy to take, which
    // its Water cost rules out today; gate the MayFor if a cost changer ever removes Water.
    add(
        m,
        "ninja_spinner_returns_water_for_eighty",
        "You may put a Water Energy attached to this Pokémon into your hand and have this attack do 80 more damage.",
        attack(vec![
            Op::MayFor { bonus: 80, ops: 1 },
            Op::EnergyToHand(Filter::EnergyOfType(Water)),
            Op::AttackDamage,
        ]),
    );
    // Beedrill ex: Rumbling Bees ("Beedrill" and "Beedrill ex" are the only legal names it fits)
    add(
        m,
        "beedrill_ex_counts_beedrill_names",
        "This attack does 110 damage for each of your Beedrill and Beedrill ex in play.",
        attack(vec![
            Op::Times(Count::Pokemon(
                Target::MyAny,
                Filter::NamePrefix("Beedrill"),
            )),
            Op::AttackDamage,
        ]),
    );
    // Cofagrigus: Law of the Underworld
    add(
        m,
        "law_of_the_underworld_counters_on_ability_holders",
        "Put 6 damage counters on each Pokémon that has an Ability (both yours and your opponent's).",
        attack(vec![Op::AttackDamage, Op::CountersOnAbilities(6)]),
    );
    // Cofagrigus: Extended Damagriiigus
    add(
        m,
        "extended_damagriiigus_moves_all_counters",
        "Move all damage counters from 1 of your Benched Pokémon to 1 of your opponent's Pokémon.",
        attack(vec![
            Op::AttackDamage,
            // `max: u8::MAX` without `repeat` moves all of them.
            Op::MoveCounters {
                max: u8::MAX,
                from: Target::MyBench,
                to: Target::OppAny,
                repeat: false,
            },
        ]),
    );
    // Giratina: Chaos Crawler (the hook is `attack::blocker`)
    add(
        m,
        "chaos_crawler_blocks_next_turn",
        "During your opponent's next turn, prevent all damage from attacks done to this Pokémon. If 1 of your Pokémon used Chaos Crawler during your last turn, this attack can't be used.",
        attack(vec![
            Op::CantUseIf(&[Cond::UsedAttackLastTurn("Chaos Crawler")]),
            Op::AttackDamage,
            Op::Mark {
                target: Target::This,
                kind: MarkerKind::PreventDamage(None),
                when: When::OppNext,
            },
        ]),
    );
    // Mega Eelektross ex: Split Bomb
    add(
        m,
        "mega_eelektross_hits_two_for_sixty",
        "This attack does 60 damage to each of 2 of your opponent's Pokémon. (Don't apply Weakness and Resistance for Benched Pokémon.)",
        attack(vec![
            Op::AttackDamage,
            Op::DamageTo {
                amount: 60,
                targets: 2,
                target: Target::OppAny,
            },
        ]),
    );
    // Mega Eelektross ex: Disaster Shock. ponytail: asked even with fewer than 2 Lightning Energy
    // cards, which its L L L cost rules out today; gate the MayFor if a cost changer ever does not.
    add(
        m,
        "mega_eelektross_may_paralyze",
        "You may discard 2 Lightning Energy from this Pokémon and make your opponent's Active Pokémon Paralyzed.",
        attack(vec![
            Op::AttackDamage,
            Op::MayFor { bonus: 0, ops: 2 },
            Op::DiscardEnergyThis {
                count: 2,
                filter: Filter::EnergyOfType(Lightning),
            },
            Op::Inflict(Special::Paralyzed, Target::OppActive),
        ]),
    );
    // Team Rocket's Sneasel: Strike the Sleeper
    add(
        m,
        "team_rocket_sneasel_snipes_per_counter",
        "This attack does 20 damage to 1 of your opponent's Benched Pokémon for each damage counter on that Pokémon. (Don't apply Weakness and Resistance for Benched Pokémon.)",
        attack(vec![
            Op::AttackDamage,
            Op::DamageToByCounters(20, Target::OppBench),
        ]),
    );
    // Terapagos ex: Unified Beatdown (the hook is `attack::blocker`)
    add(
        m,
        "unified_beatdown_counts_bench_not_turn_one_second",
        "If you go second, you can't use this attack during your first turn. This attack does 30 damage for each of your Benched Pokémon.",
        attack(vec![
            Op::CantUseIf(&[Cond::WentSecond, Cond::MyFirstTurn]),
            Op::Times(Count::Benched(Who::Me)),
            Op::AttackDamage,
        ]),
    );
    // Terapagos ex: Crown Opal
    add(
        m,
        "crown_opal_blocks_basic_non_colorless",
        "During your opponent's next turn, prevent all damage done to this Pokémon by attacks from Basic non-Colorless Pokémon.",
        attack(vec![
            Op::AttackDamage,
            Op::Mark {
                target: Target::This,
                kind: MarkerKind::PreventDamageFromBasicNonColorless,
                when: When::OppNext,
            },
        ]),
    );
    // Groudon: Brutal Lands
    add(
        m,
        "legendary_stadium_bonus_and_bench_hit",
        "If a Stadium that has \"Legendary\" in its name is in play, this attack does 170 more damage.",
        attack(vec![
            Op::BonusDamage(170, Cond::StadiumNamed("Legendary")),
            Op::AttackDamage,
        ]),
    );
    // Kyogre: Brutal Whirlpool
    add(
        m,
        "legendary_stadium_bonus_and_bench_hit",
        "If a Stadium that has \"Legendary\" in its name is in play, this attack also does 50 damage to each of your opponent's Benched Pokémon. (Don't apply Weakness and Resistance for Benched Pokémon.)",
        attack(vec![
            Op::AttackDamage,
            Op::StopUnless(Cond::StadiumNamed("Legendary")),
            Op::DamageEach {
                amount: 50,
                target: Target::OppBench,
            },
        ]),
    );
    // Jolteon ex: Flashing Spear
    add(
        m,
        "flashing_spear_discards_basic_from_bench",
        "You may discard up to 2 Basic Energy from your Benched Pokémon. This attack does 90 more damage for each card you discarded in this way.",
        attack(vec![
            Op::MayDiscardBenchEnergy {
                max: 2,
                per: 90,
                filter: Filter::BasicEnergy,
            },
            Op::AttackDamage,
        ]),
    );
    // Mega Abomasnow ex: Hammer-lanche
    add(
        m,
        "discard_top_counts_matching_cards",
        "Discard the top 6 cards of your deck, and this attack does 100 damage for each Basic Water Energy card that you discarded in this way.",
        attack(vec![
            Op::DiscardTopTimes(6, Filter::BasicEnergyOfType(Water)),
            Op::AttackDamage,
        ]),
    );
    // Avalugg: Iceberg Breaker
    add(
        m,
        "discard_top_counts_matching_cards",
        "Discard the top 6 cards of your deck, and this attack does 60 damage for each Basic Water Energy card you discarded in this way.",
        attack(vec![
            Op::DiscardTopTimes(6, Filter::BasicEnergyOfType(Water)),
            Op::AttackDamage,
        ]),
    );
    // Quagsire: Drenched Headbutt
    add(
        m,
        "discard_top_counts_matching_cards",
        "Discard the top 3 cards of your deck. This attack does 80 damage for each Energy card you discarded in this way.",
        attack(vec![
            Op::DiscardTopTimes(3, Filter::Energy),
            Op::AttackDamage,
        ]),
    );
    // Misty's Gyarados: Splashing Panic
    add(
        m,
        "discard_top_counts_matching_cards",
        "Discard the top 7 cards of your deck, and this attack does 70 damage for each Misty's Pokémon that you discarded in this way.",
        attack(vec![
            Op::DiscardTopTimes(7, MISTYS_POKEMON),
            Op::AttackDamage,
        ]),
    );
    // Mega Charizard X ex: Inferno X
    add(
        m,
        "inferno_x_discards_fire_from_any",
        "Discard any amount of Fire Energy from among your Pokémon, and this attack does 90 damage for each card you discarded in this way.",
        attack(vec![
            Op::MayDiscardEnergyFromMine(Filter::EnergyOfType(Fire)),
            Op::AttackDamage,
        ]),
    );
    // Mega Diancie ex: Garland Ray
    add(
        m,
        "garland_ray_discards_up_to_two",
        "Discard up to 2 Energy cards from this Pokémon, and this attack does 120 damage for each card you discarded in this way.",
        attack(vec![
            Op::MayDiscardEnergyThis {
                max: 2,
                filter: Filter::Energy,
            },
            Op::AttackDamage,
        ]),
    );
    // Mega Mawile ex: Huge Bite (the 260 printed damage becomes 30 by taking 230 off when the
    // opponent's Active has damage counters; bonuses and Weakness count from 30)
    add(
        m,
        "huge_bite_base_thirty_on_damaged",
        "If your opponent's Active Pokémon already has any damage counters on it, this attack's base damage is 30.",
        attack(vec![
            Op::LessPer(230, Count::Damaged(Target::OppActive)),
            Op::AttackDamage,
        ]),
    );
    // Okidogi ex: Poisonous Musculature
    add(
        m,
        "poisonous_musculature_attaches_and_poisons",
        "Search your deck for up to 2 Basic Darkness Energy cards and attach them to this Pokémon. Then, shuffle your deck. If you attached Energy to a Pokémon in this way, this Pokémon is now Poisoned.",
        attack(vec![
            Op::AttackDamage,
            Op::AttachAny {
                zone: Zone::Deck,
                max: 2,
                min: 0,
                filter: Filter::BasicEnergyOfType(Darkness),
                target: Target::This,
            },
            Op::ShuffleDeck,
            Op::StopUnless(Cond::AttachedToActive),
            Op::Inflict(Special::Poisoned, Target::This),
        ]),
    );
    // Okidogi ex: Chain-Crazed
    add(
        m,
        "chain_crazed_poisoned_bonus",
        "If this Pokémon is Poisoned, this attack does 130 more damage.",
        attack(vec![
            Op::BonusDamage(130, Cond::ThisAffected(Some(Special::Poisoned))),
            Op::AttackDamage,
        ]),
    );
    // Raikou ex: Thunder-Clad (the hook is `attack::blocker`)
    add(
        m,
        "thunder_clad_works_on_first_turn",
        "If you go first, you can use this attack during your first turn. Search your deck for an Energy card and attach it to this Pokémon. Then, shuffle your deck.",
        attack(vec![
            Op::AttackFirstTurn,
            Op::AttackDamage,
            Op::AttachAny {
                zone: Zone::Deck,
                max: 1,
                min: 0,
                filter: Filter::Energy,
                target: Target::This,
            },
            Op::ShuffleDeck,
        ]),
    );
    // Sableye: Cocky Claw
    add(
        m,
        "cocky_claw_needs_stage_two_darkness_bench",
        "If you have any Stage 2 Darkness Pokémon on your Bench, this attack does 70 more damage.",
        attack(vec![
            Op::BonusDamage(
                70,
                Cond::CountAtLeast(
                    Count::Pokemon(Target::MyBenchOfType(Darkness), Filter::Stage2),
                    1,
                ),
            ),
            Op::AttackDamage,
        ]),
    );
    // Sylveon ex: Colorful Harmony
    add(
        m,
        "colorful_harmony_counts_basic_types",
        "This attack does 50 damage for each type of Basic Energy attached to all of your Pokémon.",
        attack(vec![
            Op::Times(Count::BasicEnergyTypes(Target::MyAny)),
            Op::AttackDamage,
        ]),
    );
    // Clefable: Metronome; Zoroark: Foul Play
    add(
        m,
        "metronome_copies_opponent_attack",
        "Choose 1 of your opponent's Active Pokémon's attacks and use it as this attack.",
        attack(vec![
            Op::AttackDamage,
            Op::CopyOppActiveAttack(Filter::Pokemon),
        ]),
    );
    // Ethan's Sudowoodo: Try to Imitate
    add(
        m,
        "try_to_imitate_copies_on_heads",
        "Flip a coin. If heads, choose 1 of your opponent's Active Pokémon's attacks and use it as this attack.",
        attack(vec![
            Op::AttackDamage,
            Op::FlipOrStop,
            Op::CopyOppActiveAttack(Filter::Pokemon),
        ]),
    );
    // N's Vanilluxe: Snow Coating
    add(
        m,
        "snow_coating_doubles_each_opponent",
        "Double the number of damage counters on each of your opponent's Pokémon.",
        attack(vec![
            Op::AttackDamage,
            Op::MultiplyCountersEach {
                factor: 2,
                target: Target::OppAny,
            },
        ]),
    );
    // Sableye DLR 60: Lure Out
    add(
        m,
        "lure_out_benches_basics_from_opponent_top",
        "Reveal the top 5 cards of your opponent's deck. You may choose any number of Basic Pokémon you find there and put those Pokémon onto their Bench. Your opponent shuffles the other cards back into their deck.",
        attack(vec![
            Op::AttackDamage,
            Op::RevealOppTop(5),
            Op::HeldBasicsToOppBench,
            Op::HeldIntoOppDeck,
        ]),
    );
    // Sableye TEF 107: Damage Collection
    add(
        m,
        "damage_collection_moves_to_active",
        "You may move any number of damage counters from your opponent's Benched Pokémon to their Active Pokémon.",
        attack(vec![
            Op::AttackDamage,
            Op::MoveCounters {
                max: u8::MAX,
                from: Target::OppBench,
                to: Target::OppActive,
                repeat: true,
            },
        ]),
    );
    // Sylveon ex: Angelite (the hook is `attack::blocker`)
    add(
        m,
        "angelite_shuffles_two_benched",
        "Choose 2 of your opponent's Benched Pokémon. Shuffle those Pokémon and all attached cards into your opponent's deck. If 1 of your Pokémon used Angelite during your last turn, this attack can't be used.",
        attack(vec![
            Op::CantUseIf(&[Cond::UsedAttackLastTurn("Angelite")]),
            Op::AttackDamage,
            Op::ShuffleOppBenchedIntoDeck,
            Op::ShuffleOppBenchedIntoDeck,
        ]),
    );
    // Team Rocket's Crobat ex: Assassin's Return
    add(
        m,
        "assassins_return_puts_crobat_in_hand",
        "You may put this Pokémon into your hand. (Discard all cards attached to this Pokémon.)",
        attack(vec![
            Op::AttackDamage,
            Op::MayFor { bonus: 0, ops: 2 },
            Op::DiscardAttached {
                target: Target::MyActive,
                filter: Filter::Any,
            },
            Op::ReturnThisToHand,
        ]),
    );
    // Ting-Lu: Ground Crasher
    add(
        m,
        "ground_crasher_hits_bench_and_discards_stadium",
        "If a Stadium is in play, this attack also does 30 damage to each of your opponent's Benched Pokémon, and discard that Stadium. (Don't apply Weakness and Resistance for Benched Pokémon.)",
        attack(vec![
            Op::AttackDamage,
            Op::StopUnless(Cond::StadiumInPlay),
            Op::DamageEach {
                amount: 30,
                target: Target::OppBench,
            },
            Op::DiscardStadium,
        ]),
    );
    // Yanmega ex: Jet Cyclone
    add(
        m,
        "jet_cyclone_moves_three_to_one",
        "Move 3 Energy from this Pokémon to 1 of your Benched Pokémon.",
        attack(vec![
            Op::AttackDamage,
            Op::MoveEnergyToOne {
                n: 3,
                to: Target::MyBench,
            },
        ]),
    );
    // Seismitoad: Quaking Fist (the hook is `turn::trainer_coin_stops`)
    add(
        m,
        "quaking_fist_trainer_coin",
        "During your opponent's next turn, whenever they try to use a Trainer card from their hand, they flip a coin. If tails, your opponent discards that Trainer card instead of using it.",
        attack(vec![Op::AttackDamage, Op::TrainerCoinNextTurn]),
    );
    // Technical Machine: Fluorite (the Tool's rule is in tools.rs)
    add(
        m,
        "fluorite_discards_energy_and_heals_every_tera_pokemon",
        "Discard all Energy from this Pokémon, and heal all damage from each of your Tera Pokémon.",
        attack(vec![
            Op::AttackDamage,
            Op::DiscardAllEnergyThis,
            Op::HealEach {
                amount: u16::MAX,
                target: Target::MySubtype("Tera"),
            },
        ]),
    );
    // Durant
    add(
        m,
        "bite_together_needs_a_named_pokemon_on_the_bench",
        "If Durant is on your Bench, this attack does 20 more damage.",
        attack(vec![
            Op::BonusDamage(
                20,
                Cond::CountAtLeast(
                    Count::Pokemon(Target::MyBench, Filter::NamePrefix("Durant")),
                    1,
                ),
            ),
            Op::AttackDamage,
        ]),
    );
    // Mightyena
    add(
        m,
        "hunting_pack_needs_a_named_pokemon_on_the_bench",
        "If Mightyena is on your Bench, this attack does 90 more damage.",
        attack(vec![
            Op::BonusDamage(
                90,
                Cond::CountAtLeast(
                    Count::Pokemon(Target::MyBench, Filter::NamePrefix("Mightyena")),
                    1,
                ),
            ),
            Op::AttackDamage,
        ]),
    );
    // Serperior: Solar Coiling
    add(
        m,
        "solar_coiling_needs_rosas_encouragement_in_the_discard",
        "If Rosa's Encouragement is in your discard pile, this attack does 150 more damage.",
        attack(vec![
            Op::BonusDamage(
                150,
                Cond::InZone(Zone::Discard, Filter::NamePrefix("Rosa's Encouragement")),
            ),
            Op::AttackDamage,
        ]),
    );
    // Ethan's Pinsir: Rallying Horn
    add(
        m,
        "rallying_horn_needs_an_ethans_pokemon_ko_by_attack",
        "If any of your Ethan's Pokémon were Knocked Out by damage from an attack during your opponent's last turn, this attack does 100 more damage.",
        attack(vec![
            Op::BonusDamage(100, Cond::KoNamedByAttackLastTurn("Ethan's ")),
            Op::AttackDamage,
        ]),
    );
    // Vikavolt: Giga Railgun
    add(
        m,
        "giga_railgun_needs_voltaic_energy",
        "If this Pokémon has no Voltaic Lightning Energy attached, this attack does nothing.",
        attack(vec![
            Op::StopUnless(Cond::CountAtLeast(
                Count::HasEnergy(Target::This, Filter::NamePrefix("Voltaic Lightning Energy")),
                1,
            )),
            Op::AttackDamage,
        ]),
    );
    // Falinks
    add(
        m,
        "all_out_attack_needs_form_ranks_last_turn",
        "If this Pokémon used Form Ranks during your last turn, this attack does 90 more damage.",
        attack(vec![
            Op::BonusDamage(90, Cond::UsedAttackLastTurn("Form Ranks")),
            Op::AttackDamage,
        ]),
    );
    // Weezing
    add(
        m,
        "crazy_blast_needs_pervasive_gas_last_turn",
        "If this Pokémon used Pervasive Gas during your last turn, this attack does 120 more damage.",
        attack(vec![
            Op::BonusDamage(120, Cond::UsedAttackLastTurn("Pervasive Gas")),
            Op::AttackDamage,
        ]),
    );
    // Togedemaru ex
    add(
        m,
        "spiky_rolling_needs_itself_last_turn",
        "If this Pokémon used Spiky Rolling during your last turn, this attack does 80 more damage.",
        attack(vec![
            Op::BonusDamage(80, Cond::UsedAttackLastTurn("Spiky Rolling")),
            Op::AttackDamage,
        ]),
    );
    // Leavanny: Healing Wrapping
    add(
        m,
        "healing_wrapping_heals_each_basic",
        "Heal 100 damage from each of your Basic Pokémon.",
        attack(vec![
            Op::AttackDamage,
            Op::HealEach {
                amount: 100,
                target: Target::MyBasic,
            },
        ]),
    );
    // Meloetta: Soothing Melody
    add(
        m,
        "soothing_melody_heals_a_benched_psychic_pokemon",
        "Heal 120 damage from 1 of your Benched Psychic Pokémon.",
        attack(vec![
            Op::AttackDamage,
            Op::HealChosen {
                amount: 120,
                target: Target::MyBenchOfType(Psychic),
                recover: false,
                energy_to_hand: false,
            },
        ]),
    );
    // Mega Floette ex: Gentle Light
    add(
        m,
        "gentle_light_heals_every_pokemon",
        "Heal 30 damage from each Pokémon (both yours and your opponent's).",
        attack(vec![
            Op::AttackDamage,
            Op::HealEach {
                amount: 30,
                target: Target::Any,
            },
        ]),
    );
    // Grafaiai: Miraculous Paint
    add(
        m,
        "miraculous_paint_chooses_a_special_condition_on_heads",
        "Flip a coin. If heads, choose a Special Condition. Your opponent's Active Pokémon is now affected by that Special Condition.",
        attack(vec![
            Op::AttackDamage,
            Op::FlipOrStop,
            Op::ChooseMode(5),
            Op::Inflict(Special::Poisoned, Target::OppActive),
            Op::Inflict(Special::Burned, Target::OppActive),
            Op::Inflict(Special::Asleep, Target::OppActive),
            Op::Inflict(Special::Confused, Target::OppActive),
            Op::Inflict(Special::Paralyzed, Target::OppActive),
        ]),
    );
    // Pikachu: Charge-Up Dash (a literal: the template guard reads "flip until tails" as an "x" attack)
    add(
        m,
        "charge_up_dash_attaches_basic_energy_per_heads",
        "Flip a coin until you get tails. Search your deck for an amount of Basic Lightning Energy up to the number of heads and attach it to this Pokémon. Then, shuffle your deck.",
        attack(vec![
            Op::FlipUntilTailsTimes,
            Op::AttackDamage,
            Op::AttachAnyTimes {
                zone: Zone::Deck,
                per: 1,
                filter: Filter::BasicEnergyOfType(Lightning),
                target: Target::This,
            },
            Op::ShuffleDeck,
        ]),
    );
    // Sandy Shocks: Magnetic Burst
    add(
        m,
        "magnetic_burst_counts_energy_in_play_and_skips_weakness",
        "If you have 3 or more Energy in play, this attack does 70 more damage. This attack's damage isn't affected by Weakness.",
        attack(vec![
            Op::BonusDamage(
                70,
                Cond::CountAtLeast(Count::Energy(Target::MyAny, Filter::Energy), 3),
            ),
            Op::Ignore(Ignore::Weakness),
            Op::AttackDamage,
        ]),
    );
    // Espurr: Buddy Attack
    add(
        m,
        "buddy_attack_needs_emma_played_this_turn",
        "If you played Emma from your hand during this turn, this attack does 60 more damage.",
        attack(vec![
            Op::BonusDamage(60, Cond::SupporterPlayed("Emma")),
            Op::AttackDamage,
        ]),
    );
    // Hippowdon: Twister Spewing
    add(
        m,
        "twister_spewing_mills_three_after_tarragon",
        "If you played Tarragon from your hand during this turn, discard the top 3 cards of your opponent's deck.",
        attack(vec![
            Op::AttackDamage,
            Op::StopUnless(Cond::SupporterPlayed("Tarragon")),
            Op::MillOpp(3),
        ]),
    );
    // Iron Valiant: Majestic Sword
    add(
        m,
        "majestic_sword_needs_a_future_supporter_played_this_turn",
        "If you played a Future Supporter card from your hand during this turn, this attack does 100 more damage.",
        attack(vec![
            Op::BonusDamage(100, Cond::SupporterPlayedSubtype("Future")),
            Op::AttackDamage,
        ]),
    );
    // Zarude: Shadowy Whip
    add(
        m,
        "shadowy_whip_counts_shadowy_darkness_energy_on_the_bench",
        "If your Benched Pokémon have any Shadowy Darkness Energy attached, this attack does 70 more damage.",
        attack(vec![
            Op::BonusDamage(
                70,
                Cond::CountAtLeast(
                    Count::HasEnergy(
                        Target::MyBench,
                        Filter::NamePrefix("Shadowy Darkness Energy"),
                    ),
                    1,
                ),
            ),
            Op::AttackDamage,
        ]),
    );
    // Eldegoss: Breezy Gift
    add(
        m,
        "breezy_gift_shuffles_eldegoss_into_the_deck_and_takes_three_cards",
        "Put this Pokémon and all attached cards into your deck. If you do, search your deck for up to 3 cards and put them into your hand. Then, shuffle your deck.",
        attack(vec![
            Op::AttackDamage,
            Op::ShuffleThisIntoDeck,
            search(Zone::Deck, Filter::Any, 3, Dest::Hand),
            Op::ShuffleDeck,
        ]),
    );
    // Ninetales: Nine-Tailed Transfer
    add(
        m,
        "nine_tailed_transfer_moves_all_counters_from_a_benched_pokemon",
        "Move all damage counters from 1 of your Benched Pokémon to your opponent's Active Pokémon.",
        attack(vec![
            Op::AttackDamage,
            // `max: u8::MAX` without `repeat` moves all of them.
            Op::MoveCounters {
                max: u8::MAX,
                from: Target::MyBench,
                to: Target::OppActive,
                repeat: false,
            },
        ]),
    );
    // Castform Sunny Form: Sunny Assist
    add(
        m,
        "sunny_assist_moves_all_energy_to_a_chosen_benched_pokemon",
        "Move all Energy from this Pokémon to 1 of your Benched Pokémon.",
        attack(vec![
            Op::AttackDamage,
            Op::MoveEnergyToOne {
                n: u8::MAX,
                to: Target::MyBench,
            },
        ]),
    );

    // Lugia ex: Hyper Whirlpool. The coins come after the damage: it is printed, not per heads.
    add(
        m,
        "hyper_whirlpool_discards_an_energy_per_heads",
        "Flip a coin until you get tails. For each heads, discard an Energy from your opponent's Active Pokémon.",
        attack(vec![
            Op::AttackDamage,
            Op::FlipUntilTailsHeads,
            Op::DiscardEnergyFromTimes(Target::OppActive, Filter::Energy),
        ]),
    );
    // Gholdengo: All-You-Can-Grab. The deck is shuffled also after no heads.
    add(
        m,
        "all_you_can_grab_searches_a_card_per_heads",
        "Flip a coin until you get tails. Search your deck for a number of cards up to the number of heads and put them into your hand. Then, shuffle your deck.",
        attack(vec![
            Op::FlipUntilTailsTimes,
            Op::AttackDamage,
            Op::SearchTimes {
                filter: Filter::Any,
                dest: Dest::Hand,
            },
            Op::ShuffleDeck,
        ]),
    );
    // Alolan Exeggutor ex: Swinging Sphene (each coin result is one op)
    add(
        m,
        "swinging_sphene_knocks_out_a_basic_pokemon_by_coin",
        "Flip a coin. If heads, Knock Out your opponent's Active Basic Pokémon. If tails, Knock Out 1 of your opponent's Benched Basic Pokémon.",
        attack(vec![
            Op::AttackDamage,
            Op::FlipBranch { heads: 1, tails: 1 },
            Op::KnockOut(Target::OppActiveBasic),
            Op::KnockOutChosen(Target::OppBenchBasic),
        ]),
    );
    // Shiftry: Reversing Gust
    add(
        m,
        "reversing_gust_shuffles_a_chosen_pokemon_into_their_deck",
        "Flip a coin. If heads, choose 1 of your opponent's Pokémon. Shuffle that Pokémon and all attached cards into their deck.",
        attack(vec![
            Op::AttackDamage,
            Op::FlipOrStop,
            Op::ShuffleOppIntoDeck(Target::OppAny),
        ]),
    );
    // Ditto: Surprisingly Transform
    add(
        m,
        "surprisingly_transform_swaps_ditto_for_a_searched_pokemon",
        "Flip a coin. If heads, search your deck for a Pokémon and switch it with this Pokémon. Any attached cards, damage counters, Special Conditions, turns in play, and any other effects remain on the new Pokémon. If you switched a Pokémon in this way, put this card into your deck. Then, shuffle your deck.",
        attack(vec![
            Op::AttackDamage,
            Op::FlipOrStop,
            search(Zone::Deck, Filter::Pokemon, 1, Dest::Held),
            Op::SwapThisWithHeld,
            Op::ShuffleDeck,
        ]),
    );
    // Floragato: Magical Leaf
    add(
        m,
        "magical_leaf_heals_thirty_on_heads",
        "Flip a coin. If heads, this attack does 30 more damage, and heal 30 damage from this Pokémon.",
        attack(vec![
            Op::FlipCoins { coins: 1, per: 30 },
            Op::AttackDamage,
            Op::StopUnless(Cond::BonusAdded),
            Op::Heal {
                amount: 30,
                target: Target::This,
            },
        ]),
    );
    // Scream Tail: Supportive Singing
    add(
        m,
        "supportive_singing_heals_a_benched_ancient_pokemon",
        "Heal 100 damage from 1 of your Benched Ancient Pokémon.",
        attack(vec![
            Op::AttackDamage,
            Op::HealChosen {
                amount: 100,
                target: Target::MyBenchSubtype("Ancient"),
                recover: false,
                energy_to_hand: false,
            },
        ]),
    );
    // Koraidon: Unrelenting Onslaught
    add(
        m,
        "unrelenting_onslaught_after_another_ancient_attacked",
        "If 1 of your other Ancient Pokémon used an attack during your last turn, this attack does 150 more damage.",
        attack(vec![
            Op::BonusDamage(
                150,
                Cond::OtherAttackedLastTurn(Filter::HasSubtype("Ancient")),
            ),
            Op::AttackDamage,
        ]),
    );
    // Metagross: Conjoined Beams
    add(
        m,
        "conjoined_beams_needs_beldum_and_metang_on_the_bench",
        "If Beldum and Metang are on your Bench, this attack does 150 more damage.",
        attack(vec![
            Op::BonusDamage(
                150,
                Cond::All(&[
                    Cond::CountAtLeast(BENCHED_BELDUM, 1),
                    Cond::CountAtLeast(BENCHED_METANG, 1),
                ]),
            ),
            Op::AttackDamage,
        ]),
    );
    // Team Rocket's Nidoqueen: Love Impact
    add(
        m,
        "love_impact_counts_nidoking_anywhere_in_the_name",
        "If a Pokémon that has \"Nidoking\" in its name is on your Bench, this attack does 120 more damage.",
        attack(vec![
            Op::BonusDamage(
                120,
                Cond::CountAtLeast(
                    Count::Pokemon(Target::MyBench, Filter::NameContains("Nidoking")),
                    1,
                ),
            ),
            Op::AttackDamage,
        ]),
    );
    // Drampa: Raging Cannon
    add(
        m,
        "raging_cannon_needs_every_benched_pokemon_damaged",
        "If all of your Benched Pokémon have at least 1 damage counter on them, this attack does 120 more damage.",
        attack(vec![
            Op::BonusDamage(120, Cond::AllBenchDamaged),
            Op::AttackDamage,
        ]),
    );
    // Marowak: Bone Vengeance
    add(
        m,
        "bone_vengeance_needs_a_damaged_benched_cubone",
        "If any of your Benched Cubone have any damage counters on them, this attack does 120 more damage.",
        attack(vec![
            Op::BonusDamage(
                120,
                Cond::CountAtLeast(
                    Count::Pokemon(Target::MyBenchDamaged, Filter::NamePrefix("Cubone")),
                    1,
                ),
            ),
            Op::AttackDamage,
        ]),
    );
    // Pangoro: Master's Punch
    add(
        m,
        "masters_punch_needs_a_damaged_benched_pancham",
        "If any of your Benched Pancham have any damage counters on them, this attack does 120 more damage.",
        attack(vec![
            Op::BonusDamage(
                120,
                Cond::CountAtLeast(
                    Count::Pokemon(Target::MyBenchDamaged, Filter::NamePrefix("Pancham")),
                    1,
                ),
            ),
            Op::AttackDamage,
        ]),
    );
    // Gholdengo: Strike It Rich
    add(
        m,
        "strike_it_rich_adds_90_after_evolving_from_gimmighoul",
        "If this Pokémon evolved from Gimmighoul during this turn, this attack does 90 more damage.",
        attack(evolved_bonus("Gimmighoul", 90)),
    );
    // Magnezone: Upper Spark
    add(
        m,
        "upper_spark_adds_120_after_evolving_from_magneton_not_with_rare_candy",
        "If this Pokémon evolved from Magneton during this turn, this attack does 120 more damage.",
        attack(evolved_bonus("Magneton", 120)),
    );
    // Misty's Starmie: Abrupt Flash
    add(
        m,
        "abrupt_flash_adds_80_after_evolving_from_misty_staryu",
        "If this Pokémon evolved from Misty's Staryu during this turn, this attack does 80 more damage.",
        attack(evolved_bonus("Misty's Staryu", 80)),
    );
    // Kilowattrel: Raid
    add(
        m,
        "raid_adds_90_after_evolving_from_wattrel",
        "If this Pokémon evolved from Wattrel during this turn, this attack does 90 more damage.",
        attack(evolved_bonus("Wattrel", 90)),
    );
    // Crawdaunt: Cutting Riposte (the hook is `passive::attack_cost`)
    add(
        m,
        "cutting_riposte_costs_only_darkness_while_damaged",
        "If this Pokémon has any damage counters on it, this attack can be used for Darkness.",
        attack(vec![
            Op::AttackDamage,
            Op::CostIfDamaged(EnergyType::Darkness),
        ]),
    );
    // Grapploct: Raging Tentacles (the hook is `passive::attack_cost`)
    add(
        m,
        "raging_tentacles_costs_only_fighting_while_damaged",
        "If this Pokémon has any damage counters on it, this attack can be used for Fighting.",
        attack(vec![
            Op::AttackDamage,
            Op::CostIfDamaged(EnergyType::Fighting),
        ]),
    );
    // Larry's Staraptor: Facade
    add(
        m,
        "facade_adds_100_while_burned_or_poisoned",
        "If this Pokémon is Burned or Poisoned, this attack does 100 more damage.",
        attack(vec![
            Op::BonusDamage(
                100,
                Cond::AnyOf(&[
                    Cond::ThisAffected(Some(Special::Burned)),
                    Cond::ThisAffected(Some(Special::Poisoned)),
                ]),
            ),
            Op::AttackDamage,
        ]),
    );
    // Thievul: Skill Thief
    add(
        m,
        "skill_thief_copies_any_attack_of_theirs_when_the_hand_is_empty",
        "If you have no cards in your hand, choose an attack from 1 of your opponent's Pokémon in play and use it as this attack.",
        attack(vec![
            Op::StopUnless(Cond::CountAtMost(Count::Hand(Who::Me), 0)),
            Op::AttackDamage,
            Op::CopyOppAnyAttack,
        ]),
    );
    // Boldore: Smack Down
    add(
        m,
        "smack_down_adds_50_against_fighting_resistance",
        "If your opponent's Active Pokémon has Fighting Resistance, this attack does 50 more damage.",
        attack(vec![
            Op::BonusDamage(
                50,
                Cond::OppActiveFits(Filter::ResistanceTo(EnergyType::Fighting)),
            ),
            Op::AttackDamage,
        ]),
    );
    // Claydol: Devolution Ray
    add(
        m,
        "devolution_ray_puts_the_highest_stage_card_in_their_hand",
        "If your opponent's Active Pokémon is an evolved Pokémon, devolve it by putting the highest Stage Evolution card on it into your opponent's hand.",
        attack(vec![
            Op::AttackDamage,
            Op::StopUnless(Cond::OppActiveFits(Filter::Evolution)),
            Op::DevolveToHand(Target::OppActive),
        ]),
    );
    // Glaceon ex: Euclase
    add(
        m,
        "euclase_knocks_out_a_chosen_pokemon_with_exactly_6_damage_counters",
        "Knock Out 1 of your opponent's Pokémon that has exactly 6 damage counters on it.",
        attack(vec![
            Op::AttackDamage,
            Op::KnockOutChosen(Target::OppCounters(6)),
        ]),
    );
    // Yveltal ex: Soul Destroyer
    add(
        m,
        "soul_destroyer_knocks_out_each_pokemon_with_50_hp_or_less_left",
        "Knock Out each of your opponent's Pokémon that has 50 HP or less remaining.",
        attack(vec![Op::AttackDamage, Op::KnockOutEachHpAtMost(50)]),
    );
    // Team Rocket's Blipbug: Searching Eyes
    add(
        m,
        "searching_eyes_shows_the_chosen_prize_card_to_its_owner_only",
        "Look at 1 of your opponent's face-down Prize cards.",
        attack(vec![Op::AttackDamage, Op::LookOppPrize]),
    );
    // Iron Valiant: Calculation
    add(
        m,
        "calculation_puts_the_top_four_back_in_any_order",
        "Look at the top 4 cards of your deck and put them back in any order.",
        attack(vec![
            Op::AttackDamage,
            Op::StopUnless(Cond::DeckNotEmpty),
            Op::LookTop(4),
            Op::HeldBackInOrder(Who::Me),
        ]),
    );
    // Inkay: Mischievous Tentacles
    add(
        m,
        "mischievous_tentacles_looks_at_the_top_card_and_may_shuffle_their_deck",
        "Look at the top card of your opponent's deck. You may have your opponent shuffle their deck.",
        attack(vec![
            Op::AttackDamage,
            Op::StopUnless(Cond::CountAtLeast(
                Count::InZone(Who::Opp, Zone::Deck, Filter::Any),
                1,
            )),
            Op::LookOppTop(1),
            // Yes shuffles it into their deck; Done skips that, and the card goes back on top.
            Op::MayFor { bonus: 0, ops: 1 },
            Op::HeldIntoOppDeck,
            Op::HeldBackInOrder(Who::Opp),
        ]),
    );
    // Kilowattrel: Storm Bolt
    add(
        m,
        "storm_bolt_moves_all_energy_to_the_bench_in_any_way",
        "Move all Energy from this Pokémon to your Benched Pokémon in any way you like.",
        attack(vec![
            Op::AttackDamage,
            Op::StopUnless(Cond::HasTarget(Target::MyBench)),
            Op::MoveEnergySpreadToBench,
        ]),
    );
    // Flutter Mane: Perplexing Transfer
    add(
        m,
        "perplexing_transfer_moves_all_counters_from_a_benched_ancient_pokemon",
        "Move all damage counters from 1 of your Benched Ancient Pokémon to your opponent's Active Pokémon.",
        attack(vec![
            Op::AttackDamage,
            // `max: u8::MAX` without `repeat` moves all of them.
            Op::MoveCounters {
                max: u8::MAX,
                from: Target::MyBenchSubtype("Ancient"),
                to: Target::OppActive,
                repeat: false,
            },
        ]),
    );
    // Swoobat: Happy Return
    add(
        m,
        "happy_return_puts_a_benched_pokemon_and_its_cards_into_the_hand",
        "Put 1 of your Benched Pokémon and all attached cards into your hand.",
        attack(vec![Op::AttackDamage, Op::ScoopUpBench]),
    );
    // Walking Wake: Undulating Slice
    add(
        m,
        "undulating_slice_places_chosen_counters_and_hits_for_each",
        "Put up to 9 damage counters on this Pokémon. This attack does 20 damage for each damage counter you placed in this way.",
        attack(vec![Op::PlaceOwnCountersForDamage(9), Op::AttackDamage]),
    );
    // Doublade: Weaponized Swords
    add(
        m,
        "weaponized_swords_counts_revealed_honedge_doublade_and_aegislash",
        "Reveal any number of Honedge, Doublade, and Aegislash from your hand, and this attack does 60 damage for each card you revealed in this way.",
        attack(vec![
            Op::RevealFromHand {
                filter: Filter::AnyOf(&[
                    Filter::NamePrefix("Honedge"),
                    Filter::NamePrefix("Doublade"),
                    Filter::NamePrefix("Aegislash"),
                ]),
                distinct_types: false,
            },
            Op::AttackDamage,
        ]),
    );
    // Kecleon: Colorful Whip
    add(
        m,
        "colorful_whip_counts_the_different_types_of_revealed_pokemon",
        "Reveal any number of Pokémon from your hand, and this attack does 30 damage for each different type of Pokémon you revealed in this way.",
        attack(vec![
            Op::RevealFromHand {
                filter: Filter::Pokemon,
                distinct_types: true,
            },
            Op::AttackDamage,
        ]),
    );
    // Steven's Baltoy: Summoning Sign
    add(
        m,
        "summoning_sign_benches_basic_stevens_pokemon",
        "Search your deck for up to 2 Basic Steven's Pokémon and put them onto your Bench. Then, shuffle your deck.",
        bench_named(
            Filter::AllOf(&[Filter::BasicPokemon, Filter::NamePrefix("Steven's ")]),
            2,
        ),
    );
    // Grubbin: Flock
    add(
        m,
        "flock_benches_grubbin_of_any_printing",
        "Search your deck for up to 2 Grubbin and put them onto your Bench. Then, shuffle your deck.",
        bench_named(Filter::NamePrefix("Grubbin"), 2),
    );
    // Surskit: Multiply
    add(
        m,
        "multiply_benches_surskit",
        "Search your deck for up to 2 Surskit and put them onto your Bench. Then, shuffle your deck.",
        bench_named(Filter::NamePrefix("Surskit"), 2),
    );
    // Maushold: Familial March
    add(
        m,
        "familial_march_benches_maushold",
        "Search your deck for up to 2 in any combination of Maushold and Maushold ex and put them onto your Bench. Then, shuffle your deck.",
        bench_named(Filter::NamePrefix("Maushold"), 2),
    );
    // Charjabug: Parallel Placement
    add(
        m,
        "parallel_placement_benches_up_to_three_charjabug",
        "Search your deck for up to 3 Charjabug and put them onto your Bench. Then, shuffle your deck.",
        bench_named(Filter::NamePrefix("Charjabug"), 3),
    );
    // Sudowoodo: Trials and Trip-ulations
    add(
        m,
        "trials_and_trip_ulations_takes_two_transformation_tomes",
        "Search your deck for up to 2 Transformation Tome cards, reveal them, and put them into your hand. Then, shuffle your deck.",
        attack(vec![
            Op::AttackDamage,
            search(
                Zone::Deck,
                Filter::NamePrefix("Transformation Tome"),
                2,
                Dest::Hand,
            ),
            Op::ShuffleDeck,
        ]),
    );
    // Misty's Lapras: Swim Together
    add(
        m,
        "swim_together_takes_up_to_three_mistys_pokemon",
        "Search your deck for up to 3 Misty's Pokémon, reveal them, and put them into your hand. Then, shuffle your deck.",
        attack(vec![
            Op::AttackDamage,
            search(
                Zone::Deck,
                Filter::AllOf(&[Filter::Pokemon, Filter::NamePrefix("Misty's ")]),
                3,
                Dest::Hand,
            ),
            Op::ShuffleDeck,
        ]),
    );
    // Heatmor: Licking Catch
    add(
        m,
        "licking_catch_takes_fire_pokemon_and_basic_fire_energy",
        "Search your deck for up to 3 in any combination of Fire Pokémon and Basic Fire Energy cards, reveal them, and put them into your hand. Then, shuffle your deck.",
        attack(vec![
            Op::AttackDamage,
            search(
                Zone::Deck,
                Filter::AnyOf(&[Filter::PokemonOfType(Fire), Filter::BasicEnergyOfType(Fire)]),
                3,
                Dest::Hand,
            ),
            Op::ShuffleDeck,
        ]),
    );
    // Vikavolt: Volt Switch
    add(
        m,
        "volt_switch_swaps_only_with_a_benched_lightning_pokemon",
        "Switch this Pokémon with 1 of your Benched Lightning Pokémon.",
        attack(vec![
            Op::AttackDamage,
            Op::SwitchMine(Target::MyBenchOfType(Lightning)),
        ]),
    );
    // Kilowattrel ex: Return Charge
    add(
        m,
        "return_charge_attaches_up_to_two_lightning_then_switches",
        "Switch this Pokémon with 1 of your Benched Pokémon. If you do, attach up to 2 Basic Lightning Energy cards from your hand to this Pokémon.",
        attack(vec![
            Op::AttackDamage,
            Op::StopUnless(Cond::HasTarget(Target::MyBench)),
            // The attach comes before the switch: `Target::This` is still the Kilowattrel.
            Op::AttachFromHand {
                max: 2,
                min: 0,
                filter: Filter::BasicEnergyOfType(Lightning),
                target: Target::This,
            },
            Op::SwitchMine(Target::MyBench),
        ]),
    );
    // Malamar: Colluding Tentacles
    add(
        m,
        "colluding_tentacles_needs_xerosic_played_this_turn",
        "Switch in 1 of your opponent's Benched Pokémon to the Active Spot. If you do, this attack does 120 damage to the new Active Pokémon. If you didn't play Xerosic's Machinations from your hand during this turn, this attack does nothing.",
        attack(vec![
            Op::StopUnless(Cond::SupporterPlayed("Xerosic's Machinations")),
            Op::StopUnless(Cond::OppHasBench),
            Op::Gust,
            Op::AddDamage(120),
            Op::AttackDamage,
        ]),
    );
    // Grimmsnarl: Goad 'n' Grab
    add(
        m,
        "goad_n_grab_lets_the_opponent_choose_then_hits_the_new_active",
        "Switch out your opponent's Active Pokémon to the Bench. (Your opponent chooses the new Active Pokémon.) If you do, this attack does 160 damage to the new Active Pokémon.",
        attack(vec![
            Op::StopUnless(Cond::OppHasBench),
            Op::OppChoosesNewActive,
            Op::AddDamage(160),
            Op::AttackDamage,
        ]),
    );
    // Iono's Electrode: Thump-Thump Boom
    add(
        m,
        "thump_thump_boom_hurts_itself_and_knocks_out_on_heads",
        "This Pokémon does 100 damage to itself. Flip a coin. If heads, your opponent's Active Pokémon is Knocked Out.",
        attack(vec![
            Op::AttackDamage,
            Op::DamageEach {
                amount: 100,
                target: Target::This,
            },
            Op::FlipOrStop,
            Op::KnockOut(Target::OppActive),
        ]),
    );
    // Roaring Moon: Vengeance Fletching
    add(
        m,
        "roaring_moon_counts_ancient_cards_in_the_discard_pile",
        "This attack does 10 more damage for each Ancient card in your discard pile.",
        attack(vec![
            Op::BonusPer(
                10,
                Count::InZone(Who::Me, Zone::Discard, Filter::HasSubtype("Ancient")),
            ),
            Op::AttackDamage,
        ]),
    );
    // Coalossal: Tar Cannon
    add(
        m,
        "tar_cannon_needs_ten_basic_fighting_energy_in_the_discard_pile",
        "This attack does 140 damage to 1 of your opponent's Pokémon. If you don't have 10 or more Basic Fighting Energy cards in your discard pile, this attack does nothing. (Don't apply Weakness and Resistance for Benched Pokémon.)",
        attack(vec![
            Op::StopUnless(Cond::CountAtLeast(
                Count::InZone(Who::Me, Zone::Discard, Filter::BasicEnergyOfType(Fighting)),
                10,
            )),
            Op::AttackDamage,
            Op::DamageTo {
                amount: 140,
                targets: 1,
                target: Target::OppAny,
            },
        ]),
    );
    // Frosmoth: Chilling Wings
    add(
        m,
        "chilling_wings_hurts_each_of_their_pokemon_and_puts_the_active_to_sleep",
        "This attack does 20 damage to each of your opponent's Pokémon. (Don't apply Weakness and Resistance for Benched Pokémon.) Your opponent's Active Pokémon is now Asleep.",
        attack(vec![
            Op::AttackDamage,
            Op::DamageEach {
                amount: 20,
                target: Target::OppAny,
            },
            Op::Inflict(Special::Asleep, Target::OppActive),
        ]),
    );
    // Gorebyss: Crescendo Wave
    add(
        m,
        "crescendo_wave_attaches_water_from_the_hand_before_counting",
        "This attack does 30 damage for each Water Energy attached to this Pokémon. Before doing damage, you may attach any number of Basic Water Energy cards from your hand to this Pokémon.",
        attack(vec![
            Op::AttachAny {
                zone: Zone::Hand,
                max: 60,
                min: 0,
                filter: Filter::BasicEnergyOfType(Water),
                target: Target::This,
            },
            Op::Times(Count::Energy(Target::This, Filter::EnergyOfType(Water))),
            Op::AttackDamage,
        ]),
    );
    // Lapras ex: Hydro Turn
    add(
        m,
        "hydro_turn_counts_water_energy_then_switches",
        "This attack does 30 damage for each Water Energy attached to this Pokémon. Switch this Pokémon with 1 of your Benched Pokémon.",
        attack(vec![
            Op::Times(Count::Energy(Target::This, Filter::EnergyOfType(Water))),
            Op::AttackDamage,
            Op::SwitchMine(Target::MyBench),
        ]),
    );
    // Koraidon: Primordial Beatdown
    add(
        m,
        "koraidon_counts_my_ancient_pokemon_in_play",
        "This attack does 30 damage for each of your Ancient Pokémon in play.",
        attack(vec![
            Op::Times(Count::Pokemon(Target::MyAny, Filter::HasSubtype("Ancient"))),
            Op::AttackDamage,
        ]),
    );
    // Raticate: Retaliatory Incisors
    add(
        m,
        "raticate_counts_counters_on_benched_rattata_only",
        "This attack does 40 damage for each damage counter on all of your Benched Rattata.",
        attack(vec![
            Op::Times(Count::DamageCounters(Target::MyBenchNamed("Rattata"))),
            Op::AttackDamage,
        ]),
    );
    // Erika's Victreebel: Flower Garden Rondo
    add(
        m,
        "erikas_victreebel_counts_my_erikas_pokemon",
        "This attack does 40 damage for each of your Erika's Pokémon in play.",
        attack(vec![
            Op::Times(Count::Pokemon(
                Target::MyAny,
                Filter::NamePrefix("Erika's "),
            )),
            Op::AttackDamage,
        ]),
    );
    // Pikachu: Pika Chain
    add(
        m,
        "pika_chain_counts_pikachu_and_pikachu_ex",
        "This attack does 40 damage for each of your Pikachu and Pikachu ex in play.",
        attack(vec![
            Op::Times(Count::Pokemon(Target::MyAny, Filter::NamePrefix("Pikachu"))),
            Op::AttackDamage,
        ]),
    );
    // Drifblim: Everyone Explode Now
    add(
        m,
        "drifblim_hurts_my_drifloon_and_drifblim_for_a_count",
        "This attack does 50 damage for each of your Drifloon and Drifblim in play. This attack also does 30 damage to each of your Drifloon and Drifblim. (Don't apply Weakness and Resistance for Benched Pokémon.)",
        attack(vec![
            Op::Times(Count::Pokemon(
                Target::MyAny,
                Filter::AnyOf(&[
                    Filter::NamePrefix("Drifloon"),
                    Filter::NamePrefix("Drifblim"),
                ]),
            )),
            Op::AttackDamage,
            Op::DamageEach {
                amount: 30,
                target: Target::MyNamed("Drifloon"),
            },
            Op::DamageEach {
                amount: 30,
                target: Target::MyNamed("Drifblim"),
            },
        ]),
    );
    // Ferrothorn: Kaboom Needles
    add(
        m,
        "kaboom_needles_hurts_each_of_their_pokemon_then_itself",
        "This attack does 50 damage to each of your opponent's Pokémon. (Don't apply Weakness and Resistance for Benched Pokémon.) This Pokémon also does 130 damage to itself.",
        attack(vec![
            Op::AttackDamage,
            Op::DamageEach {
                amount: 50,
                target: Target::OppAny,
            },
            Op::DamageEach {
                amount: 130,
                target: Target::This,
            },
        ]),
    );
    // Vikavolt: Circuit Cannon
    add(
        m,
        "circuit_cannon_counts_benched_charjabug",
        "This attack does 80 more damage for each of your Benched Charjabug.",
        attack(vec![
            Op::BonusPer(
                80,
                Count::Pokemon(Target::MyBench, Filter::NamePrefix("Charjabug")),
            ),
            Op::AttackDamage,
        ]),
    );
    // Poliwrath: Jumping Uppercut
    add(
        m,
        "jumping_uppercut_shuffles_this_pokemon_for_more_damage",
        "You may do 120 more damage. If you do, shuffle this Pokémon and all attached cards into your deck.",
        attack(vec![
            Op::MayFor { bonus: 120, ops: 0 },
            Op::AttackDamage,
            Op::StopUnless(Cond::MayYes),
            Op::ShuffleThisIntoDeck,
        ]),
    );
    // Lillie's Comfey: Inviting Flowers
    add(
        m,
        "inviting_flowers_benches_any_number_of_basic_lillies_pokemon",
        "You may search your deck for any number of Basic Lillie's Pokémon and put them onto your Bench. Then, shuffle your deck.",
        attack(vec![
            Op::AttackDamage,
            search(
                Zone::Deck,
                Filter::AllOf(&[Filter::BasicPokemon, Filter::NamePrefix("Lillie's ")]),
                8,
                Dest::Bench,
            ),
            Op::ShuffleDeck,
        ]),
    );
    // Musharna: Dream Calling
    add(
        m,
        "dream_calling_takes_any_number_of_fennel_and_reveals_them",
        "You may search your deck for any number of Fennel cards, reveal them, and put them into your hand. Then, shuffle your deck.",
        attack(vec![
            Op::AttackDamage,
            search(Zone::Deck, Filter::NamePrefix("Fennel"), 4, Dest::Hand),
            Op::ShuffleDeck,
        ]),
    );
    // Lickitung: Tongue Pull
    add(
        m,
        "tongue_pull_benches_up_to_two_basic_pokemon_from_their_hand",
        "Your opponent reveals their hand. Put up to 2 Basic Pokémon you find there onto your opponent's Bench.",
        attack(vec![
            Op::AttackDamage,
            Op::RevealHand(Who::Opp),
            Op::FromOppHand {
                max: 2,
                min: 0,
                filter: Filter::BasicPokemon,
                dest: Dest::OppBench,
            },
        ]),
    );

    // Iron Thorns: Destructo-Press
    add(
        m,
        "destructo_press_reveals_the_top_five_and_discards_the_future_cards",
        "Reveal the top 5 cards of your deck. This attack does 70 damage for each Future card you find there. Then, discard those Future cards and shuffle the other cards back into your deck.",
        attack(vec![
            Op::RevealTopTimes {
                n: 5,
                filter: Filter::HasSubtype("Future"),
            },
            Op::AttackDamage,
        ]),
    );
    // Combee, Masquerain, Sizzlipede, Spinarak: Bug Out
    add(
        m,
        "bug_out_counts_bug_out_pokemon_at_the_bottom_of_the_deck",
        "Reveal the bottom 7 cards of your deck, and this attack does 50 damage for each Pokémon you find there that has the Bug Out attack. Then, shuffle any revealed Pokémon back into your deck. Discard the other cards.",
        attack(vec![
            Op::RevealBottomTimes {
                n: 7,
                filter: Filter::HasAttack("Bug Out"),
            },
            Op::AttackDamage,
        ]),
    );
    // Delibird: Pleasing Present
    add(
        m,
        "pleasing_present_lets_each_player_attach_opponent_first",
        "Each player may attach up to 3 Basic Energy cards from their hand to their Pokémon in any way they like. Your opponent does this first.",
        attack(vec![
            Op::AttackDamage,
            Op::OppAttachFromHand {
                max: 3,
                filter: Filter::BasicEnergy,
            },
            Op::AttachAny {
                zone: Zone::Hand,
                max: 3,
                min: 0,
                filter: Filter::BasicEnergy,
                target: Target::MyAny,
            },
        ]),
    );
    // Jynx: Inviting Kiss
    add(
        m,
        "inviting_kiss_benches_a_basic_and_moves_an_energy_to_it",
        "Search your deck for a Basic Pokémon and put it onto your Bench. Then, shuffle your deck. If you put any Pokémon onto your Bench in this way, move an Energy from this Pokémon to the new Benched Pokémon.",
        attack(vec![
            Op::AttackDamage,
            search(Zone::Deck, Filter::BasicPokemon, 1, Dest::Bench),
            Op::ShuffleDeck,
            Op::MoveEnergyThisToNew,
        ]),
    );
    // Miraidon: Peak Acceleration
    add(
        m,
        "peak_acceleration_attaches_basic_energy_to_future_pokemon",
        "Search your deck for up to 2 Basic Energy cards and attach them to your Future Pokémon in any way you like. Then, shuffle your deck.",
        attack(vec![
            Op::AttackDamage,
            // No Future Pokémon (a copied attack): no search, no shuffle.
            Op::StopUnless(Cond::HasTarget(Target::MySubtype("Future"))),
            Op::AttachAny {
                zone: Zone::Deck,
                max: 2,
                min: 0,
                filter: Filter::BasicEnergy,
                target: Target::MySubtype("Future"),
            },
            Op::ShuffleDeck,
        ]),
    );
    // Fletchling: Chirp
    add(
        m,
        "chirp_takes_up_to_two_pokemon_with_fighting_resistance",
        "Search your deck for up to 2 Pokémon with Fighting Resistance, reveal them, and put them into your hand. Then, shuffle your deck.",
        attack(vec![
            Op::AttackDamage,
            search(Zone::Deck, Filter::ResistanceTo(Fighting), 2, Dest::Hand),
            Op::ShuffleDeck,
        ]),
    );
    // Terapagos: Prism Charge
    add(
        m,
        "prism_charge_attaches_different_basic_energy_to_tera_pokemon",
        "Search your deck for up to 3 Basic Energy cards of different types and attach them to your Tera Pokémon in any way you like. Then, shuffle your deck.",
        attack(vec![
            Op::AttackDamage,
            // Without a Tera Pokémon: no search, no shuffle.
            Op::StopUnless(Cond::HasTarget(Target::MySubtype("Tera"))),
            Op::Search {
                zone: Zone::Deck,
                filter: Filter::BasicEnergy,
                max: 3,
                dest: Dest::Held,
                distinct_types: true,
                up_to: true,
            },
            Op::HeldAttachAny {
                filter: Filter::BasicEnergy,
                target: Target::MySubtype("Tera"),
                max: 3,
            },
            Op::HeldIntoDeck,
            Op::ShuffleDeck,
        ]),
    );
    // Alcremie: Colorful Confection
    add(
        m,
        "colorful_confection_takes_pokemon_of_the_types_of_attached_basic_energy",
        "Search your deck for up to 5 Pokémon that are the same type as any Basic Energy attached to this Pokémon, reveal them, and put them into your hand. Then, shuffle your deck.",
        attack(vec![
            Op::AttackDamage,
            search(Zone::Deck, Filter::OfThisEnergyTypes, 5, Dest::Hand),
            Op::ShuffleDeck,
        ]),
    );
    // Chimecho: Homeward Chime
    add(
        m,
        "homeward_chime_shuffles_a_benched_pokemon_and_all_its_cards_into_the_deck",
        "Shuffle 1 of your Benched Pokémon and all attached cards into your deck.",
        attack(vec![Op::AttackDamage, Op::ShuffleMyBenchedIntoDeck]),
    );
    // Pikachu: Overwriting Bolt (one marker for each of the two turns)
    add(
        m,
        "overwriting_bolt_makes_the_defender_weak_to_lightning_until_the_end_of_my_next_turn",
        "The Defending Pokémon's Weakness is now Lightning until the end of your next turn. (Apply Weakness as x2.)",
        attack(vec![
            Op::AttackDamage,
            Op::Mark {
                target: Target::OppActive,
                kind: MarkerKind::WeaknessIs(Lightning),
                when: When::OppNext,
            },
            Op::Mark {
                target: Target::OppActive,
                kind: MarkerKind::WeaknessIs(Lightning),
                when: When::MyNext,
            },
        ]),
    );
    // Palafin: Vanguard Punch
    add(
        m,
        "vanguard_punch_hurts_this_pokemon_for_each_of_its_damage_counters",
        "This Pokémon also does 10 damage to itself for each damage counter on it.",
        attack(vec![
            Op::AttackDamage,
            Op::DamageEachPer {
                amount: 10,
                target: Target::This,
                per: Count::DamageCounters(Target::This),
            },
        ]),
    );
    // Gouging Fire ex: Blaze Blitz
    add(
        m,
        "blaze_blitz_locks_itself_until_the_pokemon_leaves_the_active_spot",
        "This Pokémon can't use Blaze Blitz again until it leaves the Active Spot.",
        attack(vec![Op::AttackDamage, Op::LockThisAttackUntilLeaves]),
    );
    // Kyurem ex: Blizzard Burst
    add(
        m,
        "blizzard_burst_hits_each_benched_pokemon_for_each_prize_card_they_took",
        "This attack also does 10 damage to each of your opponent's Benched Pokémon for each Prize card your opponent has taken. (Don't apply Weakness and Resistance for Benched Pokémon.)",
        attack(vec![
            Op::AttackDamage,
            Op::DamageEachPer {
                amount: 10,
                target: Target::OppBench,
                per: Count::PrizesTaken(Who::Opp),
            },
        ]),
    );
    // Hippowdon: Super Sandstorm
    add(
        m,
        "super_sandstorm_hits_every_damaged_benched_pokemon_of_both_players",
        "This attack also does 40 damage to each Benched Pokémon that has any damage counters on it (both yours and your opponent's). (Don't apply Weakness and Resistance for Benched Pokémon.)",
        attack(vec![
            Op::AttackDamage,
            Op::DamageEach {
                amount: 40,
                target: Target::OppBenchDamaged,
            },
            Op::DamageEach {
                amount: 40,
                target: Target::MyBenchDamaged,
            },
        ]),
    );
    // Flygon ex: Sonic Peridot (Pokémon V no longer exists in Standard)
    add(
        m,
        "sonic_peridot_hits_each_pokemon_ex_and_ignores_weakness",
        "This attack does 100 damage to each of your opponent's Pokémon ex and Pokémon V. This attack's damage isn't affected by Weakness or Resistance.",
        attack(vec![
            Op::Ignore(Ignore::WeaknessResistance),
            Op::AttackDamage,
            Op::DamageEach {
                amount: 100,
                target: Target::OppAnyEx,
            },
        ]),
    );
    // Dartrix: United Wings
    add(
        m,
        "united_wings_counts_pokemon_with_that_attack_in_my_discard_pile",
        "This attack does 20 damage for each Pokémon in your discard pile that has the United Wings attack.",
        attack(vec![
            Op::Times(Count::InZone(
                Who::Me,
                Zone::Discard,
                Filter::HasAttack("United Wings"),
            )),
            Op::AttackDamage,
        ]),
    );
    // Team Rocket's Weezing: Explode Together Now
    add(
        m,
        "explode_together_now_counts_koffing_and_weezing_of_both_players",
        "This attack does 40 damage for each Pokémon in play that has \"Koffing\" or \"Weezing\" in its name (both yours and your opponent's).",
        attack(vec![
            Op::Times(Count::Pokemon(
                Target::Any,
                Filter::AnyOf(&[
                    Filter::NameContains("Koffing"),
                    Filter::NameContains("Weezing"),
                ]),
            )),
            Op::AttackDamage,
        ]),
    );
    // Raichu: Collateral Bolts (this Pokémon is Active, so my damaged Bench is the rest)
    add(
        m,
        "collateral_bolts_hits_every_damaged_pokemon_but_the_attacker",
        "This attack does 50 damage to each Pokémon that has any damage counters on it (both yours and your opponent's), except for this Pokémon. (Don't apply Weakness and Resistance for Benched Pokémon.)",
        attack(vec![
            Op::AttackDamage,
            Op::DamageEach {
                amount: 50,
                target: Target::OppAnyDamaged,
            },
            Op::DamageEach {
                amount: 50,
                target: Target::MyBenchDamaged,
            },
        ]),
    );
    // Mewtwo ex: Photon Bullets
    add(
        m,
        "photon_bullets_hits_each_pokemon_ex_of_theirs",
        "This attack does 50 damage to each of your opponent's Pokémon ex. (Don't apply Weakness and Resistance for Benched Pokémon.)",
        attack(vec![
            Op::AttackDamage,
            Op::DamageEach {
                amount: 50,
                target: Target::OppAnyEx,
            },
        ]),
    );
    // Vaporeon ex: Severe Squall
    add(
        m,
        "severe_squall_hits_each_pokemon_ex_and_ignores_weakness",
        "This attack does 60 damage to each of your opponent's Pokémon ex. This attack's damage isn't affected by Weakness or Resistance.",
        attack(vec![
            Op::Ignore(Ignore::WeaknessResistance),
            Op::AttackDamage,
            Op::DamageEach {
                amount: 60,
                target: Target::OppAnyEx,
            },
        ]),
    );
    // Mandibuzz: Bone Sniper
    add(
        m,
        "bone_sniper_chooses_a_pokemon_with_special_energy",
        "This attack does 70 damage to 1 of your opponent's Pokémon that has any Special Energy attached. (Don't apply Weakness and Resistance for Benched Pokémon.)",
        attack(vec![
            Op::AttackDamage,
            Op::DamageTo {
                amount: 70,
                targets: 1,
                target: Target::OppWithSpecialEnergy,
            },
        ]),
    );
    // Oranguru: Now You're in My Power (one marker for each of the two turns)
    add(
        m,
        "now_youre_in_my_power_makes_the_defenders_weakness_colorless",
        "Until the end of your next turn, the Defending Pokémon's Weakness is now Colorless. (The amount of Weakness doesn't change.)",
        attack(vec![
            Op::AttackDamage,
            Op::Mark {
                target: Target::OppActive,
                kind: MarkerKind::WeaknessIs(Colorless),
                when: When::OppNext,
            },
            Op::Mark {
                target: Target::OppActive,
                kind: MarkerKind::WeaknessIs(Colorless),
                when: When::MyNext,
            },
        ]),
    );
    // Miltank: Moomoo Rolling (the hook is `attack::blocker`)
    add(
        m,
        "moomoo_rolling_needs_rollout_during_my_last_turn",
        "You can use this attack only if this Pokémon used Rollout during your last turn.",
        attack(vec![
            Op::CantUseUnless(&[Cond::UsedAttackLastTurn("Rollout")]),
            Op::AttackDamage,
        ]),
    );
    // Illumise: Slowing Perfume
    add(
        m,
        "slowing_perfume_works_only_on_the_second_players_first_turn",
        "You can use this attack only if you go second, and only during your first turn. Shuffle 1 of your opponent's Benched Pokémon and all attached cards into their deck.",
        attack(vec![
            Op::CantUseUnless(&[Cond::WentSecond, Cond::MyFirstTurn]),
            Op::AttackDamage,
            Op::ShuffleOppBenchedIntoDeck,
        ]),
    );
    // Scream Tail ex: Scream
    add(
        m,
        "scream_stops_supporters_from_the_hand_during_their_next_turn",
        "You can use this attack only if you go second, and only during your first turn. Your opponent can't play any Supporter cards from their hand during their next turn.",
        attack(vec![
            Op::CantUseUnless(&[Cond::WentSecond, Cond::MyFirstTurn]),
            Op::AttackDamage,
            Op::LockSupportersNextTurn,
        ]),
    );
    // Cetitan ex: Crushing Press
    add(
        m,
        "crushing_press_may_discard_a_stadium_for_140_more_damage",
        "You may discard a Stadium in play. If you do, this attack does 140 more damage.",
        attack(vec![Op::MayDiscardStadiumBonus(140), Op::AttackDamage]),
    );
    // Mega Clefable ex: Shooting Moons
    add(
        m,
        "shooting_moons_adds_40_for_each_energy_card_discarded_from_the_hand",
        "You may discard up to 4 Energy cards from your hand, and this attack does 40 more damage for each card you discarded in this way.",
        attack(vec![
            Op::DiscardUpTo {
                max: 4,
                min: 0,
                filter: Filter::Energy,
            },
            Op::TimesToBonus(40),
            Op::AttackDamage,
        ]),
    );
    // Veluza ex: Purging Strike
    add(
        m,
        "purging_strike_may_discard_the_hand_for_120_more_damage",
        "You may discard your hand. If you discarded any cards in this way, this attack does 120 more damage.",
        attack(vec![Op::MayDiscardHandForBonus(120), Op::AttackDamage]),
    );
    // Delcatty: Energy Blender
    add(
        m,
        "energy_blender_moves_any_amount_of_energy_between_my_pokemon",
        "You may move any amount of Energy from your Pokémon to your other Pokémon in any way you like.",
        attack(vec![Op::AttackDamage, Op::MoveEnergyAny(Filter::Energy)]),
    );
    // Forretress: Iron Shake-Up (Prism counts as Metal on a Basic Pokémon, docs section 13)
    add(
        m,
        "iron_shake_up_moves_only_metal_energy",
        "You may move any amount of Metal Energy from your Pokémon to your other Pokémon in any way you like.",
        attack(vec![
            Op::AttackDamage,
            Op::MoveEnergyAny(Filter::EnergyOfType(Metal)),
        ]),
    );
    // Rotom: Roto Call
    add(
        m,
        "roto_call_benches_any_number_of_pokemon_with_rotom_in_the_name",
        "You may search your deck for any number of Pokémon that have \"Rotom\" in their name and put them onto your Bench. Then, shuffle your deck.",
        attack(vec![
            Op::AttackDamage,
            search(Zone::Deck, Filter::NameContains("Rotom"), 8, Dest::Bench),
            Op::ShuffleDeck,
        ]),
    );
    // Banette: Cursed Words
    add(
        m,
        "cursed_words_shuffles_three_cards_of_their_choice_into_their_deck",
        "Your opponent chooses 3 cards from their hand and shuffles those cards into their deck.",
        attack(vec![Op::AttackDamage, Op::OppHandToDeck(3)]),
    );
    // Salazzle: Sudden Scorching
    add(
        m,
        "sudden_scorching_discards_two_more_when_evolved_from_salandit_this_turn",
        "Your opponent discards a card from their hand. If this Pokémon evolved from Salandit during this turn, your opponent discards 2 more cards.",
        attack(vec![
            Op::AttackDamage,
            Op::OppDiscards(1),
            Op::StopUnless(Cond::ThisEvolvedFrom("Salandit")),
            Op::OppDiscards(2),
        ]),
    );
    // Team Rocket's Hypno: Bench Manipulation
    add(
        m,
        "bench_manipulation_does_eighty_for_each_tails_of_their_bench_coins",
        "Your opponent flips a coin for each of their Benched Pokémon. This attack does 80 damage to your opponent's Active Pokémon for each tails. This attack's damage isn't affected by Weakness or Resistance.",
        attack(vec![
            Op::FlipPerTails(Count::Benched(Who::Opp)),
            Op::Ignore(Ignore::WeaknessResistance),
            Op::AttackDamage,
        ]),
    );
    // Rotom: Crushing Pulse
    add(
        m,
        "crushing_pulse_reveals_the_hand_and_discards_every_item_and_tool",
        "Your opponent reveals their hand. Discard all Item cards and Pokémon Tool cards you find there.",
        attack(vec![
            Op::AttackDamage,
            Op::RevealHand(Who::Opp),
            Op::OppHandDiscardAll(Filter::AnyOf(&[Filter::Item, Filter::Tool])),
        ]),
    );
    // Glimmora: Corrosive Shards
    add(
        m,
        "corrosive_shards_poisons_and_stops_energy_from_hand_to_that_pokemon_next_turn",
        "Your opponent's Active Pokémon is now Poisoned. During your opponent's next turn, Energy cards can't be attached from your opponent's hand to that Pokémon.",
        attack(vec![
            Op::AttackDamage,
            Op::Inflict(Special::Poisoned, Target::OppActive),
            Op::Mark {
                target: Target::OppActive,
                kind: MarkerKind::NoEnergyFromHand,
                when: When::OppNext,
            },
        ]),
    );
    // Gholdengo: Celebration (the data starts with a small "if")
    add(
        m,
        "celebration_takes_two_prizes_with_exactly_thirty_cards_in_hand",
        "if you have exactly 30 cards in your hand, take 2 Prize cards. If you do, shuffle your hand into your deck.",
        attack(vec![
            Op::AttackDamage,
            Op::StopUnless(Cond::CountAtLeast(Count::Hand(Who::Me), 30)),
            Op::StopUnless(Cond::CountAtMost(Count::Hand(Who::Me), 30)),
            Op::TakePrizes(2),
            Op::ShuffleHandIntoDeck(Who::Me),
        ]),
    );
    // Mudsdale: Mud Stock (the player may stop after the first card)
    add(
        m,
        "mud_stock_attaches_a_fighting_energy_to_each_benched_pokemon",
        "Attach a Basic Fighting Energy card from your discard pile to each of your Benched Pokémon.",
        attack(vec![
            Op::AttackDamage,
            Op::AttachToEach {
                targets: 8,
                min: 1,
                filter: Filter::BasicEnergyOfType(EnergyType::Fighting),
                target: Target::MyBench,
                zone: Zone::Discard,
            },
        ]),
    );
    // Druddigon: Dragon's Fury
    add(
        m,
        "dragons_fury_attaches_a_fire_energy_to_a_dragon_pokemon",
        "Attach a Basic Fire Energy card from your discard pile to 1 of your Dragon Pokémon.",
        attack(vec![
            Op::AttackDamage,
            Op::AttachFromDiscard {
                max: 1,
                min: 1,
                filter: Filter::BasicEnergyOfType(EnergyType::Fire),
                target: Target::MyAnyOfType(EnergyType::Dragon),
            },
        ]),
    );
    // Leafeon: Leaflet Blessings ("if you do": `HealAttached` does nothing without an attach)
    add(
        m,
        "leaflet_blessings_attaches_a_grass_energy_to_the_bench_and_heals_it",
        "Attach a Basic Grass Energy card from your hand to 1 of your Benched Pokémon. If you do, heal all damage from that Pokémon.",
        attack(vec![
            Op::AttackDamage,
            Op::AttachFromHand {
                max: 1,
                min: 1,
                filter: Filter::BasicEnergyOfType(Grass),
                target: Target::MyBench,
            },
            Op::HealAttached(u16::MAX),
        ]),
    );
    // Melmetal: Reforged Axe (no Tool: the attack stops before the damage)
    add(
        m,
        "reforged_axe_discards_its_tools_before_the_damage",
        "Before doing damage, discard all Pokémon Tools from this Pokémon. If you can't discard any, this attack does nothing.",
        attack(vec![
            Op::StopUnless(Cond::ThisHasTool),
            Op::DiscardAttached {
                target: Target::MyActive,
                filter: Filter::Tool,
            },
            Op::AttackDamage,
        ]),
    );
    // Komala: Slumbering Smack
    add(
        m,
        "slumbering_smack_puts_both_to_sleep_and_boosts_my_next_turn",
        "Both Active Pokémon are now Asleep. During your next turn, attacks used by this Pokémon do 100 more damage to your opponent's Active Pokémon (before applying Weakness and Resistance).",
        attack(vec![
            Op::AttackDamage,
            Op::Inflict(Special::Asleep, Target::OppActive),
            Op::Inflict(Special::Asleep, Target::This),
            Op::Mark {
                target: Target::This,
                kind: MarkerKind::DealsMore(100),
                when: When::MyNext,
            },
        ]),
    );
    // Team Rocket's Nidorina: Dark Awakening ("Done" at either op is "up to 2"; `EvolveFromDeck`
    // does not pick one Pokémon twice)
    add(
        m,
        "dark_awakening_evolves_up_to_two_darkness_pokemon",
        "Choose up to 2 of your Darkness Pokémon. For each of those Pokémon, search your deck for a card that evolves from that Pokémon and put it onto that Pokémon to evolve it. Then, shuffle your deck.",
        attack(vec![
            Op::AttackDamage,
            Op::EvolveFromDeck(Target::MyAnyOfType(EnergyType::Darkness)),
            Op::EvolveFromDeck(Target::MyAnyOfType(EnergyType::Darkness)),
            Op::ShuffleDeck,
        ]),
    );
    // Hydrapple: Hydra Breath (the guard comes first: with fewer than 6 nothing is discarded)
    add(
        m,
        "hydra_breath_discards_six_basic_grass_and_knocks_out",
        "Discard 6 Basic Grass Energy cards from your hand, and Knock Out your opponent's Active Pokémon. If you can't discard 6 cards in this way, this attack does nothing.",
        attack(vec![
            Op::StopUnless(Cond::CountAtLeast(
                Count::InZone(Who::Me, Zone::Hand, Filter::BasicEnergyOfType(Grass)),
                6,
            )),
            Op::DiscardFromHand {
                count: 6,
                filter: Filter::BasicEnergyOfType(Grass),
            },
            Op::AttackDamage,
            Op::KnockOut(Target::OppActive),
        ]),
    );
    // Lugia: Elemental Blast
    add(
        m,
        "elemental_blast_discards_one_energy_of_each_type",
        "Discard a Fire Energy, a Water Energy, and a Lightning Energy from this Pokémon.",
        attack(vec![
            Op::AttackDamage,
            Op::DiscardEnergyThis {
                count: 1,
                filter: Filter::EnergyOfType(EnergyType::Fire),
            },
            Op::DiscardEnergyThis {
                count: 1,
                filter: Filter::EnergyOfType(Water),
            },
            Op::DiscardEnergyThis {
                count: 1,
                filter: Filter::EnergyOfType(Lightning),
            },
        ]),
    );
    // Galvantula ex: Fulgurite
    add(
        m,
        "fulgurite_discards_all_energy_and_locks_their_items",
        "Discard all Energy from this Pokémon. During your opponent's next turn, they can't play any Item cards from their hand.",
        attack(vec![
            Op::AttackDamage,
            Op::DiscardAllEnergyThis,
            Op::LockItemsNextTurn,
        ]),
    );
    // Morpeko: Select a Snack
    add(
        m,
        "select_a_snack_choice_is_private_and_the_rest_is_discarded",
        "Discard the top 3 cards of your deck and put 1 of them into your hand.",
        attack(vec![
            Op::AttackDamage,
            Op::LookTop(3),
            Op::HeldOneToHand,
            Op::HeldToDiscard,
        ]),
    );
    // Rabsca ex: Upside-Down Draw
    add(
        m,
        "upside_down_draw_takes_the_bottom_cards_privately",
        "Draw 3 cards from the bottom of your deck.",
        attack(vec![Op::AttackDamage, Op::LookBottom(3), Op::HeldAllToHand]),
    );
    // Watchog: Focus Energy
    add(
        m,
        "watchog_focus_energy_makes_hyper_fang_240_next_turn",
        "During your next turn, this Pokémon's Hyper Fang attack's base damage is 240.",
        attack(vec![
            Op::AttackDamage,
            Op::Mark {
                target: Target::This,
                kind: MarkerKind::AttackDealsMore("Hyper Fang", 160),
                when: When::MyNext,
            },
        ]),
    );
    // Miltank: Bellyful of Milk
    add(
        m,
        "bellyful_of_milk_heals_all_damage_from_one_pokemon_on_two_heads",
        "Flip 2 coins. If both of them are heads, heal all damage from 1 of your Pokémon.",
        attack(vec![
            Op::AttackDamage,
            Op::FlipAllOrStop(2),
            Op::HealChosen {
                amount: u16::MAX,
                target: Target::MyAny,
                recover: false,
                energy_to_hand: false,
            },
        ]),
    );
    // Bombirdier: Challenging Delivery
    add(
        m,
        "challenging_delivery_puts_a_pokemon_on_the_bench_on_two_heads",
        "Flip 2 coins. If both of them are heads, search your deck for a Pokémon and put it onto your Bench. Then, shuffle your deck.",
        attack(vec![
            Op::AttackDamage,
            Op::FlipAllOrStop(2),
            search(Zone::Deck, Filter::Pokemon, 1, Dest::Bench),
            Op::ShuffleDeck,
        ]),
    );

    // Pachirisu: Electrified Incisors
    add(
        m,
        "electrified_incisors_puts_eight_counters_when_energy_is_attached_from_their_hand_to_the_defending_pokemon",
        "During your opponent's next turn, whenever they attach an Energy card from their hand to the Defending Pokémon, place 8 damage counters on that Pokémon.",
        attack(vec![
            Op::AttackDamage,
            mark(
                Target::OppActive,
                MarkerKind::HandAttachCounters(8),
                When::OppNext,
            ),
        ]),
    );
    // Zangoose: Fury Cutter
    add(
        m,
        "fury_cutter_adds_damage_by_the_number_of_heads",
        "Flip 3 coins. If 1 of them is heads, this attack does 20 more damage. If 2 of them are heads, this attack does 50 more damage. If all of them are heads, this attack does 80 more damage.",
        attack(vec![
            Op::FlipBonusByHeads {
                coins: 3,
                bonus: [0, 20, 50, 80],
            },
            Op::AttackDamage,
        ]),
    );
    // Butterfree: Scale Hurricane (the "at least 2" number is in the middle of the text, so it
    // has no template key that ends in the damage)
    add(
        m,
        "flip_coins_then_a_condition_on_the_heads",
        "Flip 4 coins. This attack does 60 damage for each heads. If at least 2 of them are heads, your opponent's Active Pokémon is now Paralyzed.",
        attack(vec![
            Op::FlipCoinsTimes(4),
            Op::AttackDamage,
            Op::StopUnless(Cond::HeadsBetween(2, 4)),
            Op::Inflict(Special::Paralyzed, Target::OppActive),
        ]),
    );
    // Team Rocket's Raticate: Reckless Abandon
    add(
        m,
        "reckless_abandon_hurts_itself_on_two_tails",
        "Flip 2 coins. If both of them are tails, this Pokémon also does 90 damage to itself.",
        attack(vec![
            Op::AttackDamage,
            Op::FlipAfter(2),
            Op::StopUnless(Cond::HeadsBetween(0, 0)),
            Op::DamageEach {
                amount: 90,
                target: Target::This,
            },
        ]),
    );
    // Hydreigon: Three-Headed Bite
    add(
        m,
        "three_headed_bite_discards_an_energy_per_heads",
        "Flip 3 coins. For each heads, discard an Energy from your opponent's Active Pokémon.",
        attack(vec![
            Op::AttackDamage,
            Op::FlipAfter(3),
            Op::StopUnless(Cond::HeadsBetween(1, 3)),
            Op::DiscardEnergyFrom(Target::OppActive, Filter::Energy),
            Op::StopUnless(Cond::HeadsBetween(2, 3)),
            Op::DiscardEnergyFrom(Target::OppActive, Filter::Energy),
            Op::StopUnless(Cond::HeadsBetween(3, 3)),
            Op::DiscardEnergyFrom(Target::OppActive, Filter::Energy),
        ]),
    );
    // Klawf, Centiskorch
    add(
        m,
        "flip_two_coins_discards_their_energy_per_heads",
        "Flip 2 coins. For each heads, discard an Energy from your opponent's Active Pokémon.",
        attack(vec![
            Op::AttackDamage,
            Op::FlipAfter(2),
            Op::DiscardEnergyFromTimes(Target::OppActive, Filter::Energy),
        ]),
    );
    // Crawdaunt
    add(
        m,
        "flip_two_coins_mills_a_card_per_heads",
        "Flip 2 coins. For each heads, discard the top card of your opponent's deck.",
        attack(vec![Op::AttackDamage, Op::FlipAfter(2), Op::MillOppTimes]),
    );
    // Heatmor: one discard per tails, so the guards count the heads down from 2.
    add(
        m,
        "flip_three_coins_discards_own_energy_per_tails",
        "Flip 3 coins. For each tails, discard an Energy from this Pokémon.",
        attack(vec![
            Op::AttackDamage,
            Op::FlipAfter(3),
            Op::StopUnless(Cond::HeadsBetween(0, 2)),
            Op::DiscardEnergyFrom(Target::This, Filter::Energy),
            Op::StopUnless(Cond::HeadsBetween(0, 1)),
            Op::DiscardEnergyFrom(Target::This, Filter::Energy),
            Op::StopUnless(Cond::HeadsBetween(0, 0)),
            Op::DiscardEnergyFrom(Target::This, Filter::Energy),
        ]),
    );
    // Sharpedo
    add(
        m,
        "flip_three_coins_discards_random_cards_from_their_hand_per_heads",
        "Flip 3 coins. For each heads, discard a random card from your opponent's hand.",
        attack(vec![
            Op::AttackDamage,
            Op::FlipAfter(3),
            Op::StopUnless(Cond::HeadsBetween(1, 3)),
            Op::DiscardRandom(1),
            Op::StopUnless(Cond::HeadsBetween(2, 3)),
            Op::DiscardRandom(1),
            Op::StopUnless(Cond::HeadsBetween(3, 3)),
            Op::DiscardRandom(1),
        ]),
    );
    // Stoutland: "up to" is the search's own Done.
    add(
        m,
        "flip_three_coins_returns_discarded_cards_per_heads",
        "Flip 3 coins. Put a number of cards up to the number of heads from your discard pile into your hand.",
        attack(vec![
            Op::AttackDamage,
            Op::FlipAfter(3),
            Op::StopUnless(Cond::HeadsBetween(1, 3)),
            search(Zone::Discard, Filter::Any, 1, Dest::Hand),
            Op::StopUnless(Cond::HeadsBetween(2, 3)),
            search(Zone::Discard, Filter::Any, 1, Dest::Hand),
            Op::StopUnless(Cond::HeadsBetween(3, 3)),
            search(Zone::Discard, Filter::Any, 1, Dest::Hand),
        ]),
    );
    // Watchog
    add(
        m,
        "flip_three_coins_shuffles_chosen_cards_of_their_revealed_hand_into_their_deck",
        "Flip 3 coins. If any of them are heads, your opponent reveals their hand. For each heads, choose a card you find there and shuffle it into your opponent's deck.",
        attack(vec![
            Op::AttackDamage,
            Op::FlipAfter(3),
            Op::StopUnless(Cond::HeadsBetween(1, 3)),
            Op::RevealHand(Who::Opp),
            pick_into_deck(),
            Op::StopUnless(Cond::HeadsBetween(2, 3)),
            pick_into_deck(),
            Op::StopUnless(Cond::HeadsBetween(3, 3)),
            pick_into_deck(),
        ]),
    );
    // Maushold
    add(
        m,
        "flip_a_coin_per_maushold_mills_two_cards_per_heads",
        "Flip a coin for each Maushold you have in play. For each heads, discard the top 2 cards of your opponent's deck.",
        attack(vec![
            Op::AttackDamage,
            Op::FlipAfterPer(Count::InPlayNamed("Maushold")),
            Op::MillOppTimes,
            Op::MillOppTimes,
        ]),
    );
    // Houndstone
    add(
        m,
        "flip_until_tails_shuffles_random_cards_of_their_hand_into_their_deck",
        "Flip a coin until you get tails. For each heads, choose a random card from your opponent's hand. Your opponent reveals those cards and shuffles them into their deck.",
        attack(vec![
            Op::AttackDamage,
            Op::FlipUntilTailsHeads,
            Op::RandomToDeckTimes,
        ]),
    );
    // Team Rocket's Exeggutor: Tri Kinesis
    add(
        m,
        "tri_kinesis_knocks_out_one_of_their_pokemon_on_three_heads",
        "Flip 3 coins. If all of them are heads, Knock Out 1 of your opponent's Pokémon.",
        attack(vec![
            Op::AttackDamage,
            Op::FlipAllOrStop(3),
            Op::KnockOutChosen(Target::OppAny),
        ]),
    );

    // Jynx, Team Rocket's Grimer: Intense Kiss
    add(
        m,
        "intense_kiss_discards_the_defending_pokemon_and_all_attached_cards_at_the_end_of_their_next_turn",
        "At the end of your opponent's next turn, discard the Defending Pokémon and all attached cards.",
        attack(vec![
            Op::AttackDamage,
            Op::Mark {
                target: Target::OppActive,
                kind: MarkerKind::DiscardAtEnd,
                when: When::OppNext,
            },
        ]),
    );
    // Glaceon: Permeating Chill
    add(
        m,
        "permeating_chill_puts_9_damage_counters_on_the_defending_pokemon_at_the_end_of_their_next_turn",
        "At the end of your opponent's next turn, put 9 damage counters on the Defending Pokémon.",
        attack(vec![
            Op::AttackDamage,
            Op::Mark {
                target: Target::OppActive,
                kind: MarkerKind::CountersAtEnd(9),
                when: When::OppNext,
            },
        ]),
    );
    // Grafaiai: Mischievous Painting
    add(
        m,
        "mischievous_painting_attaches_up_to_3_energy_from_their_discard_pile_to_their_pokemon",
        "Attach up to 3 Energy cards from your opponent's discard pile to their Pokémon in any way you like.",
        attack(vec![Op::AttackDamage, Op::AttachOppDiscard { max: 3 }]),
    );
    // N's Joltik: Zapping Short
    add(
        m,
        "zapping_short_discards_their_tools_and_paralyzes_if_it_discarded_one",
        "Before doing damage, discard all Pokémon Tools from your opponent's Active Pokémon. If you discarded a Pokémon Tool in this way, your opponent's Active Pokémon is now Paralyzed.",
        attack(vec![
            Op::DiscardAttached {
                target: Target::OppActive,
                filter: Filter::Tool,
            },
            Op::AttackDamage,
            Op::StopUnless(Cond::DiscardedTool),
            Op::Inflict(Special::Paralyzed, Target::OppActive),
        ]),
    );
    // Shiftry: Expelling Tornado
    add(
        m,
        "expelling_tornado_keeps_3_of_their_benched_pokemon_and_shuffles_the_rest_into_their_deck",
        "Choose 3 of your opponent's Benched Pokémon. If you do, shuffle all of your opponent's Benched Pokémon that you didn't choose, and all cards attached to those Pokémon, into their deck.",
        attack(vec![Op::AttackDamage, Op::KeepOppBench(3)]),
    );
    // Inteleon: Bring Down
    add(
        m,
        "bring_down_knocks_out_the_pokemon_with_the_least_hp_remaining",
        "Choose a Pokémon in play (yours or your opponent's) that has the least HP remaining, except for this Pokémon, and it is Knocked Out.",
        attack(vec![
            Op::AttackDamage,
            Op::KnockOutChosen(Target::LeastHpRemaining),
        ]),
    );
    // Espathra: Mystical Eyes
    add(
        m,
        "mystical_eyes_devolves_one_evolved_pokemon_of_theirs_into_their_hand",
        "Devolve 1 of your opponent's evolved Pokémon by putting the highest Stage Evolution card on it into your opponent's hand.",
        attack(vec![
            Op::AttackDamage,
            Op::DevolveChosenToHand(Target::OppAny),
        ]),
    );
    // Espeon: Miraculous Shine
    add(
        m,
        "miraculous_shine_devolves_each_evolved_pokemon_of_theirs_into_their_hand",
        "Devolve each of your opponent's evolved Pokémon by putting the highest Stage Evolution card on it into your opponent's hand.",
        attack(vec![Op::AttackDamage, Op::DevolveToHand(Target::OppAny)]),
    );
    // Team Rocket's Moltres ex: Evil Incineration
    add(
        m,
        "evil_incineration_discards_their_active_pokemon_and_all_attached_cards",
        "Discard a Team Rocket's Energy from this Pokémon. If you do, discard your opponent's Active Pokémon and all attached cards.",
        attack(vec![
            Op::AttackDamage,
            Op::StopUnless(Cond::ThisHasEnergyCard(Filter::NamePrefix(
                "Team Rocket's Energy",
            ))),
            Op::DiscardEnergyThis {
                count: 1,
                filter: Filter::NamePrefix("Team Rocket's Energy"),
            },
            Op::DiscardPokemon(Target::OppActive),
        ]),
    );
    // Umbreon ex: Onyx
    add(
        m,
        "onyx_takes_a_prize_card_after_discarding_all_energy",
        "Discard all Energy from this Pokémon, and take a Prize card.",
        attack(vec![
            Op::AttackDamage,
            Op::DiscardAllEnergyThis,
            Op::TakePrizes(1),
        ]),
    );
    // Magcargo ex: Ground Burn
    add(
        m,
        "ground_burn_does_140_more_damage_for_each_energy_discarded_from_the_top_of_both_decks",
        "Discard the top card of each player's deck. This attack does 140 more damage for each Energy card discarded in this way.",
        attack(vec![
            Op::DiscardTopBothForBonus {
                filter: Filter::Energy,
                per: 140,
            },
            Op::AttackDamage,
        ]),
    );

    // Revavroom ex: Accelerator Flash
    add(
        m,
        "accelerator_flash_needs_a_move_to_active",
        "If this Pokémon moved from your Bench to the Active Spot this turn, this attack does 120 more damage.",
        attack(vec![
            Op::BonusDamage(120, Cond::ThisMovedToActiveThisTurn),
            Op::AttackDamage,
        ]),
    );
    // Revavroom ex: Shattering Speed
    add(
        m,
        "shattering_speed_discards_this_pokemon_and_all_attached_cards",
        "Discard this Pokémon and all attached cards.",
        attack(vec![Op::AttackDamage, Op::DiscardPokemon(Target::This)]),
    );
    // Wugtrio ex: Tricolor Pump (0 printed, so the times the cards set multiply nothing)
    add(
        m,
        "tricolor_pump_does_60_to_one_pokemon_for_each_energy_discarded_from_my_hand",
        "Discard up to 3 Energy cards from your hand. This attack does 60 damage to 1 of your opponent's Pokémon for each Energy card you discarded in this way. (Don't apply Weakness and Resistance for Benched Pokémon.)",
        attack(vec![
            Op::DiscardUpTo {
                max: 3,
                min: 0,
                filter: Filter::Energy,
            },
            Op::AttackDamage,
            Op::DamageToPer {
                amount: 60,
                per: Count::DiscardedThisAttack,
                target: Target::OppAny,
            },
        ]),
    );
    // Sinistcha: Spill the Tea
    add(
        m,
        "spill_the_tea_discards_up_to_3_grass_energy_from_my_pokemon_for_70_each",
        "Discard up to 3 Grass Energy cards from your Pokémon. This attack does 70 damage for each card you discarded in this way.",
        attack(vec![
            Op::MayDiscardEnergyMineUpTo {
                max: 3,
                filter: Filter::EnergyOfType(Grass),
            },
            Op::AttackDamage,
        ]),
    );
    // Ribombee: Plentiful Pollen
    add(
        m,
        "plentiful_pollen_takes_2_more_prizes_if_the_defending_pokemon_is_knocked_out_next_turn",
        "During your next turn, if the Defending Pokémon is Knocked Out, take 2 more Prize cards.",
        attack(vec![
            Op::AttackDamage,
            mark(Target::OppActive, MarkerKind::ExtraPrizes(2), When::MyNext),
        ]),
    );
    // Electivire: Unleash Lightning
    add(
        m,
        "unleash_lightning_stops_all_my_pokemon_attacking_during_my_next_turn",
        "During your next turn, your Pokémon can't attack. (This includes new Pokémon that come into play.)",
        attack(vec![
            Op::AttackDamage,
            Op::TeamAttackLock {
                opp: false,
                max_energy: u8::MAX,
            },
        ]),
    );
    // Walrein: Frigid Fangs
    add(
        m,
        "frigid_fangs_stops_their_pokemon_with_2_or_less_energy_attacking_next_turn",
        "During your opponent's next turn, Pokémon that have 2 or less Energy attached can't attack. (This includes new Pokémon that come into play.)",
        attack(vec![
            Op::AttackDamage,
            Op::TeamAttackLock {
                opp: true,
                max_energy: 2,
            },
        ]),
    );
    // Octillery: Jet of Ink
    add(
        m,
        "jet_of_ink_makes_the_defending_pokemon_flip_2_coins_to_attack_next_turn",
        "During your opponent's next turn, if the Defending Pokémon tries to use an attack, your opponent flips 2 coins. If either of them is tails, that attack doesn't happen.",
        attack(vec![
            Op::AttackDamage,
            mark(Target::OppActive, MarkerKind::AttackFlipBoth, When::OppNext),
        ]),
    );
    // Trevenant: Cursed Roots
    add(
        m,
        "cursed_roots_stops_energy_attached_from_their_hand_to_the_defending_pokemon",
        "During your opponent's next turn, Energy can't be attached from your opponent's hand to the Defending Pokémon.",
        attack(vec![
            Op::AttackDamage,
            mark(
                Target::OppActive,
                MarkerKind::NoEnergyFromHand,
                When::OppNext,
            ),
        ]),
    );
    // Hypno: Daydream
    add(
        m,
        "daydream_ends_their_turn_when_they_attach_energy_from_hand_to_the_defending_pokemon",
        "During your opponent's next turn, if they attach an Energy card from their hand to the Defending Pokémon, their turn ends.",
        attack(vec![
            Op::AttackDamage,
            mark(
                Target::OppActive,
                MarkerKind::HandAttachEndsTurn,
                When::OppNext,
            ),
        ]),
    );
    // Zamazenta: Strong Bash
    add(
        m,
        "strong_bash_puts_counters_equal_to_the_damage_done_on_the_attacking_pokemon",
        "During your opponent's next turn, if this Pokémon is damaged by an attack (even if this Pokémon is Knocked Out), put damage counters on the Attacking Pokémon equal to the damage done to this Pokémon.",
        attack(vec![
            Op::AttackDamage,
            mark(Target::This, MarkerKind::RetaliateEqual, When::OppNext),
        ]),
    );
    // Miraidon: C.O.D.E.: Protect
    add(
        m,
        "code_protect_stops_pokemon_ex_damaging_my_future_pokemon_next_turn",
        "During your opponent's next turn, prevent all damage done to each of your Future Pokémon by attacks from Pokémon ex. If this Pokémon is no longer your Active Pokémon, this effect ends.",
        attack(vec![
            Op::AttackDamage,
            mark(
                Target::This,
                MarkerKind::TeamPreventFrom(Filter::HasSubtype("Future"), Filter::PokemonEx),
                When::OppNext,
            ),
        ]),
    );
    // Heatran: Lava Wall
    add(
        m,
        "lava_wall_stops_damage_from_burned_pokemon_next_turn",
        "During your opponent's next turn, prevent all damage done to this Pokémon by attacks from Burned Pokémon.",
        attack(vec![
            Op::AttackDamage,
            mark(
                Target::This,
                MarkerKind::PreventDamageFromBurned,
                When::OppNext,
            ),
        ]),
    );
}

/// One card of their revealed hand, shuffled into their deck (Watchog).
fn pick_into_deck() -> Op {
    Op::FromOppHand {
        max: 1,
        min: 1,
        filter: Filter::Any,
        dest: Dest::DeckShuffle,
    }
}
