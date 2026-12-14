//! Pokémon Tool rules of the effect table. Keys are copied verbatim from data/cards.json.

use super::{
    Cond, Dest, Filter, KoCards, Op, Passive, Table, Target, Trigger, Who, Zone, ability, add,
    passive_rule, search,
};
use crate::cards::EnergyType;
use crate::state::Special;

pub(super) fn add_all(m: &mut Table) {
    // Cynthia's Power Weight (the hook is `passive::max_hp`)
    add(
        m,
        "cynthias_power_weight_adds_hp",
        "The Cynthia's Pokémon this card is attached to gets +70 HP.",
        passive_rule(Passive::NamedExtraHp("Cynthia's ", 70), vec![]),
    );
    // Light Ball (the hook is `passive::attack_bonus`)
    add(
        m,
        "light_ball_boosts_pikachu_ex_against_ex",
        "Attacks used by the Pikachu ex this card is attached to do 50 more damage to your opponent's Active Pokémon ex (before applying Weakness and Resistance).",
        passive_rule(Passive::NamedDealsMoreVsEx("Pikachu ex", 50), vec![]),
    );
    // Sacred Charm (the hook is `passive::damage_taken`)
    add(
        m,
        "sacred_charm_cuts_damage_from_ability_attackers",
        "The Pokémon this card is attached to takes 30 less damage from attacks from your opponent's Pokémon that have an Ability (after applying Weakness and Resistance).",
        passive_rule(Passive::TakesLessFromAbility(30), vec![]),
    );
    // Deluxe Bomb
    add(
        m,
        "deluxe_bomb_puts_twelve_counters_then_goes",
        "If the Pokémon this card is attached to is in the Active Spot and is damaged by an attack from your opponent's Pokémon (even if this Pokémon is Knocked Out), put 12 damage counters on the Attacking Pokémon. If you placed any damage counters in this way, discard this card.",
        ability(
            Trigger::OnDamagedActive,
            vec![Op::CountersOnAttackerThenDiscardTool(12)],
        ),
    );
    // Powerglass (the hook is `effect::end_of_turn_tool`)
    add(
        m,
        "powerglass_attaches_at_the_end_of_turn",
        "At the end of your turn (after your attack), if the Pokémon this card is attached to is in the Active Spot, you may attach a Basic Energy card from your discard pile to it.",
        ability(
            Trigger::EndOfTurnActive,
            vec![
                Op::Require(Cond::InZone(Zone::Discard, Filter::BasicEnergy)),
                Op::MayFor { bonus: 0, ops: 1 },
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
    // Hero's Cape (the hook is `passive::max_hp`)
    add(
        m,
        "heros_cape_adds_hp",
        "The Pokémon this card is attached to gets +100 HP.",
        passive_rule(Passive::ExtraHp(100), vec![]),
    );
    // Air Balloon (the hook is `passive::retreat_cost`)
    add(
        m,
        "air_balloon_lowers_the_retreat_cost_by_two",
        "The Retreat Cost of the Pokémon this card is attached to is ColorlessColorless less.",
        passive_rule(Passive::RetreatLess(2), vec![]),
    );
    // Lucky Helmet
    add(
        m,
        "lucky_helmet_draws_two_when_the_active_is_hit",
        "If the Pokémon this card is attached to is in the Active Spot and is damaged by an attack from your opponent's Pokémon (even if this Pokémon is Knocked Out), draw 2 cards.",
        ability(Trigger::OnDamagedActive, vec![Op::Draw(Who::Me, 2)]),
    );
    // Handheld Fan
    add(
        m,
        "handheld_fan_moves_an_energy_of_the_attacker",
        "If the Pokémon this card is attached to is in the Active Spot and is damaged by an attack from your opponent's Pokémon (even if this Pokémon is Knocked Out), move an Energy from the Attacking Pokémon to 1 of your opponent's Benched Pokémon.",
        ability(
            Trigger::OnDamagedActive,
            vec![Op::MoveEnergy {
                from: Target::Attacker,
                to: Target::OppBench,
                filter: Filter::Energy,
            }],
        ),
    );
    // Punk Helmet
    add(
        m,
        "punk_helmet_hits_back_for_darkness",
        "If the Darkness Pokémon this card is attached to is in the Active Spot and is damaged by an attack from your opponent's Pokémon (even if this Pokémon is Knocked Out), place 4 damage counters on the Attacking Pokémon.",
        ability(
            Trigger::OnDamagedActive,
            vec![
                Op::StopUnless(Cond::ActiveOfType(EnergyType::Darkness)),
                Op::CountersOn {
                    n: 4,
                    per: None,
                    target: Target::Attacker,
                },
            ],
        ),
    );
    // Prize hooks: `knockout::prizes_for` reads these.
    // Lillie's Pearl
    add(
        m,
        "prize_hooks_change_the_prizes_taken",
        "If the Lillie's Pokémon this card is attached to is Knocked Out by damage from an attack from your opponent's Pokémon, that player takes 1 fewer Prize card.",
        passive_rule(Passive::FewerPrizesNamed("Lillie's "), vec![]),
    );
    // Binding Mochi (the hook is `damage::deal_attack_damage`)
    add(
        m,
        "binding_mochi_adds_forty_while_poisoned",
        "Attacks used by the Poisoned Pokémon this card is attached to do 40 more damage to your opponent's Active Pokémon (before applying Weakness and Resistance).",
        passive_rule(Passive::PoisonedDealsMore(40), vec![]),
    );
    // Brave Bangle and Maximum Belt (the hook is `passive::attack_bonus`)
    add(
        m,
        "brave_bangle_and_maximum_belt_hit_ex_actives",
        "If the Pokémon this card is attached to doesn't have a Rule Box, the attacks it uses do 30 more damage to your opponent's Active Pokémon ex (before applying Weakness and Resistance). (Pokémon ex, Pokémon V, etc. have Rule Boxes.)",
        passive_rule(
            Passive::ToolDealsMoreVsEx {
                n: 30,
                no_rule_box: true,
            },
            vec![],
        ),
    );
    add(
        m,
        "brave_bangle_and_maximum_belt_hit_ex_actives",
        "Attacks used by the Pokémon this card is attached to do 50 more damage to your opponent's Active Pokémon ex (before applying Weakness and Resistance).",
        passive_rule(
            Passive::ToolDealsMoreVsEx {
                n: 50,
                no_rule_box: false,
            },
            vec![],
        ),
    );
    // Survival Brace
    add(
        m,
        "full_hp_pokemon_survive_with_ten_hp",
        "If the Pokémon this card is attached to has full HP and would be Knocked Out by damage from an attack from your opponent's Pokémon, it is not Knocked Out, and its remaining HP becomes 10. Then, discard this card.",
        passive_rule(Passive::SurvivesAtFullHp, vec![]),
    );
    // Colbur, Haban, Occa, Babiri, Payapa and Passho Berry
    for (text, t) in [
        (
            "If the Pokémon this card is attached to is damaged by an attack from your opponent's Darkness Pokémon, it takes 60 less damage (after applying Weakness and Resistance), and discard this card.",
            EnergyType::Darkness,
        ),
        (
            "If the Pokémon this card is attached to is damaged by an attack from your opponent's Dragon Pokémon, it takes 60 less damage (after applying Weakness and Resistance), and discard this card.",
            EnergyType::Dragon,
        ),
        (
            "If the Pokémon this card is attached to is damaged by an attack from your opponent's Fire Pokémon, it takes 60 less damage (after applying Weakness and Resistance), and discard this card.",
            EnergyType::Fire,
        ),
        (
            "If the Pokémon this card is attached to is damaged by an attack from your opponent's Metal Pokémon, it takes 60 less damage (after applying Weakness and Resistance), and discard this card.",
            EnergyType::Metal,
        ),
        (
            "If the Pokémon this card is attached to is damaged by an attack from your opponent's Psychic Pokémon, it takes 60 less damage (after applying Weakness and Resistance), and discard this card.",
            EnergyType::Psychic,
        ),
        (
            "If the Pokémon this card is attached to is damaged by an attack from your opponent's Water Pokémon, it takes 60 less damage (after applying Weakness and Resistance), and discard this card.",
            EnergyType::Water,
        ),
    ] {
        add(
            m,
            "berries_take_sixty_less_from_their_type_then_go",
            text,
            passive_rule(Passive::TakesLessFromType(t, 60), vec![]),
        );
    }
    add(
        m,
        "immunity_sources",
        "The Ancient Pokémon this card is attached to gets +60 HP, recovers from all Special Conditions, and can't be affected by any Special Conditions.",
        passive_rule(Passive::SubtypeHpNoConditions("Ancient", 60), vec![]),
    );
    // Rescue Board
    add(
        m,
        "retreat_cost_sources_add_up",
        "The Retreat Cost of the Pokémon this card is attached to is Colorless less. If that Pokémon's remaining HP is 30 or less, it has no Retreat Cost.",
        passive_rule(Passive::RetreatLessFreeAtHp(1, 30), vec![]),
    );
    // Gravity Gemstone
    add(
        m,
        "retreat_cost_sources_add_up",
        "As long as the Pokémon this card is attached to is in the Active Spot, the Retreat Cost of both Active Pokémon is Colorless more.",
        passive_rule(Passive::ActivesRetreatMore(1), vec![]),
    );
    // Team Rocket's Hypnotizer
    add(
        m,
        "team_rockets_hypnotizer_puts_the_attacker_to_sleep",
        "If the Team Rocket's Pokémon this card is attached to is in the Active Spot and is damaged by an attack from your opponent's Pokémon (even if this Team Rocket's Pokémon is Knocked Out), the Attacking Pokémon is now Asleep.",
        ability(
            Trigger::OnDamagedActive,
            vec![
                Op::StopUnless(Cond::ActiveIs(Filter::NamePrefix("Team Rocket's "))),
                Op::Inflict(Special::Asleep, Target::Attacker),
            ],
        ),
    );
    // Counter Gain
    add(
        m,
        "counter_gain_lowers_the_cost_while_behind_in_prizes",
        "If you have more Prize cards remaining than your opponent, attacks used by the Pokémon this card is attached to cost Colorless less.",
        passive_rule(Passive::CostLessIfMorePrizes(1), vec![]),
    );
    // Hop's Choice Band
    add(
        m,
        "hops_choice_band_lowers_the_cost_and_adds_thirty",
        "Attacks used by the Hop's Pokémon this card is attached to cost Colorless less and do 30 more damage to your opponent's Active Pokémon (before applying Weakness and Resistance).",
        passive_rule(Passive::NamedCostLessDealsMore("Hop's ", 1, 30), vec![]),
    );
    // Custom Vest (the hook is `passive::damage_taken`)
    add(
        m,
        "custom_vest_reduces_mega_ex_damage",
        "If the Pokémon this card is attached to isn't a Mega Evolution Pokémon ex, it takes 60 less damage from attacks from your opponent's Mega Evolution Pokémon ex (after applying Weakness and Resistance).",
        passive_rule(Passive::NonMegaTakesLessFromMega(60), vec![]),
    );
    // Sparkling Crystal (the hook is `passive::attack_cost`)
    add(
        m,
        "sparkling_crystal_lowers_tera_attack_cost",
        "When the Tera Pokémon this card is attached to uses an attack, that attack costs 1 Energy less. (The Energy can be of any type.)",
        passive_rule(Passive::TeraCostsOneLess, vec![]),
    );
    // Mega Rayquaza Cap (the hook is `attack::attack_list`; Delta Gift is in attacks.rs)
    add(
        m,
        "mega_rayquaza_cap_grants_delta_gift",
        "The Pokémon this card is attached to can use the attack on this card. (You still need the necessary Energy to use this attack.)",
        passive_rule(Passive::ToolAttack, vec![]),
    );
    // Mega Rayquaza Cap: printed on a Tool, the Mega rule changes nothing; the empty program only
    // makes the Tool count as implemented. The text is the same on every Mega Evolution Pokémon ex
    // (they resolve to it too; nothing reads it, `knockout::prizes_for` reads the card's Prize
    // value). The Cap's `ToolAttack` rule must stay the first match for that card.
    add(
        m,
        "mega_rayquaza_cap_keeps_holder_prizes",
        "Mega Evolution ex Rule: When your Mega Evolution Pokémon ex is Knocked Out, your opponent takes 3 Prize cards.",
        passive_rule(Passive::NoEffect, vec![]),
    );
    // Amulet of Hope (the hook is `knockout::resolve_knockouts`)
    add(
        m,
        "amulet_of_hope_searches_on_knock_out",
        "If the Pokémon this card is attached to is Knocked Out by damage from an attack from your opponent's Pokémon, search your deck for up to 3 cards and put them into your hand. Then, shuffle your deck.",
        ability(
            Trigger::OnKnockedOut { active_only: false },
            vec![
                search(Zone::Deck, Filter::Any, 3, Dest::Hand),
                Op::ShuffleDeck,
            ],
        ),
    );
    // Heavy Baton (the hook is `knockout::resolve_knockouts`)
    add(
        m,
        "heavy_baton_moves_up_to_three_basic_energy_to_the_bench",
        "If the Pokémon this card is attached to has a Retreat Cost of exactly 4, is in the Active Spot, and is Knocked Out by damage from an attack from your opponent's Pokémon, move up to 3 Basic Energy cards from that Pokémon to your Benched Pokémon in any way you like.",
        ability(
            Trigger::OnKnockedOutCards(KoCards::Active(Some(4))),
            vec![Op::HeldAttachAny {
                filter: Filter::BasicEnergy,
                target: Target::MyBench,
                max: 3,
            }],
        ),
    );
    // Core Memory (the hook is `attack::attack_list`; Geobuster is a template)
    add(
        m,
        "core_memory_gives_geobuster_to_mega_zygarde",
        "The Mega Zygarde ex this card is attached to can use the attack on this card. (You still need the necessary Energy to use this attack.)",
        passive_rule(Passive::ToolAttackFor("Mega Zygarde ex"), vec![]),
    );
    // Backtrack Badge (the hook is `effect::offer_reflip`)
    add(
        m,
        "backtrack_badge_reflips_attack_coins",
        "Once during your turn, after you flip any coins for an attack of the Colorless Pokémon this card is attached to, you may ignore all results of those coin flips and begin flipping those coins again.",
        passive_rule(Passive::ReflipAttackCoins, vec![]),
    );
    // Future Booster Energy Capsule (the hooks are `passive::retreat_cost` and `passive::attack_bonus`)
    add(
        m,
        "future_booster_capsule_drops_the_retreat_cost_and_adds_20_damage",
        "The Future Pokémon this card is attached to has no Retreat Cost, and the attacks it uses do 20 more damage to your opponent's Active Pokémon (before applying Weakness and Resistance).",
        passive_rule(Passive::NoRetreatMoreDamage("Future", 20), vec![]),
    );
    // Technical Machine: Fluorite (the hooks are `attack::attack_list` and `turn::close_turn`; the attack is in attacks.rs)
    add(
        m,
        "technical_machine_fluorite_gives_its_attack_and_discards_at_end_of_turn",
        "The Pokémon this card is attached to can use the attack on this card. (You still need the necessary Energy to use this attack.) If this card is attached to 1 of your Pokémon, discard it at the end of your turn.",
        passive_rule(Passive::ToolAttackUntilEndOfTurn, vec![]),
    );
    // Thick Scale (the hook is `passive::damage_taken`)
    add(
        m,
        "thick_scale_takes_50_less_from_grass_fire_water_and_lightning",
        "The Dragon Pokémon this card is attached to takes 50 less damage from attacks from your opponent's Grass, Fire, Water, or Lightning Pokémon (after applying Weakness and Resistance).",
        passive_rule(
            Passive::TypeTakesLessFromTypes(
                EnergyType::Dragon,
                &[
                    EnergyType::Grass,
                    EnergyType::Fire,
                    EnergyType::Water,
                    EnergyType::Lightning,
                ],
                50,
            ),
            vec![],
        ),
    );
    // Adversity Policy
    add(
        m,
        "adversity_policy_draws_three_when_the_active_is_hit_for_weakness",
        "If the Pokémon this card is attached to has Weakness to your opponent's Active Pokémon's type, is in the Active Spot, and is damaged by an attack from your opponent's Pokémon (even if this Pokémon is Knocked Out), draw 3 cards.",
        ability(
            Trigger::OnDamagedActive,
            vec![Op::StopUnless(Cond::HitForWeakness), Op::Draw(Who::Me, 3)],
        ),
    );
    // Tremendous Bomb
    add(
        m,
        "tremendous_bomb_puts_12_counters_on_a_mega_ex_that_hit_for_240",
        "If the Pokémon this card is attached to isn't a Mega Evolution Pokémon ex, is in the Active Spot, and takes 240 or more damage from an attack from your opponent's Mega Evolution Pokémon ex (even if this Pokémon is Knocked Out), place 12 damage counters on the Attacking Pokémon. If you placed any damage counters in this way, discard this card.",
        ability(
            Trigger::OnDamagedActive,
            vec![
                // Latent: `ActiveIs` reads the Active, not the holder (the discard finds the
                // holder). They differ only when a Mega Evolution Pokémon ex's attack switches
                // out the Defending Pokémon after its hit.
                Op::StopUnless(Cond::ActiveIs(Filter::NotSubtype("MEGA"))),
                Op::StopUnless(Cond::HitForAtLeast(240)),
                Op::StopUnless(Cond::AttackerFits(Filter::AllOf(&[
                    Filter::HasSubtype("MEGA"),
                    Filter::PokemonEx,
                ]))),
                Op::CountersOnAttackerThenDiscardTool(12),
            ],
        ),
    );
}
