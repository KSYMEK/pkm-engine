//! The complete, hashable game state.

use std::collections::VecDeque;

use crate::cards::{CardDef, CardId, card, other_half};
use crate::effects::{Filter, Ignore, MarkerKind};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Slot {
    Active,
    Bench(u8),
}

/// Asleep, Confused and Paralyzed are mutually exclusive.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Rotation {
    Asleep,
    Confused,
    Paralyzed { since_turn: u16 },
}

/// An attack's effect on a Pokémon that applies during turn `turn` only (`rules/marker.rs`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Marker {
    pub kind: MarkerKind,
    pub turn: u16,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct InPlay {
    /// Evolution stack, last = top.
    pub cards: Vec<CardId>,
    pub energy: Vec<CardId>,
    /// Pokémon Tools in the order attached, oldest first: at most `passive::tool_limit` (1, or 2
    /// with Rotom ex's Multi Adapter).
    pub tools: Vec<CardId>,
    pub damage: u16,
    pub poisoned: bool,
    pub burned: bool,
    pub rotation: Option<Rotation>,
    /// Turn it was put into play or last evolved; 0 = setup.
    pub turn_played: u16,
    /// Turn each ability index was last used; 0 = never.
    pub ability_used_turn: [u16; 2],
    /// Turn markers, oldest first. Cleared by `clear_conditions` (it left the Active Spot or
    /// evolved) and after their turn (`marker::expire`).
    pub markers: Vec<Marker>,
    /// The attack being resolved dealt it more than 0 damage (`damage::deal_attack_damage`).
    /// Cleared by `resolve_knockouts`; a Knock Out with it set is a Knock Out by attack damage.
    pub hit_by_attack: bool,
    /// That damage was dealt while it was in the Active Spot. Knock Out effects of a Pokémon "in
    /// the Active Spot" read it, also when an effect moved it to the Bench before the Knock Out
    /// (Push Down). Cleared with `hit_by_attack`. Not observed.
    pub hit_in_active: bool,
    /// That damage was dealt in the Active Spot by a Pokémon of a type it was weak to then
    /// (`passive::weakness`, its Weakness effects included), whether or not the attack applied
    /// Weakness (Adversity Policy). Cleared with `hit_by_attack`. Not observed.
    pub hit_weak: bool,
    /// The damage the attack being resolved dealt it (Tremendous Bomb). Cleared with
    /// `hit_by_attack`. Not observed.
    pub hit_damage: u16,
    /// The turn this Pokémon last attacked (`begin_attack`, after the flips); 0 = never. It
    /// finds the Attacking Pokémon even after it switched to the Bench.
    pub attacked_turn: u16,
    /// The turn this Pokémon last moved from the Bench to the Active Spot (`turn::swap_active`,
    /// promotion after a Knock Out); 0 = never. Set for any such move, also the opponent's gust.
    pub to_active_turn: u16,
    /// The turn `attack_damage` was taken in; 0 = never.
    pub attack_damage_turn: u16,
    /// Damage this Pokémon took from the opponent's attacks during `attack_damage_turn`
    /// (`damage::deal_attack_damage`); Mega Heracross ex's Juggernaut Horn reads it.
    pub attack_damage: u16,
    /// The turn damage was last healed from this Pokémon (`effect::heal`); 0 = never.
    pub healed_turn: u16,
    /// By Ability index: an `OnMove` Ability a move triggered during the owner's turn
    /// (`turn::after_swap`), waiting for `turn::offer_on_move`. Not observed.
    pub move_offer: [bool; 2],
    /// Damage counters Poison puts on this Pokémon in Pokémon Checkup; 0 = the usual 1. Set by
    /// `Op::ConditionCounters`; reset with the condition (`set_poisoned`) and by a plain Poison
    /// (`effect::inflict`). Observed in column 32.
    pub poison_counters: u8,
    /// Damage counters Confusion puts on this Pokémon on tails; 0 = the usual 3. Set by
    /// `Op::ConditionCounters`; reset with the condition (`set_rotation`) and by a plain Confusion
    /// (`effect::inflict`). Observed in column 33.
    pub confusion_counters: u8,
    /// (turn, name) of each attack this Pokémon used during its owner's last turn and this one,
    /// not the ones it copied (`attack::begin_attack`, after the coins; "if this Pokémon used ...
    /// during your last turn"). Evolving or devolving clears it (a new Pokémon). Not observed.
    pub used_attacks: Vec<(u16, &'static str)>,
    /// The turn this Pokémon last tried to attack, also when a coin then stopped the attack
    /// (`attack::begin_attack`; Festival Lead's second try). 0 = never. Not observed.
    pub tried_turn: u16,
}

impl InPlay {
    pub fn new(card: CardId, turn: u16) -> InPlay {
        InPlay {
            cards: vec![card],
            energy: Vec::new(),
            tools: Vec::new(),
            damage: 0,
            poisoned: false,
            burned: false,
            rotation: None,
            turn_played: turn,
            ability_used_turn: [0; 2],
            markers: Vec::new(),
            healed_turn: 0,
            poison_counters: 0,
            confusion_counters: 0,
            hit_by_attack: false,
            hit_in_active: false,
            hit_weak: false,
            hit_damage: 0,
            attacked_turn: 0,
            to_active_turn: 0,
            attack_damage_turn: 0,
            attack_damage: 0,
            move_offer: [false; 2],
            used_attacks: Vec::new(),
            tried_turn: 0,
        }
    }

    pub fn top(&self) -> &'static CardDef {
        card(self.top_card())
    }

    pub fn top_card(&self) -> CardId {
        *self.cards.last().expect("in-play stack is never empty")
    }

    /// The HP printed on the top card. The rules use `max_hp`, which counts Tools and Stadiums.
    pub fn printed_hp(&self) -> u16 {
        self.top().hp
    }

    /// Recovers from all Special Conditions (markers stay).
    pub fn recover_all(&mut self) {
        self.set_poisoned(false);
        self.burned = false;
        self.set_rotation(None);
    }

    /// The one path that clears Poison: its counters go with it.
    pub fn set_poisoned(&mut self, poisoned: bool) {
        self.poisoned = poisoned;
        if !poisoned {
            self.poison_counters = 0;
        }
    }

    /// The one path that changes Asleep / Confused / Paralyzed: when the Confusion ends (or
    /// another condition replaces it), its counters go with it.
    pub fn set_rotation(&mut self, rotation: Option<Rotation>) {
        if rotation != Some(Rotation::Confused) {
            self.confusion_counters = 0;
        }
        self.rotation = rotation;
    }

    pub fn clear_conditions(&mut self) {
        self.recover_all();
        self.markers.clear();
    }

    /// Evolving or moving to the Bench: Special Conditions and attack effects end; a Trainer's
    /// protection of this Pokémon (`SafeFromEx`, Acerola's Mischief) stays.
    pub fn end_attack_effects(&mut self) {
        self.recover_all();
        self.markers.retain(|m| m.kind == MarkerKind::SafeFromEx);
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct PlayerState {
    /// Last = top of the deck.
    pub deck: Vec<CardId>,
    pub hand: Vec<CardId>,
    pub prizes: Vec<CardId>,
    pub discard: Vec<CardId>,
    pub active: Option<InPlay>,
    pub bench: Vec<InPlay>,
    pub mulligans: u8,
    /// How many cards on top of the deck this player knows, in deck order (Academy at Night,
    /// Ciphermaniac's Codebreaking). The observation shows the top two (`deck_top`, `deck_top_2`).
    pub known_top: u8,
    /// How many of the last Prize cards are face up: both players see them (Team Rocket's
    /// Bother-Bot, Crescent Purge; `deck::turn_prize_up`, which keeps the order of the face-down
    /// ones); the taker picks them or a face-down one (`knockout::take_prizes`). Observed in
    /// `prizes`.
    pub prizes_up: u8,
}

impl PlayerState {
    /// The face-up Prize cards (the last `prizes_up`), the most recently turned up first.
    pub fn face_up_prizes(&self) -> &[CardId] {
        &self.prizes[self.face_down_prizes()..]
    }

    /// How many Prize cards are face down (the first ones).
    pub fn face_down_prizes(&self) -> usize {
        self.prizes.len() - self.prizes_up as usize
    }

    /// Takes the top card of the deck; the next known card, if any, is now on top.
    pub fn take_top(&mut self) -> Option<CardId> {
        let c = self.deck.pop();
        if c.is_some() {
            self.known_top = self.known_top.saturating_sub(1);
        }
        c
    }

    /// Takes the top `n` cards (fewer when the deck is smaller), in deck order.
    pub fn take_top_n(&mut self, n: usize) -> Vec<CardId> {
        let n = n.min(self.deck.len());
        self.known_top = self.known_top.saturating_sub(n as u8);
        self.deck.split_off(self.deck.len() - n)
    }

    /// Takes the bottom `n` cards (fewer when the deck is smaller), bottom first.
    pub fn take_bottom_n(&mut self, n: usize) -> Vec<CardId> {
        let taken = self.deck.drain(..n.min(self.deck.len())).collect();
        self.known_top = self.known_top.min(self.deck.len() as u8);
        taken
    }

    /// Puts `c` on top of the deck where its owner saw it go.
    pub fn put_known_on_top(&mut self, c: CardId) {
        self.deck.push(c);
        self.known_top = self.known_top.saturating_add(1);
    }

    /// The deck was shuffled, or an unseen card went on top: its top is unknown.
    pub fn forget_top(&mut self) {
        self.known_top = 0;
    }

    /// Removes the deck card at `pos`; a known card above it stays known.
    pub fn take_from_deck(&mut self, pos: usize) -> CardId {
        if pos >= self.deck.len().saturating_sub(self.known_top as usize) {
            self.known_top -= 1;
        }
        self.deck.remove(pos)
    }

    /// The `i`-th known card from the top (0 = the top card), if this player knows it.
    pub fn known_top_card(&self, i: usize) -> Option<CardId> {
        if i < self.known_top as usize {
            self.deck.get(self.deck.len().checked_sub(i + 1)?).copied()
        } else {
            None
        }
    }
    pub fn slot(&self, s: Slot) -> Option<&InPlay> {
        match s {
            Slot::Active => self.active.as_ref(),
            Slot::Bench(i) => self.bench.get(i as usize),
        }
    }

    pub fn slot_mut(&mut self, s: Slot) -> Option<&mut InPlay> {
        match s {
            Slot::Active => self.active.as_mut(),
            Slot::Bench(i) => self.bench.get_mut(i as usize),
        }
    }

    pub fn has_pokemon_in_play(&self) -> bool {
        self.active.is_some() || !self.bench.is_empty()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Decision {
    ChooseTurnOrder,
    MulliganDraw {
        max: u8,
    },
    SetupActive,
    SetupBench,
    PromoteActive,
    RetreatPayment {
        remaining: u8,
        to: u8,
    },
    /// Options come from `state.effects.last()`.
    Effect,
}

/// The order is part of the contract (the `Condition` event value in docs/interface.md).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Special {
    Poisoned,
    Burned,
    Asleep,
    Confused,
    Paralyzed,
}

/// What started an effect. `Trainer`: a card with rules text (Trainer, Tool or Special Energy).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Source {
    Trainer(CardId),
    Attack {
        card: CardId,
        index: u8,
    },
    Ability {
        slot: Slot,
        card: CardId,
        index: u8,
    },
    /// The counters (second field) of the `Retaliate` markers of this Pokémon's card, taken
    /// when it was hit and put on the Attacking Pokémon after the attack, wherever it is by then.
    Retaliate(CardId, u16),
    /// A choice the rules ask, not a card's text (`RuleStep`); the card is the one the decision
    /// shows (`EffectPrompt::source`).
    Rule(CardId, RuleStep),
}

/// The choices the rules ask through an effect frame (`Source::Rule`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum RuleStep {
    /// The current player picks which of several Knock Out reactions resolves next
    /// (`knockout::next_reactions`).
    NextReaction,
    /// The current player picks which of their `OnMove` Abilities is used next, or none
    /// (`turn::move_offers`).
    NextOnMove,
    /// The owner takes Prize cards one at a time, a face-up one or a face-down one
    /// (`knockout::take_prizes`).
    TakePrize,
}

impl Source {
    /// The card whose effect runs: the Trainer, the attacker or the Pokémon with the Ability.
    pub fn card(&self) -> CardId {
        match *self {
            Source::Trainer(c)
            | Source::Attack { card: c, .. }
            | Source::Ability { card: c, .. }
            | Source::Retaliate(c, _)
            | Source::Rule(c, _) => c,
        }
    }
}

/// An effect program that is paused or running; `held` cards belong to no other zone.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct EffectFrame {
    pub owner: usize,
    pub source: Source,
    pub pc: u8,
    pub held: Vec<CardId>,
    /// Whose cards `held` are: the frame owner's, except an Energy Handheld Fan moves off the
    /// Attacking Pokémon (`State::cards_of`).
    pub held_owner: usize,
    pub count: u8,
    pub target: Option<(usize, Slot)>,
    /// Second chosen Pokémon (the destination of `MoveCounters`).
    pub target2: Option<(usize, Slot)>,
    pub stopped: bool,
    /// An `OnBenchFromHand` / `OnEvolveFromHand` / `OnMove` Ability waiting for its owner's `Yes`
    /// or `Done`.
    pub offer: bool,
    /// Extra attack damage added by the bonus ops; `AttackDamage` reads it.
    pub bonus: u16,
    /// A number one op leaves for a later op of the same frame; `next_op` keeps it. Its meanings:
    /// - a count: the heads of a "damage for each heads" flip (`FlipCoinsTimes`; tails for
    ///   `FlipPerTails`), `Times`, or the cards an op discarded or revealed. `AttackDamage`
    ///   multiplies the printed damage by it (`None`: once), and the `...Times` ops repeat by it;
    /// - `DamageFlipEach`: the heads as a mask, bit `i` for the `i`-th Pokémon of the opponent
    ///   (`attack_damage::flip_then_damage`);
    /// - `DamageFlipEach` and `DamageToFlips`: the phase. `None` = coins not yet flipped, `Some` =
    ///   flipped, the damage comes next (Backtrack Badge may ask in between);
    /// - `TurnOppPrizeUp` for `RevealRandomOppHand`: 1 when a Prize card turned face up (the
    ///   chosen one, or the lone face-down one), else 0 (Team Rocket's Bother-Bot);
    /// - `DiscardTopTimes` (with `Filter::Any`) for `DiscardedOneToHand`: how many cards went to
    ///   the discard pile (the last ones there; Morpeko's Select a Snack).
    ///
    /// An op that reads `times` for its own meaning must not follow an op that sets it (each op's
    /// doc says so).
    pub times: Option<u16>,
    /// Pokémon already hit by this `DamageTo`; `next_op` clears it.
    pub chosen: Vec<(usize, Slot)>,
    /// The card `DiscardDeckTop` discarded (`None`: the deck was empty), or the held Pokémon
    /// `CopyHeldAttack` chose; `next_op` keeps it.
    pub discarded: Option<CardId>,
    /// Damage the frame's `AttackDamage` dealt to the opponent's Active (`HealDealt` reads it).
    pub dealt: u16,
    /// The Pokémon `AttachFromHand` last attached to (`HealAttached` reads it), or
    /// `EvolveFromDeck(MyBasic)` last evolved (`EvolveAgainFromDeck`), or `EvolveFromDeck` of
    /// `MyAnyOfType` last evolved (the next one skips it); `next_op` keeps it.
    pub attached: Option<(usize, Slot)>,
    /// What the frame's attack damage ignores (`Op::Ignore`); `next_op` keeps it.
    pub ignore: Option<Ignore>,
    /// 0 = no open "Choose 1:". Else the pc after the last mode: `next_op` jumps there once the
    /// chosen mode is done (`Op::ChooseMode`).
    pub mode_end: u8,
    /// The player answered Yes to a `MayFor` of this frame (`Cond::MayYes`); `next_op` keeps it.
    pub may: bool,
    /// Backtrack Badge asks its owner: `Yes` puts the frame back in this state, from before the
    /// attack's coin op, and flips again; `Done` goes on (`effect::offer_reflip`).
    pub reflip: Option<CoinStart>,
    /// The frame runs another card's program as the effect of an attack (`effect::use_effect`):
    /// a Trainer's effect is then stopped like an attack's, not by Trainer shields (`targets::blocked`).
    pub by_attack: bool,
    /// A Knock Out reaction to a Knocked Out Pokémon's cards: that Pokémon's slot before it left
    /// play (`knockout::resolve_knockouts`). Its reactions with the same key take those cards
    /// in turn (`effect::finish`). Not observed.
    pub pile: Option<Slot>,
}

/// What an attack's coin op may change in its frame, as it was before the op.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct CoinStart {
    pub pc: u8,
    pub stopped: bool,
    pub bonus: u16,
    pub times: Option<u16>,
    pub mode_end: u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum EventKind {
    Bench,
    PlayTrainer,
    Attach,
    Evolve,
    Attack,
    Ability,
    KnockOut,
    Reveal,
    Draw,
    Discard,
    CoinFlip,
    Prizes,
    Retreat,
    Shuffle,
    /// The Active changed other than by retreating (Gust, Switch, promotion); card = new Active.
    Switch,
    /// Attack damage dealt; player = target's owner, card = target, value = damage.
    Damage,
    /// Damage counters put on (value > 0) or moved off (value < 0) a Pokémon, in HP.
    Counters,
    /// A Special Condition; card = target, value = `Special` code.
    Condition,
    /// player = the locked player, value = the turn they cannot play Items.
    ItemLock,
    /// A card put into the hand from a public place (discard, revealed cards, in play).
    ToHand,
    /// A player used the Stadium in play; card = the Stadium, value 0.
    UseStadium,
    /// Damage healed; player = the Pokémon's owner, card = the Pokémon, value = HP healed (> 0).
    Heal,
    /// A turn marker; player = the Pokémon's owner, card = the Pokémon, value = its kind
    /// (`marker::column`, 0-12).
    Marker,
}

/// One public (or `private_to`) thing that happened.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Event {
    pub kind: EventKind,
    pub player: u8,
    pub card: Option<CardId>,
    pub value: i16,
    pub private_to: Option<u8>,
}

pub const MAX_EVENTS: usize = 64;

/// Appends to the log; the oldest event is dropped beyond `MAX_EVENTS`.
pub fn push_event(state: &mut State, event: Event) {
    if state.events.len() >= MAX_EVENTS {
        state.events.remove(0);
    }
    state.events.push(event);
    state.event_count += 1;
}

/// Public event with no card and value 0.
pub fn public_event(kind: EventKind, player: usize, card: Option<CardId>, value: i16) -> Event {
    Event {
        kind,
        player: player as u8,
        card,
        value,
        private_to: None,
    }
}

/// A Reveal only `player` sees (looked-at or put-back cards).
pub fn private_event(player: usize, card: CardId) -> Event {
    Event {
        private_to: Some(player as u8),
        ..public_event(EventKind::Reveal, player, Some(card), 0)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Pending {
    pub player: usize,
    pub decision: Decision,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum GameResult {
    Win(usize),
    Tie,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum TurnStep {
    #[default]
    Main,
    Checkup,
    StartNextTurn,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct TurnFlags {
    pub energy_attached: bool,
    /// The Supporter played from the hand this turn (`None`: none yet; one per turn).
    pub supporter: Option<CardId>,
    pub stadium_played: bool,
    /// This player already used the action of the Stadium now in play this turn (a newly played
    /// Stadium resets it).
    pub stadium_used: bool,
    pub retreated: bool,
    pub ability_names_used: Vec<String>,
    /// More damage this player's attacks do to the opponent's Active Pokémon ex (Black Belt's
    /// Training).
    pub ex_attack_bonus: u16,
    /// "During this turn, attacks used by your Pokémon passing the filter do N more damage to the
    /// opponent's Active Pokémon" (Gladion's Final Battle, Premium Power Pro): one entry per card
    /// played (`passive::attack_bonus`).
    pub attack_bonuses: Vec<(Filter, u16)>,
    /// Briar: this turn, the opponent's Active Knocked Out by damage from an attack of a Tera
    /// Pokémon of this player gives 1 more Prize card (`knockout::prizes_for`).
    pub tera_extra_prize: bool,
    /// Anthea & Concordia: this turn, the opponent's Active Knocked Out by damage from an attack of
    /// this player's Pokémon whose name starts with the text gives that many more Prize cards
    /// (`knockout::prizes_for`). Not observed.
    pub named_extra_prize: Option<(&'static str, u8)>,
    /// Amarys: at the end of this turn, a hand of at least this many cards is discarded
    /// (`turn::close_turn`). Not observed.
    pub discard_hand_at_end: Option<u8>,
    /// Unown's Mysterious Signal: this turn, each Pokémon of the opponent Knocked Out by damage
    /// from an attack gives 1 more Prize card (`knockout::prizes_for`).
    pub attack_extra_prize: bool,
    /// Attacks ended this turn (0, 1 or 2; Festival Lead's second is `attack::attack_again`).
    pub attacks: u8,
    /// How many Tools of the Active (in the order attached) had their end-of-turn chance this turn
    /// (Powerglass; `effect::end_of_turn_tool`). Not observed.
    pub end_of_turn_tools: u8,
    /// The names of the attacks used this turn, not the ones they copied (`attack::begin_attack`).
    pub attack_names: Vec<&'static str>,
    /// The top card of the Pokémon that used an attack this turn (`attack::begin_attack`, after
    /// the coins).
    pub attacker: Option<CardId>,
    /// Backtrack Badge flipped an attack's coins again this turn (once per turn; not observed).
    pub coins_reflipped: bool,
}

/// Card kinds that neither decklist has (`Game::new`, `rules::absent`). No card enters a game
/// from outside the two decks, so each stays absent all game and its hooks skip their scans.
/// Engine-internal: no observation, view or replay reads it (the opponent's decklist is hidden).
/// `Default` (a state built by hand) proves nothing absent, so every hook runs.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Absent {
    /// No Antique fossil (`passive::fossil_hp`).
    pub fossils: bool,
    /// No ACE Nullifier (`passive::ace_spec_locked`).
    pub ace_lock: bool,
    /// No Energy that gives HP to a type, like Growing Grass Energy (`passive::max_hp`).
    pub type_hp_energy: bool,
    /// No card that makes an attached Energy other than one unit of each printed type: Prism,
    /// Neo Upper and Luminous Energy, Meganium's Wild Growth (`energy::card_units`).
    pub unit_changers: bool,
    /// No card that adds to or takes from a Retreat Cost beyond Air Balloon, Skyliner and N's
    /// Castle (`passive::retreat_cost`).
    pub retreat_sources: bool,
    /// No card that adds Pokémon Checkup damage or heals in it (`passive::checkup_extra`).
    pub checkup_extras: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct State {
    pub players: [PlayerState; 2],
    /// 0 = setup, 1 = first player's first turn.
    pub turn: u16,
    pub current: usize,
    pub first_player: usize,
    /// Stack of open decisions, last = answered next.
    pub pending: Vec<Pending>,
    pub step: TurnStep,
    pub flags: TurnFlags,
    /// Card and the player who owns it.
    pub stadium: Option<(CardId, usize)>,
    pub result: Option<GameResult>,
    pub actions_this_turn: u16,
    pub effects: Vec<EffectFrame>,
    /// Newest last, at most `MAX_EVENTS`.
    pub events: Vec<Event>,
    /// Events ever pushed; unlike `events` it never shrinks (the replay recorder counts with it).
    pub event_count: u32,
    /// By owner: that player's Pokemon was knocked out this turn.
    pub ko_this_turn: [bool; 2],
    /// By owner: during the turn that just ended.
    pub ko_last_turn: [bool; 2],
    /// By owner: the top cards of that player's Pokémon Knocked Out this turn.
    pub ko_cards: [Vec<CardId>; 2],
    /// By owner: the same, for the turn that just ended.
    pub ko_cards_last: [Vec<CardId>; 2],
    /// By owner: that player's Pokémon was knocked out this turn by damage from an attack.
    pub ko_by_attack: [bool; 2],
    /// By owner: during the turn that just ended.
    pub ko_by_attack_last: [bool; 2],
    /// By owner: the top cards of that player's Pokémon Knocked Out this turn by damage from an attack.
    pub ko_attack_cards: [Vec<CardId>; 2],
    /// By owner: the same, for the turn that just ended.
    pub ko_attack_cards_last: [Vec<CardId>; 2],
    /// The player cannot play Items on this turn number; 0 = none.
    pub item_lock_turn: [u16; 2],
    /// The player cannot play Stadium cards from their hand on this turn number; 0 = none.
    pub stadium_lock_turn: [u16; 2],
    /// The player cannot play Pokémon from their hand to evolve on this turn number; 0 = none.
    pub evolve_lock_turn: [u16; 2],
    /// The player flips a coin for each Trainer card they try to play from their hand on this turn
    /// number (`Op::TrainerCoinNextTurn`, `turn::trainer_coin_stops`); 0 = none. `global` 28.
    pub trainer_coin_turn: [u16; 2],
    /// The player's Poisoned Pokémon can't retreat on this turn number; 0 = none (Roxie's
    /// Performance). Observed in column 21.
    pub poison_retreat_lock_turn: [u16; 2],
    /// The player cannot play Supporter cards from their hand on this turn number; 0 = none.
    pub supporter_lock_turn: [u16; 2],
    /// By player: (turn number, most Energy units) entries; on that turn that player's Pokémon
    /// with at most that many units of Energy attached can't attack, new ones too
    /// (`Op::TeamAttackLock`, read by `passive::attack_forbidden`). Observed in column 19.
    pub attack_locks: [Vec<(u16, u8)>; 2],
    /// By owner: (turn number, filter, amount) entries; that player's Pokémon passing the filter
    /// take `amount` less damage from attacks on that turn (`Op::TeamTakesLessNextTurn`, read by
    /// `passive::damage_taken`). Observed in column 22.
    pub team_takes_less: [Vec<(u16, Filter, u16)>; 2],
    /// By player: Prize cards that player took this turn.
    pub prizes_taken_this_turn: [u8; 2],
    /// By player: Prize cards that player took during the turn that just ended.
    pub prizes_taken_last: [u8; 2],
    /// By owner: that player's Legacy Energy already cut a Prize card this game.
    pub legacy_used: [bool; 2],
    /// By player: the names of the attacks that player used during their last turn (set from
    /// `TurnFlags::attack_names` in `turn::close_turn`; Chaos Crawler). Not observed.
    pub attack_names_last: [Vec<&'static str>; 2],
    /// By player: the top card of the Pokémon that used an attack during that player's last
    /// turn, also when it left play since (set from `TurnFlags::attacker` in `turn::close_turn`;
    /// Koraidon's Unrelenting Onslaught). Not observed.
    pub attacker_last: [Option<CardId>; 2],
    /// Energy ids an attack's effects discarded that go back to the attacker after the attack
    /// (Boomerang Energy). The cards lie in the discard until then; this is not a zone.
    pub reattach: Vec<CardId>,
    /// Triggered effects (owner, source) waiting for the attack to end, oldest first.
    pub queued: Vec<(usize, Source)>,
    /// By player: a Wonder Kiss coin for a Knocked Out Active Pokémon is still to be flipped. It is
    /// flipped with the Prize cards of the Knock Out, after its reactions (`knockout::settle`).
    // ponytail: a bool, so two Active Knock Outs before one flip would collapse into one coin;
    // impossible with the current cards, make it a count if one can happen.
    pub coin_prizes: [bool; 2],
    /// By player: the Prize cards that player takes for Knock Outs whose reactions are still
    /// running (`resolve_knockouts`); `knockout::settle` takes them. Not observed.
    pub ko_prizes: [u8; 2],
    /// By player: took a Prize card since the last win check (`knockout::check_prize_win`). Not
    /// observed.
    pub took_prizes: [bool; 2],
    /// A Knock Out check ran (`knockout::resolve_knockouts`): once no frame is open,
    /// `knockout::settle` takes the Prize cards, flips the Wonder Kiss coins and checks for a win.
    /// Not observed.
    pub ko_pending: bool,
    /// The game ended as a Tie because of the turn or action limit.
    pub truncated: bool,
    /// What neither deck has; only the rules' hooks read it.
    pub absent: Absent,
    /// Replay only, never observed: results the next coin flips consume (true = heads).
    pub forced_coins: VecDeque<bool>,
    /// Replay only, never observed: cards the next random picks from a hand or from the owner's
    /// own face-down Prize cards (Crescent Purge) take.
    pub forced_picks: VecDeque<CardId>,
}

impl State {
    pub fn decision_player(&self) -> usize {
        match self.pending.last() {
            Some(p) => p.player,
            None => self.current,
        }
    }

    pub fn is_over(&self) -> bool {
        self.result.is_some()
    }

    /// Every card the player owns, in every zone.
    pub fn cards_of(&self, player: usize) -> Vec<CardId> {
        let p = &self.players[player];
        let mut out = Vec::new();
        out.extend(&p.deck);
        out.extend(&p.hand);
        out.extend(&p.prizes);
        out.extend(&p.discard);
        for mon in p.active.iter().chain(p.bench.iter()) {
            out.extend(&mon.cards);
            out.extend(&mon.energy);
            out.extend(&mon.tools);
        }
        for frame in &self.effects {
            if frame.held_owner == player {
                out.extend(&frame.held);
            }
        }
        if let Some((c, owner)) = self.stadium
            && owner == player
        {
            // A Legendary Stadium is in play as both of its halves.
            out.push(c);
            out.extend(other_half(c));
        }
        out
    }
}
