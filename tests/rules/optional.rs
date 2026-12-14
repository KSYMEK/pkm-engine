//! "You may ..." attacks (attack templates, `Op::MayFor`): the attacking player is always asked
//! (Yes / Done); a cost for more damage is paid before the damage, an effect after it.

use crate::common::*;
use pkm_engine::actions::Action;
use pkm_engine::cards::CardId;
use pkm_engine::cards::EnergyType::{
    self, Fighting, Fire, Grass, Lightning, Metal, Psychic, Water,
};
use pkm_engine::effects::{MarkerKind, PromptKind};
use pkm_engine::game::Game;
use pkm_engine::observe::effect_prompt;
use pkm_engine::state::{EventKind, InPlay, Rotation, Slot, State};
use pkm_engine::testing::{energy, logged, print};

fn mon(card: CardId) -> InPlay {
    InPlay::new(card, 0)
}

/// `attacker` (with `types` attached) against a Dragapult ex (320 HP, no Weakness).
fn duel(attacker: CardId, types: &[EnergyType]) -> State {
    setup(with_energy(attacker, types), mon(dragapult()))
}

fn go(s: State, index: u8) -> Game {
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(index)).unwrap();
    game
}

fn yes_or_done(game: &Game) {
    assert_eq!(game.legal_actions(), vec![Action::Yes, Action::Done]);
    let p = effect_prompt(&game.state).unwrap();
    assert_eq!(p.kind, PromptKind::UseAbility);
    assert_eq!((p.count, p.max), (0, 1));
}

fn attached(game: &Game, player: usize) -> Vec<CardId> {
    game.state.players[player]
        .active
        .as_ref()
        .unwrap()
        .energy
        .clone()
}

/// `ChooseCard` for each distinct card, ascending by id.
fn sorted_choices(cards: &[CardId]) -> Vec<Action> {
    sorted(cards.to_vec())
        .into_iter()
        .map(Action::ChooseCard)
        .collect()
}

#[test]
fn optional_costs_for_more_damage() {
    // Mega Manectric ex MEG 158 Riotous Blasting (index 1) [L x3] vs Kangaskhan (no Weakness).
    let make = || {
        let attacker = with_energy(print("MEG", "158"), &[Lightning; 3]);
        setup(attacker, mon(kangaskhan()))
    };
    let mut game = go(make(), 1);
    yes_or_done(&game);
    assert!(hits(&game, 1).is_empty());
    game.step(&Action::Yes).unwrap();
    // (The 330 Knocks Out Kangaskhan: only my 3 Energy count.)
    let mine = logged(&game, EventKind::Discard)
        .into_iter()
        .filter(|e| e.0 == 0);
    assert_eq!(mine.count(), 3);
    assert!(attached(&game, 0).is_empty());
    assert_eq!(hits(&game, 1), vec![(Some(kangaskhan()), 330)]);
    let mut game = go(make(), 1);
    game.step(&Action::Done).unwrap();
    assert_eq!(hits(&game, 1), vec![(Some(kangaskhan()), 200)]);
    assert_eq!(attached(&game, 0).len(), 3);

    // Zarude SSP 11 Jungle Whip (index 1): Yes puts the 3 Energy into my hand.
    let mut game = go(duel(print("SSP", "11"), &[Grass; 3]), 1);
    yes_or_done(&game);
    game.step(&Action::Yes).unwrap();
    assert_eq!(game.state.players[0].hand.len(), 3);
    assert_eq!(logged(&game, EventKind::ToHand).len(), 3);
    assert!(attached(&game, 0).is_empty());
    assert_eq!(hits(&game, 1), vec![(Some(dragapult()), 160)]);
    let mut game = go(duel(print("SSP", "11"), &[Grass; 3]), 1);
    game.step(&Action::Done).unwrap();
    assert_eq!(hits(&game, 1), vec![(Some(dragapult()), 80)]);
    assert_eq!(attached(&game, 0).len(), 3);

    // Dialga MEG 95 Chrono Burst (index 1): Yes shuffles the 3 Energy into my deck.
    let mut game = go(duel(print("MEG", "95"), &[Metal; 3]), 1);
    yes_or_done(&game);
    game.step(&Action::Yes).unwrap();
    assert_eq!(game.state.players[0].deck.len(), 13);
    assert_eq!(logged(&game, EventKind::Shuffle).len(), 1);
    assert_eq!(hits(&game, 1), vec![(Some(dragapult()), 160)]);
    let mut game = go(duel(print("MEG", "95"), &[Metal; 3]), 1);
    game.step(&Action::Done).unwrap();
    assert_eq!(hits(&game, 1), vec![(Some(dragapult()), 80)]);
    assert!(logged(&game, EventKind::Shuffle).is_empty());

    // Gurdurr TWM 104 Superpower (index 1): Yes is 80, then 30 to itself; Done is 50.
    let types = [Fighting, Water, Water];
    let gurdurr = print("TWM", "104");
    let mut game = go(duel(gurdurr, &types), 1);
    yes_or_done(&game);
    game.step(&Action::Yes).unwrap();
    assert_eq!(hits(&game, 1), vec![(Some(dragapult()), 80)]);
    assert_eq!(hits(&game, 0), vec![(Some(gurdurr), 30)]);
    let mut game = go(duel(gurdurr, &types), 1);
    game.step(&Action::Done).unwrap();
    assert_eq!(hits(&game, 1), vec![(Some(dragapult()), 50)]);
    assert!(hits(&game, 0).is_empty());

    // Copperajah SFA 42 Nasal Lariat: Yes is 230 and it can't attack during my next turn.
    let mut game = go(duel(print("SFA", "42"), &[Metal; 4]), 0);
    yes_or_done(&game);
    game.step(&Action::Yes).unwrap();
    assert_eq!(hits(&game, 1), vec![(Some(dragapult()), 230)]);
    let mine = game.state.players[0].active.as_ref().unwrap();
    let kinds: Vec<MarkerKind> = mine.markers.iter().map(|m| m.kind).collect();
    assert_eq!(kinds, vec![MarkerKind::CantAttack]);
    let mut game = go(duel(print("SFA", "42"), &[Metal; 4]), 0);
    game.step(&Action::Done).unwrap();
    assert_eq!(hits(&game, 1), vec![(Some(dragapult()), 130)]);
    assert!(
        game.state.players[0]
            .active
            .as_ref()
            .unwrap()
            .markers
            .is_empty()
    );
}

#[test]
fn optional_self_damage_comes_after_the_damage_and_both_knock_outs_resolve() {
    // Gurdurr (100 HP, 80 damage on it) boosts to 80: Dragapult (280 damage on it) takes the
    // 80 first, then Gurdurr takes 30 itself; both Active Pokémon are Knocked Out together.
    let gurdurr = print("TWM", "104");
    let mut attacker = with_energy(gurdurr, &[Fighting, Water, Water]);
    attacker.damage = 80;
    let mut defender = mon(dragapult());
    defender.damage = 280;
    let mut s = setup(attacker, defender);
    s.players[0].bench = vec![mon(charmander())];
    s.players[1].bench = vec![mon(charmander())];
    let mut game = go(s, 1);
    game.step(&Action::Yes).unwrap();
    let order = logged(&game, EventKind::Damage);
    assert_eq!(
        order,
        vec![(1, Some(dragapult()), 80), (0, Some(gurdurr), 30)]
    );
    // Both took Prizes (2 for Dragapult ex, 1 for Gurdurr).
    assert_eq!(game.state.players[0].prizes.len(), 4);
    assert_eq!(game.state.players[1].prizes.len(), 5);
}

#[test]
fn optional_effects_after_the_damage() {
    // Pawmot PFL 34 Voltaic Fist: 130 first, then Yes / Done.
    let types = [Lightning, Lightning];
    let pawmot = print("PFL", "34");
    let mut game = go(duel(pawmot, &types), 0);
    assert_eq!(hits(&game, 1), vec![(Some(dragapult()), 130)]);
    yes_or_done(&game);
    game.step(&Action::Yes).unwrap();
    assert_eq!(hits(&game, 0), vec![(Some(pawmot), 60)]);
    let rotation = game.state.players[1].active.as_ref().unwrap().rotation;
    assert!(matches!(rotation, Some(Rotation::Paralyzed { .. })));
    let mut game = go(duel(pawmot, &types), 0);
    game.step(&Action::Done).unwrap();
    assert!(hits(&game, 0).is_empty());
    assert_eq!(
        game.state.players[1].active.as_ref().unwrap().rotation,
        None
    );

    // Cyclizar ex SSP 228 Zircon Road (index 1): Yes draws 5.
    let types = [Grass, Fire, Psychic];
    let mut game = go(duel(print("SSP", "228"), &types), 1);
    yes_or_done(&game);
    game.step(&Action::Yes).unwrap();
    // (Their draw for the new turn comes after mine.)
    assert_eq!(logged(&game, EventKind::Draw)[0], (0, None, 5));
    assert_eq!(game.state.players[0].hand.len(), 5);
    let mut game = go(duel(print("SSP", "228"), &types), 1);
    game.step(&Action::Done).unwrap();
    assert!(logged(&game, EventKind::Draw).iter().all(|e| e.0 == 1));

    // Squawkabilly DRI 160 Push Down: Yes, then the OPPONENT picks their new Active.
    let mut s = duel(print("DRI", "160"), &[Water]);
    s.players[1].bench = vec![mon(charmander())];
    let mut game = go(s, 0);
    yes_or_done(&game);
    game.step(&Action::Yes).unwrap();
    assert_eq!(game.state.decision_player(), 1);
    assert_eq!(
        effect_prompt(&game.state).unwrap().kind,
        PromptKind::SwitchMine
    );
    game.step(&mine(Slot::Bench(0))).unwrap();
    let top = game.state.players[1].active.as_ref().unwrap().top_card();
    assert_eq!(top, charmander());
    // No Bench: Yes does nothing and the turn passes.
    let mut game = go(duel(print("DRI", "160"), &[Water]), 0);
    game.step(&Action::Yes).unwrap();
    assert_eq!(game.state.turn, 4);

    // Meowstic CRI 37 Tricky Steps: an Energy of their Active moves to their Bench.
    let mut s = duel(print("CRI", "37"), &[Psychic, Water]);
    s.players[1].active.as_mut().unwrap().energy = vec![water(), energy(Fire)];
    s.players[1].bench = vec![mon(charmander())];
    let mut game = go(s, 0);
    yes_or_done(&game);
    game.step(&Action::Yes).unwrap();
    let p = effect_prompt(&game.state).unwrap();
    assert_eq!((p.kind, p.count, p.max), (PromptKind::MoveEnergy, 0, 2));
    assert_eq!(
        game.legal_actions(),
        sorted_choices(&[water(), energy(Fire)])
    );
    game.step(&Action::ChooseCard(water())).unwrap();
    let p = effect_prompt(&game.state).unwrap();
    assert_eq!((p.count, p.max), (1, 2));
    assert_eq!(game.legal_actions(), vec![theirs(Slot::Bench(0))]);
    game.step(&theirs(Slot::Bench(0))).unwrap();
    assert_eq!(game.state.players[1].bench[0].energy, vec![water()]);
    assert_eq!(attached(&game, 1), vec![energy(Fire)]);

    // Unfezant TEF 135 Opposing Winds: 2 Energy of their Active go to their hand, one at a time.
    let mut s = duel(print("TEF", "135"), &[Water, Water]);
    s.players[1].active.as_mut().unwrap().energy = vec![water(), energy(Fire)];
    let mut game = go(s, 0);
    game.step(&Action::Yes).unwrap();
    let p = effect_prompt(&game.state).unwrap();
    assert_eq!((p.kind, p.count, p.max), (PromptKind::DiscardEnergy, 0, 2));
    game.step(&Action::ChooseCard(water())).unwrap();
    assert_eq!(game.legal_actions(), vec![Action::ChooseCard(energy(Fire))]);
    game.step(&Action::ChooseCard(energy(Fire))).unwrap();
    // (+1: their draw for the new turn.)
    assert_eq!(game.state.players[1].hand.len(), 3);
    assert!(attached(&game, 1).is_empty());
    assert_eq!(logged(&game, EventKind::ToHand).len(), 2);
    // Only 1 Energy attached: one pick, then it is over.
    let mut s = duel(print("TEF", "135"), &[Water, Water]);
    s.players[1].active.as_mut().unwrap().energy = vec![water()];
    let mut game = go(s, 0);
    game.step(&Action::Yes).unwrap();
    game.step(&Action::ChooseCard(water())).unwrap();
    assert_eq!(game.state.turn, 4);
    assert_eq!(game.state.players[1].hand.len(), 2);

    // Octillery JTG 34 Aqua Wash ("an Energy"): one pick; Mist Energy protects their Active.
    let mut s = duel(print("JTG", "34"), &[Water]);
    s.players[1].active.as_mut().unwrap().energy = vec![water(), energy(Fire)];
    let mut game = go(s, 0);
    game.step(&Action::Yes).unwrap();
    game.step(&Action::ChooseCard(water())).unwrap();
    assert_eq!(game.state.turn, 4);
    assert_eq!(game.state.players[1].hand.len(), 2);
    let mut s = duel(print("JTG", "34"), &[Water]);
    s.players[1].active.as_mut().unwrap().energy = vec![print("TEF", "161")];
    let mut game = go(s, 0);
    yes_or_done(&game);
    game.step(&Action::Yes).unwrap();
    assert_eq!(game.state.turn, 4);
    assert_eq!(game.state.players[1].hand.len(), 1);
    assert_eq!(attached(&game, 1).len(), 1);
}

#[test]
fn discard_any_number_from_hand() {
    // Slowpoke PBL 29 All-You-Can-Yeet: any number of cards, one at a time, Done when I want.
    let ball = print("MEG", "131");
    let mut s = duel(print("PBL", "29"), &[Psychic]);
    s.players[0].hand = vec![ball, water(), water()];
    let mut game = go(s, 0);
    let mut expected = sorted_choices(&[ball, water()]);
    expected.push(Action::Done);
    assert_eq!(game.legal_actions(), expected);
    assert_eq!(
        effect_prompt(&game.state).unwrap().kind,
        PromptKind::DiscardFromHand
    );
    game.step(&Action::ChooseCard(water())).unwrap();
    assert_eq!(game.legal_actions(), expected);
    assert_eq!(effect_prompt(&game.state).unwrap().count, 1);
    // "Any number": no cap.
    assert_eq!(effect_prompt(&game.state).unwrap().max, u8::MAX);
    game.step(&Action::Done).unwrap();
    assert_eq!(logged(&game, EventKind::Discard).len(), 1);
    assert_eq!(game.state.players[0].hand.len(), 2);
    assert_eq!(game.state.turn, 4);

    // The whole hand can go.
    let mut s = duel(print("PBL", "29"), &[Psychic]);
    s.players[0].hand = vec![ball, water()];
    let mut game = go(s, 0);
    game.step(&Action::ChooseCard(water())).unwrap();
    game.step(&Action::ChooseCard(ball)).unwrap();
    assert_eq!(game.state.turn, 4);
    assert!(game.state.players[0].hand.is_empty());

    // An empty hand asks nothing.
    let game = go(duel(print("PBL", "29"), &[Psychic]), 0);
    assert_eq!(game.state.turn, 4);
}

#[test]
fn weaponized_swords_counts_revealed_honedge_doublade_and_aegislash() {
    // Doublade POR 57 (60 for each card revealed), against Dragapult ex.
    let (honedge, doublade, aegislash) =
        (print("POR", "56"), print("POR", "57"), print("POR", "58"));
    let mut s = duel(doublade, &[Water, Water]);
    s.players[0].hand = vec![honedge, honedge, doublade, aegislash, charmander(), water()];
    let mut game = go(s.clone(), 0);
    // Only the three names, once each; `Done` always.
    let mut names = vec![honedge, doublade, aegislash];
    names.sort();
    assert_eq!(trainer_options(&game), (names, true));
    assert_eq!(
        effect_prompt(&game.state).unwrap().kind,
        PromptKind::DiscardFromHand
    );
    // The opponent learns nothing from the open decision.
    assert_eq!(game.observe(1).choices, [0; 64]);
    game.step(&Action::ChooseCard(honedge)).unwrap();
    // The second Honedge is still offered; revealed cards are public.
    assert!(trainer_options(&game).0.contains(&honedge));
    game.step(&Action::ChooseCard(honedge)).unwrap();
    assert!(!trainer_options(&game).0.contains(&honedge));
    game.step(&Action::ChooseCard(aegislash)).unwrap();
    assert_eq!(logged(&game, EventKind::Reveal).len(), 3);
    game.step(&Action::Done).unwrap();
    assert_eq!(hits(&game, 1), vec![(Some(dragapult()), 180)]);
    // The cards go back to the hand.
    let hand = sorted(game.state.players[0].hand.clone());
    assert_eq!(hand, sorted(s.players[0].hand.clone()));
    assert_eq!(game.state.turn, 4);

    // Nothing revealed: no damage. A hand without them still asks (only `Done`), so the open
    // decision does not tell the opponent what is in the hand.
    let mut game = go(s.clone(), 0);
    game.step(&Action::Done).unwrap();
    assert!(hits(&game, 1).is_empty());
    s.players[0].hand = vec![charmander(), water()];
    let mut game = go(s.clone(), 0);
    assert_eq!(trainer_options(&game), (Vec::new(), true));
    game.step(&Action::Done).unwrap();
    assert!(hits(&game, 1).is_empty());
    assert_eq!(game.state.turn, 4);
    // An empty hand: nothing to ask.
    s.players[0].hand.clear();
    let game = go(s, 0);
    assert_eq!(game.state.turn, 4);
    assert!(hits(&game, 1).is_empty());
}

#[test]
fn colorful_whip_counts_the_different_types_of_revealed_pokemon() {
    // Kecleon DLR 83 (30 for each different type revealed), against Dragapult ex.
    let (kecleon, ball) = (print("DLR", "83"), print("MEG", "131"));
    let (froak, charmeleon) = (froakie(), print("PFL", "12"));
    let mut s = duel(kecleon, &[Water, Water]);
    s.players[0].hand = vec![charmander(), charmeleon, froak, dragapult(), water(), ball];
    let mut game = go(s.clone(), 0);
    // Pokémon only; Charmander and Charmeleon share a type, so both are offered at first.
    let mut pokemon = vec![charmander(), charmeleon, froak, dragapult()];
    pokemon.sort();
    assert_eq!(trainer_options(&game), (pokemon, true));
    game.step(&Action::ChooseCard(charmander())).unwrap();
    // A second Fire Pokémon is not offered any more.
    assert!(!trainer_options(&game).0.contains(&charmeleon));
    assert!(!trainer_options(&game).0.contains(&charmander()));
    game.step(&Action::ChooseCard(froak)).unwrap();
    game.step(&Action::ChooseCard(dragapult())).unwrap();
    // Nothing else is left to reveal: only `Done`.
    assert_eq!(trainer_options(&game), (Vec::new(), true));
    game.step(&Action::Done).unwrap();
    assert_eq!(hits(&game, 1), vec![(Some(dragapult()), 90)]);
    assert_eq!(
        sorted(game.state.players[0].hand.clone()),
        sorted(s.players[0].hand.clone())
    );
    assert_eq!(game.state.turn, 4);

    // No Pokémon in hand: no damage.
    s.players[0].hand = vec![water(), ball];
    let mut game = go(s, 0);
    game.step(&Action::Done).unwrap();
    assert!(hits(&game, 1).is_empty());
    assert_eq!(game.state.turn, 4);
}

#[test]
fn jumping_uppercut_shuffles_this_pokemon_for_more_damage() {
    // Poliwrath TWM 43 Jumping Uppercut (index 1) 120+: Yes is 240, then Poliwrath and its Energy
    // go into the deck (one shuffle); Done is 120 and it stays.
    let make = || {
        let mut s = duel(print("TWM", "43"), &[Water, Water]);
        s.players[0].bench = vec![mon(charmander())];
        s
    };
    let mut game = go(make(), 1);
    yes_or_done(&game);
    assert!(hits(&game, 1).is_empty());
    game.step(&Action::Yes).unwrap();
    assert_eq!(hits(&game, 1), vec![(Some(dragapult()), 240)]);
    assert_eq!(game.state.players[0].deck.len(), 13);
    assert_eq!(logged(&game, EventKind::Shuffle).len(), 1);
    assert_eq!(game.state.players[0].bench.len(), 1);
    // Poliwrath left the Active Spot (the Charmander must be promoted).
    assert!(game.state.players[0].active.is_none());
    let mut game = go(make(), 1);
    game.step(&Action::Done).unwrap();
    assert_eq!(hits(&game, 1), vec![(Some(dragapult()), 120)]);
    assert_eq!(attached(&game, 0).len(), 2);
    assert_eq!(game.state.players[0].deck.len(), 10);
    assert!(logged(&game, EventKind::Shuffle).is_empty());
}

#[test]
fn shooting_moons_adds_40_for_each_energy_card_discarded_from_the_hand() {
    // Mega Clefable ex POR 31 Shooting Moons (120) [P, P]: up to 4 Energy cards from my hand.
    let clefable = print("POR", "31");
    let make = |hand: Vec<CardId>| {
        let mut s = duel(clefable, &[Psychic, Psychic]);
        s.players[0].hand = hand;
        s
    };
    let fire = energy(Fire);
    let mut game = go(make(vec![water(), fire, charmander(), water()]), 0);
    // Only Energy cards (one of each kind), `Done` any time.
    assert_eq!(trainer_options(&game), (sorted(vec![water(), fire]), true));
    assert_eq!(
        effect_prompt(&game.state).unwrap().kind,
        PromptKind::DiscardFromHand
    );
    assert_eq!(effect_prompt(&game.state).unwrap().max, 4);
    game.step(&Action::ChooseCard(water())).unwrap();
    game.step(&Action::ChooseCard(fire)).unwrap();
    game.step(&Action::Done).unwrap();
    assert_eq!(hits(&game, 1), vec![(Some(dragapult()), 200)]);
    assert_eq!(game.state.players[0].hand, vec![charmander(), water()]);
    assert_eq!(game.state.turn, 4);
    // Done at once: the printed damage only.
    let mut game = go(make(vec![water(), fire]), 0);
    game.step(&Action::Done).unwrap();
    assert_eq!(hits(&game, 1), vec![(Some(dragapult()), 120)]);
    assert_eq!(game.state.players[0].hand.len(), 2);
    // Five Energy cards: the fourth discard ends the choice (4 x 40 more).
    let mut game = go(make(vec![water(); 5]), 0);
    for _ in 0..4 {
        game.step(&Action::ChooseCard(water())).unwrap();
    }
    assert_eq!(hits(&game, 1), vec![(Some(dragapult()), 280)]);
    assert_eq!(game.state.players[0].hand, vec![water()]);
    // No Energy card in my hand: no question.
    let game = go(make(vec![charmander()]), 0);
    assert_eq!(hits(&game, 1), vec![(Some(dragapult()), 120)]);
    assert_eq!(game.state.turn, 4);
}

#[test]
fn purging_strike_may_discard_the_hand_for_120_more_damage() {
    // Veluza ex JTG 43 Purging Strike (120, index 1) [W, W, C]: discard my hand, 120 more.
    let veluza = print("JTG", "43");
    let make = |hand: Vec<CardId>| {
        let mut s = duel(veluza, &[Water, Water, Water]);
        s.players[0].hand = hand;
        s
    };
    let mut game = go(make(vec![water(), charmander(), water()]), 1);
    yes_or_done(&game);
    game.step(&Action::Yes).unwrap();
    assert_eq!(hits(&game, 1), vec![(Some(dragapult()), 240)]);
    assert!(game.state.players[0].hand.is_empty());
    assert_eq!(game.state.players[0].discard.len(), 3);
    assert_eq!(logged(&game, EventKind::Discard).len(), 3);
    assert_eq!(game.state.turn, 4);
    // Done: nothing is discarded, no bonus.
    let mut game = go(make(vec![water(), charmander()]), 1);
    game.step(&Action::Done).unwrap();
    assert_eq!(hits(&game, 1), vec![(Some(dragapult()), 120)]);
    assert_eq!(game.state.players[0].hand.len(), 2);
    // An empty hand: no question, no bonus.
    let game = go(make(Vec::new()), 1);
    assert_eq!(hits(&game, 1), vec![(Some(dragapult()), 120)]);
    assert_eq!(game.state.turn, 4);
}

#[test]
fn discard_basic_energy_from_hand_or_the_attack_does_nothing() {
    // Lurantis DRI 14 (2 Basic Grass, 130) and Ceruledge PFL 20 (4 Basic Fire, 220).
    for (card, index, t, n, damage) in [
        (print("DRI", "14"), 1u8, Grass, 2usize, 130i16),
        (print("PFL", "20"), 0, Fire, 4, 220),
    ] {
        let e = energy(t);
        let mut s = duel(card, &[t]);
        let mut hand = vec![e; n + 1];
        hand.push(energy(Water));
        s.players[0].hand = hand;
        let mut game = go(s, index);
        for k in 0..n {
            // Only Basic Energy of the type is offered, one card at a time.
            assert_eq!(game.legal_actions(), vec![Action::ChooseCard(e)]);
            assert_eq!(
                effect_prompt(&game.state).map(|p| (p.kind, p.count)),
                Some((PromptKind::DiscardFromHand, k as u8))
            );
            game.step(&Action::ChooseCard(e)).unwrap();
        }
        assert_eq!(game.state.players[0].hand, vec![e, energy(Water)]);
        assert_eq!(game.state.players[0].discard.len(), n);
        assert_eq!(logged(&game, EventKind::Discard).len(), n);
        assert_eq!(hits(&game, 1), vec![(Some(dragapult()), damage)]);
        assert_eq!(game.state.turn, 4);

        // One card short: nothing is discarded and the attack does nothing.
        let mut s = duel(card, &[t]);
        let mut hand = vec![e; n - 1];
        hand.push(energy(Water));
        s.players[0].hand = hand.clone();
        let game = go(s, index);
        assert_eq!(game.state.players[0].hand, hand);
        assert!(game.state.players[0].discard.is_empty());
        assert!(hits(&game, 1).is_empty());
        assert_eq!(game.state.turn, 4);
    }
}

#[test]
fn discard_a_basic_energy_from_hand_or_the_attack_does_nothing() {
    // Decidueye SFA 5 Power Shot (index 1): a Basic Grass Energy card, then 170.
    let grass = energy(Grass);
    let mut s = duel(print("SFA", "5"), &[Grass]);
    s.players[0].hand = vec![grass, energy(Water)];
    let mut game = go(s, 1);
    assert_eq!(game.legal_actions(), vec![Action::ChooseCard(grass)]);
    game.step(&Action::ChooseCard(grass)).unwrap();
    assert_eq!(game.state.players[0].hand, vec![energy(Water)]);
    assert_eq!(game.state.players[0].discard, vec![grass]);
    assert_eq!(hits(&game, 1), vec![(Some(dragapult()), 170)]);

    // No Basic Grass Energy in the hand: nothing is discarded, no damage.
    let mut s = duel(print("SFA", "5"), &[Grass]);
    s.players[0].hand = vec![energy(Water)];
    let game = go(s, 1);
    assert_eq!(game.state.players[0].hand, vec![energy(Water)]);
    assert!(game.state.players[0].discard.is_empty());
    assert!(hits(&game, 1).is_empty());
    assert_eq!(game.state.turn, 4);
}

#[test]
fn discard_up_to_energy_from_hand_counts_for_damage() {
    // Skarmory PBL 60 Steel Cutter (index 0): up to 2 Basic Metal Energy cards, 40 each.
    let (metal, spiky) = (energy(Metal), print("JTG", "159"));
    let mut s = duel(print("PBL", "60"), &[Metal]);
    s.players[0].hand = vec![metal, metal, energy(Water), spiky];
    let mut game = go(s.clone(), 0);
    // Only a Basic Metal Energy card is offered; `Done` always.
    assert_eq!(
        game.legal_actions(),
        vec![Action::ChooseCard(metal), Action::Done]
    );
    assert_eq!(
        effect_prompt(&game.state).map(|p| (p.kind, p.count, p.max)),
        Some((PromptKind::DiscardFromHand, 0, 2))
    );
    game.step(&Action::ChooseCard(metal)).unwrap();
    game.step(&Action::Done).unwrap();
    assert_eq!(hits(&game, 1), vec![(Some(dragapult()), 40)]);
    assert_eq!(game.state.players[0].discard, vec![metal]);
    assert_eq!(
        game.state.players[0].hand,
        vec![metal, energy(Water), spiky]
    );
    assert_eq!(game.state.turn, 4);
    // Two cards reach the limit: no `Done` needed, 80 damage.
    let mut game = go(s.clone(), 0);
    game.step(&Action::ChooseCard(metal)).unwrap();
    game.step(&Action::ChooseCard(metal)).unwrap();
    assert_eq!(hits(&game, 1), vec![(Some(dragapult()), 80)]);
    assert_eq!(game.state.turn, 4);
    // `Done` at once: nothing is discarded and no damage is dealt.
    let mut game = go(s.clone(), 0);
    game.step(&Action::Done).unwrap();
    assert!(hits(&game, 1).is_empty());
    assert_eq!(game.state.players[0].hand.len(), 4);
    assert_eq!(game.state.turn, 4);
    // No Basic Metal Energy in the hand: nothing is asked, no damage.
    s.players[0].hand = vec![energy(Water), spiky];
    let game = go(s, 0);
    assert!(hits(&game, 1).is_empty());
    assert_eq!(game.state.turn, 4);

    // Mawile POR 32 Double Eater (index 0): up to 2 Energy cards of any kind, 60 each.
    let mut s = duel(print("POR", "32"), &[Psychic, Water]);
    s.players[0].hand = vec![energy(Water), spiky, print("MEG", "131")];
    let mut game = go(s.clone(), 0);
    let mut expected = sorted_choices(&[energy(Water), spiky]);
    expected.push(Action::Done);
    assert_eq!(game.legal_actions(), expected);
    game.step(&Action::ChooseCard(spiky)).unwrap();
    game.step(&Action::ChooseCard(energy(Water))).unwrap();
    assert_eq!(hits(&game, 1), vec![(Some(dragapult()), 120)]);
    assert_eq!(game.state.players[0].hand, vec![print("MEG", "131")]);
    // No Energy card in the hand: nothing is asked.
    s.players[0].hand = vec![print("MEG", "131")];
    let game = go(s, 0);
    assert!(hits(&game, 1).is_empty());
    assert_eq!(game.state.turn, 4);
}
