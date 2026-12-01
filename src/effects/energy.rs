//! Energy card rules of the effect table. Keys are copied verbatim from data/cards.json.

use super::{
    Dest, Filter, Op, Passive, Table, Target, Trigger, Who, Zone, add, search, special_energy,
};
use crate::cards::EnergyType;
use crate::cards::EnergyType::{
    Colorless, Darkness, Fighting, Fire, Lightning, Metal, Psychic, Water,
};

pub(super) fn add_all(m: &mut Table) {
    // Growing Grass Energy (the hook is `passive::max_hp`)
    add(
        m,
        "growing_grass_energy_adds_hp_to_grass_pokemon",
        "As long as this card is attached to a Pokémon, it provides Grass Energy. The Grass Pokémon this card is attached to gets +20 HP.",
        special_energy(
            &[EnergyType::Grass],
            Trigger::Passive(Passive::TypeExtraHp(EnergyType::Grass, 20)),
            vec![],
        ),
    );
    // Telepathic Psychic Energy
    add(
        m,
        "telepathic_energy_benches_up_to_two_psychic_basics",
        "As long as this card is attached to a Pokémon, it provides Psychic Energy. When you attach this card from your hand to a Psychic Pokémon, search your deck for up to 2 Basic Psychic Pokémon and put them onto your Bench. Then, shuffle your deck.",
        special_energy(
            &[EnergyType::Psychic],
            Trigger::OnAttach(Some(EnergyType::Psychic)),
            vec![
                search(
                    Zone::Deck,
                    Filter::BasicPokemonOfType(EnergyType::Psychic),
                    2,
                    Dest::Bench,
                ),
                Op::ShuffleDeck,
            ],
        ),
    );
    // Enriching Energy
    add(
        m,
        "trolley_recycler_sacred_ash_and_enriching_energy",
        "As long as this card is attached to a Pokémon, it provides Colorless Energy. When you attach this card from your hand to a Pokémon, draw 4 cards.",
        special_energy(
            &[EnergyType::Colorless],
            Trigger::OnAttach(None),
            vec![Op::Draw(Who::Me, 4)],
        ),
    );
    // Boomerang Energy: the return lives in `discard_attacker_energy` and `finish`.
    add(
        m,
        "boomerang_energy_returns_after_trifrost",
        "As long as this card is attached to a Pokémon, it provides Colorless Energy. If this card is discarded by an effect of an attack used by the Pokémon this card is attached to, attach this card from your discard pile to that Pokémon after attacking.",
        special_energy(
            &[EnergyType::Colorless],
            Trigger::Passive(Passive::ReturnAfterAttack),
            vec![],
        ),
    );
    // Spiky Energy
    add(
        m,
        "spiky_energy_puts_counters_on_the_attacker",
        "As long as this card is attached to a Pokémon, it provides Colorless Energy. If the Pokémon this card is attached to is in the Active Spot and is damaged by an attack from your opponent's Pokémon (even if this Pokémon is Knocked Out), put 2 damage counters on the Attacking Pokémon.",
        special_energy(
            &[EnergyType::Colorless],
            Trigger::OnDamagedActive,
            vec![Op::CountersOn {
                n: 2,
                per: None,
                target: Target::Attacker,
            }],
        ),
    );
    // Mist Energy
    add(
        m,
        "mist_energy_stops_attack_effects_but_not_damage",
        "As long as this card is attached to a Pokémon, it provides Colorless Energy. Prevent all effects of attacks used by your opponent's Pokémon done to the Pokémon this card is attached to. (Existing effects are not removed. Damage is not an effect.)",
        special_energy(
            &[EnergyType::Colorless],
            Trigger::Passive(Passive::PreventEffects),
            vec![],
        ),
    );
    // Prism Energy (the hook is `energy::card_units`)
    add(
        m,
        "special_energy_shapes_pay_costs",
        "As long as this card is attached to a Pokémon, it provides Colorless Energy. If this card is attached to a Basic Pokémon, this card provides every type of Energy but provides only 1 Energy at a time.",
        special_energy(
            &[Colorless],
            Trigger::Passive(Passive::EveryTypeOn(Filter::BasicPokemon, 1)),
            vec![],
        ),
    );
    // Neo Upper Energy
    add(
        m,
        "special_energy_shapes_pay_costs",
        "As long as this card is attached to a Pokémon, it provides Colorless Energy. If this card is attached to a Stage 2 Pokémon, this card provides every type of Energy but provides only 2 Energy at a time.",
        special_energy(
            &[Colorless],
            Trigger::Passive(Passive::EveryTypeOn(Filter::Stage2, 2)),
            vec![],
        ),
    );
    // Luminous Energy
    add(
        m,
        "special_energy_shapes_pay_costs",
        "As long as this card is attached to a Pokémon, it provides every type of Energy but provides only 1 Energy at a time. If the Pokémon this card is attached to has any other Special Energy attached, this card provides Colorless Energy instead.",
        special_energy(
            &[Colorless],
            Trigger::Passive(Passive::EveryTypeAlone),
            vec![],
        ),
    );
    // Team Rocket's Energy (hooks: `energy::{can_attach, sweep}`, units by `provides`)
    add(
        m,
        "rocket_energy_attaches_only_to_team_rockets_pokemon",
        "This card can only be attached to a Team Rocket's Pokémon. If this card is attached to anything other than a Team Rocket's Pokémon, discard this card. As long as this card is attached to a Pokémon, it provides 2 in any combination of Psychic Energy and Darkness Energy.",
        special_energy(
            &[Psychic, Darkness],
            Trigger::Passive(Passive::OnlyOnNamed("Team Rocket's ")),
            vec![],
        ),
    );
    // Ignition Energy (hooks: `energy::{card_units, end_of_turn}`)
    add(
        m,
        "ignition_energy_triples_on_evolutions_and_leaves_at_end_of_turn",
        "If this card is attached to 1 of your Pokémon, discard it at the end of your turn. As long as this card is attached to a Pokémon, it provides Colorless Energy. If this card is attached to an Evolution Pokémon, it provides ColorlessColorlessColorless Energy instead.",
        special_energy(
            &[Colorless],
            Trigger::Passive(Passive::IgnitionEnergy),
            vec![],
        ),
    );
    // Jet Energy (hook: `turn::apply` AttachEnergy)
    add(
        m,
        "jet_energy_switches_a_benched_pokemon_in",
        "As long as this card is attached to a Pokémon, it provides Colorless Energy. When you attach this card from your hand to 1 of your Benched Pokémon, switch that Pokémon with your Active Pokémon.",
        special_energy(
            &[Colorless],
            Trigger::Passive(Passive::SwitchOnBenchAttach),
            vec![],
        ),
    );
    // Legacy Energy (hooks: `energy::card_units`, `knockout::legacy_pick`)
    add(
        m,
        "legacy_energy_pays_any_type_and_saves_one_prize_once",
        "As long as this card is attached to a Pokémon, it provides every type of Energy but provides only 1 Energy at a time. If the Pokémon this card is attached to is Knocked Out by damage from an attack from your opponent's Pokémon, that player takes 1 fewer Prize card. This effect of your Legacy Energy can't be applied more than once per game.",
        special_energy(
            &[Colorless],
            Trigger::Passive(Passive::LegacyEnergy),
            vec![],
        ),
    );
    // Rocky Fighting Energy (hooks: see `Passive::PreventEffectsForType`)
    add(
        m,
        "typed_special_energy_hooks",
        "As long as this card is attached to a Pokémon, it provides Fighting Energy. Prevent all effects of attacks used by your opponent's Pokémon done to the Fighting Pokémon this card is attached to. (Existing effects are not removed. Damage is not an effect.)",
        special_energy(
            &[Fighting],
            Trigger::Passive(Passive::PreventEffectsForType(Fighting)),
            vec![],
        ),
    );
    // Bubbly Water Energy (hooks: see `Passive::NoConditionsForType`)
    add(
        m,
        "typed_special_energy_hooks",
        "As long as this card is attached to a Pokémon, it provides Water Energy. The Water Pokémon this card is attached to recovers from all Special Conditions and can't be affected by any Special Conditions.",
        special_energy(
            &[Water],
            Trigger::Passive(Passive::NoConditionsForType(Water)),
            vec![],
        ),
    );
    // Nitro Fire Energy (hooks: see `Passive::ToHandAfterAttack`)
    add(
        m,
        "typed_special_energy_hooks",
        "As long as this card is attached to a Pokémon, it provides Fire Energy. If this card is discarded by an effect of an attack used by the Fire Pokémon this card is attached to, put this card into your hand after attack damage and effects.",
        special_energy(
            &[Fire],
            Trigger::Passive(Passive::ToHandAfterAttack(Fire)),
            vec![],
        ),
    );
    // Shadowy Darkness Energy (hooks: see `Passive::BenchNoDamageForType`)
    add(
        m,
        "typed_special_energy_hooks",
        "As long as this card is attached to a Pokémon, it provides Darkness Energy. As long as the Darkness Pokémon this card is attached to is on your Bench, prevent all damage done to it by attacks from your opponent's Pokémon.",
        special_energy(
            &[Darkness],
            Trigger::Passive(Passive::BenchNoDamageForType(Darkness)),
            vec![],
        ),
    );
    // Voltaic Lightning Energy (hooks: see `Passive::DealsMoreForType`)
    add(
        m,
        "typed_special_energy_hooks",
        "As long as this card is attached to a Pokémon, it provides Lightning Energy. Attacks used by the Lightning Pokémon this card is attached to do 20 more damage to your opponent's Active Pokémon (before applying Weakness and Resistance).",
        special_energy(
            &[Lightning],
            Trigger::Passive(Passive::DealsMoreForType(Lightning, 20)),
            vec![],
        ),
    );
    // Magnetic Metal Energy (the hook is `passive::retreat_cost`)
    add(
        m,
        "retreat_cost_sources_add_up",
        "As long as this card is attached to a Pokémon, it provides Metal Energy. The Metal Pokémon this card is attached to has no Retreat Cost.",
        special_energy(
            &[Metal],
            Trigger::Passive(Passive::NoRetreatForType(Metal)),
            vec![],
        ),
    );
}
