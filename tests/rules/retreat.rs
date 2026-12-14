//! Retreat Cost: every source goes through `passive::retreat_cost`. Each case checks the
//! legality of `Retreat` and the cards the automatic payment discards.

use pkm_engine::actions::Action;
use pkm_engine::cards::CardId;
use pkm_engine::cards::EnergyType::{Fire, Grass, Metal, Water};
use pkm_engine::game::Game;
use pkm_engine::state::{EventKind, InPlay, State};
use pkm_engine::testing::{coin_seed, energy, in_play, logged, print};

use crate::common::{charmander, froakie, latias, setup};

/// Stage 1 Colorless, Retreat Cost 3, 140 HP.
fn dudunsparce() -> CardId {
    print("TEF", "129")
}
fn rescue_board() -> CardId {
    print("TEF", "159")
}
fn gemstone() -> CardId {
    print("SCR", "137")
}
fn toedscruel() -> CardId {
    print("JTG", "89")
}
fn zoroark() -> CardId {
    print("30C", "96")
}
fn ariados() -> CardId {
    print("TWM", "5")
}
fn chandelure() -> CardId {
    print("PBL", "38")
}
fn charmeleon() -> CardId {
    print("PFL", "12")
}
fn agile_charmander() -> CardId {
    print("PFL", "11")
}
fn psyduck() -> CardId {
    print("ASC", "39")
}
fn resort() -> CardId {
    print("PR-SV", "45")
}
fn wimpod() -> CardId {
    print("DLR", "10")
}
fn archaludon() -> CardId {
    print("SCR", "107")
}
fn beldum() -> CardId {
    print("TEF", "113")
}
fn magnetic_metal() -> CardId {
    print("CRI", "85")
}
fn legacy() -> CardId {
    print("TWM", "167")
}
fn tower() -> CardId {
    print("TWM", "153")
}
fn flutter_mane() -> CardId {
    print("TEF", "78")
}

fn holding(mut mon: InPlay, tool: CardId) -> InPlay {
    mon.tools = vec![tool];
    mon
}

/// `mon` is my Active, a Froakie waits on my Bench (first), then `bench`; their Active is a Froakie.
fn board(mon: InPlay, bench: &[CardId]) -> State {
    let mut s = setup(mon, InPlay::new(froakie(), 0));
    s.players[0].bench.push(InPlay::new(froakie(), 0));
    for &c in bench {
        s.players[0].bench.push(InPlay::new(c, 0));
    }
    s
}

/// What `Retreat` costs the current player: `None` when it is not legal, else the Energy cards
/// the automatic payment discarded (a Retreat with nothing to choose pays at once).
fn paid(s: &State) -> Option<usize> {
    let mut game = Game::from_state(s.clone(), 1);
    let retreat = Action::Retreat { to: 0 };
    if !game.legal_actions().contains(&retreat) {
        return None;
    }
    game.step(&retreat).unwrap();
    assert!(game.state.pending.is_empty(), "payment needs a decision");
    Some(logged(&game, EventKind::Discard).len())
}

/// The Retreat Cost in Water Energy: the fewest Water cards that make `Retreat` legal.
fn cost(s: &State) -> usize {
    let mut s = s.clone();
    let cur = s.current;
    for n in 0..=7 {
        s.players[cur].active.as_mut().unwrap().energy = vec![energy(Water); n];
        if paid(&s).is_some() {
            return n;
        }
    }
    panic!("no Retreat Cost up to 7");
}

#[test]
fn retreat_cost_sources_add_up() {
    // Rescue Board: Charmander ASC 20 (1) free, Dudunsparce (3) 2, 30 HP left free.
    let s = board(holding(InPlay::new(charmander(), 0), rescue_board()), &[]);
    assert_eq!(cost(&s), 0);
    let s = board(holding(InPlay::new(dudunsparce(), 0), rescue_board()), &[]);
    assert_eq!(cost(&s), 2);
    let mut hurt = holding(InPlay::new(dudunsparce(), 0), rescue_board());
    hurt.damage = 110;
    assert_eq!(cost(&board(hurt, &[])), 0);

    // Gravity Gemstone on my Active: mine 1 + 1; theirs (current = 1) printed 3 + 1.
    let s = board(holding(InPlay::new(charmander(), 0), gemstone()), &[]);
    assert_eq!(cost(&s), 2);
    let mut s = board(holding(InPlay::new(charmander(), 0), gemstone()), &[]);
    s.players[1].active = Some(InPlay::new(dudunsparce(), 0));
    s.players[1].bench.push(InPlay::new(froakie(), 0));
    s.current = 1;
    assert_eq!(cost(&s), 4);
    // The Gemstone on a Benched Pokémon does nothing.
    let mut s = board(InPlay::new(charmander(), 0), &[]);
    s.players[0].bench[0] = holding(InPlay::new(froakie(), 0), gemstone());
    assert_eq!(cost(&s), 1);

    // Toedscruel and Zoroark on my Bench lower my Active; they stack per Pokémon, minimum 0.
    let s = board(InPlay::new(dudunsparce(), 0), &[toedscruel()]);
    assert_eq!(cost(&s), 1);
    let s = board(InPlay::new(dudunsparce(), 0), &[toedscruel(), toedscruel()]);
    assert_eq!(cost(&s), 0);
    let s = board(InPlay::new(dudunsparce(), 0), &[zoroark()]);
    assert_eq!(cost(&s), 1);
    // The holder in the Active Spot does nothing for itself.
    let s = board(InPlay::new(toedscruel(), 0), &[]);
    assert_eq!(cost(&s), 2);

    // Their Ariados (Big Net) and Mega Chandelure ex on their Bench raise my Active.
    let mut s = board(InPlay::new(charmeleon(), 0), &[]);
    s.players[1].bench.push(InPlay::new(ariados(), 0));
    assert_eq!(cost(&s), 3);
    let mut s = board(InPlay::new(charmander(), 0), &[]);
    s.players[1].bench.push(InPlay::new(ariados(), 0));
    assert_eq!(cost(&s), 1);
    s.players[1].bench.push(InPlay::new(chandelure(), 0));
    assert_eq!(cost(&s), 2);
    // Mine on my own Bench does nothing to me.
    let s = board(InPlay::new(charmeleon(), 0), &[ariados()]);
    assert_eq!(cost(&s), 2);

    // Paradise Resort: Psyduck free, Charmander 1.
    let mut s = board(InPlay::new(psyduck(), 0), &[]);
    s.stadium = Some((resort(), 1));
    assert_eq!(cost(&s), 0);
    s.players[0].active = Some(InPlay::new(charmander(), 0));
    assert_eq!(cost(&s), 1);

    // Agile: no Energy card, no Retreat Cost; one Fire makes it 2, out of reach.
    let s = board(InPlay::new(agile_charmander(), 0), &[]);
    assert_eq!(paid(&s), Some(0));
    let s = board(in_play(agile_charmander(), &[energy(Fire)]), &[]);
    assert_eq!(paid(&s), None);
    let s = board(
        in_play(agile_charmander(), &[energy(Fire), energy(Fire)]),
        &[],
    );
    assert_eq!(paid(&s), Some(2));

    // Wimpod (3): free while they have a Pokémon ex in play.
    let mut s = board(InPlay::new(wimpod(), 0), &[]);
    assert_eq!(cost(&s), 3);
    s.players[1].bench.push(InPlay::new(latias(), 0));
    assert_eq!(cost(&s), 0);

    // Archaludon on my Bench: Metal (also Legacy) free, Fire 1; Magnetic Metal frees a Metal holder.
    let metal = |attached: &[CardId]| board(in_play(beldum(), attached), &[archaludon()]);
    assert_eq!(paid(&metal(&[energy(Metal)])), Some(0));
    assert_eq!(paid(&metal(&[energy(Fire)])), Some(1));
    assert_eq!(paid(&metal(&[legacy()])), Some(0));
    assert_eq!(paid(&metal(&[])), None);
    let s = board(in_play(beldum(), &[magnetic_metal()]), &[]);
    assert_eq!(paid(&s), Some(0));
    let s = board(in_play(charmander(), &[magnetic_metal()]), &[]);
    assert_eq!(paid(&s), Some(1));

    // "No Retreat Cost" beats "more": Gravity Gemstone and Agile without Energy.
    let s = board(holding(InPlay::new(agile_charmander(), 0), gemstone()), &[]);
    assert_eq!(paid(&s), Some(0));
}

#[test]
fn retreat_sources_respect_ability_and_tool_locks() {
    // Jamming Tower: Rescue Board and Gravity Gemstone do nothing.
    let mut s = board(holding(InPlay::new(dudunsparce(), 0), rescue_board()), &[]);
    s.stadium = Some((tower(), 1));
    assert_eq!(cost(&s), 3);
    let mut s = board(holding(InPlay::new(charmander(), 0), gemstone()), &[]);
    s.stadium = Some((tower(), 1));
    assert_eq!(cost(&s), 1);

    // Their Active Flutter Mane: my Active Charmander PFL 11 loses Agile (cost 2) ...
    let mut s = board(InPlay::new(agile_charmander(), 0), &[]);
    s.players[1].active = Some(InPlay::new(flutter_mane(), 0));
    assert_eq!(paid(&s), None);
    assert_eq!(cost(&s), 2);
    // ... my Benched Toedscruel still lowers my Active.
    let mut s = board(InPlay::new(dudunsparce(), 0), &[toedscruel()]);
    s.players[1].active = Some(InPlay::new(flutter_mane(), 0));
    assert_eq!(cost(&s), 1);
}

#[test]
fn drum_beating_raises_attack_and_retreat_costs() {
    use crate::common::dragapult;
    // Rillaboom TWM 16 Drum Beating (index 0, [G]): 60; during their next turn the Defending
    // Pokémon's attacks cost [C] more and so does its Retreat Cost.
    let reply = |energy_count: usize, hit: bool| {
        let mut s = setup(
            in_play(print("TWM", "16"), &[energy(Grass)]),
            in_play(dragapult(), &vec![energy(Water); energy_count]),
        );
        s.players[1].bench.push(InPlay::new(froakie(), 0));
        let mut game = Game::from_state(s, 1);
        if hit {
            game.step(&Action::Attack(0)).unwrap();
            assert_eq!((game.state.turn, game.state.current), (4, 1));
        } else {
            game.step(&Action::EndTurn).unwrap();
        }
        let actions = game.legal_actions();
        let attack = actions.contains(&Action::Attack(0));
        let retreat = actions.iter().any(|a| matches!(a, Action::Retreat { .. }));
        (attack, retreat)
    };
    // Dragapult ex: Jet Headbutt costs [C], Retreat Cost 1.
    assert_eq!(reply(1, false), (true, true));
    assert_eq!(reply(1, true), (false, false));
    assert_eq!(reply(2, true), (true, true));
}

fn goodra() -> CardId {
    print("CRI", "68")
}

#[test]
fn slimy_sliding_makes_their_retreat_fail_on_tails_and_keeps_the_energy() {
    // My Active Charmander (Retreat Cost 1) retreats into a Froakie; their Bench holds Goodra.
    let mut s = board(in_play(charmander(), &[energy(Fire)]), &[]);
    s.players[1].bench.push(InPlay::new(goodra(), 0));
    let retreat = Action::Retreat { to: 0 };

    // Tails: no Energy is discarded and nobody is switched; the retreat for the turn is used up.
    let mut game = Game::from_state(s.clone(), coin_seed(&s, &retreat, false));
    game.step(&retreat).unwrap();
    assert!(game.state.pending.is_empty());
    let me = &game.state.players[0];
    assert_eq!(me.active.as_ref().unwrap().top_card(), charmander());
    assert_eq!(me.active.as_ref().unwrap().energy, vec![energy(Fire)]);
    assert!(logged(&game, EventKind::Discard).is_empty());
    assert_eq!(logged(&game, EventKind::CoinFlip), vec![(0, None, 0)]);
    assert!(
        !game
            .legal_actions()
            .iter()
            .any(|a| matches!(a, Action::Retreat { .. }))
    );

    // Heads: the retreat happens as usual.
    let mut game = Game::from_state(s.clone(), coin_seed(&s, &retreat, true));
    game.step(&retreat).unwrap();
    assert_eq!(
        game.state.players[0].active.as_ref().unwrap().top_card(),
        froakie()
    );
    assert_eq!(logged(&game, EventKind::Discard).len(), 1);

    // Two Goodra: the effect doesn't stack, one coin.
    let mut two = s.clone();
    two.players[1].bench.push(InPlay::new(goodra(), 0));
    let mut game = Game::from_state(two, 1);
    game.step(&retreat).unwrap();
    assert_eq!(logged(&game, EventKind::CoinFlip).len(), 1);

    // Goodra only slows their opponent: my own Goodra's retreat is not flipped for.
    let mut own = board(in_play(charmander(), &[energy(Fire)]), &[goodra()]);
    own.players[1].bench.clear();
    let mut game = Game::from_state(own, 1);
    game.step(&retreat).unwrap();
    assert!(logged(&game, EventKind::CoinFlip).is_empty());
    assert_eq!(
        game.state.players[0].active.as_ref().unwrap().top_card(),
        froakie()
    );
}
