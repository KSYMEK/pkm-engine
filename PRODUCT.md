# Product

<!-- impeccable:product-schema 1 -->

## Platform

web

## Users
- **Agent builders (primary).** People who build or train a Pokémon TCG agent on pkm-engine and
  play against it in the browser. They do this to judge how the agent plays and to catch rules or
  engine bugs, and they also want the games to be enjoyable.
- **Players and spectators (secondary).** People who play against an agent someone else built, or
  watch recorded games.

## Product Purpose
pkm-engine is a rules engine for the paper Pokémon TCG (current Standard), built for training
game-playing agents. Its browser surfaces exist so a human can see and touch what the engine and
an agent do:
- **Play page** (`viewer/play.html`, served by `python -m pkm_engine.play`): a human plays a full game
  against a Python agent.
- **Replay viewer** (`viewer/index.html`): steps through a recorded game JSON file.

Success means:
- a human can read the whole game state at a glance;
- a move takes a click on the thing being moved;
- playing against the agent feels like sitting at a card table, not like filling in a form.

## Positioning
- The agent sees exactly what the human sees: the human's view uses the same hidden-information
  rules as the agent's observation.
- The table can show anything the engine can do: every legal action is reachable, nothing is
  scripted.
- Replays and live play share one board renderer.

## Operating Context
- **Setup:** the player runs the server locally (127.0.0.1) and plays in a desktop browser on a
  **laptop screen (about 1280×720–800)**. The whole table must fit without scrolling.
- **Game shape:** sessions are full games of roughly 20–80 turns. There are many small decisions:
  attach Energy, play Trainers, choose cards from search results, pick targets, attack.
- **Agent turns:** the agent moves synchronously inside the request. The human waits briefly and
  then reads what happened in the event log.
- **Replays:** watched step by step or with auto-play, often to inspect a specific moment.

## Capabilities and Constraints
- **Code:** plain HTML, ES modules and CSS, with no build step, framework or npm dependencies.
  - `viewer/board.js` is the shared pure renderer.
  - `viewer/text.js` holds the event-sentence helpers.
  - `viewer/play.js` and `viewer/replay.js` drive the two pages.
- **Server API** (JSON): `/api/state` returns `view`, `cards`, `human`, `actions` as
  `{index, name}`, `result` and `version`. The other endpoints are `/api/act {index, version}`,
  `/api/new` and `/api/replay`. Action names are engine strings, for example `PlayBasic(Dreepy)`,
  `AttachEnergy(Psychic Energy, Bench2)`, `Attack: Phantom Dive`, `AttackWith`, `UseStadium` and
  `ChooseCard(...)`.
- **Interaction:** the human clicks cards to move, not a separate list.
  - Clicking a hand card or a Pokémon on the table shows that card's legal actions.
  - Choice decisions (search results, targets, Yes/Done) are answered directly.
- **Card art:** comes from external image URLs (`images.pokemontcg.io`, `images.scrydex.com`). An
  offline fallback tile shows name, HP and type.
- **Hidden information:** the opponent's hand is shown as card backs with a count. Prizes are shown
  as counts, and a Prize card turned face up shows face up. The deck is shown as a count. Private
  events are hidden from the other player.
- **Engine limits:** a Bench holds up to 8 Pokémon. Each Pokémon can show attached Energy (Basic
  and Special), a Tool (two on a Rotom with Multi Adapter), Special Conditions, damage, an evolution
  stack and markers. One Stadium can be in play.

## Brand Commitments
- **Name:** "pkm-engine" (lowercase).
- **Reference layout:** the layout should resemble a card game table like Pokémon
  TCG Live: the opponent across the table, your side at the bottom, your hand along the bottom edge,
  deck and discard piles at the sides, a central turn banner. It should **not** be graphically loud:
  minimal, yet pleasant to play against the agent.
- Do not imitate Pokémon TCG Live's or The Pokémon Company's branding, logos, card backs or trade
  dress. Only the table arrangement is the reference.

## Evidence on Hand
- Real card data and card image URLs: `data/cards.json`.
- Meta decks: `decks/meta/dragapult.txt` and `decks/meta/slowking.txt`.
- Current screenshots: `docs/screenshots/play.png`, `replay-dragapult.png` and
  `replay-slowking.png`.

## Product Principles
1. **State before decoration.** Every number that decides a turn is readable without hovering: HP,
   damage, Energy, prizes, deck and hand counts.
2. **Act on the object.** The card you want to use is the control; lists are a fallback, not the
   interface.
3. **Same truth for human and agent.** The view never shows what the engine hides from the
   opponent.
4. **Calm table.** Quiet surfaces, with emphasis reserved for what changed and what you can do now.
5. **One renderer.** Live play and replays share the board, so a fix to one is a fix to both.

## Accessibility & Inclusion
- **Keyboard:** every action is reachable by keyboard, focus is visible, and buttons are real
  `<button>` elements.
- **Contrast:** text meets WCAG AA (≥ 4.5:1) on its background.
- **Motion:** respect `prefers-reduced-motion`.
