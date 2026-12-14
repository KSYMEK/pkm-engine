//! Knock Outs by an attack's effect and the Victory Symbol win (attack templates,
//! `Op::KnockOut`, `Op::WinGame`).

use crate::common::*;
use pkm_engine::actions::Action;
use pkm_engine::cards::EnergyType::{Darkness, Fighting, Fire, Metal, Psychic, Water};
use pkm_engine::cards::{CardId, card};
use pkm_engine::game::Game;
use pkm_engine::state::{EventKind, GameResult, InPlay, Slot, State};
use pkm_engine::testing::{coin_seed, logged, print};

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

#[test]
fn durable_body_survives_on_heads() {
    // Annihilape PBL 41 (150 HP) takes Eon Blade (200).
    let ape = print("PBL", "41");
    let blade = || with_energy(latias(), &[Psychic; 3]);
    let attack0 = Action::Attack(0);
    let s = duel(blade(), mon(ape));
    for (heads, dealt, knocked_out) in [(true, 140, 0), (false, 200, 1)] {
        let seed = coin_seed(&s, &attack0, heads);
        let mut game = Game::from_state(s.clone(), seed);
        game.step(&attack0).unwrap();
        assert_eq!(hits(&game, 1), vec![(Some(ape), dealt)]);
        assert_eq!(logged(&game, EventKind::KnockOut).len(), knocked_out);
        assert_eq!(logged(&game, EventKind::CoinFlip).len(), 1);
        // The same seed gives the same game.
        let mut again = Game::from_state(s.clone(), seed);
        again.step(&attack0).unwrap();
        assert_eq!(again.state, game.state);
    }
    // Damaged: it needs no full HP. 50 HP left, 200 would Knock it Out; heads leaves 10.
    let mut hurt = mon(ape);
    hurt.damage = 100;
    let s = duel(blade(), hurt);
    let mut game = Game::from_state(s.clone(), coin_seed(&s, &attack0, true));
    game.step(&attack0).unwrap();
    assert_eq!(hits(&game, 1), vec![(Some(ape), 40)]);
    // Damage below the HP left: no coin.
    let s = duel(with_energy(charmander(), &[Fire, Fire]), mon(ape));
    let game = attack(s, 0);
    assert_eq!(hits(&game, 1), vec![(Some(ape), 30)]);
    assert!(logged(&game, EventKind::CoinFlip).is_empty());
    // Survival Brace works first at full HP: no coin, the Brace is used up.
    let mut braced = mon(ape);
    braced.tool = Some(print("TWM", "164"));
    let game = attack(duel(blade(), braced), 0);
    assert_eq!(hits(&game, 1), vec![(Some(ape), 140)]);
    assert!(logged(&game, EventKind::CoinFlip).is_empty());
}

fn briar() -> CardId {
    print("SCR", "132")
}

#[test]
fn briar_takes_one_more_prize_with_tera() {
    // Dragapult ex (Tera) Jet Headbutt (70) vs a Charmander with 20 HP left.
    let tera = || with_energy(dragapult(), &[Water]);
    let weak = || {
        let mut c = mon(charmander());
        c.damage = 60;
        c
    };
    let play = |attacker: InPlay, prizes_left: usize| {
        let mut s = setup(attacker, weak());
        s.players[0].hand = vec![briar()];
        s.players[1].prizes.truncate(prizes_left);
        Game::from_state(s, 1)
    };
    // Only with exactly 2 Prize cards left.
    for (left, ok) in [(3, false), (2, true), (1, false)] {
        assert_eq!(can_play(&play(tera(), left), briar()), ok, "{left}");
    }
    // Tera attacker: 1 + 1.
    let mut game = play(tera(), 2);
    game.step(&Action::PlayTrainer(briar())).unwrap();
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(prizes_taken(&game, 0), vec![2]);
    // Not a Tera attacker (Latias ex): the usual 1.
    let mut game = play(with_energy(latias(), &[Psychic; 3]), 2);
    game.step(&Action::PlayTrainer(briar())).unwrap();
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(prizes_taken(&game, 0), vec![1]);
    // 2 + 1 Prize cards in a Knock Out of an ex win the game.
    let mut s = setup(tera(), mon(dragapult()));
    s.players[1].active.as_mut().unwrap().damage = 260;
    s.players[0].hand = vec![briar()];
    s.players[0].prizes.truncate(3);
    s.players[1].prizes.truncate(2);
    let mut game = Game::from_state(s, 1);
    game.step(&Action::PlayTrainer(briar())).unwrap();
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(game.result(), Some(GameResult::Win(0)));
    // The flag ends with the turn.
    let mut game = play(tera(), 2);
    game.step(&Action::PlayTrainer(briar())).unwrap();
    assert!(game.state.flags.tera_extra_prize);
    game.step(&Action::EndTurn).unwrap();
    assert!(!game.state.flags.tera_extra_prize);
}

#[test]
fn briar_gives_no_extra_prize_for_a_benched_knock_out() {
    // Farigiraf ex (Tera) Dirty Beam: 30 to a Benched Charmander with 20 HP left.
    let mut weak = mon(charmander());
    weak.damage = 60;
    let mut s = setup(
        with_energy(print("TEF", "108"), &[Psychic; 3]),
        mon(kangaskhan()),
    );
    s.players[1].bench = vec![weak];
    s.players[0].hand = vec![briar()];
    s.players[1].prizes.truncate(2);
    let mut game = Game::from_state(s, 1);
    game.step(&Action::PlayTrainer(briar())).unwrap();
    game.step(&Action::Attack(0)).unwrap();
    game.step(&theirs(Slot::Bench(0))).unwrap();
    assert_eq!(kos(&game), 1);
    assert_eq!(prizes_taken(&game, 0), vec![1]);
}

#[test]
fn unown_takes_one_more_prize() {
    let unown = || with_energy(print("30C", "72"), &[Psychic, Psychic]);
    // Mysterious Signal (40) Knocks Out a Charmander with 20 HP left: 1 + 1.
    let mut weak = mon(charmander());
    weak.damage = 60;
    let game = attack(duel(unown(), weak.clone()), 0);
    assert_eq!(prizes_taken(&game, 0), vec![2]);
    // No Knock Out: nothing is taken, and the flag ends with the turn.
    let game = attack(duel(unown(), mon(charmander())), 0);
    assert!(prizes_taken(&game, 0).is_empty());
    assert!(!game.state.flags.attack_extra_prize);
    // Without Unown's attack the same Knock Out gives the usual 1 (Latias ex Eon Blade).
    let game = attack(duel(with_energy(latias(), &[Psychic; 3]), weak), 0);
    assert_eq!(prizes_taken(&game, 0), vec![1]);
}

#[test]
fn fainting_spell_knocks_out_attacker_on_heads() {
    // Dragapult ex's Jet Headbutt (70) Knocks Out Gengar ex 30C 90 (280 HP).
    let gengar_card = print("30C", "90");
    let state = |prizes: usize| {
        let mut gengar = mon(gengar_card);
        gengar.damage = 210;
        let mut s = duel(with_energy(dragapult(), &[Water]), gengar);
        s.players[0].prizes.truncate(prizes);
        s
    };
    let mut game = Game::from_state(state(6), 1);
    game.step(&Action::Attack(0)).unwrap();
    // Gengar ex gave 2 Prize cards; its owner promotes before the coin.
    assert_eq!(game.state.players[0].prizes.len(), 4);
    assert!(logged(&game, EventKind::CoinFlip).is_empty());
    let promote = mine(Slot::Bench(0));
    let after = game.state.clone();
    // Heads: the Attacking Pokémon is Knocked Out by the effect; Gengar ex's owner takes its 2
    // Prize cards and the attacker's owner promotes.
    let mut game = Game::from_state(after.clone(), coin_seed(&after, &promote, true));
    game.step(&promote).unwrap();
    assert_eq!(logged(&game, EventKind::CoinFlip), vec![(1, None, 1)]);
    let kos: Vec<_> = logged(&game, EventKind::KnockOut)
        .into_iter()
        .map(|k| (k.0, k.1))
        .collect();
    assert_eq!(kos, vec![(1, Some(gengar_card)), (0, Some(dragapult()))]);
    assert!(game.state.players[0].active.is_none());
    assert_eq!(game.state.players[1].prizes.len(), 4);
    assert_eq!(game.legal_actions(), vec![mine(Slot::Bench(0))]);
    // Tails: the attacker stays.
    let mut game = Game::from_state(after.clone(), coin_seed(&after, &promote, false));
    game.step(&promote).unwrap();
    assert_eq!(
        game.state.players[0].active.as_ref().unwrap().top_card(),
        dragapult()
    );
    assert_eq!(game.state.players[1].prizes.len(), 6);
    // Gengar ex's Knock Out takes the last Prize cards: the game is over, no coin.
    let mut game = Game::from_state(state(2), 1);
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(game.state.result, Some(GameResult::Win(0)));
    assert!(logged(&game, EventKind::CoinFlip).is_empty());
}

fn anthea_and_concordia() -> CardId {
    print("ASC", "182")
}

/// Player 0's N's Zekrom is Active and ready to use Shred (70); the other five N's Pokémon the
/// Supporter asks for are on the Bench. Their Active Charmander has 20 damage.
fn anthea_board() -> State {
    let zekrom = with_energy(print("ASC", "155"), &[Water; 3]);
    let mut theirs = mon(charmander());
    theirs.damage = 20;
    let mut s = duel(zekrom, theirs);
    s.players[0].bench = [
        print("JTG", "27"),
        print("JTG", "98"),
        print("ASC", "51"),
        print("JTG", "105"),
        print("JTG", "116"),
    ]
    .map(mon)
    .to_vec();
    s.players[1].bench = vec![mon(froakie())];
    s.players[0].hand = vec![anthea_and_concordia()];
    s
}

#[test]
fn anthea_and_concordia_takes_3_more_prizes_for_a_knock_out_by_an_ns_pokemon() {
    let mut game = Game::from_state(anthea_board(), 1);
    game.step(&Action::PlayTrainer(anthea_and_concordia()))
        .unwrap();
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(kos(&game), 1);
    assert_eq!(game.state.players[0].prizes.len(), 2);

    // Without the Supporter: 1 Prize card.
    let mut s = anthea_board();
    s.players[0].hand.clear();
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(game.state.players[0].prizes.len(), 5);

    // All six N's Pokémon are needed: without N's Klinklang it can't be played.
    let mut s = anthea_board();
    s.players[0].bench.remove(3);
    let game = Game::from_state(s, 1);
    assert!(!can_play(&game, anthea_and_concordia()));
    // With the other Bench cards, it can.
    let game = Game::from_state(anthea_board(), 1);
    assert!(can_play(&game, anthea_and_concordia()));
}
