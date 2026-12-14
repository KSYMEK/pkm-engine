//! Observation columns and events.

use pkm_engine::actions::Action;
use pkm_engine::cards::{CardId, EnergyType, card};
use pkm_engine::effects::{EffectPrompt, Filter, MarkerKind, PromptKind};
use pkm_engine::game::Game;
use pkm_engine::observe::{effect_prompt, token};
use pkm_engine::state::{
    Event, EventKind, GameResult, InPlay, Marker, Rotation, Slot, State, public_event,
};
use pkm_engine::testing::{blank_state, energy, logged, print};

use crate::common::{
    charmander, dragapult, froakie, kangaskhan, observe_base, setup, trainer_base, water,
    with_energy,
};

fn charmeleon() -> CardId {
    print("PFL", "12")
}

#[test]
fn observation_of_known_board() {
    let mut s = observe_base(3);
    let fire = energy(EnergyType::Fire);
    let mon = s.players[0].active.as_mut().unwrap();
    mon.damage = 30;
    mon.poisoned = true;
    mon.energy = vec![fire, energy(EnergyType::Water)];
    s.players[0].hand = vec![charmeleon(), charmander(), fire];
    let game = Game::from_state(s, 1);
    let obs = game.observe(0);

    let mut hand = [token(charmeleon()), token(charmander()), token(fire)];
    hand.sort();
    assert_eq!(obs.hand[..3], hand[..]);
    assert_eq!(obs.hand[3], 0);
    assert_eq!(obs.pokemon[0][0], [token(charmander()), 0, 0, 0, 0]);
    assert_eq!(obs.pokemon[1][0][0], token(froakie()));
    assert_eq!(obs.pokemon_feats[0][0][..5], [1.0, 30.0, 80.0, 50.0, 1.0]);
    assert_eq!(obs.pokemon_feats[0][0][11], 1.0);
    assert_eq!(obs.pokemon_feats[0][0][12], 1.0);
    assert_eq!(obs.global[0], 3.0);
    assert_eq!(obs.global[1], 1.0);
    assert_eq!(obs.global[4], 10.0);
    assert_eq!(obs.global[8], 6.0);
    assert_eq!(obs.global[16..20], [0.0; 4]);
    assert_eq!(obs.pokemon_feats[0][0][18], 0.0);
    assert_eq!(obs.decision, [0, 0, 0]);
    assert_eq!(obs.choices, [0; 64]);
    assert_eq!(obs.events, [[0; 4]; 32]);
}

#[test]
fn more_than_sixteen_energies_show_the_sixteen_lowest() {
    let mut s = observe_base(3);
    let (fire, water) = (energy(EnergyType::Fire), energy(EnergyType::Water));
    let mon = s.players[0].active.as_mut().unwrap();
    mon.energy = [vec![water; 10], vec![fire; 10]].concat();
    let obs = Game::from_state(s, 1).observe(0);
    let (low, high) = (fire.min(water), fire.max(water));
    let mut want = vec![token(low); 10];
    want.extend([token(high); 6]);
    assert_eq!(obs.energy[0][0][..], want[..]);
}

#[test]
fn flags_from_both_sides() {
    let mut s = observe_base(3);
    s.item_lock_turn = [3, 4]; // I am locked now, the opponent next turn
    s.ko_last_turn = [true, false];
    let mut drakloak = InPlay::new(print("TWM", "129"), 0);
    drakloak.ability_used_turn = [0, 3];
    s.players[0].bench.push(drakloak);
    let game = Game::from_state(s, 1);
    let (mine, theirs) = (game.observe(0), game.observe(1));
    assert_eq!(mine.global[16..20], [1.0, 1.0, 1.0, 0.0]);
    assert_eq!(theirs.global[16..20], [0.0, 0.0, 0.0, 1.0]);
    assert_eq!(mine.pokemon_feats[0][1][18], 1.0);
    assert_eq!(theirs.pokemon_feats[1][1][18], 1.0);
    assert_eq!(mine.pokemon_feats[0][0][18], 0.0);

    // A triggered Ability (Meowth ex benched from the hand) counts too.
    let meowth = print("POR", "62");
    let mut s = observe_base(3);
    s.players[0].hand = vec![meowth];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::PlayBasic(meowth)).unwrap();
    game.step(&Action::Yes).unwrap();
    assert_eq!(game.observe(0).pokemon_feats[0][1][18], 1.0);

    // An Ability used on an earlier turn, and the "never" (0) marks during setup, do not count.
    let mut s = observe_base(4);
    let mut old = InPlay::new(print("TWM", "129"), 0);
    old.ability_used_turn = [3, 0];
    s.players[1].bench.push(old);
    assert_eq!(
        Game::from_state(s, 1).observe(1).pokemon_feats[0][1][18],
        0.0
    );
    let mut setup = blank_state(0, 0);
    setup.players[0].active = Some(InPlay::new(charmander(), 0));
    let obs = Game::from_state(setup, 1).observe(0);
    assert_eq!(obs.global[16..20], [0.0; 4]);
    assert_eq!(obs.pokemon_feats[0][0][..2], [1.0, 0.0]);
    assert_eq!(obs.pokemon_feats[0][0][18], 0.0);
}

#[test]
fn event_rows_are_relative_and_right_aligned() {
    let fire = energy(EnergyType::Fire);
    let mut s = observe_base(3);
    s.events = vec![
        public_event(EventKind::Attach, 0, Some(fire), 0),
        Event {
            private_to: Some(1),
            ..public_event(EventKind::Reveal, 1, Some(froakie()), 0)
        },
        public_event(EventKind::KnockOut, 1, Some(froakie()), 0),
        public_event(EventKind::Prizes, 0, None, 1),
    ];
    let game = Game::from_state(s.clone(), 1);
    let (mine, theirs) = (game.observe(0), game.observe(1));
    assert_eq!(mine.events[..29], [[0; 4]; 29]);
    assert_eq!(
        mine.events[29..],
        [
            [3, 0, token(fire), 0],
            [7, 1, token(froakie()), 0],
            [12, 0, 0, 1]
        ]
    );
    assert_eq!(theirs.events[..28], [[0; 4]; 28]);
    assert_eq!(
        theirs.events[28..],
        [
            [3, 1, token(fire), 0],
            [8, 0, token(froakie()), 0],
            [7, 0, token(froakie()), 0],
            [12, 1, 0, 1]
        ]
    );

    // Only the newest 32 visible events are kept, oldest first.
    s.events = (0..40)
        .map(|i| public_event(EventKind::Draw, 0, None, i))
        .collect();
    let rows = Game::from_state(s, 1).observe(0).events;
    assert_eq!(rows[0], [9, 0, 0, 8]);
    assert_eq!(rows[31], [9, 0, 0, 39]);
}

/// Ultra Ball's discard and search steps differ by prompt kind and count; both players see them.
#[test]
fn effect_prompt_tells_the_step() {
    let ultra_ball = print("MEG", "131");
    let fire = energy(EnergyType::Fire);
    let mut s = observe_base(3);
    s.players[0].hand = vec![ultra_ball, fire, fire, charmander()];
    s.players[0].deck.push(charmeleon());
    let mut game = Game::from_state(s, 1);
    assert_eq!(effect_prompt(&game.state), None);
    let prompt = |kind, count, max| {
        Some(EffectPrompt {
            kind,
            count,
            max,
            source: ultra_ball,
        })
    };

    game.step(&Action::PlayTrainer(ultra_ball)).unwrap();
    let discard = prompt(PromptKind::DiscardFromHand, 0, 2);
    assert_eq!(effect_prompt(&game.state), discard);
    assert_eq!(game.observe(1).decision, [8, token(ultra_ball), 2]);
    game.step(&Action::ChooseCard(fire)).unwrap();
    let discard = prompt(PromptKind::DiscardFromHand, 1, 2);
    assert_eq!(effect_prompt(&game.state), discard);
    game.step(&Action::ChooseCard(fire)).unwrap();
    let search = prompt(PromptKind::Search, 0, 1);
    assert_eq!(effect_prompt(&game.state), search);
    assert_eq!(game.observe(0).decision, [8, token(ultra_ball), 3]);
    game.step(&Action::ChooseCard(charmeleon())).unwrap();
    assert_eq!(effect_prompt(&game.state), None);

    // A triggered Ability waits for Yes or Done.
    let meowth = print("POR", "62");
    let mut s = observe_base(3);
    s.players[0].hand = vec![meowth];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::PlayBasic(meowth)).unwrap();
    let offer = EffectPrompt {
        kind: PromptKind::UseAbility,
        count: 0,
        max: 1,
        source: meowth,
    };
    assert_eq!(effect_prompt(&game.state), Some(offer));
    assert_eq!(game.observe(0).decision, [8, token(meowth), 1]);
}

#[test]
fn observation_after_game_over() {
    let mut s = observe_base(3);
    s.players[1].deck.clear();
    let mut game = Game::from_state(s, 1);
    game.step(&Action::EndTurn).unwrap();
    assert_eq!(game.result(), Some(GameResult::Win(0)));
    let obs = game.observe(0);
    assert_eq!(obs.decision, [7, 0, 0]);
    assert_eq!(obs.choices, [0; 64]);
    assert_eq!(obs.global[2], 0.0);
}

#[test]
fn empty_active_keeps_bench_in_bench_slots() {
    let mut s = observe_base(3);
    s.players[0].active = None;
    s.players[0].bench.push(InPlay::new(charmander(), 0));
    let obs = Game::from_state(s, 1).observe(0);
    assert_eq!(obs.pokemon[0][0], [0; 5]);
    assert_eq!(obs.pokemon_feats[0][0], [0.0; 34]);
    assert_eq!(obs.pokemon[0][1][0], token(charmander()));
    assert_eq!(obs.pokemon_feats[0][1][0], 1.0);
}

fn roserade() -> CardId {
    print("TEF", "9")
}

fn trevenant() -> CardId {
    print("TWM", "13")
}

/// Roserade's Bind Down (70) on player 1's Charmander: it can't retreat during turn 4.
fn bind_down() -> Game {
    let mut s = observe_base(3);
    let mut attacker = InPlay::new(roserade(), 0);
    attacker.energy = vec![energy(EnergyType::Grass); 2];
    s.players[0].active = Some(attacker);
    s.players[1].active = Some(InPlay::new(charmander(), 0));
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(0)).unwrap();
    game
}

#[test]
fn marker_features_are_visible_to_both_players() {
    let mut game = bind_down();
    assert_eq!(game.state.turn, 4);
    // Column 21 = can't retreat, on player 1's Active.
    assert_eq!(game.observe(0).pokemon_feats[1][0][21], 1.0);
    assert_eq!(game.observe(1).pokemon_feats[0][0][21], 1.0);
    // The marker is gone once its turn is over.
    game.step(&Action::EndTurn).unwrap();
    assert_eq!(game.state.turn, 5);
    assert_eq!(game.observe(0).pokemon_feats[1][0][21], 0.0);
    assert_eq!(game.observe(1).pokemon_feats[0][0][21], 0.0);
}

#[test]
fn marker_columns_sum_and_name_the_locked_attack() {
    let mut s = observe_base(3);
    let mut mon = InPlay::new(trevenant(), 0);
    // Trevenant's second attack is Forest Dump.
    let forest_dump = card(trevenant()).attacks[1].name.as_str();
    let kinds = [
        MarkerKind::CantAttack,
        MarkerKind::CantUseAttack(forest_dump),
        MarkerKind::CantRetreat,
        MarkerKind::TakesLess(30),
        MarkerKind::TakesLess(20),
        MarkerKind::DealsLess(10),
        MarkerKind::PreventDamage(None),
        MarkerKind::PreventEffects,
        MarkerKind::AttackFlip,
    ];
    mon.markers = kinds.iter().map(|&kind| Marker { kind, turn: 4 }).collect();
    s.players[1].active = Some(mon);
    let game = Game::from_state(s, 1);
    let expected = [1.0, 2.0, 1.0, 50.0, 10.0, 0.0, 1.0, 1.0, 1.0, 0.0];
    assert_eq!(game.observe(0).pokemon_feats[1][0][19..29], expected);
    assert_eq!(game.observe(1).pokemon_feats[0][0][19..29], expected);
    // No markers: all zero.
    assert_eq!(game.observe(0).pokemon_feats[0][0][19..], [0.0; 15]);
}

#[test]
fn hp_features_use_modified_hp() {
    // Charmander (80) with Hero's Cape (+100) and 30 damage.
    let mut s = observe_base(3);
    let mon = s.players[0].active.as_mut().unwrap();
    mon.tools = vec![print("TEF", "152")];
    mon.damage = 30;
    let f = Game::from_state(s, 1).observe(0).pokemon_feats[0][0];
    assert_eq!(f[2], 180.0);
    assert_eq!(f[3], 150.0);
}

#[test]
fn global_shows_my_ex_attack_bonus() {
    let black_belt = print("JTG", "143");
    let mut s = observe_base(3);
    s.players[0].hand = vec![black_belt];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::PlayTrainer(black_belt)).unwrap();
    assert_eq!(game.observe(0).global[20], 40.0);
    assert_eq!(game.observe(1).global[20], 0.0);
}

#[test]
fn global_shows_knock_outs_by_attack_damage() {
    let mut s = observe_base(3);
    s.ko_by_attack_last = [true, false];
    s.ko_by_attack = [false, true];
    let game = Game::from_state(s, 1);
    // 21-22: last turn (me, opponent); 23-24: this turn (me, opponent).
    assert_eq!(game.observe(0).global[21..25], [1.0, 0.0, 0.0, 1.0]);
    assert_eq!(game.observe(1).global[21..25], [0.0, 1.0, 1.0, 0.0]);
}

#[test]
fn heal_and_marker_events_have_v5_codes() {
    let has = |game: &Game, player: usize, row| game.observe(player).events.contains(&row);
    // Trevenant's Giga Drain deals 50 to Charmander and heals Trevenant by 50.
    let mut s = observe_base(3);
    let mut attacker = InPlay::new(trevenant(), 0);
    attacker.energy = vec![energy(EnergyType::Grass), energy(EnergyType::Water)];
    attacker.damage = 70;
    s.players[0].active = Some(attacker);
    s.players[1].active = Some(InPlay::new(charmander(), 0));
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(EventKind::Heal as i32 + 1, 22);
    assert!(has(&game, 0, [22, 0, token(trevenant()), 50]));
    assert!(has(&game, 1, [22, 1, token(trevenant()), 50]));

    // Bind Down: Marker (23), value 2 = can't retreat (column 21 - 19).
    let game = bind_down();
    assert_eq!(EventKind::Marker as i32 + 1, 23);
    assert!(has(&game, 0, [23, 1, token(charmander()), 2]));
    assert!(has(&game, 1, [23, 0, token(charmander()), 2]));
}

fn academy() -> CardId {
    print("SFA", "54")
}

fn ciphermaniac() -> CardId {
    print("TEF", "145")
}

fn ultra_ball() -> CardId {
    print("MEG", "131")
}

/// Kyurem (Trifrost): no Rule Box, so Seek Inspiration may copy it.
fn kyurem() -> CardId {
    print("SFA", "47")
}

/// Slowking: Seek Inspiration discards the top card of its owner's deck.
fn slowking() -> CardId {
    print("SCR", "58")
}

/// Slowpoke, a Basic Pokémon.
fn slowpoke() -> CardId {
    print("SCR", "57")
}

/// (`deck_top`, `deck_top_2`) of `player`'s observation.
fn known_top(game: &Game, player: usize) -> (i32, i32) {
    let o = game.observe(player);
    (o.deck_top, o.deck_top_2)
}

/// Player 0 plays Ciphermaniac's Codebreaking and picks `x`, then `y` (so `y` ends on top).
fn codebreaking(x: CardId, y: CardId) -> Game {
    let mut s = trainer_base(3);
    s.stadium = Some((academy(), 1));
    s.players[0].hand = vec![ciphermaniac(), charmander()];
    s.players[0].deck = vec![water(), water(), x, y, water()];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::PlayTrainer(ciphermaniac())).unwrap();
    game.step(&Action::ChooseCard(x)).unwrap();
    game.step(&Action::ChooseCard(y)).unwrap();
    // Ordering: y first, so it ends on top.
    game.step(&Action::ChooseCard(y)).unwrap();
    game
}

/// Ends player 0's turn and the opponent's, so player 0 draws the top card of their deck.
fn draw_next_turn(game: &mut Game) {
    game.step(&Action::EndTurn).unwrap();
    game.step(&Action::EndTurn).unwrap();
    assert_eq!(game.state.current, 0);
}

#[test]
fn deck_top_shows_the_card_academy_put_on_top() {
    let mut s = trainer_base(3);
    s.stadium = Some((academy(), 1));
    s.players[0].hand = vec![charmander(), water()];
    let mut game = Game::from_state(s, 1);
    assert_eq!(known_top(&game, 0), (0, 0));
    game.step(&Action::UseStadium).unwrap();
    game.step(&Action::ChooseCard(charmander())).unwrap();
    assert_eq!(known_top(&game, 0), (token(charmander()), 0));
    // The opponent learns nothing: their own deck top is unknown, and ours is never shown.
    assert_eq!(known_top(&game, 1), (0, 0));
}

#[test]
fn deck_top_follows_codebreaking_then_draws() {
    let mut game = codebreaking(ultra_ball(), slowpoke());
    assert_eq!(
        known_top(&game, 0),
        (token(slowpoke()), token(ultra_ball()))
    );
    assert_eq!(known_top(&game, 1), (0, 0));
    draw_next_turn(&mut game);
    assert_eq!(known_top(&game, 0), (token(ultra_ball()), 0));
    draw_next_turn(&mut game);
    assert_eq!(known_top(&game, 0), (0, 0));
}

#[test]
fn deck_top_after_codebreaking_then_academy() {
    let mut game = codebreaking(ultra_ball(), slowpoke());
    game.step(&Action::UseStadium).unwrap();
    game.step(&Action::ChooseCard(charmander())).unwrap();
    assert_eq!(
        known_top(&game, 0),
        (token(charmander()), token(slowpoke()))
    );
    draw_next_turn(&mut game);
    assert_eq!(
        known_top(&game, 0),
        (token(slowpoke()), token(ultra_ball()))
    );
}

#[test]
fn a_shuffle_clears_the_known_deck_top() {
    let mut s = trainer_base(3);
    s.stadium = Some((academy(), 1));
    s.players[0].hand = vec![charmander(), ultra_ball(), water(), water()];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::UseStadium).unwrap();
    game.step(&Action::ChooseCard(charmander())).unwrap();
    assert_eq!(known_top(&game, 0), (token(charmander()), 0));
    game.step(&Action::PlayTrainer(ultra_ball())).unwrap();
    game.step(&Action::ChooseCard(water())).unwrap();
    game.step(&Action::ChooseCard(water())).unwrap();
    game.step(&Action::Done).unwrap();
    assert_eq!(logged(&game, EventKind::Shuffle).len(), 1);
    assert_eq!(known_top(&game, 0), (0, 0));
}

#[test]
fn seek_inspiration_discards_the_known_top_card() {
    let mut s = trainer_base(3);
    s.stadium = Some((academy(), 1));
    s.players[0].active = Some(with_energy(
        slowking(),
        &[EnergyType::Psychic, EnergyType::Water],
    ));
    s.players[0].hand = vec![kyurem()];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::UseStadium).unwrap();
    game.step(&Action::ChooseCard(kyurem())).unwrap();
    assert_eq!(known_top(&game, 0), (token(kyurem()), 0));
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(game.state.players[0].discard, vec![kyurem()]);
    assert_eq!(known_top(&game, 0), (0, 0));
}

/// Rotom ex PFL 29 (Multi Adapter) holds two Tools: the first stays in column 3 of the stack, the
/// second is column 4, for both players. A Pokémon with one Tool has 0 there.
#[test]
fn second_tool_is_stack_column_four() {
    let (rotom_ex, helmet, cape) = (print("PFL", "29"), print("TWM", "158"), print("TEF", "152"));
    let mut s = observe_base(3);
    let mut rotom = InPlay::new(rotom_ex, 0);
    rotom.tools = vec![helmet];
    s.players[0].active = Some(rotom);
    s.players[0].hand = vec![cape];
    let mut game = Game::from_state(s, 1);
    assert_eq!(game.observe(0).pokemon[0][0][3..], [token(helmet), 0]);
    let attach = Action::AttachTool {
        card: cape,
        target: Slot::Active,
    };
    game.step(&attach).unwrap();
    let both = [token(helmet), token(cape)];
    assert_eq!(game.observe(0).pokemon[0][0][3..], both);
    assert_eq!(game.observe(1).pokemon[1][0][3..], both);
    assert_eq!(
        game.observe(0).pokemon[1][0],
        [token(froakie()), 0, 0, 0, 0]
    );
}

/// Team effects that last into a later turn show in the marker columns of every Pokémon they
/// cover, the same for both players: an attack lock (19), the Poisoned retreat lock (21), a team
/// damage cut (22) and a team shield on the Active (25).
#[test]
fn lasting_team_effects_fold_into_marker_columns() {
    let fire = energy(EnergyType::Fire);
    // Player 1: Active Froakie (1 Energy), Benched Charmander (2 Energy) and Froakie (none).
    let base = || {
        let mut s = observe_base(3);
        s.players[1].active.as_mut().unwrap().energy = vec![water()];
        let mut lit = InPlay::new(charmander(), 0);
        lit.energy = vec![fire, fire];
        s.players[1].bench = vec![lit, InPlay::new(froakie(), 0)];
        s
    };
    // Column `col` of player 1's three Pokémon, as both players see it.
    let column = |s: State, col: usize| -> Vec<f32> {
        let game = Game::from_state(s, 1);
        let (mine, theirs) = (game.observe(0), game.observe(1));
        let seen: Vec<f32> = (0..3).map(|i| mine.pokemon_feats[1][i][col]).collect();
        let own: Vec<f32> = (0..3).map(|i| theirs.pokemon_feats[0][i][col]).collect();
        assert_eq!(seen, own, "column {col}");
        seen
    };

    // Player 1's Pokémon with at most 1 Energy unit can't attack in turn 4.
    let mut s = base();
    s.attack_locks[1] = vec![(4, 1)];
    assert_eq!(column(s, 19), [1.0, 0.0, 1.0]);
    // A lock of an earlier turn, or of the other player, shows nothing.
    let mut s = base();
    s.attack_locks = [vec![(4, 5)], vec![(2, 5)]];
    assert_eq!(column(s, 19), [0.0; 3]);

    // Player 1's Poisoned Pokémon can't retreat in turn 4; the others are not affected.
    let mut s = base();
    s.poison_retreat_lock_turn[1] = 4;
    s.players[1].active.as_mut().unwrap().poisoned = true;
    assert_eq!(column(s, 21), [1.0, 0.0, 0.0]);
    let mut s = base();
    s.poison_retreat_lock_turn[0] = 4;
    s.players[1].active.as_mut().unwrap().poisoned = true;
    assert_eq!(column(s, 21), [0.0; 3]);

    // Damage cuts of turn 4 add up with the marker, for the Pokémon that pass their filter; a
    // cut of an earlier turn is spent.
    let mut s = base();
    s.team_takes_less[1] = vec![
        (4, Filter::PokemonOfType(EnergyType::Water), 30),
        (4, Filter::Pokemon, 20),
        (2, Filter::Pokemon, 100),
    ];
    let cut = Marker {
        kind: MarkerKind::TakesLess(10),
        turn: 4,
    };
    s.players[1].active.as_mut().unwrap().markers.push(cut);
    assert_eq!(column(s, 22), [60.0, 20.0, 50.0]);

    // A team shield on the Active covers every Pokémon passing its first filter.
    let shield = Marker {
        kind: MarkerKind::TeamPreventFrom(
            Filter::PokemonOfType(EnergyType::Water),
            Filter::PokemonEx,
        ),
        turn: 4,
    };
    let mut s = base();
    s.players[1].active.as_mut().unwrap().markers.push(shield);
    assert_eq!(column(s, 25), [1.0, 0.0, 1.0]);
    // On a Benched Pokémon it covers nobody else.
    let mut s = base();
    s.players[1].bench[0].markers.push(shield);
    assert_eq!(column(s, 25), [0.0, 1.0, 0.0]);
}

/// Markers that had only "other" (28) have their own columns: takes more (29), prevent up to
/// (30), Weakness (31); two coins are 2 in column 27; the damage shields join 25 and 22. The
/// value of a `Marker` event follows the column.
#[test]
fn split_marker_columns_and_event_values() {
    let mut s = observe_base(3);
    let mut mon = InPlay::new(trevenant(), 0);
    let kinds = [
        MarkerKind::TakesMore(30),
        MarkerKind::PreventDamageUpTo(60),
        MarkerKind::WeaknessIs(EnergyType::Fire),
        MarkerKind::AttackFlipBoth,
        MarkerKind::SafeFromEx,
        MarkerKind::TakesLessFrom(20, Filter::Evolution),
    ];
    mon.markers = kinds.iter().map(|&kind| Marker { kind, turn: 4 }).collect();
    s.players[1].active = Some(mon);
    let game = Game::from_state(s, 1);
    let mut expected = [0.0; 15];
    // Columns 22, 25, 27, 29, 30, 31; nothing in 28.
    for (col, v) in [
        (22, 20.0),
        (25, 1.0),
        (27, 2.0),
        (29, 30.0),
        (30, 60.0),
        (31, 2.0),
    ] {
        expected[col - 19] = v;
    }
    assert_eq!(game.observe(0).pokemon_feats[1][0][19..], expected);
    assert_eq!(game.observe(1).pokemon_feats[0][0][19..], expected);

    // Real attacks on player 1's Active: (Marker event values, the column, its value).
    let marked = |attacker: InPlay, defender: CardId, col: usize| {
        let mut game = Game::from_state(setup(attacker, InPlay::new(defender, 0)), 1);
        game.step(&Action::Attack(0)).unwrap();
        let values: Vec<i16> = logged(&game, EventKind::Marker)
            .iter()
            .map(|e| e.2)
            .collect();
        let seen = game.observe(0).pokemon_feats[1][0][col];
        assert_eq!(game.observe(1).pokemon_feats[0][0][col], seen);
        (values, seen)
    };
    use EnergyType::{Grass, Lightning};
    // Stunfisk ASC 62 Pouncing Trap: can't retreat (2) and takes 100 more (10, column 29).
    let stunfisk = with_energy(print("ASC", "62"), &[Lightning]);
    assert_eq!(marked(stunfisk, dragapult(), 29), (vec![2, 10], 100.0));
    // Pikachu 30C 40 Overwriting Bolt: Weakness is Lightning (12, column 31 = Lightning + 1), on
    // two turns.
    let pikachu = with_energy(print("30C", "40"), &[Lightning]);
    assert_eq!(marked(pikachu, kangaskhan(), 31), (vec![12, 12], 4.0));
    // Metapod JTG 2 Harden on itself: damage of 60 or less is prevented (11, column 30).
    let mut game = Game::from_state(
        setup(
            with_energy(print("JTG", "2"), &[Grass]),
            InPlay::new(froakie(), 0),
        ),
        1,
    );
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(
        logged(&game, EventKind::Marker),
        vec![(0, Some(print("JTG", "2")), 11)]
    );
    assert_eq!(game.observe(1).pokemon_feats[1][0][30], 60.0);
}

/// Poison and Confusion counters: 32 is how many counters Poison puts at the next Checkup (1 by
/// default), 33 how many a tails puts (3 by default); 0 without the condition.
#[test]
fn condition_counter_columns() {
    // (32, 33) of player 1's Active, the same for both players.
    let cols = |game: &Game| {
        let (a, b) = (
            game.observe(0).pokemon_feats[1][0],
            game.observe(1).pokemon_feats[0][0],
        );
        assert_eq!(a, b);
        [a[32], a[33]]
    };
    let mut s = observe_base(3);
    assert_eq!(cols(&Game::from_state(s.clone(), 1)), [0.0, 0.0]);
    let mon = s.players[1].active.as_mut().unwrap();
    mon.poisoned = true;
    mon.rotation = Some(Rotation::Confused);
    assert_eq!(cols(&Game::from_state(s, 1)), [1.0, 3.0]);

    // DRI 119 poisons with 8 counters; Lanturn SCR 49 Disorienting Flash confuses with 8.
    use EnergyType::{Darkness, Water};
    let hit = |card: CardId, types: &[EnergyType]| {
        let s = setup(with_energy(card, types), InPlay::new(kangaskhan(), 0));
        let mut game = Game::from_state(s, 1);
        game.step(&Action::Attack(0)).unwrap();
        game
    };
    let poisoned = hit(print("DRI", "119"), &[Darkness, Darkness, Water]);
    assert_eq!(cols(&poisoned), [8.0, 0.0]);
    let confused = hit(print("SCR", "49"), &[Water, Water]);
    assert_eq!(cols(&confused), [0.0, 8.0]);
}

/// 25 Supporter, 26 Stadium, 27 Evolve, 28 a coin for each Trainer: 1 when I am locked this turn,
/// 2 when the opponent is during their next turn, 3 for both; 0 for none.
#[test]
fn global_lock_columns() {
    let mut s = observe_base(3);
    let game = Game::from_state(s.clone(), 1);
    assert_eq!(game.observe(0).global[25..], [0.0; 4]);
    s.supporter_lock_turn = [3, 4];
    s.stadium_lock_turn = [3, 0];
    s.evolve_lock_turn = [0, 4];
    // Spent locks.
    s.trainer_coin_turn = [1, 2];
    let mut game = Game::from_state(s.clone(), 1);
    assert_eq!(game.observe(0).global[25..], [3.0, 1.0, 2.0, 0.0]);
    assert_eq!(game.observe(1).global[25..], [0.0; 4]);
    // Turn 4 is player 1's: their locks of this turn.
    game.step(&Action::EndTurn).unwrap();
    assert_eq!(game.state.turn, 4);
    assert_eq!(game.observe(1).global[25..], [1.0, 0.0, 1.0, 0.0]);
    assert_eq!(game.observe(0).global[25..], [0.0; 4]);
    s.trainer_coin_turn = [3, 4];
    assert_eq!(Game::from_state(s, 1).observe(0).global[28], 3.0);
}
