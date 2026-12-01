//! Abilities that look at or search the deck.

use pkm_engine::actions::{Action, Side};
use pkm_engine::cards::{CardId, EnergyType};
use pkm_engine::game::Game;
use pkm_engine::state::{EventKind, InPlay, Slot};
use pkm_engine::testing::{energy, in_main, in_play, logged, options, print};

use crate::common::{
    ability_base, can_use, charmander, choose_slot, froakie, sorted, use_ability, water,
};

fn drakloak() -> CardId {
    print("TWM", "129")
}

fn lillie() -> CardId {
    print("MEG", "119")
}

#[test]
fn recon_directive_once_per_turn_and_private() {
    let mut s = ability_base();
    s.players[0].bench.push(InPlay::new(drakloak(), 0));
    let fire = energy(EnergyType::Fire);
    s.players[0].deck = vec![water(), water(), water(), fire, lillie()];
    let mut game = Game::from_state(s, 1);

    assert!(can_use(&game, Slot::Bench(0)));
    game.step(&use_ability(Slot::Bench(0))).unwrap();
    assert_eq!(game.state.events[0].kind, EventKind::Ability);
    let expected: Vec<Action> = sorted(vec![fire, lillie()])
        .into_iter()
        .map(Action::ChooseCard)
        .collect();
    assert_eq!(game.legal_actions(), expected);

    // Both looked-at cards are logged, to the owner only.
    let reveals: Vec<_> = game
        .state
        .events
        .iter()
        .filter(|e| e.kind == EventKind::Reveal)
        .collect();
    assert_eq!(reveals.len(), 2);
    assert!(reveals.iter().all(|e| e.private_to == Some(0)));

    game.step(&Action::ChooseCard(fire)).unwrap();
    assert!(in_main(&game));
    let p = &game.state.players[0];
    assert_eq!(p.hand, vec![fire]);
    assert_eq!(p.deck, vec![lillie(), water(), water(), water()]);
    assert!(!can_use(&game, Slot::Bench(0)));
}

#[test]
fn recon_directive_needs_a_deck() {
    let mut s = ability_base();
    s.players[0].bench.push(InPlay::new(drakloak(), 0));
    s.players[0].deck.clear();
    assert!(!can_use(&Game::from_state(s.clone(), 1), Slot::Bench(0)));
    s.players[0].deck.push(water());
    assert!(can_use(&Game::from_state(s, 1), Slot::Bench(0)));
}

fn rayquaza() -> CardId {
    print("DLR", "84")
}

fn tatsugiri() -> CardId {
    print("TWM", "131")
}

fn iron_thorns() -> CardId {
    print("TWM", "77")
}

fn judge() -> CardId {
    print("SVI", "176")
}

fn cyrano() -> CardId {
    print("SSP", "170")
}

fn ultra_ball() -> CardId {
    print("MEG", "131")
}

fn fire() -> CardId {
    energy(EnergyType::Fire)
}

fn lightning() -> CardId {
    energy(EnergyType::Lightning)
}

/// Cards of the Reveal events both players see.
fn public_reveals(game: &Game) -> Vec<Option<CardId>> {
    let events = game.state.events.iter();
    let public = events.filter(|e| e.kind == EventKind::Reveal && e.private_to.is_none());
    public.map(|e| e.card).collect()
}

#[test]
fn rulers_roar_attaches_a_basic_energy_from_the_top_four() {
    let mut s = ability_base();
    s.players[0].hand = vec![rayquaza()];
    s.players[0].deck = vec![water(), charmander(), fire(), ultra_ball(), lightning()];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::PlayBasic(rayquaza())).unwrap();
    assert_eq!(game.legal_actions(), vec![Action::Yes, Action::Done]);
    game.step(&Action::Yes).unwrap();
    assert_eq!(options(&game), (sorted(vec![fire(), lightning()]), true));
    game.step(&Action::ChooseCard(fire())).unwrap();
    assert!(in_main(&game));
    let me = &game.state.players[0];
    assert_eq!(me.bench[0].energy, vec![fire()]);
    // The other three go to the bottom in any order; the card below them ends last.
    assert_eq!(me.deck.len(), 4);
    assert_eq!(
        sorted(me.deck[..3].to_vec()),
        sorted(vec![charmander(), ultra_ball(), lightning()])
    );
    assert_eq!(me.deck[3], water());
    assert_eq!(logged(&game, EventKind::Attach), vec![(0, Some(fire()), 0)]);
    // "look at": nothing is revealed to the opponent.
    assert!(public_reveals(&game).is_empty());
}

#[test]
fn rulers_roar_may_find_nothing_and_needs_a_deck() {
    let mut s = ability_base();
    s.players[0].hand = vec![rayquaza()];
    s.players[0].deck = vec![charmander(), fire()];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::PlayBasic(rayquaza())).unwrap();
    game.step(&Action::Yes).unwrap();
    game.step(&Action::Done).unwrap();
    assert!(in_main(&game));
    assert!(game.state.players[0].bench[0].energy.is_empty());
    assert_eq!(game.state.players[0].deck.len(), 2);
    // An empty deck: no offer.
    let mut s = ability_base();
    s.players[0].hand = vec![rayquaza()];
    s.players[0].deck.clear();
    let mut game = Game::from_state(s, 1);
    game.step(&Action::PlayBasic(rayquaza())).unwrap();
    assert!(in_main(&game));
}

#[test]
fn rulers_roar_is_off_under_iron_thorns() {
    let mut s = ability_base();
    s.players[1].active = Some(InPlay::new(iron_thorns(), 0));
    s.players[0].hand = vec![rayquaza()];
    s.players[0].deck = vec![fire(); 5];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::PlayBasic(rayquaza())).unwrap();
    assert!(in_main(&game));
    assert_eq!(game.state.players[0].bench.len(), 1);
}

#[test]
fn attract_customers_finds_a_supporter_in_the_top_six() {
    let mut s = ability_base();
    s.players[0].active = Some(InPlay::new(tatsugiri(), 0));
    // Bottom..top: the Lightning lies below the six cards looked at.
    s.players[0].deck = vec![
        lightning(),
        judge(),
        fire(),
        cyrano(),
        charmander(),
        water(),
        froakie(),
    ];
    let mut game = Game::from_state(s, 1);
    game.step(&use_ability(Slot::Active)).unwrap();
    assert_eq!(options(&game), (sorted(vec![judge(), cyrano()]), true));
    game.step(&Action::ChooseCard(judge())).unwrap();
    assert!(in_main(&game));
    let me = &game.state.players[0];
    assert_eq!(me.hand, vec![judge()]);
    assert_eq!(me.deck.len(), 6);
    assert_eq!(public_reveals(&game), vec![Some(judge())]);
    assert_eq!(logged(&game, EventKind::Shuffle), vec![(0, None, 0)]);
    assert!(!can_use(&game, Slot::Active));
}

#[test]
fn attract_customers_only_works_in_the_active_spot() {
    let mut s = ability_base();
    s.players[0].bench.push(InPlay::new(tatsugiri(), 0));
    s.players[0].deck = vec![judge(); 3];
    assert!(!can_use(&Game::from_state(s, 1), Slot::Bench(0)));
}

#[test]
fn attract_customers_may_decline_and_still_shuffles() {
    let mut s = ability_base();
    s.players[0].active = Some(InPlay::new(tatsugiri(), 0));
    s.players[0].deck = vec![judge(), fire()];
    let mut game = Game::from_state(s, 1);
    game.step(&use_ability(Slot::Active)).unwrap();
    game.step(&Action::Done).unwrap();
    assert!(in_main(&game));
    assert!(game.state.players[0].hand.is_empty());
    assert_eq!(game.state.players[0].deck.len(), 2);
    assert_eq!(logged(&game, EventKind::Shuffle).len(), 1);
}

fn metang() -> CardId {
    print("TEF", "114")
}

fn beldum() -> CardId {
    print("TEF", "113")
}

fn metagross() -> CardId {
    print("CRI", "61")
}

/// Psychic Metang: an Evolution, but not Metal.
fn psychic_metang() -> CardId {
    print("JTG", "62")
}

fn excadrill() -> CardId {
    print("PBL", "65")
}

fn dudunsparce() -> CardId {
    print("TEF", "129")
}

fn genesect_ex() -> CardId {
    print("BLK", "67")
}

fn metal() -> CardId {
    energy(EnergyType::Metal)
}

/// How many Reveal rows `player` sees in the observation.
fn reveal_rows(game: &Game, player: usize) -> usize {
    let reveal = EventKind::Reveal as i32 + 1;
    let obs = game.observe(player);
    obs.events.iter().filter(|r| r[0] == reveal).count()
}

#[test]
fn metal_maker_attaches_metal_from_the_top_four() {
    let mut s = ability_base();
    s.players[0].bench.push(InPlay::new(metang(), 0));
    // Bottom..top: the top four are [beldum, metal, water, metal] (read from the bottom).
    s.players[0].deck = vec![fire(), beldum(), metal(), water(), metal()];
    let mut game = Game::from_state(s, 1);
    game.step(&use_ability(Slot::Bench(0))).unwrap();
    assert_eq!(options(&game), (vec![metal()], true));
    // The cards looked at are private: only I see them, and only I see the choices.
    assert_eq!(reveal_rows(&game, 0), 4);
    assert_eq!(reveal_rows(&game, 1), 0);
    assert_eq!(game.observe(1).choices, [0; 64]);
    game.step(&Action::ChooseCard(metal())).unwrap();
    // The held card goes to any of my Pokémon.
    assert_eq!(
        game.legal_actions(),
        vec![
            choose_slot(Side::Mine, Slot::Active),
            choose_slot(Side::Mine, Slot::Bench(0))
        ]
    );
    game.step(&choose_slot(Side::Mine, Slot::Bench(0))).unwrap();
    assert_eq!(options(&game), (vec![metal()], true));
    game.step(&Action::ChooseCard(metal())).unwrap();
    game.step(&choose_slot(Side::Mine, Slot::Active)).unwrap();
    // Nothing Metal is left: only Done.
    assert_eq!(game.legal_actions(), vec![Action::Done]);
    game.step(&Action::Done).unwrap();
    assert!(in_main(&game));
    let me = &game.state.players[0];
    assert_eq!(me.bench[0].energy, vec![metal()]);
    assert_eq!(me.active.as_ref().unwrap().energy, vec![metal()]);
    assert_eq!(me.deck.len(), 3);
    assert_eq!(
        sorted(me.deck[..2].to_vec()),
        sorted(vec![beldum(), water()])
    );
    assert_eq!(me.deck[2], fire());
    assert_eq!(logged(&game, EventKind::Attach).len(), 2);
    assert!(!can_use(&game, Slot::Bench(0)));

    // No Metal Energy to find still opens the decision (it tells the opponent nothing).
    let mut s = ability_base();
    s.players[0].bench.push(InPlay::new(metang(), 0));
    s.players[0].deck = vec![fire(), beldum(), water()];
    let mut game = Game::from_state(s, 1);
    game.step(&use_ability(Slot::Bench(0))).unwrap();
    assert_eq!(game.legal_actions(), vec![Action::Done]);
    game.step(&Action::Done).unwrap();
    assert_eq!(game.state.players[0].deck.len(), 3);
    // An empty deck: no Ability.
    let mut s = ability_base();
    s.players[0].bench.push(InPlay::new(metang(), 0));
    s.players[0].deck.clear();
    assert!(!can_use(&Game::from_state(s, 1), Slot::Bench(0)));
}

#[test]
fn metallic_signal_finds_evolution_metal_pokemon() {
    let mut s = ability_base();
    s.players[0].active = Some(InPlay::new(genesect_ex(), 0));
    s.players[0].deck = vec![
        psychic_metang(),
        metang(),
        metagross(),
        beldum(),
        excadrill(),
    ];
    let mut game = Game::from_state(s, 1);
    game.step(&use_ability(Slot::Active)).unwrap();
    assert_eq!(
        options(&game),
        (sorted(vec![metang(), metagross(), excadrill()]), true)
    );
    game.step(&Action::ChooseCard(metang())).unwrap();
    game.step(&Action::ChooseCard(excadrill())).unwrap();
    // Two found: the search is over.
    assert!(in_main(&game));
    let me = &game.state.players[0];
    assert_eq!(sorted(me.hand.clone()), sorted(vec![metang(), excadrill()]));
    assert_eq!(me.deck.len(), 3);
    assert_eq!(logged(&game, EventKind::Shuffle), vec![(0, None, 0)]);
    // "reveal them": both are public.
    assert_eq!(
        public_reveals(&game),
        vec![Some(metang()), Some(excadrill())]
    );
    assert!(!can_use(&game, Slot::Active));
}

#[test]
fn run_away_draw_shuffles_dudunsparce_in() {
    let mut s = ability_base();
    s.players[0].bench.push(in_play(dudunsparce(), &[water()]));
    let mut game = Game::from_state(s.clone(), 1);
    game.step(&use_ability(Slot::Bench(0))).unwrap();
    assert!(in_main(&game));
    let me = &game.state.players[0];
    assert!(me.bench.is_empty());
    assert_eq!(me.hand.len(), 3);
    // 10 cards, 3 drawn, the Pokémon and its Energy shuffled in.
    assert_eq!(me.deck.len(), 9);
    assert!(me.deck.contains(&dudunsparce()));
    assert_eq!(logged(&game, EventKind::Draw), vec![(0, None, 3)]);
    assert_eq!(logged(&game, EventKind::Shuffle), vec![(0, None, 0)]);

    // An empty deck: no Ability.
    s.players[0].deck.clear();
    assert!(!can_use(&Game::from_state(s, 1), Slot::Bench(0)));
}
