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
// An entry is one step: {turn, player, name, events} (player null = start of the game), optionally
// with `before` (the Pokémon in play before it, boardOf), `prompt` (the decision it answered),
// `forced` (the only legal action) and `ended` (the turn ended during it).

// The event a heading already says ("You played Ultra Ball"): it is not repeated under it.
const SAID = {
  PlayTrainer: "PlayTrainer", PlayBasic: "Bench", AttachEnergy: "Attach", AttachTool: "Attach", Evolve: "Evolve",
  UseStadium: "UseStadium", Retreat: "Retreat", Attack: "Attack", Ability: "Ability", UseAbility: "Ability",
  AttackWith: "Attack",
};
const saidBy = (entry) => SAID[/^\w+/.exec(entry.name)?.[0]];
const isChoice = (entry) => /^(Choose|Yes)/.test(entry.name);

// Per player, the Pokémon in play of a view as [top card, Special Conditions], Active first (null
// when empty): the same shape as `before` in the play server's log.
export function boardOf(step) {
  const mon = (m) => (m ? [m.cards[m.cards.length - 1], m.conditions || []] : null);
  return step.players.map((p) => [mon(p.active), ...p.bench.map(mon)]);
}

// mon(mine, "Bench2") for actionSentence: the name of the Pokémon there before the entry.
function boardMon(entry, cards) {
  return (mine, slot) => {
    const m = entry.before?.[mine ? entry.player : 1 - entry.player]?.[slot === "Active" ? 0 : Number(slot.slice(5))];
    return m ? cardInfo(cards, m[0]).name : null;
  };
}

// The card a decision prompt comes from ("Powerglass: use its Ability?" -> "Powerglass").
const promptSource = (prompt) => /^([^:{]+): /.exec(prompt || "")?.[1] ?? null;

// Only the end of the turn happened in this entry: "End turn", or the answer to a Tool that acts
// at the end of the turn (Powerglass). Everything it logged is then automatic.
function onlyTurnEnd(entry, cards) {
  if (entry.name === "EndTurn") return true;
  const src = promptSource(entry.prompt);
  const tool = src && Object.values(cards).find((c) => c.name === src);
  return Boolean(entry.ended && tool?.subtypes?.includes("Pokémon Tool"));
}

// Why event k of an entry happened, when the entry tells: Pokémon Checkup's Poison (10) and Burn
// (20) on a Poisoned / Burned Active, Froslass's Freezing Shroud, and the coins and Knock Outs of an
// entry that only ended the turn. null when it can't tell (never a guess).
export function eventWhy(entry, k, cards) {
  const e = entry.events[k];
  if (!entry.ended) return null;
  const ending = onlyTurnEnd(entry, cards);
  if (e.kind === "CoinFlip" || e.kind === "KnockOut" || e.kind === "Heal") return ending ? "Pokémon Checkup" : null;
  if (e.kind !== "Counters" || e.value <= 0) return null;
  // Poison and Burn are the last counters of their size on that Pokémon (Freezing Shroud's come first).
  const later = entry.events.slice(k + 1).some((x) => x.kind === "Counters" && x.card === e.card && x.value === e.value);
  const active = entry.before?.[e.player]?.[0];
  if (!later && active?.[0] === e.card) {
    if (e.value === 10 && active[1].includes("Poisoned")) return "Poisoned";
    if (e.value === 20 && active[1].includes("Burned")) return "Burned";
  }
  const froslass = (entry.before || []).some((side) => side.some((m) => m && cardInfo(cards, m[0]).name === "Froslass"));
  return ending && froslass && cardInfo(cards, e.card).name !== "Froslass" ? "Freezing Shroud" : null;
}

// The Discard events that only clear away a Knocked Out Pokémon (its cards right after its
// KnockOut): the Knock Out already says it, and "You discarded" would read as your choice.
function koDiscards(entry) {
  const out = new Set();
  let ko = null;
  entry.events.forEach((e, k) => {
    if (e.kind === "KnockOut") ko = e.player;
    else if (e.kind === "Discard" && e.player === ko) out.add(k);
    else ko = null;
  });
  return out;
}

// The next turn's first draw, logged by the step that ended the turn: its index, or -1.
function turnDraw(entry) {
  const k = entry.events.length - 1;
  const e = entry.events[k];
  return entry.ended && e?.kind === "Draw" && e.value === 1 ? k : -1;
}

// The card an entry is about: the one its main event names, else the first card its player used.
export function entryCard(entry) {
  if (entry.name === "EndTurn") return null; // its events are the end of the turn, not a card it used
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
// nothing to show merge into one with a count. The next turn's first draw gets a row of its own in
// that turn (`auto`). Each row keeps the indexes of its entries; a row event may carry `why`
// (eventWhy). labels/plain: as eventText. mon: Pokémon names for actionSentence (default: the
// entry's `before`).
export function logRows(entries, cards, labels, plain, mon) {
  const name = (p) => (plain ? labels[p] : playerName(p, labels));
  const rows = [];
  entries.forEach((entry, i) => {
    const prev = rows[rows.length - 1];
    const same = prev && !prev.auto && prev.player === entry.player && prev.turn === entry.turn;
    const draw = turnDraw(entry);
    const cleared = koDiscards(entry);
    let events = entry.events.map((e, k) => ({ ...e, why: eventWhy(entry, k, cards) })).filter((_, k) => k !== draw && !cleared.has(k));
    const drawRow = () => {
      if (draw < 0) return;
      const e = entry.events[draw];
      rows.push({ turn: entry.turn + 1, player: e.player, heading: eventText(e, cards, labels, plain), card: null, events: [], steps: [i], count: 1, auto: true });
    };
    if (entry.name === "Done" && same) {
      prev.events.push(...events);
      prev.steps.push(i);
      return drawRow();
    }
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
      heading = actionSentence(entry.name, name(entry.player), name(1 - entry.player), mon || boardMon(entry, cards));
      // "Said yes", "chose Done": name the card that asked ("Powerglass: Agent said yes").
      const src = promptSource(entry.prompt);
      if (src && /^(Choose|Yes|Done)/.test(entry.name)) heading = `${src}: ${heading}`;
      const extra = /^MulliganDraw/.test(entry.prompt || "") && /^ChooseNumber\((\d+)\)$/.exec(entry.name);
      if (extra) heading = `${name(entry.player)} chose to draw ${plural(Number(extra[1]), "extra card")} for the other player's mulligans`;
      const said = saidBy(entry);
      const k = events.findIndex((e) => e.kind === said && e.player === entry.player);
      if (k >= 0 && said === "UseStadium") heading = eventText(events[k], cards, labels, plain); // names it
      if (k >= 0) events = events.filter((_, j) => j !== k);
    }
    if (same && !events.length && !prev.events.length && prev.heading === heading) {
      prev.count += 1;
      prev.steps.push(i);
      return drawRow();
    }
    rows.push({ turn: entry.turn, player: entry.player, heading, card, events, steps: [i], count: 1, forced: Boolean(entry.forced) });
    drawRow();
  });
  return rows;
}

// ---------- the agent's turn, one action at a time (play page recap) ----------

// Indexes of `entries` grouped into actions: a step that is not a choice starts one, and the
// choices that follow join it (Ultra Ball, then its discards and its search).
export function actionGroups(entries) {
  const groups = [];
  entries.forEach((entry, i) => {
    if (groups.length && /^(Choose|Yes$|Done$)/.test(entry.name)) groups[groups.length - 1].push(i);
    else groups.push([i]);
  });
  return groups;
}

// One action in words: {head, parts, kos}. steps: its entries (the first names it); labels: as
// eventText (plain). target(k, e): the name of the Pokémon an Attach event of steps[k] went to,
// or null. Like-events merge ("discarded A and B", "6 damage counters: 3 on A, 3 on B"); the
// next turn's draw and shuffles are left out; Knock Outs come apart with the Prize cards taken.
export function describeAction(steps, cards, labels, target = () => null) {
  const first = steps[0];
  const P = labels[first.player];
  const other = labels[1 - first.player];
  const your = other === "You" ? "your" : `${other}'s`;
  const name = (id) => cardInfo(cards, id).name;
  const list = (xs) => { // "A and B ×2", "A, B and C"
    const n = new Map();
    for (const x of xs) n.set(x, (n.get(x) || 0) + 1);
    const ys = [...n].map(([x, k]) => (k > 1 ? `${x} ×${k}` : x));
    return ys.length < 3 ? ys.join(" and ") : `${ys.slice(0, -1).join(", ")} and ${ys[ys.length - 1]}`;
  };
  const buckets = new Map(); // key -> {say(items), items}, in order of first appearance
  const put = (key, say, item) => {
    if (!buckets.has(key)) buckets.set(key, { say, items: [] });
    buckets.get(key).items.push(item);
  };
  const kos = [];
  let head;
  let skip = -1; // the event the heading already says
  if (isChoice(first) && first.events[0]?.card != null) {
    head = eventText(first.events[0], cards, labels, true);
    skip = 0;
  } else {
    head = actionSentence(first.name, P, other, boardMon(first, cards));
    const src = promptSource(first.prompt);
    if (src && /^(Choose|Yes|Done)/.test(first.name)) head = `${src}: ${head}`;
    skip = first.events.findIndex((e) => e.kind === saidBy(first) && e.player === first.player);
    if (saidBy(first) === "UseStadium" && skip >= 0) head = eventText(first.events[skip], cards, labels, true);
  }
  // A revealed card that a later event moves is said by that event; the others were taken.
  const moved = new Set(steps.flatMap((x) => x.events).filter((e) => ["ToHand", "Attach", "Bench", "Evolve", "Discard"].includes(e.kind)).map((e) => e.card));
  steps.forEach((step, s) => {
    // A later choice whose card the heading does not name says where its events come from (Powerglass).
    const src = s ? promptSource(step.prompt) : null;
    const from = src && !head.includes(src) ? `${src}: ` : "";
    const draw = turnDraw(step);
    const cleared = koDiscards(step);
    step.events.forEach((e, k) => {
      if ((s === 0 && k === skip) || k === draw || cleared.has(k) || e.kind === "Shuffle") return;
      const mine = e.player === first.player;
      const why = eventWhy(step, k, cards);
      const card = e.card == null ? "a card" : name(e.card);
      if (e.kind === "KnockOut") {
        kos.push(`${why ? `${why}: ` : ""}${possessive(labels[e.player])} ${card} was Knocked Out`);
      } else if (e.kind === "Prizes" && kos.length) {
        kos[kos.length - 1] += ` — ${eventText(e, cards, labels, true)}`;
      } else if (why) {
        put(`why${s}:${k}`, (xs) => xs[0], `${why}: ${eventText(e, cards, labels, true)}`);
      } else if (e.kind === "Discard") {
        put(`${from}discard${mine}`, (xs) => `${from}discarded ${mine ? "" : `${your} `}${list(xs)}`, card);
      } else if (e.kind === "Reveal" && !moved.has(e.card)) {
        put(`${from}reveal${mine}`, (xs) => (mine ? `${from}took ${list(xs)}` : `${from}revealed ${your} ${list(xs)}`), card);
      } else if (e.kind === "Reveal") {
        // a later event says where it went
      } else if (e.kind === "Bench" && mine) {
        put(`${from}bench`, (xs) => `${from}put ${list(xs)} on the Bench`, card);
      } else if (e.kind === "Attach") {
        const to = target(s, e);
        put(`${from}attach`, (xs) => `${from}attached ${list(xs)}`, to ? `${card} to ${to}` : card);
      } else if (e.kind === "Damage") {
        put("damage", (xs) => list(xs), `${e.value} damage to ${card}`);
      } else if (e.kind === "Counters" && e.value > 0) {
        put("counters", (xs) => {
          const by = new Map();
          for (const x of xs) by.set(x.card, (by.get(x.card) || 0) + x.n);
          const n = [...by.values()].reduce((a, b) => a + b, 0);
          if (by.size === 1) return `${plural(n, "damage counter")} on ${xs[0].card}`;
          return `${n} damage counters: ${[...by].map(([c, k]) => `${k} on ${c}`).join(", ")}`;
        }, { card, n: e.value / 10 });
      } else if (e.kind === "CoinFlip") {
        put(`${from}coins`, (xs) => `${from}flipped ${xs.join(", ")}`, e.value ? "heads" : "tails");
      } else if (e.kind === "Draw" && mine) {
        put("draw", (xs) => `drew ${plural(xs.reduce((a, b) => a + b, 0), "card")}`, e.value);
      } else {
        put(`${s}:${k}`, (xs) => xs[0], `${from}${eventText(e, cards, labels, true)}`);
      }
    });
  });
  const parts = [...buckets.values()].map((b) => b.say(b.items));
  return { head, parts, kos };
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
