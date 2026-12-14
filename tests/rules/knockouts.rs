//! Knock Outs by an attack's effect and the Victory Symbol win (attack templates,
//! `Op::KnockOut`, `Op::WinGame`), and reactions that take a Knocked Out Pokémon's cards
//! (`Trigger::OnKnockedOutCards`).

use crate::common::*;
use pkm_engine::actions::{Action, Side};
use pkm_engine::cards::EnergyType::{
    Darkness, Fighting, Fire, Grass, Lightning, Metal, Psychic, Water,
};
use pkm_engine::cards::{CardId, EnergyType, card};
use pkm_engine::effects::PromptKind;
use pkm_engine::game::Game;
use pkm_engine::observe::effect_prompt;
use pkm_engine::replay::player_view;
use pkm_engine::state::{Decision, EventKind, GameResult, InPlay, Slot, State};
use pkm_engine::testing::{coin_seed, energy, in_main, logged, options, print};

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
    target.tools = vec![charm];
    let game = attack(duel(haxorus(), target), 1);
    assert_eq!(kos(&game), 1);
    assert_eq!(game.state.ko_by_attack, [false, false]);
}

/// Answers every promotion with the first Benched Pokémon; the players asked, in order.
fn promoters(game: &mut Game) -> Vec<usize> {
    let mut out = Vec::new();
    while promotes_next(game) {
        out.push(game.state.decision_player());
        game.step(&mine(Slot::Bench(0))).unwrap();
    }
    out
}

#[test]
fn after_a_double_knock_out_the_next_player_promotes_first() {
    // During my turn: Annihilape SSP 100's Destined Fight Knocks Out both Actives. They play
    // next, so they promote first.
    let ape = with_energy(print("SSP", "100"), &[Fighting, Fighting]);
    let mut game = attack(duel(ape, mon(charmander())), 1);
    assert_eq!(promoters(&mut game), vec![1, 0]);
    // At the Pokémon Checkup after my turn: both Poisoned Actives have 10 HP left. They play
    // next, so they promote first too; then their turn starts.
    let mut s = duel(mon(charmander()), mon(charmander()));
    for p in &mut s.players {
        let a = p.active.as_mut().unwrap();
        a.damage = 70;
        a.set_poisoned(true);
    }
    let mut game = Game::from_state(s, 1);
    game.step(&Action::EndTurn).unwrap();
    assert_eq!(logged(&game, EventKind::KnockOut).len(), 2);
    assert_eq!(promoters(&mut game), vec![1, 0]);
    assert_eq!((game.state.current, in_main(&game)), (1, true));
}

#[test]
fn both_actives_knocked_out_take_prizes_both_ways() {
    // Annihilape SSP 100 Destined Fight (index 1).
    let ape = || with_energy(print("SSP", "100"), &[Fighting, Fighting]);
    let game = attack(duel(ape(), mon(charmander())), 1);
    assert_eq!(logged(&game, EventKind::KnockOut).len(), 2);
    assert_eq!(prizes_taken(&game, 0), vec![1]);
    assert_eq!(prizes_taken(&game, 1), vec![1]);
    // Both promote, the player whose turn is next first.
    assert_eq!(game.state.decision_player(), 1);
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
fn the_win_check_counts_the_win_conditions_after_both_knock_outs() {
    // The same Gurdurr is my only Pokémon: its recoil also leaves me with no Pokémon in play.
    // I took my last Prize card (1 condition); they took theirs and I have no Pokémon (2).
    // https://compendium.pokegym.net/ruling/1832/
    let mut attacker = with_energy(print("TWM", "104"), &[Fighting, Water, Water]);
    attacker.damage = 80;
    let mut defender = mon(dragapult());
    defender.damage = 280;
    let mut s = setup(attacker, defender);
    s.players[1].bench.push(mon(froakie()));
    s.players[0].prizes.truncate(1);
    s.players[1].prizes.truncate(1);
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(1)).unwrap();
    game.step(&Action::Yes).unwrap();
    assert_eq!(game.result(), Some(GameResult::Win(1)));
}

#[test]
fn knock_out_reactions_come_before_the_prize_cards() {
    // Their Abomasnow DRI 60 (Retreat Cost 4) holds Heavy Baton and 2 Water; Dragapult ex's Jet
    // Headbutt Knocks it Out. Heavy Baton moves Energy before anyone takes a Prize card.
    let heavy_baton = print("TEF", "151");
    let mut abomasnow = with_energy(print("DRI", "60"), &[Water, Water]);
    abomasnow.tools = vec![heavy_baton];
    abomasnow.damage = 80;
    let mut s = setup(with_energy(dragapult(), &[Water]), abomasnow);
    s.players[1].bench = vec![mon(froakie())];
    let mut game = attack(s, 0);
    assert_eq!(game.state.players[0].prizes.len(), 6);
    for a in [
        Action::ChooseCard(water()),
        mine(Slot::Bench(0)),
        Action::Done,
    ] {
        game.step(&a).unwrap();
    }
    let at = |kind: EventKind| game.state.events.iter().position(|e| e.kind == kind);
    assert!(at(EventKind::Attach).unwrap() < at(EventKind::Prizes).unwrap());
    assert_eq!(prizes_taken(&game, 0), vec![1]);
    assert!(promotes_next(&game));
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
    // With Survival Brace at full HP, the owner orders them: the coin first (best for them,
    // https://compendium.pokegym.net/ruling/1014/). Heads saves it and the Brace stays; tails,
    // the Brace saves it and is used up.
    let brace = print("TWM", "164");
    let mut braced = mon(ape);
    braced.tools = vec![brace];
    let s = duel(blade(), braced);
    for (heads, tools) in [(true, vec![brace]), (false, vec![])] {
        let mut game = Game::from_state(s.clone(), coin_seed(&s, &attack0, heads));
        game.step(&attack0).unwrap();
        assert_eq!(hits(&game, 1), vec![(Some(ape), 140)]);
        assert_eq!(logged(&game, EventKind::CoinFlip).len(), 1);
        assert_eq!(game.state.players[1].active.as_ref().unwrap().tools, tools);
    }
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
    let s = state(6);
    let jet = Action::Attack(0);
    // Heads: Fainting Spell (a Knock Out reaction) comes before the Prize cards, and Knocks Out
    // the Attacking Pokémon too. Each player takes 2 Prize cards, then both promote, the player
    // whose turn is next first.
    let mut game = Game::from_state(s.clone(), coin_seed(&s, &jet, true));
    game.step(&jet).unwrap();
    assert_eq!(logged(&game, EventKind::CoinFlip), vec![(1, None, 1)]);
    let kos: Vec<_> = logged(&game, EventKind::KnockOut)
        .into_iter()
        .map(|k| (k.0, k.1))
        .collect();
    assert_eq!(kos, vec![(1, Some(gengar_card)), (0, Some(dragapult()))]);
    assert!(game.state.players[0].active.is_none());
    assert_eq!(game.state.players[0].prizes.len(), 4);
    assert_eq!(game.state.players[1].prizes.len(), 4);
    assert_eq!(game.state.decision_player(), 1);
    game.step(&mine(Slot::Bench(0))).unwrap();
    assert_eq!(game.state.decision_player(), 0);
    assert_eq!(game.legal_actions(), vec![mine(Slot::Bench(0))]);
    // Tails: the attacker stays, and only Gengar ex's owner promotes.
    let mut game = Game::from_state(s.clone(), coin_seed(&s, &jet, false));
    game.step(&jet).unwrap();
    assert_eq!(
        game.state.players[0].active.as_ref().unwrap().top_card(),
        dragapult()
    );
    assert_eq!(game.state.players[0].prizes.len(), 4);
    assert_eq!(game.state.players[1].prizes.len(), 6);
    assert_eq!(game.state.decision_player(), 1);
    // Gengar ex's Knock Out takes the last Prize cards: the coin still comes first, and the
    // game is won once the Knock Out is over (heads or tails, the attacker's owner has a Bench).
    let mut game = Game::from_state(state(2), 1);
    game.step(&jet).unwrap();
    assert_eq!(game.state.result, Some(GameResult::Win(0)));
    assert_eq!(logged(&game, EventKind::CoinFlip).len(), 1);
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

/// Miraidon PBL 28: Basic Lightning, 120 HP; Photon Cord; Thunder (L L) 90, 30 to itself.
fn miraidon() -> CardId {
    print("PBL", "28")
}

fn promotes_next(game: &Game) -> bool {
    game.state.pending.last().map(|p| p.decision) == Some(Decision::PromoteActive)
}

#[test]
fn photon_cord_moves_up_to_two_lightning_to_one_benched_pokemon() {
    let lightning = energy(Lightning);
    // Their Miraidon (60 HP left); a Froakie and a Charmander on their Bench.
    let state = |attached: &[EnergyType]| {
        let mut m = with_energy(miraidon(), attached);
        m.damage = 60;
        let mut s = setup(with_energy(dragapult(), &[Water]), m);
        s.players[1].bench = vec![mon(froakie()), mon(charmander())];
        s
    };
    // Jet Headbutt (70) Knocks it Out: its owner picks 1 Benched Pokémon and moves up to 2 Basic
    // Lightning Energy to it, then the Prize card is taken and its owner promotes.
    let mut game = attack(state(&[Lightning, Lightning, Lightning, Water]), 0);
    assert!(prizes_taken(&game, 0).is_empty());
    assert_eq!(game.state.decision_player(), 1);
    let bench = vec![mine(Slot::Bench(0)), mine(Slot::Bench(1))];
    assert_eq!(game.legal_actions(), bench);
    game.step(&mine(Slot::Bench(1))).unwrap();
    // An Ability's "up to" moves at least one (Rulings Compendium #2399): no `Done` before the
    // first card.
    assert_eq!(options(&game), (vec![lightning], false));
    game.step(&Action::ChooseCard(lightning)).unwrap();
    assert_eq!(options(&game), (vec![lightning], true));
    game.step(&Action::ChooseCard(lightning)).unwrap();
    // Two moved: the rest goes to the discard pile, then the Prize card and the promotion.
    assert_eq!(prizes_taken(&game, 0), vec![1]);
    assert!(promotes_next(&game));
    let them = &game.state.players[1];
    assert_eq!(them.bench[1].energy, vec![lightning; 2]);
    assert!(them.bench[0].energy.is_empty());
    let rest = vec![miraidon(), lightning, water()];
    assert_eq!(sorted(them.discard.clone()), sorted(rest));
    assert_eq!(
        logged(&game, EventKind::Attach),
        vec![(1, Some(lightning), 0); 2]
    );
    // `Done` after one: only that one moves.
    let mut game = attack(state(&[Lightning, Lightning]), 0);
    game.step(&mine(Slot::Bench(0))).unwrap();
    game.step(&Action::ChooseCard(lightning)).unwrap();
    game.step(&Action::Done).unwrap();
    assert!(promotes_next(&game));
    assert_eq!(game.state.players[1].bench[0].energy, vec![lightning]);
    // No Basic Lightning Energy attached: nothing is asked.
    let game = attack(state(&[Water, Water]), 0);
    assert!(promotes_next(&game));
    assert_eq!(game.state.players[1].discard.len(), 3);
}

#[test]
fn photon_cord_answers_only_the_opponents_attack() {
    let lightning = energy(Lightning);
    // Both Actives are Miraidon. Thunder (90) Knocks out theirs (30 damage), then does 30 to
    // itself (90 damage): both are Knocked Out, each player takes 1 Prize card.
    let mut mine_ = with_energy(miraidon(), &[Lightning, Lightning]);
    mine_.damage = 90;
    let mut theirs_ = with_energy(miraidon(), &[Lightning, Lightning]);
    theirs_.damage = 30;
    let mut game = attack(duel(mine_, theirs_), 0);
    assert_eq!(kos(&game), 2);
    // The attacker's own Miraidon was Knocked Out by its own attack: no Photon Cord. The
    // defender's Photon Cord comes first, before the Prize cards.
    assert!(prizes_taken(&game, 0).is_empty());
    assert_eq!(game.state.decision_player(), 1);
    assert_eq!(game.legal_actions(), vec![mine(Slot::Bench(0))]);
    game.step(&mine(Slot::Bench(0))).unwrap();
    game.step(&Action::ChooseCard(lightning)).unwrap();
    game.step(&Action::ChooseCard(lightning)).unwrap();
    // Then each player takes 1 Prize card, and both promote, the player whose turn is next first.
    assert_eq!(prizes_taken(&game, 0), vec![1]);
    assert_eq!(prizes_taken(&game, 1), vec![1]);
    assert_eq!(game.state.decision_player(), 1);
    assert!(promotes_next(&game));
    assert_eq!(
        sorted(game.state.players[0].discard.clone()),
        sorted(vec![miraidon(), lightning, lightning])
    );
    game.step(&mine(Slot::Bench(0))).unwrap();
    assert_eq!(game.state.decision_player(), 0);
    assert!(promotes_next(&game));
    game.step(&mine(Slot::Bench(0))).unwrap();
    assert!(in_main(&game));
    let active = game.state.players[1].active.as_ref().unwrap();
    assert_eq!(active.energy, vec![lightning; 2]);
}

#[test]
fn push_down_moves_a_knocked_out_active_and_photon_cord_still_answers() {
    // https://compendium.pokegym.net/ruling/2400/
    let lightning = energy(Lightning);
    // Bayleef MEG 9's Push Down (50) Knocks Out their Miraidon (40 HP left), then switches it out.
    let bayleef = with_energy(print("MEG", "9"), &[Grass, Water]);
    let mut m = with_energy(miraidon(), &[Lightning, Lightning]);
    m.damage = 80;
    let mut s = setup(bayleef, m);
    s.players[1].bench = vec![mon(froakie()), mon(charmander())];
    let mut game = attack(s, 0);
    // Its owner picks the new Active during the attack.
    assert_eq!(game.state.decision_player(), 1);
    assert_eq!(
        effect_prompt(&game.state).map(|p| p.kind),
        Some(PromptKind::SwitchMine)
    );
    assert_eq!(
        game.legal_actions(),
        vec![mine(Slot::Bench(0)), mine(Slot::Bench(1))]
    );
    game.step(&mine(Slot::Bench(1))).unwrap();
    // It was damaged in the Active Spot: Photon Cord answers. Only Froakie can take the Energy,
    // not the Knocked Out Miraidon itself nor the new Active.
    assert_eq!(game.state.decision_player(), 1);
    assert_eq!(game.legal_actions(), vec![mine(Slot::Bench(0))]);
    game.step(&mine(Slot::Bench(0))).unwrap();
    game.step(&Action::ChooseCard(lightning)).unwrap();
    game.step(&Action::ChooseCard(lightning)).unwrap();
    assert!(in_main(&game));
    let them = &game.state.players[1];
    assert_eq!(them.active.as_ref().unwrap().top_card(), charmander());
    assert_eq!(them.bench.len(), 1);
    assert_eq!(them.bench[0].energy, vec![lightning; 2]);
    assert_eq!(prizes_taken(&game, 0), vec![1]);
}

#[test]
fn the_current_player_orders_the_knock_out_reactions() {
    let (heavy_baton, huntail) = (print("TEF", "151"), print("DRI", "55"));
    let grass = energy(Grass);
    // Their Abomasnow DRI 60 (Water, Retreat Cost 4) holds Heavy Baton, 3 Water and a Grass;
    // Huntail (Diver's Catch) and a Froakie wait on their Bench.
    let mut abomasnow = with_energy(print("DRI", "60"), &[Water, Water, Water, Grass]);
    abomasnow.tools = vec![heavy_baton];
    abomasnow.damage = 80;
    let mut s = setup(with_energy(dragapult(), &[Water]), abomasnow);
    s.players[1].bench = vec![mon(huntail), mon(froakie())];
    let before = [sorted(s.cards_of(0)), sorted(s.cards_of(1))];
    let mut game = attack(s, 0);
    // I attacked: I choose which reaction resolves first.
    assert_eq!(game.state.decision_player(), 0);
    assert_eq!(
        effect_prompt(&game.state).map(|p| p.kind),
        Some(PromptKind::ChooseNextEffect)
    );
    assert_eq!(
        sorted_actions(game.legal_actions()),
        sorted_actions(vec![
            Action::ChooseCard(heavy_baton),
            Action::ChooseCard(huntail)
        ])
    );
    // Diver's Catch first: the 3 Water go into their hand.
    game.step(&Action::ChooseCard(huntail)).unwrap();
    assert_eq!(game.state.decision_player(), 1);
    game.step(&Action::Yes).unwrap();
    assert_eq!(all_cards(&game), before);
    assert_eq!(game.state.players[1].hand, vec![water(); 3]);
    // Then Heavy Baton has only the Grass left to move (at least one: a Tool's "up to").
    assert_eq!(options(&game), (vec![grass], false));
    game.step(&Action::ChooseCard(grass)).unwrap();
    game.step(&mine(Slot::Bench(1))).unwrap();
    assert!(promotes_next(&game));
    assert_eq!(game.state.players[1].bench[1].energy, vec![grass]);
    assert_eq!(all_cards(&game), before);
}

fn sorted_actions(mut actions: Vec<Action>) -> Vec<Action> {
    actions.sort_by_key(|a| format!("{a:?}"));
    actions
}

#[test]
fn knocked_out_cards_go_to_each_reaction_in_turn() {
    let (heavy_baton, huntail) = (print("TEF", "151"), print("DRI", "55"));
    let grass = energy(Grass);
    // Their Abomasnow DRI 60 (Water, 150 HP, Retreat Cost 4, 80 HP left) holds Heavy Baton, 3
    // Water and a Grass; Huntail and a Froakie on their Bench.
    let mut abomasnow = with_energy(print("DRI", "60"), &[Water, Water, Water, Grass]);
    abomasnow.tools = vec![heavy_baton];
    abomasnow.damage = 80;
    let mut s = setup(with_energy(dragapult(), &[Water]), abomasnow);
    s.players[1].bench = vec![mon(huntail), mon(froakie())];
    let before = [sorted(s.cards_of(0)), sorted(s.cards_of(1))];
    let mut game = attack(s, 0);
    assert_eq!(all_cards(&game), before);
    // I pick Heavy Baton first: a Water and the Grass to the Froakie (at least one: a Tool's
    // "up to").
    game.step(&Action::ChooseCard(heavy_baton)).unwrap();
    assert_eq!(options(&game), (sorted(vec![water(), grass]), false));
    for c in [water(), grass] {
        game.step(&Action::ChooseCard(c)).unwrap();
        game.step(&mine(Slot::Bench(1))).unwrap();
        assert_eq!(all_cards(&game), before);
    }
    game.step(&Action::Done).unwrap();
    // Then Diver's Catch takes the 2 Water left into the hand.
    assert_eq!(game.legal_actions(), vec![Action::Yes, Action::Done]);
    assert_eq!(all_cards(&game), before);
    game.step(&Action::Yes).unwrap();
    assert_eq!(all_cards(&game), before);
    assert!(promotes_next(&game));
    let them = &game.state.players[1];
    assert_eq!(them.bench[1].energy, vec![water(), grass]);
    assert_eq!(them.hand, vec![water(); 2]);
    assert_eq!(
        sorted(them.discard.clone()),
        sorted(vec![print("DRI", "60"), heavy_baton])
    );

    // The Knock Out takes the last Prize card: the reactions still come first, then the game is
    // over, and every card they left is discarded.
    let mut abomasnow = with_energy(print("DRI", "60"), &[Water, Grass]);
    abomasnow.tools = vec![heavy_baton];
    abomasnow.damage = 80;
    let mut s = setup(with_energy(dragapult(), &[Water]), abomasnow);
    s.players[1].bench = vec![mon(huntail)];
    s.players[0].prizes.truncate(1);
    let mut game = attack(s, 0);
    assert_eq!(game.result(), None);
    game.step(&Action::ChooseCard(heavy_baton)).unwrap();
    game.step(&Action::ChooseCard(grass)).unwrap();
    game.step(&mine(Slot::Bench(0))).unwrap();
    game.step(&Action::Done).unwrap();
    assert_eq!(game.legal_actions(), vec![Action::Yes, Action::Done]);
    game.step(&Action::Done).unwrap();
    assert_eq!(game.result(), Some(GameResult::Win(0)));
    assert!(game.state.effects.is_empty());
    let all = vec![print("DRI", "60"), water(), heavy_baton];
    assert_eq!(sorted(game.state.players[1].discard.clone()), sorted(all));
    // Togekiss's Wonder Kiss coin comes with the Prize cards, after Heavy Baton: heads takes the
    // last Prize card, and the cards Heavy Baton left go to the discard pile.
    let mut snorlax = with_energy(print("TWM", "136"), &[Water, Grass]);
    snorlax.tools = vec![heavy_baton];
    snorlax.damage = 20;
    let mut s = setup(with_energy(print("SSP", "72"), &[Water; 3]), snorlax);
    s.players[1].bench = vec![mon(froakie())];
    s.players[0].prizes.truncate(2);
    let mut game = attack(s, 0);
    game.step(&Action::ChooseCard(water())).unwrap();
    game.step(&mine(Slot::Bench(0))).unwrap();
    assert!(logged(&game, EventKind::CoinFlip).is_empty());
    let heads = coin_seed(&game.state, &Action::Done, true);
    let mut game = Game::from_state(game.state.clone(), heads);
    game.step(&Action::Done).unwrap();
    assert_eq!(game.result(), Some(GameResult::Win(0)));
    assert!(game.state.effects.is_empty());
    let all = vec![print("TWM", "136"), grass, heavy_baton];
    assert_eq!(sorted(game.state.players[1].discard.clone()), sorted(all));
}

/// Cards of both players, sorted: they must be the same after every step.
fn all_cards(game: &Game) -> [Vec<CardId>; 2] {
    [
        sorted(game.state.cards_of(0)),
        sorted(game.state.cards_of(1)),
    ]
}

#[test]
fn every_knock_out_reaction_comes_before_the_wonder_kiss_coin() {
    // Articuno 30C 18 Knocks Out their Water Active (Diver's Catch, Huntail benched) and a
    // Benched Gengar ex 30C 90 (Fainting Spell); Togekiss (Wonder Kiss) is on our Bench.
    let (articuno, gengar_card, togekiss) =
        (print("30C", "18"), print("30C", "90"), print("SSP", "72"));
    let setup_board = || {
        let mut s = setup(
            with_energy(articuno, &[Water; 3]),
            with_energy(froakie(), &[Water]),
        );
        s.players[0].bench = vec![mon(togekiss)];
        s.players[1].active.as_mut().unwrap().damage = 30;
        let mut gengar = mon(gengar_card);
        gengar.damage = 250;
        s.players[1].bench = vec![gengar, mon(print("DRI", "55"))];
        s
    };
    for seed in 1..40 {
        let mut game = Game::from_state(setup_board(), seed);
        let before = all_cards(&game);
        game.step(&Action::Attack(0)).unwrap();
        assert_eq!(all_cards(&game), before);
        // I pick Diver's Catch first; they decline it.
        game.step(&Action::ChooseCard(print("DRI", "55"))).unwrap();
        game.step(&Action::Done).unwrap();
        assert_eq!(all_cards(&game), before);
        // Fainting Spell's coin (player 1) comes before Wonder Kiss's (player 0).
        let coins: Vec<usize> = logged(&game, EventKind::CoinFlip)
            .iter()
            .map(|c| c.0 as usize)
            .collect();
        assert_eq!(coins, vec![1, 0], "seed {seed}");
    }
}

#[test]
fn a_nested_attack_knock_out_feeds_heavy_baton_then_divers_catch() {
    // Persian ex's Haughty Order uses Snorlax's Heavy Impact (160) from their top 10 cards on
    // their Abomasnow (Retreat Cost 4) holding Heavy Baton, 3 Water and a Grass; Huntail and a
    // Froakie wait on their Bench.
    let (persian, snorlax) = (print("DRI", "150"), print("TWM", "136"));
    let (baton, huntail) = (print("TEF", "151"), print("DRI", "55"));
    let grass = energy(Grass);
    let board = || {
        let mut ab = with_energy(print("DRI", "60"), &[Water, Water, Water, Grass]);
        ab.tools = vec![baton];
        let mut s = setup(with_energy(persian, &[Water; 2]), ab);
        s.players[1].bench = vec![mon(huntail), mon(froakie())];
        s.players[1].deck.push(snorlax);
        s
    };
    let s = board();
    let deck = s.players[1].deck.len();
    let before = [sorted(s.cards_of(0)), sorted(s.cards_of(1))];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(0)).unwrap();
    game.step(&Action::ChooseCard(snorlax)).unwrap();
    game.step(&Action::Attack(1)).unwrap();
    assert_eq!(all_cards(&game), before);
    // The revealed cards are back in the deck before I pick Heavy Baton first.
    assert_eq!(game.state.players[1].deck.len(), deck);
    for a in [
        Action::ChooseCard(baton),
        Action::ChooseCard(water()),
        mine(Slot::Bench(1)),
        Action::ChooseCard(grass),
        mine(Slot::Bench(1)),
        Action::Done,
        Action::Yes,
    ] {
        game.step(&a).unwrap();
        assert_eq!(all_cards(&game), before, "after {a:?}");
    }
    assert!(promotes_next(&game));
    game.step(&mine(Slot::Bench(1))).unwrap();
    assert_eq!(all_cards(&game), before);
    assert_eq!(game.state.players[1].hand, vec![water(); 3]); // 2 Water and their draw
    assert_eq!(game.state.turn, 4);

    // The same Knock Out takes the last Prize card: the kept cards go to the discard pile.
    let mut s = board();
    s.players[0].prizes.truncate(1);
    let before = [sorted(s.cards_of(0)), sorted(s.cards_of(1))];
    let mut game = Game::from_state(s, 1);
    for a in [
        Action::Attack(0),
        Action::ChooseCard(snorlax),
        Action::Attack(1),
        Action::ChooseCard(baton),
        Action::ChooseCard(water()),
        mine(Slot::Bench(1)),
        Action::Done,
        Action::Done,
    ] {
        game.step(&a).unwrap();
    }
    assert_eq!(game.result(), Some(GameResult::Win(0)));
    assert!(game.state.effects.is_empty());
    assert_eq!(all_cards(&game), before);
    assert!(game.state.players[1].discard.contains(&baton));
}

#[test]
fn bring_down_the_axe_knocks_out_a_pokemon_with_special_energy() {
    // Haxorus SFA 46 Bring Down the Axe (0, [F]): no damage; their Active with any Special
    // Energy is Knocked Out (Prism Energy BLK 86).
    let axe = || with_energy(print("SFA", "46"), &[Fighting]);
    let prism = print("BLK", "86");
    let mut target = mon(dragapult());
    target.energy = vec![prism];
    let game = attack(duel(axe(), target.clone()), 0);
    assert_eq!(logged(&game, EventKind::KnockOut).len(), 1);
    assert_eq!(
        prizes_taken(&game, 0),
        vec![card(dragapult()).prize_value as i16]
    );
    assert!(logged(&game, EventKind::Damage).is_empty());
    assert_eq!(game.state.ko_by_attack, [false, false]);
    // Basic Energy only: nothing happens.
    target.energy = vec![water(), water()];
    let game = attack(duel(axe(), target.clone()), 0);
    assert!(logged(&game, EventKind::KnockOut).is_empty());
    assert_eq!(game.state.players[1].active.as_ref().unwrap().damage, 0);
    // No Energy at all: nothing happens.
    let game = attack(duel(axe(), mon(dragapult())), 0);
    assert!(logged(&game, EventKind::KnockOut).is_empty());
    // Mist Energy is itself a Special Energy, but it stops the effect.
    target.energy = vec![mist()];
    let game = attack(duel(axe(), target), 0);
    assert!(logged(&game, EventKind::KnockOut).is_empty());
    assert!(game.state.players[1].active.is_some());
}

#[test]
fn swinging_sphene_knocks_out_a_basic_pokemon_by_coin() {
    // Alolan Exeggutor ex SSP 133 Swinging Sphene (0, [G, W, F]): heads Knocks Out their Active
    // Basic Pokémon, tails 1 of their Benched Basic Pokémon.
    let sphene = || with_energy(print("SSP", "133"), &[Grass, Water, Fighting]);
    let abra_kadabra = || evolved(&[print("MEG", "54"), print("MEG", "55")], &[]);
    let mut s = setup(sphene(), mon(charmander()));
    s.players[1].bench = vec![mon(froakie()), abra_kadabra(), mon(froakie())];
    let heads = coin_seed(&s, &Action::Attack(1), true);
    let tails = coin_seed(&s, &Action::Attack(1), false);

    // Heads: the Basic Active goes, with the normal Prize card.
    let mut game = Game::from_state(s.clone(), heads);
    game.step(&Action::Attack(1)).unwrap();
    assert_eq!(kos(&game), 1);
    assert!(game.state.players[1].active.is_none());
    assert_eq!(game.state.players[1].bench.len(), 3);
    assert_eq!(prizes_taken(&game, 0), vec![1]);
    assert!(logged(&game, EventKind::Damage).is_empty());
    assert_eq!(game.state.ko_by_attack, [false, false]);

    // Tails: the Benched Basic Pokémon are the options (not the evolved one); the chosen one goes.
    let mut game = Game::from_state(s.clone(), tails);
    game.step(&Action::Attack(1)).unwrap();
    assert_eq!(
        game.legal_actions(),
        vec![
            choose_slot(Side::Theirs, Slot::Bench(0)),
            choose_slot(Side::Theirs, Slot::Bench(2))
        ]
    );
    game.step(&choose_slot(Side::Theirs, Slot::Bench(2)))
        .unwrap();
    assert_eq!(kos(&game), 1);
    assert_eq!(game.state.players[1].bench.len(), 2);
    assert!(game.state.players[1].active.is_some());
    assert_eq!(prizes_taken(&game, 0), vec![1]);

    // Heads against an Active that is not Basic: nothing happens.
    let mut s2 = s.clone();
    s2.players[1].active = Some(abra_kadabra());
    let mut game = Game::from_state(s2, heads);
    game.step(&Action::Attack(1)).unwrap();
    assert_eq!(kos(&game), 0);
    assert_eq!(game.state.players[1].bench.len(), 3);
    assert_eq!(game.state.turn, 4);
    // Tails with no Benched Basic Pokémon: nothing is asked and nothing happens.
    let mut s3 = s.clone();
    s3.players[1].bench = vec![abra_kadabra()];
    let mut game = Game::from_state(s3, tails);
    game.step(&Action::Attack(1)).unwrap();
    assert_eq!(kos(&game), 0);
    assert_eq!(game.state.turn, 4);
    // An effect shield on the Active stops heads (Mist Energy).
    let mut s4 = s;
    s4.players[1].active.as_mut().unwrap().energy = vec![mist()];
    let mut game = Game::from_state(s4, heads);
    game.step(&Action::Attack(1)).unwrap();
    assert_eq!(kos(&game), 0);
}

#[test]
fn euclase_knocks_out_a_chosen_pokemon_with_exactly_6_damage_counters() {
    // Glaceon ex PRE 26 Euclase (index 1, [G, W, D], no damage): Active or Bench, 60 damage exactly.
    let glaceon = || with_energy(print("PRE", "26"), &[Grass, Water, Darkness]);
    let hurt = |damage: u16| {
        let mut target = mon(charmander());
        target.damage = damage;
        target
    };
    let mut s = setup(glaceon(), hurt(60));
    s.players[1].bench = vec![hurt(50), hurt(60), hurt(70)];
    let mut game = Game::from_state(s.clone(), 1);
    game.step(&Action::Attack(1)).unwrap();
    assert_eq!(
        game.legal_actions(),
        vec![
            choose_slot(Side::Theirs, Slot::Active),
            choose_slot(Side::Theirs, Slot::Bench(1))
        ]
    );
    game.step(&choose_slot(Side::Theirs, Slot::Bench(1)))
        .unwrap();
    assert_eq!(kos(&game), 1);
    assert_eq!(prizes_taken(&game, 0), vec![1]);
    let opp = &game.state.players[1];
    assert_eq!(opp.bench.len(), 2);
    assert_eq!(opp.active.as_ref().unwrap().damage, 60);
    assert_eq!(game.state.ko_by_attack, [false, false]);

    // The Active may be the one.
    let mut game = Game::from_state(s.clone(), 1);
    game.step(&Action::Attack(1)).unwrap();
    game.step(&choose_slot(Side::Theirs, Slot::Active)).unwrap();
    assert_eq!(kos(&game), 1);
    assert!(game.state.players[1].active.is_none());
    assert_eq!(game.state.players[1].bench.len(), 3);

    // An effect shield (Mist Energy) leaves a Pokémon a choice (a forced one), but choosing it
    // Knocks Out nothing.
    let mut shielded = s.clone();
    shielded.players[1].bench[1].energy = vec![mist()];
    let mut game = Game::from_state(shielded, 1);
    game.step(&Action::Attack(1)).unwrap();
    assert_eq!(
        game.legal_actions(),
        vec![
            choose_slot(Side::Theirs, Slot::Active),
            choose_slot(Side::Theirs, Slot::Bench(1))
        ]
    );
    game.step(&choose_slot(Side::Theirs, Slot::Bench(1)))
        .unwrap();
    assert_eq!(kos(&game), 0);
    assert_eq!(game.state.players[1].bench.len(), 3);

    // No Pokémon with exactly 6 counters: nothing is asked and nothing happens.
    let mut none = s;
    none.players[1].active = Some(hurt(70));
    none.players[1].bench = vec![hurt(50), hurt(0)];
    let mut game = Game::from_state(none, 1);
    game.step(&Action::Attack(1)).unwrap();
    assert_eq!(kos(&game), 0);
    assert_eq!(game.state.turn, 4);
}

#[test]
fn soul_destroyer_knocks_out_each_pokemon_with_50_hp_or_less_left() {
    // Yveltal ex POR 53 Soul Destroyer (index 0, [D, D, C], no damage of its own).
    let yveltal = || with_energy(print("POR", "53"), &[Darkness; 3]);
    let hurt = |card: CardId, damage: u16| {
        let mut target = mon(card);
        target.damage = damage;
        target
    };
    // Charmander has 80 HP, Froakie 60, Dragapult ex 320.
    let mut shielded = hurt(froakie(), 10);
    shielded.energy = vec![mist()];
    let mut s = setup(yveltal(), hurt(charmander(), 30));
    s.players[1].bench = vec![
        hurt(froakie(), 0),
        hurt(charmander(), 40),
        hurt(dragapult(), 0),
        hurt(froakie(), 10),
        shielded,
    ];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(0)).unwrap();
    // The Active (50 left), and the Benched Pokémon with 40 and 50 left; one Prize card each.
    assert_eq!(kos(&game), 3);
    assert_eq!(game.state.players[0].prizes.len(), 3);
    let opp = &game.state.players[1];
    assert!(opp.active.is_none());
    let left: Vec<CardId> = opp.bench.iter().map(|m| m.top_card()).collect();
    assert_eq!(left, vec![froakie(), dragapult(), froakie()]);
    assert!(opp.bench[2].energy == vec![mist()]);
    assert!(logged(&game, EventKind::Damage).iter().all(|d| d.2 == 0));

    // Everyone has more than 50 HP left: nothing happens.
    let mut s = setup(yveltal(), hurt(charmander(), 20));
    s.players[1].bench = vec![hurt(froakie(), 0)];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(kos(&game), 0);
    assert_eq!(game.state.turn, 4);
}

#[test]
fn thump_thump_boom_hurts_itself_and_knocks_out_on_heads() {
    // Iono's Electrode JTG 48: 100 to itself (its HP), then heads Knocks Out their Active.
    let electrode = || with_energy(print("JTG", "48"), &[Lightning; 2]);
    let s = duel(electrode(), mon(kangaskhan()));
    let (heads, tails) = (
        coin_seed(&s, &Action::Attack(0), true),
        coin_seed(&s, &Action::Attack(0), false),
    );
    let mut game = Game::from_state(s.clone(), heads);
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(
        logged(&game, EventKind::Damage),
        vec![(0, Some(print("JTG", "48")), 100)]
    );
    let koed: Vec<u8> = logged(&game, EventKind::KnockOut)
        .iter()
        .map(|e| e.0)
        .collect();
    assert_eq!(koed, vec![0, 1]);
    // Both took a Prize card; the effect is not damage from an attack.
    assert_eq!(prizes_taken(&game, 0).len(), 1);
    assert_eq!(prizes_taken(&game, 1).len(), 1);
    assert_eq!(game.state.ko_by_attack, [false, false]);

    // Tails: only the Electrode is Knocked Out.
    let mut game = Game::from_state(s.clone(), tails);
    game.step(&Action::Attack(0)).unwrap();
    let koed: Vec<u8> = logged(&game, EventKind::KnockOut)
        .iter()
        .map(|e| e.0)
        .collect();
    assert_eq!(koed, vec![0]);
    assert_eq!(game.state.players[1].active.as_ref().unwrap().damage, 0);

    // Heads against a Pokémon protected by Mist Energy: only the Electrode goes.
    let mut protected = mon(kangaskhan());
    protected.energy = vec![mist()];
    let s = duel(electrode(), protected);
    let seed = coin_seed(&s, &Action::Attack(0), true);
    let mut game = Game::from_state(s, seed);
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(kos(&game), 1);
    assert!(game.state.players[1].active.is_some());
}

fn gholdengo_celebration(hand: usize, prizes: usize) -> Game {
    let mut s = duel(
        with_energy(print("30C", "108"), &[Metal]),
        mon(kangaskhan()),
    );
    s.players[0].hand = vec![water(); hand];
    s.players[0].deck = vec![water(); 10];
    s.players[0].prizes = vec![water(); prizes];
    attack(s, 0)
}

#[test]
fn celebration_takes_two_prizes_with_exactly_thirty_cards_in_hand() {
    // Gholdengo 30C 108: exactly 30 cards in hand: take 2 Prize cards, then shuffle the hand
    // (the two Prize cards too) into the deck.
    let game = gholdengo_celebration(30, 6);
    let me = &game.state.players[0];
    assert_eq!(me.prizes.len(), 4);
    assert!(me.hand.is_empty());
    assert_eq!(me.deck.len(), 42);
    assert_eq!(logged(&game, EventKind::Prizes), vec![(0, None, 2)]);
    assert_eq!(logged(&game, EventKind::Shuffle), vec![(0, None, 0)]);
    assert_eq!(game.result(), None);
    // Fewer or more cards: nothing happens, the hand stays.
    for hand in [29, 31, 0] {
        let game = gholdengo_celebration(hand, 6);
        let me = &game.state.players[0];
        assert_eq!((me.prizes.len(), me.hand.len()), (6, hand));
        assert!(logged(&game, EventKind::Prizes).is_empty());
        assert!(logged(&game, EventKind::Shuffle).is_empty());
    }
}

#[test]
fn celebration_with_two_prizes_left_wins_the_game() {
    let game = gholdengo_celebration(30, 2);
    assert_eq!(game.result(), Some(GameResult::Win(0)));
    assert!(game.state.pending.is_empty() && game.state.effects.is_empty());
    // One Prize card left: it is taken and wins as well.
    let game = gholdengo_celebration(30, 1);
    assert_eq!(game.result(), Some(GameResult::Win(0)));
    assert_eq!(logged(&game, EventKind::Prizes).len(), 1);
}

/// Gengar POR 50 (Stage 2, 130 HP): Infinite Shadow; Gastly POR 48, Haunter POR 49 below it.
fn gengar() -> CardId {
    print("POR", "50")
}

/// Gengar on a Gastly and a Haunter, with a Darkness Energy and an Air Balloon, 110 damage.
fn hurt_gengar() -> InPlay {
    let mut stack = evolved(
        &[print("POR", "48"), print("POR", "49"), gengar()],
        &[energy(Darkness)],
    );
    stack.tools = vec![print("BLK", "79")];
    stack.damage = 110;
    stack
}

#[test]
fn gengar_goes_to_hand_when_an_attack_knocks_it_out() {
    let claws = || with_energy(charmander(), &[Fire, Fire]);
    let game = attack(duel(claws(), hurt_gengar()), 0);
    let me = &game.state.players[1];
    assert_eq!(kos(&game), 1);
    // The whole Pokémon goes into the hand, Gastly and Haunter below too
    // (https://compendium.pokegym.net/ruling/2308/); the attached cards are discarded.
    let stack = [print("POR", "48"), print("POR", "49"), gengar()];
    assert!(stack.iter().all(|c| me.hand.contains(c)));
    assert_eq!(me.discard, vec![energy(Darkness), print("BLK", "79")]);
    assert_eq!(
        logged(&game, EventKind::ToHand),
        stack.iter().map(|&c| (1, Some(c), 0)).collect::<Vec<_>>()
    );
    assert!(
        !logged(&game, EventKind::Discard)
            .iter()
            .any(|d| stack.contains(&d.1.unwrap()))
    );
    // The Knock Out itself is unchanged: 1 Prize card, a promotion.
    assert_eq!(prizes_taken(&game, 0), vec![1]);
    assert_eq!(game.legal_actions(), vec![mine(Slot::Bench(0))]);

    // Knocked Out on the Bench by an attack too (Cruel Arrow, 100 to a chosen Pokémon).
    let mut s = duel(with_energy(fezandipiti(), &[Water; 3]), mon(charmander()));
    let mut gengar_mon = hurt_gengar();
    gengar_mon.damage = 40;
    s.players[1].bench = vec![gengar_mon];
    let mut game = attack(s, 0);
    game.step(&theirs(Slot::Bench(0))).unwrap();
    assert!(game.state.players[1].hand.contains(&gengar()));
    assert!(game.state.players[1].bench.is_empty());

    // Its Ability off (Legendary Pyroduct switches off Evolution Pokémon): the usual discard.
    let mut s = duel(claws(), hurt_gengar());
    s.stadium = Some((print("DLR", "94"), 1));
    let game = attack(s, 0);
    assert!(!game.state.players[1].hand.contains(&gengar()));
    assert!(game.state.players[1].discard.contains(&gengar()));

    // Not "damage from an attack": a Knock Out by Poison at Pokémon Checkup is a plain discard.
    let mut s = duel(claws(), hurt_gengar());
    let target = s.players[1].active.as_mut().unwrap();
    target.poisoned = true;
    target.damage = 125;
    let mut game = Game::from_state(s, 1);
    game.step(&Action::EndTurn).unwrap();
    assert!(!game.state.players[1].hand.contains(&gengar()));
    assert!(game.state.players[1].discard.contains(&gengar()));
}

#[test]
fn hydra_breath_discards_six_basic_grass_and_knocks_out() {
    let grass = energy(Grass);
    let hydrapple = || with_energy(print("DRI", "18"), &[Grass]);
    let mut s = duel(hydrapple(), mon(dragapult()));
    s.players[0].hand = vec![grass; 6];
    s.players[0].hand.push(energy(Water));
    let mut game = attack(s, 0);
    for k in 0..6 {
        assert_eq!(game.legal_actions(), vec![Action::ChooseCard(grass)]);
        assert_eq!(effect_prompt(&game.state).unwrap().count, k);
        game.step(&Action::ChooseCard(grass)).unwrap();
    }
    // The 2 Prize cards (Water here) joined the Water in the hand; no Grass is left.
    assert_eq!(game.state.players[0].hand, vec![energy(Water); 3]);
    assert_eq!(game.state.players[0].discard, vec![grass; 6]);
    // Their Active is Knocked Out by the effect: 2 Prize cards, no attack damage.
    assert_eq!(kos(&game), 1);
    assert_eq!(prizes_taken(&game, 0), vec![2]);
    assert!(hits(&game, 1).is_empty());
    assert_eq!(game.decision_player(), 1);

    // One card short: nothing is discarded and nothing is Knocked Out.
    let mut s = duel(hydrapple(), mon(dragapult()));
    s.players[0].hand = vec![grass; 5];
    let game = attack(s, 0);
    assert_eq!(game.state.players[0].hand.len(), 5);
    assert_eq!(kos(&game), 0);
    assert_eq!(game.state.turn, 4);
}

#[test]
fn bring_down_knocks_out_the_pokemon_with_the_least_hp_remaining() {
    // Inteleon MEG 41 Bring Down ([W], 0): the Pokémon in play (either side) with the least HP
    // left, except Inteleon itself.
    let inteleon = || {
        let mut m = with_energy(print("MEG", "41"), &[Water]);
        m.damage = 140; // 10 HP left: the least of all, but never chosen
        m
    };
    let hurt = |card: CardId, damage: u16| {
        let mut m = mon(card);
        m.damage = damage;
        m
    };
    let board = |mine: u16, theirs: u16| {
        let mut s = setup(inteleon(), mon(dragapult()));
        s.players[0].bench = vec![hurt(froakie(), mine)];
        s.players[1].bench = vec![hurt(froakie(), theirs), mon(charmander())];
        s
    };
    // A tie between my Froakie and theirs (30 HP left each): the player chooses.
    let mut game = attack(board(30, 30), 0);
    let both = game.legal_actions();
    assert_eq!(both.len(), 2);
    assert!(both.contains(&mine(Slot::Bench(0))) && both.contains(&theirs(Slot::Bench(0))));
    assert_eq!(effect_prompt(&game.state).unwrap().kind, PromptKind::Heal);
    game.step(&theirs(Slot::Bench(0))).unwrap();
    // Knocked Out by the effect: a normal Prize card, no attack damage.
    assert_eq!(kos(&game), 1);
    assert_eq!(prizes_taken(&game, 0), vec![1]);
    assert_eq!(game.state.players[1].bench.len(), 1);
    assert_eq!(game.state.players[1].bench[0].top_card(), charmander());
    assert!(hits(&game, 1).is_empty());
    assert_eq!(game.state.players[0].active.as_ref().unwrap().damage, 140);
    assert_eq!(game.state.turn, 4);

    // The same tie, my own Pokémon: the opponent takes the Prize card.
    let mut game = attack(board(30, 30), 0);
    game.step(&mine(Slot::Bench(0))).unwrap();
    assert_eq!(prizes_taken(&game, 1), vec![1]);
    assert!(game.state.players[0].bench.is_empty());

    // Only theirs has the least HP left.
    let game = attack(board(20, 30), 0);
    assert_eq!(game.legal_actions(), vec![theirs(Slot::Bench(0))]);

    // The Pokémon with the least HP is out of reach of the effect (Mist Energy): it is still the
    // one to choose, and nothing is Knocked Out.
    let mut s = board(20, 30);
    s.players[1].bench[0].energy = vec![print("TEF", "161")];
    let mut game = attack(s, 0);
    assert_eq!(game.legal_actions(), vec![theirs(Slot::Bench(0))]);
    game.step(&theirs(Slot::Bench(0))).unwrap();
    assert_eq!(kos(&game), 0);
    assert_eq!(game.state.turn, 4);
}

/// "Knock Out 1 of ..." is a forced choice: a shielded Pokémon stays a choice, and choosing it
/// Knocks Out nothing (https://compendium.pokegym.net/ruling/2222/: the Mist Energy one
/// "would still be chosen").
#[test]
fn a_forced_knock_out_choice_keeps_shielded_pokemon() {
    let misty = |damage: u16| {
        let mut m = mon(froakie());
        m.damage = damage;
        m.energy = vec![mist()];
        m
    };
    // Bring Down: my Benched Froakie and their Benched Froakie with Mist Energy tie for the least
    // HP left. The attacker may choose theirs, and nothing is Knocked Out.
    let mut inteleon = with_energy(print("MEG", "41"), &[Water]);
    inteleon.damage = 140;
    let mut s = setup(inteleon, mon(dragapult()));
    let mut mine_hurt = mon(froakie());
    mine_hurt.damage = 30;
    s.players[0].bench = vec![mine_hurt];
    s.players[1].bench = vec![misty(30)];
    let mut game = attack(s, 0);
    let both = game.legal_actions();
    assert!(both.contains(&mine(Slot::Bench(0))) && both.contains(&theirs(Slot::Bench(0))));
    game.step(&theirs(Slot::Bench(0))).unwrap();
    assert_eq!(kos(&game), 0);
    assert_eq!(game.state.players[0].bench.len(), 1);
    assert_eq!(game.state.players[1].bench.len(), 1);
    assert_eq!(game.state.turn, 4);

    // Swinging Sphene's tails: every Benched Basic Pokémon, the Mist Energy one too.
    let sphene = with_energy(print("SSP", "133"), &[Grass, Water, Fighting]);
    let mut s = setup(sphene, mon(charmander()));
    s.players[1].bench = vec![misty(0), mon(froakie())];
    let tails = coin_seed(&s, &Action::Attack(1), false);
    let mut game = Game::from_state(s, tails);
    game.step(&Action::Attack(1)).unwrap();
    assert_eq!(
        game.legal_actions(),
        vec![theirs(Slot::Bench(0)), theirs(Slot::Bench(1))]
    );
    game.step(&theirs(Slot::Bench(0))).unwrap();
    assert_eq!(kos(&game), 0);
    assert_eq!(game.state.players[1].bench.len(), 2);
    assert_eq!(game.state.turn, 4);
}

#[test]
fn evil_incineration_discards_their_active_pokemon_and_all_attached_cards() {
    // Team Rocket's Moltres ex DRI 31 Evil Incineration ([R][C][C][C], 0).
    let tr = print("DRI", "182");
    let moltres = |attached: &[CardId]| {
        let mut m = with_energy(print("DRI", "31"), &[Fire, Fire, Fire]);
        m.energy.extend(attached);
        m
    };
    let mut defender = with_energy(dragapult(), &[Fire]);
    defender.tools = vec![print("TEF", "152")];
    let s = duel(moltres(&[tr]), defender.clone());
    let mut game = attack(s.clone(), 1);
    // A Team Rocket's Energy is discarded first.
    assert_eq!(game.legal_actions(), vec![Action::ChooseCard(tr)]);
    game.step(&Action::ChooseCard(tr)).unwrap();
    assert!(game.state.players[0].discard.contains(&tr));
    // Their Active, its Energy and its Tool are discarded: not a Knock Out, no Prize card.
    let opp = &game.state.players[1];
    assert!(opp.active.is_none());
    for c in [dragapult(), energy(Fire), print("TEF", "152")] {
        assert!(opp.discard.contains(&c));
    }
    assert_eq!(kos(&game), 0);
    assert_eq!(game.state.players[0].prizes.len(), 6);
    // They promote their Bench.
    assert_eq!(game.decision_player(), 1);
    assert_eq!(game.legal_actions(), vec![mine(Slot::Bench(0))]);

    // Without a Team Rocket's Energy attached the attack (paid with Fire) does nothing.
    let game = attack(duel(moltres(&[energy(Fire)]), defender.clone()), 1);
    assert_eq!(
        game.state.players[1].active.as_ref().unwrap().top_card(),
        dragapult()
    );
    assert_eq!(game.state.players[0].discard.len(), 0);
    assert_eq!(game.state.turn, 4);

    // Mist Energy: the Energy is discarded, their Pokémon stays.
    let mut shielded = defender.clone();
    shielded.energy = vec![print("TEF", "161")];
    let mut game = attack(duel(moltres(&[tr]), shielded), 1);
    game.step(&Action::ChooseCard(tr)).unwrap();
    assert_eq!(
        game.state.players[1].active.as_ref().unwrap().top_card(),
        dragapult()
    );

    // Their only Pokémon: they lose the game.
    let s = setup(moltres(&[tr]), defender);
    let mut game = attack(s, 1);
    game.step(&Action::ChooseCard(tr)).unwrap();
    assert_eq!(game.state.result, Some(GameResult::Win(0)));
}

#[test]
fn onyx_takes_a_prize_card_after_discarding_all_energy() {
    // Umbreon ex PRE 60 Onyx ([L][P][D], 0).
    let umbreon = || with_energy(print("PRE", "60"), &[Lightning, Psychic, Darkness]);
    let s = duel(umbreon(), mon(dragapult()));
    let game = attack(s.clone(), 1);
    let me = &game.state.players[0];
    assert!(me.active.as_ref().unwrap().energy.is_empty());
    assert_eq!(me.discard.len(), 3);
    // One Prize card into the hand, a public Prizes event.
    assert_eq!(me.prizes.len(), 5);
    assert_eq!(me.hand, vec![water()]);
    assert_eq!(prizes_taken(&game, 0), vec![1]);
    assert_eq!(game.state.turn, 4);

    // The last Prize card wins the game.
    let mut last = s;
    last.players[0].prizes = vec![water()];
    let game = attack(last, 1);
    assert_eq!(game.state.result, Some(GameResult::Win(0)));
}

#[test]
fn shattering_speed_discards_this_pokemon_and_all_attached_cards() {
    // Revavroom ex SFA 15 Shattering Speed ([M][M][M], 250).
    let (rev, tool) = (print("SFA", "15"), print("TEF", "152"));
    let revavroom = || {
        let mut m = with_energy(rev, &[Metal, Metal, Metal]);
        m.tools = vec![tool];
        m
    };
    let mut game = attack(duel(revavroom(), mon(dragapult())), 1);
    assert_eq!(hits(&game, 1), vec![(Some(dragapult()), 250)]);
    // It, its Energy and its Tool are discarded: not a Knock Out, no Prize card.
    let me = &game.state.players[0];
    assert!(me.active.is_none());
    assert_eq!(me.discard.len(), 5);
    for c in [rev, energy(Metal), tool] {
        assert!(me.discard.contains(&c));
    }
    assert_eq!(kos(&game), 0);
    assert_eq!(game.state.players[1].prizes.len(), 6);
    // I promote my Bench Pokémon, then it is their turn.
    assert_eq!(game.decision_player(), 0);
    assert_eq!(game.legal_actions(), vec![mine(Slot::Bench(0))]);
    game.step(&mine(Slot::Bench(0))).unwrap();
    assert_eq!(game.state.turn, 4);

    // It also Knocks Out their Active: one Prize card for me, both sides promote.
    let mut game = attack(duel(revavroom(), mon(charmander())), 1);
    assert_eq!(prizes_taken(&game, 0), vec![1]);
    assert_eq!(kos(&game), 1);
    while !game.state.pending.is_empty() {
        let action = game.legal_actions()[0].clone();
        game.step(&action).unwrap();
    }
    assert!(game.state.players.iter().all(|p| p.active.is_some()));
    assert_eq!(game.state.turn, 4);

    // Its only Pokémon: I lose the game.
    let game = attack(setup(revavroom(), mon(dragapult())), 1);
    assert_eq!(game.state.result, Some(GameResult::Win(1)));
}

#[test]
fn tri_kinesis_knocks_out_one_of_their_pokemon_on_three_heads() {
    // Team Rocket's Exeggutor ASC 78 Tri Kinesis (index 0, [C][C], 0): 3 coins, all heads: I
    // choose 1 of their Pokémon, Active or Benched; it is Knocked Out by the effect.
    let exeggutor = print("ASC", "78");
    let heads_of = |s: &State| {
        let seeds = (0..512).map(|seed| {
            let mut game = Game::from_state(s.clone(), seed);
            game.step(&Action::Attack(0)).unwrap();
            let flips = logged(&game, EventKind::CoinFlip);
            (seed, flips.iter().filter(|f| f.2 == 1).count())
        });
        seeds.collect::<Vec<_>>()
    };
    let s = duel(with_energy(exeggutor, &[Water, Water]), mon(dragapult()));
    let seed_all = heads_of(&s).into_iter().find(|x| x.1 == 3).unwrap().0;
    let seed_not = heads_of(&s).into_iter().find(|x| x.1 < 3).unwrap().0;

    // All heads: the Active and the Bench are all offered, I take the Benched one.
    let mut game = Game::from_state(s.clone(), seed_all);
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(effect_prompt(&game.state).unwrap().kind, PromptKind::Heal);
    assert_eq!(
        game.legal_actions(),
        vec![theirs(Slot::Active), theirs(Slot::Bench(0))]
    );
    game.step(&theirs(Slot::Bench(0))).unwrap();
    assert_eq!(kos(&game), 1);
    assert_eq!(prizes_taken(&game, 0), vec![1]);
    assert!(game.state.players[1].bench.is_empty());
    assert!(hits(&game, 1).is_empty(), "an effect, not attack damage");
    assert_eq!(game.state.turn, 4);

    // The Active: Knocked Out, the opponent promotes their Bench.
    let mut game = Game::from_state(s.clone(), seed_all);
    game.step(&Action::Attack(0)).unwrap();
    game.step(&theirs(Slot::Active)).unwrap();
    assert_eq!(kos(&game), 1);
    assert_eq!(game.decision_player(), 1);
    assert_eq!(game.legal_actions(), vec![mine(Slot::Bench(0))]);

    // Not all heads: nothing happens.
    let mut game = Game::from_state(s.clone(), seed_not);
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(kos(&game), 0);
    assert_eq!(game.state.turn, 4);

    // A Pokémon the attack's effects don't reach (Mist Energy) is still offered, but choosing it
    // Knocks Out nothing.
    let mut shielded = s.clone();
    shielded.players[1].bench[0].energy = vec![mist()];
    let mut game = Game::from_state(shielded, seed_all);
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(
        game.legal_actions(),
        vec![theirs(Slot::Active), theirs(Slot::Bench(0))]
    );
    game.step(&theirs(Slot::Bench(0))).unwrap();
    assert_eq!(kos(&game), 0);
    assert_eq!(game.state.turn, 4);
}

#[test]
fn the_taker_picks_a_face_up_or_a_face_down_prize_card() {
    // One of my Prize cards is face up (Team Rocket's Bother-Bot turned it up), five are face
    // down: my Knock Out's Prize card is a face-up or a face-down one, my choice.
    let up = print("MEG", "131");
    let board = || {
        let mut s = duel(with_energy(dragapult(), &[Water]), mon(froakie()));
        s.players[0].prizes = vec![water(); 5];
        s.players[0].prizes.push(up);
        s.players[0].prizes_up = 1;
        s
    };
    let mut game = attack(board(), 0);
    assert_eq!(game.state.decision_player(), 0);
    let prompt = effect_prompt(&game.state).map(|q| q.kind);
    assert_eq!(prompt, Some(PromptKind::TakePrize));
    assert_eq!(
        game.legal_actions(),
        vec![Action::ChooseCard(up), Action::Done]
    );
    let text = player_view(&game.state, 0).pending;
    let ask = format!(
        "{}: take a Prize card (Done: a face-down one)",
        card(up).name
    );
    assert_eq!(text, Some(ask));
    // A face-down one: the face-up card stays.
    game.step(&Action::Done).unwrap();
    let me = &game.state.players[0];
    assert_eq!((me.face_up_prizes(), me.prizes.len()), (&[up][..], 5));
    assert_eq!(me.hand, vec![water()]);
    assert_eq!(logged(&game, EventKind::Prizes), vec![(0, None, 1)]);
    // The face-up one.
    let mut game = attack(board(), 0);
    game.step(&Action::ChooseCard(up)).unwrap();
    let me = &game.state.players[0];
    assert_eq!((me.prizes_up, me.prizes.clone()), (0, vec![water(); 5]));
    assert_eq!(me.hand, vec![up]);

    // An effect's Prize cards too (Gholdengo's Celebration takes 2), one at a time; then the
    // effect goes on (the hand, with both, is shuffled into the deck).
    let mut s = duel(
        with_energy(print("30C", "108"), &[Metal]),
        mon(kangaskhan()),
    );
    s.players[0].hand = vec![water(); 30];
    s.players[0].prizes = vec![water(); 5];
    s.players[0].prizes.push(up);
    s.players[0].prizes_up = 1;
    let mut game = attack(s, 0);
    let prompt = effect_prompt(&game.state).map(|q| (q.kind, q.count, q.max));
    assert_eq!(prompt, Some((PromptKind::TakePrize, 0, 2)));
    game.step(&Action::Done).unwrap();
    let prompt = effect_prompt(&game.state).map(|q| (q.kind, q.count, q.max));
    assert_eq!(prompt, Some((PromptKind::TakePrize, 1, 2)));
    game.step(&Action::ChooseCard(up)).unwrap();
    let me = &game.state.players[0];
    assert_eq!((me.prizes_up, me.prizes.len(), me.hand.len()), (0, 4, 0));
    assert!(me.deck.contains(&up));
    assert_eq!(logged(&game, EventKind::Prizes), vec![(0, None, 2)]);
    assert_eq!(logged(&game, EventKind::Shuffle), vec![(0, None, 0)]);
    assert_eq!(game.state.current, 1);

    // Taking every Prize card left: the order changes nothing, so no question (and the win).
    let mut s = duel(
        with_energy(print("30C", "108"), &[Metal]),
        mon(kangaskhan()),
    );
    s.players[0].hand = vec![water(); 30];
    s.players[0].prizes = vec![water(), up];
    s.players[0].prizes_up = 1;
    let game = attack(s, 0);
    assert_eq!(game.result(), Some(GameResult::Win(0)));
    assert_eq!(logged(&game, EventKind::Prizes), vec![(0, None, 2)]);
}
