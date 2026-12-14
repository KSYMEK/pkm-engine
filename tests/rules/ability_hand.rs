//! Abilities that use cards from the hand.

use pkm_engine::actions::{Action, Side};
use pkm_engine::cards::{CardId, EnergyType};
use pkm_engine::effects::PromptKind;
use pkm_engine::game::Game;
use pkm_engine::observe::effect_prompt;
use pkm_engine::replay::player_view;
use pkm_engine::state::{EventKind, InPlay, Slot};
use pkm_engine::testing::{blank_state, energy, in_main, in_play, logged, options, print};

use crate::common::{
    ability_base, can_use, charmander, choose_slot, froakie, kangaskhan, mine_slot, sorted, theirs,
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

    // Five cards: the cost leaves four, and one is drawn.
    let mut game = board(vec![fire(), grass(), water(), water(), lightning()]);
    game.step(&use_ability(Slot::Bench(0))).unwrap();
    game.step(&Action::ChooseCard(lightning())).unwrap();
    assert_eq!(game.state.players[0].hand.len(), 5);
    assert_eq!(logged(&game, EventKind::Draw), vec![(0, None, 1)]);
    // Six cards: the cost would leave five and nothing would be drawn, so the Ability can't be
    // used (https://compendium.pokegym.net/ruling/2042/).
    let game = board(vec![
        fire(),
        grass(),
        water(),
        water(),
        water(),
        lightning(),
    ]);
    assert!(!can_use(&game, Slot::Bench(0)));
}

fn infernape() -> CardId {
    print("TWM", "33")
}

fn magmortar() -> CardId {
    print("DLR", "21")
}

fn electivire() -> CardId {
    print("DLR", "31")
}

fn phantump() -> CardId {
    print("CRI", "38")
}

fn trevenant() -> CardId {
    print("CRI", "39")
}

fn gumshoos() -> CardId {
    print("MEG", "110")
}

fn mandibuzz() -> CardId {
    print("WHT", "64")
}

fn vullaby() -> CardId {
    print("WHT", "63")
}

fn aipom() -> CardId {
    print("TWM", "137")
}

fn ambipom() -> CardId {
    print("TWM", "138")
}

fn cutiefly() -> CardId {
    print("JTG", "66")
}

fn ribombee() -> CardId {
    print("JTG", "67")
}

fn fidough() -> CardId {
    print("SCR", "66")
}

fn dachsbun() -> CardId {
    print("SCR", "67")
}

fn cottonee() -> CardId {
    print("TEF", "14")
}

fn whimsicott() -> CardId {
    print("TEF", "15")
}

fn ledyba() -> CardId {
    print("SCR", "2")
}

fn ledian() -> CardId {
    print("SCR", "3")
}

fn charmeleon() -> CardId {
    print("PFL", "12")
}

fn clefable() -> CardId {
    print("POR", "31")
}

fn evolve(card: CardId, target: Slot) -> Action {
    Action::Evolve { card, target }
}

/// A Pokémon with `energy` attached and `damage` on it.
fn hurt(card: CardId, energy: &[CardId], damage: u16) -> InPlay {
    let mut mon = InPlay::new(card, 0);
    mon.energy = energy.to_vec();
    mon.damage = damage;
    mon
}

#[test]
fn infernape_attaches_basic_fire_and_fighting_energy_from_the_hand() {
    let mut s = ability_base();
    s.players[0].bench = vec![InPlay::new(infernape(), 0), InPlay::new(froakie(), 0)];
    s.players[0].hand = vec![fire(), fire(), fighting(), water()];
    let mut game = Game::from_state(s.clone(), 1);
    assert!(can_use(&game, Slot::Bench(0)));
    game.step(&use_ability(Slot::Bench(0))).unwrap();
    // A Basic Fire, a Basic Fighting or 1 of each: never none once used (an Ability).
    assert_eq!(
        game.legal_actions(),
        vec![
            Action::ChooseNumber(0),
            Action::ChooseNumber(1),
            Action::ChooseNumber(2)
        ]
    );
    game.step(&Action::ChooseNumber(2)).unwrap();
    assert_eq!(options(&game), (sorted(vec![fire()]), false));
    game.step(&Action::ChooseCard(fire())).unwrap();
    game.step(&mine_slot(Slot::Active)).unwrap();
    assert_eq!(options(&game), (vec![fighting()], false));
    game.step(&Action::ChooseCard(fighting())).unwrap();
    game.step(&mine_slot(Slot::Bench(1))).unwrap();
    assert!(in_main(&game));
    let me = &game.state.players[0];
    assert_eq!(me.active.as_ref().unwrap().energy, vec![fire()]);
    assert_eq!(me.bench[1].energy, vec![fighting()]);
    assert_eq!(sorted(me.hand.clone()), sorted(vec![fire(), water()]));
    assert_eq!(logged(&game, EventKind::Attach).len(), 2);
    // Once during the turn.
    assert!(!can_use(&game, Slot::Bench(0)));

    // The Fire Energy only: the Fighting is not asked.
    let mut game = Game::from_state(s.clone(), 1);
    game.step(&use_ability(Slot::Bench(0))).unwrap();
    game.step(&Action::ChooseNumber(0)).unwrap();
    game.step(&Action::ChooseCard(fire())).unwrap();
    game.step(&mine_slot(Slot::Active)).unwrap();
    assert!(in_main(&game));
    assert_eq!(game.state.players[0].hand.len(), 3);

    // No Basic Fighting Energy in the hand: the Fire Energy is the only choice.
    let mut only_fire = s.clone();
    only_fire.players[0].hand = vec![fire(), water()];
    let mut game = Game::from_state(only_fire, 1);
    game.step(&use_ability(Slot::Bench(0))).unwrap();
    assert_eq!(game.legal_actions(), vec![Action::ChooseNumber(0)]);

    // No Basic Fire or Fighting Energy in the hand: not offered.
    s.players[0].hand = vec![water(), grass()];
    assert!(!can_use(&Game::from_state(s, 1), Slot::Bench(0)));
}

#[test]
fn buddy_boost_attaches_fire_and_lightning_energy_to_electivire_and_magmortar() {
    let mut s = ability_base();
    s.players[0].bench = vec![
        InPlay::new(magmortar(), 0),
        InPlay::new(electivire(), 0),
        InPlay::new(froakie(), 0),
    ];
    s.players[0].hand = vec![fire(), lightning(), grass()];
    let mut game = Game::from_state(s.clone(), 1);
    game.step(&use_ability(Slot::Bench(0))).unwrap();
    game.step(&Action::ChooseNumber(2)).unwrap();
    assert_eq!(options(&game), (vec![fire()], false));
    game.step(&Action::ChooseCard(fire())).unwrap();
    // Only Electivire and Magmortar are Pokémon to attach to.
    assert_eq!(
        game.legal_actions(),
        vec![mine_slot(Slot::Bench(0)), mine_slot(Slot::Bench(1))]
    );
    game.step(&mine_slot(Slot::Bench(1))).unwrap();
    game.step(&Action::ChooseCard(lightning())).unwrap();
    game.step(&mine_slot(Slot::Bench(1))).unwrap();
    assert!(in_main(&game));
    let me = &game.state.players[0];
    assert_eq!(me.bench[1].energy, vec![fire(), lightning()]);
    assert!(me.active.as_ref().unwrap().energy.is_empty());
    assert_eq!(me.hand, vec![grass()]);
    assert!(!can_use(&game, Slot::Bench(0)));

    // Electivire ex is not Electivire: only the two exact names are targets.
    let mut ex = s.clone();
    ex.players[0].bench[1] = InPlay::new(print("DRI", "69"), 0);
    let mut game = Game::from_state(ex, 1);
    game.step(&use_ability(Slot::Bench(0))).unwrap();
    game.step(&Action::ChooseNumber(0)).unwrap();
    game.step(&Action::ChooseCard(fire())).unwrap();
    assert_eq!(game.legal_actions(), vec![mine_slot(Slot::Bench(0))]);

    // Only Grass in the hand: not offered.
    s.players[0].hand = vec![grass()];
    assert!(!can_use(&Game::from_state(s, 1), Slot::Bench(0)));
}

#[test]
fn phantump_evolves_itself_from_the_hand_and_takes_two_counters() {
    let mut s = ability_base();
    s.players[0].bench = vec![InPlay::new(phantump(), 0)];
    s.players[0].hand = vec![trevenant(), water()];
    let mut game = Game::from_state(s.clone(), 1);
    game.step(&use_ability(Slot::Bench(0))).unwrap();
    assert_eq!(options(&game), (vec![trevenant()], false));
    game.step(&Action::ChooseCard(trevenant())).unwrap();
    assert!(in_main(&game));
    let me = &game.state.players[0];
    assert_eq!(me.bench[0].cards, vec![phantump(), trevenant()]);
    assert_eq!(me.bench[0].damage, 20);
    assert_eq!(me.hand, vec![water()]);

    // The card is put onto Phantump from the hand, so the evolution is "played from the hand":
    // Team Rocket's Ampharos DRI 74 (Darkest Impulse) puts its 4 counters on it too.
    let mut darkest = s.clone();
    darkest.players[1].bench = vec![InPlay::new(print("DRI", "74"), 0)];
    let mut game = Game::from_state(darkest, 1);
    game.step(&use_ability(Slot::Bench(0))).unwrap();
    game.step(&Action::ChooseCard(trevenant())).unwrap();
    assert_eq!(game.state.players[0].bench[0].damage, 40 + 20);

    // No card in the hand that evolves from Phantump: not offered.
    s.players[0].hand = vec![water()];
    assert!(!can_use(&Game::from_state(s.clone(), 1), Slot::Bench(0)));
    // Not during my first turn (turn 1 for the first player).
    let mut first = blank_state(1, 0);
    first.players = s.players.clone();
    first.players[0].hand = vec![trevenant()];
    assert!(!can_use(&Game::from_state(first, 1), Slot::Bench(0)));
}

#[test]
fn gumshoos_swaps_a_hand_card_with_the_top_card_of_the_deck() {
    let mut s = ability_base();
    s.players[0].bench = vec![InPlay::new(gumshoos(), 0)];
    s.players[0].hand = vec![fire(), grass()];
    s.players[0].deck = vec![water(), water(), lightning()];
    let mut game = Game::from_state(s.clone(), 1);
    game.step(&use_ability(Slot::Bench(0))).unwrap();
    assert_eq!(options(&game), (sorted(vec![fire(), grass()]), false));
    game.step(&Action::ChooseCard(fire())).unwrap();
    assert!(in_main(&game));
    let me = &game.state.players[0];
    assert_eq!(sorted(me.hand.clone()), sorted(vec![grass(), lightning()]));
    // The old top card is in the hand; the chosen card is the new top card.
    assert_eq!(me.deck, vec![water(), water(), fire()]);
    assert!(!can_use(&game, Slot::Bench(0)));

    // An empty hand or an empty deck: not offered.
    let mut empty_hand = s.clone();
    empty_hand.players[0].hand.clear();
    assert!(!can_use(&Game::from_state(empty_hand, 1), Slot::Bench(0)));
    s.players[0].deck.clear();
    assert!(!can_use(&Game::from_state(s, 1), Slot::Bench(0)));
}

#[test]
fn mandibuzz_puts_a_basic_with_70_hp_or_less_from_their_hand_onto_their_bench() {
    let mut s = ability_base();
    s.players[0].bench = vec![InPlay::new(mandibuzz(), 0)];
    s.players[1].hand = vec![vullaby(), kangaskhan(), charmander(), fire()];
    let mut game = Game::from_state(s.clone(), 1);
    game.step(&use_ability(Slot::Bench(0))).unwrap();
    // Their whole hand is revealed; only a Basic with 70 HP or less may be picked.
    assert_eq!(logged(&game, EventKind::Reveal).len(), 4);
    let (cards, done) = options(&game);
    assert!(!done);
    assert!(cards.contains(&vullaby()));
    assert!(!cards.contains(&kangaskhan()) && !cards.contains(&fire()));
    game.step(&Action::ChooseCard(vullaby())).unwrap();
    assert!(in_main(&game));
    let opp = &game.state.players[1];
    assert_eq!(opp.bench.len(), 1);
    assert_eq!(opp.bench[0].top_card(), vullaby());
    assert_eq!(opp.bench[0].turn_played, 3);
    assert_eq!(opp.hand.len(), 3);
    assert!(!can_use(&game, Slot::Bench(0)));

    // A full Bench: the hand is revealed, nothing can be put there.
    s.players[1].bench = vec![InPlay::new(froakie(), 0); 5];
    let mut game = Game::from_state(s.clone(), 1);
    game.step(&use_ability(Slot::Bench(0))).unwrap();
    assert!(in_main(&game));
    assert_eq!(game.state.players[1].hand.len(), 4);
    // Nothing that fits: the same.
    s.players[1].bench.clear();
    s.players[1].hand = vec![kangaskhan(), fire()];
    let mut game = Game::from_state(s, 1);
    game.step(&use_ability(Slot::Bench(0))).unwrap();
    assert!(in_main(&game));
    assert!(game.state.players[1].bench.is_empty());
}

#[test]
fn ambipom_shuffles_a_random_card_from_their_hand_into_their_deck_per_heads() {
    let mut s = ability_base();
    s.players[0].bench = vec![InPlay::new(aipom(), 0)];
    s.players[0].hand = vec![ambipom()];
    s.players[1].hand = vec![fire(), grass(), lightning()];
    let play = evolve(ambipom(), Slot::Bench(0));
    let mut seen = Vec::new();
    for seed in 0..24 {
        let mut game = Game::from_state(s.clone(), seed);
        game.step(&play).unwrap();
        assert_eq!(game.legal_actions(), vec![Action::Yes, Action::Done]);
        game.step(&Action::Yes).unwrap();
        assert!(in_main(&game));
        let heads = logged(&game, EventKind::CoinFlip)
            .iter()
            .filter(|c| c.2 == 1)
            .count();
        assert_eq!(logged(&game, EventKind::CoinFlip).len(), 2);
        let opp = &game.state.players[1];
        assert_eq!(opp.hand.len(), 3 - heads);
        assert_eq!(opp.deck.len(), 10 + heads);
        assert_eq!(logged(&game, EventKind::Reveal).len(), heads);
        seen.push(heads);
    }
    // Every number of heads shows up: the cards really depend on the coins.
    for heads in 0..=2 {
        assert!(seen.contains(&heads), "no seed with {heads} heads");
    }

    // Done at the offer: no coins.
    let mut game = Game::from_state(s.clone(), 1);
    game.step(&play).unwrap();
    game.step(&Action::Done).unwrap();
    assert!(logged(&game, EventKind::CoinFlip).is_empty());
    assert_eq!(game.state.players[1].hand.len(), 3);

    // An empty hand: heads take nothing, the opponent's deck is not shuffled for nothing.
    s.players[1].hand.clear();
    let mut game = Game::from_state(s, 1);
    game.step(&play).unwrap();
    game.step(&Action::Yes).unwrap();
    assert!(in_main(&game));
    assert_eq!(game.state.players[1].deck.len(), 10);
}

#[test]
fn ribombee_puts_any_number_of_their_hand_basics_onto_their_bench() {
    let mut s = ability_base();
    s.players[0].bench = vec![InPlay::new(cutiefly(), 0)];
    s.players[0].hand = vec![ribombee()];
    s.players[1].hand = vec![vullaby(), cottonee(), kangaskhan(), fire()];
    let play = evolve(ribombee(), Slot::Bench(0));
    let mut game = Game::from_state(s.clone(), 1);
    game.step(&play).unwrap();
    game.step(&Action::Yes).unwrap();
    assert_eq!(logged(&game, EventKind::Reveal).len(), 4);
    // Every Basic Pokémon in their hand, whatever its HP; Done at any time.
    assert_eq!(
        options(&game),
        (sorted(vec![vullaby(), cottonee(), kangaskhan()]), true)
    );
    game.step(&Action::ChooseCard(vullaby())).unwrap();
    game.step(&Action::ChooseCard(kangaskhan())).unwrap();
    game.step(&Action::Done).unwrap();
    assert!(in_main(&game));
    let opp = &game.state.players[1];
    assert_eq!(opp.bench.len(), 2);
    assert_eq!(opp.bench[0].top_card(), vullaby());
    assert_eq!(opp.bench[1].top_card(), kangaskhan());
    assert_eq!(sorted(opp.hand.clone()), sorted(vec![cottonee(), fire()]));

    // The Bench has room for two more only: the third is not offered.
    s.players[1].bench = vec![InPlay::new(froakie(), 0); 4];
    let mut game = Game::from_state(s.clone(), 1);
    game.step(&play).unwrap();
    game.step(&Action::Yes).unwrap();
    game.step(&Action::ChooseCard(vullaby())).unwrap();
    assert!(in_main(&game));
    assert_eq!(game.state.players[1].bench.len(), 5);

    // No Basic Pokémon in their hand: the hand is revealed, nothing is asked.
    s.players[1].hand = vec![fire()];
    let mut game = Game::from_state(s, 1);
    game.step(&play).unwrap();
    game.step(&Action::Yes).unwrap();
    assert!(in_main(&game));
    assert_eq!(logged(&game, EventKind::Reveal).len(), 1);
}

#[test]
fn dachsbun_ex_heals_every_evolution_pokemon_and_discards_their_energy() {
    let mut s = ability_base();
    s.players[0].active = Some(hurt(charmander(), &[fire()], 20));
    s.players[0].bench = vec![
        hurt(fidough(), &[water(), water()], 30),
        hurt(charmeleon(), &[grass()], 40),
        hurt(charmeleon(), &[fire()], 0),
    ];
    s.players[0].hand = vec![dachsbun()];
    let play = evolve(dachsbun(), Slot::Bench(0));
    let mut game = Game::from_state(s.clone(), 1);
    game.step(&play).unwrap();
    game.step(&Action::Yes).unwrap();
    assert!(in_main(&game));
    let me = &game.state.players[0];
    // Dachsbun ex and the damaged Charmeleon: healed, no Energy left.
    for slot in 0..2 {
        assert_eq!(me.bench[slot].damage, 0);
        assert!(me.bench[slot].energy.is_empty());
    }
    // The undamaged Charmeleon keeps its Energy; the Basic Charmander is not an Evolution.
    assert_eq!(me.bench[2].energy, vec![fire()]);
    assert_eq!(me.active.as_ref().unwrap().damage, 20);
    assert_eq!(me.active.as_ref().unwrap().energy, vec![fire()]);
    assert_eq!(
        sorted(me.discard.clone()),
        sorted(vec![water(), water(), grass()])
    );

    // Done at the offer: nothing is healed.
    let mut game = Game::from_state(s.clone(), 1);
    game.step(&play).unwrap();
    game.step(&Action::Done).unwrap();
    assert_eq!(game.state.players[0].bench[1].damage, 40);

    // No damage on any Evolution Pokémon: no offer, the Energy stays.
    s.players[0].bench = vec![hurt(fidough(), &[water()], 30), InPlay::new(froakie(), 0)];
    s.players[0].bench[0].damage = 0;
    s.players[0].active.as_mut().unwrap().damage = 50;
    let mut game = Game::from_state(s, 1);
    game.step(&play).unwrap();
    assert!(in_main(&game));
    assert_eq!(game.state.players[0].bench[0].energy, vec![water()]);
}

#[test]
fn whimsicott_heals_the_active_grass_pokemon_and_discards_its_energy() {
    let mut s = ability_base();
    s.players[0].active = Some(hurt(cottonee(), &[grass(), grass()], 30));
    s.players[0].bench = vec![hurt(froakie(), &[water()], 20)];
    s.players[0].hand = vec![whimsicott()];
    let play = evolve(whimsicott(), Slot::Active);
    let mut game = Game::from_state(s.clone(), 1);
    game.step(&play).unwrap();
    game.step(&Action::Yes).unwrap();
    assert!(in_main(&game));
    let me = &game.state.players[0];
    let active = me.active.as_ref().unwrap();
    assert_eq!(active.damage, 0);
    assert!(active.energy.is_empty());
    assert_eq!(me.discard, vec![grass(), grass()]);
    assert_eq!(me.bench[0].damage, 20);

    // An Active that is not a Grass Pokémon: no offer (the Benched Cottonee evolves instead).
    let mut other = s.clone();
    other.players[0].active = Some(hurt(charmander(), &[fire()], 30));
    other.players[0].bench = vec![hurt(cottonee(), &[grass()], 30)];
    let mut game = Game::from_state(other, 1);
    game.step(&evolve(whimsicott(), Slot::Bench(0))).unwrap();
    assert!(in_main(&game));
    assert_eq!(game.state.players[0].active.as_ref().unwrap().damage, 30);

    // No damage: no offer, the Energy stays.
    s.players[0].active.as_mut().unwrap().damage = 0;
    let mut game = Game::from_state(s, 1);
    game.step(&play).unwrap();
    assert!(in_main(&game));
    assert_eq!(
        game.state.players[0].active.as_ref().unwrap().energy.len(),
        2
    );
}

#[test]
fn ledian_switches_in_a_benched_pokemon_with_90_hp_or_less_remaining() {
    let mut s = ability_base();
    s.players[0].bench = vec![InPlay::new(ledyba(), 0)];
    s.players[0].hand = vec![ledian()];
    // Benched: Vullaby (70 HP), Kangaskhan (big, hurt but still above 90), Cottonee (60 HP).
    let mut big = InPlay::new(kangaskhan(), 0);
    big.damage = 10;
    s.players[1].bench = vec![InPlay::new(vullaby(), 0), big, InPlay::new(cottonee(), 0)];
    let play = evolve(ledian(), Slot::Bench(0));
    let mut game = Game::from_state(s.clone(), 1);
    game.step(&play).unwrap();
    game.step(&Action::Yes).unwrap();
    assert_eq!(
        game.legal_actions(),
        vec![theirs(Slot::Bench(0)), theirs(Slot::Bench(2))]
    );
    game.step(&theirs(Slot::Bench(2))).unwrap();
    assert!(in_main(&game));
    let opp = &game.state.players[1];
    assert_eq!(opp.active.as_ref().unwrap().top_card(), cottonee());
    assert_eq!(opp.bench[2].top_card(), charmander());

    // Done at the offer: no switch.
    let mut game = Game::from_state(s.clone(), 1);
    game.step(&play).unwrap();
    game.step(&Action::Done).unwrap();
    assert_eq!(
        game.state.players[1].active.as_ref().unwrap().top_card(),
        charmander()
    );

    // A Benched Pokémon with 90 or less HP left because of damage counts; a protected one can't
    // be chosen (Mega Clefable ex stops the effects of Abilities). With no other target another
    // effect blocks the gust: the Ability is still offered and used, and switches nothing
    // (https://compendium.pokegym.net/ruling/2393/).
    s.players[1].bench[1].damage = 250;
    let mut game = Game::from_state(s.clone(), 1);
    game.step(&play).unwrap();
    game.step(&Action::Yes).unwrap();
    assert!(game.legal_actions().contains(&theirs(Slot::Bench(1))));
    s.players[1].bench = vec![hurt(clefable(), &[], 250)];
    let mut game = Game::from_state(s, 1);
    game.step(&play).unwrap();
    game.step(&Action::Yes).unwrap();
    assert!(in_main(&game));
    assert!(logged(&game, EventKind::Switch).is_empty());
    assert_eq!(game.state.players[1].bench[0].top_card(), clefable());
}

fn clawitzer() -> CardId {
    print("MEG", "38")
}

fn zinnias_trust() -> CardId {
    print("DLR", "103")
}

fn boss_orders() -> CardId {
    print("MEG", "114")
}

#[test]
fn two_move_offers_let_their_owner_pick_the_order() {
    // Clawitzer retreats to the Bench (Fall Back to Reload) and Yanmega ex DRI 3 moves to the
    // Active Spot (Buzzing Boost): one decision for both, the Active's first.
    let (grass, yanmega) = (energy(EnergyType::Grass), print("DRI", "3"));
    let board = || {
        let mut s = ability_base();
        s.players[0].active = Some(in_play(clawitzer(), &[water(), water()]));
        s.players[0].bench = vec![InPlay::new(yanmega, 0)];
        s.players[0].hand = vec![water()];
        s.players[0].deck = vec![grass, grass];
        s
    };
    let mut game = Game::from_state(board(), 1);
    game.step(&Action::Retreat { to: 0 }).unwrap();
    assert_eq!(
        effect_prompt(&game.state).map(|p| p.kind),
        Some(PromptKind::ChooseNextEffect)
    );
    let text = player_view(&game.state, 0).pending.unwrap();
    assert!(
        text.ends_with("choose which Ability to use next (Done: none)"),
        "{text}"
    );
    assert_eq!(
        game.legal_actions(),
        vec![
            Action::ChooseCard(yanmega),
            Action::ChooseCard(clawitzer()),
            Action::Done
        ]
    );
    // Fall Back to Reload first, then Buzzing Boost is offered.
    game.step(&Action::ChooseCard(clawitzer())).unwrap();
    game.step(&Action::ChooseCard(water())).unwrap();
    assert_eq!(game.legal_actions(), vec![Action::Yes, Action::Done]);
    game.step(&Action::Yes).unwrap();
    game.step(&Action::ChooseCard(grass)).unwrap();
    game.step(&Action::ChooseCard(grass)).unwrap();
    assert!(in_main(&game));
    let me = &game.state.players[0];
    assert_eq!(me.bench[0].energy, vec![water()]);
    assert_eq!(me.active.as_ref().unwrap().energy, vec![grass, grass]);
    assert_eq!(
        logged(&game, EventKind::Ability),
        vec![(0, Some(clawitzer()), 0), (0, Some(yanmega), 0)]
    );
    // `Done` declines both.
    let mut game = Game::from_state(board(), 1);
    game.step(&Action::Retreat { to: 0 }).unwrap();
    game.step(&Action::Done).unwrap();
    assert!(in_main(&game));
    assert!(logged(&game, EventKind::Ability).is_empty());
}

#[test]
fn fall_back_to_reload_attaches_water_after_moving_to_the_bench() {
    // Clawitzer (Retreat Cost 2) is Active with 2 Water, Froakie is on the Bench.
    let board = |hand: Vec<CardId>| {
        let mut s = ability_base();
        s.players[0].active = Some(in_play(clawitzer(), &[water(), water()]));
        s.players[0].bench = vec![InPlay::new(froakie(), 0)];
        s.players[0].hand = hand;
        s
    };
    // A retreat: offered once the retreat is over, not as an Ability to use.
    let mut game = Game::from_state(board(vec![water(), water(), water(), fire()]), 1);
    assert!(!can_use(&game, Slot::Active));
    game.step(&Action::Retreat { to: 0 }).unwrap();
    assert_eq!(game.state.players[0].bench[0].top_card(), clawitzer());
    assert!(game.state.players[0].bench[0].energy.is_empty());
    assert_eq!(game.legal_actions(), vec![Action::Yes, Action::Done]);
    game.step(&Action::Yes).unwrap();
    // One Basic Water Energy first, then up to one more.
    assert_eq!(options(&game), (vec![water()], false));
    game.step(&Action::ChooseCard(water())).unwrap();
    assert_eq!(options(&game), (vec![water()], true));
    game.step(&Action::ChooseCard(water())).unwrap();
    assert!(in_main(&game));
    let me = &game.state.players[0];
    assert_eq!(me.bench[0].energy, vec![water(), water()]);
    assert_eq!(sorted(me.hand.clone()), sorted(vec![water(), fire()]));
    assert_eq!(
        logged(&game, EventKind::Ability),
        vec![(0, Some(clawitzer()), 0)]
    );
    assert_eq!(logged(&game, EventKind::Attach).len(), 2);
    // Not the turn's Energy attachment.
    assert!(game.legal_actions().contains(&Action::AttachEnergy {
        card: water(),
        target: Slot::Bench(0),
    }));

    // Zinnia's Trust: the offer waits until the Item is over (its Energy move first).
    let mut game = Game::from_state(board(vec![zinnias_trust(), water()]), 1);
    game.step(&Action::PlayTrainer(zinnias_trust())).unwrap();
    game.step(&mine_slot(Slot::Bench(0))).unwrap();
    assert_eq!(options(&game), (vec![water()], false));
    game.step(&Action::ChooseCard(water())).unwrap();
    assert_eq!(game.state.players[0].discard, vec![zinnias_trust()]);
    assert_eq!(game.legal_actions(), vec![Action::Yes, Action::Done]);
    // Declining attaches nothing.
    game.step(&Action::Done).unwrap();
    assert!(in_main(&game));
    assert_eq!(game.state.players[0].bench[0].energy, vec![water()]);
    assert_eq!(game.state.players[0].hand, vec![water()]);

    // No Basic Water Energy in the hand: nothing is offered.
    let mut game = Game::from_state(board(vec![fire()]), 1);
    game.step(&Action::Retreat { to: 0 }).unwrap();
    assert!(in_main(&game));

    // Moved to the Bench by the opponent's Boss's Orders in their turn: nothing.
    let mut s = board(vec![water()]);
    s.turn = 4;
    s.current = 1;
    s.players[1].hand = vec![boss_orders()];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::PlayTrainer(boss_orders())).unwrap();
    game.step(&theirs(Slot::Bench(0))).unwrap();
    assert!(in_main(&game));
    assert_eq!(game.state.players[0].bench[0].top_card(), clawitzer());
    assert!(logged(&game, EventKind::Ability).is_empty());
}

#[test]
fn klinklang_benches_itself_against_a_stage_two() {
    let klinklang = print("SCR", "101");
    let mut s = ability_base();
    s.players[0].hand = vec![klinklang];
    // The opponent has no Stage 2 in play: not offered.
    assert!(
        !Game::from_state(s.clone(), 1)
            .legal_actions()
            .contains(&Action::PlayBasic(klinklang))
    );
    // Dragapult ex (Stage 2) on their Bench.
    s.players[1].bench = vec![InPlay::new(print("TWM", "130"), 0)];
    let mut game = Game::from_state(s.clone(), 1);
    assert!(game.legal_actions().contains(&Action::PlayBasic(klinklang)));
    game.step(&Action::PlayBasic(klinklang)).unwrap();
    assert_eq!(
        logged(&game, EventKind::Ability),
        vec![(0, Some(klinklang), 0)]
    );
    assert!(in_main(&game));
    assert_eq!(game.state.players[0].bench[0].top_card(), klinklang);
    assert!(game.state.players[0].hand.is_empty());
    // A full Bench: not offered.
    s.players[0].bench = vec![InPlay::new(froakie(), 0); 5];
    assert!(
        !Game::from_state(s, 1)
            .legal_actions()
            .contains(&Action::PlayBasic(klinklang))
    );
}
