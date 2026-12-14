//! Honchkrow deck Pokémon: Torment (`LockOppAttack`), Rocket Feathers, R Command,
//! Repelling Veil and Dark Frost.

use pkm_engine::actions::{Action, Side};
use pkm_engine::cards::EnergyType::{Darkness, Fire, Lightning, Psychic, Water};
use pkm_engine::cards::{CardId, card};
use pkm_engine::effects::PromptKind;
use pkm_engine::encode::action_name;
use pkm_engine::game::Game;
use pkm_engine::observe::effect_prompt;
use pkm_engine::state::{EventKind, InPlay, Rotation, Slot, State};
use pkm_engine::testing::{
    blank_state, coin_seed, energy, in_main, in_play, logged, options, print,
};

use crate::common::{
    dragapult, froakie, hits, kangaskhan, setup, sorted, trainer_base, with_energy,
};

fn murkrow() -> CardId {
    print("DRI", "127")
}

fn honchkrow() -> CardId {
    print("ASC", "127")
}

fn porygon2() -> CardId {
    print("DRI", "154")
}

fn articuno() -> CardId {
    print("DRI", "51")
}

fn zapdos() -> CardId {
    print("DRI", "70")
}

fn ariana() -> CardId {
    print("DRI", "171")
}

fn archer() -> CardId {
    print("DRI", "170")
}

fn petrel() -> CardId {
    print("DRI", "176")
}

fn boss() -> CardId {
    print("MEG", "114")
}

fn rocket_energy() -> CardId {
    print("DRI", "182")
}

fn mist() -> CardId {
    print("TEF", "161")
}

fn gwynn_target() -> CardId {
    print("PBL", "33")
}

fn munkidori() -> CardId {
    print("TWM", "95")
}

/// Team Rocket's Murkrow ready to use Torment (30).
fn torment() -> InPlay {
    with_energy(murkrow(), &[Darkness, Darkness])
}

fn phantom_dive() -> InPlay {
    with_energy(dragapult(), &[Fire, Psychic])
}

fn markers(game: &Game) -> Vec<(u8, Option<CardId>, i16)> {
    logged(game, EventKind::Marker)
}

#[test]
fn torment_locks_the_chosen_attack_next_turn() {
    let mut game = Game::from_state(setup(torment(), phantom_dive()), 1);
    game.step(&Action::Attack(1)).unwrap();
    assert_eq!(hits(&game, 1), vec![(Some(dragapult()), 30)]);
    // The attacker chooses among the defender's attacks; the choice is public.
    let prompt = effect_prompt(&game.state).unwrap();
    assert_eq!(prompt.kind, PromptKind::LockOppAttack);
    assert_eq!((prompt.count, prompt.max), (0, 1));
    assert_eq!(game.decision_player(), 0);
    assert_eq!(game.observe(0).decision[2], 25);
    assert_eq!(game.observe(1).decision[2], 25);
    assert_eq!(
        game.legal_actions(),
        vec![Action::Attack(0), Action::Attack(1)]
    );
    game.step(&Action::Attack(1)).unwrap();
    assert_eq!(markers(&game), vec![(1, Some(dragapult()), 1)]);
    // The opponent's turn: Phantom Dive is gone from the mask, Jet Headbutt is not.
    assert_eq!(game.decision_player(), 1);
    let legal = game.legal_actions();
    assert!(legal.contains(&Action::Attack(0)) && !legal.contains(&Action::Attack(1)));
    assert_eq!(game.observe(1).pokemon_feats[0][0][20], 2.0);
    // The turn after that, the lock is over.
    game.step(&Action::Attack(0)).unwrap();
    game.step(&Action::EndTurn).unwrap();
    assert_eq!(game.decision_player(), 1);
    assert!(game.legal_actions().contains(&Action::Attack(1)));
}

#[test]
fn torment_is_stopped_by_shields_and_names_the_opponents_attacks() {
    // Mist Energy and Hide 'n' Sneak: the damage lands, there is no decision and no marker.
    let mut mist_mon = in_play(dragapult(), &[energy(Fire), energy(Psychic)]);
    mist_mon.energy.push(mist());
    for defender in [mist_mon, InPlay::new(print("PBL", "34"), 0)] {
        let mut game = Game::from_state(setup(torment(), defender), 1);
        game.step(&Action::Attack(1)).unwrap();
        // (Weakness may change the amount; the damage is still dealt.)
        assert_eq!(hits(&game, 1).len(), 1);
        assert!(effect_prompt(&game.state).is_none());
        assert!(markers(&game).is_empty());
        assert_eq!(game.decision_player(), 1);
    }
    // Labels name the attacks of the Pokémon being locked, not the decider's own.
    let mut game = Game::from_state(setup(torment(), phantom_dive()), 1);
    game.step(&Action::Attack(1)).unwrap();
    assert_eq!(
        action_name(&game.state, 93),
        Some("Attack: Jet Headbutt".to_string())
    );
    assert_eq!(
        action_name(&game.state, 94),
        Some("Attack: Phantom Dive".to_string())
    );
}

fn honchkrow_ready() -> InPlay {
    with_energy(honchkrow(), &[Darkness, Darkness])
}

#[test]
fn rocket_feathers_and_r_command_count_team_rocket_supporters() {
    let mut s = setup(honchkrow_ready(), InPlay::new(kangaskhan(), 0));
    s.players[0].hand = vec![ariana(), archer(), boss()];
    // Two picks: 120 damage, both cards discarded, no Done needed.
    let mut game = Game::from_state(s.clone(), 1);
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(options(&game), (sorted(vec![ariana(), archer()]), true));
    game.step(&Action::ChooseCard(ariana())).unwrap();
    assert_eq!(options(&game), (vec![archer()], true));
    game.step(&Action::ChooseCard(archer())).unwrap();
    assert_eq!(hits(&game, 1), vec![(Some(kangaskhan()), 120)]);
    assert_eq!(logged(&game, EventKind::Discard).len(), 2);
    assert_eq!(game.state.players[0].hand, vec![boss()]);
    // One pick, then Done: 60.
    let mut game = Game::from_state(s.clone(), 1);
    game.step(&Action::Attack(0)).unwrap();
    game.step(&Action::ChooseCard(archer())).unwrap();
    game.step(&Action::Done).unwrap();
    assert_eq!(hits(&game, 1), vec![(Some(kangaskhan()), 60)]);
    // Done at once: no damage event.
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(0)).unwrap();
    game.step(&Action::Done).unwrap();
    assert!(hits(&game, 1).is_empty());
    assert!(logged(&game, EventKind::Discard).is_empty());
    // R Command: 20 for each Team Rocket's Supporter in my discard pile.
    let mut s = setup(
        in_play(porygon2(), &[energy(Water); 3]),
        InPlay::new(kangaskhan(), 0),
    );
    s.players[0].discard = vec![ariana(), petrel(), boss()];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(hits(&game, 1), vec![(Some(kangaskhan()), 40)]);
}

fn attacked(attacker: InPlay, index: u8, defender: InPlay, bench: Vec<InPlay>) -> Game {
    let mut s = setup(attacker, defender);
    s.players[1].bench = bench;
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(index)).unwrap();
    game
}

fn conditions(game: &Game) -> usize {
    logged(game, EventKind::Condition).len()
}

#[test]
fn repelling_veil_and_dark_frost() {
    let bend = with_energy(munkidori(), &[Psychic, Psychic]);
    let veil = vec![InPlay::new(articuno(), 0)];
    // A Basic Team Rocket's Pokémon is shielded from Mind Bend's Confusion, still takes the damage.
    let game = attacked(bend.clone(), 0, InPlay::new(murkrow(), 0), veil.clone());
    assert_eq!(hits(&game, 1), vec![(Some(murkrow()), 60)]);
    assert_eq!(conditions(&game), 0);
    assert_eq!(
        game.state.players[1].active.as_ref().unwrap().rotation,
        None
    );
    // Without Articuno in play the same Pokémon is confused.
    let game = attacked(bend.clone(), 0, InPlay::new(murkrow(), 0), Vec::new());
    assert_eq!(conditions(&game), 1);
    // A Stage 1 Team Rocket's Pokémon is not Basic: confused.
    let game = attacked(bend.clone(), 0, InPlay::new(honchkrow(), 0), veil.clone());
    assert_eq!(conditions(&game), 1);
    assert_eq!(
        game.state.players[1].active.as_ref().unwrap().rotation,
        Some(Rotation::Confused)
    );
    // Articuno shields itself too (Active); a non-Rocket Basic Pokémon is not shielded.
    let game = attacked(bend.clone(), 0, InPlay::new(articuno(), 0), Vec::new());
    assert_eq!(conditions(&game), 0);
    let game = attacked(bend, 0, InPlay::new(kangaskhan(), 0), veil);
    assert_eq!(conditions(&game), 1);
    // Dark Frost: 60 more with a Team Rocket's Energy attached, 60 without.
    let dealt = |attacker: InPlay, index: u8| {
        let game = attacked(attacker, index, InPlay::new(kangaskhan(), 0), Vec::new());
        hits(&game, 1)
    };
    let kanga = |n| vec![(Some(kangaskhan()), n)];
    let frost = in_play(articuno(), &[energy(Water), rocket_energy()]);
    assert_eq!(dealt(frost, 0), kanga(120));
    assert_eq!(
        dealt(in_play(articuno(), &[energy(Water); 3]), 0),
        kanga(60)
    );
    // Wicked Thunder (Zapdos) has the same text.
    let wicked = in_play(zapdos(), &[energy(Lightning), rocket_energy()]);
    assert_eq!(dealt(wicked, 1), kanga(120));
    assert_eq!(
        dealt(in_play(zapdos(), &[energy(Lightning); 3]), 1),
        kanga(60)
    );
}

#[test]
fn gwynn_ends_when_no_other_pokemon_can_be_discarded() {
    let mut s: State = blank_state(3, 0);
    for p in 0..2 {
        s.players[p].active = Some(InPlay::new(kangaskhan(), 0));
        s.players[p].deck = vec![energy(Water); 10];
        s.players[p].prizes = vec![energy(Water); 6];
    }
    let gwynn = print("PBL", "78");
    s.players[0].hand = vec![gwynn, gwynn_target(), print("SSP", "76"), energy(Water)];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::PlayTrainer(gwynn)).unwrap();
    assert_eq!(options(&game), (vec![gwynn_target()], false));
    // No Done decision after the only pick: the step ends and 3 cards are drawn.
    game.step(&Action::ChooseCard(gwynn_target())).unwrap();
    assert!(in_main(&game));
    assert_eq!(logged(&game, EventKind::Draw), vec![(0, None, 3)]);
}

fn giovanni() -> CardId {
    print("DRI", "174")
}

fn proton() -> CardId {
    print("DRI", "177")
}

fn transceiver() -> CardId {
    print("DRI", "178")
}

fn aarune() -> CardId {
    print("DLR", "89")
}

fn roto_stick() -> CardId {
    print("PRE", "127")
}

fn headset() -> CardId {
    print("SSP", "183")
}

fn factory() -> CardId {
    print("DRI", "173")
}

fn porygon() -> CardId {
    print("DRI", "153")
}

fn charmander() -> CardId {
    print("ASC", "20")
}

fn water() -> CardId {
    energy(Water)
}

fn can_play(game: &Game, c: CardId) -> bool {
    game.legal_actions().contains(&Action::PlayTrainer(c))
}

/// Turn 3, player 0 to act with `hand` and `active`; both decks hold 10 Water.
fn base(hand: Vec<CardId>, active: CardId) -> State {
    let mut s = setup(InPlay::new(active, 0), InPlay::new(charmander(), 0));
    s.players[0].hand = hand;
    s
}

fn drawn(game: &Game) -> Vec<(u8, Option<CardId>, i16)> {
    logged(game, EventKind::Draw)
}

#[test]
fn ariana_draws_to_five_or_eight() {
    let hand = vec![ariana(), charmander()];
    // All my Pokémon are Team Rocket's: 5, then 8 (two Draw events).
    let mut s = base(hand.clone(), murkrow());
    s.players[0].bench = vec![InPlay::new(porygon(), 0)];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::PlayTrainer(ariana())).unwrap();
    assert_eq!(game.state.players[0].hand.len(), 8);
    assert_eq!(drawn(&game), vec![(0, None, 4), (0, None, 3)]);
    // One Charmander on the Bench: only up to 5.
    let mut s = base(hand, murkrow());
    s.players[0].bench = vec![InPlay::new(charmander(), 0)];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::PlayTrainer(ariana())).unwrap();
    assert_eq!(game.state.players[0].hand.len(), 5);
    assert_eq!(drawn(&game), vec![(0, None, 4)]);
}

/// Turn 4, player 1 knocks out my Active (`mine`, 60 damage on it) with Jet Headbutt; I promote
/// my Charmander, and it is my turn 5 with Archer and 3 more cards in hand.
fn after_knock_out(mine: CardId) -> Game {
    let mut s = blank_state(4, 1);
    let mut active = InPlay::new(mine, 0);
    active.damage = 60;
    s.players[0].active = Some(active);
    s.players[0].bench = vec![InPlay::new(charmander(), 0)];
    s.players[1].active = Some(with_energy(dragapult(), &[Fire]));
    for pl in &mut s.players {
        pl.deck = vec![water(); 10];
        pl.prizes = vec![water(); 6];
    }
    s.players[0].hand = vec![archer(), charmander(), charmander(), charmander()];
    s.players[1].hand = vec![water(); 6];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(0)).unwrap();
    let promote = game.legal_actions()[0].clone();
    game.step(&promote).unwrap();
    assert_eq!((game.state.turn, game.decision_player()), (5, 0));
    game
}

#[test]
fn archer_needs_a_team_rockets_knock_out() {
    // My Team Rocket's Murkrow was knocked out last turn: both hands are shuffled in, 5 and 3.
    let mut game = after_knock_out(murkrow());
    assert!(can_play(&game, archer()));
    game.step(&Action::PlayTrainer(archer())).unwrap();
    assert_eq!(game.state.players[0].hand.len(), 5);
    assert_eq!(game.state.players[1].hand.len(), 3);
    // A Charmander knocked out instead: ko_last_turn is set, but no Team Rocket's Pokémon.
    let game = after_knock_out(charmander());
    assert!(game.state.ko_last_turn[0]);
    assert!(!can_play(&game, archer()));
    // A Team Rocket's knock out two turns ago is over.
    let mut game = after_knock_out(murkrow());
    game.step(&Action::EndTurn).unwrap();
    game.step(&Action::EndTurn).unwrap();
    assert_eq!((game.state.turn, game.decision_player()), (7, 0));
    assert!(!can_play(&game, archer()));
}

#[test]
fn giovanni_switches_rockets_then_gusts() {
    let rocket_bench = |opp_bench: Vec<InPlay>| {
        let mut s = base(vec![giovanni()], murkrow());
        s.players[0].bench = vec![InPlay::new(charmander(), 0), InPlay::new(porygon(), 0)];
        s.players[1].bench = opp_bench;
        s
    };
    let mine = |i| Action::ChooseSlot {
        side: Side::Mine,
        slot: Slot::Bench(i),
    };
    let theirs = |i| Action::ChooseSlot {
        side: Side::Theirs,
        slot: Slot::Bench(i),
    };
    let opp = vec![InPlay::new(froakie(), 0), InPlay::new(charmander(), 0)];
    let mut game = Game::from_state(rocket_bench(opp), 1);
    game.step(&Action::PlayTrainer(giovanni())).unwrap();
    // Only the Team Rocket's Porygon can come in; then I pick the opponent's new Active.
    assert_eq!(game.legal_actions(), vec![mine(1)]);
    game.step(&mine(1)).unwrap();
    assert_eq!(game.legal_actions(), vec![theirs(0), theirs(1)]);
    game.step(&theirs(1)).unwrap();
    assert!(in_main(&game));
    let me = &game.state.players[0];
    assert_eq!(me.active.as_ref().unwrap().cards, vec![porygon()]);
    assert_eq!(me.bench[1].cards, vec![murkrow()]);
    let them = game.state.players[1].active.as_ref().unwrap();
    assert_eq!(them.cards, vec![charmander()]);
    // Their Bench is empty: just the switch.
    let mut game = Game::from_state(rocket_bench(Vec::new()), 1);
    game.step(&Action::PlayTrainer(giovanni())).unwrap();
    game.step(&mine(1)).unwrap();
    assert!(in_main(&game));
    // A Charmander Active, or no Team Rocket's Pokémon on the Bench: not playable.
    let mut s = rocket_bench(Vec::new());
    s.players[0].active = Some(InPlay::new(charmander(), 0));
    assert!(!can_play(&Game::from_state(s, 1), giovanni()));
    let mut s = rocket_bench(Vec::new());
    s.players[0].bench = vec![InPlay::new(charmander(), 0)];
    assert!(!can_play(&Game::from_state(s, 1), giovanni()));
}

/// https://compendium.pokegym.net/ruling/2154/: "If your opponent's chosen Benched Pokemon is
/// Cetitan ex, then Team Rocket's Giovanni's effect will be blocked ... You will still switch your
/// Team Rocket Pokemon either way." The shielded Cetitan ex may be chosen; nothing is switched in.
#[test]
fn giovanni_may_choose_a_shielded_benched_pokemon_and_still_switches_rockets() {
    let cetitan_ex = print("DRI", "65");
    let mut s = base(vec![giovanni()], murkrow());
    s.players[0].bench = vec![InPlay::new(porygon(), 0)];
    s.players[1].bench = vec![InPlay::new(cetitan_ex, 0), InPlay::new(froakie(), 0)];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::PlayTrainer(giovanni())).unwrap();
    game.step(&Action::ChooseSlot {
        side: Side::Mine,
        slot: Slot::Bench(0),
    })
    .unwrap();
    let theirs = |i| Action::ChooseSlot {
        side: Side::Theirs,
        slot: Slot::Bench(i),
    };
    assert_eq!(game.legal_actions(), vec![theirs(0), theirs(1)]);
    game.step(&theirs(0)).unwrap();
    assert!(in_main(&game));
    let me = &game.state.players[0];
    assert_eq!(me.active.as_ref().unwrap().cards, vec![porygon()]);
    let them = &game.state.players[1];
    assert_eq!(them.active.as_ref().unwrap().cards, vec![charmander()]);
    assert_eq!(them.bench[0].cards, vec![cetitan_ex]);
}

#[test]
fn proton_may_be_played_on_the_first_turn() {
    let mut s = blank_state(1, 0);
    for pl in &mut s.players {
        pl.active = Some(InPlay::new(charmander(), 0));
        pl.prizes = vec![water(); 6];
    }
    s.players[0].hand = vec![proton(), boss()];
    s.players[0].deck = vec![
        water(),
        honchkrow(),
        charmander(),
        porygon(),
        articuno(),
        murkrow(),
    ];
    s.players[1].deck = vec![water(); 10];
    let mut game = Game::from_state(s.clone(), 1);
    assert!(can_play(&game, proton()));
    assert!(!can_play(&game, boss()));
    game.step(&Action::PlayTrainer(proton())).unwrap();
    let basics = sorted(vec![porygon(), articuno(), murkrow()]);
    assert_eq!(options(&game), (basics, true));
    game.step(&Action::ChooseCard(murkrow())).unwrap();
    game.step(&Action::ChooseCard(porygon())).unwrap();
    game.step(&Action::ChooseCard(articuno())).unwrap();
    assert!(in_main(&game));
    assert_eq!(logged(&game, EventKind::Reveal).len(), 3);
    assert_eq!(game.state.players[0].hand.len(), 4);
    // Done after one pick.
    let mut game = Game::from_state(s.clone(), 1);
    game.step(&Action::PlayTrainer(proton())).unwrap();
    game.step(&Action::ChooseCard(murkrow())).unwrap();
    game.step(&Action::Done).unwrap();
    assert!(in_main(&game));
    // The second player may play any Supporter on turn 2 (Proton is a normal one there).
    let mut later = s;
    later.turn = 2;
    later.current = 1;
    later.first_player = 0;
    later.players[1].hand = vec![proton()];
    later.players[1].deck = vec![murkrow(), water()];
    assert!(can_play(&Game::from_state(later, 1), proton()));
    // On turn 3 it is a normal Supporter.
    let mut third = blank_state(3, 0);
    third.players[0].hand = vec![proton()];
    third.players[0].deck = vec![murkrow(), water()];
    for pl in &mut third.players {
        pl.active = Some(InPlay::new(charmander(), 0));
        pl.prizes = vec![water(); 6];
    }
    assert!(can_play(&Game::from_state(third, 1), proton()));
}

#[test]
fn rocket_and_supporter_searches() {
    let mut s = base(
        vec![transceiver(), aarune(), roto_stick(), headset()],
        murkrow(),
    );
    s.players[0].deck = vec![
        water(),
        water(),
        ariana(),
        charmander(),
        boss(),
        factory(),
        water(),
    ];
    // Transceiver: Team Rocket's Supporters only.
    let mut game = Game::from_state(s.clone(), 1);
    game.step(&Action::PlayTrainer(transceiver())).unwrap();
    assert_eq!(options(&game), (vec![ariana()], true));
    // Aarune: Supporters and Stadiums, up to 3.
    let mut game = Game::from_state(s.clone(), 1);
    game.step(&Action::PlayTrainer(aarune())).unwrap();
    let all = sorted(vec![ariana(), boss(), factory()]);
    assert_eq!(options(&game), (all, true));
    game.step(&Action::ChooseCard(boss())).unwrap();
    game.step(&Action::ChooseCard(factory())).unwrap();
    game.step(&Action::ChooseCard(ariana())).unwrap();
    assert!(in_main(&game));
    assert_eq!(game.state.players[0].hand.len(), 6);
    // Roto-Stick: the top 4 are [Water, Boss, Charmander, Ariana]; only the Supporters.
    s.players[0].deck = vec![water(), water(), ariana(), charmander(), boss(), water()];
    let mut game = Game::from_state(s.clone(), 1);
    game.step(&Action::PlayTrainer(roto_stick())).unwrap();
    assert_eq!(options(&game), (sorted(vec![ariana(), boss()]), true));
    game.step(&Action::ChooseCard(ariana())).unwrap();
    game.step(&Action::Done).unwrap();
    assert!(in_main(&game));
    let p = &game.state.players[0];
    assert!(p.hand.contains(&ariana()) && p.deck.len() == 5 && p.deck.contains(&boss()));
    let reveals = logged(&game, EventKind::Reveal);
    assert!(reveals.iter().any(|e| e.1 == Some(ariana())));
    assert_eq!(logged(&game, EventKind::Shuffle).len(), 1);
    // Every card looked at is taken: nothing goes back, so the deck is not shuffled (rulebook
    // update of February 2026).
    let mut all_taken = s.clone();
    all_taken.players[0].deck = vec![ariana(), boss()];
    let mut game = Game::from_state(all_taken, 1);
    game.step(&Action::PlayTrainer(roto_stick())).unwrap();
    game.step(&Action::ChooseCard(ariana())).unwrap();
    game.step(&Action::ChooseCard(boss())).unwrap();
    assert!(in_main(&game));
    assert!(game.state.players[0].deck.is_empty());
    assert!(logged(&game, EventKind::Shuffle).is_empty());
    // Miracle Headset: from the discard pile, a pick is required first.
    s.players[0].discard = vec![ariana(), boss(), charmander()];
    let mut game = Game::from_state(s.clone(), 1);
    game.step(&Action::PlayTrainer(headset())).unwrap();
    assert_eq!(options(&game), (sorted(vec![ariana(), boss()]), false));
    game.step(&Action::ChooseCard(boss())).unwrap();
    assert_eq!(options(&game), (vec![ariana()], true));
    game.step(&Action::Done).unwrap();
    assert!(in_main(&game));
    // No Supporter in the discard pile: not playable.
    s.players[0].discard = vec![charmander()];
    assert!(!can_play(&Game::from_state(s, 1), headset()));
}

#[test]
fn torment_does_nothing_against_repelling_veil() {
    // A Basic Team Rocket's Active with Articuno on the Bench: no decision, no marker.
    let veil = vec![InPlay::new(articuno(), 0)];
    let game = attacked(torment(), 1, InPlay::new(murkrow(), 0), veil);
    assert!(effect_prompt(&game.state).is_none());
    assert!(markers(&game).is_empty());
    assert_eq!(game.decision_player(), 1);
}

#[test]
fn archer_ignores_a_checkup_knock_out() {
    // The Pokémon Checkup is between turns: Poison knocking out my Team Rocket's Murkrow after
    // the opponent's turn is not a Knock Out "during your opponent's last turn".
    let mut s = blank_state(4, 1);
    let mut active = InPlay::new(murkrow(), 0);
    active.damage = card(murkrow()).hp - 10;
    active.poisoned = true;
    s.players[0].active = Some(active);
    s.players[0].bench = vec![InPlay::new(charmander(), 0)];
    s.players[1].active = Some(InPlay::new(charmander(), 0));
    for pl in &mut s.players {
        pl.deck = vec![water(); 10];
        pl.prizes = vec![water(); 6];
    }
    s.players[0].hand = vec![archer()];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::EndTurn).unwrap();
    let promote = game.legal_actions()[0].clone();
    game.step(&promote).unwrap();
    assert_eq!((game.state.turn, game.decision_player()), (5, 0));
    assert_eq!(logged(&game, EventKind::KnockOut).len(), 1);
    assert_eq!(game.state.ko_last_turn, [false, false]);
    assert!(!can_play(&game, archer()));
}

fn public_reveals(game: &Game) -> Vec<CardId> {
    let events = game.state.events.iter();
    let public = events.filter(|e| e.kind == EventKind::Reveal && e.private_to.is_none());
    public.filter_map(|e| e.card).collect()
}

#[test]
fn trainer_searches_reveal_publicly_and_roto_stick_edges() {
    let mut s = base(vec![transceiver(), aarune(), roto_stick()], murkrow());
    s.players[0].deck = vec![water(), ariana(), boss(), factory(), water()];
    let mut game = Game::from_state(s.clone(), 1);
    game.step(&Action::PlayTrainer(transceiver())).unwrap();
    game.step(&Action::ChooseCard(ariana())).unwrap();
    assert_eq!(public_reveals(&game), vec![ariana()]);
    let mut game = Game::from_state(s.clone(), 1);
    game.step(&Action::PlayTrainer(aarune())).unwrap();
    game.step(&Action::ChooseCard(boss())).unwrap();
    game.step(&Action::ChooseCard(factory())).unwrap();
    game.step(&Action::Done).unwrap();
    assert_eq!(public_reveals(&game), vec![boss(), factory()]);
    // Roto-Stick: no Supporter in the top 4: only Done, and the cards go back.
    s.players[0].deck = vec![water(), charmander(), water(), water(), charmander()];
    let mut game = Game::from_state(s.clone(), 1);
    game.step(&Action::PlayTrainer(roto_stick())).unwrap();
    assert_eq!(options(&game), (Vec::new(), true));
    game.step(&Action::Done).unwrap();
    assert!(in_main(&game));
    assert_eq!(game.state.players[0].deck.len(), 5);
    assert!(public_reveals(&game).is_empty());
    // Fewer than 4 cards in the deck: it looks at what is there.
    s.players[0].deck = vec![water(), boss()];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::PlayTrainer(roto_stick())).unwrap();
    assert_eq!(options(&game), (vec![boss()], true));
    game.step(&Action::ChooseCard(boss())).unwrap();
    game.step(&Action::Done).unwrap();
    assert!(in_main(&game));
    assert_eq!(game.state.players[0].deck, vec![water()]);
    assert!(game.state.players[0].hand.contains(&boss()));
}

#[test]
fn wicked_impact_counts_a_team_rocket_supporter() {
    // Team Rocket's Kangaskhan ex ASC 162 Wicked Impact (index 1, [C, C, C]): 120, +100 after a
    // Supporter with "Team Rocket" in its name.
    let dealt = |played: Option<CardId>| {
        let mut s = setup(
            with_energy(print("ASC", "162"), &[Water; 3]),
            InPlay::new(dragapult(), 0),
        );
        s.flags.supporter = played;
        let mut game = Game::from_state(s, 1);
        game.step(&Action::Attack(1)).unwrap();
        hits(&game, 1)[0].1
    };
    assert_eq!(dealt(None), 120);
    assert_eq!(dealt(Some(ariana())), 220);
    assert_eq!(dealt(Some(archer())), 220);
    // Another Supporter does not count.
    assert_eq!(dealt(Some(boss())), 120);
}

#[test]
fn team_rockets_great_ball_finds_an_evolution_or_a_basic_by_the_coin() {
    let ball = print("DRI", "175");
    let (houndour, houndoom) = (print("DRI", "37"), print("DRI", "38"));
    let mut s = trainer_base(3);
    s.players[0].hand = vec![ball];
    s.players[0].deck = vec![houndour, houndoom, froakie(), print("PFL", "12")];
    let play = Action::PlayTrainer(ball);
    for (heads, found) in [(true, houndoom), (false, houndour)] {
        let mut game = Game::from_state(s.clone(), coin_seed(&s, &play, heads));
        game.step(&play).unwrap();
        // Only the matching Team Rocket's Pokémon is offered.
        assert_eq!(options(&game).0, vec![found]);
        game.step(&Action::ChooseCard(found)).unwrap();
        assert!(in_main(&game));
        assert_eq!(game.state.players[0].hand, vec![found]);
        assert_eq!(logged(&game, EventKind::Shuffle).len(), 1);
    }

    // Nothing of Team Rocket's in the deck: nothing is found.
    s.players[0].deck = vec![froakie()];
    let mut game = Game::from_state(s, 1);
    game.step(&play).unwrap();
    assert!(game.state.players[0].hand.is_empty());
}
