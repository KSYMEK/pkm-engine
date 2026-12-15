//! Card effect programs. Data only: each normalized effect text from
//! `data/cards.json` maps to a list of operations that `rules/effect/` runs in order.

use std::collections::{BTreeMap, HashMap};
use std::sync::LazyLock;

use crate::cards::{CardId, EnergyType, all_cards};
use crate::state::Special;
use crate::templates::{ability_template, template, template_key};

mod abilities;
mod attacks;
mod energy;
mod stadiums;
mod tools;
mod trainers;

/// Whose cards an operation touches, relative to the effect's owner.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Who {
    Me,
    Opp,
    Both,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Zone {
    Deck,
    Discard,
    Hand,
}

/// Which cards a search or a condition accepts.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Filter {
    /// A Pokémon card that prints an Ability with this name (Hide 'n' Sneak in the discard pile).
    AbilityNamed(&'static str),
    /// Fits if any of the filters fits (Bug Catching Set, Traverse Time).
    AnyOf(&'static [Filter]),
    /// Fits if all of the filters fit.
    AllOf(&'static [Filter]),
    Pokemon,
    BasicPokemon,
    BasicPokemonMaxHp(u16),
    BasicPokemonOfType(EnergyType),
    PokemonNoRuleBox,
    Stage1,
    Stage2,
    /// A Stage 1 or Stage 2 Pokémon.
    Evolution,
    BasicEnergy,
    PokemonOrBasicEnergy,
    /// A Pokémon without a Rule Box (`PokemonNoRuleBox`) or a Basic Energy card (Lana's Aid).
    PokemonNoRuleBoxOrBasicEnergy,
    Supporter,
    Trainer,
    Any,
    /// An Item card only: since April 2023 a Pokémon Tool is its own Trainer type, not an Item.
    Item,
    Tool,
    Stadium,
    BasicEnergyOfType(EnergyType),
    /// Any Energy card, Basic or Special.
    Energy,
    SpecialEnergy,
    PokemonEx,
    /// An Energy card (Basic or Special) that provides this type.
    EnergyOfType(EnergyType),
    /// A Stage 1 or Stage 2 Pokémon of this type.
    EvolutionOfType(EnergyType),
    /// An Energy card that provides either type.
    EnergyOfEither(EnergyType, EnergyType),
    /// A Mega Evolution Pokémon ex of this type.
    MegaExOfType(EnergyType),
    BasicPokemonEx,
    /// A Pokémon that prints an Ability (whether it works is the caller's check).
    PokemonWithAbility,
    PokemonOfType(EnergyType),
    /// A card whose name starts with this prefix ("Steven's ").
    NamePrefix(&'static str),
    /// A Pokémon Tool card or a Special Energy card.
    ToolOrSpecialEnergy,
    /// A Pokémon card whose printed HP is at most this (Fan Call).
    PokemonMaxHp(u16),
    /// A card with this subtype ("Tera").
    HasSubtype(&'static str),
    /// A Pokémon card that prints no Ability (Salvatore).
    PokemonNoAbility,
    /// A card with this text in its name (`contains`: "Ogerpon").
    NameContains(&'static str),
    /// A card without this subtype ("MEGA").
    NotSubtype(&'static str),
    /// A Pokémon in play with a Special Energy attached (`passive::fits_mon` only; no card
    /// has it, Carracosta).
    WithSpecialEnergy,
    /// A Pokémon card whose printed Resistance is this type (Boldore's Smack Down).
    ResistanceTo(EnergyType),
    /// A Pokémon card that prints an attack with this name (Dartrix's United Wings).
    HasAttack(&'static str),
    /// A Pokémon card of a type that a Basic Energy attached to this Pokémon provides. `fits`
    /// can't see the board, so a search reads the types itself (`deck::options`; Alcremie).
    OfThisEnergyTypes,
}

/// Which Pokémon in play an operation may pick, relative to the effect's owner.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target {
    /// The effect's own Pokémon (an attack's: the attacking Pokémon wherever it is now; an
    /// Ability's: its slot; `effect::source_slot`). Never a choice.
    This,
    OppActive,
    OppAny,
    OppBench,
    /// The opponent's Benched Pokémon ex.
    OppBenchEx,
    MyAny,
    MyBench,
    MyStage2,
    /// The owner's Benched Pokémon of this type.
    MyBenchOfType(EnergyType),
    /// Both Active Pokémon. Only `Count` uses it, never a choice.
    BothActive,
    /// The owner's Active Pokémon.
    MyActive,
    /// The owner's Benched Pokémon whose name starts with this prefix ("Ethan's ").
    MyBenchNamed(&'static str),
    /// The owner's Benched Pokémon of this type, except the ones with exactly this name.
    MyBenchOfTypeExcept(EnergyType, &'static str),
    /// The owner's Basic Pokémon in play (Active or Bench): a stack of one Basic card.
    MyBasic,
    /// The opponent's Pokémon that attacked this turn, wherever it is now (`attacked_turn`;
    /// `effect::attacker_slot`). For damage reactions. Never a choice.
    Attacker,
    /// Both players' Pokémon, mine first. Only `DiscardTools` and counts use it.
    Any,
    // The opponent's damaged Pokémon.
    /// The opponent's Pokémon with damage on them.
    OppAnyDamaged,
    /// The opponent's Benched Pokémon with damage on them.
    OppBenchDamaged,
    /// The owner's Mega Evolution Pokémon ex (Active or Bench).
    MyMegaEx,
    /// The owner's Pokémon (Active or Bench) with at most this much HP left.
    MyHpAtMost(u16),
    /// The owner's Pokémon (Active or Bench) of this type (`passive::types`).
    MyAnyOfType(EnergyType),
    /// The owner's Pokémon (Active or Bench) whose name starts with this prefix ("Marnie's ").
    MyNamed(&'static str),
    /// The opponent's Benched Basic Pokémon (Lisia's Appeal).
    OppBenchBasic,
    /// The owner's Pokémon (Active or Bench) with a Tool of exactly this name attached, one of two
    /// too (Mega Rayquaza Cap's Delta Gift).
    MyWithTool(&'static str),
    /// The owner's Pokémon (Active or Bench) of either type (`passive::types`; Steven's Metagross ex).
    MyAnyOfEither(EnergyType, EnergyType),
    /// The owner's Pokémon (Active or Bench) with this subtype ("Future", "Tera").
    MySubtype(&'static str),
    /// The owner's Pokémon (Active or Bench) whose name is exactly one of the two names, so
    /// "Electivire ex" is not "Electivire" (Magmortar's Buddy Boost).
    MyNamedEither(&'static str, &'static str),
    /// The owner's Evolution Pokémon (Stage 1 or Stage 2; Active or Bench; Dachsbun ex).
    MyEvolution,
    /// The opponent's Benched Pokémon with at most this much HP remaining (max HP minus damage;
    /// Ledian).
    OppBenchHpAtMost(u16),
    /// The owner's Benched Pokémon with damage counters on them.
    MyBenchDamaged,
    /// The owner's Benched Pokémon whose top card has this subtype ("Ancient").
    MyBenchSubtype(&'static str),
    /// The opponent's Active Pokémon when it plays as a Basic Pokémon (`KnockOut` only).
    OppActiveBasic,
    /// The opponent's Pokémon (Active or Bench) with exactly this many damage counters.
    OppCounters(u8),
    /// The opponent's Pokémon ex (Active or Bench).
    OppAnyEx,
    /// The opponent's Pokémon (Active or Bench) with a Special Energy attached (Mandibuzz).
    OppWithSpecialEnergy,
    /// The Pokémon of both players with the least HP left (max HP minus damage), ties all
    /// included, except the owner's Active Pokémon (the attacker: `KnockOutChosen`, Inteleon's
    /// Bring Down). Only for an attack.
    LeastHpRemaining,
}

/// What a turn marker on a Pokémon does during the turn it applies (`state::Marker`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MarkerKind {
    /// It can't attack.
    CantAttack,
    /// It can't use the attack with this name.
    CantUseAttack(&'static str),
    /// It can't retreat (Switch and Gust still move it).
    CantRetreat,
    /// It takes this much less attack damage, after Weakness and Resistance.
    TakesLess(u16),
    /// Its attacks do this much less damage to the Active, before Weakness and Resistance.
    DealsLess(u16),
    /// No attack damage reaches it (only from attackers passing the filter, when there is one).
    PreventDamage(Option<Filter>),
    /// The opponent's attack effects don't reach it (`damage::shielded`); damage is no effect.
    PreventEffects,
    /// When it tries to attack, its owner flips a coin; on tails the attack doesn't happen.
    AttackFlip,
    // Next-turn markers (`damage::deal_attack_damage`, `passive::damage_taken`).
    /// Its attacks do this much more damage to the Active, before Weakness and Resistance.
    DealsMore(u16),
    /// Like `DealsMore`, only for its attack with this name.
    AttackDealsMore(&'static str, u16),
    /// It takes this much more attack damage, after Weakness and Resistance (step 4, first).
    TakesMore(u16),
    /// When an attack damages it, this many damage counters go on the Attacking Pokémon.
    Retaliate(u8),
    /// Attack damage of at most this much, after every modifier (the last check of step 4), is
    /// prevented.
    PreventDamageUpTo(u16),
    /// Attacks of the opponent's Pokémon ex do no damage to it and have no effect on it
    /// (`passive::damage_taken`, `damage::shielded`).
    SafeFromEx,
    /// It takes this much less attack damage from attackers passing the filter, after Weakness and
    /// Resistance (Bronzong's Metal Block; `passive::damage_taken`).
    TakesLessFrom(u16, Filter),
    /// Its attacks cost this many Colorless more and its Retreat Cost is this much more (Rillaboom's
    /// Drum Beating; `passive::attack_cost`, `passive::retreat_cost`).
    AttackAndRetreatCostMore(u8),
    /// It has no Weakness (`passive::weakness`).
    NoWeakness,
    /// It is Knocked Out at the end of the turn the marker applies to (Pinsir's Slow Crunch;
    /// `marker::knock_out_at_end`).
    KnockOutAtEnd,
    /// No attack damage reaches it from a Basic Pokémon in play (fossils included) AND a type
    /// other than Colorless, so a fossil, Colorless in play, is never stopped (Terapagos ex's
    /// Crown Opal; `passive::damage_taken`).
    PreventDamageFromBasicNonColorless,
    /// Its Weakness is this type (`passive::weakness`; a defender effect, Pikachu's Overwriting Bolt).
    WeaknessIs(EnergyType),
    /// Energy cards can't be attached from the hand to it, by the owner's attachment for the turn
    /// or by an effect (`energy::hand_attach_blocked`; Glimmora, Trevenant's Cursed Roots).
    NoEnergyFromHand,
    /// It and every card on it are discarded at the end of the turn the marker applies to, with
    /// no Knock Out and no Prize card (Jynx's Intense Kiss; `marker::knock_out_at_end`).
    DiscardAtEnd,
    /// It gets this many damage counters at the end of the turn the marker applies to; a Knock Out
    /// is resolved by the Checkup (Glaceon's Permeating Chill; `marker::knock_out_at_end`).
    CountersAtEnd(u8),
    /// When attack damage Knocks it Out during the turn the marker applies to, its attacker takes
    /// this many more Prize cards (Ribombee's Plentiful Pollen; `knockout::prizes_for`).
    ExtraPrizes(u8),
    /// When it tries to attack, its owner flips 2 coins; any tails and the attack doesn't happen
    /// (Octillery's Jet of Ink; `attack::begin_attack`).
    AttackFlipBoth,
    /// When an Energy card is attached to it from its owner's hand, the turn ends (Hypno's
    /// Daydream; `effect::attach_from_hand`).
    HandAttachEndsTurn,
    /// When an attack damages it, damage counters equal to the damage done go on the Attacking
    /// Pokémon (Zamazenta's Strong Bash; `damage::react`).
    RetaliateEqual,
    /// Damage from attackers passing the second filter to every Pokémon of its owner passing the
    /// first is prevented while it is Active (Miraidon's C.O.D.E.: Protect;
    /// `passive::damage_taken`).
    TeamPreventFrom(Filter, Filter),
    /// No attack damage reaches it from a Burned attacker (Heatran's Lava Wall;
    /// `passive::damage_taken`).
    PreventDamageFromBurned,
    /// When an Energy card is attached to it from its owner's hand, this many damage counters go
    /// on it (Pachirisu's Mega Static; `effect::attach_from_hand`).
    HandAttachCounters(u8),
}

/// When a marker applies: "during your opponent's next turn" (turn + 1) or "during your next
/// turn" (turn + 2).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum When {
    OppNext,
    MyNext,
    /// During this turn (Feraligatr's Torrential Pump).
    ThisTurn,
}

/// What an attack's damage is not affected by (`Op::Ignore`); "effects on your opponent's Active
/// Pokémon" are the whole defender's side, `passive::damage_taken` (markers, Abilities, Tool,
/// Stadium).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Ignore {
    Resistance,
    WeaknessResistance,
    DefenderEffects,
    All,
    /// Only Weakness: Resistance still applies (Chi-Yu's Whirling Envy).
    Weakness,
}

/// Something an attack counts, to multiply or add damage (`Op::Times`, `Op::BonusPer`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Count {
    /// Benched Pokémon of `Who`.
    Benched(Who),
    /// Pokémon in play (Active and Bench) of `Who`.
    InPlay(Who),
    /// Damage counters (damage / 10) on the Pokémon of `Target`.
    DamageCounters(Target),
    /// Units of Energy attached to the Pokémon of `Target` (`energy::count`): an Energy card
    /// passing the filter adds the units it provides there (Meganium's Wild Growth makes a Basic
    /// Grass Energy 2). `EnergyOfType(t)` counts a unit that can pay `t`, also when it pays every
    /// type (Prism Energy on a Basic Pokémon).
    Energy(Target, Filter),
    /// Prize cards `Who` has taken.
    PrizesTaken(Who),
    /// Pokémon ex the opponent has in play.
    OppExInPlay,
    /// Cards in `Who`'s hand.
    Hand(Who),
    /// Cards passing the filter in a zone of `Who`.
    InZone(Who, Zone, Filter),
    /// Pokémon Tools attached to the Pokémon of `Who`, two on one Pokémon count as two (counted
    /// even under Jamming Tower).
    Tools(Who),
    /// Cards named like the played Trainer in the owner's discard pile, not counting the played one.
    OtherCopiesInDiscard,
    // Counts of Pokémon and Prize cards (`rules/effect/conditions.rs`).
    /// Pokémon of the target with damage on them.
    Damaged(Target),
    /// Pokémon of the target passing the filter (a type filter reads `passive::types`).
    Pokemon(Target, Filter),
    /// Prize cards `Who` still has.
    PrizesLeft(Who),
    // Damage counts (`rules/effect/conditions.rs`).
    /// The opponent's Active Pokémon's Retreat Cost (`passive::retreat_cost`).
    OppRetreatCost,
    /// Special Conditions on the opponent's Active Pokémon (0-3: Poisoned, Burned, and one of
    /// Asleep, Confused, Paralyzed).
    OppActiveConditions,
    /// The owner's Pokémon in play with an attack named like the frame's attack.
    WithThisAttack,
    /// Pokémon of the target with at least one attached Energy card passing the filter.
    HasEnergy(Target, Filter),
    /// Prize cards the opponent took during their last turn (`State::prizes_taken_last`).
    OppPrizesTakenLastTurn,
    /// The owner's Benched Pokémon whose maximum HP (`passive::max_hp`) is exactly this.
    BenchedWithMaxHp(u16),
    /// Damage the effect's Pokémon took from attacks during the opponent's last turn
    /// (`InPlay::attack_damage_turn`).
    DamageTakenLastTurn,
    /// The owner's Pokémon in play with damage counters and this text in their name (`contains` is
    /// deliberate: "has Tauros in its name" counts Paldean Tauros too).
    DamagedNamed(&'static str),
    /// The owner's Pokémon in play with this text in their name ("Tauros").
    InPlayNamed(&'static str),
    /// Different types of Basic Energy among the Basic Energy cards attached to the Pokémon of
    /// the target (cards, not units: Special Energy do not count, Wild Growth changes nothing).
    BasicEnergyTypes(Target),
    /// What the frame's last `DiscardUpTo` / `MayDiscardEnergy..` discarded (`EffectFrame.times`;
    /// Wugtrio ex's Tricolor Pump).
    DiscardedThisAttack,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cond {
    /// Every Pokémon of the owner in play passes the filter.
    AllInPlay(Filter),
    /// A Pokémon of the owner whose name starts with the prefix was Knocked Out during the
    /// opponent's last turn (`State::ko_cards_last`).
    KoNamedLastTurn(&'static str),
    /// The owner's Active Pokémon passes the filter.
    ActiveIs(Filter),
    /// The effect's Pokémon has an attached card passing the filter (Team Rocket's Energy).
    ThisHasEnergyCard(Filter),
    /// The count is at least `n`.
    CountAtLeast(Count, u8),
    /// The owner has at least this many cards in hand besides the played card.
    OtherCardsInHand(u8),
    InZone(Zone, Filter),
    OppHasBench,
    MyHasBench,
    MyBenchSpace,
    MorePrizesThanOpp,
    MyStage2InPlay,
    /// One of the owner's Pokémon was Knocked Out during the opponent's last turn.
    KoDuringOppLastTurn,
    /// The effect's Pokémon has a unit of Energy that can pay this type (`energy::count`).
    ThisHasEnergy(EnergyType),
    OppActiveIsEx,
    OppPokemonHasEnergy,
    MyPokemonHasDamage,
    DeckNotEmpty,
    /// The Ability's Pokémon is in the Active Spot (an attack's Pokémon always is).
    ThisIsActive,
    /// The target has at least one Pokémon to pick.
    HasTarget(Target),
    /// One of the owner's Pokémon has an attached Energy card passing the filter.
    MyPokemonHasEnergy(Filter),
    /// The owner has a Tera Pokémon in play (Active or Benched).
    MyTeraInPlay,
    /// One of the owner's Pokémon in play passes the filter.
    InPlay(Filter),
    /// A Stadium is in play (either player's).
    StadiumInPlay,
    /// One of the owner's Pokémon was Knocked Out by damage from an attack during the opponent's
    /// last turn (`State::ko_by_attack_last`).
    KoByAttackLastTurn,
    /// The opponent has at most this many Prize cards left.
    OppPrizesAtMost(u8),
    /// The owner's hand has at least this many cards named like the played Trainer, itself included.
    CopiesInHand(u8),
    /// A Pokémon of the opponent has a Pokémon Tool or Special Energy attached, or a Stadium is in play.
    OppToolSpecialOrStadium,
    /// The opponent has at most this many cards in hand.
    OppHandAtMost(u8),
    /// The Pokémon whose attack runs has a Pokémon Tool attached.
    ThisHasTool,
    /// The opponent's Active Pokémon has a Pokémon Tool attached.
    OppActiveHasTool,
    /// The Stadium in play is the owner's.
    MyStadiumInPlay,
    /// Some Pokémon (either player's) has a Pokémon Tool attached.
    ToolInPlay,
    /// A Pokémon of the opponent has an attached card passing the filter.
    OppPokemonHasEnergyOf(Filter),
    /// Rare Candy can be used: not the owner's first turn, and a Stage 2 in the hand evolves from
    /// one of their Basic Pokémon in play put into play before this turn (`effect::candy_slots`).
    RareCandyTarget,
    /// The owner's Active Pokémon has at least this many units of Energy attached (`energy::count`).
    ActiveEnergyAtLeast(u8),
    /// The Supporter the current player played from the hand this turn has this text in its name.
    SupporterPlayed(&'static str),
    /// The attacker has at least this many units of Energy more than its attack costs (the
    /// frame's attack, `passive::attack_cost`). Energy counts in units, like `Count::Energy`.
    ExtraEnergy(u8),
    // Conditions on counts and on the opponent's Active Pokémon (`rules/effect/conditions.rs`).
    /// `count(..) <= n`.
    CountAtMost(Count, u8),
    /// The opponent's Active Pokémon passes the filter (a type filter reads `passive::types`).
    OppActiveFits(Filter),
    /// The opponent's Active Pokémon has this Special Condition (`None`: any of the five).
    OppActiveAffected(Option<Special>),
    /// This Pokémon and the opponent's Active have the same amount of Energy attached.
    SameEnergyAsOppActive,
    /// This Pokémon has more Energy attached than the opponent's Active.
    MoreEnergyThanOppActive,
    /// Both players' hands hold the same number of cards.
    SameHandSize,
    // "You may ..." attacks.
    /// The player answered Yes to this frame's `MayFor`.
    MayYes,
    /// This Pokémon moved from the Bench to the Active Spot this turn (`InPlay::to_active_turn`).
    ThisMovedToActiveThisTurn,
    /// Some Pokémon of the owner in play shares a type (`passive::types`) with some Pokémon of the
    /// opponent in play.
    SharedTypeInPlay,
    /// The owner's first turn: turn 1 for the first player, turn 2 for the second.
    MyFirstTurn,
    /// The owner's Active Pokémon prints an Ability with this name and its Abilities work
    /// (`passive::abilities_on`).
    ActiveHasWorkingAbility(&'static str),
    /// The owner's Active Pokémon is this type in play (`passive::types`).
    ActiveOfType(EnergyType),
    /// One of the owner's evolved Pokémon passes the filter (`Op::Devolve` has a Pokémon to pick).
    HasEvolved(Filter),
    /// This frame's attach ops put Energy on the owner's Active Pokémon (`EffectFrame.attached`).
    AttachedToActive,
    /// A Pokémon of the target is damaged (or with `true` also ill). An effect that stops
    /// healing (Life-Locked) is not asked: the heal is played and does nothing.
    HasHealTarget(Target, bool),
    /// One of the owner's Basic Pokémon may evolve now: not the owner's first turn, and not put
    /// into play this turn.
    MyBasicMayEvolve,
    /// The Stadium in play is the opponent's.
    OppStadiumInPlay,
    /// The owner did not go first (Call Bell, with `MyFirstTurn`).
    WentSecond,
    /// Some Pokémon of the opponent has a Tool or a Special Energy attached (Ruffian).
    OppPokemonHasToolOrSpecial,
    /// A Pokémon of the owner whose name starts with the prefix was Knocked Out by damage from an
    /// attack during the opponent's last turn (`State::ko_attack_cards_last`).
    KoNamedByAttackLastTurn(&'static str),
    /// The effect's Pokémon had damage healed during this turn (`InPlay::healed_turn`).
    ThisHealedThisTurn,
    /// The Supporter the current player played from the hand this turn has this subtype ("Ancient").
    SupporterPlayedSubtype(&'static str),
    /// The owner has at most `count` cards in hand.
    HandAtMostCount(Count),
    /// One of the owner's Pokémon used an attack with this name during the owner's last turn
    /// (`State::attack_names_last`): not one it copied, nor one a coin stopped.
    UsedAttackLastTurn(&'static str),
    /// Not the owner's first turn (Grimsley's Move; the opposite of `MyFirstTurn`).
    NotMyFirstTurn,
    /// The Stadium in play (either player's) has this text in its name ("Legendary").
    StadiumNamed(&'static str),
    /// The effect's Pokémon has this Special Condition (`None`: any of the five).
    ThisAffected(Option<Special>),
    /// The owner's Pokémon that the attack damaged in the Active Spot had, then, a Weakness
    /// (`passive::weakness`, its effects included) to the Attacking Pokémon's type, whether or
    /// not the attack applied Weakness (`InPlay::hit_weak`; Adversity Policy). The Attacking
    /// Pokémon may have moved since.
    HitForWeakness,
    /// The owner's Pokémon that the attack damaged in the Active Spot took at least this much
    /// damage from that one attack (`InPlay::hit_damage`; Tremendous Bomb).
    HitForAtLeast(u16),
    /// A card in the owner's hand evolves from the Pokémon of the effect (Phantump).
    HandEvolvesThis,
    /// Every condition holds.
    All(&'static [Cond]),
    /// The owner has a Benched Pokémon and every one of them has damage counters.
    AllBenchDamaged,
    /// The frame's attack has added bonus damage (`EffectFrame.bonus` > 0), after a coin or a
    /// condition (Floragato's Magical Leaf).
    BonusAdded,
    /// Another Pokémon of the owner, whose top card passes the filter, used an attack during the
    /// owner's last turn, also one that left play since (`State::attacker_last`). Not this Pokémon
    /// (`InPlay::used_attacks`).
    OtherAttackedLastTurn(Filter),
    /// At least one of the conditions holds.
    AnyOf(&'static [Cond]),
    /// The effect's Pokémon evolved this turn from a card with this name (the card under its top
    /// card; Rare Candy from a Basic is not "evolved from" the Stage 1 it skipped).
    ThisEvolvedFrom(&'static str),
    /// The opponent's Active Pokémon has damage at least its max HP (`passive::knocked_out`):
    /// after `AttackDamage`, before the Knock Out is resolved.
    OppActiveKnockedOut,
    /// The Ability's Pokémon is on the Bench.
    ThisOnBench,
    /// A Pokémon of the owner other than the Ability's own has an attached Energy card passing
    /// the filter.
    OtherPokemonHasEnergy(Filter),
    /// The effect's Pokémon has at most this much HP left (max HP minus damage; Pidove, Weavile).
    ThisHpAtMost(u16),
    /// An earlier `DiscardAttached` of this frame discarded a Pokémon Tool (N's Joltik).
    DiscardedTool,
    /// The frame's `times` (the heads of the last coin op) is between the two numbers, both
    /// included. No coin flipped yet reads as 0 heads.
    HeadsBetween(u8, u8),
    /// One of the opponent's Pokémon in play is evolved (Archeops's Ancient Wing).
    OppHasEvolved,
    /// The opponent has a face-down Prize card (`PlayerState::face_down_prizes`; Team Rocket's
    /// Bother-Bot).
    OppHasFaceDownPrize,
    /// One of the owner's Benched Pokémon has an Energy that may go onto their Active
    /// (`energy::can_attach`: Team Rocket's Energy only onto a Team Rocket's Pokémon; N's Plan).
    BenchEnergyFitsActive,
    /// The owner's hand has an Energy card that may go onto their Active (`energy::can_attach`;
    /// Larry's Komala).
    HandEnergyFitsActive,
    /// The effect's Pokémon itself used an attack with this name during the owner's last turn
    /// (`InPlay::used_attacks`): "if this Pokémon used ...".
    ThisUsedAttackLastTurn(&'static str),
    /// A Pokémon of the target can get damage counters from this effect (none shielded or under
    /// Battle Cage; `targets::reachable_counters`). Re-Brew stops on it: no counter, no shuffle.
    CountersReach(Target),
    /// The Attacking Pokémon (`effect::attacker_slot`: also after it moved to the Bench) passes
    /// the filter (Tremendous Bomb).
    AttackerFits(Filter),
}

/// Where found cards go. `Held` keeps them in the effect frame for a later operation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dest {
    Hand,
    Bench,
    Held,
    /// Attached to the Pokémon whose Ability runs (`HeldSearch` only).
    AttachThis,
    /// The discard pile of the owner (`HeldSearch`) or of the opponent (`FromOppHand`).
    Discard,
    /// Under the opponent's deck (`FromOppHand` only).
    DeckBottom,
    /// On the opponent's Bench, as a new Basic Pokémon (`FromOppHand` only).
    OppBench,
    /// Into the opponent's deck, which is shuffled (`FromOppHand` only).
    DeckShuffle,
    /// In place of the top card of the Pokémon whose effect runs (damage, Energy, Tool,
    /// conditions, markers and turns in play stay); the old card goes into the deck (`Search`
    /// only; Ditto's Surprisingly Transform, Palafin's Zero to Hero).
    SwapThis,
}

/// One step of an effect program.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Op {
    /// Leading op: the Supporter may be played on the first player's first turn. Runs as nothing.
    FirstTurnSupporter,
    /// Choice (`LockOppAttack`): one attack of the opponent's Active, `Attack(i)`; it can't use it
    /// during their next turn. No decision when their Active is shielded from attack effects
    /// (Torment).
    LockOppAttack,
    /// `n` damage counters on each Pokémon of `target` (`OppAny`) that `counters_blocked` allows,
    /// one Counters event each (Matcha Spin).
    CountersEach {
        n: u8,
        target: Target,
    },
    /// Choice (`DiscardFromHand`): up to `max` hand cards passing the filter, `Done` once `min` (the
    /// printed floor; "up to" is 0, raised by its source: `rules::effect::floor`) are discarded;
    /// `max: u8::MAX` is "any number". When it ends, the frame's `times` is the number discarded
    /// (Gwynn, Rocket Feathers).
    DiscardUpTo {
        max: u8,
        min: u8,
        filter: Filter,
    },
    /// The owner draws `n` cards for each card the frame's `times` counts (none when it is unset).
    DrawTimes(u8),
    /// The held cards go to the owner's discard pile, a public Discard each (Explorer's Guidance).
    HeldToDiscard,
    /// Heals this much from the Pokémon `AttachFromHand` attached to (`EffectFrame::attached`);
    /// nothing when it attached nothing (Ripening Charge).
    HealAttached(u16),
    /// Play condition. Only leading `Require`s are allowed; they are checked before the effect starts.
    Require(Cond),
    /// The owner discards exactly this many cards passing the filter from hand, one choice at a
    /// time (Ultra Ball, Trade).
    DiscardFromHand {
        count: u8,
        filter: Filter,
    },
    /// Up to `max` matching cards, one choice at a time. `distinct_types`: no two with the same
    /// energy type. `up_to` ("up to", "a card" of a named kind): a deck search for a named kind
    /// may stop early (`Done`); any other search may once the floor of its source is taken
    /// (`floor`; at least 1 with `Filter::Any`). Without `up_to`, every card it can take is taken
    /// ("search your deck for 2 cards").
    Search {
        zone: Zone,
        filter: Filter,
        max: u8,
        dest: Dest,
        distinct_types: bool,
        up_to: bool,
    },
    /// The top `n` cards of the owner's deck go to the frame's `held`; the owner alone sees them
    /// (a private Reveal each).
    LookTop(u8),
    /// Choice: up to `max` held cards passing the filter go to `dest` (`Hand`, `AttachThis`); `Done`
    /// ends early, for any card (`Filter::Any`) once the floor of the source is taken (`floor`:
    /// Hassel takes at least 1). A public Reveal when the text says "reveal".
    HeldSearch {
        filter: Filter,
        max: u8,
        dest: Dest,
    },
    /// The held cards are shuffled and go under the deck.
    HeldToDeckBottom,
    /// The held cards go back into the deck (a `ShuffleDeck` follows). With none, that
    /// `ShuffleDeck` is skipped unless the program searched the deck (`deck::skip_empty_shuffle`).
    HeldIntoDeck,
    /// Up to one deck card per filter, into the hand.
    SearchEach(&'static [Filter]),
    HeldOneToHand,
    HeldAttachTo(Target),
    /// Choice: a held card passing the filter (it stays held, remembered in `discarded`), then
    /// the Pokémon of `target` it is attached to; repeat, `Done` between pairs (Metal Maker), up to
    /// `max` pairs (Waitress: 1). A Knocked Out Pokémon's public cards: `Done` once the floor is
    /// attached (`floor`; Heavy Baton).
    HeldAttachAny {
        filter: Filter,
        target: Target,
        max: u8,
    },
    /// The rest of the program runs only if the condition holds.
    StopUnless(Cond),
    /// Attach up to `max` cards from the discard pile to one Pokémon; `Done` once `min` (the printed
    /// floor, raised by its source: `floor`) are attached.
    AttachFromDiscard {
        max: u8,
        min: u8,
        filter: Filter,
        target: Target,
    },
    /// Attach up to `max` cards from the hand to one Pokémon; `Done` once `min` (`floor`) are
    /// attached. With
    /// `Target::This` there is no Pokémon to choose. Not the turn's Energy attachment.
    AttachFromHand {
        max: u8,
        min: u8,
        filter: Filter,
        target: Target,
    },
    /// Up to `targets` different Pokémon of `target`, each with one card from `zone` (the discard
    /// pile, or the hidden deck: `Done` always offered) passing `filter`: a Pokémon, then its card.
    AttachToEach {
        targets: u8,
        /// `Done` is offered once this many Pokémon got a card (`floor`: "up to" is 0; "each" is
        /// `targets`, so it goes on while a Pokémon and a card are left).
        min: u8,
        filter: Filter,
        target: Target,
        zone: Zone,
    },
    /// Choice: the owner discards Benched Pokémon (with everything on them) until the Bench fits
    /// `bench_limit`. Not a Knock Out.
    DiscardBenchToLimit,
    /// The Stadium in play goes to its owner's discard pile; its owner then fits their Bench to
    /// the new limit.
    DiscardStadium,
    ShuffleDeck,
    ShuffleHandIntoDeck(Who),
    Draw(Who, u8),
    /// The owner draws `count` cards, or `bonus` with exactly `prizes` Prize cards left.
    DrawPrizeBonus {
        count: u8,
        prizes: u8,
        bonus: u8,
    },
    Gust,
    /// Choice: switch the owner's Active with one of `target` (no `Done`).
    SwitchMine(Target),
    /// Choice: switch the owner's Active with a Benched Pokémon, or `Done`.
    MaySwitchMine,
    /// Choice answered by the opponent: their new Active, from their own Bench.
    OppChoosesNewActive,
    /// A marker on `target` (`This`, or `OppActive`: the Defending Pokémon) for the turn `when`
    /// names. Goes through `marker::place`.
    Mark {
        target: Target,
        kind: MarkerKind,
        when: When,
    },
    /// This Pokémon can't use the frame's attack (by name) during the owner's next turn.
    LockThisAttack,
    /// Bonus op: the frame's attack damage is not affected by this (`EffectFrame.ignore`).
    Ignore(Ignore),
    /// The owner's attacks this turn do `n` more damage to the opponent's Active Pokémon ex.
    ExAttackBonus(u16),
    /// Flip a coin; tails stops the rest of the program.
    FlipOrStop,
    /// Flip a coin; heads stops the rest of the program ("If tails, ...").
    FlipOrStopOnHeads,
    /// Choice: an Energy card passing the filter from one of `target` (the opponent's Active
    /// needs no Pokémon choice).
    DiscardEnergyFrom(Target, Filter),
    LookTopTakeOne(u8),
    /// The printed damage of the frame's attack plus the frame's bonus, to the opponent's Active.
    /// Every attack program has exactly one, after its pre-damage ops (bonus ops, `FlipOrStop`,
    /// `Gust`).
    AttackDamage,
    /// Bonus op: `n` more attack damage when the condition holds.
    BonusDamage(u16, Cond),
    /// Bonus op: flip until tails, `n` more attack damage per heads.
    FlipUntilTailsBonus(u16),
    /// Bonus op: the printed damage counts once per `count`.
    Times(Count),
    /// Bonus op: `n` more attack damage per `count`.
    BonusPer(u16, Count),
    /// Bonus op, a choice: the owner discards any amount of Energy passing the filter from their
    /// Pokémon, one at a time (a Pokémon, then a card; `Done` ends); the printed damage counts
    /// once per card discarded.
    MayDiscardEnergyFromMine(Filter),
    /// Bonus op: `n` more attack damage.
    AddDamage(u16),
    /// Bonus op: flip `coins` coins (all of them), `per` more attack damage per heads.
    FlipCoins {
        coins: u8,
        per: u16,
    },
    /// Bonus op: flip `n` coins (all of them); the printed damage counts once per heads.
    FlipCoinsTimes(u8),
    /// Bonus op: flip until tails; the printed damage counts once per heads.
    FlipUntilTailsTimes,
    /// `amount` damage to each Pokémon of `target`: `This`, `MyBench` and `MyNamed` hurt the owner's
    /// own side (no Weakness, Resistance or modifiers); `OppBench` and `OppAny` hit the opponent's
    /// (the Active takes Weakness and Resistance, a Benched Pokémon neither).
    DamageEach {
        amount: u16,
        target: Target,
    },
    /// `amount` damage to each of `targets` different Pokémon the player picks (all of them when
    /// fewer are available; no `Done`). No Weakness or Resistance for the Benched.
    DamageTo {
        amount: u16,
        targets: u8,
        target: Target,
    },
    /// Discard every Energy from the owner's Active Pokémon.
    DiscardAllEnergyThis,
    /// Bonus op: "you may discard `count` <type> Energy from this Pokémon and have this attack do
    /// `bonus` more damage". Choice Yes / Done; Yes discards the first ones attached until their
    /// units reach `count` (`effect::units_of`: Neo Upper Energy on a Stage 2 is 2) and adds
    /// `bonus`. Asked only when the attacker has `count` units of them, except for a copied
    /// attack, which may take the bonus with fewer, even none (official Q&A ruling, Rulings
    /// Compendium #2352: Slowking copying Metagross's Metallic Hammer).
    MayDiscardEnergyForBonus {
        energy: EnergyType,
        count: u8,
        bonus: u16,
    },
    PlaceCounters(u8, Target),
    /// Choice: damage counters move from one Pokémon to another one. `repeat`: any number of
    /// moves, `Done` any time between them (Alakazam's Strange Hacking). `max: u8::MAX` with
    /// `repeat: false` moves all the counters of the source (Team Rocket's Wobbuffet).
    MoveCounters {
        max: u8,
        from: Target,
        to: Target,
        repeat: bool,
    },
    Inflict(Special, Target),
    /// `n` (times `per`) damage counters at once on the opponent's Active or the Attacker (no
    /// choice), or on one chosen Pokémon of `OppAny` / `OppBench` (a choice): one `Counters` event.
    CountersOn {
        n: u8,
        per: Option<Count>,
        target: Target,
    },
    LockItemsNextTurn,
    ReturnThisToHand,
    /// This Pokémon and every card attached to it go into the owner's deck, then the deck is
    /// shuffled (a Shuffle event). An empty Active Spot is filled after the effect.
    ShuffleThisIntoDeck,
    /// Choice Yes / Done: `ShuffleThisIntoDeck`.
    MayShuffleThisIntoDeck,
    /// The owner's top deck card goes to the discard pile (public); the frame remembers it.
    DiscardDeckTop,
    /// Choice `Attack(i)`: use attack `i` of the discarded card as this attack, without paying
    /// its cost. Nothing to choose unless that card is a Pokémon without a Rule Box.
    CopyAttack,
    /// Choice: a card from the owner's hand goes on top of their deck; the owner alone sees it.
    HandToDeckTop,
    /// The held cards go on top of the deck in pick order (the last picked is the top); the
    /// owner alone sees each.
    HeldToDeckTop,
    /// The owner draws until they hold `hand` cards; with `may`, a choice Yes / Done first.
    /// Nothing happens with `hand` cards in hand already.
    DrawUntil {
        hand: u8,
        may: bool,
    },
    /// The owner's whole hand goes to the discard pile.
    DiscardHand,
    /// The opponent's top `n` deck cards go to their discard pile.
    MillOpp(u8),
    /// Heal `amount` damage (never below 0). `This` is no choice; `MyAny` asks which damaged
    /// Pokémon (`PromptKind::Heal`). Special Conditions stay.
    Heal {
        amount: u16,
        target: Target,
    },
    /// Heal `amount` damage from every Pokémon of `target` (`MyAny`).
    HealEach {
        amount: u16,
        target: Target,
    },
    /// Heal this Pokémon by the damage the attack just dealt to the opponent's Active.
    HealDealt,
    /// Choice: discard `count` Energy passing the filter from this Pokémon, one at a time
    /// (fewer when it has fewer). Paid in units like a Retreat Cost: a card that provides 2 pays
    /// 2 of the `count` (`attach::units_of`). Goes through `discard_attacker_energy`.
    DiscardEnergyThis {
        count: u8,
        filter: Filter,
    },
    /// Choice: an Energy passing the filter attached to this Pokémon goes to the owner's hand
    /// (public).
    EnergyToHand(Filter),
    /// Choice: an Energy passing the filter moves from a Pokémon of `from` (no choice for
    /// `This`) to a different Pokémon of `to`. The Energy waits in the frame's `held`.
    MoveEnergy {
        from: Target,
        to: Target,
        filter: Filter,
    },
    /// Choice Yes / Done, then the Energy cards one at a time: shuffle `n` Energy attached to this
    /// Pokémon into the deck, paid in units (`DiscardEnergyThis`). Done, or fewer than `n` units
    /// attached, stops the rest of the attack.
    MayShuffleEnergyThis(u8),
    /// Choice `AttackWith { bench, index }`: use an attack of one of the owner's Benched Pokémon
    /// named with this prefix as this attack, without paying its cost. Attacks that copy a Benched
    /// attack themselves and attacks locked on the attacker are not offered.
    CopyBenchAttack(&'static str),
    /// The hand of `Who` is shuffled and goes under the deck; an empty hand stops the program.
    HandToDeckBottom(Who),
    /// Another card named like the played Trainer goes from the hand to the discard pile
    /// (a `PlayTrainer` event).
    DiscardOtherCopy,
    /// Choice: a Pokémon in the owner's discard pile passing the filter, then one of the owner's
    /// Pokémon in play passing it (`BasicPokemon`: a Basic Pokémon, `Target::MyBasic`); the discarded
    /// card takes its place and keeps everything on it.
    SwapWithDiscard(Filter),
    /// Choice: a Pokémon of the opponent with a Tool or Special Energy, then that card (its first
    /// Tool stands for all its Tools, which go together); or the Stadium in play (`ChooseCard`).
    /// The cards go to their owner's discard pile.
    DiscardToolSpecialOrStadium,
    /// Every card of the hand of `Who` (`Opp`) is revealed: a public Reveal each, ascending by id.
    RevealHand(Who),
    /// `n` random cards of the opponent's hand go to their discard pile (public Discard each).
    DiscardRandom(u8),
    /// Random cards of the opponent's hand are discarded until they hold `n`.
    DiscardRandomDownTo(u8),
    /// `n` random cards of the opponent's hand are revealed and shuffled into their deck.
    RandomToDeck(u8),
    /// Choice answered by the OPPONENT: `n` cards of their own hand go to their discard pile
    /// (fewer when the hand is smaller).
    OppDiscards(u8),
    /// Choice answered by the opponent: they discard from their own hand until they hold `n`.
    OppDiscardsDownTo(u8),
    /// Choice: the owner discards from their own hand until they hold `n`.
    DiscardDownTo(u8),
    /// Choice: up to `max` cards passing the filter from the opponent's hand (revealed by an
    /// earlier `RevealHand`) go to `dest` (`Discard`, `DeckBottom`, or `OppBench`: onto their
    /// Bench, no decision when it is full); `Done` once `min` (`floor`) are taken.
    FromOppHand {
        max: u8,
        min: u8,
        filter: Filter,
        dest: Dest,
    },
    /// The owner draws a card per `count`.
    DrawPer(Count),
    /// Every attached card passing the filter (a Tool, a Special Energy) goes from each Pokémon of
    /// `target` (`OppActive`, `OppAny`) to its owner's discard pile. No choice. The Pokémon this
    /// frame's effects can't reach (`blocked`) keep theirs. A Tool goes through `discard_tool`.
    DiscardAttached {
        target: Target,
        filter: Filter,
    },
    /// Choice: up to `max` Pokémon Tools of the Pokémon of `target` (`OppAny`, `Any`), one Pokémon
    /// a pick (then which Tool, `ChooseCard`, if it has two), are discarded; `Done` once the floor of
    /// its source is discarded (`floor`), but not between those two. Ends when no Tool is left.
    DiscardTools {
        max: u8,
        target: Target,
    },
    /// Choice: `Yes` discards the Stadium in play (its owner fits their Bench), or `Done`. No
    /// Stadium: nothing is asked.
    MayDiscardStadium,
    /// Choice, a deck search: a card that evolves from `This` / one of `MyAny` (then, held, the
    /// Pokémon it evolves) is put onto that Pokémon to evolve it (`turn::evolve`, not from the
    /// hand). `Done` always, so the decision tells nothing about the hidden deck.
    EvolveFromDeck(Target),
    /// Choice: like `EvolveFromDeck`, one search per Benched Pokémon, in Bench order (`count` is
    /// the Bench index); `Done` skips one.
    EvolveEachFromDeck,
    /// Choice: a Stage 2 card in the hand (it waits in `held`), then one of the owner's Basic
    /// Pokémon it evolves from, skipping the Stage 1 (`Cond::RareCandyTarget`). The Stage 2 is
    /// played from the hand, so its `OnEvolveFromHand` Abilities are offered.
    RareCandy,
    /// Choice: "Choose 1:". The next `n` ops are the modes, one op each; the owner answers
    /// `ChooseNumber(i)` and only mode `i` runs. Only a mode that can do something is offered (a
    /// choice op with options now, or an op without a choice); none left: no mode runs.
    ChooseMode(u8),
    /// Heal the owner's Active `amount` damage, plus `per` for each `count`.
    HealPer {
        amount: u16,
        per: u16,
        count: Count,
    },
    /// The turn ends when the frame finishes (Pokémon Checkup comes next).
    EndTurn,
    // Damage counts.
    /// Bonus op: the damage is the printed damage minus `n` per `count`, never below 0. It sets
    /// `times` to 0 and adds the difference to the bonus, so `AttackDamage` deals exactly that.
    LessPer(u16, Count),
    /// Bonus op: one coin per `count`; the printed damage counts once per heads.
    FlipPerTimes(Count),
    /// Every Energy card of this Pokémon passing the filter is discarded (`discard_attacker_energy`).
    /// `times`: a bonus op, the printed damage counts once per card discarded.
    DiscardAllThis {
        filter: Filter,
        times: bool,
    },
    /// Every card passing the filter in the owner's discard pile goes into the deck; the deck is
    /// shuffled when at least one moved.
    DiscardIntoDeck(Filter),
    // Energy acceleration (`rules/effect/attach.rs`).
    /// Choice: a card passing the filter from the owner's `zone` (Deck, Discard, Hand; it stays
    /// there, remembered in `discarded`), then a Pokémon of `target` (none for `This`) it is
    /// attached to; repeat up to `max`. `Done`: Deck always (the hidden deck), Discard and Hand once
    /// `min` (`floor`) are attached. No Pokémon in the target: nothing is asked.
    AttachAny {
        zone: Zone,
        max: u8,
        min: u8,
        filter: Filter,
        target: Target,
    },
    // Damage counters (`rules/effect/counters.rs`).
    /// On the opponent's Active, or each of their Benched Pokémon (no choice): counters until its
    /// remaining HP (max HP minus damage) is `hp`; none when it is already at most `hp`.
    CountersUntilHp {
        hp: u16,
        target: Target,
    },
    // Snipes paid with Energy.
    /// Like `DamageTo` with 1 target, for `amount` times `per` (counted at the choice); 0 asks nothing.
    DamageToPer {
        amount: u16,
        per: Count,
        target: Target,
    },
    /// Like `DamageTo` with 1 target of `target` (`OppAny`, `OppBench`), for `amount` times the
    /// damage counters on the chosen Pokémon (Greninja ex's Stealthy Slash); no Weakness or
    /// Resistance for the Benched.
    DamageToByCounters(u16, Target),
    /// Bonus op, a choice: the owner discards up to `max` Energy cards from their Benched Pokémon,
    /// one at a time (a Pokémon, then a card; `Done` ends); `per` more attack damage for each.
    MayDiscardBenchEnergy {
        max: u8,
        per: u16,
        filter: Filter,
    },
    /// Every Energy card attached to this Pokémon goes to the owner's `Deck` (then a shuffle) or
    /// `Hand`. No choice. `Discard` is never built (the discard ops do that).
    EnergyThisTo(Zone),
    // Next-turn markers.
    /// This Pokémon's attack (the frame's, by name) does `n` more during the owner's next turn:
    /// an `AttackDealsMore` marker on it. No choice.
    BoostThisAttack(u16),
    // "You may ..." attacks (`rules/effect/mod.rs`, `rules/effect/attach.rs`).
    /// Choice Yes / Done, always asked. Yes: `bonus` more damage and the frame remembers it
    /// (`Cond::MayYes`); the next `ops` ops run. Done: those `ops` ops are skipped.
    MayFor {
        bonus: u16,
        ops: u8,
    },
    /// Choice: `n` Energy of the opponent's Active go to their hand (public), one card at a time
    /// (fewer when fewer are attached), paid in units (`DiscardEnergyThis`). Nothing when their
    /// Active is protected.
    OppEnergyToHand(u8),
    // Knock Out by effect and the win attack (`rules/effect/board.rs`, `rules/effect/mod.rs`).
    /// No choice: `This`, the opponent's Active or the Attacking Pokémon gets damage equal to its
    /// max HP (skipped when an effect shield protects it). Not damage from an attack; the Knock Out
    /// resolves after the frame.
    KnockOut(Target),
    /// No choice: the owner wins the game now; frames and decisions are cleared.
    WinGame,
    /// Queued by `damage::react`: puts the counters of the `Retaliate` markers of this
    /// Pokémon on the Attacking Pokémon, even if this one is Knocked Out.
    Retaliate,
    /// No choice: during this turn, the owner's attacks by Pokémon passing the filter do `n` more
    /// damage to the opponent's Active Pokémon (`TurnFlags::attack_bonuses`).
    TurnAttackBonus(Filter, u16),
    /// No choice: during this turn, the opponent's Active Knocked Out by damage from an attack of
    /// the owner's Tera Pokémon gives 1 more Prize card (`TurnFlags::tera_extra_prize`).
    TeraExtraPrize,
    /// No choice: during this turn, each Pokémon of the opponent Knocked Out by damage from an
    /// attack gives 1 more Prize card (`TurnFlags::attack_extra_prize`). Stands after `AttackDamage`.
    ExtraPrizeThisAttack,
    /// The bottom `n` cards of the owner's deck go to the frame's `held`; the owner alone sees
    /// them (a private Reveal each). Like `LookTop`, from the other end.
    LookBottom(u8),
    /// Damage counters on the Pokémon `AttachAny` / `AttachFromHand` attached to
    /// (`EffectFrame::attached`) as an effect; nothing when it attached nothing (Toxtricity).
    CountersOnAttached(u8),
    /// This Pokémon (an Ability's) switches with the owner's Active; no choice, no Retreat Cost.
    /// The frame then follows the Pokémon to the Active Spot.
    SwitchThisToActive,
    /// Choice: a Pokémon of the owner other than this one, then one of its Energy passing the
    /// filter, which moves to this Pokémon; repeat, `Done` any time (Rapid Vernier).
    MoveEnergyAnyToThis(Filter),
    /// This Pokémon recovers from all Special Conditions (no choice, no event).
    RecoverThis,
    /// Choice (`PromptKind::PlaceCounters`): up to `targets` different Pokémon of `target`
    /// (`OppAny`) that its effects reach; each one's damage counters become `factor` times as many
    /// (0 stays 0). Not damage: a shield or Battle Cage keeps a Pokémon out of the choice.
    MultiplyCounters {
        factor: u8,
        targets: u8,
        target: Target,
    },
    /// Choice (`PromptKind::DamageTo`): `times` choices among the Pokémon of `target`
    /// (`OppAny`), the same one allowed again. After the last choice each chosen Pokémon takes
    /// `amount` times its number of choices as ONE attack damage (`deal_attack_damage`, with the
    /// frame's `Ignore`). Stands after `AttackDamage`.
    DamageRepeat {
        amount: u16,
        times: u8,
        target: Target,
    },
    /// Choice (`PromptKind::Heal`): a marker on 1 Pokémon of `target` (`MyAny`).
    MarkChosen {
        target: Target,
        kind: MarkerKind,
        when: When,
    },
    /// Choice (`PromptKind::Heal`, then `PromptKind::ChooseMode`): 1 of the owner's evolved
    /// Pokémon passing the filter, then `ChooseNumber(n)`: its top `n` cards go to the hand. The
    /// Pokémon keeps damage, Energy and Tool, loses conditions and markers, and counts as put
    /// into play this turn; it is Knocked Out at the end of the frame if the damage is too much.
    Devolve(Filter),
    /// Choice, a deck search: a card that evolves from the Pokémon `EvolveFromDeck(MyBasic)` just
    /// evolved is put onto it. `Done` always; nothing is asked when it did not evolve.
    EvolveAgainFromDeck,
    /// Choice (`PromptKind::ChooseAttack`, answered `Attack(i)`): the Active Pokémon of the
    /// opponent passes the filter; one of its attacks is used as this attack without paying its
    /// cost. Attacks that copy an attack themselves are not offered.
    CopyOppActiveAttack(Filter),
    /// Choice (`PromptKind::Heal`): heal `amount` damage (`u16::MAX` = all) from 1 Pokémon of
    /// `target` that has damage, or, with `recover`, a Special Condition. `recover` also clears
    /// its Special Conditions; `energy_to_hand` puts all its Energy into the hand when any
    /// damage was healed.
    HealChosen {
        amount: u16,
        target: Target,
        recover: bool,
        energy_to_hand: bool,
    },
    /// Choice (`SwitchMine`): switch the owner's Active with a Benched Pokémon; if the one that went
    /// to the Bench is a Pokémon ex, heal it this much (AZ's Tranquility).
    SwitchHealEx(u16),
    /// No choice: each Active Pokémon (both players) not of the type gets the Special Condition
    /// (Dark Bell).
    InflictActives {
        special: Special,
        except: EnergyType,
    },
    /// Choice (`PromptKind::Gust`): like `Gust`, only a Benched Basic Pokémon may be chosen.
    GustBasic,
    /// Flips a coin; heads runs the next `heads` ops, tails the `tails` ops after them, then the
    /// program goes on after both blocks (uses the `mode_end` jump of `ChooseMode`, so each block
    /// is exactly ONE op: `heads` and `tails` are 1).
    FlipBranch {
        heads: u8,
        tails: u8,
    },
    /// Choice (`PromptKind::MoveEnergy`): up to `n` times, a Benched Pokémon and one of its Energy
    /// cards, which move to the owner's Active Pokémon; `Done` once the floor is moved (`floor`;
    /// N's Plan: 1), `u8::MAX` is "any amount" (Latias).
    MoveEnergyToActive(u8),
    /// Choice, a deck search: like `EvolveFromDeck(MyAny)`, only for a card passing the filter,
    /// with no turn or first-turn limit (Salvatore).
    EvolveFromDeckWith(Filter),
    /// Puts `n` damage counters on the Attacking Pokémon; if any were placed, this Tool (the
    /// frame's card) is discarded from the owner's Pokémon holding it now, also when the attack
    /// switched it out after its hit (Deluxe Bomb, Tremendous Bomb).
    CountersOnAttackerThenDiscardTool(u8),
    /// The owner draws `me` cards and their opponent draws `opp` cards (Harlequin).
    DrawEach {
        me: u8,
        opp: u8,
    },
    /// The opponent can't play Stadium cards from their hand during their next turn
    /// (`State::stadium_lock_turn`).
    LockStadiumsNextTurn,
    /// The opponent can't play Pokémon from their hand to evolve during their next turn
    /// (`State::evolve_lock_turn`).
    LockEvolveNextTurn,
    /// Runs as nothing: while this Pokémon is affected by a Special Condition, the attack's cost
    /// is empty (`passive::attack_cost`).
    NoCostWhenAffected,
    /// Every held card goes to the owner's hand (after a `Search` into `Held`, which tracks the
    /// types found so far: Eevee's Colorful Catch).
    HeldAllToHand,
    /// Runs as nothing: this attack may be used in the first turn of the player who goes first
    /// (Volbeat's Quick Sign; `attack::blocker`).
    AttackFirstTurn,
    /// Choice (`PromptKind::Heal`): 1 of the opponent's Benched Pokémon its effects reach; it and
    /// every card on it go into their deck, which is shuffled (Sylveon's Mystical Return).
    ShuffleOppBenchedIntoDeck,
    /// No choice: each of the opponent's evolved Pokémon its effects reach loses its top card into
    /// their deck, which is shuffled once. It keeps damage, Energy and Tool, loses conditions and
    /// markers; too much damage Knocks it Out at the end of the frame (Espeon ex's Amazez).
    DevolveOpp,
    /// Like `AttachAny` with `min: 0` and `max` = `per` times the frame's `times` (set by a bonus
    /// op such as `FlipCoinsTimes` or `Times`): Kaleidowaltz, Tail Generator.
    AttachAnyTimes {
        zone: Zone,
        per: u8,
        filter: Filter,
        target: Target,
    },
    /// Choice, a deck search (`Done` always, it ends the search): for each of the owner's Pokémon
    /// of the target in turn, a card passing the filter from the deck is attached to it (Mega
    /// Gardevoir ex's Overflowing Wishes, Mega Rayquaza Cap's Delta Gift).
    AttachToEachFromDeck(Target, Filter),
    /// Choice (`PromptKind::DiscardEnergy`): an Energy attached to the Pokémon the last
    /// `HealChosen` healed (`EffectFrame.attached`) goes to the discard pile; nothing when it
    /// healed nothing or the Pokémon has no Energy (Super Potion).
    DiscardEnergyFromHealed,
    /// Choice (`PromptKind::Heal`): 1 of the owner's Pokémon and every card on it (the whole
    /// stack, Energy, Tool) go into the hand, a ToHand event each. An empty Active Spot is filled
    /// after the effect (Scoop Up Cyclone).
    ScoopUpChosen,
    /// Choice (`PromptKind::ChooseMode`, answered `ChooseNumber(i)`): the owner's Active recovers
    /// from one Special Condition: 0 Poisoned, 1 Burned, 2 Asleep / Confused / Paralyzed. Only the
    /// ones it has are offered (Lumiose Galette).
    RecoverOne,
    /// Each player's hand is shuffled and goes under their deck; if either put any cards there,
    /// each player flips a coin and draws 6 (heads) or 3 (tails) (Lucian).
    HandsBottomThenCoinDraw,
    /// Choice answered by the OPPONENT (`PromptKind::UseAbility`, Yes / Done): `Yes` makes each
    /// player take a Prize card, `Done` makes the owner draw 4 cards (Lt. Surge's Bargain).
    AskOppPrizes,
    /// The owner's Prize cards are shuffled under their deck; the same number of cards from the
    /// top of the deck become the new face-down Prize cards (Redeemable Ticket).
    PrizesToDeckAndBack,
    /// The top `n` cards of the OPPONENT's deck are revealed (public) into the frame's `held`,
    /// which counts as the opponent's cards meanwhile (Accompanying Flute).
    RevealOppTop(u8),
    /// Choice (`PromptKind::LookTop`): a held Basic Pokémon goes onto the opponent's Bench, any
    /// number of times; `Done` any time. Nothing is asked without a Basic held or Bench room.
    HeldBasicsToOppBench,
    /// The held cards go back into the opponent's deck, which is shuffled.
    HeldIntoOppDeck,
    /// Choice (`PromptKind::HandToDeckTop`): a card from the owner's hand goes on the bottom of
    /// their deck (the owner alone sees it) (Kofu).
    HandToDeckBottomOne,
    /// Choice (`PromptKind::DiscardEnergy`): 1 Pokémon of the opponent with a Tool or Special
    /// Energy; its Tools are discarded (all of them: "a Pokémon Tool" of a Pokémon with two is
    /// both), then 1 Special Energy of it (Ruffian).
    DiscardToolAndSpecialChosen,
    /// No choice: the opponent's Active gets both Special Conditions (Lilligant's Bemusing Aroma).
    InflictTwo(Special, Special),
    /// No choice: a coin for each Pokémon of the opponent (Active first, then the Bench in order);
    /// heads: `amount` attack damage to it (Weakness and Resistance only for the Active). All coins
    /// come before any damage, so Backtrack Badge may ask in between (`times` holds the results;
    /// `attack_damage::flip_then_damage`). Stands after `AttackDamage` (Mega Zygarde ex's
    /// Nullifying Zero). It must not follow an op that sets `times`: `None` is its "coins not yet
    /// flipped".
    DamageFlipEach(u16),
    /// Choice (`PromptKind::DamageTo`): 1 Pokémon of the opponent; then a coin for each card of
    /// `per`, `amount` attack damage per heads (Tauros's Target Together). Nothing is asked
    /// when `per` counts 0. The coins come before the damage, as for `DamageFlipEach`. It must not
    /// follow an op that sets `times`: `None` is its "coins not yet flipped" (`chosen` it sets
    /// itself, and `next_op` clears it).
    DamageToFlips {
        amount: u16,
        per: Count,
    },
    /// Choice (`SwitchMine`, then `PromptKind::MoveEnergy`): switch the owner's Active with a
    /// Benched Pokémon; then 1 Energy card of the Pokémon that went to the Bench moves to the new
    /// Active (none attached: only the switch) (Zinnia's Trust). With `true` ("any amount") the
    /// owner keeps choosing Energy cards until `Done` (Scramble Switch).
    SwitchMoveEnergy(bool),
    /// The owner draws until they hold as many cards as `count` counts (none when they do).
    DrawUntilCount(Count),
    /// Runs as nothing: this attack can't be used while every condition holds (`attack::blocker`;
    /// Giratina's Chaos Crawler, Terapagos ex's Unified Beatdown).
    CantUseIf(&'static [Cond]),
    /// No choice: `n` damage counters on each Pokémon in play, the owner's first, that has a working
    /// Ability (`passive::has_working_ability`) and that `counters_blocked` allows; one Counters
    /// event each (Cofagrigus's Law of the Underworld).
    CountersOnAbilities(u8),
    /// No choice: flip `n` coins (public events); the frame stops unless all are heads (Energy Coin).
    FlipAllOrStop(u8),
    /// No choice: during the opponent's next turn the owner's Pokémon passing the filter take `n`
    /// less damage from attacks (`State::team_takes_less`, read by `passive::damage_taken`;
    /// observed in column 22) (Iron Defender, Jasmine's Gaze).
    TeamTakesLessNextTurn(Filter, u16),
    /// Choice (`PromptKind::PlaceCounters`): up to `targets` different Pokémon of `target`
    /// (`OppAny`) that its effects reach; `n` damage counters on each as they are chosen. No `Done`:
    /// it asks for fewer only when fewer Pokémon are reachable (Crobat ex's Biting Spree, Mimikyu
    /// ex).
    CountersOnChosen {
        n: u8,
        targets: u8,
        target: Target,
    },
    /// Bonus op, no choice: the top `n` cards of the owner's deck go to the discard pile (public;
    /// fewer when the deck is shorter, no loss); the printed damage counts once per discarded card
    /// passing the filter (Mega Abomasnow ex's Hammer-lanche). Sets `times` to that count; an
    /// op that reads it as a count must follow without another op that sets `times` between.
    DiscardTopTimes(u8, Filter),
    /// Bonus op, a choice (`PromptKind::DiscardEnergy`): the owner discards up to `max` Energy
    /// cards passing the filter from this Pokémon, one at a time, `Done` any time; the printed
    /// damage counts once per card discarded, also none (Mega Diancie ex's Garland Ray).
    MayDiscardEnergyThis {
        max: u8,
        filter: Filter,
    },
    /// No choice: each Pokémon of `target` (`OppAny`) that its effects reach
    /// (`reachable_counters`: a shield, Battle Cage on the Bench) gets `factor` times its damage
    /// counters, one Counters event each. Not damage (N's Vanilluxe's Snow Coating).
    MultiplyCountersEach {
        factor: u8,
        target: Target,
    },
    /// Choice (`PromptKind::MoveEnergy`): 1 Pokémon of `to` (`MyBench`), then `n` Energy of this
    /// Pokémon move to it, one card at a time, no `Done` (all of them when it has `n` or fewer),
    /// paid in units (`DiscardEnergyThis`). Nothing is asked when this Pokémon has no Energy
    /// (Yanmega ex's Jet Cyclone).
    MoveEnergyToOne {
        n: u8,
        to: Target,
    },
    /// No choice: during the opponent's next turn, each Trainer card they try to play from their
    /// hand (an Item, a Supporter, a Stadium, a Tool, a fossil) first costs a coin; tails, it is
    /// discarded instead of used (`State::trainer_coin_turn`, `turn::trainer_coin_stops`; `global`
    /// 28) (Seismitoad's Quaking Fist).
    TrainerCoinNextTurn,
    /// Draw `n` cards. If any were drawn and a Stadium with `stadium` in its name is in play, the
    /// played Trainer card goes from the discard pile back to the hand (`to_deck` false) or into
    /// the deck, which is then shuffled (`to_deck` true) (Caretaker, Tate & Liza's Training). Not
    /// when an attack uses its effect (`EffectFrame::by_attack`): the card was not played.
    DrawKeepTrainer {
        n: u8,
        stadium: &'static str,
        to_deck: bool,
    },
    /// Choice (`PromptKind::Search`): a Pokémon in the owner's deck with the same name as one of
    /// the opponent's Pokémon in play goes to the hand, revealed; `Done` always offered (the deck
    /// is hidden) (Love Ball).
    SearchNamedLikeOpp,
    /// Choice (`PromptKind::DiscardEnergy`): a Pokémon of the target with an Energy card passing
    /// the filter, then one such card; it goes to the hand of the Pokémon's owner (Chill Teaser Toy).
    EnergyToHandFrom(Target, Filter),
    /// The opponent shuffles their hand under their deck (a Shuffle event) and draws that many
    /// cards. An empty hand stops the effect (Meddling Memo).
    HandToDeckBottomRedraw,
    /// At the end of this turn, if the owner has at least `n` cards in hand, the hand is discarded
    /// (`TurnFlags::discard_hand_at_end`; Amarys).
    DiscardHandAtEnd(u8),
    /// During this turn, a Knock Out of the opponent's Active by damage from an attack of the owner's
    /// Pokémon whose name starts with the text takes `n` more Prize cards
    /// (`TurnFlags::named_extra_prize`; Anthea & Concordia).
    NamedExtraPrize(&'static str, u8),
    /// During the opponent's next turn their Poisoned Pokémon can't retreat, also the ones Poisoned
    /// later (`State::poison_retreat_lock_turn`; Roxie's Performance).
    LockPoisonedRetreatNextTurn,
    /// The held cards (a Pokémon Tool found by a search) are attached to this Pokémon as a Tool;
    /// one that has as many Tools as `passive::tool_limit` discards them (Farfetch'd). A public
    /// Attach event each.
    HeldToolToThis,
    /// Choice (`PromptKind::AttachFromHand`): a card of the owner's hand that evolves from this
    /// Pokémon is put onto it to evolve it, played from the hand: "when you play a Pokémon from
    /// your hand to evolve" effects apply (Phantump). A card a hand lock stops (Potent Glare) is
    /// not offered; with none left nothing evolves and the rest of the frame stops.
    EvolveThisFromHand,
    /// Choice (`PromptKind::HandToDeckTop`): a card of the owner's hand is swapped with the top
    /// card of the deck; the card taken is private to the owner (Gumshoos).
    SwitchHandWithTop,
    /// Like `RandomToDeck` for the frame's `times` random cards (Ambipom: one per heads).
    RandomToDeckTimes,
    /// Every Pokémon of `target` (no choice, only the owner's) with damage is healed of all of it;
    /// if any damage was healed, the Energy of those Pokémon is discarded (Dachsbun ex, Whimsicott).
    HealAllDiscardEnergy {
        target: Target,
    },
    /// Like `Gust`, but only a Benched Pokémon with at most this much HP remaining may be picked
    /// (`Target::OppBenchHpAtMost`; Ledian).
    GustHpAtMost(u16),
    /// No choice: the opponent's Active, when it has the condition (Poisoned or Confused), now
    /// takes `n` damage counters from it instead of the usual 1 (Checkup) or 3 (Confusion flip)
    /// (`InPlay::poison_counters` / `confusion_counters`). Stands after the `Inflict`; nothing
    /// when it does not have that condition (Mega Dragalge ex, Lanturn).
    ConditionCounters(Special, u8),
    /// Choice (`PromptKind::HeldAttach`): 1 Pokémon of `to`, then up to `max` held cards passing
    /// the filter are attached to it, one at a time, `Done` once the floor is attached (`floor`).
    /// Nothing is asked when no held card passes (Miraidon's Photon Cord).
    HeldAttachToOne {
        filter: Filter,
        max: u8,
        to: Target,
    },
    /// Choice (`PromptKind::UseAbility`) Yes / Done, not asked when no held card passes the
    /// filter: Yes puts every held card passing it into the owner's hand, a public ToHand each
    /// (Huntail's Diver's Catch).
    MayHeldToHand(Filter),
    /// If the card `DiscardDeckTop` discarded is a Supporter whose effect can be used
    /// (`effect::can_use_trainer`), its program runs as the effect of this attack
    /// (`effect::use_effect`); the card stays in the discard pile (Ninetales's Supernatural
    /// Shapeshifter).
    UseDiscardedSupporter,
    /// Choice (`PromptKind::ChooseFromOppHand`): a Supporter of the opponent's revealed hand whose
    /// effect can be used, `Done` = none. Its program runs as the effect of this attack; the card
    /// stays in their hand (Mr. Mime's Look-Alike Show).
    UseOppSupporter,
    /// Choice: a held (revealed) Pokémon with an attack to use (`PromptKind::LookTop`, `Done` =
    /// none), then one of those attacks (`PromptKind::ChooseAttack`, `Attack(i)`), used as this
    /// attack without paying its cost (`effect::use_effect`). Attacks that copy an attack
    /// themselves and attacks locked on the attacker are not offered (Team Rocket's Persian ex's
    /// Haughty Order).
    CopyHeldAttack,
    /// Choice (`PromptKind::DiscardEnergy`): an Energy card passing the filter from `target` (the
    /// opponent's Active, this Pokémon or the Attacker: no Pokémon choice), until the cards'
    /// units reach the frame's `times` (none when it is unset; `DiscardEnergyThis`); it stops
    /// when no Energy is left (Lugia ex's Hyper Whirlpool).
    DiscardEnergyFromTimes(Target, Filter),
    /// No choice: the top card of the opponent's deck goes to their discard pile for each of the
    /// frame's `times` (Team Rocket's Diglett, Tyrantrum).
    MillOppTimes,
    /// Choice, a `Search` of `zone` with `up_to` for up to the frame's `times` cards (none when it
    /// is unset): from the deck `Done` any time (Gholdengo's All-You-Can-Grab, Perrin), from the
    /// discard pile like `Search` (Stoutland's Odor Sleuth: any card, so after the first).
    SearchTimes {
        zone: Zone,
        filter: Filter,
        dest: Dest,
    },
    /// Choice (`PromptKind::Heal`): 1 Pokémon of `target` its effects reach is Knocked Out by the
    /// effect (damage = its max HP; not damage from an attack) (Alolan Exeggutor ex).
    KnockOutChosen(Target),
    /// Choice (`PromptKind::Heal`): 1 of the opponent's Pokémon of `target` (`OppAny`) its effects
    /// reach and every card on it go into their deck, which is shuffled (Shiftry's Reversing Gust).
    ShuffleOppIntoDeck(Target),
    /// No choice: flip a coin until tails; the frame's `times` is the number of heads. Unlike
    /// `FlipUntilTailsTimes` it stands after `AttackDamage` and never multiplies the damage.
    FlipUntilTailsHeads,
    /// Runs as nothing: while this Pokémon has damage counters on it, the attack's cost is this one
    /// type (`passive::attack_cost`; Crawdaunt's Cutting Riposte, Grapploct's Raging Tentacles).
    CostIfDamaged(EnergyType),
    /// Choice (`PromptKind::Heal`, then `PromptKind::ChooseAttack`, answered `Attack(i)`): 1 of the
    /// opponent's Pokémon in play with an attack it can copy; then one of its attacks is used as
    /// this attack without paying its cost. Attacks that copy an attack themselves are not
    /// offered (Thievul's Skill Thief).
    CopyOppAnyAttack,
    /// No choice: each evolved Pokémon of `Target` (`OppActive`) its effects reach loses its top
    /// card into its owner's hand (public `ToHand`). Damage, Energy and Tool stay, conditions end;
    /// too much damage Knocks it Out after the effect (Claydol's Devolution Ray).
    DevolveToHand(Target),
    /// No choice: each of the opponent's Pokémon its effects reach with this much HP left or less is
    /// Knocked Out by the effect (damage = max HP; not damage from an attack) (Yveltal ex).
    KnockOutEachHpAtMost(u16),
    /// Choice (`PromptKind::ChooseMode`, answered `ChooseNumber(i)`): which of the opponent's
    /// face-down Prize cards to look at, the i-th face-down one; only the owner sees it, in a
    /// private Reveal of value i + 1 (Team Rocket's Blipbug).
    LookOppPrize,
    /// No choice: the top `n` cards of the OPPONENT's deck go into the frame's `held` (their
    /// cards meanwhile); only the owner sees them (a private Reveal each) (Gothorita, Inkay).
    LookOppTop(u8),
    /// Choice (`PromptKind::LookTop`): the held cards go back on top of `Who`'s deck, one card at
    /// a time; the first one chosen ends on top. The last card is placed without a question.
    /// Cards put on the owner's own deck are known to the owner (Iron Valiant); on the
    /// opponent's deck nobody knows them (`forget_top`) (Gothorita).
    HeldBackInOrder(Who),
    /// Choice (`PromptKind::MoveEnergy`): the Energy of this Pokémon move to the owner's Benched
    /// Pokémon one card at a time, in the order they are attached; the owner picks the Pokémon
    /// for each. Nothing is asked without Energy or a Benched Pokémon (Kilowattrel's Storm Bolt).
    MoveEnergySpreadToBench,
    /// Choice (`PromptKind::Heal`): like `ScoopUpChosen`, but only a Benched Pokémon (Swoobat).
    ScoopUpBench,
    /// Choice (`PromptKind::ChooseMode`, answered `ChooseNumber(i)`): how many damage counters
    /// from 0 to `max` to put on this Pokémon (one Counters event). The frame's `times` is that
    /// number, so a printed "20x" damage multiplies by it. A bonus op (before `AttackDamage`)
    /// (Walking Wake's Undulating Slice).
    PlaceOwnCountersForDamage(u8),
    /// Choice (`PromptKind::DiscardFromHand`): any number of hand cards passing `filter`, one at a
    /// time, `Done` any time (it is also offered when nothing passes, so the open decision does not
    /// tell the opponent what the hand holds). Each is revealed (a public Reveal) and waits in
    /// `held`; when it ends the cards return to the hand and the frame's `times` is their
    /// number. With `distinct_types` a card whose Pokémon type was already revealed is not
    /// offered. A bonus op (before `AttackDamage`) (Doublade, Kecleon).
    RevealFromHand {
        filter: Filter,
        distinct_types: bool,
    },
    /// Bonus op: the top `n` cards of the owner's deck are revealed (a public Reveal each); the
    /// frame's `times` is how many pass the filter, those go to the discard pile and the rest are
    /// shuffled back into the deck (Iron Thorns's Destructo-Press).
    RevealTopTimes {
        n: u8,
        filter: Filter,
    },
    /// Choice (`PromptKind::MoveEnergy`): an Energy card of this Pokémon moves to the Pokémon the
    /// last `Search` put onto the Bench (`EffectFrame.attached`); nothing when it put none
    /// (Jynx's Inviting Kiss).
    MoveEnergyThisToNew,
    /// Choice (`PromptKind::Heal`): 1 of the owner's Benched Pokémon and every card on it go into
    /// the owner's deck, which is shuffled (Chimecho's Homeward Chime).
    ShuffleMyBenchedIntoDeck,
    /// Like `DamageEach` for `amount` times what `per` counts (Palafin's Vanguard Punch, Kyurem ex's
    /// Blizzard Burst); nothing when it counts 0.
    DamageEachPer {
        amount: u16,
        target: Target,
        per: Count,
    },
    /// This Pokémon can't use the frame's attack (by name) until it leaves the Active Spot: a
    /// `CantUseAttack` marker for every turn (`marker::FOREVER`) (Gouging Fire ex's Blaze Blitz).
    LockThisAttackUntilLeaves,
    /// Runs as nothing: this attack can't be used unless every condition holds
    /// (`attack::blocker`; Miltank's Moomoo Rolling, Illumise's Slowing Perfume).
    CantUseUnless(&'static [Cond]),
    /// The opponent can't play Supporter cards from their hand during their next turn
    /// (`State::supporter_lock_turn`; Scream Tail ex's Scream).
    LockSupportersNextTurn,
    /// Bonus op, choice (`PromptKind::UseAbility`, Yes / Done): `Yes` discards the Stadium in play
    /// and adds this much damage. No Stadium: nothing is asked (Cetitan ex's Crushing Press).
    MayDiscardStadiumBonus(u16),
    /// Bonus op: this much more damage for each card the frame's `times` counts (a `DiscardUpTo`
    /// before it); `times` is used up, so the printed damage is not multiplied (Mega Clefable ex).
    TimesToBonus(u16),
    /// Bonus op, choice (`PromptKind::UseAbility`, Yes / Done): `Yes` discards the owner's whole
    /// hand and adds this much damage. An empty hand: nothing is asked (Veluza ex).
    MayDiscardHandForBonus(u16),
    /// Choice (`PromptKind::MoveEnergy`): one of the owner's Pokémon with an Energy passing the
    /// filter, one of those cards, then another Pokémon of the owner it moves to; repeat, `Done`
    /// while picking the source (the destination has no `Done`). It ends by itself after as many
    /// moves as there are such cards (Delcatty).
    MoveEnergyAny(Filter),
    /// Choice (`PromptKind::OppDiscardsFromHand`): the OPPONENT picks `n` cards of their own
    /// hand (all of it if fewer; no `Done`); they go into their deck at once (no event, nobody sees which), and the deck is
    /// shuffled after the last one (Banette's Cursed Words).
    OppHandToDeck(u8),
    /// Bonus op: the opponent flips a coin for each thing `count` counts; the frame's `times` is
    /// the number of TAILS, so the printed damage counts once per tails (Team Rocket's Hypno).
    FlipPerTails(Count),
    /// Every card in the opponent's hand passing the filter goes to their discard pile (public
    /// Discard each), with no choice. It reveals nothing itself: a card that shows the hand first
    /// says so with its own `RevealHand(Opp)` op before this one (Rotom's Crushing Pulse).
    OppHandDiscardAll(Filter),
    /// The owner takes up to `n` Prize cards, as many as remain, through the Knock Out path
    /// (`knockout::take_prizes`: one public Prizes event of value n): taking the last one wins
    /// the game once the effect is over (`knockout::settle`; Gholdengo's Celebration).
    TakePrizes(u8),
    /// No choice: the bottom card of the owner's deck is discarded (a public Discard event; none
    /// for an empty deck; Misty's Psyduck).
    DiscardDeckBottom,
    /// No choice: this Pokémon (a Benched Ability holder) leaves play; its Energy and Tool, and any
    /// other cards under it, go to the discard pile, and its top card goes on top of the owner's
    /// deck, known to the owner (Misty's Psyduck).
    ThisToDeckTop,
    /// Choice, a deck search (`PromptKind::Search`, `Done` always): a card passing the filter that
    /// evolves from a Stage 1 of this Basic Pokémon is put onto it, skipping the Stage 1, with no
    /// turn or first-turn limit (Pidove's Emergency Evolution).
    EvolveThisSkipFromDeck(Filter),
    /// Choice (`PromptKind::Heal`): 1 evolved Pokémon of `target` that the effect reaches; its top
    /// card goes into its owner's hand (a public ToHand event). It keeps damage, Energy and Tool,
    /// loses conditions and markers; too much damage Knocks it Out at the end of the frame
    /// (Archeops's Ancient Wing).
    DevolveChosenToHand(Target),
    /// No choice: this Pokémon (`This`) or the opponent's Active Pokémon (`OppActive`, unless an
    /// effect shield protects it) and every card on it go to its owner's discard pile (a Discard
    /// event each). Not a Knock Out: no Prize card. An empty Active Spot is filled after the
    /// effect (Team Rocket's Moltres ex's Evil Incineration).
    DiscardPokemon(Target),
    /// Choice (`PromptKind::AttachFromDiscard`): up to `max` Energy cards from the OPPONENT's
    /// discard pile, each then to one of their Pokémon their effects reach; `Done` once the floor is
    /// attached (`floor`) (Grafaiai's Mischievous Painting).
    AttachOppDiscard {
        max: u8,
    },
    /// Choice (`PromptKind::Heal`): `n` of the opponent's Benched Pokémon, one at a time. Then
    /// every other Benched Pokémon of theirs that the effect reaches and every card on it go into
    /// their deck, which is shuffled once. With `n` or fewer Benched Pokémon nothing is asked and
    /// nothing moves (Shiftry's Expelling Tornado).
    KeepOppBench(u8),
    /// Bonus op, no choice: the top card of the owner's deck, then of the opponent's, goes to its
    /// owner's discard pile (a public Discard each); the attack does `per` more damage for each
    /// card passing the filter (Magcargo ex's Ground Burn).
    DiscardTopBothForBonus {
        filter: Filter,
        per: u16,
    },
    /// Bonus op, a choice (`PromptKind::DiscardEnergy`): the owner discards up to `max` Energy
    /// cards passing the filter from their Pokémon, a Pokémon and one of its cards at a time;
    /// `Done` between cards. The printed damage counts once per card discarded (Sinistcha's Spill
    /// the Tea).
    MayDiscardEnergyMineUpTo {
        max: u8,
        filter: Filter,
    },
    /// No choice: until the end of the turn it applies to, the Pokémon of one player with at most
    /// `max_energy` units of Energy can't attack, new ones too (`State::attack_locks`, read by
    /// `passive::attack_forbidden`). `opp`: the opponent's next turn, else the owner's next turn
    /// (Walrein's Frigid Fangs, Electivire's Unleash Lightning).
    TeamAttackLock {
        opp: bool,
        max_energy: u8,
    },
    /// Bonus op: flip `coins` coins (all of them, at most 3); the attack does `bonus[heads]` more damage.
    FlipBonusByHeads {
        coins: u8,
        bonus: [u16; 4],
    },
    /// No choice: flip `n` coins (all of them); the heads go to `times`, which a later op reads
    /// (`Cond::HeadsBetween`, `AttachAnyTimes`). Unlike `FlipCoinsTimes` it stands after
    /// `AttackDamage` and never multiplies the damage (like `FlipUntilTailsHeads`).
    FlipAfter(u8),
    /// Heal `amount` damage from each of the owner's Pokémon that can be healed; the turn ends
    /// only when something was healed (Celebratory Fanfare).
    HealMineThenEndTurn(u16),
    /// Like `FlipAfter`, with one coin per `count` (Maushold's Gnaw Together).
    FlipAfterPer(Count),
    /// Choice (`PromptKind::DiscardFromHand`): up to `max` hand cards passing the filter, one at a
    /// time, each revealed (a public Reveal) and put into the deck; `Done` once the floor went in
    /// (`floor`). When it ends, the frame's `times` is their number (Perrin).
    HandIntoDeckUpTo {
        max: u8,
        filter: Filter,
    },
    /// Choice: the owner names a Pokémon of their hand (`PromptKind::HandToDeckTop`); it waits
    /// face down in `held` and only its name is public (a Reveal of the first card with that
    /// name). Then the OPPONENT guesses its HP (`PromptKind::ChooseMode`, `ChooseNumber(hp / 10)`):
    /// the card is revealed, the opponent draws 4 if right, else the owner does, and it goes back
    /// to the hand (Tyme).
    TymeGuess,
    /// Choice answered by the OPPONENT (`PromptKind::AttachFromHand`): up to `max` cards passing
    /// the filter from their own hand, each to one of their Pokémon (a card, then the Pokémon;
    /// `Done` once the floor is attached (`floor`), also when no card passes, so the decision hides
    /// their hand) (Delibird's Pleasing Present).
    OppAttachFromHand {
        max: u8,
        filter: Filter,
    },
    /// Bonus op: the bottom `n` cards of the owner's deck are revealed (a public Reveal each); the
    /// frame's `times` is how many pass the filter. The Pokémon among them are shuffled back into
    /// the deck and the other cards discarded (Bug Out).
    RevealBottomTimes {
        n: u8,
        filter: Filter,
    },
    /// Choice (`PromptKind::ChooseMode`, answered `ChooseNumber(i)`, as `LookOppPrize`): the owner
    /// turns the opponent's i-th face-down Prize card face up, a public Reveal
    /// (`deck::turn_prize_up`). Asked from 2 face-down cards on; a lone one turns up without a
    /// question, and with none nothing does (Team Rocket's Bother-Bot). The frame's `times` is 1
    /// when a card turned up, else 0; `RevealRandomOppHand` follows it directly.
    TurnOppPrizeUp,
    /// No choice: a random card of the opponent's hand is revealed (public) and waits in `held`;
    /// nothing for an empty hand. After a `TurnOppPrizeUp` that turned nothing up (`times` 0) the
    /// card stays in their hand: there is nothing to switch it with (Team Rocket's Bother-Bot).
    /// It must not follow an op that sets `times`, other than `TurnOppPrizeUp`.
    RevealRandomOppHand,
    /// Choice (`PromptKind::UseAbility`, Yes / Done), asked only while `held` has the card
    /// `RevealRandomOppHand` took: `Yes` puts the opponent's newest face-up Prize card into their
    /// hand (a public ToHand) and the held card face up in its place; `Done` puts the held card
    /// back into their hand. `held` is empty after it (Team Rocket's Bother-Bot).
    MaySwapHeldWithOppPrize,
    /// Bonus op, choice (`PromptKind::UseAbility`, Yes / Done): `Yes` turns a random face-down
    /// Prize card of the owner face up (`deck::turn_prize_up`) and adds this much damage; random,
    /// as no card shows a player their own face-down Prize cards. No face-down Prize card:
    /// nothing is asked (Cresselia's Crescent Purge).
    MayPrizeUpBonus(u16),
    /// Choice (`PromptKind::DiscardEnergy`, a Tool card): the owner discards Tools from their first
    /// Pokémon, in slot order, with more than `passive::tool_limit` until each fits it (Rotom ex's
    /// Multi Adapter going away; `effect::discard_extra_tools` opens the frame).
    DiscardToolsToLimit,
    /// Choice (`PromptKind::ChooseMode`, answered `ChooseNumber(i)`): "Choose 1 or both" of the
    /// next two ops, one op each: 0 runs the first, 1 the second, 2 both. A number is offered only
    /// when its ops can do something; when none can, neither does anything (Great Haul Net, Pyro
    /// Dance: with an "up to" op each, at least 1 card in all).
    ChooseOneOrBoth,
    /// Choice (`PromptKind::HeldToHand`): one of the cards the frame's `DiscardTopTimes` just put
    /// in the owner's discard pile (its last `times` cards) goes into the owner's hand, a public
    /// ToHand: the card leaves a public zone. Nothing is asked when none was discarded (Morpeko's
    /// Select a Snack). It reads the `times` that `DiscardTopTimes` wrote, which counts only the
    /// cards passing that op's filter: that op must use `Filter::Any`, so `times` is every card it
    /// discarded. Between its `DiscardTopTimes` and it, no op may set `times` or put cards in the
    /// owner's discard pile.
    DiscardedOneToHand,
    /// Choice (`PromptKind::ChooseNextEffect`): the next of several effects that wait at the same
    /// time. Only in the program of a `Source::Rule` frame (`RuleStep`).
    ChooseNextEffect,
    /// Choice (`PromptKind::TakePrize`): the owner takes the next of the Prize cards they are
    /// taking, a face-up one or a face-down one (`knockout::prize_options`). Only in the program
    /// of a `RuleStep::TakePrize` frame.
    TakePrize,
}

/// What an effect decision asks for (`decision[2]` = kind + 1, see docs/interface.md). The order
/// is part of the contract: append new kinds at the end.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PromptKind {
    /// Yes or Done: any optional effect, e.g. an Ability that triggered (Meowth ex benched from
    /// the hand) or an attack's optional extra cost (Metallic Hammer).
    UseAbility,
    DiscardFromHand,
    Search,
    SearchEach,
    Gust,
    SwitchMine,
    HeldToHand,
    HeldAttach,
    DiscardEnergy,
    LookTop,
    MoveCounters,
    AttachFromDiscard,
    PlaceCounters,
    DamageTo,
    /// One of the attacks of the discarded card (Seek Inspiration), answered with `Attack(i)`.
    ChooseAttack,
    /// A hand card to put on top of the deck (Academy at Night).
    HandToDeckTop,
    /// Which damaged Pokémon to heal.
    Heal,
    /// Move an Energy: from which Pokémon, which Energy, to which Pokémon.
    MoveEnergy,
    /// Which Benched Pokémon to discard when the Bench is over its limit.
    DiscardBench,
    /// Which card from the hand to attach (and to which Pokémon).
    AttachFromHand,
    /// A Basic Pokémon in the discard pile, then the Pokémon of the owner it replaces.
    SwapPokemon,
    /// Which mode of a "Choose 1:" card (Kieran, Brock's Scouting), answered with
    /// `ChooseNumber(i)`: `count` 0, `max` 1.
    ChooseMode,
    /// The owner picks cards of the opponent's revealed hand (Eri, Energy Swatter, "discard a
    /// card you find there"): `ChooseCard`, and `Done` while fewer than the minimum are taken
    /// is not offered. `count` = cards taken, `max` = the most.
    ChooseFromOppHand,
    /// The OPPONENT picks cards of their own hand to discard (Xerosic's Machinations, Hand
    /// Trimmer, "Your opponent discards N cards"): `ChooseCard` from their own hand, and only they
    /// see the candidates. `count` = discarded so far, `max` = how many are asked for.
    OppDiscardsFromHand,
    /// The attacker picks one attack of the opponent's Active (the top card's) that it can't use
    /// during their next turn (Torment): `Attack(i)`, `count` 0, `max` 1. Public; there is no
    /// decision when the Active is shielded from attack effects.
    LockOppAttack,
    /// Which of several effects that wait at the same time resolves next, by its card: Knock Out
    /// reactions, asked of the current player (`ChooseCard` of the Tool or of the Pokémon with
    /// the Ability; no `Done`), or the owner's `OnMove` Abilities (`ChooseCard` of the Pokémon,
    /// or `Done` to use none). `count` 0, `max` 1. Public.
    ChooseNextEffect,
    /// The player taking Prize cards, while they have a face-up Prize card and any other and do
    /// not take every one left, picks each one: `ChooseCard` of a face-up card, or `Done` for a
    /// face-down one (which one stays hidden). `count` taken so far / `max` to take. Public.
    TakePrize,
}

/// The open effect decision: its kind, how many choices this step already took, the most it
/// takes, and the card whose effect runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EffectPrompt {
    pub kind: PromptKind,
    pub count: u8,
    pub max: u8,
    pub source: CardId,
}

/// The kind of decision `op` asks for; `None` for an op that runs without a choice.
/// The one list of choice ops: `rules/effect/mod.rs` pauses on these (`run`) and lists their
/// options (`options`); a choice arrives in `apply`.
pub fn choice_kind(op: Op) -> Option<PromptKind> {
    let kind = match op {
        Op::LockOppAttack => PromptKind::LockOppAttack,
        Op::ChooseNextEffect => PromptKind::ChooseNextEffect,
        Op::TakePrize => PromptKind::TakePrize,
        Op::DiscardUpTo { .. } => PromptKind::DiscardFromHand,
        Op::DiscardFromHand { .. } => PromptKind::DiscardFromHand,
        Op::Search { .. } => PromptKind::Search,
        Op::SearchEach(_) => PromptKind::SearchEach,
        Op::HeldOneToHand | Op::DiscardedOneToHand => PromptKind::HeldToHand,
        Op::HeldAttachTo(_) | Op::HeldAttachAny { .. } | Op::HeldAttachToOne { .. } => {
            PromptKind::HeldAttach
        }
        Op::AttachFromDiscard { .. } | Op::AttachToEach { .. } => PromptKind::AttachFromDiscard,
        Op::AttachFromHand { .. } => PromptKind::AttachFromHand,
        Op::HeldSearch { .. } => PromptKind::LookTop,
        Op::DiscardBenchToLimit => PromptKind::DiscardBench,
        Op::Gust | Op::GustHpAtMost(_) => PromptKind::Gust,
        Op::SwitchMine(_) | Op::MaySwitchMine | Op::OppChoosesNewActive => PromptKind::SwitchMine,
        Op::DiscardEnergyFrom(..) => PromptKind::DiscardEnergy,
        Op::LookTopTakeOne(_) => PromptKind::LookTop,
        Op::DamageTo { .. }
        | Op::DamageToPer { .. }
        | Op::DamageToFlips { .. }
        | Op::DamageToByCounters(..) => PromptKind::DamageTo,
        Op::MayDiscardEnergyFromMine(_)
        | Op::MayDiscardBenchEnergy { .. }
        | Op::MayDiscardEnergyThis { .. }
        | Op::MayDiscardEnergyMineUpTo { .. } => PromptKind::DiscardEnergy,
        Op::MayDiscardEnergyForBonus { .. } | Op::DrawUntil { may: true, .. } => {
            PromptKind::UseAbility
        }
        Op::PlaceCounters(..) => PromptKind::PlaceCounters,
        Op::MoveCounters { .. } => PromptKind::MoveCounters,
        Op::CopyAttack => PromptKind::ChooseAttack,
        Op::HandToDeckTop | Op::SwitchHandWithTop => PromptKind::HandToDeckTop,
        Op::EvolveThisFromHand => PromptKind::AttachFromHand,
        Op::Heal {
            target: Target::MyAny | Target::MyBench,
            ..
        } => PromptKind::Heal,
        Op::HealChosen { .. } => PromptKind::Heal,
        Op::SwitchHealEx(_) => PromptKind::SwitchMine,
        Op::DiscardEnergyThis { .. } | Op::EnergyToHand(_) => PromptKind::DiscardEnergy,
        Op::MoveEnergy { .. } | Op::MoveEnergyAnyToThis(_) | Op::MoveEnergyAny(_) => {
            PromptKind::MoveEnergy
        }
        Op::MultiplyCounters { .. } | Op::CountersOnChosen { .. } => PromptKind::PlaceCounters,
        Op::DamageRepeat { .. } => PromptKind::DamageTo,
        Op::MarkChosen { .. } => PromptKind::Heal,
        Op::Devolve(_) => PromptKind::Heal,
        Op::CopyOppActiveAttack(_) => PromptKind::ChooseAttack,
        Op::MayShuffleEnergyThis(_) | Op::MayShuffleThisIntoDeck => PromptKind::UseAbility,
        Op::CopyBenchAttack(_) => PromptKind::ChooseAttack,
        Op::SwapWithDiscard(_) => PromptKind::SwapPokemon,
        Op::SearchNamedLikeOpp => PromptKind::Search,
        Op::EnergyToHandFrom(..) => PromptKind::DiscardEnergy,
        Op::DiscardToolSpecialOrStadium | Op::DiscardTools { .. } | Op::DiscardToolsToLimit => {
            PromptKind::DiscardEnergy
        }
        Op::MayDiscardStadium
        | Op::MayHeldToHand(_)
        | Op::MayDiscardStadiumBonus(_)
        | Op::MayDiscardHandForBonus(_)
        | Op::MaySwapHeldWithOppPrize
        | Op::MayPrizeUpBonus(_) => PromptKind::UseAbility,
        Op::OppDiscards(_) | Op::OppDiscardsDownTo(_) => PromptKind::OppDiscardsFromHand,
        Op::DiscardDownTo(_) => PromptKind::DiscardFromHand,
        Op::FromOppHand { .. } | Op::UseOppSupporter => PromptKind::ChooseFromOppHand,
        // The Pokémon first; then its attack (`effect_prompt`: `ChooseAttack`).
        Op::CopyHeldAttack => PromptKind::LookTop,
        Op::EvolveFromDeck(_)
        | Op::EvolveFromDeckWith(_)
        | Op::EvolveThisSkipFromDeck(_)
        | Op::EvolveEachFromDeck
        | Op::EvolveAgainFromDeck => PromptKind::Search,
        Op::DevolveChosenToHand(_) => PromptKind::Heal,
        Op::KeepOppBench(_) => PromptKind::Heal,
        Op::AttachOppDiscard { .. } => PromptKind::AttachFromDiscard,
        Op::GustBasic => PromptKind::Gust,
        Op::MoveEnergyToActive(_) => PromptKind::MoveEnergy,
        Op::RareCandy => PromptKind::AttachFromHand,
        Op::ChooseMode(_) | Op::ChooseOneOrBoth => PromptKind::ChooseMode,
        // "You may ...".
        Op::MayFor { .. } => PromptKind::UseAbility,
        Op::OppEnergyToHand(_) => PromptKind::DiscardEnergy,
        // On one chosen Pokémon; on the opponent's Active or the Attacker there is no choice.
        Op::CountersOn {
            target: Target::OppAny | Target::OppBench,
            ..
        } => PromptKind::PlaceCounters,
        // Energy acceleration, by the zone the card comes from.
        Op::AttachAny {
            zone: Zone::Deck, ..
        } => PromptKind::Search,
        Op::AttachAny {
            zone: Zone::Discard,
            ..
        } => PromptKind::AttachFromDiscard,
        Op::AttachAny {
            zone: Zone::Hand, ..
        } => PromptKind::AttachFromHand,
        Op::AttachAnyTimes {
            zone: Zone::Deck, ..
        }
        | Op::AttachToEachFromDeck(..) => PromptKind::Search,
        Op::AttachAnyTimes {
            zone: Zone::Discard,
            ..
        } => PromptKind::AttachFromDiscard,
        Op::AttachAnyTimes {
            zone: Zone::Hand, ..
        } => PromptKind::AttachFromHand,
        Op::ShuffleOppBenchedIntoDeck | Op::ShuffleMyBenchedIntoDeck => PromptKind::Heal,
        Op::MoveEnergyThisToNew => PromptKind::MoveEnergy,
        Op::DiscardEnergyFromHealed => PromptKind::DiscardEnergy,
        Op::ScoopUpChosen => PromptKind::Heal,
        Op::RecoverOne => PromptKind::ChooseMode,
        Op::AskOppPrizes => PromptKind::UseAbility,
        Op::HeldBasicsToOppBench => PromptKind::LookTop,
        Op::HandToDeckBottomOne => PromptKind::HandToDeckTop,
        Op::DiscardToolAndSpecialChosen => PromptKind::DiscardEnergy,
        Op::SwitchMoveEnergy(_) => PromptKind::SwitchMine,
        Op::MoveEnergyToOne { .. } => PromptKind::MoveEnergy,
        Op::DiscardEnergyFromTimes(..) => PromptKind::DiscardEnergy,
        Op::SearchTimes { .. } => PromptKind::Search,
        Op::KnockOutChosen(_) | Op::ShuffleOppIntoDeck(_) => PromptKind::Heal,
        Op::CopyOppAnyAttack => PromptKind::Heal,
        Op::LookOppPrize | Op::TurnOppPrizeUp => PromptKind::ChooseMode,
        Op::HeldBackInOrder(_) => PromptKind::LookTop,
        Op::MoveEnergySpreadToBench => PromptKind::MoveEnergy,
        Op::ScoopUpBench => PromptKind::Heal,
        Op::PlaceOwnCountersForDamage(_) => PromptKind::ChooseMode,
        Op::RevealFromHand { .. } => PromptKind::DiscardFromHand,
        Op::OppHandToDeck(_) => PromptKind::OppDiscardsFromHand,
        Op::HandIntoDeckUpTo { .. } => PromptKind::DiscardFromHand,
        // The Pokémon first; then the opponent's guess (`effect_prompt`: `ChooseMode`).
        Op::TymeGuess => PromptKind::HandToDeckTop,
        Op::OppAttachFromHand { .. } => PromptKind::AttachFromHand,
        Op::Require(_)
        | Op::FirstTurnSupporter
        | Op::ShuffleDeck
        | Op::ShuffleHandIntoDeck(_)
        | Op::Draw(..)
        | Op::DrawPrizeBonus { .. }
        | Op::FlipOrStop
        | Op::FlipOrStopOnHeads
        | Op::AttackDamage
        | Op::BonusDamage(..)
        | Op::FlipUntilTailsBonus(_)
        | Op::Times(_)
        | Op::BonusPer(..)
        | Op::DiscardAllEnergyThis
        | Op::HeldToolToThis
        | Op::Inflict(..)
        | Op::CountersOn { .. }
        | Op::LockItemsNextTurn
        | Op::Mark { .. }
        | Op::LockThisAttack
        | Op::LockThisAttackUntilLeaves
        | Op::RevealTopTimes { .. }
        | Op::DamageEachPer { .. }
        | Op::Ignore(_)
        | Op::ExAttackBonus(_)
        | Op::TurnAttackBonus(..)
        | Op::TeraExtraPrize
        | Op::ExtraPrizeThisAttack
        | Op::ReturnThisToHand
        | Op::ShuffleThisIntoDeck
        | Op::StopUnless(_)
        | Op::DiscardDeckTop
        | Op::HeldToDeckTop
        | Op::LookTop(_)
        | Op::LookBottom(_)
        | Op::HeldToDeckBottom
        | Op::HeldIntoDeck
        | Op::DiscardStadium
        | Op::DiscardAttached { .. }
        | Op::AddDamage(_)
        | Op::FlipCoins { .. }
        | Op::FlipCoinsTimes(_)
        | Op::FlipUntilTailsTimes
        | Op::DamageEach { .. }
        | Op::DrawUntil { may: false, .. }
        | Op::DiscardHand
        | Op::MillOpp(_)
        | Op::Heal { .. }
        | Op::HealEach { .. }
        | Op::HealMineThenEndTurn(_)
        | Op::HealDealt
        | Op::HealAttached(_)
        | Op::HandToDeckBottom(_)
        | Op::RevealHand(_)
        | Op::DiscardRandom(_)
        | Op::DiscardRandomDownTo(_)
        | Op::RandomToDeck(_)
        | Op::DrawPer(_)
        | Op::HealPer { .. }
        | Op::EndTurn
        | Op::DiscardOtherCopy
        // Damage counts.
        | Op::LessPer(..)
        | Op::FlipPerTimes(_)
        | Op::FlipPerTails(_)
        | Op::OppHandDiscardAll(_)
        | Op::TakePrizes(_)
        | Op::DiscardAllThis { .. }
        | Op::DiscardIntoDeck(_)
        // Damage counters.
        | Op::CountersEach { .. }
        | Op::CountersUntilHp { .. }
        // Snipes paid with Energy.
        | Op::EnergyThisTo(_)
        // Next-turn markers.
        | Op::BoostThisAttack(_)
        // Knock Out by effect.
        | Op::KnockOut(_)
        | Op::Retaliate
        | Op::WinGame
        | Op::DrawTimes(_)
        | Op::CountersOnAttached(_)
        | Op::SwitchThisToActive
        | Op::RecoverThis
        | Op::InflictActives { .. }
        | Op::InflictTwo(..)
        | Op::ConditionCounters(..)
        | Op::DamageFlipEach(_)
        | Op::FlipBranch { .. }
        | Op::CountersOnAttackerThenDiscardTool(_)
        | Op::DrawEach { .. }
        | Op::LockStadiumsNextTurn
        | Op::LockEvolveNextTurn
        | Op::NoCostWhenAffected
        | Op::HeldAllToHand
        | Op::AttackFirstTurn
        | Op::DevolveOpp
        | Op::HandsBottomThenCoinDraw
        | Op::PrizesToDeckAndBack
        | Op::RevealOppTop(_)
        | Op::LookOppTop(_)
        | Op::HeldIntoOppDeck
        | Op::HeldToDiscard
        | Op::DrawUntilCount(_)
        | Op::CantUseIf(_)
        | Op::CantUseUnless(_)
        | Op::LockSupportersNextTurn
        | Op::TimesToBonus(_)
        | Op::CountersOnAbilities(_)
        | Op::FlipAllOrStop(_)
        | Op::TeamTakesLessNextTurn(..)
        | Op::MultiplyCountersEach { .. }
        | Op::TrainerCoinNextTurn
        | Op::DiscardTopTimes(..)
        | Op::DrawKeepTrainer { .. }
        | Op::HandToDeckBottomRedraw
        | Op::DiscardHandAtEnd(_)
        | Op::NamedExtraPrize(..)
        | Op::RandomToDeckTimes
        | Op::HealAllDiscardEnergy { .. }
        | Op::LockPoisonedRetreatNextTurn
        | Op::UseDiscardedSupporter
        | Op::MillOppTimes
        | Op::FlipUntilTailsHeads
        | Op::CostIfDamaged(_)
        | Op::DevolveToHand(_)
        | Op::KnockOutEachHpAtMost(_)
        | Op::DiscardDeckBottom
        | Op::ThisToDeckTop
        | Op::DiscardPokemon(_)
        | Op::DiscardTopBothForBonus { .. }
        | Op::TeamAttackLock { .. }
        | Op::FlipBonusByHeads { .. }
        | Op::FlipAfter(_)
        | Op::FlipAfterPer(_)
        | Op::RevealBottomTimes { .. }
        | Op::RevealRandomOppHand => return None,
    };
    Some(kind)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Trigger {
    Play,
    Attack,
    Activated {
        once_per_turn: bool,
        name_limit: Option<&'static str>,
    },
    OnBenchFromHand {
        name_limit: Option<&'static str>,
    },
    /// The Ability puts its own card from the hand onto the Bench (Talonflame ex); it is used
    /// with `PlayBasic(card)`.
    FromHand {
        name_limit: Option<&'static str>,
    },
    /// Offered (`Yes` / `Done`) after its card is played from the hand to evolve a Pokémon: the
    /// Evolve action or Rare Candy, not an effect that evolves from the deck (`turn::evolve`).
    OnEvolveFromHand {
        name_limit: Option<&'static str>,
    },
    /// Special Energy attached from the hand to a Pokémon of this type (`None`: any Pokémon).
    OnAttach(Option<EnergyType>),
    /// Always on; named rule hooks read it.
    Passive(Passive),
    /// Tool: the holder is Active and takes attack damage from the opponent.
    OnDamagedActive,
    /// Stadium: playing it runs nothing; `UseStadium` runs the program (once per player per turn).
    StadiumAction,
    /// Tool: at the end of its owner's turn, before Pokémon Checkup, while the holder is Active
    /// (Powerglass; `effect::end_of_turn_tool`).
    EndOfTurnActive,
    /// Ability, or a working Tool: the owner's Pokémon with it, Knocked Out by damage from an attack
    /// of the opponent's Pokémon, runs the program afterwards (before the Prize cards and the
    /// promotions), with `active_only` only from the Active Spot (Maractus, Pecharunt, Amulet of Hope; `knockout::resolve_knockouts`). The frame is
    /// the owner's; `Target::Attacker` is the attacking Pokémon.
    OnKnockedOut {
        active_only: bool,
    },
    /// Ability, once during its owner's turn: offered (`Yes` / `Done`) after the frame or action
    /// that moved a Pokémon of the owner from the Bench to the Active Spot (`to_active`) or back
    /// (`turn::after_swap` notes it, `turn::offer_on_move` offers it): this Pokémon, or with `named`
    /// one of the owner's Pokémon with that name (Latios waits for Mega Latias ex).
    OnMove {
        to_active: bool,
        named: Option<&'static str>,
    },
    /// Ability, or a working Tool: like `OnKnockedOut`, but the program takes cards from the
    /// Knocked Out Pokémon. Its cards (the Pokémon, Energy and Tool) wait in the frame's `held`
    /// instead of the discard pile, and what the program leaves there goes to the discard pile
    /// when it ends (`knockout::resolve_knockouts`, `effect::finish`). Like every Knock Out
    /// reaction it comes before the promotions, so Energy moved to the Bench can reach the next
    /// Active (Heavy Baton, Miraidon's Photon Cord, Huntail's Diver's Catch).
    OnKnockedOutCards(KoCards),
    /// Ability: offered like `OnEvolveFromHand`, and also run like `OnKnockedOut { active_only:
    /// true }`, where the program's leading `MayFor` asks its owner (the offer skips it; Flygon's
    /// Sandy Flapping).
    OnEvolveOrKnockedOut,
    /// Ability: like `OnDamagedActive`, but in any slot, the Bench too ("If this Pokémon is
    /// damaged by an attack", with no "in the Active Spot"; Orthworm ex's Pummeling Payback).
    OnDamaged,
}

/// Which Knocked Out Pokémon an `OnKnockedOutCards` reaction takes cards from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KoCards {
    /// The Ability's Pokémon or the Tool's holder, Knocked Out in the Active Spot; with `Some(n)`
    /// only when its Retreat Cost (`passive::retreat_cost`) is exactly n (Heavy Baton).
    Active(Option<u8>),
    /// Each of the owner's Pokémon of the type (`passive::types`), the Ability's own Pokémon too;
    /// one reaction per Knocked Out Pokémon however many hold the Ability (Diver's Catch).
    MineOfType(EnergyType),
}

/// Rules of a card that need no program steps, only a hook in the engine.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Passive {
    /// Ability: the owner's Pokémon passing the filter are shielded from the effects of the
    /// opponent's attacks (Repelling Veil; `damage::shielded`).
    TeamPreventEffects(Filter),
    /// Stadium: each player's Pokémon of the type can evolve into a Pokémon of the type the turn
    /// they were put into play, except in their owner's first turn (Forest of Vitality;
    /// `passive::may_evolve_now`).
    EvolveSameTurn(EnergyType),
    /// Ability: this Pokémon can't get the Special Condition (Hoothoot's Insomnia;
    /// `passive::immune_to`).
    ImmuneTo(Special),
    /// Tool: an Ancient Pokémon holder gets +n HP and no Special Conditions (Ancient Booster Energy
    /// Capsule; `passive::max_hp`, `passive::condition_immune`). The text is the subtype.
    SubtypeHpNoConditions(&'static str, u16),
    /// Ability, only while Active: the opponent's Poisoned Pokémon gets n more damage in Pokémon
    /// Checkup (Pecharunt; `passive::checkup_extra`).
    OppPoisonedMore(u16),
    /// Ability, from anywhere in play, per holder: the opponent's Burned Pokémon gets n more damage
    /// in Pokémon Checkup (Magmortar; `passive::checkup_extra`).
    OppBurnedMore(u16),
    /// Stadium: every Poisoned Pokémon that does not have the type gets n more damage in Pokémon
    /// Checkup, both players (Perilous Jungle; `passive::checkup_extra`).
    PoisonedNonTypeMore(EnergyType, u16),
    /// Ability: if this Pokémon is still Asleep after the Checkup coin, it heals all damage
    /// (Snorlax; `checkup::pokemon_checkup`).
    HealAllIfAsleep,
    /// Ability: under Festival Grounds this Pokémon may attack twice in a turn (Festival Lead;
    /// `attack::attack_again`).
    AttackTwice,
    /// Special Energy: a holder of the type has no Retreat Cost (Magnetic Metal Energy;
    /// `passive::retreat_cost`).
    NoRetreatForType(EnergyType),
    /// Ability: the owner's Pokémon with a unit of the type attached have no Retreat Cost
    /// (Archaludon; `passive::retreat_cost`).
    TeamNoRetreatWithEnergy(EnergyType),
    /// Tool: the holder's Retreat Cost is `n` less; with `hp` or less HP left it has none (Rescue
    /// Board; `passive::retreat_cost`).
    RetreatLessFreeAtHp(u8, u16),
    /// Tool: while its holder is Active, the Retreat Cost of both Active Pokémon is `n` more
    /// (Gravity Gemstone).
    ActivesRetreatMore(u8),
    /// Stadium: a Pokémon passing the filter (both players') has a Retreat Cost `n` less
    /// (Paradise Resort).
    StadiumRetreatLess(Filter, u8),
    /// Ability: while Benched, the owner's Active has a Retreat Cost `n` less, per Pokémon
    /// (Toedscruel, Zoroark).
    BenchedActiveRetreatLess(u8),
    /// Ability: with no Energy card attached this Pokémon has no Retreat Cost (Agile, Melt Away).
    NoRetreatWithoutEnergy,
    /// Ability: while the opponent has a Pokémon ex in play this Pokémon has no Retreat Cost
    /// (Wimpod).
    NoRetreatVsEx,
    /// Ability: the opponent's Active passing the filter has a Retreat Cost `n` more, per holder
    /// (Ariados Big Net, Mega Chandelure ex).
    OppActiveRetreatMore(Filter, u8),
    /// Special Energy: every type, 1 unit; the Knocked Out holder (by attack damage) gives 1 fewer
    /// Prize card, once per game per player (Legacy Energy; `energy::card_units`,
    /// `knockout::legacy_pick`).
    LegacyEnergy,
    /// Special Energy: effects of the opponent's attacks don't reach a holder of the type
    /// (Rocky Fighting Energy; `damage::shielded`).
    PreventEffectsForType(EnergyType),
    /// Special Energy: a holder of the type can't have Special Conditions (Bubbly Water Energy;
    /// `passive::condition_immune`).
    NoConditionsForType(EnergyType),
    /// Special Energy: goes to the hand after an attack of its Fire holder discarded it (Nitro Fire
    /// Energy; `effect::discard_attacker_energy`, `reattach_energy`).
    ToHandAfterAttack(EnergyType),
    /// Special Energy: a Benched holder of the type takes no attack damage (Shadowy Darkness
    /// Energy; `passive::damage_taken`).
    BenchNoDamageForType(EnergyType),
    /// Special Energy: a holder of the type deals `n` more damage to the Active, per card (Voltaic
    /// Lightning Energy; `damage::deal_attack_damage`).
    DealsMoreForType(EnergyType, u16),
    /// Special Energy: attaches from the hand only to a Pokémon whose name starts with the text;
    /// attached to any other Pokémon it is discarded (Team Rocket's Energy; `energy::can_attach`
    /// and `energy::sweep`).
    OnlyOnNamed(&'static str),
    /// Special Energy: 3 Colorless units on an Evolution, 1 otherwise; discarded at the end of
    /// its owner's turn (Ignition Energy; `energy::card_units`, `energy::end_of_turn`).
    IgnitionEnergy,
    /// Special Energy: attached from the hand to a Benched Pokémon, that Pokémon switches with the
    /// Active (Jet Energy; `turn::apply`).
    SwitchOnBenchAttach,
    /// `EveryTypeOn(filter, n)`, Special Energy: on a Pokémon passing the filter (`BasicPokemon`:
    /// plays as a Basic; `Stage2`: a Stage 2 on top) it provides every type, `n` units at a time;
    /// elsewhere what the card provides (Prism Energy, Neo Upper Energy; `energy::card_units`).
    EveryTypeOn(Filter, u8),
    /// Special Energy: every type, 1 unit; Colorless while its Pokémon has another Special Energy
    /// attached (Luminous Energy; `energy::card_units`).
    EveryTypeAlone,
    /// Ability: each Basic Energy of the type attached to the owner's Pokémon provides 2 units;
    /// it doesn't stack (Meganium Wild Growth; `energy::card_units`).
    DoubleBasicEnergy(EnergyType),
    /// Boomerang Energy: goes back to its Pokémon after an attack effect discarded it.
    ReturnAfterAttack,
    /// Latias ex Skyliner: the owner's Basic Pokémon in play have no Retreat Cost.
    NoRetreatForBasics,
    /// Lillie's Clefairy ex Fairy Zone: the opponent's Dragon Pokémon are weak to Psychic (x2).
    OppDragonWeakToPsychic,
    /// Kyurem Plasma Bane: this Pokémon's attack `attack` costs Colorless while the opponent's
    /// discard pile has a card with `name` in its name.
    ColorlessAttackIfOppDiscardHas {
        attack: &'static str,
        name: &'static str,
    },
    /// Mew ex Memory Helix: the Active may use the attacks of the owner's Benched Pokémon.
    UseBenchAttacks,
    /// Iron Thorns ex Initialization: while Active, Pokémon ex (not Future) have no Abilities.
    RuleBoxNoAbilities,
    /// Legendary Pyroduct (Stadium): Stage 1 and Stage 2 Pokémon have no Abilities.
    EvolutionsNoAbilities,
    /// Team Rocket's Watchtower (Stadium): Colorless Pokémon in play (`passive::types`, so also
    /// Antique fossils) have no Abilities.
    ColorlessNoAbilities,
    /// Hero's Cape (Tool): the holder gets +HP.
    ExtraHp(u16),
    /// Gravity Mountain (Stadium): Stage 2 Pokémon get -HP.
    Stage2HpMinus(u16),
    /// N's Castle (Stadium): Pokémon whose name starts with the prefix have no Retreat Cost.
    NamedNoRetreat(&'static str),
    /// Bloodmoon Ursaluna ex Seasoned Skill: `attack` costs Colorless less per Prize card the
    /// opponent has taken.
    ColorlessLessPerOppPrize { attack: &'static str },
    /// Binding Mochi (Tool): while the holder is Poisoned, its attacks do `n` more damage to the
    /// opponent's Active Pokémon (the hook is `damage::deal_attack_damage`).
    PoisonedDealsMore(u16),
    /// Area Zero Underdepths (Stadium): a player with a Tera Pokémon in play can have 8 Benched
    /// Pokémon (the hook is `passive::bench_limit`).
    TeraBenchEight,
    /// This Pokémon takes `n` less attack damage, after Weakness and Resistance (Ability).
    TakesLess(u16),
    /// No attack damage reaches this Pokémon from an attacker passing the filter (Ability).
    PreventDamageFrom(Filter),
    /// Shaymin Flower Curtain: the owner's Benched Pokémon without a Rule Box take no attack
    /// damage.
    BenchNoRuleBoxSafe,
    /// While this Pokémon is Active, attacks of the opponent's Active do `n` less damage to the
    /// Active, before Weakness and Resistance (`passive::opp_deals_less`, step 2).
    OppActiveDealsLess(u16),
    /// Full HP and Knocked Out by attack damage: it keeps 10 HP instead (Sturdy, or Survival
    /// Brace, which is then discarded; `passive::survives`).
    SurvivesAtFullHp,
    /// Berry (Tool): `n` less attack damage from an attacker of the type, after Weakness and
    /// Resistance, then the Berry is discarded.
    TakesLessFromType(EnergyType, u16),
    /// Stadium: Pokémon passing the filter (both players') take `n` less attack damage.
    StadiumTakesLess(Filter, u16),
    /// Neutralization Zone (Stadium): Pokémon without a Rule Box take no attack damage from
    /// Pokémon ex.
    NoRuleBoxSafeFromEx,
    /// Ability or Special Energy: effects of the opponent's attacks don't reach this Pokémon
    /// (`damage::shielded`; damage is not an effect).
    PreventEffects,
    /// Ability: also the effects of the opponent's Abilities.
    PreventEffectsAndAbilities,
    /// While Benched: no damage and no effects from the opponent's attacks.
    BenchSafe,
    /// The owner's Benched Pokémon take no damage and no effects from the opponent's attacks.
    TeamBenchSafe,
    /// Battle Cage (Stadium): no damage counters on Benched Pokémon from the opponent's attacks
    /// and Abilities (`passive::bench_counters_blocked`).
    BenchNoCounters,
    /// Tool: the holder, named with the prefix, Knocked Out by attack damage gives 1 fewer
    /// Prize card (`knockout::prizes_for`).
    FewerPrizesNamed(&'static str),
    /// Ability: the owner's Pokémon of the type Knocked Out by damage from an ex give 1 fewer
    /// Prize card, once however many Pokémon have it.
    FewerPrizesTypeVsEx(EnergyType),
    /// Ability: this Pokémon Knocked Out by damage from an ex gives no Prize cards.
    NoPrizesVsEx,
    /// Ability: this Pokémon gives 1 fewer Prize card while the owner has a Pokémon with exactly
    /// this name in play.
    FewerPrizesWithInPlay(&'static str),
    /// Stadium: Pokémon of the type (both players') Knocked Out by attack damage give 1 fewer.
    FewerPrizesForType(EnergyType),
    /// Ability of the attacker: its attack Knocking Out a Basic Pokémon takes 1 more Prize card.
    MorePrizesVsBasic,
    /// Jamming Tower (Stadium): Tools have no effect (`passive::tools_work`). They stay attached.
    ToolsOff,
    /// Air Balloon (Tool): the holder's Retreat Cost is `n` less.
    RetreatLess(u8),
    /// Growing Grass Energy: the holder gets +HP when it has this type (`passive::max_hp`).
    TypeExtraHp(EnergyType, u16),
    /// Genesect Ability: with a Tool attached, the opponent can't play ACE SPEC cards from their
    /// hand (`passive::ace_spec_locked`).
    OppNoAceSpec,
    /// Festival Grounds (Stadium): a Pokémon with any Energy attached can't have Special
    /// Conditions and recovers from them (`passive::condition_immune`).
    EnergizedNoConditions,
    /// Antique fossil (Item rule): played to the Bench as a Basic Pokémon with this HP and no
    /// type, can't retreat, immune to Special Conditions, may be discarded from play
    /// (`passive::fossil_hp`; the actions are `PlayBasic` and `UseAbility { slot, index: 1 }`).
    PlayAsBasic(u16),
    /// Ability: while this Pokémon is Active, all of the owner's Pokémon take `n` less attack
    /// damage, after Weakness and Resistance (`passive::damage_taken`).
    ActiveTeamTakesLess(u16),
    /// Ability: while this Pokémon is Benched, attacks do no damage to it.
    BenchNoDamage,
    /// Flutter Mane Midnight Fluttering: while this Pokémon is Active, the opponent's Active has no
    /// Abilities, except holders of this passive (`passive::abilities_on`).
    OppActiveNoAbilities,
    /// Tool: the holder's attacks do `n` more damage to the opponent's Active Pokémon ex, only if
    /// the holder has no Rule Box when `no_rule_box` (Brave Bangle, Maximum Belt; `damage` step 2).
    ToolDealsMoreVsEx { n: u16, no_rule_box: bool },
    /// Ability: the owner's Pokémon with the subtype, except those named like this holder, do `n`
    /// more damage to the opponent's Active Pokémon, per holder (Iron Crown ex; `damage` step 2).
    TeamSubtypeDealsMore(&'static str, u16),
    /// Ability: with 2 or more damage counters on it, this Pokémon's attacks do `n` more damage to
    /// the opponent's Active Pokémon (Annihilape's Lose Cool; `damage` step 2).
    DamagedDealsMore(u16),
    /// Ability: attack damage that would Knock this Pokémon Out is stopped on a coin flip of heads,
    /// leaving 10 HP (Annihilape's Durable Body; `passive::survives`).
    SurvivesOnHeads,
    /// Stadium: attacks of every Tera Pokémon in play (both players') cost `n` Colorless more
    /// (`passive::attack_cost`).
    TeraAttacksCostMore(u8),
    /// Ability: with Pokémon named Tornadus, Thundurus, Landorus and Enamorus in play, the owner's
    /// holder's attacks ignore every Colorless in their cost (`passive::attack_cost`).
    IgnoreColorlessWithFour,
    /// Ability: while it works, no Ability anywhere (either player's) that Knocks its own Pokémon
    /// Out can be used (Psyduck's Damp; `passive::self_ko_blocked`).
    NoSelfKoAbilities,
    /// Ability: while it works, damage counters can't be moved from one Pokémon to another
    /// (Patrat; `passive::counters_cant_move`).
    CountersCantMove,
    /// Ability: while it works and the owner's Active is a Darkness Pokémon hit by an attack, 1
    /// damage counter goes on the Attacking Pokémon per holder in play (Spiteful Swirl;
    /// `passive::team_dark_retaliate`).
    TeamDarkRetaliate(u8),
    /// Ability: in Pokémon Checkup, 1 damage counter per working holder on each Pokémon in play
    /// with a working Ability, both players', except ones named like the holder (Froslass's
    /// Freezing Shroud; `checkup::pokemon_checkup`).
    CheckupCountersOnAbilities,
    /// Stadium: every heal (both players') heals twice as much (Legendary Trench; `effect::heal`).
    HealsDouble,
    /// Lively Stadium: every Basic Pokémon in play (both players') gets +HP (`passive::max_hp`).
    BasicHpPlus(u16),
    /// Tool: the holder, named with the prefix, gets +HP (Cynthia's Power Weight; `passive::max_hp`).
    NamedExtraHp(&'static str, u16),
    /// Tool: attacks of the holder, named exactly this, do `n` more damage to the opponent's
    /// Active Pokémon ex (Light Ball; `passive::attack_bonus`).
    NamedDealsMoreVsEx(&'static str, u16),
    /// Tool: the holder takes `n` less attack damage from an attacker with a working Ability,
    /// after Weakness and Resistance (Sacred Charm; `passive::damage_taken`).
    TakesLessFromAbility(u16),
    /// Ability: this Pokémon gets `n` more HP per unit of Energy of the type attached (Conkeldurr;
    /// `passive::max_hp`).
    HpPerEnergy(EnergyType, u16),
    /// Ability: with any Energy of the type attached this Pokémon gets +HP, and its attacks do
    /// more damage to the opponent's Active (Okidogi; `passive::max_hp`, `passive::attack_bonus`).
    HpAndDamageWithEnergy(EnergyType, u16, u16),
    /// Ability: this Pokémon's attacks cost Colorless less for each card in the owner's discard
    /// pile whose name starts with the text (Crabominable; `passive::attack_cost`).
    ColorlessLessPerDiscard(&'static str),
    /// Ability: all of the owner's Pokémon take `n` less attack damage, per working holder in play
    /// (Bronzong; `passive::damage_taken`).
    TeamTakesLess(u16),
    /// Ability: while this Pokémon is Active, it can evolve in its owner's first turn and the turn
    /// it was put into play (Eevee; `passive::evolve_window`, `passive::may_evolve_now`).
    EvolveFirstTurnOrPlayed,
    /// Ability: with any Energy of the type attached, attack damage to this Pokémon is stopped on
    /// a coin flip of heads (Fezandipiti; `passive::coin_prevents`, `damage::deal_attack_damage`).
    HeadsPreventsDamageWithEnergy(EnergyType),
    /// Ability: attacks of the owner's Pokémon whose name starts with the text do `n` more damage
    /// to the opponent's Active, per working holder (Cynthia's Roserade; `passive::attack_bonus`).
    TeamNamedDealsMore(&'static str, u16),
    /// Tool: attacks of a holder whose name starts with the text cost `n` Colorless less and do
    /// `more` more damage to the opponent's Active (Hop's Choice Band; `passive::attack_cost`,
    /// `passive::attack_bonus`).
    NamedCostLessDealsMore(&'static str, u8, u16),
    /// Tool: while the owner has more Prize cards left than the opponent, the holder's attacks cost
    /// `n` Colorless less (Counter Gain; `passive::attack_cost`).
    CostLessIfMorePrizes(u8),
    /// Stadium: attacks of every Pokémon whose name starts with the text (both players') do `more`
    /// more damage to the opponent's Active (Postwick; `passive::attack_bonus`).
    StadiumNamedDealsMore(&'static str, u16),
    /// Ability: while it works, the opponent's Active Pokémon can't be healed (Yveltal;
    /// `effect::heal`).
    OppActiveCantHeal,
    /// Ability: this Pokémon can't attack unless its owner has `n` or more Pokémon whose name starts
    /// with the text in play (Team Rocket's Mewtwo ex; `attack::guard`).
    AttackNeedsNamedInPlay(&'static str, u8),
    /// Ability: this Pokémon's attacks do `n` more damage to the opponent's Active when it has an
    /// Ability (Galvantula; `passive::attack_bonus`).
    DealsMoreVsAbility(u16),
    /// Ability: with another Pokémon named like the holder in play, the owner's Basic Colorless
    /// Pokémon take `n` less attack damage, once however many holders (Bouffalant;
    /// `passive::damage_taken`).
    BasicColorlessTakesLessWithOther(u16),
    /// Ability: each of the owner's evolved Pokémon can use the attacks of its previous Evolutions
    /// (Relicanth; `attack::attack_list`).
    EvolvedUseOldAttacks,
    /// Ability: this card in the opening hand may be put face down as the Active Pokémon
    /// (Cinderace; `setup::legal_actions`).
    StartActiveFromHand,
    /// Ability: this Pokémon gets `n` more HP per Prize card the opponent has taken (Brambleghast;
    /// `passive::max_hp`).
    HpPerOppPrizeTaken(u16),
    /// Ability: with a Pokémon of the owner passing the filter in play, this Pokémon's attacks do
    /// `n` more damage to the opponent's Active (Seviper; `passive::attack_bonus`).
    DealsMoreWithInPlay(Filter, u16),
    /// Ability: attacks of the owner's Pokémon passing the filter do `n` more damage to the
    /// opponent's Active; per working holder, or once however many with `stacks` false (Lilligant,
    /// Hop's Snorlax; `passive::attack_bonus`).
    TeamDealsMore {
        filter: Filter,
        n: u16,
        stacks: bool,
    },
    /// Ability: when the opponent's Active is Knocked Out, flip a coin; heads takes 1 more Prize
    /// card, once however many holders (Togekiss; `knockout::resolve_knockouts`,
    /// `knockout::settle`).
    ExtraPrizeOnKoCoin,
    /// Tool: a holder that isn't a Mega Evolution Pokémon ex takes `n` less attack damage from the
    /// opponent's Mega Evolution Pokémon ex, after Weakness and Resistance (Custom Vest;
    /// `passive::damage_taken`).
    NonMegaTakesLessFromMega(u16),
    /// Tool: the attacks of a Tera holder cost 1 Energy of any type less (Sparkling Crystal;
    /// `passive::attack_cost`).
    TeraCostsOneLess,
    /// Ability: attack damage to this Pokémon is stopped on a coin flip of heads (Cinccino ex's
    /// Smooth Coat; `passive::coin_prevents`, `damage::deal_attack_damage`).
    HeadsPreventsDamage,
    /// Ability: an Energy card the opponent attaches from their hand to 1 of their Pokémon puts
    /// `n` damage counters on that Pokémon, per working holder (Gengar ex's Gnawing Curse;
    /// `effect::attach_from_hand`).
    CountersOnOppHandAttach(u8),
    /// Ability: this Pokémon can't attack unless its owner has `n` or more cards in hand (Mega
    /// Golurk ex's Restricted Activation; `attack::guard`).
    AttackNeedsHand(u8),
    /// Tool: its holder can use the attacks printed on the Tool (Mega Rayquaza Cap;
    /// `attack::attack_list`).
    ToolAttack,
    /// Tool: a printed rule that does nothing there: the Mega Evolution ex Rule on Mega Rayquaza
    /// Cap (the holder keeps its own Prize count, `knockout::prizes_for`).
    NoEffect,
    /// Ability: this Pokémon can evolve into a Pokémon ex that evolves from the named Pokémon when
    /// that card is played from the hand (Eevee ex's Rainbow DNA; `passive::rainbow_dna`, read by
    /// the Evolve action only).
    EvolveIntoExFrom(&'static str),
    /// Ability: while the opponent's Active is a Pokémon ex, this Pokémon can evolve in its owner's
    /// first turn and the turn it was put into play (Luxio's Fighting Roar; `passive::evolves_early`).
    EvolveEarlyAgainstEx,
    /// Ability: while this Pokémon is Active, its opponent can't play Item cards (fossils too) or
    /// attach Pokémon Tool cards from their hand (Jellicent ex's Oceanic Curse;
    /// `passive::hand_locked`).
    OppNoItemsOrTools,
    /// Tool: its holder, if named exactly this, can use the attacks printed on the Tool (Core
    /// Memory; `attack::attack_list`).
    ToolAttackFor(&'static str),
    /// Tool: once during its owner's turn, right after an attack of its Colorless holder flipped
    /// coins, its owner may flip those coins again (Backtrack Badge; `effect::offer_reflip`).
    ReflipAttackCoins,
    /// Tool: the holder, a Pokémon with this subtype, has no Retreat Cost, and its attacks do this
    /// much more damage to the opponent's Active (before Weakness; Future Booster Energy Capsule;
    /// `passive::retreat_cost`, `passive::attack_bonus`).
    NoRetreatMoreDamage(&'static str, u16),
    /// Tool: like `ToolAttack`, and the Tool is discarded at the end of its owner's turn
    /// (`attack::attack_list`, `turn::close_turn`; Technical Machine: Fluorite).
    ToolAttackUntilEndOfTurn,
    /// Stadium: a Confused Pokémon of either player keeps the condition when it evolves or
    /// devolves (`passive::keeps_confusion`; Dizzying Valley).
    ConfusionStaysOnEvolve,
    /// Tool: the holder, if it is of the first type, takes this much less damage from attacks of
    /// Pokémon of one of the listed types (after Weakness and Resistance; `passive::damage_taken`;
    /// Thick Scale).
    TypeTakesLessFromTypes(EnergyType, &'static [EnergyType], u16),
    /// Stadium: it may be put into play only over a Stadium with this name, on the turn another
    /// Stadium was played too (`turn::can_play_trainer`); Pokémon with this name in play (`hp_name`,
    /// "Mega Floette ex") get +`hp` HP (`passive::max_hp`; Ange Floette).
    StadiumReplaces {
        replaces: &'static str,
        hp_name: &'static str,
        hp: u16,
    },
    /// Ability: no attack damage AND no effects from an attacker passing the filter reach this
    /// Pokémon (`passive::damage_taken`, `damage::shielded`; Carracosta, Milotic ex).
    PreventAllFrom(Filter),
    /// Ability: the effects of the opponent's Abilities don't reach this Pokémon
    /// (`damage::shielded`; Mega Clefable ex).
    PreventAbilityEffects,
    /// Ability: attack damage of this much or more is prevented, compared after every other
    /// modifier (`passive::damage_taken`; Drednaw).
    PreventDamageAtLeast(u16),
    /// Ability: this Pokémon takes `n` less attack damage from an attacker passing the filter,
    /// after Weakness and Resistance (Dewgong).
    TakesLessFrom(Filter, u16),
    /// Ability: when the opponent's Active Pokémon retreats, they flip a coin; tails: no Energy is
    /// paid and nothing is switched (`turn::start_retreat`; Goodra, not stacking).
    OppRetreatCoin,
    /// Ability: `n` damage counters on each Pokémon the opponent plays from the hand to evolve
    /// (`turn::evolve`; Team Rocket's Ampharos, not stacking).
    OppEvolveCounters(u8),
    /// Ability: the effects of the opponent's Supporter cards (and Item cards when `items`) played
    /// from the hand don't reach this Pokémon (`targets::blocked`).
    PreventTrainerEffects { items: bool },
    /// Ability, from anywhere in play, per holder: `n` damage counters on the opponent's Active
    /// Pokémon that moved to the Bench during their turn (`turn::after_swap`; Team Rocket's
    /// Dugtrio).
    OppBenchedCounters(u8),
    /// Ability: when the opponent's Active Pokémon moves to the Bench during their turn, their new
    /// Active Pokémon is Burned (`turn::after_swap`; Magcargo).
    OppNewActiveBurned,
    /// Ability: all of the owner's Pokémon in play get +n HP, once however many holders (Ludicolo's
    /// Vibrant Dance; `passive::max_hp`).
    TeamHpPlus(u16),
    /// Ability: the owner's Pokémon with a unit of the type attached take `n` less attack damage,
    /// after Weakness and Resistance; per working holder, or once with `stacks` false (Klinklang's
    /// Gear Coating, Aurorus's Tundra Wall; `passive::damage_taken`).
    TeamTakesLessWithEnergy(EnergyType, u16, bool),
    /// Ability, only while Active: attacks of the opponent's Basic Pokémon cost `n` Colorless more
    /// (Antique Root Fossil; `passive::attack_cost`).
    OppBasicAttacksCostMore(u8),
    /// Ability, only while Active: an Energy card its owner attaches from their hand heals `n`
    /// damage from that Pokémon (Magearna's Auto Heal; `effect::attach_from_hand`).
    HealOnHandAttach(u16),
    /// Ability, only while Active: the effects of the opponent's Supporter cards do nothing to the
    /// owner's Pokémon (Rhyperior's Wide Wall; `passive::trainer_effects_prevented`).
    SupporterEffectsPrevented,
    /// Ability, only while Active: when the opponent's Active moves to the Bench during their turn,
    /// the new Active is Confused (Mismagius ex's Swirling Prose; `effect::active_benched`).
    ConfuseOppNewActive,
    /// Ability, only while Active: the opponent can't play cards from their hand that pass the
    /// filter, except cards whose name starts with the text (Tyranitar: Items, Copperajah:
    /// Stadiums, Team Rocket's Arbok: Pokémon with an Ability except Team Rocket's;
    /// `passive::hand_locked`).
    OppNoPlay {
        filter: Filter,
        except: Option<&'static str>,
    },
    /// Ability, only while Benched: Benched Stage 2 Pokémon of both players have no Abilities
    /// (Gastrodon's Sticky Bind; `passive::abilities_on`).
    BenchStage2NoAbilities,
    /// Ability, only while Benched: the owner's Pokémon whose name starts with the text take `n`
    /// less attack damage, once however many holders (Steven's Carbink; `passive::damage_taken`).
    BenchTeamTakesLessNamed(&'static str, u16),
    /// Ability, only while Benched: no attack damage reaches the owner's Pokémon from an attacker
    /// with `n` or fewer units of Energy attached (Bastiodon; `passive::damage_taken`).
    BenchPreventsDamageFromFewEnergy(u16),
    /// Ability: this Pokémon's attacks cost Colorless less for each of the opponent's Benched
    /// Pokémon (Incineroar ex; `passive::attack_cost`).
    ColorlessLessPerOppBench,
    /// Ability: this Pokémon's attacks do `n` more damage to the opponent's Active for each Prize
    /// card the opponent has taken (Kingambit; `passive::attack_bonus`).
    DealsMorePerOppPrizeTaken(u16),
    /// Ability: attacks of the owner's Pokémon do `n` more damage to the opponent's Active passing
    /// the filter, per working holder (Carracosta; `passive::attack_bonus`).
    TeamDealsMoreVs(Filter, u16),
    /// Ability: attacks of the opponent's Active that has a Tool attached do `n` less damage, per
    /// working holder anywhere in play, also under Jamming Tower (Garbodor; `passive::opp_deals_less`).
    OppActiveWithToolDealsLess(u16),
    /// Ability: damage from this Pokémon's attacks to the opponent's Active isn't affected by any
    /// effects on it (Walking Wake ex; `damage::deal_attack_damage`).
    IgnoresDefenderEffects,
    /// Ability, only while Active: in Pokémon Checkup, `n` damage counters on each of the
    /// opponent's Basic Pokémon (Team Rocket's Tyranitar; `checkup::sand_stream`).
    CheckupCountersOnOppBasics(u8),
    /// Ability: when an effect of an opponent's attack discards this card from its owner's deck,
    /// the attacker's top `n` cards are discarded (Ferrothorn; `deck::execute`, `Op::MillOpp`).
    MillBack(u8),
    /// Ability: with `at_least` or more units of Energy passing the filter attached, this Pokémon
    /// gets `n` more HP (Alolan Exeggutor, Tyrantrum; `passive::max_hp`).
    HpWithEnergy {
        filter: Filter,
        at_least: u16,
        n: u16,
    },
    /// Ability: with any Energy attached this Pokémon takes `n` less attack damage, after Weakness
    /// and Resistance (Regirock; `passive::damage_taken`).
    TakesLessWithEnergy(u16),
    /// Ability: at full HP this Pokémon takes `n` less attack damage, after Weakness and
    /// Resistance (Steelix; `passive::damage_taken`).
    TakesLessAtFullHp(u16),
    /// Ability: this Pokémon Knocked Out by damage from an attack goes to its owner's hand, its
    /// whole stack; its attached cards are discarded (Gengar; `knockout::discard_knocked_out`).
    KoToHand,
    /// Ability: while Active, this Pokémon may attack in its owner's first turn, when it is turn 1
    /// (Meloetta ex; `attack::blocker`).
    AttacksOnFirstTurn,
    /// Ability: this Pokémon can evolve during its owner's first turn and the turn it was put into
    /// play while its owner has a Pokémon with exactly this name in play (Shelmet, Karrablast;
    /// `passive::evolves_early`).
    EvolveEarlyWithInPlay(&'static str),
    /// Ability: while its owner has a Pokémon with exactly this name in play, Weakness is x3
    /// instead of x2 for both Active Pokémon, once however many holders of either player (Illumise;
    /// `passive::weakness_factor`).
    WeaknessThreeWithInPlay(&'static str),
    /// Ability: with a Tera Pokémon in play, the named attack of this Pokémon costs exactly one
    /// Energy of the type (Azumarill's Glistening Bubbles; `passive::ability_cost`).
    AttackCostWithTera {
        attack: &'static str,
        cost: EnergyType,
    },
    /// Ability: with as many cards in hand as the opponent, this Pokémon's attacks do `n` more
    /// damage to the opponent's Active (Ampharos's Synchro Pulse; `passive::attack_bonus`).
    DealsMoreIfSameHand(u16),
    /// Ability: with as many cards in hand as the opponent, the named attack of this Pokémon has no
    /// cost (Noivern's Tuning Echo; `passive::ability_cost`).
    NoCostIfSameHand(&'static str),
    /// Ability: when its owner's Active Pokémon, whose name starts with the text, is damaged by an
    /// attack (even Knocked Out), `n` damage counters go on the Attacking Pokémon, per working
    /// holder anywhere in play (Wishiwashi's Counterattack Grouping; `passive::named_active_retaliate`,
    /// `damage::react`).
    NamedActiveRetaliate(&'static str, u8),
    /// Ability: while the opponent has exactly `n` cards in hand, the Colorless Energy in the
    /// costs of this Pokémon's attacks are ignored (Decidueye ex's Sniper's Eye;
    /// `passive::attack_cost`).
    IgnoreColorlessIfOppHand(u8),
    /// Ability: this Pokémon can't attack unless the opponent has a Pokémon ex in play (Slaking
    /// ex's Born to Slack; `passive::attack_forbidden`).
    CantAttackWithoutOppEx,
    /// Ability: as long as this Pokémon is in play, it is of exactly these types
    /// (`passive::types`; Carbink, Scovillain ex).
    IsTypes(&'static [EnergyType]),
    /// Ability: as long as this Pokémon has the named Tool attached, it is of exactly these types
    /// (`passive::types`; Iron Treads).
    IsTypesWithTool(&'static str, &'static [EnergyType]),
    /// Ability: this card is put into play only by the effect of the named Ability
    /// (`passive::may_enter_play`; Palafin ex's Hero's Spirit, "Zero to Hero").
    OnlyFromEffect(&'static str),
    /// Ability: the opponent's Pokémon in play and their attached cards can't be put into the
    /// opponent's hand (`passive::in_play_to_hand_locked`; Milotic's Mentally Calm).
    OppInPlayNoHand,
    /// Ability: each Pokémon of its owner whose name contains the text may have up to 2 Pokémon
    /// Tools attached (Rotom ex's Multi Adapter; `passive::tool_limit`).
    TwoToolsNamed(&'static str),
}

#[derive(Debug)]
pub struct Effect {
    pub trigger: Trigger,
    pub ops: Vec<Op>,
    /// The Energy a Special Energy provides; empty for every other text.
    pub provides: &'static [EnergyType],
    /// The test in `tests/rules/` that checks this program.
    pub test: &'static str,
}

fn play(ops: Vec<Op>) -> Effect {
    Effect {
        trigger: Trigger::Play,
        ops,
        provides: &[],
        test: "",
    }
}

fn stadium_action(ops: Vec<Op>) -> Effect {
    Effect {
        trigger: Trigger::StadiumAction,
        ops,
        provides: &[],
        test: "",
    }
}

/// A Tool or Stadium text that only needs a hook in the engine (`rules/passive.rs`).
fn passive_rule(p: Passive, ops: Vec<Op>) -> Effect {
    ability(Trigger::Passive(p), ops)
}

fn attack(ops: Vec<Op>) -> Effect {
    Effect {
        trigger: Trigger::Attack,
        ops,
        provides: &[],
        test: "",
    }
}

fn ability(trigger: Trigger, ops: Vec<Op>) -> Effect {
    Effect {
        trigger,
        ops,
        provides: &[],
        test: "",
    }
}

/// "Once during your turn", with no name limit.
pub(crate) const ACT: Trigger = Trigger::Activated {
    once_per_turn: true,
    name_limit: None,
};

fn special_energy(provides: &'static [EnergyType], trigger: Trigger, ops: Vec<Op>) -> Effect {
    Effect {
        trigger,
        ops,
        provides,
        test: "",
    }
}

/// A search that may stop early ("up to", "a card": the deck is hidden, so it may fail).
pub(crate) fn search(zone: Zone, filter: Filter, max: u8, dest: Dest) -> Op {
    Op::Search {
        zone,
        filter,
        max,
        dest,
        distinct_types: false,
        up_to: true,
    }
}

/// A search with no "up to": every card it can take, up to `max`, is taken ("Put a Pokémon from
/// your discard pile into your hand").
pub(crate) fn search_all(zone: Zone, filter: Filter, max: u8, dest: Dest) -> Op {
    Op::Search {
        zone,
        filter,
        max,
        dest,
        distinct_types: false,
        up_to: false,
    }
}

/// Key: (exact normalized text, is it an attack text). The same text may mean one thing on a
/// Trainer and another as an attack (Boss's Orders vs Pull).
type Table = HashMap<(&'static str, bool), Effect>;

/// Adds the program of `text`, naming the test that checks it.
fn add(m: &mut Table, test: &'static str, text: &'static str, mut e: Effect) {
    e.test = test;
    let old = m.insert((text, e.trigger == Trigger::Attack), e);
    assert!(old.is_none(), "two programs for one text: {text}");
}

// Keys are copied verbatim from data/cards.json, then attack texts of legal cards that fit a
// template (`templates/`) are added. Built once; lookup only, never iterated by the rules.
static EFFECTS: LazyLock<Table> = LazyLock::new(|| {
    let mut m = HashMap::new();
    trainers::add_all(&mut m);
    stadiums::add_all(&mut m);
    tools::add_all(&mut m);
    energy::add_all(&mut m);
    abilities::add_all(&mut m);
    attacks::add_all(&mut m);
    add_templates(&mut m);
    m
});

/// A text's template key and parameters, by text.
type Keys = BTreeMap<&'static str, (String, Vec<u16>)>;

/// Records the key of `text`; a text whose printings compute different keys goes to `diverging`.
fn note_key(keys: &mut Keys, diverging: &mut Vec<&'static str>, text: &'static str, own: &str) {
    let found = template_key(text, own);
    match keys.get(text) {
        Some(old) if *old != found => diverging.push(text),
        Some(_) => {}
        None => {
            keys.insert(text, found);
        }
    }
}

/// Template phase: once per attack and Ability text, while the table is built (never per
/// lookup). Cards printing the same text must compute the same key (the own attack or Ability
/// name makes keys differ); when they do not, no card gets a program. Returns those texts (a
/// test asserts none).
fn add_templates(m: &mut Table) -> Vec<&'static str> {
    let (mut attacks, mut abilities) = (Keys::new(), Keys::new());
    let (mut diverging, mut diverging_abilities) = (Vec::new(), Vec::new());
    for c in all_cards().iter().filter(|c| c.legal) {
        for a in &c.attacks {
            let text = a.text.as_str();
            if !text.is_empty() && !m.contains_key(&(text, true)) {
                note_key(&mut attacks, &mut diverging, text, &a.name);
            }
        }
        // Any supertype: Antique fossils (Trainers) print Abilities too.
        for a in &c.abilities {
            let text = a.text.as_str();
            if !m.contains_key(&(text, false)) {
                note_key(&mut abilities, &mut diverging_abilities, text, &a.name);
            }
        }
    }
    for (text, (key, params)) in attacks {
        if diverging.contains(&text) {
            continue;
        }
        if let Some((test, ops)) = template(&key, &params) {
            add(m, test, text, attack(ops));
        }
    }
    for (text, (key, params)) in abilities {
        if diverging_abilities.contains(&text) {
            continue;
        }
        if let Some((test, trigger, ops)) = ability_template(&key, &params) {
            add(m, test, text, ability(trigger, ops));
        }
    }
    diverging.extend(diverging_abilities);
    diverging
}

/// The program of an exact, normalized rule or Ability text. Card texts live as long as the
/// program (`all_cards`), hence `'static`: the table keys borrow them.
pub fn effect(text: &'static str) -> Option<&'static Effect> {
    EFFECTS.get(&(text, false))
}

/// The program of an exact, normalized attack text.
pub fn attack_effect(text: &'static str) -> Option<&'static Effect> {
    EFFECTS.get(&(text, true))
}

/// The program of the first rule text of every card that has one, built once (indexed by `CardId`).
static RULE_EFFECTS: LazyLock<Vec<Option<&'static Effect>>> = LazyLock::new(|| {
    all_cards()
        .iter()
        .map(|c| c.rules.iter().find_map(|r| effect(r)))
        .collect()
});

/// The program of the card's rule text (Trainer and Special Energy cards): the one definition
/// of "the card's program". The "Mega Evolution ex Rule" text has an empty program (`NoEffect`)
/// so the Tool printing it counts as implemented; every Mega Evolution Pokémon ex resolves to it
/// too, and no caller reads `NoEffect`. Mega Rayquaza Cap's `ToolAttack` rule must stay the first
/// match for that card.
pub fn rule_effect(id: CardId) -> Option<&'static Effect> {
    RULE_EFFECTS[id as usize]
}

/// The programs of a card's attacks and Abilities, by index.
struct CardEffects {
    attacks: Vec<Option<&'static Effect>>,
    abilities: Vec<Option<&'static Effect>>,
}

/// Built once (indexed by `CardId`), so the rules find a program without hashing its text.
static CARD_EFFECTS: LazyLock<Vec<CardEffects>> = LazyLock::new(|| {
    all_cards()
        .iter()
        .map(|c| CardEffects {
            attacks: c.attacks.iter().map(|a| attack_effect(&a.text)).collect(),
            abilities: c.abilities.iter().map(|a| effect(&a.text)).collect(),
        })
        .collect()
});

/// `attack_effect` of the text of attack `index` of card `id`.
pub fn attack_effect_at(id: CardId, index: u8) -> Option<&'static Effect> {
    *CARD_EFFECTS[id as usize].attacks.get(index as usize)?
}

/// `effect` of the text of Ability `index` of card `id`.
pub fn ability_effect(id: CardId, index: u8) -> Option<&'static Effect> {
    *CARD_EFFECTS[id as usize].abilities.get(index as usize)?
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cards::all_cards;
    use std::fs;
    use std::path::Path;

    #[test]
    fn every_key_is_a_card_text_and_requires_lead() {
        for ((text, is_attack), e) in EFFECTS.iter() {
            let found = all_cards().iter().any(|c| {
                if *is_attack {
                    c.attacks.iter().any(|a| a.text == *text)
                } else {
                    c.rules.iter().any(|r| r == text) || c.abilities.iter().any(|a| a.text == *text)
                }
            });
            assert!(found, "not a card text: {text}");
            let late_require = e
                .ops
                .iter()
                .skip_while(|op| matches!(op, Op::Require(_)))
                .any(|op| matches!(op, Op::Require(_)));
            assert!(!late_require, "Require after other operations: {text}");
        }
    }

    #[test]
    fn attack_and_rule_texts_have_separate_programs() {
        let gust = "Switch in 1 of your opponent's Benched Pokémon to the Active Spot.";
        assert_eq!(
            effect(gust).unwrap().ops,
            vec![Op::Require(Cond::OppHasBench), Op::Gust]
        );
        assert_eq!(
            attack_effect(gust).unwrap().ops,
            vec![Op::AttackDamage, Op::Gust]
        );
    }

    #[test]
    fn ability_templates_build_passive_programs() {
        for n in [30, 20] {
            let text = format!(
                "This Pokémon takes {n} less damage from attacks (after applying Weakness and Resistance)."
            );
            let found = all_cards()
                .iter()
                .flat_map(|c| &c.abilities)
                .find(|a| a.text == text)
                .expect("a card prints it");
            assert_eq!(
                effect(&found.text).unwrap().trigger,
                Trigger::Passive(Passive::TakesLess(n))
            );
        }
    }

    /// Every card printing a templated text computes the same key, so none is dropped.
    #[test]
    fn template_keys_agree_across_printings() {
        assert_eq!(add_templates(&mut Table::new()), Vec::<&str>::new());
    }

    /// Every program (an exact entry or a template arm that matched a card) names the test in
    /// `tests/rules/` that checks it.
    #[test]
    fn every_program_names_an_existing_test() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/rules");
        // Names of `fn`s that follow a `#[test]` (other attributes and comments may sit between).
        let mut tests = Vec::new();
        for entry in fs::read_dir(dir).unwrap() {
            let mut is_test = false;
            for line in fs::read_to_string(entry.unwrap().path()).unwrap().lines() {
                let line = line.trim();
                if line == "#[test]" {
                    is_test = true;
                } else if let Some(rest) = line.strip_prefix("fn ").filter(|_| is_test) {
                    tests.push(rest.split('(').next().unwrap().to_string());
                    is_test = false;
                } else if !(line.is_empty() || line.starts_with("#[") || line.starts_with("//")) {
                    is_test = false;
                }
            }
        }
        for (key, e) in EFFECTS.iter() {
            assert!(
                tests.iter().any(|t| t == e.test),
                "{key:?} names a missing test {}",
                e.test
            );
        }
    }

    /// Nested and queued frames start at op 0 without skipping `Require`s, so these programs
    /// (attacks, damage reactions such as Lucky Helmet, and Knock Out reactions) must not contain one.
    #[test]
    fn attack_and_damage_reaction_programs_have_no_require() {
        for ((text, _), e) in EFFECTS.iter() {
            if matches!(
                e.trigger,
                Trigger::Attack
                    | Trigger::OnDamagedActive
                    | Trigger::OnDamaged
                    | Trigger::OnKnockedOut { .. }
                    | Trigger::OnKnockedOutCards(_)
                    | Trigger::OnEvolveOrKnockedOut
            ) {
                let any = e.ops.iter().any(|op| matches!(op, Op::Require(_)));
                assert!(!any, "Require in an attack or reaction program: {text}");
            }
        }
    }

    fn is_bonus(op: &Op) -> bool {
        matches!(
            op,
            Op::BonusDamage(..)
                | Op::FlipUntilTailsBonus(_)
                | Op::Times(_)
                | Op::BonusPer(..)
                | Op::MayDiscardEnergyFromMine(_)
                | Op::MayDiscardEnergyMineUpTo { .. }
                | Op::MayDiscardEnergyThis { .. }
                | Op::MayDiscardBenchEnergy { .. }
                | Op::DiscardTopTimes(..)
                | Op::DiscardUpTo { .. }
                | Op::RevealFromHand { .. }
                | Op::RevealTopTimes { .. }
                | Op::RevealBottomTimes { .. }
                | Op::PlaceOwnCountersForDamage(_)
                | Op::MayDiscardEnergyForBonus { .. }
                | Op::AddDamage(_)
                | Op::TimesToBonus(_)
                | Op::MayDiscardStadiumBonus(_)
                | Op::MayDiscardHandForBonus(_)
                | Op::MayPrizeUpBonus(_)
                | Op::FlipCoins { .. }
                | Op::FlipCoinsTimes(_)
                | Op::FlipUntilTailsTimes
                | Op::FlipBonusByHeads { .. }
                | Op::Ignore(_)
                // Damage counts.
                | Op::LessPer(..)
                | Op::FlipPerTimes(_)
                | Op::FlipPerTails(_)
                | Op::DiscardAllThis { times: true, .. }
                | Op::DiscardTopBothForBonus { .. }
                // "You may ...".
                | Op::MayFor { bonus: 1.., .. }
        )
    }

    /// What may run before the damage: bonus ops, a coin that may stop the attack, a Gust (the
    /// damage hits the new Active).
    fn is_pre_damage(op: &Op) -> bool {
        is_bonus(op)
            || matches!(
                op,
                Op::FlipOrStop
                    | Op::Gust
                    | Op::OppChoosesNewActive
                    | Op::RevealHand(_)
                    | Op::DiscardAttached { .. }
                    | Op::DiscardFromHand { .. }
                    | Op::DiscardStadium
                    | Op::MayDiscardStadium
                    | Op::StopUnless(_)
                    | Op::AttackFirstTurn
                    | Op::CantUseIf(_)
                    | Op::CantUseUnless(_)
                    // Gorebyss: "before doing damage, you may attach ...".
                    | Op::AttachAny { .. }
            )
    }

    /// A choice from the opponent's hand shows only what was revealed: every program with
    /// `FromOppHand` or `UseOppSupporter` has a `RevealHand(Opp)` before it, or the decider's
    /// choices would leak the hand.
    #[test]
    fn opponents_hand_is_revealed_before_it_is_picked_from() {
        for ((text, _), e) in EFFECTS.iter() {
            if let Some(at) = e
                .ops
                .iter()
                .position(|op| matches!(op, Op::FromOppHand { .. } | Op::UseOppSupporter))
            {
                let revealed = e.ops[..at].contains(&Op::RevealHand(Who::Opp));
                assert!(revealed, "{text}");
            }
        }
    }

    /// Pre-damage ops, exactly one `AttackDamage`, then the rest (no bonus after the damage).
    #[test]
    fn attack_programs_deal_damage_once() {
        for ((text, _), e) in EFFECTS.iter() {
            if e.trigger != Trigger::Attack {
                continue;
            }
            // `MayFor { ops: k }` before the damage also covers its `k` next ops.
            let mut pre = 0;
            while pre < e.ops.len() && is_pre_damage(&e.ops[pre]) {
                pre += match e.ops[pre] {
                    Op::MayFor { ops, .. } => 1 + ops as usize,
                    _ => 1,
                };
            }
            let rest = &e.ops[pre..];
            assert_eq!(rest.first(), Some(&Op::AttackDamage), "{text}");
            let late = rest[1..]
                .iter()
                .any(|op| is_bonus(op) || *op == Op::AttackDamage);
            assert!(
                !late,
                "bonus or second AttackDamage after the damage: {text}"
            );
        }
    }
}
