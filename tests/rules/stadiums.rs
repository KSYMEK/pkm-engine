//! Stadium cards and the actions they give.

use pkm_engine::actions::Action;
use pkm_engine::cards::{CardId, EnergyType};
use pkm_engine::deck::Deck;
use pkm_engine::effects::PromptKind;
use pkm_engine::game::Game;
use pkm_engine::max_hp;
use pkm_engine::observe::effect_prompt;
use pkm_engine::state::{EventKind, InPlay, Rotation, Slot, State};
use pkm_engine::testing::{blank_state, energy, finish_setup, in_main, logged, print};
use std::fs;

use crate::common::{
    can_play, charmander, froakie, hits, mine, play_trainer, setup, sorted, trainer_base,
    trainer_options, water, with_energy,
};

fn poffin() -> CardId {
    print("TEF", "144")
}

fn judge() -> CardId {
    print("SVI", "176")
}

fn risky_ruins() -> CardId {
    print("MEG", "127")
}

/// Basic Darkness, 60 HP.
fn ekans() -> CardId {
    print("TEF", "100")
}

fn lively_stadium() -> CardId {
    print("SSP", "180")
}

#[test]
fn risky_ruins_damages_non_dark_basics_on_bench() {
    let mut s = trainer_base(3);
    s.stadium = Some((risky_ruins(), 1));
    s.players[0].hand = vec![charmander(), ekans(), poffin()];
    s.players[0].deck.push(froakie());
    let mut game = Game::from_state(s, 1);

    game.step(&Action::PlayBasic(charmander())).unwrap();
    assert_eq!(game.state.players[0].bench[0].damage, 20);
    game.step(&Action::PlayBasic(ekans())).unwrap();
    assert_eq!(game.state.players[0].bench[1].damage, 0);

    // Poffin benches through the same path.
    game.step(&Action::PlayTrainer(poffin())).unwrap();
    game.step(&Action::ChooseCard(froakie())).unwrap();
    game.step(&Action::Done).unwrap();
    assert!(in_main(&game));
    assert_eq!(game.state.players[0].bench[2].damage, 20);
}

#[test]
fn risky_ruins_does_nothing_without_the_stadium() {
    let mut s = trainer_base(3);
    s.players[0].hand = vec![charmander()];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::PlayBasic(charmander())).unwrap();
    assert_eq!(game.state.players[0].bench[0].damage, 0);
}

#[test]
fn risky_ruins_does_not_trigger_during_setup() {
    let text = fs::read_to_string("decks/vanilla-fire.txt").unwrap();
    let deck = Deck::parse(&text).unwrap();
    let mut game = Game::new(&deck, &deck, 3).unwrap();
    game.state.stadium = Some((risky_ruins(), 1));
    finish_setup(&mut game);
    for p in &game.state.players {
        assert!(p.bench.iter().all(|m| m.damage == 0));
    }
}

#[test]
fn new_stadium_replaces_old() {
    let mut s = trainer_base(3);
    s.stadium = Some((lively_stadium(), 1));
    s.players[0].hand = vec![risky_ruins()];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::PlayTrainer(risky_ruins())).unwrap();
    assert_eq!(game.state.stadium, Some((risky_ruins(), 0)));
    assert_eq!(game.state.players[1].discard, vec![lively_stadium()]);

    // The same name is not playable again, even from the other player's side.
    let mut s = trainer_base(3);
    s.stadium = Some((risky_ruins(), 1));
    s.players[0].hand = vec![risky_ruins()];
    assert!(!can_play(&Game::from_state(s, 1), risky_ruins()));
}

fn academy() -> CardId {
    print("SFA", "54")
}

#[test]
fn academy_at_night_puts_a_hand_card_on_top_once_per_turn() {
    let mut s = trainer_base(3);
    s.stadium = Some((academy(), 1));
    s.players[0].hand = vec![charmander(), water()];
    let mut game = Game::from_state(s, 1);
    assert!(game.legal_actions().contains(&Action::UseStadium));
    game.step(&Action::UseStadium).unwrap();
    assert_eq!(
        trainer_options(&game),
        (sorted(vec![charmander(), water()]), false)
    );
    game.step(&Action::ChooseCard(charmander())).unwrap();
    assert!(in_main(&game));
    assert_eq!(game.state.players[0].deck.last(), Some(&charmander()));
    assert_eq!(game.state.players[0].hand, vec![water()]);
    assert!(!game.legal_actions().contains(&Action::UseStadium));
    assert_eq!(
        logged(&game, EventKind::UseStadium),
        vec![(0, Some(academy()), 0)]
    );

    // The other player may use it in their own turn.
    game.step(&Action::EndTurn).unwrap();
    assert_eq!(game.state.current, 1);
    assert!(game.legal_actions().contains(&Action::UseStadium));
}

#[test]
fn playing_academy_at_night_does_not_use_it() {
    let mut s = trainer_base(3);
    s.players[0].hand = vec![academy(), water()];
    let mut game = Game::from_state(s, 1);
    assert!(!game.legal_actions().contains(&Action::UseStadium));
    assert!(can_play(&game, academy()));
    game.step(&Action::PlayTrainer(academy())).unwrap();
    assert!(in_main(&game));
    assert_eq!(game.state.stadium, Some((academy(), 0)));
    assert_eq!(game.state.players[0].hand, vec![water()]);
    // Usable in the turn it was played.
    assert!(game.legal_actions().contains(&Action::UseStadium));
}

#[test]
fn a_new_stadium_has_its_own_once_per_turn_action() {
    // "Once during each player's turn" counts per Stadium, so after using the
    // Stadium in play, a newly played Stadium's action is usable in the same turn.
    let lumiose = print("POR", "77");
    let mut s = trainer_base(3);
    s.stadium = Some((academy(), 1));
    s.players[0].hand = vec![water(), lumiose];
    s.players[0].deck.push(charmander());
    let mut game = Game::from_state(s, 1);
    game.step(&Action::UseStadium).unwrap();
    game.step(&Action::ChooseCard(water())).unwrap();
    assert!(!game.legal_actions().contains(&Action::UseStadium));
    game.step(&Action::PlayTrainer(lumiose)).unwrap();
    assert!(game.legal_actions().contains(&Action::UseStadium));
}

#[test]
fn academy_at_night_needs_a_card_in_hand() {
    let mut s = trainer_base(3);
    s.stadium = Some((academy(), 1));
    let game = Game::from_state(s, 1);
    assert!(!game.legal_actions().contains(&Action::UseStadium));

    let mut s = trainer_base(3);
    s.players[0].hand = vec![water()];
    let game = Game::from_state(s, 1);
    assert!(!game.legal_actions().contains(&Action::UseStadium));

    // A replaced Stadium cannot be used any more.
    let mut s = trainer_base(3);
    s.stadium = Some((academy(), 1));
    s.players[0].hand = vec![risky_ruins(), water()];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::PlayTrainer(risky_ruins())).unwrap();
    assert!(!game.legal_actions().contains(&Action::UseStadium));
}

fn fire() -> CardId {
    energy(EnergyType::Fire)
}

fn petrel() -> CardId {
    print("DRI", "176")
}

fn festival_grounds() -> CardId {
    print("TWM", "149")
}

fn rocket_factory() -> CardId {
    print("DRI", "173")
}

fn lumiose_city() -> CardId {
    print("POR", "77")
}

fn munkidori() -> CardId {
    print("TWM", "95")
}

#[test]
fn festival_grounds_energized_pokemon_ignore_conditions() {
    let confusing = |defender_energy: &[CardId]| {
        let mut s = trainer_base(3);
        let mut attacker = InPlay::new(munkidori(), 0);
        attacker.energy = vec![energy(EnergyType::Psychic); 2];
        let mut defender = InPlay::new(charmander(), 0);
        defender.energy = defender_energy.to_vec();
        s.players[0].active = Some(attacker);
        s.players[1].active = Some(defender);
        s.stadium = Some((festival_grounds(), 1));
        let mut game = Game::from_state(s, 1);
        game.step(&Action::Attack(0)).unwrap();
        game
    };
    // Mind Bend into an Energized Charmander: the damage lands, no Condition.
    let game = confusing(&[fire()]);
    let defender = game.state.players[1].active.as_ref().unwrap();
    assert_eq!((defender.rotation, defender.damage), (None, 60));
    assert!(logged(&game, EventKind::Condition).is_empty());
    // Without Energy it is Confused as usual.
    let game = confusing(&[]);
    let defender = game.state.players[1].active.as_ref().unwrap();
    assert!(defender.rotation.is_some());
    assert_eq!(logged(&game, EventKind::Condition).len(), 1);

    // A Confused Charmander gets an Energy: it recovers at the end of that step, no event.
    let mut s = trainer_base(3);
    let mut mon = InPlay::new(charmander(), 0);
    mon.rotation = Some(Rotation::Confused);
    mon.poisoned = true;
    s.players[0].active = Some(mon);
    s.players[0].hand = vec![fire()];
    s.stadium = Some((festival_grounds(), 1));
    let mut game = Game::from_state(s, 1);
    game.step(&Action::AttachEnergy {
        card: fire(),
        target: Slot::Active,
    })
    .unwrap();
    let mon = game.state.players[0].active.as_ref().unwrap();
    assert_eq!(
        (mon.rotation, mon.poisoned, mon.burned),
        (None, false, false)
    );
    assert!(logged(&game, EventKind::Condition).is_empty());

    // Playing the Stadium frees the Energized Pokémon of both players; the others keep theirs.
    let mut s = trainer_base(3);
    for pl in &mut s.players {
        let mut mon = InPlay::new(charmander(), 0);
        mon.rotation = Some(Rotation::Asleep);
        mon.energy = vec![fire()];
        pl.active = Some(mon);
    }
    s.players[1].active.as_mut().unwrap().energy.clear();
    s.players[0].hand = vec![festival_grounds()];
    let mut game = Game::from_state(s, 1);
    play_trainer(&mut game, festival_grounds());
    let (mine, theirs) = (&game.state.players[0], &game.state.players[1]);
    assert_eq!(mine.active.as_ref().unwrap().rotation, None);
    assert!(theirs.active.as_ref().unwrap().rotation.is_some());
}

#[test]
fn team_rockets_factory_draws_after_a_team_rocket_supporter() {
    let mut s = trainer_base(3);
    s.stadium = Some((rocket_factory(), 1));
    s.players[0].hand = vec![petrel(), judge(), charmander()];
    let use_stadium = |game: &Game| game.legal_actions().contains(&Action::UseStadium);

    // No Supporter yet this turn: nothing to use.
    let game = Game::from_state(s.clone(), 1);
    assert!(!use_stadium(&game));

    // After Team Rocket's Petrel: draw 2, once.
    let mut game = Game::from_state(s.clone(), 1);
    play_trainer(&mut game, petrel());
    game.step(&Action::Done).unwrap();
    assert!(use_stadium(&game));
    let hand = game.state.players[0].hand.len();
    game.step(&Action::UseStadium).unwrap();
    assert!(in_main(&game));
    assert_eq!(game.state.players[0].hand.len(), hand + 2);
    assert_eq!(logged(&game, EventKind::Draw), vec![(0, None, 2)]);
    assert!(!use_stadium(&game));

    // After Judge (no "Team Rocket" in the name): no.
    let mut game = Game::from_state(s, 1);
    play_trainer(&mut game, judge());
    assert!(!use_stadium(&game));
}

#[test]
fn lumiose_city_benches_a_basic_and_ends_the_turn() {
    let mut s = trainer_base(3);
    s.stadium = Some((lumiose_city(), 1));
    s.players[0].deck = vec![water(), froakie(), water(), charmander()];
    let use_stadium = |game: &Game| game.legal_actions().contains(&Action::UseStadium);

    let mut game = Game::from_state(s.clone(), 1);
    assert!(use_stadium(&game));
    game.step(&Action::UseStadium).unwrap();
    assert_eq!(
        trainer_options(&game),
        (sorted(vec![froakie(), charmander()]), true)
    );
    game.step(&Action::ChooseCard(froakie())).unwrap();
    // The search took its one card, the deck was shuffled and the turn is over.
    assert_eq!((game.state.turn, game.state.current), (4, 1));
    let me = &game.state.players[0];
    assert_eq!(me.bench.len(), 1);
    assert_eq!(me.bench[0].top_card(), froakie());
    assert_eq!(me.deck.len(), 3);
    assert_eq!(logged(&game, EventKind::Shuffle).len(), 1);

    // Done finds nothing and the turn ends all the same.
    let mut game = Game::from_state(s.clone(), 1);
    game.step(&Action::UseStadium).unwrap();
    game.step(&Action::Done).unwrap();
    assert_eq!((game.state.turn, game.state.current), (4, 1));
    assert!(game.state.players[0].bench.is_empty());

    // Either player may use it in their own turn: their deck, their Bench.
    let mut other = s.clone();
    other.turn = 4;
    other.current = 1;
    other.first_player = 0;
    other.players[1].deck = vec![froakie()];
    let mut game = Game::from_state(other, 1);
    game.step(&Action::UseStadium).unwrap();
    game.step(&Action::ChooseCard(froakie())).unwrap();
    assert_eq!(game.state.players[1].bench.len(), 1);
    assert_eq!(game.state.current, 0);

    // A full Bench or an empty deck: not usable.
    let mut full = s.clone();
    full.players[0].bench = vec![InPlay::new(charmander(), 0); 5];
    assert!(!use_stadium(&Game::from_state(full, 1)));
    s.players[0].deck.clear();
    assert!(!use_stadium(&Game::from_state(s, 1)));
}

// ---- Precious Trolley, Energy Recycler, Sacred Ash, Enriching Energy ----

#[test]
fn nighttime_mine_raises_tera_costs() {
    use crate::common::{kangaskhan, with_energy};
    let mine = print("ASC", "197");
    let dragapult = print("TWM", "130"); // Tera, Jet Headbutt [Colorless]
    let can_attack = |attacker: usize, active: InPlay, stadium: bool| {
        let mut s = trainer_base(3);
        s.current = attacker;
        s.players[attacker].active = Some(active);
        s.players[1 - attacker].active = Some(with_energy(kangaskhan(), &[]));
        s.stadium = stadium.then_some((mine, 1));
        Game::from_state(s, 1)
            .legal_actions()
            .contains(&Action::Attack(0))
    };
    let one = |c: CardId| with_energy(c, &[EnergyType::Water]);
    let two = |c: CardId| with_energy(c, &[EnergyType::Water; 2]);
    for attacker in [0, 1] {
        assert!(can_attack(attacker, one(dragapult), false));
        assert!(!can_attack(attacker, one(dragapult), true));
        assert!(can_attack(attacker, two(dragapult), true));
        // A non-Tera Pokémon (Mega Lopunny ex, Gale Thrust [Colorless]) is not touched.
        assert!(can_attack(attacker, one(print("PFL", "84")), true));
    }
}

fn grand_tree() -> CardId {
    print("SCR", "136")
}

fn dreepy() -> CardId {
    print("TWM", "128")
}

fn drakloak() -> CardId {
    print("TWM", "129")
}

fn dragapult() -> CardId {
    print("TWM", "130")
}

#[test]
fn grand_tree_evolves_twice() {
    let mut s = trainer_base(3);
    s.stadium = Some((grand_tree(), 1));
    // The Active has been in play since turn 1; the Benched one was put into play this turn.
    s.players[0].active = Some(InPlay::new(dreepy(), 1));
    s.players[0].bench = vec![InPlay::new(dreepy(), 3)];
    s.players[0].deck = vec![water(), dragapult(), drakloak(), water()];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::UseStadium).unwrap();
    // The deck is hidden: the Stage 1 or `Done`, then only the Pokémon that may evolve.
    assert_eq!(trainer_options(&game), (vec![drakloak()], true));
    game.step(&Action::ChooseCard(drakloak())).unwrap();
    assert_eq!(game.legal_actions(), vec![mine(Slot::Active)]);
    game.step(&mine(Slot::Active)).unwrap();
    // Then the Stage 2 on the same Pokémon.
    assert_eq!(trainer_options(&game), (vec![dragapult()], true));
    game.step(&Action::ChooseCard(dragapult())).unwrap();
    assert!(in_main(&game));
    let me = &game.state.players[0];
    assert_eq!(
        me.active.as_ref().unwrap().cards,
        vec![dreepy(), drakloak(), dragapult()]
    );
    assert_eq!(me.deck.len(), 2);
    assert_eq!(logged(&game, EventKind::Evolve).len(), 2);
    // Once per turn.
    assert!(!game.legal_actions().contains(&Action::UseStadium));
}

#[test]
fn grand_tree_may_stop_after_the_stage_1() {
    let mut s = trainer_base(3);
    s.stadium = Some((grand_tree(), 1));
    s.players[0].active = Some(InPlay::new(dreepy(), 1));
    s.players[0].deck = vec![dragapult(), drakloak()];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::UseStadium).unwrap();
    game.step(&Action::ChooseCard(drakloak())).unwrap();
    game.step(&mine(Slot::Active)).unwrap();
    game.step(&Action::Done).unwrap();
    assert!(in_main(&game));
    let active = game.state.players[0].active.as_ref().unwrap();
    assert_eq!(active.cards, vec![dreepy(), drakloak()]);
    assert_eq!(game.state.players[0].deck.len(), 1);
}

#[test]
fn grand_tree_does_not_evolve_on_the_first_turn() {
    let mut s = trainer_base(1);
    s.stadium = Some((grand_tree(), 1));
    s.players[0].active = Some(InPlay::new(dreepy(), 0));
    s.players[0].deck = vec![drakloak(), water()];
    let game = Game::from_state(s, 1);
    // Nothing can evolve: the Stadium is not offered, and the deck stays untouched.
    assert!(!game.legal_actions().contains(&Action::UseStadium));
    assert_eq!(game.state.players[0].deck.len(), 2);
}

fn spikemuth_gym() -> CardId {
    print("DRI", "169")
}

#[test]
fn spikemuth_gym_finds_a_marnies_pokemon() {
    let impidimp = print("DRI", "134");
    let mut s = trainer_base(3);
    s.stadium = Some((spikemuth_gym(), 1));
    s.players[0].deck = vec![water(), impidimp, charmander(), water()];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::UseStadium).unwrap();
    // Only the Marnie's Pokémon, and Done (the deck is hidden).
    assert_eq!(trainer_options(&game), (vec![impidimp], true));
    game.step(&Action::ChooseCard(impidimp)).unwrap();
    assert!(in_main(&game));
    assert_eq!(game.state.players[0].hand, vec![impidimp]);
    assert_eq!(logged(&game, EventKind::Shuffle).len(), 1);
    // Once per turn.
    assert!(!game.legal_actions().contains(&Action::UseStadium));
}

/// The two halves of Legendary Pyroduct (DLR 94 left, DLR 95 right) and Summit's right half.
fn pyroduct_left() -> CardId {
    print("DLR", "94")
}

fn pyroduct_right() -> CardId {
    print("DLR", "95")
}

fn summit_right() -> CardId {
    print("DLR", "97")
}

#[test]
fn legendary_stadium_halves_play_together() {
    let with_hand = |hand: Vec<CardId>| {
        let mut s = trainer_base(3);
        s.players[0].hand = hand;
        Game::from_state(s, 1)
    };
    // Two different cards: a half alone, two left halves, or halves of two Stadiums can't be played.
    assert_ne!(pyroduct_left(), pyroduct_right());
    assert!(!can_play(
        &with_hand(vec![pyroduct_left()]),
        pyroduct_left()
    ));
    assert!(!can_play(
        &with_hand(vec![pyroduct_right()]),
        pyroduct_right()
    ));
    let two_lefts = with_hand(vec![pyroduct_left(), pyroduct_left()]);
    assert!(!can_play(&two_lefts, pyroduct_left()));
    let mixed = with_hand(vec![pyroduct_left(), summit_right()]);
    assert!(!can_play(&mixed, pyroduct_left()));
    // Left and right together: one Stadium, played from the left half.
    let mut game = with_hand(vec![pyroduct_left(), pyroduct_right(), water()]);
    let before = game.state.cards_of(0).len();
    assert!(can_play(&game, pyroduct_left()));
    assert!(!can_play(&game, pyroduct_right()));
    game.step(&Action::PlayTrainer(pyroduct_left())).unwrap();
    assert_eq!(game.state.stadium, Some((pyroduct_left(), 0)));
    assert_eq!(game.state.players[0].hand, vec![water()]);
    assert_eq!(game.state.cards_of(0).len(), before);
    assert_eq!(logged(&game, EventKind::PlayTrainer).len(), 2);
    // Replaced by another Stadium: both halves go to the discard pile together.
    let mut s = trainer_base(3);
    s.stadium = Some((pyroduct_left(), 1));
    s.players[0].hand = vec![academy()];
    let mut game = Game::from_state(s, 1);
    let theirs = game.state.cards_of(1).len();
    game.step(&Action::PlayTrainer(academy())).unwrap();
    assert_eq!(
        sorted(game.state.players[1].discard.clone()),
        sorted(vec![pyroduct_left(), pyroduct_right()])
    );
    assert_eq!(game.state.cards_of(1).len(), theirs);
}

fn community_center() -> CardId {
    print("TWM", "146")
}

#[test]
fn community_center_heals_after_a_supporter() {
    let mut s = trainer_base(3);
    s.stadium = Some((community_center(), 1));
    s.players[0].hand = vec![judge()];
    let mut hurt = InPlay::new(charmander(), 0);
    hurt.damage = 30;
    s.players[0].active.as_mut().unwrap().damage = 20;
    s.players[0].bench = vec![hurt, InPlay::new(froakie(), 0)];
    s.players[1].active.as_mut().unwrap().damage = 40;
    let use_stadium = |game: &Game| game.legal_actions().contains(&Action::UseStadium);

    // No Supporter yet this turn: nothing to use.
    let game = Game::from_state(s.clone(), 1);
    assert!(!use_stadium(&game));

    // After Judge: 10 off each of my Pokémon, once; theirs stay.
    let mut game = Game::from_state(s.clone(), 1);
    play_trainer(&mut game, judge());
    assert!(use_stadium(&game));
    game.step(&Action::UseStadium).unwrap();
    assert!(in_main(&game));
    let me = &game.state.players[0];
    assert_eq!(me.active.as_ref().unwrap().damage, 10);
    assert_eq!(me.bench[0].damage, 20);
    assert_eq!(me.bench[1].damage, 0);
    assert_eq!(logged(&game, EventKind::Heal).len(), 2);
    assert_eq!(game.state.players[1].active.as_ref().unwrap().damage, 40);
    assert!(!use_stadium(&game));

    // Nothing damaged on my side: not offered even after a Supporter.
    s.players[0].active.as_mut().unwrap().damage = 0;
    s.players[0].bench[0].damage = 0;
    let mut game = Game::from_state(s, 1);
    play_trainer(&mut game, judge());
    assert!(!use_stadium(&game));
}

#[test]
fn lively_stadium_adds_hp_to_basics() {
    let mut s = trainer_base(3);
    s.stadium = Some((lively_stadium(), 0));
    s.players[0].bench = vec![InPlay::new(froakie(), 0)];
    let stage1 = InPlay::new(print("PFL", "12"), 0);
    let mut evolved = InPlay::new(charmander(), 0);
    evolved.cards.push(stage1.top_card());
    s.players[1].bench = vec![evolved];
    let hp = |s: &State, p: usize, slot: Slot| max_hp(s, s.players[p].slot(slot).unwrap());
    // Charmander 80 and Froakie 60, both players'; Charmeleon (Stage 1) 110 gets nothing.
    assert_eq!(hp(&s, 0, Slot::Active), 110);
    assert_eq!(hp(&s, 0, Slot::Bench(0)), 90);
    assert_eq!(hp(&s, 1, Slot::Active), 110);
    assert_eq!(hp(&s, 1, Slot::Bench(0)), 110);
    s.stadium = None;
    assert_eq!(hp(&s, 0, Slot::Active), 80);

    // The extra HP counts: 100 damage does not Knock Out a Charmander under the Stadium.
    let mut s = trainer_base(3);
    s.stadium = Some((lively_stadium(), 0));
    s.players[1].active.as_mut().unwrap().damage = 70;
    s.players[0].active.as_mut().unwrap().energy = vec![energy(EnergyType::Fire); 2];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(0)).unwrap();
    assert!(logged(&game, EventKind::KnockOut).is_empty());
    assert_eq!(game.state.players[1].active.as_ref().unwrap().damage, 100);
}

#[test]
fn grand_tree_keeps_its_own_limits_for_an_eevee_with_boosted_evolution() {
    // Eevee SSP 143 (Boosted Evolution), Vaporeon ex PRE 23 in the deck.
    let (eevee, vaporeon) = (print("SSP", "143"), print("PRE", "23"));
    // First turn, and put into play this turn: Eevee's Ability does not lift Grand Tree's text.
    for (turn, played) in [(1, 0), (3, 3)] {
        let mut s = trainer_base(turn);
        s.stadium = Some((grand_tree(), 1));
        s.players[0].active = Some(InPlay::new(eevee, played));
        s.players[0].deck = vec![vaporeon, water()];
        let game = Game::from_state(s, 1);
        assert!(!game.legal_actions().contains(&Action::UseStadium));
    }
}

#[test]
fn scorching_earth_discards_a_stadium_and_locks_stadiums() {
    use crate::common::{damage_on, setup, with_energy};
    // Chi-Yu MEG 31 Scorching Earth (index 0, [R]): 40, discards their Stadium.
    let chi_yu = print("MEG", "31");
    let board = |stadium: Option<(CardId, usize)>| {
        let mut s = setup(
            with_energy(chi_yu, &[EnergyType::Fire]),
            InPlay::new(charmander(), 0),
        );
        s.stadium = stadium;
        s.players[1].hand = vec![lively_stadium()];
        s
    };
    let can_play_stadium = |game: &Game| {
        game.legal_actions()
            .contains(&Action::PlayTrainer(lively_stadium()))
    };

    let mut game = Game::from_state(board(Some((risky_ruins(), 1))), 1);
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(damage_on(&game, 1, Slot::Active), 40);
    assert_eq!(game.state.stadium, None);
    assert_eq!(game.state.players[1].discard, vec![risky_ruins()]);
    // Their next turn: no Stadium from the hand; the turn after, they may.
    assert_eq!((game.state.turn, game.state.current), (4, 1));
    assert!(!can_play_stadium(&game));
    game.step(&Action::EndTurn).unwrap();
    game.step(&Action::EndTurn).unwrap();
    assert_eq!((game.state.turn, game.state.current), (6, 1));
    assert!(can_play_stadium(&game));

    // My own Stadium is not "their" Stadium: it stays, and no lock.
    let mut game = Game::from_state(board(Some((risky_ruins(), 0))), 1);
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(game.state.stadium, Some((risky_ruins(), 0)));
    assert!(can_play_stadium(&game));

    // No Stadium in play: only the damage, no lock.
    let mut game = Game::from_state(board(None), 1);
    game.step(&Action::Attack(0)).unwrap();
    assert!(can_play_stadium(&game));
}

fn surfing_beach() -> CardId {
    print("MEG", "129")
}

fn levincia() -> CardId {
    print("JTG", "150")
}

fn postwick() -> CardId {
    print("JTG", "154")
}

fn jamming_tower() -> CardId {
    print("TWM", "153")
}

/// Hop's Wooloo: Basic Colorless, Smash Kick 50 for [C, C, C].
fn hops_wooloo() -> CardId {
    print("JTG", "135")
}

#[test]
fn surfing_beach_switches_water_pokemon() {
    let make = |active: CardId, bench: Vec<CardId>| {
        let mut s = trainer_base(3);
        s.stadium = Some((surfing_beach(), 1));
        s.players[0].active = Some(InPlay::new(active, 0));
        s.players[0].bench = bench
            .into_iter()
            .map(|c| {
                let mut m = InPlay::new(c, 0);
                m.damage = 10;
                m
            })
            .collect();
        Game::from_state(s, 1)
    };
    // Charmander (Fire) first on the Bench is not offered; the Water Pokémon behind it is.
    let mut game = make(froakie(), vec![charmander(), froakie()]);
    game.step(&Action::UseStadium).unwrap();
    assert_eq!(game.legal_actions(), vec![mine(Slot::Bench(1))]);
    game.step(&mine(Slot::Bench(1))).unwrap();
    assert!(in_main(&game));
    let p = &game.state.players[0];
    assert_eq!(p.active.as_ref().unwrap().damage, 10);
    assert_eq!(p.bench[1].damage, 0);
    assert_eq!(p.bench[0].top_card(), charmander());
    assert!(!game.legal_actions().contains(&Action::UseStadium));

    // The Active must be Water, and a Water Pokémon must be on the Bench.
    let game = make(charmander(), vec![froakie()]);
    assert!(!game.legal_actions().contains(&Action::UseStadium));
    let game = make(froakie(), vec![charmander()]);
    assert!(!game.legal_actions().contains(&Action::UseStadium));
}

#[test]
fn levincia_takes_lightning_energy_from_the_discard() {
    let lightning = energy(EnergyType::Lightning);
    let make = |discard: Vec<CardId>| {
        let mut s = trainer_base(3);
        s.stadium = Some((levincia(), 1));
        s.players[0].discard = discard;
        Game::from_state(s, 1)
    };
    let pile = vec![
        lightning,
        lightning,
        lightning,
        energy(EnergyType::Fire),
        charmander(),
    ];
    let mut game = make(pile.clone());
    game.step(&Action::UseStadium).unwrap();
    // Only Basic Lightning Energy; up to 2, so `Done` after the first.
    assert_eq!(trainer_options(&game), (vec![lightning], false));
    game.step(&Action::ChooseCard(lightning)).unwrap();
    assert_eq!(trainer_options(&game), (vec![lightning], true));
    game.step(&Action::ChooseCard(lightning)).unwrap();
    // The second one ended the choice.
    assert!(in_main(&game));
    let p = &game.state.players[0];
    assert_eq!(p.hand, vec![lightning, lightning]);
    assert_eq!(p.discard.len(), 3);
    assert!(!game.legal_actions().contains(&Action::UseStadium));

    let mut game = make(pile);
    game.step(&Action::UseStadium).unwrap();
    game.step(&Action::ChooseCard(lightning)).unwrap();
    game.step(&Action::Done).unwrap();
    assert!(in_main(&game));
    assert_eq!(game.state.players[0].hand, vec![lightning]);

    // No Basic Lightning Energy in the discard pile: not offered.
    let game = make(vec![energy(EnergyType::Fire), charmander()]);
    assert!(!game.legal_actions().contains(&Action::UseStadium));
}

#[test]
fn postwick_adds_thirty_to_hops_pokemon() {
    // Player `attacker` (0 or 1) attacks with `card` holding 3 Fire Energy.
    let dealt = |attacker: usize, card: CardId, stadium: Option<CardId>| {
        let mon = with_energy(card, &[EnergyType::Fire; 3]);
        let mut s = setup(mon, InPlay::new(charmander(), 0));
        if attacker == 1 {
            s.players[0].active = Some(InPlay::new(charmander(), 0));
            s.players[1].active = Some(with_energy(card, &[EnergyType::Fire; 3]));
            s.turn = 4;
            s.current = 1;
        }
        s.stadium = stadium.map(|c| (c, 1));
        let mut game = Game::from_state(s, 1);
        game.step(&Action::Attack(0)).unwrap();
        hits(&game, 1 - attacker as u8)[0].1
    };
    // Smash Kick (50), for either player.
    assert_eq!(dealt(0, hops_wooloo(), None), 50);
    assert_eq!(dealt(0, hops_wooloo(), Some(postwick())), 80);
    assert_eq!(dealt(1, hops_wooloo(), Some(postwick())), 80);
    // A Pokémon that is not Hop's gets nothing (Fire Claws 30).
    assert_eq!(dealt(0, charmander(), Some(postwick())), 30);
    // A Stadium is no Tool: Jamming Tower is not involved, but another Stadium replaces it.
    assert_eq!(dealt(0, hops_wooloo(), Some(jamming_tower())), 50);
}

fn mystery_garden() -> CardId {
    print("MEG", "122")
}

/// Latias ex: Basic Psychic.
fn latias() -> CardId {
    print("SSP", "76")
}

#[test]
fn mystery_garden_counts_a_pokemon_that_is_psychic_by_its_ability() {
    // Carbink (printed Fighting) is Fighting and Psychic type in play: 1 Psychic Pokémon.
    let psychic = energy(EnergyType::Psychic);
    let make = |bench: CardId| {
        let mut s = trainer_base(3);
        s.stadium = Some((mystery_garden(), 1));
        s.players[0].bench = vec![InPlay::new(bench, 0)];
        s.players[0].hand = vec![psychic];
        Game::from_state(s, 1)
    };
    let mut game = make(print("ASC", "117"));
    game.step(&Action::UseStadium).unwrap();
    game.step(&Action::ChooseCard(psychic)).unwrap();
    assert_eq!(game.state.players[0].hand, vec![water()]);
    // Without it no Psychic Pokémon is in play: nothing to draw, not offered.
    let game = make(charmander());
    assert!(!game.legal_actions().contains(&Action::UseStadium));
}

#[test]
fn mystery_garden_draws_to_psychic_count() {
    let psychic = energy(EnergyType::Psychic);
    // Player 0 has 3 Psychic Pokémon in play (and a Charmander) and holds `hand`.
    let make = |hand: Vec<CardId>| {
        let mut s = trainer_base(3);
        s.stadium = Some((mystery_garden(), 1));
        s.players[0].active = Some(InPlay::new(latias(), 0));
        s.players[0].bench = vec![
            InPlay::new(latias(), 0),
            InPlay::new(charmander(), 0),
            InPlay::new(latias(), 0),
        ];
        s.players[0].hand = hand;
        s.players[1].active = Some(InPlay::new(latias(), 0));
        s.players[1].bench = vec![InPlay::new(latias(), 0)];
        s.players[1].hand = vec![psychic];
        Game::from_state(s, 1)
    };
    // With an empty deck nothing could be drawn, so it is not offered.
    let mut empty = make(vec![psychic]);
    empty.state.players[0].deck.clear();
    assert!(!empty.legal_actions().contains(&Action::UseStadium));
    let mut game = make(vec![psychic]);
    assert!(game.legal_actions().contains(&Action::UseStadium));
    game.step(&Action::UseStadium).unwrap();
    assert_eq!(trainer_options(&game), (vec![psychic], false));
    game.step(&Action::ChooseCard(psychic)).unwrap();
    // The Energy is discarded, then 3 cards are drawn: as many as the Psychic Pokémon.
    assert!(in_main(&game));
    let p = &game.state.players[0];
    assert_eq!(p.discard, vec![psychic]);
    assert_eq!(p.hand, vec![water(); 3]);
    assert_eq!(
        logged(&game, EventKind::Discard),
        vec![(0, Some(psychic), 0)]
    );
    // Once per turn.
    assert!(!game.legal_actions().contains(&Action::UseStadium));

    // The opponent may use it in their turn: 2 Psychic Pokémon, the Energy and the card they drew.
    game.step(&Action::EndTurn).unwrap();
    assert_eq!(game.state.current, 1);
    assert!(game.legal_actions().contains(&Action::UseStadium));
    game.step(&Action::UseStadium).unwrap();
    game.step(&Action::ChooseCard(psychic)).unwrap();
    assert!(in_main(&game));
    assert_eq!(game.state.players[1].hand, vec![water(); 2]);

    // Energy and 2 other cards: after the discard 1 card is drawn.
    let mut game = make(vec![psychic, judge(), judge()]);
    game.step(&Action::UseStadium).unwrap();
    game.step(&Action::ChooseCard(psychic)).unwrap();
    assert_eq!(
        sorted(game.state.players[0].hand.clone()),
        sorted(vec![judge(), judge(), water()])
    );
    // Energy and 3 other cards would draw nothing: not offered.
    let game = make(vec![psychic, judge(), judge(), judge()]);
    assert!(!game.legal_actions().contains(&Action::UseStadium));
    // No Energy card in the hand: not offered.
    let game = make(vec![judge()]);
    assert!(!game.legal_actions().contains(&Action::UseStadium));
}

fn fossil_quarry() -> CardId {
    print("PBL", "76")
}

#[test]
fn fossil_quarry_benches_up_to_two_antique_items() {
    let (cover, jaw) = (print("SCR", "129"), print("POR", "68"));
    let mut s = trainer_base(3);
    s.stadium = Some((fossil_quarry(), 1));
    s.players[0].deck = vec![cover, charmander(), jaw, water()];
    let mut game = Game::from_state(s.clone(), 1);
    game.step(&Action::UseStadium).unwrap();
    // Only the Antique Items, and Done (the deck is hidden).
    assert_eq!(trainer_options(&game), (sorted(vec![cover, jaw]), true));
    game.step(&Action::ChooseCard(cover)).unwrap();
    game.step(&Action::ChooseCard(jaw)).unwrap();
    assert!(in_main(&game));
    let bench = &game.state.players[0].bench;
    assert_eq!((bench[0].top_card(), bench[1].top_card()), (cover, jaw));
    assert_eq!(max_hp(&game.state, &bench[0]), 60);
    assert_eq!(logged(&game, EventKind::Shuffle).len(), 1);
    // Once per turn.
    assert!(!game.legal_actions().contains(&Action::UseStadium));

    // A full Bench: not offered.
    s.players[0].bench = vec![InPlay::new(charmander(), 0); 5];
    assert!(
        !Game::from_state(s, 1)
            .legal_actions()
            .contains(&Action::UseStadium)
    );
}

fn dizzying_valley() -> CardId {
    print("PFL", "88")
}

fn ange_floette() -> CardId {
    print("CRI", "75")
}

fn prism_tower() -> CardId {
    print("CRI", "80")
}

fn mega_floette() -> CardId {
    print("CRI", "35")
}

#[test]
fn dizzying_valley_keeps_confusion_when_evolving_or_devolving() {
    let charmeleon = print("PFL", "12");
    let evolve = |stadium: Option<CardId>, player: usize| {
        let mut s = blank_state(3 + player as u16, player);
        for pl in &mut s.players {
            pl.active = Some(InPlay::new(charmander(), 0));
            pl.deck = vec![water(); 10];
        }
        let mut mon = InPlay::new(charmander(), 0);
        mon.rotation = Some(Rotation::Confused);
        mon.confusion_counters = 8;
        mon.poisoned = true;
        mon.poison_counters = 4;
        s.players[player].active = Some(mon);
        s.players[player].hand = vec![charmeleon];
        s.stadium = stadium.map(|c| (c, 1 - player));
        let mut game = Game::from_state(s, 1);
        game.step(&Action::Evolve {
            card: charmeleon,
            target: Slot::Active,
        })
        .unwrap();
        game.state.players[player].active.clone().unwrap()
    };
    // Both players' Pokémon: Confused stays with its damage counters, the other Special
    // Conditions (and their counters) still end.
    for player in [0, 1] {
        let kept = evolve(Some(dizzying_valley()), player);
        assert_eq!(kept.rotation, Some(Rotation::Confused));
        assert_eq!(kept.confusion_counters, 8);
        assert!(!kept.poisoned);
        assert_eq!(kept.poison_counters, 0);
        let ended = evolve(None, player);
        assert_eq!((ended.rotation, ended.confusion_counters), (None, 0));
    }
    // Another Stadium changes nothing.
    assert_eq!(evolve(Some(lively_stadium()), 0).rotation, None);

    // Devolving (Strange Timepiece, MEG 128) on a Confused evolved Psychic Pokémon.
    let (ralts, kirlia, timepiece) = (print("MEG", "58"), print("MEG", "59"), print("MEG", "128"));
    for (stadium, confused) in [(Some(dizzying_valley()), true), (None, false)] {
        let mut s = trainer_base(3);
        let mut mon = InPlay::new(kirlia, 1);
        mon.cards = vec![ralts, kirlia];
        mon.rotation = Some(Rotation::Confused);
        mon.confusion_counters = 8;
        s.players[0].active = Some(mon);
        s.players[0].hand = vec![timepiece];
        s.stadium = stadium.map(|c| (c, 1));
        let mut game = Game::from_state(s, 1);
        play_trainer(&mut game, timepiece);
        game.step(&mine(Slot::Active)).unwrap();
        if !in_main(&game) {
            game.step(&Action::ChooseNumber(1)).unwrap();
        }
        let active = game.state.players[0].active.as_ref().unwrap();
        assert_eq!(active.cards, vec![ralts]);
        assert_eq!(active.rotation == Some(Rotation::Confused), confused);
        assert_eq!(active.confusion_counters, if confused { 8 } else { 0 });
    }
}

#[test]
fn ange_floette_replaces_a_prism_tower_and_gives_mega_floette_ex_150_hp() {
    let hp = |s: &State, p: usize, slot: Slot| max_hp(s, s.players[p].slot(slot).unwrap());
    let mut s = trainer_base(3);
    s.players[0].active = Some(InPlay::new(mega_floette(), 0));
    s.players[1].active = Some(InPlay::new(mega_floette(), 0));
    s.players[1].bench = vec![InPlay::new(charmander(), 0)];
    s.players[0].hand = vec![ange_floette()];
    assert_eq!(hp(&s, 0, Slot::Active), 250);
    // Not playable without a Prism Tower in play, or over another Stadium.
    assert!(!can_play(&Game::from_state(s.clone(), 1), ange_floette()));
    s.stadium = Some((lively_stadium(), 1));
    assert!(!can_play(&Game::from_state(s.clone(), 1), ange_floette()));
    // Over the opponent's Prism Tower: it is discarded to its owner's pile.
    s.stadium = Some((prism_tower(), 1));
    let mut game = Game::from_state(s.clone(), 1);
    assert!(can_play(&game, ange_floette()));
    play_trainer(&mut game, ange_floette());
    assert_eq!(game.state.stadium, Some((ange_floette(), 0)));
    assert!(game.state.players[1].discard.contains(&prism_tower()));
    // Each Mega Floette ex, both players', gets +150 HP; other Pokémon do not.
    assert_eq!(hp(&game.state, 0, Slot::Active), 400);
    assert_eq!(hp(&game.state, 1, Slot::Active), 400);
    assert_eq!(hp(&game.state, 1, Slot::Bench(0)), 80);

    // The same turn Prism Tower is played, even though a Stadium was already played.
    let mut s = trainer_base(3);
    s.players[0].hand = vec![prism_tower(), ange_floette()];
    let mut game = Game::from_state(s, 1);
    play_trainer(&mut game, prism_tower());
    assert!(!can_play(&game, prism_tower()));
    assert!(can_play(&game, ange_floette()));
    play_trainer(&mut game, ange_floette());
    assert_eq!(game.state.stadium, Some((ange_floette(), 0)));
    assert!(game.state.players[0].discard.contains(&prism_tower()));
}

#[test]
fn crushing_press_may_discard_a_stadium_for_140_more_damage() {
    // Cetitan ex DRI 65 Crushing Press (140) [W, W, W, C] against Dragapult ex (320 HP).
    let cetitan = print("DRI", "65");
    let resort = print("PR-SV", "45");
    let make = |stadium: Option<(CardId, usize)>| {
        let mut s = setup(
            with_energy(cetitan, &[EnergyType::Water; 4]),
            InPlay::new(dragapult(), 0),
        );
        s.stadium = stadium;
        s
    };
    // A Stadium in play (either player's): Yes / Done.
    let mut game = Game::from_state(make(Some((resort, 1))), 1);
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(game.legal_actions(), vec![Action::Yes, Action::Done]);
    assert_eq!(
        effect_prompt(&game.state).unwrap().kind,
        PromptKind::UseAbility
    );
    assert!(hits(&game, 1).is_empty());
    game.step(&Action::Yes).unwrap();
    assert_eq!(game.state.stadium, None);
    assert_eq!(game.state.players[1].discard, vec![resort]);
    assert_eq!(hits(&game, 1), vec![(Some(dragapult()), 280)]);
    assert_eq!(game.state.turn, 4);
    // Done: the Stadium stays and the damage is the printed one.
    let mut game = Game::from_state(make(Some((resort, 0))), 1);
    game.step(&Action::Attack(0)).unwrap();
    game.step(&Action::Done).unwrap();
    assert_eq!(game.state.stadium, Some((resort, 0)));
    assert_eq!(hits(&game, 1), vec![(Some(dragapult()), 140)]);
    // No Stadium in play: no question, no bonus.
    let mut game = Game::from_state(make(None), 1);
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(game.state.turn, 4);
    assert_eq!(hits(&game, 1), vec![(Some(dragapult()), 140)]);
}

/// Copperajah SFA 42 (Stage 1): Massive Body.
fn copperajah() -> CardId {
    print("SFA", "42")
}

#[test]
fn massive_body_stops_stadiums_from_the_hand() {
    let (poffin, lively) = (poffin(), lively_stadium());
    let board = |active: CardId, bench: Vec<InPlay>| {
        let mut s = trainer_base(3);
        s.players[0].hand = vec![lively, poffin];
        s.players[1].active = Some(InPlay::new(active, 0));
        s.players[1].bench = bench;
        Game::from_state(s, 1)
    };
    // Without Copperajah both can be played.
    let game = board(charmander(), vec![]);
    assert!(can_play(&game, lively));
    assert!(can_play(&game, poffin));
    // Copperajah in the Active Spot: no Stadium, the Item is fine.
    let game = board(copperajah(), vec![]);
    assert!(!can_play(&game, lively));
    assert!(can_play(&game, poffin));
    // On the Bench: nothing.
    let game = board(charmander(), vec![InPlay::new(copperajah(), 0)]);
    assert!(can_play(&game, lively));
    // Its Ability off (Pyroduct switches off Evolution Pokémon): the Stadium can be played.
    let mut game = board(copperajah(), vec![]);
    game.state.stadium = Some((print("DLR", "94"), 1));
    assert!(can_play(&game, lively));
    // Their own Copperajah does not stop them.
    let mut s = trainer_base(3);
    s.players[0].active = Some(InPlay::new(copperajah(), 0));
    s.players[0].hand = vec![lively];
    assert!(can_play(&Game::from_state(s, 1), lively));
}

#[test]
fn world_ender_discards_a_stadium_or_does_nothing() {
    // Eternatus SSP 141 World Ender (index 1): the Stadium goes to its owner's discard pile, then 230.
    let types = [EnergyType::Fire, EnergyType::Darkness, EnergyType::Darkness];
    let eternatus = || with_energy(print("SSP", "141"), &types);
    for owner in [0, 1] {
        let mut s = setup(eternatus(), with_energy(dragapult(), &[]));
        s.stadium = Some((lively_stadium(), owner));
        let mut game = Game::from_state(s, 1);
        game.step(&Action::Attack(1)).unwrap();
        assert_eq!(game.state.stadium, None);
        assert_eq!(game.state.players[owner].discard, vec![lively_stadium()]);
        assert_eq!(hits(&game, 1), vec![(Some(dragapult()), 230)]);
    }

    // No Stadium in play: the attack does nothing, not even damage.
    let s = setup(eternatus(), with_energy(dragapult(), &[]));
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(1)).unwrap();
    assert!(hits(&game, 1).is_empty());
    assert_eq!(game.state.turn, 4);
}

fn celebratory_fanfare() -> CardId {
    print("MEP", "28")
}

#[test]
fn celebratory_fanfare_heals_the_user_and_ends_their_turn() {
    let mut s = trainer_base(3);
    s.stadium = Some((celebratory_fanfare(), 1));
    s.players[0].active.as_mut().unwrap().damage = 20;
    let mut hurt = InPlay::new(froakie(), 0);
    hurt.damage = 10;
    s.players[0].bench = vec![hurt, InPlay::new(froakie(), 0)];
    s.players[1].active.as_mut().unwrap().damage = 40;
    let use_stadium = |game: &Game| game.legal_actions().contains(&Action::UseStadium);

    // My turn: 10 off each of my Pokémon, theirs stay, and my turn ends.
    let mut game = Game::from_state(s.clone(), 1);
    assert!(use_stadium(&game));
    game.step(&Action::UseStadium).unwrap();
    let me = &game.state.players[0];
    assert_eq!(me.active.as_ref().unwrap().damage, 10);
    assert_eq!((me.bench[0].damage, me.bench[1].damage), (0, 0));
    assert_eq!(logged(&game, EventKind::Heal).len(), 2);
    assert_eq!(game.state.players[1].active.as_ref().unwrap().damage, 40);
    assert_eq!((game.state.turn, game.state.current), (4, 1));

    // Their turn: it is theirs to use, healing only their Pokémon, and their turn ends too.
    assert!(use_stadium(&game));
    game.step(&Action::UseStadium).unwrap();
    assert_eq!(game.state.players[1].active.as_ref().unwrap().damage, 30);
    assert_eq!(game.state.players[0].active.as_ref().unwrap().damage, 10);
    assert_eq!((game.state.turn, game.state.current), (5, 0));

    // Nothing damaged on my side: not offered (theirs being damaged does not matter).
    let mut healthy = s.clone();
    healthy.players[0].active.as_mut().unwrap().damage = 0;
    healthy.players[0].bench[0].damage = 0;
    let game = Game::from_state(healthy, 1);
    assert!(!use_stadium(&game));
    assert!(in_main(&game));
}

#[test]
fn celebratory_fanfare_ends_the_turn_only_when_something_heals() {
    // Yveltal 30C 100 (Life-Locked): the Active Pokémon of its owner's opponent can't be healed.
    let mut s = trainer_base(3);
    s.stadium = Some((celebratory_fanfare(), 1));
    s.players[1].bench = vec![InPlay::new(print("30C", "100"), 0)];
    s.players[0].active.as_mut().unwrap().damage = 20;
    let use_stadium = |game: &Game| game.legal_actions().contains(&Action::UseStadium);

    // Only the locked Active is damaged: another effect stops the heal, so the Stadium is used,
    // heals nothing, and the turn goes on.
    let mut game = Game::from_state(s.clone(), 1);
    assert!(use_stadium(&game));
    game.step(&Action::UseStadium).unwrap();
    assert!(in_main(&game));
    assert_eq!(game.state.players[0].active.as_ref().unwrap().damage, 20);
    assert_eq!((game.state.turn, game.state.current), (3, 0));

    // A damaged Benched Pokémon heals, the Active stays damaged, and the turn ends.
    let mut hurt = InPlay::new(froakie(), 0);
    hurt.damage = 30;
    s.players[0].bench = vec![hurt];
    let mut game = Game::from_state(s, 1);
    assert!(use_stadium(&game));
    game.step(&Action::UseStadium).unwrap();
    let me = &game.state.players[0];
    assert_eq!(me.active.as_ref().unwrap().damage, 20);
    assert_eq!(me.bench[0].damage, 20);
    assert_eq!((game.state.turn, game.state.current), (4, 1));
}
