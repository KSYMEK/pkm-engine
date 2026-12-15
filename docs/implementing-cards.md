# Implementing card effects in pkm-engine

A card plays only if every text on it has a program (a card without one never plays as "vanilla").
Programs are data in `src/effects/` (one file per card kind); `src/rules/effect/` runs them (the
family table is in the `//!` of `src/rules/effect/mod.rs`). Read the project rules in
[CONTRIBUTING.md](../CONTRIBUTING.md) and the test layout in [TESTING.md](../TESTING.md) first.

## 1. Find the missing text

```bash
cargo run -- status                      # all Standard: "12 cards | <text, 80 chars>", most useful first
cargo run -- status decks/meta/X.txt     # one deck: OK, or the cards still missing
```

The last line is `implemented X / Y legal cards`. Start with the top rows (they unlock the most cards)
or with the texts of the deck you want to support.

## 2. Add the entry to the file of the card's kind in `src/effects/` (`trainers.rs`, `stadiums.rs`, `tools.rs`, `energy.rs`, `abilities.rs`, `attacks.rs`)

- Keys of the `EFFECTS` map are `(EXACT normalized text from data/cards.json, is it an attack)`: the
  same words may mean one thing on a Trainer and another as an attack. Copy the text from the data
  (`grep -o '"text": "[^"]*"' data/cards.json | grep 'part of the text'`, or `cargo run -- status
  --cards`), never retype it. Never edit `data/cards.json` by hand (use `scripts/fetch_cards.py`).
- Add an entry inside the file's `add_all(m: &mut Table)` with `add(m, "<test>", text, program)`:
  `<test>` names the test in `tests/rules/` that checks it (`every_program_names_an_existing_test`).
- An attack text of a common shape gets its program from a template in `src/templates/` (the family file of the text's shape; `template_key` and the family chain are in `mod.rs`):
  `template_key` turns numbers into `#`, "<Type> Energy" into "% Energy" and the attack's own name
  into `@`; one `match` arm per key returns `(test, program)` and checks its parameters (an arm
  that only knows "1" matches `[1]`). The table applies templates once, when it is built. Test a
  new template with two cards whose numbers differ.
- Pick the constructor: `play(vec![..])` for Items, Supporters and Stadiums, `attack(vec![..])` for
  an attack text, `ability(Trigger::Activated {..} | Trigger::OnBenchFromHand {..}, vec![..])` for an
  Ability (`Trigger::OnMove { .. }` for "when this Pokémon moves" Abilities). The trigger must fit where the
  text is printed, or `is_implemented` rejects the card.
  Also supported: `ability(trigger, ops)` on a Pokémon Tool (e.g. Lucky Helmet with
  `Trigger::OnDamagedActive`), `passive_rule(passive, ops)` for a Tool or Stadium that only needs an
  engine hook, `special_energy(provides, trigger, ops)`, `stadium_action(..)` (a Stadium with a once-per-turn action, `UseStadium`), and
  passive Abilities/Tools/Energy via `Trigger::Passive(..)` with the hook in `src/rules/passive.rs`.
- An attack program is: pre-damage ops (bonus ops `BonusDamage`, `FlipUntilTailsBonus`,
  `Times`, `BonusPer`, `MayDiscardEnergyFromMine`, `MayDiscardEnergyForBonus`, `MayDiscardEnergyThis`,
  `DiscardTopTimes`, `AddDamage`, `RevealFromHand`, `RevealTopTimes`, `RevealBottomTimes`, `PlaceOwnCountersForDamage`, `TimesToBonus`,
  `MayDiscardStadiumBonus`, `MayDiscardHandForBonus`, `FlipPerTails`, `FlipBonusByHeads`,
  `MayDiscardEnergyMineUpTo`, `DiscardTopBothForBonus`; also `FlipOrStop`, `Gust`, `OppChoosesNewActive`,
  `CantUseIf` / `CantUseUnless`, and an `AttachAny` the text puts before the damage), then
  exactly ONE `Op::AttackDamage`, then the rest (no bonus op). The test
  `attack_programs_deal_damage_once` enforces it. Attack damage goes only through
  `deal_attack_damage`, never straight to the HP.
- A text where "your opponent chooses" decides who answers: the decider is `chooser()`, not always the
  frame owner (Bounce Back). Sides in the observation are relative to the decider.
- Leading `Op::Require(Cond::..)` are play conditions, checked before the effect starts. A `Require`
  after another op is rejected by the test `every_key_is_a_card_text_and_requires_lead`.
- Put a comment with the card name above the text, like the existing entries.

Example (Boss's Orders):

```rust
// Boss's Orders
add(
    m,
    "boss_orders_gusts_chosen_bench",
    "Switch in 1 of your opponent's Benched Pokémon to the Active Spot.",
    play(vec![Op::Require(Cond::OppHasBench), Op::Gust]),
);
```

## 3. When a new `Op` is needed

Compose existing ops first (`Search`, `Draw`, `DamageTo`, `PlaceCounters`, `Inflict`, ...). Add an
`Op` (or `Cond`, `Filter`, `Target`) only when no combination expresses the text:

1. Add the variant in `src/effects/mod.rs` (plain enum, `Copy`; no closures).
2. Decide whether the op asks the player to choose: `choice_kind()` in `src/effects/mod.rs` is the ONE
   list of choice ops (its `match` has no `_` arm, so the compiler makes you pick). A choice op maps
   to a `PromptKind` (append a new kind at the END: its number is part of the observation contract,
   `decision[2]`; add it to the const assert in `src/observe.rs` and the table in
   `docs/interface.md`, and bump `ENCODING_VERSION`). `is_choice()` in `src/rules/effect/mod.rs` reads that list;
   `run()` pauses on a choice op and runs every other op at once.
3. An op without a choice: an arm in the family's `execute()` (`src/rules/effect/<family>.rs`, see the table in `src/rules/effect/mod.rs`'s `//!`) plus its variant in the `execute` dispatcher arm of that family.
4. A choice op: an arm in the family's `options()` (the legal actions of the decision; empty = the op is done and
   `run()` moves on), an arm in the family's `apply()` (what happens when the chosen action arrives; choices never
   reach `execute()`), and its `count` / `max` in the family's `prompt()` if it is not a single choice. Each of these needs its variant in the family's dispatcher arm in `src/rules/effect/mod.rs`
   (`options`, `apply`, `effect_prompt`); a family file has only the phases it needs.
5. Log what the opponent can see with `push_event(state, public_event(EventKind::.., player, card,
   value))`; a new `EventKind` goes at the END of the enum (const assert in `src/observe.rs`, table in
   `docs/interface.md`, `ENCODING_VERSION` bump). Private information uses `private_to`.
6. If the op moves cards around, every card must stay in exactly one zone. A card held by a frame
   lives in `EffectFrame.held` and is counted by `State::cards_of`; the fuzz tests check this.
7. A new `Cond` goes in `holds()` (`src/rules/effect/conditions.rs`). Randomness only via the game RNG; no `HashMap` iteration.

## 4. Test at the `Game` level

Put it in the file of its mechanic in `tests/rules/` (flat, no subdirectories):
Trainers: `trainer_search.rs`, `trainer_hand.rs`, `trainer_board.rs`, `trainer_deck.rs`, `trainer_energy.rs`,
`stadiums.rs`; Abilities: `abilities.rs`, `ability_deck.rs`, `ability_hand.rs`; attacks: `attack_effects.rs`,
`attack_copy.rs`, `attack_targets.rs`; Energy: `energy.rs`, `special_energy.rs`. Pattern:

```rust
let mut s = trainer_base(3); // turn 3, player 0 to act
s.players[0].hand = vec![ultra_ball(), fire, fire, charmander()];
let mut game = Game::from_state(s, 1); // build the state, then play through the API
game.step(&Action::PlayTrainer(ultra_ball())).unwrap();
// the decision offers these
assert_eq!(trainer_options(&game), (sorted(vec![fire, charmander()]), false));
game.step(&Action::ChooseCard(fire)).unwrap();
assert!(in_main(&game)); // no pending decision, no open effect
```

Test: the legal options, the result in the zones, the event log, that conditions block play
(`!can_play(&game, c)`), and the no-op edge cases (empty deck, no target). Use `print(set, number)` from
`pkm_engine::testing` for cards. Use `Game::from_state` and the public `Game` API, not internals.

## 5. Test hidden information when the effect reveals or looks

Candidates to choose from appear only in the DECIDING player's `choices`; private events reach only the
owner's log. Every new kind of discovery (looking at the top of the deck, searching, a hand reveal)
needs a test like `reveal_visibility` in `tests/rules/hidden_info.rs`: `game.observe(0)` vs
`game.observe(1)` for `choices` and `events`. A text containing "reveal" makes the found card public. A card
that moves from a zone both players see to a hidden one is shown to both (ruling 787): Morpeko's Select a Snack
discards its 3 cards in public and `Op::DiscardedOneToHand` puts one of them into the hand with a public ToHand;
Misty's Psyduck going on top of the deck (`ThisToDeckTop`) is a public Reveal (the opponent's `determinize` does not
keep that top card yet).
What an open decision shows its decider is listed in `effect::shown_hidden` and `deck_search_owner`, and a
face-down card it hides (Tyme's named Pokémon) in `effect::face_down`; `Game::determinize` reads all three, so a new
case adds itself there.

## 6. Quality commands (all must pass)

```bash
cargo fmt -- --check
cargo clippy --all-targets -- -D warnings
cargo clippy --all-targets --features python -- -D warnings   # PYO3_PYTHON=<absolute path to .venv python> if needed
cargo test                                                    # includes the fuzz tests (random games of the vanilla and Dragapult decks)
uv run --no-sync maturin develop --release && uv run --no-sync pytest python/tests -q
```

If a new card is part of a supported deck, add that deck to `tests/fuzz/decks.rs` and `check_bijection` in
`tests/encode.rs`.

## 7. The single paths and where a new source goes

Every rule has ONE function; a new card only adds a source to it, never a second path:

- Attack damage to the opponent: `damage::deal_attack_damage` (order: base + bonuses, Weakness and
  Resistance, then the defender's markers and shields). To your own Pokémon: `damage::deal_own_damage`.
- Healing: `effect::heal`. Special Conditions: `effect::inflict`. A turn marker: `marker::place`
  (a new kind goes at the END of `MarkerKind`; add its column in `marker::column`: the existing
  column with the same meaning, else column 28, "other markers", value 9. For a column whose value
  is not 1 / 0 (20, 22–24, 27, 29–31), also add its arm to the value match in
  `observe::fill_pokemon`, or it shows 1. A new column changes the observation and raises
  `ENCODING_VERSION`). A lasting effect on a whole team (`State` entries such as `team_takes_less`)
  shows the same way, in the column with its meaning, in `observe::fill_pokemon`.
- Does an Ability work: `passive::abilities_on`. HP: `passive::max_hp` / `knocked_out` (a new HP
  source such as Hero's Cape or Gravity Mountain goes into `max_hp`). Bench size: `passive::bench_limit`.
- A new shield or damage modifier from a Tool, Stadium or Ability: a `Passive` variant in
  `src/effects/mod.rs` plus its check in `src/rules/passive.rs`. Every defender-side modifier goes in
  `passive::damage_taken` (step 4, skipped as a whole by `Ignore::DefenderEffects`); "do N less"
  of the defending Active in `opp_deals_less` (step 2); full-HP survival in `survives` (step 6).
  "Attacks used by ... do N less damage" (`damage::deals_less`: `DealsLess` markers and `opp_deals_less`)
  cuts every damage of the attack: to the Active (step 2), to a Benched Pokémon and to the attacker's own
  side (`attack_damage::hurt_own`; rulings 158, 1822, 2345). Confusion damage is not an attack's.
  A Tool leaving play on its own: `effect::discard_tool` (it names the Tool).
  The new sources follow the same rule: `TeamPreventFrom` (Miraidon), `PreventDamageFromBurned` (Heatran),
  `TakesLessWithEnergy`, `TakesLessAtFullHp`, `TeamTakesLessWithEnergy`, `BenchTeamTakesLessNamed`,
  `BenchPreventsDamageFromFewEnergy`, Stone Palace and Ancient Bulwark are all arms of `damage_taken`.
  `Passive::IgnoresDefenderEffects` (Walking Wake ex) is not a source: `deal_attack_damage` turns it into
  `Ignore::DefenderEffects` for that attacker.
- "More" and "less" from Abilities: `passive::attack_bonus` adds `TeamDealsMoreVs`, `DealsMorePerOppPrizeTaken`
  and `DealsMoreIfSameHand` (step 2); `passive::opp_deals_less` adds `OppActiveWithToolDealsLess` (also under
  Jamming Tower, per holder anywhere in play); `passive::weakness_factor` is the one Weakness multiplier
  (`WeaknessThreeWithInPlay`, Illumise: x3 for both Actives, once however many holders).
- "This turn, attacks do N more" (Gladion's Final Battle, Premium Power Pro): `Op::TurnAttackBonus(Filter, n)`
  pushes onto `TurnFlags.attack_bonuses`; `passive::attack_bonus` adds every entry the attacker fits in damage
  step 2. A bonus never gets its own check in the damage path.
- A reaction from ANY Pokémon in play (Spiteful Swirl) adds to the same `Source::Retaliate` queue that
  `damage::react` builds (`passive::team_dark_retaliate`), so one frame and one counters event cover all holders.
- Prize cards face up: `deck::turn_prize_up`, picked by the taker in `knockout::take_prizes` (a
  `RuleStep::TakePrize` frame), kept by `determinize`. `PlayerState::prizes_up` counts the last Prize cards that
  are face up (`face_up_prizes`; the observation key `prizes`); `prizes` stays the one Prize zone, so every count
  of Prize cards is unchanged.
  `Game::set_hidden` refuses new Prize cards that don't end with the face-up ones; Redeemable Ticket
  (`Op::PrizesToDeckAndBack`) turns them all face down, and `Op::LookOppPrize` and `Op::TurnOppPrizeUp` offer only
  the face-down ones, by position (`turn_prize_up` keeps the order of the others).
- Pokémon Tools: `InPlay::tools`, oldest first. How many a Pokémon may have: `passive::tool_limit` (2 for a Pokémon
  named like a working `Passive::TwoToolsNamed` Ability of its owner, Rotom ex's Multi Adapter; else 1), asked by
  `AttachTool` and `Op::HeldToolToThis`. When the limit drops (Rotom ex leaves play or loses its Ability),
  `effect::discard_extra_tools`, called by `rules::advance_steps` once no frame or decision is open (like a Bench over
  its limit; after a Knock Out's Prize cards, before the promotions), opens a Multi Adapter frame where the owner
  discards Tools down to it (`Op::DiscardToolsToLimit`, kind 9).
  Every Tool hook reads both Tools through `passive::tool_passives`; the observation shows both (`pokemon`
  index 3 and 4).
- Texts of one shape: add a template arm in `src/templates/` first (the family file of the text's
  shape, section 2; `ability_template` for Ability texts); `status --cards` prints
  `card<TAB>kind<TAB>text` for every missing text, so you can see which shapes repeat.

```bash
cargo run -- status --cards | cut -f3 | sort | uniq -c | sort -rn | head   # most repeated missing texts
```

A new meta deck goes into `decks/meta/`, its `status` must be `OK`, and it gets mirror and
vs-Dragapult tests in `tests/fuzz/decks.rs` (and a line in one of the
`encoding_is_a_bijection_with_*_decks` tests in `tests/encode.rs`).
`pkm_engine::testing::random_deck(seed)` builds a legal deck from every implemented card; the test
`random_decks_keep_invariants` reports how many programs ran, so a new program shows up there.

## 8. Damage, shields and markers (one path each)

- **Defender step.** `damage::deal_attack_damage` calls `passive::damage_taken` exactly once, inside the
  single `if` for `Ignore::DefenderEffects | All`. Markers, the defender's Ability ("takes N less"),
  its Tools (Berries), a pinned Special Energy, team effects (`State::team_takes_less`: Iron Defender,
  Jasmine's Gaze; entries are (turn, filter, amount)), the Stadium and Bench shields all live
  there, so an attack that "isn't affected by any effects on your opponent's Active" skips every one.
  Effects that change Weakness or Resistance are not "any effects" (rulings 876 and 1020): `passive::weakness`
  reads its markers (`WeaknessIs`, `NoWeakness`) for every attack. A new defender-side source is an arm in
  `damage_taken`, plus one case in `ignore_defender_effects_skips_every_defender_source`.
- **Shields.** An op asks `blocked` / `reachable` (`src/rules/effect/targets.rs`) whether its effect
  reaches a Pokémon; `blocked` picks the check from the frame's source. Attack and Ability effects:
  `damage::shielded` (Mist Energy, Bench shields, `PreventEffectsAndAbilities`, and
  `passive::effects_prevented` for Carracosta, Milotic ex and Mega Clefable ex). Trainer effects:
  `passive::trainer_effects_prevented` (Cetitan ex, Fraxure, Antique Sail Fossil stop the opponent's
  Supporters, some also their Items), so a Trainer op on the opponent's Pokémon goes through
  `blocked` / `reachable` too. A Supporter whose effect an attack uses (`EffectFrame::by_attack`, section 10)
  is the attack's effect: attack shields stop it, and Trainer shields, which say "plays … from their hand",
  don't apply. Damage counters put by an effect: `counters_blocked` (shields and Battle Cage);
  `Cond::CountersReach(target)` asks whether any Pokémon of the target can still get them (Sinistcha ex's Re-Brew
  stops on it: no counter placed, no Energy shuffled in, ruling 1979). A new shield
  is an arm in one of these checks; never test a shield inline in an op.
  A gust or switch-out that moves nothing ends its effect, an attack's too (section 13).
- **Reactions.** Damage reactions (Spiky Energy, Shell Spikes-like Abilities) run from `damage::react`
  after the damage step. "The Attacking Pokémon" is found by `effect::attacker_slot` through
  `InPlay.attacked_turn`, so it still resolves after the attacker switched to the Bench. Use
  `Target::Attacker` in the program. A reaction program has no `Require` (guard test).
  `MarkerKind::RetaliateEqual` (Zamazenta's Strong Bash: counters equal to the damage done) and
  `Passive::NamedActiveRetaliate` (Wishiwashi, per holder) are queued in `damage::react` as well; the
  counters go through `effect::counters_blocked`. A reaction with no "in the Active Spot" in its text
  (`Trigger::OnDamaged`, Orthworm ex's Pummeling Payback) reacts on the Bench too. What the hit was is
  recorded when it is dealt (`InPlay::hit_weak`, `hit_damage`, `hit_in_active`): Adversity Policy and
  Tremendous Bomb read the attack as it was, also after the Attacking Pokémon switched out
  (https://compendium.pokegym.net/ruling/2358/); "for each Energy attached" counts when it resolves. A queued
  Ability follows its Pokémon when the attack switches it (`turn::swap_active`, Push Down).
- **Markers.** `DealsMore`, `AttackDealsMore` (damage step 2, all "more" before `DealsLess`), `TakesMore`
  (step 4, first, only when d > 0, skipped by `Ignore::DefenderEffects`), `PreventDamageUpTo` (Harden:
  the threshold is compared to the damage after attacker effects + Weakness + Resistance, AFTER every
  other defender-side increase and reduction: TakesMore/TakesLess markers, Abilities, Stadium, Tools
  incl. Berries; a prevented hit uses up no Berry). Drednaw's `PreventDamageAtLeast` ("N or more")
  compares the same final damage and is the one check after Harden, the last in `damage_taken`.
  Retaliate counters resolve after the attack (`damage::react` queues `Source::Retaliate`, like Rocky
  Helmet), so a later heal of the attacker comes first. Columns 24, 29, 30 and 28 (`Marker` values 5,
  10, 11 and 9) carry them.
- **Knock Out prizes.** `knockout::prizes_for` is the one count (ex, Mega, Tera, extra-prize
  Abilities, and the turn flags `TurnFlags.tera_extra_prize` (Briar) and `attack_extra_prize` (Unown, set by
  `Op::ExtraPrizeThisAttack` after `AttackDamage`)). Prizes of all simultaneous KOs are counted before any
  Pokémon leaves play.
  `knockout::take_prize` is the only path that takes a Prize card (Okidogi's count reads it).
  `MarkerKind::ExtraPrizes(n)` (Ribombee's Plentiful Pollen) is read there too, for any Knock Out of the marked
  Pokémon during that turn (an Ability's counters too, Cursed Blast), not at the Pokémon Checkup after it.
  `Passive::KoToHand` (Gengar) is handled in `knockout::discard_knocked_out`: its whole stack goes to the
  hand, Gastly and Haunter too (https://compendium.pokegym.net/ruling/2308/).
  `Trigger::OnKnockedOut` reactions (Maractus, Pecharunt, and a working Tool such as Amulet of Hope) are frames
  pushed by `resolve_knockouts`;
  Flygon's `Trigger::OnEvolveOrKnockedOut` is offered like `OnEvolveFromHand` and runs there like
  `OnKnockedOut { active_only: true }`; its program's leading `MayFor` asks the owner then (an offer's
  `Yes` skips it, and the gone Pokémon is never marked used).
- **The Knock Out process.** Its order is stated once, in section 13. One function per step: `resolve_knockouts`
  counts the Prize values (owed in `State::ko_prizes`), removes the Knocked Out Pokémon and pushes the reaction
  frames (`knockout::next_reactions` orders several, in a `Source::Rule` frame); `knockout::settle` (top of
  `advance_steps`, once no frame is open) takes the Prize cards, flips the Wonder Kiss coins (Togekiss) and runs
  the win check (`check_prize_win`, the only one); `knockout::promote` asks for the promotions.
- **A Knocked Out Pokémon's cards.** A reaction that takes from them is `Trigger::OnKnockedOutCards` (Heavy Baton,
  Photon Cord, Diver's Catch). `resolve_knockouts` keeps that Pokémon's cards out of the discard pile in the `held`
  of the first of its card reactions to resolve (a reaction the current player picks first takes them along,
  `knockout::apply_next_reaction`); `effect::finish` hands what the frame leaves to the next one, then to the
  discard pile. Heavy Baton and Photon Cord are not pushed when no Benched Pokémon stays in play.
- **Coin-flip survival.** A "flip a coin to stay at 10 HP" Ability (Annihilape's Durable Body) lives in
  `survives` (step 6), after Sturdy and before Survival Brace; the coin is a public event from the game RNG, so
  `deal_attack_damage` and `survives` take `rng` and flip only when the hit would be a Knock Out.
- **Coin-flip prevention.** "Flip a coin. If heads, prevent that damage" (Fezandipiti, Cinccino ex) is
  `passive::coin_prevents`, right after `damage_taken` in the same `Ignore` block; no coin when the damage is 0.
- **"This turn" protection from one kind of attacker.** `MarkerKind::SafeFromEx` (Acerola's Mischief) is a
  defender-side source: damage in `passive::damage_taken` (step 4) and attack effects in `damage::shielded`.
  It is not an attack effect, so it stays through a move to the Bench and evolving (`InPlay::end_attack_effects`)
  and ends only with its turn or a devolve.
- **Leaving play without a Knock Out.** `Op::DiscardPokemon`, `MarkerKind::DiscardAtEnd` (Jynx), a fossil
  discarded by its owner and a Bench over its limit go through `effect::discard_in_play` (the Tools first, through
  `discard_tool`): no Prize card, no Knock Out effects. `MarkerKind::CountersAtEnd` (Glaceon) puts its
  counters in `marker::knock_out_at_end`; a Knock Out from them comes at the Checkup. Health and HP:
  `Passive::TeamHpPlus` and `HpWithEnergy` are arms of `max_hp`.
- **`KnockOut`, `KnockOutChosen`, `KnockOutEachHpAtMost` and `WinGame`.** Damage becomes max HP, the KO resolves after
  the frame; not "damage from an attack" (no `hit_by_attack`, Sturdy, Survival Brace). A protected Pokémon stays.
  `Cond::OppActiveKnockedOut` is the one check "if that Pokémon is Knocked Out" after `AttackDamage`. `WinGame` clears the
  frames and decisions.

## 9. Energy (one path each)

- **Energy in units.** Attached Energy is counted in units (`energy::card_units`): Basic Grass under Meganium's
  Wild Growth is 2, Prism / Neo Upper / Luminous / Legacy can pay any type, Ignition is 3 Colorless on an
  Evolution, Team Rocket's Energy is Psychic + Darkness twice. Costs, counts and retreat read `energy::units`,
  `energy::count` and `energy::can_pay` and NEVER `mon.energy.len()` (that counts cards). A fixed or per-heads
  "discard / move / shuffle / put into the hand N Energy" counts units too (section 13); only "up to N" and "for
  each card" count cards. Units depend on the board and are recomputed on every decision; never cache them.
  Anything that changes units (`changes_units`) must be covered by `units_follow_the_board`.
- **Filters on attached Energy.** "a Grass Energy", "all Lightning Energy" on a Pokémon in play: always
  `energy::attached_fits` (in `src/rules/effect/` through `has_energy`, `energy_of`, `slots_with_energy`), never
  `fits(filter, e)` on `mon.energy`. A type filter reads the units' mask, so Prism on a Basic IS a Grass Energy.
- **Attaching from the hand.** Every Energy card attached from the hand, as the turn's attachment or by an
  effect, goes through `effect::attach_from_hand` (the opponent's Gnawing Curse puts its counters there, and so
  does `MarkerKind::HandAttachCounters` (Pachirisu's Mega Static, an attack effect); `Passive::HealOnHandAttach`
  (Magearna) heals there too). Counters from the Ability are checked as an Ability, the marker's as an attack
  effect (`effect::counters_blocked_by`).
  Whether a Pokémon may get Energy from the hand at all is `energy::hand_attach_blocked`
  (`MarkerKind::NoEnergyFromHand`, Glimmora), which `attach_from_hand` itself enforces (the card stays in the
  hand). The offers (the turn's attachment in `turn.rs`, `AttachFromHand` / `AttachAny` from the hand) go
  through it and `open_to_hand_energy`: a Trainer or an Ability whose every target is stopped is used and does
  nothing, and an Ability's "If you attached Energy in this way" steps don't run (Teal Dance; `effect::run`).
  See section 13 for blocked effects and the engine guard for unlimited Abilities.
  An attack's "this Pokémon" (`Target::This`) is the attacking Pokémon wherever it is now (`effect::this_slot`,
  by `attacked_turn`): Kilowattrel ex's Return Charge switches first, as printed, then attaches to it on the Bench.
  Ops (`this_slot`) and conditions (`this_pokemon`) find it through the same `effect::source_slot`; a few
  attack ops still read the Active Spot (`DiscardAllEnergyThis`, `DiscardAllThis`, `EnergyThisTo`, Metallic
  Hammer, Boomerang Energy), because no attack moves its Pokémon before them.
- **Attaching and sweeping.** Whether a card may be attached: `energy::can_attach`. Every attach and move option
  of an effect (`attach::fits_on`; Zinnia's Trust in `board.rs`) leaves out a Pokémon the card may not go onto,
  and a card that may go nowhere: Team Rocket's Energy only onto a Team Rocket's Pokémon. With no card that may
  go, a Trainer or an Ability is not playable: its `Require` counts only cards that fit
  (`Cond::BenchEnergyFitsActive` for N's Plan, `Cond::HandEnergyFitsActive` for Larry's Komala). Energy that sits
  on a Pokémon that stopped taking it is discarded by `energy::sweep` at the end of every `apply` and `advance`.
  `HeldAttachTo` (all held cards onto one Pokémon) is only for Basic Energy; a search that may find any Energy
  card attaches through `AttachAny` (Send Flowers, Azurill); Ignition goes in `energy::end_of_turn`, before
  Pokémon Checkup.
- **Legacy Energy** is spent at the first Knock Out of its holder by damage from an attack, even when the cut
  removes nothing (`State.legacy_used`, once per player per game; of several holders, the first in slot order).

## 10. Attacks, Retreat and Pokémon Checkup (one path each)

- **Which attack.** In the Main phase `Attack(n)` indexes `attack::attack_list` (the Active's own attacks, then
  the attacks printed on each working Tool such as Mega Rayquaza Cap (`Passive::ToolAttack`; a Technical Machine,
  `Passive::ToolAttackUntilEndOfTurn`; Core Memory only for its named holder, `Passive::ToolAttackFor`; two copies of
  one Tool give it once), then
  borrowed ones such as Relicanth's), not just the top card's list. An attack printed on a Tool needs its program like any other.
  Evolving is allowed only through `passive::evolve_window`; an Ability that evolves early is one arm of
  `passive::evolves_early` (Eevee's, Luxio's Fighting Roar). Evolving a Pokémon ex by name through an
  Ability (Eevee ex's Rainbow DNA) is `passive::rainbow_dna`, asked only by the Evolve action, never by
  `evolves_onto`. A healing source that must not work on the
  Active (Yveltal's Life-Locked) is a block inside `effect::heal`; Checkup heals (Snorlax) go through it too.
  It is another effect, not the game state: `Cond::HasHealTarget` asks only for damage (`targets::hurt_slots`),
  so a heal card under it is played and heals nothing (Jumbo Ice Cream; section 13).
  `MarkerKind::KnockOutAtEnd` (Slow Crunch) is applied by `marker::knock_out_at_end` at the end of the turn;
  the Checkup heal skips a Pokémon that carries it.
- **Ending an attack and attacking again.** Every attack ends in `attack::end_attack`; Festival Lead's second
  attack is `attack::attack_again`, which offers a second Main decision only if an attack is legal
  (never a Main decision with only `EndTurn`). `TurnFlags.attacks` counts tries, 0..=2, a try a coin stopped too
  (`InPlay::tried_turn`); there is no Checkup between attacks.
- **Moving to the Active Spot.** `InPlay.to_active_turn` is set only in `turn::swap_active` and
  `knockout::apply_promote` (retreat, Switch effects, gusts and promotions all go through them), and cleared only
  by `turn::evolve` (the move was the old card's); never write it elsewhere. `Cond::ThisMovedToActiveThisTurn`
  reads it. Both call `turn::after_swap`, the one hook of a move:
  during the mover's turn it runs the opponent's "your opponent's Active Pokémon moves to the Bench" Abilities
  (Team Rocket's Dugtrio, Magcargo) at once and notes each `Trigger::OnMove` Ability the move triggers
  (`InPlay::move_offer`). `turn::offer_on_move`, called from `rules::advance` once no frame or decision is
  open, offers them, so never in the middle of the Switch, Prime Catcher or retreat that moved the Pokémon:
  one with `Yes` / `Done`, several in one decision (`PromptKind::ChooseNextEffect`, a `Source::Rule` frame)
  where the owner picks the next one, or `Done` for none.
- **"Can't attack" Abilities.** Power Saver and Restricted Activation give their reason through
  `passive::attack_forbidden` in `attack::guard`, which both `legal_actions` and `attack_blockers` use.
- **Retreat Cost.** One function, `passive::retreat_cost(state, player, slot)`: printed + "more" - "less", "has no
  Retreat Cost" wins, Toedscruel/Zoroark/Ariados/Gravity Gemstone/Magnetic Metal Energy/Archaludon included. Attacks
  that read a Retreat Cost call it too.
- **Attack costs.** Effects on the cost of a Pokémon's attacks change any attack it uses: its own, one printed on a
  Tool (Mega Rayquaza Cap) and one borrowed from the Bench (Memory Helix) alike (ruling 1799). Sparkling
  Crystal's 1-Energy discount is applied last in `attack_cost`. Abilities that change a cost
  (`OppBasicAttacksCostMore`, `ColorlessLessPerOppBench`, `IgnoreColorlessIfOppHand`) are arms of `attack_cost`;
  the ones for one named attack (`AttackCostWithTera`, `NoCostIfSameHand`) are in `passive::ability_cost`.
- **Self-Knock Out Abilities.** Whether Dusclops / Dusknoir may use their Ability is decided once, in
  `turn::ability_actions`, through `passive::self_ko_blocked` (Psyduck's Damp, either player); an Ability
  Damp takes away is not offered (Damp says it can't be used; that is not a block, see section 13).
- **Special Conditions from Abilities.** Can a Pokémon get a condition: `passive::immune_to`. Extra damage at
  Pokémon Checkup (Pecharunt, Magmortar, Perilous Jungle, Snorlax's heal): `passive::checkup_extra`, one pass that
  runs before the Poison/Burn loop. A Knock Out at Checkup is between turns: not "during your opponent's last turn".
  Damage counters put on every Pokémon with an Ability (Froslass's Freezing Shroud) are `checkup::freezing_shroud`,
  after those extras; "has an Ability" is `passive::has_working_ability`, one definition, shared with Law of the Underworld; Battle Cage stops the opponent's holders' counters on a Benched Pokémon.
- **End of the turn.** A Tool with `Trigger::EndOfTurnActive` (Powerglass) runs from `effect::end_of_turn_tool`
  when the turn ends (after an attack or `EndTurn`), before Pokémon Checkup, while its holder is Active, each such
  Tool once per turn; two such Tools on one Pokémon run one after the other, in the order attached
  (`TurnFlags::end_of_turn_tools`).
- **Locks and costs from attacks.** `Op::LockStadiumsNextTurn` / `Op::LockEvolveNextTurn` /
  `Op::LockSupportersNextTurn` set `State::stadium_lock_turn` / `evolve_lock_turn` / `supporter_lock_turn`
  (checked in `turn::can_play_trainer`, the Evolve
  actions and `Cond::RareCandyTarget`; `global` 25–27). `MarkerKind::AttackAndRetreatCostMore` is read by
  `passive::attack_cost` and `passive::retreat_cost` (a card that prints it clears
  `Absent::retreat_sources`); `Op::NoCostWhenAffected` empties an attack's cost in `passive::attack_cost`; `Op::CostIfDamaged(t)` makes it `[t]` while the attacker has damage counters.
  `Count::OppPrizesTakenLastTurn` reads `State::prizes_taken_last`, set in `turn::close_turn`.
- **A coin on every Trainer.** `Op::TrainerCoinNextTurn` (Seismitoad) sets `State::trainer_coin_turn`; `turn::apply` asks
  `trainer_coin_stops` before a `PlayTrainer`, `AttachTool` or fossil `PlayBasic`: tails discards the card (both halves of a
  Legendary Stadium) and nothing else happens; the card was not played, so the turn's Supporter / Stadium is not used up
  and another one may be tried, with its own coin (`global` 28).
- **End-of-turn discards and next-turn locks.** `turn::end_of_turn_discards` (from `close_turn`) discards a
  Technical Machine (`Passive::ToolAttackUntilEndOfTurn`) and the hand `Op::DiscardHandAtEnd` asked for
  (`TurnFlags::discard_hand_at_end`). `Op::LockPoisonedRetreatNextTurn` sets `State::poison_retreat_lock_turn`
  (checked where `Retreat` is listed; column 21 of a Poisoned Pokémon). `Op::NamedExtraPrize` sets `TurnFlags::named_extra_prize`
  (read by `knockout::prizes_for` beside `tera_extra_prize`). `Passive::StadiumReplaces` (Ange Floette) changes
  the Stadium play rule in `turn::can_play_trainer` and adds HP in `passive::max_hp`; `Passive::ConfusionStaysOnEvolve`
  (Dizzying Valley) is read by `passive::keeps_confusion` in `turn::end_conditions_on_stage_change`.
- **Weakness and lasting markers.** `MarkerKind::WeaknessIs(t)` (Pikachu's Overwriting Bolt, one marker per turn) replaces the
  printed Weakness in `passive::weakness`; like `NoWeakness`, it changes Weakness, so `Ignore::DefenderEffects` keeps
  it (stated once, in the **Defender step** of section 8). A marker
  with `marker::FOREVER` as its turn (Blaze Blitz's `Op::LockThisAttackUntilLeaves`) applies every turn and ends only
  with `InPlay::end_attack_effects` (the Pokémon left the Active Spot or evolved).
- **Team attack locks and hand-attach markers.** (`Passive::CantAttackWithoutOppEx` and `AttacksOnFirstTurn` are
  `attack_forbidden` / `attack::blocker` too.) `Op::TeamAttackLock { opp, max_energy }` pushes onto
  `State::attack_locks` (turn, most Energy units); `passive::attack_forbidden` (so `legal_actions` and
  `attack_blockers`) refuses every Pokémon of that player at or under the limit, new ones too (column
  19). `MarkerKind::NoEnergyFromHand` is read only by `energy::hand_attach_blocked` (section 9).
  `MarkerKind::HandAttachCounters(n)` puts its counters in `effect::attach_from_hand`, and
  `HandAttachEndsTurn` ends the turn there. `AttackFlipBoth` is two coins in `attack::begin_attack`.
- **Torment.** `Op::LockOppAttack` asks the attacker (kind 25, answered with `Attack(i)`, public); the marker
  `CantUseAttack` ends when that Pokémon leaves the Active Spot or evolves. A shield (Mist Energy) skips the question.
- **An attack's own "can't be used".** `Op::CantUseIf(conds)` runs as nothing; `attack::blocker` (and a copy's
  choice, `attack_damage::locked_attack`) refuses the attack while every condition holds;
  `Op::CantUseUnless(conds)` refuses it unless every condition holds (Moomoo Rolling, Slowing Perfume). Every attack, copied
  ones and ones a coin then stops, logs its Attack event once through `attack::log_attack`. An attack is used only once
  its coins (`AttackFlip`, `AttackFlipBoth`, Confusion) passed, and only the attack the Pokémon itself used counts,
  never one it copied (copying Chaos Crawler is using the copying attack). `attack::begin_attack` then records it:
  its name in `TurnFlags::attack_names` (`turn::close_turn` moves them to `State::attack_names_last`,
  `Cond::UsedAttackLastTurn`: "1 of your Pokémon used"), (turn, name) in `InPlay::used_attacks`
  (`Cond::ThisUsedAttackLastTurn`: "this Pokémon used", that Pokémon only, cleared when it evolves or devolves)
  and its top card in `TurnFlags::attacker` (`State::attacker_last`, `Cond::OtherAttackedLastTurn`: also a
  Pokémon that left play since). None is observed.
- **Using another card's effect.** An attack that uses another attack or a Supporter's effect "as this attack"
  (Seek Inspiration, Memory Helix, Haughty Order, Supernatural Shapeshifter, Look-Alike Show) calls
  `effect::use_effect`: the attack's frame moves past the op and the other program runs in a frame of the attacker
  above it; when that frame ends, the attack goes on where it left off, and only the outermost attack ends the attack
  (`effect::finish`; Knock Outs wait for it). An attack that copies an attack may be copied too and copies by its
  own text. Engine guard, not a rule: a copying op nested `attack_damage::MAX_COPIES` (3) deep does nothing, so a
  chain always ends. A copy is refused only by the copied attack's own text or a missing program
  (`attack_damage::locked_attack`); a lock on the copier (`CantUseAttack`) does not count. Whether a Supporter's
  effect can be used is `effect::can_use_trainer` (its `Require`s as when played from the hand); the card stays
  where it is and is not the turn's Supporter. Such a frame has `EffectFrame::by_attack` (not observed), which the
  shields read (section 8).
  An effect that ends the game closes every frame with `effect::close_frames` (held cards go to their owners'
  discard piles).

## 11. Hands, Tools, evolving and modes (one path each)

- **Playing cards from the hand.** Whether the opponent's Ability bars a card: `passive::hand_locked`
  (`Passive::OppNoPlay`: Items, Stadiums, Pokémon with an Ability). It covers `PlayBasic`, Evolve, Rare Candy
  (`effect::candy_slots`) and Stadiums, so a new way to play a card from the hand asks it too. Rhyperior's
  Wide Wall (`Passive::SupporterEffectsPrevented`) is an arm of `passive::trainer_effects_prevented`, the
  Trainer shield of section 8.
- **Hand effects.** The opponent's revealed hand is the public `Reveal`; the effect's owner picks with
  `ChooseFromOppHand` (kind 23); `FromOppHand`'s `Dest::DeckShuffle` shuffles the card into their deck (Watchog).
  "Your opponent discards" is `OppDiscardsFromHand` (kind 24): the
  OPPONENT decides and only they see the `choices`. Test it with `observe(0)` vs `observe(1)`.
- **Hand locks.** "Your opponent can't play Items or Tools from their hand" (Oceanic Curse) is
  `passive::hand_locked`, the one gate asked by `turn::can_play_trainer`, the fossil's `PlayBasic` and `AttachTool`.
- **Tools.** Whether a Tool works: `passive::tool_passives(state, mon)`, one entry per Tool (off under Jamming
  Tower; an ACE Nullifier still blocks because the Tool is attached). A Tool leaving play: `effect::discard_tool`.
  An op that picks a Pokémon to take a Tool from asks which one (`ChooseCard`) when it has two.
  A Tool-hook test must also check it is off under Jamming Tower. An Ability's own "has X attached"
  condition reads `mon.tools` and still holds under Jamming Tower (Iron Treads' Dual Core, like ACE
  Nullifier): it is the Ability's condition, not the Tool's effect.
- **Flipping an attack's coins again.** Backtrack Badge asks in `effect::offer_reflip`, right after a coin op of an
  attack frame (`attack_damage::frame_coins`, `FlipBranch`, and `DamageFlipEach` / `DamageToFlips`, which flip every
  coin before any damage: `attack_damage::flip_then_damage`); `Yes` puts back the frame's `CoinStart` (pc, stopped,
  bonus, times, mode_end) and flips again, once per turn (`TurnFlags::coins_reflipped`, not observed).
- **Devolving.** `Op::DevolveToHand` and `Op::DevolveChosenToHand` (Espeon, Archeops) move the top card of
  the stack to its owner's hand through `evolve::top_to_hand`; the Pokémon keeps damage, Energy and Tools
  (what ends: "What ends on an evolve or devolve" below).
  `Passive::EvolveEarlyWithInPlay` (Shelmet) is an arm of `passive::evolves_early`, read by `evolve_window`.
  `Op::EvolveThisSkipFromDeck` and `EvolveFromDeck` end in `turn::evolve`.
- **Evolving.** Every evolution (Evolve action, Rare Candy, from the deck) goes through
  `turn::evolve`; it ends what the next item says and offers `OnEvolveFromHand` Abilities. A card an effect puts
  onto the Pokémon from the hand (Phantump's Spiteful Evolution, `Op::EvolveThisFromHand`) is played from the hand
  too: `from_hand` is true, so Team Rocket's Ampharos's counters and those Abilities apply, and a hand lock
  (Potent Glare) keeps a card out of its options; with none left nothing evolves and "If you do" stops.
- **What ends on an evolve or devolve.** Every evolve and devolve path (`turn::evolve`, `Op::Devolve`,
  `Op::DevolveOpp`, `Op::DevolveToHand`, `Op::DevolveChosenToHand`, and any new devolve op) calls
  `turn::end_conditions_on_stage_change` once its top
  card changed, never `InPlay::clear_conditions` or `end_attack_effects` itself: Special Conditions end, the
  attacks it used are forgotten (`InPlay::used_attacks`: it is a new Pokémon), evolving keeps a Trainer's
  protection (`SafeFromEx`), devolving ends every marker, and a Confused Pokémon stays Confused under Dizzying
  Valley, with its Confusion damage counters. Poison and Confusion end only through `InPlay::set_poisoned` /
  `set_rotation` (`recover_all` calls them), which drop the damage counters `Op::ConditionCounters` set
  (`InPlay::poison_counters` / `confusion_counters`, columns 32 / 33). A plain Poison or Confusion on a Pokémon
  that already has it replaces it: `effect::inflict` drops the counters (rulings 1044, 2014); Pecharunt's extra
  Poison counters are its own and stay.
- **Moving any amount of Energy.** `Op::MoveEnergyAny(filter)` (Delcatty, Forretress; kind 17, Pokémon, card,
  Pokémon; `Done` only while picking the source, the destination has none) ends by itself after as many
  moves as the owner has matching Energy cards, so an agent can't shuffle the same card back and forth
  until the action limit. `Op::TimesToBonus(n)` turns the
  count of a `DiscardUpTo` into `n` more damage each without multiplying the printed damage.
- **Their hand to their deck / discard.** `Op::OppHandToDeck(n)` (Banette; kind 24): THEY pick exactly `n` cards (their whole hand if
  fewer; no `Done`), which go into their deck with no event and are shuffled after the last one. `Op::OppHandDiscardAll(filter)`
  (Rotom's Crushing Pulse) discards every matching card at once, a public Discard each; it reveals nothing, so a text that shows the
  hand first puts its own `RevealHand(Opp)` before it.
- **The opponent decides in the middle of a card.** Tyme's `Op::TymeGuess`: the owner names a Pokémon of their hand
  (kind 16); it waits face down in `held` and its Reveal carries the first card with that name, so only the name is
  public; then `chooser` gives the guess (kind 22, `ChooseNumber(hp / 10)`) to the opponent. Delibird's
  `Op::OppAttachFromHand`: the opponent attaches from their own hand (kind 20, sides seen from them), with `Done`
  offered even when no card passes, so the decision does not show what their hand holds.
- **Coins that count tails.** `Op::FlipPerTails(count)` (Hypno): the opponent flips one coin per `count`, `times` = tails.
- **Taking Prize cards.** `Op::TakePrizes(n)` goes through `knockout::take_prizes`, the helper Knock Outs use (as many as remain, one
  public Prizes event of value `n`); `AskOppPrizes` and Wonder Kiss's coin Prize use the same path. The effect goes
  on; the win check (`knockout::settle`) comes once no frame is open.
- **Moving damage counters.** `Op::MoveCounters` does nothing while an Ability with
  `Passive::CountersCantMove` (Patrat) is in play: a Trainer or an Ability whose only effect it is is used and
  does nothing (section 13). The check is `passive::counters_cant_move`, called from the counters executor and
  from `can_start` (the engine guard of section 13).
- **From play into the hand.** `passive::in_play_to_hand_locked(state, player)` (Milotic's
  `Passive::OppInPlayNoHand`) is the one check of every path that puts a Pokémon in play or its attached
  cards into its owner's hand: Scoop Up, `ReturnThisToHand`, devolving into the hand, Energy to the hand
  (`EnergyToHand`, `EnergyThisTo(Hand)`, `EnergyToHandFrom`, `OppEnergyToHand`, Wally's Compassion), Diver's
  Catch and Infinite Shadow. A Trainer or an Ability that would do so is used and does nothing (Scoop Up
  Cyclone, Strange Timepiece, Chill Teaser Toy, Archeops, Dustox; ruling 2129, section 13).
  `effect::to_locked_hand` (the ops a `MayFor` covers today): a `MayFor` with no bonus covering one is not asked
  and skips its ops (Crobat ex keeps its cards); one with a bonus is asked, and `Yes` gives the damage while the
  cards stay (Ninja Spinner, ruling 2370). Nitro Fire and Boomerang Energy come back from the discard pile, so
  they are not stopped.
- **Entering play.** `passive::may_enter_play(card, by)` is the one check of every way a card is put into
  play: setup and the mulligan (`setup::is_basic`), `PlayBasic`, evolving (`turn::evolves_onto`, the Evolve
  action, Rare Candy, Pidove), and effects that put a card onto a Bench or in place of a Pokémon
  (`deck::may_put`: `Search`, `HeldSearch`, `HeldBasicsToOppBench`, `FromOppHand`; `SwapWithDiscard`).
  Palafin ex (`Passive::OnlyFromEffect`) passes only for the Ability it names.
- **Milling the opponent.** `Op::MillOpp` discards through `deck::mill_opp_top`, the one path for "your opponent
  discards cards from your deck": a Pokémon with `Passive::MillBack(n)` (Ferrothorn) discarded that way in the
  miller's turn makes the miller discard its top `n` cards (not Flygon's mill after a Knock Out, in its owner's
  opponent's turn). Other discards from the deck do not trigger it.
- **Looking at the bottom of the deck.** `Op::LookBottom(n)` is `LookTop` from the other end (private reveal,
  cards go to `held`).
- **"Choose 1".** `Op::ChooseMode` (kind 22, answered with `ChooseNumber(i)`): list the modes in the
  op; a mode that would do nothing is not offered. The chosen mode is an ordinary program step.
  "Choose 1 or both" is `Op::ChooseOneOrBoth` before its two ops: 0, 1, or 2 for both.
- **Fossils and Trainers with an Ability (rule 6).** An Antique fossil is a Trainer card that plays
  as a Basic Pokémon (`passive::fossil_hp`, `passive::types` = Colorless in play, `PlayBasic`;
  `UseAbility` index 1 discards it from play). `is_implemented` checks a Trainer's Ability too:
  a fossil whose Ability has no program must not play (`fossil_abilities_must_have_programs`).
- **Types of a Pokémon in play.** `passive::types(state, mon)` is the one type check: the printed types,
  or those of `Passive::IsTypes` (Carbink, Scovillain ex) and `Passive::IsTypesWithTool(tool, types)` (Iron
  Treads) while the Ability works (`abilities_on`: Legendary Pyroduct and Initialization turn them off); never
  `top().types`. A Pokémon outside `state` has its printed types; Watchtower reads the printed types (reading
  derived ones would recurse). `passive::fits_mon(state, f, mon)` is the filter check for a Pokémon in play:
  type filters, compound ones included, read `types`.
- **Printed data quirks** are fixed in `scripts/fetch_cards.py`, never in `data/cards.json`.
- **Two-half Legendary Stadiums.** Each half is its own card (`CardDef.half`, split by printing in
  `scripts/fetch_cards.py`). Only the left half is played, with a right half of the same Stadium from the hand
  (`cards::other_half`); the Stadium in play is the left half, and `turn::stadium_to_discard` sends both halves to
  the discard pile.

## 12. Templates, op families and counts

- **Literal entries and templates.** A text with a literal entry in `src/effects/` is skipped by the
  templates: the literal entry wins.
- **Templates.** The arms live in the family files of `src/templates/`. `templates::template` tries the
  families one after another (`deck_hand`, `coins`, ...); no key is in two families, and
  `template_arms_are_reached` catches an arm that another arm hides.
- **Ops.** Each op belongs to one family file in `src/rules/effect/` (`deck`, `hand`, `attach`, `attack_damage`,
  `counters`, `board`, `evolve`); `mod.rs` has one dispatcher arm per family and phase. Conditions and counts are in
  `conditions.rs`. Add a variant at the END of the enum.
- **New ops and conditions.** `Op::FlipAfter(n)` flips after the damage and stores the heads in `frame.times`
  (`Op::FlipAfterPer(count)`: one coin per `count`, Maushold);
  `Cond::HeadsBetween(lo, hi)` reads them (no coin yet counts as 0). `Op::FlipBonusByHeads { coins, bonus }` is
  a bonus op: `bonus[heads]`, at most 3 coins (the table has 4 entries). Other ops: `KeepOppBench`,
  `AttachOppDiscard`, `ThisToDeckTop`, `DiscardDeckBottom`, `TeamAttackLock`, `MayDiscardEnergyMineUpTo`,
  `DiscardTopBothForBonus`. Conditions and counts: `Cond::ThisOnBench`, `OppHasEvolved`,
  `OtherPokemonHasEnergy`, `ThisHpAtMost`, `DiscardedTool` (reads `frame.discarded`), `Count::DiscardedThisAttack`;
  `EvolveFromDeck`'s "a different Pokémon" reads `frame.attached`. Pokémon Checkup counters on Basics from an
  Ability (Team Rocket's Tyranitar, `Passive::CheckupCountersOnOppBasics`): `checkup::sand_stream`, which uses
  `effect::counters_blocked_by` like the hand-attach counters. `Passive::ConfuseOppNewActive` is an arm of
  `effect::active_benched`; `Passive::BenchStage2NoAbilities` (Gastrodon) of `passive::abilities_on`.
- **Counting.** `Cond::CountAtLeast` / `Cond::CountAtMost` with `Count::Pokemon`, `Count::Damaged`,
  `Count::PrizesLeft` (and `Count::Energy`, never `mon.energy.len()`). "Basic Pokémon" uses the
  plays-as-basic rule (fossils are Basic in play).
- **Choices on existing kinds.** `AttachAny` (kinds 3 / 12 / 20: card, then Pokémon; deck always offers
  `Done`; it is an effect attach, no `OnAttach`, no manual attach used), `MayFor` (kind 1, Yes / Done;
  `Done` skips its next `ops`), `DamageToPer`, `OppEnergyToHand`, `DiscardUpTo`.

- **"For each heads".** Flip with `FlipAfter` / `FlipAfterPer` / `FlipUntilTailsHeads`, then a `*Times` op when one exists
  (`DiscardEnergyFromTimes`, `MillOppTimes`, `RandomToDeckTimes`, `SearchTimes`); otherwise up to 3 copies of the op, each
  behind `StopUnless(HeadsBetween(k, n))`; "for each tails" counts down with `HeadsBetween(0, k)` (Heatmor).
- **Ops added for single texts.** Pick one by its shape; each has its test in `tests/rules/`.
  - Energy: `MoveEnergyToOne { n, to }` (one chosen Pokémon of `to`, then up to `n` of this Pokémon's Energy cards, one at
    a time; `u8::MAX` = all: Jet Cyclone, Sunny Assist),
    `MoveEnergySpreadToBench` (card by card to Benched Pokémon), `MoveEnergyThisToNew` (to the Pokémon the last `Search` benched),
    `DiscardEnergyFromTimes(target, filter)` (one card per `times`).
  - Counts through `times`: `MillOppTimes`, `SearchTimes { zone, .. }` (a `Search` for up to `times` cards; Perrin's
    `HandIntoDeckUpTo` sets `times` to the Pokémon it reveals and puts into the deck), `RevealBottomTimes`
    (Bug Out: the bottom cards revealed, the Pokémon shuffled back, the rest discarded), `FlipUntilTailsHeads` (use it
    instead of `FlipUntilTailsTimes` when the text's damage is printed and the flips come after `AttackDamage`; the latter is a
    bonus op that multiplies the damage), `RevealTopTimes`, `RevealFromHand`, `PlaceOwnCountersForDamage`.
  - Knock Outs and boards: `KnockOutChosen`, `KnockOutEachHpAtMost`, `ShuffleOppIntoDeck`, `ShuffleMyBenchedIntoDeck`,
    `ScoopUpBench`, `DevolveToHand` (the top card goes to the hand; `turn::end_conditions_on_stage_change`; a Knock Out resolves after),
    `DamageEachPer { amount, target, per }`. `Search` with `Dest::SwapThis` puts the found card in place of this Pokémon's top
    card (Ditto, Palafin: keeps Special Conditions, unlike evolving; the old card goes into the deck).
  - Looking: `LookOppPrize`, `LookOppTop(n)` (the cards wait in `held`, private to the owner), `HeldBackInOrder(who)` (held
    cards back on top of a deck, the first one chosen on top; also Deduction Kit, Ciphermaniac, Raifort, Time Manipulation).
  - Attacks: `CopyOppAnyAttack` (offers attacks that copy an attack too), `CostIfDamaged`, `LockThisAttackUntilLeaves`.
  - Bonuses with a question: `MayDiscardStadiumBonus(n)` and `MayDiscardHandForBonus(n)` (Yes / Done; not asked when there is nothing
    to discard), `MayPrizeUpBonus(n)` (Crescent Purge; not asked without a face-down Prize card).
  - Prize cards: `TurnOppPrizeUp` (kind 22, `ChooseNumber(i)` like `LookOppPrize`, asked from 2 face-down cards on; through
    `deck::turn_prize_up`), `RevealRandomOppHand` (a random card of their hand, public, waits
    in `held`) and `MaySwapHeldWithOppPrize` (Yes / Done; `Yes` switches that card with their newest face-up Prize card), with
    `Cond::OppHasFaceDownPrize` or a card in their hand first (Team Rocket's Bother-Bot; when no Prize card turned up,
    `TurnOppPrizeUp`'s `times` 0, the revealed card stays in their hand and nothing is asked).
- **Targets added.** `MyBenchDamaged`, `MyBenchSubtype`, `MySubtype`, `OppAnyEx`, `OppWithSpecialEnergy`, `OppCounters(n)`,
  `OppActiveBasic`. Slots come from `targets::target_slots`, counts from `conditions::counted`; both read "Basic" through
  `targets::has_subtype` (the plays-as-basic rule), so a fossil is a Basic. `OppActiveBasic` is only for `KnockOut`, which checks
  the rule itself, and is never a choice.
- **Conditions added.** `All` / `AnyOf` (nest conditions), `AllBenchDamaged`, `BonusAdded` (reads the top frame's bonus only),
  `OtherAttackedLastTurn(filter)`, `ThisAffected(Option<Special>)` (`conditions::affected`: the one "is it Burned / Asleep / ..."),
  `ThisEvolvedFrom(name)`, `OppActiveKnockedOut`.
- **Filters added.** `NameContains`, `ResistanceTo`, `HasAttack`, and `OfThisEnergyTypes`, which only a `Search` answers (`fits` has
  no board; the types are read in `deck::options`).
- **"If you go first" attacks.** `templates::first_turn` wraps the template of the rest of the text with `Op::AttackFirstTurn` and
  knows only the shapes the first-turn tests play; any other shape returns `None`, so the card stays unimplemented.
- **`Search` to the Bench** sets `EffectFrame.attached` to the new Pokémon (`MoveEnergyThisToNew` and later ops read it).

## 13. Rules the engine follows (binding)

- An every-type Energy counts ONCE for "each X Energy and each Y Energy".
- An every-type Energy (Prism on a Basic, Luminous, Legacy, Neo Upper on a Stage 2) IS "a <Type> Energy" for a
  typed discard or move from a Pokémon; how many go is counted in units for a fixed or per-heads N, in cards for
  "up to N" and "for each card".
- Legacy Energy is spent at the first Knock Out of its holder by an attack, even worth 0 Prize cards.
- Ignition Energy is discarded at the end of the turn, before Pokémon Checkup.
- Festival Lead: if the first attack Knocks Out the Active, Prizes are taken and the OPPONENT promotes first, then the
  second attack is offered; a Flutter Mane Knocked Out by the first attack re-enables the Ability. A first try that a
  coin stopped (Sand Attack, Confusion) still gives a second try, which flips again (ruling 2430).
- Torment may lock any attack of the opponent's Active, even one it cannot pay for.
- Pokémon Checkup is between turns. Magma Surge puts +3 counters together with the Burn counters, before the flip;
  two Magmortars stack. Good Sleep heals before the Checkup KO check. The player whose turn is next orders the
  Checkup effects (https://compendium.pokegym.net/ruling/2302/); the one order that matters in this format is
  Good Sleep against Ability counters (Freezing Shroud, Sand Stream) on the same Snorlax, so the engine asks
  nothing and takes their best order: their own Snorlax heals after the counters, the opponent's before them.
- "Up to X" depends on the source (rulebook update of February 2026): an attack, or a Supporter an attack uses
  (Supernatural Shapeshifter), may choose 0 to X; a Trainer, a Tool or an Ability chooses 1 to X while there is at
  least 1 to choose (Gwynn, Perrin, Eri, Tool Scrapper, N's Plan, Heavy Baton, Photon Cord). A search of the deck
  or the discard pile for any card (no kind named) takes at least 1, or exactly N ("search your deck for 2 cards",
  or as many as there are) without "up to"; a deck search for a named kind may find nothing (`Done` always);
  `effect::search_floor`. Cards looked at ("put up to 3 of them": Hassel) have the floor of the source for any
  card, and `Done` always for a named kind. "Any amount" / "any number" may be 0 (`max: u8::MAX`). Programs write
  the printed floor (`min`: "up to" is 0, "a" or "N" is that number) and `effect::floor` raises it: the one place
  for this rule. Text without "up to" or "may" takes as many as it can (`search_all`; "to each of your Benched
  Pokémon" is `AttachToEach` with `min` = `targets`: Mud Stock). "Choose 1 or both" (`Op::ChooseOneOrBoth`: Great
  Haul Net, Pyro Dance, Buddy Boost) never chooses neither. A deck is not shuffled when 0 cards were shuffled in:
  `HeldIntoDeck` with no card skips the `ShuffleDeck` after it (not after a search of the deck), and
  `ShuffleHandIntoDeck` with an empty hand, `HeldIntoOppDeck` and `RevealTopTimes` with nothing going back don't
  shuffle.
- "Discard / move / shuffle / put into the hand N Energy" with a fixed N, or one per heads, is paid like a Retreat
  Cost (Rulings Compendium #652, #1673, #2340): each card counts its units (`energy::card_units`), one Team
  Rocket's Energy (or Neo Upper Energy on a Stage 2) pays 2 of the N and the effect ends there; a one-unit card
  first leaves room for one more card, which may overpay. Only "up to N" and "for each card discarded" count
  cards. One helper counts the units, `effect::units_of`; Metallic Hammer's "you may discard 3 Metal Energy" is
  offered by units and discards the first cards attached until they reach 3 (`MayDiscardEnergyForBonus`).
- Harden is checked on the final damage, then Drednaw's "N or more", last. Retaliate counters land after the attack. Recoil ("also does N
  damage to itself") comes AFTER the damage to the opponent; KOs resolve together.
- "Search your deck for … and attach them to your Benched Pokémon in any way you like. Then, shuffle your deck."
  with an empty Bench does nothing and does not shuffle (`StopUnless(HasTarget(MyBench))` first, like "to 1 of
  your Benched Pokémon").
- King's Order (Kingdra ex) puts any Water Pokémon, Evolutions too, onto the Bench (the text does not say Basic).
- Game state or another effect. When the game state prevents an effect (a leading `Require` fails, or there is
  no target at all), the card can't be played and the Ability is not offered (`effect::can_start`). When
  another effect blocks it (a shield on the target, Milotic, Patrat, Cursed Roots), the card is played and the
  Ability is used: it counts as used, its cost is paid, its coins are flipped, and the blocked part does
  nothing. Trainers: rulings 906 and 284. Abilities: Rampardos ex against Hide 'n' Sneak,
  https://compendium.pokegym.net/ruling/2393/, and a blocked Ability "is considered to be already used",
  https://compendium.pokegym.net/ruling/307/.
  Engine guard, not a rule: an Ability usable as often as you like whose whole effect another effect blocks is
  not offered, as a use that changes nothing could repeat without end. In the pool that is Emboar, Iono's
  Bellibolt ex and Oricorio ex when every Pokémon they could attach to is stopped (Cursed Roots, Glimmora), and
  Team Rocket's Orbeetle under Patrat; a new unlimited Ability another effect can block needs an arm there.
- "Switch in 1 of your opponent's Benched Pokémon" is an effect on the chosen Benched Pokémon. No shield on the
  Active stops it, whatever the source. A Trainer card played from the hand may choose a Benched Pokémon its
  shield covers, and the effect is then blocked: nothing is switched in (Boss's Orders, Team Rocket's
  Giovanni against Cetitan ex; rulings 2154 and 1074). An attack or an Ability (and a Supporter an attack
  uses) can't choose one it can't reach; with no other target it is used and switches nothing (Florges,
  Ledian, Meowstic). `board::options` and `apply` for the gust ops.
- "Switch out your opponent's Active Pokémon" (`OppChoosesNewActive`) is an effect on the Active: its shield of
  the matching kind stops it (Arboliva's Slippery Oil is used and switches nothing). Damage-only protection
  stops neither.
- A gust or switch-out that moves nothing (no Bench, every Benched target shielded, a Trainer's choice of a
  shielded one, or a shielded Active for a switch-out) ends that effect, for every source: its "If you do" and
  "the new Active Pokémon" steps don't run (Lisia's Appeal, Prime Catcher), and an attack's "the new Active
  Pokémon" damage is not dealt (Goad 'n' Grab, Syrup Catcher; ruling 2025). The card is still played, and the
  attack still used. A Supporter an attack uses ends there too, and the attack that used it goes on. The rule
  lives in `effect::run`, for every gust op and `OppChoosesNewActive`, and in the gust ops' `apply` for a
  Trainer's shielded choice.
- Psyduck's Damp switches off every Ability whose program Knocks Out its own Pokémon, for both players, as long as
  a Psyduck with a working Damp is in play.
- Heavy Baton and Photon Cord are Knock Out reactions (their place: "A Knock Out goes in this order" below), so
  their Energy can reach the next Active. "Retreat Cost of exactly 4" is the current one (`passive::retreat_cost`);
  "in the Active Spot" is where the Pokémon was when the attack damaged it (`InPlay::hit_in_active`; also Sandy
  Flapping, Maractus, Briar), even when an effect then moved it to the Bench
  (https://compendium.pokegym.net/ruling/1992/). "Switch out your opponent's Active Pokémon" (Push Down) moves an
  Active already at 0 HP too: its owner picks the new Active during the attack, and Photon Cord can't move Energy
  onto the Knocked Out Pokémon itself (https://compendium.pokegym.net/ruling/2400/). Diver's Catch asks once per
  Knocked Out Water Pokémon, however many Huntail are in play.
- Cursed Blast is a Knock Out by an effect, not by attack damage: normal Prize cards (Plentiful Pollen's 2 more
  still count), no Briar, Unown or "was hit by an attack" effects. The Pokémon is Knocked Out even when the
  counters can't be placed, and a Pokémon they can't reach (Battle Cage on the Bench, Hide 'n' Sneak) may be
  chosen (rulings 2264, 2425).
- "This turn" attack bonuses (Gladion's Final Battle, Premium Power Pro) apply only to the Active Spot, before
  Weakness, stack per card, and end with the turn. Gladion's Final Battle needs it to be the only card in hand.
- Briar gives the extra Prize only when the opponent has exactly 2 Prize cards left and a Tera Pokémon's attack
  Knocks Out the Active; it adds to Unown's and to "more Prize cards" Abilities.
- Brave Bangle and Maximum Belt work only against an Active `ex`, and are off under Jamming Tower.
- Iron Crown ex's Cobalt Command adds +20 per working Ability, for Future Pokémon other than Iron Crown ex.
- Durable Body flips only when the damage would Knock Out the Pokémon, after Sturdy (no coin if it saved it) and
  before Survival Brace: the owner orders them (https://compendium.pokegym.net/ruling/1014/), and the coin first is
  never worse for them, so there is no decision. Heads keeps the Brace; tails, the Brace saves it at full HP.
- Gale Thrust counts every move from the Bench to the Active Spot this turn: retreat, Switch, Prime Catcher and
  promotion after a Knock Out. A move made before the Pokémon evolved does not count (ruling 2265).
- "Once during your turn, when this Pokémon moves ..." Abilities (`Trigger::OnMove`) are offered after the
  card or action that moved the Pokémon is over, only in its owner's turn (not for the opponent's gust, not for
  a promotion after a Knock Out in the opponent's turn or at Pokémon Checkup). A move made by the owner's own
  attack counts: the Ability is offered once the attack and its Knock Outs are over, before the end of the turn
  (https://compendium.pokegym.net/ruling/44/). A promotion in the owner's own turn counts. When one move triggers
  several, the owner picks the order, and may decline the rest. "Whenever your opponent's Active Pokémon moves to
  the Bench during their turn" (Team Rocket's Dugtrio, each one; Magcargo) also counts a move made by their attack.
- Nighttime Mine makes every Tera Pokémon's attacks cost 1 Colorless more; Enamorus's Incarnate Solidarity then
  removes all Colorless from its cost.
- Patrat stops moving damage counters (not placing them); a Trainer or an Ability that only moves counters is
  used and does nothing (Team Rocket's Orbeetle: the engine guard above).
- Cursed Roots stops every Energy card attached from the hand to the marked Pokémon, the turn's attachment and an
  effect's alike. A Trainer or an Ability that attaches from the hand is used and does nothing when every
  Pokémon it could attach to is stopped (Emboar's Inferno Fandango alone in play: the engine guard above).
- Sand Stream puts its counters at Pokémon Checkup, after Froslass's Freezing Shroud and after Poison and Burn,
  on each of the opponent's Pokémon that plays as Basic, only while Team Rocket's Tyranitar is Active with a
  working Ability. They are an Ability's counters: Battle Cage stops them on the Bench.
- Bring Down compares the HP left (max HP minus damage) of every Pokémon in play but the attacker, both players';
  on a tie the attacker's owner chooses. A Pokémon with 0 HP left still counts. The least HP left is found
  before the shields, and the choice is forced: a shielded one among them can be chosen, and then nothing is
  Knocked Out (ruling 2222). Every `KnockOutChosen` (Swinging Sphene, Euclase, Tri Kinesis) offers shielded
  Pokémon the same way. It is a Knock Out by an effect: a normal Prize card, no "damage from an attack" effects.
- Spiteful Swirl puts its counters after the attack, once per Spiritomb with a working Ability, only when the
  owner's Active is Darkness. Spiritual End needs 13 or more "Hide 'n' Sneak" Pokémon in the owner's discard pile
  and is an effect, not damage (an effect shield blocks it).
- Strange Timepiece keeps damage, Energy and Tools, clears conditions and markers, and can't evolve that Pokémon
  again this turn; if damage is at least the new max HP it is Knocked Out.
- Acerola's Mischief needs the opponent to have 2 or fewer Prize cards; the chosen Pokémon is unaffected by
  the opponent's `ex` attacks (damage and effects) for the opponent's next turn, also after moving to the Bench.
- Oil Salvo ("choose 1 of your opponent's Pokémon 6 times") deals its damage after all choices, one amount per
  Pokémon (20 times the picks), so damage modifiers apply once to that total; Knock Outs come after all damage.
- Iron Leaves ex's Rapid Vernier swap is not a retreat: no cost, and it does not use the turn's retreat.
- Fan Call works only on its owner's first turn.
- Team Rocket's Mimikyu copies an attack of a Tera Active without paying its cost; attacks that copy an attack are
  offered too (rulings 656, 657).
- An attack that uses a Supporter's effect (Supernatural Shapeshifter, Look-Alike Show) uses it only when the card
  could be played from its user's hand now, other than the one-Supporter-a-turn rule. The effect is the attack's, so
  an effect shield against attacks (Mist Energy) stops it. The card is not played from the hand, so a shield against
  the opponent's played Supporters (Fraxure) does not, and "instead of discarding it" (Caretaker, Tate & Liza's
  Training) moves nothing. Haughty Order offers only Pokémon with an attack that could be used, attacks that copy an
  attack themselves included.
- Backtrack Badge: the Confusion coin and an `AttackFlip` marker's coin are not "coins for an attack"; flipping again
  starts the op over (a bonus counts from zero); `Done` keeps the Badge for later in the turn. All the coins of an
  attack are flipped again (ruling 2416), so `DamageFlipEach` and `DamageToFlips` flip every coin before dealing
  damage and the Badge asks in between (Tauros's Target Together keeps its chosen Pokémon).
- Face-up Prize cards (Team Rocket's Bother-Bot, Crescent Purge). Bother-Bot's "turn 1 of your opponent's face-down
  Prize cards face up" says no "random", so its player chooses which, by its position among the face-down ones (not
  asked when only one is face down); its hand card stays random, as printed. Crescent Purge turns up a random one of
  the attacker's own: no card in the pool shows a player their own face-down Prize cards, so they can't tell them
  apart. Turning one up keeps the order of the other face-down ones, so the position Searching Eyes looked at (its
  private Reveal has the value position + 1) still names the same card. While the taker has a face-up Prize card
  and any other, they pick each Prize card they take, one at a time (`PromptKind::TakePrize`; not when they take
  every one left): a face-up one, or `Done` for a face-down one, which one staying hidden
  (https://compendium.pokegym.net/ruling/809/). Knock Outs and effects (Celebration, Lt. Surge's Bargain) alike.
  Redeemable Ticket puts every Prize card, face-up ones too, into the deck, and the new ones are face down.
  Bother-Bot needs a face-down Prize card or a hand card of the opponent (ruling 2167); with only one of them it
  switches nothing: it only turns a Prize card up, or only reveals the hand card; the hand card switched in stays
  face up; Trainer shields (Cetitan ex, Fraxure) protect Pokémon in play, not Prize cards or the hand, so they
  don't stop it.
- Rotom ex's Multi Adapter: both Tools work and add up, two copies of one Tool too, but two copies of a
  Technical Machine give its attack once. "For each Pokémon Tool attached" (Gadget Show) counts every Tool; Tool
  Scrapper and Minccino may take both Tools of one Pokémon; Ruffian and Blowtorch discard both Tools of the chosen
  Pokémon, with no Tool choice ("a Pokémon Tool" is every Tool attached, ruling 277: an attack ruling; Trainers
  read the phrase the same way).
  Every damage-reducing Berry is used while the damage is still above 0 (a second one stays once the damage is 0),
  but only the first Survival Brace. When
  the Ability goes away, the owner chooses the Tool to discard; a lower HP (Hero's Cape) then Knocks Out at once.
  When Rotom ex itself is Knocked Out, that discard comes after the Prize cards and before the promotion.
- "If all of your Benched Pokémon …" is not met with an empty Bench: Drampa's Raging Cannon does no more
  damage then.
- A Knock Out goes in this order: its reactions (Heavy Baton, Photon Cord, `OnKnockedOut` Abilities and Tools,
  Diver's Catch), the Prize cards (the current player first, then the Wonder Kiss coin), the Bench and Tool
  limits, the promotions (both Actives Knocked Out at once: the player whose turn is next promotes first, also at
  the Pokémon Checkup). When several reactions wait at once (of any Pokémon, of both players), the current player
  picks the next one (`PromptKind::ChooseNextEffect`); not when they all come from cards of one name. A reaction
  to the Knocked Out Pokémon's cards gets what the ones before it left. A win is checked once all of it and every
  running effect are over: each player counts their win conditions (took their last Prize card, the opponent has
  no Pokémon in play); more conditions wins, the same number is a tie
  (https://compendium.pokegym.net/ruling/1832/). A printed "you win the game" wins at once.
  Wonder Kiss reads the Active Pokémon when it is Knocked Out: after Push Down moved it to the Bench there is no coin.
- For a rules doubt, check the rules compendium at https://compendium.pokegym.net/ first, then ask the
  maintainers; never guess.
