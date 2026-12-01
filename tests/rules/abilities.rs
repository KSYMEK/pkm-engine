//! Abilities: once per turn, reactions to events and passive effects.

use pkm_engine::actions::{Action, Side};
use pkm_engine::cards::{CardId, EnergyType};
use pkm_engine::game::Game;
use pkm_engine::state::{EventKind, GameResult, InPlay, Slot};
use pkm_engine::testing::{
    blank_state, coin_seed, energy, in_main, in_play, logged, options, print,
};

use crate::common::{
    ability_base, can_use, charmander, choose_slot, fezandipiti, froakie, kangaskhan, latias,
    mine_slot, sorted, use_ability, water,
};

fn drakloak() -> CardId {
    print("TWM", "129")
}

fn munkidori() -> CardId {
    print("TWM", "95")
}

fn meowth() -> CardId {
    print("POR", "62")
}

fn lillie() -> CardId {
    print("MEG", "119")
}

fn dark() -> CardId {
    energy(EnergyType::Darkness)
}

#[test]
fn adrena_brain_moves_counters_and_can_ko() {
    let mut s = ability_base();
    let mut munki = InPlay::new(munkidori(), 0);
    munki.energy.push(dark());
    s.players[0].bench.push(munki);
    s.players[0].active.as_mut().unwrap().damage = 40;
    s.players[0].prizes = vec![water(); 3];
    s.players[1].active.as_mut().unwrap().damage = 60; // 20 HP left
    s.players[1].bench.push(InPlay::new(froakie(), 0));
    let mut game = Game::from_state(s, 1);

    game.step(&use_ability(Slot::Bench(0))).unwrap();
    // Only a damaged Pokémon can be the source.
    assert_eq!(
        game.legal_actions(),
        vec![choose_slot(Side::Mine, Slot::Active)]
    );
    game.step(&choose_slot(Side::Mine, Slot::Active)).unwrap();
    assert_eq!(
        game.legal_actions(),
        vec![
            choose_slot(Side::Theirs, Slot::Active),
            choose_slot(Side::Theirs, Slot::Bench(0)),
        ]
    );
    game.step(&choose_slot(Side::Theirs, Slot::Active)).unwrap();
    // 40 damage = 4 counters, at most 3 may move.
    assert_eq!(
        game.legal_actions(),
        vec![
            Action::ChooseNumber(1),
            Action::ChooseNumber(2),
            Action::ChooseNumber(3),
        ]
    );
    game.step(&Action::ChooseNumber(3)).unwrap();
    // Moved off my Active, onto theirs.
    let moved = vec![(0, Some(charmander()), -30), (1, Some(charmander()), 30)];
    assert_eq!(logged(&game, EventKind::Counters), moved);

    // The opponent's Active (20 HP left, 3 counters) is Knocked Out: prize, promotion, turn goes on.
    let me = &game.state.players[0];
    assert_eq!(me.active.as_ref().unwrap().damage, 10);
    assert_eq!(me.prizes.len(), 2);
    assert_eq!(me.hand.len(), 1);
    assert!(game.state.players[1].active.is_none());
    assert_eq!(game.state.pending.len(), 1);
    assert_eq!(game.state.pending[0].player, 1);
    game.step(&choose_slot(Side::Mine, Slot::Bench(0))).unwrap();
    assert!(in_main(&game));
    assert_eq!(game.state.current, 0);
    assert!(game.legal_actions().contains(&Action::EndTurn));
    assert!(!can_use(&game, Slot::Bench(0)));
}

#[test]
fn adrena_brain_needs_darkness_energy() {
    let mut s = ability_base();
    s.players[0].active.as_mut().unwrap().damage = 30;
    let mut munki = InPlay::new(munkidori(), 0);
    munki.energy.push(water());
    s.players[0].bench.push(munki);
    assert!(!can_use(&Game::from_state(s.clone(), 1), Slot::Bench(0)));

    // Darkness attached but nothing damaged: still not usable.
    s.players[0].bench[0].energy = vec![dark()];
    s.players[0].active.as_mut().unwrap().damage = 0;
    assert!(!can_use(&Game::from_state(s.clone(), 1), Slot::Bench(0)));

    s.players[0].active.as_mut().unwrap().damage = 30;
    assert!(can_use(&Game::from_state(s, 1), Slot::Bench(0)));
}

#[test]
fn flip_the_script_after_ko_only_once() {
    let mut s = ability_base();
    s.players[0].bench.push(InPlay::new(fezandipiti(), 0));
    s.players[0].bench.push(InPlay::new(fezandipiti(), 0));
    let mut game = Game::from_state(s, 1);
    assert!(!can_use(&game, Slot::Bench(0)));

    game.state.ko_last_turn[0] = true;
    assert!(can_use(&game, Slot::Bench(0)));
    game.step(&use_ability(Slot::Bench(0))).unwrap();
    assert!(in_main(&game));
    assert_eq!(game.state.players[0].hand.len(), 3);
    // Neither that Pokémon nor its twin may use the ability again this turn.
    assert!(!can_use(&game, Slot::Bench(0)));
    assert!(!can_use(&game, Slot::Bench(1)));
}

#[test]
fn meowth_trigger_is_optional() {
    let mut s = ability_base();
    s.players[0].hand = vec![meowth()];
    s.players[0].deck = vec![water(), lillie(), water()];
    let mut declined = Game::from_state(s, 1);
    let mut taken = declined.clone();

    declined.step(&Action::PlayBasic(meowth())).unwrap();
    assert_eq!(declined.legal_actions(), vec![Action::Yes, Action::Done]);
    declined.step(&Action::Done).unwrap();
    assert!(in_main(&declined));
    assert_eq!(declined.state.players[0].bench.len(), 1);
    assert!(declined.state.players[0].hand.is_empty());

    taken.step(&Action::PlayBasic(meowth())).unwrap();
    taken.step(&Action::Yes).unwrap();
    assert_eq!(
        taken.legal_actions(),
        vec![Action::ChooseCard(lillie()), Action::Done]
    );
    taken.step(&Action::ChooseCard(lillie())).unwrap();
    assert!(in_main(&taken));
    assert_eq!(taken.state.players[0].hand, vec![lillie()]);
    assert_eq!(taken.state.players[0].deck.len(), 2);
    // "reveal it": public.
    assert!(
        taken
            .state
            .events
            .iter()
            .any(|e| e.kind == EventKind::Reveal && e.private_to.is_none())
    );
}

#[test]
fn last_ditch_limit_per_turn() {
    let mut s = ability_base();
    s.players[0].hand = vec![meowth(), meowth()];
    s.players[0].deck = vec![lillie(), lillie()];
    let mut game = Game::from_state(s, 1);

    game.step(&Action::PlayBasic(meowth())).unwrap();
    game.step(&Action::Yes).unwrap();
    game.step(&Action::ChooseCard(lillie())).unwrap();
    // The second Meowth is benched without an offer.
    game.step(&Action::PlayBasic(meowth())).unwrap();
    assert!(in_main(&game));
    assert_eq!(game.state.players[0].bench.len(), 2);
    assert_eq!(game.state.players[0].hand, vec![lillie()]);
}

#[test]
fn evolving_resets_once_per_turn_marks() {
    let dreepy = print("TWM", "128");
    let mut s = ability_base();
    let mut mon = InPlay::new(dreepy, 0);
    mon.ability_used_turn[0] = 3; // as if the old card had used its Ability this turn
    s.players[0].bench.push(mon);
    s.players[0].hand = vec![drakloak()];
    let mut game = Game::from_state(s, 1);
    assert!(!can_use(&game, Slot::Bench(0)));
    game.step(&Action::Evolve {
        card: drakloak(),
        target: Slot::Bench(0),
    })
    .unwrap();
    assert!(can_use(&game, Slot::Bench(0)));
}

/// Basic Psychic, retreat 2; Tackle (P C) does 30.
fn slowpoke() -> CardId {
    print("SCR", "57")
}

/// Stage 1, retreat 3.
fn slowking() -> CardId {
    print("SCR", "58")
}

fn clefairy() -> CardId {
    print("JTG", "56")
}

/// Dragon, no printed Weakness; Trifrost costs W W M M C.
fn kyurem() -> CardId {
    print("SFA", "47")
}

fn colress() -> CardId {
    print("SFA", "57")
}

#[test]
fn skyliner_frees_the_retreat_of_basics() {
    let mut s = ability_base();
    s.players[0].active = Some(InPlay::new(slowpoke(), 0));
    s.players[0].bench.push(InPlay::new(latias(), 0));
    let mut game = Game::from_state(s.clone(), 1);
    game.step(&Action::Retreat { to: 0 }).unwrap();
    assert!(in_main(&game)); // no RetreatPayment
    assert_eq!(
        game.state.players[0].active.as_ref().unwrap().top_card(),
        latias()
    );

    // A Stage 1 still pays: no energy, no Retreat.
    s.players[0].active = Some(InPlay::new(slowking(), 0));
    let game = Game::from_state(s.clone(), 1);
    assert!(!game.legal_actions().contains(&Action::Retreat { to: 0 }));

    // Latias on the opponent's side does nothing for us.
    s.players[0].active = Some(InPlay::new(slowpoke(), 0));
    s.players[0].bench = vec![InPlay::new(charmander(), 0)];
    s.players[1].bench.push(InPlay::new(latias(), 0));
    let game = Game::from_state(s.clone(), 1);
    assert!(!game.legal_actions().contains(&Action::Retreat { to: 0 }));

    // Latias leaves play: the free retreat is gone (nothing cached).
    s.players[0].bench = vec![InPlay::new(latias(), 0), InPlay::new(charmander(), 0)];
    let mut game = Game::from_state(s.clone(), 1);
    assert!(game.legal_actions().contains(&Action::Retreat { to: 1 }));
    s.players[0].bench.remove(0);
    game = Game::from_state(s, 1);
    assert!(!game.legal_actions().contains(&Action::Retreat { to: 0 }));
}

/// Damage of my Slowpoke's Tackle on their Kyurem, with `mine`/`theirs` extra Bench Pokémon.
fn tackle_on_kyurem(mine: Vec<InPlay>, theirs: Vec<InPlay>) -> u16 {
    let mut s = ability_base();
    let mut attacker = InPlay::new(slowpoke(), 0);
    attacker.energy = vec![energy(EnergyType::Psychic), water()];
    s.players[0].active = Some(attacker);
    s.players[0].bench = mine;
    s.players[1].active = Some(InPlay::new(kyurem(), 0));
    s.players[1].bench = theirs;
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(1)).unwrap();
    game.state.players[1].active.as_ref().unwrap().damage
}

#[test]
fn fairy_zone_makes_the_opponents_dragons_weak_to_psychic() {
    let cf = || InPlay::new(clefairy(), 0);
    assert_eq!(tackle_on_kyurem(vec![cf()], vec![]), 60);
    assert_eq!(tackle_on_kyurem(vec![], vec![]), 30);
    assert_eq!(tackle_on_kyurem(vec![], vec![cf()]), 30);
}

#[test]
fn plasma_bane_needs_colress_in_the_opponents_discard() {
    let mut s = ability_base();
    s.players[0].active = Some(in_play(kyurem(), &[water()]));
    let game = Game::from_state(s.clone(), 1);
    assert!(!game.legal_actions().contains(&Action::Attack(0)));

    let mut theirs = s.clone();
    theirs.players[1].discard = vec![colress()];
    let game = Game::from_state(theirs, 1);
    assert!(game.legal_actions().contains(&Action::Attack(0)));

    s.players[0].discard = vec![colress()];
    let game = Game::from_state(s, 1);
    assert!(!game.legal_actions().contains(&Action::Attack(0)));
}

#[test]
fn run_errand_draws_two_once_per_turn_from_the_active_spot() {
    let mut s = ability_base();
    s.players[0].active = Some(InPlay::new(kangaskhan(), 0));
    s.players[0].bench.push(InPlay::new(kangaskhan(), 0));
    assert!(!can_use(&Game::from_state(s.clone(), 1), Slot::Bench(0)));
    let mut game = Game::from_state(s, 1);
    game.step(&use_ability(Slot::Active)).unwrap();
    assert_eq!(game.state.players[0].hand.len(), 2);
    assert_eq!(logged(&game, EventKind::Draw), vec![(0, None, 2)]);
    assert!(!can_use(&game, Slot::Active) && !can_use(&game, Slot::Bench(0)));
}

#[test]
fn skyliner_retreat_discards_no_energy() {
    let mut s = ability_base();
    s.players[0].active = Some(in_play(slowpoke(), &[water(), water()]));
    s.players[0].bench.push(InPlay::new(latias(), 0));
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Retreat { to: 0 }).unwrap();
    assert!(in_main(&game));
    assert!(game.state.players[0].discard.is_empty());
    assert_eq!(
        game.state.players[0].bench[0].energy,
        vec![water(), water()]
    );
}

// Abilities that look at the deck, play from the hand or attach from the hand.

fn ogerpon() -> CardId {
    print("TWM", "25")
}

fn pecharunt() -> CardId {
    print("SFA", "39")
}

fn zorua() -> CardId {
    print("JTG", "97")
}

fn chien_pao() -> CardId {
    print("SSP", "56")
}

fn area_zero() -> CardId {
    print("SCR", "131")
}

#[test]
fn subjugating_chains_switches_in_a_darkness_pokemon_and_poisons_it() {
    let mut s = ability_base();
    s.players[0].bench = vec![
        InPlay::new(pecharunt(), 0),
        InPlay::new(zorua(), 0),
        InPlay::new(fezandipiti(), 0),
        InPlay::new(pecharunt(), 0),
    ];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::UseAbility {
        slot: Slot::Bench(0),
        index: 0,
    })
    .unwrap();
    // Pecharunt ex itself (both copies) is excluded.
    assert_eq!(
        game.legal_actions(),
        vec![mine_slot(Slot::Bench(1)), mine_slot(Slot::Bench(2))]
    );
    game.step(&mine_slot(Slot::Bench(1))).unwrap();
    assert!(in_main(&game));
    let me = &game.state.players[0];
    let active = me.active.as_ref().unwrap();
    assert_eq!(active.top_card(), zorua());
    assert!(active.poisoned);
    assert_eq!(me.bench[1].top_card(), charmander());
    assert!(!me.bench[1].poisoned);
    assert_eq!(
        logged(&game, EventKind::Switch),
        vec![(0, Some(zorua()), 0)]
    );
    // Only one Subjugating Chains each turn, from any Pecharunt ex.
    assert!(!can_use(&game, Slot::Bench(0)) && !can_use(&game, Slot::Bench(3)));
}

#[test]
fn snow_sink_may_discard_the_stadium() {
    let mut s = ability_base();
    s.stadium = Some((area_zero(), 1));
    s.players[0].hand = vec![chien_pao()];
    let mut yes = Game::from_state(s.clone(), 1);
    let mut no = yes.clone();
    yes.step(&Action::PlayBasic(chien_pao())).unwrap();
    assert_eq!(yes.legal_actions(), vec![Action::Yes, Action::Done]);
    yes.step(&Action::Yes).unwrap();
    assert!(in_main(&yes));
    assert_eq!(yes.state.stadium, None);
    assert_eq!(
        logged(&yes, EventKind::Discard),
        vec![(1, Some(area_zero()), 0)]
    );
    assert_eq!(yes.state.players[1].discard, vec![area_zero()]);

    no.step(&Action::PlayBasic(chien_pao())).unwrap();
    no.step(&Action::Done).unwrap();
    assert_eq!(no.state.stadium, Some((area_zero(), 1)));

    // No Stadium in play: no offer.
    s.stadium = None;
    let mut game = Game::from_state(s, 1);
    game.step(&Action::PlayBasic(chien_pao())).unwrap();
    assert!(in_main(&game));
}

#[test]
fn snow_sink_dropping_area_zero_makes_its_owner_discard_first() {
    let mut s = ability_base();
    s.stadium = Some((area_zero(), 1));
    s.players[1].active = Some(InPlay::new(ogerpon(), 0)); // Tera
    s.players[1].bench = vec![InPlay::new(charmander(), 0); 7];
    s.players[0].hand = vec![chien_pao()];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::PlayBasic(chien_pao())).unwrap();
    game.step(&Action::Yes).unwrap();
    assert_eq!(game.state.decision_player(), 1);
    game.step(&mine_slot(Slot::Bench(0))).unwrap();
    game.step(&mine_slot(Slot::Bench(0))).unwrap();
    assert!(in_main(&game));
    assert_eq!(game.state.players[1].bench.len(), 5);
}

#[test]
fn sky_hunt_discards_a_random_card_on_heads() {
    let talonflame = print("POR", "14");
    let mut s = ability_base();
    s.players[0].active = Some(InPlay::new(talonflame, 0));
    s.players[1].hand = vec![water(), dark()];
    let action = use_ability(Slot::Active);
    let heads = coin_seed(&s, &action, true);
    let mut game = Game::from_state(s.clone(), heads);
    game.step(&action).unwrap();
    assert!(in_main(&game));
    assert_eq!(game.state.players[1].hand.len(), 1);
    assert_eq!(game.state.players[1].discard.len(), 1);
    let tails = coin_seed(&s, &action, false);
    let mut game = Game::from_state(s, tails);
    game.step(&action).unwrap();
    assert_eq!(game.state.players[1].hand.len(), 2);
    assert!(!can_use(&game, Slot::Active));
}

// ---- Metal Maker, Energized Steps, Metallic Signal, Midnight Fluttering, Run Away Draw ----

fn flutter_mane() -> CardId {
    print("TEF", "78")
}

#[test]
fn midnight_fluttering_turns_off_the_opposing_active() {
    let mut s = ability_base();
    s.players[0].active = Some(InPlay::new(kangaskhan(), 0));
    s.players[0].bench.push(InPlay::new(drakloak(), 0));
    s.players[1].active = Some(InPlay::new(flutter_mane(), 0));
    let game = Game::from_state(s.clone(), 1);
    assert!(!can_use(&game, Slot::Active), "Run Errand is off");
    assert!(
        can_use(&game, Slot::Bench(0)),
        "a Benched Pokémon keeps its Ability"
    );

    // On their Bench it does nothing.
    let mut bench = s.clone();
    bench.players[1].active = Some(InPlay::new(charmander(), 0));
    bench.players[1].bench.push(InPlay::new(flutter_mane(), 0));
    assert!(can_use(&Game::from_state(bench, 1), Slot::Active));

    // Both Actives are Flutter Mane: neither is turned off (the exception does not ask further).
    let mut both = s.clone();
    both.players[0].active = Some(InPlay::new(flutter_mane(), 0));
    let game = Game::from_state(both, 1);
    assert!(can_use(&game, Slot::Bench(0)));
    assert!(!game.legal_actions().is_empty());

    // Their turn: my Active Flutter Mane turns off their Active Kangaskhan.
    let mut theirs = blank_state(4, 1);
    theirs.players[0].active = Some(InPlay::new(flutter_mane(), 0));
    theirs.players[1].active = Some(InPlay::new(kangaskhan(), 0));
    for pl in &mut theirs.players {
        pl.deck = vec![water(); 10];
    }
    assert!(!can_use(&Game::from_state(theirs, 1), Slot::Active));
}

#[test]
fn incarnate_solidarity_ignores_colorless() {
    let thundurus = print("DLR", "35"); // Thunderous Edge [Lightning, Colorless, Colorless]
    let tornadus = print("DLR", "85");
    let landorus = print("DLR", "54");
    let enamorus = print("DLR", "48"); // Rising Heart [Psychic, Psychic, Colorless, Colorless]
    let with = |active: CardId, kind: EnergyType, n: usize, bench: &[CardId]| {
        let mut s = ability_base();
        s.players[0].active = Some(in_play(active, &vec![energy(kind); n]));
        s.players[0].bench = bench.iter().map(|&c| InPlay::new(c, 0)).collect();
        Game::from_state(s, 1)
            .legal_actions()
            .contains(&Action::Attack(0))
    };
    use EnergyType::{Lightning, Psychic};
    // All four names in play: only the colored Energy is needed.
    assert!(with(
        thundurus,
        Lightning,
        1,
        &[tornadus, landorus, enamorus]
    ));
    assert!(with(enamorus, Psychic, 2, &[tornadus, landorus, thundurus]));
    // A name missing: the Colorless part must be paid.
    assert!(!with(thundurus, Lightning, 1, &[tornadus, landorus]));
    assert!(with(thundurus, Lightning, 3, &[tornadus, landorus]));
    // Another print with the same name counts (names, not Abilities, are checked).
    let older_tornadus = print("SCR", "120"); // no Ability, same name
    assert!(with(
        thundurus,
        Lightning,
        1,
        &[older_tornadus, landorus, enamorus]
    ));
}

fn dusknoir() -> CardId {
    print("SFA", "20")
}

fn dusclops() -> CardId {
    print("SFA", "19")
}

fn psyduck() -> CardId {
    print("ASC", "39")
}

/// Player 0 has `blast` Active and a Charmander on the Bench; player 1 has Mega Kangaskhan ex.
fn blast_base(blast: CardId) -> Game {
    let mut s = ability_base();
    s.players[0].active = Some(InPlay::new(blast, 0));
    s.players[0].bench.push(InPlay::new(charmander(), 0));
    s.players[1].active = Some(InPlay::new(kangaskhan(), 0));
    for pl in &mut s.players {
        pl.prizes = vec![water(); 6];
    }
    Game::from_state(s, 1)
}

#[test]
fn cursed_blast_places_counters_and_knocks_out_itself() {
    for (blast, counters) in [(dusknoir(), 13), (dusclops(), 5)] {
        let mut game = blast_base(blast);
        game.step(&use_ability(Slot::Active)).unwrap();
        game.step(&choose_slot(Side::Theirs, Slot::Active)).unwrap();
        let theirs = game.state.players[1].active.as_ref().unwrap();
        assert_eq!(theirs.damage, counters * 10);
        // Knocked Out by an effect: in the discard pile, one Prize card for the opponent.
        assert!(game.state.players[0].discard.contains(&blast));
        assert!(game.state.players[0].active.is_none());
        assert_eq!(game.state.players[1].prizes.len(), 5);
        assert_eq!(game.legal_actions(), vec![mine_slot(Slot::Bench(0))]);
    }
}

#[test]
fn cursed_blast_self_ko_can_end_the_game() {
    let mut s = ability_base();
    s.players[0].active = Some(InPlay::new(dusknoir(), 0));
    s.players[1].active = Some(InPlay::new(kangaskhan(), 0));
    s.players[0].prizes = vec![water(); 6];
    s.players[1].prizes = vec![water()];
    let mut game = Game::from_state(s, 1);
    game.step(&use_ability(Slot::Active)).unwrap();
    game.step(&choose_slot(Side::Theirs, Slot::Active)).unwrap();
    assert_eq!(game.result(), Some(GameResult::Win(1)));
}

#[test]
fn damp_blocks_self_ko_abilities_on_both_sides() {
    let with_psyduck = |player: usize| {
        let mut game = blast_base(dusknoir());
        game.state.players[player]
            .bench
            .push(InPlay::new(psyduck(), 0));
        game
    };
    assert!(can_use(&blast_base(dusknoir()), Slot::Active));
    for player in [0, 1] {
        let mut game = with_psyduck(player);
        assert!(!can_use(&game, Slot::Active));
        // Psyduck leaves play: the Ability is offered again.
        game.state.players[player]
            .bench
            .retain(|m| m.top_card() != psyduck());
        assert!(can_use(&game, Slot::Active));
    }
    // Other Abilities are not affected.
    let mut game = with_psyduck(1);
    game.state.players[0].bench.push(InPlay::new(drakloak(), 0));
    assert!(can_use(&game, Slot::Bench(1)));
}

fn blaziken() -> CardId {
    print("JTG", "24")
}

fn toxtricity() -> CardId {
    print("PFL", "68")
}

fn toucannon() -> CardId {
    print("PBL", "68")
}

fn iron_leaves() -> CardId {
    print("TEF", "25")
}

fn fire_energy() -> CardId {
    energy(EnergyType::Fire)
}

#[test]
fn blaziken_attaches_from_discard() {
    let mut s = ability_base();
    s.players[0].bench.push(InPlay::new(blaziken(), 0));
    s.players[0].discard = vec![charmander()];
    // No Basic Energy card in the discard pile: the Ability is not offered.
    assert!(!can_use(&Game::from_state(s.clone(), 1), Slot::Bench(0)));

    s.players[0].discard = vec![fire_energy(), water(), charmander()];
    let mut game = Game::from_state(s, 1);
    assert!(can_use(&game, Slot::Bench(0)));
    game.step(&use_ability(Slot::Bench(0))).unwrap();
    // Any Basic Energy card, one of each kind; no Done before one is attached.
    assert_eq!(
        game.legal_actions(),
        sorted(vec![fire_energy(), water()])
            .into_iter()
            .map(Action::ChooseCard)
            .collect::<Vec<_>>()
    );
    game.step(&Action::ChooseCard(fire_energy())).unwrap();
    // Any of the owner's Pokémon, Blaziken ex included.
    assert_eq!(
        game.legal_actions(),
        vec![
            choose_slot(Side::Mine, Slot::Active),
            choose_slot(Side::Mine, Slot::Bench(0)),
        ]
    );
    game.step(&choose_slot(Side::Mine, Slot::Active)).unwrap();
    assert!(in_main(&game));
    let me = &game.state.players[0];
    assert_eq!(me.active.as_ref().unwrap().energy, vec![fire_energy()]);
    assert_eq!(me.discard, vec![water(), charmander()]);
    assert_eq!(
        logged(&game, EventKind::Attach),
        vec![(0, Some(fire_energy()), 0)]
    );
    // Once per turn.
    assert!(!can_use(&game, Slot::Bench(0)));
}

#[test]
fn toxtricity_attaches_and_places_counters() {
    // Toxtricity is a Darkness Pokémon itself, so it needs another one on the Bench to be
    // offered from the Active Spot.
    let mut s = ability_base();
    s.players[0].active = Some(InPlay::new(toxtricity(), 0));
    s.players[0].bench.push(InPlay::new(froakie(), 0));
    s.players[0].deck = vec![water(), dark(), dark()];
    assert!(!can_use(&Game::from_state(s.clone(), 1), Slot::Active));

    s.players[0].bench.push(InPlay::new(fezandipiti(), 0));
    let mut game = Game::from_state(s.clone(), 1);
    assert!(can_use(&game, Slot::Active));
    game.step(&use_ability(Slot::Active)).unwrap();
    // The deck is hidden: Done is always offered.
    assert_eq!(
        game.legal_actions(),
        vec![Action::ChooseCard(dark()), Action::Done]
    );
    game.step(&Action::ChooseCard(dark())).unwrap();
    // Only the Benched Darkness Pokémon.
    assert_eq!(
        game.legal_actions(),
        vec![choose_slot(Side::Mine, Slot::Bench(1))]
    );
    game.step(&choose_slot(Side::Mine, Slot::Bench(1))).unwrap();
    // One Energy only; then the deck is shuffled.
    assert!(in_main(&game));
    let me = &game.state.players[0];
    assert_eq!(me.bench[1].energy, vec![dark()]);
    assert_eq!(me.bench[1].damage, 20);
    assert_eq!(me.deck.len(), 2);
    assert_eq!(logged(&game, EventKind::Shuffle), vec![(0, None, 0)]);
    assert_eq!(
        logged(&game, EventKind::Counters),
        vec![(0, Some(fezandipiti()), 20)]
    );
    assert!(!can_use(&game, Slot::Active));

    // Finding nothing: no counters.
    let mut game = Game::from_state(s, 1);
    game.step(&use_ability(Slot::Active)).unwrap();
    game.step(&Action::Done).unwrap();
    assert!(in_main(&game));
    assert_eq!(game.state.players[0].bench[1].damage, 0);
    assert!(game.state.players[0].bench[1].energy.is_empty());
}

#[test]
fn aerial_draw_draws_one() {
    let mut s = ability_base();
    s.players[0].bench.push(InPlay::new(toucannon(), 0));
    s.players[0].deck = vec![water(), lillie()];
    let mut game = Game::from_state(s, 1);
    game.step(&use_ability(Slot::Bench(0))).unwrap();
    assert!(in_main(&game));
    assert_eq!(game.state.players[0].hand, vec![lillie()]);
    assert_eq!(game.state.players[0].deck, vec![water()]);
    assert!(!can_use(&game, Slot::Bench(0)));
}

#[test]
fn rapid_vernier_switches_and_moves_energy() {
    let mut s = ability_base();
    s.players[0].active.as_mut().unwrap().energy = vec![fire_energy()];
    let mut froakie_mon = InPlay::new(froakie(), 0);
    froakie_mon.energy = vec![water(), water()];
    s.players[0].bench.push(froakie_mon);
    s.players[0].hand = vec![iron_leaves()];
    let mut game = Game::from_state(s.clone(), 1);
    game.step(&Action::PlayBasic(iron_leaves())).unwrap();
    assert_eq!(game.legal_actions(), vec![Action::Yes, Action::Done]);
    game.step(&Action::Yes).unwrap();
    // The Pokémon switched in; the old Active is on the Bench, nothing was retreated.
    {
        let me = &game.state.players[0];
        assert_eq!(me.active.as_ref().unwrap().top_card(), iron_leaves());
        assert_eq!(me.bench[1].top_card(), charmander());
        assert_eq!(me.active.as_ref().unwrap().to_active_turn, 3);
        assert!(!game.state.flags.retreated);
    }
    // Energy of the other Pokémon, never of Iron Leaves ex itself; Done any time.
    assert_eq!(
        game.legal_actions(),
        vec![
            choose_slot(Side::Mine, Slot::Bench(0)),
            choose_slot(Side::Mine, Slot::Bench(1)),
            Action::Done,
        ]
    );
    game.step(&choose_slot(Side::Mine, Slot::Bench(0))).unwrap();
    assert_eq!(options(&game), (vec![water()], true));
    game.step(&Action::ChooseCard(water())).unwrap();
    game.step(&choose_slot(Side::Mine, Slot::Bench(1))).unwrap();
    game.step(&Action::ChooseCard(fire_energy())).unwrap();
    // Froakie still has one Water; Charmander has nothing left.
    assert_eq!(
        game.legal_actions(),
        vec![choose_slot(Side::Mine, Slot::Bench(0)), Action::Done]
    );
    game.step(&Action::Done).unwrap();
    assert!(in_main(&game));
    let me = &game.state.players[0];
    assert_eq!(
        me.active.as_ref().unwrap().energy,
        vec![water(), fire_energy()]
    );
    assert_eq!(me.bench[0].energy, vec![water()]);
    assert!(me.bench[1].energy.is_empty());
    assert_eq!(
        logged(&game, EventKind::Switch),
        vec![(0, Some(iron_leaves()), 0)]
    );

    // Declining keeps everything where it was.
    let mut game = Game::from_state(s, 1);
    game.step(&Action::PlayBasic(iron_leaves())).unwrap();
    game.step(&Action::Done).unwrap();
    let me = &game.state.players[0];
    assert_eq!(me.active.as_ref().unwrap().top_card(), charmander());
    assert_eq!(me.bench[1].top_card(), iron_leaves());
    assert!(in_main(&game));
}
