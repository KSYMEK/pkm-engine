// Pure text helpers for replays: no DOM access, no listeners, safe to import anywhere.
import { cardInfo } from "./board.js";

// labels: replay.labels (may be undefined).
export function playerName(i, labels) {
  const label = labels?.[i];
  return label ? `Player ${i + 1} (${label})` : `Player ${i + 1}`;
}

export const plural = (n, word) => `${n} ${word}${n === 1 ? "" : "s"}`;

const CONDITIONS = ["Poisoned", "Burned", "Asleep", "Confused", "Paralyzed"];
// Marker event value = observation column - 19 (docs/interface.md).
const MARKERS = [
  "can't attack", "can't use one attack", "can't retreat", "takes less damage", "does less damage",
  "does more damage", "is protected from damage", "is protected from effects", "flips a coin to attack",
];

export const possessive = (name) => (name === "You" ? "Your" : `${name}'s`);

// e: replay event; cards: replay.cards; labels: replay.labels.
// plain = use labels as the names ("You" / "Agent") instead of "Player 1 (label)".
export function eventText(e, cards, labels, plain = false) {
  const P = plain ? labels[e.player] : playerName(e.player, labels);
  const card = e.card == null ? "a card" : cardInfo(cards, e.card).name;
  switch (e.kind) {
    case "Bench": return `${P} put ${card} on the Bench`;
    case "PlayTrainer": return `${P} played ${card}`;
    case "Attach": return `${P} attached ${card}`;
    case "Evolve": return `${P} evolved into ${card}`;
    case "Attack": return `${possessive(P)} ${card} used an attack`;
    case "Ability": return `${possessive(P)} ${card} used an ability`;
    case "KnockOut": return `${card} was Knocked Out`;
    case "Reveal": return `${P} revealed ${card}`;
    case "Draw": return `${P} drew ${plural(e.value, "card")}`;
    case "Discard": return `${P} discarded ${card}`;
    case "CoinFlip": return `${P} flipped a coin: ${e.value ? "heads" : "tails"}`;
    case "Prizes": return `${P} took ${plural(e.value, "Prize card")}`;
    case "Retreat": return `${P} retreated`;
    case "Shuffle": return `${P} shuffled ${P === "You" ? "your" : "their"} deck`;
    // A state change, not a choice: the owner's opponent may have caused it (Boss's Orders).
    case "Switch": return `${card} is now ${P === "You" ? "your" : `${P}'s`} Active Pokémon`;
    case "Damage": return `${card} took ${e.value} damage`;
    case "Counters": {
      // value is HP (10 per counter); negative = counters moved off.
      const n = plural(Math.abs(e.value) / 10, "damage counter");
      return e.value < 0 ? `${n} moved off ${card}` : `${card} got ${n}`;
    }
    case "Condition": return `${card} became ${CONDITIONS[e.value] ?? "affected by a Special Condition"}`;
    case "ItemLock": return `${P} can't play Item cards`;
    case "UseStadium": return `${P} used ${card}`;
    case "ToHand": return `${P} put ${card} into ${P === "You" ? "your" : "their"} hand`;
    case "Heal": return `${card} healed ${e.value} damage`;
    case "Marker": return `${card}: ${MARKERS[e.value] ?? "an attack's effect"}`;
    default: return `${e.kind} (${P})`;
  }
}

// Header text of a step. hide = opponent's hand hidden; a card pick by the hidden side is not shown.
export function actionText(step, labels, hide, perspective) {
  if (step.action == null) return "Start of the game";
  const secret = hide && step.actor !== perspective && step.action.startsWith("ChooseCard(");
  return `${playerName(step.actor, labels)}: ${secret ? "chose a card" : step.action}`;
}

// One sentence for an action name (an engine label such as "Evolve(Drakloak, Bench2)").
// P: who acted, other: the opponent ("You" / "Agent"). mon(mine, "Bench2") may return the name of
// the Pokémon in that place (mine = the actor's side); without it the place itself is named.
export function actionSentence(action, P, other, mon = () => null) {
  const whose = (mine) => (mine ? (P === "You" ? "your" : "their") : other === "You" ? "your" : `${other}'s`);
  const place = (s) => (s === "Active" ? "Active Pokémon" : `Bench ${s.slice(5)}`);
  const at = (mine, s) => {
    const name = mon(mine, s);
    return name && mine ? name : `${whose(mine)} ${name || place(s)}`;
  };
  const by = (s) => (mon(true, s) ? `${possessive(P)} ${mon(true, s)}` : P);
  let m;
  if (action === "ChooseCard") return `${P} chose a card`;
  if (action === "EndTurn") return `${P} ended the turn`;
  if (action === "UseStadium") return `${P} used the Stadium`;
  if (action === "GoFirst" || action === "GoSecond") return `${P} chose to go ${action === "GoFirst" ? "first" : "second"}`;
  if (action === "Yes") return `${P} said yes`;
  if (action === "Done") return `${P} chose Done`;
  if ((m = /^ChooseCard\((.+)\)$/.exec(action))) return `${P} chose ${m[1]}`;
  if ((m = /^ChooseNumber\((\d+)\)$/.exec(action))) return `${P} chose ${m[1]}`;
  if ((m = /^ChooseSlot\((Mine|Theirs), (Active|Bench\d+)\)$/.exec(action))) return `${P} chose ${at(m[1] === "Mine", m[2])}`;
  if ((m = /^PlayBasic\((.+)\)$/.exec(action))) return `${P} put ${m[1]} on the Bench`;
  if ((m = /^PlayTrainer\((.+)\)$/.exec(action))) return `${P} played ${m[1]}`;
  if ((m = /^Evolve\((.+), (Active|Bench\d+)\)$/.exec(action))) return `${P} evolved ${at(true, m[2])} into ${m[1]}`;
  if ((m = /^Attach(?:Energy|Tool)\((.+), (Active|Bench\d+)\)$/.exec(action))) return `${P} attached ${m[1]} to ${at(true, m[2])}`;
  if ((m = /^Retreat\((Bench\d+)\)$/.exec(action))) return `${P} retreated ${at(true, "Active")} for ${at(true, m[1])}`;
  if ((m = /^Attack: (.+?)(?: \(Bench\d+\))?$/.exec(action))) return `${by("Active")} used ${m[1]}`;
  if ((m = /^Ability: (.+) \((Active|Bench\d+)\)$/.exec(action))) return `${by(m[2])} used ${m[1]}`;
  if (/^(Attack|AttackWith)\(/.test(action)) return `${P} attacked`;
  if (/^UseAbility\(/.test(action)) return `${P} used an Ability`;
  return P ? `${P}: ${action}` : action;
}

// ---------- log rows (both pages) ----------
// An entry is one step: {turn, player, name, events} (player null = start of the game).

// The event a heading already says ("You played Ultra Ball"): it is not repeated under it.
const SAID = {
  PlayTrainer: "PlayTrainer", PlayBasic: "Bench", AttachEnergy: "Attach", AttachTool: "Attach", Evolve: "Evolve",
  UseStadium: "UseStadium", Retreat: "Retreat", Attack: "Attack", Ability: "Ability", UseAbility: "Ability",
  AttackWith: "Attack",
};
const saidBy = (entry) => SAID[/^\w+/.exec(entry.name)?.[0]];
const isChoice = (entry) => /^(Choose|Yes)/.test(entry.name);

// The card an entry is about: the one its main event names, else the first card its player used.
export function entryCard(entry) {
  const main = entry.events.find((e) => e.kind === saidBy(entry) && e.card != null);
  return (main || entry.events.find((e) => e.card != null && e.player === entry.player))?.card ?? null;
}

// The card to show for entries[i]; a choice without a card of its own (Boss's Orders' target)
// shows the card of the action it answers.
export function shownCard(entries, i) {
  for (let j = i; j >= 0; j--) {
    const id = entryCard(entries[j]);
    if (id != null) return id;
    if (!isChoice(entries[j])) return null;
  }
  return null;
}

// Display rows of a log: a choice whose first event names its card is headed by that event
// ("Agent discarded Dragapult ex"), "Done" joins the row before it, and rows that repeat with
// nothing to show merge into one with a count. Each row keeps the indexes of its entries.
// labels/plain: as eventText. mon: Pokémon names for actionSentence (optional).
export function logRows(entries, cards, labels, plain, mon) {
  const name = (p) => (plain ? labels[p] : playerName(p, labels));
  const rows = [];
  entries.forEach((entry, i) => {
    const prev = rows[rows.length - 1];
    const same = prev && prev.player === entry.player && prev.turn === entry.turn;
    if (entry.name === "Done" && same) {
      prev.events.push(...entry.events);
      prev.steps.push(i);
      return;
    }
    let events = entry.events;
    let heading;
    let card = entryCard(entry);
    if (entry.player == null) {
      heading = entry.name;
    } else if (isChoice(entry) && events[0]?.card != null) {
      heading = eventText(events[0], cards, labels, plain);
      card = events[0].card;
      events = events.slice(1);
    } else if (entry.turn === 0 && entry.name.startsWith("ChooseCard")) {
      const m = /^ChooseCard\((.+)\)$/.exec(entry.name); // setup: a Basic goes into play face down
      heading = `${name(entry.player)} put ${m ? m[1] : "a Pokémon"} into play`;
    } else {
      heading = actionSentence(entry.name, name(entry.player), name(1 - entry.player), mon);
      const said = saidBy(entry);
      const k = events.findIndex((e) => e.kind === said && e.player === entry.player);
      if (k >= 0 && said === "UseStadium") heading = eventText(events[k], cards, labels, plain); // names it
      if (k >= 0) events = events.filter((_, j) => j !== k);
    }
    if (same && !events.length && !prev.events.length && prev.heading === heading) {
      prev.count += 1;
      prev.steps.push(i);
      return;
    }
    rows.push({ turn: entry.turn, player: entry.player, heading, card, events: [...events], steps: [i], count: 1 });
  });
  return rows;
}

// Cards put into play (Trainers, Stadiums, Tools, Energy) during `turn` by their players, or,
// before anything was played this turn, during the turn before. null when there are none.
export function playedCards(entries, turn) {
  for (const t of [turn, turn - 1]) {
    const cards = [];
    for (const entry of entries) {
      if (entry.turn !== t) continue;
      for (const e of entry.events) {
        if ((e.kind === "PlayTrainer" || e.kind === "Attach") && e.card != null) cards.push({ card: e.card, player: e.player });
      }
    }
    if (cards.length) return { now: t === turn, cards };
  }
  return null;
}
