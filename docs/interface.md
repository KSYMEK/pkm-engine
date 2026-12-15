# Agent interface: observations and actions

This page specifies what an agent sees and what it can do: the observation returned by
`Game.observe(player)` and by `VecEnv`, the fixed action space, and the Python API around them.
It describes encoding version 7 (`pkm_engine.ENCODING_VERSION == 7`).

- [Versions and card tokens](#versions-and-card-tokens)
- [Observation](#observation)
- [Events](#events)
- [Effect decisions](#effect-decisions)
- [Hidden information](#hidden-information)
- [Action space](#action-space)
- [Python API](#python-api)

## Versions and card tokens

- `ENCODING_VERSION` goes up whenever the layout of the observation or of the action space
  changes. A new card that reuses an existing place (an existing decision kind, event kind or
  action range) does not change it.
- Python exposes `ENCODING_VERSION` (7), `ACTION_SPACE_SIZE` (1951) and `NUM_CARD_TOKENS`.
- Version 6 added the keys `deck_top` and `deck_top_2` at the end; no other key changed shape.
- Version 7 added the key `prizes` at the end, index 4 of `pokemon` (the second Tool), columns
  29–33 of `pokemon_feats` and 25–28 of `global`, and `Marker` values 10–12. Columns 19, 21, 22
  and 25 of `pokemon_feats` show more effects (below); column 27 counts coins (it can be 2); and
  column 28 lost the markers that now have a column of their own. So six kinds that had the
  `Marker` value 9 now take the value of their column: `TakesLessFrom` 3; `SafeFromEx`,
  `PreventDamageFromBasicNonColorless`, `PreventDamageFromBurned` and `TeamPreventFrom` 6;
  `AttackFlipBoth` 8. It also added the effect decision kinds 26 (`ChooseNextEffect`) and 27 (`TakePrize`). The action
  space and the event kinds did not change.
- Every card has a stable `id` in `data/cards.json`. The file only grows: `scripts/fetch_cards.py`
  keeps the id of every card it already knows (matched by its gameplay fields), numbers new cards
  after the old ones (by release date, set and number), and keeps cards that left the format with
  `"legal": false`.
- In an observation a card is a token, `id + 1`; `0` marks an empty place. `NUM_CARD_TOKENS` is the
  vocabulary size, and `pkm_engine.card_names()[token]` is the card's name (`""` for 0).

## Observation

`Game.observe(player)` returns a dict of numpy arrays seen from `player`'s side. On every axis of
size 2, index 0 is the observer ("me") and index 1 is the opponent. `VecEnv` returns the same keys
with a leading batch dimension. Values are raw (HP in points); scaling them is up to the agent.

| Key | dtype | Shape | Content |
|---|---|---|---|
| `hand` | int32 | (60,) | my hand: tokens sorted ascending, then zeros |
| `discard` | int32 | (2, 60) | both discard piles, sorted |
| `decklist` | int32 | (60,) | my own 60-card list: every card I own, in any zone, sorted; the same for the whole game. The opponent's list is never shown. |
| `deck_cards` | int32 | (60,) | the cards left in my deck, sorted, but only while I decide in a search of my own deck (`decision[2]` 3 `Search` from the deck, or 4 `SearchEach`); zeros otherwise. The order of a deck and the opponent's deck are never shown. |
| `pokemon` | int32 | (2, 9, 5) | slot 0 is the Active Spot, slots 1..8 the Bench; per slot: [top card, the card under it, the card under that, the first (oldest) Tool, the second Tool]; 0 = none. Only a Pokémon that may hold two Tools (Rotom ex's Multi Adapter) has a second one. |
| `energy` | int32 | (2, 9, 16) | attached Energy cards per slot, sorted (cards past 16 are cut off) |
| `pokemon_feats` | float32 | (2, 9, 34) | per-Pokémon numbers, [table below](#pokemon_feats) |
| `global` | float32 | (29,) | turn and player numbers, [table below](#global) |
| `stadium` | int32 | (1,) | the Stadium in play, or 0 |
| `decision` | int32 | (3,) | what is being decided, [see below](#decision) |
| `choices` | int32 | (64,) | the `ChooseCard` options of the current decision (effect candidates too), sorted; **all zeros when the opponent decides** |
| `events` | int32 | (32, 4) | the newest 32 events I may see, oldest first, packed at the end (unused rows at the start are zeros); a row is [kind + 1, 0 me / 1 opponent, card token or 0, value]; see [Events](#events) |
| `deck_top` | int32 | (1,) | the top card of my own deck when I know it (I put it there with Academy at Night or Ciphermaniac's Codebreaking), else 0 |
| `deck_top_2` | int32 | (1,) | the second card from the top of my own deck when I know it, else 0. Two keys, so the order stays. Taking the top card reveals the next known one; any shuffle of my deck clears both; cards put under the deck change nothing. The opponent's deck top is never shown. |
| `prizes` | int32 | (2, 6) | the face-up Prize cards (Team Rocket's Bother-Bot, Crescent Purge): row 0 mine, row 1 the opponent's, tokens ascending, then zeros. Both players see both rows. Face-down Prize cards are never shown; how many Prize cards are left is in `global` 8 and 9. |

### `pokemon_feats`

| Column | Meaning |
|---|---|
| 0 | 1 when the slot holds a Pokémon |
| 1 | damage |
| 2 | max HP, with HP modifiers (Hero's Cape, Gravity Mountain) |
| 3 | remaining HP, with the same modifiers |
| 4–8 | Poisoned, Burned, Asleep, Confused, Paralyzed (1 / 0) |
| 9 | the Pokémon was put into play this turn |
| 10–17 | attached Energy by type: Grass, Fire, Water, Lightning, Psychic, Fighting, Darkness, Metal. These count Energy units, not cards: a unit that can pay several types counts in each of their columns (Legacy Energy adds 1 to every column, Team Rocket's Energy adds 2 Psychic and 2 Darkness, a Basic Grass Energy under Meganium's Wild Growth adds 2). Dragon and Colorless have no column. |
| 18 | an Ability of this Pokémon was used this turn (always 0 in turn 0) |
| 19–31 | turn markers and lasting team effects, [table below](#turn-markers) |
| 32 | Poison: the damage counters Poison itself puts on it at the next Pokémon Checkup (1, or what an effect set: "put 8 damage counters instead of 1"); 0 when it is not Poisoned. Checkup extras for a Poisoned Pokémon (Pecharunt ex, Perilous Jungle) are not included |
| 33 | Confusion: the damage counters it gets when its attack flips tails (3, or what an effect set); 0 when it is not Confused |

### Turn markers

Columns 19–31 of `pokemon_feats`. Both players see a marker from the moment it is placed until it
expires, also when it only takes effect in the next turn. A marker goes away when its Pokémon
leaves the Active Spot or evolves. The value of a `Marker` event is the column minus 19 (0–12).

Some columns also show an effect on a player's whole team that lasts into a later turn: it shows
on each Pokémon it covers, new ones too, from when it is set until its turn ends. Most of these
effects are not markers and have no `Marker` event (the team locks of columns 19 and 21, the team
cuts of column 22). C.O.D.E.: Protect is a marker on the Active Pokémon (a `Marker` event for that
Pokémon), and column 25 shows it on every Pokémon of that team it covers.

| Column | Marker | Value |
|---|---|---|
| 19 | can't attack; also a team attack lock (Electivire's Unleash Lightning, Walrein's Frigid Fangs) on a Pokémon that has at most that many Energy units now | 1 / 0 |
| 20 | can't use one attack (`CantUseAttack`) | the locked attack's number on the top card + 1; 0 = none |
| 21 | can't retreat; also "the Poisoned Pokémon can't retreat" (Roxie's Performance) on a Poisoned Pokémon of that player | 1 / 0 |
| 22 | takes less damage: `TakesLess`, `TakesLessFrom` (also when it applies to some attackers only), and team cuts (Iron Defender, Jasmine's Gaze) for the Pokémon that pass their filter | total reduction in HP (applied after Weakness and Resistance) |
| 23 | deals less damage | total reduction of its attacks in HP (applied before Weakness and Resistance) |
| 24 | deals more damage | total n of its `DealsMore(n)` and `AttackDealsMore(_, n)` markers (applied before Weakness and Resistance) |
| 25 | damage is prevented: `PreventDamage`, `SafeFromEx`, `PreventDamageFromBasicNonColorless` (Crown Opal), `PreventDamageFromBurned`; also every Pokémon that a `TeamPreventFrom` marker (C.O.D.E.: Protect) on its owner's Active Pokémon covers | 1 / 0 (also when it only applies to some attackers) |
| 26 | effects are prevented | 1 / 0 |
| 27 | must flip before attacking | the number of coins: 1 (`AttackFlip`), 2 (`AttackFlipBoth`, Jet of Ink); 0 = none. Any tails: the attack does not happen |
| 28 | other markers | 1 when the Pokémon has any other marker: `Retaliate`, `RetaliateEqual`, `AttackAndRetreatCostMore`, `NoWeakness`, `KnockOutAtEnd`, `NoEnergyFromHand`, `DiscardAtEnd`, `CountersAtEnd`, `ExtraPrizes`, `HandAttachEndsTurn` or `HandAttachCounters` |
| 29 | takes more damage (`TakesMore`) | total n in HP (applied after Weakness and Resistance) |
| 30 | damage up to this much is prevented (`PreventDamageUpTo`, Harden) | the largest n; 0 = none |
| 31 | its Weakness is now this type (`WeaknessIs`, Overwriting Bolt) | the type + 1: Grass 1, Fire 2, Water 3, Lightning 4, Psychic 5, Fighting 6, Darkness 7, Metal 8, Dragon 9, Colorless 10; 0 = the printed Weakness |

A new kind of marker takes the column with its meaning; one that has none counts in column 28.

Two limits of column 20:

- It shows a lock only when the locked attack's name is printed on the Pokémon's top card. A lock on
  a copied attack (Night Joker, Memory Helix) names another card's attack, so only the `Marker`
  event records it.
- It shows one locked attack. With several locks on one Pokémon only one is visible.

### `global`

| Index | Meaning |
|---|---|
| 0 | turn number |
| 1 | it is my turn |
| 2 | I make the current decision |
| 3 | I went first |
| 4, 5 | cards in deck: mine, the opponent's |
| 6, 7 | cards in hand: mine, the opponent's |
| 8, 9 | Prize cards left: mine, the opponent's |
| 10 | the once-per-turn Energy attachment from the hand was used this turn |
| 11 | a Supporter was played this turn |
| 12 | a Stadium was played this turn |
| 13 | the Active Pokémon retreated this turn |
| 14 | who played the Stadium in play: 1 me, -1 the opponent, 0 no Stadium |
| 15 | decision number: `max` of a `MulliganDraw`, `remaining` of a `RetreatPayment` (in Energy units), otherwise 0 |
| 16 | I can't play Item cards this turn (always 0 in turn 0) |
| 17 | the opponent can't play Item cards during their next turn |
| 18, 19 | a Pokémon of mine / of the opponent was Knocked Out during the turn that just ended |
| 20 | how much more damage my attacks do to the opponent's Active Pokémon ex this turn (Black Belt's Training); 0 when it is not my turn |
| 21, 22 | a Pokémon of mine / of the opponent was Knocked Out by damage from an attack during the turn that just ended (Koraidon ex) |
| 23, 24 | the same as 21, 22 for the current turn |
| 25 | Supporter lock: 1 when I can't play Supporter cards this turn, plus 2 when the opponent can't during their next turn (3 = both, 0 = none; like 16 and 17) |
| 26 | Stadium lock, the same for Stadium cards from the hand |
| 27 | Evolve lock, the same for Pokémon from the hand to evolve |
| 28 | Trainer coin, the same for "flip a coin for each Trainer card played from the hand; tails: it does nothing" (Seismitoad) |

### `decision`

- `decision[0]` is the decision code: 0 Main, 1 ChooseTurnOrder, 2 MulliganDraw, 3 SetupActive,
  4 SetupBench, 5 PromoteActive, 6 RetreatPayment, 7 GameOver, 8 Effect.
- `decision[1]` is, whenever an effect is resolving (not only for code 8), the token of the card
  the effect comes from: the Trainer, the attacker, or the Pokémon with the Ability; 0 otherwise.
  For a copied or borrowed attack (Seek Inspiration, Memory Helix, Night Joker) it is the card whose
  attack text resolves, which may not be in play. During the `ChooseAttack` decision itself it is
  still the attacker (Slowking, Zoroark); after the choice it is the copied card.
- `decision[2]` is the kind of the effect decision + 1, or 0 when the current decision is not an
  effect's. See [Effect decisions](#effect-decisions).

After an attack, Festival Lead can give a second Main decision in the same turn. In it only
`Attack`, `AttackWith` and `EndTurn` are legal.

## Events

Each row of `events` is [kind + 1, who, card token, value]. "Who" is relative to the observer (0 me,
1 the opponent) and names the player whose cards or zones the event is about: a Discard caused by
Crushing Hammer belongs to the player who lost the card, a KnockOut to the player whose Pokémon was
Knocked Out, Prizes to the player who takes them. The order of the kinds is part of the format; new
kinds are only added at the end.

| Code | Kind | Who | Card | Value |
|---|---|---|---|---|
| 1 | Bench | the Pokémon's player | the Pokémon | 0 |
| 2 | PlayTrainer | the player | the Trainer | 0 |
| 3 | Attach | the player of the Pokémon | the Energy, Special Energy or Tool | 0 |
| 4 | Evolve | the Pokémon's player | the new card | 0 |
| 5 | Attack | the attacker's player | the card whose attack is used: the attacker, a Benched Pokémon (Memory Helix) or a discarded card (Seek Inspiration) | attack number |
| 6 | Ability | the Pokémon's player | the Pokémon with the Ability | Ability number |
| 7 | KnockOut | the player of the Knocked Out Pokémon | the Pokémon | 0 |
| 8 | Reveal | the card's player (Searching Eyes: the player who looked) | the card (see below) | 0, except Searching Eyes: the position + 1 among the opponent's face-down Prize cards |
| 9 | Draw | the player who draws | 0 (the cards stay hidden) | number of cards |
| 10 | Discard | the card's player | the card | 0 |
| 11 | CoinFlip | the player who flips (Confusion: the attacker; Pokémon Checkup: the Pokémon's player, where the player whose turn is ending flips first, Burned before Asleep) | 0 | 1 = heads; one row per coin |
| 12 | Prizes | the player who takes them | 0 | number of cards |
| 13 | Retreat | the player who retreats | 0 | Bench index 0..7 (the `to` of the Retreat action) |
| 14 | Shuffle | the deck's player | 0 | 0 |
| 15 | Switch | the player whose Active Pokémon changed (Boss's Orders, Switch, every promotion to the Active Spot) | the new Active Pokémon | 0 |
| 16 | Damage | the target's player | the target (top card) | damage from an attack after Weakness and Resistance, also from `DamageTo` (Cruel Arrow); no event for 0 damage |
| 17 | Counters | the target's player | the target | damage counters in HP: +10 per counter (Phantom Dive); a move of counters (Adrena-Brain) gives two rows, the source with -10·n and the target with +10·n. Pokémon Checkup logs its damage here too, in this order: each Active's extras in one row (Pecharunt ex, Magmortar, Perilous Jungle); after the checkup coins, 10 for Poison and 20 for Burn; then Freezing Shroud and Sand Stream. Snorlax's Good Sleep (a Heal event) comes right before them for the player whose turn ended and right after them for the player whose turn is next |
| 18 | Condition | the target's player | the target | 0 Poisoned, 1 Burned, 2 Asleep, 3 Confused, 4 Paralyzed |
| 19 | ItemLock | the locked player | 0 | the turn in which they can't play Item cards |
| 20 | ToHand | the card's player | the card | 0; only for cards from public places: the discard pile (Night Stretcher), revealed cards (Crispin), a Pokémon in play (Tuck Tail: all of its cards), a face-up Prize card (taken, or switched by Team Rocket's Bother-Bot) |
| 21 | UseStadium | the player | the Stadium | 0 |
| 22 | Heal | the healed Pokémon's player | the Pokémon | HP healed (> 0; no event when nothing is healed) |
| 23 | Marker | the marked Pokémon's player | the Pokémon | marker column minus 19 (0–12, see [Turn markers](#turn-markers)) |

More on some kinds:

- **Reveal.** A private `Reveal` also marks cards that a player put on top of their own deck
  (Ciphermaniac, Academy at Night), so the newest such row is usually the top card of their deck.
  Recon Directive also makes private `Reveal` rows for cards that do not end up on top, and a later
  `Draw` or `Shuffle` makes this knowledge stale. The Pokémon Tyme names is face down: its first public
  `Reveal` carries the first card with that name (only the name is told), the second one the card itself.
- **Face-up Prize cards.** A Prize card turned face up (Team Rocket's Bother-Bot, Crescent Purge) is
  a public `Reveal` of its owner, and is in both players' `prizes` from then on. Bother-Bot's player
  chooses it by position (kind 22); Crescent Purge's is random. The other face-down Prize cards keep
  their order, so the position in Searching Eyes's private `Reveal` still names the same card. Bother-Bot also
  reveals a random card of the opponent's hand (a public `Reveal`); when its player switches them, the
  face-up Prize card goes to that hand (a public `ToHand`) and the hand card is now the face-up Prize
  card. Face-up Prize cards are taken before face-down ones, the oldest first, each with a public
  `ToHand`; the `Prizes` row counts every card taken.
- **Energy that moves itself.** Jet Energy logs a `Switch`; Ignition Energy and Energy discarded for
  sitting on a Pokémon that can't hold it log a `Discard`; Nitro Fire logs a `ToHand`.
- **Same-attack Knock Outs.** `Marker` and `Condition` are logged even for a Pokémon that the same
  attack Knocks Out: the effect resolves before the Knock Out check, `KnockOut` follows, and the
  marker leaves play with the Pokémon.

## Effect decisions

`decision[2]` is the kind + 1 of the open effect decision, 0 when the current decision is not an
effect's. Rust gives the same through `observe::effect_prompt(&state) -> Option<EffectPrompt>`
with the fields `kind` (`PromptKind`), `count` (choices this step has made), `max` (the most it will
make) and `source` (the card). `count` and `max` are for user interfaces; the observation only has
the kind. The order of `PromptKind` is part of the format.

| `decision[2]` | `PromptKind` | The step | `count` / `max` |
|---|---|---|---|
| 0 | none | not an effect decision | |
| 1 | UseAbility | Yes or Done for any optional effect: a triggered Ability (Meowth ex benched from the hand), an attack's optional extra cost (Metallic Hammer), "You may …" in an attack (Crescent Purge: turn a Prize card face up), switching the face-up Prize card with the revealed hand card (Team Rocket's Bother-Bot), "You may draw cards until …", Torrential Pump, "you may shuffle this Pokémon into your deck" (Run Away Draw), "you may discard the Stadium", a Knock Out reaction asked of the Knocked Out Pokémon's owner in the opponent's turn, after that Pokémon has left play (Huntail, Flygon) | 0 / 1 |
| 2 | DiscardFromHand | discard cards from the hand (Ultra Ball); for "up to" texts (Gwynn, Rocket Feathers, Slowpoke) `Done` is legal once the minimum is discarded: at once for an attack (or a Supporter an attack uses), after the first card for a Trainer or an Ability, at once for "any number" (Naveen, after discarding down to 4 cards so that it draws at least 1); also Perrin's revealed Pokémon put into the deck (`Done` after the first) | discarded / required ("up to": discarded / most) |
| 3 | Search | take cards from the deck or the discard pile (Ultra Ball, Poké Pad, Buddy-Buddy Poffin, Night Stretcher, Crispin, Meowth ex), evolve from the deck (Ascension, Evo-Powder), find a Stadium (Lumiose City); `deck_cards` is filled during a search of the deck. `Done` is always legal in a deck search for a named kind of card (it may find nothing). A search for any card (no kind named) allows `Done` only after the first card, and never for "N cards" without "up to". From the discard pile, "up to" allows `Done` at once for an attack and after the first card for a Trainer, a Tool or an Ability; without "up to" there is no `Done`. Also "attach Energy from your deck in any way you like": a card, then a Pokémon, with `Done` always legal because the deck is hidden | taken / most (attaching: 2·count + 1 while a card waits for its Pokémon, and 2·most) |
| 4 | SearchEach | Dawn: one card of each kind | taken / number of kinds |
| 5 | Gust | one of the opponent's Benched Pokémon to the Active Spot (Boss's Orders) | 0 / 1 |
| 6 | SwitchMine | a Benched Pokémon to the Active Spot: Switch, Teleportation Burst (with `Done`) and Bounce Back, which the opponent resolves on their own Bench, so the slot side is relative to the player who decides | 0 / 1 |
| 7 | HeldToHand | which of the held cards goes to the hand (Crispin; Explorer's Guidance in two private steps), or which of the cards just discarded (Select a Snack, public) | 0 / 1 |
| 8 | HeldAttach | which Pokémon gets the held Energy (Crispin; Metal Maker and Energized Steps: a held card, then a Pokémon, with `Done` between pairs) | 0 / 1 |
| 9 | DiscardEnergy | a Pokémon, then its Energy (Crushing Hammer); also Tools to discard (Tool Scrapper), Energy of the Attacking Pokémon (Shell Spikes), your own Energy, Energy put into the hand (Icicle Loop), Bellowing Thunder (with `Done`), Blowtorch (a Tool, a Special Energy, or `ChooseCard` of the Stadium), Energy of the opponent's Active Pokémon returned to their hand, also which Tool of a Pokémon with two (Tool Scrapper: a `ChooseCard` after the Pokémon; Ruffian and Blowtorch take both), and Tools discarded down to one when Rotom ex's Multi Adapter goes away (no `Done`; the frame's source is Rotom ex, even after it left play) | 0 for the Pokémon, 1 for the Energy / 2 (to the opponent's hand: count / n) |
| 10 | LookTop | one of the top cards of the deck (Recon Directive, Bug Catching Set, Roto-Stick); also searches of cards set aside from the deck (Attract Customers, Ruler's Roar), where taking nothing is allowed; also which held card goes back on top of a deck next (`HeldBackInOrder`: Deduction Kit, Ciphermaniac's Codebreaking, Raifort, Gothorita: the first one chosen ends on top) | 0 / 1 |
| 11 | MoveCounters | from where, to where, how many (Adrena-Brain); at most 60 counters in one move, so more take several (Strange Hacking) | 0 from, 1 to, 2 how many / 3 |
| 12 | AttachFromDiscard | a target, then Energy from the discard pile (Rosa's Encouragement); Glass Trumpet (a Pokémon, then an Energy, for each target); "attach Energy from your discard pile in any way you like" | target + attached / 1 + most; "in any way you like": 2·count + 1 while a card waits for its Pokémon, and 2·most; (count, most) when the text attaches to "this Pokémon" |
| 13 | PlaceCounters | where the next damage counter goes (Phantom Dive; "put 2 damage counters on 1 of your opponent's Pokémon": the target) | placed / all |
| 14 | DamageTo | the target of damage (Cruel Arrow, Trifrost, Thunder Raid), also an amount times a count | targets hit / number of targets |
| 15 | ChooseAttack | which attack of a discarded card to use (Seek Inspiration); Night Joker, answered with `AttackWith` | 0 / 1 |
| 16 | HandToDeckTop | a card from the hand to the top of the deck (Academy at Night); also the Pokémon Tyme names | 0 / 1 |
| 17 | Heal | which of my damaged Pokémon is healed | 0 / 1 |
| 18 | MoveEnergy | move an Energy: from which Pokémon (skipped for "this Pokémon"), which Energy, to which Pokémon (Energy Switch). Handheld Fan: the player whose Pokémon holds the Fan decides, and "from" is the opponent's Attacking Pokémon with no choice. When "from" is the opponent's Active Pokémon, there is no choice of Pokémon either | steps made / 3 (2 for "this Pokémon" and when "from" is the opponent's Active) |
| 19 | DiscardBench | a Benched Pokémon to discard when the Bench is over its limit (Area Zero Underdepths) | discarded / discarded + excess |
| 20 | AttachFromHand | a card from the hand to attach, and to which Pokémon (Teal Dance); "attach Energy from your hand in any way you like" (same count / most as kind 12); Rare Candy: a Stage 2 from the hand, then the Basic Pokémon that evolves; Phantump's Spiteful Evolution: a card from the hand that evolves this Pokémon (0 / 1); Pleasing Present: **the opponent decides** first, from their own hand to their own Pokémon (sides seen from them), with `Done` always legal | target + attached / 1 + most (no target for "this Pokémon") |
| 21 | SwapPokemon | a Basic Pokémon from the discard pile, then the Pokémon in play it replaces (Transformation Tome) | 0 / 2, then 1 / 2 |
| 22 | ChooseMode | the mode of a "Choose 1:" card (Kieran, Brock's Scouting), answered with `ChooseNumber(i)` for mode i; "Choose 1 or both" (Great Haul Net) and "a …, a …, or 1 of each" (Pyro Dance, Buddy Boost) offer 0, 1 and 2 (both). Only modes that would do something are offered (a deck search whenever the deck is not empty). The chosen mode runs as ordinary steps with their own decisions; the other mode does not run. Tyme: **the opponent decides**, guessing the named Pokémon's HP as `ChooseNumber(hp / 10)` (1–60). Also which of the opponent's face-down Prize cards, `ChooseNumber(i)` for the i-th face-down one: Searching Eyes looks at it, Team Rocket's Bother-Bot turns it face up (asked only when 2 or more are face down) | 0 / 1 |
| 23 | ChooseFromOppHand | `ChooseCard` from the opponent's revealed hand (a public `Reveal`), decided by the player of the effect: Eri (up to 2 Items: `Done` after the first, or at any time when an attack uses Eri), Energy Swatter, "you discard a card you find there", Fetch and Hide; `Done` only when taking fewer is allowed | taken / most |
| 24 | OppDiscardsFromHand | **the opponent decides** (they are the decision player and their `global[2]` is 1): `ChooseCard` from their own hand, with the candidates only in their `choices`: Xerosic's Machinations, Hand Trimmer, "Your opponent discards N cards", Team Rocket's Porygon. With a smaller hand they discard all of it | discarded / required ("until they have N": discarded + excess) |
| 25 | LockOppAttack | Torment (Team Rocket's Murkrow, Pangoro, Klefki): the attacker's player decides, answering with `Attack(i)` (93–96) for attack i of the top card of the opponent's Active Pokémon; that attack is locked during their next turn. Public | 0 / 1 |
| 26 | ChooseNextEffect | which of several effects waiting at the same time resolves next: Knock Out reactions of either player (Heavy Baton, Photon Cord, Diver's Catch, Maractus), **the current player decides** with `ChooseCard` of the Tool or of the Pokémon with the Ability, no `Done` (not asked when they all come from cards of one name); several "when this Pokémon moves" Abilities triggered by one move (Buzzing Boost, Fall Back to Reload), the owner decides with `ChooseCard` of the Pokémon, or `Done` to use none. The decision's source card is one of the waiting effects. Public | 0 / 1 |
| 27 | TakePrize | the player taking Prize cards (a Knock Out or an effect), while they have a face-up Prize card and any other and do not take every one left, picks each one: `ChooseCard` of a face-up card, or `Done` for a face-down one (which one stays hidden). The decision's source card is a face-up Prize card. Public | taken / to take |

## Hidden information

Always hidden: the opponent's hand (only its size), both players' face-down Prize cards (only how
many), the order of every deck and the contents of the opponent's deck (only its size). A player
always knows their own 60-card list (`decklist`) and sees what is left in their deck only while
they search it (`deck_cards`); together this lets an agent work out its Prize cards, as a human
player can. In turn 0 the opponent's `pokemon`, `energy` and `pokemon_feats` are zeros, because the
setup is face down.

A Prize card turned face up (Team Rocket's Bother-Bot, Crescent Purge) is public: a `Reveal` that
both players see, and in both players' `prizes` until it is taken. `determinize` keeps it where it
is.

Every event is seen by both players unless it is private to one of them (`private_to` in a
replay):

- the Bench setup in turn 0 and a look at the top of the deck (Recon Directive) are seen only by
  the player whose cards they are;
- a deck top that a player arranged themselves (Ciphermaniac, Academy at Night) is known only to
  them, through a private `Reveal` and their own `deck_top` / `deck_top_2`;
- a card found by an effect that says "reveal" (Ultra Ball, Poké Pad) is public, and so is a card a
  search puts into play in place of a Pokémon (Ditto, Palafin: a public `Reveal`);
- drawn cards, shuffles and the new hand after Judge are not revealed;
- events 15–23 are public (a card taken with Recon Directive gives no `ToHand` and stays private).

## Action space

1951 indices; the action mask marks the legal ones. A slot is 0 for the Active Spot and i + 1 for
Bench position i (i = 0..7). A side is 0 for the player who decides and 1 for the opponent.

| Range | Action |
|---|---|
| 0 | GoFirst |
| 1 | GoSecond |
| 2 | Done (also "no" to an optional effect, and the end of a pick of several cards) |
| 3 | EndTurn |
| 4 | Yes (use an optional effect, such as the Ability of Meowth ex after it is benched) |
| 5 | UseStadium (use the Stadium in play, such as Academy at Night) |
| 6–66 | ChooseNumber(n) for n = 0..=60: 6 + n |
| 67–84 | ChooseSlot: 67 + side·9 + slot |
| 85–92 | Retreat to Bench position i: 85 + i |
| 93–96 | Attack(i): 93 + i; also the answer to `ChooseAttack` (i = attack number on the discarded card) and to `LockOppAttack` (i = attack number on the opponent's Active Pokémon) |
| 97–128 | AttackWith: 97 + bench·4 + attack (an attack of a Benched Pokémon, Mew ex); also the answer to `ChooseAttack` for Night Joker (an attack of a Benched "N's" Pokémon) |
| 129–146 | UseAbility: 129 + slot·2 + Ability number; number 1 on an Antique fossil in play discards it from play (no Knock Out, no Prize cards) |
| 147–206 | PlayBasic(position in `hand`): 147 + position; also a Pokémon whose Ability puts it from the hand onto the Bench (Talonflame ex, Excited Dive) |
| 207–266 | PlayTrainer(position in `hand`): 207 + position |
| 267–806 | AttachEnergy: 267 + position·9 + slot |
| 807–1346 | AttachTool: 807 + position·9 + slot |
| 1347–1886 | Evolve: 1347 + position·9 + slot |
| 1887–1950 | ChooseCard(position in `choices`): 1887 + position |

A position in `hand` is the first occurrence of the card in the sorted hand. Legal actions are
deduplicated by card, so two copies of a card in the hand give one action, and the encoding is a
one-to-one map on the legal actions. To decode an index, take the legal action whose code equals
it; if there is none, the index is illegal. `Game.action_name(i)` and `Game.legal_action_names()`
give readable labels.

## Python API

```python
import pkm_engine as pe

g = pe.Game(deck_a_text, deck_b_text, seed=0, record=False)  # ValueError lists the deck problems
g.decision_player()                     # 0 or 1
g.legal_actions()                       # list[int]
g.action_mask()                         # np.ndarray[bool], shape (1951,)
g.action_name(i); g.legal_action_names()
g.step(i)                               # ValueError for an illegal index; the game is unchanged
g.is_over(); g.result()                 # None while running, 0 / 1 for the winner, -1 for a tie
g.turn(); g.observe(player); g.clone(); g.clone_many(n)
g.determinize(player, seed)             # search: deal again what player cannot see (below)
g.attack_blockers(player)               # [(attack name, why it can't be used now or None)] of the Active
g.view_json(player)                     # the hidden-information view the browser table uses
g.replay_json(); g.cards_json()         # need record=True

env = pe.VecEnv(decks, num_envs=1024, seed=0, opponent="self", skip_forced=True)
batch = env.reset()
batch = env.step(actions)               # one action index per env
env.set_decks(decks); env.num_envs
env = pe.VecEnv.from_games(games, skip_forced=True)   # env i plays on from a clone of games[i]

pe.ENCODING_VERSION, pe.ACTION_SPACE_SIZE, pe.NUM_CARD_TOKENS   # 7, 1951, vocabulary size
pe.card_names()                         # name of every token
pe.deck_cards(deck_text)                # card ids of a deck list
pe.card_data_json()                     # data/cards.json compiled in; Special Energy `provides` filled from the rules
```

`pe.deck_cards(text)` and the observation key `deck_cards` share a name but are unrelated.

`VecEnv`:

- `decks` is one `(deck_a_text, deck_b_text)` tuple or a list of them. Game g of env i plays pair
  `(g·N + i) mod len(decks)`, where N is `num_envs`. `set_decks` replaces the pairs from each env's
  next game on (and for `reset`); running games continue.
- `step` runs in Rust without the GIL (rayon). The arrays reach numpy without copying and are new
  on every call.
- A batch holds the observation keys with a leading dimension N, plus `mask` (N, 1951) bool,
  `player` (N,) int32, `reward` (N, 2) float32, `done` (N,) bool and `truncated` (N,) bool.
- `player[i]` is the seat whose decision the row is for, not the seat that just acted;
  `reward[i, s]` belongs to seat s.
- When a game ends, `done[i]` is true, `reward[i]` is [+1, -1], [-1, +1] or [0, 0], and the
  observation in that row already belongs to the next game (auto-reset). With `opponent="self"`,
  close the last transition of BOTH seats with their rewards.
- `truncated[i]` (only together with `done[i]`) marks a tie by the turn or action limit
  (`MAX_TURNS` 200, `MAX_ACTIONS_PER_TURN` 500), not by the rules of the game. A value estimate
  should not treat it as a real tie.
- `skip_forced=True` plays a decision with a single legal action automatically.
  `opponent="random"`: seat 1 plays uniformly random legal actions, and every row is for seat 0.
- An illegal index in any env raises `ValueError`, and no env changes.
- `reset()` starts game 0 of every env again, with the same seeds as right after construction.
- Seeds: game g of env i uses `mix(seed, g·N + i)` and the random opponent of env i uses
  `mix(seed ^ 0x9E3779B97F4A7C15, i)`, with `mix(a, b) = splitmix64(a ^ splitmix64(b))`, so runs
  with different seeds do not repeat each other's games.

Search:

- `g.determinize(player, seed)` deals again, from `seed`, what `player` cannot see: the opponent's
  hand, deck and face-down Prize cards are shuffled together, and so are `player`'s deck and
  face-down Prize cards. Every zone keeps its size. Kept where they are: `player`'s hand, the top of
  their deck they know (`deck_top`, `deck_top_2` and deeper), both players' face-up Prize cards
  (Team Rocket's Bother-Bot, Crescent Purge), and what their open decision shows (their whole deck
  in a search, the top cards they look at, the opponent's revealed hand). The opponent's face-down
  card (the Pokémon Tyme names, known only by its name) may change places with any card of that
  name among the opponent's hidden cards (never a face-up Prize card). When `player` decides now, the
  decision keeps its legal actions and `player`'s observation does not change. The game's random
  generator is seeded again too, so coin flips and shuffles to come are not the real ones.
  `ValueError` in turn 0 (the setup is face down), for a finished game, or for a player other than
  0 or 1. Cards seen earlier and hidden again (a hand revealed in an earlier decision) are dealt
  again.
- `VecEnv.from_games(games, skip_forced=True)`: env i starts from a clone of `games[i]`, with the
  batch of `opponent="self"`. `reset()` returns the batch of these positions without playing
  anything, not even a forced move. A finished game stays finished: `done[i]` stays true,
  `reward[i]` and `truncated[i]` keep its result in every later batch, `mask[i]` allows every
  index, and `step` ignores the action of env i; no new game starts. `set_decks` raises
  `ValueError`.
