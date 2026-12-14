//! Which effect programs a game ran, and the coverage floor the random games must reach.

use std::collections::BTreeSet;
use std::fmt;

use pkm_engine::actions::Action;
use pkm_engine::cards::{CardId, Supertype, all_cards, card, is_implemented};
use pkm_engine::effects::{Passive, Trigger, attack_effect, effect, rule_effect};
use pkm_engine::state::{Slot, Source, State};
use pkm_engine::testing::print;

/// A set of program keys; Debug shows only its size.
#[derive(Default)]
pub struct Programs(pub BTreeSet<String>);

impl fmt::Debug for Programs {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "{} programs", self.0.len())
    }
}

/// Every attack, Trainer and activated-Ability program of an implemented legal card.
pub fn all_programs() -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    for c in all_cards()
        .iter()
        .filter(|c| c.legal && is_implemented(c.id))
    {
        for a in c
            .attacks
            .iter()
            .filter(|a| attack_effect(&a.text).is_some())
        {
            out.insert(format!("attack: {}", a.text));
        }
        for a in c.abilities.iter().filter(|a| ability_runs(&a.text)) {
            out.insert(format!("ability: {}", a.text));
        }
        if let Some(key) = trainer_key(c.id) {
            out.insert(key);
        }
    }
    out
}

// ponytail: passive Abilities, Tools and Special Energy have no action; they run implicitly
pub fn ability_runs(text: &'static str) -> bool {
    matches!(
        effect(text).map(|e| e.trigger),
        Some(
            Trigger::Activated { .. }
                | Trigger::FromHand { .. }
                | Trigger::OnBenchFromHand { .. }
                | Trigger::OnEvolveFromHand { .. }
        )
    )
}

pub fn attack_key(text: &str) -> Option<String> {
    (!text.is_empty()).then(|| format!("attack: {text}"))
}

pub fn trainer_key(id: CardId) -> Option<String> {
    let c = card(id);
    if c.supertype != Supertype::Trainer || c.has_subtype("Pokémon Tool") {
        return None;
    }
    c.rules
        .iter()
        .find(|r| effect(r).is_some())
        .map(|r| format!("trainer: {r}"))
}

/// The programs this action starts, judged in the state before it.
pub fn programs_of(s: &State, a: &Action) -> Vec<String> {
    let mon = |p: usize, slot: Slot| match slot {
        Slot::Active => s.players[p].active.as_ref(),
        Slot::Bench(i) => s.players[p].bench.get(i as usize),
    };
    let me = s.current;
    // Under an open effect an Attack answers a prompt (Night Joker); the program is not its own.
    let mut out = Vec::new();
    match a {
        // The attacks of the top card, then those of a working Tool that gives its attack (Mega
        // Rayquaza Cap, a Technical Machine, Core Memory to its named holder), then (with
        // Relicanth's Memory Dive) those of the cards it evolved from, newest first
        // (`attack::attack_list`).
        Action::Attack(i) if s.effects.is_empty() => {
            let m = mon(me, Slot::Active).expect("an Active attacks");
            let tools_off = s
                .stadium
                .and_then(|(c, _)| rule_effect(c))
                .map(|e| e.trigger)
                == Some(Trigger::Passive(Passive::ToolsOff));
            // Each Tool that gives its attack, two copies once.
            let mut tools: Vec<_> = m
                .tools
                .iter()
                .copied()
                .filter(|&t| {
                    !tools_off
                        && match rule_effect(t).map(|e| e.trigger) {
                            Some(Trigger::Passive(
                                Passive::ToolAttack | Passive::ToolAttackUntilEndOfTurn,
                            )) => true,
                            Some(Trigger::Passive(Passive::ToolAttackFor(name))) => {
                                m.top().name == name
                            }
                            _ => false,
                        }
                })
                .collect();
            tools.dedup();
            let rest = m.cards.iter().rev().skip(1);
            let attack = m
                .cards
                .last()
                .into_iter()
                .chain(&tools)
                .chain(rest)
                .flat_map(|&c| &card(c).attacks)
                .nth(*i as usize);
            out.extend(attack.and_then(|a| attack_key(&a.text)));
        }
        Action::AttackWith { bench, index } if s.effects.is_empty() => {
            let m = mon(me, Slot::Bench(*bench));
            out.extend(m.and_then(|m| attack_key(&m.top().attacks[*index as usize].text)));
        }
        Action::PlayTrainer(c) => out.extend(trainer_key(*c)),
        Action::UseStadium => out.extend(s.stadium.and_then(|(c, _)| trainer_key(c))),
        Action::UseAbility { slot, index } => {
            let m = mon(me, *slot);
            // A fossil's index 1 discards it from play: no Ability text.
            let ability = m.and_then(|m| m.top().abilities.get(*index as usize));
            out.extend(ability.map(|a| format!("ability: {}", a.text)));
        }
        // A card played from the hand (onto the Bench, or to evolve) may offer its Abilities;
        // an offer after evolving counts only once the owner says `Yes`.
        Action::PlayBasic(c) | Action::Evolve { card: c, .. } => {
            for ab in card(*c).abilities.iter().filter(|ab| {
                let on_evolve = matches!(
                    effect(&ab.text).map(|e| e.trigger),
                    Some(Trigger::OnEvolveFromHand { .. })
                );
                ability_runs(&ab.text) && !on_evolve
            }) {
                out.push(format!("ability: {}", ab.text));
            }
        }
        Action::Yes if evolve_offer(s) => {
            if let Some(Source::Ability { card: c, index, .. }) = s.effects.last().map(|f| f.source)
            {
                out.push(format!(
                    "ability: {}",
                    card(c).abilities[index as usize].text
                ));
            }
        }
        _ => {}
    }
    out
}

/// Is the open effect an Ability offered after evolving from the hand?
pub fn evolve_offer(s: &State) -> bool {
    let Some(f) = s.effects.last() else {
        return false;
    };
    let Source::Ability { card: c, index, .. } = f.source else {
        return false;
    };
    let text = &card(c).abilities[index as usize].text;
    f.offer
        && matches!(
            effect(text).map(|e| e.trigger),
            Some(Trigger::OnEvolveFromHand { .. })
        )
}

/// Does this action start an attack of an ex with printed damage into the opponent's Crustle?
pub fn ex_into_crustle(s: &State, a: &Action) -> bool {
    let me = &s.players[s.current];
    let (attacker, index) = match a {
        Action::Attack(i) if s.effects.is_empty() => (me.active.as_ref(), *i),
        Action::AttackWith { bench, index } if s.effects.is_empty() => {
            (me.bench.get(*bench as usize), *index)
        }
        _ => return false,
    };
    let Some(m) = attacker else { return false };
    let target = s.players[1 - s.current].active.as_ref();
    let walled = target.is_some_and(|t| t.top().id == print("DRI", "12"));
    let attack = m.top().attacks.get(index as usize);
    walled && m.top().name.ends_with(" ex") && attack.is_some_and(|x| x.damage > 0)
}

/// Does this action start an attack whose cost has more symbols than the attacker has Energy cards?
pub fn multi_unit_attack(s: &State, a: &Action) -> bool {
    let me = &s.players[s.current];
    let (attacker, index) = match a {
        Action::Attack(i) if s.effects.is_empty() => (me.active.as_ref(), *i),
        Action::AttackWith { bench, index } if s.effects.is_empty() => {
            (me.bench.get(*bench as usize), *index)
        }
        _ => return false,
    };
    let Some(m) = attacker else { return false };
    let attack = m.top().attacks.get(index as usize);
    attack.is_some_and(|x| x.cost.len() > m.energy.len())
}

pub const COVERAGE_FLOOR_PERCENT: usize = 97;
