//! Abilities that look at or search the deck.

use pkm_engine::actions::{Action, Side};
use pkm_engine::cards::{CardId, EnergyType};
use pkm_engine::game::Game;
use pkm_engine::state::{EventKind, InPlay, Slot};
use pkm_engine::testing::{
    blank_state, coin_seed, energy, in_main, in_play, logged, options, print,
};

use crate::common::{
    ability_base, can_use, charmander, choose_slot, evolved, froakie, kangaskhan, mine, setup,
    sorted, use_ability, water,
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

fn thwackey() -> CardId {
    print("TWM", "15")
}

fn dipplin() -> CardId {
    print("TWM", "18")
}

fn flutter_mane() -> CardId {
    print("TEF", "78")
}

fn fan_rotom() -> CardId {
    print("SCR", "118")
}

fn hoothoot() -> CardId {
    print("SCR", "114")
}

fn noctowl() -> CardId {
    print("SCR", "115")
}

fn terapagos() -> CardId {
    print("SCR", "128")
}

fn poke_ball() -> CardId {
    print("SVI", "185")
}

#[test]
fn thwackey_searches_with_festival_lead_active() {
    let mut s = ability_base();
    s.players[0].bench.push(InPlay::new(thwackey(), 0));
    s.players[0].deck = vec![water(), lillie(), charmander(), water()];
    // Charmander has no Festival Lead.
    assert!(!can_use(&Game::from_state(s.clone(), 1), Slot::Bench(0)));

    // The Active prints Festival Lead, but its Abilities are off (Midnight Fluttering).
    let mut off = s.clone();
    off.players[0].active = Some(InPlay::new(dipplin(), 0));
    off.players[1].active = Some(InPlay::new(flutter_mane(), 0));
    assert!(!can_use(&Game::from_state(off, 1), Slot::Bench(0)));

    s.players[0].active = Some(InPlay::new(dipplin(), 0));
    let mut game = Game::from_state(s, 1);
    assert!(can_use(&game, Slot::Bench(0)));
    game.step(&use_ability(Slot::Bench(0))).unwrap();
    // "A card" of any kind: one is taken (rulebook update of February 2026), no `Done`.
    assert_eq!(
        options(&game),
        (sorted(vec![water(), lillie(), charmander()]), false)
    );
    game.step(&Action::ChooseCard(lillie())).unwrap();
    assert!(in_main(&game));
    let me = &game.state.players[0];
    assert_eq!(me.hand, vec![lillie()]);
    assert_eq!(me.deck.len(), 3);
    assert_eq!(logged(&game, EventKind::Shuffle), vec![(0, None, 0)]);
    assert!(!can_use(&game, Slot::Bench(0)));
    // A plain search is private: nothing is revealed.
    assert!(logged(&game, EventKind::Reveal).is_empty());
}

#[test]
fn fan_call_only_on_first_turn() {
    let rotom_deck = vec![
        charmander(),
        kangaskhan(),
        terapagos(),
        hoothoot(),
        noctowl(),
        fan_rotom(),
    ];
    let build = |turn: u16, current: usize| {
        let mut s = blank_state(turn, current);
        for pl in &mut s.players {
            pl.active = Some(InPlay::new(charmander(), 0));
            pl.deck = vec![water(); 10];
        }
        s.players[current].bench.push(InPlay::new(fan_rotom(), 0));
        s.players[current].bench.push(InPlay::new(fan_rotom(), 0));
        s.players[current].deck = rotom_deck.clone();
        s
    };
    // Turn 1 of the first player, turn 2 of the second player.
    for (turn, current) in [(1, 0), (2, 1)] {
        let mut game = Game::from_state(build(turn, current), 1);
        assert!(can_use(&game, Slot::Bench(0)));
        game.step(&use_ability(Slot::Bench(0))).unwrap();
        // Colorless Pokémon with 100 HP or less (Evolutions too), the deck is hidden.
        assert_eq!(
            options(&game),
            (sorted(vec![hoothoot(), noctowl(), fan_rotom()]), true)
        );
        game.step(&Action::ChooseCard(hoothoot())).unwrap();
        game.step(&Action::ChooseCard(noctowl())).unwrap();
        game.step(&Action::Done).unwrap();
        assert!(in_main(&game));
        let me = &game.state.players[current];
        assert_eq!(sorted(me.hand.clone()), sorted(vec![hoothoot(), noctowl()]));
        // Found cards are revealed; the deck is shuffled.
        assert_eq!(logged(&game, EventKind::Reveal).len(), 2);
        assert_eq!(logged(&game, EventKind::Shuffle).len(), 1);
        // Only one Fan Call per turn, from either Fan Rotom.
        assert!(!can_use(&game, Slot::Bench(0)));
        assert!(!can_use(&game, Slot::Bench(1)));
    }
    // Turn 3 is the first player's second turn; turn 4 the second player's.
    assert!(!can_use(&Game::from_state(build(3, 0), 1), Slot::Bench(0)));
    assert!(!can_use(&Game::from_state(build(4, 1), 1), Slot::Bench(0)));
}

#[test]
fn jewel_seeker_needs_tera() {
    let mut s = ability_base();
    s.players[0].bench.push(InPlay::new(hoothoot(), 0));
    s.players[0].hand = vec![noctowl()];
    s.players[0].deck = vec![water(), lillie(), poke_ball(), charmander(), lillie()];
    let evolve = Action::Evolve {
        card: noctowl(),
        target: Slot::Bench(0),
    };

    // No Tera Pokémon in play: nothing is offered.
    let mut game = Game::from_state(s.clone(), 1);
    game.step(&evolve).unwrap();
    assert!(in_main(&game));
    assert!(game.state.players[0].hand.is_empty());

    s.players[0].bench.push(InPlay::new(terapagos(), 0));
    let mut game = Game::from_state(s, 1);
    game.step(&evolve).unwrap();
    assert_eq!(game.legal_actions(), vec![Action::Yes, Action::Done]);
    game.step(&Action::Yes).unwrap();
    assert_eq!(options(&game), (sorted(vec![lillie(), poke_ball()]), true));
    game.step(&Action::ChooseCard(lillie())).unwrap();
    game.step(&Action::ChooseCard(poke_ball())).unwrap();
    assert!(in_main(&game));
    let me = &game.state.players[0];
    assert_eq!(sorted(me.hand.clone()), sorted(vec![lillie(), poke_ball()]));
    assert_eq!(me.deck.len(), 3);
    // "Reveal them": the opponent sees both cards.
    assert_eq!(logged(&game, EventKind::Reveal).len(), 2);
    assert_eq!(logged(&game, EventKind::Shuffle), vec![(0, None, 0)]);
}

#[test]
fn grimmsnarl_attaches_darkness_to_marnies() {
    let (impidimp, morgrem, grimmsnarl) = (
        print("DRI", "134"),
        print("DRI", "135"),
        print("DRI", "136"),
    );
    let dark = energy(EnergyType::Darkness);
    let mut s = ability_base();
    s.players[0].active = Some(InPlay::new(morgrem, 0));
    s.players[0].bench = vec![InPlay::new(impidimp, 0), InPlay::new(charmander(), 0)];
    s.players[0].hand = vec![grimmsnarl];
    s.players[0].deck = vec![dark, water(), dark, dark];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Evolve {
        card: grimmsnarl,
        target: Slot::Active,
    })
    .unwrap();
    assert_eq!(game.legal_actions(), vec![Action::Yes, Action::Done]);
    game.step(&Action::Yes).unwrap();
    game.step(&Action::ChooseCard(dark)).unwrap();
    // Only the Marnie's Pokémon may take it, not Charmander.
    assert_eq!(
        game.legal_actions(),
        vec![mine(Slot::Active), mine(Slot::Bench(0))]
    );
    game.step(&mine(Slot::Active)).unwrap();
    game.step(&Action::ChooseCard(dark)).unwrap();
    game.step(&mine(Slot::Bench(0))).unwrap();
    game.step(&Action::Done).unwrap();
    assert!(in_main(&game));
    let p = &game.state.players[0];
    assert_eq!(p.active.as_ref().unwrap().energy, vec![dark]);
    assert_eq!(p.bench[0].energy, vec![dark]);
    assert_eq!(sorted(p.deck.clone()), sorted(vec![water(), dark]));
    assert_eq!(logged(&game, EventKind::Shuffle).len(), 1);
}

#[test]
fn champions_call_finds_a_cynthias_pokemon() {
    // Cynthia's Gabite DRI 103; Cynthia's Gible DRI 102, Cynthia's Garchomp ex DRI 104.
    let (gabite, gible, garchomp) = (
        print("DRI", "103"),
        print("DRI", "102"),
        print("DRI", "104"),
    );
    let mut s = ability_base();
    s.players[0].bench.push(InPlay::new(gabite, 0));
    // A Cynthia's Trainer is not a Pokémon.
    let cynthia = print("DRI", "119");
    s.players[0].deck = vec![gible, garchomp, charmander(), cynthia];
    let mut game = Game::from_state(s, 1);
    game.step(&use_ability(Slot::Bench(0))).unwrap();
    assert_eq!(options(&game), (sorted(vec![gible, garchomp]), true));
    game.step(&Action::ChooseCard(garchomp)).unwrap();
    assert!(in_main(&game));
    let me = &game.state.players[0];
    assert_eq!(me.hand, vec![garchomp]);
    assert_eq!(me.deck.len(), 3);
    assert_eq!(logged(&game, EventKind::Shuffle), vec![(0, None, 0)]);
    // "reveal it": public.
    assert!(game.state.events.iter().any(|e| e.kind == EventKind::Reveal
        && e.private_to.is_none()
        && e.card == Some(garchomp)));
    assert!(!can_use(&game, Slot::Bench(0)));
}

#[test]
fn bonded_by_the_journey_finds_ethans_adventure() {
    // Ethan's Quilava DRI 33; Ethan's Adventure DRI 165, Ethan's Cyndaquil is not a card of that name.
    let (quilava, adventure) = (print("DRI", "33"), print("DRI", "165"));
    let mut s = ability_base();
    s.players[0].active = Some(InPlay::new(quilava, 0));
    s.players[0].deck = vec![adventure, adventure, charmander(), lillie()];
    let mut game = Game::from_state(s, 1);
    game.step(&use_ability(Slot::Active)).unwrap();
    assert_eq!(options(&game), (vec![adventure], true));
    game.step(&Action::ChooseCard(adventure)).unwrap();
    assert!(in_main(&game));
    let me = &game.state.players[0];
    assert_eq!(me.hand, vec![adventure]);
    assert_eq!(me.deck.len(), 3);
    assert_eq!(logged(&game, EventKind::Shuffle), vec![(0, None, 0)]);
    assert!(!can_use(&game, Slot::Active));
}

#[test]
fn drilbur_discards_fighting_energy_from_deck() {
    let drilbur = print("TEF", "85");
    let f = energy(EnergyType::Fighting);
    let mut s = ability_base();
    s.players[0].hand = vec![drilbur];
    s.players[0].deck = vec![f, water(), f, f, f];
    let play = || {
        let mut game = Game::from_state(s.clone(), 1);
        game.step(&Action::PlayBasic(drilbur)).unwrap();
        game
    };
    let shuffles = |game: &Game| logged(game, EventKind::Shuffle).len();
    let mut game = play();
    game.step(&Action::Yes).unwrap();
    // A deck search: `Done` is always there.
    assert_eq!(options(&game), (vec![f], true));
    for _ in 0..3 {
        game.step(&Action::ChooseCard(f)).unwrap();
    }
    assert!(in_main(&game));
    let me = &game.state.players[0];
    assert_eq!(me.discard, vec![f; 3]);
    assert_eq!(sorted(me.deck.clone()), sorted(vec![f, water()]));
    assert_eq!(logged(&game, EventKind::Discard).len(), 3);
    assert_eq!(shuffles(&game), 1);
    // Declined (`Done` at once): no search, no shuffle.
    let mut game = play();
    game.step(&Action::Done).unwrap();
    assert!(in_main(&game));
    assert_eq!(shuffles(&game), 0);
    assert_eq!(game.state.players[0].deck, vec![f, water(), f, f, f]);
    // Used, nothing taken: the deck was searched, so it is shuffled.
    let mut game = play();
    game.step(&Action::Yes).unwrap();
    game.step(&Action::Done).unwrap();
    assert!(in_main(&game));
    assert!(game.state.players[0].discard.is_empty());
    assert_eq!(shuffles(&game), 1);
}

fn mamoswine_ex() -> CardId {
    print("JTG", "79")
}

fn metagross_ex() -> CardId {
    print("DRI", "145")
}

fn frillish() -> CardId {
    print("WHT", "44")
}

fn yanmega_ex() -> CardId {
    print("DRI", "3")
}

#[test]
fn mammoth_hauler_searches_a_pokemon() {
    let mut s = ability_base();
    s.players[0].bench.push(InPlay::new(mamoswine_ex(), 0));
    let fire = energy(EnergyType::Fire);
    s.players[0].deck = vec![water(), fire, froakie(), lillie(), charmander()];
    let mut game = Game::from_state(s, 1);
    assert!(can_use(&game, Slot::Bench(0)));
    game.step(&use_ability(Slot::Bench(0))).unwrap();
    // Any Pokémon, and Done (the deck is hidden): no Trainer, no Energy.
    assert_eq!(
        options(&game),
        (sorted(vec![froakie(), charmander()]), true)
    );
    game.step(&Action::ChooseCard(froakie())).unwrap();
    assert!(in_main(&game));
    let me = &game.state.players[0];
    assert_eq!(me.hand, vec![froakie()]);
    assert_eq!(me.deck.len(), 4);
    assert_eq!(logged(&game, EventKind::Shuffle), vec![(0, None, 0)]);
    // "reveal it": public.
    assert!(game.state.events.iter().any(|e| e.kind == EventKind::Reveal
        && e.private_to.is_none()
        && e.card == Some(froakie())));
    // Once per turn.
    assert!(!can_use(&game, Slot::Bench(0)));

    // An empty deck: not offered.
    let mut s = ability_base();
    s.players[0].bench.push(InPlay::new(mamoswine_ex(), 0));
    s.players[0].deck.clear();
    assert!(!can_use(&Game::from_state(s, 1), Slot::Bench(0)));
}

fn x_boot_board(deck: Vec<CardId>) -> Game {
    let mut s = ability_base();
    s.players[0].bench = vec![
        InPlay::new(metagross_ex(), 0),
        InPlay::new(frillish(), 0),
        InPlay::new(froakie(), 0),
    ];
    s.players[0].deck = deck;
    Game::from_state(s, 1)
}

#[test]
fn x_boot_attaches_psychic_and_metal() {
    let (psychic, metal) = (energy(EnergyType::Psychic), energy(EnergyType::Metal));
    let deck = vec![water(), psychic, metal, psychic];
    let mut game = x_boot_board(deck.clone());
    assert!(can_use(&game, Slot::Bench(0)));
    game.step(&use_ability(Slot::Bench(0))).unwrap();
    // First a Basic Psychic Energy (or Done): the deck is hidden.
    assert_eq!(
        game.legal_actions(),
        vec![Action::ChooseCard(psychic), Action::Done]
    );
    game.step(&Action::ChooseCard(psychic)).unwrap();
    // Only Psychic and Metal Pokémon: not Froakie, not the Active Charmander.
    assert_eq!(
        game.legal_actions(),
        vec![mine(Slot::Bench(0)), mine(Slot::Bench(1))]
    );
    game.step(&mine(Slot::Bench(1))).unwrap();
    // Then a Basic Metal Energy.
    assert_eq!(
        game.legal_actions(),
        vec![Action::ChooseCard(metal), Action::Done]
    );
    game.step(&Action::ChooseCard(metal)).unwrap();
    assert_eq!(
        game.legal_actions(),
        vec![mine(Slot::Bench(0)), mine(Slot::Bench(1))]
    );
    game.step(&mine(Slot::Bench(0))).unwrap();
    assert!(in_main(&game));
    let me = &game.state.players[0];
    assert_eq!(me.bench[1].energy, vec![psychic]);
    assert_eq!(me.bench[0].energy, vec![metal]);
    assert!(me.bench[2].energy.is_empty());
    assert_eq!(sorted(me.deck.clone()), sorted(vec![water(), psychic]));
    assert_eq!(logged(&game, EventKind::Shuffle), vec![(0, None, 0)]);
    assert!(!can_use(&game, Slot::Bench(0)));

    // Done after the first Energy: only 1 attached, still shuffled.
    let mut game = x_boot_board(deck.clone());
    game.step(&use_ability(Slot::Bench(0))).unwrap();
    game.step(&Action::ChooseCard(psychic)).unwrap();
    game.step(&mine(Slot::Bench(1))).unwrap();
    game.step(&Action::Done).unwrap();
    assert!(in_main(&game));
    assert_eq!(game.state.players[0].bench[1].energy, vec![psychic]);
    assert!(game.state.players[0].bench[0].energy.is_empty());
    assert_eq!(logged(&game, EventKind::Shuffle).len(), 1);

    // Nothing to find: it is offered with a non-empty deck, and attaches nothing.
    let mut game = x_boot_board(vec![water(), water()]);
    game.step(&use_ability(Slot::Bench(0))).unwrap();
    game.step(&Action::Done).unwrap();
    game.step(&Action::Done).unwrap();
    assert!(in_main(&game));

    // An empty deck: not offered.
    assert!(!can_use(&x_boot_board(vec![]), Slot::Bench(0)));
}

fn switch() -> CardId {
    print("MEG", "130")
}

fn mega_latias_ex() -> CardId {
    print("MEG", "100")
}

fn festival_grounds() -> CardId {
    print("TWM", "149")
}

#[test]
fn buzzing_boost_is_offered_after_its_owners_attack_moved_it() {
    // Kilowattrel ex SSP 68's Return Charge switches in Yanmega ex: Buzzing Boost is offered
    // after the attack, before the turn ends (https://compendium.pokegym.net/ruling/44/).
    let grass = energy(EnergyType::Grass);
    let mut s = ability_base();
    s.players[0].active = Some(in_play(
        print("SSP", "68"),
        &[energy(EnergyType::Lightning)],
    ));
    s.players[0].bench = vec![InPlay::new(yanmega_ex(), 0)];
    s.players[0].deck = vec![water(), grass, grass];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(0)).unwrap();
    game.step(&mine(Slot::Bench(0))).unwrap();
    assert_eq!(game.state.decision_player(), 0);
    assert_eq!(game.legal_actions(), vec![Action::Yes, Action::Done]);
    game.step(&Action::Yes).unwrap();
    game.step(&Action::ChooseCard(grass)).unwrap();
    game.step(&Action::ChooseCard(grass)).unwrap();
    game.step(&Action::Done).unwrap();
    // Then the turn ends.
    assert_eq!((game.state.turn, game.state.current), (4, 1));
    let me = &game.state.players[0];
    assert_eq!(me.active.as_ref().unwrap().energy, vec![grass, grass]);
}

#[test]
fn buzzing_boost_after_moving_to_active() {
    let grass = energy(EnergyType::Grass);
    let board = |deck: Vec<CardId>| {
        let mut s = ability_base();
        s.players[0].active = Some(in_play(charmander(), &[water()]));
        s.players[0].bench = vec![InPlay::new(yanmega_ex(), 0)];
        s.players[0].hand = vec![switch(), switch()];
        s.players[0].deck = deck;
        s
    };
    let deck = vec![water(), grass, grass, grass, grass];
    // Not an Ability to use: it answers a move.
    let mut game = Game::from_state(board(deck.clone()), 1);
    assert!(!can_use(&game, Slot::Bench(0)));

    // A retreat to the Active Spot: offered after it, up to 3 Basic Grass Energy on it.
    game.step(&Action::Retreat { to: 0 }).unwrap();
    assert_eq!(game.legal_actions(), vec![Action::Yes, Action::Done]);
    game.step(&Action::Yes).unwrap();
    assert_eq!(
        game.legal_actions(),
        vec![Action::ChooseCard(grass), Action::Done]
    );
    for _ in 0..3 {
        game.step(&Action::ChooseCard(grass)).unwrap();
    }
    assert!(in_main(&game));
    let me = &game.state.players[0];
    assert_eq!(me.active.as_ref().unwrap().energy, vec![grass; 3]);
    assert_eq!(sorted(me.deck.clone()), sorted(vec![water(), grass]));
    assert_eq!(logged(&game, EventKind::Shuffle).len(), 1);
    assert_eq!(
        logged(&game, EventKind::Ability),
        vec![(0, Some(yanmega_ex()), 0)]
    );
    assert!(!can_use(&game, Slot::Active));
    // Later this turn it moves to the Bench and back: once per turn, so not offered again.
    game.step(&Action::PlayTrainer(switch())).unwrap();
    game.step(&mine(Slot::Bench(0))).unwrap();
    assert!(in_main(&game));
    game.step(&Action::PlayTrainer(switch())).unwrap();
    game.step(&mine(Slot::Bench(0))).unwrap();
    assert!(in_main(&game));
    let active = game.state.players[0].active.as_ref().unwrap();
    assert_eq!(active.top_card(), yanmega_ex());
    assert_eq!(logged(&game, EventKind::Ability).len(), 1);

    // Declined: nothing happens, and the next move this turn offers it again; fewer than 3 with Done.
    let mut game = Game::from_state(board(deck.clone()), 1);
    game.step(&Action::Retreat { to: 0 }).unwrap();
    game.step(&Action::Done).unwrap();
    assert!(in_main(&game));
    assert!(
        game.state.players[0]
            .active
            .as_ref()
            .unwrap()
            .energy
            .is_empty()
    );
    game.step(&Action::PlayTrainer(switch())).unwrap();
    game.step(&mine(Slot::Bench(0))).unwrap();
    game.step(&Action::PlayTrainer(switch())).unwrap();
    game.step(&mine(Slot::Bench(0))).unwrap();
    assert_eq!(game.legal_actions(), vec![Action::Yes, Action::Done]);
    game.step(&Action::Yes).unwrap();
    game.step(&Action::ChooseCard(grass)).unwrap();
    game.step(&Action::Done).unwrap();
    assert!(in_main(&game));
    assert_eq!(
        game.state.players[0].active.as_ref().unwrap().energy,
        vec![grass]
    );

    // An empty deck: nothing is offered.
    let mut game = Game::from_state(board(vec![]), 1);
    game.step(&Action::Retreat { to: 0 }).unwrap();
    assert!(in_main(&game));

    // Switched in by an attack (Mega Latias ex's Strafe): offered once the attack is over, before
    // the turn ends. Also with Festival Grounds in play, where a second attack may follow the first
    // (Yanmega ex has no Festival Lead, so the turn passes). Declined here.
    for stadium in [None, Some((festival_grounds(), 0))] {
        let mut s = board(deck.clone());
        s.players[0].active = Some(in_play(mega_latias_ex(), &[water()]));
        s.stadium = stadium;
        let mut game = Game::from_state(s, 1);
        game.step(&Action::Attack(0)).unwrap();
        game.step(&mine(Slot::Bench(0))).unwrap();
        assert_eq!(game.legal_actions(), vec![Action::Yes, Action::Done]);
        game.step(&Action::Done).unwrap();
        assert_eq!(game.state.current, 1);
        let me = &game.state.players[0];
        assert_eq!(me.active.as_ref().unwrap().top_card(), yanmega_ex());
        assert!(me.active.as_ref().unwrap().energy.is_empty());
        assert!(logged(&game, EventKind::Ability).is_empty());
    }
    // Switched in by a Supporter an attack uses (Ninetales MEG 20 discards Kieran TWM 154 from
    // the top of the deck): its frame sits on the attack's, and nothing is offered between them;
    // it is offered after the attack.
    for stadium in [None, Some((festival_grounds(), 0))] {
        let mut s = board(deck.clone());
        s.players[0].active = Some(in_play(print("MEG", "20"), &[water()]));
        s.players[0].deck.push(print("TWM", "154"));
        s.stadium = stadium;
        let mut game = Game::from_state(s, 1);
        game.step(&Action::Attack(0)).unwrap();
        game.step(&Action::ChooseNumber(0)).unwrap();
        game.step(&mine(Slot::Bench(0))).unwrap();
        assert_eq!(game.legal_actions(), vec![Action::Yes, Action::Done]);
        game.step(&Action::Done).unwrap();
        assert_eq!(game.state.current, 1);
        let me = &game.state.players[0];
        assert_eq!(me.active.as_ref().unwrap().top_card(), yanmega_ex());
        assert!(logged(&game, EventKind::Ability).is_empty());
    }
}

fn nincada() -> CardId {
    print("MEG", "16")
}

fn ninjask() -> CardId {
    print("MEG", "17")
}

fn shedinja() -> CardId {
    print("MEG", "61")
}

fn wurmple() -> CardId {
    print("ASC", "11")
}

fn silcoon() -> CardId {
    print("ASC", "12")
}

fn cascoon() -> CardId {
    print("ASC", "14")
}

fn rapidash() -> CardId {
    print("DRI", "30")
}

fn morpeko() -> CardId {
    print("TWM", "72")
}

fn sawsbuck() -> CardId {
    print("TEF", "17")
}

fn jamming_tower() -> CardId {
    print("TWM", "153")
}

fn gravity_mountain() -> CardId {
    print("SSP", "177")
}

/// Turn 3: my Active `basic` (put into play on turn 1) evolves into `evolution` from my hand;
/// `bench` Froakie sit on my Bench. The Ability's offer is open.
fn evolving(basic: CardId, evolution: CardId, bench: usize, deck: Vec<CardId>) -> Game {
    let mut s = ability_base();
    s.players[0].active = Some(InPlay::new(basic, 1));
    s.players[0].hand = vec![evolution];
    s.players[0].bench = vec![InPlay::new(froakie(), 0); bench];
    s.players[0].deck = deck;
    let mut game = Game::from_state(s, 1);
    let target = Slot::Active;
    game.step(&Action::Evolve {
        card: evolution,
        target,
    })
    .unwrap();
    game
}

#[test]
fn ninjask_puts_a_shedinja_onto_the_bench_when_evolving() {
    let deck = vec![water(), shedinja(), shedinja(), lillie()];
    let mut game = evolving(nincada(), ninjask(), 0, deck.clone());
    assert_eq!(game.legal_actions(), vec![Action::Yes, Action::Done]);
    game.step(&Action::Yes).unwrap();
    // The Shedinja is a Stage 1: it goes onto the Bench anyway. Two copies are one option.
    assert_eq!(options(&game), (vec![shedinja()], true));
    game.step(&Action::ChooseCard(shedinja())).unwrap();
    assert!(in_main(&game));
    let me = &game.state.players[0];
    assert_eq!(me.bench.len(), 1);
    assert_eq!(me.bench[0].top_card(), shedinja());
    assert_eq!(
        sorted(me.deck.clone()),
        sorted(vec![water(), shedinja(), lillie()])
    );
    assert_eq!(logged(&game, EventKind::Shuffle).len(), 1);
    assert_eq!(
        logged(&game, EventKind::Bench),
        vec![(0, Some(shedinja()), 0)]
    );

    // Done declines: no search, no shuffle.
    let mut game = evolving(nincada(), ninjask(), 0, deck.clone());
    game.step(&Action::Done).unwrap();
    assert!(in_main(&game));
    assert!(game.state.players[0].bench.is_empty());
    assert!(logged(&game, EventKind::Shuffle).is_empty());

    // A full Bench (5 Pokémon): not offered.
    let game = evolving(nincada(), ninjask(), 5, deck);
    assert!(in_main(&game));
    // No Shedinja in the deck: the search may find nothing (the deck is hidden).
    let mut game = evolving(nincada(), ninjask(), 0, vec![water(), lillie()]);
    game.step(&Action::Yes).unwrap();
    assert_eq!(game.legal_actions(), vec![Action::Done]);
    game.step(&Action::Done).unwrap();
    assert!(in_main(&game));
    assert!(game.state.players[0].bench.is_empty());
}

#[test]
fn silcoon_puts_a_silcoon_or_a_cascoon_onto_the_bench_when_evolving() {
    let deck = vec![water(), silcoon(), cascoon(), shedinja()];
    let mut game = evolving(wurmple(), silcoon(), 0, deck.clone());
    game.step(&Action::Yes).unwrap();
    assert_eq!(options(&game), (sorted(vec![silcoon(), cascoon()]), true));
    game.step(&Action::ChooseCard(cascoon())).unwrap();
    assert!(in_main(&game));
    let me = &game.state.players[0];
    assert_eq!(me.bench.len(), 1);
    assert_eq!(me.bench[0].top_card(), cascoon());
    assert_eq!(
        sorted(me.deck.clone()),
        sorted(vec![water(), silcoon(), shedinja()])
    );
    assert_eq!(logged(&game, EventKind::Shuffle).len(), 1);
    // A full Bench: not offered.
    assert!(in_main(&evolving(wurmple(), silcoon(), 5, deck)));
}

#[test]
fn rapidash_draws_a_card() {
    let board = |deck: Vec<CardId>| {
        let mut s = ability_base();
        s.players[0].bench.push(InPlay::new(rapidash(), 0));
        s.players[0].deck = deck;
        Game::from_state(s, 1)
    };
    // An empty deck: not offered.
    assert!(!can_use(&board(vec![]), Slot::Bench(0)));
    let mut game = board(vec![water(), fire()]);
    game.step(&use_ability(Slot::Bench(0))).unwrap();
    assert!(in_main(&game));
    let me = &game.state.players[0];
    assert_eq!(
        (me.hand.clone(), me.deck.clone()),
        (vec![fire()], vec![water()])
    );
    // Once per turn.
    assert!(!can_use(&game, Slot::Bench(0)));
}

#[test]
fn morpeko_looks_at_the_top_card_and_may_discard_it() {
    let board = |deck: Vec<CardId>| {
        let mut s = ability_base();
        s.players[0].bench.push(InPlay::new(morpeko(), 0));
        s.players[0].deck = deck;
        Game::from_state(s, 1)
    };
    // An empty deck: not offered.
    assert!(!can_use(&board(vec![]), Slot::Bench(0)));

    let mut game = board(vec![water(), fire()]);
    game.step(&use_ability(Slot::Bench(0))).unwrap();
    assert_eq!(game.legal_actions(), vec![Action::Yes, Action::Done]);
    game.step(&Action::Yes).unwrap();
    assert!(in_main(&game));
    let me = &game.state.players[0];
    assert_eq!(
        (me.discard.clone(), me.deck.clone()),
        (vec![fire()], vec![water()])
    );
    assert_eq!(
        logged(&game, EventKind::Discard),
        vec![(0, Some(fire()), 0)]
    );
    assert!(!can_use(&game, Slot::Bench(0)));

    // Done: the card goes back on top, the deck is unchanged.
    let mut game = board(vec![water(), fire()]);
    game.step(&use_ability(Slot::Bench(0))).unwrap();
    game.step(&Action::Done).unwrap();
    assert!(in_main(&game));
    let me = &game.state.players[0];
    assert!(me.discard.is_empty());
    assert_eq!(me.deck, vec![water(), fire()]);
    assert!(logged(&game, EventKind::Discard).is_empty());
    assert!(!can_use(&game, Slot::Bench(0)));
}

#[test]
fn sawsbuck_finds_a_stadium() {
    let board = |deck: Vec<CardId>| {
        let mut s = ability_base();
        s.players[0].bench.push(InPlay::new(sawsbuck(), 0));
        s.players[0].deck = deck;
        Game::from_state(s, 1)
    };
    // An empty deck: not offered.
    assert!(!can_use(&board(vec![]), Slot::Bench(0)));

    let mut game = board(vec![
        water(),
        jamming_tower(),
        gravity_mountain(),
        jamming_tower(),
    ]);
    game.step(&use_ability(Slot::Bench(0))).unwrap();
    assert_eq!(
        options(&game),
        (sorted(vec![jamming_tower(), gravity_mountain()]), true)
    );
    game.step(&Action::ChooseCard(gravity_mountain())).unwrap();
    assert!(in_main(&game));
    let me = &game.state.players[0];
    assert_eq!(me.hand, vec![gravity_mountain()]);
    assert_eq!(
        sorted(me.deck.clone()),
        sorted(vec![water(), jamming_tower(), jamming_tower()])
    );
    // "Reveal": the card found is public.
    assert_eq!(public_reveals(&game), vec![Some(gravity_mountain())]);
    assert_eq!(logged(&game, EventKind::Shuffle).len(), 1);
    assert!(!can_use(&game, Slot::Bench(0)));

    // No Stadium in the deck: the search may find nothing; Done still shuffles.
    let mut game = board(vec![water(), fire()]);
    game.step(&use_ability(Slot::Bench(0))).unwrap();
    assert_eq!(game.legal_actions(), vec![Action::Done]);
}

fn vivillon_guiding_dance() -> CardId {
    print("30C", "8")
}

fn kommo_o() -> CardId {
    print("DLR", "75")
}

fn erikas_tangela() -> CardId {
    print("ASC", "7")
}

fn erikas_oddish() -> CardId {
    print("ASC", "1")
}

fn aromatisse() -> CardId {
    print("POR", "36")
}

fn farfetchd() -> CardId {
    print("TWM", "132")
}

fn air_balloon() -> CardId {
    print("MEG", "166")
}

fn hero_cape() -> CardId {
    print("TEF", "152")
}

fn psychic() -> CardId {
    energy(EnergyType::Psychic)
}

#[test]
fn guiding_dance_flips_then_finds_a_pokemon() {
    let mut s = ability_base();
    s.players[0].bench = vec![InPlay::new(vivillon_guiding_dance(), 0)];
    s.players[0].deck = vec![water(), froakie(), charmander(), fire()];
    let act = use_ability(Slot::Bench(0));

    let heads = coin_seed(&s, &act, true);
    let mut game = Game::from_state(s.clone(), heads);
    game.step(&act).unwrap();
    assert_eq!(
        options(&game),
        (sorted(vec![froakie(), charmander()]), true)
    );
    game.step(&Action::ChooseCard(froakie())).unwrap();
    assert!(in_main(&game));
    let me = &game.state.players[0];
    assert_eq!(me.hand, vec![froakie()]);
    assert_eq!(
        sorted(me.deck.clone()),
        sorted(vec![water(), charmander(), fire()])
    );
    assert!(!can_use(&game, Slot::Bench(0)));

    // Tails: nothing is searched and the deck is not shuffled.
    let tails = coin_seed(&s, &act, false);
    let mut game = Game::from_state(s.clone(), tails);
    game.step(&act).unwrap();
    assert!(in_main(&game));
    assert!(game.state.players[0].hand.is_empty());
    assert_eq!(game.state.players[0].deck, s.players[0].deck);

    // An empty deck: not offered.
    s.players[0].deck.clear();
    assert!(!can_use(&Game::from_state(s, 1), Slot::Bench(0)));
}

#[test]
fn beat_scales_attaches_basic_energy_from_the_top_six_to_dragon_pokemon() {
    let mut s = ability_base();
    s.players[0].bench = vec![InPlay::new(kommo_o(), 0)];
    // The top six are [water, water, lightning, froakie, metal, water]; the Fire below is out of reach.
    s.players[0].deck = vec![
        fire(),
        water(),
        water(),
        lightning(),
        froakie(),
        energy(EnergyType::Metal),
        water(),
    ];
    let mut game = Game::from_state(s, 1);
    game.step(&use_ability(Slot::Bench(0))).unwrap();
    let metal = energy(EnergyType::Metal);
    assert_eq!(
        options(&game),
        (sorted(vec![water(), lightning(), metal]), true)
    );
    // The cards looked at are private: only I see them, and only I see the choices.
    assert_eq!(reveal_rows(&game, 0), 6);
    assert_eq!(reveal_rows(&game, 1), 0);
    assert_eq!(game.observe(1).choices, [0; 64]);
    game.step(&Action::ChooseCard(lightning())).unwrap();
    // Only a Dragon Pokémon can get it: Kommo-o itself, not the Fire Active.
    assert_eq!(
        game.legal_actions(),
        vec![choose_slot(Side::Mine, Slot::Bench(0))]
    );
    game.step(&choose_slot(Side::Mine, Slot::Bench(0))).unwrap();
    game.step(&Action::ChooseCard(metal)).unwrap();
    game.step(&choose_slot(Side::Mine, Slot::Bench(0))).unwrap();
    // Water is still there to take; I stop.
    assert_eq!(options(&game), (vec![water()], true));
    game.step(&Action::Done).unwrap();
    assert!(in_main(&game));
    let me = &game.state.players[0];
    assert_eq!(me.bench[0].energy, vec![lightning(), metal]);
    assert!(me.active.as_ref().unwrap().energy.is_empty());
    // The other four go back into the deck with the Fire, shuffled.
    assert_eq!(
        sorted(me.deck.clone()),
        sorted(vec![fire(), water(), water(), froakie(), water()])
    );
    assert!(!can_use(&game, Slot::Bench(0)));

    // An empty deck: not offered.
    let mut s = ability_base();
    s.players[0].bench = vec![InPlay::new(kommo_o(), 0)];
    s.players[0].deck.clear();
    assert!(!can_use(&Game::from_state(s, 1), Slot::Bench(0)));
}

#[test]
fn gathering_of_blossoms_finds_an_erikas_pokemon_and_reveals_it() {
    let mut s = ability_base();
    s.players[0].bench = vec![InPlay::new(erikas_tangela(), 0)];
    s.players[0].deck = vec![water(), erikas_oddish(), froakie()];
    let mut game = Game::from_state(s.clone(), 1);
    game.step(&use_ability(Slot::Bench(0))).unwrap();
    // Only an Erika's Pokémon fits.
    assert_eq!(options(&game), (vec![erikas_oddish()], true));
    game.step(&Action::ChooseCard(erikas_oddish())).unwrap();
    assert!(in_main(&game));
    let me = &game.state.players[0];
    assert_eq!(me.hand, vec![erikas_oddish()]);
    assert_eq!(sorted(me.deck.clone()), sorted(vec![water(), froakie()]));
    assert_eq!(public_reveals(&game), vec![Some(erikas_oddish())]);
    assert!(!can_use(&game, Slot::Bench(0)));

    // None in the deck: only Done, and the deck is shuffled all the same.
    s.players[0].deck = vec![water(), froakie()];
    let mut game = Game::from_state(s.clone(), 1);
    game.step(&use_ability(Slot::Bench(0))).unwrap();
    assert_eq!(game.legal_actions(), vec![Action::Done]);
    game.step(&Action::Done).unwrap();
    assert!(game.state.players[0].hand.is_empty());
    assert_eq!(game.state.players[0].deck.len(), 2);

    // An empty deck: not offered.
    s.players[0].deck.clear();
    assert!(!can_use(&Game::from_state(s, 1), Slot::Bench(0)));
}

#[test]
fn scent_collection_finds_up_to_two_basic_psychic_energy() {
    let mut s = ability_base();
    s.players[0].bench = vec![InPlay::new(aromatisse(), 0)];
    s.players[0].deck = vec![fire(), psychic(), psychic(), water(), psychic()];
    let mut game = Game::from_state(s.clone(), 1);
    game.step(&use_ability(Slot::Bench(0))).unwrap();
    assert_eq!(options(&game), (vec![psychic()], true));
    game.step(&Action::ChooseCard(psychic())).unwrap();
    assert_eq!(options(&game), (vec![psychic()], true));
    game.step(&Action::ChooseCard(psychic())).unwrap();
    // Two found: the search is over.
    assert!(in_main(&game));
    let me = &game.state.players[0];
    assert_eq!(me.hand, vec![psychic(), psychic()]);
    assert_eq!(
        sorted(me.deck.clone()),
        sorted(vec![fire(), water(), psychic()])
    );
    assert_eq!(
        public_reveals(&game),
        vec![Some(psychic()), Some(psychic())]
    );
    assert!(!can_use(&game, Slot::Bench(0)));

    // Up to 2: one is enough.
    let mut game = Game::from_state(s.clone(), 1);
    game.step(&use_ability(Slot::Bench(0))).unwrap();
    game.step(&Action::ChooseCard(psychic())).unwrap();
    game.step(&Action::Done).unwrap();
    assert_eq!(game.state.players[0].hand, vec![psychic()]);

    // An empty deck: not offered.
    s.players[0].deck.clear();
    assert!(!can_use(&Game::from_state(s, 1), Slot::Bench(0)));
}

#[test]
fn impromptu_carrier_attaches_a_tool_from_the_deck_to_itself() {
    let mut s = ability_base();
    s.players[0].hand = vec![farfetchd()];
    s.players[0].deck = vec![water(), air_balloon(), hero_cape()];
    let play = Action::PlayBasic(farfetchd());

    let mut game = Game::from_state(s.clone(), 1);
    game.step(&play).unwrap();
    assert_eq!(game.legal_actions(), vec![Action::Yes, Action::Done]);
    game.step(&Action::Yes).unwrap();
    assert_eq!(
        options(&game),
        (sorted(vec![air_balloon(), hero_cape()]), true)
    );
    game.step(&Action::ChooseCard(air_balloon())).unwrap();
    assert!(in_main(&game));
    let me = &game.state.players[0];
    assert_eq!(me.bench[0].top_card(), farfetchd());
    assert_eq!(me.bench[0].tools, vec![air_balloon()]);
    assert_eq!(sorted(me.deck.clone()), sorted(vec![water(), hero_cape()]));

    // Done at the offer: nothing happens.
    let mut game = Game::from_state(s.clone(), 1);
    game.step(&play).unwrap();
    game.step(&Action::Done).unwrap();
    assert!(game.state.players[0].bench[0].tools.is_empty());
    assert_eq!(game.state.players[0].deck, s.players[0].deck);

    // No Tool in the deck: nothing is attached.
    s.players[0].deck = vec![water(), water()];
    let mut game = Game::from_state(s.clone(), 1);
    game.step(&play).unwrap();
    game.step(&Action::Yes).unwrap();
    assert_eq!(game.legal_actions(), vec![Action::Done]);
    game.step(&Action::Done).unwrap();
    assert!(in_main(&game));
    assert!(game.state.players[0].bench[0].tools.is_empty());

    // An empty deck: no offer.
    s.players[0].deck.clear();
    let mut game = Game::from_state(s, 1);
    game.step(&play).unwrap();
    assert!(in_main(&game));
}

#[test]
fn dragonair_finds_an_evolution_while_it_has_energy() {
    let dragonair = print("ASC", "151");
    let mut s = ability_base();
    s.players[0].active = Some(in_play(dragonair, &[water()]));
    s.players[0].bench = vec![InPlay::new(froakie(), 0)];
    s.players[0].deck = vec![water(), drakloak(), charmander(), dragonair, water()];
    let mut game = Game::from_state(s.clone(), 1);
    game.step(&use_ability(Slot::Active)).unwrap();
    assert_eq!(options(&game), (sorted(vec![drakloak(), dragonair]), true));
    game.step(&Action::ChooseCard(drakloak())).unwrap();
    assert!(in_main(&game));
    assert_eq!(game.state.players[0].hand, vec![drakloak()]);
    assert_eq!(game.state.players[0].deck.len(), 4);
    assert_eq!(logged(&game, EventKind::Shuffle), vec![(0, None, 0)]);
    assert!(!can_use(&game, Slot::Active));
    // No Energy attached, or an empty deck: not offered.
    let mut bare = s.clone();
    bare.players[0].active = Some(InPlay::new(dragonair, 0));
    assert!(!can_use(&Game::from_state(bare, 1), Slot::Active));
    s.players[0].deck.clear();
    assert!(!can_use(&Game::from_state(s, 1), Slot::Active));
}

#[test]
fn alomomola_benches_a_small_basic_from_the_discard_pile() {
    let alomomola = print("BLK", "24");
    let mut s = ability_base();
    s.players[0].active = Some(InPlay::new(alomomola, 0));
    // Froakie (60 HP) qualifies; Charmander (80 HP) and Drakloak (a Stage 1) do not.
    s.players[0].discard = vec![charmander(), froakie(), drakloak()];
    let mut game = Game::from_state(s.clone(), 1);
    game.step(&use_ability(Slot::Active)).unwrap();
    assert_eq!(options(&game), (vec![froakie()], false));
    game.step(&Action::ChooseCard(froakie())).unwrap();
    assert!(in_main(&game));
    let me = &game.state.players[0];
    assert_eq!(me.bench.len(), 1);
    assert_eq!(me.bench[0].top_card(), froakie());
    assert_eq!(me.discard, vec![charmander(), drakloak()]);
    assert!(!can_use(&game, Slot::Active));
    // A full Bench, no small Basic in the discard pile, or the Bench: not offered.
    let mut full = s.clone();
    full.players[0].bench = vec![InPlay::new(froakie(), 0); 5];
    assert!(!can_use(&Game::from_state(full, 1), Slot::Active));
    let mut none = s.clone();
    none.players[0].discard = vec![charmander(), drakloak()];
    assert!(!can_use(&Game::from_state(none, 1), Slot::Active));
    let mut benched = s;
    benched.players[0].active = Some(InPlay::new(charmander(), 0));
    benched.players[0].bench = vec![InPlay::new(alomomola, 0)];
    assert!(!can_use(&Game::from_state(benched, 1), Slot::Bench(0)));
}

#[test]
fn crobat_puts_a_searched_card_on_top_of_the_deck() {
    let crobat = print("CRI", "51");
    let mut s = ability_base();
    s.players[0].active = Some(InPlay::new(crobat, 0));
    s.players[0].bench = vec![InPlay::new(crobat, 0)];
    s.players[0].deck = vec![fire(), water(), froakie(), charmander()];
    assert!(!can_use(&Game::from_state(s.clone(), 1), Slot::Bench(0)));
    let mut game = Game::from_state(s.clone(), 1);
    game.step(&use_ability(Slot::Active)).unwrap();
    let (cards, _) = options(&game);
    assert_eq!(
        cards,
        sorted(vec![fire(), water(), froakie(), charmander()])
    );
    game.step(&Action::ChooseCard(froakie())).unwrap();
    assert!(in_main(&game));
    let me = &game.state.players[0];
    assert_eq!(me.deck.len(), 4);
    assert_eq!(me.deck.last(), Some(&froakie()));
    assert!(me.hand.is_empty());
    assert_eq!(logged(&game, EventKind::Shuffle), vec![(0, None, 0)]);
    assert!(!can_use(&game, Slot::Active));
    // An empty deck: not offered.
    s.players[0].deck.clear();
    assert!(!can_use(&Game::from_state(s, 1), Slot::Active));
}

/// Ferrothorn CRI 63 (Stage 1): Startling Drop.
fn ferrothorn() -> CardId {
    print("CRI", "63")
}

#[test]
fn startling_drop_discards_the_top_eight_cards_of_the_attackers_deck() {
    let fire = energy(EnergyType::Fire);
    // Team Rocket's Larvitar DRI 94 Mountain Munch (10, discards the top card of their deck).
    let munch = || in_play(print("DRI", "94"), &[water()]);
    // The attacker's deck (top = last): 3 Fire on 10 Water. Their deck's top card is `top`.
    let run = |top: CardId, mine: Vec<CardId>| {
        let mut s = ability_base();
        s.players[0].active = Some(munch());
        s.players[0].deck = mine;
        s.players[1].deck = vec![water(), water(), top];
        let mut game = Game::from_state(s, 1);
        game.step(&Action::Attack(0)).unwrap();
        game
    };
    let deck = || {
        let mut d = vec![water(); 10];
        d.extend([fire; 3]);
        d
    };
    let game = run(ferrothorn(), deck());
    assert_eq!(game.state.players[1].discard, vec![ferrothorn()]);
    // Their top 8 cards: the 3 Fire, then 5 Water.
    assert_eq!(
        game.state.players[0].discard,
        [vec![fire; 3], vec![water(); 5]].concat()
    );
    assert_eq!(game.state.players[0].deck.len(), 5);
    // Both discards are public events.
    let discards = logged(&game, EventKind::Discard);
    assert_eq!(discards.iter().filter(|d| d.0 == 0).count(), 8);
    assert_eq!(discards.iter().filter(|d| d.0 == 1).count(), 1);
    // Another top card: nothing happens.
    let game = run(water(), deck());
    assert!(game.state.players[0].discard.is_empty());
    assert_eq!(game.state.players[0].deck.len(), 13);
    // A smaller deck is discarded entirely.
    let game = run(ferrothorn(), vec![fire; 3]);
    assert_eq!(game.state.players[0].discard, vec![fire; 3]);
    assert!(game.state.players[0].deck.is_empty());
    // A Ferrothorn of their own among the 8 does not answer in turn: only 1 card of theirs is discarded.
    let mut mine = deck();
    mine.push(ferrothorn());
    let game = run(ferrothorn(), mine);
    assert_eq!(game.state.players[1].discard, vec![ferrothorn()]);
    assert_eq!(game.state.players[0].discard.len(), 8);
    assert!(game.state.players[0].discard.contains(&ferrothorn()));
}

/// Misty's Psyduck DRI 45 (Basic Water): Flustered Leap.
fn misty_psyduck() -> CardId {
    print("DRI", "45")
}

#[test]
fn flustered_leap_discards_the_deck_bottom_and_puts_psyduck_on_top() {
    let cape = print("TEF", "152");
    let mut mon = in_play(misty_psyduck(), &[water()]);
    mon.tools = vec![cape];
    mon.damage = 20;
    let fire = energy(EnergyType::Fire);
    let board = |deck: Vec<CardId>, slot: Slot| {
        let mut s = ability_base();
        s.players[0].deck = deck;
        match slot {
            Slot::Active => s.players[0].active = Some(mon.clone()),
            Slot::Bench(_) => s.players[0].bench = vec![froakie_mon(), mon.clone()],
        }
        s
    };
    // The deck's first card is its bottom.
    let mut game = Game::from_state(board(vec![fire, water(), water()], Slot::Bench(1)), 1);
    assert!(!can_use(&game, Slot::Bench(0)));
    assert!(can_use(&game, Slot::Bench(1)));
    game.step(&use_ability(Slot::Bench(1))).unwrap();
    assert!(in_main(&game));
    let me = &game.state.players[0];
    // Bottom card, then the Energy and the Tool, go to the discard pile.
    assert_eq!(me.discard.len(), 3);
    assert!(me.discard.contains(&fire) && me.discard.contains(&cape));
    assert!(me.discard.contains(&water()));
    assert_eq!(me.bench.len(), 1);
    // Psyduck is the top card of the deck, known to its owner; it left a public zone, so the
    // Reveal is public (https://compendium.pokegym.net/ruling/787/).
    assert_eq!(me.deck, vec![water(), water(), misty_psyduck()]);
    assert_eq!(me.known_top_card(0), Some(misty_psyduck()));
    let shown: Vec<_> = game
        .state
        .events
        .iter()
        .filter(|e| e.kind == EventKind::Reveal)
        .map(|e| (e.card, e.private_to))
        .collect();
    assert_eq!(shown, vec![(Some(misty_psyduck()), None)]);
    assert_eq!(logged(&game, EventKind::Discard).len(), 3);
    // The opponent's discard pile is untouched.
    assert!(game.state.players[1].discard.is_empty());

    // A one-card deck: that card is discarded, then Psyduck is the whole deck.
    let mut game = Game::from_state(board(vec![fire], Slot::Bench(1)), 1);
    game.step(&use_ability(Slot::Bench(1))).unwrap();
    assert_eq!(game.state.players[0].deck, vec![misty_psyduck()]);
    assert!(game.state.players[0].discard.contains(&fire));
    // No cards in the deck: nothing to discard, so it is not offered.
    let game = Game::from_state(board(vec![], Slot::Bench(1)), 1);
    assert!(!can_use(&game, Slot::Bench(1)));
    // In the Active Spot: not offered.
    let game = Game::from_state(board(vec![fire, fire], Slot::Active), 1);
    assert!(!can_use(&game, Slot::Active));
}

fn froakie_mon() -> InPlay {
    InPlay::new(froakie(), 0)
}

fn palafin() -> CardId {
    print("TWM", "60")
}

fn palafin_ex() -> CardId {
    print("TWM", "61")
}

fn finizen() -> CardId {
    print("TWM", "59")
}

#[test]
fn zero_to_hero_switches_in_palafin_ex_from_the_deck() {
    // Palafin (Retreat Cost 1, put into play in turn 2) is Active with 2 Water and 30 damage;
    // Finizen waits on the Bench.
    let board = |deck: Vec<CardId>| {
        let mut s = ability_base();
        let mut mon = evolved(&[finizen(), palafin()], &[water(), water()]);
        mon.damage = 30;
        mon.turn_played = 2;
        s.players[0].active = Some(mon);
        s.players[0].bench = vec![InPlay::new(finizen(), 0)];
        s.players[0].deck = deck;
        s
    };
    let mut game = Game::from_state(board(vec![water(), palafin_ex(), water()]), 1);
    // Not an Ability to use: it waits for a move to the Bench.
    assert!(!can_use(&game, Slot::Active));
    game.step(&Action::Retreat { to: 0 }).unwrap();
    assert_eq!(game.legal_actions(), vec![Action::Yes, Action::Done]);
    game.step(&Action::Yes).unwrap();
    // The hidden deck: Palafin ex, and `Done`.
    assert_eq!(options(&game), (vec![palafin_ex()], true));
    game.step(&Action::ChooseCard(palafin_ex())).unwrap();
    assert!(in_main(&game));
    let me = &game.state.players[0];
    // Only the top card changed: the Energy left after the retreat, the damage and the turn stay.
    let new = &me.bench[0];
    assert_eq!(new.cards, vec![finizen(), palafin_ex()]);
    assert_eq!(new.energy, vec![water()]);
    assert_eq!((new.damage, new.turn_played), (30, 2));
    assert_eq!(
        sorted(me.deck.clone()),
        sorted(vec![water(), water(), palafin()])
    );
    assert_eq!(
        logged(&game, EventKind::Ability),
        vec![(0, Some(palafin()), 0)]
    );
    assert_eq!(
        logged(&game, EventKind::Reveal),
        vec![(0, Some(palafin_ex()), 0)]
    );
    assert_eq!(logged(&game, EventKind::Shuffle), vec![(0, None, 0)]);
    // Not played or evolved: no Bench or Evolve event.
    assert!(logged(&game, EventKind::Evolve).is_empty());
    assert!(logged(&game, EventKind::Bench).is_empty());

    // Declined: Palafin stays, nothing is shuffled.
    let mut game = Game::from_state(board(vec![water(), palafin_ex()]), 1);
    game.step(&Action::Retreat { to: 0 }).unwrap();
    game.step(&Action::Done).unwrap();
    assert!(in_main(&game));
    assert_eq!(game.state.players[0].bench[0].top_card(), palafin());
    assert!(logged(&game, EventKind::Shuffle).is_empty());

    // No Palafin ex in the deck: only `Done`; the search still shuffles.
    let mut game = Game::from_state(board(vec![water(); 3]), 1);
    game.step(&Action::Retreat { to: 0 }).unwrap();
    game.step(&Action::Yes).unwrap();
    assert_eq!(game.legal_actions(), vec![Action::Done]);
    game.step(&Action::Done).unwrap();
    assert_eq!(game.state.players[0].bench[0].top_card(), palafin());
    assert_eq!(logged(&game, EventKind::Shuffle), vec![(0, None, 0)]);

    // An empty deck: nothing to search, nothing is offered.
    let mut game = Game::from_state(board(Vec::new()), 1);
    game.step(&Action::Retreat { to: 0 }).unwrap();
    assert!(in_main(&game));
}

#[test]
fn hero_spirit_puts_palafin_ex_into_play_only_by_zero_to_hero() {
    let evolve = |c| Action::Evolve {
        card: c,
        target: Slot::Bench(0),
    };
    // From the hand: the other Palafin may evolve Finizen, Palafin ex may not.
    let mut s = ability_base();
    s.players[0].bench = vec![InPlay::new(finizen(), 0)];
    s.players[0].hand = vec![palafin_ex(), palafin()];
    let actions = Game::from_state(s.clone(), 1).legal_actions();
    assert!(actions.contains(&evolve(palafin())));
    assert!(!actions.contains(&evolve(palafin_ex())));

    // Grand Tree evolves from the deck: Palafin ex is not offered.
    s.players[0].hand.clear();
    s.stadium = Some((print("SCR", "136"), 0));
    s.players[0].deck = vec![palafin_ex(), palafin(), water()];
    let mut game = Game::from_state(s.clone(), 1);
    game.step(&Action::UseStadium).unwrap();
    assert_eq!(options(&game), (vec![palafin()], true));
    s.players[0].deck = vec![palafin_ex(), water()];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::UseStadium).unwrap();
    assert_eq!(game.legal_actions(), vec![Action::Done]);
    game.step(&Action::Done).unwrap();
    assert_eq!(game.state.players[0].bench[0].cards, vec![finizen()]);

    // Ditto's Surprisingly Transform switches in any other Pokémon, never Palafin ex.
    let ditto = in_play(print("30C", "115"), &[water(), water()]);
    let mut s = setup(ditto, InPlay::new(kangaskhan(), 0));
    s.players[0].deck = vec![palafin_ex(), froakie()];
    let heads = coin_seed(&s, &Action::Attack(0), true);
    let mut game = Game::from_state(s, heads);
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(options(&game), (vec![froakie()], true));

    // Kingdra ex's King's Order benches Water Pokémon from the discard pile, not Palafin ex.
    let kingdra = in_play(print("SFA", "12"), &[water()]);
    let mut s = setup(kingdra, InPlay::new(kangaskhan(), 0));
    s.players[0].discard = vec![palafin_ex(), froakie()];
    let mut game = Game::from_state(s.clone(), 1);
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(options(&game), (vec![froakie()], true));
    // Only Palafin ex there: nothing to choose, nothing is benched.
    s.players[0].discard = vec![palafin_ex()];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(0)).unwrap();
    assert!(game.state.players[0].bench.is_empty());
    assert_eq!(game.state.players[0].discard, vec![palafin_ex()]);
}
