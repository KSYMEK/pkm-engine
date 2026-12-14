# Viewer: the card table

Plain HTML + ES modules + CSS, no build step and no libraries. Two pages share one table renderer:

- `play.html` + `play.js`: play in the browser against a Python agent (`python -m pkm_engine.play`).
- `index.html` + `replay.js`: step through a recorded replay file.
- `board.js`: `renderBoard(root, step, cards, opts)` draws one game state; it knows nothing about
  servers or replay files. `markBoard(root, marks, choosing)` lights objects without a rebuild.
- `text.js`: pure text helpers (`eventText`, `actionSentence`, `logRows`, `describeAction`, `eventWhy`,
  `playedCards`, `playerName`), no DOM.
- `log.js`: `renderLog()` draws the log rail for both pages: turn dividers, one row per action with its
  card, a sentence and its events. A hidden pick is headed by what it visibly did ("Agent discarded
  Dragapult ex"), "Done" joins the row before it, repeated empty rows merge ("×3"). Sentences name
  the Pokémon in a place ("attached Fire Energy to Dragapult ex", not "to Bench 2"), a choice names
  the card that asked ("Powerglass: Agent said yes"), a step that was the only legal action says
  "only option", and each turn's first draw gets its own row under that turn. Events say why when
  the step tells: "Poisoned: Dreepy got 1 damage counter", "Burned: …", "Freezing Shroud: …",
  "Pokémon Checkup: …" (coins and Knock Outs of a plain End turn). Nothing is guessed: damage the
  page can't explain stays a plain "got 2 damage counters". The cards cleared away by a Knock Out are
  not listed as discards.
- `style.css`: the "Sleeve & Mat" look (tokens at the top of the file).

## The table

At 1280×760 the whole table fits without scrolling. The opponent sits across the top (hand backs at
the top edge, Bench, Active), you sit at the bottom (Active, Bench, your hand along the bottom edge).
Each side has its Prizes at the left (six places, face down while the Prize card is there, face up
once an effect turned it face up) and Deck
+ Discard at the right (deeper as they grow); click a Discard pile to see all of it. The middle band
holds the Stadium (left, larger than a Bench card, standing 16 px out of the band), the cards played
this turn (or last turn, until something is played), the prompt (centre) and the buttons (right). The log
sits in the rail on the right; below 1000px wide it moves under the table.

- Your cards sit in blue sleeves, the agent's in rust. Amber appears only where **you can act**.
- A Pokémon shows its HP as `left/max`, a damage chip, its attached Energy as small Energy cards
  fanned over the bottom-left corner (framed in the type colour, with the count), its Tool as a small
  card over the bottom-right corner (a second Tool, Rotom ex's Multi Adapter, just left of it), Special Conditions as tags, and evolutions as card edges peeking
  out above it, with a "Stage 1/2" tag.
- **Read any card:** hover it for a moment, right-click (or long-press) it, or press Z on a focused
  card; a large scan opens beside it. Escape or moving away closes it. This works everywhere: table,
  hands, piles, the Discard popover, the choice tray, the log and the agent's turn.
- Numbers that changed since the previous step (HP, damage, Prizes, Deck, Discard, hand) tick once.
- Every object has `data-key="<player>:<zone>:<index>"` (`hand`, `active`, `bench`, `prizes`,
  `deck`, `discard`; 0-based) and `data-player` / `data-zone` / `data-index` / `data-card`.

## Playing: act on the object

`play.js` maps every legal action to the thing it acts on (`buildPlan`):

| Action | Where you click |
| --- | --- |
| `PlayBasic(X)` | the hand card, then the lit empty Bench place |
| `AttachEnergy` / `AttachTool` / `Evolve(X, Slot)` | the hand card, then a lit Pokémon |
| `PlayTrainer(X)` | the hand card (one click plays it) |
| `Attack: …`, `Ability: … (Slot)`, `Retreat(BenchN)` | your Active or that Bench Pokémon (Retreat lights the Bench) |
| `UseStadium` | the Stadium card in the band (lit when you can use it) |
| `ChooseSlot(Mine/Theirs, Slot)` | the lit Pokémon on the table |
| `ChooseCard(X)` | the lit hand card (setup, discard from hand) or a card in the choice tray above the band |
| `EndTurn`, `Yes`, `Done`, `GoFirst`, `ChooseNumber(n)`, … | buttons in the band |

A card with one action does it on one click (a targeted action first lights its targets); a card with
several actions opens a small menu on the card. While you search your own deck the tray shows the **whole deck** (sorted, grouped with ×N; the
engine sends `deck_cards` only to the searching player, sorted so the order stays hidden): the
cards you may take are lit, the rest are dimmed but can be zoomed. Under it, "Prize cards
(deduced)" lists your decklist (`decklist` in `/api/state`) minus every card you can see; it is
left out when the counts do not add up. Lit objects are real `<button>`s. Escape (or a click on the mat) cancels a selection; the menu works
with the arrow keys, Enter and Escape. **Fallback:** an action that cannot be mapped becomes a band
button, and "All actions" in the band always lists every legal action by name, so nothing is ever
unreachable.

In your main phase the band lists every attack of your Active you can't use now, with the engine's
reason (`attack_notes` in `/api/state`, from `Game.attack_blockers`): not enough Energy, a cost an
effect changed, a lock, a Special Condition, the first turn. The same reasons sit where the attacks
are: your Active's menu lists them under the attacks you can use (so with a blocked attack the Active
opens a menu instead of attacking at once), and when no attack is usable a click on the Active (not
lit) still opens them. A click on the Stadium shows its rules text (`rules` in `cards`, sent for
Stadiums), with "Use …" above it when you can use it. A Knock Out among the new log entries
puts a banner over the prompt ("Agent's Mega Kangaskhan ex was Knocked Out — You took 3 Prize
cards") until your next action, and its rows stand out in the log. A search of your own deck shows
the deck even when no card fits ("No card in your deck fits this search — press Done to go on").

### The agent's turn

After your move the server answers with a `recap` of the agent's steps since then (each with the
events it caused and your view after it; the agent's card picks stay hidden). The page groups it
into actions (a step and the choices that follow it: Ultra Ball, its discards, its search) and plays
it back on the table, about 1.1 s per action. The action's card lifts out of the band with one
sentence and its consequences: "Agent played Cyrano — took Meowth ex and Ethan's Ho-Oh ex ×2",
"Agent's Dragapult ex used Phantom Dive — 200 damage to Meowth ex · 6 damage counters: 3 on
Fezandipiti ex, 3 on Mega Kangaskhan ex", and a Knock Out on a red line of its own ("Your Meowth ex was
Knocked Out — Agent took 2 Prize cards"). The rows of that action are highlighted in the log.

Step through it with ← / → or the arrows in the band (that stops the playback); Escape, Enter, Space,
"Back" or a click on the table returns to the game. Afterwards ← (or the circular arrow in the band)
opens the turn again at its last action, until your next move. With reduced motion there is no
playback: the turn is shown as a short list of the same sentences.

### What changed since your last move

During the recap and afterwards, until your next move, the places the agent changed keep a dashed
rust ring and a short note on the card: the damage just taken ("−200"), "New", "Evolved", "Now
Active", "+1 Energy", "New Tool"; a Prize pile shows "took 2", a new Stadium "New". Amber still wins
where you can act. The notes are `opts.notes` of `renderBoard`.

### Server data for the log

Each log entry is `{turn, player, name, events, before}`: `before` is the Pokémon in play before the
step, per player `[[top card, Special Conditions] | null (empty Active), ...Bench]`. Optional keys:
`prompt` (the decision it answered, its text names the card), `forced` (it was the only legal
action) and `ended` (the turn ended during it: its last events are the end of the turn and the next
turn's first draw). Pokémon Checkup logs its damage as `Counters` events (Poison 10, Burn 20, the
extras, Freezing Shroud), so the log can show it.

Start the server with `python -m pkm_engine.play --deck-a decks/meta/dragapult.txt --deck-b decks/meta/dragapult.txt [--agent module:attr] [--port 8766] [--open]`
(after `maturin develop`), then open `http://127.0.0.1:8766/`. It only accepts requests addressed to
`127.0.0.1` / `localhost`.

## Replays

Serve the repo root (`python -m http.server 8765`) and open
`/viewer/?file=../replays/<game>.json[&step=N]`, or open `index.html` and choose / drop a file (ES
modules need http, so use the server in both cases). Keys: ←/→ step, Space play/pause, Home/End.
The band shows the card each step played, lifted out of the band, with a sentence and the engine's
own action text (muted); the log uses the same rows as the play page. "View as" picks the bottom player; "Hide opponent's hand" hides their hand, their private events and
their card picks.

## Replay format

A replay is one JSON object; the Rust types in `src/replay.rs` (`Replay`, `Step`, `PlayerView`,
`MonView`, `EventView`, `CardInfo`) are its source of truth. Card ids are the ids of
`data/cards.json`.

- `format`: `"pkm-engine-replay"`; `version`: `1`. The viewer rejects other values.
- `seed`, `labels` (the two players' names) and `result` (`winner` 0 / 1 or `null`, `tie`,
  `truncated` for a tie by the turn or action limit, `turns`; `null` while the game runs).
- `cards`: card id -> `name`, `supertype`, `subtypes`, `hp`, `types`, `image` (the image URL), for
  every card of both decks.
- `steps`: the state after each action, the first one before any action. A step has `turn`,
  `current` (whose turn), `decider` (who decides next, `null` at the end), `action` (its text),
  `index` (its index in the action space of [`docs/interface.md`](../docs/interface.md)), `actor`,
  `pending` (the open decision, `null` in the plain main phase), `players`, `stadium` (`card`,
  `owner`) and `events` (the events the action caused).
- A player in `players` has `deck`, `prizes` and `hand_count` (counts), `hand` and `discard` (card
  ids), `prizes_up` (the face-up Prize cards, public, the most recently turned up first; left out
  when there are none), and `active` and `bench`, where a Pokémon has `cards` (its evolution stack,
  bottom first), `energy`, `tool` (the first Tool), `tool2` (the second Tool of a Pokémon that may
  hold two, Rotom ex's Multi Adapter; left out when there is none), `damage`, `hp`, `conditions` and
  `ability_used`. In the per-player view that the
  play page receives, the opponent's `hand` is empty, and `deck_cards` (the whole deck, sorted)
  appears only for the player who is searching their own deck.
- An event has `kind` (the event kind's name, as in [`docs/interface.md`](../docs/interface.md#events)),
  `player`, `card`, `value` and `private_to` (the only player who may see it, or `null`). A replay
  stores every event; "Hide opponent's hand" hides the private ones of the other player.
