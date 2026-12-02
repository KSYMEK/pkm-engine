// Replay loading, playback controls and the step log. Drawing the table is board.js's job.
import { renderBoard, icon, enableZoom, cardEl, cardInfo } from "./board.js";
import { playerName as textName, logRows, shownCard, playedCards, boardOf } from "./text.js";
import { renderLog } from "./log.js";

const $ = (id) => document.getElementById(id);
const els = {
  file: $("file"), fileBtn: $("file-btn"), persp: $("perspective"), hide: $("hide-hand"), meta: $("meta"),
  msg: $("message"), drop: $("drop"), board: $("board"), log: $("log"), controls: $("controls"), status: $("status"),
  first: $("first"), prev: $("prev"), play: $("play"), next: $("next"), last: $("last"), speed: $("speed"),
  slider: $("slider"), stepno: $("stepno"),
};

let replay = null; // the loaded file
let cur = 0; // current step index
let timer = null; // playback timeout id

function node(tag, cls, text) {
  const e = document.createElement(tag);
  if (cls) e.className = cls;
  if (text !== undefined) e.textContent = text;
  return e;
}

// ---------- loading ----------

function showError(text) {
  els.msg.textContent = text;
  els.msg.hidden = false;
}

function validate(data) {
  if (!data || data.format !== "pkm-engine-replay") throw new Error('This is not a pkm-engine replay (missing "format": "pkm-engine-replay").');
  if (data.version !== 1) throw new Error(`Unsupported replay version ${data.version} (this viewer reads version 1).`);
  if (!Array.isArray(data.steps) || data.steps.length === 0) throw new Error("The replay has no steps.");
  if (!data.cards || typeof data.cards !== "object") throw new Error('The replay has no "cards" table.');
  return data;
}

function load(data, name, startStep = 0) {
  try {
    replay = validate(data);
  } catch (e) {
    showError(`Could not open ${name}: ${e.message}`);
    return;
  }
  els.msg.hidden = true;
  els.drop.hidden = true;
  els.board.hidden = false;
  els.controls.hidden = false;
  const r = replay.result || {};
  const outcome = r.tie ? "tie" : r.winner != null ? `${playerName(r.winner)} wins` : "no result";
  els.meta.textContent = `${name} · seed ${replay.seed} · ${r.turns ?? "?"} turns · ${outcome}${r.truncated ? " (truncated)" : ""}`;
  [...els.persp.options].forEach((o, i) => { o.textContent = playerName(i); });
  els.slider.max = replay.steps.length - 1;
  stop();
  try {
    buildLog();
    go(startStep);
  } catch (e) {
    replay = null;
    els.board.hidden = els.controls.hidden = true;
    showError(`Could not display ${name}: the file is malformed (${e.message}).`);
  }
}

function loadText(text, name, startStep = 0) {
  let data;
  try {
    data = JSON.parse(text);
  } catch (e) {
    showError(`Could not open ${name}: this is not valid JSON (${e.message}).`);
    return;
  }
  load(data, name, startStep);
}

async function loadUrl(url) {
  try {
    const res = await fetch(url);
    if (!res.ok) throw new Error(`HTTP ${res.status}`);
    loadText(await res.text(), url, Number(new URLSearchParams(location.search).get("step")) || 0);
  } catch (e) {
    showError(`Could not fetch "${url}": ${e.message}. (?file= only works when the page is served over http.)`);
  }
}

els.file.addEventListener("change", async () => {
  const f = els.file.files[0];
  if (f) loadText(await f.text(), f.name);
});
els.fileBtn.addEventListener("keydown", (e) => {
  if (e.key === "Enter" || e.key === " ") { e.preventDefault(); els.file.click(); }
});
window.addEventListener("dragover", (e) => e.preventDefault());
window.addEventListener("drop", async (e) => {
  e.preventDefault();
  const f = e.dataTransfer?.files?.[0];
  if (f) loadText(await f.text(), f.name);
});

// ---------- steps as log entries (the same rows and sentences as the play page) ----------

const playerName = (i) => textName(i, replay?.labels);

let entries = []; // one log entry per step: {turn, player, name, events}
let rowEls = []; // log row element of each step

// Private events are hidden when the opponent's hand is hidden and we are not looking as that player;
// so is which card the hidden side picked.
function buildEntries() {
  const persp = Number(els.persp.value);
  const hide = els.hide.checked;
  entries = replay.steps.map((step, i) => {
    if (step.action == null) return { turn: 0, player: null, name: "Start of the game", events: step.events };
    const secret = hide && step.actor !== persp && step.action.startsWith("ChooseCard(");
    const turn = i ? replay.steps[i - 1].turn : 0; // the turn the action was taken in
    return {
      turn,
      player: step.actor,
      name: secret ? "ChooseCard" : step.action,
      events: step.events.filter((e) => !(hide && e.private_to != null && e.private_to !== persp)),
      before: boardOf(replay.steps[i - 1]),
      ended: step.turn > turn,
    };
  });
}

function buildLog() {
  buildEntries();
  const persp = Number(els.persp.value);
  const rows = logRows(entries, replay.cards, replay.labels, false);
  const items = renderLog(els.log, rows, replay.cards, replay.labels, false, {
    side: (p) => (p === persp ? "you" : "agent"),
    lock: (e) => (e.private_to != null ? `Only visible to ${playerName(e.private_to)}` : null),
    fresh: () => true,
    num: (row) => (row.steps.length > 1 ? `${row.steps[0]}–${row.steps[row.steps.length - 1]}` : `${row.steps[0]}`),
    title: (row) => row.steps.map((i) => `${i}. ${entries[i].name}`).join("\n"),
    onPick: (row) => { stop(); go(row.steps[row.steps.length - 1]); },
  });
  rowEls = [];
  rows.forEach((row, k) => { if (!row.auto) for (const i of row.steps) rowEls[i] = items[k]; }); // a turn's first draw rides on the step before
}

// ---------- showing a step ----------

function go(i) {
  const old = rowEls[cur];
  cur = Math.max(0, Math.min(replay.steps.length - 1, Math.trunc(i) || 0));
  const step = replay.steps[cur];
  const before = replay.steps[cur - 1];
  const persp = Number(els.persp.value);
  const hideHands = [0, 1].map((p) => els.hide.checked && p !== persp);
  const labels = [0, 1].map(playerName);
  renderBoard(els.board, step, replay.cards, {
    labels, hideHands, top: 1 - persp, prev: before, played: playedCards(entries.slice(0, cur + 1), step.turn),
  });

  // The middle band: the card this step played, lifted out of the band, its sentence, and the
  // engine's own action text (muted) for checking the model.
  const entry = entries[cur];
  const mon = (mine, slot) => { // Pokémon names from the state before the action
    const pl = before?.players[mine ? entry.player : 1 - entry.player];
    const m = slot === "Active" ? pl?.active : pl?.bench[Number(slot.slice(5)) - 1];
    return m ? cardInfo(replay.cards, m.cards[m.cards.length - 1]).name : null;
  };
  const [row] = logRows([entry], replay.cards, replay.labels, false, mon);
  const box = document.createElement("div");
  box.className = "acted";
  const id = shownCard(entries, cur);
  if (id != null) box.append(cardEl(cardInfo(replay.cards, id), `lifted ${entry.player === persp ? "sleeve-bottom" : "sleeve-top"}`));
  const text = node("div", "acted-text");
  text.append(node("div", "prompt", row.heading));
  // Who decides next (and what) stays on screen: it matters when checking a model step by step.
  const next = step.decider == null ? "game over" : `next: ${playerName(step.decider)}${step.pending ? ` (${step.pending})` : ""}`;
  const line = [`Turn ${step.turn}`, entry.player == null ? null : entry.name, next].filter(Boolean).join(" · ");
  text.append(node("div", "sub", line));
  box.append(text);
  const main = els.board.querySelector("[data-band=main]");
  main.append(box);
  main.title = `${row.heading} · ${playerName(step.current)}'s turn · ${next}`;
  if (cur === replay.steps.length - 1) {
    const r = replay.result || {};
    const end = r.tie ? "Tie" : r.winner != null ? `${playerName(r.winner)} wins` : "Result unknown";
    els.board.querySelector("[data-band=side]").append(node("div", "prompt result", end));
  }
  if (!timer) els.status.textContent = `Step ${cur}: ${row.heading}`; // not during playback: too chatty

  old?.classList.remove("current");
  const curLi = rowEls[cur];
  curLi.classList.add("current");
  // Scroll only the log itself (scrollIntoView could scroll the whole page).
  els.log.scrollTop = curLi.offsetTop - els.log.offsetTop - els.log.clientHeight / 2;

  els.slider.value = cur;
  els.stepno.textContent = `Step ${cur} / ${replay.steps.length - 1}`;
  els.first.disabled = els.prev.disabled = cur === 0;
  els.next.disabled = els.last.disabled = cur === replay.steps.length - 1;
}

// ---------- playback ----------

function setPlayButton(playing) {
  els.play.replaceChildren(icon(playing ? "pause" : "play"), node("span", "", playing ? "Pause" : "Play"));
}

function stop() {
  clearTimeout(timer);
  timer = null;
  setPlayButton(false);
}

function tick() {
  if (cur >= replay.steps.length - 1) return stop();
  go(cur + 1);
  timer = setTimeout(tick, 800 / Number(els.speed.value));
}

function togglePlay() {
  if (!replay) return;
  if (timer) return stop();
  if (cur >= replay.steps.length - 1) go(0);
  setPlayButton(true);
  timer = setTimeout(tick, 800 / Number(els.speed.value));
}

els.first.addEventListener("click", () => { stop(); go(0); });
els.prev.addEventListener("click", () => { stop(); go(cur - 1); });
els.next.addEventListener("click", () => { stop(); go(cur + 1); });
els.last.addEventListener("click", () => { stop(); go(replay.steps.length - 1); });
els.play.addEventListener("click", togglePlay);
els.slider.addEventListener("input", () => { stop(); go(Number(els.slider.value)); });
for (const c of [els.persp, els.hide]) c.addEventListener("change", () => { if (replay) { buildLog(); go(cur); } });

document.addEventListener("keydown", (e) => {
  if (!replay || e.ctrlKey || e.metaKey || e.altKey) return;
  const t = e.target;
  if (["SELECT", "INPUT", "TEXTAREA"].includes(t.tagName)) return; // let form controls use their own keys
  if (e.key === " " && (t.tagName === "BUTTON" || t.tagName === "LABEL" || t.getAttribute("role") === "button")) return;
  const keys = {
    ArrowLeft: () => { stop(); go(cur - 1); },
    ArrowRight: () => { stop(); go(cur + 1); },
    Home: () => { stop(); go(0); },
    End: () => { stop(); go(replay.steps.length - 1); },
    " ": togglePlay,
  };
  if (keys[e.key]) { e.preventDefault(); keys[e.key](); }
});

// ---------- start ----------

setPlayButton(false);
enableZoom();
const fileParam = new URLSearchParams(location.search).get("file");
if (fileParam) loadUrl(fileParam);
