//! Trainers that attach, move or discard Energy: Crispin, Wondrous Patch, Energy Switch, Crushing Hammer.

use pkm_engine::actions::{Action, Side};
use pkm_engine::cards::{CardId, EnergyType};
use pkm_engine::game::Game;
use pkm_engine::state::{EventKind, InPlay, Slot};
use pkm_engine::testing::{blank_state, energy, in_main, in_play, logged, print};

use crate::common::{
    can_play, charmander, choose_slot, froakie, last_kind, mine, play_trainer, sorted,
    trainer_base, trainer_options, water,
};

fn crushing_hammer() -> CardId {
    print("POR", "71")
}

fn crispin() -> CardId {
    print("SCR", "133")
}

#[test]
fn crushing_hammer_heads_and_tails() {
    let fire = energy(EnergyType::Fire);
    let (mut heads, mut tails) = (false, false);
    for seed in 0..16 {
        let mut s = trainer_base(3);
        s.players[0].hand = vec![crushing_hammer()];
        s.players[1].active.as_mut().unwrap().energy = vec![water(), fire];
        s.players[1].bench = vec![InPlay::new(froakie(), 0), InPlay::new(froakie(), 0)];
        s.players[1].bench[1].energy = vec![water()];
        let mut game = Game::from_state(s, seed);
        game.step(&Action::PlayTrainer(crushing_hammer())).unwrap();
        let flip = game
            .state
            .events
            .iter()
            .find(|e| e.kind == EventKind::CoinFlip)
            .unwrap();
        if flip.value == 1 {
            heads = true;
            // Only Pokémon with Energy can be picked.
            assert_eq!(
                game.legal_actions(),
                vec![
                    choose_slot(Side::Theirs, Slot::Active),
                    choose_slot(Side::Theirs, Slot::Bench(1)),
                ]
            );
            game.step(&choose_slot(Side::Theirs, Slot::Active)).unwrap();
            assert_eq!(trainer_options(&game), (sorted(vec![water(), fire]), false));
            game.step(&Action::ChooseCard(fire)).unwrap();
            assert!(in_main(&game));
            let opp = &game.state.players[1];
            assert_eq!(opp.active.as_ref().unwrap().energy, vec![water()]);
            assert_eq!(opp.discard, vec![fire]);
            assert_eq!(last_kind(&game), EventKind::Discard);
        } else {
            tails = true;
            assert!(in_main(&game));
            let opp = &game.state.players[1];
            assert_eq!(opp.active.as_ref().unwrap().energy, vec![water(), fire]);
            assert!(opp.discard.is_empty());
        }
    }
    assert!(heads && tails, "16 seeds should give both coin sides");
}

#[test]
fn crispin_one_to_hand_one_attached() {
    let fire = energy(EnergyType::Fire);
    let mut s = trainer_base(3);
    s.players[0].hand = vec![crispin()];
    s.players[0].bench = vec![InPlay::new(froakie(), 0)];
    s.players[0].deck.push(fire);
    let before = s.cards_of(0).len();
    let mut game = Game::from_state(s, 1);
    game.step(&Action::PlayTrainer(crispin())).unwrap();
    assert_eq!(trainer_options(&game), (sorted(vec![water(), fire]), true));
    game.step(&Action::ChooseCard(water())).unwrap();
    // Water is taken: a second Water is not an option, only another type.
    assert_eq!(
        game.legal_actions(),
        vec![Action::ChooseCard(fire), Action::Done]
    );
    assert_eq!(game.state.cards_of(0).len(), before);
    game.step(&Action::ChooseCard(fire)).unwrap();
    // Both are held until placed.
    assert_eq!(game.state.cards_of(0).len(), before);
    assert_eq!(trainer_options(&game), (sorted(vec![water(), fire]), false));
    game.step(&Action::ChooseCard(fire)).unwrap();
    assert_eq!(game.state.cards_of(0).len(), before);
    assert_eq!(
        game.legal_actions(),
        vec![
            choose_slot(Side::Mine, Slot::Active),
            choose_slot(Side::Mine, Slot::Bench(0)),
        ]
    );
    game.step(&choose_slot(Side::Mine, Slot::Bench(0))).unwrap();

    assert!(in_main(&game));
    let p = &game.state.players[0];
    assert_eq!(p.hand, vec![fire]);
    assert_eq!(p.bench[0].energy, vec![water()]);
    assert_eq!(game.state.cards_of(0).len(), before);
    let reveals = game
        .state
        .events
        .iter()
        .filter(|e| e.kind == EventKind::Reveal && e.private_to.is_none())
        .count();
    assert_eq!(reveals, 2);
    assert_eq!(last_kind(&game), EventKind::Shuffle);
    assert_eq!(logged(&game, EventKind::ToHand), vec![(0, Some(fire), 0)]);
}

#[test]
fn crispin_with_one_found_goes_to_hand() {
    let mut s = trainer_base(3);
    s.players[0].hand = vec![crispin()];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::PlayTrainer(crispin())).unwrap();
    game.step(&Action::ChooseCard(water())).unwrap();
    // Only Water is left in the deck: the same type cannot be taken again.
    // The one held card goes to the hand; nothing is left to attach.
    assert_eq!(game.legal_actions(), vec![Action::Done]);
    game.step(&Action::Done).unwrap();
    game.step(&Action::ChooseCard(water())).unwrap();
    assert!(in_main(&game));
    assert_eq!(game.state.players[0].hand, vec![water()]);
}

fn patch() -> CardId {
    print("PFL", "94")
}

fn psychic() -> CardId {
    energy(EnergyType::Psychic)
}

/// Psychic, Basic.
fn slowpoke() -> CardId {
    print("SCR", "57")
}

/// Special Energy providing Psychic.
fn telepathic() -> CardId {
    print("POR", "88")
}

#[test]
fn wondrous_patch_attaches_psychic_energy_to_a_benched_psychic_pokemon() {
    let mut s = trainer_base(3);
    s.players[0].hand = vec![patch()];
    s.players[0].bench = vec![InPlay::new(charmander(), 0), InPlay::new(slowpoke(), 0)];
    s.players[0].discard = vec![psychic(), water()];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::PlayTrainer(patch())).unwrap();
    assert_eq!(
        game.legal_actions(),
        vec![choose_slot(Side::Mine, Slot::Bench(1))]
    );
    game.step(&choose_slot(Side::Mine, Slot::Bench(1))).unwrap();
    assert_eq!(trainer_options(&game), (vec![psychic()], false));
    game.step(&Action::ChooseCard(psychic())).unwrap();
    assert!(in_main(&game));
    assert_eq!(game.state.players[0].bench[1].energy, vec![psychic()]);
    assert_eq!(game.state.players[0].discard, vec![water(), patch()]);
}

#[test]
fn wondrous_patch_needs_energy_and_a_target() {
    // No Basic Psychic Energy in the discard pile (Telepathic is Special).
    let mut s = trainer_base(3);
    s.players[0].hand = vec![patch()];
    s.players[0].bench = vec![InPlay::new(slowpoke(), 0)];
    s.players[0].discard = vec![telepathic(), water()];
    assert!(!can_play(&Game::from_state(s, 1), patch()));

    // A Psychic Pokémon only in the Active Spot is no target.
    let mut s = trainer_base(3);
    s.players[0].hand = vec![patch()];
    s.players[0].active = Some(InPlay::new(slowpoke(), 0));
    s.players[0].bench = vec![InPlay::new(charmander(), 0)];
    s.players[0].discard = vec![psychic()];
    assert!(!can_play(&Game::from_state(s, 1), patch()));
}

fn energy_switch() -> CardId {
    print("MEG", "115")
}

#[test]
fn energy_switch_moves_a_basic_energy() {
    let fire = energy(EnergyType::Fire);
    let mut s = trainer_base(3);
    s.players[0].hand = vec![energy_switch()];
    s.players[0].active.as_mut().unwrap().energy = vec![fire];
    // No Bench: no other Pokémon to move to.
    assert!(!can_play(&Game::from_state(s.clone(), 1), energy_switch()));
    s.players[0].bench = vec![InPlay::new(froakie(), 0)];
    let mut game = Game::from_state(s.clone(), 1);
    game.step(&Action::PlayTrainer(energy_switch())).unwrap();
    // Only the Pokémon that has a Basic Energy can be the source.
    assert_eq!(
        game.legal_actions(),
        vec![choose_slot(Side::Mine, Slot::Active)]
    );
    game.step(&choose_slot(Side::Mine, Slot::Active)).unwrap();
    assert_eq!(game.legal_actions(), vec![Action::ChooseCard(fire)]);
    game.step(&Action::ChooseCard(fire)).unwrap();
    // The Energy waits in the effect; every card is still in one zone.
    assert_eq!(
        game.state.cards_of(0).len(),
        Game::from_state(s.clone(), 1).state.cards_of(0).len()
    );
    assert_eq!(
        game.legal_actions(),
        vec![choose_slot(Side::Mine, Slot::Bench(0))]
    );
    game.step(&choose_slot(Side::Mine, Slot::Bench(0))).unwrap();
    assert!(in_main(&game));
    let me = &game.state.players[0];
    assert!(me.active.as_ref().unwrap().energy.is_empty());
    assert_eq!(me.bench[0].energy, vec![fire]);
    assert_eq!(logged(&game, EventKind::Attach), vec![(0, Some(fire), 0)]);

    // Only Boomerang Energy (Special) attached: nothing to move.
    let mut special = s;
    special.players[0].active.as_mut().unwrap().energy = vec![print("TWM", "166")];
    assert!(!can_play(&Game::from_state(special, 1), energy_switch()));
}

fn pp_up() -> CardId {
    print("JTG", "153")
}

fn zorua() -> CardId {
    print("JTG", "97")
}

#[test]
fn ns_pp_up_attaches_to_a_benched_ns_pokemon() {
    let fire = energy(EnergyType::Fire);
    let mut s = trainer_base(3);
    s.players[0].hand = vec![pp_up()];
    s.players[0].discard = vec![fire, water()];
    s.players[0].bench = vec![InPlay::new(charmander(), 0), InPlay::new(zorua(), 0)];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::PlayTrainer(pp_up())).unwrap();
    assert_eq!(game.legal_actions(), vec![mine(Slot::Bench(1))]);
    game.step(&mine(Slot::Bench(1))).unwrap();
    assert_eq!(trainer_options(&game), (sorted(vec![fire, water()]), false));
    game.step(&Action::ChooseCard(fire)).unwrap();
    assert!(in_main(&game));
    assert_eq!(game.state.players[0].bench[1].energy, vec![fire]);
    assert_eq!(game.state.players[0].discard, vec![water(), pp_up()]);

    // No Benched N's Pokémon, or no Basic Energy in the discard pile: it can't be played.
    let mut s = trainer_base(3);
    s.players[0].hand = vec![pp_up()];
    s.players[0].discard = vec![fire];
    s.players[0].bench = vec![InPlay::new(charmander(), 0)];
    assert!(!can_play(&Game::from_state(s.clone(), 1), pp_up()));
    s.players[0].bench = vec![InPlay::new(zorua(), 0)];
    s.players[0].discard.clear();
    assert!(!can_play(&Game::from_state(s, 1), pp_up()));
}

fn janine() -> CardId {
    print("SFA", "59")
}

/// Basic Darkness, 60 HP.
fn ekans() -> CardId {
    print("TEF", "100")
}

fn dark() -> CardId {
    energy(EnergyType::Darkness)
}

#[test]
fn janine_secret_art_attaches_to_two_darkness() {
    let mut s = trainer_base(3);
    s.players[0].hand = vec![janine()];
    s.players[0].active = Some(InPlay::new(ekans(), 0));
    s.players[0].bench = vec![
        InPlay::new(ekans(), 0),
        InPlay::new(charmander(), 0),
        InPlay::new(ekans(), 0),
    ];
    s.players[0].deck = vec![water(), dark(), dark(), dark()];
    let mut game = Game::from_state(s.clone(), 1);
    game.step(&Action::PlayTrainer(janine())).unwrap();
    // Only Darkness Pokémon are offered.
    assert_eq!(
        game.legal_actions(),
        vec![
            choose_slot(Side::Mine, Slot::Active),
            choose_slot(Side::Mine, Slot::Bench(0)),
            choose_slot(Side::Mine, Slot::Bench(2)),
        ]
    );
    game.step(&mine(Slot::Active)).unwrap();
    // The deck is hidden: the Energy or `Done`.
    assert_eq!(trainer_options(&game), (vec![dark()], true));
    game.step(&Action::ChooseCard(dark())).unwrap();
    // A different Pokémon next; the Active is not offered again.
    assert_eq!(
        game.legal_actions(),
        vec![
            choose_slot(Side::Mine, Slot::Bench(0)),
            choose_slot(Side::Mine, Slot::Bench(2)),
            Action::Done,
        ]
    );
    game.step(&mine(Slot::Bench(2))).unwrap();
    game.step(&Action::ChooseCard(dark())).unwrap();
    assert!(in_main(&game));
    let me = &game.state.players[0];
    assert_eq!(me.active.as_ref().unwrap().energy, vec![dark()]);
    assert!(me.active.as_ref().unwrap().poisoned);
    assert_eq!(me.bench[2].energy, vec![dark()]);
    assert!(me.bench[0].energy.is_empty());
    assert_eq!(me.deck.len(), 2);

    // Only the Bench got Energy (an earlier pick, then `Done`): nothing is Poisoned.
    let mut game = Game::from_state(s.clone(), 1);
    game.step(&Action::PlayTrainer(janine())).unwrap();
    game.step(&mine(Slot::Bench(0))).unwrap();
    game.step(&Action::ChooseCard(dark())).unwrap();
    game.step(&Action::Done).unwrap();
    assert!(in_main(&game));
    let me = &game.state.players[0];
    assert!(!me.active.as_ref().unwrap().poisoned);
    assert_eq!(me.bench[0].energy, vec![dark()]);

    // No Darkness Pokémon: the card can't be played.
    s.players[0].active = Some(InPlay::new(charmander(), 0));
    s.players[0].bench = vec![InPlay::new(charmander(), 0)];
    let game = Game::from_state(s, 1);
    assert!(!can_play(&game, janine()));
}

fn ns_plan() -> CardId {
    print("BLK", "83")
}

#[test]
fn ns_plan_moves_up_to_two_energy_to_the_active() {
    let fire = energy(EnergyType::Fire);
    let mut s = trainer_base(3);
    s.players[0].hand = vec![ns_plan()];
    let mut a = InPlay::new(froakie(), 0);
    a.energy = vec![water(), water()];
    let mut b = InPlay::new(charmander(), 0);
    b.energy = vec![fire];
    s.players[0].bench = vec![a, b];
    let mut game = Game::from_state(s.clone(), 1);
    play_trainer(&mut game, ns_plan());
    // A Benched Pokémon with Energy, then its card: a Trainer's "up to" moves at least one
    // (rulebook update of February 2026), so `Done` comes only after the first.
    assert_eq!(
        game.legal_actions(),
        vec![mine(Slot::Bench(0)), mine(Slot::Bench(1))]
    );
    game.step(&mine(Slot::Bench(0))).unwrap();
    assert_eq!(trainer_options(&game), (vec![water()], false));
    game.step(&Action::ChooseCard(water())).unwrap();
    assert_eq!(
        game.legal_actions(),
        vec![mine(Slot::Bench(0)), mine(Slot::Bench(1)), Action::Done]
    );
    game.step(&mine(Slot::Bench(1))).unwrap();
    game.step(&Action::ChooseCard(fire)).unwrap();
    // Two moved: the effect is over.
    assert!(in_main(&game));
    let me = &game.state.players[0];
    assert_eq!(me.active.as_ref().unwrap().energy, vec![water(), fire]);
    assert_eq!(me.bench[0].energy, vec![water()]);
    assert!(me.bench[1].energy.is_empty());

    // Done after the first: only one moved.
    let mut game = Game::from_state(s.clone(), 1);
    play_trainer(&mut game, ns_plan());
    game.step(&mine(Slot::Bench(1))).unwrap();
    game.step(&Action::ChooseCard(fire)).unwrap();
    game.step(&Action::Done).unwrap();
    assert!(in_main(&game));
    let active = game.state.players[0].active.as_ref().unwrap();
    assert_eq!(active.energy, vec![fire]);

    // No Energy on the Bench: not playable.
    s.players[0].bench = vec![InPlay::new(froakie(), 0)];
    assert!(!can_play(&Game::from_state(s, 1), ns_plan()));
}

#[test]
fn ns_plan_moves_no_team_rockets_energy_to_another_pokemon() {
    // Team Rocket's Energy goes only onto a Team Rocket's Pokémon: N's Plan does not offer it for a
    // Charmander in the Active Spot, nor a Benched Pokémon that has only that Energy.
    let rocket = print("DRI", "182");
    let dark = energy(EnergyType::Darkness);
    let honchkrow = print("ASC", "127");
    let mut s = trainer_base(3);
    s.players[0].hand = vec![ns_plan()];
    s.players[0].active = Some(InPlay::new(charmander(), 0));
    s.players[0].bench = vec![
        in_play(honchkrow, &[rocket]),
        in_play(honchkrow, &[rocket, dark]),
    ];
    let mut game = Game::from_state(s.clone(), 1);
    play_trainer(&mut game, ns_plan());
    assert_eq!(game.legal_actions(), vec![mine(Slot::Bench(1))]);
    game.step(&mine(Slot::Bench(1))).unwrap();
    assert_eq!(trainer_options(&game), (vec![dark], false));
    game.step(&Action::ChooseCard(dark)).unwrap();
    // Nothing else can move: the effect is over.
    assert!(in_main(&game));
    let me = &game.state.players[0];
    assert_eq!(me.active.as_ref().unwrap().energy, vec![dark]);
    assert_eq!(me.bench[1].energy, vec![rocket]);

    // Only Team Rocket's Energy on the Bench: nothing can move, so N's Plan can't be played.
    s.players[0].bench = vec![in_play(honchkrow, &[rocket])];
    assert!(!can_play(&Game::from_state(s.clone(), 1), ns_plan()));
    // A Team Rocket's Pokémon in the Active Spot can take it.
    s.players[0].active = Some(InPlay::new(honchkrow, 0));
    assert!(can_play(&Game::from_state(s, 1), ns_plan()));
}

fn philippe() -> CardId {
    print("CRI", "79")
}

/// Beldum: Basic Metal, 70 HP.
fn beldum() -> CardId {
    print("TEF", "113")
}

#[test]
fn philippe_attaches_two_metal_from_discard() {
    let metal = energy(EnergyType::Metal);
    let fire = energy(EnergyType::Fire);
    let make = |bench: Vec<InPlay>, discard: Vec<CardId>| {
        let mut s = trainer_base(3);
        s.players[0].hand = vec![philippe()];
        s.players[0].bench = bench;
        s.players[0].discard = discard;
        Game::from_state(s, 1)
    };
    let pile = vec![metal, metal, metal, fire];
    let bench = vec![InPlay::new(froakie(), 0), InPlay::new(beldum(), 0)];
    let mut game = make(bench, pile.clone());
    play_trainer(&mut game, philippe());
    // Only the Metal Pokémon is a target.
    assert_eq!(game.legal_actions(), vec![mine(Slot::Bench(1))]);
    game.step(&mine(Slot::Bench(1))).unwrap();
    // Only Basic Metal Energy; a Trainer's "up to 2" attaches at least one.
    assert_eq!(trainer_options(&game), (vec![metal], false));
    game.step(&Action::ChooseCard(metal)).unwrap();
    game.step(&Action::ChooseCard(metal)).unwrap();
    // Two attached: the effect is over.
    assert!(in_main(&game));
    let p = &game.state.players[0];
    assert_eq!(p.bench[1].energy, vec![metal, metal]);
    assert_eq!(
        sorted(p.discard.clone()),
        sorted(vec![metal, fire, philippe()])
    );
    assert_eq!(
        logged(&game, EventKind::Attach),
        vec![(0, Some(metal), 0); 2]
    );

    // No Metal Pokémon, or no Basic Metal Energy in the discard pile: not playable.
    let game = make(vec![InPlay::new(froakie(), 0)], pile);
    assert!(!can_play(&game, philippe()));
    let game = make(vec![InPlay::new(beldum(), 0)], vec![fire]);
    assert!(!can_play(&game, philippe()));
}

fn energy_coin() -> CardId {
    print("BLK", "81")
}

#[test]
fn energy_coin_needs_two_heads() {
    let fire = energy(EnergyType::Fire);
    let make = || {
        let mut s = trainer_base(3);
        s.players[0].hand = vec![energy_coin()];
        s.players[0].deck = vec![water(), fire, charmander()];
        Game::from_state(s, 1)
    };
    let flips = |game: &Game| -> Vec<i16> {
        logged(game, EventKind::CoinFlip)
            .iter()
            .map(|f| f.2)
            .collect()
    };

    // Heads, heads: any Basic Energy of the deck goes on any Pokémon, then the deck is shuffled.
    let mut game = make();
    game.force_coins(&[true, true]);
    play_trainer(&mut game, energy_coin());
    assert_eq!(flips(&game), vec![1, 1]);
    assert_eq!(trainer_options(&game), (sorted(vec![water(), fire]), true));
    game.step(&Action::ChooseCard(fire)).unwrap();
    game.step(&mine(Slot::Active)).unwrap();
    assert!(in_main(&game));
    let p = &game.state.players[0];
    assert_eq!(p.active.as_ref().unwrap().energy, vec![fire]);
    assert_eq!(sorted(p.deck.clone()), sorted(vec![water(), charmander()]));
    assert_eq!(logged(&game, EventKind::Attach), vec![(0, Some(fire), 0)]);
    assert_eq!(logged(&game, EventKind::Shuffle), vec![(0, None, 0)]);

    // Any tails: both coins are flipped, then nothing happens (no search, no shuffle).
    for coins in [[true, false], [false, true], [false, false]] {
        let mut game = make();
        game.force_coins(&coins);
        play_trainer(&mut game, energy_coin());
        assert_eq!(flips(&game), coins.map(|h| h as i16).to_vec());
        assert!(in_main(&game));
        let p = &game.state.players[0];
        assert!(p.active.as_ref().unwrap().energy.is_empty());
        assert_eq!(p.deck, vec![water(), fire, charmander()]);
        assert!(logged(&game, EventKind::Shuffle).is_empty());
    }
}

#[test]
fn misty_vitality_attaches_water_energy_and_ends_the_turn() {
    let misty = print("PBL", "80");
    let fire = energy(EnergyType::Fire);
    let mut s = trainer_base(3);
    s.players[0].hand = vec![misty];
    s.players[0].bench = vec![InPlay::new(froakie(), 0)];
    s.players[0].deck = vec![water(), water(), fire, water(), water(), water()];
    let mut game = Game::from_state(s.clone(), 1);
    play_trainer(&mut game, misty);
    assert_eq!(trainer_options(&game), (vec![water()], true));
    for _ in 0..4 {
        game.step(&Action::ChooseCard(water())).unwrap();
    }
    // All of them go on 1 Pokémon of my choice.
    assert_eq!(game.legal_actions().len(), 2);
    game.step(&mine(Slot::Bench(0))).unwrap();
    assert_eq!(game.state.players[0].bench[0].energy, vec![water(); 4]);
    assert_eq!(logged(&game, EventKind::Shuffle).len(), 1);
    // The turn ended.
    assert_eq!(game.state.turn, 4);

    // No Water Energy in the deck: still the turn ends.
    s.players[0].deck = vec![fire];
    let mut game = Game::from_state(s, 1);
    play_trainer(&mut game, misty);
    game.step(&Action::Done).unwrap();
    assert!(game.state.players[0].bench[0].energy.is_empty());
    assert_eq!(game.state.turn, 4);
}

fn reboot_pod() -> CardId {
    print("TEF", "158")
}
fn chill_teaser_toy() -> CardId {
    print("SSP", "166")
}

#[test]
fn reboot_pod_attaches_an_energy_to_each_future_pokemon() {
    let (miraidon, thorns) = (print("TEF", "121"), print("TEF", "62"));
    let fire = energy(EnergyType::Fire);
    let mut s = trainer_base(3);
    s.players[0].active = Some(InPlay::new(miraidon, 0));
    s.players[0].bench = vec![InPlay::new(charmander(), 0), InPlay::new(thorns, 0)];
    s.players[0].hand = vec![reboot_pod()];
    s.players[0].discard = vec![fire, water(), reboot_pod_target_trainer()];
    let mut game = Game::from_state(s.clone(), 1);
    play_trainer(&mut game, reboot_pod());
    // Each Future Pokémon (the Charmander is not one); no Done: it is "each".
    assert_eq!(
        game.legal_actions(),
        vec![mine(Slot::Active), mine(Slot::Bench(1))]
    );
    game.step(&mine(Slot::Bench(1))).unwrap();
    // Basic Energy only (the Trainer card in the discard pile is not an option).
    assert_eq!(trainer_options(&game), (sorted(vec![fire, water()]), false));
    game.step(&Action::ChooseCard(fire)).unwrap();
    assert_eq!(game.legal_actions(), vec![mine(Slot::Active)]);
    game.step(&mine(Slot::Active)).unwrap();
    game.step(&Action::ChooseCard(water())).unwrap();
    assert!(in_main(&game));
    let me = &game.state.players[0];
    assert_eq!(me.active.as_ref().unwrap().energy, vec![water()]);
    assert_eq!(me.bench[1].energy, vec![fire]);
    assert!(me.bench[0].energy.is_empty());
    assert_eq!(logged(&game, EventKind::Attach).len(), 2);

    // Fewer Energy than Future Pokémon: it attaches what there is and ends.
    s.players[0].discard = vec![fire];
    let mut game = Game::from_state(s.clone(), 1);
    play_trainer(&mut game, reboot_pod());
    game.step(&mine(Slot::Active)).unwrap();
    game.step(&Action::ChooseCard(fire)).unwrap();
    assert!(in_main(&game));

    // No Basic Energy in the discard pile, or no Future Pokémon: it can't be played.
    s.players[0].discard = vec![reboot_pod_target_trainer()];
    assert!(!can_play(&Game::from_state(s.clone(), 1), reboot_pod()));
    s.players[0].discard = vec![fire];
    s.players[0].active = Some(InPlay::new(charmander(), 0));
    s.players[0].bench = vec![InPlay::new(froakie(), 0)];
    assert!(!can_play(&Game::from_state(s, 1), reboot_pod()));
}

/// Any Trainer card, to check that only Basic Energy is offered.
fn reboot_pod_target_trainer() -> CardId {
    print("MEG", "131")
}

#[test]
fn chill_teaser_toy_returns_their_energy_in_my_first_turn_going_second() {
    let fire = energy(EnergyType::Fire);
    // Turn 2, player 0 went second: this is their first turn.
    let mut s = blank_state(2, 0);
    s.players[0].active = Some(InPlay::new(charmander(), 0));
    s.players[0].hand = vec![chill_teaser_toy()];
    s.players[1].active = Some(in_play(charmander(), &[fire, water()]));
    s.players[1].bench = vec![in_play(froakie(), &[water()])];
    for pl in &mut s.players {
        pl.deck = vec![water(); 10];
    }
    let mut game = Game::from_state(s.clone(), 1);
    play_trainer(&mut game, chill_teaser_toy());
    // One of their Pokémon with Energy, then one of its Energy.
    assert_eq!(
        game.legal_actions(),
        vec![theirs_slot(Slot::Active), theirs_slot(Slot::Bench(0))]
    );
    game.step(&theirs_slot(Slot::Active)).unwrap();
    assert_eq!(trainer_options(&game), (sorted(vec![fire, water()]), false));
    game.step(&Action::ChooseCard(fire)).unwrap();
    assert!(in_main(&game));
    assert_eq!(game.state.players[1].hand, vec![fire]);
    assert_eq!(
        game.state.players[1].active.as_ref().unwrap().energy,
        vec![water()]
    );

    // Not when I went first, not on a later turn, and not without any of their Energy.
    let mut first = s.clone();
    first.turn = 1;
    first.first_player = 0;
    assert!(!can_play(&Game::from_state(first, 1), chill_teaser_toy()));
    let mut later = s.clone();
    later.turn = 4;
    later.first_player = 1;
    assert!(!can_play(&Game::from_state(later, 1), chill_teaser_toy()));
    let mut bare = s;
    bare.players[1].active = Some(InPlay::new(charmander(), 0));
    bare.players[1].bench.clear();
    assert!(!can_play(&Game::from_state(bare, 1), chill_teaser_toy()));
}

fn theirs_slot(slot: Slot) -> Action {
    Action::ChooseSlot {
        side: Side::Theirs,
        slot,
    }
}
