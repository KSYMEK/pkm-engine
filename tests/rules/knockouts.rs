//! Knock Outs by an attack's effect and the Victory Symbol win (attack templates,
//! `Op::KnockOut`, `Op::WinGame`).

use crate::common::*;
use pkm_engine::actions::Action;
use pkm_engine::cards::EnergyType::{Darkness, Fighting, Metal, Psychic, Water};
use pkm_engine::cards::{CardId, card};
use pkm_engine::game::Game;
use pkm_engine::state::{EventKind, GameResult, InPlay, State};
use pkm_engine::testing::{logged, print};

fn mon(card: CardId) -> InPlay {
    InPlay::new(card, 0)
}

fn mist() -> CardId {
    print("TEF", "161")
}

fn haxorus_card() -> CardId {
    print("BLK", "147")
}

/// Player 0 attacks with `attacker`; both sides have a Benched Pokémon.
fn duel(attacker: InPlay, defender: InPlay) -> State {
    let mut s = setup(attacker, defender);
    s.players[0].bench.push(mon(froakie()));
    s.players[1].bench.push(mon(froakie()));
    s
}

fn attack(s: State, index: u8) -> Game {
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(index)).unwrap();
    game
}

fn prizes_taken(game: &Game, player: u8) -> Vec<i16> {
    let all = logged(game, EventKind::Prizes);
    all.iter().filter(|e| e.0 == player).map(|e| e.2).collect()
}

fn haxorus() -> InPlay {
    with_energy(haxorus_card(), &[Fighting, Metal, Fighting])
}

fn kos(game: &Game) -> usize {
    logged(game, EventKind::KnockOut).len()
}

#[test]
fn knock_out_effects() {
    // Haxorus BLK 147 Axe Blast (index 1) vs a Basic Pokémon: Knocked Out, 1 Prize, no damage.
    let game = attack(duel(haxorus(), mon(charmander())), 1);
    assert_eq!(logged(&game, EventKind::KnockOut).len(), 1);
    assert_eq!(logged(&game, EventKind::KnockOut)[0].0, 1);
    assert_eq!(prizes_taken(&game, 0), vec![1]);
    assert!(logged(&game, EventKind::Damage).is_empty());
    // Not by damage from an attack.
    assert_eq!(game.state.ko_by_attack, [false, false]);
    // A Stage 2 is not Knocked Out.
    let game = attack(duel(haxorus(), mon(dragapult())), 1);
    assert_eq!(kos(&game), 0);
    assert_eq!(game.state.players[1].active.as_ref().unwrap().damage, 0);

    // Mega Darkrai ex PBL 120 Abyss Eye (index 1) vs a Poisoned Kangaskhan ex.
    let darkrai = || with_energy(print("PBL", "120"), &[Darkness; 3]);
    let mut poisoned = mon(kangaskhan());
    poisoned.poisoned = true;
    let game = attack(duel(darkrai(), poisoned.clone()), 1);
    assert_eq!(kos(&game), 1);
    let worth = card(kangaskhan()).prize_value as i16;
    assert_eq!(prizes_taken(&game, 0), vec![worth]);
    // Not affected: nothing.
    let game = attack(duel(darkrai(), mon(kangaskhan())), 1);
    assert_eq!(kos(&game), 0);
    // Protected by Mist Energy: nothing.
    poisoned.energy = vec![mist()];
    let game = attack(duel(darkrai(), poisoned), 1);
    assert_eq!(kos(&game), 0);
    assert!(game.state.players[1].active.is_some());

    // Mega Absol ex MEG 180 Terminal Period (index 0): exactly 6 damage counters.
    let absol = || with_energy(print("MEG", "180"), &[Darkness; 2]);
    for (damage, ko) in [(60, 1), (50, 0), (70, 0)] {
        let mut target = mon(kangaskhan());
        target.damage = damage;
        let game = attack(duel(absol(), target), 0);
        assert_eq!(kos(&game), ko, "damage {damage}");
    }
}

#[test]
fn knock_out_effect_ignores_a_raised_max_hp() {
    // Damage becomes the max HP, not the printed HP: a Tool raising HP is counted. Haxorus
    // KOs a Charmander (80 HP, 180 with it) holding Hero's Cape (+100 HP).
    let charm = print("TEF", "152");
    let mut target = mon(charmander());
    target.tool = Some(charm);
    let game = attack(duel(haxorus(), target), 1);
    assert_eq!(kos(&game), 1);
    assert_eq!(game.state.ko_by_attack, [false, false]);
}

#[test]
fn both_actives_knocked_out_take_prizes_both_ways() {
    // Annihilape SSP 100 Destined Fight (index 1).
    let ape = || with_energy(print("SSP", "100"), &[Fighting, Fighting]);
    let game = attack(duel(ape(), mon(charmander())), 1);
    assert_eq!(logged(&game, EventKind::KnockOut).len(), 2);
    assert_eq!(prizes_taken(&game, 0), vec![1]);
    assert_eq!(prizes_taken(&game, 1), vec![1]);
    // Both promote, the current player first.
    assert_eq!(game.legal_actions().len(), 1);
    // Both with 1 Prize card left: a tie.
    let mut s = duel(ape(), mon(charmander()));
    s.players[0].prizes.truncate(1);
    s.players[1].prizes.truncate(1);
    let game = attack(s, 1);
    assert_eq!(game.result(), Some(GameResult::Tie));
    // The other Active holds Mist Energy: only Annihilape is Knocked Out.
    let mut shielded = mon(charmander());
    shielded.energy = vec![mist()];
    let game = attack(duel(ape(), shielded), 1);
    assert_eq!(logged(&game, EventKind::KnockOut).len(), 1);
    assert_eq!(prizes_taken(&game, 1), vec![1]);
    assert!(prizes_taken(&game, 0).is_empty());
    assert!(game.state.players[1].active.is_some());
}

#[test]
fn victory_symbol_wins_at_one_prize() {
    // N's Sigilyph JTG 64 Victory Symbol (index 1).
    let sigilyph = || with_energy(print("JTG", "64"), &[Psychic, Psychic, Psychic]);
    let mut s = duel(sigilyph(), mon(dragapult()));
    s.players[0].prizes.truncate(1);
    let mut game = attack(s, 1);
    assert_eq!(game.result(), Some(GameResult::Win(0)));
    assert!(game.state.pending.is_empty());
    assert!(game.state.effects.is_empty());
    assert!(game.state.queued.is_empty());
    assert!(game.step(&Action::Done).is_err());
    // Two Prize cards left: nothing happens, the turn passes.
    let mut s = duel(sigilyph(), mon(dragapult()));
    s.players[0].prizes.truncate(2);
    let game = attack(s, 1);
    assert_eq!(game.result(), None);
    assert_eq!(game.state.current, 1);
}

#[test]
fn an_attack_and_its_recoil_that_take_both_last_prizes_tie() {
    // Gurdurr TWM 104 boosted by 80 hits Dragapult ex for the Knock Out, then hurts itself for
    // 30 and is Knocked Out too: each player takes their last Prize cards at once.
    let mut attacker = with_energy(print("TWM", "104"), &[Fighting, Water, Water]);
    attacker.damage = 80;
    let mut defender = mon(dragapult());
    defender.damage = 280;
    let mut s = duel(attacker, defender);
    s.players[0].prizes.truncate(1);
    s.players[1].prizes.truncate(1);
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(1)).unwrap();
    game.step(&Action::Yes).unwrap();
    assert_eq!(game.result(), Some(GameResult::Tie));
}
