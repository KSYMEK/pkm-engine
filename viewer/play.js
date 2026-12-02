// Play page: talks to `python -m pkm_engine.play`, draws with board.js, keeps no game state of its own.
// You act on the objects: buildPlan() maps every legal action to the card or place it acts on.
// Click a lit card: one action happens at once (or lights its targets); several open a small menu.
// Only actions without a card (End turn, Yes/Done, ...) are band buttons, and "All actions" always
// lists every legal action by name.
// After your move the agent's turn plays back on the table (the server's `recap`), one action at a time.
import { renderBoard, markBoard, placeNear, icon, cardInfo, cardEl, enableZoom } from "./board.js";
import { eventText, actionSentence, plural, possessive, logRows, shownCard, playedCards } from "./text.js";
import { renderLog as drawLog } from "./log.js";

const $ = (id) => document.getElementById(id);
const els = {
  board: $("board"), note: $("note"), log: $("log"), newGame: $("new-game"), menu: $("menu"), status: $("status"),
};

let state = null; // last /api/state response
let busy = false; // a request is running
let stale = false; // after an error the actions are old: they stay hidden until the state is reloaded
let error = ""; // last error, shown in the band
let plan = null; // the legal actions mapped onto the table (buildPlan)
let sel = null; // {key, option}: the selected object and, while picking a target, the chosen option
let tickFrom = null; // view before the latest state: its changed numbers tick on the next render
let shownLog = []; // log entries (JSON) shown before, to mark the new ones
let koNotes = []; // Knock Outs among the new log entries, with the Prize cards taken (the band banner)
let logItems = []; // [row, element] of the log rail, to follow the recap
let recap = null; // {i, timer} while the agent's turn plays back on the table
let recapList = false; // reduced motion: the agent's turn as a list above the band
const RECAP_MS = 850;
const calm = matchMedia("(prefers-reduced-motion: reduce)");
let menuClosed = { key: null, at: 0 }; // the object whose menu just closed (a second click closes it)

function node(tag, cls, text) {
  const e = document.createElement(tag);
  if (cls) e.className = cls;
  if (text !== undefined) e.textContent = text;
  return e;
}

function button(text, onClick, cls = "") {
  const b = node("button", `btn ${cls}`, text);
  b.type = "button";
  b.disabled = busy;
  b.addEventListener("click", onClick);
  return b;
}

// ---------- server calls ----------

async function call(method, path, body) {
  busy = true;
  render();
  try {
    const res = await fetch(path, {
      method,
      headers: body ? { "Content-Type": "application/json" } : {},
      body: body ? JSON.stringify(body) : undefined,
    });
    const text = await res.text();
    let data = null;
    try { data = JSON.parse(text); } catch (e) { /* not JSON, reported below */ }
    if (!res.ok) throw Object.assign(new Error(data?.error || `HTTP ${res.status}`), { status: res.status });
    if (!data) throw new Error("the server sent something that is not JSON");
    return data;
  } finally {
    busy = false;
  }
}

async function update(method, path, body) {
  const hadFocus = document.activeElement !== document.body && document.activeElement !== els.newGame;
  const before = state?.view || null;
  stopRecap();
  recapList = false;
  try {
    state = await call(method, path, body);
    state.log ??= []; // fields an older server does not send yet
    state.recap ??= [];
    state.decklist ??= [];
    state.attack_notes ??= [];
    stale = false;
    error = "";
    tickFrom = before;
  } catch (e) {
    stale = true;
    if (e.status === 409) return reload(); // the page was behind the server: show the real state
    error = e.message;
  }
  sel = null;
  if (els.menu.matches(":popover-open")) els.menu.hidePopover();
  if (!stale) renderLog();
  if (!stale && path === "/api/act" && state.recap.length) return startRecap();
  render();
  if (hadFocus) focusFirst();
}

const act = (index) => update("POST", "/api/act", { index, version: state.version });
const reload = () => update("GET", "/api/state");
const newGame = () => update("POST", "/api/new", { seed: Math.floor(Math.random() * 1e9) });

async function downloadReplay() {
  try {
    const res = await fetch("/api/replay");
    const text = await res.text();
    if (!res.ok) throw new Error(JSON.parse(text).error || `HTTP ${res.status}`);
    const seed = JSON.parse(text).seed;
    const a = node("a");
    a.href = URL.createObjectURL(new Blob([text], { type: "application/json" }));
    a.download = `pkm-engine-replay-${seed}.json`;
    document.body.append(a);
    a.click();
    a.remove();
    setTimeout(() => URL.revokeObjectURL(a.href), 10000);
  } catch (e) {
    error = `Could not download the replay: ${e.message}`;
    renderBand();
  }
}

// ---------- mapping actions to objects ----------

// "Active" -> "0:active:0", "Bench2" -> "0:bench:1" (action names count the Bench from 1).
function slotKey(player, slot) {
  return slot === "Active" ? `${player}:active:0` : `${player}:bench:${Number(slot.slice(5)) - 1}`;
}

// "your Active Dragapult ex", "the agent's Bench 2 Dreepy"
function slotText(player, slot) {
  const pl = state.view.players[player];
  const mon = slot === "Active" ? pl.active : pl.bench[Number(slot.slice(5)) - 1];
  const where = slot === "Active" ? "Active" : `Bench ${slot.slice(5)}`;
  const whose = player === state.human ? "your" : "the agent's";
  return mon ? `${whose} ${where} ${cardInfo(state.cards, mon.cards[mon.cards.length - 1]).name}` : `${whose} ${where}`;
}

const stadiumName = () => (state.view.stadium ? cardInfo(state.cards, state.view.stadium.card).name : "the Stadium");

// Decisions where ChooseCard picks a card from your own hand (the hand cards light up). Every other
// ChooseCard (search results, discard pile, attached Energy) goes to the choice tray.
const HAND_PICK = /^(SetupActive|SetupBench)$|from your hand|top of your deck/;

const VERBS = {
  Evolve: (card) => [`Evolve into ${card}…`, `Choose a Pokémon to evolve into ${card}`],
  AttachEnergy: (card) => [`Attach ${card}…`, `Choose a Pokémon for ${card}`],
  AttachTool: (card) => [`Attach ${card}…`, `Choose a Pokémon for ${card}`],
};

// plan.hand: card name -> options; plan.mons: object key -> options. An option is either direct
// {label, action} or targeted {label, prompt, targets: Map(key -> action)}.
function buildPlan() {
  const { view, human, actions, cards } = state;
  const me = view.players[human];
  const p = { hand: new Map(), mons: new Map(), picks: new Map(), handPicks: new Map(), tray: [], band: [], endTurn: null };
  if (stale || busy || state.result) return p;
  const decision = view.pending != null;
  const handPick = HAND_PICK.test(view.pending || "");
  const inHand = new Set(me.hand.map((id) => cardInfo(cards, id).name));
  const list = (map, key) => map.get(key) || map.set(key, []).get(key);
  const direct = (map, key, label, a) => list(map, key).push({ label, action: a });
  const targeted = (map, key, verb, [label, prompt], target, a) => {
    const options = list(map, key);
    let o = options.find((x) => x.verb === verb);
    if (!o) options.push((o = { verb, label, prompt, targets: new Map() }));
    o.targets.set(target, a);
  };
  for (const a of actions) {
    const n = a.name;
    let m;
    if (n === "EndTurn") p.endTurn = a;
    else if ((m = /^ChooseSlot\((Mine|Theirs), (Active|Bench\d+)\)$/.exec(n))) {
      p.picks.set(slotKey(m[1] === "Mine" ? human : 1 - human, m[2]), a);
    } else if ((m = /^ChooseCard\((.+)\)$/.exec(n))) {
      if (handPick && inHand.has(m[1])) p.handPicks.set(m[1], a);
      else p.tray.push(a);
    } else if (decision) {
      p.band.push(a); // Yes, Done, GoFirst, ChooseNumber, a copied attack, ...
    } else if ((m = /^PlayBasic\((.+)\)$/.exec(n))) {
      targeted(p.hand, m[1], "bench", [`Put ${m[1]} on the Bench…`, `Choose a Bench place for ${m[1]}`], `${human}:bench:${me.bench.length}`, a);
    } else if ((m = /^PlayTrainer\((.+)\)$/.exec(n))) {
      direct(p.hand, m[1], `Play ${m[1]}`, a);
    } else if ((m = /^(Evolve|AttachEnergy|AttachTool)\((.+), (Active|Bench\d+)\)$/.exec(n))) {
      targeted(p.hand, m[2], m[1], VERBS[m[1]](m[2]), slotKey(human, m[3]), a);
    } else if ((m = /^Retreat\(Bench(\d+)\)$/.exec(n))) {
      targeted(p.mons, `${human}:active:0`, "retreat", ["Retreat…", "Choose a Benched Pokémon to switch in"], `${human}:bench:${m[1] - 1}`, a);
    } else if ((m = /^(Ability: .+) \((Active|Bench\d+)\)$/.exec(n))) {
      direct(p.mons, slotKey(human, m[2]), m[1], a); // an Ability belongs to the Pokémon that has it
    } else if ((m = /^(Attack: .+) \((Bench\d+)\)$/.exec(n))) {
      // Memory Helix (Mew ex): the Active attacks with a Benched Pokémon's attack, so it sits on the Active's menu
      direct(p.mons, `${human}:active:0`, `${m[1]} (from ${slotText(human, m[2])})`, a);
    } else if (/^Attack(: |\()/.test(n)) {
      direct(p.mons, `${human}:active:0`, n, a);
    } else if ((m = /^UseAbility\((Active|Bench\d+), \d+\)$/.exec(n))) {
      direct(p.mons, slotKey(human, m[1]), n, a);
    } else if ((m = /^AttackWith\(Bench\d+, \d+\)$/.exec(n))) {
      direct(p.mons, `${human}:active:0`, n, a);
    } else if (n === "UseStadium") {
      direct(p.mons, "stadium", `Use ${stadiumName()}`, a);
    } else {
      p.band.push(a); // fallback: nothing on the table to click, so it is a band button
    }
  }
  return p;
}

// Readable name of any legal action, for buttons and the "All actions" list.
function niceName(a, hasYes) {
  const n = a.name;
  const me = state.human;
  let m;
  if (n === "EndTurn") return "End turn";
  if (n === "GoFirst") return "Go first";
  if (n === "GoSecond") return "Go second";
  if (n === "Done") return hasYes ? "No" : "Done";
  if ((m = /^ChooseNumber\((\d+)\)$/.exec(n))) return m[1];
  if ((m = /^ChooseCard\((.+)\)$/.exec(n))) return `Choose ${m[1]}`;
  if ((m = /^ChooseSlot\((Mine|Theirs), (Active|Bench\d+)\)$/.exec(n))) return `Choose ${slotText(m[1] === "Mine" ? me : 1 - me, m[2])}`;
  if ((m = /^PlayBasic\((.+)\)$/.exec(n))) return `Put ${m[1]} on the Bench`;
  if ((m = /^PlayTrainer\((.+)\)$/.exec(n))) return `Play ${m[1]}`;
  if ((m = /^Evolve\((.+), (Active|Bench\d+)\)$/.exec(n))) return `Evolve ${slotText(me, m[2])} into ${m[1]}`;
  if ((m = /^Attach(?:Energy|Tool)\((.+), (Active|Bench\d+)\)$/.exec(n))) return `Attach ${m[1]} to ${slotText(me, m[2])}`;
  if ((m = /^Retreat\(Bench(\d+)\)$/.exec(n))) return `Retreat to ${slotText(me, `Bench${m[1]}`)}`;
  if (n === "UseStadium") return `Use ${stadiumName()}`;
  return n;
}

// Engine decision text -> a sentence. Effect prompts already are ("Ultra Ball: search your deck").
function promptText(p) {
  const fixed = {
    ChooseTurnOrder: "Go first or second?",
    SetupActive: "Choose your Active Pokémon",
    SetupBench: "Put Basic Pokémon on your Bench, then Done",
    PromoteActive: "Choose a new Active Pokémon",
  };
  if (fixed[p]) return fixed[p];
  let m = /^MulliganDraw \{ max: (\d+) \}$/.exec(p);
  if (m) return `The agent took mulligans: draw up to ${plural(Number(m[1]), "extra card")}`;
  m = /^RetreatPayment \{ remaining: (\d+)/.exec(p);
  if (m) return `Choose Energy to discard for the Retreat (${m[1]} left)`;
  return p;
}

// ---------- marks: what is lit, selected and dimmed ----------

function marksNow() {
  const marks = {};
  if (!plan || busy || stale || state.result) return { marks, choosing: false };
  const { view, human, cards } = state;
  if (sel) {
    marks[sel.key] = "selected";
    for (const k of sel.option?.targets?.keys() || []) marks[k] = "lit";
    return { marks, choosing: true };
  }
  view.players[human].hand.forEach((id, i) => {
    const name = cardInfo(cards, id).name;
    if (plan.hand.has(name) || plan.handPicks.has(name)) marks[`${human}:hand:${i}`] = "lit";
  });
  for (const k of plan.mons.keys()) marks[k] = "lit";
  for (const k of plan.picks.keys()) marks[k] = "lit";
  const choosing = view.pending != null && plan.picks.size + plan.handPicks.size + plan.tray.length > 0;
  return { marks, choosing };
}

// Selection changed: re-light the table (no rebuild, so lifts and rings animate) and redo the band.
function refresh() {
  const { marks, choosing } = marksNow();
  markBoard(els.board, marks, choosing);
  renderBand();
}

function cancel() {
  sel = null;
  refresh();
}

function choose(o) {
  const key = o.dataset.key;
  const target = sel?.option?.targets?.get(key);
  if (target) return act(target.index);
  if (sel?.key === key) return cancel();
  if (menuClosed.key === key && performance.now() - menuClosed.at < 400) return; // that click closed its menu
  if (plan.picks.has(key)) return act(plan.picks.get(key).index);
  const name = o.dataset.zone === "hand" ? cardInfo(state.cards, o.dataset.card).name : null;
  if (name && plan.handPicks.has(name)) return act(plan.handPicks.get(name).index);
  const options = name ? plan.hand.get(name) : plan.mons.get(key);
  if (!options) return cancel();
  // One action: one click does it (a targeted one first lights its targets). Several: a menu.
  if (options.length === 1 && !options[0].targets) return act(options[0].action.index);
  sel = { key, option: null };
  if (options.length === 1) {
    sel.option = options[0];
    return refresh();
  }
  refresh();
  openMenu(o, options.map((opt) => ({
    label: opt.label,
    run: () => {
      if (!opt.targets) return act(opt.action.index);
      sel = { key, option: opt };
      refresh();
    },
  })));
}

// ---------- the small anchored menu (popover: escapes the table, closes on Escape / outside click) ----------

function openMenu(anchor, items) {
  els.menu.replaceChildren();
  for (const it of items) {
    const b = node("button", "", it.label);
    b.type = "button";
    b.setAttribute("role", "menuitem");
    if (it.title) b.title = it.title;
    b.addEventListener("click", () => {
      els.menu.hidePopover();
      it.run();
    });
    els.menu.append(b);
  }
  els.menu._key = sel?.key ?? null;
  els.menu.showPopover();
  placeNear(els.menu, anchor);
  els.menu.querySelector("button")?.focus();
}

els.menu.addEventListener("beforetoggle", (e) => {
  if (e.newState === "closed") els.menu.classList.remove("placed");
});
els.menu.addEventListener("toggle", (e) => {
  if (e.newState !== "closed") return;
  menuClosed = { key: els.menu._key, at: performance.now() };
  if (sel && !sel.option && !busy) cancel(); // closed without choosing: drop the selection
});
els.menu.addEventListener("keydown", (e) => {
  const items = [...els.menu.querySelectorAll("button")];
  const i = items.indexOf(document.activeElement);
  const to = { ArrowDown: i + 1, ArrowUp: i - 1, Home: 0, End: items.length - 1 }[e.key];
  if (to === undefined) return;
  e.preventDefault();
  items[(to + items.length) % items.length].focus();
});

// ---------- the middle band: prompt, choice tray, buttons ----------

function say(main, text, cls, sub) {
  main.append(node("div", `prompt ${cls}`, text));
  if (sub) main.append(node("div", "sub", sub));
  els.status.textContent = text;
}

// One card in the tray: a button when it can be chosen (`a`), else a dimmed card you can still zoom.
function pick(info, a, count) {
  const p = node(a ? "button" : "div", a ? "pick" : "pick off");
  if (a) {
    p.type = "button";
    p.title = `Choose ${info.name}`;
    p.addEventListener("click", () => act(a.index));
  }
  p.append(cardEl(info), node("span", "", info.name));
  if (count > 1) p.append(node("span", "n", `×${count}`));
  return p;
}

// [[id, count], ...] of a list of card ids, in the list's order.
function counted(ids) {
  const m = new Map();
  for (const id of ids) m.set(id, (m.get(id) || 0) + 1);
  return [...m];
}

// What a player deduces at the table while looking through their deck: the decklist minus every
// card they can see. The rest lies in the Prizes. null when it does not add up (a card in a place
// the view does not show), so the page never shows a wrong guess.
function deducedPrizes() {
  const me = state.view.players[state.human];
  const left = new Map(state.decklist.map((d) => [d.card, d.count]));
  const seen = [...me.deck_cards, ...me.hand, ...me.discard];
  for (const m of [me.active, ...me.bench]) {
    if (m) seen.push(...m.cards, ...m.energy, ...(m.tool != null ? [m.tool] : []));
  }
  if (state.view.stadium?.owner === state.human) seen.push(state.view.stadium.card);
  for (const id of seen) {
    if (!left.get(id)) return null;
    left.set(id, left.get(id) - 1);
  }
  const prizes = [...left].filter(([, n]) => n > 0);
  return prizes.reduce((sum, [, n]) => sum + n, 0) === me.prizes ? prizes : null;
}

// ChooseCard choices that are not on the table. While you search your deck it shows the whole deck
// (grouped, ×N), the cards you may take lit, plus the Prize cards you can deduce from it.
function tray(list) {
  const name = (a) => /^ChooseCard\((.+)\)$/.exec(a.name)[1];
  const byName = new Map(list.map((a) => [name(a), a]));
  const deck = state.view.players[state.human].deck_cards;
  const t = node("div", "tray");
  t.setAttribute("role", "group");
  t.setAttribute("aria-label", deck ? "Your deck" : "Cards to choose from");
  const row = node("div", "tray-row");
  if (deck) {
    for (const [id, n] of counted(deck)) {
      const info = cardInfo(state.cards, id);
      row.append(pick(info, byName.get(info.name), n));
      byName.delete(info.name);
    }
  }
  for (const [n, a] of byName) {
    row.append(pick(Object.values(state.cards).find((c) => c.name === n) || { name: n, supertype: "", types: [], image: "" }, a, 1));
  }
  if (row.children.length > 12) t.classList.add("many");
  if (deck && !list.length) t.append(node("div", "tray-title tray-empty", "No card in your deck fits this search — press Done to go on"));
  t.append(row);
  const prizes = deck && state.decklist.length ? deducedPrizes() : null;
  if (prizes) {
    t.append(node("div", "tray-title", "Prize cards (deduced)"));
    const p = node("div", "tray-row deduced");
    for (const [id, n] of prizes) p.append(pick(cardInfo(state.cards, id), null, n));
    t.append(p);
  }
  return t;
}

function allActionsButton() {
  const b = button("All actions", () => {
    const hasYes = state.actions.some((a) => a.name === "Yes");
    openMenu(b, state.actions.map((a) => ({ label: niceName(a, hasYes), title: a.name, run: () => act(a.index) })));
  }, "quiet small");
  b.prepend(icon("list"));
  b.setAttribute("aria-haspopup", "menu");
  return b;
}

function replayButton() {
  const b = button("", (e) => {
    e.stopPropagation(); // the table's own click handler would skip it right away
    startRecap();
  }, "quiet small icon-only");
  b.append(icon("replay"));
  b.title = "Replay the agent's turn";
  b.setAttribute("aria-label", "Replay the agent's turn");
  return b;
}

function renderBand() {
  const main = els.board.querySelector("[data-band=main]");
  const side = els.board.querySelector("[data-band=side]");
  if (!main) return;
  main.parentElement.querySelector(".tray, .recap-list")?.remove();
  main.replaceChildren();
  side.replaceChildren();
  const { view, human } = state;
  const sub = view.current === human ? `Turn ${view.turn}` : `Turn ${view.turn} · the agent's turn`;
  if (error) {
    say(main, error, "error");
    side.append(button("Reload state", reload));
    return;
  }
  if (busy) return say(main, "Agent is thinking…", "", sub);
  const r = state.result;
  if (r) {
    const text = r.tie ? "Tie" : r.winner === human ? "You win" : "Agent wins";
    say(main, `${text}${r.truncated ? " (turn limit)" : ""}`, "result", `Game over after ${plural(r.turns, "turn")}`);
    koBanner(main);
    if (state.recap.length) side.append(replayButton());
    side.append(button("Download replay", downloadReplay), button("New game", newGame));
    if (recapList) main.parentElement.append(recapPanel());
    return;
  }
  if (!state.actions.length) {
    say(main, "Waiting for the agent…", "", sub);
    side.append(button("Reload state", reload));
    return;
  }
  if (sel?.option) {
    say(main, sel.option.prompt, "act", "Click a lit place · Escape cancels");
    side.append(button("Cancel", cancel));
    return;
  }
  say(main, view.pending ? promptText(view.pending) : "Your move", "act", sub);
  koBanner(main);
  if (!view.pending) main.append(attackNotes() ?? "");
  // A search of your own deck shows the deck even when no card in it fits (only Done is left).
  const searching = view.players[human].deck_cards != null;
  if (recapList) main.parentElement.append(recapPanel()); // the tray waits until the list is closed
  else if (plan.tray.length || searching) main.parentElement.append(tray(plan.tray));
  const hasYes = plan.band.some((a) => a.name === "Yes");
  if (plan.band.length <= 4) {
    for (const a of plan.band) side.append(button(niceName(a, hasYes), () => act(a.index), "lit"));
  } else {
    const more = button("Choose…", () => openMenu(more, plan.band.map((a) => ({ label: niceName(a, hasYes), title: a.name, run: () => act(a.index) }))), "lit");
    side.append(more);
  }
  if (state.recap.length) side.append(replayButton());
  side.append(allActionsButton());
  if (plan.endTurn) side.append(button("End turn", () => act(plan.endTurn.index), "go"));
}

function focusFirst() {
  const t = els.board.querySelector('[data-key].lit, .tray .pick, [data-band=side] .btn:not(.quiet)');
  t?.focus({ preventScroll: true });
}

// ---------- log: one group per action, its events under it ----------

function names() {
  const labels = ["", ""];
  labels[state.human] = "You";
  labels[1 - state.human] = "Agent";
  return labels;
}

function heading(entry, mon) {
  if (entry.player == null) return entry.name;
  const labels = names();
  return actionSentence(entry.name, labels[entry.player], labels[1 - entry.player], mon);
}

// Length of the longest end of `old` that is also the start of `now` (capped lists that slide).
function overlap(old, now) {
  let k = Math.min(old.length, now.length);
  while (k > 0 && old.slice(-k).join("\n") !== now.slice(0, k).join("\n")) k--;
  return k;
}

function renderLog() {
  const { log, cards, human } = state;
  const now = log.map((e) => JSON.stringify(e));
  const fresh = overlap(shownLog, now);
  // On a first load the whole log is new: no banner for old Knock Outs.
  koNotes = shownLog.length ? knockOuts(log.slice(fresh)) : [];
  shownLog = now;
  const rows = logRows(log, cards, names(), true);
  const els2 = drawLog(els.log, rows, cards, names(), true, {
    side: (p) => (p === human ? "you" : "agent"),
    lock: (e) => (e.private_to != null ? "Only you can see this" : null),
    fresh: (row) => row.steps[row.steps.length - 1] >= fresh,
  });
  logItems = rows.map((row, i) => [row, els2[i]]);
  els.log.scrollTop = els.log.scrollHeight;
}

// "Agent's Mega Kangaskhan ex was Knocked Out — You took 3 Prize cards", one line per Knock Out.
function knockOuts(entries) {
  const labels = names();
  const out = [];
  for (const entry of entries) {
    for (const e of entry.events) {
      if (e.kind === "KnockOut") {
        out.push(`${possessive(labels[e.player])} ${cardInfo(state.cards, e.card).name} was Knocked Out`);
      } else if (e.kind === "Prizes" && out.length) {
        out[out.length - 1] += ` — ${eventText(e, state.cards, labels, true)}`;
      }
    }
  }
  return out;
}

// Why the attacks of your Active can't be used now, one line each ("Phantom Dive: needs 1 more Energy").
function attackNotes() {
  const blocked = state.attack_notes.filter((n) => n.reason);
  if (!blocked.length) return null;
  const box = node("div", "attack-notes");
  box.setAttribute("aria-label", "Attacks you can't use now");
  for (const n of blocked) {
    const line = node("div", "attack-note");
    line.append(node("b", "", n.name), `: ${n.reason}`);
    box.append(line);
  }
  return box;
}

function koBanner(main) {
  if (!koNotes.length) return;
  const b = node("div", "ko-banner");
  b.setAttribute("role", "status");
  for (const text of koNotes) b.append(node("div", "", text));
  main.prepend(b);
}

// ---------- the agent's turn, played back on the table ----------

// What changed between two views: those places get the quiet agent marker (never amber).
function changes(a, b) {
  const marks = {};
  if (!a) return marks;
  const sig = (m) => (m ? JSON.stringify([m.cards, m.energy, m.tool, m.damage, m.hp, m.conditions]) : "");
  for (const p of [0, 1]) {
    const pa = a.players[p];
    const pb = b.players[p];
    if (pb.active && sig(pa.active) !== sig(pb.active)) marks[`${p}:active:0`] = "agent";
    pb.bench.forEach((m, i) => {
      if (sig(pa.bench[i]) !== sig(m)) marks[`${p}:bench:${i}`] = "agent";
    });
    if (pa.prizes !== pb.prizes) marks[`${p}:prizes:0`] = "agent";
    if (pa.discard.length !== pb.discard.length) marks[`${p}:discard:0`] = "agent";
  }
  if (b.stadium && JSON.stringify(a.stadium) !== JSON.stringify(b.stadium)) marks.stadium = "agent";
  return marks;
}

// Events that say what an action did; the heading already says what was played.
const WEIGHT = { Switch: 0, KnockOut: 0, Prizes: 1, Damage: 1, Counters: 1, Condition: 2, ItemLock: 2 };

// [heading, result] of one agent action; `before` = the view before it (names the Pokémon).
// A hidden card pick is headed by what it visibly did ("Agent discarded Dragapult ex").
function caption(entry, before) {
  const mon = (mine, slot) => {
    const pl = before?.players[mine ? entry.player : 1 - entry.player];
    const m = slot === "Active" ? pl?.active : pl?.bench[Number(slot.slice(5)) - 1];
    return m ? cardInfo(state.cards, m.cards[m.cards.length - 1]).name : null;
  };
  let events = entry.events;
  let head = heading(entry, mon);
  if (entry.name.startsWith("ChooseCard") && events[0]?.card != null) {
    head = eventText(events[0], state.cards, names(), true);
    events = events.slice(1);
  }
  const result = events
    .filter((e) => WEIGHT[e.kind] !== undefined)
    .sort((x, y) => WEIGHT[x.kind] - WEIGHT[y.kind])
    .slice(0, 2)
    .map((e) => eventText(e, state.cards, names(), true));
  return [head, result.join(" · ")];
}

function startRecap() {
  sel = null;
  if (els.menu.matches(":popover-open")) els.menu.hidePopover();
  if (calm.matches) {
    recapList = true; // reduced motion: no playback, the whole turn as a short list
    render();
    return;
  }
  recap = { i: 0, timer: null };
  showRecapStep();
}

function stopRecap() {
  if (!recap) return false;
  clearTimeout(recap.timer);
  recap = null;
  for (const [, li] of logItems) li.classList.remove("current");
  return true;
}

// Skip (or reach) the end of the playback: the real table comes back.
function skipRecap() {
  if (!stopRecap()) return;
  tickFrom = state.recap[state.recap.length - 1].view;
  render();
  focusFirst();
}

function showRecapStep() {
  const list = state.recap;
  const entry = list[recap.i];
  const before = recap.i ? list[recap.i - 1].view : state.recap_start;
  const { cards, human, log } = state;
  const hide = [0, 1].map((p) => p !== human);
  const at = log.length - list.length + recap.i; // the recap is the end of the log
  renderBoard(els.board, entry.view, cards, {
    labels: names(), hideHands: hide, hideSetup: hide, top: 1 - human, prev: before,
    marks: changes(before, entry.view), played: playedCards(log.slice(0, at + 1), entry.view.turn),
  });
  const main = els.board.querySelector("[data-band=main]");
  const side = els.board.querySelector("[data-band=side]");
  const [head, result] = caption(entry, before);
  const box = node("div", "acted recap");
  const id = shownCard(list, recap.i); // a choice shows the card it answers (Boss's Orders)
  if (id != null) box.append(cardEl(cardInfo(cards, id), "lifted sleeve-top"));
  const text = node("div", "acted-text");
  text.append(node("div", "prompt", head));
  if (result) text.append(node("div", "consequence", `→ ${result}`));
  box.append(text);
  main.replaceChildren(box);
  main.title = result ? `${head} → ${result}` : head;
  els.status.textContent = main.title;
  const skip = button("Skip", skipRecap, "quiet small");
  skip.title = "Skip to the end (click, Space or Enter)";
  side.replaceChildren(node("span", "sub", `Agent's turn · ${recap.i + 1} / ${list.length}`), skip);
  // Follow along in the log.
  for (const [, li] of logItems) li.classList.remove("current");
  const li = logItems.find(([row]) => row.steps.includes(at))?.[1];
  if (li) {
    li.classList.add("current");
    els.log.scrollTop = li.offsetTop - els.log.offsetTop - els.log.clientHeight / 2;
  }
  recap.timer = setTimeout(() => {
    recap.i += 1;
    if (recap.i < list.length) showRecapStep();
    else skipRecap();
  }, RECAP_MS);
}

// Reduced motion: the agent's turn as a numbered list above the band.
function recapPanel() {
  const panel = node("div", "recap-list");
  panel.setAttribute("role", "region");
  panel.setAttribute("aria-label", "The agent's turn");
  const head = node("div", "recap-list-head");
  head.append(node("b", "", "The agent's turn"), button("Close", () => {
    recapList = false;
    renderBand();
    focusFirst();
  }, "quiet small"));
  const ol = node("ol");
  state.recap.forEach((entry, i) => {
    const [h, result] = caption(entry, i ? state.recap[i - 1].view : state.recap_start);
    const li = node("li", "", h);
    if (result) li.append(node("span", "consequence", ` → ${result}`));
    ol.append(li);
  });
  panel.append(head, ol);
  return panel;
}

// ---------- page ----------

function render() {
  els.newGame.disabled = busy;
  if (!state) {
    els.note.replaceChildren(node("span", "", error || "Loading the table…"));
    if (error) els.note.append(button("Reload state", reload));
    return;
  }
  els.note.hidden = true;
  els.board.hidden = false;
  plan = buildPlan();
  const { view, cards, human } = state;
  const hide = [0, 1].map((p) => p !== human);
  const playsBasic = [...plan.hand.values()].some((options) => options.some((o) => o.verb === "bench"));
  const benchSlots = [5, 5];
  benchSlots[human] = Math.max(5, view.players[human].bench.length + (playsBasic ? 1 : 0));
  const { marks, choosing } = marksNow();
  renderBoard(els.board, view, cards, {
    labels: names(), hideHands: hide, hideSetup: hide, top: 1 - human, prev: tickFrom,
    interactive: true, marks, choosing, benchSlots, played: playedCards(state.log, view.turn),
  });
  tickFrom = null;
  renderBand();
}

els.board.addEventListener("click", (e) => {
  if (recap) return skipRecap(); // a click anywhere on the table skips the agent's turn
  if (!state || busy) return;
  const o = e.target.closest("[data-key]");
  if (o?.dataset.zone === "discard") return;
  if (!o && e.target.closest(".band, .popover")) return; // band buttons and the tray act on their own
  if (!o || o.getAttribute("aria-disabled") !== "false") {
    if (sel) cancel(); // a click on the mat or on something unlit drops the selection
    return;
  }
  choose(o);
});

document.addEventListener("keydown", (e) => {
  if (recap && [" ", "Enter", "Escape"].includes(e.key)) {
    e.preventDefault();
    return skipRecap();
  }
  if (e.key !== "Escape" || !sel || els.menu.matches(":popover-open")) return;
  const key = sel.key;
  cancel();
  els.board.querySelector(`[data-key="${key}"]`)?.focus();
});

els.newGame.addEventListener("click", newGame);
enableZoom();
reload();
