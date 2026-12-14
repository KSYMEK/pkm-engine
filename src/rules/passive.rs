//! Passive Abilities: always on. Which card has which passive is precomputed once (`PASSIVES`);
//! the board is read again on every call. Boomerang Energy's passive is handled in
//! `effect.rs` (`discard_attacker_energy`), not here.
//!
//! The one place that decides whether an Ability works is `abilities_on`; the one place that
//! knows a Pokémon's HP is `max_hp`.

use std::borrow::Cow;
use std::ptr;
use std::sync::LazyLock;

use rand_chacha::ChaCha8Rng;

use super::checkup::flip_coin;
use super::effect::fits;
use super::energy;
use super::marker::now;
use super::{MAX_BENCH, MAX_BENCH_SLOTS, PRIZE_COUNT, changes_units};
use crate::cards::{CardId, EnergyType, Stage, all_cards, card};
use crate::effects::{
    Filter, MarkerKind, Op, Passive, Trigger, attack_effect_at, effect, rule_effect,
};
use crate::state::{Absent, InPlay, Slot, Source, Special, State};

/// A Mega Evolution Pokémon ex (Custom Vest).
const MEGA_EX: Filter = Filter::AllOf(&[Filter::HasSubtype("MEGA"), Filter::PokemonEx]);

/// What the passive hooks ask about one card.
struct CardPassives {
    /// Passive triggers of its Abilities.
    passives: Vec<Passive>,
    /// Stage 1 or Stage 2: an Evolution Pokémon (Legendary Pyroduct).
    evolution: bool,
    /// A Pokémon ex that is not Future: Initialization turns its Abilities off.
    ex_not_future: bool,
    /// Has Initialization (`RuleBoxNoAbilities`, Iron Thorns ex).
    suppressor: bool,
    /// An Antique fossil: the HP it has as a Basic Pokémon in play.
    fossil_hp: Option<u16>,
    /// Has Midnight Fluttering (`OppActiveNoAbilities`).
    flutter: bool,
    /// A Stage 2 Pokémon: Sticky Bind turns its Abilities off on the Bench.
    stage2: bool,
}

/// Built once from the card data and the effect table (indexed by `CardId`), so the hooks do no
/// string work. Only these per-card facts are precomputed; every hook still reads the board.
static PASSIVES: LazyLock<Vec<CardPassives>> = LazyLock::new(|| {
    all_cards()
        .iter()
        .map(|c| {
            let passives: Vec<Passive> = c
                .abilities
                .iter()
                .filter_map(|a| match effect(&a.text).map(|e| e.trigger) {
                    Some(Trigger::Passive(p)) => Some(p),
                    _ => None,
                })
                .collect();
            CardPassives {
                evolution: matches!(c.stage(), Some(Stage::Stage1 | Stage::Stage2)),
                ex_not_future: c.has_subtype("ex") && !c.has_subtype("Future"),
                suppressor: passives.contains(&Passive::RuleBoxNoAbilities),
                flutter: passives.contains(&Passive::OppActiveNoAbilities),
                stage2: c.stage() == Some(Stage::Stage2),
                fossil_hp: match rule_effect(c.id).map(|e| e.trigger) {
                    Some(Trigger::Passive(Passive::PlayAsBasic(hp))) => Some(hp),
                    _ => None,
                },
                passives,
            }
        })
        .collect()
});

fn info(mon: &InPlay) -> &'static CardPassives {
    &PASSIVES[mon.top_card() as usize]
}

/// The HP of an Antique fossil as a Basic Pokémon in play; `None` for every other card.
pub(crate) fn fossil_hp(card: CardId) -> Option<u16> {
    PASSIVES[card as usize].fossil_hp
}

/// Passive triggers of the Abilities printed on `card`.
pub(crate) fn card_passives(card: CardId) -> &'static [Passive] {
    &PASSIVES[card as usize].passives
}

/// Is `card` an Antique fossil? `false` at once when neither deck has one (`State::absent`).
pub(crate) fn is_fossil(state: &State, card: CardId) -> bool {
    !state.absent.fossils && fossil_hp(card).is_some()
}

/// What the cards of both decks lack (`Absent`), for `Game::new`.
pub(crate) fn absent(cards: &[CardId]) -> Absent {
    let none = |has: fn(CardId) -> bool| !cards.iter().any(|&c| has(c));
    Absent {
        fossils: none(|c| fossil_hp(c).is_some()),
        ace_lock: none(|c| {
            PASSIVES[c as usize]
                .passives
                .contains(&Passive::OppNoAceSpec)
        }),
        type_hp_energy: none(|c| {
            matches!(
                rule_effect(c).map(|e| e.trigger),
                Some(Trigger::Passive(Passive::TypeExtraHp(..)))
            )
        }),
        unit_changers: none(changes_units),
        retreat_sources: none(has_retreat_source),
        checkup_extras: none(has_checkup_extra),
    }
}

/// The types `mon` prints: an Antique fossil in play is a Colorless Pokémon (its card prints none).
fn printed_types(mon: &InPlay) -> &'static [EnergyType] {
    if fossil_hp(mon.top_card()).is_some() {
        &[EnergyType::Colorless]
    } else {
        &mon.top().types
    }
}

/// The types of `mon`, the one type check: the printed types, or those its Ability gives while
/// the Ability works (`abilities_on`; Carbink, Scovillain ex; Iron Treads with its Tool, Jamming
/// Tower or not). A Pokémon outside `state` has its printed types.
pub(crate) fn types(state: &State, mon: &InPlay) -> &'static [EnergyType] {
    for p in passives(mon) {
        let given = match *p {
            Passive::IsTypes(t) => t,
            // "Has the Tool attached" is the Ability's own condition: Jamming Tower does not lift it.
            Passive::IsTypesWithTool(name, t)
                if mon.tools.iter().any(|&c| card(c).name == name) =>
            {
                t
            }
            _ => continue,
        };
        if let Some((owner, slot)) = locate(state, mon)
            && abilities_on(state, owner, slot)
        {
            return given;
        }
    }
    printed_types(mon)
}

/// `fits` for a Pokémon in play: a type filter reads its types in play (`types`), the rest the card.
/// The one check for "a Pokémon with a Special Energy attached" (`Filter::WithSpecialEnergy`).
pub(crate) fn fits_mon(state: &State, f: Filter, mon: &InPlay) -> bool {
    match f {
        Filter::AnyOf(list) => list.iter().any(|&g| fits_mon(state, g, mon)),
        Filter::AllOf(list) => list.iter().all(|&g| fits_mon(state, g, mon)),
        Filter::PokemonOfType(t) => types(state, mon).contains(&t),
        Filter::BasicPokemonOfType(t) => {
            fits(Filter::BasicPokemon, mon.top_card()) && types(state, mon).contains(&t)
        }
        Filter::EvolutionOfType(t) => {
            fits(Filter::Evolution, mon.top_card()) && types(state, mon).contains(&t)
        }
        Filter::MegaExOfType(t) => fits(MEGA_EX, mon.top_card()) && types(state, mon).contains(&t),
        // Every Pokémon in play is a Pokémon, an Antique fossil too.
        Filter::Pokemon => true,
        Filter::WithSpecialEnergy => mon.energy.iter().any(|&e| fits(Filter::SpecialEnergy, e)),
        _ => fits(f, mon.top_card()),
    }
}

/// Does `mon` count as a Basic Pokémon in play (Rare Candy, "your Basic Pokémon")? A stack of
/// one Basic Pokémon card or one fossil.
pub(crate) fn plays_as_basic(mon: &InPlay) -> bool {
    mon.cards.len() == 1 && (mon.top().is_basic_pokemon() || fossil_hp(mon.top_card()).is_some())
}

/// Passive triggers of the Abilities on the top card of `mon`.
pub(crate) fn passives(mon: &InPlay) -> &'static [Passive] {
    &info(mon).passives
}

/// Where `mon`, a reference into `state`, is: its owner and slot. `None` for a Pokémon outside it.
fn locate(state: &State, mon: &InPlay) -> Option<(usize, Slot)> {
    for (owner, pl) in state.players.iter().enumerate() {
        if pl.active.as_ref().is_some_and(|m| ptr::eq(m, mon)) {
            return Some((owner, Slot::Active));
        }
        if let Some(i) = pl.bench.iter().position(|m| ptr::eq(m, mon)) {
            return Some((owner, Slot::Bench(i as u8)));
        }
    }
    None
}

/// Does `mon` have a working Ability that lets it evolve early: Eevee's (`EvolveFirstTurnOrPlayed`,
/// only in the Active Spot), Luxio's (`EvolveEarlyAgainstEx`, anywhere, while the opponent's
/// Active is a Pokémon ex) or Shelmet's and Karrablast's (`EvolveEarlyWithInPlay`, anywhere, while
/// its owner has a Pokémon with that exact name in play)?
fn evolves_early(state: &State, mon: &InPlay) -> bool {
    let Some((owner, slot)) = locate(state, mon) else {
        return false;
    };
    if !abilities_on(state, owner, slot) {
        return false;
    }
    let vs_ex = state.players[1 - owner]
        .active
        .as_ref()
        .is_some_and(|m| m.top().has_subtype("ex"));
    let pl = &state.players[owner];
    let named = |name: &str| {
        pl.active
            .iter()
            .chain(&pl.bench)
            .any(|m| m.top().name == name)
    };
    (slot == Slot::Active && passives(mon).contains(&Passive::EvolveFirstTurnOrPlayed))
        || (vs_ex && passives(mon).contains(&Passive::EvolveEarlyAgainstEx))
        || passives(mon)
            .iter()
            .any(|p| matches!(p, Passive::EvolveEarlyWithInPlay(name) if named(name)))
}

/// May card `c` from the hand evolve the Pokémon at (`player`, `slot`) through its Ability
/// (Eevee ex's Rainbow DNA): `c` is a Pokémon ex that evolves from the named Pokémon. Only the
/// Evolve action asks it; `turn::evolves_onto` stays the printed name rule of every other path.
pub(crate) fn rainbow_dna(state: &State, player: usize, slot: Slot, c: CardId) -> bool {
    let Some(mon) = state.players[player].slot(slot) else {
        return false;
    };
    abilities_on(state, player, slot)
        && card(c).has_subtype("ex")
        && passives(mon).iter().any(|p| {
            matches!(p, Passive::EvolveIntoExFrom(name)
                if card(c).evolves_from.as_deref() == Some(*name))
        })
}

/// Can `player` not play the card `c` from their hand, by a working Ability of the opponent's
/// Active: Oceanic Curse (an Item, a fossil too, or a Pokémon Tool), or an `OppNoPlay` Ability
/// (Tyranitar: Items, Copperajah: Stadiums, Team Rocket's Arbok: Pokémon with an Ability, except
/// Team Rocket's). The one gate: `turn::can_play_trainer`, `PlayBasic`, `Evolve`, `AttachTool` and
/// Rare Candy ask it.
pub(crate) fn hand_locked(state: &State, player: usize, c: CardId) -> bool {
    let opp = 1 - player;
    let Some(active) = &state.players[opp].active else {
        return false;
    };
    if passives(active).is_empty() || !abilities_on(state, opp, Slot::Active) {
        return false;
    }
    let d = card(c);
    passives(active).iter().any(|&p| match p {
        Passive::OppNoItemsOrTools => d.has_subtype("Item") || d.has_subtype("Pokémon Tool"),
        Passive::OppNoPlay { filter, except } => {
            fits(filter, c) && except.is_none_or(|prefix| !d.name.starts_with(prefix))
        }
        _ => false,
    })
}

/// Magearna's Auto Heal: how much damage an Energy card that `player` attaches from their hand
/// heals from the Pokémon it goes to, from their working Active Pokémon.
pub(crate) fn hand_attach_heal(state: &State, player: usize) -> u16 {
    let Some(active) = &state.players[player].active else {
        return 0;
    };
    if !abilities_on(state, player, Slot::Active) {
        return 0;
    }
    passives(active)
        .iter()
        .map(|p| match p {
            Passive::HealOnHandAttach(n) => *n,
            _ => 0,
        })
        .sum()
}

/// The Active Pokémon (if any) and the Bench slots of `owner`.
fn slots_of(state: &State, owner: usize) -> Vec<Slot> {
    let pl = &state.players[owner];
    let active = pl.active.as_ref().map(|_| Slot::Active);
    let bench = (0..pl.bench.len()).map(|i| Slot::Bench(i as u8));
    active.into_iter().chain(bench).collect()
}

/// The turn limit of evolving: not in a player's first turn (turns 1 and 2), unless `mon` has a
/// working Eevee Ability. The one gate of the Evolve action and of evolving from the deck.
pub(crate) fn evolve_window(state: &State, mon: &InPlay) -> bool {
    state.turn > 2 || evolves_early(state, mon)
}

/// May card `c` evolve `mon` now as far as "put into play this turn" goes: `mon` has a working
/// Ability that evolves it early (`evolves_early`), or `evolve_by_printed_rules`. The first-turn limit is `evolve_window`.
pub(crate) fn may_evolve_now(state: &State, mon: &InPlay, c: CardId) -> bool {
    evolves_early(state, mon) || evolve_by_printed_rules(state, mon, c)
}

/// Like `may_evolve_now` without Eevee: a card that prints its own restriction (Grand Tree) keeps
/// it. `mon` was put into play (or evolved) in an earlier turn, or an `EvolveSameTurn(t)` Stadium
/// is in play with `t` among the types of `mon` and of `c`.
pub(crate) fn evolve_by_printed_rules(state: &State, mon: &InPlay, c: CardId) -> bool {
    if mon.turn_played < state.turn {
        return true;
    }
    match stadium_passive(state) {
        Some(Passive::EvolveSameTurn(t)) => {
            types(state, mon).contains(&t) && card(c).types.contains(&t)
        }
        _ => false,
    }
}

/// The passive of the Stadium in play, if its text is one.
pub(crate) fn stadium_passive(state: &State) -> Option<Passive> {
    match rule_effect(state.stadium?.0)?.trigger {
        Trigger::Passive(p) => Some(p),
        _ => None,
    }
}

/// Do Pokémon Tools have their effects? Not under Jamming Tower (they stay attached). The one
/// gate of every Tool hook: `tool_passives`, `damage::react`, and so the prize, HP, retreat and
/// damage hooks that read a Tool.
pub(crate) fn tools_work(state: &State) -> bool {
    stadium_passive(state) != Some(Passive::ToolsOff)
}

/// The passives of the Tools on `mon`, in the order attached (entry `i` is `mon.tools[i]`'s):
/// `None` for a Tool whose text is not one, for no Tool, and for every Tool when Tools don't
/// work. Every Tool hook reads both, so two Tools add up (two Air Balloons: a Retreat Cost 4 less).
pub(crate) fn tool_passives(state: &State, mon: &InPlay) -> [Option<Passive>; 2] {
    let passive = |i: usize| match rule_effect(*mon.tools.get(i)?)?.trigger {
        Trigger::Passive(p) if tools_work(state) => Some(p),
        _ => None,
    };
    [passive(0), passive(1)]
}

/// How many Pokémon Tools the Pokémon at (`player`, `slot`) may have attached: 2 when its name
/// contains the text of a working `TwoToolsNamed` Ability of a Pokémon of `player` in play (Rotom
/// ex's Multi Adapter, on itself too), else 1. The one place that knows the limit: `AttachTool`,
/// `Op::HeldToolToThis` and `effect::discard_extra_tools` ask it.
pub fn tool_limit(state: &State, player: usize, slot: Slot) -> usize {
    let pl = &state.players[player];
    let Some(mon) = pl.slot(slot) else {
        return 1;
    };
    for at in slots_of(state, player) {
        let holder = pl.slot(at).expect("in play");
        for &p in passives(holder) {
            if let Passive::TwoToolsNamed(name) = p
                && mon.top().name.contains(name)
                && abilities_on(state, player, at)
            {
                return 2;
            }
        }
    }
    1
}

/// Does a Confused Pokémon keep the condition when it evolves or devolves (Dizzying Valley)?
pub(crate) fn keeps_confusion(state: &State) -> bool {
    stadium_passive(state) == Some(Passive::ConfusionStaysOnEvolve)
}

/// Can `player` not play ACE SPEC cards from their hand? A working ACE Nullifier on a Pokémon of
/// the opponent that has a Tool attached (the Tool needs no effect: Jamming Tower does not lift it).
pub(crate) fn ace_spec_locked(state: &State, player: usize) -> bool {
    if state.absent.ace_lock {
        return false;
    }
    let opp = 1 - player;
    let pl = &state.players[opp];
    let active = pl.active.iter().map(|m| (Slot::Active, m));
    let bench = pl.bench.iter().enumerate();
    let bench = bench.map(|(i, m)| (Slot::Bench(i as u8), m));
    active.chain(bench).any(|(slot, m)| {
        !m.tools.is_empty()
            && passives(m).contains(&Passive::OppNoAceSpec)
            && abilities_on(state, opp, slot)
    })
}

/// Can the Pokémon at (`player`, `slot`) not be affected by Special Conditions? Under Festival
/// Grounds a Pokémon with any Energy attached. The one gate: `inflict` asks it, and
/// `recover_immune` clears the Conditions of a Pokémon that became immune.
pub fn condition_immune(state: &State, player: usize, slot: Slot) -> bool {
    let Some(mon) = state.players[player].slot(slot) else {
        return false;
    };
    fossil_hp(mon.top_card()).is_some()
        || tool_blocks_conditions(state, mon)
        || typed_passives(state, mon).any(|p| matches!(p, Passive::NoConditionsForType(_)))
        || (stadium_passive(state) == Some(Passive::EnergizedNoConditions)
            && !mon.energy.is_empty())
}

/// A working Tool that stops the holder's Special Conditions (Ancient Booster Energy Capsule on an
/// Ancient Pokémon).
fn tool_blocks_conditions(state: &State, mon: &InPlay) -> bool {
    tool_passives(state, mon).iter().any(
        |p| matches!(p, Some(Passive::SubtypeHpNoConditions(sub, _)) if mon.top().has_subtype(sub)),
    )
}

/// Can the Pokémon at (`player`, `slot`) not get `s`? `condition_immune`, or an `ImmuneTo(s)`
/// Ability that works. The one gate of `effect::inflict`.
pub(crate) fn immune_to(state: &State, player: usize, slot: Slot, s: Special) -> bool {
    condition_immune(state, player, slot) || has_passive(state, player, slot, Passive::ImmuneTo(s))
}

/// Does card `c` print a Pokémon Checkup extra, as an Ability or as a Stadium rule? The list
/// behind `Absent::checkup_extras`.
fn has_checkup_extra(c: CardId) -> bool {
    let is_extra = |p: Passive| {
        matches!(
            p,
            Passive::OppPoisonedMore(_)
                | Passive::OppBurnedMore(_)
                | Passive::PoisonedNonTypeMore(..)
                | Passive::HealAllIfAsleep
                | Passive::CheckupCountersOnAbilities
                | Passive::CheckupCountersOnOppBasics(_)
        )
    };
    let rule = match rule_effect(c).map(|e| e.trigger) {
        Some(Trigger::Passive(p)) => is_extra(p),
        _ => false,
    };
    rule || card_passives(c).iter().any(|&p| is_extra(p))
}

/// Extra damage (HP) Pokémon Checkup puts on `player`'s Active besides poison and burn, read
/// before the burn coin: Pecharunt (its owner's Active, vs a Poisoned Active), Magmortar (any
/// holder in play, per holder, vs a Burned Active) and Perilous Jungle (a Poisoned Active that is
/// not of the type). 0 at once when neither deck has such a card.
pub(crate) fn checkup_extra(state: &State, player: usize) -> u16 {
    let Some(mon) = &state.players[player].active else {
        return 0;
    };
    if state.absent.checkup_extras || !(mon.poisoned || mon.burned) {
        return 0;
    }
    let mut extra = 0;
    if let Some(Passive::PoisonedNonTypeMore(t, n)) = stadium_passive(state)
        && mon.poisoned
        && !types(state, mon).contains(&t)
    {
        extra += n;
    }
    let opp = 1 - player;
    let pl = &state.players[opp];
    let active = pl.active.iter().map(|m| (Slot::Active, m));
    let bench = pl.bench.iter().enumerate();
    let bench = bench.map(|(i, m)| (Slot::Bench(i as u8), m));
    for (slot, holder) in active.chain(bench) {
        if !abilities_on(state, opp, slot) {
            continue;
        }
        for &p in passives(holder) {
            match p {
                Passive::OppPoisonedMore(n) if mon.poisoned && slot == Slot::Active => extra += n,
                Passive::OppBurnedMore(n) if mon.burned => extra += n,
                _ => {}
            }
        }
    }
    extra
}

/// The end of every step: a Pokémon that became immune (an Energy attached, the Stadium played)
/// recovers from its Special Conditions. No event.
pub(crate) fn recover_immune(state: &mut State) {
    for player in 0..2 {
        let ill = |m: &InPlay| m.poisoned || m.burned || m.rotation.is_some();
        if state.players[player].active.as_ref().is_some_and(ill)
            && condition_immune(state, player, Slot::Active)
        {
            let mon = state.players[player].active.as_mut().expect("is Active");
            mon.recover_all();
        }
    }
}

/// Does the Pokémon at (`owner`, `slot`) "have an Ability": one printed and working
/// (`abilities_on`)? Freezing Shroud, Law of the Underworld.
pub(crate) fn has_working_ability(state: &State, owner: usize, slot: Slot) -> bool {
    state.players[owner]
        .slot(slot)
        .is_some_and(|mon| !mon.top().abilities.is_empty())
        && abilities_on(state, owner, slot)
}

/// Does the Pokémon at (`owner`, `slot`) have its Abilities? Off for Evolution Pokémon under
/// Legendary Pyroduct, and for Pokémon ex (not Future) while an Active Pokémon with a working
/// Initialization is in play. The recursion ends: Iron Thorns ex is Future, Pyroduct a Stadium.
pub(crate) fn abilities_on(state: &State, owner: usize, slot: Slot) -> bool {
    let Some(mon) = state.players[owner].slot(slot) else {
        return false;
    };
    let me = info(mon);
    match stadium_passive(state) {
        Some(Passive::EvolutionsNoAbilities) if me.evolution => return false,
        // Team Rocket's Watchtower: a fossil in play is Colorless too. Printed types only: the
        // derived ones (`types`) would ask `abilities_on` again and recurse.
        Some(Passive::ColorlessNoAbilities)
            if printed_types(mon).contains(&EnergyType::Colorless) =>
        {
            return false;
        }
        _ => {}
    }
    // Midnight Fluttering: an Active Pokémon without it has no Abilities while the opponent's
    // Active has it working. The holder is not asked again, so the recursion ends.
    if slot == Slot::Active
        && !me.flutter
        && let Some(theirs) = &state.players[1 - owner].active
        && info(theirs).flutter
        && abilities_on(state, 1 - owner, Slot::Active)
    {
        return false;
    }
    // Sticky Bind: a Benched Stage 2 has no Abilities while a working holder is on either Bench.
    // The holder is a Stage 1, so the recursion ends.
    if me.stage2 && matches!(slot, Slot::Bench(_)) {
        for p in 0..2 {
            for (i, holder) in state.players[p].bench.iter().enumerate() {
                if passives(holder).contains(&Passive::BenchStage2NoAbilities)
                    && abilities_on(state, p, Slot::Bench(i as u8))
                {
                    return false;
                }
            }
        }
    }
    if me.ex_not_future {
        for p in 0..2 {
            if let Some(active) = &state.players[p].active
                && info(active).suppressor
                && abilities_on(state, p, Slot::Active)
            {
                return false;
            }
        }
    }
    true
}

/// Does the Pokémon at (`owner`, `slot`) have the passive Ability `p` working?
pub(crate) fn has_passive(state: &State, owner: usize, slot: Slot, p: Passive) -> bool {
    let Some(mon) = state.players[owner].slot(slot) else {
        return false;
    };
    passives(mon).contains(&p) && abilities_on(state, owner, slot)
}

/// Does any Pokémon of `player` in play have the passive working?
pub(crate) fn any_in_play(state: &State, player: usize, p: Passive) -> bool {
    let pl = &state.players[player];
    let active = pl.active.is_some() && has_passive(state, player, Slot::Active, p);
    active || (0..pl.bench.len()).any(|i| has_passive(state, player, Slot::Bench(i as u8), p))
}

/// Does a working Psyduck (Damp) of either player turn off Abilities that Knock their own
/// Pokémon Out?
pub(crate) fn self_ko_blocked(state: &State) -> bool {
    (0..2).any(|p| any_in_play(state, p, Passive::NoSelfKoAbilities))
}

/// Does a working Patrat of either player stop damage counters from being moved?
pub(crate) fn counters_cant_move(state: &State) -> bool {
    (0..2).any(|p| any_in_play(state, p, Passive::CountersCantMove))
}

/// Milotic's Mentally Calm: may `player`'s Pokémon in play and their attached cards not go into
/// `player`'s hand? The one check of every way from play into the hand.
pub(crate) fn in_play_to_hand_locked(state: &State, player: usize) -> bool {
    any_in_play(state, 1 - player, Passive::OppInPlayNoHand)
}

/// May card `c` be put into play by `by` (`None`: from the hand, at setup, by evolving)? Palafin
/// ex's Hero's Spirit allows only the Ability it names; a rule of the card, not of a Pokémon in
/// play, so no Ability lock lifts it. The one check of every way a card enters play.
pub(crate) fn may_enter_play(c: CardId, by: Option<Source>) -> bool {
    card_passives(c).iter().all(|p| match p {
        Passive::OnlyFromEffect(name) => matches!(by, Some(Source::Ability { card: a, index, .. })
            if card(a).abilities.get(index as usize).is_some_and(|x| x.name == *name)),
        _ => true,
    })
}

/// Does `player` have a Tera Pokémon in play?
pub(crate) fn tera_in_play(state: &State, player: usize) -> bool {
    let p = &state.players[player];
    p.active
        .iter()
        .chain(&p.bench)
        .any(|m| m.top().has_subtype("Tera"))
}

/// How many Pokémon `player` may have on the Bench: 8 under Area Zero Underdepths with a Tera
/// Pokémon in play, else 5. The one place that knows the limit.
pub fn bench_limit(state: &State, player: usize) -> usize {
    if stadium_passive(state) == Some(Passive::TeraBenchEight) && tera_in_play(state, player) {
        MAX_BENCH_SLOTS
    } else {
        MAX_BENCH
    }
}

/// Is `p` one of the Retreat Cost sources behind `Absent::retreat_sources`?
fn is_retreat_source(p: Passive) -> bool {
    matches!(
        p,
        Passive::NoRetreatForType(_)
            | Passive::TeamNoRetreatWithEnergy(_)
            | Passive::RetreatLessFreeAtHp(..)
            | Passive::ActivesRetreatMore(_)
            | Passive::StadiumRetreatLess(..)
            | Passive::BenchedActiveRetreatLess(_)
            | Passive::NoRetreatWithoutEnergy
            | Passive::NoRetreatVsEx
            | Passive::OppActiveRetreatMore(..)
            | Passive::NoRetreatMoreDamage(..)
    )
}

/// Does card `c` print a Retreat Cost source of `is_retreat_source`, as an Ability or as a Tool,
/// Stadium or Energy rule? The one list behind `Absent::retreat_sources`.
fn has_retreat_source(c: CardId) -> bool {
    // Rillaboom's Drum Beating puts a Retreat Cost marker.
    let marks = |i: u8| {
        attack_effect_at(c, i).is_some_and(|e| {
            e.ops.iter().any(|op| {
                matches!(
                    op,
                    Op::Mark {
                        kind: MarkerKind::AttackAndRetreatCostMore(_),
                        ..
                    }
                )
            })
        })
    };
    if (0..card(c).attacks.len() as u8).any(marks) {
        return true;
    }
    let rule = match rule_effect(c).map(|e| e.trigger) {
        Some(Trigger::Passive(p)) => is_retreat_source(p),
        _ => false,
    };
    rule || card_passives(c).iter().any(|&p| is_retreat_source(p))
}

/// Retreat Cost of the Pokémon at (`player`, `slot`), the one place that knows every source:
/// - 0 when any "has no Retreat Cost" holds (a Stadium like N's Castle, Skyliner, Magnetic Metal
///   Energy, Archaludon, Agile, Wimpod, Rescue Board at 30 HP or less), and it wins over "more";
/// - else the printed cost, plus "more" (Gravity Gemstone on either Active, the opponent's
///   Ariados and Mega Chandelure ex, per working holder), minus "less" (Air Balloon, Rescue Board,
///   Paradise Resort, a Benched Toedscruel or Zoroark per holder), never below 0.
pub(crate) fn retreat_cost(state: &State, player: usize, slot: Slot) -> u8 {
    let Some(mon) = state.players[player].slot(slot) else {
        return 0;
    };
    if let Some(Passive::NamedNoRetreat(prefix)) = stadium_passive(state)
        && mon.top().name.starts_with(prefix)
    {
        return 0;
    }
    if mon.top().is_basic_pokemon() && any_in_play(state, player, Passive::NoRetreatForBasics) {
        return 0;
    }
    let tools = tool_passives(state, mon);
    let tool_less: u8 = tools
        .iter()
        .map(|p| match p {
            Some(Passive::RetreatLess(n) | Passive::RetreatLessFreeAtHp(n, _)) => *n,
            _ => 0,
        })
        .sum();
    if state.absent.retreat_sources {
        return mon.top().retreat.saturating_sub(tool_less);
    }
    let is_active = slot == Slot::Active;
    let opp = 1 - player;
    // "Has no Retreat Cost".
    for p in energy_passives(mon) {
        if let Passive::NoRetreatForType(t) = p
            && types(state, mon).contains(&t)
        {
            return 0;
        }
    }
    for p in tools.into_iter().flatten() {
        match p {
            Passive::RetreatLessFreeAtHp(_, hp)
                if max_hp(state, mon).saturating_sub(mon.damage) <= hp =>
            {
                return 0;
            }
            // Future Booster Energy Capsule: its holder has no Retreat Cost.
            Passive::NoRetreatMoreDamage(subtype, _) if mon.top().has_subtype(subtype) => {
                return 0;
            }
            _ => {}
        }
    }
    // Archaludon: any working holder of the owner, the Energy must pay the type (Legacy does).
    for i in 0..=state.players[player].bench.len() {
        let at = if i == 0 {
            Slot::Active
        } else {
            Slot::Bench(i as u8 - 1)
        };
        let Some(holder) = state.players[player].slot(at) else {
            continue;
        };
        for &p in passives(holder) {
            if let Passive::TeamNoRetreatWithEnergy(t) = p
                && abilities_on(state, player, at)
                && energy::count(state, player, mon, Filter::EnergyOfType(t)) > 0
            {
                return 0;
            }
        }
    }
    if mon.energy.is_empty() && has_passive(state, player, slot, Passive::NoRetreatWithoutEnergy) {
        return 0;
    }
    if has_passive(state, player, slot, Passive::NoRetreatVsEx) && has_ex_in_play(state, opp) {
        return 0;
    }
    let mut more = 0u8;
    let mut less = tool_less;
    for kind in now(mon, state.turn) {
        if let MarkerKind::AttackAndRetreatCostMore(n) = kind
            && is_active
        {
            more += n;
        }
    }
    if let Some(Passive::StadiumRetreatLess(f, n)) = stadium_passive(state)
        && fits_mon(state, f, mon)
    {
        less += n;
    }
    if is_active {
        // Gravity Gemstone: both Active Pokémon, per working holder in the Active Spot.
        for p in 0..2 {
            let Some(active) = &state.players[p].active else {
                continue;
            };
            for tool in tool_passives(state, active) {
                if let Some(Passive::ActivesRetreatMore(n)) = tool {
                    more += n;
                }
            }
        }
        for (i, holder) in state.players[player].bench.iter().enumerate() {
            for &p in passives(holder) {
                if let Passive::BenchedActiveRetreatLess(n) = p
                    && abilities_on(state, player, Slot::Bench(i as u8))
                {
                    less += n;
                }
            }
        }
        for i in 0..=state.players[opp].bench.len() {
            let at = if i == 0 {
                Slot::Active
            } else {
                Slot::Bench(i as u8 - 1)
            };
            let Some(holder) = state.players[opp].slot(at) else {
                continue;
            };
            for &p in passives(holder) {
                if let Passive::OppActiveRetreatMore(f, n) = p
                    && fits_mon(state, f, mon)
                    && abilities_on(state, opp, at)
                {
                    more += n;
                }
            }
        }
    }
    (mon.top().retreat + more).saturating_sub(less)
}

/// Does `player` have a Pokémon ex in play?
fn has_ex_in_play(state: &State, player: usize) -> bool {
    let pl = &state.players[player];
    pl.active
        .iter()
        .chain(&pl.bench)
        .any(|m| m.top().has_subtype("ex"))
}

/// Weakness of `mon` (a Pokémon of `owner`): Psychic for a Dragon under Fairy Zone.
/// `markers` false: the Weakness markers on `mon` (`NoWeakness`, `WeaknessIs`) are not read. Attack
/// damage always reads them: changes to Weakness are not "any effects" on the defender.
pub(crate) fn weakness(
    state: &State,
    owner: usize,
    mon: &InPlay,
    markers: bool,
) -> Option<EnergyType> {
    if markers && now(mon, state.turn).any(|kind| kind == MarkerKind::NoWeakness) {
        return None;
    }
    // Pikachu's Overwriting Bolt: the marker names the Weakness (and wins over the printed one).
    let named = now(mon, state.turn).find_map(|kind| match kind {
        MarkerKind::WeaknessIs(t) => Some(t),
        _ => None,
    });
    if markers && named.is_some() {
        named
    } else if types(state, mon).contains(&EnergyType::Dragon)
        && any_in_play(state, 1 - owner, Passive::OppDragonWeakToPsychic)
    {
        Some(EnergyType::Psychic)
    } else {
        mon.top().weakness
    }
}

/// What Weakness multiplies the damage by: 3 while a working Illumise of either player has a
/// Pokémon of the named kind (Volbeat) of its owner in play, else 2. Once however many holders.
pub(crate) fn weakness_factor(state: &State) -> u16 {
    for player in 0..2 {
        let pl = &state.players[player];
        for slot in slots_of(state, player) {
            let holder = pl.slot(slot).expect("in play");
            for &p in passives(holder) {
                if let Passive::WeaknessThreeWithInPlay(name) = p
                    && pl
                        .active
                        .iter()
                        .chain(&pl.bench)
                        .any(|m| m.top().name == name)
                    && abilities_on(state, player, slot)
                {
                    return 3;
                }
            }
        }
    }
    2
}

/// HP of `mon`: printed, plus a Tool like Hero's Cape or an Energy like Growing Grass, minus Gravity Mountain for a Stage 2.
/// Read on every observation of every Pokémon: the `State::absent` kinds cost nothing.
/// `mon` must point into `state`: Ability sources (Conkeldurr, Okidogi, Brambleghast) find its place by
/// address, so a clone gets none of them.
pub fn max_hp(state: &State, mon: &InPlay) -> u16 {
    let mut hp = mon.printed_hp();
    if !state.absent.fossils
        && let Some(fossil) = fossil_hp(mon.top_card())
    {
        hp = fossil;
    }
    for tool in tool_passives(state, mon) {
        match tool {
            Some(Passive::ExtraHp(n)) => hp += n,
            Some(Passive::SubtypeHpNoConditions(sub, n)) if mon.top().has_subtype(sub) => hp += n,
            Some(Passive::NamedExtraHp(prefix, n)) if mon.top().name.starts_with(prefix) => hp += n,
            _ => {}
        }
    }
    let hp_ability = |p: &Passive| {
        matches!(
            p,
            Passive::HpPerEnergy(..)
                | Passive::HpAndDamageWithEnergy(..)
                | Passive::HpPerOppPrizeTaken(_)
                | Passive::HpWithEnergy { .. }
        )
    };
    if passives(mon).iter().any(hp_ability)
        && let Some((owner, slot)) = locate(state, mon)
        && abilities_on(state, owner, slot)
    {
        for &p in passives(mon) {
            match p {
                Passive::HpPerEnergy(t, n) => {
                    hp += n * energy::count(state, owner, mon, Filter::EnergyOfType(t));
                }
                Passive::HpAndDamageWithEnergy(t, n, _)
                    if energy::count(state, owner, mon, Filter::EnergyOfType(t)) > 0 =>
                {
                    hp += n;
                }
                Passive::HpPerOppPrizeTaken(n) => {
                    let left = state.players[1 - owner].prizes.len();
                    hp += n * PRIZE_COUNT.saturating_sub(left) as u16;
                }
                Passive::HpWithEnergy {
                    filter,
                    at_least,
                    n,
                } if energy::count(state, owner, mon, filter) >= at_least => hp += n,
                _ => {}
            }
        }
    }
    if let Some((owner, _)) = locate(state, mon) {
        hp += team_hp_plus(state, owner);
    }
    if !state.absent.type_hp_energy {
        for p in energy_passives(mon) {
            if let Passive::TypeExtraHp(t, n) = p
                && types(state, mon).contains(&t)
            {
                hp += n;
            }
        }
    }
    if let Some(Passive::Stage2HpMinus(n)) = stadium_passive(state)
        && mon.top().stage() == Some(Stage::Stage2)
    {
        hp = hp.saturating_sub(n);
    }
    if let Some(Passive::BasicHpPlus(n)) = stadium_passive(state)
        && plays_as_basic(mon)
    {
        hp += n;
    }
    if let Some(Passive::StadiumReplaces { hp_name, hp: n, .. }) = stadium_passive(state)
        && mon.top().name == hp_name
    {
        hp += n;
    }
    hp
}

/// Vibrant Dance: the HP every Pokémon of `owner` gets, once however many working holders.
fn team_hp_plus(state: &State, owner: usize) -> u16 {
    for at in slots_of(state, owner) {
        let holder = state.players[owner].slot(at).expect("in play");
        for &p in passives(holder) {
            if let Passive::TeamHpPlus(n) = p
                && abilities_on(state, owner, at)
            {
                return n;
            }
        }
    }
    0
}

/// Its damage reached its HP. No Pokémon in play has 0 HP (fossils have 60, a Stage 2 under
/// Gravity Mountain keeps some), so an undamaged one is never Knocked Out: no `max_hp` needed.
/// `mon` must point into `state` (see `max_hp`).
pub fn knocked_out(state: &State, mon: &InPlay) -> bool {
    debug_assert!(
        max_hp(state, mon) > 0,
        "a Pokémon in play has 0 HP: {mon:?}"
    );
    mon.damage > 0 && mon.damage >= max_hp(state, mon)
}

/// Does the attacking Pokémon (the Active of player `attacker`) pass `f`? "Pokémon that have an
/// Ability" counts only while its Abilities work.
pub(crate) fn attacker_fits(state: &State, attacker: usize, f: Filter) -> bool {
    let Some(a) = &state.players[attacker].active else {
        return false;
    };
    fits_mon(state, f, a)
        && (f != Filter::PokemonWithAbility || abilities_on(state, attacker, Slot::Active))
}

/// The passives of the Special Energy cards attached to `mon` (Mist Energy).
pub(crate) fn energy_passives(mon: &InPlay) -> impl Iterator<Item = Passive> {
    mon.energy
        .iter()
        .filter_map(|&e| match rule_effect(e)?.trigger {
            Trigger::Passive(p) => Some(p),
            _ => None,
        })
}

/// The typed passives of the Special Energy attached to `mon` whose type `mon` has (Rocky Fighting,
/// Bubbly Water, Nitro Fire, Shadowy Darkness, Voltaic Lightning Energy). Nothing while neither
/// deck has such an Energy (`Absent::unit_changers`).
pub(crate) fn typed_passives(state: &State, mon: &InPlay) -> impl Iterator<Item = Passive> {
    let cards: &[CardId] = if state.absent.unit_changers {
        &[]
    } else {
        &mon.energy
    };
    let has = |t: &EnergyType| types(state, mon).contains(t);
    cards
        .iter()
        .filter_map(|&e| match rule_effect(e)?.trigger {
            Trigger::Passive(p) => Some(p),
            _ => None,
        })
        .filter(move |p| match p {
            Passive::PreventEffectsForType(t)
            | Passive::NoConditionsForType(t)
            | Passive::ToHandAfterAttack(t)
            | Passive::BenchNoDamageForType(t)
            | Passive::DealsMoreForType(t, _) => has(t),
            _ => false,
        })
}

/// Is the Benched Pokémon at (`player`, `slot`) safe from the opponent's attacks, by its own
/// Ability (Poltchageist) or one of its owner's (Rabsca)?
pub(crate) fn bench_safe(state: &State, player: usize, slot: Slot) -> bool {
    matches!(slot, Slot::Bench(_))
        && (has_passive(state, player, slot, Passive::BenchSafe)
            || any_in_play(state, player, Passive::TeamBenchSafe))
}

/// Does a working Ability of one of `player`'s Pokémon shield the Pokémon at `slot` from attack
/// effects (`TeamPreventEffects`, Repelling Veil)? Any of their Pokémon in play may be the source.
pub(crate) fn team_prevents_effects(state: &State, player: usize, slot: Slot) -> bool {
    let pl = &state.players[player];
    let Some(target) = pl.slot(slot) else {
        return false;
    };
    let shields = |m: &InPlay, s: Slot| {
        passives(m)
            .iter()
            .any(|p| matches!(p, Passive::TeamPreventEffects(f) if fits_mon(state, *f, target)))
            && abilities_on(state, player, s)
    };
    pl.active.as_ref().is_some_and(|m| shields(m, Slot::Active))
        || pl
            .bench
            .iter()
            .enumerate()
            .any(|(i, m)| shields(m, Slot::Bench(i as u8)))
}

/// Battle Cage: can player `by`'s attack or Ability not put or move damage counters onto the
/// Benched Pokémon of `player` at `slot`? Only counters on the other player's Pokémon.
pub(crate) fn bench_counters_blocked(state: &State, by: usize, player: usize, slot: Slot) -> bool {
    player != by
        && matches!(slot, Slot::Bench(_))
        && stadium_passive(state) == Some(Passive::BenchNoCounters)
}

/// Step 4 of `damage::deal_attack_damage`, the only place for defender-side modifiers of attack
/// damage `d` from player `attacker` to the Pokémon at (`player`, `slot`): its "takes more"
/// markers, its other markers, its Abilities, the Bench shields of its owner's Pokémon, the
/// Stadium, its Tools (a Berry, only while damage is still dealt), and last its Harden marker (on
/// the final damage).
/// Reductions add up, any prevention gives 0 (then no Berry is used up). Returns the damage and
/// the Tools used up. Allocates only for a "doesn't stack" Ability (Aurorus) and a used Berry.
pub(crate) fn damage_taken(
    state: &State,
    attacker: usize,
    player: usize,
    slot: Slot,
    d: u16,
) -> (u16, Vec<CardId>) {
    let Some(target) = state.players[player].slot(slot) else {
        return (d, Vec::new());
    };
    let defender = target.top_card();
    let mut d = d;
    // "Takes N more" adds first, before every reduction, and only to damage that is there.
    if d > 0 {
        for kind in now(target, state.turn) {
            if let MarkerKind::TakesMore(n) = kind {
                d += n;
            }
        }
    }
    for kind in now(target, state.turn) {
        match kind {
            MarkerKind::TakesLess(n) => d = d.saturating_sub(n),
            MarkerKind::TakesLessFrom(n, f) if attacker_fits(state, attacker, f) => {
                d = d.saturating_sub(n);
            }
            MarkerKind::PreventDamage(None) => return (0, Vec::new()),
            MarkerKind::PreventDamage(Some(f)) if attacker_fits(state, attacker, f) => {
                return (0, Vec::new());
            }
            MarkerKind::SafeFromEx if attacker_fits(state, attacker, Filter::PokemonEx) => {
                return (0, Vec::new());
            }
            MarkerKind::PreventDamageFromBurned
                if state.players[attacker]
                    .active
                    .as_ref()
                    .is_some_and(|a| a.burned) =>
            {
                return (0, Vec::new());
            }
            MarkerKind::PreventDamageFromBasicNonColorless
                if state.players[attacker].active.as_ref().is_some_and(|a| {
                    plays_as_basic(a) && types(state, a).iter().any(|&t| t != EnergyType::Colorless)
                }) =>
            {
                return (0, Vec::new());
            }
            _ => {}
        }
    }
    // Miraidon's C.O.D.E.: Protect: its marker on the owner's Active covers every Pokémon passing
    // the first filter, against attackers passing the second.
    if let Some(active) = &state.players[player].active {
        for kind in now(active, state.turn) {
            if let MarkerKind::TeamPreventFrom(to, from) = kind
                && fits_mon(state, to, target)
                && attacker_fits(state, attacker, from)
            {
                return (0, Vec::new());
            }
        }
    }
    let own = passives(target);
    if !own.is_empty() && abilities_on(state, player, slot) {
        for &p in own {
            match p {
                Passive::TakesLess(n) => d = d.saturating_sub(n),
                Passive::TakesLessWithEnergy(n)
                    if energy::count(state, player, target, Filter::Energy) > 0 =>
                {
                    d = d.saturating_sub(n);
                }
                // Not yet hit: the damage of this attack is not on it yet.
                Passive::TakesLessAtFullHp(n) if target.damage == 0 => d = d.saturating_sub(n),
                Passive::PreventDamageFrom(f) | Passive::PreventAllFrom(f)
                    if attacker_fits(state, attacker, f) =>
                {
                    return (0, Vec::new());
                }
                Passive::TakesLessFrom(f, n) if attacker_fits(state, attacker, f) => {
                    d = d.saturating_sub(n);
                }
                Passive::BenchNoDamage if matches!(slot, Slot::Bench(_)) => return (0, Vec::new()),
                _ => {}
            }
        }
    }
    let shadowy = |p| matches!(p, Passive::BenchNoDamageForType(_));
    if matches!(slot, Slot::Bench(_)) && typed_passives(state, target).any(shadowy) {
        return (0, Vec::new());
    }
    // Antique Armor Fossil: while Active, all of its owner's Pokémon take less.
    if let Some(active) = &state.players[player].active
        && abilities_on(state, player, Slot::Active)
    {
        for &p in passives(active) {
            if let Passive::ActiveTeamTakesLess(n) = p {
                d = d.saturating_sub(n);
            }
        }
    }
    // Bronzong: every working holder among the owner's Pokémon, once each.
    let pl = &state.players[player];
    for (i, holder) in pl.active.iter().chain(&pl.bench).enumerate() {
        let at = if i == 0 {
            Slot::Active
        } else {
            Slot::Bench(i as u8 - 1)
        };
        for &p in passives(holder) {
            if let Passive::TeamTakesLess(n) = p
                && abilities_on(state, player, at)
            {
                d = d.saturating_sub(n);
            }
        }
    }
    // Klinklang (per working holder) and Aurorus (once): the target has an Energy of the type.
    let mut once: Vec<Passive> = Vec::new(); // allocates only on the first push
    for at in slots_of(state, player) {
        let holder = pl.slot(at).expect("in play");
        for &p in passives(holder) {
            if let Passive::TeamTakesLessWithEnergy(t, n, stacks) = p
                && abilities_on(state, player, at)
                && energy::count(state, player, target, Filter::EnergyOfType(t)) > 0
                && (stacks || !once.contains(&p))
            {
                once.push(p);
                d = d.saturating_sub(n);
            }
        }
    }
    // Stone Palace: once, whatever the number of working Benched holders.
    let palace = slots_of(state, player)
        .into_iter()
        .filter(|at| matches!(at, Slot::Bench(_)))
        .find_map(|at| {
            let holder = pl.slot(at)?;
            passives(holder).iter().find_map(|&p| match p {
                Passive::BenchTeamTakesLessNamed(prefix, n)
                    if target.top().name.starts_with(prefix) && abilities_on(state, player, at) =>
                {
                    Some(n)
                }
                _ => None,
            })
        });
    d = d.saturating_sub(palace.unwrap_or(0));
    // Curly Wall: once, whatever the number of working holders with another copy in play.
    if plays_as_basic(target) && types(state, target).contains(&EnergyType::Colorless) {
        let wall = pl
            .active
            .iter()
            .chain(&pl.bench)
            .enumerate()
            .filter_map(|(i, holder)| {
                let at = if i == 0 {
                    Slot::Active
                } else {
                    Slot::Bench(i as u8 - 1)
                };
                passives(holder).iter().find_map(|&p| match p {
                    Passive::BasicColorlessTakesLessWithOther(n)
                        if abilities_on(state, player, at)
                            && pl
                                .active
                                .iter()
                                .chain(&pl.bench)
                                .filter(|m| m.top().name == holder.top().name)
                                .count()
                                > 1 =>
                    {
                        Some(n)
                    }
                    _ => None,
                })
            })
            .max();
        d = d.saturating_sub(wall.unwrap_or(0));
    }
    // Iron Defender, Jasmine's Gaze: played on the owner's last turn, so also new Pokémon.
    for &(turn, f, n) in &state.team_takes_less[player] {
        if turn == state.turn && fits_mon(state, f, target) {
            d = d.saturating_sub(n);
        }
    }
    if bulwark_stops(state, attacker, player) {
        return (0, Vec::new());
    }
    if matches!(slot, Slot::Bench(_))
        && (bench_safe(state, player, slot)
            || (fits(Filter::PokemonNoRuleBox, defender)
                && any_in_play(state, player, Passive::BenchNoRuleBoxSafe)))
    {
        return (0, Vec::new());
    }
    match stadium_passive(state) {
        Some(Passive::StadiumTakesLess(f, n)) if fits_mon(state, f, target) => {
            d = d.saturating_sub(n)
        }
        Some(Passive::NoRuleBoxSafeFromEx)
            if fits(Filter::PokemonNoRuleBox, defender)
                && attacker_fits(state, attacker, Filter::PokemonEx) =>
        {
            return (0, Vec::new());
        }
        _ => {}
    }
    // The Berries first: one that reduces damage is used up.
    let tools = tool_passives(state, target);
    let mut used = Vec::new();
    for (i, tool) in tools.iter().enumerate() {
        if d > 0
            && let Some(Passive::TakesLessFromType(t, n)) = *tool
            && attacker_fits(state, attacker, Filter::PokemonOfType(t))
        {
            d = d.saturating_sub(n);
            used.push(target.tools[i]);
        }
    }
    for tool in tools {
        match tool {
            Some(Passive::TakesLessFromAbility(n))
                if attacker_fits(state, attacker, Filter::PokemonWithAbility) =>
            {
                d = d.saturating_sub(n);
            }
            Some(Passive::NonMegaTakesLessFromMega(n))
                if !fits(MEGA_EX, defender) && attacker_fits(state, attacker, MEGA_EX) =>
            {
                d = d.saturating_sub(n);
            }
            Some(Passive::TypeTakesLessFromTypes(own, from, n))
                if types(state, target).contains(&own)
                    && from
                        .iter()
                        .any(|&t| attacker_fits(state, attacker, Filter::PokemonOfType(t))) =>
            {
                d = d.saturating_sub(n);
            }
            _ => {}
        }
    }
    // Harden ("if that damage is N or less") compares the final damage, after every
    // modifier. A prevention, so no Berry is used up.
    for kind in now(target, state.turn) {
        if let MarkerKind::PreventDamageUpTo(n) = kind
            && d <= n
        {
            return (0, Vec::new());
        }
    }
    // Drednaw ("if that damage is N or more") compares the final damage too.
    if !own.is_empty() && abilities_on(state, player, slot) {
        for &p in own {
            if let Passive::PreventDamageAtLeast(n) = p
                && d >= n
            {
                return (0, Vec::new());
            }
        }
    }
    (d, used)
}

/// Do the working Abilities of the Pokémon at (`player`, `slot`) stop the effects of the
/// opponent's attack from `by`'s Active (`ability` false) or of an Ability of `by` (`ability`
/// true)? Carracosta and Milotic ex (the attacker's kind), Mega Clefable ex (Abilities).
pub(crate) fn effects_prevented(
    state: &State,
    by: usize,
    player: usize,
    slot: Slot,
    ability: bool,
) -> bool {
    let Some(mon) = state.players[player].slot(slot) else {
        return false;
    };
    abilities_on(state, player, slot)
        && passives(mon).iter().any(|&p| match p {
            Passive::PreventAbilityEffects => ability,
            Passive::PreventAllFrom(f) => !ability && attacker_fits(state, by, f),
            _ => false,
        })
}

/// Do the working Abilities of the Pokémon at (`player`, `slot`) stop the effects of a Supporter
/// (or an Item when `item`) the opponent plays from their hand? Cetitan ex, Fraxure, Antique
/// Sail Fossil; for a Supporter also Rhyperior's Wide Wall on `player`'s Active, which covers
/// every Pokémon of `player`.
pub(crate) fn trainer_effects_prevented(
    state: &State,
    player: usize,
    slot: Slot,
    supporter: bool,
    item: bool,
) -> bool {
    if supporter
        && has_passive(
            state,
            player,
            Slot::Active,
            Passive::SupporterEffectsPrevented,
        )
    {
        return true;
    }
    let Some(mon) = state.players[player].slot(slot) else {
        return false;
    };
    abilities_on(state, player, slot)
        && passives(mon).iter().any(|&p| match p {
            Passive::PreventTrainerEffects { items } => supporter || (item && items),
            _ => false,
        })
}

/// Team Rocket's Ampharos: the damage counters `player`'s Pokémon get when they evolve from the
/// hand, from the opponent's working Abilities (the largest, one effect only).
pub(crate) fn evolve_counters(state: &State, player: usize) -> u16 {
    let opp = 1 - player;
    let pl = &state.players[opp];
    let bench = (0..pl.bench.len()).map(|i| Slot::Bench(i as u8));
    let mut n = 0;
    for slot in pl.active.iter().map(|_| Slot::Active).chain(bench) {
        let mon = pl.slot(slot).expect("in play");
        for &p in passives(mon) {
            if let Passive::OppEvolveCounters(k) = p
                && abilities_on(state, opp, slot)
            {
                n = n.max(k as u16);
            }
        }
    }
    n
}

/// Bastiodon's Ancient Bulwark: does a working Benched holder of `player` stop the damage of an
/// attack of player `attacker`'s Active that has few enough units of Energy attached?
fn bulwark_stops(state: &State, attacker: usize, player: usize) -> bool {
    let Some(atk) = &state.players[attacker].active else {
        return false;
    };
    slots_of(state, player)
        .into_iter()
        .filter(|at| matches!(at, Slot::Bench(_)))
        .any(|at| {
            let holder = state.players[player].slot(at).expect("in play");
            passives(holder).iter().any(|&p| match p {
                Passive::BenchPreventsDamageFromFewEnergy(n) => {
                    energy::count(state, attacker, atk, Filter::Energy) <= n
                        && abilities_on(state, player, at)
                }
                _ => false,
            })
        })
}

/// Spiteful Swirl: how many damage counters the working `TeamDarkRetaliate` Abilities of
/// `player`'s Pokémon put on the Attacking Pokémon, when `player`'s Active (hit by an attack) is
/// a Darkness Pokémon. Any of their Pokémon in play may hold the Ability.
pub(crate) fn team_dark_retaliate(state: &State, player: usize) -> u16 {
    let pl = &state.players[player];
    let dark = pl
        .active
        .as_ref()
        .is_some_and(|m| types(state, m).contains(&EnergyType::Darkness));
    if !dark {
        return 0;
    }
    let mut n = 0;
    for (i, holder) in pl.active.iter().chain(&pl.bench).enumerate() {
        let slot = if i == 0 {
            Slot::Active
        } else {
            Slot::Bench(i as u8 - 1)
        };
        for &p in passives(holder) {
            if let Passive::TeamDarkRetaliate(k) = p
                && abilities_on(state, player, slot)
            {
                n += k as u16;
            }
        }
    }
    n
}

/// Counterattack Grouping: how many damage counters the working `NamedActiveRetaliate` Abilities
/// of `player`'s Pokémon put on the Attacking Pokémon, when `player`'s Active (hit by an attack)
/// has a name that starts with the holder's text. Any of their Pokémon in play may hold it.
pub(crate) fn named_active_retaliate(state: &State, player: usize) -> u16 {
    let pl = &state.players[player];
    let Some(active) = &pl.active else {
        return 0;
    };
    let mut n = 0;
    for slot in slots_of(state, player) {
        let holder = pl.slot(slot).expect("in play");
        for &p in passives(holder) {
            if let Passive::NamedActiveRetaliate(prefix, k) = p
                && active.top().name.starts_with(prefix)
                && abilities_on(state, player, slot)
            {
                n += k as u16;
            }
        }
    }
    n
}

/// Gnawing Curse: how many damage counters an Energy card that `player` attaches from their hand
/// puts on that Pokémon, from the working Abilities of the opponent's Pokémon in play.
pub(crate) fn hand_attach_counters(state: &State, player: usize) -> u16 {
    let opp = 1 - player;
    let pl = &state.players[opp];
    let bench = (0..pl.bench.len()).map(|i| Slot::Bench(i as u8));
    let mut n = 0;
    for slot in pl.active.iter().map(|_| Slot::Active).chain(bench) {
        let mon = pl.slot(slot).expect("in play");
        for &p in passives(mon) {
            if let Passive::CountersOnOppHandAttach(k) = p
                && abilities_on(state, opp, slot)
            {
                n += k as u16;
            }
        }
    }
    n
}

/// Team Rocket's Dugtrio: how many damage counters the working Abilities of `player`'s Pokémon in
/// play put on the opponent's Active Pokémon that moved to the Bench during the opponent's turn.
pub(crate) fn benched_counters(state: &State, player: usize) -> u16 {
    let pl = &state.players[player];
    let bench = (0..pl.bench.len()).map(|i| Slot::Bench(i as u8));
    let mut n = 0;
    for slot in pl.active.iter().map(|_| Slot::Active).chain(bench) {
        let mon = pl.slot(slot).expect("in play");
        for &p in passives(mon) {
            if let Passive::OppBenchedCounters(k) = p
                && abilities_on(state, player, slot)
            {
                n += k as u16;
            }
        }
    }
    n
}

/// Fezandipiti and Cinccino ex: does the Pokémon at (`player`, `slot`) have a working Ability that
/// stops attack damage to it on a coin flip of heads (Fezandipiti: it has Energy of the type
/// attached)? The caller flips.
pub(crate) fn coin_prevents(state: &State, player: usize, slot: Slot) -> bool {
    let Some(mon) = state.players[player].slot(slot) else {
        return false;
    };
    let works = |p: &Passive| match p {
        Passive::HeadsPreventsDamageWithEnergy(t) => {
            energy::count(state, player, mon, Filter::EnergyOfType(*t)) > 0
        }
        Passive::HeadsPreventsDamage => true,
        _ => false,
    };
    passives(mon).iter().any(works) && abilities_on(state, player, slot)
}

/// Step 6: attack damage `d` that would Knock the Pokémon at (`player`, `slot`) Out. At full HP it
/// keeps 10 HP instead, by its Ability (Sturdy) or else one of its Tools (the first Survival
/// Brace). Otherwise Durable Body flips a coin (the holder's player flips; heads: 10 HP left). Only
/// one of them applies, the full-HP ones first. Returns the damage and the Tool used up.
pub(crate) fn survives(
    state: &mut State,
    rng: &mut ChaCha8Rng,
    player: usize,
    slot: Slot,
    d: u16,
) -> (u16, Option<CardId>) {
    let Some(mon) = state.players[player].slot(slot) else {
        return (d, None);
    };
    let left = max_hp(state, mon).saturating_sub(mon.damage);
    if d == 0 || d < left {
        return (d, None);
    }
    if mon.damage == 0 {
        if has_passive(state, player, slot, Passive::SurvivesAtFullHp) {
            return (left.saturating_sub(10), None);
        }
        let tools = tool_passives(state, mon);
        if let Some(i) = tools
            .iter()
            .position(|&p| p == Some(Passive::SurvivesAtFullHp))
        {
            return (left.saturating_sub(10), Some(mon.tools[i]));
        }
    }
    if has_passive(state, player, slot, Passive::SurvivesOnHeads) && flip_coin(state, rng, player) {
        return (left.saturating_sub(10), None);
    }
    (d, None)
}

/// Step 2: the extra damage the Active of player `owner` does to the opponent's Active
/// (`defender`): this turn's cards (`TurnFlags::attack_bonuses`, by the attacker's types in play), its
/// Tools (Brave Bangle, Maximum Belt), the owner's working team Abilities (Iron Crown ex, not for
/// Pokémon named like the holder) and its own Lose Cool; `defender` is the opponent's Active.
pub(crate) fn attack_bonus(state: &State, owner: usize, defender: &InPlay) -> u16 {
    let vs_ex = defender.top().has_subtype("ex");
    let pl = &state.players[owner];
    let Some(atk) = &pl.active else {
        return 0;
    };
    let mut n = 0;
    if state.current == owner {
        for &(f, more) in &state.flags.attack_bonuses {
            if fits_mon(state, f, atk) {
                n += more;
            }
        }
    }
    for tool in tool_passives(state, atk) {
        match tool {
            Some(Passive::ToolDealsMoreVsEx {
                n: more,
                no_rule_box,
            }) if vs_ex && (!no_rule_box || fits_mon(state, Filter::PokemonNoRuleBox, atk)) => {
                n += more;
            }
            Some(Passive::NamedDealsMoreVsEx(name, more)) if vs_ex && atk.top().name == name => {
                n += more;
            }
            Some(Passive::NamedCostLessDealsMore(prefix, _, more))
                if atk.top().name.starts_with(prefix) =>
            {
                n += more;
            }
            Some(Passive::NoRetreatMoreDamage(subtype, more)) if atk.top().has_subtype(subtype) => {
                n += more;
            }
            _ => {}
        }
    }
    if let Some(Passive::StadiumNamedDealsMore(prefix, more)) = stadium_passive(state)
        && atk.top().name.starts_with(prefix)
    {
        n += more;
    }
    let holders = pl.active.iter().chain(&pl.bench).enumerate();
    // "Doesn't stack" bonuses already counted.
    let mut once: Vec<Passive> = Vec::new(); // allocates only on the first push
    for (i, holder) in holders {
        let slot = if i == 0 {
            Slot::Active
        } else {
            Slot::Bench(i as u8 - 1)
        };
        for &p in passives(holder) {
            if let Passive::TeamSubtypeDealsMore(subtype, more) = p
                && atk.top().has_subtype(subtype)
                && atk.top().name != holder.top().name
                && abilities_on(state, owner, slot)
            {
                n += more;
            }
            if let Passive::TeamNamedDealsMore(prefix, more) = p
                && atk.top().name.starts_with(prefix)
                && abilities_on(state, owner, slot)
            {
                n += more;
            }
            if let Passive::TeamDealsMore {
                filter,
                n: more,
                stacks,
            } = p
                && fits_mon(state, filter, atk)
                && abilities_on(state, owner, slot)
                && (stacks || !once.contains(&p))
            {
                once.push(p);
                n += more;
            }
            if let Passive::TeamDealsMoreVs(filter, more) = p
                && fits_mon(state, filter, defender)
                && abilities_on(state, owner, slot)
            {
                n += more;
            }
        }
    }
    if abilities_on(state, owner, Slot::Active) {
        for &p in passives(atk) {
            match p {
                Passive::DealsMorePerOppPrizeTaken(more) => {
                    let left = state.players[1 - owner].prizes.len();
                    n += more * PRIZE_COUNT.saturating_sub(left) as u16;
                }
                Passive::DamagedDealsMore(more) if atk.damage >= 20 => n += more,
                Passive::DealsMoreIfSameHand(more)
                    if pl.hand.len() == state.players[1 - owner].hand.len() =>
                {
                    n += more;
                }
                Passive::DealsMoreVsAbility(more)
                    if state.players[1 - owner].active.as_ref().is_some_and(|d| {
                        fits_mon(state, Filter::PokemonWithAbility, d)
                            && abilities_on(state, 1 - owner, Slot::Active)
                    }) =>
                {
                    n += more;
                }
                Passive::HpAndDamageWithEnergy(t, _, more)
                    if energy::count(state, owner, atk, Filter::EnergyOfType(t)) > 0 =>
                {
                    n += more;
                }
                Passive::DealsMoreWithInPlay(f, more)
                    if pl
                        .active
                        .iter()
                        .chain(&pl.bench)
                        .any(|m| fits_mon(state, f, m)) =>
                {
                    n += more;
                }
                _ => {}
            }
        }
    }
    n
}

/// Why the Active of `player` can't attack by its own working Ability, if it can't: Power Saver
/// (not without enough Pokémon of its owner named like the holder's text in play) or Restricted
/// Activation (not with fewer than `n` cards in its owner's hand).
pub(crate) fn attack_forbidden(
    state: &State,
    player: usize,
    active: &InPlay,
) -> Option<&'static str> {
    let Some(Slot::Active) = locate(state, active).map(|l| l.1) else {
        return None;
    };
    let pl = &state.players[player];
    // Electivire's Unleash Lightning, Walrein's Frigid Fangs: Energy is counted in units.
    let locks = &state.attack_locks[player];
    if locks.iter().any(|&(turn, _)| turn == state.turn) {
        let units = energy::count(state, player, active, Filter::Energy);
        if locks
            .iter()
            .any(|&(t, max)| t == state.turn && units <= max as u16)
        {
            return Some("an effect stops this Pokémon attacking this turn");
        }
    }
    for &p in passives(active) {
        let why = match p {
            Passive::AttackNeedsNamedInPlay(prefix, n) => {
                let have = pl
                    .active
                    .iter()
                    .chain(&pl.bench)
                    .filter(|m| m.top().name.starts_with(prefix))
                    .count();
                (have < n as usize).then_some(
                    "this Pokémon can't attack without enough Team Rocket's Pokémon in play",
                )
            }
            Passive::AttackNeedsHand(n) => (pl.hand.len() < n as usize)
                .then_some("this Pokémon can't attack without enough cards in hand"),
            Passive::CantAttackWithoutOppEx => (!has_ex_in_play(state, 1 - player))
                .then_some("this Pokémon can't attack without an opposing Pokémon ex in play"),
            _ => None,
        };
        if why.is_some() && abilities_on(state, player, Slot::Active) {
            return why;
        }
    }
    None
}

/// Step 2: how much less the attacks of player `attacker`'s Active do to the opponent's Active,
/// from the working Abilities of the opponent's Pokémon: `OppActiveDealsLess` of the defending
/// Active (Pyroar), and `OppActiveWithToolDealsLess` of any Pokémon in play (Garbodor), per holder,
/// when the attacker has a Tool attached (a Tool that Jamming Tower switches off still counts).
pub(crate) fn opp_deals_less(state: &State, attacker: usize) -> u16 {
    let opp = 1 - attacker;
    let tooled = state.players[attacker]
        .active
        .as_ref()
        .is_some_and(|m| !m.tools.is_empty());
    let pl = &state.players[opp];
    let mut less = 0;
    for at in slots_of(state, opp) {
        let holder = pl.slot(at).expect("in play");
        let own = passives(holder);
        if own.is_empty() || !abilities_on(state, opp, at) {
            continue;
        }
        for &p in own {
            match p {
                Passive::OppActiveDealsLess(n) if at == Slot::Active => less += n,
                Passive::OppActiveWithToolDealsLess(n) if tooled => less += n,
                _ => {}
            }
        }
    }
    less
}

/// Is an attack printed on `text_card` the attacker's own ("this Pokémon"), so that effects on its
/// attacks change the cost: one of its own cards (its top card or, with Relicanth, a previous
/// Evolution) or one of its Tools (Mega Rayquaza Cap). A Benched Pokémon's attack (Memory Helix)
/// is not.
fn own_attack(attacker: &InPlay, text_card: CardId) -> bool {
    attacker.cards.contains(&text_card) || attacker.tools.contains(&text_card)
}

/// Cost of attack `index` of `text_card`, used by the Active Pokémon of `player`.
pub(crate) fn attack_cost(
    state: &State,
    player: usize,
    text_card: CardId,
    index: u8,
) -> Cow<'static, [EnergyType]> {
    let mut cost = ability_cost(state, player, text_card, index);
    let Some(attacker) = &state.players[player].active else {
        return cost;
    };
    if !own_attack(attacker, text_card) {
        return cost;
    }
    // Rillaboom's Drum Beating on this Pokémon.
    for kind in now(attacker, state.turn) {
        if let MarkerKind::AttackAndRetreatCostMore(n) = kind {
            cost.to_mut().extend((0..n).map(|_| EnergyType::Colorless));
        }
    }
    // Antique Root Fossil in the opponent's Active Spot: a Basic Pokémon pays more.
    let opp = 1 - player;
    if plays_as_basic(attacker)
        && let Some(theirs) = &state.players[opp].active
        && abilities_on(state, opp, Slot::Active)
    {
        for &p in passives(theirs) {
            if let Passive::OppBasicAttacksCostMore(n) = p {
                cost.to_mut().extend((0..n).map(|_| EnergyType::Colorless));
            }
        }
    }
    // Nighttime Mine first, so that the Colorless it adds can be ignored too.
    if let Some(Passive::TeraAttacksCostMore(n)) = stadium_passive(state)
        && attacker.top().has_subtype("Tera")
    {
        cost.to_mut().extend((0..n).map(|_| EnergyType::Colorless));
    }
    if passives(attacker).contains(&Passive::IgnoreColorlessWithFour)
        && abilities_on(state, player, Slot::Active)
        && has_all_four(state, player)
    {
        cost.to_mut().retain(|&e| e != EnergyType::Colorless);
    }
    // Sniper's Eye: the opponent has exactly n cards in hand.
    for &p in passives(attacker) {
        if let Passive::IgnoreColorlessIfOppHand(n) = p
            && state.players[opp].hand.len() == n as usize
            && abilities_on(state, player, Slot::Active)
        {
            cost.to_mut().retain(|&e| e != EnergyType::Colorless);
        }
    }
    // Hop's Choice Band and Counter Gain: Colorless leaves the cost.
    let tools = tool_passives(state, attacker);
    let less: u8 = tools
        .iter()
        .map(|tool| match *tool {
            Some(Passive::NamedCostLessDealsMore(prefix, n, _))
                if attacker.top().name.starts_with(prefix) =>
            {
                n
            }
            Some(Passive::CostLessIfMorePrizes(n))
                if state.players[player].prizes.len() > state.players[1 - player].prizes.len() =>
            {
                n
            }
            _ => 0,
        })
        .sum();
    for _ in 0..less {
        if let Some(pos) = cost.iter().position(|&e| e == EnergyType::Colorless) {
            cost.to_mut().remove(pos);
        }
    }
    // Sparkling Crystal: 1 symbol of any type leaves the cost, one whose removal lets the attached
    // Energy pay the rest if there is one (after Nighttime Mine; a cost of 0 stays 0).
    if tools.contains(&Some(Passive::TeraCostsOneLess))
        && attacker.top().has_subtype("Tera")
        && !cost.is_empty()
    {
        let units = energy::units(state, player, attacker);
        let payable = |i: usize| {
            let mut rest = cost.to_vec();
            rest.remove(i);
            energy::can_pay(&rest, &units)
        };
        let pos = (0..cost.len())
            .find(|&i| payable(i))
            .unwrap_or(cost.len() - 1);
        cost.to_mut().remove(pos);
    }
    // Conkeldurr's Gutsy Swing: ignore all Energy in the cost while it is affected.
    let effect = attack_effect_at(text_card, index);
    let free = effect.is_some_and(|e| e.ops.contains(&Op::NoCostWhenAffected));
    if free && (attacker.poisoned || attacker.burned || attacker.rotation.is_some()) {
        return Cow::Owned(Vec::new());
    }
    // Crawdaunt's Cutting Riposte: with damage counters on it, the attack can be used for 1 type.
    let only = effect.and_then(|e| {
        e.ops.iter().find_map(|op| match op {
            Op::CostIfDamaged(t) => Some(*t),
            _ => None,
        })
    });
    if let Some(t) = only
        && attacker.damage > 0
    {
        return Cow::Owned(vec![t]);
    }
    cost
}

/// The owner has Pokémon named exactly Tornadus, Thundurus, Landorus and Enamorus in play.
fn has_all_four(state: &State, player: usize) -> bool {
    let p = &state.players[player];
    ["Tornadus", "Thundurus", "Landorus", "Enamorus"]
        .iter()
        .all(|name| {
            p.active
                .iter()
                .chain(&p.bench)
                .any(|m| m.top().name == *name)
        })
}

/// The attack's cost after the attacker's cost-changing Abilities.
fn ability_cost(
    state: &State,
    player: usize,
    text_card: CardId,
    index: u8,
) -> Cow<'static, [EnergyType]> {
    let attack = &card(text_card).attacks[index as usize];
    let Some(attacker) = &state.players[player].active else {
        return Cow::Borrowed(&attack.cost);
    };
    if !own_attack(attacker, text_card)
        || passives(attacker).is_empty()
        || !abilities_on(state, player, Slot::Active)
    {
        return Cow::Borrowed(&attack.cost);
    }
    for &p in passives(attacker) {
        match p {
            Passive::ColorlessAttackIfOppDiscardHas {
                attack: name,
                name: part,
            } if attack.name == name
                && state.players[1 - player]
                    .discard
                    .iter()
                    .any(|&c| card(c).name.contains(part)) =>
            {
                return Cow::Borrowed(&[EnergyType::Colorless]);
            }
            // Glistening Bubbles: the cost is one Energy of the type while a Tera Pokémon is in play.
            Passive::AttackCostWithTera { attack: name, cost }
                if attack.name == name && tera_in_play(state, player) =>
            {
                return Cow::Owned(vec![cost]);
            }
            // Tuning Echo: no cost while both hands are the same size.
            Passive::NoCostIfSameHand(name)
                if attack.name == name
                    && state.players[player].hand.len() == state.players[1 - player].hand.len() =>
            {
                return Cow::Borrowed(&[]);
            }
            Passive::ColorlessLessPerDiscard(prefix) => {
                let kofus = state.players[player]
                    .discard
                    .iter()
                    .filter(|&&c| card(c).name.starts_with(prefix))
                    .count();
                let mut cost = attack.cost.clone();
                for _ in 0..kofus {
                    if let Some(pos) = cost.iter().position(|&e| e == EnergyType::Colorless) {
                        cost.remove(pos);
                    }
                }
                return Cow::Owned(cost);
            }
            Passive::ColorlessLessPerOppBench => {
                // Colorless leaves the cost, one per Pokémon on the opponent's Bench.
                let mut cost = attack.cost.clone();
                for _ in 0..state.players[1 - player].bench.len() {
                    if let Some(pos) = cost.iter().position(|&e| e == EnergyType::Colorless) {
                        cost.remove(pos);
                    }
                }
                return Cow::Owned(cost);
            }
            Passive::ColorlessLessPerOppPrize { attack: name } if attack.name == name => {
                // Colorless leaves the cost, one per Prize card the opponent has taken.
                let taken = PRIZE_COUNT.saturating_sub(state.players[1 - player].prizes.len());
                let mut cost = attack.cost.clone();
                for _ in 0..taken {
                    if let Some(pos) = cost.iter().position(|&e| e == EnergyType::Colorless) {
                        cost.remove(pos);
                    }
                }
                return Cow::Owned(cost);
            }
            _ => {}
        }
    }
    Cow::Borrowed(&attack.cost)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::print;

    fn state_with(a: Option<CardId>, b: Option<CardId>) -> State {
        let mut s = State::default();
        let both = [a, b];
        for (p, c) in both.iter().enumerate() {
            s.players[p].active = c.map(|c| InPlay::new(c, 0));
        }
        s
    }

    /// Each card that changes Energy units clears `unit_changers` on its own.
    #[test]
    fn absent_sees_every_card_that_changes_units() {
        // Prism, Neo Upper and Luminous Energy, Meganium (Wild Growth).
        for (set, number) in [("BLK", "86"), ("TEF", "162"), ("TWM", "226"), ("MEG", "10")] {
            let c = print(set, number);
            assert!(changes_units(c), "{set} {number}");
            assert!(!absent(&[c]).unit_changers, "{set} {number}");
        }
        // One unit per printed type: Basic Fire Energy, Mist Energy, Bayleef.
        for (set, number) in [("SVE", "2"), ("TEF", "161"), ("MEG", "9")] {
            assert!(
                absent(&[print(set, number)]).unit_changers,
                "{set} {number}"
            );
        }
    }

    /// Each card with a Retreat Cost source of `is_retreat_source` clears `retreat_sources` on its
    /// own; Air Balloon, Skyliner and N's Castle are not among them (`retreat_cost` always checks
    /// those).
    #[test]
    fn absent_sees_every_retreat_source() {
        // Magnetic Metal, Archaludon, Rescue Board, Gravity Gemstone, Paradise Resort, Toedscruel,
        // Zoroark, Agile Charmander, Wimpod, Ariados, Mega Chandelure ex, Rillaboom (Drum Beating).
        for (set, number) in [
            ("CRI", "85"),
            ("SCR", "107"),
            ("TEF", "159"),
            ("SCR", "137"),
            ("PR-SV", "45"),
            ("JTG", "89"),
            ("30C", "96"),
            ("PFL", "11"),
            ("DLR", "10"),
            ("TWM", "5"),
            ("PBL", "38"),
            ("TWM", "16"),
        ] {
            let c = print(set, number);
            assert!(!absent(&[c]).retreat_sources, "{set} {number}");
        }
        for (set, number) in [("SVE", "2"), ("TEF", "161"), ("ASC", "20")] {
            assert!(absent(&[print(set, number)]).retreat_sources);
        }
    }

    #[test]
    fn two_flutter_manes_both_keep_their_abilities() {
        let mane = print("TEF", "78");
        let s = state_with(Some(mane), Some(mane));
        assert!(abilities_on(&s, 0, Slot::Active));
        assert!(abilities_on(&s, 1, Slot::Active));
    }

    #[test]
    fn one_flutter_mane_turns_off_the_other_active() {
        let (mane, kangaskhan) = (print("TEF", "78"), print("MEG", "104"));
        let s = state_with(Some(mane), Some(kangaskhan));
        assert!(abilities_on(&s, 0, Slot::Active));
        assert!(!abilities_on(&s, 1, Slot::Active));
    }
}
