//! Ability programs of the effect table. Keys are copied verbatim from data/cards.json.

use super::{
    ACT, Cond, Count, Dest, Filter, KoCards, MarkerKind, Op, Passive, Table, Target, Trigger, When,
    Who, Zone, ability, add, search,
};
use crate::cards::EnergyType;
use crate::cards::EnergyType::{
    Colorless, Darkness, Fighting, Fire, Grass, Lightning, Metal, Psychic, Water,
};
use crate::state::Special;

/// "Has Team Rocket in its name": every current card uses the "Team Rocket's " prefix.
const TR: &str = "Team Rocket's ";

/// "Once during your turn, when this Pokémon moves from your Bench to the Active Spot".
const TO_ACTIVE: Trigger = Trigger::OnMove {
    to_active: true,
    named: None,
};

pub(super) fn add_all(m: &mut Table) {
    // Team Rocket's Spidops: Charging Up
    add(
        m,
        "spidops_attaches_energy_to_itself",
        "Once during your turn, you may attach a Basic Energy card from your discard pile to this Pokémon.",
        ability(
            ACT,
            vec![
                Op::Require(Cond::InZone(Zone::Discard, Filter::BasicEnergy)),
                Op::AttachAny {
                    zone: Zone::Discard,
                    max: 1,
                    min: 1,
                    filter: Filter::BasicEnergy,
                    target: Target::This,
                },
            ],
        ),
    );
    // Team Rocket's Mewtwo ex: Power Saver (the hook is `attack::guard`)
    add(
        m,
        "power_saver_needs_four_team_rocket_pokemon",
        "This Pokémon can't attack unless you have 4 or more Team Rocket's Pokémon in play.",
        ability(
            Trigger::Passive(Passive::AttackNeedsNamedInPlay(TR, 4)),
            vec![],
        ),
    );
    // Mega Venusaur ex: Solar Transfer
    add(
        m,
        "solar_transfer_moves_grass_energy_as_often_as_you_like",
        "As often as you like during your turn, you may use this Ability. Move a Basic Grass Energy from 1 of your Pokémon to another of your Pokémon.",
        ability(
            Trigger::Activated {
                once_per_turn: false,
                name_limit: None,
            },
            vec![
                Op::Require(Cond::MyHasBench),
                Op::Require(Cond::MyPokemonHasEnergy(Filter::BasicEnergyOfType(Grass))),
                Op::MoveEnergy {
                    from: Target::MyAny,
                    to: Target::MyAny,
                    filter: Filter::BasicEnergyOfType(Grass),
                },
            ],
        ),
    );
    // Yveltal: Life-Locked (the hook is `effect::heal`)
    add(
        m,
        "life_locked_stops_healing_the_opponents_active",
        "Your opponent's Active Pokémon can't be healed.",
        ability(Trigger::Passive(Passive::OppActiveCantHeal), vec![]),
    );
    // Chandelure: Alluring Light
    add(
        m,
        "alluring_light_each_player_draws",
        "Once during your turn, you may have each player draw a card.",
        ability(ACT, vec![Op::Draw(Who::Both, 1)]),
    );
    // Cinderace: Explosiveness (the hook is `setup::legal_actions`)
    add(
        m,
        "explosiveness_starts_as_the_active_pokemon",
        "If this Pokémon is in your hand when you are setting up to play, you may put it face down in the Active Spot.",
        ability(Trigger::Passive(Passive::StartActiveFromHand), vec![]),
    );
    // Archaludon ex: Assemble Alloy
    add(
        m,
        "assemble_alloy_attaches_metal_to_metal_pokemon",
        "When you play this Pokémon from your hand to evolve 1 of your Pokémon during your turn, you may attach up to 2 Basic Metal Energy cards from your discard pile to your Metal Pokémon in any way you like.",
        ability(
            Trigger::OnEvolveFromHand { name_limit: None },
            vec![
                Op::Require(Cond::InZone(
                    Zone::Discard,
                    Filter::BasicEnergyOfType(Metal),
                )),
                Op::AttachAny {
                    zone: Zone::Discard,
                    max: 2,
                    min: 0,
                    filter: Filter::BasicEnergyOfType(Metal),
                    target: Target::MyAnyOfType(Metal),
                },
            ],
        ),
    );
    // Galvantula: Compound Eyes (the hook is `passive::attack_bonus`)
    add(
        m,
        "compound_eyes_adds_fifty_against_an_ability",
        "Attacks used by this Pokémon do 50 more damage to your opponent's Active Pokémon that has an Ability (before applying Weakness and Resistance).",
        ability(Trigger::Passive(Passive::DealsMoreVsAbility(50)), vec![]),
    );
    // Bouffalant: Curly Wall (the hook is `passive::damage_taken`)
    add(
        m,
        "curly_wall_needs_another_bouffalant",
        "As long as you have at least 1 other Bouffalant in play, all of your Basic Colorless Pokémon take 60 less damage from attacks from your opponent's Pokémon (after applying Weakness and Resistance). The effect of Curly Wall doesn't stack.",
        ability(
            Trigger::Passive(Passive::BasicColorlessTakesLessWithOther(60)),
            vec![],
        ),
    );
    // Relicanth: Memory Dive (the hook is `attack::attack_list`)
    add(
        m,
        "memory_dive_uses_previous_evolutions_attacks",
        "Each of your evolved Pokémon can use any attack from its previous Evolutions. (You still need the necessary Energy to use each attack.)",
        ability(Trigger::Passive(Passive::EvolvedUseOldAttacks), vec![]),
    );

    // Marnie's Grimmsnarl ex
    add(
        m,
        "grimmsnarl_attaches_darkness_to_marnies",
        "When you play this Pokémon from your hand to evolve 1 of your Pokémon during your turn, you may search your deck for up to 5 Basic Darkness Energy cards and attach them to your Marnie's Pokémon in any way you like. Then, shuffle your deck.",
        ability(
            Trigger::OnEvolveFromHand { name_limit: None },
            vec![
                Op::Require(Cond::DeckNotEmpty),
                Op::AttachAny {
                    zone: Zone::Deck,
                    max: 5,
                    min: 0,
                    filter: Filter::BasicEnergyOfType(Darkness),
                    target: Target::MyNamed("Marnie's "),
                },
                Op::ShuffleDeck,
            ],
        ),
    );
    // Froslass (the hook is `checkup::freezing_shroud`)
    add(
        m,
        "freezing_shroud_hits_pokemon_with_abilities",
        "During Pokémon Checkup, put 1 damage counter on each Pokémon that has an Ability (both yours and your opponent's), except any Froslass.",
        ability(
            Trigger::Passive(Passive::CheckupCountersOnAbilities),
            vec![],
        ),
    );
    // Drakloak: Recon Directive
    add(
        m,
        "recon_directive_once_per_turn_and_private",
        "Once during your turn, you may look at the top 2 cards of your deck and put 1 of them into your hand. Put the other card on the bottom of your deck.",
        ability(
            Trigger::Activated {
                once_per_turn: true,
                name_limit: None,
            },
            vec![Op::Require(Cond::DeckNotEmpty), Op::LookTopTakeOne(2)],
        ),
    );
    // Munkidori: Adrena-Brain
    add(
        m,
        "adrena_brain_moves_counters_and_can_ko",
        "Once during your turn, if this Pokémon has any Darkness Energy attached, you may move up to 3 damage counters from 1 of your Pokémon to 1 of your opponent's Pokémon.",
        ability(
            Trigger::Activated {
                once_per_turn: true,
                name_limit: None,
            },
            vec![
                Op::Require(Cond::ThisHasEnergy(EnergyType::Darkness)),
                Op::Require(Cond::MyPokemonHasDamage),
                Op::MoveCounters {
                    max: 3,
                    from: Target::MyAny,
                    to: Target::OppAny,
                    repeat: false,
                },
            ],
        ),
    );
    // Fezandipiti ex: Flip the Script
    add(
        m,
        "flip_the_script_after_ko_only_once",
        "Once during your turn, if any of your Pokémon were Knocked Out during your opponent's last turn, you may draw 3 cards. You can't use more than 1 Flip the Script Ability each turn.",
        ability(
            Trigger::Activated {
                once_per_turn: true,
                name_limit: Some("Flip the Script"),
            },
            vec![Op::Require(Cond::KoDuringOppLastTurn), Op::Draw(Who::Me, 3)],
        ),
    );
    // Mega Kangaskhan ex: Run Errand
    add(
        m,
        "run_errand_draws_two_once_per_turn_from_the_active_spot",
        "Once during your turn, if this Pokémon is in the Active Spot, you may use this Ability. Draw 2 cards. You can't use more than 1 Run Errand Ability each turn.",
        ability(
            Trigger::Activated {
                once_per_turn: true,
                name_limit: Some("Run Errand"),
            },
            vec![Op::Require(Cond::ThisIsActive), Op::Draw(Who::Me, 2)],
        ),
    );
    // Latias ex: Skyliner (the hook is `passive::retreat_cost`)
    add(
        m,
        "skyliner_frees_the_retreat_of_basics",
        "Your Basic Pokémon in play have no Retreat Cost.",
        ability(Trigger::Passive(Passive::NoRetreatForBasics), vec![]),
    );
    // Lillie's Clefairy ex: Fairy Zone (the hook is `passive::weakness`)
    add(
        m,
        "fairy_zone_makes_the_opponents_dragons_weak_to_psychic",
        "The Weakness of each of your opponent's Dragon Pokémon in play is now Psychic. (Apply Weakness as ×2.)",
        ability(Trigger::Passive(Passive::OppDragonWeakToPsychic), vec![]),
    );
    // Kyurem: Plasma Bane (the hook is `passive::attack_cost`)
    add(
        m,
        "plasma_bane_needs_colress_in_the_opponents_discard",
        "If your opponent has any cards in their discard pile that have \"Colress\" in the name, this Pokémon can use the Trifrost attack for Colorless.",
        ability(
            Trigger::Passive(Passive::ColorlessAttackIfOppDiscardHas {
                attack: "Trifrost",
                name: "Colress",
            }),
            vec![],
        ),
    );
    // Mew ex: Memory Helix (the hook is `attack::legal_actions`)
    add(
        m,
        "memory_helix_uses_benched_attacks_with_mews_energy",
        "This Pokémon can use the attacks of any of your Benched Pokémon. (You still need the necessary Energy to use each attack.)",
        ability(Trigger::Passive(Passive::UseBenchAttacks), vec![]),
    );
    // Iron Thorns ex: Initialization (the hook is `passive::abilities_on`)
    add(
        m,
        "iron_thorns_turns_off_rule_box_abilities_on_both_sides",
        "As long as this Pokémon is in the Active Spot, Pokémon with a Rule Box in play (both yours and your opponent's) have no Abilities, except for Future Pokémon. (Pokémon ex, Pokémon V, etc. have Rule Boxes.)",
        ability(Trigger::Passive(Passive::RuleBoxNoAbilities), vec![]),
    );
    // Genesect ACE Nullifier (the hook is `passive::ace_spec_locked`)
    add(
        m,
        "ace_nullifier_blocks_ace_spec_cards",
        "If this Pokémon has a Pokémon Tool attached, your opponent can't play any ACE SPEC cards from their hand.",
        ability(Trigger::Passive(Passive::OppNoAceSpec), vec![]),
    );
    // Tornadus, Thundurus, Landorus, Enamorus: Incarnate Solidarity (the hook is `passive::attack_cost`)
    add(
        m,
        "incarnate_solidarity_ignores_colorless",
        "If you have Tornadus, Thundurus, Landorus, and Enamorus in play, ignore all Colorless Energy in the costs of attacks used by this Pokémon.",
        ability(Trigger::Passive(Passive::IgnoreColorlessWithFour), vec![]),
    );
    // Bloodmoon Ursaluna ex: Seasoned Skill (the hook is `passive::attack_cost`)
    add(
        m,
        "blood_moon_costs_one_colorless_less_per_prize_taken",
        "Blood Moon used by this Pokémon costs Colorless less for each Prize card your opponent has taken.",
        ability(
            Trigger::Passive(Passive::ColorlessLessPerOppPrize {
                attack: "Blood Moon",
            }),
            vec![],
        ),
    );
    // Meowth ex: Last-Ditch Catch
    add(
        m,
        "meowth_trigger_is_optional",
        "Once during your turn, when you play this Pokémon from your hand onto your Bench, you may use this Ability. Search your deck for a Supporter card, reveal it, and put it into your hand. Then, shuffle your deck. You can't use more than 1 Ability that has \"Last-Ditch\" in its name each turn.",
        ability(
            Trigger::OnBenchFromHand {
                name_limit: Some("Last-Ditch"),
            },
            vec![
                search(Zone::Deck, Filter::Supporter, 1, Dest::Hand),
                Op::ShuffleDeck,
            ],
        ),
    );
    // Tatsugiri: Attract Customers
    add(
        m,
        "attract_customers_finds_a_supporter_in_the_top_six",
        "Once during your turn, if this Pokémon is in the Active Spot, you may look at the top 6 cards of your deck, reveal a Supporter card you find there, and put it into your hand. Shuffle the other cards back into your deck.",
        ability(
            ACT,
            vec![
                Op::Require(Cond::ThisIsActive),
                Op::Require(Cond::DeckNotEmpty),
                Op::LookTop(6),
                Op::HeldSearch {
                    filter: Filter::Supporter,
                    max: 1,
                    dest: Dest::Hand,
                },
                Op::HeldIntoDeck,
                Op::ShuffleDeck,
            ],
        ),
    );
    // Talonflame ex: Excited Dive (used from the hand with `PlayBasic`)
    add(
        m,
        "excited_dive_benches_talonflame_from_the_hand",
        "Once during your turn, if this Pokémon is in your hand, and if you have any Colorless Mega Evolution Pokémon ex in play, you may use this Ability. Put this Pokémon onto your Bench.",
        ability(
            Trigger::FromHand { name_limit: None },
            vec![Op::Require(Cond::InPlay(Filter::MegaExOfType(
                EnergyType::Colorless,
            )))],
        ),
    );
    // Mega Rayquaza ex: Ruler's Roar
    add(
        m,
        "rulers_roar_attaches_a_basic_energy_from_the_top_four",
        "Once during your turn, when you play this Pokémon from your hand onto your Bench, you may use this Ability. Look at the top 4 cards of your deck and attach a Basic Energy card you find there to this Pokémon. Shuffle the other cards and put them on the bottom of your deck.",
        ability(
            Trigger::OnBenchFromHand { name_limit: None },
            vec![
                Op::Require(Cond::DeckNotEmpty),
                Op::LookTop(4),
                Op::HeldSearch {
                    filter: Filter::BasicEnergy,
                    max: 1,
                    dest: Dest::AttachThis,
                },
                Op::HeldToDeckBottom,
            ],
        ),
    );
    // Teal Mask Ogerpon ex: Teal Dance (not the turn's Energy attachment)
    add(
        m,
        "teal_dance_attaches_grass_and_draws_without_using_the_attachment",
        "Once during your turn, you may attach a Basic Grass Energy card from your hand to this Pokémon. If you attached Energy to a Pokémon in this way, draw a card.",
        ability(
            ACT,
            vec![
                Op::Require(Cond::InZone(
                    Zone::Hand,
                    Filter::BasicEnergyOfType(EnergyType::Grass),
                )),
                Op::AttachFromHand {
                    max: 1,
                    min: 1,
                    filter: Filter::BasicEnergyOfType(EnergyType::Grass),
                    target: Target::This,
                },
                Op::Draw(Who::Me, 1),
            ],
        ),
    );
    // Ethan's Ho-Oh ex: Golden Flame
    add(
        m,
        "golden_flame_attaches_up_to_two_fire_to_a_benched_ethans_pokemon",
        "Once during your turn, you may attach up to 2 Basic Fire Energy cards from your hand to 1 of your Benched Ethan's Pokémon.",
        ability(
            ACT,
            vec![
                Op::Require(Cond::InZone(
                    Zone::Hand,
                    Filter::BasicEnergyOfType(EnergyType::Fire),
                )),
                Op::Require(Cond::HasTarget(Target::MyBenchNamed("Ethan's "))),
                Op::AttachFromHand {
                    max: 2,
                    min: 0,
                    filter: Filter::BasicEnergyOfType(EnergyType::Fire),
                    target: Target::MyBenchNamed("Ethan's "),
                },
            ],
        ),
    );
    // Pecharunt ex: Subjugating Chains
    add(
        m,
        "subjugating_chains_switches_in_a_darkness_pokemon_and_poisons_it",
        "Once during your turn, you may switch 1 of your Benched Darkness Pokémon, except any Pecharunt ex, with your Active Pokémon. If you do, the new Active Pokémon is now Poisoned. You can't use more than 1 Subjugating Chains Ability each turn.",
        ability(
            Trigger::Activated {
                once_per_turn: true,
                name_limit: Some("Subjugating Chains"),
            },
            vec![
                Op::Require(Cond::HasTarget(Target::MyBenchOfTypeExcept(
                    EnergyType::Darkness,
                    "Pecharunt ex",
                ))),
                Op::SwitchMine(Target::MyBenchOfTypeExcept(
                    EnergyType::Darkness,
                    "Pecharunt ex",
                )),
                Op::Inflict(Special::Poisoned, Target::MyActive),
            ],
        ),
    );
    // Chien-Pao: Snow Sink
    add(
        m,
        "snow_sink_may_discard_the_stadium",
        "When you play this Pokémon from your hand onto your Bench during your turn, you may discard a Stadium in play.",
        ability(
            Trigger::OnBenchFromHand { name_limit: None },
            vec![Op::Require(Cond::StadiumInPlay), Op::DiscardStadium],
        ),
    );
    // N's Zoroark ex: Trade. Nothing is played from the hand, so "OtherCardsInHand(0)" is "hand
    // not empty".
    add(
        m,
        "trade_discards_a_card_then_draws_two",
        "You must discard a card from your hand in order to use this Ability. Once during your turn, you may draw 2 cards.",
        ability(
            ACT,
            vec![
                Op::Require(Cond::OtherCardsInHand(0)),
                Op::DiscardFromHand {
                    count: 1,
                    filter: Filter::Any,
                },
                Op::Draw(Who::Me, 2),
            ],
        ),
    );
    // Talonflame: Sky Hunt
    add(
        m,
        "sky_hunt_discards_a_random_card_on_heads",
        "Once during your turn, you may use this Ability. Flip a coin. If heads, discard a random card from your opponent's hand.",
        ability(ACT, vec![Op::FlipOrStop, Op::DiscardRandom(1)]),
    );
    // Metang: Metal Maker
    add(
        m,
        "metal_maker_attaches_metal_from_the_top_four",
        "Once during your turn, you may look at the top 4 cards of your deck and attach any number of Basic Metal Energy cards you find there to your Pokémon in any way you like. Shuffle the other cards and put them on the bottom of your deck.",
        ability(
            ACT,
            vec![
                Op::Require(Cond::DeckNotEmpty),
                Op::LookTop(4),
                Op::HeldAttachAny {
                    filter: Filter::BasicEnergyOfType(EnergyType::Metal),
                    target: Target::MyAny,
                    max: u8::MAX,
                },
                Op::HeldToDeckBottom,
            ],
        ),
    );
    // Grumpig: Energized Steps
    add(
        m,
        "energized_steps_attaches_basic_energy_when_evolving_from_the_hand",
        "Once during your turn, when you play this Pokémon from your hand to evolve 1 of your Pokémon, you may use this Ability. Look at the top 4 cards of your deck and attach any number of Basic Energy cards you find there to your Pokémon in any way you like. Shuffle the other cards back into your deck.",
        ability(
            Trigger::OnEvolveFromHand { name_limit: None },
            vec![
                Op::Require(Cond::DeckNotEmpty),
                Op::LookTop(4),
                Op::HeldAttachAny {
                    filter: Filter::BasicEnergy,
                    target: Target::MyAny,
                    max: u8::MAX,
                },
                Op::HeldIntoDeck,
                Op::ShuffleDeck,
            ],
        ),
    );
    // Genesect ex: Metallic Signal
    add(
        m,
        "metallic_signal_finds_evolution_metal_pokemon",
        "Once during your turn, you may search your deck for up to 2 Evolution Metal Pokémon, reveal them, and put them into your hand. Then, shuffle your deck.",
        ability(
            ACT,
            vec![
                Op::Require(Cond::DeckNotEmpty),
                search(
                    Zone::Deck,
                    Filter::EvolutionOfType(EnergyType::Metal),
                    2,
                    Dest::Hand,
                ),
                Op::ShuffleDeck,
            ],
        ),
    );
    // Flutter Mane: Midnight Fluttering (the hook is `passive::abilities_on`)
    add(
        m,
        "midnight_fluttering_turns_off_the_opposing_active",
        "As long as this Pokémon is in the Active Spot, your opponent's Active Pokémon has no Abilities, except for Midnight Fluttering.",
        ability(Trigger::Passive(Passive::OppActiveNoAbilities), vec![]),
    );
    // Dudunsparce: Run Away Draw
    add(
        m,
        "run_away_draw_shuffles_dudunsparce_in",
        "Once during your turn, you may draw 3 cards. If you drew any cards in this way, shuffle this Pokémon and all attached cards into your deck.",
        ability(
            ACT,
            vec![
                Op::Require(Cond::DeckNotEmpty),
                Op::Draw(Who::Me, 3),
                Op::ShuffleThisIntoDeck,
            ],
        ),
    );
    // Abra: Teleporter
    add(
        m,
        "shuffle_this_into_the_deck",
        "Once during your turn, if this Pokémon is in the Active Spot, you may shuffle it and all attached cards into your deck.",
        ability(
            ACT,
            vec![Op::Require(Cond::ThisIsActive), Op::ShuffleThisIntoDeck],
        ),
    );
    // Mega Gengar ex: Shadowy Concealment
    add(
        m,
        "prize_hooks_change_the_prizes_taken",
        "If 1 of your Darkness Pokémon is Knocked Out by damage from an attack from your opponent's Pokémon ex, that player takes 1 fewer Prize card. The effect of Shadowy Concealment doesn't stack.",
        ability(
            Trigger::Passive(Passive::FewerPrizesTypeVsEx(EnergyType::Darkness)),
            vec![],
        ),
    );
    // Shedinja: Fragile Husk
    add(
        m,
        "prize_hooks_change_the_prizes_taken",
        "If this Pokémon is Knocked Out by damage from an attack from your opponent's Pokémon ex, your opponent can't take any Prize cards for it.",
        ability(Trigger::Passive(Passive::NoPrizesVsEx), vec![]),
    );
    // Munkidori ex: Oh No You Don't
    add(
        m,
        "prize_hooks_change_the_prizes_taken",
        "If this Pokémon is Knocked Out by damage from an attack from your opponent's Pokémon, and if you have any Pecharunt ex in play, your opponent takes 1 fewer Prize card.",
        ability(
            Trigger::Passive(Passive::FewerPrizesWithInPlay("Pecharunt ex")),
            vec![],
        ),
    );
    // Hydreigon ex: Greedy Eater
    add(
        m,
        "prize_hooks_change_the_prizes_taken",
        "If your opponent's Basic Pokémon is Knocked Out by damage from an attack used by this Pokémon, take 1 more Prize card.",
        ability(Trigger::Passive(Passive::MorePrizesVsBasic), vec![]),
    );
    // Damage shields: the hooks are `passive::damage_taken` (step 4) and `passive::survives`.
    // Crustle DRI 12: Mysterious Rock Inn; Sylveon PRE 40: Safeguard
    add(
        m,
        "crustle_and_friends_prevent_damage_by_attacker_kind",
        "Prevent all damage done to this Pokémon by attacks from your opponent's Pokémon ex.",
        ability(
            Trigger::Passive(Passive::PreventDamageFrom(Filter::PokemonEx)),
            vec![],
        ),
    );
    // Farigiraf ex: Armor Tail
    add(
        m,
        "crustle_and_friends_prevent_damage_by_attacker_kind",
        "Prevent all damage done to this Pokémon by attacks from your opponent's Basic Pokémon ex.",
        ability(
            Trigger::Passive(Passive::PreventDamageFrom(Filter::BasicPokemonEx)),
            vec![],
        ),
    );
    // Cornerstone Mask Ogerpon ex: Cornerstone Stance
    add(
        m,
        "crustle_and_friends_prevent_damage_by_attacker_kind",
        "Prevent all damage from attacks done to this Pokémon by your opponent's Pokémon that have an Ability.",
        ability(
            Trigger::Passive(Passive::PreventDamageFrom(Filter::PokemonWithAbility)),
            vec![],
        ),
    );
    // Shaymin: Flower Curtain
    add(
        m,
        "flower_curtain_protects_benched_pokemon_without_a_rule_box",
        "Prevent all damage done to your Benched Pokémon that don't have a Rule Box by attacks from your opponent's Pokémon. (Pokémon ex, Pokémon V, etc. have Rule Boxes.)",
        ability(Trigger::Passive(Passive::BenchNoRuleBoxSafe), vec![]),
    );
    // Poltchageist TWM 20, Misty's Magikarp DRI 48, Pikachu 30C 33
    add(
        m,
        "bench_shields_stop_damage_and_effects_on_the_bench",
        "As long as this Pokémon is on your Bench, prevent all damage from and effects of attacks from your opponent's Pokémon done to this Pokémon.",
        ability(Trigger::Passive(Passive::BenchSafe), vec![]),
    );
    // Rabsca TEF 24
    add(
        m,
        "bench_shields_stop_damage_and_effects_on_the_bench",
        "Prevent all damage from and effects of attacks from your opponent's Pokémon done to your Benched Pokémon.",
        ability(Trigger::Passive(Passive::TeamBenchSafe), vec![]),
    );
    // Skeledirge SSP 31, Empoleon ex PFL 70, Antique Cover Fossil SCR 129
    add(
        m,
        "ability_shields_stop_effects_of_attacks_or_abilities",
        "Prevent all effects of attacks used by your opponent's Pokémon done to this Pokémon. (Damage is not an effect.)",
        ability(Trigger::Passive(Passive::PreventEffects), vec![]),
    );
    // Antique Armor Fossil PBL 72
    add(
        m,
        "fossil_abilities_protect",
        "As long as this Pokémon is in the Active Spot, all of your Pokémon take 10 less damage from attacks from your opponent's Pokémon (after applying Weakness and Resistance).",
        ability(Trigger::Passive(Passive::ActiveTeamTakesLess(10)), vec![]),
    );
    // Antique Plume Fossil WHT 79
    add(
        m,
        "fossil_abilities_protect",
        "As long as this Pokémon is on your Bench, prevent all damage done to this Pokémon by attacks from your opponent's Pokémon.",
        ability(Trigger::Passive(Passive::BenchNoDamage), vec![]),
    );
    // Shuppet PBL 33, Poltchageist PBL 5
    add(
        m,
        "ability_shields_stop_effects_of_attacks_or_abilities",
        "Prevent all effects of your opponent's Pokémon's attacks and Abilities done to this Pokémon. (Damage is not an effect.)",
        ability(
            Trigger::Passive(Passive::PreventEffectsAndAbilities),
            vec![],
        ),
    );
    // Crustle BLK 52: Sturdy; Pikachu ex: Resolute Heart
    add(
        m,
        "full_hp_pokemon_survive_with_ten_hp",
        "If this Pokémon has full HP and would be Knocked Out by damage from an attack, it is not Knocked Out, and its remaining HP becomes 10.",
        ability(Trigger::Passive(Passive::SurvivesAtFullHp), vec![]),
    );
    // Annihilape PBL 41: Durable Body (the hook is `passive::survives`)
    add(
        m,
        "durable_body_survives_on_heads",
        "If this Pokémon would be Knocked Out by damage from an attack, flip a coin. If heads, this Pokémon is not Knocked Out, and its remaining HP becomes 10.",
        ability(Trigger::Passive(Passive::SurvivesOnHeads), vec![]),
    );
    // Annihilape DRI 92: Lose Cool (the hook is `passive::attack_bonus`)
    add(
        m,
        "lose_cool_needs_two_counters",
        "If this Pokémon has 2 or more damage counters on it, attacks used by this Pokémon do 120 more damage to your opponent's Active Pokémon (before applying Weakness and Resistance).",
        ability(Trigger::Passive(Passive::DamagedDealsMore(120)), vec![]),
    );
    // Spiritomb MEG 87: Spiteful Swirl (the hook is `damage::react`)
    add(
        m,
        "spiteful_swirl_adds_a_counter_per_spiritomb",
        "If your Active Darkness Pokémon is damaged by an attack from your opponent's Pokémon (even if your Active Darkness Pokémon is Knocked Out), place 1 damage counter on the Attacking Pokémon.",
        ability(Trigger::Passive(Passive::TeamDarkRetaliate(1)), vec![]),
    );
    // Iron Crown ex: Cobalt Command (the hook is `passive::attack_bonus`)
    add(
        m,
        "iron_crown_boosts_other_future_pokemon",
        "Attacks used by your Future Pokémon, except any Iron Crown ex, do 20 more damage to your opponent's Active Pokémon (before applying Weakness and Resistance).",
        ability(
            Trigger::Passive(Passive::TeamSubtypeDealsMore("Future", 20)),
            vec![],
        ),
    );
    add(
        m,
        "ripening_charge_attaches_grass_and_heals_that_pokemon",
        "Once during your turn, you may attach a Basic Grass Energy card from your hand to 1 of your Pokémon. If you attached Energy to a Pokémon in this way, heal 30 damage from that Pokémon.",
        ability(
            ACT,
            vec![
                Op::Require(Cond::InZone(Zone::Hand, Filter::BasicEnergyOfType(Grass))),
                Op::AttachFromHand {
                    max: 1,
                    min: 1,
                    filter: Filter::BasicEnergyOfType(Grass),
                    target: Target::MyAny,
                },
                Op::HealAttached(30),
            ],
        ),
    );
    // Special Conditions from Abilities (`effect::inflict`, shields as for any Ability)
    add(
        m,
        "abilities_inflict_special_conditions",
        "Once during your turn, if this Pokémon is in the Active Spot, you may make your opponent's Active Pokémon Asleep.",
        ability(
            ACT,
            vec![
                Op::Require(Cond::ThisIsActive),
                Op::Inflict(Special::Asleep, Target::OppActive),
            ],
        ),
    );
    add(
        m,
        "abilities_inflict_special_conditions",
        "Once during your turn, if this Pokémon is in the Active Spot, you may make your opponent's Active Pokémon Burned.",
        ability(
            ACT,
            vec![
                Op::Require(Cond::ThisIsActive),
                Op::Inflict(Special::Burned, Target::OppActive),
            ],
        ),
    );
    add(
        m,
        "abilities_inflict_special_conditions",
        "You must discard a Basic Fire Energy card from your hand in order to use this Ability. Once during your turn, you may make your opponent's Active Pokémon Burned.",
        ability(
            ACT,
            vec![
                Op::Require(Cond::InZone(Zone::Hand, Filter::BasicEnergyOfType(Fire))),
                Op::DiscardFromHand {
                    count: 1,
                    filter: Filter::BasicEnergyOfType(Fire),
                },
                Op::Inflict(Special::Burned, Target::OppActive),
            ],
        ),
    );
    add(
        m,
        "abilities_inflict_special_conditions",
        "Once during your turn, you may flip a coin. If heads, choose Burned, Confused, or Poisoned. Your opponent's Active Pokémon is now affected by that Special Condition.",
        ability(
            ACT,
            vec![
                Op::FlipOrStop,
                Op::ChooseMode(3),
                Op::Inflict(Special::Burned, Target::OppActive),
                Op::Inflict(Special::Confused, Target::OppActive),
                Op::Inflict(Special::Poisoned, Target::OppActive),
            ],
        ),
    );
    add(
        m,
        "immunity_sources",
        "This Pokémon can't be Asleep.",
        ability(Trigger::Passive(Passive::ImmuneTo(Special::Asleep)), vec![]),
    );
    // Pokémon Checkup extras (the hook is `passive::checkup_extra`)
    add(
        m,
        "checkup_extras_add_after_poison_and_burn",
        "As long as this Pokémon is in the Active Spot, put 5 more damage counters on your opponent's Poisoned Pokémon during Pokémon Checkup.",
        ability(Trigger::Passive(Passive::OppPoisonedMore(50)), vec![]),
    );
    add(
        m,
        "checkup_extras_add_after_poison_and_burn",
        "During Pokémon Checkup, put 3 more damage counters on your opponent's Burned Pokémon.",
        ability(Trigger::Passive(Passive::OppBurnedMore(30)), vec![]),
    );
    add(
        m,
        "checkup_extras_add_after_poison_and_burn",
        "If this Pokémon remains Asleep during Pokémon Checkup, heal all damage from this Pokémon.",
        ability(Trigger::Passive(Passive::HealAllIfAsleep), vec![]),
    );
    // Festival Lead: Dipplin, Goldeen, Seaking, Swirlix (the hook is `attack::attack_again`)
    add(
        m,
        "festival_lead_attacks_twice_under_festival_grounds",
        "If Festival Grounds is in play, this Pokémon may use an attack it has twice. If the first attack Knocks Out your opponent's Active Pokémon, you may attack again after your opponent chooses a new Active Pokémon.",
        ability(Trigger::Passive(Passive::AttackTwice), vec![]),
    );
    // Meganium: Wild Growth (the hook is `energy::card_units`)
    add(
        m,
        "wild_growth_doubles_basic_grass",
        "Each Basic Grass Energy attached to all of your Pokémon provides GrassGrass Energy. The effect of Wild Growth doesn't stack.",
        ability(Trigger::Passive(Passive::DoubleBasicEnergy(Grass)), vec![]),
    );
    // Archaludon
    add(
        m,
        "retreat_cost_sources_add_up",
        "All of your Pokémon that have Metal Energy attached have no Retreat Cost.",
        ability(
            Trigger::Passive(Passive::TeamNoRetreatWithEnergy(Metal)),
            vec![],
        ),
    );
    // Toedscruel JTG 89
    add(
        m,
        "retreat_cost_sources_add_up",
        "As long as this Pokémon is on your Bench, your Active Pokémon's Retreat Cost is ColorlessColorless less.",
        ability(
            Trigger::Passive(Passive::BenchedActiveRetreatLess(2)),
            vec![],
        ),
    );
    // Zoroark 30C 96
    add(
        m,
        "retreat_cost_sources_add_up",
        "As long as this Pokémon is on your Bench, your Active Pokémon's Retreat Cost is 2 less.",
        ability(
            Trigger::Passive(Passive::BenchedActiveRetreatLess(2)),
            vec![],
        ),
    );
    // Charmander PFL 11 (Agile), Ethan's Magcargo (Melt Away)
    add(
        m,
        "retreat_cost_sources_add_up",
        "If this Pokémon has no Energy attached, it has no Retreat Cost.",
        ability(Trigger::Passive(Passive::NoRetreatWithoutEnergy), vec![]),
    );
    // Wimpod DLR 10
    add(
        m,
        "retreat_cost_sources_add_up",
        "If your opponent has any Pokémon ex in play, this Pokémon has no Retreat Cost.",
        ability(Trigger::Passive(Passive::NoRetreatVsEx), vec![]),
    );
    // Ariados TWM 5 (Big Net)
    add(
        m,
        "retreat_cost_sources_add_up",
        "Your opponent's Active Evolution Pokémon's Retreat Cost is Colorless more.",
        ability(
            Trigger::Passive(Passive::OppActiveRetreatMore(Filter::Evolution, 1)),
            vec![],
        ),
    );
    // Mega Chandelure ex PBL 38
    add(
        m,
        "retreat_cost_sources_add_up",
        "Your opponent's Active Pokémon's Retreat Cost is Colorless more.",
        ability(
            Trigger::Passive(Passive::OppActiveRetreatMore(Filter::Pokemon, 1)),
            vec![],
        ),
    );
    add(
        m,
        "repelling_veil_and_dark_frost",
        "Prevent all effects of attacks used by your opponent's Pokémon done to your Basic Team Rocket's Pokémon. (Existing effects are not removed. Damage is not an effect.)",
        ability(
            Trigger::Passive(Passive::TeamPreventEffects(Filter::AllOf(&[
                Filter::BasicPokemon,
                Filter::NamePrefix(TR),
            ]))),
            vec![],
        ),
    );
    // Dusclops: Cursed Blast
    add(
        m,
        "cursed_blast_places_counters_and_knocks_out_itself",
        "Once during your turn, you may put 5 damage counters on 1 of your opponent's Pokémon. If you use this Ability, this Pokémon is Knocked Out.",
        ability(
            Trigger::Activated {
                once_per_turn: true,
                name_limit: None,
            },
            vec![
                Op::CountersOn {
                    n: 5,
                    per: None,
                    target: Target::OppAny,
                },
                Op::KnockOut(Target::This),
            ],
        ),
    );
    // Dusknoir: Cursed Blast
    add(
        m,
        "cursed_blast_places_counters_and_knocks_out_itself",
        "Once during your turn, you may put 13 damage counters on 1 of your opponent's Pokémon. If you use this Ability, this Pokémon is Knocked Out.",
        ability(
            Trigger::Activated {
                once_per_turn: true,
                name_limit: None,
            },
            vec![
                Op::CountersOn {
                    n: 13,
                    per: None,
                    target: Target::OppAny,
                },
                Op::KnockOut(Target::This),
            ],
        ),
    );
    // Psyduck: Damp
    add(
        m,
        "damp_blocks_self_ko_abilities_on_both_sides",
        "Pokémon in play (both yours and your opponent's) lose any Ability that requires the Pokémon using it to Knock Out itself.",
        ability(Trigger::Passive(Passive::NoSelfKoAbilities), vec![]),
    );
    // Psyduck MEP: Damp (newer wording of the same Ability)
    add(
        m,
        "mep_psyduck_damp_blocks_self_ko_abilities_on_both_sides",
        "Pokémon in play (both yours and your opponent's) lose all Abilities that require those Pokémon to be Knocked Out.",
        ability(Trigger::Passive(Passive::NoSelfKoAbilities), vec![]),
    );
    // Slowpoke: Dopey Face
    add(
        m,
        "dopey_face_keeps_slowpoke_from_being_confused",
        "This Pokémon can't be Confused.",
        ability(
            Trigger::Passive(Passive::ImmuneTo(Special::Confused)),
            vec![],
        ),
    );
    // Patrat: Watchful Eye
    add(
        m,
        "patrat_stops_counter_moves",
        "Damage counters on each Pokémon (both yours and your opponent's) can't be moved to other Pokémon.",
        ability(Trigger::Passive(Passive::CountersCantMove), vec![]),
    );

    // Blaziken ex: Seething Spirit
    add(
        m,
        "blaziken_attaches_from_discard",
        "Once during your turn, you may attach a Basic Energy card from your discard pile to 1 of your Pokémon.",
        ability(
            ACT,
            vec![
                Op::Require(Cond::InZone(Zone::Discard, Filter::BasicEnergy)),
                Op::AttachAny {
                    zone: Zone::Discard,
                    max: 1,
                    min: 1,
                    filter: Filter::BasicEnergy,
                    target: Target::MyAny,
                },
            ],
        ),
    );
    // Toxtricity: Sinister Surge
    add(
        m,
        "toxtricity_attaches_and_places_counters",
        "Once during your turn, you may use this Ability. Search your deck for a Basic Darkness Energy card and attach it to 1 of your Benched Darkness Pokémon. Then, shuffle your deck. If you attached Energy to a Pokémon in this way, place 2 damage counters on that Pokémon.",
        ability(
            ACT,
            vec![
                Op::Require(Cond::HasTarget(Target::MyBenchOfType(Darkness))),
                Op::AttachAny {
                    zone: Zone::Deck,
                    max: 1,
                    min: 0,
                    filter: Filter::BasicEnergyOfType(Darkness),
                    target: Target::MyBenchOfType(Darkness),
                },
                Op::ShuffleDeck,
                Op::CountersOnAttached(2),
            ],
        ),
    );
    // Thwackey: Boom Boom Groove
    add(
        m,
        "thwackey_searches_with_festival_lead_active",
        "Once during your turn, if your Active Pokémon has the Festival Lead Ability, you may search your deck for a card and put it into your hand. Then, shuffle your deck.",
        ability(
            ACT,
            vec![
                Op::Require(Cond::ActiveHasWorkingAbility("Festival Lead")),
                Op::Require(Cond::DeckNotEmpty),
                search(Zone::Deck, Filter::Any, 1, Dest::Hand),
                Op::ShuffleDeck,
            ],
        ),
    );
    // Toucannon: Aerial Draw
    add(
        m,
        "aerial_draw_draws_one",
        "Once during your turn, you may use this Ability. Draw a card.",
        ability(
            ACT,
            vec![Op::Require(Cond::DeckNotEmpty), Op::Draw(Who::Me, 1)],
        ),
    );
    // Lunatone: Lunar Cycle
    add(
        m,
        "lunar_cycle_needs_solrock",
        "Once during your turn, if you have Solrock in play, you may discard a Basic Fighting Energy card from your hand in order to use this Ability. Draw 3 cards. You can't use more than 1 Lunar Cycle Ability each turn.",
        ability(
            Trigger::Activated {
                once_per_turn: true,
                name_limit: Some("Lunar Cycle"),
            },
            vec![
                Op::Require(Cond::InPlay(Filter::NamePrefix("Solrock"))),
                Op::Require(Cond::InZone(
                    Zone::Hand,
                    Filter::BasicEnergyOfType(Fighting),
                )),
                Op::DiscardFromHand {
                    count: 1,
                    filter: Filter::BasicEnergyOfType(Fighting),
                },
                Op::Draw(Who::Me, 3),
            ],
        ),
    );
    // Fan Rotom: Fan Call
    add(
        m,
        "fan_call_only_on_first_turn",
        "Once during your first turn, you may search your deck for up to 3 Colorless Pokémon with 100 HP or less, reveal them, and put them into your hand. Then, shuffle your deck. You can't use more than 1 Fan Call Ability during your turn.",
        ability(
            Trigger::Activated {
                once_per_turn: true,
                name_limit: Some("Fan Call"),
            },
            vec![
                Op::Require(Cond::MyFirstTurn),
                Op::Require(Cond::DeckNotEmpty),
                search(
                    Zone::Deck,
                    Filter::AllOf(&[Filter::PokemonOfType(Colorless), Filter::PokemonMaxHp(100)]),
                    3,
                    Dest::Hand,
                ),
                Op::ShuffleDeck,
            ],
        ),
    );
    // Noctowl: Jewel Seeker
    add(
        m,
        "jewel_seeker_needs_tera",
        "Once during your turn, when you play this Pokémon from your hand to evolve 1 of your Pokémon, if you have any Tera Pokémon in play, you may search your deck for up to 2 Trainer cards, reveal them, and put them into your hand. Then, shuffle your deck.",
        ability(
            Trigger::OnEvolveFromHand { name_limit: None },
            vec![
                Op::Require(Cond::MyTeraInPlay),
                Op::Require(Cond::DeckNotEmpty),
                search(Zone::Deck, Filter::Trainer, 2, Dest::Hand),
                Op::ShuffleDeck,
            ],
        ),
    );
    // Iron Leaves ex: Rapid Vernier
    add(
        m,
        "rapid_vernier_switches_and_moves_energy",
        "When you play this Pokémon from your hand onto your Bench during your turn, you may switch it with your Active Pokémon. If you do, you may move any amount of Energy from your other Pokémon to this Pokémon.",
        ability(
            Trigger::OnBenchFromHand { name_limit: None },
            vec![
                Op::SwitchThisToActive,
                Op::MoveEnergyAnyToThis(Filter::Energy),
            ],
        ),
    );

    // Conkeldurr (the hook is `passive::max_hp`)
    add(
        m,
        "conkeldurr_gets_hp_per_fighting_energy",
        "This Pokémon gets +40 HP for each Fighting Energy attached to it.",
        ability(Trigger::Passive(Passive::HpPerEnergy(Fighting, 40)), vec![]),
    );
    // Okidogi (the hooks are `passive::max_hp` and `passive::attack_bonus`)
    add(
        m,
        "okidogi_gets_hp_and_damage_with_darkness_energy",
        "If this Pokémon has any Darkness Energy attached, it gets +100 HP, and the attacks it uses do 100 more damage to your opponent's Active Pokémon (before applying Weakness and Resistance).",
        ability(
            Trigger::Passive(Passive::HpAndDamageWithEnergy(Darkness, 100, 100)),
            vec![],
        ),
    );
    // Crabominable: Food Prep (the hook is `passive::attack_cost`)
    add(
        m,
        "crabominable_attacks_cost_colorless_less_per_kofu",
        "Attacks used by this Pokémon cost Colorless less for each Kofu card in your discard pile.",
        ability(
            Trigger::Passive(Passive::ColorlessLessPerDiscard("Kofu")),
            vec![],
        ),
    );
    // Bronzong: Protective Bell (the hook is `passive::damage_taken`)
    add(
        m,
        "bronzong_takes_10_less_for_all_of_its_owners_pokemon",
        "All of your Pokémon take 10 less damage from attacks from your opponent's Pokémon (after applying Weakness and Resistance).",
        ability(Trigger::Passive(Passive::TeamTakesLess(10)), vec![]),
    );
    // Eevee: Boosted Evolution (the hooks are `passive::evolve_window` and `passive::may_evolve_now`)
    add(
        m,
        "eevee_evolves_on_the_first_turn_and_the_turn_it_is_played",
        "As long as this Pokémon is in the Active Spot, it can evolve during your first turn or the turn you play it.",
        ability(Trigger::Passive(Passive::EvolveFirstTurnOrPlayed), vec![]),
    );
    // Fezandipiti: Adrena-Pheromone (the hook is `damage::deal_attack_damage`)
    add(
        m,
        "adrena_pheromone_flips_a_coin_to_prevent_damage",
        "If this Pokémon has any Darkness Energy attached and is damaged by an attack, flip a coin. If heads, prevent that damage.",
        ability(
            Trigger::Passive(Passive::HeadsPreventsDamageWithEnergy(Darkness)),
            vec![],
        ),
    );
    // Cynthia's Roserade: Cheer On to Glory (the hook is `passive::attack_bonus`)
    add(
        m,
        "cynthias_roserade_adds_30_for_each_cynthias_attacker",
        "Attacks used by your Cynthia's Pokémon do 30 more damage to your opponent's Active Pokémon (before applying Weakness and Resistance).",
        ability(
            Trigger::Passive(Passive::TeamNamedDealsMore("Cynthia's ", 30)),
            vec![],
        ),
    );
    // Cynthia's Gabite: Champion's Call
    add(
        m,
        "champions_call_finds_a_cynthias_pokemon",
        "Once during your turn, you may search your deck for a Cynthia's Pokémon, reveal it, and put it into your hand. Then, shuffle your deck.",
        ability(
            ACT,
            vec![
                Op::Require(Cond::DeckNotEmpty),
                search(
                    Zone::Deck,
                    Filter::AllOf(&[Filter::Pokemon, Filter::NamePrefix("Cynthia's ")]),
                    1,
                    Dest::Hand,
                ),
                Op::ShuffleDeck,
            ],
        ),
    );
    // Ethan's Quilava: Bonded by the Journey
    add(
        m,
        "bonded_by_the_journey_finds_ethans_adventure",
        "Once during your turn, you may search your deck for an Ethan's Adventure card, reveal it, and put it into your hand. Then, shuffle your deck.",
        ability(
            ACT,
            vec![
                Op::Require(Cond::DeckNotEmpty),
                search(
                    Zone::Deck,
                    Filter::NamePrefix("Ethan's Adventure"),
                    1,
                    Dest::Hand,
                ),
                Op::ShuffleDeck,
            ],
        ),
    );
    // Moltres: Fiery Flapping
    add(
        m,
        "fiery_flapping_needs_articuno_and_zapdos_in_play",
        "Once during your turn, if you have Articuno and Zapdos in play, you may use this Ability. Attach a Basic Fire Energy card from your hand to this Pokémon.",
        ability(
            ACT,
            vec![
                Op::Require(Cond::InPlay(Filter::NamePrefix("Articuno"))),
                Op::Require(Cond::InPlay(Filter::NamePrefix("Zapdos"))),
                Op::Require(Cond::InZone(Zone::Hand, Filter::BasicEnergyOfType(Fire))),
                Op::AttachFromHand {
                    max: 1,
                    min: 1,
                    filter: Filter::BasicEnergyOfType(Fire),
                    target: Target::This,
                },
            ],
        ),
    );
    // Barbaracle: Stone Arms
    add(
        m,
        "stone_arms_attaches_fighting_energy_to_a_fighting_pokemon",
        "Once during your turn, you may use this Ability. Attach a Basic Fighting Energy card from your hand to 1 of your Fighting Pokémon.",
        ability(
            ACT,
            vec![
                Op::Require(Cond::InZone(
                    Zone::Hand,
                    Filter::BasicEnergyOfType(Fighting),
                )),
                Op::AttachFromHand {
                    max: 1,
                    min: 1,
                    filter: Filter::BasicEnergyOfType(Fighting),
                    target: Target::MyAnyOfType(Fighting),
                },
            ],
        ),
    );
    // Brambleghast: Resilient Soul (the hook is `passive::max_hp`)
    add(
        m,
        "resilient_soul_adds_fifty_hp_per_prize_taken",
        "This Pokémon gets +50 HP for each Prize card your opponent has taken.",
        ability(Trigger::Passive(Passive::HpPerOppPrizeTaken(50)), vec![]),
    );
    // Maractus: Exploding Needles (the hook is `knockout::resolve_knockouts`)
    add(
        m,
        "exploding_needles_puts_six_counters_on_the_attacker",
        "If this Pokémon is in the Active Spot and is Knocked Out by damage from an attack from your opponent's Pokémon, put 6 damage counters on the Attacking Pokémon.",
        ability(
            Trigger::OnKnockedOut { active_only: true },
            vec![Op::CountersOn {
                n: 6,
                per: None,
                target: Target::Attacker,
            }],
        ),
    );
    // Seviper: Excited Power (the hook is `passive::attack_bonus`)
    add(
        m,
        "excited_power_needs_a_darkness_mega_ex",
        "If you have any Darkness Mega Evolution Pokémon ex in play, attacks used by this Pokémon do 120 more damage to your opponent's Active Pokémon (before applying Weakness and Resistance).",
        ability(
            Trigger::Passive(Passive::DealsMoreWithInPlay(
                Filter::MegaExOfType(Darkness),
                120,
            )),
            vec![],
        ),
    );
    // Togekiss: Wonder Kiss (the hook is `knockout::resolve_knockouts`)
    add(
        m,
        "wonder_kiss_takes_a_prize_on_heads_once",
        "When your opponent's Active Pokémon is Knocked Out, flip a coin. If heads, take 1 more Prize card. The effect of Wonder Kiss doesn't stack.",
        ability(Trigger::Passive(Passive::ExtraPrizeOnKoCoin), vec![]),
    );
    // Lilligant: Sunny Day (the hook is `passive::attack_bonus`)
    add(
        m,
        "sunny_day_adds_twenty_for_grass_and_fire_pokemon",
        "Attacks used by your Grass Pokémon and Fire Pokémon do 20 more damage to your opponent's Active Pokémon (before applying Weakness and Resistance).",
        ability(
            Trigger::Passive(Passive::TeamDealsMore {
                filter: Filter::AnyOf(&[Filter::PokemonOfType(Grass), Filter::PokemonOfType(Fire)]),
                n: 20,
                stacks: true,
            }),
            vec![],
        ),
    );
    // Iono's Bellibolt ex: Electric Streamer
    add(
        m,
        "electric_streamer_attaches_lightning_to_iono_pokemon_as_often_as_you_like",
        "As often as you like during your turn, you may attach a Basic Lightning Energy card from your hand to 1 of your Iono's Pokémon.",
        ability(
            Trigger::Activated {
                once_per_turn: false,
                name_limit: None,
            },
            vec![
                Op::Require(Cond::InZone(
                    Zone::Hand,
                    Filter::BasicEnergyOfType(Lightning),
                )),
                Op::AttachFromHand {
                    max: 1,
                    min: 1,
                    filter: Filter::BasicEnergyOfType(Lightning),
                    target: Target::MyNamed("Iono's "),
                },
            ],
        ),
    );
    // Iono's Kilowattrel: Flashing Draw
    add(
        m,
        "flashing_draw_discards_lightning_from_itself_and_draws_to_six",
        "You must discard a Basic Lightning Energy from this Pokémon in order to use this Ability. Once during your turn, you may draw cards until you have 6 cards in your hand.",
        ability(
            ACT,
            vec![
                Op::Require(Cond::ThisHasEnergyCard(Filter::BasicEnergyOfType(
                    Lightning,
                ))),
                Op::DiscardEnergyFrom(Target::This, Filter::BasicEnergyOfType(Lightning)),
                Op::DrawUntil {
                    hand: 6,
                    may: false,
                },
            ],
        ),
    );
    // Pecharunt (ASC 143): Final Chain (the hook is `knockout::resolve_knockouts`)
    add(
        m,
        "final_chain_searches_for_any_card_when_knocked_out_by_an_attack",
        "If this Pokémon is Knocked Out by damage from an attack from your opponent's Pokémon, search your deck for a card and put it into your hand. Then, shuffle your deck.",
        ability(
            Trigger::OnKnockedOut { active_only: false },
            vec![
                search(Zone::Deck, Filter::Any, 1, Dest::Hand),
                Op::ShuffleDeck,
            ],
        ),
    );
    // Miraidon: Photon Cord (the hook is `knockout::resolve_knockouts`)
    add(
        m,
        "photon_cord_moves_up_to_two_lightning_to_one_benched_pokemon",
        "If this Pokémon is in the Active Spot and is Knocked Out by damage from an attack from your opponent's Pokémon, move up to 2 Basic Lightning Energy cards from this Pokémon to 1 of your Benched Pokémon.",
        ability(
            Trigger::OnKnockedOutCards(KoCards::Active(None)),
            vec![Op::HeldAttachToOne {
                filter: Filter::BasicEnergyOfType(Lightning),
                max: 2,
                to: Target::MyBench,
            }],
        ),
    );
    // Huntail: Diver's Catch (the hook is `knockout::resolve_knockouts`)
    add(
        m,
        "divers_catch_may_put_basic_water_into_the_hand",
        "When 1 of your Water Pokémon is Knocked Out by damage from an attack from your opponent's Pokémon, you may put all Basic Water Energy attached to that Pokémon into your hand instead of the discard pile.",
        ability(
            Trigger::OnKnockedOutCards(KoCards::MineOfType(Water)),
            vec![Op::MayHeldToHand(Filter::BasicEnergyOfType(Water))],
        ),
    );
    // Team Rocket's Porygon-Z: Reconstitute
    add(
        m,
        "reconstitute_discards_two_cards_then_draws_one",
        "You must discard 2 cards from your hand in order to use this Ability. Once during your turn, you may draw a card.",
        ability(
            ACT,
            vec![
                Op::Require(Cond::OtherCardsInHand(1)),
                Op::DiscardFromHand {
                    count: 2,
                    filter: Filter::Any,
                },
                Op::Draw(Who::Me, 1),
            ],
        ),
    );
    // Hop's Snorlax: Extra Helpings (the hook is `passive::attack_bonus`)
    add(
        m,
        "extra_helpings_adds_thirty_for_hops_pokemon_and_does_not_stack",
        "Attacks used by your Hop's Pokémon do 30 more damage to your opponent's Active Pokémon (before applying Weakness and Resistance). The effect of Extra Helpings doesn't stack.",
        ability(
            Trigger::Passive(Passive::TeamDealsMore {
                filter: Filter::NamePrefix("Hop's "),
                n: 30,
                stacks: false,
            }),
            vec![],
        ),
    );
    // Victini: Victory Cheer (the hook is `passive::attack_bonus`)
    add(
        m,
        "victory_cheer_adds_ten_for_evolved_fire",
        "Attacks used by your Evolution Fire Pokémon do 10 more damage to your opponent's Active Pokémon (before applying Weakness and Resistance).",
        ability(
            Trigger::Passive(Passive::TeamDealsMore {
                filter: Filter::AllOf(&[Filter::Evolution, Filter::PokemonOfType(Fire)]),
                n: 10,
                stacks: true,
            }),
            vec![],
        ),
    );
    // Bloodmoon Ursaluna: Battle-Hardened (not the turn's Energy attachment)
    add(
        m,
        "bloodmoon_ursaluna_attaches_two_fighting_from_hand",
        "When you play this Pokémon from your hand onto your Bench during your turn, you may attach up to 2 Basic Fighting Energy cards from your hand to this Pokémon.",
        ability(
            Trigger::OnBenchFromHand { name_limit: None },
            vec![
                Op::Require(Cond::InZone(
                    Zone::Hand,
                    Filter::BasicEnergyOfType(Fighting),
                )),
                Op::AttachFromHand {
                    max: 2,
                    min: 0,
                    filter: Filter::BasicEnergyOfType(Fighting),
                    target: Target::This,
                },
            ],
        ),
    );
    // Drilbur: Dig Dig Dig
    add(
        m,
        "drilbur_discards_fighting_energy_from_deck",
        "When you play this Pokémon from your hand onto your Bench during your turn, you may search your deck for up to 3 Basic Fighting Energy cards and discard them. Then, shuffle your deck.",
        ability(
            Trigger::OnBenchFromHand { name_limit: None },
            vec![
                Op::Require(Cond::DeckNotEmpty),
                search(
                    Zone::Deck,
                    Filter::BasicEnergyOfType(Fighting),
                    3,
                    Dest::Held,
                ),
                Op::HeldToDiscard,
                Op::ShuffleDeck,
            ],
        ),
    );
    // Eelektrik: Dynamotor
    add(
        m,
        "eelektrik_attaches_lightning_from_discard_to_bench",
        "Once during your turn, you may attach a Basic Lightning Energy card from your discard pile to 1 of your Benched Pokémon.",
        ability(
            ACT,
            vec![
                Op::Require(Cond::MyHasBench),
                Op::Require(Cond::InZone(
                    Zone::Discard,
                    Filter::BasicEnergyOfType(Lightning),
                )),
                Op::AttachAny {
                    zone: Zone::Discard,
                    max: 1,
                    min: 1,
                    filter: Filter::BasicEnergyOfType(Lightning),
                    target: Target::MyBench,
                },
            ],
        ),
    );
    // Cinccino ex: Smooth Coat (the hook is `passive::coin_prevents`)
    add(
        m,
        "cinccino_ex_prevents_damage_on_heads",
        "If any damage is done to this Pokémon by attacks, flip a coin. If heads, prevent that damage.",
        ability(Trigger::Passive(Passive::HeadsPreventsDamage), vec![]),
    );
    // Gengar ex: Gnawing Curse (the hook is `effect::attach_from_hand`)
    add(
        m,
        "gnawing_curse_counters_on_attach_from_hand",
        "Whenever your opponent attaches an Energy card from their hand to 1 of their Pokémon, put 2 damage counters on that Pokémon.",
        ability(
            Trigger::Passive(Passive::CountersOnOppHandAttach(2)),
            vec![],
        ),
    );
    // Gengar ex: Fainting Spell
    add(
        m,
        "fainting_spell_knocks_out_attacker_on_heads",
        "If this Pokémon is Knocket Out by damage from an attack from your opponent's Pokémon, flip a coin. If heads, the Attacking Pokémon is Knocket Out.",
        ability(
            Trigger::OnKnockedOut { active_only: false },
            vec![Op::FlipOrStop, Op::KnockOut(Target::Attacker)],
        ),
    );
    // Mega Golurk ex: Restricted Activation (the hook is `attack::guard`)
    add(
        m,
        "restricted_activation_needs_ten_cards",
        "This Pokémon can't use attacks unless you have 10 or more cards in your hand.",
        ability(Trigger::Passive(Passive::AttackNeedsHand(10)), vec![]),
    );
    // Mega Greninja ex: Mortal Shuriken
    add(
        m,
        "mortal_shuriken_places_six_counters",
        "Once during your turn, if this Pokémon is in the Active Spot, you may discard a Basic Water Energy card from your hand in order to use this Ability. Place 6 damage counters on 1 of your opponent's Pokémon.",
        ability(
            ACT,
            vec![
                Op::Require(Cond::ThisIsActive),
                Op::Require(Cond::InZone(Zone::Hand, Filter::BasicEnergyOfType(Water))),
                Op::DiscardFromHand {
                    count: 1,
                    filter: Filter::BasicEnergyOfType(Water),
                },
                Op::CountersOn {
                    n: 6,
                    per: None,
                    target: Target::OppAny,
                },
            ],
        ),
    );
    // Eevee ex: Rainbow DNA (the hook is `turn::legal_actions`, through `passive::rainbow_dna`)
    add(
        m,
        "rainbow_dna_evolves_into_eevee_ex_lines",
        "This Pokémon can evolve into any Pokémon ex that evolves from Eevee if you play it from your hand onto this Pokémon. (This Pokémon can't evolve during your first turn or the turn you play it.)",
        ability(Trigger::Passive(Passive::EvolveIntoExFrom("Eevee")), vec![]),
    );
    // Jellicent ex: Oceanic Curse (the hook is `passive::hand_locked`)
    add(
        m,
        "oceanic_curse_locks_items_and_tools",
        "As long as this Pokémon is in the Active Spot, your opponent can't play any Item cards or Pokémon Tool cards from their hand.",
        ability(Trigger::Passive(Passive::OppNoItemsOrTools), vec![]),
    );
    // Luxio: Fighting Roar (the hooks are `passive::evolve_window` and `passive::may_evolve_now`)
    add(
        m,
        "fighting_roar_evolves_early_against_ex",
        "If your opponent's Active Pokémon is a Pokémon ex, this Pokémon can evolve during your first turn or the turn you play it.",
        ability(Trigger::Passive(Passive::EvolveEarlyAgainstEx), vec![]),
    );
    // Mamoswine ex: Mammoth Hauler
    add(
        m,
        "mammoth_hauler_searches_a_pokemon",
        "Once during your turn, you may search your deck for a Pokémon, reveal it, and put it into your hand. Then, shuffle your deck.",
        ability(
            ACT,
            vec![
                Op::Require(Cond::DeckNotEmpty),
                search(Zone::Deck, Filter::Pokemon, 1, Dest::Hand),
                Op::ShuffleDeck,
            ],
        ),
    );
    // Oricorio ex: Excited Turbo
    add(
        m,
        "excited_turbo_attaches_fire_to_bench",
        "As often as you like during your turn, if you have any Fire Mega Evolution Pokémon ex in play, you may use this Ability. Attach a Basic Fire Energy card from your hand to 1 of your Benched Fire Pokémon.",
        ability(
            Trigger::Activated {
                once_per_turn: false,
                name_limit: None,
            },
            vec![
                Op::Require(Cond::InPlay(Filter::MegaExOfType(Fire))),
                Op::Require(Cond::InZone(Zone::Hand, Filter::BasicEnergyOfType(Fire))),
                Op::Require(Cond::HasTarget(Target::MyBenchOfType(Fire))),
                Op::AttachFromHand {
                    max: 1,
                    min: 1,
                    filter: Filter::BasicEnergyOfType(Fire),
                    target: Target::MyBenchOfType(Fire),
                },
            ],
        ),
    );
    // Shuckle: Fermented Juice
    add(
        m,
        "fermented_juice_heals_thirty",
        "Once during your turn, if this Pokémon has any Grass Energy attached, you may use this Ability. Heal 30 damage from 1 of your Pokémon.",
        ability(
            ACT,
            vec![
                Op::Require(Cond::ThisHasEnergy(Grass)),
                Op::Require(Cond::HasHealTarget(Target::MyAny, false)),
                Op::HealChosen {
                    amount: 30,
                    target: Target::MyAny,
                    recover: false,
                    energy_to_hand: false,
                },
            ],
        ),
    );
    // Steven's Metagross ex: X-Boot
    add(
        m,
        "x_boot_attaches_psychic_and_metal",
        "Once during your turn, you may search your deck for a Basic Psychic Energy card, a Basic Metal Energy card, or 1 of each and attach them to your Psychic Pokémon and Metal Pokémon in any way you like. Then, shuffle your deck.",
        ability(
            ACT,
            vec![
                Op::Require(Cond::DeckNotEmpty),
                Op::AttachAny {
                    zone: Zone::Deck,
                    max: 1,
                    min: 0,
                    filter: Filter::BasicEnergyOfType(Psychic),
                    target: Target::MyAnyOfEither(Psychic, Metal),
                },
                Op::AttachAny {
                    zone: Zone::Deck,
                    max: 1,
                    min: 0,
                    filter: Filter::BasicEnergyOfType(Metal),
                    target: Target::MyAnyOfEither(Psychic, Metal),
                },
                Op::ShuffleDeck,
            ],
        ),
    );
    // Team Rocket's Crobat ex: Biting Spree
    add(
        m,
        "biting_spree_counters_on_two",
        "When you play this Pokémon from your hand to evolve 1 of your Pokémon during your turn, you may choose 2 of your opponent's Pokémon and put 2 damage counters on each of them.",
        ability(
            Trigger::OnEvolveFromHand { name_limit: None },
            vec![Op::CountersOnChosen {
                n: 2,
                targets: 2,
                target: Target::OppAny,
            }],
        ),
    );
    // Yanmega ex: Buzzing Boost
    add(
        m,
        "buzzing_boost_after_moving_to_active",
        "Once during your turn, when this Pokémon moves from your Bench to the Active Spot, you may search your deck for up to 3 Basic Grass Energy cards and attach them to this Pokémon. Then, shuffle your deck.",
        ability(
            TO_ACTIVE,
            vec![
                Op::Require(Cond::DeckNotEmpty),
                Op::AttachAny {
                    zone: Zone::Deck,
                    max: 3,
                    min: 0,
                    filter: Filter::BasicEnergyOfType(Grass),
                    target: Target::This,
                },
                Op::ShuffleDeck,
            ],
        ),
    );
    // Ludicolo: Excited Heal
    add(
        m,
        "ludicolo_heals_sixty_only_with_a_grass_mega_ex_in_play",
        "Once during your turn, if you have any Grass Mega Evolution Pokémon ex in play, you may use this Ability. Heal 60 damage from 1 of your Pokémon.",
        ability(
            ACT,
            vec![
                Op::Require(Cond::InPlay(Filter::MegaExOfType(Grass))),
                Op::Require(Cond::MyPokemonHasDamage),
                Op::Heal {
                    amount: 60,
                    target: Target::MyAny,
                },
            ],
        ),
    );
    // Silvally: Call a Buddy
    add(
        m,
        "silvally_finds_a_supporter_only_with_an_empty_hand",
        "Once during your turn, if you have no cards in your hand, you may use this Ability. Search your deck for a Supporter card, reveal it, and put it into your hand. Then, shuffle your deck.",
        ability(
            ACT,
            vec![
                Op::Require(Cond::CountAtMost(Count::Hand(Who::Me), 0)),
                Op::Require(Cond::DeckNotEmpty),
                search(Zone::Deck, Filter::Supporter, 1, Dest::Hand),
                Op::ShuffleDeck,
            ],
        ),
    );
    // Heliolisk: Frilled Generator
    add(
        m,
        "heliolisk_attaches_lightning_to_itself_after_canari",
        "Once during your turn, if you played Canari from your hand this turn, you may use this Ability. Search your deck for up to 2 Basic Lightning Energy cards and attach them to this Pokémon. Then, shuffle your deck.",
        ability(
            ACT,
            vec![
                Op::Require(Cond::SupporterPlayed("Canari")),
                Op::Require(Cond::DeckNotEmpty),
                Op::AttachAny {
                    zone: Zone::Deck,
                    max: 2,
                    min: 0,
                    filter: Filter::BasicEnergyOfType(Lightning),
                    target: Target::This,
                },
                Op::ShuffleDeck,
            ],
        ),
    );
    // Crobat (SFA 29): Shadowy Envoy
    add(
        m,
        "crobat_draws_to_eight_after_janines_secret_art",
        "Once during your turn, if you played Janine's Secret Art from your hand this turn, you may draw cards until you have 8 cards in your hand.",
        ability(
            ACT,
            vec![
                Op::Require(Cond::SupporterPlayed("Janine's Secret Art")),
                Op::Require(Cond::CountAtMost(Count::Hand(Who::Me), 7)),
                Op::Require(Cond::DeckNotEmpty),
                Op::DrawUntil {
                    hand: 8,
                    may: false,
                },
            ],
        ),
    );
    // Magneton: Overvolt Discharge
    add(
        m,
        "magneton_attaches_three_basic_energy_to_lightning_pokemon_then_knocks_itself_out",
        "Once during your turn, you may attach up to 3 Basic Energy cards from your discard pile to your Lightning Pokémon in any way you like. If you use this Ability, this Pokémon is Knocked Out.",
        ability(
            ACT,
            vec![
                Op::Require(Cond::InZone(Zone::Discard, Filter::BasicEnergy)),
                Op::AttachAny {
                    zone: Zone::Discard,
                    max: 3,
                    min: 0,
                    filter: Filter::BasicEnergy,
                    target: Target::MyAnyOfType(Lightning),
                },
                Op::KnockOut(Target::This),
            ],
        ),
    );
    // Delphox: Flaring Magic
    add(
        m,
        "delphox_discards_a_fire_energy_and_draws_to_seven",
        "Once during your turn, you may discard a Basic Fire Energy card from your hand in order to use this Ability. Draw cards until you have 7 cards in your hand.",
        ability(
            ACT,
            vec![
                Op::Require(Cond::InZone(Zone::Hand, Filter::BasicEnergyOfType(Fire))),
                Op::DiscardFromHand {
                    count: 1,
                    filter: Filter::BasicEnergyOfType(Fire),
                },
                Op::DrawUntil {
                    hand: 7,
                    may: false,
                },
            ],
        ),
    );
    // Rapidash: Hurried Gait
    add(
        m,
        "rapidash_draws_a_card",
        "Once during your turn, you may draw a card.",
        ability(
            ACT,
            vec![Op::Require(Cond::DeckNotEmpty), Op::Draw(Who::Me, 1)],
        ),
    );
    // Florges: Captivating Invitation
    add(
        m,
        "florges_gusts_and_confuses_the_new_active_on_heads",
        "Once during your turn, you may flip a coin. If heads, switch in 1 of your opponent's Benched Pokémon to the Active Spot, and the new Active Pokémon is now Confused.",
        ability(
            ACT,
            vec![
                Op::Require(Cond::OppHasBench),
                Op::FlipOrStop,
                Op::Gust,
                Op::Inflict(Special::Confused, Target::OppActive),
            ],
        ),
    );
    // Morpeko: Snack Seek
    add(
        m,
        "morpeko_looks_at_the_top_card_and_may_discard_it",
        "Once during your turn, you may look at the top card of your deck. You may discard that card.",
        ability(
            ACT,
            vec![
                Op::Require(Cond::DeckNotEmpty),
                Op::LookTop(1),
                Op::MayFor { bonus: 0, ops: 1 },
                Op::HeldToDiscard,
                Op::HeldToDeckTop,
            ],
        ),
    );
    // Blissey ex: Happy Switch
    add(
        m,
        "blissey_ex_moves_a_basic_energy_to_another_pokemon",
        "Once during your turn, you may move a Basic Energy from 1 of your Pokémon to another of your Pokémon.",
        ability(
            ACT,
            vec![
                Op::Require(Cond::MyHasBench),
                Op::Require(Cond::MyPokemonHasEnergy(Filter::BasicEnergy)),
                Op::MoveEnergy {
                    from: Target::MyAny,
                    to: Target::MyAny,
                    filter: Filter::BasicEnergy,
                },
            ],
        ),
    );
    // Sawsbuck: Changing Seasons
    add(
        m,
        "sawsbuck_finds_a_stadium",
        "Once during your turn, you may search your deck for a Stadium card, reveal it, and put it into your hand. Then, shuffle your deck.",
        ability(
            ACT,
            vec![
                Op::Require(Cond::DeckNotEmpty),
                search(Zone::Deck, Filter::Stadium, 1, Dest::Hand),
                Op::ShuffleDeck,
            ],
        ),
    );
    // Samurott: Torrential Whirlpool
    add(
        m,
        "samurott_switches_both_active_pokemon",
        "Once during your turn, you may switch your Active Pokémon with 1 of your Benched Pokémon. If you do, switch out your opponent's Active Pokémon to the Bench. (Your opponent chooses the new Active Pokémon.)",
        ability(
            ACT,
            vec![
                Op::Require(Cond::MyHasBench),
                Op::SwitchMine(Target::MyBench),
                Op::OppChoosesNewActive,
            ],
        ),
    );
    // Pawmot: Generator's Touch
    add(
        m,
        "pawmot_attaches_lightning_from_the_discard_pile",
        "Once during your turn, you may use this Ability. Attach a Basic Lightning Energy card from your discard pile to 1 of your Pokémon.",
        ability(
            ACT,
            vec![
                Op::Require(Cond::InZone(
                    Zone::Discard,
                    Filter::BasicEnergyOfType(Lightning),
                )),
                Op::AttachAny {
                    zone: Zone::Discard,
                    max: 1,
                    min: 1,
                    filter: Filter::BasicEnergyOfType(Lightning),
                    target: Target::MyAny,
                },
            ],
        ),
    );
    // Jellicent (DLR 28): Deep Sea Draw
    add(
        m,
        "jellicent_draws_then_may_put_a_card_on_the_bottom",
        "Once during your turn, you may use this Ability. Draw a card. If you do, you may put a card from your hand on the bottom of your deck.",
        ability(
            ACT,
            vec![
                Op::Require(Cond::DeckNotEmpty),
                Op::Draw(Who::Me, 1),
                Op::MayFor { bonus: 0, ops: 1 },
                Op::HandToDeckBottomOne,
            ],
        ),
    );
    // Dustox: Boisterous Wind
    add(
        m,
        "boisterous_wind_puts_an_energy_of_their_active_into_their_hand_on_heads",
        "Once during your turn, you may use this Ability. Flip a coin. If heads, put an Energy attached to your opponent's Active Pokémon into their hand.",
        ability(
            ACT,
            vec![
                Op::Require(Cond::CountAtLeast(
                    Count::HasEnergy(Target::OppActive, Filter::Energy),
                    1,
                )),
                Op::FlipOrStop,
                Op::OppEnergyToHand(1),
            ],
        ),
    );
    // Vivillon (30C 8): Guiding Dance
    add(
        m,
        "guiding_dance_flips_then_finds_a_pokemon",
        "Once during your turn, you may use this Ability. Flip a coin. If heads, search your deck for a Pokémon, reveal it, and put it into your hand. Then, shuffle your deck.",
        ability(
            ACT,
            vec![
                Op::Require(Cond::DeckNotEmpty),
                Op::FlipOrStop,
                search(Zone::Deck, Filter::Pokemon, 1, Dest::Hand),
                Op::ShuffleDeck,
            ],
        ),
    );
    // Vivillon (POR 9): Grand Wing
    add(
        m,
        "grand_wing_sends_their_hand_under_their_deck_and_they_draw_four",
        "Once during your turn, you may use this Ability. Your opponent shuffles their hand and puts it on the bottom of their deck. If they put any cards on the bottom of their deck in this way, they draw 4 cards.",
        ability(
            ACT,
            vec![
                Op::Require(Cond::CountAtLeast(Count::Hand(Who::Opp), 1)),
                Op::HandToDeckBottom(Who::Opp),
                Op::Draw(Who::Opp, 4),
            ],
        ),
    );
    // Erika's Vileplume ex: Lovely Fragrance
    add(
        m,
        "lovely_fragrance_heals_thirty_from_each_pokemon",
        "Once during your turn, you may use this Ability. Heal 30 damage from each of your Pokémon.",
        ability(
            ACT,
            vec![
                Op::Require(Cond::MyPokemonHasDamage),
                Op::HealEach {
                    amount: 30,
                    target: Target::MyAny,
                },
            ],
        ),
    );
    // Kommo-o (DLR 75): Beat Scales
    add(
        m,
        "beat_scales_attaches_basic_energy_from_the_top_six_to_dragon_pokemon",
        "Once during your turn, you may use this Ability. Look at the top 6 cards of your deck and attach any number of Basic Energy cards you find there to your Dragon Pokémon in any way you like. Shuffle the other cards back into your deck.",
        ability(
            ACT,
            vec![
                Op::Require(Cond::DeckNotEmpty),
                Op::LookTop(6),
                Op::HeldAttachAny {
                    filter: Filter::BasicEnergy,
                    target: Target::MyAnyOfType(EnergyType::Dragon),
                    max: u8::MAX,
                },
                Op::HeldIntoDeck,
                Op::ShuffleDeck,
            ],
        ),
    );
    // Erika's Tangela: Gathering of Blossoms
    add(
        m,
        "gathering_of_blossoms_finds_an_erikas_pokemon_and_reveals_it",
        "Once during your turn, you may use this Ability. Search your deck for an Erika's Pokémon, reveal it, and put it into your hand. Then, shuffle your deck.",
        ability(
            ACT,
            vec![
                Op::Require(Cond::DeckNotEmpty),
                search(
                    Zone::Deck,
                    Filter::AllOf(&[Filter::Pokemon, Filter::NamePrefix("Erika's ")]),
                    1,
                    Dest::Hand,
                ),
                Op::ShuffleDeck,
            ],
        ),
    );
    // Aromatisse: Scent Collection
    add(
        m,
        "scent_collection_finds_up_to_two_basic_psychic_energy",
        "Once during your turn, you may use this Ability. Search your deck for up to 2 Basic Psychic Energy cards, reveal them, and put them into your hand. Then, shuffle your deck.",
        ability(
            ACT,
            vec![
                Op::Require(Cond::DeckNotEmpty),
                search(
                    Zone::Deck,
                    Filter::BasicEnergyOfType(Psychic),
                    2,
                    Dest::Hand,
                ),
                Op::ShuffleDeck,
            ],
        ),
    );
    // Arboliva: Slippery Oil
    add(
        m,
        "slippery_oil_switches_out_their_active_and_they_choose_the_new_one",
        "Once during your turn, you may use this Ability. Switch out your opponent's Active Pokémon to the Bench. (Your opponent chooses the new Active Pokémon.)",
        ability(
            ACT,
            vec![Op::Require(Cond::OppHasBench), Op::OppChoosesNewActive],
        ),
    );
    // Mega Dragonite ex: Sky Transport
    add(
        m,
        "sky_transport_switches_my_active_with_a_benched_pokemon",
        "Once during your turn, you may use this Ability. Switch your Active Pokémon with 1 of your Benched Pokémon.",
        ability(
            ACT,
            vec![
                Op::Require(Cond::MyHasBench),
                Op::SwitchMine(Target::MyBench),
            ],
        ),
    );
    // Durant ex: Sudden Shearing
    add(
        m,
        "sudden_shearing_discards_the_top_card_of_their_deck",
        "When you play this Pokémon from your hand onto your Bench during your turn, you may discard the top card of your opponent's deck.",
        ability(
            Trigger::OnBenchFromHand { name_limit: None },
            vec![
                Op::Require(Cond::CountAtLeast(
                    Count::InZone(Who::Opp, Zone::Deck, Filter::Any),
                    1,
                )),
                Op::MillOpp(1),
            ],
        ),
    );
    // Indeedee: Obliging Heal (the same shape as Lumiose Galette)
    add(
        m,
        "obliging_heal_heals_the_active_and_removes_a_condition",
        "When you play this Pokémon from your hand onto your Bench during your turn, you may heal 30 damage from your Active Pokémon and have it recover from a Special Condition.",
        ability(
            Trigger::OnBenchFromHand { name_limit: None },
            vec![
                Op::Require(Cond::HasHealTarget(Target::MyActive, true)),
                Op::Heal {
                    amount: 30,
                    target: Target::MyActive,
                },
                Op::RecoverOne,
            ],
        ),
    );
    // Farfetch'd: Impromptu Carrier (a Pokémon just put on the Bench has no Tool yet)
    add(
        m,
        "impromptu_carrier_attaches_a_tool_from_the_deck_to_itself",
        "When you play this Pokémon from your hand onto your Bench during your turn, you may search your deck for a Pokémon Tool card and attach it to this Pokémon. Then, shuffle your deck.",
        ability(
            Trigger::OnBenchFromHand { name_limit: None },
            vec![
                Op::Require(Cond::DeckNotEmpty),
                search(Zone::Deck, Filter::Tool, 1, Dest::Held),
                Op::HeldToolToThis,
                Op::ShuffleDeck,
            ],
        ),
    );
    // Meowstic (SSP 85): Beckoning Tail
    add(
        m,
        "beckoning_tail_discards_a_chill_teaser_toy_to_switch_in_a_benched_pokemon",
        "You must discard a Chill Teaser Toy card from your hand in order to use this Ability. Once during your turn, you may switch in 1 of your opponent's Benched Pokémon to the Active Spot.",
        ability(
            ACT,
            vec![
                Op::Require(Cond::InZone(
                    Zone::Hand,
                    Filter::NamePrefix("Chill Teaser Toy"),
                )),
                Op::Require(Cond::OppHasBench),
                Op::DiscardFromHand {
                    count: 1,
                    filter: Filter::NamePrefix("Chill Teaser Toy"),
                },
                Op::Gust,
            ],
        ),
    );
    // Quaquaval: Up-Tempo (nothing is played from the hand, so "OtherCardsInHand(0)" is "hand
    // not empty"; with 6 cards the cost would leave 5 and nothing would be drawn, so it can't be
    // used)
    add(
        m,
        "up_tempo_puts_a_card_under_the_deck_then_draws_to_five",
        "You must put a card from your hand on the bottom of your deck in order to use this Ability. Once during your turn, you may draw cards until you have 5 cards in your hand.",
        ability(
            ACT,
            vec![
                Op::Require(Cond::OtherCardsInHand(0)),
                Op::Require(Cond::CountAtMost(Count::Hand(Who::Me), 5)),
                Op::HandToDeckBottomOne,
                Op::DrawUntil {
                    hand: 5,
                    may: false,
                },
            ],
        ),
    );
    // Infernape (TWM 33): Pyro Dance (one of each type, like X-Boot but from the hand)
    add(
        m,
        "infernape_attaches_basic_fire_and_fighting_energy_from_the_hand",
        "Once during your turn, you may attach a Basic Fire Energy card, a Basic Fighting Energy card, or 1 of each from your hand to your Pokémon in any way you like.",
        ability(
            ACT,
            vec![
                Op::Require(Cond::InZone(
                    Zone::Hand,
                    Filter::AnyOf(&[
                        Filter::BasicEnergyOfType(Fire),
                        Filter::BasicEnergyOfType(Fighting),
                    ]),
                )),
                Op::ChooseOneOrBoth,
                Op::AttachAny {
                    zone: Zone::Hand,
                    max: 1,
                    min: 1,
                    filter: Filter::BasicEnergyOfType(Fire),
                    target: Target::MyAny,
                },
                Op::AttachAny {
                    zone: Zone::Hand,
                    max: 1,
                    min: 1,
                    filter: Filter::BasicEnergyOfType(Fighting),
                    target: Target::MyAny,
                },
            ],
        ),
    );
    // Magmortar (DLR 21): Buddy Boost
    add(
        m,
        "buddy_boost_attaches_fire_and_lightning_energy_to_electivire_and_magmortar",
        "Once during your turn, you may use this Ability. Attach a Basic Fire Energy card, a Basic Lightning Energy card, or 1 of each from your hand to your Electivire and Magmortar in any way you like.",
        ability(
            ACT,
            vec![
                Op::Require(Cond::InZone(
                    Zone::Hand,
                    Filter::AnyOf(&[
                        Filter::BasicEnergyOfType(Fire),
                        Filter::BasicEnergyOfType(Lightning),
                    ]),
                )),
                Op::ChooseOneOrBoth,
                Op::AttachAny {
                    zone: Zone::Hand,
                    max: 1,
                    min: 1,
                    filter: Filter::BasicEnergyOfType(Fire),
                    target: Target::MyNamedEither("Electivire", "Magmortar"),
                },
                Op::AttachAny {
                    zone: Zone::Hand,
                    max: 1,
                    min: 1,
                    filter: Filter::BasicEnergyOfType(Lightning),
                    target: Target::MyNamedEither("Electivire", "Magmortar"),
                },
            ],
        ),
    );
    // Feraligatr (TEF 41): Torrential Heart
    add(
        m,
        "feraligatr_puts_five_counters_on_itself_for_120_more_damage_this_turn",
        "Once during your turn, you may put 5 damage counters on this Pokémon. If you do, during this turn, attacks used by this Pokémon do 120 more damage to your opponent's Active Pokémon (before applying Weakness and Resistance).",
        ability(
            ACT,
            vec![
                Op::CountersOn {
                    n: 5,
                    per: None,
                    target: Target::This,
                },
                Op::Mark {
                    target: Target::This,
                    kind: MarkerKind::DealsMore(120),
                    when: When::ThisTurn,
                },
            ],
        ),
    );
    // Phantump (CRI 38): Spiteful Evolution (an evolution by an effect, so no "from the hand" Ability)
    add(
        m,
        "phantump_evolves_itself_from_the_hand_and_takes_two_counters",
        "Once during your turn, you may use this Ability. Choose a card in your hand that evolves from this Pokémon and put it onto this Pokémon to evolve it. If you do, place 2 damage counters on the Pokémon you evolved in this way. You can't use this Ability during your first turn.",
        ability(
            ACT,
            vec![
                Op::Require(Cond::NotMyFirstTurn),
                Op::Require(Cond::HandEvolvesThis),
                Op::EvolveThisFromHand,
                Op::CountersOn {
                    n: 2,
                    per: None,
                    target: Target::This,
                },
            ],
        ),
    );
    // Gumshoos (MEG 110): Evidence Gathering
    add(
        m,
        "gumshoos_swaps_a_hand_card_with_the_top_card_of_the_deck",
        "Once during your turn, you may use this Ability. Switch a card from your hand with the top card of your deck.",
        ability(
            ACT,
            vec![
                Op::Require(Cond::OtherCardsInHand(0)),
                Op::Require(Cond::DeckNotEmpty),
                Op::SwitchHandWithTop,
            ],
        ),
    );
    // Mandibuzz (WHT 64): Look for Prey
    add(
        m,
        "mandibuzz_puts_a_basic_with_70_hp_or_less_from_their_hand_onto_their_bench",
        "Once during your turn, you may use this Ability. Your opponent reveals their hand, and you put a Basic Pokémon with 70 HP or less that you find there onto your opponent's Bench.",
        ability(
            ACT,
            vec![
                Op::RevealHand(Who::Opp),
                Op::FromOppHand {
                    max: 1,
                    min: 1,
                    filter: Filter::BasicPokemonMaxHp(70),
                    dest: Dest::OppBench,
                },
            ],
        ),
    );
    // Drednaw (SCR 44): Impervious Shell
    add(
        m,
        "impervious_shell_prevents_attack_damage_of_200_or_more",
        "Prevent all damage done to this Pokémon by attacks from your opponent's Pokémon if that damage is 200 or more.",
        ability(Trigger::Passive(Passive::PreventDamageAtLeast(200)), vec![]),
    );
    // Carracosta (BLK 23): Mighty Shell
    add(
        m,
        "mighty_shell_stops_damage_and_effects_from_pokemon_with_special_energy",
        "Prevent all damage from and effects of attacks done to this Pokémon by your opponent's Pokémon that have any Special Energy attached.",
        ability(
            Trigger::Passive(Passive::PreventAllFrom(Filter::WithSpecialEnergy)),
            vec![],
        ),
    );
    // Milotic ex (SSP 42): Sparkling Scales
    add(
        m,
        "sparkling_scales_stops_damage_and_effects_from_tera_pokemon",
        "Prevent all damage from and effects of attacks from your opponent's Tera Pokémon done to this Pokémon.",
        ability(
            Trigger::Passive(Passive::PreventAllFrom(Filter::HasSubtype("Tera"))),
            vec![],
        ),
    );
    // Mega Clefable ex (POR 31): Luminous Wing
    add(
        m,
        "luminous_wing_stops_effects_of_abilities_only",
        "Prevent all effects of your opponent's Pokémon's Abilities done to this Pokémon.",
        ability(Trigger::Passive(Passive::PreventAbilityEffects), vec![]),
    );
    // Dewgong (PFL 22): Thick Fat
    add(
        m,
        "thick_fat_takes_thirty_less_from_fire_and_water_attackers",
        "This Pokémon takes 30 less damage from attacks from your opponent's Fire or Water Pokémon (after applying Weakness and Resistance).",
        ability(
            Trigger::Passive(Passive::TakesLessFrom(
                Filter::AnyOf(&[Filter::PokemonOfType(Fire), Filter::PokemonOfType(Water)]),
                30,
            )),
            vec![],
        ),
    );
    // Ambipom (TWM 138): Wicked Tail
    add(
        m,
        "ambipom_shuffles_a_random_card_from_their_hand_into_their_deck_per_heads",
        "When you play this Pokémon from your hand to evolve 1 of your Pokémon during your turn, you may flip 2 coins. For each heads, choose a random card from your opponent's hand. Your opponent reveals those cards and shuffles them into their deck.",
        ability(
            Trigger::OnEvolveFromHand { name_limit: None },
            vec![Op::FlipCoinsTimes(2), Op::RandomToDeckTimes],
        ),
    );
    // Lillie's Ribombee (JTG 67): Inviting Wink
    add(
        m,
        "ribombee_puts_any_number_of_their_hand_basics_onto_their_bench",
        "When you play this Pokémon from your hand to evolve 1 of your Pokémon during your turn, you may have your opponent reveal their hand and you put any number of Basic Pokémon you find there onto their Bench.",
        ability(
            Trigger::OnEvolveFromHand { name_limit: None },
            vec![
                Op::RevealHand(Who::Opp),
                Op::FromOppHand {
                    max: u8::MAX,
                    min: 0,
                    filter: Filter::BasicPokemon,
                    dest: Dest::OppBench,
                },
            ],
        ),
    );
    // Dachsbun ex (SCR 67): Time to Chow Down
    add(
        m,
        "dachsbun_ex_heals_every_evolution_pokemon_and_discards_their_energy",
        "When you play this Pokémon from your hand to evolve 1 of your Pokémon during your turn, you may heal all damage from each of your Evolution Pokémon. If you healed any damage in this way, discard all Energy from those Pokémon.",
        ability(
            Trigger::OnEvolveFromHand { name_limit: None },
            vec![
                Op::Require(Cond::HasHealTarget(Target::MyEvolution, false)),
                Op::HealAllDiscardEnergy {
                    target: Target::MyEvolution,
                },
            ],
        ),
    );
    // Whimsicott (TEF 15): Wafting Heal
    add(
        m,
        "whimsicott_heals_the_active_grass_pokemon_and_discards_its_energy",
        "When you play this Pokémon from your hand to evolve 1 of your Pokémon during your turn, you may heal all damage from your Active Grass Pokémon. If you healed any damage in this way, discard all Energy from that Pokémon.",
        ability(
            Trigger::OnEvolveFromHand { name_limit: None },
            vec![
                Op::Require(Cond::ActiveOfType(Grass)),
                Op::Require(Cond::HasHealTarget(Target::MyActive, false)),
                Op::HealAllDiscardEnergy {
                    target: Target::MyActive,
                },
            ],
        ),
    );
    // Ledian (SCR 3): Glittering Star Pattern
    add(
        m,
        "ledian_switches_in_a_benched_pokemon_with_90_hp_or_less_remaining",
        "When you play this Pokémon from your hand to evolve 1 of your Pokémon during your turn, you may switch in 1 of your opponent's Benched Pokémon that has 90 HP or less remaining to the Active Spot.",
        ability(
            Trigger::OnEvolveFromHand { name_limit: None },
            vec![
                Op::Require(Cond::HasTarget(Target::OppBenchHpAtMost(90))),
                Op::GustHpAtMost(90),
            ],
        ),
    );
    // Goodra (CRI 68): Slimy Sliding
    add(
        m,
        "slimy_sliding_makes_their_retreat_fail_on_tails_and_keeps_the_energy",
        "When your opponent's Active Pokémon retreats, your opponent flips a coin. If tails, Energy for its Retreat Cost is not discarded, and they don't switch Pokémon. The effect of Slimy Sliding doesn't stack.",
        ability(Trigger::Passive(Passive::OppRetreatCoin), vec![]),
    );
    // Team Rocket's Ampharos (DRI 74): Darkest Impulse
    add(
        m,
        "darkest_impulse_puts_four_counters_on_the_pokemon_they_evolve_from_hand",
        "Whenever your opponent plays a Pokémon from their hand to evolve 1 of their Pokémon, put 4 damage counters on that Pokémon. The effect of Darkest Impulse doesn't stack.",
        ability(Trigger::Passive(Passive::OppEvolveCounters(4)), vec![]),
    );
    // Antique Sail Fossil (POR 69): Protective Sail
    add(
        m,
        "protective_sail_stops_the_effects_of_their_supporters_only",
        "Whenever your opponent plays a Supporter card from their hand, prevent all effects of that card done to this Pokémon.",
        ability(
            Trigger::Passive(Passive::PreventTrainerEffects { items: false }),
            vec![],
        ),
    );
    // Cetitan ex (DRI 65) and Fraxure (SFA 45): the same text
    add(
        m,
        "snow_camouflage_stops_the_effects_of_their_items_and_supporters",
        "Whenever your opponent plays an Item or Supporter card from their hand, prevent all effects of that card done to this Pokémon.",
        ability(
            Trigger::Passive(Passive::PreventTrainerEffects { items: true }),
            vec![],
        ),
    );
    // Clawitzer: Fall Back to Reload
    add(
        m,
        "fall_back_to_reload_attaches_water_after_moving_to_the_bench",
        "Once during your turn, when this Pokémon moves from the Active Spot to your Bench, you may use this Ability. Attach up to 2 Basic Water Energy cards from your hand to this Pokémon.",
        ability(
            Trigger::OnMove {
                to_active: false,
                named: None,
            },
            vec![
                Op::Require(Cond::InZone(Zone::Hand, Filter::BasicEnergyOfType(Water))),
                Op::AttachFromHand {
                    max: 2,
                    min: 0,
                    filter: Filter::BasicEnergyOfType(Water),
                    target: Target::This,
                },
            ],
        ),
    );
    // Cobalion ex: Metal Road (offered with this Pokémon Active: the other Pokémon are the Bench)
    add(
        m,
        "metal_road_moves_metal_energy_after_moving_to_active",
        "Once during your turn, when this Pokémon moves from your Bench to the Active Spot, you may use this Ability. Move any amount of Metal Energy from your other Pokémon to this Pokémon.",
        ability(
            TO_ACTIVE,
            vec![
                Op::Require(Cond::CountAtLeast(
                    Count::HasEnergy(Target::MyBench, Filter::EnergyOfType(Metal)),
                    1,
                )),
                Op::MoveEnergyAnyToThis(Filter::EnergyOfType(Metal)),
            ],
        ),
    );
    // Latios (MEG 101): Lustrous Assist (offered to Latios, wherever it is)
    add(
        m,
        "lustrous_assist_moves_bench_energy_when_mega_latias_ex_moves_in",
        "Once during your turn, when your Mega Latias ex moves from your Bench to the Active Spot, you may use this Ability. Move any amount of Energy from your Benched Pokémon to your Active Pokémon.",
        ability(
            Trigger::OnMove {
                to_active: true,
                named: Some("Mega Latias ex"),
            },
            vec![
                Op::Require(Cond::CountAtLeast(
                    Count::HasEnergy(Target::MyBench, Filter::Energy),
                    1,
                )),
                Op::MoveEnergyToActive(u8::MAX),
            ],
        ),
    );
    // Team Rocket's Dugtrio: Holes (the hook is `turn::after_swap`)
    add(
        m,
        "holes_puts_two_counters_on_the_benched_active",
        "Whenever your opponent's Active Pokémon moves to the Bench during their turn, place 2 damage counters on that Pokémon.",
        ability(Trigger::Passive(Passive::OppBenchedCounters(2)), vec![]),
    );
    // Magcargo: Lava Zone (the hook is `turn::after_swap`)
    add(
        m,
        "lava_zone_burns_the_new_active",
        "Whenever your opponent's Active Pokémon moves to the Bench during their turn, their new Active Pokémon is now Burned.",
        ability(Trigger::Passive(Passive::OppNewActiveBurned), vec![]),
    );
    // Emboar: Inferno Fandango
    add(
        m,
        "emboar_attaches_fire_energy_from_hand_as_often_as_you_like",
        "As often as you like during your turn, you may attach a Basic Fire Energy card from your hand to 1 of your Pokémon.",
        ability(
            Trigger::Activated {
                once_per_turn: false,
                name_limit: None,
            },
            vec![
                Op::Require(Cond::InZone(Zone::Hand, Filter::BasicEnergyOfType(Fire))),
                Op::AttachFromHand {
                    max: 1,
                    min: 1,
                    filter: Filter::BasicEnergyOfType(Fire),
                    target: Target::MyAny,
                },
            ],
        ),
    );
    // Team Rocket's Orbeetle: Rocket Brain
    add(
        m,
        "orbeetle_moves_a_counter_between_rockets_as_often_as_you_like",
        "As often as you like during your turn, you may move 1 damage counter from 1 of your Team Rocket's Pokémon to another of your Pokémon.",
        ability(
            Trigger::Activated {
                once_per_turn: false,
                name_limit: None,
            },
            vec![
                Op::Require(Cond::MyHasBench),
                Op::Require(Cond::CountAtLeast(Count::DamagedNamed(TR), 1)),
                Op::MoveCounters {
                    max: 1,
                    from: Target::MyNamed(TR),
                    to: Target::MyAny,
                    repeat: false,
                },
            ],
        ),
    );
    // Dewgong: Wash Out
    add(
        m,
        "dewgong_moves_water_energy_from_bench_to_active",
        "As often as you like during your turn, you may use this Ability. Move a Water Energy from 1 of your Benched Pokémon to your Active Pokémon.",
        ability(
            Trigger::Activated {
                once_per_turn: false,
                name_limit: None,
            },
            vec![
                Op::Require(Cond::CountAtLeast(
                    Count::HasEnergy(Target::MyBench, Filter::EnergyOfType(Water)),
                    1,
                )),
                Op::MoveEnergy {
                    from: Target::MyBench,
                    to: Target::MyActive,
                    filter: Filter::EnergyOfType(Water),
                },
            ],
        ),
    );
    // Azumarill ex: Bubble Gathering
    add(
        m,
        "azumarill_moves_energy_to_itself_as_often_as_you_like",
        "As often as you like during your turn, you may use this Ability. Move an Energy from 1 of your other Pokémon to this Pokémon.",
        ability(
            Trigger::Activated {
                once_per_turn: false,
                name_limit: None,
            },
            vec![
                Op::Require(Cond::OtherPokemonHasEnergy(Filter::Energy)),
                Op::MoveEnergy {
                    from: Target::MyAny,
                    to: Target::This,
                    filter: Filter::Energy,
                },
            ],
        ),
    );
    // Dragonair: Evolutionary Guidance
    add(
        m,
        "dragonair_finds_an_evolution_while_it_has_energy",
        "Once during your turn, if this Pokémon has any Energy attached, you may use this Ability. Search your deck for an Evolution Pokémon, reveal it, and put it into your hand. Then, shuffle your deck.",
        ability(
            ACT,
            vec![
                Op::Require(Cond::ThisHasEnergyCard(Filter::Energy)),
                Op::Require(Cond::DeckNotEmpty),
                search(Zone::Deck, Filter::Evolution, 1, Dest::Hand),
                Op::ShuffleDeck,
            ],
        ),
    );
    // Gothitelle: Distorted Future
    add(
        m,
        "gothitelle_reshuffles_the_opponents_hand_and_draws_three",
        "Once during your turn, if this Pokémon is in the Active Spot, you may have your opponent shuffle their hand into their deck and draw 3 cards.",
        ability(
            ACT,
            vec![
                Op::Require(Cond::ThisIsActive),
                Op::ShuffleHandIntoDeck(Who::Opp),
                Op::Draw(Who::Opp, 3),
            ],
        ),
    );
    // Alomomola: Gentle Fin
    add(
        m,
        "alomomola_benches_a_small_basic_from_the_discard_pile",
        "Once during your turn, if this Pokémon is in the Active Spot, you may put a Basic Pokémon with 70 HP or less from your discard pile onto your Bench.",
        ability(
            ACT,
            vec![
                Op::Require(Cond::ThisIsActive),
                Op::Require(Cond::MyBenchSpace),
                Op::Require(Cond::InZone(Zone::Discard, Filter::BasicPokemonMaxHp(70))),
                Op::Search {
                    zone: Zone::Discard,
                    filter: Filter::BasicPokemonMaxHp(70),
                    max: 1,
                    dest: Dest::Bench,
                    distinct_types: false,
                    up_to: false,
                },
            ],
        ),
    );
    // Frosmoth: Alluring Wings
    add(
        m,
        "frosmoth_draws_for_both_players_from_the_active_spot",
        "Once during your turn, if this Pokémon is in the Active Spot, you may use this Ability. Each player draws a card.",
        ability(
            ACT,
            vec![Op::Require(Cond::ThisIsActive), Op::Draw(Who::Both, 1)],
        ),
    );
    // Rampardos ex: Destructive Headbutting
    add(
        m,
        "rampardos_discards_an_opponents_energy_on_heads",
        "Once during your turn, if this Pokémon is in the Active Spot, you may use this Ability. Flip a coin. If heads, discard an Energy from your opponent's Active Pokémon.",
        ability(
            ACT,
            vec![
                Op::Require(Cond::ThisIsActive),
                Op::Require(Cond::CountAtLeast(
                    Count::Energy(Target::OppActive, Filter::Energy),
                    1,
                )),
                Op::FlipOrStop,
                Op::DiscardEnergyFrom(Target::OppActive, Filter::Energy),
            ],
        ),
    );
    // Wishiwashi ex: Oceanic Gain
    add(
        m,
        "wishiwashi_heals_itself_from_the_active_spot",
        "Once during your turn, if this Pokémon is in the Active Spot, you may use this Ability. Heal 50 damage from this Pokémon.",
        ability(
            ACT,
            vec![
                Op::Require(Cond::ThisIsActive),
                Op::Require(Cond::CountAtLeast(Count::DamageCounters(Target::This), 1)),
                Op::Heal {
                    amount: 50,
                    target: Target::This,
                },
            ],
        ),
    );
    // Delibird: Energizing Present
    add(
        m,
        "delibird_finds_an_energy_in_the_top_six",
        "Once during your turn, if this Pokémon is in the Active Spot, you may use this Ability. Look at the top 6 cards of your deck, reveal an Energy card you find there, and put it into your hand. Shuffle the other cards and put them on the bottom of your deck.",
        ability(
            ACT,
            vec![
                Op::Require(Cond::ThisIsActive),
                Op::Require(Cond::DeckNotEmpty),
                Op::LookTop(6),
                Op::HeldSearch {
                    filter: Filter::Energy,
                    max: 1,
                    dest: Dest::Hand,
                },
                Op::HeldToDeckBottom,
            ],
        ),
    );
    // Crobat: Nighttime Maneuvers
    add(
        m,
        "crobat_puts_a_searched_card_on_top_of_the_deck",
        "Once during your turn, if this Pokémon is in the Active Spot, you may use this Ability. Search your deck for a card. Shuffle your deck, then put that card on top of it.",
        ability(
            ACT,
            vec![
                Op::Require(Cond::ThisIsActive),
                Op::Require(Cond::DeckNotEmpty),
                search(Zone::Deck, Filter::Any, 1, Dest::Held),
                Op::ShuffleDeck,
                Op::HeldToDeckTop,
            ],
        ),
    );
    // Klinklang: Emergency Rotation
    add(
        m,
        "klinklang_benches_itself_against_a_stage_two",
        "Once during your turn, if this Pokémon is in your hand and your opponent has any Stage 2 Pokémon in play, you may put this Pokémon onto your Bench.",
        ability(
            Trigger::FromHand { name_limit: None },
            vec![Op::Require(Cond::CountAtLeast(
                Count::Pokemon(Target::OppAny, Filter::Stage2),
                1,
            ))],
        ),
    );
    // Meowscarada: Showtime
    add(
        m,
        "meowscarada_switches_itself_in_from_the_bench",
        "Once during your turn, if this Pokémon is on your Bench, you may switch it with your Active Pokémon.",
        ability(
            ACT,
            vec![Op::Require(Cond::ThisOnBench), Op::SwitchThisToActive],
        ),
    );
    // Larry's Komala: Lethargic Charge
    add(
        m,
        "komala_attaches_energy_to_active_larrys_pokemon",
        "Once during your turn, if this Pokémon is on your Bench, you may use this Ability. Attach an Energy card from your hand to your Active Larry's Pokémon.",
        ability(
            ACT,
            vec![
                Op::Require(Cond::ThisOnBench),
                Op::Require(Cond::ActiveIs(Filter::NamePrefix("Larry's "))),
                Op::Require(Cond::HandEnergyFitsActive),
                Op::AttachFromHand {
                    max: 1,
                    min: 1,
                    filter: Filter::Energy,
                    target: Target::MyActive,
                },
            ],
        ),
    );
    // Solgaleo: Sunrise
    add(
        m,
        "solgaleo_attaches_two_metal_energy_from_the_deck_while_benched",
        "Once during your turn, if this Pokémon is on your Bench, you may use this Ability. Search your deck for up to 2 Basic Metal Energy cards and attach them to this Pokémon. Then, shuffle your deck.",
        ability(
            ACT,
            vec![
                Op::Require(Cond::ThisOnBench),
                Op::Require(Cond::DeckNotEmpty),
                Op::AttachAny {
                    zone: Zone::Deck,
                    max: 2,
                    min: 0,
                    filter: Filter::BasicEnergyOfType(Metal),
                    target: Target::This,
                },
                Op::ShuffleDeck,
            ],
        ),
    );
    // Zapdos: Flash-Pop Flapping
    add(
        m,
        "zapdos_needs_moltres_and_articuno_to_attach_lightning",
        "Once during your turn, if you have Moltres and Articuno in play, you may use this Ability. Attach a Basic Lightning Energy card from your hand to this Pokémon.",
        ability(
            ACT,
            vec![
                Op::Require(Cond::InPlay(Filter::NamePrefix("Moltres"))),
                Op::Require(Cond::InPlay(Filter::NamePrefix("Articuno"))),
                Op::Require(Cond::InZone(
                    Zone::Hand,
                    Filter::BasicEnergyOfType(Lightning),
                )),
                Op::AttachFromHand {
                    max: 1,
                    min: 1,
                    filter: Filter::BasicEnergyOfType(Lightning),
                    target: Target::This,
                },
            ],
        ),
    );
    // Articuno: Frosty Flapping
    add(
        m,
        "articuno_needs_moltres_and_zapdos_to_attach_water",
        "Once during your turn, if you have Moltres and Zapdos in play, you may use this Ability. Attach a Basic Water Energy card from your hand to this Pokémon.",
        ability(
            ACT,
            vec![
                Op::Require(Cond::InPlay(Filter::NamePrefix("Moltres"))),
                Op::Require(Cond::InPlay(Filter::NamePrefix("Zapdos"))),
                Op::Require(Cond::InZone(Zone::Hand, Filter::BasicEnergyOfType(Water))),
                Op::AttachFromHand {
                    max: 1,
                    min: 1,
                    filter: Filter::BasicEnergyOfType(Water),
                    target: Target::This,
                },
            ],
        ),
    );
    // Garganacl: Powerful a-Salt (the hook is `passive::attack_bonus`)
    add(
        m,
        "garganacl_adds_thirty_for_fighting_pokemon",
        "Attacks used by your Fighting Pokémon do 30 more damage to your opponent's Active Pokémon (before applying Weakness and Resistance).",
        ability(
            Trigger::Passive(Passive::TeamDealsMore {
                filter: Filter::PokemonOfType(Fighting),
                n: 30,
                stacks: true,
            }),
            vec![],
        ),
    );
    // Serperior ex: Regal Cheer (the hook is `passive::attack_bonus`)
    add(
        m,
        "serperior_adds_twenty_for_every_pokemon",
        "Attacks used by your Pokémon do 20 more damage to your opponent's Active Pokémon (before applying Weakness and Resistance).",
        ability(
            Trigger::Passive(Passive::TeamDealsMore {
                filter: Filter::Pokemon,
                n: 20,
                stacks: true,
            }),
            vec![],
        ),
    );
    // Ludicolo JTG 37: Vibrant Dance (the hook is `passive::max_hp`)
    add(
        m,
        "vibrant_dance_adds_40_hp_to_every_pokemon_once",
        "All of your Pokémon in play get +40 HP. The effect of Vibrant Dance doesn't stack.",
        ability(Trigger::Passive(Passive::TeamHpPlus(40)), vec![]),
    );
    // Antique Root Fossil: Primal Root (the hook is `passive::attack_cost`)
    add(
        m,
        "root_fossil_makes_opponent_basic_attacks_cost_more",
        "As long as this Pokémon is in the Active Spot, attacks used by your opponent's Basic Pokémon cost Colorless more.",
        ability(
            Trigger::Passive(Passive::OppBasicAttacksCostMore(1)),
            vec![],
        ),
    );
    // Magearna: Auto Heal (the hook is `effect::attach_from_hand`)
    add(
        m,
        "auto_heal_heals_90_when_attaching_energy_from_hand",
        "As long as this Pokémon is in the Active Spot, whenever you attach an Energy card from your hand to 1 of your Pokémon, heal 90 damage from that Pokémon.",
        ability(Trigger::Passive(Passive::HealOnHandAttach(90)), vec![]),
    );
    // Rhyperior: Wide Wall (the hook is `passive::trainer_effects_prevented`)
    add(
        m,
        "wide_wall_stops_supporter_effects_on_its_owners_pokemon",
        "As long as this Pokémon is in the Active Spot, whenever your opponent plays a Supporter card from their hand, prevent all effects of that card done to all of your Pokémon.",
        ability(Trigger::Passive(Passive::SupporterEffectsPrevented), vec![]),
    );
    // Mismagius ex: Swirling Prose (the hook is `effect::active_benched`)
    add(
        m,
        "swirling_prose_confuses_a_new_active_after_a_switch_in_their_turn",
        "As long as this Pokémon is in the Active Spot, whenever your opponent's Active Pokémon moves to the Bench during their turn, their new Active Pokémon is now Confused.",
        ability(Trigger::Passive(Passive::ConfuseOppNewActive), vec![]),
    );
    // Tyranitar: Daunting Gaze (the hook is `passive::hand_locked`)
    add(
        m,
        "daunting_gaze_stops_items_from_the_hand",
        "As long as this Pokémon is in the Active Spot, your opponent can't play any Item cards from their hand.",
        ability(
            Trigger::Passive(Passive::OppNoPlay {
                filter: Filter::Item,
                except: None,
            }),
            vec![],
        ),
    );
    // Team Rocket's Arbok: Potent Glare (the hook is `passive::hand_locked`)
    add(
        m,
        "potent_glare_stops_pokemon_with_abilities_except_team_rockets",
        "As long as this Pokémon is in the Active Spot, your opponent can't play any Pokémon that has an Ability from their hand, except for Team Rocket's Pokémon.",
        ability(
            Trigger::Passive(Passive::OppNoPlay {
                filter: Filter::PokemonWithAbility,
                except: Some(TR),
            }),
            vec![],
        ),
    );
    // Copperajah: Massive Body (the hook is `passive::hand_locked`)
    add(
        m,
        "massive_body_stops_stadiums_from_the_hand",
        "As long as this Pokémon is in the Active Spot, your opponent can't play any Stadium cards from their hand.",
        ability(
            Trigger::Passive(Passive::OppNoPlay {
                filter: Filter::Stadium,
                except: None,
            }),
            vec![],
        ),
    );
    // Gastrodon: Sticky Bind (the hook is `passive::abilities_on`)
    add(
        m,
        "sticky_bind_turns_off_benched_stage_2_abilities_of_both_players",
        "As long as this Pokémon is on your Bench, Benched Stage 2 Pokémon (both yours and your opponent's) have no Abilities.",
        ability(Trigger::Passive(Passive::BenchStage2NoAbilities), vec![]),
    );
    // Carbink, Scovillain ex, Iron Treads: Double Type, Dual Core (the hook is `passive::types`)
    add(
        m,
        "carbink_is_fighting_and_psychic_type",
        "As long as this Pokémon is in play, it is Fighting and Psychic type.",
        ability(
            Trigger::Passive(Passive::IsTypes(&[
                EnergyType::Fighting,
                EnergyType::Psychic,
            ])),
            vec![],
        ),
    );
    add(
        m,
        "scovillain_ex_is_grass_and_fire_type_unless_its_ability_is_off",
        "As long as this Pokémon is in play, it is Grass and Fire type.",
        ability(
            Trigger::Passive(Passive::IsTypes(&[EnergyType::Grass, EnergyType::Fire])),
            vec![],
        ),
    );
    add(
        m,
        "iron_treads_is_fighting_and_metal_with_a_future_booster_capsule",
        "As long as this Pokémon has a Future Booster Energy Capsule attached, it is Fighting and Metal type.",
        ability(
            Trigger::Passive(Passive::IsTypesWithTool(
                "Future Booster Energy Capsule",
                &[EnergyType::Fighting, EnergyType::Metal],
            )),
            vec![],
        ),
    );
    // Steven's Carbink: Stone Palace (the hook is `passive::damage_taken`)
    add(
        m,
        "stone_palace_cuts_30_for_stevens_pokemon_once",
        "As long as this Pokémon is on your Bench, all of your Steven's Pokémon take 30 less damage from attacks from your opponent's Pokémon (after applying Weakness and Resistance). The effect of Stone Palace doesn't stack.",
        ability(
            Trigger::Passive(Passive::BenchTeamTakesLessNamed("Steven's ", 30)),
            vec![],
        ),
    );
    // Bastiodon: Ancient Bulwark (the hook is `passive::damage_taken`)
    add(
        m,
        "ancient_bulwark_stops_damage_from_attackers_with_few_energy",
        "As long as this Pokémon is on your Bench, prevent all damage done to each of your Pokémon by attacks from your opponent's Pokémon that have 2 or less Energy attached.",
        ability(
            Trigger::Passive(Passive::BenchPreventsDamageFromFewEnergy(2)),
            vec![],
        ),
    );
    // Incineroar ex: Hustle Play (the hook is `passive::attack_cost`)
    add(
        m,
        "hustle_play_removes_colorless_per_opponent_benched_pokemon",
        "Attacks used by this Pokémon cost Colorless less for each of your opponent's Benched Pokémon.",
        ability(Trigger::Passive(Passive::ColorlessLessPerOppBench), vec![]),
    );
    // Kingambit: Supreme Overlord (the hook is `passive::attack_bonus`)
    add(
        m,
        "kingambit_adds_thirty_per_prize_card_the_opponent_took",
        "Attacks used by this Pokémon do 30 more damage to your opponent's Active Pokémon for each Prize card your opponent has taken (before applying Weakness and Resistance).",
        ability(
            Trigger::Passive(Passive::DealsMorePerOppPrizeTaken(30)),
            vec![],
        ),
    );
    // Carracosta: Primal Knowledge (the hook is `passive::attack_bonus`)
    add(
        m,
        "carracosta_adds_thirty_against_an_evolution_active",
        "Attacks used by your Pokémon do 30 more damage to your opponent's Active Evolution Pokémon (before applying Weakness and Resistance).",
        ability(
            Trigger::Passive(Passive::TeamDealsMoreVs(Filter::Evolution, 30)),
            vec![],
        ),
    );
    // Garbodor: Gloomy Garbage (the hook is `passive::opp_deals_less`)
    add(
        m,
        "garbodor_cuts_twenty_from_an_opposing_active_with_a_tool",
        "Attacks used by your opponent's Active Pokémon that has a Pokémon Tool attached do 20 less damage (before applying Weakness and Resistance).",
        ability(
            Trigger::Passive(Passive::OppActiveWithToolDealsLess(20)),
            vec![],
        ),
    );
    // Walking Wake ex: Azure Seas (the hook is `damage::deal_attack_damage`)
    add(
        m,
        "walking_wake_damage_ignores_effects_on_the_opposing_active",
        "Damage from attacks used by this Pokémon isn't affected by any effects on your opponent's Active Pokémon.",
        ability(Trigger::Passive(Passive::IgnoresDefenderEffects), vec![]),
    );
    // Team Rocket's Tyranitar: Sand Stream (the hook is `checkup::sand_stream`)
    add(
        m,
        "sand_stream_puts_counters_on_the_opponents_basic_pokemon",
        "During Pokémon Checkup, if this Pokémon is in the Active Spot, put 2 damage counters on each of your opponent's Basic Pokémon.",
        ability(
            Trigger::Passive(Passive::CheckupCountersOnOppBasics(2)),
            vec![],
        ),
    );
    // Ferrothorn: Startling Drop (the hook is `deck::execute`, `Op::MillOpp`)
    add(
        m,
        "startling_drop_discards_the_top_eight_cards_of_the_attackers_deck",
        "During your opponent's turn, if this Pokémon is discarded from your deck by an effect of an attack or Ability from your opponent's Pokémon, or by an effect of your opponent's Item or Supporter cards, discard the top 8 cards of your opponent's deck.",
        ability(Trigger::Passive(Passive::MillBack(8)), vec![]),
    );
    // Alolan Exeggutor: Scale Up (the hook is `passive::max_hp`)
    add(
        m,
        "enough_energy_adds_hp_to_alolan_exeggutor_and_tyrantrum",
        "If this Pokémon has 6 or more Grass Energy attached, it gets +250 HP.",
        ability(
            Trigger::Passive(Passive::HpWithEnergy {
                filter: Filter::EnergyOfType(Grass),
                at_least: 6,
                n: 250,
            }),
            vec![],
        ),
    );
    // Tyrantrum: Tyrannically Gutsy (the hook is `passive::max_hp`)
    add(
        m,
        "enough_energy_adds_hp_to_alolan_exeggutor_and_tyrantrum",
        "If this Pokémon has any Special Energy attached, it gets +150 HP.",
        ability(
            Trigger::Passive(Passive::HpWithEnergy {
                filter: Filter::SpecialEnergy,
                at_least: 1,
                n: 150,
            }),
            vec![],
        ),
    );
    // Regirock: Rock Armor (the hook is `passive::damage_taken`)
    add(
        m,
        "regirock_takes_30_less_with_any_energy_after_weakness",
        "If this Pokémon has any Energy attached, it takes 30 less damage from attacks (after applying Weakness and Resistance).",
        ability(Trigger::Passive(Passive::TakesLessWithEnergy(30)), vec![]),
    );
    // Steelix: High Density Armor (the hook is `passive::damage_taken`)
    add(
        m,
        "steelix_takes_60_less_while_at_full_hp",
        "If this Pokémon has full HP, it takes 60 less damage from attacks from your opponent's Pokémon (after applying Weakness and Resistance).",
        ability(Trigger::Passive(Passive::TakesLessAtFullHp(60)), vec![]),
    );
    // Gengar: Infinite Shadow (the hook is `knockout::discard_knocked_out`)
    add(
        m,
        "gengar_goes_to_hand_when_an_attack_knocks_it_out",
        "If this Pokémon is Knocked Out by damage from an attack from your opponent's Pokémon, put it into your hand instead of the discard pile. (Discard all attached cards.)",
        ability(Trigger::Passive(Passive::KoToHand), vec![]),
    );
    // Meloetta ex: Debut Performance (the hook is `attack::blocker`)
    add(
        m,
        "meloetta_attacks_on_the_first_turn_of_the_player_who_goes_first",
        "If you go first, this Pokémon can use attacks during your first turn.",
        ability(Trigger::Passive(Passive::AttacksOnFirstTurn), vec![]),
    );
    // Shelmet: Stimulated Evolution (the hooks are `passive::evolve_window` and `passive::may_evolve_now`)
    add(
        m,
        "shelmet_and_karrablast_evolve_early_while_the_other_is_in_play",
        "If you have Karrablast in play, this Pokémon can evolve during your first turn or the turn you play it.",
        ability(
            Trigger::Passive(Passive::EvolveEarlyWithInPlay("Karrablast")),
            vec![],
        ),
    );
    // Karrablast: Stimulated Evolution (the hooks are `passive::evolve_window` and `passive::may_evolve_now`)
    add(
        m,
        "shelmet_and_karrablast_evolve_early_while_the_other_is_in_play",
        "If you have Shelmet in play, this Pokémon can evolve during your first turn or the turn you play it.",
        ability(
            Trigger::Passive(Passive::EvolveEarlyWithInPlay("Shelmet")),
            vec![],
        ),
    );
    // Team Rocket's Koffing: Smog Signals
    add(
        m,
        "smog_signals_searches_koffing_onto_the_bench_when_damaged_in_the_active_spot",
        "If this Pokémon is in the Active Spot and is damaged by an attack from your opponent's Pokémon (even if this Pokémon is Knocked Out), search your deck for up to 2 Pokémon that have \"Koffing\" in their name and put them onto your Bench. Then, shuffle your deck.",
        ability(
            Trigger::OnDamagedActive,
            vec![
                search(
                    Zone::Deck,
                    Filter::AllOf(&[Filter::Pokemon, Filter::NameContains("Koffing")]),
                    2,
                    Dest::Bench,
                ),
                Op::ShuffleDeck,
            ],
        ),
    );
    // Illumise 30C 4: Supereffective Pheromones (the hook is `passive::weakness_factor`)
    add(
        m,
        "illumise_makes_weakness_times_three_for_both_active_pokemon",
        "If you have Volbeat in play, apply Weakness for both Active Pokémon as x3",
        ability(
            Trigger::Passive(Passive::WeaknessThreeWithInPlay("Volbeat")),
            vec![],
        ),
    );
    // Azumarill SSP 74: Glistening Bubbles (the hook is `passive::ability_cost`)
    add(
        m,
        "azumarill_pays_double_edge_with_one_psychic_while_a_tera_pokemon_is_in_play",
        "If you have any Tera Pokémon in play, this Pokémon can use the Double-Edge attack for Psychic.",
        ability(
            Trigger::Passive(Passive::AttackCostWithTera {
                attack: "Double-Edge",
                cost: Psychic,
            }),
            vec![],
        ),
    );
    // Ampharos CRI 29: Synchro Pulse (the hook is `passive::attack_bonus`)
    add(
        m,
        "ampharos_does_eighty_more_with_the_same_number_of_cards_in_hand",
        "If you have the same number of cards in your hand as your opponent, attacks used by this Pokémon do 80 more damage to your opponent's Active Pokémon (before applying Weakness and Resistance).",
        ability(Trigger::Passive(Passive::DealsMoreIfSameHand(80)), vec![]),
    );
    // Noivern JTG 128: Tuning Echo (the hook is `passive::ability_cost`)
    add(
        m,
        "noivern_ignores_the_cost_of_frightening_howl_with_equal_hands",
        "If you have the same number of cards in your hand as your opponent, ignore all Energy in the cost of Frightening Howl used by this Pokémon.",
        ability(
            Trigger::Passive(Passive::NoCostIfSameHand("Frightening Howl")),
            vec![],
        ),
    );
    // Wishiwashi 30C 22: Counterattack Grouping (the hook is `damage::react`)
    add(
        m,
        "wishiwashi_puts_three_counters_on_the_attacking_pokemon",
        "If your Wishiwashi or Wishiwashi ex is in the Active Spot and is damaged by an attack from your opponent's Pokémon (even if your Pokémon is Knocked Out), place 3 damage counters on the Attacking Pokémon.",
        ability(
            Trigger::Passive(Passive::NamedActiveRetaliate("Wishiwashi", 3)),
            vec![],
        ),
    );
    // Decidueye ex POR 12: Sniper's Eye (the hook is `passive::attack_cost`)
    add(
        m,
        "decidueye_ex_ignores_colorless_energy_while_the_opponent_has_four_cards",
        "If your opponent has exactly 4 cards in their hand, ignore all Colorless Energy in the costs of attacks used by this Pokémon.",
        ability(
            Trigger::Passive(Passive::IgnoreColorlessIfOppHand(4)),
            vec![],
        ),
    );
    // Slaking ex SSP 147: Born to Slack (the hook is `passive::attack_forbidden`)
    add(
        m,
        "slaking_ex_cannot_attack_without_an_opposing_pokemon_ex",
        "If your opponent has no Pokémon ex or Pokémon V in play, this Pokémon can't attack.",
        ability(Trigger::Passive(Passive::CantAttackWithoutOppEx), vec![]),
    );
    // Archeops WHT 51: Ancient Wing
    add(
        m,
        "archeops_devolves_one_evolved_opposing_pokemon_into_their_hand",
        "Once during your turn, if this Pokémon is in the Active Spot, you may devolve 1 of your opponent's evolved Pokémon by putting the highest Stage Evolution card on it into your opponent's hand.",
        ability(
            ACT,
            vec![
                Op::Require(Cond::ThisIsActive),
                Op::Require(Cond::OppHasEvolved),
                Op::DevolveChosenToHand(Target::OppAny),
            ],
        ),
    );
    // Linoone PFL 82: Excited Dash
    add(
        m,
        "linoone_switches_in_while_a_mega_evolution_ex_is_in_play",
        "Once during your turn, if this Pokémon is on your Bench, and if you have any Mega Evolution Pokémon ex in play, you may use this Ability. Switch this Pokémon with your Active Pokémon.",
        ability(
            ACT,
            vec![
                Op::Require(Cond::ThisOnBench),
                Op::Require(Cond::InPlay(Filter::AllOf(&[
                    Filter::HasSubtype("MEGA"),
                    Filter::PokemonEx,
                ]))),
                Op::SwitchThisToActive,
            ],
        ),
    );
    // Misty's Psyduck DRI 45: Flustered Leap
    add(
        m,
        "flustered_leap_discards_the_deck_bottom_and_puts_psyduck_on_top",
        "Once during your turn, if this Pokémon is on your Bench, you may discard the bottom card of your deck. If you do, discard all cards from this Pokémon and put this Pokémon on top of your deck.",
        ability(
            ACT,
            vec![
                Op::Require(Cond::ThisOnBench),
                Op::Require(Cond::DeckNotEmpty),
                Op::DiscardDeckBottom,
                Op::ThisToDeckTop,
            ],
        ),
    );
    // Pidove TEF 133: Emergency Evolution
    add(
        m,
        "pidove_evolves_into_unfezant_from_the_deck_at_30_hp_or_less",
        "Once during your turn, if this Pokémon's remaining HP is 30 or less, you may search your deck for an Unfezant or Unfezant ex and put it onto this Pidove to evolve it. Then, shuffle your deck.",
        ability(
            ACT,
            vec![
                Op::Require(Cond::ThisHpAtMost(30)),
                Op::Require(Cond::DeckNotEmpty),
                Op::EvolveThisSkipFromDeck(Filter::NamePrefix("Unfezant")),
                Op::ShuffleDeck,
            ],
        ),
    );
    // Palafin TWM 60: Zero to Hero (the hooks are `turn::after_swap` and `Dest::SwapThis`)
    add(
        m,
        "zero_to_hero_switches_in_palafin_ex_from_the_deck",
        "Once during your turn, when this Pokémon moves from the Active Spot to the Bench, you may search your deck for a Palafin ex and switch it with this Pokémon. Any attached cards, damage counters, Special Conditions, turns in play, and any other effects remain on the new Pokémon. If you switched a Pokémon in this way, put this card into your deck. Then, shuffle your deck.",
        ability(
            Trigger::OnMove {
                to_active: false,
                named: None,
            },
            vec![
                Op::Require(Cond::DeckNotEmpty),
                search(
                    Zone::Deck,
                    Filter::NamePrefix("Palafin ex"),
                    1,
                    Dest::SwapThis,
                ),
                Op::ShuffleDeck,
            ],
        ),
    );
    // Palafin ex: Hero's Spirit (the hook is `passive::may_enter_play`)
    add(
        m,
        "hero_spirit_puts_palafin_ex_into_play_only_by_zero_to_hero",
        "Put this Pokémon into play only with the effect of Palafin's Zero to Hero Ability.",
        ability(
            Trigger::Passive(Passive::OnlyFromEffect("Zero to Hero")),
            vec![],
        ),
    );
    // Flygon: Sandy Flapping (the hooks are `turn::offer_abilities` and
    // `knockout::knocked_out_reactions`)
    add(
        m,
        "sandy_flapping_mills_two_on_evolving_or_on_a_knock_out_in_the_active_spot",
        "Once during your turn, when you play this Pokémon from your hand to evolve 1 of your Pokémon, you may use this Ability. You may also use this Ability if this Pokémon is in the Active Spot and is Knocked Out by damage from an attack from your opponent's Pokémon. Discard the top 2 cards of your opponent's deck.",
        ability(
            Trigger::OnEvolveOrKnockedOut,
            vec![Op::MayFor { bonus: 0, ops: 1 }, Op::MillOpp(2)],
        ),
    );
    // Milotic: Mentally Calm (the hook is `passive::in_play_to_hand_locked`)
    add(
        m,
        "mentally_calm_keeps_the_opponents_pokemon_out_of_their_hand",
        "Your opponent's Pokémon in play and all attached cards can't be put into your opponent's hand.",
        ability(Trigger::Passive(Passive::OppInPlayNoHand), vec![]),
    );
    // Rotom ex PFL 29: Multi Adapter (the hook is `passive::tool_limit`; the program runs when it
    // goes away, from `effect::discard_extra_tools`)
    add(
        m,
        "multi_adapter_lets_rotom_hold_two_tools",
        "Each of your Pokémon that has \"Rotom\" in its name may have up to 2 Pokémon Tool cards attached. If this Ability goes away, discard Pokémon Tools from those Pokémon until only 1 remains on each.",
        ability(
            Trigger::Passive(Passive::TwoToolsNamed("Rotom")),
            vec![Op::DiscardToolsToLimit],
        ),
    );
}
