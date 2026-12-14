//! Coin flips, self-damage and Special Conditions from attacks (templates in `src/templates/`).

use crate::common::*;
use pkm_engine::actions::Action;
use pkm_engine::cards::EnergyType::{Darkness, Fighting, Fire, Grass, Lightning, Psychic, Water};
use pkm_engine::cards::{CardId, EnergyType};
use pkm_engine::effects::MarkerKind;
use pkm_engine::effects::PromptKind;
use pkm_engine::game::Game;
use pkm_engine::observe::effect_prompt;
use pkm_engine::state::{Decision, EventKind, GameResult, InPlay, Marker, Rotation, Slot, State};
use pkm_engine::testing::{coin_seed, energy, logged, options, print};

/// The attacker (with `types` attached) in the Active Spot against Mega Kangaskhan ex.
fn duel(card: CardId, types: &[EnergyType]) -> State {
    setup(with_energy(card, types), with_energy(kangaskhan(), &[]))
}

/// Plays attack `attack` with `seed`; returns the game and the coin results (1 = heads).
fn run(s: &State, attack: u8, seed: u64) -> (Game, Vec<i16>) {
    let mut game = Game::from_state(s.clone(), seed);
    game.step(&Action::Attack(attack)).unwrap();
    let flips = logged(&game, EventKind::CoinFlip)
        .into_iter()
        .map(|f| f.2)
        .collect();
    (game, flips)
}

/// The damage the defender took (`None`: no Damage event).
fn damage_to_kangaskhan(game: &Game) -> Option<i16> {
    logged(game, EventKind::Damage)
        .into_iter()
        .find(|d| d.0 == 1)
        .map(|d| d.2)
}

fn heads(flips: &[i16]) -> i16 {
    flips.iter().filter(|&&f| f == 1).count() as i16
}

#[test]
fn flip_coins_times_counts_every_coin() {
    // Nuzleaf TEF 4 Comet Slap (30x, 3 coins) and Shroomish TEF 6 Double Headbutt (10x, 2 coins).
    let nuzleaf = duel(print("TEF", "4"), &[Water, Water]);
    let shroomish = duel(print("TEF", "6"), &[Water]);
    for seed in 0..16 {
        let (game, flips) = run(&nuzleaf, 1, seed);
        assert_eq!(flips.len(), 3);
        let h = heads(&flips);
        assert_eq!(damage_to_kangaskhan(&game), (h > 0).then_some(30 * h));
        let (game, flips) = run(&shroomish, 0, seed);
        assert_eq!(flips.len(), 2);
        let h = heads(&flips);
        assert_eq!(damage_to_kangaskhan(&game), (h > 0).then_some(10 * h));
    }
}

#[test]
fn play_rough_adds_thirty_on_heads() {
    // Azumarill TEF 65: Flip a coin. If heads, this attack does 30 more damage.
    let s = duel(print("TEF", "65"), &[Psychic]);
    let heads_seed = coin_seed(&s, &Action::Attack(0), true);
    assert_eq!(damage_to_kangaskhan(&run(&s, 0, heads_seed).0), Some(60));
    let tails_seed = coin_seed(&s, &Action::Attack(0), false);
    assert_eq!(damage_to_kangaskhan(&run(&s, 0, tails_seed).0), Some(30));
    // Applin TWM 17 Ram (10 + 20): another number, same template.
    let s = duel(print("TWM", "17"), &[Grass]);
    let heads_seed = coin_seed(&s, &Action::Attack(0), true);
    assert_eq!(damage_to_kangaskhan(&run(&s, 0, heads_seed).0), Some(30));
    let tails_seed = coin_seed(&s, &Action::Attack(0), false);
    assert_eq!(damage_to_kangaskhan(&run(&s, 0, tails_seed).0), Some(10));
}

#[test]
fn until_tails_bonus_counts_every_head() {
    // Shiinotic SSP 9 (60 + 30) and Voltorb ex ASC 58 (100 + 100) vs Kangaskhan.
    let shiinotic = duel(print("SSP", "9"), &[Grass, Water]);
    let voltorb = duel(print("ASC", "58"), &[Water, Water, Water]);
    let mut most = 0;
    for seed in 0..32 {
        let (game, flips) = run(&shiinotic, 0, seed);
        assert_eq!(flips.len() as i16, heads(&flips) + 1);
        assert_eq!(damage_to_kangaskhan(&game), Some(60 + 30 * heads(&flips)));
        let (game, flips) = run(&voltorb, 0, seed);
        assert_eq!(flips.len() as i16, heads(&flips) + 1);
        assert_eq!(damage_to_kangaskhan(&game), Some(100 + 100 * heads(&flips)));
        most = most.max(heads(&flips));
    }
    assert!(most > 0, "some seed flips heads");
}

#[test]
fn ball_roll_counts_heads_until_tails() {
    // Marill TEF 64: 10 x heads, one flip more than there are heads.
    let s = duel(print("TEF", "64"), &[Water]);
    let mut zero_heads = false;
    for seed in 0..32 {
        let (game, flips) = run(&s, 0, seed);
        let h = heads(&flips);
        assert_eq!(flips.len() as i16, h + 1);
        assert_eq!(damage_to_kangaskhan(&game), (h > 0).then_some(10 * h));
        zero_heads |= h == 0;
    }
    assert!(zero_heads, "some seed flips tails first");
}

#[test]
fn scissor_swing_adds_thirty_per_heads() {
    // Parasect JTG 5 Attack(1): 60 + 30 per heads, 2 flips (both flipped, even after tails).
    let s = duel(print("JTG", "5"), &[Grass, Water]);
    for seed in 0..16 {
        let (game, flips) = run(&s, 1, seed);
        assert_eq!(flips.len(), 2);
        assert_eq!(damage_to_kangaskhan(&game), Some(60 + 30 * heads(&flips)));
    }
}

#[test]
fn self_damage_hits_the_attacker_without_weakness() {
    // Rellor TEF 23 (50 HP, 40 damage already) vs kangaskhan(); my Bench [Charmander].
    let rellor = print("TEF", "23");
    let mut hurt = with_energy(rellor, &[Water]);
    hurt.damage = 40;
    let mut s = setup(hurt, with_energy(kangaskhan(), &[]));
    s.players[0].bench = vec![InPlay::new(charmander(), 0)];
    let mut game = Game::from_state(s, 0);
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(
        logged(&game, EventKind::Damage),
        vec![(1, Some(kangaskhan()), 30), (0, Some(rellor), 10)]
    );
    assert_eq!(game.state.players[1].prizes.len(), 5); // Rellor knocked out once
    assert_eq!(
        game.state.pending.last().unwrap().decision,
        Decision::PromoteActive
    );

    // Koraidon ex TEF 120 Kaiser Tackle: 280 to them, 60 to itself (no Weakness either way).
    let koraidon = print("TEF", "120");
    let s = duel(koraidon, &[Fire, Fighting, Fighting]);
    let (game, _) = run(&s, 1, 0);
    assert_eq!(
        logged(&game, EventKind::Damage),
        vec![(1, Some(kangaskhan()), 280), (0, Some(koraidon), 60)]
    );
    assert_eq!(game.state.players[0].active.as_ref().unwrap().damage, 60);
}

#[test]
fn attack_conditions_hit_their_targets() {
    let conditions = |card: CardId, types: &[EnergyType]| {
        let (game, _) = run(&duel(card, types), 0, 0);
        let events = logged(&game, EventKind::Condition);
        (game, events)
    };
    // Haunter TEF 103: their Active is Poisoned.
    let (game, events) = conditions(print("TEF", "103"), &[Darkness, Darkness]);
    assert!(game.state.players[1].active.as_ref().unwrap().poisoned);
    assert_eq!(events, vec![(1, Some(kangaskhan()), 0)]);
    // Ninetales TWM 27: Burned, then Confused.
    let (game, events) = conditions(print("TWM", "27"), &[Fire, Fire]);
    let theirs = game.state.players[1].active.as_ref().unwrap();
    assert!(theirs.burned);
    assert_eq!(theirs.rotation, Some(Rotation::Confused));
    assert_eq!(
        events,
        vec![(1, Some(kangaskhan()), 1), (1, Some(kangaskhan()), 3)]
    );
    // Vileplume PFL 3: Asleep and Poisoned.
    let (game, _) = conditions(print("PFL", "3"), &[Grass]);
    let theirs = game.state.players[1].active.as_ref().unwrap();
    assert_eq!(theirs.rotation, Some(Rotation::Asleep));
    assert!(theirs.poisoned);
    // Conkeldurr TWM 105 Tantrum: MY Active is Confused.
    let conkeldurr = print("TWM", "105");
    let (game, events) = conditions(conkeldurr, &[Fighting]);
    assert_eq!(events, vec![(0, Some(conkeldurr), 3)]);
    assert_eq!(
        game.state.players[0].active.as_ref().unwrap().rotation,
        Some(Rotation::Confused)
    );
    assert_eq!(
        game.state.players[1].active.as_ref().unwrap().rotation,
        None
    );
    // Snorlax 30C 119 (130): Asleep, its own.
    let snorlax = print("30C", "119");
    let (game, events) = conditions(snorlax, &[Water; 3]);
    assert_eq!(events, vec![(0, Some(snorlax), 2)]);
    assert_eq!(
        game.state.players[0].active.as_ref().unwrap().rotation,
        Some(Rotation::Asleep)
    );
}

#[test]
fn fake_out_paralyzes_on_heads_only() {
    // Litten TEF 32: Flip a coin. If heads, their Active is Paralyzed.
    let mut s = duel(print("TEF", "32"), &[Fire]);
    s.players[1].active = Some(with_energy(kangaskhan(), &[Water; 4]));
    s.players[1].bench = vec![InPlay::new(charmander(), 0)];
    let can_act = |game: &Game| {
        game.legal_actions()
            .iter()
            .any(|a| matches!(a, Action::Attack(_) | Action::Retreat { .. }))
    };

    let heads_seed = coin_seed(&s, &Action::Attack(0), true);
    let (game, _) = run(&s, 0, heads_seed);
    assert_eq!(
        logged(&game, EventKind::Condition),
        vec![(1, Some(kangaskhan()), 4)]
    );
    assert_eq!(game.state.turn, 4);
    assert!(
        !can_act(&game),
        "a Paralyzed Pokemon can't attack or retreat"
    );

    let tails_seed = coin_seed(&s, &Action::Attack(0), false);
    let (game, _) = run(&s, 0, tails_seed);
    assert!(logged(&game, EventKind::Condition).is_empty());
    assert!(can_act(&game), "control: the same turn without Paralysis");

    // Glimmora TWM 109: heads gives Paralyzed and Poisoned, tails nothing.
    let s = duel(print("TWM", "109"), &[Water]);
    let heads_seed = coin_seed(&s, &Action::Attack(0), true);
    let (game, _) = run(&s, 0, heads_seed);
    let theirs = game.state.players[1].active.as_ref().unwrap();
    assert!(theirs.poisoned);
    assert!(matches!(theirs.rotation, Some(Rotation::Paralyzed { .. })));
    let tails_seed = coin_seed(&s, &Action::Attack(0), false);
    let (game, _) = run(&s, 0, tails_seed);
    assert!(logged(&game, EventKind::Condition).is_empty());
}

#[test]
fn a_new_rotation_replaces_the_old_but_poison_stays() {
    // Their Active is Poisoned and Confused; Snom TEF 45 Powder Snow puts it to sleep.
    let mut s = duel(print("TEF", "45"), &[Water]);
    let theirs = s.players[1].active.as_mut().unwrap();
    theirs.poisoned = true;
    theirs.rotation = Some(Rotation::Confused);
    let (game, _) = run(&s, 0, 0);
    let theirs = game.state.players[1].active.as_ref().unwrap();
    assert_eq!(theirs.rotation, Some(Rotation::Asleep));
    assert!(theirs.poisoned);
}

#[test]
fn repeated_poison_logs_no_condition() {
    // Haunter TEF 103 poisons an already Poisoned Active: nothing changes, nothing is logged.
    let mut s = duel(print("TEF", "103"), &[Darkness, Darkness]);
    s.players[1].active.as_mut().unwrap().poisoned = true;
    let (game, _) = run(&s, 0, 0);
    assert!(game.state.players[1].active.as_ref().unwrap().poisoned);
    assert!(logged(&game, EventKind::Condition).is_empty());
}

#[test]
fn confused_tails_logs_the_self_damage() {
    // A Confused attacker on tails takes 30 through the self-damage path (a Damage event).
    let mut s = duel(charmander(), &[Fire, Fire]);
    s.players[0].active.as_mut().unwrap().rotation = Some(Rotation::Confused);
    let mut tails = 0;
    for seed in 0..16 {
        let (game, _) = run(&s, 0, seed);
        if game.state.players[0].active.as_ref().unwrap().damage == 30 {
            assert_eq!(
                logged(&game, EventKind::Damage),
                vec![(0, Some(charmander()), 30)]
            );
            tails += 1;
        }
    }
    assert!(tails > 0);
}

#[test]
fn cinccino_ex_prevents_damage_on_heads() {
    let cinccino = print("CRI", "73");
    // Haunter TEF 103 Super Poison Breath: 30 damage, then Poisoned.
    let haunter = with_energy(print("TEF", "103"), &[Darkness, Darkness]);
    let s = setup(haunter, InPlay::new(cinccino, 0));
    let attack = Action::Attack(0);
    for (heads, dealt) in [(true, vec![]), (false, vec![(Some(cinccino), 30)])] {
        let mut game = Game::from_state(s.clone(), coin_seed(&s, &attack, heads));
        game.step(&attack).unwrap();
        // The defender's owner flips, in public.
        let flips = logged(&game, EventKind::CoinFlip);
        assert_eq!(flips, vec![(1, None, heads as i16)]);
        assert_eq!(hits(&game, 1), dealt);
        // The rest of the attack still happens.
        assert!(game.state.players[1].active.as_ref().unwrap().poisoned);
    }
    // No damage, no coin: Gengar ex 30C 90 Chaotic Pain places damage counters.
    let gengar = with_energy(print("30C", "90"), &[Darkness, Darkness]);
    let mut game = Game::from_state(setup(gengar, InPlay::new(cinccino, 0)), 1);
    game.step(&attack).unwrap();
    game.step(&attack_theirs(Slot::Active)).unwrap();
    assert!(logged(&game, EventKind::CoinFlip).is_empty());
    assert!(hits(&game, 1).is_empty());
    assert_eq!(damage_on(&game, 1, Slot::Active), 130);
}

fn badge() -> CardId {
    print("PBL", "74")
}

/// `card` holding Backtrack Badge, with `n` Water attached, against Mega Kangaskhan ex.
fn badged(card: CardId, n: usize) -> State {
    let mut s = duel(card, &vec![Water; n]);
    s.players[0].active.as_mut().unwrap().tools = vec![badge()];
    s
}

/// Plays attack `attack` with the coins forced to `coins` (true = heads).
fn forced(s: &State, attack: u8, coins: &[bool]) -> Game {
    let mut game = Game::from_state(s.clone(), 0);
    game.force_coins(coins);
    game.step(&Action::Attack(attack)).unwrap();
    game
}

/// The open decision is Backtrack Badge's: flip those coins again (`Yes`) or not (`Done`).
fn badge_asks(game: &Game) -> bool {
    let prompt = effect_prompt(&game.state);
    game.legal_actions() == [Action::Yes, Action::Done]
        && prompt.is_some_and(|p| p.kind == PromptKind::UseAbility && p.source == badge())
}

fn flips(game: &Game) -> Vec<i16> {
    let all = logged(game, EventKind::CoinFlip);
    all.into_iter().map(|f| f.2).collect()
}

#[test]
fn backtrack_badge_reflips_attack_coins() {
    let combo = badged(kangaskhan(), 3);
    // Rapid-Fire Combo (200 + 50 per heads until tails): heads, heads, tails asks before any
    // damage; flipping again (heads, tails) counts from zero: 250, not 350.
    let mut game = forced(&combo, 0, &[true, true, false, true, false]);
    assert!(badge_asks(&game));
    assert_eq!(game.state.decision_player(), 0);
    assert!(hits(&game, 1).is_empty());
    game.step(&Action::Yes).unwrap();
    assert_eq!(flips(&game), [1, 1, 0, 1, 0]);
    assert_eq!(hits(&game, 1), vec![(Some(kangaskhan()), 250)]);
    // Once per turn: the new coins ask nothing, the turn is over.
    assert_eq!((game.state.turn, game.state.current), (4, 1));
    // A reflip with the same result, and `Done`: 250 either way.
    let mut game = forced(&combo, 0, &[true, false, true, false]);
    game.step(&Action::Yes).unwrap();
    assert_eq!(flips(&game), [1, 0, 1, 0]);
    assert_eq!(hits(&game, 1), vec![(Some(kangaskhan()), 250)]);
    let mut game = forced(&combo, 0, &[true, false]);
    game.step(&Action::Done).unwrap();
    assert_eq!(flips(&game), [1, 0]);
    assert_eq!(hits(&game, 1), vec![(Some(kangaskhan()), 250)]);

    // The next turn of the holder asks again: their Mega Kangaskhan ex ends turn 4.
    let mut game = forced(&combo, 0, &[true, false, false]);
    game.step(&Action::Yes).unwrap();
    game.step(&Action::EndTurn).unwrap();
    game.force_coins(&[false]);
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(game.state.turn, 5);
    assert!(badge_asks(&game));

    // A Confused holder: the Confusion coin (heads) is not the attack's; only the attack's coins
    // flip again.
    let mut s = combo.clone();
    s.players[0].active.as_mut().unwrap().rotation = Some(Rotation::Confused);
    let mut game = forced(&s, 0, &[true, true, false, false]);
    assert!(badge_asks(&game));
    game.step(&Action::Yes).unwrap();
    assert_eq!(flips(&game), [1, 1, 0, 0]);
    assert_eq!(hits(&game, 1), vec![(Some(kangaskhan()), 200)]);

    // Zigzagoon's Surprise Attack: tails stops the attack; flipping again, heads does 30.
    let mut game = forced(&badged(print("PFL", "81"), 1), 0, &[false, true]);
    assert!(badge_asks(&game));
    game.step(&Action::Yes).unwrap();
    assert_eq!(hits(&game, 1), vec![(Some(kangaskhan()), 30)]);

    // Mega Audino ex's Kaleidowaltz: 3 heads, then 1 heads: up to 2 Basic Energy (the new count).
    let mut game = forced(&badged(print("ASC", "172"), 1), 0, &[true; 3]);
    assert!(badge_asks(&game));
    game.force_coins(&[false, true, false]);
    game.step(&Action::Yes).unwrap();
    for _ in 0..2 {
        game.step(&Action::ChooseCard(water())).unwrap();
        game.step(&mine(Slot::Active)).unwrap();
    }
    assert_eq!((game.state.turn, game.state.current), (4, 1));
    assert_eq!(
        game.state.players[0].active.as_ref().unwrap().energy.len(),
        3
    );

    // Coins flipped after the damage: Maushold's Gnaw Together (one coin per Maushold): tails
    // asks, and the new heads mills 2 cards.
    let mut game = forced(&badged(print("30C", "125"), 1), 0, &[false, true]);
    assert!(badge_asks(&game));
    assert!(game.state.players[1].discard.is_empty());
    game.step(&Action::Yes).unwrap();
    assert_eq!(flips(&game), [0, 1]);
    assert_eq!(game.state.players[1].discard.len(), 2);
    assert_eq!((game.state.turn, game.state.current), (4, 1));
    // Stoutland's Odor Sleuth (3 coins): no heads asks; flipping again, 1 heads lets it take one.
    let mut s = badged(print("WHT", "76"), 2);
    s.players[0].discard = vec![energy(Fire), energy(Grass)];
    let mut game = forced(&s, 0, &[false; 3]);
    assert!(badge_asks(&game));
    game.force_coins(&[true, false, false]);
    game.step(&Action::Yes).unwrap();
    assert_eq!(
        options(&game),
        (sorted(vec![energy(Fire), energy(Grass)]), false)
    );

    // Not asked: a holder that isn't Colorless (Azumarill's Play Rough), or under Jamming Tower.
    let game = forced(&badged(print("TEF", "65"), 1), 0, &[true]);
    assert_eq!(hits(&game, 1), vec![(Some(kangaskhan()), 60)]);
    assert_eq!(game.state.turn, 4);
    let mut s = combo.clone();
    s.stadium = Some((print("TWM", "153"), 1));
    let game = forced(&s, 0, &[true, false]);
    assert_eq!(hits(&game, 1), vec![(Some(kangaskhan()), 250)]);
    assert_eq!(game.state.turn, 4);
}

#[test]
fn backtrack_badge_asks_before_target_together_hits() {
    // Tauros CRI 69 with the Badge and another Tauros on the Bench: the target, then 2 coins
    // (tails, tails), then the Badge asks before any damage; flipping again, 2 heads do 100.
    let mut s = badged(print("CRI", "69"), 2);
    s.players[0].bench = vec![InPlay::new(print("CRI", "69"), 0)];
    let mut game = Game::from_state(s, 0);
    game.force_coins(&[false, false, true, true]);
    game.step(&Action::Attack(0)).unwrap();
    game.step(&theirs(Slot::Active)).unwrap();
    assert!(badge_asks(&game));
    assert!(logged(&game, EventKind::Damage).is_empty());
    game.step(&Action::Yes).unwrap();
    assert_eq!(flips(&game), [0, 0, 1, 1]);
    assert_eq!(hits(&game, 1), vec![(Some(kangaskhan()), 100)]);
    assert_eq!((game.state.turn, game.state.current), (4, 1));
}

#[test]
fn charge_up_dash_attaches_basic_energy_per_heads() {
    // Pikachu 30C 42: flip until tails; up to that many Basic Lightning Energy from the deck onto
    // this Pokémon; shuffle.
    let (lightning, fire) = (energy(Lightning), energy(Fire));
    let mut s = duel(print("30C", "42"), &[Water]);
    s.players[0].deck = vec![lightning, lightning, lightning, fire, froakie()];
    let seed_with = |want: i16| (0..2048).find(|&seed| heads(&run(&s, 0, seed).1) == want);
    // 2 heads: up to 2; only Basic Lightning Energy is offered (not Fire, not a Pokémon).
    let mut game = run(&s, 0, seed_with(2).unwrap()).0;
    assert_eq!(options(&game), (vec![lightning], true));
    game.step(&Action::ChooseCard(lightning)).unwrap();
    game.step(&Action::ChooseCard(lightning)).unwrap();
    let held = game.state.players[0]
        .active
        .as_ref()
        .unwrap()
        .energy
        .clone();
    assert_eq!(held, vec![water(), lightning, lightning]);
    assert_eq!(logged(&game, EventKind::Shuffle).len(), 1);
    assert_eq!(game.state.turn, 4);
    // Tails first: nothing to attach, the attack just ends.
    let game = run(&s, 0, seed_with(0).unwrap()).0;
    assert_eq!(game.state.turn, 4);
    assert_eq!(
        game.state.players[0].active.as_ref().unwrap().energy.len(),
        1
    );
    // No Basic Lightning Energy in the deck: only `Done` is offered.
    let mut empty = s.clone();
    empty.players[0].deck = vec![fire, froakie()];
    let mut game = run(&empty, 0, seed_with(2).unwrap()).0;
    assert_eq!(options(&game), (vec![], true));
    game.step(&Action::Done).unwrap();
    assert_eq!(game.state.turn, 4);
    assert_eq!(
        game.state.players[0].active.as_ref().unwrap().energy.len(),
        1
    );
}

#[test]
fn strolls_so_much_searches_a_card_on_heads() {
    // Gimmighoul 30C 81: flip a coin; on heads search the deck for any card; shuffle.
    let s = {
        let mut s = duel(print("30C", "81"), &[Water]);
        s.players[0].deck = vec![water(), charmander(), froakie()];
        s
    };
    let heads_seed = coin_seed(&s, &Action::Attack(0), true);
    let mut game = run(&s, 0, heads_seed).0;
    // "A card" of any kind: one is taken, no `Done`.
    assert_eq!(
        options(&game),
        (sorted(vec![water(), charmander(), froakie()]), false)
    );
    game.step(&Action::ChooseCard(charmander())).unwrap();
    assert_eq!(game.state.players[0].hand, vec![charmander()]);
    assert_eq!(game.state.players[0].deck.len(), 2);
    assert_eq!(logged(&game, EventKind::Shuffle).len(), 1);
    assert_eq!(game.state.turn, 4);
    // Tails: nothing is offered, the hand stays empty and the deck is not shuffled.
    let tails_seed = coin_seed(&s, &Action::Attack(0), false);
    let game = run(&s, 0, tails_seed).0;
    assert_eq!(game.state.turn, 4);
    assert!(game.state.players[0].hand.is_empty());
    assert!(logged(&game, EventKind::Shuffle).is_empty());
}

#[test]
fn miraculous_paint_chooses_a_special_condition_on_heads() {
    // Grafaiai MEG 92: 90, then on heads the owner chooses one of the five conditions.
    let s = duel(print("MEG", "92"), &[Darkness, Water]);
    let heads_seed = coin_seed(&s, &Action::Attack(0), true);
    let mut game = run(&s, 0, heads_seed).0;
    assert_eq!(
        game.legal_actions(),
        (0..5).map(Action::ChooseNumber).collect::<Vec<_>>()
    );
    game.step(&Action::ChooseNumber(4)).unwrap();
    let theirs = game.state.players[1].active.as_ref().unwrap();
    assert!(matches!(theirs.rotation, Some(Rotation::Paralyzed { .. })));
    assert!(!theirs.poisoned && !theirs.burned);
    assert_eq!(logged(&game, EventKind::Condition).len(), 1);
    assert_eq!(damage_to_kangaskhan(&game), Some(90));
    // Tails: the damage only, no choice and no condition.
    let tails_seed = coin_seed(&s, &Action::Attack(0), false);
    let game = run(&s, 0, tails_seed).0;
    assert!(logged(&game, EventKind::Condition).is_empty());
    assert_eq!(game.state.turn, 4);
}

/// Answers every open effect decision with its first option.
fn finish(game: &mut Game) {
    while !game.state.effects.is_empty() {
        let action = game.legal_actions()[0].clone();
        game.step(&action).unwrap();
    }
}

/// `n` Water Energy cards.
fn waters(n: usize) -> Vec<CardId> {
    vec![water(); n]
}

#[test]
fn hyper_whirlpool_discards_an_energy_per_heads() {
    // Lugia ex PRE 82: 140 once (not per heads), then an Energy of their Active per heads.
    let lugia = print("PRE", "82");
    let mut s = duel(lugia, &[Water; 3]);
    s.players[1].active.as_mut().unwrap().energy = waters(4);
    let mut seen = [false; 3];
    for seed in 0..64 {
        let (mut game, flips) = run(&s, 0, seed);
        let h = heads(&flips) as usize;
        assert_eq!(flips.len(), h + 1);
        finish(&mut game);
        assert_eq!(damage_to_kangaskhan(&game), Some(140));
        let left = game.state.players[1].active.as_ref().unwrap().energy.len();
        assert_eq!(left, 4 - h.min(4));
        assert_eq!(game.state.players[1].discard.len(), h.min(4));
        seen[h.min(2)] = true;
    }
    assert_eq!(seen, [true; 3], "no heads, one head and more were played");

    // The decision asks for one Energy of their Active, once per heads.
    let seed = (0..64)
        .find(|&sd| heads(&run(&s, 0, sd).1) == 2)
        .expect("a seed with two heads");
    let mut game = Game::from_state(s.clone(), seed);
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(game.legal_actions(), vec![Action::ChooseCard(water())]);
    game.step(&Action::ChooseCard(water())).unwrap();
    assert_eq!(game.legal_actions(), vec![Action::ChooseCard(water())]);
    game.step(&Action::ChooseCard(water())).unwrap();
    assert!(game.state.effects.is_empty());
    assert_eq!(
        game.state.players[1].active.as_ref().unwrap().energy.len(),
        2
    );

    // Nothing to discard: the damage only, no decision, however many heads.
    let mut bare = duel(lugia, &[Water; 3]);
    bare.players[1].active.as_mut().unwrap().energy.clear();
    let (game, _) = run(&bare, 0, seed);
    assert!(game.state.effects.is_empty());
    assert_eq!(damage_to_kangaskhan(&game), Some(140));
    assert!(game.state.players[1].discard.is_empty());
}

#[test]
fn hyper_whirlpool_counts_team_rockets_energy_as_two() {
    // Two heads: "discard an Energy" twice is paid like a Retreat Cost. Team Rocket's Energy
    // provides 2, so it covers both heads and the Darkness Energy stays.
    let rocket = print("DRI", "182");
    let dark = energy(Darkness);
    let mut s = duel(print("PRE", "82"), &[Water; 3]);
    let mewtwo = print("DRI", "81");
    s.players[1].active = Some(with_energy(mewtwo, &[]));
    s.players[1].active.as_mut().unwrap().energy = vec![rocket, dark];
    let seed = (0..64)
        .find(|&sd| heads(&run(&s, 0, sd).1) == 2)
        .expect("a seed with two heads");
    let mut game = Game::from_state(s.clone(), seed);
    game.step(&Action::Attack(0)).unwrap();
    game.step(&Action::ChooseCard(rocket)).unwrap();
    assert!(game.state.effects.is_empty());
    assert_eq!(
        game.state.players[1].active.as_ref().unwrap().energy,
        vec![dark]
    );
    assert_eq!(game.state.players[1].discard, vec![rocket]);

    // A one-unit card first: the second heads still asks for a card.
    let mut game = Game::from_state(s, seed);
    game.step(&Action::Attack(0)).unwrap();
    game.step(&Action::ChooseCard(dark)).unwrap();
    assert_eq!(game.legal_actions(), vec![Action::ChooseCard(rocket)]);
}

#[test]
fn hyper_whirlpool_discards_nothing_from_a_shielded_defender() {
    // The Energy discard is an effect of the attack: a PreventEffects marker stops it (and the
    // decision is never asked), the 140 damage still lands.
    let mut s = duel(print("PRE", "82"), &[Water; 3]);
    let turn = s.turn;
    let defender = s.players[1].active.as_mut().unwrap();
    defender.energy = waters(4);
    defender.markers.push(Marker {
        kind: MarkerKind::PreventEffects,
        turn,
    });
    for seed in 0..16 {
        let (game, _) = run(&s, 0, seed);
        assert!(game.state.effects.is_empty());
        assert_eq!(damage_to_kangaskhan(&game), Some(140));
        assert_eq!(
            game.state.players[1].active.as_ref().unwrap().energy.len(),
            4
        );
    }
}

#[test]
fn relentless_burrowing_mills_a_card_per_heads() {
    // Team Rocket's Diglett ASC 100 (no damage) and Tyrantrum POR 45 (160, not per heads): the
    // top card of their deck per heads.
    // Fighting hits Kangaskhan's Weakness, so the defender is Dragapult ex.
    let vs_dragapult =
        |c, types: &[EnergyType]| setup(with_energy(c, types), with_energy(dragapult(), &[]));
    let diglett = vs_dragapult(print("ASC", "100"), &[Fighting]);
    let tyrantrum = vs_dragapult(print("POR", "45"), &[Fighting, Water]);
    for (s, damage) in [(&diglett, None), (&tyrantrum, Some(160))] {
        let mut most = 0;
        for seed in 0..32 {
            let (game, flips) = run(s, 0, seed);
            let h = heads(&flips) as usize;
            assert_eq!(flips.len(), h + 1);
            assert_eq!(damage_to_kangaskhan(&game), damage);
            // The milled cards are in the discard pile; they drew 1 for their turn.
            assert_eq!(game.state.players[1].discard.len(), h);
            assert_eq!(game.state.players[1].deck.len(), 9 - h);
            assert_eq!(game.state.players[1].hand.len(), 1);
            // Their own deck and discard pile are untouched.
            assert_eq!(game.state.players[0].deck.len(), 10);
            assert!(game.state.players[0].discard.is_empty());
            most = most.max(h);
        }
        assert!(most > 1, "some seed flips several heads");
    }

    // A deck with fewer cards than heads is milled out (no crash); they then can't draw.
    let mut short = tyrantrum.clone();
    short.players[1].deck = waters(1);
    let seed = (0..64)
        .find(|&sd| heads(&run(&short, 0, sd).1) >= 2)
        .expect("a seed with two heads");
    let (game, _) = run(&short, 0, seed);
    assert!(game.state.players[1].deck.is_empty());
    assert_eq!(game.state.players[1].discard.len(), 1);
    assert_eq!(game.state.result, Some(GameResult::Win(0)));
}

#[test]
fn all_you_can_grab_searches_a_card_per_heads() {
    // Gholdengo MEG 99: flip until tails, then search up to that many cards into the hand; the
    // deck is shuffled even with no heads.
    let gholdengo = duel(print("MEG", "99"), &[Water]);
    let deck = vec![water(), charmander(), froakie(), dragapult(), kangaskhan()];
    let mut s = gholdengo.clone();
    s.players[0].deck = deck.clone();

    let none = (0..64)
        .find(|&sd| heads(&run(&s, 0, sd).1) == 0)
        .expect("a seed with tails first");
    let (game, _) = run(&s, 0, none);
    assert!(game.state.effects.is_empty() && game.state.players[0].hand.is_empty());
    assert_eq!(logged(&game, EventKind::Shuffle), vec![(0, None, 0)]);

    let two = (0..64)
        .find(|&sd| heads(&run(&s, 0, sd).1) == 2)
        .expect("a seed with two heads");
    let mut game = Game::from_state(s.clone(), two);
    game.step(&Action::Attack(0)).unwrap();
    // Every distinct card of the deck; "up to" for any card: at least one, so no `Done` yet.
    let (cards, done) = options(&game);
    assert_eq!(cards, sorted(deck.clone()));
    assert!(!done);
    game.step(&Action::ChooseCard(dragapult())).unwrap();
    game.step(&Action::ChooseCard(froakie())).unwrap();
    // Two heads, two cards: the search is over.
    assert!(game.state.effects.is_empty());
    assert_eq!(
        sorted(game.state.players[0].hand.clone()),
        sorted(vec![dragapult(), froakie()])
    );
    assert_eq!(game.state.players[0].deck.len(), 3);
    assert_eq!(logged(&game, EventKind::Shuffle), vec![(0, None, 0)]);

    // "Up to": the player may stop after the first.
    let mut game = Game::from_state(s, two);
    game.step(&Action::Attack(0)).unwrap();
    game.step(&Action::ChooseCard(froakie())).unwrap();
    game.step(&Action::Done).unwrap();
    assert_eq!(game.state.players[0].hand, vec![froakie()]);
    assert_eq!(game.state.players[0].deck.len(), 4);
    assert_eq!(logged(&game, EventKind::Shuffle), vec![(0, None, 0)]);
}

#[test]
fn magical_leaf_heals_thirty_on_heads() {
    // Floragato JTG 17: 30; on heads 30 more and 30 damage healed from itself.
    let mut hurt = with_energy(print("JTG", "17"), &[Water, Water]);
    hurt.damage = 50;
    let s = setup(hurt.clone(), with_energy(kangaskhan(), &[]));
    let heads_seed = coin_seed(&s, &Action::Attack(0), true);
    let (game, _) = run(&s, 0, heads_seed);
    assert_eq!(damage_to_kangaskhan(&game), Some(60));
    assert_eq!(game.state.players[0].active.as_ref().unwrap().damage, 20);
    assert_eq!(logged(&game, EventKind::Heal).len(), 1);
    // Tails: 30, no healing.
    let tails_seed = coin_seed(&s, &Action::Attack(0), false);
    let (game, _) = run(&s, 0, tails_seed);
    assert_eq!(damage_to_kangaskhan(&game), Some(30));
    assert_eq!(game.state.players[0].active.as_ref().unwrap().damage, 50);
    assert!(logged(&game, EventKind::Heal).is_empty());
    // Heads without damage to heal: the bonus only.
    hurt.damage = 0;
    let s = setup(hurt, with_energy(kangaskhan(), &[]));
    let (game, _) = run(&s, 0, heads_seed);
    assert_eq!(damage_to_kangaskhan(&game), Some(60));
    assert!(logged(&game, EventKind::Heal).is_empty());
}

#[test]
fn bench_manipulation_does_eighty_for_each_tails_of_their_bench_coins() {
    // Team Rocket's Hypno DRI 80: THEY flip a coin per Benched Pokémon of theirs; 80 for each
    // tails, ignoring Weakness (Mega Lucario ex MEG 77 is weak to Psychic).
    let lucario = print("MEG", "77");
    let make = |bench: usize| {
        let mut s = setup(
            with_energy(print("DRI", "80"), &[Psychic, Psychic, Psychic]),
            InPlay::new(lucario, 0),
        );
        s.players[1].bench = vec![InPlay::new(froakie(), 0); bench];
        s
    };
    let (mut saw_tails, mut saw_heads) = (false, false);
    for seed in 0..16 {
        let (game, flips) = run(&make(3), 1, seed);
        assert_eq!(flips.len(), 3);
        // The opponent is the one who flips.
        assert!(logged(&game, EventKind::CoinFlip).iter().all(|f| f.0 == 1));
        let tails = 3 - heads(&flips);
        saw_tails |= tails > 0;
        saw_heads |= tails < 3;
        let want = if tails > 0 {
            vec![(Some(lucario), 80 * tails)]
        } else {
            vec![]
        };
        assert_eq!(hits(&game, 1), want);
    }
    assert!(saw_tails && saw_heads);
    // One Benched Pokémon: one coin.
    let (game, flips) = run(&make(1), 1, 0);
    assert_eq!(flips.len(), 1);
    assert_eq!(hits(&game, 1).len(), (heads(&flips) == 0) as usize);
    // No Bench: no coin, no damage.
    let (game, flips) = run(&make(0), 1, 0);
    assert!(flips.is_empty());
    assert!(hits(&game, 1).is_empty());
}

/// The first seed below 64 whose coins for attack `attack` of `s` are all heads (`want`) or not.
fn seed_with(s: &State, attack: u8, all_heads: bool) -> u64 {
    (0..64)
        .find(|&seed| {
            let flips = run(s, attack, seed).1;
            (flips.iter().all(|&f| f == 1)) == all_heads
        })
        .expect("a seed below 64 has this result")
}

#[test]
fn bellyful_of_milk_heals_all_damage_from_one_pokemon_on_two_heads() {
    // Miltank MEG 106 Bellyful of Milk (index 0): 2 coins, both heads: heal all from 1 of mine.
    let mut s = duel(print("MEG", "106"), &[Water, Water]);
    s.players[0].active.as_mut().unwrap().damage = 50;
    let mut bench = InPlay::new(charmander(), 0);
    bench.damage = 30;
    s.players[0].bench = vec![bench, InPlay::new(froakie(), 0)];
    let (game, flips) = run(&s, 0, seed_with(&s, 0, true));
    assert_eq!(flips, vec![1, 1]);
    // Only damaged Pokémon can be chosen.
    let mut want = vec![mine(Slot::Active), mine(Slot::Bench(0))];
    want.sort_by_key(|a| format!("{a:?}"));
    let mut got = game.legal_actions();
    got.sort_by_key(|a| format!("{a:?}"));
    assert_eq!(got, want);
    let mut game = game;
    game.step(&mine(Slot::Bench(0))).unwrap();
    assert_eq!(damage_on(&game, 0, Slot::Bench(0)), 0);
    assert_eq!(damage_on(&game, 0, Slot::Active), 50);
    assert_eq!(game.state.turn, 4);

    // Not both heads: nothing is healed and nothing is asked.
    let (game, flips) = run(&s, 0, seed_with(&s, 0, false));
    assert!(!flips.iter().all(|&f| f == 1));
    assert_eq!(damage_on(&game, 0, Slot::Active), 50);
    assert_eq!(damage_on(&game, 0, Slot::Bench(0)), 30);
    assert_eq!(game.state.turn, 4);

    // Both heads but no damage anywhere: nothing to choose.
    let mut clean = s.clone();
    clean.players[0].active.as_mut().unwrap().damage = 0;
    clean.players[0].bench[0].damage = 0;
    let (game, flips) = run(&clean, 0, seed_with(&clean, 0, true));
    assert_eq!(flips, vec![1, 1]);
    assert_eq!(game.state.turn, 4);
}

#[test]
fn challenging_delivery_puts_a_pokemon_on_the_bench_on_two_heads() {
    // Bombirdier PBL 71 Challenging Delivery (index 0): both heads, any Pokémon from the deck
    // onto the Bench, then shuffle.
    let stage1 = print("PFL", "12");
    let mut s = duel(print("PBL", "71"), &[Water, Water]);
    s.players[0].deck = vec![water(), stage1, froakie(), water()];
    let (game, flips) = run(&s, 0, seed_with(&s, 0, true));
    assert_eq!(flips, vec![1, 1]);
    // A Stage 1 is allowed too (the text says "a Pokémon"), energy is not.
    // A deck search may always come up empty: `Done` is offered.
    let mut want: Vec<Action> = sorted(vec![stage1, froakie()])
        .into_iter()
        .map(Action::ChooseCard)
        .collect();
    want.push(Action::Done);
    assert_eq!(game.legal_actions(), want);
    let mut game = game;
    game.step(&Action::ChooseCard(stage1)).unwrap();
    assert_eq!(game.state.players[0].bench.len(), 1);
    assert_eq!(game.state.players[0].bench[0].top_card(), stage1);
    assert_eq!(game.state.players[0].deck.len(), 3);
    assert_eq!(logged(&game, EventKind::Shuffle).len(), 1);
    assert_eq!(game.state.turn, 4);

    // Not both heads: the deck stays as it was, no shuffle.
    let (game, _) = run(&s, 0, seed_with(&s, 0, false));
    assert!(game.state.players[0].bench.is_empty());
    assert_eq!(game.state.players[0].deck, s.players[0].deck);
    assert!(logged(&game, EventKind::Shuffle).is_empty());
    assert_eq!(game.state.turn, 4);

    // A full Bench: nothing to choose.
    let mut full = s.clone();
    full.players[0].bench = vec![InPlay::new(charmander(), 0); 5];
    let (game, flips) = run(&full, 0, seed_with(&full, 0, true));
    assert_eq!(flips, vec![1, 1]);
    assert_eq!(game.state.players[0].bench.len(), 5);
    assert_eq!(game.state.turn, 4);
}

/// The first seed below 512 whose `attack` of `s` flips exactly `n` heads.
fn seed_with_heads(s: &State, attack: u8, n: i16) -> u64 {
    (0..512)
        .find(|&seed| heads(&run(s, attack, seed).1) == n)
        .expect("a seed below 512 has this many heads")
}

#[test]
fn flip_two_coins_both_heads_adds_damage() {
    // Bewear MEG 112 Hyper Lariat (index 1, 100 + 100) and Zarude DLR 71 Deadly Whip (index 1,
    // 50 + 150): both coins must be heads.
    let bewear = duel(print("MEG", "112"), &[Water; 3]);
    let zarude = duel(print("DLR", "71"), &[Darkness, Water]);
    for (s, base, more) in [(&bewear, 100, 100), (&zarude, 50, 150)] {
        for h in 0..=2 {
            let (game, flips) = run(s, 1, seed_with_heads(s, 1, h));
            assert_eq!(flips.len(), 2, "both coins are flipped");
            let want = if h == 2 { base + more } else { base };
            assert_eq!(damage_to_kangaskhan(&game), Some(want), "{h} heads");
        }
    }
    // Not enough Energy: the attack is not offered.
    let weak = duel(print("MEG", "112"), &[Water; 2]);
    assert!(
        !Game::from_state(weak, 1)
            .legal_actions()
            .contains(&Action::Attack(1))
    );
}

#[test]
fn fury_cutter_adds_damage_by_the_number_of_heads() {
    // Zangoose SSP 149 Fury Cutter (10 +): 1 heads 20 more, 2 heads 50 more, 3 heads 80 more.
    let s = duel(print("SSP", "149"), &[Water]);
    for (h, want) in [(0, 10), (1, 30), (2, 60), (3, 90)] {
        let (game, flips) = run(&s, 0, seed_with_heads(&s, 0, h));
        assert_eq!(flips.len(), 3, "all coins are flipped");
        assert_eq!(damage_to_kangaskhan(&game), Some(want), "{h} heads");
    }
}

#[test]
fn flip_coins_then_a_condition_on_the_heads() {
    let theirs = |game: &Game| game.state.players[1].active.as_ref().unwrap().rotation;
    let paralyzed = |r: Option<Rotation>| matches!(r, Some(Rotation::Paralyzed { .. }));
    // Slurpuff TWM 90 Slurp Slurp (90 x heads, 2 coins): both tails, their Active is Confused.
    let slurpuff = duel(print("TWM", "90"), &[Psychic, Water]);
    for h in 0..=2 {
        let (game, _) = run(&slurpuff, 0, seed_with_heads(&slurpuff, 0, h));
        assert_eq!(damage_to_kangaskhan(&game), (h > 0).then_some(90 * h));
        assert_eq!(theirs(&game), (h == 0).then_some(Rotation::Confused), "{h}");
    }
    // Vanilluxe WHT 29 Double Freeze (90 x heads, 2 coins): either heads, Paralyzed.
    let vanilluxe = duel(print("WHT", "29"), &[Water, Water, Water]);
    for h in 0..=2 {
        let (game, _) = run(&vanilluxe, 1, seed_with_heads(&vanilluxe, 1, h));
        assert_eq!(damage_to_kangaskhan(&game), (h > 0).then_some(90 * h));
        assert_eq!(paralyzed(theirs(&game)), h >= 1, "{h}");
    }
    // Butterfree JTG 3 Scale Hurricane (60 x heads, 4 coins): at least 2 heads, Paralyzed.
    let butterfree = duel(print("JTG", "3"), &[Grass]);
    for h in 0..=4 {
        let (game, flips) = run(&butterfree, 0, seed_with_heads(&butterfree, 0, h));
        assert_eq!(flips.len(), 4);
        assert_eq!(damage_to_kangaskhan(&game), (h > 0).then_some(60 * h));
        assert_eq!(paralyzed(theirs(&game)), h >= 2, "{h}");
    }
}

#[test]
fn reckless_abandon_hurts_itself_on_two_tails() {
    // Team Rocket's Raticate DRI 148 Reckless Abandon (90): both tails, 90 damage to itself.
    let raticate = print("DRI", "148");
    let mut s = duel(raticate, &[Water]);
    s.players[0].active.as_mut().unwrap().damage = 0;
    for h in 0..=2 {
        let (game, flips) = run(&s, 0, seed_with_heads(&s, 0, h));
        assert_eq!(flips.len(), 2);
        assert_eq!(damage_to_kangaskhan(&game), Some(90));
        let own = logged(&game, EventKind::Damage)
            .into_iter()
            .find(|d| d.0 == 0)
            .map(|d| d.2);
        assert_eq!(own, (h == 0).then_some(90), "{h} heads");
        // 90 HP: it is Knocked Out by its own damage only on two tails.
        let kos = logged(&game, EventKind::KnockOut).len();
        assert_eq!(kos, (h == 0) as usize, "{h} heads");
    }
}

/// `n` coins, the first `heads` of them heads.
fn heads_first(n: usize, heads: usize) -> Vec<bool> {
    (0..n).map(|i| i < heads).collect()
}

/// The cards of the `kind` events of `player`, oldest first.
fn cards_logged(game: &Game, kind: EventKind, player: u8) -> Vec<CardId> {
    let all = logged(game, kind).into_iter().filter(|e| e.0 == player);
    all.filter_map(|e| e.1).collect()
}

/// The Energy cards attached to `player`'s Active Pokémon.
fn active_energy(game: &Game, player: usize) -> Vec<CardId> {
    game.state.players[player]
        .active
        .as_ref()
        .unwrap()
        .energy
        .clone()
}

/// The distinct cards of `cards`, sorted (how `options` lists them).
fn distinct_sorted(cards: Vec<CardId>) -> Vec<CardId> {
    let mut cards = sorted(cards);
    cards.dedup();
    cards
}

#[test]
fn flip_coins_discards_their_energy_per_heads() {
    // One template, two numbers: Klawf JTG 90 Snipping Pincers and Centiskorch MEG 30 Coiling Crush
    // (2 coins), Hydreigon 30C 99 Three-Headed Bite (3 coins). After the damage, per heads I choose
    // an Energy of their Active (a card is a must), and it is discarded (a public Discard).
    let types = [Water, Fire, Grass, Fighting];
    let attackers = [
        (print("JTG", "90"), vec![Water, Water], 2),
        (print("MEG", "30"), vec![Water, Water], 2),
        (print("30C", "99"), vec![Darkness], 3),
    ];
    for (card, cost, coins) in attackers {
        let mut s = duel(card, &cost);
        s.players[1].active = Some(with_energy(kangaskhan(), &types));
        for h in 0..=coins {
            let mut game = forced(&s, 0, &heads_first(coins, h));
            let mut chosen = Vec::new();
            for _ in 0..h {
                assert_eq!(game.decision_player(), 0);
                let left = sorted(active_energy(&game, 1));
                assert_eq!(options(&game), (left.clone(), false), "{h} heads");
                game.step(&Action::ChooseCard(left[0])).unwrap();
                chosen.push(left[0]);
            }
            assert_eq!(game.state.turn, 4, "{h} heads: nothing more is asked");
            assert_eq!(active_energy(&game, 1).len(), 4 - h);
            assert_eq!(game.state.players[1].discard, chosen);
            assert_eq!(cards_logged(&game, EventKind::Discard, 1), chosen);
        }
    }
    // Fewer Energy than heads: the one Energy goes, nothing more is asked.
    let mut few = duel(print("30C", "99"), &[Darkness]);
    few.players[1].active = Some(with_energy(kangaskhan(), &[Water]));
    let mut game = forced(&few, 0, &[true; 3]);
    assert_eq!(options(&game), (vec![water()], false));
    game.step(&Action::ChooseCard(water())).unwrap();
    assert_eq!(game.state.turn, 4);
    // No Energy: no question, nothing is discarded.
    few.players[1].active = Some(with_energy(kangaskhan(), &[]));
    let game = forced(&few, 0, &[true; 3]);
    assert_eq!(game.state.turn, 4);
    assert!(logged(&game, EventKind::Discard).is_empty());
}

#[test]
fn flip_two_coins_mills_a_card_per_heads() {
    // Crawdaunt TWM 48 Snip Snip (40): the top card of their deck is discarded per heads.
    let (fire, grass, lightning) = (energy(Fire), energy(Grass), energy(Lightning));
    let mut s = duel(print("TWM", "48"), &[Water, Water]);
    s.players[1].deck = vec![grass, fire, lightning];
    for h in 0..=2 {
        let game = forced(&s, 0, &heads_first(2, h));
        assert_eq!(flips(&game).len(), 2);
        assert_eq!(damage_to_kangaskhan(&game), Some(40));
        let milled = [lightning, fire][..h].to_vec();
        assert_eq!(game.state.players[1].discard, milled, "{h} heads");
        assert_eq!(cards_logged(&game, EventKind::Discard, 1), milled);
    }
    // An empty deck: nothing to discard, no error.
    let mut empty = s.clone();
    empty.players[1].deck.clear();
    let game = forced(&empty, 0, &[true, true]);
    assert!(game.state.players[1].discard.is_empty());
    assert!(logged(&game, EventKind::Discard).is_empty());
}

#[test]
fn flip_three_coins_discards_own_energy_per_tails() {
    // Heatmor TEF 31 Licking Flames (index 1, 130): per tails I choose an Energy of this Pokémon.
    let s = duel(print("TEF", "31"), &[Fire, Fire, Water, Grass]);
    for h in 0..=3 {
        let mut game = forced(&s, 1, &heads_first(3, h));
        assert_eq!(damage_to_kangaskhan(&game), Some(130));
        let tails = 3 - h;
        let mut chosen = Vec::new();
        for _ in 0..tails {
            assert_eq!(game.decision_player(), 0);
            let left = distinct_sorted(active_energy(&game, 0));
            assert_eq!(options(&game), (left.clone(), false), "{h} heads");
            game.step(&Action::ChooseCard(left[0])).unwrap();
            chosen.push(left[0]);
        }
        assert_eq!(game.state.turn, 4, "{h} heads: nothing more is asked");
        assert_eq!(active_energy(&game, 0).len(), 4 - tails);
        assert_eq!(game.state.players[0].discard, chosen);
        assert_eq!(cards_logged(&game, EventKind::Discard, 0), chosen);
    }
    // Only 3 Energy and 3 tails: all are discarded, nothing more is asked.
    let three = duel(print("TEF", "31"), &[Fire, Fire, Fire]);
    let mut game = forced(&three, 1, &[false; 3]);
    for _ in 0..3 {
        assert_eq!(options(&game), (vec![energy(Fire)], false));
        game.step(&Action::ChooseCard(energy(Fire))).unwrap();
    }
    assert!(active_energy(&game, 0).is_empty());
    assert_eq!(game.state.turn, 4);
    // Three heads: nothing is discarded.
    let game = forced(&three, 1, &[true; 3]);
    assert!(game.state.players[0].discard.is_empty());
    assert_eq!(game.state.turn, 4);
}

#[test]
fn flip_three_coins_returns_discarded_cards_per_heads() {
    // Stoutland WHT 76 Odor Sleuth (index 0): one search of my discard pile for up to the heads of
    // cards into my hand; the pile is public, so the first card is a must, then `Done` may end it.
    let s = duel(print("WHT", "76"), &[Water, Water]);
    let mut with_pile = s.clone();
    with_pile.players[0].discard = vec![
        energy(Water),
        energy(Fire),
        energy(Grass),
        energy(Lightning),
    ];
    let hand = with_pile.players[0].hand.len();
    for h in 0..=3 {
        let mut game = forced(&with_pile, 0, &heads_first(3, h));
        let mut taken = Vec::new();
        for i in 0..h {
            assert_eq!(game.decision_player(), 0);
            let pile = sorted(game.state.players[0].discard.clone());
            assert_eq!(options(&game), (pile.clone(), i > 0), "{h} heads");
            game.step(&Action::ChooseCard(pile[0])).unwrap();
            taken.push(pile[0]);
        }
        assert_eq!(game.state.turn, 4, "{h} heads: nothing more is asked");
        assert_eq!(game.state.players[0].hand.len(), hand + h);
        assert_eq!(game.state.players[0].discard.len(), 4 - h);
        assert_eq!(cards_logged(&game, EventKind::ToHand, 0), taken);
    }
    // `Done` after the first card ends it: nothing more is asked.
    let mut game = forced(&with_pile, 0, &[true; 3]);
    game.step(&Action::ChooseCard(energy(Fire))).unwrap();
    game.step(&Action::Done).unwrap();
    assert_eq!(game.state.turn, 4);
    assert_eq!(game.state.players[0].hand.len(), hand + 1);
    assert_eq!(game.state.players[0].discard.len(), 3);
    // An empty discard pile: nothing is asked.
    let game = forced(&s, 0, &[true; 3]);
    assert_eq!(game.state.turn, 4);
    assert!(game.state.players[0].discard.is_empty());
}

#[test]
fn flip_a_coin_per_maushold_mills_two_cards_per_heads() {
    // Maushold 30C 125 Gnaw Together (index 0): one coin per Maushold I have in play, the top 2
    // cards of their deck per heads.
    let maushold = print("30C", "125");
    let alone = duel(maushold, &[Water]);
    let mut crowd = alone.clone();
    for _ in 0..2 {
        crowd.players[0].bench.push(InPlay::new(maushold, 0));
    }
    for (s, coins) in [(&alone, 1), (&crowd, 3)] {
        for h in 0..=coins {
            let game = forced(s, 0, &heads_first(coins, h));
            assert_eq!(flips(&game).len(), coins);
            assert_eq!(game.state.players[1].discard.len(), 2 * h, "{h}");
            assert_eq!(cards_logged(&game, EventKind::Discard, 1).len(), 2 * h);
        }
    }
    // My other Pokémon and THEIR Mausholds are not counted: one coin.
    let mut others = alone.clone();
    others.players[0].bench.push(InPlay::new(froakie(), 0));
    others.players[1].bench = vec![InPlay::new(maushold, 0), InPlay::new(maushold, 0)];
    assert_eq!(flips(&forced(&others, 0, &[false])).len(), 1);
    // A short deck: 3 heads mill the 3 cards left (no error); they then can't draw.
    let mut short = crowd.clone();
    short.players[1].deck = waters(3);
    let game = forced(&short, 0, &[true; 3]);
    assert!(game.state.players[1].deck.is_empty());
    assert_eq!(game.state.players[1].discard.len(), 3);
    assert_eq!(game.state.result, Some(GameResult::Win(0)));
}
