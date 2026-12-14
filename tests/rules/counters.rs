//! Damage-counter attacks (attack templates): one target, each Pokémon, until remaining HP.

use crate::common::*;
use pkm_engine::actions::Action;
use pkm_engine::cards::CardId;
use pkm_engine::cards::EnergyType::{self, Darkness, Fighting, Grass, Psychic, Water};
use pkm_engine::effects::PromptKind;
use pkm_engine::game::Game;
use pkm_engine::observe::effect_prompt;
use pkm_engine::state::{EventKind, InPlay, Slot, State};
use pkm_engine::testing::{energy, in_main, logged, print};

fn battle_cage() -> CardId {
    print("PFL", "85")
}

fn mist() -> CardId {
    print("TEF", "161")
}

fn cape() -> CardId {
    print("TEF", "152")
}

fn mon(card: CardId) -> InPlay {
    InPlay::new(card, 0)
}

/// `attacker` (with `types` attached) against Mega Kangaskhan ex, their Bench `bench`.
fn duel(attacker: CardId, types: &[EnergyType], bench: Vec<InPlay>) -> State {
    let mut s = setup(with_energy(attacker, types), mon(kangaskhan()));
    s.players[1].bench = bench;
    s
}

fn go(s: State, index: u8) -> Game {
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(index)).unwrap();
    game
}

fn counters(game: &Game) -> Vec<(u8, Option<CardId>, i16)> {
    logged(game, EventKind::Counters)
}

fn damaged(card: CardId, damage: u16) -> InPlay {
    let mut m = mon(card);
    m.damage = damage;
    m
}

#[test]
fn counter_attacks_pick_one_target() {
    // Bramblin PFL 46: any of their Pokémon.
    let s = duel(print("PFL", "46"), &[Psychic], vec![mon(charmander())]);
    let mut game = go(s, 0);
    assert_eq!(
        game.legal_actions(),
        vec![theirs(Slot::Active), theirs(Slot::Bench(0))]
    );
    game.step(&theirs(Slot::Bench(0))).unwrap();
    assert_eq!(counters(&game), vec![(1, Some(charmander()), 10)]);
    assert_eq!(game.state.turn, 4);

    // Gengar ex 30C 154 Chaotic Pain: 130, no Damage event.
    let mut game = go(duel(print("30C", "154"), &[Darkness, Darkness], vec![]), 0);
    assert_eq!(game.legal_actions(), vec![theirs(Slot::Active)]);
    game.step(&theirs(Slot::Active)).unwrap();
    assert_eq!(counters(&game), vec![(1, Some(kangaskhan()), 130)]);
    assert!(logged(&game, EventKind::Damage).is_empty());

    // Annihilape PBL 41 Ghostly Blow: an empty Bench takes only the 100 damage.
    let mut s = setup(
        with_energy(print("PBL", "41"), &[Psychic, Psychic]),
        mon(dragapult()),
    );
    let game = go(s.clone(), 0);
    assert_eq!(hits(&game, 1), vec![(Some(dragapult()), 100)]);
    assert!(counters(&game).is_empty());
    s.players[1].bench = vec![mon(charmander())];
    let mut game = go(s, 0);
    assert_eq!(game.legal_actions(), vec![theirs(Slot::Bench(0))]);
    game.step(&theirs(Slot::Bench(0))).unwrap();
    assert_eq!(counters(&game), vec![(1, Some(charmander()), 50)]);

    // Spectrier ASC 98 Phantasmal Barrage (index 1): all Energy goes, then 12 counters.
    let types = [Psychic, Psychic, Psychic];
    let mut game = go(duel(print("ASC", "98"), &types, vec![]), 1);
    assert_eq!(logged(&game, EventKind::Discard).len(), 3);
    game.step(&theirs(Slot::Active)).unwrap();
    assert_eq!(counters(&game), vec![(1, Some(kangaskhan()), 120)]);

    // Mismagius ASC 86: only when their Active is affected by a Special Condition.
    let mut s = duel(
        print("ASC", "86"),
        &[Psychic, Psychic],
        vec![mon(charmander())],
    );
    let game = go(s.clone(), 0);
    assert!(counters(&game).is_empty());
    s.players[1].active.as_mut().unwrap().poisoned = true;
    let mut game = go(s, 0);
    assert_eq!(game.legal_actions(), vec![theirs(Slot::Bench(0))]);
    game.step(&theirs(Slot::Bench(0))).unwrap();
    // Then Pokémon Checkup: the Poisoned Active gets its counter.
    let poison = (1, Some(kangaskhan()), 10);
    assert_eq!(counters(&game), vec![(1, Some(charmander()), 60), poison]);

    // Sinistcha ex TWM 210 Re-Brew: 2 counters per Basic Grass Energy in my discard pile.
    let (grass, wet) = (energy(Grass), energy(Water));
    let mut s = duel(print("TWM", "210"), &[Grass], vec![]);
    s.players[0].discard = vec![grass, grass, grass, wet];
    let mut game = go(s.clone(), 0);
    game.step(&theirs(Slot::Active)).unwrap();
    assert_eq!(counters(&game), vec![(1, Some(kangaskhan()), 60)]);
    assert_eq!(game.state.players[0].deck.len(), 13);
    assert_eq!(game.state.players[0].discard, vec![wet]);
    assert_eq!(logged(&game, EventKind::Shuffle).len(), 1);
    // Their only Pokémon under Mist Energy: no counter is placed, so the Energy is not shuffled
    // in either (https://compendium.pokegym.net/ruling/1979/).
    let mut misty = s.clone();
    misty.players[1].active.as_mut().unwrap().energy = vec![mist()];
    let game = go(misty, 0);
    assert!(counters(&game).is_empty());
    assert!(logged(&game, EventKind::Shuffle).is_empty());
    assert_eq!(
        game.state.players[0].discard,
        vec![grass, grass, grass, wet]
    );
    assert_eq!(game.state.turn, 4);
    s.players[0].discard = vec![wet];
    let game = go(s, 0);
    assert!(counters(&game).is_empty());
    assert!(logged(&game, EventKind::Shuffle).is_empty());
    // No effect prompt, and the turn went on to the opponent.
    assert!(effect_prompt(&game.state).is_none());
    assert!(in_main(&game));
    assert_eq!(game.state.turn, 4);

    // Battle Cage: Bramblin may only pick their Active.
    let mut s = duel(print("PFL", "46"), &[Psychic], vec![mon(charmander())]);
    s.stadium = Some((battle_cage(), 1));
    let game = go(s, 0);
    assert_eq!(game.legal_actions(), vec![theirs(Slot::Active)]);
}

#[test]
fn counters_on_each_pokemon() {
    let bench = || vec![mon(charmander()), mon(froakie())];
    // Uxie SSP 78 Painful Memories: 20 on each of their three Pokémon.
    let game = go(duel(print("SSP", "78"), &[Psychic], bench()), 0);
    assert_eq!(
        counters(&game),
        vec![
            (1, Some(kangaskhan()), 20),
            (1, Some(charmander()), 20),
            (1, Some(froakie()), 20)
        ]
    );
    assert_eq!(game.state.turn, 4);
    // Their Active under Mist Energy: only the Benched ones.
    let mut s = duel(print("SSP", "78"), &[Psychic], bench());
    s.players[1].active.as_mut().unwrap().energy = vec![mist()];
    let game = go(s, 0);
    assert_eq!(counters(&game).len(), 2);
    assert_eq!(game.state.players[1].active.as_ref().unwrap().damage, 0);
    // Battle Cage: only the Active.
    let mut s = duel(print("SSP", "78"), &[Psychic], bench());
    s.stadium = Some((battle_cage(), 1));
    let game = go(s, 0);
    assert_eq!(counters(&game), vec![(1, Some(kangaskhan()), 20)]);

    // Yveltal SFA 35 Corrosive Winds: only the damaged ones.
    let hurt = vec![mon(charmander()), damaged(froakie(), 30)];
    let mut s = duel(print("SFA", "35"), &[Darkness], hurt);
    s.players[1].active.as_mut().unwrap().damage = 10;
    let game = go(s, 0);
    assert_eq!(
        counters(&game),
        vec![(1, Some(kangaskhan()), 20), (1, Some(froakie()), 20)]
    );
    assert_eq!(game.state.players[1].bench[0].damage, 0);
}

#[test]
fn counters_each_knocks_out_several_pokemon() {
    // Uxie SSP 78 Painful Memories (20 on each): their Active and a Benched Pokémon have 10 HP left.
    let mut s = duel(
        print("SSP", "78"),
        &[Psychic],
        vec![mon(froakie()), mon(charmander())],
    );
    s.players[1].active = Some(damaged(froakie(), 50));
    s.players[1].bench[1].damage = 70;
    let before = (s.players[0].prizes.len(), s.players[1].bench.len());
    let mut game = go(s, 0);
    assert_eq!(logged(&game, EventKind::KnockOut).len(), 2);
    assert_eq!(game.state.players[0].prizes.len(), before.0 - 2);
    // Their Active is gone: they promote from the remaining Bench (a decision for player 1).
    assert_eq!(game.state.players[1].bench.len(), before.1 - 1);
    assert!(game.state.players[1].active.is_none());
    assert_eq!(game.legal_actions(), vec![mine(Slot::Bench(0))]);
    game.step(&mine(Slot::Bench(0))).unwrap();
    assert!(game.state.players[1].active.is_some());
}

#[test]
fn counters_until_remaining_hp() {
    let hurt = |s: &mut State| s.players[1].active.as_mut().unwrap().damage = 40;
    // Scolipede TWM 117 Dastardly Jab: 300 HP, 40 damage -> 10 left.
    let mut s = duel(print("TWM", "117"), &[Darkness, Darkness], vec![]);
    hurt(&mut s);
    let game = go(s, 0);
    assert_eq!(counters(&game), vec![(1, Some(kangaskhan()), 250)]);
    assert_eq!(game.state.players[1].active.as_ref().unwrap().damage, 290);
    // Medicham ex SCR 161 Chi-Atsu and Hisuian Zoroark 30C 123 (index 1): 50 left.
    let mut s = duel(print("SCR", "161"), &[Fighting, Fighting], vec![]);
    hurt(&mut s);
    assert_eq!(counters(&go(s, 0)), vec![(1, Some(kangaskhan()), 210)]);
    let mut s = duel(print("30C", "123"), &[Water, Water, Water], vec![]);
    hurt(&mut s);
    assert_eq!(counters(&go(s, 1)), vec![(1, Some(kangaskhan()), 210)]);
    // Already at 50 HP left or less: nothing.
    let mut s = duel(print("SCR", "161"), &[Fighting, Fighting], vec![]);
    s.players[1].active = Some(damaged(charmander(), 40));
    assert!(counters(&go(s, 0)).is_empty());

    // Palossand ex SSP 221 Barite Jail (index 1): each Benched Pokémon down to 100 HP left.
    let types = [Water, Psychic, Fighting];
    let bench = vec![mon(kangaskhan()), mon(charmander())];
    let game = go(duel(print("SSP", "221"), &types, bench), 1);
    assert_eq!(counters(&game), vec![(1, Some(kangaskhan()), 200)]);
    assert_eq!(game.state.players[1].active.as_ref().unwrap().damage, 0);
    // Hero's Cape: 400 max HP.
    let mut holder = mon(kangaskhan());
    holder.tools = vec![cape()];
    let bench = vec![holder, mon(charmander())];
    let game = go(duel(print("SSP", "221"), &types, bench), 1);
    assert_eq!(counters(&game), vec![(1, Some(kangaskhan()), 300)]);
    // Battle Cage stops counters on the Bench.
    let mut s = duel(print("SSP", "221"), &types, vec![mon(kangaskhan())]);
    s.stadium = Some((battle_cage(), 1));
    assert!(counters(&go(s, 1)).is_empty());
}

#[test]
fn damage_to_a_damaged_benched_pokemon() {
    // Meowscarada ex DLR 14 Magical Bullet: only a damaged Benched Pokémon is offered.
    let bench = vec![damaged(charmander(), 10), mon(froakie())];
    let mut game = go(duel(print("DLR", "14"), &[Grass, Grass], bench.clone()), 0);
    assert_eq!(game.legal_actions(), vec![theirs(Slot::Bench(0))]);
    game.step(&theirs(Slot::Bench(0))).unwrap();
    assert_eq!(
        hits(&game, 1),
        vec![(Some(kangaskhan()), 120), (Some(charmander()), 120)]
    );
    // No damaged Benched Pokémon: just the Active's damage, no decision.
    let plain = vec![mon(charmander()), mon(froakie())];
    let game = go(duel(print("DLR", "14"), &[Grass, Grass], plain.clone()), 0);
    assert_eq!(hits(&game, 1), vec![(Some(kangaskhan()), 120)]);
    assert_eq!(game.state.turn, 4);
    // Excadrill ex BLK 168 Piercing Drill: the same with 60.
    let mut game = go(duel(print("BLK", "168"), &[Fighting, Fighting], bench), 0);
    game.step(&theirs(Slot::Bench(0))).unwrap();
    assert_eq!(hits(&game, 1)[1], (Some(charmander()), 60));
    let game = go(duel(print("BLK", "168"), &[Fighting, Fighting], plain), 0);
    assert_eq!(hits(&game, 1).len(), 1);
}

/// Patrat CRI 70: damage counters can't be moved, whoever owns it. Munkidori's Adrena-Brain (a
/// move and nothing else) is still used, moves nothing and counts as used
/// (https://compendium.pokegym.net/ruling/307/). Team Rocket's Orbeetle's Rocket Brain, usable as
/// often as you like, is not offered: a use that changes nothing could repeat without end.
#[test]
fn patrat_stops_counter_moves() {
    let munkidori = print("TWM", "95");
    let patrat = print("CRI", "70");
    let mut munki = with_energy(munkidori, &[Darkness]);
    munki.damage = 10;
    let board = || {
        let mut s = setup(mon(charmander()), mon(kangaskhan()));
        s.players[0].bench.push(munki.clone());
        s
    };
    let game = Game::from_state(board(), 1);
    assert!(can_use(&game, Slot::Bench(0)));
    for player in [0, 1] {
        let mut s = board();
        s.players[player].bench.push(mon(patrat));
        let mut game = Game::from_state(s, 1);
        game.step(&use_ability(Slot::Bench(0))).unwrap();
        assert!(in_main(&game));
        assert_eq!(game.state.players[0].bench[0].damage, 10);
        assert_eq!(game.state.players[1].active.as_ref().unwrap().damage, 0);
        assert!(!can_use(&game, Slot::Bench(0)));
    }

    let orbeetle = || damaged(print("DRI", "89"), 10);
    let mut s = setup(orbeetle(), mon(kangaskhan()));
    s.players[0].bench = vec![mon(charmander())];
    assert!(can_use(&Game::from_state(s.clone(), 1), Slot::Active));
    for player in [0, 1] {
        let mut s = s.clone();
        s.players[player].bench.push(mon(patrat));
        assert!(!can_use(&Game::from_state(s, 1), Slot::Active));
    }
}

#[test]
fn spiritual_end_quadruples_counters() {
    let poltchageist = print("PBL", "5");
    let setup_end = |hiders: usize| {
        let mut s = duel(
            print("PBL", "35"),
            &[Psychic],
            vec![damaged(charmander(), 20), mon(froakie())],
        );
        s.players[0].discard = vec![poltchageist; hiders];
        s.players[1].active.as_mut().unwrap().damage = 30;
        s
    };
    // 12 Hide 'n' Sneak Pokémon: nothing to choose, nothing happens.
    let game = go(setup_end(12), 0);
    assert!(counters(&game).is_empty());
    assert_eq!(game.state.turn, 4);

    // 13: choose 2 Pokémon; the Active goes from 3 to 12 counters, a Pokémon without any stays so.
    let mut game = go(setup_end(13), 0);
    assert_eq!(
        effect_prompt(&game.state).unwrap().kind,
        PromptKind::PlaceCounters
    );
    assert_eq!(game.legal_actions().len(), 3);
    game.step(&theirs(Slot::Active)).unwrap();
    // The first one is not offered again.
    assert_eq!(
        game.legal_actions(),
        vec![theirs(Slot::Bench(0)), theirs(Slot::Bench(1))]
    );
    game.step(&theirs(Slot::Bench(1))).unwrap();
    assert_eq!(counters(&game), vec![(1, Some(kangaskhan()), 90)]);
    let theirs_now = &game.state.players[1];
    assert_eq!(theirs_now.active.as_ref().unwrap().damage, 120);
    assert_eq!(theirs_now.bench[0].damage, 20);
    assert_eq!(theirs_now.bench[1].damage, 0);
    assert!(logged(&game, EventKind::Damage).is_empty());
    assert_eq!(game.state.turn, 4);

    // An effect shield (Mist Energy) keeps a Pokémon out of the choice.
    let mut s = setup_end(13);
    s.players[1].active.as_mut().unwrap().energy.push(mist());
    let game = go(s, 0);
    assert_eq!(
        game.legal_actions(),
        vec![theirs(Slot::Bench(0)), theirs(Slot::Bench(1))]
    );
}

#[test]
fn strange_hacking_confuses_then_moves_counters() {
    use pkm_engine::state::Rotation;
    // Alakazam TWM 82 Strange Hacking (index 0, [P]): Confuse their Active, then move counters.
    let alakazam = print("TWM", "82");
    let board = || {
        let mut s = setup(
            with_energy(alakazam, &[Psychic]),
            InPlay::new(charmander(), 0),
        );
        s.players[1].active.as_mut().unwrap().damage = 40;
        s.players[1].bench.push(InPlay::new(froakie(), 0));
        s
    };
    let mut game = Game::from_state(board(), 1);
    game.step(&Action::Attack(0)).unwrap();
    let confused = game.state.players[1].active.as_ref().unwrap().rotation;
    assert_eq!(confused, Some(Rotation::Confused));
    // Only a damaged Pokémon is a source; `Done` stops at any time.
    assert_eq!(
        game.legal_actions(),
        vec![theirs(Slot::Active), Action::Done]
    );
    assert_eq!(
        effect_prompt(&game.state).unwrap().kind,
        PromptKind::MoveCounters
    );
    game.step(&theirs(Slot::Active)).unwrap();
    // The destination is another Pokémon.
    assert_eq!(game.legal_actions(), vec![theirs(Slot::Bench(0))]);
    game.step(&theirs(Slot::Bench(0))).unwrap();
    assert_eq!(
        game.legal_actions(),
        (1..=4).map(Action::ChooseNumber).collect::<Vec<_>>()
    );
    game.step(&Action::ChooseNumber(3)).unwrap();
    assert_eq!(damage_on(&game, 1, Slot::Active), 10);
    assert_eq!(damage_on(&game, 1, Slot::Bench(0)), 30);
    // Any number of moves, in any way: back the other way, then stop.
    assert_eq!(
        game.legal_actions(),
        vec![theirs(Slot::Active), theirs(Slot::Bench(0)), Action::Done]
    );
    game.step(&theirs(Slot::Bench(0))).unwrap();
    assert_eq!(game.legal_actions(), vec![theirs(Slot::Active)]);
    game.step(&theirs(Slot::Active)).unwrap();
    game.step(&Action::ChooseNumber(1)).unwrap();
    assert_eq!(damage_on(&game, 1, Slot::Active), 20);
    assert_eq!(damage_on(&game, 1, Slot::Bench(0)), 20);
    game.step(&Action::Done).unwrap();
    assert_eq!((game.state.turn, game.state.current), (4, 1));

    // Declining right away still confuses.
    let mut game = Game::from_state(board(), 1);
    game.step(&Action::Attack(0)).unwrap();
    game.step(&Action::Done).unwrap();
    assert_eq!(damage_on(&game, 1, Slot::Active), 40);
    assert_eq!((game.state.turn, game.state.current), (4, 1));

    // Nothing damaged, or nowhere to move to: no question, the turn goes on.
    let mut clean = board();
    clean.players[1].active.as_mut().unwrap().damage = 0;
    let mut alone = board();
    alone.players[1].bench.clear();
    for s in [clean, alone] {
        let mut game = Game::from_state(s, 1);
        game.step(&Action::Attack(0)).unwrap();
        assert_eq!((game.state.turn, game.state.current), (4, 1));
    }

    // Patrat (either side) stops the move, not the Confusion.
    let mut s = board();
    s.players[0].bench.push(InPlay::new(print("CRI", "70"), 0));
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!((game.state.turn, game.state.current), (4, 1));
    let confused = game.state.players[1].active.as_ref().unwrap().rotation;
    assert_eq!(confused, Some(Rotation::Confused));
    assert_eq!(damage_on(&game, 1, Slot::Active), 40);

    // An effect shield (Mist Energy) on the damaged Pokémon: not a source.
    let mut s = board();
    s.players[1]
        .active
        .as_mut()
        .unwrap()
        .energy
        .push(print("TEF", "161"));
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!((game.state.turn, game.state.current), (4, 1));
    assert_eq!(damage_on(&game, 1, Slot::Active), 40);
}

/// Strange Hacking can pile more than 60 counters on one Pokémon. One move takes at most 60 (the
/// action space ends at `ChooseNumber(60)`); the rest takes another move.
#[test]
fn strange_hacking_moves_at_most_60_counters_at_a_time() {
    let mut s = setup(
        with_energy(print("TWM", "82"), &[Psychic]),
        mon(kangaskhan()),
    );
    s.players[1].bench = vec![mon(kangaskhan()), mon(kangaskhan())];
    let them = &mut s.players[1];
    for m in them.active.iter_mut().chain(them.bench.iter_mut()) {
        m.damage = 290;
    }
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(0)).unwrap();
    for from in [Slot::Active, Slot::Bench(1)] {
        game.step(&theirs(from)).unwrap();
        game.step(&theirs(Slot::Bench(0))).unwrap();
        game.step(&Action::ChooseNumber(29)).unwrap();
    }
    assert_eq!(damage_on(&game, 1, Slot::Bench(0)), 870);
    game.step(&theirs(Slot::Bench(0))).unwrap();
    game.step(&theirs(Slot::Active)).unwrap();
    let most: Vec<Action> = (1..=60).map(Action::ChooseNumber).collect();
    assert_eq!(game.legal_actions(), most);
    assert_eq!(game.action_mask().iter().filter(|&&b| b).count(), 60);
    game.step(&Action::ChooseNumber(60)).unwrap();
    game.step(&theirs(Slot::Bench(0))).unwrap();
    game.step(&theirs(Slot::Bench(1))).unwrap();
    game.step(&Action::ChooseNumber(27)).unwrap();
    assert_eq!(damage_on(&game, 1, Slot::Bench(0)), 0);
    assert_eq!(damage_on(&game, 1, Slot::Bench(1)), 270);
}

#[test]
fn law_of_the_underworld_counters_on_ability_holders() {
    // Cofagrigus SSP 83 (no Ability) Law of the Underworld: 6 counters on each Pokémon with a
    // working Ability, both sides: my Latias ex, their Mega Kangaskhan ex and Fezandipiti ex.
    let attack = |stadium: Option<CardId>| {
        let mut s = setup(
            with_energy(print("SSP", "83"), &[Psychic]),
            mon(kangaskhan()),
        );
        s.players[0].bench = vec![mon(latias()), mon(charmander())];
        s.players[1].bench = vec![mon(fezandipiti()), mon(charmander())];
        s.stadium = stadium.map(|c| (c, 1));
        let game = go(s, 0);
        let (me, them) = (&game.state.players[0], &game.state.players[1]);
        let mons = [me.active.as_ref().unwrap(), &me.bench[0], &me.bench[1]];
        let more = [
            them.active.as_ref().unwrap(),
            &them.bench[0],
            &them.bench[1],
        ];
        mons.iter()
            .chain(&more)
            .map(|m| m.damage)
            .collect::<Vec<u16>>()
    };
    assert_eq!(attack(None), vec![0, 60, 0, 60, 60, 0]);
    // Team Rocket's Watchtower: the Colorless Mega Kangaskhan ex has no Ability.
    assert_eq!(attack(Some(print("DRI", "180"))), vec![0, 60, 0, 0, 60, 0]);
    // Battle Cage keeps the counters off their Bench only.
    assert_eq!(attack(Some(battle_cage())), vec![0, 60, 0, 60, 0, 0]);
}

#[test]
fn extended_damagriiigus_moves_all_counters() {
    // Cofagrigus WHT 40: all counters of 1 of my Benched Pokémon to 1 of theirs.
    let mut s = setup(
        with_energy(print("WHT", "40"), &[Psychic, Water]),
        mon(kangaskhan()),
    );
    s.players[0].bench = vec![mon(charmander()), damaged(charmander(), 70)];
    s.players[1].bench = vec![mon(froakie())];
    let mut game = go(s.clone(), 0);
    // Only my damaged Benched Pokémon, then any of theirs; all 7 move at once.
    assert_eq!(game.legal_actions(), vec![mine(Slot::Bench(1))]);
    game.step(&mine(Slot::Bench(1))).unwrap();
    assert_eq!(
        game.legal_actions(),
        vec![theirs(Slot::Active), theirs(Slot::Bench(0))]
    );
    game.step(&theirs(Slot::Active)).unwrap();
    assert_eq!(game.legal_actions(), vec![Action::ChooseNumber(7)]);
    game.step(&Action::ChooseNumber(7)).unwrap();
    assert_eq!(damage_on(&game, 0, Slot::Bench(1)), 0);
    assert_eq!(damage_on(&game, 1, Slot::Active), 70);
    assert_eq!(game.state.turn, 4);
    // Patrat's Watchful Eye (theirs): nothing is asked, nothing moves.
    s.players[1].bench.push(mon(print("CRI", "70")));
    let game = go(s, 0);
    assert_eq!(game.state.turn, 4);
    assert_eq!(damage_on(&game, 0, Slot::Bench(1)), 70);
    assert_eq!(damage_on(&game, 1, Slot::Active), 0);
}

#[test]
fn mimikyu_ex_counters_on_two() {
    // Mimikyu ex JTG 69 Mischievous Hands (index 0): 3 counters on each of 2 of their Pokémon.
    let mimikyu = print("JTG", "69");
    let bench = || vec![mon(charmander()), mon(froakie())];
    let mut game = go(duel(mimikyu, &[Psychic, Psychic], bench()), 0);
    assert_eq!(
        effect_prompt(&game.state).map(|p| p.kind),
        Some(PromptKind::PlaceCounters)
    );
    assert_eq!(
        game.legal_actions(),
        vec![
            theirs(Slot::Active),
            theirs(Slot::Bench(0)),
            theirs(Slot::Bench(1))
        ]
    );
    game.step(&theirs(Slot::Bench(1))).unwrap();
    // Two different Pokémon: the first is not offered again, and there is no Done.
    assert_eq!(
        game.legal_actions(),
        vec![theirs(Slot::Active), theirs(Slot::Bench(0))]
    );
    game.step(&theirs(Slot::Active)).unwrap();
    assert_eq!(
        counters(&game),
        vec![(1, Some(froakie()), 30), (1, Some(kangaskhan()), 30)]
    );
    assert!(in_main(&game));
    assert_eq!(game.state.turn, 4);
    assert_eq!(damage_on(&game, 1, Slot::Bench(0)), 0);

    // An empty Bench: one target only.
    let mut game = go(duel(mimikyu, &[Psychic, Psychic], vec![]), 0);
    assert_eq!(game.legal_actions(), vec![theirs(Slot::Active)]);
    game.step(&theirs(Slot::Active)).unwrap();
    assert_eq!(counters(&game), vec![(1, Some(kangaskhan()), 30)]);
    assert_eq!(game.state.turn, 4);

    // Battle Cage: only their Active.
    let mut s = duel(mimikyu, &[Psychic, Psychic], bench());
    s.stadium = Some((battle_cage(), 1));
    let mut game = go(s, 0);
    assert_eq!(game.legal_actions(), vec![theirs(Slot::Active)]);
    game.step(&theirs(Slot::Active)).unwrap();
    assert_eq!(counters(&game).len(), 1);
}

#[test]
fn snow_coating_doubles_each_opponent() {
    // N's Vanilluxe ASC 51 Snow Coating (index 0, [C, C]): every Pokémon of theirs has twice
    // the counters, no choice.
    let vanilluxe = print("ASC", "51");
    let board = || {
        let mut s = duel(
            vanilluxe,
            &[Water, Water],
            vec![damaged(kangaskhan(), 50), mon(froakie())],
        );
        s.players[1].active.as_mut().unwrap().damage = 30;
        s
    };
    let game = go(board(), 0);
    assert!(in_main(&game));
    assert_eq!(game.state.turn, 4);
    assert_eq!(damage_on(&game, 1, Slot::Active), 60);
    assert_eq!(damage_on(&game, 1, Slot::Bench(0)), 100);
    assert_eq!(damage_on(&game, 1, Slot::Bench(1)), 0);
    assert_eq!(
        counters(&game),
        vec![(1, Some(kangaskhan()), 30), (1, Some(kangaskhan()), 50)]
    );
    assert!(logged(&game, EventKind::Damage).is_empty());

    // Five counters become ten.
    let mut s = board();
    s.players[1].active.as_mut().unwrap().damage = 50;
    let game = go(s, 0);
    assert_eq!(damage_on(&game, 1, Slot::Active), 100);

    // Battle Cage keeps the Bench as it is.
    let mut s = board();
    s.stadium = Some((battle_cage(), 1));
    let game = go(s, 0);
    assert_eq!(damage_on(&game, 1, Slot::Active), 60);
    assert_eq!(damage_on(&game, 1, Slot::Bench(0)), 50);

    // An effect shield (Mist Energy) keeps its Pokémon as it is.
    let mut s = board();
    s.players[1].active.as_mut().unwrap().energy.push(mist());
    let game = go(s, 0);
    assert_eq!(damage_on(&game, 1, Slot::Active), 30);
    assert_eq!(damage_on(&game, 1, Slot::Bench(0)), 100);

    // Counters past the HP Knock the Pokémon Out after the attack.
    let mut s = board();
    s.players[1].bench[1].damage = 40;
    let game = go(s, 0);
    assert_eq!(game.state.players[1].bench.len(), 1);
    assert_eq!(game.state.players[0].prizes.len(), 5);
}

#[test]
fn damage_collection_moves_to_active() {
    // Sableye TEF 107 Damage Collection (index 1, [C, C]): any number of counters from their
    // Bench to their Active.
    let sableye = print("TEF", "107");
    let board = || {
        duel(
            sableye,
            &[Darkness, Darkness],
            vec![damaged(charmander(), 30), damaged(froakie(), 20)],
        )
    };
    let mut game = go(board(), 1);
    assert_eq!(
        effect_prompt(&game.state).unwrap().kind,
        PromptKind::MoveCounters
    );
    assert_eq!(
        game.legal_actions(),
        vec![theirs(Slot::Bench(0)), theirs(Slot::Bench(1)), Action::Done]
    );
    game.step(&theirs(Slot::Bench(0))).unwrap();
    assert_eq!(game.legal_actions(), vec![theirs(Slot::Active)]);
    game.step(&theirs(Slot::Active)).unwrap();
    assert_eq!(
        game.legal_actions(),
        (1..=3).map(Action::ChooseNumber).collect::<Vec<_>>()
    );
    game.step(&Action::ChooseNumber(3)).unwrap();
    assert_eq!(damage_on(&game, 1, Slot::Active), 30);
    assert_eq!(damage_on(&game, 1, Slot::Bench(0)), 0);
    // Only a damaged Benched Pokémon is a source; the last one ends the choice with its move.
    assert_eq!(
        game.legal_actions(),
        vec![theirs(Slot::Bench(1)), Action::Done]
    );
    game.step(&theirs(Slot::Bench(1))).unwrap();
    game.step(&theirs(Slot::Active)).unwrap();
    game.step(&Action::ChooseNumber(2)).unwrap();
    assert_eq!(damage_on(&game, 1, Slot::Active), 50);
    assert_eq!(damage_on(&game, 1, Slot::Bench(1)), 0);
    assert!(in_main(&game));
    assert_eq!(game.state.turn, 4);

    // `Done` right away moves nothing.
    let mut game = go(board(), 1);
    game.step(&Action::Done).unwrap();
    assert_eq!(damage_on(&game, 1, Slot::Active), 0);
    assert_eq!(damage_on(&game, 1, Slot::Bench(0)), 30);
    assert_eq!(game.state.turn, 4);

    // Patrat CRI 70 stops moving counters: nothing is asked.
    let mut s = board();
    s.players[1].bench.push(mon(print("CRI", "70")));
    let game = go(s, 1);
    assert!(effect_prompt(&game.state).is_none());
    assert_eq!(damage_on(&game, 1, Slot::Bench(0)), 30);
    assert_eq!(game.state.turn, 4);

    // Nothing damaged on their Bench: nothing is asked.
    let game = go(
        duel(sableye, &[Darkness, Darkness], vec![mon(froakie())]),
        1,
    );
    assert!(effect_prompt(&game.state).is_none());
    assert_eq!(game.state.turn, 4);
}

#[test]
fn nine_tailed_transfer_moves_all_counters_from_a_benched_pokemon() {
    // Ninetales CRI 9 Nine-Tailed Transfer (0, [R]): all the damage counters of 1 of my Benched
    // Pokémon go onto their Active.
    let ninetales = with_energy(print("CRI", "9"), &[EnergyType::Fire]);
    let mut hurt = mon(froakie());
    hurt.damage = 30;
    let mut s = setup(ninetales, mon(kangaskhan()));
    s.players[0].bench = vec![hurt, mon(charmander())];
    let mut game = go(s.clone(), 0);
    // Only the damaged Benched Pokémon is offered.
    assert_eq!(game.legal_actions(), vec![mine(Slot::Bench(0))]);
    game.step(&mine(Slot::Bench(0))).unwrap();
    game.step(&theirs(Slot::Active)).unwrap();
    assert_eq!(game.legal_actions(), vec![Action::ChooseNumber(3)]);
    game.step(&Action::ChooseNumber(3)).unwrap();
    assert_eq!(game.state.players[0].bench[0].damage, 0);
    assert_eq!(game.state.players[1].active.as_ref().unwrap().damage, 30);
    assert_eq!(game.state.turn, 4);
    // No damaged Benched Pokémon: nothing happens.
    s.players[0].bench = vec![mon(charmander())];
    let game = go(s.clone(), 0);
    assert_eq!(game.state.turn, 4);
    assert_eq!(game.state.players[1].active.as_ref().unwrap().damage, 0);
    // No Bench at all: nothing happens either.
    s.players[0].bench.clear();
    let game = go(s, 0);
    assert_eq!(game.state.turn, 4);
}

#[test]
fn perplexing_transfer_moves_all_counters_from_a_benched_ancient_pokemon() {
    // Flutter Mane SSP 96 (Perplexing Transfer): Walking Wake TWM 63 is Ancient, Charmander is not.
    let (wake, mane) = (print("TWM", "63"), print("SSP", "96"));
    let mut ours = duel(mane, &[Water, Water], vec![]);
    ours.players[0].bench = vec![
        damaged(wake, 50),
        damaged(charmander(), 30),
        mon(wake),
        damaged(mane, 20),
    ];
    let mut game = go(ours.clone(), 0);
    // Only the damaged Ancient Pokémon on the Bench: not Charmander, not the undamaged one.
    assert_eq!(
        game.legal_actions(),
        vec![mine(Slot::Bench(0)), mine(Slot::Bench(3))]
    );
    game.step(&mine(Slot::Bench(0))).unwrap();
    game.step(&theirs(Slot::Active)).unwrap();
    // All of them move: no choice of an amount.
    assert_eq!(game.legal_actions(), vec![Action::ChooseNumber(5)]);
    game.step(&Action::ChooseNumber(5)).unwrap();
    assert_eq!(damage_on(&game, 0, Slot::Bench(0)), 0);
    assert_eq!(damage_on(&game, 0, Slot::Bench(1)), 30);
    assert_eq!(damage_on(&game, 0, Slot::Bench(3)), 20);
    assert_eq!(damage_on(&game, 1, Slot::Active), 50);
    assert_eq!(counters(&game).len(), 2);
    assert_eq!(game.state.turn, 4);

    // No damaged Ancient Pokémon on the Bench: nothing is asked and nothing moves.
    ours.players[0].bench = vec![damaged(charmander(), 30), mon(wake)];
    let game = go(ours, 0);
    assert_eq!(game.state.turn, 4);
    assert_eq!(damage_on(&game, 1, Slot::Active), 0);
    assert_eq!(damage_on(&game, 0, Slot::Bench(0)), 30);
}

#[test]
fn undulating_slice_places_chosen_counters_and_hits_for_each() {
    // Walking Wake TWM 63 (Undulating Slice, 20 for each counter placed on itself), against
    // Dragapult ex (320 HP, no Weakness).
    let wake = print("TWM", "63");
    let s = setup(with_energy(wake, &[Water, Water, Water]), mon(dragapult()));
    let mut game = go(s.clone(), 1);
    // Any number from 0 to 9 (a "choose 1" of numbers).
    assert_eq!(
        effect_prompt(&game.state).unwrap().kind,
        PromptKind::ChooseMode
    );
    assert_eq!(
        game.legal_actions(),
        (0..=9).map(Action::ChooseNumber).collect::<Vec<_>>()
    );
    game.step(&Action::ChooseNumber(4)).unwrap();
    assert_eq!(damage_on(&game, 0, Slot::Active), 40);
    assert_eq!(counters(&game), vec![(0, Some(wake), 40)]);
    assert_eq!(hits(&game, 1), vec![(Some(dragapult()), 80)]);
    assert_eq!(game.state.turn, 4);

    // None: no counters and no damage.
    let mut game = go(s.clone(), 1);
    game.step(&Action::ChooseNumber(0)).unwrap();
    assert_eq!(damage_on(&game, 0, Slot::Active), 0);
    assert_eq!(damage_on(&game, 1, Slot::Active), 0);
    assert!(counters(&game).is_empty());
    assert_eq!(game.state.turn, 4);

    // Counters that Knock Out the attacker count too: the Knock Out comes after the attack.
    let mut hurt = s;
    hurt.players[0].active.as_mut().unwrap().damage = 50;
    hurt.players[0].bench = vec![mon(charmander())];
    let mut game = go(hurt, 1);
    game.step(&Action::ChooseNumber(9)).unwrap();
    assert_eq!(damage_on(&game, 1, Slot::Active), 180);
    assert_eq!(game.state.players[1].prizes.len(), 5);
    assert!(game.state.players[0].discard.contains(&wake));
}

#[test]
fn orbeetle_moves_a_counter_between_rockets_as_often_as_you_like() {
    let orbeetle = print("DRI", "89");
    let mut s = ability_base();
    let mut hurt = InPlay::new(orbeetle, 0);
    hurt.damage = 20;
    s.players[0].active = Some(hurt);
    s.players[0].bench = vec![InPlay::new(froakie(), 0)];
    let mut game = Game::from_state(s.clone(), 1);
    for n in 1..=2u16 {
        assert!(can_use(&game, Slot::Active));
        game.step(&use_ability(Slot::Active)).unwrap();
        // The source is one of my damaged Team Rocket's Pokémon.
        assert_eq!(game.legal_actions(), vec![mine_slot(Slot::Active)]);
        game.step(&mine_slot(Slot::Active)).unwrap();
        game.step(&mine_slot(Slot::Bench(0))).unwrap();
        assert_eq!(game.legal_actions(), vec![Action::ChooseNumber(1)]);
        game.step(&Action::ChooseNumber(1)).unwrap();
        assert!(in_main(&game));
        assert_eq!(damage_on(&game, 0, Slot::Bench(0)), 10 * n);
        assert_eq!(damage_on(&game, 0, Slot::Active), 20 - 10 * n);
    }
    // No damaged Team Rocket's Pokémon left: not offered.
    assert!(!can_use(&game, Slot::Active));
    // Damage on a Pokémon that is not a Team Rocket's one does not count; no Bench either.
    let mut other = s.clone();
    other.players[0].active.as_mut().unwrap().damage = 0;
    other.players[0].bench[0].damage = 30;
    assert!(!can_use(&Game::from_state(other, 1), Slot::Active));
    s.players[0].bench.clear();
    assert!(!can_use(&Game::from_state(s, 1), Slot::Active));
}
