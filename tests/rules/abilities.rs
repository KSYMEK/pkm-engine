//! Abilities: once per turn, reactions to events and passive effects.

use pkm_engine::actions::{Action, Side};
use pkm_engine::cards::{CardId, EnergyType};
use pkm_engine::effects::MarkerKind;
use pkm_engine::game::Game;
use pkm_engine::observe::effect_prompt;
use pkm_engine::observe::token;
use pkm_engine::state::{
    Decision, EventKind, GameResult, InPlay, Marker, Pending, Rotation, Slot, State, TurnStep,
};
use pkm_engine::testing::{
    blank_state, coin_seed, energy, in_main, in_play, logged, options, print,
};

use crate::common::{
    ability_base, can_use, charmander, choose_slot, damage_on, dragapult, evolved, fezandipiti,
    froakie, hits, kangaskhan, latias, mine_slot, setup, sorted, use_ability, water, with_energy,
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
fn adrena_brain_onto_a_bench_behind_battle_cage_only_removes_the_counters() {
    // Battle Cage (PFL 85) prevents placing them on the Bench, not choosing it: the counters
    // leave my Active and none land.
    let mut s = ability_base();
    let mut munki = InPlay::new(munkidori(), 0);
    munki.energy.push(dark());
    s.players[0].bench.push(munki);
    s.players[0].active.as_mut().unwrap().damage = 40;
    s.players[1].bench.push(InPlay::new(froakie(), 0));
    s.stadium = Some((print("PFL", "85"), 1));
    let mut game = Game::from_state(s, 1);

    game.step(&use_ability(Slot::Bench(0))).unwrap();
    game.step(&choose_slot(Side::Mine, Slot::Active)).unwrap();
    assert_eq!(
        game.legal_actions(),
        vec![
            choose_slot(Side::Theirs, Slot::Active),
            choose_slot(Side::Theirs, Slot::Bench(0)),
        ]
    );
    game.step(&choose_slot(Side::Theirs, Slot::Bench(0)))
        .unwrap();
    game.step(&Action::ChooseNumber(3)).unwrap();
    assert_eq!(
        logged(&game, EventKind::Counters),
        vec![(0, Some(charmander()), -30)]
    );
    assert_eq!(game.state.players[0].active.as_ref().unwrap().damage, 10);
    assert_eq!(game.state.players[1].bench[0].damage, 0);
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

/// Cursed Blast may target a Pokémon its counters can't reach (Banette's Hide 'n' Sneak, a Benched
/// Pokémon under Battle Cage): no counters, but the Ability is used and Dusknoir is Knocked Out
/// (https://compendium.pokegym.net/ruling/2264/, https://compendium.pokegym.net/ruling/2425/).
#[test]
fn cursed_blast_may_target_a_pokemon_its_counters_cant_reach() {
    let banette = print("PBL", "34");
    let battle_cage = print("PFL", "85");
    for (benched, stadium) in [(banette, None), (charmander(), Some((battle_cage, 1)))] {
        let mut s = ability_base();
        s.players[0].active = Some(InPlay::new(dusknoir(), 0));
        s.players[0].bench.push(InPlay::new(charmander(), 0));
        s.players[1].active = Some(InPlay::new(kangaskhan(), 0));
        s.players[1].bench = vec![InPlay::new(benched, 0)];
        s.stadium = stadium;
        for pl in &mut s.players {
            pl.prizes = vec![water(); 6];
        }
        let mut game = Game::from_state(s, 1);
        game.step(&use_ability(Slot::Active)).unwrap();
        assert_eq!(
            game.legal_actions(),
            vec![
                choose_slot(Side::Theirs, Slot::Active),
                choose_slot(Side::Theirs, Slot::Bench(0))
            ]
        );
        game.step(&choose_slot(Side::Theirs, Slot::Bench(0)))
            .unwrap();
        assert!(logged(&game, EventKind::Counters).is_empty());
        assert_eq!(game.state.players[1].bench[0].damage, 0);
        assert!(game.state.players[0].discard.contains(&dusknoir()));
        assert_eq!(game.state.players[1].prizes.len(), 5);
        assert_eq!(game.legal_actions(), vec![mine_slot(Slot::Bench(0))]);
    }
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

fn spidops() -> CardId {
    print("DRI", "20")
}

fn rocket_tarountula() -> CardId {
    print("DRI", "19")
}

fn rocket_mewtwo() -> CardId {
    print("DRI", "81")
}

fn mega_venusaur() -> CardId {
    print("MEG", "3")
}

fn grass() -> CardId {
    energy(EnergyType::Grass)
}

#[test]
fn spidops_attaches_energy_to_itself() {
    let mut s = ability_base();
    s.players[0].bench.push(InPlay::new(spidops(), 0));
    s.players[0].discard = vec![charmander()];
    // No Basic Energy card in the discard pile: not offered.
    assert!(!can_use(&Game::from_state(s.clone(), 1), Slot::Bench(0)));
    s.players[0].discard = vec![water(), charmander()];
    let mut game = Game::from_state(s, 1);
    game.step(&use_ability(Slot::Bench(0))).unwrap();
    assert_eq!(game.legal_actions(), vec![Action::ChooseCard(water())]);
    game.step(&Action::ChooseCard(water())).unwrap();
    // No Pokémon to choose: it goes to Spidops, not to the Active.
    assert!(in_main(&game));
    let me = &game.state.players[0];
    assert_eq!(me.bench[0].energy, vec![water()]);
    assert!(me.active.as_ref().unwrap().energy.is_empty());
    assert_eq!(me.discard, vec![charmander()]);
    assert!(!can_use(&game, Slot::Bench(0)));
}

#[test]
fn power_saver_needs_four_team_rocket_pokemon() {
    let mewtwo = with_energy(rocket_mewtwo(), &[EnergyType::Psychic; 3]);
    let mut s = setup(mewtwo, InPlay::new(charmander(), 0));
    // Mewtwo and 2 more: 3 Team Rocket's Pokémon.
    s.players[0].bench = vec![InPlay::new(rocket_tarountula(), 0); 2];
    let game = Game::from_state(s.clone(), 1);
    assert!(!game.legal_actions().contains(&Action::Attack(0)));
    let blockers = game.attack_blockers(0);
    assert!(blockers[0].1.as_ref().unwrap().contains("Team Rocket's"));
    // A fourth, on the Bench.
    s.players[0].bench.push(InPlay::new(rocket_tarountula(), 0));
    let game = Game::from_state(s.clone(), 1);
    assert!(game.legal_actions().contains(&Action::Attack(0)));
    assert_eq!(game.attack_blockers(0)[0].1, None);
    // The opponent's Team Rocket's Pokémon do not count.
    s.players[0].bench.pop();
    s.players[1].bench = vec![InPlay::new(rocket_tarountula(), 0); 3];
    let game = Game::from_state(s, 1);
    assert!(!game.legal_actions().contains(&Action::Attack(0)));
}

#[test]
fn solar_transfer_moves_grass_energy_as_often_as_you_like() {
    let mut s = ability_base();
    let mut venusaur = InPlay::new(mega_venusaur(), 0);
    venusaur.energy = vec![grass(), grass(), water()];
    s.players[0].bench = vec![venusaur, InPlay::new(froakie(), 0)];
    let mut game = Game::from_state(s, 1);
    for n in 1..=2 {
        assert!(can_use(&game, Slot::Bench(0)));
        game.step(&use_ability(Slot::Bench(0))).unwrap();
        game.step(&mine_slot(Slot::Bench(0))).unwrap();
        // Only Basic Grass Energy: not the Water.
        assert_eq!(game.legal_actions(), vec![Action::ChooseCard(grass())]);
        game.step(&Action::ChooseCard(grass())).unwrap();
        game.step(&mine_slot(Slot::Bench(1))).unwrap();
        assert!(in_main(&game));
        assert_eq!(game.state.players[0].bench[1].energy, vec![grass(); n]);
    }
    // As often as you like: still offered with the Energy on the other Pokémon.
    assert!(can_use(&game, Slot::Bench(0)));
}

#[test]
fn life_locked_stops_healing_the_opponents_active() {
    let yveltal = print("30C", "100");
    let snorlax = print("30C", "119");
    // Snorlax stays Asleep on tails and heals everything at Checkup, unless the opponent has Yveltal.
    let damage_after = |mine: Vec<InPlay>, theirs: Vec<InPlay>| {
        let mut sleepy = InPlay::new(snorlax, 0);
        sleepy.damage = 50;
        sleepy.rotation = Some(Rotation::Asleep);
        let mut s = setup(sleepy, InPlay::new(charmander(), 0));
        s.players[0].bench = mine;
        s.players[1].bench = theirs;
        let seed = coin_seed(&s, &Action::EndTurn, false);
        let mut game = Game::from_state(s, seed);
        game.step(&Action::EndTurn).unwrap();
        game.state.players[0].active.as_ref().unwrap().damage
    };
    let y = || InPlay::new(yveltal, 0);
    assert_eq!(damage_after(vec![], vec![]), 0);
    // The holder works from the Bench.
    assert_eq!(damage_after(vec![], vec![y()]), 50);
    // The owner's own Active can still be healed.
    assert_eq!(damage_after(vec![y()], vec![]), 0);
}

#[test]
fn alluring_light_each_player_draws() {
    let chandelure = print("TWM", "38");
    let mut s = ability_base();
    s.players[0].bench.push(InPlay::new(chandelure, 0));
    let mut game = Game::from_state(s, 1);
    game.step(&use_ability(Slot::Bench(0))).unwrap();
    assert_eq!(game.state.players[0].hand.len(), 1);
    assert_eq!(game.state.players[1].hand.len(), 1);
    assert!(!can_use(&game, Slot::Bench(0)));
}

#[test]
fn explosiveness_starts_as_the_active_pokemon() {
    let cinderace = print("MEG", "28");
    let mut s = blank_state(0, 0);
    s.players[0].hand = vec![cinderace, charmander()];
    s.pending = vec![Pending {
        player: 0,
        decision: Decision::SetupActive,
    }];
    let game = Game::from_state(s.clone(), 1);
    let mut want = vec![cinderace, charmander()];
    want.sort();
    assert_eq!(
        game.legal_actions(),
        want.into_iter().map(Action::ChooseCard).collect::<Vec<_>>()
    );
    // Only Cinderace in hand: still a legal start.
    s.players[0].hand = vec![cinderace];
    let mut game = Game::from_state(s, 1);
    assert_eq!(game.legal_actions(), vec![Action::ChooseCard(cinderace)]);
    game.step(&Action::ChooseCard(cinderace)).unwrap();
    let active = game.state.players[0].active.as_ref().unwrap();
    assert_eq!(active.top_card(), cinderace);
}

#[test]
fn assemble_alloy_attaches_metal_to_metal_pokemon() {
    let duraludon = print("SSP", "129");
    let archaludon = print("SSP", "130");
    let metal = energy(EnergyType::Metal);
    let mut s = ability_base();
    s.players[0].bench = vec![InPlay::new(duraludon, 0), InPlay::new(froakie(), 0)];
    s.players[0].hand = vec![archaludon];
    s.players[0].discard = vec![metal, metal, metal, water()];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Evolve {
        card: archaludon,
        target: Slot::Bench(0),
    })
    .unwrap();
    game.step(&Action::Yes).unwrap();
    // An Ability's "up to 2": once used, at least one (`Done` from the second).
    for done in [false, true] {
        let mut want = vec![Action::ChooseCard(metal)];
        if done {
            want.push(Action::Done);
        }
        assert_eq!(game.legal_actions(), want);
        game.step(&Action::ChooseCard(metal)).unwrap();
        // Only Metal Pokémon: Archaludon, not Froakie or the Active Charmander.
        assert_eq!(game.legal_actions(), vec![mine_slot(Slot::Bench(0))]);
        game.step(&mine_slot(Slot::Bench(0))).unwrap();
    }
    assert!(in_main(&game));
    let me = &game.state.players[0];
    assert_eq!(me.bench[0].energy, vec![metal, metal]);
    assert_eq!(me.discard, vec![metal, water()]);
}

#[test]
fn compound_eyes_adds_fifty_against_an_ability() {
    let galvantula = || with_energy(print("SFA", "2"), &[EnergyType::Grass, EnergyType::Water]);
    // Charmander has no Ability: Shocking Web does 50.
    let mut game = Game::from_state(setup(galvantula(), InPlay::new(charmander(), 0)), 1);
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(hits(&game, 1), vec![(Some(charmander()), 50)]);
    // Latias ex has one (Skyliner): 50 more.
    let mut game = Game::from_state(setup(galvantula(), InPlay::new(latias(), 0)), 1);
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(hits(&game, 1), vec![(Some(latias()), 100)]);
    // A printed Ability that does not work (Team Rocket's Watchtower) is not "an Ability".
    let bouffalant = print("SCR", "119");
    let mut s = setup(galvantula(), InPlay::new(bouffalant, 0));
    let mut game = Game::from_state(s.clone(), 1);
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(hits(&game, 1), vec![(Some(bouffalant), 100)]);
    s.stadium = Some((print("DRI", "180"), 1));
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(hits(&game, 1), vec![(Some(bouffalant), 50)]);
}

#[test]
fn curly_wall_needs_another_bouffalant() {
    let bouffalant = print("SCR", "119");
    let jet = || with_energy(print("TWM", "130"), &[EnergyType::Water]);
    let dealt = |defender: InPlay, bench: Vec<InPlay>| {
        let mut s = setup(jet(), defender);
        s.players[1].bench = bench;
        let mut game = Game::from_state(s, 1);
        game.step(&Action::Attack(0)).unwrap();
        hits(&game, 1)[0].1
    };
    let b = || InPlay::new(bouffalant, 0);
    // Alone: no wall. With another Bouffalant: 60 less. With two others: still 60.
    assert_eq!(dealt(b(), vec![]), 70);
    assert_eq!(dealt(b(), vec![b()]), 10);
    assert_eq!(dealt(b(), vec![b(), b()]), 10);
    // Not a Colorless Pokémon.
    assert_eq!(dealt(InPlay::new(charmander(), 0), vec![b(), b()]), 70);
}

#[test]
fn memory_dive_uses_previous_evolutions_attacks() {
    let relicanth = print("TEF", "84");
    let scorbunny = print("MEG", "26");
    let stack = [scorbunny, print("MEG", "27"), print("MEG", "28")];
    let mut s = setup(
        evolved(&stack, &[energy(EnergyType::Fire)]),
        InPlay::new(charmander(), 0),
    );
    // Without Relicanth: Turbo Flare only.
    let attacks = |game: &Game| {
        let all = game.legal_actions();
        all.into_iter()
            .filter(|a| matches!(a, Action::Attack(_)))
            .collect::<Vec<_>>()
    };
    let game = Game::from_state(s.clone(), 1);
    assert_eq!(attacks(&game), vec![Action::Attack(0)]);
    s.players[0].bench = vec![InPlay::new(relicanth, 0)];
    let mut game = Game::from_state(s, 1);
    assert_eq!(
        attacks(&game),
        vec![Action::Attack(0), Action::Attack(1), Action::Attack(2)]
    );
    let names: Vec<String> = game.attack_blockers(0).into_iter().map(|a| a.0).collect();
    assert_eq!(names, vec!["Turbo Flare", "Jumping Kick", "Wild Kick"]);
    // Attack(2) is Scorbunny's Wild Kick (30), paid with the Fire Energy.
    game.step(&Action::Attack(2)).unwrap();
    assert_eq!(hits(&game, 1), vec![(Some(charmander()), 30)]);
}

#[test]
fn inherited_attacks_use_the_attackers_cost_modifiers() {
    let relicanth = print("TEF", "84");
    let stack = [print("MEG", "26"), print("MEG", "27"), print("MEG", "28")];
    let fire = energy(EnergyType::Fire);
    let wild_kick_legal = |mon: InPlay, behind_in_prizes: bool| {
        let mut s = setup(mon, InPlay::new(charmander(), 0));
        s.players[0].bench = vec![InPlay::new(relicanth, 0)];
        if behind_in_prizes {
            s.players[0].prizes = vec![water(); 6];
            s.players[1].prizes = vec![water(); 3];
        }
        Game::from_state(s, 1)
            .legal_actions()
            .contains(&Action::Attack(2))
    };
    // Wild Kick (Scorbunny) costs [Colorless]: 1 Energy pays it.
    assert!(wild_kick_legal(evolved(&stack, &[fire]), false));
    // Rillaboom's Drum Beating: 1 Colorless more, so 1 Energy no longer pays it.
    let mut hit = evolved(&stack, &[fire]);
    hit.markers.push(Marker {
        kind: MarkerKind::AttackAndRetreatCostMore(1),
        turn: 3,
    });
    assert!(!wild_kick_legal(hit.clone(), false));
    hit.energy.push(fire);
    assert!(wild_kick_legal(hit, false));
    // Counter Gain, behind in Prize cards: the Colorless leaves the cost, no Energy needed.
    let mut held = evolved(&stack, &[]);
    held.tools = vec![print("SSP", "169")];
    assert!(!wild_kick_legal(held.clone(), false));
    assert!(wild_kick_legal(held, true));
}

fn mega_absol() -> CardId {
    print("MEG", "86")
}

#[test]
fn resilient_soul_adds_fifty_hp_per_prize_taken() {
    // Brambleghast (100 HP, 40 damage on it) is hit for 70 by Dragapult ex.
    let hit = |opp_prizes: usize| {
        let mut brambleghast = InPlay::new(print("TEF", "21"), 0);
        brambleghast.damage = 40;
        let mut s = setup(with_energy(dragapult(), &[EnergyType::Water]), brambleghast);
        s.players[1].bench = vec![InPlay::new(charmander(), 0)];
        s.players[0].prizes.truncate(opp_prizes);
        let mut game = Game::from_state(s, 1);
        game.step(&Action::Attack(0)).unwrap();
        game
    };
    // 6 Prize cards left (none taken): 110 damage Knocks it Out.
    assert!(hit(6).state.players[1].active.is_none());
    // The opponent took 1 Prize card: 150 HP, it stays.
    assert_eq!(hit(5).state.players[1].active.as_ref().unwrap().damage, 110);
    // The opponent took 2: 200 HP.
    assert!(hit(4).state.players[1].active.is_some());
}

#[test]
fn excited_power_needs_a_darkness_mega_ex() {
    let dark = [EnergyType::Darkness; 3];
    let dealt = |bench: Vec<InPlay>| {
        let mut s = setup(
            with_energy(print("PFL", "62"), &dark),
            InPlay::new(kangaskhan(), 0),
        );
        s.players[0].bench = bench;
        let mut game = Game::from_state(s, 1);
        game.step(&Action::Attack(0)).unwrap();
        hits(&game, 1)[0].1
    };
    assert_eq!(dealt(vec![]), 120);
    assert_eq!(dealt(vec![InPlay::new(mega_absol(), 0)]), 240);
    // A Darkness ex that is not a Mega Evolution does not count.
    assert_eq!(dealt(vec![InPlay::new(fezandipiti(), 0)]), 120);
    // Nor does a Mega Evolution of another type.
    assert_eq!(dealt(vec![InPlay::new(kangaskhan(), 0)]), 120);
}

#[test]
fn sunny_day_adds_twenty_for_grass_and_fire_pokemon() {
    let lilligant = || InPlay::new(print("JTG", "7"), 0);
    let dealt = |attacker: InPlay, bench: Vec<InPlay>| {
        let mut s = setup(attacker, InPlay::new(kangaskhan(), 0));
        s.players[0].bench = bench;
        let mut game = Game::from_state(s, 1);
        game.step(&Action::Attack(0)).unwrap();
        hits(&game, 1)[0].1
    };
    let grass = || with_energy(print("JTG", "7"), &[EnergyType::Grass; 3]);
    // Lilligant's own Spinning Attack (Grass): 60 + 20.
    assert_eq!(dealt(grass(), vec![]), 80);
    // Two Lilligant: 20 each.
    assert_eq!(dealt(grass(), vec![lilligant()]), 100);
    // A Fire Pokémon attacking with Lilligant on the Bench: 20 more (Charmander's attack).
    let fire = || with_energy(charmander(), &[EnergyType::Fire; 3]);
    let plain = dealt(fire(), vec![]);
    assert_eq!(dealt(fire(), vec![lilligant()]), plain + 20);
    // A Psychic Pokémon (Togekiss) gets nothing.
    let psychic = || with_energy(print("SSP", "72"), &[EnergyType::Psychic; 3]);
    assert_eq!(dealt(psychic(), vec![lilligant()]), 140);
}

#[test]
fn extra_helpings_adds_thirty_for_hops_pokemon_and_does_not_stack() {
    let snorlax = || InPlay::new(print("JTG", "117"), 0);
    let dealt = |bench: Vec<InPlay>| {
        let dubwool = with_energy(print("JTG", "136"), &[EnergyType::Water; 3]);
        let mut s = setup(dubwool, InPlay::new(kangaskhan(), 0));
        s.players[0].bench = bench;
        let mut game = Game::from_state(s, 1);
        game.step(&Action::Attack(0)).unwrap();
        hits(&game, 1)[0].1
    };
    assert_eq!(dealt(vec![]), 80);
    assert_eq!(dealt(vec![snorlax()]), 110);
    assert_eq!(dealt(vec![snorlax(), snorlax()]), 110);
    // A Pokémon that is not a Hop's Pokémon gets nothing.
    let mut s = setup(
        with_energy(print("SSP", "72"), &[EnergyType::Psychic; 3]),
        InPlay::new(kangaskhan(), 0),
    );
    s.players[0].bench = vec![snorlax()];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(hits(&game, 1)[0].1, 140);
}

fn wonder_kiss_state(togekiss: usize) -> State {
    let attacker = with_energy(print("SSP", "72"), &[EnergyType::Water; 3]);
    let mut s = setup(attacker, InPlay::new(charmander(), 0));
    s.players[1].bench = vec![InPlay::new(charmander(), 0)];
    s.players[0].bench = vec![InPlay::new(print("SSP", "72"), 0); togekiss - 1];
    s
}

#[test]
fn wonder_kiss_takes_a_prize_on_heads_once() {
    let attack = Action::Attack(0);
    for togekiss in [1, 2] {
        let s = wonder_kiss_state(togekiss);
        let heads = coin_seed(&s, &attack, true);
        let mut game = Game::from_state(s.clone(), heads);
        game.step(&attack).unwrap();
        // Charmander's 1 Prize card and 1 more, with one coin however many Togekiss.
        assert_eq!(game.state.players[0].prizes.len(), 4);
        assert_eq!(logged(&game, EventKind::CoinFlip).len(), 1);
        let tails = coin_seed(&s, &attack, false);
        let mut game = Game::from_state(s, tails);
        game.step(&attack).unwrap();
        assert_eq!(game.state.players[0].prizes.len(), 5);
    }
    // No Togekiss: no coin.
    let mut s = wonder_kiss_state(1);
    s.players[0].active = Some(with_energy(dragapult(), &[EnergyType::Water]));
    s.players[1].active.as_mut().unwrap().damage = 20;
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(game.state.players[0].prizes.len(), 5);
    assert!(logged(&game, EventKind::CoinFlip).is_empty());
}

#[test]
fn wonder_kiss_can_win_the_game() {
    let attack = Action::Attack(0);
    let mut s = wonder_kiss_state(1);
    s.players[0].prizes.truncate(2);
    let heads = coin_seed(&s, &attack, true);
    let mut game = Game::from_state(s, heads);
    game.step(&attack).unwrap();
    assert_eq!(game.state.result, Some(GameResult::Win(0)));
}

#[test]
fn exploding_needles_puts_six_counters_on_the_attacker() {
    let attack = |maractus_damage: u16, attacker_damage: u16| {
        let mut maractus = InPlay::new(print("JTG", "8"), 0);
        maractus.damage = maractus_damage;
        let mut atk = with_energy(dragapult(), &[EnergyType::Water]);
        atk.damage = attacker_damage;
        let mut s = setup(atk, maractus);
        s.players[0].bench = vec![InPlay::new(charmander(), 0)];
        s.players[1].bench = vec![InPlay::new(charmander(), 0)];
        let mut game = Game::from_state(s, 1);
        game.step(&Action::Attack(0)).unwrap();
        // Every Knocked Out player promotes their Benched Pokémon.
        while !game.state.pending.is_empty() {
            game.step(&mine_slot(Slot::Bench(0))).unwrap();
        }
        game
    };
    // Knocked Out in the Active Spot: 6 counters on the attacker.
    let game = attack(50, 0);
    assert_eq!(damage_on(&game, 0, Slot::Active), 60);
    // Not Knocked Out: nothing.
    let game = attack(0, 0);
    assert_eq!(damage_on(&game, 0, Slot::Active), 0);
    // The counters can Knock the attacker Out: Dragapult ex gives 2 Prize cards.
    let game = attack(50, 300);
    assert_eq!(game.state.players[1].prizes.len(), 4);
    assert_eq!(game.state.players[0].prizes.len(), 5);
}

#[test]
fn electric_streamer_attaches_lightning_to_iono_pokemon_as_often_as_you_like() {
    let lightning = energy(EnergyType::Lightning);
    let mut s = ability_base();
    s.players[0].bench = vec![InPlay::new(print("JTG", "53"), 0)];
    s.players[0].hand = vec![water(), lightning, lightning];
    let mut game = Game::from_state(s, 1);
    for _ in 0..2 {
        game.step(&use_ability(Slot::Bench(0))).unwrap();
        // Only the Iono's Pokémon is offered, not the Active Charmander.
        assert_eq!(game.legal_actions(), vec![mine_slot(Slot::Bench(0))]);
        game.step(&mine_slot(Slot::Bench(0))).unwrap();
        game.step(&Action::ChooseCard(lightning)).unwrap();
    }
    assert!(in_main(&game));
    assert_eq!(game.state.players[0].bench[0].energy, vec![lightning; 2]);
    // No Lightning left in hand: not offered.
    assert!(!can_use(&game, Slot::Bench(0)));
}

#[test]
fn flashing_draw_discards_lightning_from_itself_and_draws_to_six() {
    let lightning = energy(EnergyType::Lightning);
    let mut s = ability_base();
    s.players[0].bench = vec![with_energy(print("JTG", "55"), &[EnergyType::Water])];
    s.players[0].hand = vec![water(); 2];
    // Without a Basic Lightning Energy on it: not usable.
    assert!(!can_use(&Game::from_state(s.clone(), 1), Slot::Bench(0)));
    s.players[0].bench[0].energy = vec![lightning, water()];
    let mut game = Game::from_state(s, 1);
    game.step(&use_ability(Slot::Bench(0))).unwrap();
    assert!(!in_main(&game));
    game.step(&Action::ChooseCard(lightning)).unwrap();
    assert!(in_main(&game));
    let me = &game.state.players[0];
    assert_eq!(me.bench[0].energy, vec![water()]);
    assert_eq!(me.discard, vec![lightning]);
    assert_eq!(me.hand.len(), 6);
    assert!(!can_use(&game, Slot::Bench(0)));
}

#[test]
fn reconstitute_discards_two_cards_then_draws_one() {
    let mut s = ability_base();
    s.players[0].bench = vec![InPlay::new(print("DRI", "155"), 0)];
    s.players[0].hand = vec![water()];
    // One card in hand is not enough.
    assert!(!can_use(&Game::from_state(s.clone(), 1), Slot::Bench(0)));
    s.players[0].hand = vec![water(), charmander(), water()];
    let mut game = Game::from_state(s, 1);
    game.step(&use_ability(Slot::Bench(0))).unwrap();
    game.step(&Action::ChooseCard(charmander())).unwrap();
    game.step(&Action::ChooseCard(water())).unwrap();
    assert!(in_main(&game));
    let me = &game.state.players[0];
    assert_eq!(me.discard, vec![charmander(), water()]);
    assert_eq!(me.hand.len(), 2);
    assert_eq!(me.deck.len(), 9);
    assert!(!can_use(&game, Slot::Bench(0)));
}

#[test]
fn final_chain_searches_for_any_card_when_knocked_out_by_an_attack() {
    let pecharunt = print("ASC", "143");
    let state = || {
        let mut p = InPlay::new(pecharunt, 0);
        p.damage = 20;
        let mut s = setup(with_energy(dragapult(), &[EnergyType::Water]), p);
        s.players[1].bench = vec![InPlay::new(charmander(), 0)];
        s.players[1].deck = vec![froakie(), charmander(), water()];
        s
    };
    let mut game = Game::from_state(state(), 1);
    game.step(&Action::Attack(0)).unwrap();
    // The Knocked Out Pokémon's owner searches (on the opponent's turn), then promotes.
    assert_eq!(game.state.decision_player(), 1);
    // Private: the attacker sees no candidates, the owner sees the deck's cards.
    assert_eq!(game.observe(0).choices, [0; 64]);
    assert_ne!(game.observe(1).choices, [0; 64]);
    // "A card" of any kind: one is taken, no `Done`.
    assert_eq!(
        options(&game),
        (sorted(vec![froakie(), charmander(), water()]), false)
    );
    game.step(&Action::ChooseCard(froakie())).unwrap();
    game.step(&mine_slot(Slot::Bench(0))).unwrap();
    assert!(in_main(&game));
    let me = &game.state.players[1];
    // The searched card, then the draw of their own turn that follows.
    assert_eq!(me.hand, vec![froakie(), water()]);
    assert_eq!(me.deck.len(), 1);
    // Not Knocked Out (30 more damage needed): nothing happens.
    let mut s = state();
    s.players[1].active.as_mut().unwrap().damage = 0;
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(0)).unwrap();
    assert!(in_main(&game));
    assert_eq!(game.state.players[1].hand, vec![water()]);
}

#[test]
fn wonder_kiss_edges() {
    let attack = Action::Attack(0);
    let togekiss = || InPlay::new(print("SSP", "72"), 0);
    // A Knock Out of the holder's own Active Pokémon (Poison at the Checkup): no coin for them.
    let mut s = wonder_kiss_state(2);
    s.players[0].active.as_mut().unwrap().damage = 70;
    s.players[0].active.as_mut().unwrap().poisoned = true;
    let mut game = Game::from_state(s, 1);
    game.step(&Action::EndTurn).unwrap();
    assert!(logged(&game, EventKind::CoinFlip).is_empty());
    assert_eq!(game.state.players[0].prizes.len(), 6);
    // A Benched Pokémon Knocked Out: no coin (Fezandipiti ex, Cruel Arrow: 100 to 1 Pokémon).
    let mut s = setup(
        with_energy(fezandipiti(), &[EnergyType::Water; 3]),
        InPlay::new(charmander(), 0),
    );
    s.players[0].bench = vec![togekiss()];
    s.players[1].bench = vec![InPlay::new(charmander(), 0)];
    let mut game = Game::from_state(s, 1);
    game.step(&attack).unwrap();
    game.step(&choose_slot(Side::Theirs, Slot::Bench(0)))
        .unwrap();
    assert_eq!(game.state.players[0].prizes.len(), 5);
    assert!(logged(&game, EventKind::CoinFlip).is_empty());
    // Its Ability is off (Midnight Fluttering on their Active): no coin.
    let mut s = wonder_kiss_state(1);
    s.players[1].active = Some(InPlay::new(flutter_mane(), 0));
    s.players[1].active.as_mut().unwrap().damage = 80;
    let mut game = Game::from_state(s, 1);
    game.step(&attack).unwrap();
    assert_eq!(game.state.players[0].prizes.len(), 5);
    assert!(logged(&game, EventKind::CoinFlip).is_empty());
    // Their Active Knocked Out at the Checkup does flip: heads takes 1 more.
    let mut s = wonder_kiss_state(2);
    s.players[1].active.as_mut().unwrap().damage = 70;
    s.players[1].active.as_mut().unwrap().poisoned = true;
    let heads = coin_seed(&s, &Action::EndTurn, true);
    let mut game = Game::from_state(s, heads);
    game.step(&Action::EndTurn).unwrap();
    assert_eq!(logged(&game, EventKind::CoinFlip).len(), 1);
    assert_eq!(game.state.players[0].prizes.len(), 4);
}

#[test]
fn exploding_needles_edges() {
    let maractus = || InPlay::new(print("JTG", "8"), 0);
    // On the Bench: Knocked Out by an attack, nothing happens (Fezandipiti ex, Cruel Arrow).
    let mut s = setup(
        with_energy(fezandipiti(), &[EnergyType::Water; 3]),
        InPlay::new(charmander(), 0),
    );
    let mut benched = maractus();
    benched.damage = 50;
    s.players[1].bench = vec![benched];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(0)).unwrap();
    game.step(&choose_slot(Side::Theirs, Slot::Bench(0)))
        .unwrap();
    assert!(game.state.players[1].bench.is_empty());
    assert_eq!(damage_on(&game, 0, Slot::Active), 0);
    // Knocked Out at the Checkup (Poison), not by an attack: nothing happens.
    let mut dying = maractus();
    dying.damage = 290;
    dying.poisoned = true;
    let mut s = setup(with_energy(dragapult(), &[EnergyType::Water]), dying);
    s.players[1].bench = vec![InPlay::new(charmander(), 0)];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::EndTurn).unwrap();
    game.step(&mine_slot(Slot::Bench(0))).unwrap();
    assert_eq!(game.state.players[0].prizes.len(), 5);
    assert_eq!(damage_on(&game, 0, Slot::Active), 0);
}

#[test]
fn wonder_kiss_coin_flips_after_maractus_reacts_and_before_the_promotion() {
    let mut maractus = InPlay::new(print("JTG", "8"), 0);
    maractus.damage = 50;
    let mut s = setup(with_energy(dragapult(), &[EnergyType::Water]), maractus);
    s.players[0].bench = vec![InPlay::new(print("SSP", "72"), 0)];
    s.players[1].bench = vec![InPlay::new(charmander(), 0)];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(0)).unwrap();
    // Exploding Needles first, then the Prize card and the attacker's Togekiss coin; the
    // promotion waits.
    assert_eq!(damage_on(&game, 0, Slot::Active), 60);
    let at = |kind: EventKind| game.state.events.iter().position(|e| e.kind == kind);
    assert!(at(EventKind::Counters).is_some());
    assert!(at(EventKind::Counters) < at(EventKind::Prizes));
    assert!(at(EventKind::Prizes) < at(EventKind::CoinFlip));
    assert_eq!(game.state.decision_player(), 1);
    assert_eq!(
        game.state.pending.last().map(|p| p.decision),
        Some(Decision::PromoteActive)
    );
}

fn victini() -> CardId {
    print("SSP", "21")
}

#[test]
fn victory_cheer_adds_ten_for_evolved_fire() {
    // Raboot MEG 27 (Stage 1 Fire) Jumping Kick: 40 to 1 of the opponent's Pokémon.
    let kick = |victinis: usize, at: Slot| {
        let raboot = with_energy(print("MEG", "27"), &[EnergyType::Fire]);
        let mut s = setup(raboot, InPlay::new(kangaskhan(), 0));
        s.players[0].bench = vec![InPlay::new(victini(), 0); victinis];
        s.players[1].bench = vec![InPlay::new(froakie(), 0)];
        let mut game = Game::from_state(s, 1);
        game.step(&Action::Attack(0)).unwrap();
        game.step(&choose_slot(Side::Theirs, at)).unwrap();
        hits(&game, 1)[0].1
    };
    assert_eq!(kick(0, Slot::Active), 40);
    assert_eq!(kick(1, Slot::Active), 50);
    // Each Victini adds its own 10.
    assert_eq!(kick(2, Slot::Active), 60);
    // Only against the Active Pokémon.
    assert_eq!(kick(1, Slot::Bench(0)), 40);
    // A Basic Fire Pokémon (Charmander) gets nothing.
    let basic = |victinis: usize| {
        let fire = with_energy(charmander(), &[EnergyType::Fire; 3]);
        let mut s = setup(fire, InPlay::new(kangaskhan(), 0));
        s.players[0].bench = vec![InPlay::new(victini(), 0); victinis];
        let mut game = Game::from_state(s, 1);
        game.step(&Action::Attack(0)).unwrap();
        hits(&game, 1)[0].1
    };
    assert_eq!(basic(1), basic(0));
}

fn eelektrik() -> CardId {
    print("BLK", "31")
}

#[test]
fn eelektrik_attaches_lightning_from_discard_to_bench() {
    let (lightning, fire) = (energy(EnergyType::Lightning), energy(EnergyType::Fire));
    let mut s = ability_base();
    s.players[0].bench = vec![InPlay::new(eelektrik(), 0), InPlay::new(froakie(), 0)];
    s.players[0].discard = vec![lightning, fire, lightning];
    let mut game = Game::from_state(s.clone(), 1);
    game.step(&use_ability(Slot::Bench(0))).unwrap();
    // Only a Basic Lightning Energy, and one must be attached.
    assert_eq!(options(&game), (vec![lightning], false));
    game.step(&Action::ChooseCard(lightning)).unwrap();
    // Only a Benched Pokémon, Eelektrik itself included.
    assert_eq!(
        game.legal_actions(),
        vec![mine_slot(Slot::Bench(0)), mine_slot(Slot::Bench(1))]
    );
    game.step(&mine_slot(Slot::Bench(1))).unwrap();
    assert!(in_main(&game));
    let me = &game.state.players[0];
    assert_eq!(me.bench[1].energy, vec![lightning]);
    assert_eq!(sorted(me.discard.clone()), sorted(vec![fire, lightning]));
    assert!(!game.state.flags.energy_attached);
    // Once per turn.
    assert!(!can_use(&game, Slot::Bench(0)));
    // No Basic Lightning Energy in the discard pile: not offered.
    let mut none = s.clone();
    none.players[0].discard = vec![fire];
    assert!(!can_use(&Game::from_state(none, 1), Slot::Bench(0)));
    // No Benched Pokémon: not offered.
    let mut alone = s;
    alone.players[0].active = Some(InPlay::new(eelektrik(), 0));
    alone.players[0].bench.clear();
    assert!(!can_use(&Game::from_state(alone, 1), Slot::Active));
}

/// Gengar ex TEF 104: Gnawing Curse.
fn gnawing_gengar() -> CardId {
    print("TEF", "104")
}

#[test]
fn gnawing_curse_counters_on_attach_from_hand() {
    // Player 1 has `gengars` Gnawing Curse Gengar ex on the Bench; player 0 attaches.
    let curse = |gengars: usize| {
        let mut s = ability_base();
        s.players[1].bench = vec![InPlay::new(gnawing_gengar(), 0); gengars];
        s.players[1].prizes = vec![water(); 6];
        s
    };
    let attach_water = Action::AttachEnergy {
        card: water(),
        target: Slot::Active,
    };
    // The turn's attachment: 2 damage counters on that Pokémon. My own Gengar ex does nothing.
    let mut s = curse(1);
    s.players[0].hand = vec![water()];
    s.players[0].bench = vec![InPlay::new(gnawing_gengar(), 0)];
    let mut game = Game::from_state(s, 1);
    game.step(&attach_water).unwrap();
    assert_eq!(damage_on(&game, 0, Slot::Active), 20);
    assert_eq!(
        logged(&game, EventKind::Counters),
        vec![(0, Some(charmander()), 20)]
    );
    // Two Gengar ex: 4 counters.
    let mut s = curse(2);
    s.players[0].hand = vec![water()];
    let mut game = Game::from_state(s, 1);
    game.step(&attach_water).unwrap();
    assert_eq!(damage_on(&game, 0, Slot::Active), 40);
    // An Ability attaching from the hand (Teal Mask Ogerpon ex's Teal Dance).
    let grass = energy(EnergyType::Grass);
    let mut s = curse(1);
    s.players[0].bench = vec![InPlay::new(print("TWM", "25"), 0)];
    s.players[0].hand = vec![grass];
    let mut game = Game::from_state(s, 1);
    game.step(&use_ability(Slot::Bench(0))).unwrap();
    game.step(&Action::ChooseCard(grass)).unwrap();
    assert_eq!(damage_on(&game, 0, Slot::Bench(0)), 20);
    // An attack attaching from the hand (Mesprit SSP 79 Full Heart, up to 2 in any way).
    let psychic = energy(EnergyType::Psychic);
    let mut s = curse(1);
    s.players[0].active = Some(in_play(print("SSP", "79"), &[psychic]));
    s.players[0].hand = vec![psychic];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(0)).unwrap();
    game.step(&Action::ChooseCard(psychic)).unwrap();
    game.step(&mine_slot(Slot::Active)).unwrap();
    assert_eq!(damage_on(&game, 0, Slot::Active), 20);
    // From the discard pile (Eelektrik): no counters.
    let lightning = energy(EnergyType::Lightning);
    let mut s = curse(1);
    s.players[0].bench = vec![InPlay::new(eelektrik(), 0)];
    s.players[0].discard = vec![lightning];
    let mut game = Game::from_state(s, 1);
    game.step(&use_ability(Slot::Bench(0))).unwrap();
    game.step(&Action::ChooseCard(lightning)).unwrap();
    game.step(&mine_slot(Slot::Bench(0))).unwrap();
    assert_eq!(game.state.players[0].bench[0].energy, vec![lightning]);
    assert!(logged(&game, EventKind::Counters).is_empty());
    // From the deck (Metang's Metal Maker): no counters.
    let metal = energy(EnergyType::Metal);
    let mut s = curse(1);
    s.players[0].bench = vec![InPlay::new(print("TEF", "114"), 0)];
    s.players[0].deck = vec![metal];
    let mut game = Game::from_state(s, 1);
    game.step(&use_ability(Slot::Bench(0))).unwrap();
    game.step(&Action::ChooseCard(metal)).unwrap();
    game.step(&mine_slot(Slot::Bench(0))).unwrap();
    assert_eq!(game.state.players[0].bench[0].energy, vec![metal]);
    assert!(logged(&game, EventKind::Counters).is_empty());
    // Battle Cage (PFL 85) keeps the counters off a Benched Pokémon.
    let mut s = curse(1);
    s.stadium = Some((print("PFL", "85"), 1));
    s.players[0].bench = vec![InPlay::new(froakie(), 0)];
    s.players[0].hand = vec![water()];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::AttachEnergy {
        card: water(),
        target: Slot::Bench(0),
    })
    .unwrap();
    assert_eq!(damage_on(&game, 0, Slot::Bench(0)), 0);
    // The counters Knock Out after the action: Gengar ex's owner takes a Prize card.
    let mut s = curse(1);
    s.players[0].active.as_mut().unwrap().damage = 60;
    s.players[0].bench = vec![InPlay::new(froakie(), 0)];
    s.players[0].hand = vec![water()];
    let mut game = Game::from_state(s, 1);
    game.step(&attach_water).unwrap();
    assert!(game.state.players[0].active.is_none());
    assert_eq!(game.state.players[1].prizes.len(), 5);
    assert_eq!(game.legal_actions(), vec![mine_slot(Slot::Bench(0))]);
}

#[test]
fn gnawing_curse_knock_out_with_an_on_attach_draw_promotes_once() {
    // Enriching Energy draws 4 at once: its frame ends and resolves the Knock Out first.
    let enriching = print("SSP", "191");
    let mut s = ability_base();
    s.players[1].bench = vec![InPlay::new(gnawing_gengar(), 0)];
    s.players[1].prizes = vec![water(); 6];
    s.players[0].active.as_mut().unwrap().damage = 60;
    s.players[0].bench = vec![InPlay::new(froakie(), 0)];
    s.players[0].hand = vec![enriching];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::AttachEnergy {
        card: enriching,
        target: Slot::Active,
    })
    .unwrap();
    let promote = Pending {
        player: 0,
        decision: Decision::PromoteActive,
    };
    assert_eq!(game.state.pending, vec![promote]);
    assert_eq!(game.state.players[1].prizes.len(), 5);
    game.step(&mine_slot(Slot::Bench(0))).unwrap();
    let me = &game.state.players[0];
    assert_eq!(me.active.as_ref().unwrap().top_card(), froakie());
    assert!(me.bench.is_empty());
    assert_eq!(
        sorted(me.discard.clone()),
        sorted(vec![charmander(), enriching])
    );
    assert_eq!(me.hand.len(), 4);
    assert!(in_main(&game));
}

#[test]
fn restricted_activation_needs_ten_cards() {
    let golurk = with_energy(print("DLR", "47"), &[EnergyType::Psychic; 2]);
    let mut s = setup(golurk, InPlay::new(charmander(), 0));
    s.players[0].hand = vec![water(); 9];
    let game = Game::from_state(s.clone(), 1);
    assert!(!game.legal_actions().contains(&Action::Attack(0)));
    let why = game.attack_blockers(0)[0].1.clone().unwrap();
    assert!(why.contains("cards in hand"), "{why}");
    // 10 cards: it attacks.
    s.players[0].hand.push(water());
    let game = Game::from_state(s.clone(), 1);
    assert!(game.legal_actions().contains(&Action::Attack(0)));
    assert_eq!(game.attack_blockers(0)[0].1, None);
    // Its Ability off (the opponent's Active Flutter Mane): it attacks with 9.
    s.players[0].hand.pop();
    s.players[1].active = Some(InPlay::new(flutter_mane(), 0));
    let game = Game::from_state(s, 1);
    assert!(game.legal_actions().contains(&Action::Attack(0)));
}

#[test]
fn mortal_shuriken_places_six_counters() {
    let greninja = print("CRI", "22");
    let fire = energy(EnergyType::Fire);
    let mut s = ability_base();
    s.players[0].active = Some(InPlay::new(greninja, 0));
    s.players[0].hand = vec![fire, water(), water()];
    s.players[1].bench = vec![InPlay::new(froakie(), 0)];
    let mut game = Game::from_state(s.clone(), 1);
    game.step(&use_ability(Slot::Active)).unwrap();
    // The cost: a Basic Water Energy from the hand.
    assert_eq!(options(&game), (vec![water()], false));
    game.step(&Action::ChooseCard(water())).unwrap();
    // Then 1 of the opponent's Pokémon.
    assert_eq!(
        game.legal_actions(),
        vec![
            choose_slot(Side::Theirs, Slot::Active),
            choose_slot(Side::Theirs, Slot::Bench(0))
        ]
    );
    game.step(&choose_slot(Side::Theirs, Slot::Active)).unwrap();
    assert!(in_main(&game));
    assert_eq!(damage_on(&game, 1, Slot::Active), 60);
    assert_eq!(
        logged(&game, EventKind::Counters),
        vec![(1, Some(charmander()), 60)]
    );
    let me = &game.state.players[0];
    assert_eq!(me.discard, vec![water()]);
    assert_eq!(sorted(me.hand.clone()), sorted(vec![fire, water()]));
    // Once per turn.
    assert!(!can_use(&game, Slot::Active));
    // On the Bench: not offered.
    let mut benched = s.clone();
    benched.players[0].active = Some(InPlay::new(charmander(), 0));
    benched.players[0].bench = vec![InPlay::new(greninja, 0)];
    assert!(!can_use(&Game::from_state(benched, 1), Slot::Bench(0)));
    // No Basic Water Energy in the hand: not offered.
    let mut dry = s;
    dry.players[0].hand = vec![fire];
    assert!(!can_use(&Game::from_state(dry, 1), Slot::Active));
}

fn jellicent_ex() -> CardId {
    print("WHT", "45")
}

fn shuckle() -> CardId {
    print("MEG", "11")
}

#[test]
fn oceanic_curse_locks_items_and_tools() {
    let (ultra_ball, helmet, boss, cover) = (
        print("MEG", "131"),
        print("TWM", "158"),
        print("MEG", "114"),
        print("SCR", "129"),
    );
    let cage = print("PFL", "85");
    let board = |opp_active: CardId, opp_bench: Vec<InPlay>| {
        let mut s = ability_base();
        s.players[0].hand = vec![ultra_ball, helmet, boss, cover, cage, water(), water()];
        s.players[1].active = Some(InPlay::new(opp_active, 0));
        s.players[1].bench = opp_bench;
        Game::from_state(s, 1)
    };
    let tool = Action::AttachTool {
        card: helmet,
        target: Slot::Active,
    };
    let playable = |game: &Game| {
        let acts = game.legal_actions();
        [
            acts.contains(&Action::PlayTrainer(ultra_ball)),
            acts.contains(&tool),
            acts.contains(&Action::PlayBasic(cover)),
            acts.contains(&Action::PlayTrainer(boss)),
            acts.contains(&Action::PlayTrainer(cage)),
        ]
    };
    let bench = || vec![InPlay::new(froakie(), 0)];
    // Without the Ability everything is playable: Item, Tool, fossil, Supporter, Stadium.
    assert_eq!(playable(&board(charmander(), bench())), [true; 5]);
    // Jellicent ex in the Active Spot: no Item (fossils too), no Tool; Supporter and Stadium yes.
    let game = board(jellicent_ex(), bench());
    assert_eq!(playable(&game), [false, false, false, true, true]);
    // On the Bench: no lock.
    let game = board(charmander(), vec![InPlay::new(jellicent_ex(), 0)]);
    assert_eq!(playable(&game), [true; 5]);
    // Its Ability off (Flutter Mane's Midnight Fluttering on the opposing Active): no lock.
    let mut game = board(jellicent_ex(), bench());
    game.state.players[0].active = Some(InPlay::new(flutter_mane(), 0));
    assert_eq!(playable(&game), [true; 5]);
    // It only locks the opponent: their own Jellicent ex does not stop them.
    let mut s = ability_base();
    s.players[0].active = Some(InPlay::new(jellicent_ex(), 0));
    s.players[0].hand = vec![ultra_ball, water(), water()];
    let game = Game::from_state(s, 1);
    assert!(
        game.legal_actions()
            .contains(&Action::PlayTrainer(ultra_ball))
    );
}

#[test]
fn fermented_juice_heals_thirty() {
    let grass = energy(EnergyType::Grass);
    let board = |energy: Vec<CardId>, damage: u16| {
        let mut s = ability_base();
        let mut mon = InPlay::new(shuckle(), 0);
        mon.energy = energy;
        s.players[0].active = Some(mon);
        let mut hurt = InPlay::new(froakie(), 0);
        hurt.damage = damage;
        s.players[0].bench = vec![hurt];
        Game::from_state(s, 1)
    };
    let mut game = board(vec![grass], 50);
    assert!(can_use(&game, Slot::Active));
    game.step(&use_ability(Slot::Active)).unwrap();
    // Only a damaged Pokémon of mine.
    assert_eq!(game.legal_actions(), vec![mine_slot(Slot::Bench(0))]);
    game.step(&mine_slot(Slot::Bench(0))).unwrap();
    assert!(in_main(&game));
    assert_eq!(damage_on(&game, 0, Slot::Bench(0)), 20);
    // Once per turn.
    assert!(!can_use(&game, Slot::Active));
    // Without a Grass Energy: not offered.
    assert!(!can_use(&board(vec![water()], 50), Slot::Active));
    // Nothing damaged: not offered.
    assert!(!can_use(&board(vec![grass], 0), Slot::Active));
}

fn ludicolo() -> CardId {
    print("PFL", "7")
}

fn mega_heracross() -> CardId {
    print("PFL", "4")
}

fn silvally() -> CardId {
    print("PBL", "70")
}

fn judge() -> CardId {
    print("SVI", "176")
}

fn heliolisk() -> CardId {
    print("ASC", "64")
}

fn canari() -> CardId {
    print("ASC", "185")
}

fn crobat() -> CardId {
    print("SFA", "29")
}

fn janines_secret_art() -> CardId {
    print("SFA", "59")
}

fn magneton() -> CardId {
    print("SSP", "59")
}

fn magnemite() -> CardId {
    print("SSP", "58")
}

fn florges() -> CardId {
    print("TWM", "88")
}

fn shuppet() -> CardId {
    print("PBL", "33")
}

fn swadloon() -> CardId {
    print("WHT", "2")
}

fn alcremie_ex() -> CardId {
    print("JTG", "75")
}

fn blissey_ex() -> CardId {
    print("TWM", "134")
}

fn samurott() -> CardId {
    print("WHT", "23")
}

fn pawmot() -> CardId {
    print("DLR", "39")
}

fn lightning() -> CardId {
    energy(EnergyType::Lightning)
}

#[test]
fn ludicolo_heals_sixty_only_with_a_grass_mega_ex_in_play() {
    let mut s = ability_base();
    s.players[0].bench.push(InPlay::new(ludicolo(), 0));
    s.players[0].active.as_mut().unwrap().damage = 80;
    // No Grass Mega Evolution Pokémon ex: not offered.
    assert!(!can_use(&Game::from_state(s.clone(), 1), Slot::Bench(0)));
    s.players[0].bench.push(InPlay::new(mega_heracross(), 0));
    let mut game = Game::from_state(s.clone(), 1);
    assert!(can_use(&game, Slot::Bench(0)));
    game.step(&use_ability(Slot::Bench(0))).unwrap();
    // Only a damaged Pokémon can be healed.
    assert_eq!(
        game.legal_actions(),
        vec![choose_slot(Side::Mine, Slot::Active)]
    );
    game.step(&mine_slot(Slot::Active)).unwrap();
    assert!(in_main(&game));
    assert_eq!(damage_on(&game, 0, Slot::Active), 20);
    assert_eq!(
        logged(&game, EventKind::Heal),
        vec![(0, Some(charmander()), 60)]
    );
    // Once per turn.
    assert!(!can_use(&game, Slot::Bench(0)));
    // Nothing damaged: not offered.
    s.players[0].active.as_mut().unwrap().damage = 0;
    assert!(!can_use(&Game::from_state(s, 1), Slot::Bench(0)));
}

#[test]
fn silvally_finds_a_supporter_only_with_an_empty_hand() {
    let board = |hand: Vec<CardId>, deck: Vec<CardId>| {
        let mut s = ability_base();
        s.players[0].bench.push(InPlay::new(silvally(), 0));
        s.players[0].hand = hand;
        s.players[0].deck = deck;
        Game::from_state(s, 1)
    };
    let deck = vec![water(), lillie(), judge(), charmander()];
    // A card in hand: not offered. An empty deck: not offered.
    assert!(!can_use(
        &board(vec![water()], deck.clone()),
        Slot::Bench(0)
    ));
    assert!(!can_use(&board(vec![], vec![]), Slot::Bench(0)));

    let mut game = board(vec![], deck);
    assert!(can_use(&game, Slot::Bench(0)));
    game.step(&use_ability(Slot::Bench(0))).unwrap();
    assert_eq!(options(&game), (sorted(vec![lillie(), judge()]), true));
    game.step(&Action::ChooseCard(judge())).unwrap();
    assert!(in_main(&game));
    let me = &game.state.players[0];
    assert_eq!(me.hand, vec![judge()]);
    assert_eq!(
        sorted(me.deck.clone()),
        sorted(vec![water(), lillie(), charmander()])
    );
    // "Reveal": the card found is public.
    assert_eq!(
        logged(&game, EventKind::Reveal),
        vec![(0, Some(judge()), 0)]
    );
    assert_eq!(logged(&game, EventKind::Shuffle).len(), 1);
    assert!(!can_use(&game, Slot::Bench(0)));
}

#[test]
fn heliolisk_attaches_lightning_to_itself_after_canari() {
    let board = |supporter: Option<CardId>| {
        let mut s = ability_base();
        s.players[0].bench.push(InPlay::new(heliolisk(), 0));
        s.players[0].deck = vec![water(), lightning(), lightning(), lightning()];
        s.flags.supporter = supporter;
        Game::from_state(s, 1)
    };
    // No Supporter, or another one, played this turn: not offered.
    assert!(!can_use(&board(None), Slot::Bench(0)));
    assert!(!can_use(&board(Some(janines_secret_art())), Slot::Bench(0)));

    let mut game = board(Some(canari()));
    game.step(&use_ability(Slot::Bench(0))).unwrap();
    assert_eq!(
        game.legal_actions(),
        vec![Action::ChooseCard(lightning()), Action::Done]
    );
    game.step(&Action::ChooseCard(lightning())).unwrap();
    game.step(&Action::ChooseCard(lightning())).unwrap();
    // Up to 2, all on Heliolisk: not on the Active.
    assert!(in_main(&game));
    let me = &game.state.players[0];
    assert_eq!(me.bench[0].energy, vec![lightning(); 2]);
    assert!(me.active.as_ref().unwrap().energy.is_empty());
    assert_eq!(sorted(me.deck.clone()), sorted(vec![water(), lightning()]));
    assert_eq!(logged(&game, EventKind::Shuffle).len(), 1);
    assert!(!can_use(&game, Slot::Bench(0)));

    // Fewer with Done.
    let mut game = board(Some(canari()));
    game.step(&use_ability(Slot::Bench(0))).unwrap();
    game.step(&Action::Done).unwrap();
    assert!(game.state.players[0].bench[0].energy.is_empty());
}

#[test]
fn crobat_draws_to_eight_after_janines_secret_art() {
    let board = |supporter: Option<CardId>| {
        let mut s = ability_base();
        s.players[0].bench.push(InPlay::new(crobat(), 0));
        s.players[0].hand = vec![water(); 3];
        s.flags.supporter = supporter;
        Game::from_state(s, 1)
    };
    assert!(!can_use(&board(None), Slot::Bench(0)));
    assert!(!can_use(&board(Some(canari())), Slot::Bench(0)));

    let mut game = board(Some(janines_secret_art()));
    game.step(&use_ability(Slot::Bench(0))).unwrap();
    assert!(in_main(&game));
    let me = &game.state.players[0];
    assert_eq!((me.hand.len(), me.deck.len()), (8, 5));
    assert!(!can_use(&game, Slot::Bench(0)));

    // Nothing to draw: 8 cards in hand, or an empty deck
    // (https://compendium.pokegym.net/ruling/2343/).
    let mut game = board(Some(janines_secret_art()));
    game.state.players[0].hand = vec![water(); 8];
    assert!(!can_use(&game, Slot::Bench(0)));
    let mut game = board(Some(janines_secret_art()));
    game.state.players[0].deck.clear();
    assert!(!can_use(&game, Slot::Bench(0)));
}

#[test]
fn magneton_attaches_three_basic_energy_to_lightning_pokemon_then_knocks_itself_out() {
    let fire = energy(EnergyType::Fire);
    let board = |discard: Vec<CardId>| {
        let mut s = ability_base();
        s.players[0].bench = vec![
            InPlay::new(magneton(), 0),
            InPlay::new(magnemite(), 0),
            InPlay::new(froakie(), 0),
        ];
        s.players[0].discard = discard;
        s.players[1].prizes = vec![water(); 6];
        Game::from_state(s, 1)
    };
    // No Basic Energy card in the discard pile: not offered.
    assert!(!can_use(&board(vec![charmander()]), Slot::Bench(0)));

    let mut game = board(vec![water(), water(), fire, charmander()]);
    game.step(&use_ability(Slot::Bench(0))).unwrap();
    // At least 1: no Done yet. Only Basic Energy cards.
    assert_eq!(options(&game), (sorted(vec![water(), fire]), false));
    game.step(&Action::ChooseCard(water())).unwrap();
    // Only my Lightning Pokémon: Magneton and Magnemite, not the Active or Froakie.
    assert_eq!(
        game.legal_actions(),
        vec![mine_slot(Slot::Bench(0)), mine_slot(Slot::Bench(1))]
    );
    game.step(&mine_slot(Slot::Bench(1))).unwrap();
    assert_eq!(options(&game), (sorted(vec![water(), fire]), true));
    game.step(&Action::ChooseCard(fire)).unwrap();
    game.step(&mine_slot(Slot::Bench(1))).unwrap();
    game.step(&Action::Done).unwrap();

    // Magneton is Knocked Out by an effect: one Prize card for the opponent; Magnemite keeps them.
    assert!(in_main(&game));
    let me = &game.state.players[0];
    assert_eq!(me.bench.len(), 2);
    assert_eq!(me.bench[0].top_card(), magnemite());
    assert_eq!(me.bench[0].energy, vec![water(), fire]);
    assert!(me.discard.contains(&magneton()));
    assert_eq!(game.state.players[1].prizes.len(), 5);
    assert_eq!(me.discard.iter().filter(|&&c| c == water()).count(), 1);
}

#[test]
fn florges_gusts_and_confuses_the_new_active_on_heads() {
    let board = |bench: Vec<InPlay>| {
        let mut s = ability_base();
        s.players[0].bench.push(InPlay::new(florges(), 0));
        s.players[1].bench = bench;
        s
    };
    // No Benched Pokémon to switch in: not offered.
    assert!(!can_use(
        &Game::from_state(board(vec![]), 1),
        Slot::Bench(0)
    ));

    let s = board(vec![
        InPlay::new(froakie(), 0),
        InPlay::new(kangaskhan(), 0),
    ]);
    let tails = coin_seed(&s, &use_ability(Slot::Bench(0)), false);
    let mut game = Game::from_state(s.clone(), tails);
    game.step(&use_ability(Slot::Bench(0))).unwrap();
    assert!(in_main(&game));
    assert_eq!(
        game.state.players[1].active.as_ref().unwrap().top_card(),
        charmander()
    );
    assert!(!can_use(&game, Slot::Bench(0)));

    let heads = coin_seed(&s, &use_ability(Slot::Bench(0)), true);
    let mut game = Game::from_state(s.clone(), heads);
    game.step(&use_ability(Slot::Bench(0))).unwrap();
    assert_eq!(
        game.legal_actions(),
        vec![
            choose_slot(Side::Theirs, Slot::Bench(0)),
            choose_slot(Side::Theirs, Slot::Bench(1)),
        ]
    );
    game.step(&choose_slot(Side::Theirs, Slot::Bench(1)))
        .unwrap();
    assert!(in_main(&game));
    let opp = &game.state.players[1];
    let new_active = opp.active.as_ref().unwrap();
    assert_eq!(new_active.top_card(), kangaskhan());
    assert_eq!(new_active.rotation, Some(Rotation::Confused));
    // The Pokémon that went to the Bench is not Confused.
    assert_eq!(opp.bench[1].top_card(), charmander());
    assert_eq!(opp.bench[1].rotation, None);

    // An Active that effects of Abilities can't reach (Shuppet) doesn't stop the gust, an effect
    // on the Benched Pokémon; the new Active is Confused, Shuppet is not.
    let mut s = s;
    s.players[1].active = Some(InPlay::new(shuppet(), 0));
    let mut game = Game::from_state(s, heads);
    game.step(&use_ability(Slot::Bench(0))).unwrap();
    game.step(&choose_slot(Side::Theirs, Slot::Bench(1)))
        .unwrap();
    assert!(in_main(&game));
    let opp = &game.state.players[1];
    assert_eq!(opp.active.as_ref().unwrap().top_card(), kangaskhan());
    assert_eq!(
        opp.active.as_ref().unwrap().rotation,
        Some(Rotation::Confused)
    );
    assert_eq!(opp.bench[1].top_card(), shuppet());
    assert_eq!(opp.bench[1].rotation, None);

    // Their only Benched Pokémon is out of reach of Abilities (Mega Clefable ex): another effect
    // blocks the gust, so the Ability is still used (https://compendium.pokegym.net/ruling/2393/);
    // on heads nothing is switched in, no one is Confused, and it counts as used.
    let s = board(vec![InPlay::new(print("POR", "31"), 0)]);
    let heads = coin_seed(&s, &use_ability(Slot::Bench(0)), true);
    let mut game = Game::from_state(s, heads);
    game.step(&use_ability(Slot::Bench(0))).unwrap();
    assert!(in_main(&game));
    assert_eq!(logged(&game, EventKind::CoinFlip).len(), 1);
    assert!(logged(&game, EventKind::Switch).is_empty());
    let active = game.state.players[1].active.as_ref().unwrap();
    assert_eq!(active.top_card(), charmander());
    assert_eq!(active.rotation, None);
    assert!(!can_use(&game, Slot::Bench(0)));
}

#[test]
fn swadloon_heals_twenty_from_the_active() {
    let board = |active: u16, bench: u16| {
        let mut s = ability_base();
        s.players[0].active.as_mut().unwrap().damage = active;
        let mut hurt = InPlay::new(froakie(), 0);
        hurt.damage = bench;
        s.players[0].bench = vec![InPlay::new(swadloon(), 0), hurt];
        Game::from_state(s, 1)
    };
    let mut game = board(50, 30);
    game.step(&use_ability(Slot::Bench(0))).unwrap();
    // No choice: the Active is healed, the Bench is not.
    assert!(in_main(&game));
    assert_eq!(damage_on(&game, 0, Slot::Active), 30);
    assert_eq!(damage_on(&game, 0, Slot::Bench(1)), 30);
    assert_eq!(
        logged(&game, EventKind::Heal),
        vec![(0, Some(charmander()), 20)]
    );
    assert!(!can_use(&game, Slot::Bench(0)));
    // Less damage than 20: all of it. A damaged Bench does not count: not offered.
    let mut game = board(10, 30);
    game.step(&use_ability(Slot::Bench(0))).unwrap();
    assert_eq!(damage_on(&game, 0, Slot::Active), 0);
    assert!(!can_use(&board(0, 30), Slot::Bench(0)));
}

#[test]
fn alcremie_ex_heals_thirty_from_one_pokemon() {
    let board = |active: u16, bench: u16| {
        let mut s = ability_base();
        s.players[0].active.as_mut().unwrap().damage = active;
        let mut hurt = InPlay::new(froakie(), 0);
        hurt.damage = bench;
        s.players[0].bench = vec![InPlay::new(alcremie_ex(), 0), hurt];
        Game::from_state(s, 1)
    };
    let mut game = board(20, 50);
    game.step(&use_ability(Slot::Bench(0))).unwrap();
    assert_eq!(
        game.legal_actions(),
        vec![mine_slot(Slot::Active), mine_slot(Slot::Bench(1))]
    );
    game.step(&mine_slot(Slot::Bench(1))).unwrap();
    assert!(in_main(&game));
    assert_eq!(damage_on(&game, 0, Slot::Bench(1)), 20);
    assert_eq!(damage_on(&game, 0, Slot::Active), 20);
    assert!(!can_use(&game, Slot::Bench(0)));
    // Nothing damaged: not offered.
    assert!(!can_use(&board(0, 0), Slot::Bench(0)));
}

#[test]
fn blissey_ex_moves_a_basic_energy_to_another_pokemon() {
    let fire = energy(EnergyType::Fire);
    let board = |active: Vec<CardId>| {
        let mut s = ability_base();
        s.players[0].active.as_mut().unwrap().energy = active;
        s.players[0].bench = vec![InPlay::new(blissey_ex(), 0), InPlay::new(froakie(), 0)];
        Game::from_state(s, 1)
    };
    // No Basic Energy on any Pokémon: not offered.
    assert!(!can_use(&board(vec![]), Slot::Bench(0)));
    // Blissey ex alone has nobody to move it to: not offered.
    let mut s = ability_base();
    let mut alone = InPlay::new(blissey_ex(), 0);
    alone.energy = vec![water()];
    s.players[0].active = Some(alone);
    assert!(!can_use(&Game::from_state(s, 1), Slot::Active));

    let mut game = board(vec![water(), fire]);
    game.step(&use_ability(Slot::Bench(0))).unwrap();
    game.step(&mine_slot(Slot::Active)).unwrap();
    game.step(&Action::ChooseCard(water())).unwrap();
    game.step(&mine_slot(Slot::Bench(1))).unwrap();
    assert!(in_main(&game));
    let me = &game.state.players[0];
    assert_eq!(me.active.as_ref().unwrap().energy, vec![fire]);
    assert_eq!(me.bench[1].energy, vec![water()]);
    // Once per turn, even with Energy left to move.
    assert!(!can_use(&game, Slot::Bench(0)));
}

#[test]
fn samurott_switches_both_active_pokemon() {
    let board = |mine_bench: bool, theirs_bench: bool| {
        let mut s = ability_base();
        s.players[0].bench = vec![InPlay::new(samurott(), 0)];
        if mine_bench {
            s.players[0].bench.push(InPlay::new(froakie(), 0));
        }
        if theirs_bench {
            s.players[1].bench = vec![InPlay::new(froakie(), 0), InPlay::new(kangaskhan(), 0)];
        }
        Game::from_state(s, 1)
    };
    // Samurott alone: nothing to switch with, not offered.
    let mut s = ability_base();
    s.players[0].active = Some(InPlay::new(samurott(), 0));
    s.players[1].bench = vec![InPlay::new(froakie(), 0)];
    assert!(!can_use(&Game::from_state(s, 1), Slot::Active));

    let mut game = board(true, true);
    game.step(&use_ability(Slot::Bench(0))).unwrap();
    // I may pick Samurott too (any Benched Pokémon).
    assert_eq!(
        game.legal_actions(),
        vec![mine_slot(Slot::Bench(0)), mine_slot(Slot::Bench(1))]
    );
    game.step(&mine_slot(Slot::Bench(1))).unwrap();
    assert_eq!(
        game.state.players[0].active.as_ref().unwrap().top_card(),
        froakie()
    );
    // Then my opponent chooses their new Active.
    assert_eq!(game.decision_player(), 1);
    let theirs_bench = |i| mine_slot(Slot::Bench(i));
    assert_eq!(game.legal_actions(), vec![theirs_bench(0), theirs_bench(1)]);
    game.step(&theirs_bench(1)).unwrap();
    assert!(in_main(&game));
    assert_eq!(game.state.current, 0);
    let opp = &game.state.players[1];
    assert_eq!(opp.active.as_ref().unwrap().top_card(), kangaskhan());
    assert_eq!(opp.bench[1].top_card(), charmander());
    assert!(!can_use(&game, Slot::Bench(0)));

    // No Benched Pokémon on their side: only mine is switched.
    let mut game = board(true, false);
    game.step(&use_ability(Slot::Bench(0))).unwrap();
    game.step(&mine_slot(Slot::Bench(1))).unwrap();
    assert!(in_main(&game));
    assert_eq!(
        game.state.players[0].active.as_ref().unwrap().top_card(),
        froakie()
    );
    assert_eq!(
        game.state.players[1].active.as_ref().unwrap().top_card(),
        charmander()
    );
}

#[test]
fn pawmot_attaches_lightning_from_the_discard_pile() {
    let board = |discard: Vec<CardId>| {
        let mut s = ability_base();
        s.players[0].bench = vec![InPlay::new(pawmot(), 0)];
        s.players[0].discard = discard;
        Game::from_state(s, 1)
    };
    // Only Basic Lightning Energy counts.
    assert!(!can_use(&board(vec![water()]), Slot::Bench(0)));
    let mut game = board(vec![water(), lightning(), lightning()]);
    game.step(&use_ability(Slot::Bench(0))).unwrap();
    assert_eq!(game.legal_actions(), vec![Action::ChooseCard(lightning())]);
    game.step(&Action::ChooseCard(lightning())).unwrap();
    assert_eq!(
        game.legal_actions(),
        vec![mine_slot(Slot::Active), mine_slot(Slot::Bench(0))]
    );
    game.step(&mine_slot(Slot::Active)).unwrap();
    assert!(in_main(&game));
    let me = &game.state.players[0];
    assert_eq!(me.active.as_ref().unwrap().energy, vec![lightning()]);
    assert_eq!(me.discard, vec![water(), lightning()]);
    // One card, once per turn.
    assert!(!can_use(&game, Slot::Bench(0)));
}

fn dustox() -> CardId {
    print("ASC", "15")
}

fn nidoqueen() -> CardId {
    print("DLR", "57")
}

fn nidorina() -> CardId {
    print("30C", "88")
}

fn vileplume_ex() -> CardId {
    print("ASC", "3")
}

fn arboliva() -> CardId {
    print("DLR", "17")
}

fn mega_dragonite_ex() -> CardId {
    print("ASC", "152")
}

fn durant_ex() -> CardId {
    print("SSP", "4")
}

fn indeedee() -> CardId {
    print("SSP", "93")
}

fn meowstic() -> CardId {
    print("SSP", "85")
}

fn chill_teaser_toy() -> CardId {
    print("SSP", "166")
}

#[test]
fn boisterous_wind_puts_an_energy_of_their_active_into_their_hand_on_heads() {
    let fire = energy(EnergyType::Fire);
    let mut s = ability_base();
    s.players[0].bench = vec![InPlay::new(dustox(), 0)];
    // No Energy on any of their Pokémon: not offered.
    assert!(!can_use(&Game::from_state(s.clone(), 1), Slot::Bench(0)));
    // Energy only on their Bench: their Active has none to put into their hand, so not offered.
    let mut benched = s.clone();
    benched.players[1].bench = vec![with_energy(froakie(), &[EnergyType::Water])];
    assert!(!can_use(&Game::from_state(benched, 1), Slot::Bench(0)));
    s.players[1].active.as_mut().unwrap().energy = vec![water(), fire];

    let heads = coin_seed(&s, &use_ability(Slot::Bench(0)), true);
    let mut game = Game::from_state(s.clone(), heads);
    game.step(&use_ability(Slot::Bench(0))).unwrap();
    assert_eq!(
        options(&game),
        (sorted(vec![water(), fire]), false),
        "I choose which Energy goes"
    );
    game.step(&Action::ChooseCard(fire)).unwrap();
    assert!(in_main(&game));
    let opp = &game.state.players[1];
    assert_eq!(opp.active.as_ref().unwrap().energy, vec![water()]);
    assert_eq!(opp.hand, vec![fire]);
    assert_eq!(logged(&game, EventKind::ToHand), vec![(1, Some(fire), 0)]);
    assert!(!can_use(&game, Slot::Bench(0)));

    // Tails: the coin ends it, and the use is spent.
    let tails = coin_seed(&s, &use_ability(Slot::Bench(0)), false);
    let mut game = Game::from_state(s.clone(), tails);
    game.step(&use_ability(Slot::Bench(0))).unwrap();
    assert!(in_main(&game));
    assert_eq!(
        game.state.players[1].active.as_ref().unwrap().energy.len(),
        2
    );
    assert!(game.state.players[1].hand.is_empty());
    assert!(!can_use(&game, Slot::Bench(0)));

    // An Active that effects of Abilities can't reach (Shuppet): the Energy stays.
    let mut shielded = s;
    let mut shuppet = InPlay::new(shuppet(), 0);
    shuppet.energy = vec![water()];
    shielded.players[1].active = Some(shuppet);
    let mut game = Game::from_state(shielded, heads);
    game.step(&use_ability(Slot::Bench(0))).unwrap();
    assert!(in_main(&game));
    assert_eq!(
        game.state.players[1].active.as_ref().unwrap().energy.len(),
        1
    );
    assert!(game.state.players[1].hand.is_empty());
}

#[test]
fn maternal_call_flips_then_switches_in_a_benched_pokemon() {
    let mut s = ability_base();
    s.players[0].bench = vec![InPlay::new(nidoqueen(), 0)];
    // No Benched Pokémon on their side: not offered.
    assert!(!can_use(&Game::from_state(s.clone(), 1), Slot::Bench(0)));
    s.players[1].bench = vec![InPlay::new(froakie(), 0), InPlay::new(kangaskhan(), 0)];

    let heads = coin_seed(&s, &use_ability(Slot::Bench(0)), true);
    let mut game = Game::from_state(s.clone(), heads);
    game.step(&use_ability(Slot::Bench(0))).unwrap();
    assert_eq!(
        game.legal_actions(),
        vec![
            choose_slot(Side::Theirs, Slot::Bench(0)),
            choose_slot(Side::Theirs, Slot::Bench(1)),
        ]
    );
    game.step(&choose_slot(Side::Theirs, Slot::Bench(1)))
        .unwrap();
    assert!(in_main(&game));
    let opp = &game.state.players[1];
    assert_eq!(opp.active.as_ref().unwrap().top_card(), kangaskhan());
    assert_eq!(opp.bench[1].top_card(), charmander());
    assert!(!can_use(&game, Slot::Bench(0)));

    // Tails: nothing moves, and the use is spent.
    let tails = coin_seed(&s, &use_ability(Slot::Bench(0)), false);
    let mut game = Game::from_state(s, tails);
    game.step(&use_ability(Slot::Bench(0))).unwrap();
    assert!(in_main(&game));
    let opp = &game.state.players[1];
    assert_eq!(opp.active.as_ref().unwrap().top_card(), charmander());
    assert!(!can_use(&game, Slot::Bench(0)));
}

#[test]
fn nidorina_heals_thirty_from_one_pokemon() {
    let board = |active: u16, bench: u16| {
        let mut s = ability_base();
        s.players[0].active.as_mut().unwrap().damage = active;
        let mut hurt = InPlay::new(froakie(), 0);
        hurt.damage = bench;
        s.players[0].bench = vec![InPlay::new(nidorina(), 0), hurt];
        Game::from_state(s, 1)
    };
    let mut game = board(20, 50);
    game.step(&use_ability(Slot::Bench(0))).unwrap();
    assert_eq!(
        game.legal_actions(),
        vec![mine_slot(Slot::Active), mine_slot(Slot::Bench(1))]
    );
    game.step(&mine_slot(Slot::Bench(1))).unwrap();
    assert!(in_main(&game));
    assert_eq!(damage_on(&game, 0, Slot::Bench(1)), 20);
    assert_eq!(damage_on(&game, 0, Slot::Active), 20);
    assert_eq!(
        logged(&game, EventKind::Heal),
        vec![(0, Some(froakie()), 30)]
    );
    assert!(!can_use(&game, Slot::Bench(0)));
    // Nothing damaged: not offered.
    assert!(!can_use(&board(0, 0), Slot::Bench(0)));
}

#[test]
fn lovely_fragrance_heals_thirty_from_each_pokemon() {
    let board = |active: u16, bench: u16| {
        let mut s = ability_base();
        s.players[0].active.as_mut().unwrap().damage = active;
        let mut hurt = InPlay::new(froakie(), 0);
        hurt.damage = bench;
        s.players[0].bench = vec![InPlay::new(vileplume_ex(), 0), hurt];
        Game::from_state(s, 1)
    };
    let mut game = board(50, 20);
    game.step(&use_ability(Slot::Bench(0))).unwrap();
    // No choice: every damaged Pokémon is healed, down to 0 at the lowest.
    assert!(in_main(&game));
    assert_eq!(damage_on(&game, 0, Slot::Active), 20);
    assert_eq!(damage_on(&game, 0, Slot::Bench(1)), 0);
    assert_eq!(logged(&game, EventKind::Heal).len(), 2);
    assert!(!can_use(&game, Slot::Bench(0)));
    // Nothing damaged: not offered.
    assert!(!can_use(&board(0, 0), Slot::Bench(0)));
}

#[test]
fn slippery_oil_switches_out_their_active_and_they_choose_the_new_one() {
    let board = |bench: Vec<CardId>| {
        let mut s = ability_base();
        s.players[0].bench = vec![InPlay::new(arboliva(), 0)];
        s.players[1].bench = bench.into_iter().map(|c| InPlay::new(c, 0)).collect();
        Game::from_state(s, 1)
    };
    // No Benched Pokémon on their side: not offered.
    assert!(!can_use(&board(vec![]), Slot::Bench(0)));
    let mut game = board(vec![froakie(), kangaskhan()]);
    game.step(&use_ability(Slot::Bench(0))).unwrap();
    // Their choice, not mine.
    assert_eq!(game.decision_player(), 1);
    assert_eq!(
        game.legal_actions(),
        vec![mine_slot(Slot::Bench(0)), mine_slot(Slot::Bench(1))]
    );
    game.step(&mine_slot(Slot::Bench(1))).unwrap();
    assert!(in_main(&game));
    assert_eq!(game.state.current, 0);
    let opp = &game.state.players[1];
    assert_eq!(opp.active.as_ref().unwrap().top_card(), kangaskhan());
    assert_eq!(opp.bench[1].top_card(), charmander());
    assert!(!can_use(&game, Slot::Bench(0)));
}

#[test]
fn sky_transport_switches_my_active_with_a_benched_pokemon() {
    let board = |bench: Vec<InPlay>| {
        let mut s = ability_base();
        s.players[0].bench = bench;
        Game::from_state(s, 1)
    };
    // Mega Dragonite ex alone in the Active Spot: nothing to switch with, not offered.
    let mut s = ability_base();
    s.players[0].active = Some(InPlay::new(mega_dragonite_ex(), 0));
    assert!(!can_use(&Game::from_state(s, 1), Slot::Active));

    let mut game = board(vec![
        InPlay::new(mega_dragonite_ex(), 0),
        InPlay::new(froakie(), 0),
    ]);
    game.step(&use_ability(Slot::Bench(0))).unwrap();
    assert_eq!(
        game.legal_actions(),
        vec![mine_slot(Slot::Bench(0)), mine_slot(Slot::Bench(1))]
    );
    game.step(&mine_slot(Slot::Bench(1))).unwrap();
    assert!(in_main(&game));
    let me = &game.state.players[0];
    assert_eq!(me.active.as_ref().unwrap().top_card(), froakie());
    assert_eq!(me.bench[1].top_card(), charmander());
    assert_eq!(me.bench[0].top_card(), mega_dragonite_ex());
    assert!(!can_use(&game, Slot::Bench(0)));
}

#[test]
fn sudden_shearing_discards_the_top_card_of_their_deck() {
    let fire = energy(EnergyType::Fire);
    let mut s = ability_base();
    s.players[0].hand = vec![durant_ex()];
    s.players[1].deck = vec![water(), fire];
    let mut yes = Game::from_state(s.clone(), 1);
    let mut no = yes.clone();
    yes.step(&Action::PlayBasic(durant_ex())).unwrap();
    assert_eq!(yes.legal_actions(), vec![Action::Yes, Action::Done]);
    yes.step(&Action::Yes).unwrap();
    assert!(in_main(&yes));
    // The top of their deck is the last card.
    assert_eq!(yes.state.players[1].deck, vec![water()]);
    assert_eq!(yes.state.players[1].discard, vec![fire]);
    assert_eq!(logged(&yes, EventKind::Discard), vec![(1, Some(fire), 0)]);

    // Done: nothing happens.
    no.step(&Action::PlayBasic(durant_ex())).unwrap();
    no.step(&Action::Done).unwrap();
    assert_eq!(no.state.players[1].deck.len(), 2);
    assert!(no.state.players[1].discard.is_empty());

    // An empty deck: nothing to discard, so nothing is offered.
    s.players[1].deck.clear();
    let mut game = Game::from_state(s, 1);
    game.step(&Action::PlayBasic(durant_ex())).unwrap();
    assert!(in_main(&game));
    assert!(game.state.players[1].discard.is_empty());
}

#[test]
fn obliging_heal_heals_the_active_and_removes_a_condition() {
    let mut s = ability_base();
    s.players[0].hand = vec![indeedee()];
    let mut hurt = s.clone();
    hurt.players[0].active.as_mut().unwrap().damage = 50;
    hurt.players[0].active.as_mut().unwrap().poisoned = true;
    let mut game = Game::from_state(hurt.clone(), 1);
    game.step(&Action::PlayBasic(indeedee())).unwrap();
    assert_eq!(game.legal_actions(), vec![Action::Yes, Action::Done]);
    game.step(&Action::Yes).unwrap();
    // The one condition it has is the one removed, after a choice (the Active is Poisoned).
    while !in_main(&game) {
        let first = game.legal_actions()[0].clone();
        game.step(&first).unwrap();
    }
    let active = game.state.players[0].active.as_ref().unwrap();
    assert_eq!(active.damage, 20);
    assert!(!active.poisoned);
    assert_eq!(
        logged(&game, EventKind::Heal),
        vec![(0, Some(charmander()), 30)]
    );

    // Done: nothing is healed.
    let mut game = Game::from_state(hurt, 1);
    game.step(&Action::PlayBasic(indeedee())).unwrap();
    game.step(&Action::Done).unwrap();
    assert_eq!(damage_on(&game, 0, Slot::Active), 50);

    // An undamaged, healthy Active: no offer.
    let mut game = Game::from_state(s, 1);
    game.step(&Action::PlayBasic(indeedee())).unwrap();
    assert!(in_main(&game));
    assert!(logged(&game, EventKind::Heal).is_empty());
}

#[test]
fn beckoning_tail_discards_a_chill_teaser_toy_to_switch_in_a_benched_pokemon() {
    let mut s = ability_base();
    s.players[0].bench = vec![InPlay::new(meowstic(), 0)];
    s.players[1].bench = vec![InPlay::new(froakie(), 0), InPlay::new(kangaskhan(), 0)];
    // Without the Item in my hand: not offered.
    s.players[0].hand = vec![water()];
    assert!(!can_use(&Game::from_state(s.clone(), 1), Slot::Bench(0)));
    // Without a Benched Pokémon on their side: not offered, and the Item stays.
    let mut lonely = s.clone();
    lonely.players[0].hand = vec![chill_teaser_toy()];
    lonely.players[1].bench.clear();
    assert!(!can_use(&Game::from_state(lonely, 1), Slot::Bench(0)));

    s.players[0].hand = vec![chill_teaser_toy(), water()];
    let mut game = Game::from_state(s, 1);
    game.step(&use_ability(Slot::Bench(0))).unwrap();
    // The cost: only the Item fits.
    assert_eq!(options(&game), (vec![chill_teaser_toy()], false));
    game.step(&Action::ChooseCard(chill_teaser_toy())).unwrap();
    assert_eq!(game.state.players[0].hand, vec![water()]);
    assert_eq!(game.state.players[0].discard, vec![chill_teaser_toy()]);
    assert_eq!(
        game.legal_actions(),
        vec![
            choose_slot(Side::Theirs, Slot::Bench(0)),
            choose_slot(Side::Theirs, Slot::Bench(1)),
        ]
    );
    game.step(&choose_slot(Side::Theirs, Slot::Bench(0)))
        .unwrap();
    assert!(in_main(&game));
    assert_eq!(
        game.state.players[1].active.as_ref().unwrap().top_card(),
        froakie()
    );
    assert!(!can_use(&game, Slot::Bench(0)));
}

/// An Ability with a cost may be used even when its effect is blocked
/// (https://compendium.pokegym.net/ruling/906/, https://compendium.pokegym.net/ruling/307/):
/// Beckoning Tail with only a Benched Mega Clefable ex (no effects of Abilities) discards the Toy
/// and switches nothing.
#[test]
fn beckoning_tail_is_used_when_its_gust_reaches_no_benched_pokemon() {
    let mut s = ability_base();
    s.players[0].bench = vec![InPlay::new(meowstic(), 0)];
    s.players[0].hand = vec![chill_teaser_toy()];
    s.players[1].bench = vec![InPlay::new(print("POR", "31"), 0)];
    let mut game = Game::from_state(s, 1);
    assert!(can_use(&game, Slot::Bench(0)));
    game.step(&use_ability(Slot::Bench(0))).unwrap();
    game.step(&Action::ChooseCard(chill_teaser_toy())).unwrap();
    assert!(in_main(&game));
    assert_eq!(game.state.players[0].discard, vec![chill_teaser_toy()]);
    assert!(logged(&game, EventKind::Switch).is_empty());
    let opp = &game.state.players[1];
    assert_eq!(opp.active.as_ref().unwrap().top_card(), charmander());
    assert!(!can_use(&game, Slot::Bench(0)));
}

/// Slippery Oil against an Active out of reach of Abilities (Mega Clefable ex, Shuppet's Hide 'n'
/// Sneak): another effect blocks it, so it is still used, switches nothing and counts as used
/// (https://compendium.pokegym.net/ruling/2393/, https://compendium.pokegym.net/ruling/307/).
#[test]
fn slippery_oil_is_used_against_an_active_out_of_its_reach_and_does_nothing() {
    for active in [print("POR", "31"), shuppet()] {
        let mut s = ability_base();
        s.players[0].bench = vec![InPlay::new(arboliva(), 0)];
        s.players[1].active = Some(InPlay::new(active, 0));
        s.players[1].bench = vec![InPlay::new(froakie(), 0)];
        let mut game = Game::from_state(s, 1);
        game.step(&use_ability(Slot::Bench(0))).unwrap();
        assert!(in_main(&game));
        assert!(logged(&game, EventKind::Switch).is_empty());
        let opp = &game.state.players[1];
        assert_eq!(opp.active.as_ref().unwrap().top_card(), active);
        assert!(!can_use(&game, Slot::Bench(0)));
    }
}

/// Destructive Headbutting against Shuppet's Hide 'n' Sneak: "You can use the Destructive
/// Headbutting Ability but Hide 'n' Sneak will prevent Energy from getting discarded"
/// (https://compendium.pokegym.net/ruling/2393/). The coin is flipped, nothing is discarded on
/// heads, and the Ability counts as used.
#[test]
fn destructive_headbutting_is_used_against_hide_n_sneak_and_discards_nothing() {
    let mut s = ability_base();
    s.players[0].active = Some(InPlay::new(print("PBL", "45"), 0));
    s.players[1].active = Some(in_play(shuppet(), &[water()]));
    let heads = coin_seed(&s, &use_ability(Slot::Active), true);
    let mut game = Game::from_state(s, heads);
    game.step(&use_ability(Slot::Active)).unwrap();
    assert!(in_main(&game));
    assert_eq!(logged(&game, EventKind::CoinFlip).len(), 1);
    let theirs = &game.state.players[1];
    assert_eq!(theirs.active.as_ref().unwrap().energy, vec![water()]);
    assert!(theirs.discard.is_empty());
    assert!(!can_use(&game, Slot::Active));
}

fn feraligatr() -> CardId {
    print("TEF", "41")
}

fn rocket_ampharos() -> CardId {
    print("DRI", "74")
}

#[test]
fn feraligatr_puts_five_counters_on_itself_for_120_more_damage_this_turn() {
    let ready = || {
        let mut s = setup(
            with_energy(feraligatr(), &[EnergyType::Water; 2]),
            InPlay::new(dragapult(), 0),
        );
        s.players[0].bench = vec![InPlay::new(froakie(), 0)];
        Game::from_state(s, 1)
    };
    // Without the Ability: Giant Wave deals 160.
    let mut game = ready();
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(hits(&game, 1), vec![(Some(dragapult()), 160)]);

    let mut game = ready();
    assert!(can_use(&game, Slot::Active));
    game.step(&use_ability(Slot::Active)).unwrap();
    assert!(in_main(&game));
    assert_eq!(damage_on(&game, 0, Slot::Active), 50);
    assert_eq!(
        logged(&game, EventKind::Counters),
        vec![(0, Some(feraligatr()), 50)]
    );
    // Once during the turn.
    assert!(!can_use(&game, Slot::Active));
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(hits(&game, 1), vec![(Some(dragapult()), 280)]);

    // The Benched Feraligatr's attacks are not used: the bonus is the Active's only if it is
    // this Pokémon. Another attacker does not get it.
    let mut s = setup(
        with_energy(latias(), &[EnergyType::Psychic; 3]),
        InPlay::new(dragapult(), 0),
    );
    s.players[0].bench = vec![InPlay::new(feraligatr(), 0)];
    let mut game = Game::from_state(s, 1);
    game.step(&use_ability(Slot::Bench(0))).unwrap();
    assert_eq!(damage_on(&game, 0, Slot::Bench(0)), 50);
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(hits(&game, 1), vec![(Some(dragapult()), 200)]);
}

#[test]
fn darkest_impulse_puts_four_counters_on_the_pokemon_they_evolve_from_hand() {
    let charmeleon = print("PFL", "12");
    let mut s = ability_base();
    s.players[0].bench = vec![InPlay::new(charmander(), 0)];
    s.players[0].hand = vec![charmeleon];
    s.players[1].bench = vec![InPlay::new(rocket_ampharos(), 0)];
    let evolve = Action::Evolve {
        card: charmeleon,
        target: Slot::Bench(0),
    };
    let mut game = Game::from_state(s.clone(), 1);
    game.step(&evolve).unwrap();
    assert_eq!(damage_on(&game, 0, Slot::Bench(0)), 40);
    assert_eq!(
        logged(&game, EventKind::Counters),
        vec![(0, Some(charmeleon), 40)]
    );

    // Two Ampharos: the effect doesn't stack.
    let mut two = s.clone();
    two.players[1].bench.push(InPlay::new(rocket_ampharos(), 0));
    let mut game = Game::from_state(two, 1);
    game.step(&evolve).unwrap();
    assert_eq!(damage_on(&game, 0, Slot::Bench(0)), 40);

    // Their own Pokémon, or no Ampharos in play: no counters.
    let mut mine = s.clone();
    mine.players[1].bench.clear();
    let mut game = Game::from_state(mine, 1);
    game.step(&evolve).unwrap();
    assert_eq!(damage_on(&game, 0, Slot::Bench(0)), 0);
    let mut own = s.clone();
    own.players[0].bench.push(InPlay::new(rocket_ampharos(), 0));
    own.players[1].bench.clear();
    let mut game = Game::from_state(own, 1);
    game.step(&evolve).unwrap();
    assert_eq!(damage_on(&game, 0, Slot::Bench(0)), 0);

    // Enough damage already: the counters Knock Out the new Evolution.
    s.players[0].bench[0].damage = 80;
    s.players[1].prizes = vec![water(); 6];
    let mut game = Game::from_state(s, 1);
    game.step(&evolve).unwrap();
    assert!(game.state.players[0].bench.is_empty());
    assert_eq!(game.state.players[1].prizes.len(), 5);
}

fn cobalion_ex() -> CardId {
    print("CRI", "64")
}

fn latios() -> CardId {
    print("MEG", "101")
}

fn mega_latias_ex() -> CardId {
    print("MEG", "100")
}

fn rocket_dugtrio() -> CardId {
    print("ASC", "101")
}

fn magcargo() -> CardId {
    print("TEF", "29")
}

fn switch() -> CardId {
    print("MEG", "130")
}

fn boss_orders() -> CardId {
    print("MEG", "114")
}

fn prime_catcher() -> CardId {
    print("TEF", "157")
}

fn metal() -> CardId {
    energy(EnergyType::Metal)
}

fn psychic() -> CardId {
    energy(EnergyType::Psychic)
}

/// Turn 4, player 1 to act: the opponent's turn for player 0.
fn opp_turn(mut s: State) -> State {
    s.turn = 4;
    s.current = 1;
    s
}

#[test]
fn metal_road_moves_metal_energy_after_moving_to_active() {
    // Cobalion ex on the Bench; the Active and Froakie hold Metal Energy.
    let board = |froakie_energy: &[CardId]| {
        let mut s = ability_base();
        s.players[0].active = Some(in_play(charmander(), &[metal()]));
        s.players[0].bench = vec![
            InPlay::new(cobalion_ex(), 0),
            in_play(froakie(), froakie_energy),
        ];
        s.players[0].hand = vec![switch()];
        s
    };
    let mut game = Game::from_state(board(&[metal(), water(), metal()]), 1);
    assert!(!can_use(&game, Slot::Bench(0)));
    game.step(&Action::PlayTrainer(switch())).unwrap();
    game.step(&mine_slot(Slot::Bench(0))).unwrap();
    // The Switch is over, then the offer.
    assert_eq!(game.state.players[0].discard, vec![switch()]);
    assert_eq!(game.legal_actions(), vec![Action::Yes, Action::Done]);
    game.step(&Action::Yes).unwrap();
    // The other Pokémon with Metal Energy (the old Active is Bench 0 now); only Metal moves.
    assert_eq!(
        game.legal_actions(),
        vec![
            mine_slot(Slot::Bench(0)),
            mine_slot(Slot::Bench(1)),
            Action::Done
        ]
    );
    game.step(&mine_slot(Slot::Bench(1))).unwrap();
    assert_eq!(options(&game), (vec![metal()], true));
    game.step(&Action::ChooseCard(metal())).unwrap();
    game.step(&mine_slot(Slot::Bench(1))).unwrap();
    game.step(&Action::ChooseCard(metal())).unwrap();
    game.step(&mine_slot(Slot::Bench(0))).unwrap();
    game.step(&Action::ChooseCard(metal())).unwrap();
    // Nothing left to move: the Ability is over.
    assert!(in_main(&game));
    let me = &game.state.players[0];
    let active = me.active.as_ref().unwrap();
    assert_eq!(active.top_card(), cobalion_ex());
    assert_eq!(active.energy, vec![metal(); 3]);
    assert!(me.bench[0].energy.is_empty());
    assert_eq!(me.bench[1].energy, vec![water()]);
    assert_eq!(
        logged(&game, EventKind::Ability),
        vec![(0, Some(cobalion_ex()), 0)]
    );

    // No Metal Energy on another Pokémon: nothing is offered.
    let mut s = board(&[water()]);
    s.players[0].active = Some(InPlay::new(charmander(), 0));
    let mut game = Game::from_state(s, 1);
    game.step(&Action::PlayTrainer(switch())).unwrap();
    game.step(&mine_slot(Slot::Bench(0))).unwrap();
    assert!(in_main(&game));

    // Switched in by the opponent's Boss's Orders in their turn: nothing.
    let mut s = opp_turn(board(&[metal()]));
    s.players[1].hand = vec![boss_orders()];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::PlayTrainer(boss_orders())).unwrap();
    game.step(&choose_slot(Side::Theirs, Slot::Bench(0)))
        .unwrap();
    assert!(in_main(&game));
    assert_eq!(
        game.state.players[0].active.as_ref().unwrap().top_card(),
        cobalion_ex()
    );
    assert!(logged(&game, EventKind::Ability).is_empty());
}

#[test]
fn metal_road_after_a_promotion_only_in_its_owners_turn() {
    // Player 0's Active was Knocked Out: they promote Cobalion ex.
    let board = |s: State| {
        let mut s = s;
        s.players[0].active = None;
        s.players[0].bench = vec![
            InPlay::new(cobalion_ex(), 0),
            in_play(froakie(), &[metal()]),
        ];
        s.pending.push(Pending {
            player: 0,
            decision: Decision::PromoteActive,
        });
        Game::from_state(s, 1)
    };
    // In its owner's turn: offered after the promotion.
    let mut game = board(ability_base());
    game.step(&mine_slot(Slot::Bench(0))).unwrap();
    assert_eq!(game.legal_actions(), vec![Action::Yes, Action::Done]);
    game.step(&Action::Yes).unwrap();
    game.step(&mine_slot(Slot::Bench(0))).unwrap();
    game.step(&Action::ChooseCard(metal())).unwrap();
    assert!(in_main(&game));
    let me = &game.state.players[0];
    assert_eq!(me.active.as_ref().unwrap().energy, vec![metal()]);
    assert!(me.bench[0].energy.is_empty());

    // In the opponent's turn (Knocked Out by their attack): nothing.
    let mut game = board(opp_turn(ability_base()));
    game.step(&mine_slot(Slot::Bench(0))).unwrap();
    assert!(in_main(&game));
    assert_eq!(game.state.current, 1);
    assert!(logged(&game, EventKind::Ability).is_empty());
    assert_eq!(game.state.players[0].bench[0].energy, vec![metal()]);

    // Between turns (Knocked Out at Pokémon Checkup): nothing, the opponent's turn starts.
    let mut s = ability_base();
    s.step = TurnStep::StartNextTurn;
    let mut game = board(s);
    game.step(&mine_slot(Slot::Bench(0))).unwrap();
    assert!(in_main(&game));
    assert_eq!(game.state.current, 1);
    assert!(logged(&game, EventKind::Ability).is_empty());
}

#[test]
fn lustrous_assist_moves_bench_energy_when_mega_latias_ex_moves_in() {
    // Latios and Mega Latias ex on the Bench; the opponent has a Benched Pokémon for the gust.
    let board = |latios_energy: &[CardId]| {
        let mut s = ability_base();
        s.players[0].active = Some(in_play(charmander(), &[water()]));
        s.players[0].bench = vec![
            in_play(latios(), latios_energy),
            InPlay::new(mega_latias_ex(), 0),
        ];
        s.players[1].bench = vec![InPlay::new(froakie(), 0)];
        s.players[0].hand = vec![prime_catcher()];
        s
    };
    let mut game = Game::from_state(board(&[psychic(), water()]), 1);
    assert!(!can_use(&game, Slot::Bench(0)));
    game.step(&Action::PlayTrainer(prime_catcher())).unwrap();
    game.step(&choose_slot(Side::Theirs, Slot::Bench(0)))
        .unwrap();
    // Mid-Item: the switch, never the offer.
    assert_eq!(
        game.legal_actions(),
        vec![mine_slot(Slot::Bench(0)), mine_slot(Slot::Bench(1))]
    );
    game.step(&mine_slot(Slot::Bench(1))).unwrap();
    // Latios is offered, on the Bench.
    assert_eq!(game.legal_actions(), vec![Action::Yes, Action::Done]);
    assert_eq!(effect_prompt(&game.state).unwrap().source, latios());
    game.step(&Action::Yes).unwrap();
    // Any Benched Pokémon's Energy (Latios's own too) goes to the Active, never from it.
    assert_eq!(
        game.legal_actions(),
        vec![
            mine_slot(Slot::Bench(0)),
            mine_slot(Slot::Bench(1)),
            Action::Done
        ]
    );
    game.step(&mine_slot(Slot::Bench(0))).unwrap();
    assert_eq!(options(&game), (sorted(vec![psychic(), water()]), true));
    game.step(&Action::ChooseCard(psychic())).unwrap();
    game.step(&mine_slot(Slot::Bench(1))).unwrap();
    game.step(&Action::ChooseCard(water())).unwrap();
    // Latios still has a Water: Done any time.
    assert_eq!(
        game.legal_actions(),
        vec![mine_slot(Slot::Bench(0)), Action::Done]
    );
    game.step(&Action::Done).unwrap();
    assert!(in_main(&game));
    let me = &game.state.players[0];
    let active = me.active.as_ref().unwrap();
    assert_eq!(active.top_card(), mega_latias_ex());
    assert_eq!(active.energy, vec![psychic(), water()]);
    assert_eq!(me.bench[0].energy, vec![water()]);
    assert!(me.bench[1].energy.is_empty());
    assert_eq!(
        logged(&game, EventKind::Ability),
        vec![(0, Some(latios()), 0)]
    );

    // Another Pokémon moving in: nothing.
    let mut game = Game::from_state(board(&[psychic()]), 1);
    game.step(&Action::PlayTrainer(prime_catcher())).unwrap();
    game.step(&choose_slot(Side::Theirs, Slot::Bench(0)))
        .unwrap();
    game.step(&mine_slot(Slot::Bench(0))).unwrap();
    assert!(in_main(&game));

    // No Energy on the Bench: nothing is offered.
    let mut s = board(&[]);
    s.players[0].active = Some(InPlay::new(charmander(), 0));
    let mut game = Game::from_state(s, 1);
    game.step(&Action::PlayTrainer(prime_catcher())).unwrap();
    game.step(&choose_slot(Side::Theirs, Slot::Bench(0)))
        .unwrap();
    game.step(&mine_slot(Slot::Bench(1))).unwrap();
    assert!(in_main(&game));
}

#[test]
fn holes_puts_two_counters_on_the_benched_active() {
    // Two working Team Rocket's Dugtrio of player 1: each puts its own counters.
    let mut s = ability_base();
    s.players[0].active = Some(in_play(charmander(), &[water()]));
    s.players[0].bench = vec![InPlay::new(froakie(), 0)];
    s.players[1].bench = vec![
        InPlay::new(rocket_dugtrio(), 0),
        InPlay::new(rocket_dugtrio(), 0),
    ];
    s.players[1].prizes = vec![water(); 6];
    let mut game = Game::from_state(s.clone(), 1);
    game.step(&Action::Retreat { to: 0 }).unwrap();
    assert!(in_main(&game));
    assert_eq!(damage_on(&game, 0, Slot::Bench(0)), 40);
    assert_eq!(damage_on(&game, 0, Slot::Active), 0);
    assert_eq!(
        logged(&game, EventKind::Counters),
        vec![(0, Some(charmander()), 40)]
    );

    // Enough to Knock it Out: player 1 takes a Prize card.
    s.players[0].active.as_mut().unwrap().damage = 40;
    let mut game = Game::from_state(s.clone(), 1);
    game.step(&Action::Retreat { to: 0 }).unwrap();
    assert!(in_main(&game));
    assert!(game.state.players[0].bench.is_empty());
    assert_eq!(game.state.players[1].prizes.len(), 5);

    // Dugtrio's owner moves the opponent's Active in their own turn (Boss's Orders): nothing.
    let mut s = ability_base();
    s.players[0].bench = vec![InPlay::new(rocket_dugtrio(), 0)];
    s.players[1].bench = vec![InPlay::new(froakie(), 0)];
    s.players[0].hand = vec![boss_orders()];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::PlayTrainer(boss_orders())).unwrap();
    game.step(&choose_slot(Side::Theirs, Slot::Bench(0)))
        .unwrap();
    assert!(in_main(&game));
    assert_eq!(damage_on(&game, 1, Slot::Bench(0)), 0);
    assert!(logged(&game, EventKind::Counters).is_empty());
}

#[test]
fn lava_zone_burns_the_new_active() {
    // Player 1's Magcargo; player 0 switches in their turn.
    let mut s = ability_base();
    s.players[0].bench = vec![InPlay::new(froakie(), 0)];
    s.players[0].hand = vec![switch()];
    s.players[1].bench = vec![InPlay::new(magcargo(), 0)];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::PlayTrainer(switch())).unwrap();
    game.step(&mine_slot(Slot::Bench(0))).unwrap();
    assert!(in_main(&game));
    let me = &game.state.players[0];
    assert!(me.active.as_ref().unwrap().burned);
    assert!(!me.bench[0].burned);
    assert_eq!(logged(&game, EventKind::Condition).len(), 1);
    assert_eq!(logged(&game, EventKind::Condition)[0].1, Some(froakie()));

    // Magcargo's owner gusts in their own turn: the new Active is not Burned.
    let mut s = ability_base();
    s.players[0].bench = vec![InPlay::new(magcargo(), 0)];
    s.players[1].bench = vec![InPlay::new(froakie(), 0)];
    s.players[0].hand = vec![boss_orders()];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::PlayTrainer(boss_orders())).unwrap();
    game.step(&choose_slot(Side::Theirs, Slot::Bench(0)))
        .unwrap();
    assert!(in_main(&game));
    assert!(!game.state.players[1].active.as_ref().unwrap().burned);
    assert!(logged(&game, EventKind::Condition).is_empty());
}

/// Huntail DRI 55: Stage 1 Water, 110 HP; Diver's Catch.
fn huntail() -> CardId {
    print("DRI", "55")
}

fn promotes_next(game: &Game) -> bool {
    game.state.pending.last().map(|p| p.decision) == Some(Decision::PromoteActive)
}

#[test]
fn divers_catch_may_put_basic_water_into_the_hand() {
    let fire = energy(EnergyType::Fire);
    // Their Froakie (Water, 60 HP) holds 2 Water and a Fire; Huntail waits on their Bench.
    let state = |defender: CardId, attached: Vec<CardId>| {
        let mon = in_play(defender, &attached);
        let mut s = setup(with_energy(dragapult(), &[EnergyType::Water]), mon);
        s.players[1].bench = vec![InPlay::new(huntail(), 0)];
        s
    };
    let jet = Action::Attack(0);
    // Jet Headbutt (70) Knocks it Out: its owner may take the Water, then the Prize card.
    let mut game = Game::from_state(state(froakie(), vec![water(), water(), fire]), 1);
    game.step(&jet).unwrap();
    assert_eq!(game.state.players[0].prizes.len(), 6);
    assert_eq!(game.state.decision_player(), 1);
    assert_eq!(game.legal_actions(), vec![Action::Yes, Action::Done]);
    game.step(&Action::Yes).unwrap();
    assert_eq!(game.state.players[0].prizes.len(), 5);
    assert!(promotes_next(&game));
    let them = &game.state.players[1];
    assert_eq!(them.hand, vec![water(); 2]);
    assert_eq!(sorted(them.discard.clone()), sorted(vec![froakie(), fire]));
    assert_eq!(
        logged(&game, EventKind::ToHand),
        vec![(1, Some(water()), 0); 2]
    );
    // Public: both players see the Water go into the hand.
    let to_hand = EventKind::ToHand as i32 + 1;
    let seen = |viewer: usize| {
        let rows = game.observe(viewer).events;
        rows.iter()
            .filter(|r| r[0] == to_hand && r[2] == token(water()))
            .count()
    };
    assert_eq!((seen(0), seen(1)), (2, 2));
    // `Done`: the Water goes to the discard pile.
    let mut game = Game::from_state(state(froakie(), vec![water(), water(), fire]), 1);
    game.step(&jet).unwrap();
    game.step(&Action::Done).unwrap();
    assert!(promotes_next(&game));
    assert!(game.state.players[1].hand.is_empty());
    assert_eq!(game.state.players[1].discard.len(), 4);
    // Huntail itself is a Water Pokémon (40 HP left): its own Water.
    let mut s = state(huntail(), vec![water()]);
    s.players[1].active.as_mut().unwrap().damage = 70;
    // Another Huntail on the Bench would keep Diver's Catch working: take it away, so only the
    // Knocked Out Huntail's own Ability can be the one asking.
    s.players[1].bench = vec![InPlay::new(froakie(), 0)];
    let mut game = Game::from_state(s, 1);
    game.step(&jet).unwrap();
    game.step(&Action::Yes).unwrap();
    assert_eq!(game.state.players[1].hand, vec![water()]);

    // Nothing is asked, the promotion comes at once:
    // not a Water Pokémon (Charmander, 70 HP left);
    let mut s = state(charmander(), vec![water()]);
    s.players[1].active.as_mut().unwrap().damage = 10;
    let mut game = Game::from_state(s, 1);
    game.step(&jet).unwrap();
    assert!(promotes_next(&game));
    assert_eq!(game.state.players[1].discard.len(), 2);
    // no Basic Water Energy attached;
    let mut game = Game::from_state(state(froakie(), vec![fire]), 1);
    game.step(&jet).unwrap();
    assert!(promotes_next(&game));
    // Knocked Out by Poison in Pokémon Checkup, not by an attack.
    let mut s = state(froakie(), vec![water()]);
    let froakie_ = s.players[1].active.as_mut().unwrap();
    froakie_.damage = 50;
    froakie_.poisoned = true;
    let mut game = Game::from_state(s, 1);
    game.step(&Action::EndTurn).unwrap();
    assert!(promotes_next(&game));
    assert_eq!(game.state.players[1].discard, vec![froakie(), water()]);
}

#[test]
fn divers_catch_asks_for_each_knocked_out_water_pokemon() {
    // Articuno 30C 18 does 30 to each of their Pokémon: their Active Froakie (1 Water) and
    // Benched Froakie (2 Water), 30 HP left each, are Knocked Out together; Huntail stays.
    let mut s = setup(
        with_energy(print("30C", "18"), &[EnergyType::Water; 3]),
        in_play(froakie(), &[water()]),
    );
    s.players[1].active.as_mut().unwrap().damage = 30;
    let mut benched = in_play(froakie(), &[water(), water()]);
    benched.damage = 30;
    s.players[1].bench = vec![InPlay::new(huntail(), 0), benched];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(0)).unwrap();
    // One question per Knocked Out Pokémon: Yes for the Benched one, Done for the Active. Then
    // the Prize cards.
    game.step(&Action::Yes).unwrap();
    assert_eq!(game.legal_actions(), vec![Action::Yes, Action::Done]);
    assert_eq!(game.state.players[0].prizes.len(), 6);
    game.step(&Action::Done).unwrap();
    assert_eq!(game.state.players[0].prizes.len(), 4);
    assert!(promotes_next(&game));
    let them = &game.state.players[1];
    assert_eq!(them.hand, vec![water(); 2]);
    assert_eq!(
        sorted(them.discard.clone()),
        sorted(vec![froakie(), froakie(), water()])
    );
    assert_eq!(game.legal_actions(), vec![mine_slot(Slot::Bench(0))]);
}

#[test]
fn frosmoth_draws_for_both_players_from_the_active_spot() {
    let frosmoth = print("ASC", "53");
    let mut s = ability_base();
    s.players[0].active = Some(InPlay::new(frosmoth, 0));
    s.players[0].bench.push(InPlay::new(frosmoth, 0));
    let mut game = Game::from_state(s, 1);
    // On the Bench it is not offered.
    assert!(!can_use(&game, Slot::Bench(0)));
    game.step(&use_ability(Slot::Active)).unwrap();
    assert_eq!(game.state.players[0].hand.len(), 1);
    assert_eq!(game.state.players[1].hand.len(), 1);
    assert!(!can_use(&game, Slot::Active));
}

#[test]
fn rampardos_discards_an_opponents_energy_on_heads() {
    let rampardos = print("PBL", "45");
    let mut s = ability_base();
    s.players[0].active = Some(InPlay::new(rampardos, 0));
    s.players[0].bench.push(InPlay::new(rampardos, 0));
    s.players[1].active.as_mut().unwrap().energy = vec![water(), dark()];
    let action = use_ability(Slot::Active);
    assert!(!can_use(&Game::from_state(s.clone(), 1), Slot::Bench(0)));
    let heads = coin_seed(&s, &action, true);
    let mut game = Game::from_state(s.clone(), heads);
    game.step(&action).unwrap();
    assert_eq!(game.legal_actions().len(), 2);
    game.step(&Action::ChooseCard(dark())).unwrap();
    assert!(in_main(&game));
    let theirs = &game.state.players[1];
    assert_eq!(theirs.active.as_ref().unwrap().energy, vec![water()]);
    assert_eq!(theirs.discard, vec![dark()]);
    assert!(!can_use(&game, Slot::Active));
    // Tails: nothing is discarded, and it was still used.
    let tails = coin_seed(&s, &action, false);
    let mut game = Game::from_state(s, tails);
    game.step(&action).unwrap();
    assert!(in_main(&game));
    assert_eq!(
        game.state.players[1].active.as_ref().unwrap().energy.len(),
        2
    );
    assert!(!can_use(&game, Slot::Active));
}

#[test]
fn rampardos_is_not_offered_when_their_active_has_no_energy() {
    let mut s = ability_base();
    s.players[0].active = Some(InPlay::new(print("PBL", "45"), 0));
    s.players[1].active.as_mut().unwrap().energy.clear();
    assert!(!can_use(&Game::from_state(s.clone(), 1), Slot::Active));
    s.players[1].active.as_mut().unwrap().energy = vec![water()];
    assert!(can_use(&Game::from_state(s, 1), Slot::Active));
}

#[test]
fn meowscarada_switches_itself_in_from_the_bench() {
    let meowscarada = print("JTG", "18");
    let mut s = ability_base();
    s.players[0].bench = vec![InPlay::new(froakie(), 0), InPlay::new(meowscarada, 0)];
    let mut game = Game::from_state(s.clone(), 1);
    assert!(!can_use(&game, Slot::Bench(0)));
    assert!(can_use(&game, Slot::Bench(1)));
    game.step(&use_ability(Slot::Bench(1))).unwrap();
    assert!(in_main(&game));
    let me = &game.state.players[0];
    assert_eq!(me.active.as_ref().unwrap().top_card(), meowscarada);
    assert_eq!(me.bench[1].top_card(), charmander());
    assert!(!can_use(&game, Slot::Active));
    // In the Active Spot already: not offered.
    s.players[0].active = Some(InPlay::new(meowscarada, 0));
    assert!(!can_use(&Game::from_state(s, 1), Slot::Active));
}

/// Magearna JTG 107 (Basic Metal, 90 HP): Auto Heal.
fn magearna() -> CardId {
    print("JTG", "107")
}

#[test]
fn auto_heal_heals_90_when_attaching_energy_from_hand() {
    let fire = energy(EnergyType::Fire);
    // Player 0's Active is `active`, the Bench holds a Charmander with 50 damage.
    let board = |active: CardId, bench: Vec<InPlay>| {
        let mut s = ability_base();
        s.players[0].active = Some(InPlay::new(active, 0));
        s.players[0].bench = bench;
        s.players[0].hand = vec![fire];
        Game::from_state(s, 1)
    };
    let hurt = |damage: u16| {
        let mut mon = InPlay::new(charmander(), 0);
        mon.damage = damage;
        mon
    };
    let attach = |slot: Slot| Action::AttachEnergy {
        card: fire,
        target: slot,
    };
    // Magearna in the Active Spot: the Pokémon the Energy goes to heals 90 (only what is there).
    let mut game = board(magearna(), vec![hurt(50)]);
    game.step(&attach(Slot::Bench(0))).unwrap();
    assert_eq!(damage_on(&game, 0, Slot::Bench(0)), 0);
    assert_eq!(
        logged(&game, EventKind::Heal),
        vec![(0, Some(charmander()), 50)]
    );
    let mut game = board(magearna(), vec![hurt(120)]);
    game.step(&attach(Slot::Bench(0))).unwrap();
    assert_eq!(damage_on(&game, 0, Slot::Bench(0)), 30);
    // It heals itself too.
    let mut s = ability_base();
    let mut mon = InPlay::new(magearna(), 0);
    mon.damage = 40;
    s.players[0].active = Some(mon);
    s.players[0].hand = vec![fire];
    let mut game = Game::from_state(s, 1);
    game.step(&attach(Slot::Active)).unwrap();
    assert_eq!(damage_on(&game, 0, Slot::Active), 0);
    // Magearna on the Bench: nothing is healed.
    let mut game = board(charmander(), vec![hurt(50), InPlay::new(magearna(), 0)]);
    game.step(&attach(Slot::Bench(0))).unwrap();
    assert_eq!(damage_on(&game, 0, Slot::Bench(0)), 50);
    assert!(logged(&game, EventKind::Heal).is_empty());
    // Only the Active Magearna of its owner: the opponent's does not heal my Pokémon.
    let mut s = ability_base();
    s.players[1].active = Some(InPlay::new(magearna(), 0));
    s.players[0].bench = vec![hurt(50)];
    s.players[0].hand = vec![fire];
    let mut game = Game::from_state(s, 1);
    game.step(&attach(Slot::Bench(0))).unwrap();
    assert_eq!(damage_on(&game, 0, Slot::Bench(0)), 50);
}

/// Mismagius ex PFL 36 (Stage 1, Psychic): Swirling Prose.
fn mismagius_ex() -> CardId {
    print("PFL", "36")
}

#[test]
fn swirling_prose_confuses_a_new_active_after_a_switch_in_their_turn() {
    let (switch, boss) = (print("MEG", "130"), print("MEG", "114"));
    // Player 0 (to act) holds Switch and Boss's Orders; their Bench has a Froakie, so has player 1's.
    let board = |theirs: Vec<InPlay>, opp_active: CardId| {
        let mut s = ability_base();
        s.players[0].hand = vec![switch, boss];
        s.players[0].bench = vec![InPlay::new(froakie(), 0)];
        s.players[1].active = Some(InPlay::new(opp_active, 0));
        s.players[1].bench = theirs;
        Game::from_state(s, 1)
    };
    let confused = |game: &Game, p: usize| {
        game.state.players[p].active.as_ref().unwrap().rotation == Some(Rotation::Confused)
    };
    // Their Switch in their turn: the new Active is Confused; the logs show it.
    let mut game = board(vec![], mismagius_ex());
    game.step(&Action::PlayTrainer(switch)).unwrap();
    game.step(&mine_slot(Slot::Bench(0))).unwrap();
    assert_eq!(
        game.state.players[0].active.as_ref().unwrap().top_card(),
        froakie()
    );
    assert!(confused(&game, 0));
    assert_eq!(logged(&game, EventKind::Condition).len(), 1);
    // Mismagius ex on the Bench: nothing.
    let mut game = board(vec![InPlay::new(mismagius_ex(), 0)], charmander());
    game.step(&Action::PlayTrainer(switch)).unwrap();
    game.step(&mine_slot(Slot::Bench(0))).unwrap();
    assert!(!confused(&game, 0));
    // Its own owner's Boss's Orders moves the opponent's Active in the owner's turn: no Confusion.
    let mut s = ability_base();
    s.players[0].active = Some(InPlay::new(mismagius_ex(), 0));
    s.players[0].hand = vec![boss];
    s.players[1].bench = vec![InPlay::new(froakie(), 0)];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::PlayTrainer(boss)).unwrap();
    game.step(&choose_slot(Side::Theirs, Slot::Bench(0)))
        .unwrap();
    assert_eq!(
        game.state.players[1].active.as_ref().unwrap().top_card(),
        froakie()
    );
    assert!(!confused(&game, 1));
    // Its Ability off (Legendary Pyroduct switches off Evolution Pokémon): no Confusion.
    let mut game = board(vec![], mismagius_ex());
    game.state.stadium = Some((print("DLR", "94"), 1));
    game.step(&Action::PlayTrainer(switch)).unwrap();
    game.step(&mine_slot(Slot::Bench(0))).unwrap();
    assert!(!confused(&game, 0));
}

#[test]
fn linoone_switches_in_while_a_mega_evolution_ex_is_in_play() {
    // Linoone PFL 82 on the Bench; Mega Kangaskhan ex MEG 104 is a Mega Evolution Pokémon ex.
    let linoone = print("PFL", "82");
    let board = |active: CardId, bench: Vec<InPlay>| {
        let mut s = ability_base();
        s.players[0].active = Some(InPlay::new(active, 0));
        s.players[0].bench = bench;
        Game::from_state(s, 1)
    };
    let mon = |c| InPlay::new(c, 0);
    // Mega ex in the Active Spot: Linoone swaps with it.
    let mut game = board(kangaskhan(), vec![mon(froakie()), mon(linoone)]);
    assert!(!can_use(&game, Slot::Bench(0)));
    assert!(can_use(&game, Slot::Bench(1)));
    game.step(&use_ability(Slot::Bench(1))).unwrap();
    assert!(in_main(&game));
    let me = &game.state.players[0];
    assert_eq!(me.active.as_ref().unwrap().top_card(), linoone);
    assert_eq!(me.bench[1].top_card(), kangaskhan());
    assert!(!can_use(&game, Slot::Active));
    // A Benched Mega ex counts too.
    let game = board(charmander(), vec![mon(linoone), mon(kangaskhan())]);
    assert!(can_use(&game, Slot::Bench(0)));
    // No Mega ex, a Pokémon ex that is not a Mega, or only the opponent's: not offered.
    let game = board(charmander(), vec![mon(linoone)]);
    assert!(!can_use(&game, Slot::Bench(0)));
    let game = board(dragapult(), vec![mon(linoone)]);
    assert!(!can_use(&game, Slot::Bench(0)));
    let mut s = ability_base();
    s.players[0].bench = vec![mon(linoone)];
    s.players[1].active = Some(mon(kangaskhan()));
    assert!(!can_use(&Game::from_state(s, 1), Slot::Bench(0)));
    // In the Active Spot already: not offered.
    let game = board(linoone, vec![mon(kangaskhan())]);
    assert!(!can_use(&game, Slot::Active));
}

#[test]
fn mep_psyduck_damp_blocks_self_ko_abilities_on_both_sides() {
    // Psyduck MEP 7 words Damp differently from ASC 39; it works the same way.
    let mep_psyduck = print("MEP", "7");
    assert!(can_use(&blast_base(dusknoir()), Slot::Active));
    for player in [0, 1] {
        let mut game = blast_base(dusknoir());
        game.state.players[player]
            .bench
            .push(InPlay::new(mep_psyduck, 0));
        assert!(!can_use(&game, Slot::Active));
    }
}

fn flygon() -> CardId {
    print("PFL", "53")
}

#[test]
fn sandy_flapping_mills_two_on_evolving_or_on_a_knock_out_in_the_active_spot() {
    let evolve = Action::Evolve {
        card: flygon(),
        target: Slot::Bench(0),
    };
    let mut s = ability_base();
    s.players[0].bench = vec![InPlay::new(print("PFL", "52"), 0)];
    s.players[0].hand = vec![flygon()];
    // The top of a deck is its last card.
    s.players[1].deck = vec![lillie(), water(), dark()];
    let mut game = Game::from_state(s.clone(), 1);
    // Not an Ability to use: offered once Flygon evolved from the hand.
    game.step(&evolve).unwrap();
    assert_eq!(game.legal_actions(), vec![Action::Yes, Action::Done]);
    game.step(&Action::Yes).unwrap();
    assert!(in_main(&game));
    assert_eq!(game.state.players[1].deck, vec![lillie()]);
    assert_eq!(game.state.players[1].discard, vec![dark(), water()]);
    assert_eq!(
        logged(&game, EventKind::Ability),
        vec![(0, Some(flygon()), 0)]
    );
    assert_eq!(
        logged(&game, EventKind::Discard),
        vec![(1, Some(dark()), 0), (1, Some(water()), 0)]
    );
    assert!(!can_use(&game, Slot::Bench(0)));
    // Declined: nothing is discarded.
    let mut game = Game::from_state(s, 1);
    game.step(&evolve).unwrap();
    game.step(&Action::Done).unwrap();
    assert_eq!(game.state.players[1].deck.len(), 3);
    assert!(logged(&game, EventKind::Discard).is_empty());

    // Their Flygon (150 HP) is the defender; my deck is [Lillie, Ferrothorn, Dark].
    let ferrothorn = print("CRI", "63");
    let board = |flygon_damage: u16| {
        let mut mon = InPlay::new(flygon(), 0);
        mon.damage = flygon_damage;
        let mut s = setup(with_energy(dragapult(), &[EnergyType::Water]), mon);
        s.players[0].deck = vec![lillie(), dark(), ferrothorn];
        s.players[1].bench = vec![InPlay::new(charmander(), 0)];
        s
    };
    // Promotes, and answers each "you may" (theirs) with `answer`; how many were asked.
    let resolve = |game: &mut Game, answer: &Action| {
        let mut asked = 0;
        while !game.state.pending.is_empty() {
            if game.legal_actions() == vec![Action::Yes, Action::Done] {
                assert_eq!(game.state.decision_player(), 1);
                asked += 1;
                game.step(answer).unwrap();
            } else {
                game.step(&mine_slot(Slot::Bench(0))).unwrap();
            }
        }
        asked
    };
    // Knocked Out in the Active Spot by Jet Headbutt (70): their owner may discard my top 2
    // cards. Ferrothorn's Startling Drop answers only in its owner's opponent's turn: their deck
    // keeps its 10 cards but for the draw of their turn.
    let mut game = Game::from_state(board(80), 1);
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(resolve(&mut game, &Action::Yes), 1);
    assert_eq!(game.state.players[0].deck, vec![lillie()]);
    assert_eq!(game.state.players[0].discard, vec![ferrothorn, dark()]);
    assert_eq!(game.state.players[1].deck.len(), 9);
    assert!(logged(&game, EventKind::Discard).contains(&(0, Some(ferrothorn), 0)));
    // Declined: my deck stays.
    let mut game = Game::from_state(board(80), 1);
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(resolve(&mut game, &Action::Done), 1);
    assert_eq!(game.state.players[0].deck.len(), 3);
    assert!(game.state.players[1].discard.contains(&flygon()));
    // Not Knocked Out: nothing.
    let mut game = Game::from_state(board(0), 1);
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(game.state.players[0].deck.len(), 3);
    // Knocked Out by Poison at the Pokémon Checkup, not by an attack: nothing.
    let mut s = board(140);
    s.players[1].active.as_mut().unwrap().poisoned = true;
    let mut game = Game::from_state(s, 1);
    game.step(&Action::EndTurn).unwrap();
    assert_eq!(resolve(&mut game, &Action::Yes), 0);
    assert!(game.state.players[1].active.as_ref().unwrap().top_card() == charmander());
    assert_eq!(game.state.players[0].deck.len(), 3);
    // Knocked Out on the Bench by Kaboom Needles (50 to each): nothing. Ferrothorn 30C 104 also
    // Knocks itself Out.
    let needles = with_energy(print("30C", "104"), &[EnergyType::Metal; 2]);
    let mut s = setup(needles, InPlay::new(kangaskhan(), 0));
    s.players[0].bench = vec![InPlay::new(charmander(), 0)];
    s.players[0].deck = vec![lillie(), dark(), water()];
    let mut mon = InPlay::new(flygon(), 0);
    mon.damage = 100;
    s.players[1].bench = vec![mon];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(1)).unwrap();
    assert_eq!(resolve(&mut game, &Action::Yes), 0);
    assert!(game.state.players[1].discard.contains(&flygon()));
    assert_eq!(game.state.players[0].deck.len(), 3);
}

fn milotic() -> InPlay {
    InPlay::new(print("TWM", "50"), 0)
}

#[test]
fn mentally_calm_keeps_the_opponents_pokemon_out_of_their_hand() {
    // Scoop Up Cyclone: my own Milotic does not stop me.
    let cyclone = print("TWM", "162");
    let mut s = ability_base();
    s.players[0].hand = vec![cyclone];
    s.players[0].bench = vec![milotic()];
    assert!(
        Game::from_state(s, 1)
            .legal_actions()
            .contains(&Action::PlayTrainer(cyclone))
    );

    // Meowth ex's Tuck Tail: the damage, but Meowth ex stays with its Energy.
    let meowth_ex = in_play(meowth(), &[water(); 3]);
    let mut s = setup(meowth_ex, InPlay::new(kangaskhan(), 0));
    s.players[1].bench = vec![milotic()];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(hits(&game, 1), vec![(Some(kangaskhan()), 60)]);
    let me = &game.state.players[0];
    assert_eq!(me.active.as_ref().unwrap().energy, vec![water(); 3]);
    assert!(me.hand.is_empty());

    // Team Rocket's Crobat ex's Assassin's Return: no question, so its cards are not discarded
    // for nothing; Crobat ex stays with its Energy.
    let dark2 = [dark(), dark()];
    let mut s = setup(
        in_play(print("DRI", "122"), &dark2),
        InPlay::new(kangaskhan(), 0),
    );
    s.players[1].bench = vec![milotic()];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(game.state.turn, 4);
    assert_eq!(hits(&game, 1), vec![(Some(kangaskhan()), 120)]);
    let me = &game.state.players[0];
    assert_eq!(me.active.as_ref().unwrap().energy, dark2.to_vec());
    assert!(me.discard.is_empty() && me.hand.is_empty());

    // My Milotic stops my Claydol's Devolution Ray: Drakloak stays evolved, the damage stays.
    let fighting = energy(EnergyType::Fighting);
    let claydol = in_play(print("CRI", "47"), &[fighting]);
    let (dreepy, drakloak) = (print("TWM", "128"), drakloak());
    let mut s = setup(claydol, evolved(&[dreepy, drakloak], &[]));
    s.players[0].bench = vec![milotic()];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(0)).unwrap();
    let theirs = &game.state.players[1];
    assert_eq!(
        theirs.active.as_ref().unwrap().cards,
        vec![dreepy, drakloak]
    );
    assert_eq!(theirs.active.as_ref().unwrap().damage, 50);
    assert_eq!(theirs.hand.len(), 1);

    // Gengar's Infinite Shadow: Knocked Out, it goes to the discard pile instead.
    let gengar = print("POR", "50");
    let mut mon = InPlay::new(gengar, 0);
    mon.damage = 60;
    let mut s = setup(with_energy(dragapult(), &[EnergyType::Water]), mon);
    s.players[0].bench = vec![milotic()];
    s.players[1].bench = vec![InPlay::new(charmander(), 0)];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(0)).unwrap();
    game.step(&mine_slot(Slot::Bench(0))).unwrap();
    let theirs = &game.state.players[1];
    assert!(theirs.discard.contains(&gengar));
    assert!(!theirs.hand.contains(&gengar));

    // Huntail's Diver's Catch: the Knocked Out Froakie's Water is not offered for their hand.
    let froakie_mon = in_play(froakie(), &[water(), water()]);
    let mut s = setup(with_energy(dragapult(), &[EnergyType::Water]), froakie_mon);
    s.players[0].bench = vec![milotic()];
    s.players[1].bench = vec![InPlay::new(huntail(), 0)];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(0)).unwrap();
    assert!(promotes_next(&game));
    let theirs = &game.state.players[1];
    assert!(theirs.hand.is_empty());
    assert_eq!(
        sorted(theirs.discard.clone()),
        sorted(vec![froakie(), water(), water()])
    );

    // Archeops's Ancient Wing next to my own Milotic: another effect blocks it, so it is still
    // used, devolves nothing and counts as used.
    let mut s = ability_base();
    s.players[0].active = Some(InPlay::new(print("WHT", "51"), 0));
    s.players[0].bench = vec![milotic()];
    s.players[1].active = Some(evolved(&[dreepy, drakloak], &[]));
    let mut game = Game::from_state(s, 1);
    game.step(&use_ability(Slot::Active)).unwrap();
    assert!(in_main(&game));
    let theirs = &game.state.players[1];
    assert_eq!(theirs.active.as_ref().unwrap().top_card(), drakloak);
    assert!(theirs.hand.is_empty());
    assert!(!can_use(&game, Slot::Active));
}

#[test]
fn mentally_calm_keeps_energy_and_evolution_cards_out_of_the_hand() {
    // Wally's Compassion: Mega Kangaskhan ex is healed, its Energy stays.
    let wally = print("MEG", "132");
    let mut s = ability_base();
    let mut mega = in_play(kangaskhan(), &[water(), water()]);
    mega.damage = 100;
    s.players[0].active = Some(mega);
    s.players[0].hand = vec![wally];
    s.players[1].bench = vec![milotic()];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::PlayTrainer(wally)).unwrap();
    game.step(&mine_slot(Slot::Active)).unwrap();
    assert!(in_main(&game));
    let active = game.state.players[0].active.as_ref().unwrap();
    assert_eq!(
        (active.damage, active.energy.clone()),
        (0, vec![water(); 2])
    );
    assert!(game.state.players[0].hand.is_empty());
    assert!(logged(&game, EventKind::ToHand).is_empty());

    // Strange Timepiece on my Swoobat: my own Milotic does not stop it.
    let (timepiece, woobat, swoobat) =
        (print("MEG", "128"), print("WHT", "36"), print("WHT", "37"));
    let mut s = ability_base();
    s.players[0].active = Some(evolved(&[woobat, swoobat], &[]));
    s.players[0].hand = vec![timepiece];
    s.players[0].bench = vec![milotic()];
    assert!(
        Game::from_state(s, 1)
            .legal_actions()
            .contains(&Action::PlayTrainer(timepiece))
    );

    // Dustox's Boisterous Wind next to my own Milotic: it is used and the coin is flipped, but
    // nothing moves on heads (https://compendium.pokegym.net/ruling/2393/).
    let mut s = ability_base();
    s.players[0].bench = vec![InPlay::new(dustox(), 0), milotic()];
    s.players[1].active.as_mut().unwrap().energy = vec![water()];
    let heads = coin_seed(&s, &use_ability(Slot::Bench(0)), true);
    let mut game = Game::from_state(s, heads);
    game.step(&use_ability(Slot::Bench(0))).unwrap();
    assert!(in_main(&game));
    assert_eq!(logged(&game, EventKind::CoinFlip).len(), 1);
    let theirs = &game.state.players[1];
    assert_eq!(theirs.active.as_ref().unwrap().energy, vec![water()]);
    assert!(theirs.hand.is_empty());
    assert!(!can_use(&game, Slot::Bench(0)));

    // Swoobat's Happy Return: no Benched Pokémon to choose; Froakie stays.
    let mut s = setup(
        with_energy(swoobat, &[EnergyType::Water]),
        InPlay::new(kangaskhan(), 0),
    );
    s.players[0].bench = vec![InPlay::new(froakie(), 0)];
    s.players[1].bench = vec![milotic()];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(game.state.turn, 4);
    assert_eq!(game.state.players[0].bench[0].top_card(), froakie());
    assert!(game.state.players[0].hand.is_empty());

    // Chien-Pao's Icicle Loop (an Energy to the hand, no "may"): the damage, the Energy stays.
    let chien = with_energy(print("SSP", "56"), &[EnergyType::Water; 3]);
    let mut s = setup(chien, InPlay::new(kangaskhan(), 0));
    s.players[1].bench = vec![milotic()];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(game.state.turn, 4);
    assert_eq!(hits(&game, 1), vec![(Some(kangaskhan()), 120)]);
    let me = &game.state.players[0];
    assert_eq!(me.active.as_ref().unwrap().energy, vec![water(); 3]);
    assert!(me.hand.is_empty());
    assert!(logged(&game, EventKind::ToHand).is_empty());

    // Espathra's Mystical Eyes next to my Milotic: nothing to choose, Drakloak stays evolved.
    let espathra = with_energy(print("SSP", "95"), &[EnergyType::Psychic]);
    let (dreepy, drakloak) = (print("TWM", "128"), drakloak());
    let mut s = setup(espathra, evolved(&[dreepy, drakloak], &[]));
    s.players[0].bench = vec![milotic()];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(game.state.turn, 4);
    let theirs = &game.state.players[1];
    assert_eq!(
        theirs.active.as_ref().unwrap().cards,
        vec![dreepy, drakloak]
    );
}

/// A Trainer that Mentally Calm blocks is still played: it is discarded and nothing moves
/// (https://compendium.pokegym.net/ruling/906/, https://compendium.pokegym.net/ruling/2129/).
/// An attack's "you may" for more damage is still asked, and `Yes` gives the damage while the
/// Energy stays (https://compendium.pokegym.net/ruling/2370/).
#[test]
fn a_card_mentally_calm_blocks_is_played_and_does_nothing() {
    let played = |s: State, c: CardId| {
        let mut game = Game::from_state(s, 1);
        game.step(&Action::PlayTrainer(c)).unwrap();
        assert!(in_main(&game));
        assert_eq!(game.state.players[0].discard, vec![c]);
        assert!(game.state.players[0].hand.is_empty());
        assert!(logged(&game, EventKind::ToHand).is_empty());
        game
    };
    // Scoop Up Cyclone against their Milotic: my Active stays.
    let cyclone = print("TWM", "162");
    let mut s = ability_base();
    s.players[0].hand = vec![cyclone];
    s.players[1].bench = vec![milotic()];
    let game = played(s, cyclone);
    let active = game.state.players[0].active.as_ref().unwrap();
    assert_eq!(active.top_card(), charmander());

    // Strange Timepiece on my Swoobat against their Milotic: Swoobat stays evolved.
    let (timepiece, woobat, swoobat) =
        (print("MEG", "128"), print("WHT", "36"), print("WHT", "37"));
    let mut s = ability_base();
    s.players[0].active = Some(evolved(&[woobat, swoobat], &[]));
    s.players[0].hand = vec![timepiece];
    s.players[1].bench = vec![milotic()];
    let game = played(s, timepiece);
    let active = game.state.players[0].active.as_ref().unwrap();
    assert_eq!(active.cards, vec![woobat, swoobat]);

    // Chill Teaser Toy next to my Milotic: their Energy stays.
    let mut s = blank_state(2, 0);
    s.players[0].active = Some(InPlay::new(charmander(), 0));
    s.players[0].bench = vec![milotic()];
    s.players[0].hand = vec![chill_teaser_toy()];
    s.players[1].active = Some(in_play(charmander(), &[water()]));
    for pl in &mut s.players {
        pl.deck = vec![water(); 10];
    }
    let game = played(s, chill_teaser_toy());
    let theirs = &game.state.players[1];
    assert_eq!(theirs.active.as_ref().unwrap().energy, vec![water()]);
    assert!(theirs.hand.is_empty());

    // Mega Greninja ex's Ninja Spinner (120, a Water Energy into the hand for 80 more) and
    // Zarude's Jungle Whip (80, all its Energy into the hand for 80 more): `Yes` gives the damage,
    // and the Energy stays.
    let greninja = in_play(print("CRI", "22"), &[water(); 2]);
    let zarude = with_energy(print("SSP", "11"), &[EnergyType::Grass; 3]);
    for (attacker, index, damage) in [(greninja, 0, 200), (zarude, 1, 160)] {
        let energy = attacker.energy.clone();
        let mut s = setup(attacker, InPlay::new(kangaskhan(), 0));
        s.players[1].bench = vec![milotic()];
        let mut game = Game::from_state(s, 1);
        game.step(&Action::Attack(index)).unwrap();
        assert_eq!(game.legal_actions(), vec![Action::Yes, Action::Done]);
        game.step(&Action::Yes).unwrap();
        assert_eq!(game.state.turn, 4);
        assert_eq!(hits(&game, 1), vec![(Some(kangaskhan()), damage)]);
        let me = &game.state.players[0];
        assert_eq!(me.active.as_ref().unwrap().energy, energy);
        assert!(me.hand.is_empty());
    }
}
