//! Abilities that use cards from the hand.

use pkm_engine::actions::{Action, Side};
use pkm_engine::cards::{CardId, EnergyType};
use pkm_engine::game::Game;
use pkm_engine::state::{EventKind, InPlay, Slot};
use pkm_engine::testing::{energy, in_main, logged, options, print};

use crate::common::{
    ability_base, can_use, charmander, choose_slot, froakie, kangaskhan, mine_slot, sorted,
    use_ability, water,
};

fn talonflame() -> CardId {
    print("DLR", "88")
}

fn rayquaza() -> CardId {
    print("DLR", "84")
}

fn ogerpon() -> CardId {
    print("TWM", "25")
}

fn ho_oh() -> CardId {
    print("DRI", "39")
}

fn zoroark() -> CardId {
    print("JTG", "98")
}

fn iron_thorns() -> CardId {
    print("TWM", "77")
}

fn fire() -> CardId {
    energy(EnergyType::Fire)
}

fn lightning() -> CardId {
    energy(EnergyType::Lightning)
}

fn grass() -> CardId {
    energy(EnergyType::Grass)
}

#[test]
fn excited_dive_benches_talonflame_from_the_hand() {
    let mut s = ability_base();
    s.players[0].active = Some(InPlay::new(kangaskhan(), 0));
    s.players[0].hand = vec![talonflame()];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::PlayBasic(talonflame())).unwrap();
    assert_eq!(
        logged(&game, EventKind::Ability),
        vec![(0, Some(talonflame()), 0)]
    );
    assert_eq!(
        logged(&game, EventKind::Bench),
        vec![(0, Some(talonflame()), 0)]
    );
    assert!(in_main(&game) && game.state.players[0].bench[0].turn_played == 3);
    assert!(game.state.players[0].hand.is_empty());
}

#[test]
fn excited_dive_needs_a_colorless_mega_ex_and_bench_space() {
    let mut s = ability_base();
    s.players[0].hand = vec![talonflame()];
    let play = Action::PlayBasic(talonflame());
    // Active Charmander: no Colorless Mega Evolution Pokémon ex in play.
    assert!(
        !Game::from_state(s.clone(), 1)
            .legal_actions()
            .contains(&play)
    );
    // One on the Bench counts.
    s.players[0].bench.push(InPlay::new(rayquaza(), 0));
    assert!(
        Game::from_state(s.clone(), 1)
            .legal_actions()
            .contains(&play)
    );
    // A full Bench: no room.
    s.players[0].active = Some(InPlay::new(kangaskhan(), 0));
    s.players[0].bench = vec![InPlay::new(charmander(), 0); 5];
    assert!(!Game::from_state(s, 1).legal_actions().contains(&play));
}

#[test]
fn excited_dive_works_under_iron_thorns() {
    let mut s = ability_base();
    s.players[0].active = Some(InPlay::new(kangaskhan(), 0));
    s.players[1].active = Some(InPlay::new(iron_thorns(), 0));
    s.players[0].hand = vec![talonflame()];
    let mut game = Game::from_state(s, 1);
    assert!(
        game.legal_actions()
            .contains(&Action::PlayBasic(talonflame()))
    );
    game.step(&Action::PlayBasic(talonflame())).unwrap();
    assert_eq!(game.state.players[0].bench.len(), 1);
    assert!(in_main(&game));
}

#[test]
fn teal_dance_attaches_grass_and_draws_without_using_the_attachment() {
    let mut s = ability_base();
    s.players[0].active = Some(InPlay::new(ogerpon(), 0));
    s.players[0].hand = vec![grass(), water()];
    let mut game = Game::from_state(s, 1);
    game.step(&use_ability(Slot::Active)).unwrap();
    assert_eq!(options(&game), (vec![grass()], false));
    game.step(&Action::ChooseCard(grass())).unwrap();
    assert!(in_main(&game));
    let me = &game.state.players[0];
    assert_eq!(me.active.as_ref().unwrap().energy, vec![grass()]);
    assert_eq!(me.hand.len(), 2); // the Water and the drawn card
    assert_eq!(logged(&game, EventKind::Draw), vec![(0, None, 1)]);
    assert!(!game.state.flags.energy_attached);
    assert!(!can_use(&game, Slot::Active));
}

#[test]
fn teal_dance_needs_a_grass_energy_in_the_hand() {
    let mut s = ability_base();
    s.players[0].active = Some(InPlay::new(ogerpon(), 0));
    s.players[0].hand = vec![water(), fire()];
    assert!(!can_use(&Game::from_state(s, 1), Slot::Active));
}

#[test]
fn golden_flame_attaches_up_to_two_fire_to_a_benched_ethans_pokemon() {
    let mut s = ability_base();
    s.players[0].active = Some(InPlay::new(ho_oh(), 0));
    s.players[0].bench = vec![InPlay::new(ho_oh(), 0), InPlay::new(charmander(), 0)];
    s.players[0].hand = vec![fire(), fire(), water()];
    let mut both = Game::from_state(s, 1);
    let mut one = both.clone();

    both.step(&use_ability(Slot::Active)).unwrap();
    assert_eq!(both.legal_actions(), vec![mine_slot(Slot::Bench(0))]);
    both.step(&mine_slot(Slot::Bench(0))).unwrap();
    assert_eq!(options(&both), (vec![fire()], false));
    both.step(&Action::ChooseCard(fire())).unwrap();
    assert_eq!(options(&both), (vec![fire()], true));
    both.step(&Action::ChooseCard(fire())).unwrap();
    assert!(in_main(&both));
    assert_eq!(both.state.players[0].bench[0].energy, vec![fire(), fire()]);
    assert_eq!(both.state.players[0].hand, vec![water()]);
    assert!(!both.state.flags.energy_attached);

    one.step(&use_ability(Slot::Active)).unwrap();
    one.step(&mine_slot(Slot::Bench(0))).unwrap();
    one.step(&Action::ChooseCard(fire())).unwrap();
    one.step(&Action::Done).unwrap();
    assert!(in_main(&one));
    assert_eq!(one.state.players[0].bench[0].energy, vec![fire()]);
    assert_eq!(one.state.players[0].hand, vec![fire(), water()]);
}

#[test]
fn golden_flame_needs_a_benched_ethans_pokemon_and_fire_in_hand() {
    let mut s = ability_base();
    s.players[0].active = Some(InPlay::new(ho_oh(), 0));
    s.players[0].bench = vec![InPlay::new(charmander(), 0)];
    s.players[0].hand = vec![fire()];
    // Only the Active is an Ethan's Pokémon: no target.
    assert!(!can_use(&Game::from_state(s.clone(), 1), Slot::Active));
    s.players[0].bench.push(InPlay::new(ho_oh(), 0));
    s.players[0].hand = vec![water()];
    assert!(!can_use(&Game::from_state(s, 1), Slot::Active));
}

#[test]
fn trade_discards_a_card_then_draws_two() {
    let mut s = ability_base();
    s.players[0].active = Some(InPlay::new(zoroark(), 0));
    // "You must discard a card": an empty hand cannot use it.
    assert!(!can_use(&Game::from_state(s.clone(), 1), Slot::Active));

    s.players[0].hand = vec![water(), fire()];
    let mut game = Game::from_state(s, 1);
    assert!(can_use(&game, Slot::Active));
    game.step(&use_ability(Slot::Active)).unwrap();
    assert_eq!(options(&game), (sorted(vec![water(), fire()]), false));
    game.step(&Action::ChooseCard(water())).unwrap();
    assert!(in_main(&game));
    let me = &game.state.players[0];
    assert_eq!(me.discard, vec![water()]);
    assert_eq!(me.hand.len(), 3);
    assert_eq!(
        logged(&game, EventKind::Discard),
        vec![(0, Some(water()), 0)]
    );
    assert_eq!(logged(&game, EventKind::Draw), vec![(0, None, 2)]);
    assert!(!can_use(&game, Slot::Active));
}

fn grumpig() -> CardId {
    print("MEG", "63")
}

fn spoink() -> CardId {
    print("MEG", "62")
}

#[test]
fn energized_steps_attaches_basic_energy_when_evolving_from_the_hand() {
    let mut s = ability_base();
    s.players[0].bench.push(InPlay::new(spoink(), 0));
    s.players[0].hand = vec![grumpig()];
    // The top four: [lightning, charmander, water, fire]; the fire below is out of reach.
    s.players[0].deck = vec![fire(), lightning(), charmander(), water(), fire()];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Evolve {
        card: grumpig(),
        target: Slot::Bench(0),
    })
    .unwrap();
    assert_eq!(game.legal_actions(), vec![Action::Yes, Action::Done]);
    game.step(&Action::Yes).unwrap();
    assert_eq!(
        options(&game),
        (sorted(vec![fire(), lightning(), water()]), true)
    );
    game.step(&Action::ChooseCard(lightning())).unwrap();
    game.step(&choose_slot(Side::Mine, Slot::Active)).unwrap();
    game.step(&Action::ChooseCard(fire())).unwrap();
    game.step(&choose_slot(Side::Mine, Slot::Bench(0))).unwrap();
    game.step(&Action::Done).unwrap();
    assert!(in_main(&game));
    let me = &game.state.players[0];
    assert_eq!(me.active.as_ref().unwrap().energy, vec![lightning()]);
    assert_eq!(me.bench[0].energy, vec![fire()]);
    // The rest is shuffled back into the deck.
    assert_eq!(me.deck.len(), 3);
    assert_eq!(logged(&game, EventKind::Shuffle), vec![(0, None, 0)]);
}

fn lunatone() -> CardId {
    print("MEG", "74")
}

fn solrock() -> CardId {
    print("MEG", "75")
}

fn fighting() -> CardId {
    energy(EnergyType::Fighting)
}

#[test]
fn lunar_cycle_needs_solrock() {
    let mut s = ability_base();
    s.players[0].bench.push(InPlay::new(lunatone(), 0));
    s.players[0].hand = vec![fighting(), fire()];
    s.players[0].deck = vec![water(); 5];
    // No Solrock in play.
    assert!(!can_use(&Game::from_state(s.clone(), 1), Slot::Bench(0)));

    // Solrock, but no Basic Fighting Energy in the hand.
    let mut no_energy = s.clone();
    no_energy.players[0].bench.push(InPlay::new(solrock(), 0));
    no_energy.players[0].hand = vec![fire(), charmander()];
    assert!(!can_use(&Game::from_state(no_energy, 1), Slot::Bench(0)));

    // A second Lunatone: "Lunar Cycle" can be used only once per turn between them.
    s.players[0].bench.push(InPlay::new(solrock(), 0));
    s.players[0].bench.push(InPlay::new(lunatone(), 0));
    s.players[0].hand = vec![fighting(), fighting(), fire()];
    let mut game = Game::from_state(s, 1);
    assert!(can_use(&game, Slot::Bench(0)) && can_use(&game, Slot::Bench(2)));
    game.step(&use_ability(Slot::Bench(0))).unwrap();
    // Only a Basic Fighting Energy card is discarded as the cost.
    game.step(&Action::ChooseCard(fighting())).unwrap();
    assert!(in_main(&game));
    let me = &game.state.players[0];
    assert_eq!(me.discard, vec![fighting()]);
    assert_eq!(me.hand.len(), 2 + 3);
    assert_eq!(me.deck.len(), 2);
    assert!(!can_use(&game, Slot::Bench(0)));
    assert!(!can_use(&game, Slot::Bench(2)));
}

#[test]
fn fiery_flapping_needs_articuno_and_zapdos_in_play() {
    // Moltres 30C 11, Articuno 30C 18, Zapdos 30C 55.
    let moltres = print("30C", "11");
    let (articuno, zapdos) = (print("30C", "18"), print("30C", "55"));
    let mut s = ability_base();
    s.players[0].active = Some(InPlay::new(moltres, 0));
    s.players[0].hand = vec![fire(), grass()];
    // Neither, or only one of them: not offered.
    assert!(!can_use(&Game::from_state(s.clone(), 1), Slot::Active));
    s.players[0].bench = vec![InPlay::new(articuno, 0)];
    assert!(!can_use(&Game::from_state(s.clone(), 1), Slot::Active));
    s.players[0].bench.push(InPlay::new(zapdos, 0));
    let mut game = Game::from_state(s.clone(), 1);
    assert!(can_use(&game, Slot::Active));
    game.step(&use_ability(Slot::Active)).unwrap();
    // Only the Basic Fire Energy is offered, and it goes onto Moltres at once.
    // The Energy is asked for (only the Basic Fire Energy); the Pokémon is This, never a choice.
    assert_eq!(game.legal_actions(), vec![Action::ChooseCard(fire())]);
    game.step(&Action::ChooseCard(fire())).unwrap();
    assert!(in_main(&game));
    let me = &game.state.players[0];
    assert_eq!(me.active.as_ref().unwrap().energy, vec![fire()]);
    assert_eq!(me.hand, vec![grass()]);
    // Not the turn's attachment; once per turn.
    assert!(!game.state.flags.energy_attached);
    assert!(!can_use(&game, Slot::Active));
    // No Basic Fire Energy in hand: not offered.
    s.players[0].hand = vec![grass()];
    assert!(!can_use(&Game::from_state(s, 1), Slot::Active));
}

#[test]
fn stone_arms_attaches_fighting_energy_to_a_fighting_pokemon() {
    // Barbaracle POR 43 (Fighting); Cynthia's Gible DRI 102 (Fighting) on the Bench.
    let (barbaracle, gible) = (print("POR", "43"), print("DRI", "102"));
    let fighting = energy(EnergyType::Fighting);
    let mut s = ability_base();
    s.players[0].active = Some(InPlay::new(charmander(), 0));
    s.players[0].bench = vec![InPlay::new(barbaracle, 0), InPlay::new(gible, 0)];
    s.players[0].hand = vec![fighting, fire()];
    let mut game = Game::from_state(s.clone(), 1);
    assert!(can_use(&game, Slot::Bench(0)));
    game.step(&use_ability(Slot::Bench(0))).unwrap();
    // The Fire Pokémon is not a target.
    let targets: Vec<Action> = game
        .legal_actions()
        .into_iter()
        .filter(|a| matches!(a, Action::ChooseSlot { .. }))
        .collect();
    assert_eq!(
        targets,
        vec![mine_slot(Slot::Bench(0)), mine_slot(Slot::Bench(1))]
    );
    game.step(&mine_slot(Slot::Bench(1))).unwrap();
    // After the Pokémon, the Basic Fighting Energy is asked for.
    assert_eq!(game.legal_actions(), vec![Action::ChooseCard(fighting)]);
    game.step(&Action::ChooseCard(fighting)).unwrap();
    assert!(in_main(&game));
    let me = &game.state.players[0];
    assert_eq!(me.bench[1].energy, vec![fighting]);
    assert_eq!(me.hand, vec![fire()]);
    assert!(!game.state.flags.energy_attached);
    assert!(!can_use(&game, Slot::Bench(0)));
    // No Basic Fighting Energy in hand: not offered.
    s.players[0].hand = vec![fire()];
    assert!(!can_use(&Game::from_state(s, 1), Slot::Bench(0)));
}

#[test]
fn bloodmoon_ursaluna_attaches_two_fighting_from_hand() {
    let ursaluna = print("SFA", "25");
    let fighting = energy(EnergyType::Fighting);
    let mut s = ability_base();
    s.players[0].hand = vec![ursaluna, fighting, fighting, fighting, water()];
    let mut game = Game::from_state(s.clone(), 1);
    game.step(&Action::PlayBasic(ursaluna)).unwrap();
    assert_eq!(game.legal_actions(), vec![Action::Yes, Action::Done]);
    game.step(&Action::Yes).unwrap();
    // One card first, then up to one more.
    assert_eq!(options(&game), (vec![fighting], false));
    game.step(&Action::ChooseCard(fighting)).unwrap();
    assert_eq!(options(&game), (vec![fighting], true));
    game.step(&Action::ChooseCard(fighting)).unwrap();
    assert!(in_main(&game));
    let me = &game.state.players[0];
    assert_eq!(me.bench[0].energy, vec![fighting, fighting]);
    assert_eq!(sorted(me.hand.clone()), sorted(vec![fighting, water()]));
    assert_eq!(logged(&game, EventKind::Attach).len(), 2);
    // An effect: the turn's Energy attachment is still there.
    assert!(game.legal_actions().contains(&Action::AttachEnergy {
        card: fighting,
        target: Slot::Bench(0),
    }));
    // No Basic Fighting Energy in the hand: nothing is offered.
    s.players[0].hand = vec![ursaluna, water()];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::PlayBasic(ursaluna)).unwrap();
    assert!(in_main(&game));
}

fn oricorio_ex() -> CardId {
    print("PFL", "18")
}

fn mega_charizard_x() -> CardId {
    print("PFL", "13")
}

#[test]
fn excited_turbo_attaches_fire_to_bench() {
    let fire = energy(EnergyType::Fire);
    let board = |bench: Vec<InPlay>, hand: Vec<CardId>| {
        let mut s = ability_base();
        s.players[0].active = Some(InPlay::new(oricorio_ex(), 0));
        s.players[0].bench = bench;
        s.players[0].hand = hand;
        Game::from_state(s, 1)
    };
    let bench = || {
        vec![
            InPlay::new(mega_charizard_x(), 0),
            InPlay::new(froakie(), 0),
            InPlay::new(charmander(), 0),
        ]
    };
    let mut game = board(bench(), vec![fire, fire, fire, water()]);
    assert!(can_use(&game, Slot::Active));
    // Twice in a turn ("as often as you like"), only on a Benched Fire Pokémon.
    for _ in 0..2 {
        game.step(&use_ability(Slot::Active)).unwrap();
        // The Pokémon first (only Fire ones on the Bench), then the card.
        assert_eq!(
            game.legal_actions(),
            vec![mine_slot(Slot::Bench(0)), mine_slot(Slot::Bench(2))]
        );
        game.step(&mine_slot(Slot::Bench(2))).unwrap();
        assert_eq!(game.legal_actions(), vec![Action::ChooseCard(fire)]);
        game.step(&Action::ChooseCard(fire)).unwrap();
        assert!(in_main(&game));
    }
    let me = &game.state.players[0];
    assert_eq!(me.bench[2].energy, vec![fire, fire]);
    assert!(me.bench[1].energy.is_empty());
    assert_eq!(me.hand, vec![fire, water()]);
    // The attachment for the turn is still there.
    assert!(!game.state.flags.energy_attached);
    assert!(game.legal_actions().contains(&Action::AttachEnergy {
        card: fire,
        target: Slot::Bench(0)
    }));

    // No Fire Mega Evolution ex in play: not offered.
    let no_mega = vec![InPlay::new(froakie(), 0), InPlay::new(charmander(), 0)];
    assert!(!can_use(&board(no_mega, vec![fire]), Slot::Active));
    // No Basic Fire Energy in hand: not offered.
    assert!(!can_use(&board(bench(), vec![water()]), Slot::Active));
}

fn delphox() -> CardId {
    print("CRI", "13")
}

fn jellicent() -> CardId {
    print("DLR", "28")
}

#[test]
fn delphox_discards_a_fire_energy_and_draws_to_seven() {
    let board = |hand: Vec<CardId>| {
        let mut s = ability_base();
        s.players[0].bench.push(InPlay::new(delphox(), 0));
        s.players[0].hand = hand;
        s.players[0].deck = vec![water(); 10];
        Game::from_state(s, 1)
    };
    // No Basic Fire Energy card in hand: not offered.
    assert!(!can_use(&board(vec![water(), grass()]), Slot::Bench(0)));

    let mut game = board(vec![fire(), water(), fire(), grass()]);
    game.step(&use_ability(Slot::Bench(0))).unwrap();
    // Only a Basic Fire Energy card pays.
    assert_eq!(game.legal_actions(), vec![Action::ChooseCard(fire())]);
    game.step(&Action::ChooseCard(fire())).unwrap();
    assert!(in_main(&game));
    let me = &game.state.players[0];
    assert_eq!(me.discard, vec![fire()]);
    assert_eq!(me.hand.len(), 7);
    assert_eq!(me.deck.len(), 10 - 4);
    assert!(!can_use(&game, Slot::Bench(0)));

    // Already 7 or more after the discard: nothing is drawn.
    let mut game = board(vec![fire(); 8]);
    game.step(&use_ability(Slot::Bench(0))).unwrap();
    game.step(&Action::ChooseCard(fire())).unwrap();
    assert_eq!(game.state.players[0].hand.len(), 7);
    assert_eq!(game.state.players[0].deck.len(), 10);
}

#[test]
fn jellicent_draws_then_may_put_a_card_on_the_bottom() {
    let board = |deck: Vec<CardId>| {
        let mut s = ability_base();
        s.players[0].bench.push(InPlay::new(jellicent(), 0));
        s.players[0].hand = vec![grass()];
        s.players[0].deck = deck;
        Game::from_state(s, 1)
    };
    // An empty deck: not offered (it would draw nothing).
    assert!(!can_use(&board(vec![]), Slot::Bench(0)));

    let mut game = board(vec![water(), fire()]);
    game.step(&use_ability(Slot::Bench(0))).unwrap();
    // The card was drawn; now the question.
    assert_eq!(game.legal_actions(), vec![Action::Yes, Action::Done]);
    assert_eq!(
        sorted(game.state.players[0].hand.clone()),
        sorted(vec![grass(), fire()])
    );
    game.step(&Action::Yes).unwrap();
    assert_eq!(options(&game), (sorted(vec![grass(), fire()]), false));
    game.step(&Action::ChooseCard(grass())).unwrap();
    assert!(in_main(&game));
    let me = &game.state.players[0];
    assert_eq!(me.hand, vec![fire()]);
    // The bottom of the deck is its first card.
    assert_eq!(me.deck, vec![grass(), water()]);
    assert!(!can_use(&game, Slot::Bench(0)));

    // Done: keeps the drawn card.
    let mut game = board(vec![water(), fire()]);
    game.step(&use_ability(Slot::Bench(0))).unwrap();
    game.step(&Action::Done).unwrap();
    assert!(in_main(&game));
    assert_eq!(game.state.players[0].hand.len(), 2);
    assert_eq!(game.state.players[0].deck, vec![water()]);
}

fn vivillon_grand_wing() -> CardId {
    print("POR", "9")
}

fn rockruff() -> CardId {
    print("JTG", "84")
}

fn lycanroc() -> CardId {
    print("JTG", "85")
}

fn spiky_energy() -> CardId {
    print("JTG", "159")
}

fn skwovet() -> CardId {
    print("DRI", "158")
}

fn arvens_greedent() -> CardId {
    print("DRI", "159")
}

fn arvens_sandwich() -> CardId {
    print("DRI", "161")
}

fn quaquaval() -> CardId {
    print("SSP", "52")
}

#[test]
fn grand_wing_sends_their_hand_under_their_deck_and_they_draw_four() {
    let mut s = ability_base();
    s.players[0].bench = vec![InPlay::new(vivillon_grand_wing(), 0)];
    // An empty hand: nothing goes under the deck, so there is no draw either; not offered.
    assert!(!can_use(&Game::from_state(s.clone(), 1), Slot::Bench(0)));

    s.players[1].hand = vec![fire(), grass(), lightning()];
    let mut game = Game::from_state(s, 1);
    game.step(&use_ability(Slot::Bench(0))).unwrap();
    assert!(in_main(&game));
    let opp = &game.state.players[1];
    // The four cards come from the top of the deck; the old hand sits under it.
    assert_eq!(opp.hand, vec![water(); 4]);
    assert_eq!(opp.deck.len(), 9);
    assert_eq!(
        sorted(opp.deck[..3].to_vec()),
        sorted(vec![fire(), grass(), lightning()])
    );
    assert_eq!(logged(&game, EventKind::Draw), vec![(1, None, 4)]);
    assert!(!can_use(&game, Slot::Bench(0)));
}

#[test]
fn spike_clad_attaches_up_to_two_spiky_energy_from_the_discard_when_evolving() {
    let mut s = ability_base();
    s.players[0].bench = vec![InPlay::new(rockruff(), 0)];
    s.players[0].hand = vec![lycanroc()];
    s.players[0].discard = vec![spiky_energy(), water(), spiky_energy(), spiky_energy()];
    let evolve = Action::Evolve {
        card: lycanroc(),
        target: Slot::Bench(0),
    };

    let mut game = Game::from_state(s.clone(), 1);
    game.step(&evolve).unwrap();
    assert_eq!(game.legal_actions(), vec![Action::Yes, Action::Done]);
    game.step(&Action::Yes).unwrap();
    // Only Spiky Energy fits.
    assert_eq!(options(&game), (vec![spiky_energy()], false));
    game.step(&Action::ChooseCard(spiky_energy())).unwrap();
    assert_eq!(options(&game), (vec![spiky_energy()], true));
    game.step(&Action::ChooseCard(spiky_energy())).unwrap();
    assert!(in_main(&game));
    let me = &game.state.players[0];
    assert_eq!(me.bench[0].cards, vec![rockruff(), lycanroc()]);
    assert_eq!(me.bench[0].energy, vec![spiky_energy(), spiky_energy()]);
    assert_eq!(
        sorted(me.discard.clone()),
        sorted(vec![water(), spiky_energy()])
    );

    // Done at the offer: nothing is attached.
    let mut game = Game::from_state(s.clone(), 1);
    game.step(&evolve).unwrap();
    game.step(&Action::Done).unwrap();
    assert!(in_main(&game));
    assert!(game.state.players[0].bench[0].energy.is_empty());

    // No Spiky Energy in the discard pile: no offer.
    s.players[0].discard = vec![water()];
    let mut game = Game::from_state(s, 1);
    game.step(&evolve).unwrap();
    assert!(in_main(&game));
    assert_eq!(game.state.players[0].bench[0].top_card(), lycanroc());
}

#[test]
fn greedy_order_returns_up_to_two_arvens_sandwich_from_the_discard_when_evolving() {
    let mut s = ability_base();
    s.players[0].bench = vec![InPlay::new(skwovet(), 0)];
    s.players[0].hand = vec![arvens_greedent()];
    s.players[0].discard = vec![
        arvens_sandwich(),
        water(),
        arvens_sandwich(),
        arvens_sandwich(),
    ];
    let evolve = Action::Evolve {
        card: arvens_greedent(),
        target: Slot::Bench(0),
    };

    let mut game = Game::from_state(s.clone(), 1);
    game.step(&evolve).unwrap();
    assert_eq!(game.legal_actions(), vec![Action::Yes, Action::Done]);
    game.step(&Action::Yes).unwrap();
    assert_eq!(options(&game), (vec![arvens_sandwich()], false));
    game.step(&Action::ChooseCard(arvens_sandwich())).unwrap();
    game.step(&Action::ChooseCard(arvens_sandwich())).unwrap();
    assert!(in_main(&game));
    let me = &game.state.players[0];
    assert_eq!(me.hand, vec![arvens_sandwich(), arvens_sandwich()]);
    assert_eq!(
        sorted(me.discard.clone()),
        sorted(vec![water(), arvens_sandwich()])
    );

    // Done at the offer: nothing moves.
    let mut game = Game::from_state(s.clone(), 1);
    game.step(&evolve).unwrap();
    game.step(&Action::Done).unwrap();
    assert!(game.state.players[0].hand.is_empty());

    // One Sandwich: it alone comes back. None: no offer.
    s.players[0].discard = vec![water(), arvens_sandwich()];
    let mut game = Game::from_state(s.clone(), 1);
    game.step(&evolve).unwrap();
    game.step(&Action::Yes).unwrap();
    game.step(&Action::ChooseCard(arvens_sandwich())).unwrap();
    assert!(in_main(&game));
    assert_eq!(game.state.players[0].hand, vec![arvens_sandwich()]);
    s.players[0].discard = vec![water()];
    let mut game = Game::from_state(s, 1);
    game.step(&evolve).unwrap();
    assert!(in_main(&game));
}

#[test]
fn up_tempo_puts_a_card_under_the_deck_then_draws_to_five() {
    let board = |hand: Vec<CardId>| {
        let mut s = ability_base();
        s.players[0].bench = vec![InPlay::new(quaquaval(), 0)];
        s.players[0].hand = hand;
        Game::from_state(s, 1)
    };
    // An empty hand cannot pay the cost: not offered.
    assert!(!can_use(&board(vec![]), Slot::Bench(0)));

    let mut game = board(vec![fire(), grass()]);
    game.step(&use_ability(Slot::Bench(0))).unwrap();
    assert_eq!(options(&game), (sorted(vec![fire(), grass()]), false));
    game.step(&Action::ChooseCard(fire())).unwrap();
    assert!(in_main(&game));
    let me = &game.state.players[0];
    // The cost goes under the deck (the deck's first card), then 4 are drawn from the top.
    assert_eq!(me.deck.len(), 7);
    assert_eq!(me.deck[0], fire());
    assert_eq!(me.hand.len(), 5);
    assert!(me.hand.contains(&grass()));
    assert_eq!(logged(&game, EventKind::Draw), vec![(0, None, 4)]);
    assert!(!can_use(&game, Slot::Bench(0)));

    // Six cards: the cost leaves five, so nothing is drawn (the cost is paid all the same).
    let mut game = board(vec![
        fire(),
        grass(),
        water(),
        water(),
        water(),
        lightning(),
    ]);
    game.step(&use_ability(Slot::Bench(0))).unwrap();
    game.step(&Action::ChooseCard(lightning())).unwrap();
    assert!(in_main(&game));
    assert_eq!(game.state.players[0].hand.len(), 5);
    assert_eq!(game.state.players[0].deck.len(), 11);
    assert!(logged(&game, EventKind::Draw).is_empty());
}
