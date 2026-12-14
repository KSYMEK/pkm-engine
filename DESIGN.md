---
name: pkm-engine table
description: A quiet matte-graphite card table you play by touching cards; amber means you can act.
colors:
  mat: "#24282c"
  zone: "#2f3439"
  hairline: "#3c4248"
  rail: "#1e2125"
  channel: "#202428"
  raised: "#2b3035"
  sleeve-you: "#4a78b0"
  sleeve-agent: "#b0644c"
  amber: "#f2c14e"
  agent-mark: "#c98468"
  text: "#eef0f2"
  muted: "#a7adb4"
  damage: "#a8434a"
  error: "#f08b7d"
typography:
  body:
    fontFamily: "system-ui, -apple-system, Segoe UI, Roboto, sans-serif"
    fontSize: "13px"
    fontWeight: 400
    lineHeight: 1.4
  prompt:
    fontFamily: "system-ui, -apple-system, Segoe UI, Roboto, sans-serif"
    fontSize: "15px"
    fontWeight: 600
    lineHeight: "20px"
  label:
    fontFamily: "system-ui, -apple-system, Segoe UI, Roboto, sans-serif"
    fontSize: "11px"
    fontWeight: 600
    lineHeight: "15px"
rounded:
  chip: "4px"
  button: "7px"
  panel: "10px"
  tray: "12px"
spacing:
  xs: "4px"
  sm: "8px"
  md: "12px"
  lg: "16px"
components:
  button:
    backgroundColor: "{colors.zone}"
    textColor: "{colors.text}"
    rounded: "{rounded.button}"
    height: "32px"
    padding: "0 12px"
  button-go:
    backgroundColor: "{colors.amber}"
    textColor: "#1c1d1f"
    rounded: "{rounded.button}"
  band:
    backgroundColor: "{colors.channel}"
    rounded: "{rounded.panel}"
  popover:
    backgroundColor: "{colors.raised}"
    textColor: "{colors.text}"
    rounded: "{rounded.panel}"
  counter:
    backgroundColor: "{colors.zone}"
    textColor: "{colors.text}"
    rounded: "{rounded.chip}"
---

# Design System: pkm-engine table

## Overview

**Creative North Star: "Sleeve & Mat"**

A quiet card table you play by touching cards. A matte graphite mat holds debossed zones; each side's cards sit in a sleeve colour (blue for you, rust for the agent); amber appears only where you can act. The first viewport (about 1280x760, no scroll) reads top to bottom: agent hand backs, agent Bench, agent Active centred with prizes left and deck/discard right, a thin middle band (Stadium, prompt, End turn), your Active, your Bench, your fanned hand, plus a 260px log rail on the right. Only changed numbers move.

It refuses the button-panel dashboard and the loud arena client. Controls are few; the cards are the interface.

**Key Characteristics:**
- Dark, matte, flat colour; the only pattern is the faint hatch on sleeve backs.
- Elevation (mat, card, hand, lifted card) is the only rank.
- Amber is reserved for "you can act here".
- Hairline counter modules with tabular numerals.
- Table-sized things are derived from the table container's height (`cqh`), not the viewport.

## Colors

Restrained and role-driven: graphite neutrals, two sleeve hues, one amber signal.

### Primary
- **Actionable Amber** (`amber`): rings on lit cards and targets, the Go button, the act prompt. Nothing else.

### Secondary
- **Your Sleeve Blue** (`sleeve-you`): the frame of your cards, your side marker in the log, text selection tint.
- **Agent Sleeve Rust** (`sleeve-agent`): the frame of the agent's cards and its log marker.

### Neutral
- **Graphite Mat** (`mat`): page and table.
- **Debossed Zone** (`zone`): buttons, empty slots, tags, current log row.
- **Hairline** (`hairline`): every border and divider.
- **Rail Graphite** (`rail`) and **Channel** (`channel`): log rail and control bar; the middle band (inset).
- **Raised Graphite** (`raised`): popovers, choice tray, recap list.
- **Text / Muted** (`text`, `muted`): primary and secondary copy, both at least 4.5:1 on their surfaces.
- **Damage Red** (`damage`): the damage chip only. **Error Salmon** (`error`): error prompts only.
- **Agent Mark** (`agent-mark`): dashed ring on whatever the agent just changed (turn recap, and on the table until your next move), and the fill of the short change notes on those cards ("Evolved", "took 2"). The damage just taken ("−200") is a dark chip with a Damage Red border.

### Named Rules
**The Amber Means Act Rule.** Amber marks only what you can click now. It is never decoration, status, or branding.
**The Sleeve Owns the Card Rule.** Ownership is carried by the sleeve frame colour, never by a label.

## Typography

**Font:** the system sans stack (system-ui, Segoe UI, Roboto), one family throughout. Code uses ui-monospace 12px.

**Character:** plain and tool-like, so the card art is the only expressive thing on the table. Numbers use tabular figures so counters do not jitter.

### Hierarchy
- **Result** (600, 18px): game-over line in the band.
- **Prompt** (600, 15px, 20px): the one instruction in the band; amber when you must act.
- **Body** (400, 13px, 1.4): buttons, menus, base text. Log entries 12.5px; sub-lines and captions 12px muted.
- **Label** (600, 11px): turn dividers, tags, HP chips, pick names (10-11px).

### Named Rules
**The One Family Rule.** One sans family; hierarchy comes from weight (400/600/650) and size, never a second face.

## Layout

A two-column grid: fluid table plus a 260px log rail, with a control bar beneath on the replay page. The table is a vertical flex of two side blocks around a thin band. Sizes are `cqh` fractions of the table height: top hand 6.5, Bench cards 11, Active 16, your hand 14.5. The Stadium is 1.12x a Bench card and stands 16px out of the band; the band height derives from it. Gaps follow a 4/8/12/16/18px rhythm. Below 1000px wide the log moves under the table and the table keeps a minimum height of 620px.

## Elevation & Depth

Tonal layering plus three shadows. Zones are debossed with an inset shadow (`inset 0 1px 3px rgb(0 0 0 / .35)`), cards sit on the mat, the hand sits higher, and lifted or popover surfaces are highest.

### Shadow Vocabulary
- **Card** (`0 1px 2px rgb(0 0 0 / .45), 0 2px 6px rgb(0 0 0 / .22)`): a card on the mat.
- **Hand** (`0 3px 6px rgb(0 0 0 / .4), 0 8px 18px rgb(0 0 0 / .28)`): hand cards, Stadium, hover raise.
- **Lifted** (`0 10px 18px rgb(0 0 0 / .45), 0 22px 40px rgb(0 0 0 / .35)`): selected card, popovers, tray, zoom.

### Named Rules
**The Elevation Is Rank Rule.** Importance is expressed by height off the mat, not by colour or size alone. Selecting a card lifts it (up to 24px in hand).
**The Choosing Dim Rule.** While a choice is pending, everything not lit or selected drops to brightness .45 so lit things read at a glance.

## Shapes

Soft but small radii. Cards scale their radius with their height (5.5% outer, 3.5% for the art). Chips 4px, buttons 7px, band and menus 10px, tray and recap 12px, zoom 16px. "Can act" and selection are 2px rings offset 5px outside the card; agent changes use the same ring, dashed. Cards are always portrait at ratio .716.

## Components

### Buttons
- **Shape:** 7px radius, 32px tall (28px small), 1px hairline border.
- **Default:** debossed zone fill, text colour; hover lightens to #384047; active nudges down 1px; disabled at .45 opacity.
- **Go:** amber fill with near-black text; the only filled button. **Quiet:** transparent, muted text.
- **Focus:** 2px text-colour outline, offset 2px, on every control.

### Cards
- Sleeve-coloured frame around the art; backs show a faint 135-degree hatch and an inset hairline frame; empty slots are debossed with a hairline border.
- Evolved Pokemon show darker sleeve edges peeking behind. Attached Energy fan over the bottom-left, the Tools over the bottom-right.

### Counters
- HP chip: 4px radius, hairline border, translucent dark fill, current/max in tabular numerals with a 1px bar underline. Damage chip: pill in damage red. Energy count and pick count: dark pill with hairline. Numbers that changed play a 240ms drop-in.

### Middle band
- Inset channel with the Stadium on the left, centred prompt and sub-line, End turn and actions on the right. The card an action played lifts out of the band beside its sentence.

### Choice tray, menus, zoom
- Raised graphite surfaces with the lifted shadow, rising 6px in over 200ms; the tray holds off-table cards (60-96px tall), menus are plain text rows, zoom shows the full card beside the pointer.

### Log rail
- Turn dividers (muted label plus hairline), entries with a small sleeve-colour mark or card thumbnail, current row on a zone fill; replay rows are clickable.

## Do's and Don'ts

### Do:
- **Do** use amber only for "you can act here", as a ring, the act prompt, or the Go button.
- **Do** colour card frames by owner (you blue, agent rust).
- **Do** rank things by elevation using the three shadows.
- **Do** use the shared ease (cubic-bezier(.16, 1, .3, 1)) at 200ms for transitions, and honour `prefers-reduced-motion`.
- **Do** size table elements in `cqh` so the whole board fits without scrolling.

### Don't:
- **Don't** add a button panel or toolbar for in-game actions; act on the cards.
- **Don't** introduce a second accent hue or a second type family.
- **Don't** use gradients, glows, or neon for emphasis.
- **Don't** let text fall below 4.5:1 on its surface.
