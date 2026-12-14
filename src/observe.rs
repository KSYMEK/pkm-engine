//! Player-perspective observation (docs/interface.md, "Observation"). Hidden information never
//! leaks in.

use crate::actions::Action;
use crate::cards::{CardId, EnergyType, all_cards};
use crate::effects::{MarkerKind, PromptKind};
use crate::rules::{self, card_units, deck_search_owner, fits_mon, marker_column};
use crate::state::{Decision, EventKind, InPlay, Rotation, Special, State};

pub use crate::rules::effect_prompt;

pub const MAX_HAND: usize = 60;
pub const MAX_DISCARD: usize = 60;
/// Active + a Bench of up to 8.
pub const SLOTS: usize = 9;
/// Top card, the two cards under it, the first Tool, the second Tool.
pub const STACK: usize = 5;
pub const MAX_ENERGY: usize = 16;
pub const POKEMON_FEATS: usize = 34;
pub const GLOBAL_FEATS: usize = 29;
/// Face-up Prize cards per player (`prizes`).
pub const PRIZES: usize = 6;
/// Cards in a deck list (`decklist`, `deck_cards`).
pub const DECK_SIZE: usize = 60;
pub const MAX_CHOICES: usize = 64;
/// Decision code, effect source token, effect prompt kind + 1.
pub const DECISION_FEATS: usize = 3;
/// The newest events the observer may see, one row each.
pub const EVENT_ROWS: usize = 32;
/// kind + 1, who (0 me / 1 opponent), card token, value.
pub const EVENT_FEATS: usize = 4;

/// Model token of a card: id + 1 (0 = empty).
pub fn token(card: CardId) -> i32 {
    card as i32 + 1
}

pub fn num_card_tokens() -> usize {
    all_cards().len() + 1
}

#[derive(Clone, Debug, PartialEq)]
pub struct Observation {
    pub hand: [i32; MAX_HAND],
    pub discard: [[i32; MAX_DISCARD]; 2],
    /// My own 60 cards, sorted: every card I own, in any zone (a player knows their list).
    pub decklist: [i32; DECK_SIZE],
    /// My deck, sorted, while I decide in a search of my own deck; zeros otherwise.
    pub deck_cards: [i32; DECK_SIZE],
    pub pokemon: [[[i32; STACK]; SLOTS]; 2],
    pub energy: [[[i32; MAX_ENERGY]; SLOTS]; 2],
    pub pokemon_feats: [[[f32; POKEMON_FEATS]; SLOTS]; 2],
    pub global: [f32; GLOBAL_FEATS],
    pub stadium: i32,
    /// Decision code, the token of the card whose effect is being resolved (0 = none), and the
    /// kind of the open effect decision + 1 (0 = none).
    pub decision: [i32; DECISION_FEATS],
    pub choices: [i32; MAX_CHOICES],
    pub events: [[i32; EVENT_FEATS]; EVENT_ROWS],
    /// The top card of my own deck when I know it (0 = unknown); never the opponent's.
    pub deck_top: i32,
    /// The second card from the top of my own deck when I know it (0 = unknown).
    pub deck_top_2: i32,
    /// The face-up Prize cards, row 0 mine and row 1 the opponent's, sorted.
    pub prizes: [[i32; PRIZES]; 2],
}

impl Observation {
    /// All zeros (arrays longer than 32 have no `Default`).
    pub fn empty() -> Observation {
        Observation {
            hand: [0; MAX_HAND],
            discard: [[0; MAX_DISCARD]; 2],
            decklist: [0; DECK_SIZE],
            deck_cards: [0; DECK_SIZE],
            pokemon: [[[0; STACK]; SLOTS]; 2],
            energy: [[[0; MAX_ENERGY]; SLOTS]; 2],
            pokemon_feats: [[[0.0; POKEMON_FEATS]; SLOTS]; 2],
            global: [0.0; GLOBAL_FEATS],
            stadium: 0,
            decision: [0; DECISION_FEATS],
            choices: [0; MAX_CHOICES],
            events: [[0; EVENT_FEATS]; EVENT_ROWS],
            deck_top: 0,
            deck_top_2: 0,
            prizes: [[0; PRIZES]; 2],
        }
    }
}

/// The player's hand sorted ascending by card id.
pub(crate) fn sorted_hand(state: &State, player: usize) -> Vec<CardId> {
    let mut hand = state.players[player].hand.clone();
    hand.sort();
    hand
}

/// Unique `ChooseCard` options of the current decision, ascending.
pub(crate) fn choice_cards(state: &State) -> Vec<CardId> {
    choices_from(&rules::legal_actions(state))
}

/// Same, from an already computed legal action list.
pub(crate) fn choices_from(legal: &[Action]) -> Vec<CardId> {
    let mut out = Vec::new();
    for action in legal {
        if let Action::ChooseCard(c) = action {
            out.push(*c);
        }
    }
    out.sort();
    out.dedup();
    out
}

/// 0 Main, 1 ChooseTurnOrder, 2 MulliganDraw, 3 SetupActive, 4 SetupBench,
/// 5 PromoteActive, 6 RetreatPayment, 7 GameOver, 8 Effect.
pub fn decision_kind(state: &State) -> i32 {
    if state.is_over() {
        return 7;
    }
    match state.pending.last() {
        None => 0,
        Some(p) => match p.decision {
            Decision::ChooseTurnOrder => 1,
            Decision::MulliganDraw { .. } => 2,
            Decision::SetupActive => 3,
            Decision::SetupBench => 4,
            Decision::PromoteActive => 5,
            Decision::RetreatPayment { .. } => 6,
            Decision::Effect => 8,
        },
    }
}

/// Token of the card whose effect the top frame runs; 0 when no effect is running.
fn effect_source(state: &State) -> i32 {
    state.effects.last().map_or(0, |f| token(f.source.card()))
}

/// `PromptKind` of the open effect decision + 1; 0 when the decision is not an effect's.
fn prompt_code(state: &State) -> i32 {
    effect_prompt(state).map_or(0, |p| p.kind as i32 + 1)
}

/// The newest `EVENT_ROWS` events `player` may see, oldest first, in the last rows.
fn event_rows(state: &State, player: usize) -> [[i32; EVENT_FEATS]; EVENT_ROWS] {
    let visible = state
        .events
        .iter()
        .rev()
        .filter(|e| e.private_to.is_none_or(|p| p as usize == player));
    let mut rows = [[0; EVENT_FEATS]; EVENT_ROWS];
    // Newest event into the last row, then backwards.
    for (row, e) in rows.iter_mut().rev().zip(visible) {
        *row = [
            e.kind as i32 + 1,
            (e.player as usize != player) as i32,
            e.card.map_or(0, token),
            e.value as i32,
        ];
    }
    rows
}

/// Writes the tokens of `cards` into `out`, ascending, zero-padded. Sorting tokens in place gives
/// the same order as sorting ids (token = id + 1), with no allocation.
fn put_sorted(out: &mut [i32], cards: &[CardId], what: &str) {
    assert!(
        cards.len() <= out.len(),
        "{what} has {} cards, limit is {}",
        cards.len(),
        out.len()
    );
    for (o, &c) in out.iter_mut().zip(cards) {
        *o = token(c);
    }
    out[..cards.len()].sort_unstable();
    out[cards.len()..].fill(0);
}

/// Row `slot` of `side` for `mon`, a Pokémon of player `owner` (absolute: Energy units are the
/// owner's, `energy::card_units`).
fn fill_pokemon(
    obs: &mut Observation,
    state: &State,
    side: usize,
    owner: usize,
    mon: &InPlay,
    slot: usize,
) {
    // Stack: top first, up to 3 cards; then the first and the second Tool.
    for (i, c) in mon.cards.iter().rev().take(3).enumerate() {
        obs.pokemon[side][slot][i] = token(*c);
    }
    for (i, &tool) in mon.tools.iter().take(2).enumerate() {
        obs.pokemon[side][slot][3 + i] = token(tool);
    }
    let energy = &mut obs.energy[side][slot];
    if mon.energy.len() <= MAX_ENERGY {
        put_sorted(energy, &mon.energy, "attached energy");
    } else {
        // ponytail: >16 attached energies truncated; raise MAX_ENERGY + bump ENCODING_VERSION if a deck needs it
        let mut sorted = mon.energy.clone();
        sorted.sort();
        put_sorted(energy, &sorted[..MAX_ENERGY], "attached energy");
    }

    let f = &mut obs.pokemon_feats[side][slot];
    let max_hp = crate::max_hp(state, mon);
    f[0] = 1.0;
    f[1] = mon.damage as f32;
    f[2] = max_hp as f32;
    f[3] = max_hp.saturating_sub(mon.damage) as f32;
    f[4] = mon.poisoned as u8 as f32;
    f[5] = mon.burned as u8 as f32;
    f[6] = (mon.rotation == Some(Rotation::Asleep)) as u8 as f32;
    f[7] = (mon.rotation == Some(Rotation::Confused)) as u8 as f32;
    f[8] = matches!(mon.rotation, Some(Rotation::Paralyzed { .. })) as u8 as f32;
    f[9] = (mon.turn_played == state.turn) as u8 as f32;
    // 10-17: units by type; a unit that pays several types counts in each. Dragon and Colorless
    // (bits 8, 9) are not tracked. `units` is the total (`energy::count` of `Filter::Energy`).
    let mut units = 0;
    for &e in &mon.energy {
        let (mask, n) = card_units(state, owner, mon, e);
        units += n as u16;
        let mut types = mask & 0xFF;
        while types != 0 {
            f[10 + types.trailing_zeros() as usize] += n as f32;
            types &= types - 1;
        }
    }
    // Turn 0 is the "never used" mark, not a real turn.
    f[18] = (state.turn > 0 && mon.ability_used_turn.contains(&state.turn)) as u8 as f32;
    // 19-31: turn markers, from placement until they expire (column 19 + the Marker event value).
    for m in &mon.markers {
        let col = 19 + marker_column(m.kind) as usize;
        f[col] = match m.kind {
            MarkerKind::TakesLess(n)
            | MarkerKind::TakesLessFrom(n, _)
            | MarkerKind::DealsLess(n)
            // Columns 24 and 29 sum like 22 and 23.
            | MarkerKind::DealsMore(n)
            | MarkerKind::AttackDealsMore(_, n)
            | MarkerKind::TakesMore(n) => f[col] + n as f32,
            // The locked attack's number on the top card + 1.
            MarkerKind::CantUseAttack(name) => {
                let attacks = &mon.top().attacks;
                attacks
                    .iter()
                    .position(|a| a.name == name)
                    .map_or(0.0, |i| (i + 1) as f32)
            }
            MarkerKind::PreventDamageUpTo(n) => f[col].max(n as f32),
            MarkerKind::WeaknessIs(t) => (t as usize + 1) as f32,
            // Column 27: the number of coins.
            MarkerKind::AttackFlipBoth => 2.0,
            _ => f[col].max(1.0),
        };
    }
    // Lasting effects on the owner's whole team, in the columns of the same meaning.
    let turn = state.turn;
    let locks = &state.attack_locks[owner];
    if locks
        .iter()
        .any(|&(t, max)| t >= turn && units <= max as u16)
    {
        f[19] = 1.0;
    }
    let lock = state.poison_retreat_lock_turn[owner];
    if mon.poisoned && lock != 0 && lock >= turn {
        f[21] = 1.0;
    }
    for &(t, filter, n) in &state.team_takes_less[owner] {
        if t >= turn && fits_mon(state, filter, mon) {
            f[22] += n as f32;
        }
    }
    // C.O.D.E.: Protect works from the Active Spot for every Pokémon passing its first filter.
    if let Some(active) = &state.players[owner].active {
        for m in &active.markers {
            if let MarkerKind::TeamPreventFrom(to, _) = m.kind
                && fits_mon(state, to, mon)
            {
                f[25] = 1.0;
            }
        }
    }
    // 32, 33: damage counters of the next Poison Checkup and of a Confusion tails.
    if mon.poisoned {
        f[32] = mon.poison_counters.max(1) as f32;
    }
    if mon.rotation == Some(Rotation::Confused) {
        f[33] = match mon.confusion_counters {
            0 => 3.0,
            n => n as f32,
        };
    }
}

pub fn observe(state: &State, player: usize) -> Observation {
    // A finished game has no decision (and may have no Active Pokémon to build actions from).
    let legal = if state.is_over() {
        Vec::new()
    } else {
        rules::legal_actions(state)
    };
    observe_with(state, player, &legal)
}

/// Like `observe`, with the legal actions of the current decision already computed.
pub fn observe_with(state: &State, player: usize, legal: &[Action]) -> Observation {
    let mut obs = Observation::empty();
    observe_into(state, player, legal, &mut obs);
    obs
}

/// `observe_with` written over `obs`, so a caller can reuse one buffer (`VecEnv` keeps one per env).
pub(crate) fn observe_into(state: &State, player: usize, legal: &[Action], obs: &mut Observation) {
    *obs = Observation::empty();
    let opp = 1 - player;
    let me = &state.players[player];
    let them = &state.players[opp];

    put_sorted(&mut obs.hand, &me.hand, "hand");
    put_sorted(&mut obs.discard[0], &me.discard, "discard");
    put_sorted(&mut obs.discard[1], &them.discard, "discard");
    put_sorted(&mut obs.decklist, &state.cards_of(player), "decklist");
    put_sorted(&mut obs.prizes[0], me.face_up_prizes(), "face-up prizes");
    put_sorted(&mut obs.prizes[1], them.face_up_prizes(), "face-up prizes");
    if deck_search_owner(state) == Some(player) {
        put_sorted(&mut obs.deck_cards, &me.deck, "deck");
    }
    obs.deck_top = me.known_top_card(0).map_or(0, token);
    obs.deck_top_2 = me.known_top_card(1).map_or(0, token);

    // In turn 0 the opponent's setup placement is face down.
    for (side, who) in [(0, player), (1, opp)] {
        if side == 1 && state.turn == 0 {
            continue;
        }
        let p = &state.players[who];
        if let Some(mon) = &p.active {
            fill_pokemon(obs, state, side, who, mon, 0);
        }
        for (i, mon) in p.bench.iter().take(SLOTS - 1).enumerate() {
            fill_pokemon(obs, state, side, who, mon, i + 1);
        }
    }

    let over = state.is_over();
    let decider = state.decision_player();
    let (stadium, owner) = match state.stadium {
        Some((c, o)) => (token(c), if o == player { 1.0 } else { -1.0 }),
        None => (0, 0.0),
    };
    let number = match state.pending.last().map(|p| p.decision) {
        Some(Decision::MulliganDraw { max }) => max,
        Some(Decision::RetreatPayment { remaining, .. }) => remaining,
        _ => 0,
    };
    let flag = |b: bool| b as u8 as f32;
    let lock = state.item_lock_turn;
    // 1: I am locked this turn, 2: the opponent is during their next turn (as 16 and 17).
    let locked = |lock: [u16; 2]| {
        flag(lock[player] != 0 && lock[player] == state.turn)
            + 2.0 * flag(lock[opp] == state.turn + 1)
    };
    obs.global = [
        state.turn as f32,
        (state.current == player) as u8 as f32,
        (!over && decider == player) as u8 as f32,
        (state.first_player == player) as u8 as f32,
        me.deck.len() as f32,
        them.deck.len() as f32,
        me.hand.len() as f32,
        them.hand.len() as f32,
        me.prizes.len() as f32,
        them.prizes.len() as f32,
        state.flags.energy_attached as u8 as f32,
        state.flags.supporter.is_some() as u8 as f32,
        state.flags.stadium_played as u8 as f32,
        state.flags.retreated as u8 as f32,
        owner,
        number as f32,
        // 0 means "no lock", so it never matches a real turn.
        flag(lock[player] != 0 && lock[player] == state.turn),
        flag(lock[opp] == state.turn + 1),
        flag(state.ko_last_turn[player]),
        flag(state.ko_last_turn[opp]),
        // Black Belt's Training: only my turn's flags are mine.
        if state.current == player {
            state.flags.ex_attack_bonus as f32
        } else {
            0.0
        },
        flag(state.ko_by_attack_last[player]),
        flag(state.ko_by_attack_last[opp]),
        flag(state.ko_by_attack[player]),
        flag(state.ko_by_attack[opp]),
        locked(state.supporter_lock_turn),
        locked(state.stadium_lock_turn),
        locked(state.evolve_lock_turn),
        locked(state.trainer_coin_turn),
    ];
    obs.stadium = stadium;
    obs.decision = [
        decision_kind(state),
        effect_source(state),
        prompt_code(state),
    ];
    obs.events = event_rows(state, player);

    if !over && decider == player {
        put_sorted(&mut obs.choices, &choices_from(legal), "choices");
    }
}

/// Many observations as one flat buffer per key: `n` rows in C order, ready for numpy.
#[derive(Clone, Debug, PartialEq)]
pub struct FlatObs {
    pub hand: Vec<i32>,
    pub discard: Vec<i32>,
    pub decklist: Vec<i32>,
    pub deck_cards: Vec<i32>,
    pub pokemon: Vec<i32>,
    pub energy: Vec<i32>,
    pub pokemon_feats: Vec<f32>,
    pub global: Vec<f32>,
    pub stadium: Vec<i32>,
    pub decision: Vec<i32>,
    pub choices: Vec<i32>,
    pub events: Vec<i32>,
    pub deck_top: Vec<i32>,
    pub deck_top_2: Vec<i32>,
    pub prizes: Vec<i32>,
}

/// One buffer of `obs.len() * row_len` values, written row by row by `copy_row`.
/// Serial on purpose: the buffer is fresh memory, and first-touch page faults from many threads
/// contend (Windows, 32 threads, 1024 rows: 2.5 ms in parallel, 0.8 ms serially).
fn fill<T: Copy + Default>(
    obs: &[Observation],
    row_len: usize,
    copy_row: impl Fn(&Observation, &mut [T]),
) -> Vec<T> {
    let mut out = vec![T::default(); obs.len() * row_len];
    for (row, o) in out.chunks_mut(row_len).zip(obs) {
        copy_row(o, row);
    }
    out
}

/// Each buffer is allocated once, with its final length.
pub fn flatten(obs: &[Observation]) -> FlatObs {
    FlatObs {
        hand: fill(obs, MAX_HAND, |o, row| row.copy_from_slice(&o.hand)),
        discard: fill(obs, 2 * MAX_DISCARD, |o, row| {
            row.copy_from_slice(o.discard.as_flattened())
        }),
        decklist: fill(obs, DECK_SIZE, |o, row| row.copy_from_slice(&o.decklist)),
        deck_cards: fill(obs, DECK_SIZE, |o, row| row.copy_from_slice(&o.deck_cards)),
        pokemon: fill(obs, 2 * SLOTS * STACK, |o, row| {
            row.copy_from_slice(o.pokemon.as_flattened().as_flattened())
        }),
        energy: fill(obs, 2 * SLOTS * MAX_ENERGY, |o, row| {
            row.copy_from_slice(o.energy.as_flattened().as_flattened())
        }),
        pokemon_feats: fill(obs, 2 * SLOTS * POKEMON_FEATS, |o, row| {
            row.copy_from_slice(o.pokemon_feats.as_flattened().as_flattened())
        }),
        global: fill(obs, GLOBAL_FEATS, |o, row| row.copy_from_slice(&o.global)),
        stadium: fill(obs, 1, |o, row| row[0] = o.stadium),
        decision: fill(obs, DECISION_FEATS, |o, row| {
            row.copy_from_slice(&o.decision)
        }),
        choices: fill(obs, MAX_CHOICES, |o, row| row.copy_from_slice(&o.choices)),
        events: fill(obs, EVENT_ROWS * EVENT_FEATS, |o, row| {
            row.copy_from_slice(o.events.as_flattened())
        }),
        deck_top: fill(obs, 1, |o, row| row[0] = o.deck_top),
        deck_top_2: fill(obs, 1, |o, row| row[0] = o.deck_top_2),
        prizes: fill(obs, 2 * PRIZES, |o, row| {
            row.copy_from_slice(o.prizes.as_flattened())
        }),
    }
}

// EnergyType, EventKind, Special and PromptKind order are part of the contract (docs/interface.md);
// this guards the casts above and in `rules/effect/`.
const _: () = assert!(EnergyType::Metal as usize == 7 && EnergyType::Dragon as usize == 8);
const _: () = assert!(
    EventKind::Bench as usize == 0
        && EventKind::PlayTrainer as usize == 1
        && EventKind::Attach as usize == 2
        && EventKind::Evolve as usize == 3
        && EventKind::Attack as usize == 4
        && EventKind::Ability as usize == 5
        && EventKind::KnockOut as usize == 6
        && EventKind::Reveal as usize == 7
        && EventKind::Draw as usize == 8
        && EventKind::Discard as usize == 9
        && EventKind::CoinFlip as usize == 10
        && EventKind::Prizes as usize == 11
        && EventKind::Retreat as usize == 12
        && EventKind::Shuffle as usize == 13
        && EventKind::Switch as usize == 14
        && EventKind::Damage as usize == 15
        && EventKind::Counters as usize == 16
        && EventKind::Condition as usize == 17
        && EventKind::ItemLock as usize == 18
        && EventKind::ToHand as usize == 19
        && EventKind::UseStadium as usize == 20
        && EventKind::Heal as usize == 21
        && EventKind::Marker as usize == 22
);
const _: () = assert!(
    Special::Poisoned as usize == 0
        && Special::Burned as usize == 1
        && Special::Asleep as usize == 2
        && Special::Confused as usize == 3
        && Special::Paralyzed as usize == 4
);
const _: () = assert!(
    PromptKind::UseAbility as usize == 0
        && PromptKind::DiscardFromHand as usize == 1
        && PromptKind::Search as usize == 2
        && PromptKind::SearchEach as usize == 3
        && PromptKind::Gust as usize == 4
        && PromptKind::SwitchMine as usize == 5
        && PromptKind::HeldToHand as usize == 6
        && PromptKind::HeldAttach as usize == 7
        && PromptKind::DiscardEnergy as usize == 8
        && PromptKind::LookTop as usize == 9
        && PromptKind::MoveCounters as usize == 10
        && PromptKind::AttachFromDiscard as usize == 11
        && PromptKind::PlaceCounters as usize == 12
        && PromptKind::DamageTo as usize == 13
        && PromptKind::ChooseAttack as usize == 14
        && PromptKind::HandToDeckTop as usize == 15
        && PromptKind::Heal as usize == 16
        && PromptKind::MoveEnergy as usize == 17
        && PromptKind::DiscardBench as usize == 18
        && PromptKind::AttachFromHand as usize == 19
        && PromptKind::SwapPokemon as usize == 20
        && PromptKind::ChooseMode as usize == 21
        && PromptKind::ChooseFromOppHand as usize == 22
        && PromptKind::OppDiscardsFromHand as usize == 23
        && PromptKind::LockOppAttack as usize == 24
        && PromptKind::ChooseNextEffect as usize == 25
        && PromptKind::TakePrize as usize == 26
);

#[cfg(test)]
mod tests {
    use super::*;
    use crate::deck::Deck;
    use crate::game::Game;
    use rand::{RngExt, SeedableRng};
    use rand_chacha::ChaCha8Rng;
    use std::fs;

    /// 37 observations (odd, not a multiple of any thread chunk) from games at different depths;
    /// odd seeds use the fixture deck with Trainers and Abilities.
    fn sample_observations() -> Vec<Observation> {
        let read = |p: &str| Deck::parse(&fs::read_to_string(p).unwrap()).unwrap();
        let (fire, water) = (
            read("decks/vanilla-fire.txt"),
            read("decks/vanilla-water.txt"),
        );
        let trainers = read("tests/fixtures/fire-trainers.txt");
        (0..37u64)
            .map(|seed| {
                let a = if seed % 2 == 1 { &trainers } else { &fire };
                let mut game = Game::new(a, &water, seed).unwrap();
                let mut rng = ChaCha8Rng::seed_from_u64(seed);
                for _ in 0..seed * 3 {
                    if game.is_over() {
                        break;
                    }
                    let legal = game.legal_actions();
                    game.step(&legal[rng.random_range(0..legal.len())]).unwrap();
                }
                game.observe(game.decision_player())
            })
            .collect()
    }

    #[test]
    fn flatten_matches_observations() {
        let obs = sample_observations();
        let flat = flatten(&obs);
        for (r, o) in obs.iter().enumerate() {
            assert_eq!(flat.hand[r * 60..(r + 1) * 60], o.hand);
            assert_eq!(flat.discard[r * 120..(r + 1) * 120], o.discard.concat());
            assert_eq!(flat.decklist[r * 60..(r + 1) * 60], o.decklist);
            assert_eq!(flat.deck_cards[r * 60..(r + 1) * 60], o.deck_cards);
            let pokemon = o.pokemon.concat().concat();
            assert_eq!(flat.pokemon[r * 90..(r + 1) * 90], pokemon);
            let energy = o.energy.concat().concat();
            assert_eq!(flat.energy[r * 288..(r + 1) * 288], energy);
            let feats = o.pokemon_feats.concat().concat();
            assert_eq!(flat.pokemon_feats[r * 612..(r + 1) * 612], feats);
            assert_eq!(flat.global[r * 29..(r + 1) * 29], o.global);
            assert_eq!(flat.stadium[r], o.stadium);
            assert_eq!(flat.decision[r * 3..(r + 1) * 3], o.decision);
            assert_eq!(flat.choices[r * 64..(r + 1) * 64], o.choices);
            assert_eq!(flat.events[r * 128..(r + 1) * 128], o.events.concat());
            assert_eq!(
                (flat.deck_top[r], flat.deck_top_2[r]),
                (o.deck_top, o.deck_top_2)
            );
            assert_eq!(flat.prizes[r * 12..(r + 1) * 12], o.prizes.concat());
        }
        assert_eq!(flat.choices.len(), 37 * 64);
        assert_eq!(flat.events.len(), 37 * 128);
    }
}
