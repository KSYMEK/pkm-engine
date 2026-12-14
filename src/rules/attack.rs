//! Attacks: legality, damage calculation, applying an attack.

use rand_chacha::ChaCha8Rng;

use super::checkup::flip_coin;
use super::damage::deal_own_damage;
use super::effect;
use super::energy::{self, Unit};
use super::knockout::resolve_knockouts;
use super::marker::has;
use super::passive;
use crate::actions::Action;
use crate::cards::{CardId, card};
use crate::effects::{MarkerKind, Op, Passive, attack_effect_at};
use crate::state::{
    EventKind, InPlay, Rotation, Slot, Source, State, TurnStep, public_event, push_event,
};

/// Pushes `Attack(i)` of the current player's Active and, with Memory Helix, `AttackWith` for the
/// attacks of its Benched Pokémon: the ones `blocker` finds nothing against.
pub(super) fn legal_actions(state: &State, out: &mut Vec<Action>) {
    let cur = state.current;
    let Some(active) = &state.players[cur].active else {
        return;
    };
    if guard(state, cur, active).is_some() {
        return;
    }
    // The Active's units, once per decision: every attack (also a Benched one) is paid by them.
    let units = energy::units(state, cur, active);
    for (n, &(text_card, i)) in attack_list(state, cur, active).iter().enumerate() {
        if blocker(state, cur, active, text_card, i, &units).is_none() {
            out.push(Action::Attack(n as u8));
        }
    }
    if passive::has_passive(state, cur, Slot::Active, Passive::UseBenchAttacks) {
        for (b, mon) in state.players[cur].bench.iter().enumerate() {
            for index in 0..mon.top().attacks.len() as u8 {
                if blocker(state, cur, active, mon.top_card(), index, &units).is_none() {
                    let bench = b as u8;
                    out.push(Action::AttackWith { bench, index });
                }
            }
        }
    }
}

/// The attacks `player`'s Active can use, as (card they are printed on, index there): those of its
/// top card, then those of each working Tool that gives its attack (Mega Rayquaza Cap, a Technical
/// Machine, or Core Memory to its named holder; two copies of one Tool give it once), then, with a
/// working Relicanth, those of its previous Evolutions from the top down.
/// `Attack(n)` is entry `n`; at most `MAX_ATTACKS` (4, the action space) are offered. A card prints
/// at most 2 attacks, so one Tool's always fits; two Tools are on a Rotom (at most 2 attacks), and
/// only a Technical Machine gives every Pokémon its attack.
// ponytail: a stack with more than 4 attacks loses the last ones; widen the action space then.
pub(crate) fn attack_list(state: &State, player: usize, active: &InPlay) -> Vec<(CardId, u8)> {
    let mut list: Vec<(CardId, u8)> = (0..active.top().attacks.len() as u8)
        .map(|i| (active.top_card(), i))
        .collect();
    let tools = passive::tool_passives(state, active);
    for (i, &tool) in active.tools.iter().enumerate() {
        let gives = match tools[i] {
            Some(Passive::ToolAttack | Passive::ToolAttackUntilEndOfTurn) => true,
            Some(Passive::ToolAttackFor(name)) => active.top().name == name,
            _ => false,
        };
        if gives && !active.tools[..i].contains(&tool) {
            list.extend((0..card(tool).attacks.len() as u8).map(|a| (tool, a)));
        }
    }
    if passive::any_in_play(state, player, Passive::EvolvedUseOldAttacks) {
        for &c in active.cards.iter().rev().skip(1) {
            list.extend((0..card(c).attacks.len() as u8).map(|i| (c, i)));
        }
    }
    list.truncate(4);
    list
}

/// Why the Active of `player` can't attack at all now: Asleep, Paralyzed, a `CantAttack` marker or
/// Power Saver (the first turn is checked per attack, by `blocker`).
fn guard(state: &State, player: usize, active: &InPlay) -> Option<String> {
    let why = if has(active, state.turn, MarkerKind::CantAttack) {
        "this Pokémon can't attack during this turn"
    } else if let Some(why) = passive::attack_forbidden(state, player, active) {
        why
    } else if active.rotation == Some(Rotation::Asleep) {
        "this Pokémon is Asleep"
    } else if matches!(active.rotation, Some(Rotation::Paralyzed { .. })) {
        "this Pokémon is Paralyzed"
    } else {
        return None;
    };
    Some(why.to_string())
}

/// Why attack `i` printed on `text_card` can't be used by `player`'s Active (paid by `units`): the
/// first turn, its own text (`Op::CantUseIf`), a `CantUseAttack` marker or its cost
/// (`passive::attack_cost`, which effects may change).
fn blocker(
    state: &State,
    player: usize,
    active: &InPlay,
    text_card: CardId,
    i: u8,
    units: &[Unit],
) -> Option<String> {
    let attack = &card(text_card).attacks[i as usize];
    let ops = attack_effect_at(text_card, i).map_or(&[][..], |e| &e.ops);
    // Volbeat's Quick Sign may be used in the first turn, and any attack of a working Meloetta ex.
    if state.turn == 1
        && !ops.contains(&Op::AttackFirstTurn)
        && !passive::has_passive(state, player, Slot::Active, Passive::AttacksOnFirstTurn)
    {
        return Some("the player who goes first can't attack in their first turn".to_string());
    }
    let source = Source::Attack {
        card: text_card,
        index: i,
    };
    if effect::cant_use(state, player, &source, ops) {
        return Some("this attack's text forbids using it now".to_string());
    }
    if has(
        active,
        state.turn,
        MarkerKind::CantUseAttack(attack.name.as_str()),
    ) {
        return Some("this Pokémon can't use this attack during this turn".to_string());
    }
    let cost = passive::attack_cost(state, player, text_card, i);
    if energy::can_pay(&cost, units) {
        return None;
    }
    let mut why = if units.len() < cost.len() {
        let n = cost.len() - units.len();
        format!("needs {n} more Energy")
    } else {
        "needs other types of Energy".to_string()
    };
    if cost.as_ref() != attack.cost.as_slice() {
        let names: Vec<String> = cost.iter().map(|t| format!("{t:?}")).collect();
        why += &format!(" (an effect changed its cost to {})", names.join(" "));
    }
    Some(why)
}

/// Each attack of `player`'s Active, by name, with why it can't be used now (`None`: it can, when
/// it is their turn to attack). The same checks as `legal_actions`; empty without an Active.
pub fn attack_blockers(state: &State, player: usize) -> Vec<(String, Option<String>)> {
    let Some(active) = &state.players[player].active else {
        return Vec::new();
    };
    let guard = guard(state, player, active);
    let units = energy::units(state, player, active);
    attack_list(state, player, active)
        .into_iter()
        .map(|(text_card, i)| {
            let name = card(text_card).attacks[i as usize].name.clone();
            let why = guard
                .clone()
                .or_else(|| blocker(state, player, active, text_card, i, &units));
            (name, why)
        })
        .collect()
}

/// `AttackWith`: the Active uses attack `index` of Bench `bench` (Mew's Energy covers its printed cost).
pub(super) fn apply_with(state: &mut State, rng: &mut ChaCha8Rng, bench: u8, index: u8) {
    let text_card = state.players[state.current].bench[bench as usize].top_card();
    begin_attack(state, rng, text_card, index);
}

/// The public Attack event of an attack being used, also a copied one and one a coin then stops
/// (card = text_card, value = index).
pub(super) fn log_attack(state: &mut State, player: usize, text_card: CardId, index: u8) {
    let event = public_event(EventKind::Attack, player, Some(text_card), index as i16);
    push_event(state, event);
}

/// Attack event (`log_attack`), an `AttackFlip` marker's coin, Confusion, then the records of a
/// used attack and the Source::Attack frame. The frame deals the damage (`Op::AttackDamage`); when
/// it finishes, the attack ends (`end_attack`). Only the outermost attack starts here; a copied
/// one is a nested frame (`Op::CopyAttack`). An attack a coin stops was tried (`tried_turn`:
/// Festival Lead tries again) but not used, so it leaves no other record.
pub(super) fn begin_attack(state: &mut State, rng: &mut ChaCha8Rng, text_card: CardId, index: u8) {
    assert!(
        state.effects.is_empty(),
        "an attack starts from the Main phase"
    );
    let (cur, turn) = (state.current, state.turn);
    log_attack(state, cur, text_card, index);
    let attacker = state.players[cur].active.as_mut().expect("attacker exists");
    attacker.tried_turn = turn;
    let attacker = state.players[cur].active.as_ref().expect("attacker exists");
    let coin = has(attacker, state.turn, MarkerKind::AttackFlip);
    let both = has(attacker, state.turn, MarkerKind::AttackFlipBoth);
    let confused = attacker.rotation == Some(Rotation::Confused);
    let counters = u16::from(attacker.confusion_counters);
    // Octillery's Jet of Ink: both coins are flipped, any tails stops the attack.
    if both {
        let first = flip_coin(state, rng, cur);
        let second = flip_coin(state, rng, cur);
        if !(first && second) {
            end_attack(state);
            return;
        }
    }
    if coin && !flip_coin(state, rng, cur) {
        // Tails: the attack doesn't happen.
        end_attack(state);
        return;
    }
    if confused && !flip_coin(state, rng, cur) {
        // Tails: the attacker hurts itself and the attack does nothing.
        deal_own_damage(state, cur, Slot::Active, 10 * counters.max(3));
        resolve_knockouts(state);
        end_attack(state);
        return;
    }
    // The attack is used. Only the attack the Pokémon uses counts, not one it copies.
    let name = card(text_card).attacks[index as usize].name.as_str();
    state.flags.attack_names.push(name);
    if let Some(a) = state.players[cur].active.as_mut() {
        a.attacked_turn = turn;
        a.used_attacks.retain(|&(t, _)| t + 2 >= turn);
        a.used_attacks.push((turn, name));
        state.flags.attacker = Some(a.top_card());
    }
    let source = Source::Attack {
        card: text_card,
        index,
    };
    assert!(
        effect::program(&source).is_some(),
        "attack text has no program"
    );
    effect::start(state, rng, cur, source);
}

/// The one end of an attack (`effect::finish` for the outermost attack, both tails branches of
/// `begin_attack`): `attacks += 1`. After a first attack under Festival Grounds the step stays
/// Main and `rules::advance` asks `attack_again` once the Knock Outs and promotions are done (a
/// Knocked Out Flutter Mane switches Festival Lead back on); otherwise Checkup.
pub(super) fn end_attack(state: &mut State) {
    state.flags.attacks += 1;
    state.step = if state.flags.attacks == 1 && festival_grounds(state) {
        TurnStep::Main
    } else {
        TurnStep::Checkup
    };
}

fn festival_grounds(state: &State) -> bool {
    state
        .stadium
        .is_some_and(|(s, _)| card(s).name == "Festival Grounds")
}

/// Festival Lead: `flags.attacks == 1`, the Stadium in play is named "Festival Grounds", the
/// current Active tried to attack this turn (`tried_turn`, also when a coin stopped it) and has a
/// working `AttackTwice`, and at least one attack is legal (never a Main decision with only
/// `EndTurn`).
pub(super) fn attack_again(state: &State) -> bool {
    let cur = state.current;
    let attacker = state.players[cur]
        .active
        .as_ref()
        .is_some_and(|a| a.tried_turn == state.turn);
    if state.flags.attacks != 1
        || !festival_grounds(state)
        || !attacker
        || !passive::has_passive(state, cur, Slot::Active, Passive::AttackTwice)
    {
        return false;
    }
    let mut attacks = Vec::new();
    legal_actions(state, &mut attacks);
    !attacks.is_empty()
}
