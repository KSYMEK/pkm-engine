// Table renderer shared by the play page and the replay viewer. It knows nothing about servers or
// replay files: give it one game state ("step") and the card table, and it draws the card table.
//
// renderBoard(root, step, cards, opts) rebuilds everything inside `root`.
//   step  : { players: [{deck, prizes, prizes_up, hand, hand_count, discard, active, bench}, ...], stadium }
//   cards : { "<id>": {name, supertype, subtypes, hp, types, image} }
//   opts  : {
//     labels:      ["You", "Agent"]  side names
//     top:         1                 player drawn across the table (the other one sits at the bottom)
//     hideHands:   [false, true]     hand drawn as card backs (only hand_count is known)
//     hideSetup:   [false, true]     a missing Active is drawn face down (turn-0 placement)
//     prev:        step              the step before: numbers that changed since then tick once
//     interactive: true              table objects are <button>s (the page handles clicks)
//     marks:       {key: "lit" | "selected" | "agent" | "open" (several: "lit agent")}, choosing: bool   see markBoard
//     notes:       {key: {hit, text: [...]}}  what just changed there: damage taken (hit, < 0 = healed)
//                                     and short words ("Evolved"), on Pokémon, Prizes and the Stadium
//     benchSlots:  [5, 5]            at least this many Bench places per player
//     played:      {now, cards: [{card, player}]}  cards played this (or last) turn, shown in
//                                     the band next to the Stadium (text.js playedCards)
//   }
// Every object on the table has data-key="<player>:<zone>:<index>" (zones: hand, active, bench,
// prizes, deck, discard; indexes are 0-based) plus data-player / data-zone / data-index / data-card. The Stadium
// has data-key="stadium". The middle band has two empty regions that the page fills:
// [data-band=main] (prompt) and [data-band=side] (buttons).
// The only memory is which discard piles are open; it lives on `root`, not in a global.
// enableZoom() (call once per page) lets every face-up card be read large.

const ENERGY_COLORS = {
  Grass: "#6aa357", Fire: "#d0623f", Water: "#4f8fd0", Lightning: "#cdbb4a", Psychic: "#9b6bbf",
  Fighting: "#b5753f", Darkness: "#4b5069", Metal: "#8d969e", Colorless: "#d8dbde", Dragon: "#9d8b3c",
  Fairy: "#d07fb0",
};

// Small line icons (16x16, one stroke weight), used by both pages.
const ICONS = {
  lock: '<rect x="3.5" y="7" width="9" height="6.5" rx="1.5"/><path d="M5.5 7V5.5a2.5 2.5 0 0 1 5 0V7"/>',
  first: '<path d="M4 3.5v9M12 3.5 6.5 8l5.5 4.5z"/>',
  prev: '<path d="M11 3.5 5.5 8l5.5 4.5z"/>',
  play: '<path d="M5.5 3.5v9l7-4.5z"/>',
  pause: '<path d="M5.5 3.5v9M10.5 3.5v9"/>',
  next: '<path d="M5 3.5 10.5 8 5 12.5z"/>',
  last: '<path d="M12 3.5v9M4 3.5 9.5 8 4 12.5z"/>',
  open: '<path d="M2.5 4.5h4l1.5 1.5h5.5v6.5h-11z"/>',
  list: '<path d="M5.5 4.5h8M5.5 8h8M5.5 11.5h8M2.5 4.5h.5M2.5 8h.5M2.5 11.5h.5"/>',
  close: '<path d="M4 4l8 8M12 4l-8 8"/>',
  replay: '<path d="M3.5 8a4.5 4.5 0 1 0 1.3-3.2"/><path d="M4.5 2.5v2.5H7"/>',
};

export function icon(name) {
  const s = document.createElementNS("http://www.w3.org/2000/svg", "svg");
  s.setAttribute("viewBox", "0 0 16 16");
  s.setAttribute("class", "icon");
  s.setAttribute("aria-hidden", "true");
  s.innerHTML = ICONS[name];
  return s;
}

function el(tag, cls, text) {
  const e = document.createElement(tag);
  if (cls) e.className = cls;
  if (text !== undefined) e.textContent = text;
  return e;
}

export function cardInfo(cards, id) {
  return cards[String(id)] || { name: `Card #${id}`, supertype: "?", subtypes: [], hp: 0, types: [], image: "" };
}

const possessive = (name) => (name === "You" ? "Your" : `${name}'s`);

// Energy type of a card: Basic Energy names it ("Basic Fire Energy"), a Special Energy may name it
// ("Telepathic Psychic Energy"). null = no type known.
function energyType(info) {
  return info.name.split(" ").find((w) => ENERGY_COLORS[w]) || null;
}

// ---------- cards ----------

// Offline / broken-image fallback: name, HP and type instead of the picture.
function tile(info) {
  const t = el("div", "tile");
  t.append(el("b", "", info.name));
  if (info.hp) t.append(el("span", "", `HP ${info.hp}`));
  t.append(el("span", "", info.types?.length ? info.types.join("/") : info.supertype));
  return t;
}

// A face-up card in its sleeve. The sleeve colour comes from the side it sits on (CSS --sleeve).
// data-zoom lets enableZoom() show it large.
export function cardEl(info, extra) {
  const c = el("div", `card ${extra || ""}`);
  c.dataset.zoom = info.image || "";
  c.dataset.name = info.name;
  const f = el("div", "face");
  if (info.image) {
    const img = el("img");
    img.alt = "";
    img.draggable = false;
    img.addEventListener("error", () => img.replaceWith(tile(info)));
    img.src = info.image;
    f.append(img);
  } else {
    f.append(tile(info));
  }
  c.append(f);
  return c;
}

const backEl = (extra) => el("div", `card back ${extra || ""}`);

// One table object: a <button> on the play page, a picture elsewhere.
function obj(opts, cls, player, zone, index, label) {
  const o = el(opts.interactive ? "button" : "div", `obj ${cls}`);
  if (opts.interactive) o.type = "button";
  else o.setAttribute("role", "img");
  o.dataset.key = `${player}:${zone}:${index}`;
  o.dataset.player = player;
  o.dataset.zone = zone;
  o.dataset.index = index;
  o.setAttribute("aria-label", label);
  o.title = label;
  return o;
}

// A number that ticks once when it changed since the previous step.
function num(value, before) {
  const n = el("span", "num", String(value));
  if (before !== undefined && before !== value) n.classList.add("tick");
  return n;
}

// What just changed on an object: damage taken ("−200"), then short words ("Evolved", "+1 Energy").
function noteEl(note, extra = "") {
  const n = el("span", `notes ${extra}`);
  if (note.hit) n.append(el("span", "hit", note.hit > 0 ? `−${note.hit}` : `+${-note.hit}`));
  for (const t of note.text || []) n.append(el("span", "change", t));
  return n;
}

const noteLabel = (note) => [note.hit > 0 ? `took ${note.hit} damage` : note.hit < 0 ? `healed ${-note.hit}` : null, ...(note.text || [])]
  .filter(Boolean).join(", ");

// ---------- Pokémon in play ----------

function monLabel(p, cards, where) {
  const top = cardInfo(cards, p.cards[p.cards.length - 1]);
  const left = Math.max(0, p.hp - p.damage);
  const parts = [`${where}: ${top.name}`, `${left} of ${p.hp} HP`];
  if (p.cards.length > 1) parts.push(`evolved (${p.cards.length} cards)`);
  if (p.energy.length) parts.push(`Energy: ${p.energy.map((id) => cardInfo(cards, id).name).join(", ")}`);
  if (p.tool != null) parts.push(`Tool: ${cardInfo(cards, p.tool).name}`);
  if (p.tool2 != null) parts.push(`second Tool: ${cardInfo(cards, p.tool2).name}`);
  for (const c of p.conditions || []) parts.push(c);
  if (p.ability_used) parts.push("Ability used this turn");
  return parts.join(" · ");
}

// Attached Energy: small Energy cards fanned over the bottom-left corner, each framed in its type
// colour (a Special Energy shows its own art), with the count when there are several.
const FAN = 4;
function energyFan(p, cards) {
  const fan = el("span", "energy");
  for (const id of p.energy.slice(0, FAN)) {
    const info = cardInfo(cards, id);
    const type = energyType(info);
    const c = cardEl(info, (info.subtypes || []).includes("Basic") ? "mini" : "mini special");
    if (type) c.style.setProperty("--c", ENERGY_COLORS[type]);
    fan.append(c);
  }
  if (p.energy.length > 1) fan.append(el("span", "count", `${p.energy.length}`));
  return fan;
}

// p: MonView; before: the same place in the previous step (ticks only for the same card).
function pokemon(p, cards, player, zone, index, where, opts, before) {
  const topId = p.cards[p.cards.length - 1];
  const same = before && before.cards[before.cards.length - 1] === topId;
  const note = opts.notes?.[`${player}:${zone}:${index}`];
  const label = monLabel(p, cards, where) + (note ? ` · just now: ${noteLabel(note)}` : "");
  const o = obj(opts, `mon ${zone}`, player, zone, index, label);
  o.dataset.card = topId;

  const holder = el("div", "holder");
  for (let k = Math.min(p.cards.length - 1, 2); k > 0; k--) {
    const u = el("i", "under");
    u.style.setProperty("--k", k);
    holder.append(u);
  }
  const card = cardEl(cardInfo(cards, topId));
  if (p.damage > 0) {
    const dmg = num(p.damage, same ? before.damage : undefined);
    dmg.classList.add("dmg");
    card.append(dmg);
  }
  if (p.energy.length) card.append(energyFan(p, cards));
  if (p.tool != null) card.append(cardEl(cardInfo(cards, p.tool), "mini tool"));
  if (p.tool2 != null) card.append(cardEl(cardInfo(cards, p.tool2), "mini tool tool2"));
  if (note) card.append(noteEl(note));
  holder.append(card);
  o.append(holder);

  const meta = el("div", "meta");
  const left = Math.max(0, p.hp - p.damage);
  const hp = el("span", "hp");
  hp.append(num(left, same ? Math.max(0, before.hp - before.damage) : undefined), el("span", "max", `/${p.hp}`));
  const bar = el("i", "bar");
  bar.style.setProperty("--f", p.hp ? left / p.hp : 0);
  hp.append(bar);
  meta.append(hp);
  const stage = (cardInfo(cards, topId).subtypes || []).find((t) => t.startsWith("Stage"));
  if (p.cards.length > 1 && stage) meta.append(el("span", "tag stage", stage));
  for (const c of p.conditions || []) meta.append(el("span", "tag cond", c));
  if (p.ability_used) meta.append(el("span", "tag", "Ability used"));
  o.append(meta);
  return o;
}

function emptyPlace(opts, player, zone, index, text, label) {
  const o = obj(opts, `mon ${zone} empty`, player, zone, index, label);
  const holder = el("div", "holder");
  holder.append(el("div", "card empty", text));
  o.append(holder);
  return o;
}

// ---------- piles ----------

// A pile: card edges under the top card, deeper as the pile grows (one edge per 10 cards, up to 4).
function stack(count, info) {
  const s = el("div", "stack");
  for (let k = Math.min(Math.ceil(count / 10), 4); k > 0; k--) {
    const u = el("i", "under");
    u.style.setProperty("--k", k);
    s.append(u);
  }
  s.append(info ? cardEl(info) : backEl());
  return s;
}

function caption(count, before, text) {
  const c = el("span", "caption");
  c.append(num(count, before), el("span", "", ` ${text}`));
  return c;
}

// Prizes: six places in a 2×3 grid, face down while the Prize card is still there; the face-up
// Prize cards (`up`, public) last, face up.
function prizes(player, count, up, cards, before, owner, note) {
  const p = el("div", "obj prizes");
  p.dataset.key = `${player}:prizes:0`;
  p.setAttribute("role", "img");
  const shown = up.length ? `, face up: ${up.map((id) => cardInfo(cards, id).name).join(", ")}` : "";
  p.setAttribute("aria-label", `${possessive(owner)} Prizes: ${count} left${shown}${note ? ` (${noteLabel(note)})` : ""}`);
  const grid = el("div", "prize-grid");
  const down = count - up.length;
  for (let i = 0; i < Math.max(6, count); i++) {
    grid.append(i < down ? backEl() : i < count ? cardEl(cardInfo(cards, up[i - down])) : el("div", "card empty"));
  }
  const cap = caption(count, before, "Prizes");
  if (note) cap.append(noteEl(note, "inline"));
  p.append(grid, cap);
  return p;
}

function pile(player, name, count, before, owner) {
  const p = el("div", `obj pile ${name.toLowerCase()}`);
  p.dataset.key = `${player}:${name.toLowerCase()}:0`;
  p.setAttribute("role", "img");
  p.setAttribute("aria-label", `${possessive(owner)} ${name}: ${count}`);
  p.append(count ? stack(count) : el("div", "card empty", name), caption(count, before, name));
  return p;
}

// Discard: top card face up; a button that opens the whole pile in a popover (returns both).
function discardPile(root, player, pl, before, cards, owner) {
  const n = pl.discard.length;
  const b = el("button", "obj pile discard");
  b.type = "button";
  b.dataset.key = `${player}:discard:0`;
  b.dataset.zone = "discard";
  b.dataset.player = player;
  b.setAttribute("aria-label", `${possessive(owner)} discard pile: ${n} cards. Show all`);
  b.title = `${possessive(owner)} discard pile`;
  const top = n ? cardInfo(cards, pl.discard[n - 1]) : null;
  b.append(n ? stack(n, top) : el("div", "card empty", "Discard"), caption(n, before?.discard.length, "Discard"));

  const pop = el("div", "popover discard-pop");
  pop.popover = "auto";
  pop.id = `discard-${player}`;
  pop.append(el("h2", "", `${possessive(owner)} discard pile (${n})`));
  const grid = el("div", "grid");
  if (!n) grid.append(el("p", "empty-note", "No cards yet."));
  for (const id of pl.discard) {
    const info = cardInfo(cards, id);
    const c = cardEl(info);
    c.title = info.name;
    grid.append(c);
  }
  pop.append(grid);
  pop._anchor = b;
  b.popoverTargetElement = pop; // the browser toggles it (and handles light dismiss)
  const open = (root._openDiscard ||= new Set());
  pop.addEventListener("beforetoggle", (e) => {
    if (e.newState === "closed") pop.classList.remove("placed");
  });
  pop.addEventListener("toggle", (e) => {
    if (!pop.isConnected) return; // removed by a re-render: stays in `open` and comes back
    if (e.newState === "open") {
      open.add(player);
      placeNear(pop, b);
    } else {
      open.delete(player);
    }
  });
  return [b, pop]; // the popover sits in the top layer when open, so the table never clips it
}

// Move an open popover (position: fixed) next to `anchor`: above it if there is room, else below.
// Popovers stay invisible until placed (CSS: :popover-open:not(.placed)).
export function placeNear(pop, anchor) {
  const a = anchor.getBoundingClientRect();
  const w = pop.offsetWidth;
  const h = pop.offsetHeight;
  const gap = 10;
  let top = a.top - h - gap;
  if (top < 8) top = Math.min(a.bottom + gap, innerHeight - h - 8);
  const left = Math.min(Math.max(8, a.left + a.width / 2 - w / 2), innerWidth - w - 8);
  pop.style.top = `${Math.max(8, top)}px`;
  pop.style.left = `${left}px`;
  pop.classList.add("placed");
}

// ---------- hands ----------

// Fan: cards turn a little away from the middle and dip at the ends.
function fan(card, i, n, dir) {
  const d = i - (n - 1) / 2;
  const turn = Math.max(-9, Math.min(9, d * (n > 8 ? 1 : 1.6)));
  card.style.setProperty("--r", `${(turn * dir).toFixed(2)}deg`);
  card.style.setProperty("--y", `${(Math.min(16, d * d * 0.7) * dir).toFixed(1)}px`);
}

function handRow(pl, before, p, cards, owner, pos, hidden, opts) {
  const count = pl.hand_count ?? pl.hand.length;
  const row = el("div", `hand hand-${pos}${hidden ? " hidden" : ""}`);
  const cardsRow = el("div", "fan");
  const dir = pos === "top" ? -1 : 1;
  for (let i = 0; i < count; i++) {
    let c;
    if (hidden) {
      c = el("div", "obj hand-card");
      c.append(backEl());
    } else {
      const info = cardInfo(cards, pl.hand[i]);
      c = obj(opts, "hand-card", p, "hand", i, `${possessive(owner)} hand: ${info.name}`);
      c.dataset.card = pl.hand[i];
      c.append(cardEl(info));
    }
    fan(c, i, count, dir);
    cardsRow.append(c);
  }
  const label = el("span", "hand-count");
  label.append(num(count, before ? (before.hand_count ?? before.hand.length) : undefined), el("span", "", " in hand"));
  row.setAttribute("aria-label", `${possessive(owner)} hand: ${count} cards`);
  row.append(cardsRow, label);
  return row;
}

// ---------- one side of the table ----------

function side(root, p, pos, step, cards, opts) {
  const pl = step.players[p];
  const before = opts.prev?.players?.[p];
  const owner = opts.labels?.[p] || `Player ${p + 1}`;
  const s = el("section", `side side-${pos}`);
  s.setAttribute("aria-label", owner);

  const hand = handRow(pl, before, p, cards, owner, pos, opts.hideHands?.[p], opts);

  const bench = el("div", "bench-row");
  const places = Math.max(opts.benchSlots?.[p] ?? 5, pl.bench.length);
  for (let i = 0; i < places; i++) {
    const where = `${possessive(owner)} Bench ${i + 1}`;
    const b = pl.bench[i];
    bench.append(b ? pokemon(b, cards, p, "bench", i, where, opts, before?.bench[i])
      : emptyPlace(opts, p, "bench", i, "Bench", `${where}: empty`));
  }

  const row = el("div", "active-row");
  const left = el("div", "piles left");
  const name = el("span", "side-name", owner);
  left.append(name, prizes(p, pl.prizes, pl.prizes_up || [], cards, before?.prizes, owner, opts.notes?.[`${p}:prizes:0`]));
  const centre = el("div", "active-place");
  const where = `${possessive(owner)} Active`;
  if (pl.active) {
    centre.append(pokemon(pl.active, cards, p, "active", 0, where, opts, before?.active));
  } else if (opts.hideSetup?.[p]) {
    const o = obj(opts, "mon active", p, "active", 0, `${where}: face down`);
    const holder = el("div", "holder");
    holder.append(backEl());
    o.append(holder);
    centre.append(o);
  } else {
    centre.append(emptyPlace(opts, p, "active", 0, "Active", `${where}: empty`));
  }
  const right = el("div", "piles right");
  right.append(pile(p, "Deck", pl.deck, before?.deck, owner), ...discardPile(root, p, pl, before, cards, owner));
  row.append(left, centre, right);

  if (pos === "top") s.append(hand, bench, row);
  else s.append(row, bench, hand);
  return s;
}

function band(step, cards, opts) {
  const b = el("div", "band");
  const st = el("div", "stadium-place");
  if (step.stadium) {
    const info = cardInfo(cards, step.stadium.card);
    const owner = opts.labels?.[step.stadium.owner] || `Player ${step.stadium.owner + 1}`;
    const pos = step.stadium.owner === (opts.top ?? 1) ? "top" : "bottom";
    const o = el(opts.interactive ? "button" : "div", `obj stadium sleeve-${pos}`);
    if (opts.interactive) o.type = "button";
    else o.setAttribute("role", "img");
    o.dataset.key = "stadium";
    o.dataset.zone = "stadium";
    o.dataset.card = step.stadium.card;
    const note = opts.notes?.stadium;
    o.setAttribute("aria-label", `Stadium: ${info.name} (${owner})${note ? `, just now: ${noteLabel(note)}` : ""}`);
    o.title = `Stadium: ${info.name} (${owner})`;
    const c = cardEl(info);
    if (note) c.append(noteEl(note));
    o.append(c);
    st.append(o);
  } else {
    st.append(el("div", "card empty", "Stadium"));
  }
  // What was played this turn stays on the table (each card in its player's sleeve).
  if (opts.played) {
    const row = el("div", "played-row");
    row.setAttribute("aria-label", `Played ${opts.played.now ? "this" : "last"} turn`);
    row.append(el("span", "played-label", opts.played.now ? "This turn" : "Last turn"));
    const cardsRow = el("div", "played-cards");
    for (const { card, player } of opts.played.cards) {
      const c = cardEl(cardInfo(cards, card), player === (opts.top ?? 1) ? "sleeve-top" : "sleeve-bottom");
      c.title = cardInfo(cards, card).name;
      cardsRow.append(c);
    }
    row.append(cardsRow);
    st.append(row);
  }
  const main = el("div", "band-main");
  main.dataset.band = "main";
  const sideEl = el("div", "band-side");
  sideEl.dataset.band = "side";
  b.append(st, main, sideEl);
  return b;
}

// ---------- entry points ----------

export function renderBoard(root, step, cards, opts = {}) {
  const top = opts.top ?? 1;
  root.classList.add("table");
  root.replaceChildren(side(root, top, "top", step, cards, opts), band(step, cards, opts),
    side(root, 1 - top, "bottom", step, cards, opts));
  markBoard(root, opts.marks, opts.choosing);
  for (const p of root._openDiscard || []) { // keep an open discard pile open across steps
    const pop = root.querySelector(`#discard-${p}`);
    if (pop) {
      pop.showPopover();
      placeNear(pop, pop._anchor);
    }
  }
}

// Light objects without rebuilding the table (so the lift and the rings can animate).
// marks: {key: flags}, flags space-separated: "lit" (you can act on it), "selected", "agent" (the
// agent just changed this), "open" (it opens information, not lit). choosing = dim everything that
// is not lit or selected. Buttons that are not lit, selected or open do nothing: they get
// aria-disabled and leave the tab order.
export function markBoard(root, marks = {}, choosing = false) {
  root.classList.toggle("choosing", Boolean(choosing));
  for (const e of root.querySelectorAll("[data-key]")) {
    const m = (marks?.[e.dataset.key] || "").split(" ");
    e.classList.toggle("lit", m.includes("lit"));
    e.classList.toggle("selected", m.includes("selected"));
    e.classList.toggle("agent", m.includes("agent"));
    if (e.tagName === "BUTTON" && e.dataset.zone !== "discard") { // the discard pile always opens
      const on = m.includes("lit") || m.includes("selected") || m.includes("open");
      e.setAttribute("aria-disabled", String(!on));
      e.tabIndex = on ? 0 : -1;
    }
  }
}

// ---------- card zoom (both pages) ----------
// Every face-up card can be read large: hover it for 300 ms, right-click (or long-press) it, or
// press Z on a focused card. Escape, moving away or scrolling closes the preview. The preview
// ignores the pointer, so it never gets in the way of clicking a card.

let zoom = null; // the preview element (a manual popover: top layer, above menus)
let zoomCard = null; // the card it shows
let showTimer = 0;
let hideTimer = 0;
let armed = null; // the card the hover timer waits on

// A larger scan when the image host has one (pokemontcg.io "_hires", scrydex "/large").
const hires = (src) => src.replace(/(images\.pokemontcg\.io\/.+)\.png$/, "$1_hires.png").replace(/\/small$/, "/large");

function showZoom(card) {
  clearTimeout(showTimer);
  clearTimeout(hideTimer);
  if (!card.isConnected) return hideZoom(); // the table was redrawn meanwhile
  if (!zoom) {
    zoom = el("div", "zoom");
    zoom.popover = "manual";
    zoom.setAttribute("aria-hidden", "true"); // the card's own label already names it
    document.body.append(zoom);
  }
  const src = card.dataset.zoom;
  if (src) {
    const img = el("img");
    img.alt = "";
    img.addEventListener("error", () => { if (img.src !== src) img.src = src; }, { once: true });
    img.src = hires(src);
    zoom.replaceChildren(img);
  } else {
    zoom.replaceChildren(el("div", "zoom-name", card.dataset.name));
  }
  if (!zoom.matches(":popover-open")) zoom.showPopover();
  // Beside the card (right if it fits, else left), centred on it vertically.
  const r = card.getBoundingClientRect();
  const w = zoom.offsetWidth;
  const h = zoom.offsetHeight;
  let left = r.right + 16;
  if (left + w > innerWidth - 8) left = r.left - 16 - w;
  zoom.style.left = `${Math.max(8, left)}px`;
  zoom.style.top = `${Math.min(Math.max(8, r.top + r.height / 2 - h / 2), innerHeight - h - 8)}px`;
  zoomCard = card;
}

function hideZoom() {
  clearTimeout(showTimer);
  if (zoom?.matches(":popover-open")) zoom.hidePopover();
  zoomCard = null;
}

const zoomable = (e) => e.target.closest?.(".card[data-zoom]") || null;

export function enableZoom() {
  // pointermove, not pointerover: a table redrawn under a resting pointer must not open zooms.
  document.addEventListener("pointermove", (e) => {
    const card = e.pointerType === "mouse" ? zoomable(e) : null;
    if (!card || card === armed || card === zoomCard) return;
    armed = card;
    clearTimeout(hideTimer);
    clearTimeout(showTimer);
    if (zoomCard) showZoom(card); // already reading cards: switch at once
    else showTimer = setTimeout(() => card.matches(":hover") && showZoom(card), 300);
  }, { passive: true });
  document.addEventListener("pointerout", (e) => {
    const card = zoomable(e);
    if (!card || card.contains(e.relatedTarget)) return;
    armed = null;
    clearTimeout(showTimer);
    hideTimer = setTimeout(hideZoom, 80);
  });
  document.addEventListener("contextmenu", (e) => {
    const card = zoomable(e);
    if (!card) return;
    e.preventDefault();
    if (card === zoomCard) hideZoom();
    else showZoom(card);
  });
  document.addEventListener("keydown", (e) => {
    if (e.key === "Escape" && zoomCard) return hideZoom();
    if ((e.key === "z" || e.key === "Z") && !e.ctrlKey && !e.metaKey && !e.altKey) {
      const a = document.activeElement;
      const card = a?.closest?.(".card[data-zoom]") || a?.querySelector?.(".card[data-zoom]");
      if (!card) return;
      if (card === zoomCard) hideZoom();
      else showZoom(card);
    }
  });
  addEventListener("scroll", hideZoom, true);
}
