// The log rail, shared by the play page and the replay viewer: turn dividers, then one row per
// action with its card (zoomable), a sentence and its events, muted. Rows come from logRows().
import { cardEl, cardInfo, icon } from "./board.js";
import { eventText } from "./text.js";

function node(tag, cls, text) {
  const e = document.createElement(tag);
  if (cls) e.className = cls;
  if (text !== undefined) e.textContent = text;
  return e;
}

// rows: logRows(); cards, labels, plain: as eventText.
// opts: { side(player) -> "you" | "agent" | "",  lock(event) -> title or null,
//         fresh(row) -> bool,  title(row) -> tooltip,  onPick(row) -> click handler,
//         num(row) -> step number shown before the heading (replay) }
// Returns the row elements (same order as rows), so a page can mark the current one.
export function renderLog(ol, rows, cards, labels, plain, opts = {}) {
  const items = [];
  const out = [];
  let turn = null;
  for (const row of rows) {
    if (row.turn !== turn) {
      turn = row.turn;
      items.push(node("li", "turn", turn ? `Turn ${turn}` : "Setup"));
    }
    const who = row.player == null ? "" : opts.side?.(row.player) || "";
    const li = node("li", `entry ${who}${opts.fresh?.(row) ? " fresh" : ""}${row.auto ? " auto" : ""}`);
    if (row.card != null) {
      const info = cardInfo(cards, row.card);
      const thumb = cardEl(info, "thumb");
      thumb.title = info.name;
      li.append(thumb);
    } else {
      li.append(node("span", "mark"));
    }
    const head = node("div", "head", row.count > 1 ? `${row.heading} ×${row.count}` : row.heading);
    if (opts.num) head.prepend(node("span", "n", opts.num(row)));
    if (row.forced) head.append(node("span", "forced", " · only option"));
    li.append(head);
    if (row.events.length) {
      const ul = node("ul");
      for (const e of row.events) {
        const ev = node("li", e.kind === "KnockOut" || e.kind === "Prizes" ? "ko" : "");
        const lock = opts.lock?.(e);
        if (lock) {
          ev.append(icon("lock"));
          ev.title = lock;
        }
        ev.append(e.why ? `${e.why}: ${eventText(e, cards, labels, plain)}` : eventText(e, cards, labels, plain));
        ul.append(ev);
      }
      li.append(ul);
    }
    if (opts.title) li.title = opts.title(row);
    if (opts.onPick) li.addEventListener("click", () => opts.onPick(row));
    items.push(li);
    out.push(li);
  }
  ol.replaceChildren(...items);
  return out;
}
