// Play page: talks to `python -m pkm_engine.play`, draws with board.js, keeps no game state of its own.
// You act on the objects: buildPlan() maps every legal action to the card or place it acts on.
// Click a lit card: one action happens at once (or lights its targets); several open a small menu.
// Only actions without a card (End turn, Yes/Done, ...) are band buttons, and "All actions" always
// lists every legal action by name.
// After your move the agent's turn plays back on the table (the server's `recap`), one action at a
// time; you can step through it (← / →) during the playback and afterwards. Until your next move
// the table marks what changed since your last one.
import { renderBoard, markBoard, placeNear, icon, cardInfo, cardEl, enableZoom } from "./board.js";
import { eventText, plural, possessive, logRows, shownCard, playedCards, actionGroups, describeAction, eventWhy } from "./text.js";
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
let recap = null; // {groups, i, timer} while the table shows the agent's turn (timer null: stepping by hand)
let recapList = false; // reduced motion: the agent's turn as a list above the band
const RECAP_MS = 1100; // per action of the playback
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
  if (!stale && path === "/api/act" && state.recap.length) return startRecap(true);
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
// "put on top of your deck" takes from the hand; "from the top of your deck" (Drakloak) does not.
const HAND_PICK = /^(SetupActive|SetupBench)$|from your hand|on top of your deck/;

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
  const inHand = new Set(me.hand);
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
      // By card id, not name: two prints of one card (Abra MEG, Abra TWM) are two choices.
      if (handPick && inHand.has(a.card)) p.handPicks.set(a.card, a);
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

// The view right after your last move, when the agent moved since: the table marks what changed.
const since = () => (state.recap.length && !stale ? state.recap_start : null);

function marksNow() {
  const marks = since() ? changes(since(), state.view) : {};
  const add = (k, flag) => { marks[k] = marks[k] ? `${marks[k]} ${flag}` : flag; };
  if (!plan || busy || stale || state.result) return { marks, choosing: false };
  const { view, human, cards } = state;
  if (sel) {
    add(sel.key, "selected");
    for (const k of sel.option?.targets?.keys() || []) add(k, "lit");
    return { marks, choosing: true };
  }
  view.players[human].hand.forEach((id, i) => {
    const name = cardInfo(cards, id).name;
    if (plan.hand.has(name) || plan.handPicks.has(id)) add(`${human}:hand:${i}`, "lit");
  });
  for (const k of plan.mons.keys()) add(k, "lit");
  for (const k of plan.picks.keys()) add(k, "lit");
  // Nothing to do there, but a click explains: the Stadium's rules, why your attacks can't be used.
  for (const k of ["stadium", `${human}:active:0`]) if (!plan.mons.has(k) && notesFor(k).length) add(k, "open");
  const choosing = view.pending != null && plan.picks.size + plan.handPicks.size + plan.tray.length > 0;
  return { marks, choosing };
}

// Lines that explain an object, shown in its menu: the Stadium's name and rules, and each attack
// of your Active that can't be used now with the engine's reason.
function notesFor(key) {
  const { view, human, cards } = state;
  if (key === "stadium" && view.stadium) {
    const info = cardInfo(cards, view.stadium.card);
    const owner = view.stadium.owner === human ? "your" : "the agent's";
    return [{ label: `${info.name}: ${owner} Stadium`, head: true }, ...(info.rules?.length ? info.rules : ["No rules text."]).map((label) => ({ label }))];
  }
  if (key === `${human}:active:0` && !view.pending) {
    return state.attack_notes.filter((n) => n.reason).map((n) => ({ label: `${n.name}: ${n.reason}` }));
  }
  return [];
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
  const handPick = name && plan.handPicks.get(Number(o.dataset.card));
  if (handPick) return act(handPick.index);
  const options = name ? plan.hand.get(name) : plan.mons.get(key);
  const notes = name ? [] : notesFor(key);
  if (!options) return notes.length ? openMenu(o, notes, key) : cancel();
  // One action: one click does it (a targeted one first lights its targets). Several, or an action
  // with something to explain (an attack you can't use, the Stadium's rules): a menu.
  if (options.length === 1 && !options[0].targets && !notes.length) return act(options[0].action.index);
  sel = { key, option: null };
  if (options.length === 1 && !notes.length) {
    sel.option = options[0];
    return refresh();
  }
  refresh();
  openMenu(o, [...options.map((opt) => ({
    label: opt.label,
    run: () => {
      if (!opt.targets) return act(opt.action.index);
      sel = { key, option: opt };
      refresh();
    },
  })), ...notes]);
}

// ---------- the small anchored menu (popover: escapes the table, closes on Escape / outside click) ----------

// items: {label, run, title} buttons, or {label, head} lines without `run` that only explain.
function openMenu(anchor, items, key = sel?.key ?? null) {
  els.menu.replaceChildren();
  for (const it of items) {
    if (!it.run) {
      const line = node("div", it.head ? "why head" : "why", it.label);
      line.setAttribute("role", "menuitem");
      line.setAttribute("aria-disabled", "true");
      els.menu.append(line);
      continue;
    }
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
  els.menu._key = key;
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
    if (m) seen.push(...m.cards, ...m.energy, ...[m.tool, m.tool2].filter((t) => t != null));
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
  const byCard = new Map(list.map((a) => [a.card, a])); // by id: two prints with one name are two choices
  const deck = state.view.players[state.human].deck_cards;
  const t = node("div", "tray");
  t.setAttribute("role", "group");
  t.setAttribute("aria-label", deck ? "Your deck" : "Cards to choose from");
  const row = node("div", "tray-row");
  if (deck) {
    for (const [id, n] of counted(deck)) {
      row.append(pick(cardInfo(state.cards, id), byCard.get(id), n));
      byCard.delete(id);
    }
  }
  for (const [id, a] of byCard) row.append(pick(cardInfo(state.cards, id), a, 1));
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
    e.stopPropagation(); // the table's own click handler would close it right away
    startRecap(false);
  }, "quiet small icon-only");
  b.append(icon("replay"));
  b.title = "Step through the agent's turn (←)";
  b.setAttribute("aria-label", "Step through the agent's turn");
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
    entry.events.forEach((e, k) => {
      if (e.kind === "KnockOut") {
        const why = eventWhy(entry, k, state.cards);
        out.push(`${why ? `${why}: ` : ""}${possessive(labels[e.player])} ${cardInfo(state.cards, e.card).name} was Knocked Out`);
      } else if (e.kind === "Prizes" && out.length) {
        out[out.length - 1] += ` — ${eventText(e, state.cards, labels, true)}`;
      }
    });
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
  const sig = (m) => (m ? JSON.stringify([m.cards, m.energy, m.tool, m.tool2, m.damage, m.hp, m.conditions]) : "");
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

// Short notes on what changed between two views, for the places changes() marks: damage taken
// ("−200"), "New", "Evolved", "Now Active", Energy and Tools, Prize cards taken, a new Stadium.
function changeNotes(a, b) {
  const notes = {};
  if (!a) return notes;
  for (const p of [0, 1]) {
    const old = [a.players[p].active, ...a.players[p].bench];
    const now = [b.players[p].active, ...b.players[p].bench];
    now.forEach((m, i) => {
      if (!m) return;
      // The same Pokémon: same place and first card, else the only one with that first card.
      const twins = old.filter((o) => o?.cards[0] === m.cards[0]);
      const was = old[i]?.cards[0] === m.cards[0] ? old[i] : twins.length === 1 ? twins[0] : null;
      if (!was && twins.length > 1) return; // can't tell which one it was
      const text = [];
      if (!was) text.push("New");
      else {
        if (i === 0 && was !== old[0]) text.push("Now Active");
        if (m.cards.length > was.cards.length) text.push("Evolved");
        const e = m.energy.length - was.energy.length;
        if (e) text.push(`${e > 0 ? "+" : "−"}${Math.abs(e)} Energy`);
        if ((m.tool != null && m.tool !== was.tool) || (m.tool2 != null && m.tool2 !== was.tool2)) text.push("New Tool");
      }
      const hit = m.damage - (was?.damage ?? 0);
      if (hit || text.length) notes[i ? `${p}:bench:${i - 1}` : `${p}:active:0`] = { hit, text };
    });
    const took = a.players[p].prizes - b.players[p].prizes;
    if (took > 0) notes[`${p}:prizes:0`] = { text: [`took ${took}`] };
  }
  if (b.stadium && b.stadium.card !== a.stadium?.card) notes.stadium = { text: ["New"] };
  return notes;
}

// The name of the Pokémon an Attach event went to: the place of `player` whose Energy (or Tool)
// holds one more of that card after the step than before. null when none does.
function attachTarget(before, after, player, card) {
  const n = (m) => (m ? m.energy.filter((c) => c === card).length + (m.tool === card) + (m.tool2 === card) : 0);
  const old = [before.players[player].active, ...before.players[player].bench];
  const now = [after.players[player].active, ...after.players[player].bench];
  const m = now.find((x, i) => x && n(x) > n(old[i]));
  return m ? cardInfo(state.cards, m.cards[m.cards.length - 1]).name : null;
}

// The view before recap entry k.
const viewBefore = (k) => (k ? state.recap[k - 1].view : state.recap_start);

// One action of the agent's turn in words (text.js describeAction).
function describe(group) {
  const steps = group.map((k) => state.recap[k]);
  const target = (s, e) => attachTarget(viewBefore(group[s]), state.recap[group[s]].view, e.player, e.card);
  return describeAction(steps, state.cards, names(), target);
}

// auto: play the turn back (one action every RECAP_MS); else step through it by hand from action `at`.
function startRecap(auto, at = 0) {
  sel = null;
  if (els.menu.matches(":popover-open")) els.menu.hidePopover();
  if (auto && calm.matches) {
    recapList = true; // reduced motion: no playback, the whole turn as a short list
    render();
    return;
  }
  const groups = actionGroups(state.recap);
  recap = { groups, i: Math.max(0, Math.min(at, groups.length - 1)), timer: null };
  showRecapStep(auto);
}

function stopRecap() {
  if (!recap) return false;
  clearTimeout(recap.timer);
  recap = null;
  for (const [, li] of logItems) li.classList.remove("current");
  return true;
}

// Leave the agent's turn: the real table comes back.
function skipRecap() {
  if (!stopRecap()) return;
  tickFrom = state.recap[state.recap.length - 1].view;
  render();
  focusFirst();
}

// Step by hand (the playback stops); past the last action the real table comes back.
function stepRecap(d) {
  clearTimeout(recap.timer);
  recap.timer = null;
  const i = recap.i + d;
  if (i >= recap.groups.length) return skipRecap();
  if (i < 0) return;
  const focused = document.activeElement?.dataset?.recap; // keep the focus on the same control
  recap.i = i;
  showRecapStep(false);
  if (focused) (els.board.querySelector(`[data-recap=${focused}]:not(:disabled)`) || els.board.querySelector("[data-recap=next]")).focus();
}

function showRecapStep(auto) {
  const { groups, i } = recap;
  const group = groups[i];
  const list = state.recap;
  const before = viewBefore(group[0]);
  const after = list[group[group.length - 1]].view;
  const { cards, human, log } = state;
  const hide = [0, 1].map((p) => p !== human);
  const at = log.length - list.length; // the recap is the end of the log
  els.newGame.disabled = busy;
  renderBoard(els.board, after, cards, {
    labels: names(), hideHands: hide, hideSetup: hide, top: 1 - human, prev: before,
    marks: changes(before, after), notes: changeNotes(before, after),
    played: playedCards(log.slice(0, at + group[group.length - 1] + 1), after.turn),
  });
  const main = els.board.querySelector("[data-band=main]");
  const side = els.board.querySelector("[data-band=side]");
  const { head, parts, kos } = describe(group);
  const box = node("div", `acted recap${kos.length ? " has-ko" : ""}`);
  const id = shownCard(list, group[0]); // a choice shows the card it answers (Boss's Orders)
  if (id != null) box.append(cardEl(cardInfo(cards, id), "lifted sleeve-top"));
  const text = node("div", "acted-text");
  text.append(node("div", "prompt", head));
  if (parts.length) text.append(node("div", "consequence", parts.join(" · ")));
  for (const ko of kos) text.append(node("div", "ko-line", ko));
  box.append(text);
  main.replaceChildren(box);
  main.title = [head, ...parts, ...kos].join("\n");
  els.status.textContent = `Agent's turn, ${i + 1} of ${groups.length}: ${[head, ...parts, ...kos].join(". ")}`;
  const arrow = (dir, name, label) => {
    const b = button("", () => stepRecap(dir), "quiet small icon-only");
    b.dataset.recap = name;
    b.append(icon(name));
    b.title = label;
    b.setAttribute("aria-label", label);
    return b;
  };
  const prev = arrow(-1, "prev", "Previous action (←)");
  prev.disabled = i === 0;
  const count = node("span", "sub", `${i + 1} / ${groups.length}`);
  count.title = "The agent's turn";
  const back = button("Back", skipRecap, "small");
  back.title = "Back to the game (Escape)";
  side.replaceChildren(prev, count, arrow(1, "next", "Next action (→)"), back);
  // Follow along in the log.
  for (const [, li] of logItems) li.classList.remove("current");
  const rows = logItems.filter(([row]) => group.some((k) => row.steps.includes(at + k)));
  for (const [, li] of rows) li.classList.add("current");
  if (rows.length) els.log.scrollTop = rows[0][1].offsetTop - els.log.offsetTop - els.log.clientHeight / 3;
  if (auto) {
    recap.timer = setTimeout(() => {
      if (recap.i + 1 >= groups.length) return skipRecap();
      recap.i += 1;
      showRecapStep(true);
    }, RECAP_MS);
  }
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
  for (const group of actionGroups(state.recap)) {
    const { head: h, parts, kos } = describe(group);
    const li = node("li", "", h);
    if (parts.length) li.append(node("span", "consequence", ` → ${parts.join(" · ")}`));
    for (const ko of kos) li.append(node("div", "ko-line", ko));
    ol.append(li);
  }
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
    notes: changeNotes(since(), view),
  });
  tickFrom = null;
  renderBand();
}

els.board.addEventListener("click", (e) => {
  if (recap) { // a click anywhere on the table but the recap's buttons goes back to the game
    if (!e.target.closest("[data-band=side] button")) skipRecap();
    return;
  }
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
  if (e.ctrlKey || e.metaKey || e.altKey) return;
  if (recap) {
    // ← / → step through the agent's turn; Escape, Enter or Space go back to the game (Enter and
    // Space on a focused button press that button).
    if ((e.key === "Enter" || e.key === " ") && e.target.closest?.("button")) return;
    const d = { ArrowLeft: -1, ArrowRight: 1 }[e.key];
    if (!d && !["Escape", "Enter", " "].includes(e.key)) return;
    e.preventDefault();
    return d ? stepRecap(d) : skipRecap();
  }
  // ← on the table opens the agent's last turn at its last action.
  if (e.key === "ArrowLeft" && state?.recap.length && !busy && !sel && !els.menu.matches(":popover-open")) {
    e.preventDefault();
    return startRecap(false, Infinity);
  }
  if (e.key !== "Escape" || !sel || els.menu.matches(":popover-open")) return;
  const key = sel.key;
  cancel();
  els.board.querySelector(`[data-key="${key}"]`)?.focus();
});

els.newGame.addEventListener("click", newGame);
enableZoom();
reload();
