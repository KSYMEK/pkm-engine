//! Evolution: one path for the Evolve action, Rare Candy and evolving from the deck, and the
//! Abilities that trigger when a Pokémon is played from the hand to evolve.

use crate::common::*;
use pkm_engine::actions::{Action, Side};
use pkm_engine::cards::EnergyType::{Darkness, Fighting, Lightning, Metal, Psychic, Water};
use pkm_engine::cards::{CardId, EnergyType};
use pkm_engine::effects::{MarkerKind, PromptKind};
use pkm_engine::game::Game;
use pkm_engine::observe::effect_prompt;
use pkm_engine::state::{EventKind, InPlay, Marker, Rotation, Slot, State};
use pkm_engine::testing::{coin_seed, energy, in_main, logged, options, print};

fn abra() -> CardId {
    print("MEG", "54")
}
fn kadabra() -> CardId {
    print("MEG", "55")
}
fn alakazam() -> CardId {
    print("MEG", "56")
}
/// Koffing JTG 91 (Basic, 60 HP).
fn koffing() -> CardId {
    print("JTG", "91")
}
/// Weezing JTG 92: Pervasive Gas (index 0, [D], 30) and Crazy Blast (index 1, [D, C], 50; +120
/// if this Pokémon used Pervasive Gas during my last turn).
fn weezing() -> CardId {
    print("JTG", "92")
}
fn rare_candy() -> CardId {
    print("SVI", "191")
}
fn pyroduct() -> CardId {
    print("DLR", "94")
}
fn dwebble() -> CardId {
    print("DRI", "11")
}
fn crustle() -> CardId {
    print("DRI", "12")
}
fn duosion() -> CardId {
    print("BLK", "38")
}
fn reuniclus() -> CardId {
    print("BLK", "39")
}
fn vivillon() -> CardId {
    print("SSP", "7")
}
fn dunsparce() -> CardId {
    print("JTG", "120")
}
fn dudunsparce() -> CardId {
    print("TEF", "129")
}

/// Turn 3, player 0 to act. My Active is `mine`, put into play on turn 1; theirs is a
/// Charmander. Both decks hold 10 Water, both have 6 Prize cards.
fn board(mine: CardId) -> State {
    let mut s = setup(InPlay::new(mine, 1), InPlay::new(charmander(), 0));
    s.players[0].active.as_mut().unwrap().cards = stack(mine);
    s
}

/// The evolution stack `top` sits on in these tests (a Basic is a stack of itself).
fn stack(top: CardId) -> Vec<CardId> {
    if top == kadabra() {
        vec![abra(), kadabra()]
    } else {
        vec![top]
    }
}

fn evolve(card: CardId, target: Slot) -> Action {
    Action::Evolve { card, target }
}

fn can_play(game: &Game, c: CardId) -> bool {
    game.legal_actions().contains(&Action::PlayTrainer(c))
}

fn top(game: &Game, player: usize, slot: Slot) -> CardId {
    game.state.players[player].slot(slot).unwrap().top_card()
}

#[test]
fn psychic_draw_offers_when_evolving_from_hand() {
    let mut s = board(abra());
    s.players[0].hand = vec![kadabra()];
    let mut game = Game::from_state(s, 1);
    game.step(&evolve(kadabra(), Slot::Active)).unwrap();
    assert_eq!(game.legal_actions(), vec![Action::Yes, Action::Done]);
    game.step(&Action::Yes).unwrap();
    assert!(in_main(&game));
    assert_eq!(logged(&game, EventKind::Draw), vec![(0, None, 2)]);
    assert_eq!(
        logged(&game, EventKind::Ability),
        vec![(0, Some(kadabra()), 0)]
    );
    assert_eq!(game.state.players[0].hand.len(), 2);

    // Alakazam on a Kadabra draws 3; Done draws nothing.
    let mut s = board(kadabra());
    s.players[0].hand = vec![alakazam()];
    let mut game = Game::from_state(s.clone(), 1);
    game.step(&evolve(alakazam(), Slot::Active)).unwrap();
    game.step(&Action::Yes).unwrap();
    assert_eq!(logged(&game, EventKind::Draw), vec![(0, None, 3)]);
    let mut game = Game::from_state(s.clone(), 1);
    game.step(&evolve(alakazam(), Slot::Active)).unwrap();
    game.step(&Action::Done).unwrap();
    assert!(in_main(&game));
    assert!(logged(&game, EventKind::Draw).is_empty());
    assert!(logged(&game, EventKind::Ability).is_empty());
    assert_eq!(top(&game, 0, Slot::Active), alakazam());

    // Legendary Pyroduct: Stage 1 and Stage 2 Pokémon have no Abilities, so nothing is offered.
    s.stadium = Some((pyroduct(), 1));
    let mut game = Game::from_state(s, 1);
    game.step(&evolve(alakazam(), Slot::Active)).unwrap();
    assert!(in_main(&game));
    assert_eq!(top(&game, 0, Slot::Active), alakazam());
}

#[test]
fn rare_candy_skips_the_stage_1() {
    let mut s = board(abra());
    s.players[0].hand = vec![rare_candy(), alakazam()];
    let mut game = Game::from_state(s.clone(), 1);
    game.step(&Action::PlayTrainer(rare_candy())).unwrap();
    assert_eq!(game.legal_actions(), vec![Action::ChooseCard(alakazam())]);
    let prompt = effect_prompt(&game.state).unwrap();
    assert_eq!(
        (prompt.kind, prompt.count, prompt.max),
        (PromptKind::AttachFromHand, 0, 2)
    );
    game.step(&Action::ChooseCard(alakazam())).unwrap();
    assert_eq!(game.legal_actions(), vec![mine(Slot::Active)]);
    game.step(&mine(Slot::Active)).unwrap();
    let active = game.state.players[0].active.as_ref().unwrap();
    assert_eq!(active.cards, vec![abra(), alakazam()]);
    assert_eq!(active.turn_played, 3);
    assert_eq!(
        logged(&game, EventKind::Evolve),
        vec![(0, Some(alakazam()), 0)]
    );
    assert_eq!(game.state.players[0].discard, vec![rare_candy()]);
    // The Stage 2 was played from the hand: Psychic Draw is offered.
    assert_eq!(game.legal_actions(), vec![Action::Yes, Action::Done]);
    game.step(&Action::Yes).unwrap();
    assert!(in_main(&game));
    assert_eq!(logged(&game, EventKind::Draw), vec![(0, None, 3)]);

    // A Benched Basic is a target too; an evolved Pokémon is not.
    let mut bench = s.clone();
    bench.players[0].active = Some(InPlay::new(kadabra(), 1));
    bench.players[0].active.as_mut().unwrap().cards = stack(kadabra());
    bench.players[0].bench = vec![InPlay::new(abra(), 1)];
    let mut game = Game::from_state(bench.clone(), 1);
    game.step(&Action::PlayTrainer(rare_candy())).unwrap();
    game.step(&Action::ChooseCard(alakazam())).unwrap();
    assert_eq!(game.legal_actions(), vec![mine(Slot::Bench(0))]);
    bench.players[0].bench.clear();
    assert!(!can_play(&Game::from_state(bench, 1), rare_candy()));

    // Not on a Basic put into play this turn.
    let mut fresh = s.clone();
    fresh.players[0].active.as_mut().unwrap().turn_played = 3;
    assert!(!can_play(&Game::from_state(fresh, 1), rare_candy()));
    // Not during the player's first turn: turn 2 for the second player.
    let mut first = s.clone();
    first.turn = 2;
    first.first_player = 1;
    first.players[0].active.as_mut().unwrap().turn_played = 0;
    assert!(!can_play(&Game::from_state(first, 1), rare_candy()));
    // No Stage 2 that evolves from a Basic in play: a Stage 1, another line's Stage 2.
    for other in [kadabra(), dragapult()] {
        let mut none = s.clone();
        none.players[0].hand = vec![rare_candy(), other];
        assert!(!can_play(&Game::from_state(none, 1), rare_candy()));
    }
}

/// Player 0 attacks with `attacker` (Water attached); `deck` is player 0's deck.
fn attacking(attacker: CardId, bench: Vec<InPlay>, deck: Vec<CardId>) -> Game {
    let mut s = setup(
        with_energy(attacker, &[Water]),
        InPlay::new(charmander(), 0),
    );
    s.players[0].bench = bench;
    s.players[0].deck = deck;
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(0)).unwrap();
    game
}

#[test]
fn ascension_evolves_from_the_deck() {
    let mut game = attacking(dwebble(), vec![], vec![crustle(), water()]);
    assert_eq!(options(&game), (vec![crustle()], true));
    // Only the searcher sees the deck.
    assert!(game.observe(0).deck_cards.iter().any(|&t| t != 0));
    assert!(game.observe(1).deck_cards.iter().all(|&t| t == 0));
    game.step(&Action::ChooseCard(crustle())).unwrap();
    // The attack ended the turn: no Ability offer, the deck was shuffled once.
    assert!(in_main(&game));
    assert_eq!(game.state.current, 1);
    let active = game.state.players[0].active.as_ref().unwrap();
    assert_eq!(active.cards, vec![dwebble(), crustle()]);
    assert_eq!(
        logged(&game, EventKind::Evolve),
        vec![(0, Some(crustle()), 0)]
    );
    assert_eq!(logged(&game, EventKind::Shuffle), vec![(0, None, 0)]);
    assert_eq!(game.state.players[0].deck, vec![water()]);

    // Nothing evolves from it: the decision still opens, with only Done.
    let mut game = attacking(dwebble(), vec![], vec![water(), water()]);
    assert_eq!(game.legal_actions(), vec![Action::Done]);
    game.step(&Action::Done).unwrap();
    assert_eq!(game.state.current, 1);
    assert_eq!(logged(&game, EventKind::Shuffle), vec![(0, None, 0)]);
}

#[test]
fn cellular_evolution_picks_card_then_pokemon() {
    // The Abra was put into play this turn: an effect that evolves ignores that.
    let bench = vec![InPlay::new(abra(), 3)];
    let deck = vec![kadabra(), reuniclus(), water()];
    let mut game = attacking(duosion(), bench, deck);
    assert_eq!(options(&game), (sorted(vec![kadabra(), reuniclus()]), true));
    game.step(&Action::ChooseCard(kadabra())).unwrap();
    // The card waits in the effect (one zone) while its Pokémon is chosen.
    assert_eq!(game.state.players[0].deck.len(), 2);
    assert_eq!(game.legal_actions(), vec![mine(Slot::Bench(0))]);
    let prompt = effect_prompt(&game.state).unwrap();
    assert_eq!(
        (prompt.kind, prompt.count, prompt.max),
        (PromptKind::Search, 1, 2)
    );
    game.step(&mine(Slot::Bench(0))).unwrap();
    assert_eq!(game.state.current, 1);
    assert_eq!(
        game.state.players[0].bench[0].cards,
        vec![abra(), kadabra()]
    );
    assert!(logged(&game, EventKind::Ability).is_empty());

    // Reuniclus evolves from the attacker itself.
    let deck = vec![kadabra(), reuniclus(), water()];
    let mut game = attacking(duosion(), vec![InPlay::new(abra(), 0)], deck);
    game.step(&Action::ChooseCard(reuniclus())).unwrap();
    assert_eq!(game.legal_actions(), vec![mine(Slot::Active)]);
}

#[test]
fn evo_powder_evolves_each_benched_pokemon() {
    let bench = vec![InPlay::new(abra(), 0), InPlay::new(dunsparce(), 0)];
    let deck = vec![kadabra(), dudunsparce(), water()];
    let mut game = attacking(vivillon(), bench.clone(), deck.clone());
    // One search per Benched Pokémon, in Bench order.
    assert_eq!(options(&game), (vec![kadabra()], true));
    let prompt = effect_prompt(&game.state).unwrap();
    assert_eq!(
        (prompt.kind, prompt.count, prompt.max),
        (PromptKind::Search, 0, 2)
    );
    game.step(&Action::ChooseCard(kadabra())).unwrap();
    assert_eq!(options(&game), (vec![dudunsparce()], true));
    assert_eq!(effect_prompt(&game.state).unwrap().count, 1);
    game.step(&Action::ChooseCard(dudunsparce())).unwrap();
    assert_eq!(game.state.current, 1);
    let bench_tops: Vec<CardId> = game.state.players[0]
        .bench
        .iter()
        .map(|m| m.top_card())
        .collect();
    assert_eq!(bench_tops, vec![kadabra(), dudunsparce()]);
    assert_eq!(logged(&game, EventKind::Shuffle), vec![(0, None, 0)]);
    assert!(logged(&game, EventKind::Ability).is_empty());

    // Done skips a Pokémon; the next one is still asked.
    let mut game = attacking(vivillon(), bench, deck);
    game.step(&Action::Done).unwrap();
    assert_eq!(options(&game), (vec![dudunsparce()], true));
    game.step(&Action::ChooseCard(dudunsparce())).unwrap();
    assert_eq!(game.state.players[0].bench[0].cards, vec![abra()]);
    assert_eq!(top(&game, 0, Slot::Bench(1)), dudunsparce());
}

/// My `basic` (put into play on turn 1) Active evolves into `stage1` from the hand; their Bench
/// holds a Froakie.
fn evolving(basic: CardId, stage1: CardId) -> Game {
    let mut s = board(basic);
    s.players[0].hand = vec![stage1];
    s.players[1].bench = vec![InPlay::new(froakie(), 0)];
    let mut game = Game::from_state(s, 1);
    game.step(&evolve(stage1, Slot::Active)).unwrap();
    game
}

#[test]
fn evolution_ability_templates() {
    // Hariyama: Heave-Ho Catcher gusts.
    let (makuhita, hariyama) = (print("MEG", "72"), print("MEG", "73"));
    let mut game = evolving(makuhita, hariyama);
    game.step(&Action::Yes).unwrap();
    assert_eq!(game.legal_actions(), vec![theirs(Slot::Bench(0))]);
    game.step(&theirs(Slot::Bench(0))).unwrap();
    assert_eq!(top(&game, 1, Slot::Active), froakie());
    // No Benched Pokémon to switch in: nothing is offered.
    let mut s = board(makuhita);
    s.players[0].hand = vec![hariyama];
    let mut game = Game::from_state(s, 1);
    game.step(&evolve(hariyama, Slot::Active)).unwrap();
    assert!(in_main(&game));

    // Hop's Dubwool: Defiant Horn ("When you play ..., you may switch in") gusts too.
    let (wooloo, dubwool) = (print("JTG", "135"), print("JTG", "136"));
    let mut game = evolving(wooloo, dubwool);
    game.step(&Action::Yes).unwrap();
    game.step(&theirs(Slot::Bench(0))).unwrap();
    assert_eq!(top(&game, 1, Slot::Active), froakie());

    // Brambleghast: Prison Panic confuses their Active.
    let (bramblin, brambleghast) = (print("PFL", "46"), print("PFL", "47"));
    let mut game = evolving(bramblin, brambleghast);
    game.step(&Action::Yes).unwrap();
    let theirs_active = game.state.players[1].active.as_ref().unwrap();
    assert_eq!(theirs_active.rotation, Some(Rotation::Confused));

    // Tinkatuff: Haphazard Hammer discards an Energy of their Active on heads.
    let (tinkatink, tinkatuff) = (print("MEG", "96"), print("MEG", "97"));
    let mut s = board(tinkatink);
    s.players[0].hand = vec![tinkatuff];
    s.players[1].active.as_mut().unwrap().energy = vec![water()];
    let mut game = Game::from_state(s, 1);
    game.step(&evolve(tinkatuff, Slot::Active)).unwrap();
    for heads in [true, false] {
        let seed = coin_seed(&game.state, &Action::Yes, heads);
        let mut flip = Game::from_state(game.state.clone(), seed);
        flip.step(&Action::Yes).unwrap();
        if heads {
            assert_eq!(flip.legal_actions(), vec![Action::ChooseCard(water())]);
            flip.step(&Action::ChooseCard(water())).unwrap();
        }
        assert!(in_main(&flip));
        let left = &flip.state.players[1].active.as_ref().unwrap().energy;
        assert_eq!(left.is_empty(), heads);
    }

    // Primarina: Enriching Melody heals all damage from a chosen damaged Pokémon.
    let (brionne, primarina) = (print("PBL", "19"), print("PBL", "20"));
    let mut s = board(brionne);
    s.players[0].hand = vec![primarina];
    let mut hurt = InPlay::new(froakie(), 0);
    hurt.damage = 50;
    s.players[0].bench = vec![InPlay::new(froakie(), 0), hurt];
    let healthy = s.clone();
    let mut game = Game::from_state(s, 1);
    game.step(&evolve(primarina, Slot::Active)).unwrap();
    game.step(&Action::Yes).unwrap();
    assert_eq!(game.legal_actions(), vec![mine(Slot::Bench(1))]);
    game.step(&mine(Slot::Bench(1))).unwrap();
    assert_eq!(game.state.players[0].bench[1].damage, 0);
    assert_eq!(
        logged(&game, EventKind::Heal),
        vec![(0, Some(froakie()), 50)]
    );
    // Nothing to heal: nothing is offered.
    let mut healthy = healthy;
    healthy.players[0].bench[1].damage = 0;
    let mut game = Game::from_state(healthy, 1);
    game.step(&evolve(primarina, Slot::Active)).unwrap();
    assert!(in_main(&game));

    // Team Rocket's Golbat: Sneaky Bite puts 2 damage counters on any of their Pokémon.
    let (zubat, golbat) = (print("DRI", "120"), print("DRI", "121"));
    let mut game = evolving(zubat, golbat);
    game.step(&Action::Yes).unwrap();
    assert_eq!(
        game.legal_actions(),
        vec![theirs(Slot::Active), theirs(Slot::Bench(0))]
    );
    let prompt = effect_prompt(&game.state).unwrap();
    assert_eq!(prompt.kind, PromptKind::PlaceCounters);
    game.step(&theirs(Slot::Bench(0))).unwrap();
    assert!(in_main(&game));
    assert_eq!(
        logged(&game, EventKind::Counters),
        vec![(1, Some(froakie()), 20)]
    );
    assert_eq!(game.state.players[1].bench[0].damage, 20);
}

/// Gravity Mountain: Stage 2 Pokémon have 30 less HP, so a damaged Alakazam (140) can be Knocked
/// Out by the very evolution. The state is built with the damage already on the Pokémon.
#[test]
fn an_evolution_knocked_out_by_gravity_mountain_gets_no_ability_offer() {
    let gravity = print("SSP", "177");
    let alakazam_ko = |mut s: State, damage: u16| {
        s.stadium = Some((gravity, 1));
        s.players[0].bench = vec![InPlay::new(charmander(), 0)];
        s.players[0].active.as_mut().unwrap().damage = damage;
        s
    };
    let offered = |game: &Game| game.legal_actions().contains(&Action::Yes);

    // The Evolve action: 100 damage leaves Alakazam 10 HP (offer), 110 knocks it out (no offer).
    let mut s = board(kadabra());
    s.players[0].hand = vec![alakazam()];
    let mut game = Game::from_state(alakazam_ko(s.clone(), 100), 1);
    game.step(&evolve(alakazam(), Slot::Active)).unwrap();
    assert!(offered(&game));
    let mut game = Game::from_state(alakazam_ko(s, 110), 1);
    game.step(&evolve(alakazam(), Slot::Active)).unwrap();
    assert!(!offered(&game));
    assert!(logged(&game, EventKind::Ability).is_empty());
    assert_eq!(
        logged(&game, EventKind::KnockOut),
        vec![(0, Some(alakazam()), 0)]
    );

    // Rare Candy: the same.
    let mut s = board(abra());
    s.players[0].hand = vec![rare_candy(), alakazam()];
    let candy = |mut game: Game| {
        game.step(&Action::PlayTrainer(rare_candy())).unwrap();
        game.step(&Action::ChooseCard(alakazam())).unwrap();
        game.step(&mine(Slot::Active)).unwrap();
        game
    };
    let game = candy(Game::from_state(alakazam_ko(s.clone(), 100), 1));
    assert!(offered(&game));
    let game = candy(Game::from_state(alakazam_ko(s, 110), 1));
    assert!(!offered(&game));
    assert!(logged(&game, EventKind::Ability).is_empty());
    assert_eq!(logged(&game, EventKind::KnockOut).len(), 1);
}

fn ralts() -> CardId {
    print("MEG", "58")
}
fn kirlia() -> CardId {
    print("MEG", "59")
}
fn gardevoir() -> CardId {
    print("MEG", "60")
}
fn timepiece() -> CardId {
    print("MEG", "128")
}

/// Turn 3: my Active is Ralts > Kirlia > Mega Gardevoir ex (since turn 1) with `damage`, a
/// Water Energy and Poison; a Benched Ralts and a Benched Charmeleon are no Psychic Evolutions.
fn timepiece_board(damage: u16) -> State {
    let mut s = board(gardevoir());
    let active = s.players[0].active.as_mut().unwrap();
    active.cards = vec![ralts(), kirlia(), gardevoir()];
    active.damage = damage;
    active.energy = vec![water()];
    active.poisoned = true;
    active.ability_used_turn = [3, 3];
    s.players[0].bench = vec![InPlay::new(ralts(), 1), InPlay::new(charmander(), 1)];
    s.players[0].hand = vec![timepiece()];
    s
}

#[test]
fn strange_timepiece_devolves_psychic() {
    let mut game = Game::from_state(timepiece_board(60), 1);
    game.step(&Action::PlayTrainer(timepiece())).unwrap();
    assert_eq!(game.legal_actions(), vec![mine(Slot::Active)]);
    assert_eq!(effect_prompt(&game.state).unwrap().kind, PromptKind::Heal);
    game.step(&mine(Slot::Active)).unwrap();
    assert_eq!(
        game.legal_actions(),
        vec![Action::ChooseNumber(1), Action::ChooseNumber(2)]
    );
    assert_eq!(
        effect_prompt(&game.state).unwrap().kind,
        PromptKind::ChooseMode
    );
    game.step(&Action::ChooseNumber(1)).unwrap();
    assert!(in_main(&game));
    let me = &game.state.players[0];
    let active = me.active.as_ref().unwrap();
    assert_eq!(active.cards, vec![ralts(), kirlia()]);
    assert_eq!((active.damage, active.energy.clone()), (60, vec![water()]));
    assert!(!active.poisoned);
    assert_eq!(active.turn_played, 3);
    assert_eq!(active.ability_used_turn, [0, 0]);
    assert_eq!(me.hand, vec![gardevoir()]);
    // It can't evolve again this turn.
    assert!(
        !game
            .legal_actions()
            .iter()
            .any(|a| matches!(a, Action::Evolve { .. }))
    );

    // Two cards: a Basic again, both cards in the hand.
    let mut game = Game::from_state(timepiece_board(10), 1);
    game.step(&Action::PlayTrainer(timepiece())).unwrap();
    game.step(&mine(Slot::Active)).unwrap();
    game.step(&Action::ChooseNumber(2)).unwrap();
    let me = &game.state.players[0];
    assert_eq!(me.active.as_ref().unwrap().cards, vec![ralts()]);
    assert_eq!(sorted(me.hand.clone()), sorted(vec![kirlia(), gardevoir()]));
}

#[test]
fn strange_timepiece_knocks_out_a_pokemon_with_too_much_damage() {
    // 100 damage is more than a Ralts' 70 HP.
    let mut game = Game::from_state(timepiece_board(100), 1);
    game.step(&Action::PlayTrainer(timepiece())).unwrap();
    game.step(&mine(Slot::Active)).unwrap();
    game.step(&Action::ChooseNumber(2)).unwrap();
    let me = &game.state.players[0];
    assert!(me.discard.contains(&ralts()));
    assert_eq!(game.state.players[1].prizes.len(), 5);
    assert_eq!(logged(&game, EventKind::KnockOut).len(), 1);
}

#[test]
fn evolution_jammer_stops_evolving_from_hand() {
    // Bronzong TEF 69 Evolution Jammer (index 0, [P]): 30, and they can't play Pokémon from their
    // hand to evolve during their next turn (Rare Candy included).
    let bronzong = print("TEF", "69");
    let board = || {
        let mut s = setup(with_energy(bronzong, &[Psychic]), InPlay::new(abra(), 0));
        s.players[1].hand = vec![kadabra(), alakazam(), rare_candy()];
        s
    };
    let can_evolve = |game: &Game| {
        game.legal_actions()
            .iter()
            .any(|a| matches!(a, Action::Evolve { .. }))
    };
    let can_candy = |game: &Game| can_play(game, rare_candy());

    // Without the attack the same hand evolves.
    let mut control = Game::from_state(board(), 1);
    control.step(&Action::EndTurn).unwrap();
    assert!(can_evolve(&control) && can_candy(&control));

    let mut game = Game::from_state(board(), 1);
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(damage_on(&game, 1, Slot::Active), 30);
    assert_eq!((game.state.turn, game.state.current), (4, 1));
    assert!(!can_evolve(&game));
    assert!(!can_candy(&game));
    // The turn after, it is over.
    game.step(&Action::EndTurn).unwrap();
    game.step(&Action::EndTurn).unwrap();
    assert_eq!((game.state.turn, game.state.current), (6, 1));
    assert!(can_evolve(&game));
    assert!(can_candy(&game));
}

fn eevee_ex() -> CardId {
    print("PRE", "75")
}
fn sylveon_ex() -> CardId {
    print("SSP", "86")
}
fn espeon() -> CardId {
    print("30C", "69")
}
fn salvatore() -> CardId {
    print("TEF", "160")
}
fn flutter_mane() -> CardId {
    print("TEF", "78")
}
fn shinx() -> CardId {
    print("POR", "26")
}
fn luxio() -> CardId {
    print("POR", "27")
}
fn luxray() -> CardId {
    print("POR", "28")
}
fn golbat() -> CardId {
    print("DRI", "121")
}
fn crobat_ex() -> CardId {
    print("DRI", "122")
}
fn battle_cage() -> CardId {
    print("PFL", "85")
}

#[test]
fn rainbow_dna_evolves_into_eevee_ex_lines() {
    let evolve = |card| Action::Evolve {
        card,
        target: Slot::Active,
    };
    let can = |s: State, card| {
        Game::from_state(s, 1)
            .legal_actions()
            .contains(&evolve(card))
    };
    // Turn 3, Eevee ex put into play on turn 1: a Pokémon ex that evolves from Eevee, not Espeon.
    let mut s = ability_base();
    s.players[0].active = Some(InPlay::new(eevee_ex(), 1));
    s.players[0].hand = vec![sylveon_ex(), espeon()];
    assert!(can(s.clone(), sylveon_ex()));
    assert!(!can(s.clone(), espeon()));
    let mut game = Game::from_state(s.clone(), 1);
    game.step(&evolve(sylveon_ex())).unwrap();
    let top = game.state.players[0].active.as_ref().unwrap().top_card();
    assert_eq!(top, sylveon_ex());
    assert_eq!(
        logged(&game, EventKind::Evolve),
        vec![(0, Some(sylveon_ex()), 0)]
    );

    // Not the turn it was played, not in the owner's first turn.
    let mut played = s.clone();
    played.players[0].active = Some(InPlay::new(eevee_ex(), 3));
    assert!(!can(played, sylveon_ex()));
    let mut first = s.clone();
    first.turn = 1;
    assert!(!can(first, sylveon_ex()));

    // Its Ability off (Flutter Mane on the opposing Active): no.
    let mut off = s.clone();
    off.players[1].active = Some(InPlay::new(flutter_mane(), 0));
    assert!(!can(off, sylveon_ex()));

    // Only from the hand: Salvatore (evolving from the deck) does not see Eevee ex as Eevee.
    s.players[0].hand = vec![salvatore()];
    s.players[0].deck = vec![water(), sylveon_ex()];
    let mut game = Game::from_state(s, 1);
    play_trainer(&mut game, salvatore());
    assert_eq!(trainer_options(&game), (vec![], true));
}

#[test]
fn fighting_roar_evolves_early_against_ex() {
    let evolve = |target| Action::Evolve {
        card: luxray(),
        target,
    };
    let board = |turn, played, opp_active: CardId| {
        let mut s = trainer_base(turn);
        s.players[0].active = Some(InPlay::new(charmander(), 0));
        s.players[0].bench = vec![InPlay::new(luxio(), played), InPlay::new(shinx(), played)];
        s.players[0].hand = vec![luxray()];
        s.players[1].active = Some(InPlay::new(opp_active, 0));
        Game::from_state(s, 1)
    };
    // Player 0's first turn, Luxio put into play this turn, their Active is an ex: it evolves
    // from the Bench; Shinx (no Ability, and Luxray does not evolve from it) does not.
    let game = board(1, 1, dragapult());
    assert!(game.legal_actions().contains(&evolve(Slot::Bench(0))));
    assert!(!game.legal_actions().contains(&evolve(Slot::Bench(1))));
    // The turn it was played, later in the game.
    assert!(
        board(5, 5, dragapult())
            .legal_actions()
            .contains(&evolve(Slot::Bench(0)))
    );
    // Against a Pokémon that is not an ex: no.
    assert!(
        !board(1, 1, charmander())
            .legal_actions()
            .contains(&evolve(Slot::Bench(0)))
    );
    assert!(
        !board(5, 5, charmander())
            .legal_actions()
            .contains(&evolve(Slot::Bench(0)))
    );
    // Its Ability off (Legendary Pyroduct: Evolution Pokémon have no Abilities), against an ex:
    // without the Stadium the same board lets it evolve, with it Luxio (Stage 1) cannot.
    let mut game = board(1, 1, dragapult());
    assert!(game.legal_actions().contains(&evolve(Slot::Bench(0))));
    game.state.stadium = Some((print("DLR", "94"), 1));
    assert!(!game.legal_actions().contains(&evolve(Slot::Bench(0))));
    // Evolving it works.
    let mut game = board(1, 1, dragapult());
    game.step(&evolve(Slot::Bench(0))).unwrap();
    assert_eq!(game.state.players[0].bench[0].top_card(), luxray());
}

#[test]
fn biting_spree_counters_on_two() {
    let opp_bench = || vec![InPlay::new(froakie(), 0), InPlay::new(charmander(), 0)];
    let start = |bench: Vec<InPlay>, stadium: bool| {
        let mut s = ability_base();
        s.players[0].active = Some(InPlay::new(golbat(), 0));
        s.players[0].hand = vec![crobat_ex()];
        s.players[1].bench = bench;
        if stadium {
            s.stadium = Some((battle_cage(), 1));
        }
        let mut game = Game::from_state(s, 1);
        game.step(&Action::Evolve {
            card: crobat_ex(),
            target: Slot::Active,
        })
        .unwrap();
        game
    };
    let theirs = |slot| choose_slot(Side::Theirs, slot);
    // "You may": Yes or Done.
    let mut game = start(opp_bench(), false);
    assert_eq!(game.legal_actions(), vec![Action::Yes, Action::Done]);
    game.step(&Action::Yes).unwrap();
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
    // A different Pokémon, no Done, 2 counters on each.
    assert_eq!(
        game.legal_actions(),
        vec![theirs(Slot::Active), theirs(Slot::Bench(0))]
    );
    game.step(&theirs(Slot::Active)).unwrap();
    assert!(in_main(&game));
    let hit = |slot| game.state.players[1].slot(slot).unwrap().damage;
    assert_eq!(
        (hit(Slot::Active), hit(Slot::Bench(0)), hit(Slot::Bench(1))),
        (20, 0, 20)
    );
    assert_eq!(logged(&game, EventKind::Counters).len(), 2);

    // Done: nothing happens.
    let mut game = start(opp_bench(), false);
    game.step(&Action::Done).unwrap();
    assert!(in_main(&game));
    assert!(logged(&game, EventKind::Counters).is_empty());

    // One Pokémon of theirs: one target, then it is over.
    let mut game = start(vec![], false);
    game.step(&Action::Yes).unwrap();
    assert_eq!(game.legal_actions(), vec![theirs(Slot::Active)]);
    game.step(&theirs(Slot::Active)).unwrap();
    assert!(in_main(&game));
    assert_eq!(game.state.players[1].active.as_ref().unwrap().damage, 20);

    // Battle Cage keeps the counters off their Bench.
    let mut game = start(opp_bench(), true);
    game.step(&Action::Yes).unwrap();
    assert_eq!(game.legal_actions(), vec![theirs(Slot::Active)]);
    game.step(&theirs(Slot::Active)).unwrap();
    assert!(in_main(&game));
    assert_eq!(game.state.players[1].bench[0].damage, 0);
    assert_eq!(game.state.players[1].bench[1].damage, 0);
}

#[test]
fn precocious_evolution_evolves_in_the_first_turn_of_the_player_who_goes_first() {
    // Exeggcute SSP 1 Precocious Evolution (0, [C]): usable in turn 1; a card that evolves from
    // it comes from the deck onto it, then a shuffle.
    let (exeggcute, exeggutor) = (print("SSP", "1"), print("SSP", "3"));
    let mut s = setup(
        with_energy(exeggcute, &[Water]),
        InPlay::new(charmander(), 0),
    );
    s.turn = 1;
    s.first_player = 0;
    s.players[0].deck = vec![exeggutor, water()];
    let mut game = Game::from_state(s.clone(), 1);
    assert!(game.legal_actions().contains(&Action::Attack(0)));
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(options(&game), (vec![exeggutor], true));
    game.step(&Action::ChooseCard(exeggutor)).unwrap();
    let active = game.state.players[0].active.as_ref().unwrap();
    assert_eq!(active.cards, vec![exeggcute, exeggutor]);
    assert_eq!(
        logged(&game, EventKind::Evolve),
        vec![(0, Some(exeggutor), 0)]
    );
    assert_eq!(logged(&game, EventKind::Shuffle), vec![(0, None, 0)]);
    assert_eq!(game.state.players[0].deck, vec![water()]);
    assert_eq!((game.state.turn, game.state.current), (2, 1));
    // Nothing evolves from it: only Done.
    s.players[0].deck = vec![water()];
    let mut game = Game::from_state(s.clone(), 1);
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(game.legal_actions(), vec![Action::Done]);
    // Any other turn: the same attack is allowed as usual.
    s.turn = 3;
    assert!(
        Game::from_state(s, 1)
            .legal_actions()
            .contains(&Action::Attack(0))
    );
}

#[test]
fn surprisingly_transform_swaps_ditto_for_a_searched_pokemon() {
    // Ditto 30C 115 Surprisingly Transform ([C, C]): on heads a Pokémon from the deck takes
    // Ditto's place, keeping everything on Ditto; Ditto goes into the deck, which is shuffled.
    let ditto = print("30C", "115");
    let mut mon = InPlay::new(ditto, 1);
    mon.energy = vec![water(), water()];
    mon.damage = 20;
    mon.poisoned = true;
    mon.ability_used_turn = [2, 0];
    let mut s = setup(mon, InPlay::new(kangaskhan(), 0));
    s.players[0].deck = vec![water(), dragapult(), froakie(), charmander()];
    let heads = coin_seed(&s, &Action::Attack(0), true);
    let tails = coin_seed(&s, &Action::Attack(0), false);

    let mut game = Game::from_state(s.clone(), heads);
    game.step(&Action::Attack(0)).unwrap();
    // Any Pokémon of the deck, and `Done`.
    let (cards, done) = options(&game);
    assert_eq!(cards, sorted(vec![dragapult(), froakie(), charmander()]));
    assert!(done);
    game.step(&Action::ChooseCard(dragapult())).unwrap();
    let new = game.state.players[0].active.as_ref().unwrap();
    assert_eq!(new.cards, vec![dragapult()]);
    assert_eq!(new.energy, vec![water(), water()]);
    // 20 damage and 10 more from the Poison at the Checkup after the attack.
    assert_eq!((new.damage, new.poisoned, new.turn_played), (30, true, 1));
    assert_eq!(new.ability_used_turn, [2, 0]);
    assert!(game.state.players[0].deck.contains(&ditto));
    assert_eq!(game.state.players[0].deck.len(), 4);
    assert_eq!(logged(&game, EventKind::Shuffle), vec![(0, None, 0)]);
    assert!(game.state.effects.is_empty());

    // Tails: nothing changes, nothing is shuffled.
    let mut game = Game::from_state(s.clone(), tails);
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(
        game.state.players[0].active.as_ref().unwrap().cards,
        vec![ditto]
    );
    assert!(logged(&game, EventKind::Shuffle).is_empty());
    assert_eq!(game.state.turn, 4);

    // Heads, but the player takes nothing: Ditto stays; the search still shuffles.
    let mut game = Game::from_state(s.clone(), heads);
    game.step(&Action::Attack(0)).unwrap();
    game.step(&Action::Done).unwrap();
    assert_eq!(
        game.state.players[0].active.as_ref().unwrap().cards,
        vec![ditto]
    );
    assert!(!game.state.players[0].deck.contains(&ditto));
    assert_eq!(logged(&game, EventKind::Shuffle), vec![(0, None, 0)]);

    // No Pokémon in the deck: only `Done`.
    let mut none = s.clone();
    none.players[0].deck = vec![water(); 3];
    let mut game = Game::from_state(none, heads);
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(game.legal_actions(), vec![Action::Done]);

    // The new Pokémon with too little HP for the damage is Knocked Out: Froakie has 60 HP.
    let mut hurt = s;
    hurt.players[0].active.as_mut().unwrap().damage = 60;
    hurt.players[0].bench = vec![InPlay::new(charmander(), 0)];
    let mut game = Game::from_state(hurt, heads);
    game.step(&Action::Attack(0)).unwrap();
    game.step(&Action::ChooseCard(froakie())).unwrap();
    assert_eq!(
        logged(&game, EventKind::KnockOut),
        vec![(0, Some(froakie()), 0)]
    );
    assert!(game.state.players[0].active.is_none());
    assert_eq!(game.state.players[1].prizes.len(), 5);
}

/// Damage attack 0 of the top card of `stack` does to Mega Kangaskhan ex in turn 3, when the
/// stack was built on turn `played`; `None` when it did none.
fn evolved_hit(stack: &[CardId], cost: EnergyType, played: u16) -> Option<i16> {
    let mut attacker = evolved(stack, &[energy(cost)]);
    attacker.turn_played = played;
    let mut game = Game::from_state(setup(attacker, InPlay::new(kangaskhan(), 0)), 1);
    game.step(&Action::Attack(0)).unwrap();
    hits(&game, 1).first().map(|d| d.1)
}

#[test]
fn strike_it_rich_adds_90_after_evolving_from_gimmighoul() {
    // Gholdengo SSP 131 Strike It Rich: 30, and 90 more if it evolved from Gimmighoul this turn.
    let (gimmighoul, gholdengo) = (print("SSP", "97"), print("SSP", "131"));
    assert_eq!(evolved_hit(&[gimmighoul, gholdengo], Metal, 3), Some(120));
    // Evolved on an earlier turn, or with nothing under it: no bonus.
    assert_eq!(evolved_hit(&[gimmighoul, gholdengo], Metal, 1), Some(30));
    assert_eq!(evolved_hit(&[gholdengo], Metal, 3), Some(30));
    // The Evolve action itself counts.
    let mut s = setup(
        with_energy(gimmighoul, &[Metal]),
        InPlay::new(kangaskhan(), 0),
    );
    s.players[0].hand = vec![gholdengo];
    let mut game = Game::from_state(s, 1);
    game.step(&evolve(gholdengo, Slot::Active)).unwrap();
    assert!(in_main(&game));
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(hits(&game, 1)[0].1, 120);
}

#[test]
fn upper_spark_adds_120_after_evolving_from_magneton_not_with_rare_candy() {
    // Magnezone MEG 47 Upper Spark: 50, and 120 more if it evolved from Magneton this turn.
    let (magnemite, magneton) = (print("MEG", "45"), print("MEG", "46"));
    let magnezone = print("MEG", "47");
    let stack = [magnemite, magneton, magnezone];
    assert_eq!(evolved_hit(&stack, Lightning, 3), Some(170));
    assert_eq!(evolved_hit(&stack, Lightning, 1), Some(50));
    // Rare Candy from Magnemite: it did not evolve from Magneton.
    assert_eq!(evolved_hit(&[magnemite, magnezone], Lightning, 3), Some(50));
}

#[test]
fn abrupt_flash_adds_80_after_evolving_from_misty_staryu() {
    // Misty's Starmie DRI 47 Abrupt Flash: 60, and 80 more if it evolved from Misty's Staryu this turn.
    let (staryu, starmie) = (print("DRI", "46"), print("DRI", "47"));
    assert_eq!(evolved_hit(&[staryu, starmie], Water, 3), Some(140));
    assert_eq!(evolved_hit(&[staryu, starmie], Water, 2), Some(60));
    assert_eq!(evolved_hit(&[starmie], Water, 3), Some(60));
}

#[test]
fn raid_adds_90_after_evolving_from_wattrel() {
    // Kilowattrel DLR 41 Raid: 30, and 90 more if it evolved from Wattrel this turn.
    let (wattrel, kilowattrel) = (print("DLR", "40"), print("DLR", "41"));
    assert_eq!(
        evolved_hit(&[wattrel, kilowattrel], Lightning, 3),
        Some(120)
    );
    assert_eq!(evolved_hit(&[wattrel, kilowattrel], Lightning, 2), Some(30));
    assert_eq!(evolved_hit(&[kilowattrel], Lightning, 3), Some(30));
}

#[test]
fn devolution_ray_puts_the_highest_stage_card_in_their_hand() {
    // Claydol CRI 47 Devolution Ray (50 for [F]; 20 on Alakazam, which resists Fighting).
    let claydol = || with_energy(print("CRI", "47"), &[Fighting]);
    let mut target = evolved(&[abra(), kadabra(), alakazam()], &[water()]);
    target.damage = 30;
    target.poisoned = true;
    let mut s = setup(claydol(), target);
    s.players[1].bench = vec![evolved(&[abra(), kadabra()], &[])];
    let mut game = Game::from_state(s.clone(), 1);
    game.step(&Action::Attack(0)).unwrap();
    let opp = &game.state.players[1];
    let now = opp.active.as_ref().unwrap();
    // The top card is in their hand (public); damage and Energy stay, conditions end.
    assert_eq!(now.cards, vec![abra(), kadabra()]);
    assert_eq!((now.damage, now.poisoned, now.energy.len()), (50, false, 1));
    // (plus the card they draw for their turn)
    assert_eq!(opp.hand, vec![alakazam(), water()]);
    assert_eq!(
        logged(&game, EventKind::ToHand),
        vec![(1, Some(alakazam()), 0)]
    );
    // Only the Active Spot: the evolved Benched Pokémon keeps its stack.
    assert_eq!(opp.bench[0].cards.len(), 2);

    // Too much damage for the lower stage: Knocked Out after the attack (Kadabra has 80 HP).
    let mut doomed = s.clone();
    doomed.players[1].active.as_mut().unwrap().damage = 60;
    let mut game = Game::from_state(doomed, 1);
    game.step(&Action::Attack(0)).unwrap();
    assert!(game.state.players[1].active.is_none());
    assert_eq!(logged(&game, EventKind::KnockOut).len(), 1);
    assert_eq!(game.state.players[1].hand, vec![alakazam()]);
    assert_eq!(game.state.players[0].prizes.len(), 5);

    // An effect shield keeps the stack (the damage still lands).
    let mut shielded = s;
    shielded.players[1]
        .active
        .as_mut()
        .unwrap()
        .markers
        .push(Marker {
            kind: MarkerKind::PreventEffects,
            turn: 3,
        });
    let mut game = Game::from_state(shielded, 1);
    game.step(&Action::Attack(0)).unwrap();
    let now = game.state.players[1].active.as_ref().unwrap();
    assert_eq!(now.cards.len(), 3);
    assert_eq!(game.state.players[1].hand, vec![water()]);

    // A Basic Pokémon is no evolved Pokémon: only the damage.
    let mut game = Game::from_state(setup(claydol(), InPlay::new(charmander(), 0)), 1);
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(hits(&game, 1)[0].1, 50);
    assert_eq!(game.state.players[1].hand, vec![water()]);
    assert!(logged(&game, EventKind::ToHand).is_empty());
}

#[test]
fn a_forever_marker_ends_when_the_pokemon_evolves() {
    // A marker that lasts until the Pokémon leaves the Active Spot (`u16::MAX`, Blaze Blitz's
    // lock) is gone after the Pokémon evolves.
    let forever = Marker {
        kind: MarkerKind::CantUseAttack("Memory Skip"),
        turn: u16::MAX,
    };
    let mut ralts = InPlay::new(ralts(), 0);
    ralts.markers.push(forever);
    let mut s = setup(ralts, InPlay::new(charmander(), 0));
    s.players[0].hand = vec![kirlia()];
    let mut game = Game::from_state(s, 1);
    assert_eq!(
        game.state.players[0].active.as_ref().unwrap().markers,
        vec![forever]
    );
    game.step(&evolve(kirlia(), Slot::Active)).unwrap();
    let active = game.state.players[0].active.as_ref().unwrap();
    assert_eq!(active.top_card(), kirlia());
    assert!(active.markers.is_empty());
}

#[test]
fn shelmet_and_karrablast_evolve_early_while_the_other_is_in_play() {
    // Shelmet WHT 8 (Stimulated Evolution) -> Accelgor JTG 13; Karrablast BLK 9 -> Escavalier BLK 60.
    let (shelmet, accelgor) = (print("WHT", "8"), print("JTG", "13"));
    let (karrablast, escavalier) = (print("BLK", "9"), print("BLK", "60"));
    let can = |turn: u16, current: usize, hand: CardId, active: InPlay, bench: Vec<InPlay>| {
        let mut s = trainer_base(turn);
        s.current = current;
        s.players[current].hand = vec![hand];
        s.players[current].active = Some(active);
        s.players[current].bench = bench;
        Game::from_state(s, 1)
            .legal_actions()
            .iter()
            .any(|a| matches!(a, Action::Evolve { card, .. } if *card == hand))
    };
    let mon = |card, turn| InPlay::new(card, turn);
    // Turn 1, the Active Shelmet with Karrablast on the Bench; and the other way round.
    assert!(can(
        1,
        0,
        accelgor,
        mon(shelmet, 0),
        vec![mon(karrablast, 0)]
    ));
    assert!(can(
        1,
        0,
        escavalier,
        mon(karrablast, 0),
        vec![mon(shelmet, 0)]
    ));
    // The second player's first turn (turn 2) too.
    assert!(can(
        2,
        1,
        accelgor,
        mon(shelmet, 0),
        vec![mon(karrablast, 0)]
    ));
    // Without the other one in play it waits; another Pokémon on the Bench is no help.
    assert!(!can(1, 0, accelgor, mon(shelmet, 0), vec![]));
    assert!(!can(1, 0, accelgor, mon(shelmet, 0), vec![mon(shelmet, 0)]));
    // A Benched Shelmet evolves too (any Pokémon in play, not only the Active), also the turn it was played.
    let mut s = trainer_base(5);
    s.players[0].hand = vec![accelgor];
    s.players[0].bench = vec![mon(shelmet, 5), mon(karrablast, 5)];
    assert!(
        Game::from_state(s.clone(), 1)
            .legal_actions()
            .contains(&Action::Evolve {
                card: accelgor,
                target: Slot::Bench(0)
            })
    );
    // The opponent's Karrablast does not count.
    s.players[0].bench = vec![mon(shelmet, 5)];
    s.players[1].bench = vec![mon(karrablast, 0)];
    assert!(
        !Game::from_state(s, 1)
            .legal_actions()
            .contains(&Action::Evolve {
                card: accelgor,
                target: Slot::Bench(0)
            })
    );
    // Its Ability off (Flutter Mane's Midnight Fluttering on the opposing Active; Active Shelmet).
    let mut s = trainer_base(1);
    s.players[0].hand = vec![accelgor];
    s.players[0].active = Some(mon(shelmet, 0));
    s.players[0].bench = vec![mon(karrablast, 0)];
    s.players[1].active = Some(mon(print("TEF", "78"), 0));
    assert!(
        !Game::from_state(s, 1)
            .legal_actions()
            .contains(&Action::Evolve {
                card: accelgor,
                target: Slot::Active
            })
    );
}

/// Archeops WHT 51 (Stage 2): Ancient Wing.
fn archeops() -> CardId {
    print("WHT", "51")
}

#[test]
fn archeops_devolves_one_evolved_opposing_pokemon_into_their_hand() {
    let (dreepy, drakloak, charmeleon) =
        (print("TWM", "128"), print("TWM", "129"), print("PFL", "12"));
    let mut hurt = evolved(&[dreepy, drakloak], &[water()]);
    hurt.damage = 30;
    let board = |bench: Vec<InPlay>| {
        let mut s = setup(InPlay::new(archeops(), 1), InPlay::new(charmander(), 0));
        s.players[1].bench = bench;
        s
    };
    let basics = || InPlay::new(froakie(), 0);
    let s = board(vec![
        hurt.clone(),
        basics(),
        evolved(&[charmander(), charmeleon], &[]),
    ]);
    let mut game = Game::from_state(s.clone(), 1);
    assert!(can_use(&game, Slot::Active));
    game.step(&use_ability(Slot::Active)).unwrap();
    // Only their evolved Pokémon are offered; the Basic ones are not.
    assert_eq!(
        game.legal_actions(),
        vec![theirs(Slot::Bench(0)), theirs(Slot::Bench(2))]
    );
    assert_eq!(effect_prompt(&game.state).unwrap().kind, PromptKind::Heal);
    game.step(&theirs(Slot::Bench(0))).unwrap();
    assert!(in_main(&game));
    // The top card is in their hand; damage and Energy stay.
    let opp = &game.state.players[1];
    assert_eq!(opp.hand, vec![drakloak]);
    assert_eq!(opp.bench[0].cards, vec![dreepy]);
    assert_eq!((opp.bench[0].damage, opp.bench[0].energy.len()), (30, 1));
    assert_eq!(opp.bench[2].cards.len(), 2);
    assert_eq!(
        logged(&game, EventKind::ToHand),
        vec![(1, Some(drakloak), 0)]
    );
    assert!(!can_use(&game, Slot::Active));

    // Their Active evolved with a Special Condition: it loses the condition too.
    let mut s2 = s.clone();
    let mut active = evolved(&[charmander(), charmeleon], &[]);
    active.poisoned = true;
    s2.players[1].active = Some(active);
    let mut game = Game::from_state(s2, 1);
    game.step(&use_ability(Slot::Active)).unwrap();
    game.step(&theirs(Slot::Active)).unwrap();
    let opp = &game.state.players[1];
    assert_eq!(opp.active.as_ref().unwrap().cards, vec![charmander()]);
    assert!(!opp.active.as_ref().unwrap().poisoned);
    assert_eq!(opp.hand, vec![charmeleon]);

    // Too much damage for the lower stage: Knocked Out (Dreepy has 70 HP).
    let mut weak = hurt.clone();
    weak.damage = 80;
    let mut game = Game::from_state(board(vec![weak, basics()]), 1);
    game.step(&use_ability(Slot::Active)).unwrap();
    game.step(&theirs(Slot::Bench(0))).unwrap();
    let opp = &game.state.players[1];
    assert_eq!(opp.bench.len(), 1);
    assert_eq!(opp.hand, vec![drakloak]);
    assert_eq!(opp.discard, vec![dreepy, water()]);
    assert_eq!(game.state.players[0].prizes.len(), 5);

    // Nothing evolved: not offered (see `archeops_is_not_offered_without_...`).
    let game = Game::from_state(board(vec![basics()]), 1);
    assert!(!can_use(&game, Slot::Active));

    // Not in the Active Spot: not offered.
    let mut s3 = board(vec![hurt]);
    s3.players[0].active = Some(InPlay::new(charmander(), 0));
    s3.players[0].bench = vec![InPlay::new(archeops(), 1)];
    assert!(!can_use(&Game::from_state(s3, 1), Slot::Bench(0)));
}

/// Pidove TEF 133 (Basic, 50 HP): Emergency Evolution. Tranquill TEF 134, Unfezant TEF 135 / BLK 73.
fn pidove() -> CardId {
    print("TEF", "133")
}

#[test]
fn pidove_evolves_into_unfezant_from_the_deck_at_30_hp_or_less() {
    let (tranquill, unfezant, other_unfezant) =
        (print("TEF", "134"), print("TEF", "135"), print("BLK", "73"));
    let board = |damage: u16, slot: Slot| {
        let mut s = setup(InPlay::new(charmander(), 0), InPlay::new(charmander(), 0));
        let mut mon = InPlay::new(pidove(), 3);
        mon.damage = damage;
        match slot {
            Slot::Active => s.players[0].active = Some(mon),
            Slot::Bench(_) => s.players[0].bench = vec![mon],
        }
        s.players[0].deck = vec![water(), unfezant, tranquill, other_unfezant, water()];
        s
    };
    // 50 HP: 10 damage leaves 40, too many; 20 leaves exactly 30.
    assert!(!can_use(
        &Game::from_state(board(10, Slot::Active), 1),
        Slot::Active
    ));
    let mut game = Game::from_state(board(20, Slot::Active), 1);
    assert!(can_use(&game, Slot::Active));
    game.step(&use_ability(Slot::Active)).unwrap();
    // Only the Unfezant cards (any print); Tranquill is not one; the hidden deck always has Done.
    assert_eq!(
        options(&game),
        (sorted(vec![unfezant, other_unfezant]), true)
    );
    assert_eq!(effect_prompt(&game.state).unwrap().kind, PromptKind::Search);
    game.step(&Action::ChooseCard(unfezant)).unwrap();
    assert!(in_main(&game));
    let me = &game.state.players[0];
    let mon = me.active.as_ref().unwrap();
    assert_eq!(mon.cards, vec![pidove(), unfezant]);
    assert_eq!(mon.damage, 20);
    assert_eq!(me.deck.len(), 4);
    assert_eq!(
        logged(&game, EventKind::Evolve),
        vec![(0, Some(unfezant), 0)]
    );
    assert_eq!(logged(&game, EventKind::Shuffle).len(), 1);
    assert!(!can_use(&game, Slot::Active));

    // On the Bench too; choosing Done evolves nothing but the deck is still shuffled.
    let mut game = Game::from_state(board(40, Slot::Bench(0)), 1);
    assert!(can_use(&game, Slot::Bench(0)));
    game.step(&use_ability(Slot::Bench(0))).unwrap();
    game.step(&Action::Done).unwrap();
    assert!(in_main(&game));
    assert_eq!(game.state.players[0].bench[0].cards, vec![pidove()]);
    assert_eq!(logged(&game, EventKind::Shuffle).len(), 1);

    // No Unfezant in the deck: only Done.
    let mut s = board(20, Slot::Active);
    s.players[0].deck = vec![water(), tranquill];
    let mut game = Game::from_state(s, 1);
    game.step(&use_ability(Slot::Active)).unwrap();
    assert_eq!(options(&game), (vec![], true));
    // An empty deck: not offered.
    let mut s = board(20, Slot::Active);
    s.players[0].deck.clear();
    assert!(!can_use(&Game::from_state(s, 1), Slot::Active));
}

/// Team Rocket's Nidorina (Dark Awakening, with a Darkness Energy) attacks; `bench` and `deck` are
/// player 0's.
fn dark_awakening(bench: Vec<InPlay>, deck: Vec<CardId>) -> Game {
    let nidorina = print("DRI", "115");
    let mut s = setup(
        with_energy(nidorina, &[Darkness]),
        InPlay::new(charmander(), 0),
    );
    s.players[0].bench = bench;
    s.players[0].deck = deck;
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(0)).unwrap();
    game
}

#[test]
fn dark_awakening_evolves_up_to_two_darkness_pokemon() {
    let (nidoran, nidorina, nidoqueen) = (
        print("DRI", "114"),
        print("DRI", "115"),
        print("DRI", "116"),
    );
    let (ekans, arbok) = (print("TEF", "100"), print("TEF", "101"));
    // Nidorina itself and the Ekans evolve; the Charmander is not a Darkness Pokémon.
    let bench = vec![InPlay::new(ekans, 0), InPlay::new(charmander(), 0)];
    let mut game = dark_awakening(bench, vec![arbok, nidoqueen, water()]);
    assert_eq!(options(&game), (sorted(vec![arbok, nidoqueen]), true));
    game.step(&Action::ChooseCard(nidoqueen)).unwrap();
    assert_eq!(game.legal_actions(), vec![mine(Slot::Active)]);
    let prompt = effect_prompt(&game.state).unwrap();
    assert_eq!(
        (prompt.kind, prompt.count, prompt.max),
        (PromptKind::Search, 1, 2)
    );
    game.step(&mine(Slot::Active)).unwrap();
    // The second Pokémon: only Arbok is left to find, and it goes on the Ekans.
    assert_eq!(options(&game), (vec![arbok], true));
    game.step(&Action::ChooseCard(arbok)).unwrap();
    assert_eq!(game.legal_actions(), vec![mine(Slot::Bench(0))]);
    game.step(&mine(Slot::Bench(0))).unwrap();
    assert!(in_main(&game));
    assert_eq!(game.state.current, 1);
    let me = &game.state.players[0];
    assert_eq!(me.active.as_ref().unwrap().cards, vec![nidorina, nidoqueen]);
    assert_eq!(me.bench[0].cards, vec![ekans, arbok]);
    assert_eq!(me.deck, vec![water()]);
    assert_eq!(logged(&game, EventKind::Evolve).len(), 2);
    assert_eq!(logged(&game, EventKind::Shuffle).len(), 1);

    // Two different Pokémon: a Nidoran that became a Nidorina is not evolved again.
    let bench = vec![InPlay::new(nidoran, 0)];
    let mut game = dark_awakening(bench, vec![nidorina, nidoqueen]);
    game.step(&Action::ChooseCard(nidorina)).unwrap();
    assert_eq!(game.legal_actions(), vec![mine(Slot::Bench(0))]);
    game.step(&mine(Slot::Bench(0))).unwrap();
    assert_eq!(options(&game), (vec![nidoqueen], true));
    game.step(&Action::ChooseCard(nidoqueen)).unwrap();
    assert_eq!(game.legal_actions(), vec![mine(Slot::Active)]);
    game.step(&mine(Slot::Active)).unwrap();
    assert_eq!(
        game.state.players[0].bench[0].cards,
        vec![nidoran, nidorina]
    );

    // Done skips the rest; with nothing to evolve only Done is offered, and an empty deck asks
    // nothing at all.
    let mut game = dark_awakening(vec![], vec![water(), water()]);
    assert_eq!(game.legal_actions(), vec![Action::Done]);
    game.step(&Action::Done).unwrap();
    assert_eq!(game.legal_actions(), vec![Action::Done]);
    game.step(&Action::Done).unwrap();
    assert!(in_main(&game));
    assert_eq!(logged(&game, EventKind::Shuffle).len(), 1);
    assert!(logged(&game, EventKind::Evolve).is_empty());
    let game = dark_awakening(vec![], vec![]);
    assert!(in_main(&game));
}

/// Their board for the devolving attacks: an evolved Active with damage, a Condition and an
/// Energy; a Benched Kadabra with 60 damage (Abra has 50 HP); a Basic Charmander.
fn devolve_board(attacker: InPlay) -> State {
    let mut active = evolved(&[abra(), kadabra(), alakazam()], &[water()]);
    active.damage = 40;
    active.poisoned = true;
    let mut doomed = evolved(&[abra(), kadabra()], &[]);
    doomed.damage = 60;
    let mut s = setup(attacker, active);
    s.players[1].bench = vec![doomed, InPlay::new(charmander(), 0)];
    s
}

fn shield() -> Marker {
    Marker {
        kind: MarkerKind::PreventEffects,
        turn: 3,
    }
}

fn to_hand(game: &Game) -> Vec<(u8, Option<CardId>, i16)> {
    logged(game, EventKind::ToHand)
}

#[test]
fn mystical_eyes_devolves_one_evolved_pokemon_of_theirs_into_their_hand() {
    // Espathra SSP 95 Mystical Eyes ([C], 0).
    let espathra = || with_energy(print("SSP", "95"), &[Psychic]);
    let s = devolve_board(espathra());
    let mut game = Game::from_state(s.clone(), 1);
    game.step(&Action::Attack(0)).unwrap();
    // Only their evolved Pokémon are offered; the Basic Charmander is not.
    assert_eq!(
        game.legal_actions(),
        vec![theirs(Slot::Active), theirs(Slot::Bench(0))]
    );
    assert_eq!(effect_prompt(&game.state).unwrap().kind, PromptKind::Heal);
    game.step(&theirs(Slot::Active)).unwrap();
    // The highest Stage card is in their hand (public); damage and Energy stay, Conditions end.
    let opp = &game.state.players[1];
    let now = opp.active.as_ref().unwrap();
    assert_eq!(now.cards, vec![abra(), kadabra()]);
    assert_eq!((now.damage, now.poisoned, now.energy.len()), (40, false, 1));
    assert!(opp.hand.contains(&alakazam()));
    assert_eq!(to_hand(&game), vec![(1, Some(alakazam()), 0)]);
    assert_eq!(opp.bench[0].cards, vec![abra(), kadabra()]);
    assert_eq!(game.state.turn, 4);

    // Too much damage for the lower Stage: Knocked Out (Abra has 50 HP).
    let mut game = Game::from_state(s.clone(), 1);
    game.step(&Action::Attack(0)).unwrap();
    game.step(&theirs(Slot::Bench(0))).unwrap();
    let opp = &game.state.players[1];
    assert_eq!(opp.bench.len(), 1);
    assert_eq!(opp.bench[0].top_card(), charmander());
    assert!(opp.hand.contains(&kadabra()));
    assert!(opp.discard.contains(&abra()));
    assert_eq!(game.state.players[0].prizes.len(), 5);

    // A Pokémon shielded from effects is not offered.
    let mut shielded = s.clone();
    shielded.players[1].bench[0].markers.push(shield());
    let mut game = Game::from_state(shielded, 1);
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(game.legal_actions(), vec![theirs(Slot::Active)]);

    // Nothing evolved: nothing is asked.
    let mut basics = setup(espathra(), InPlay::new(charmander(), 0));
    basics.players[1].bench = vec![InPlay::new(froakie(), 0)];
    let mut game = Game::from_state(basics, 1);
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(game.state.turn, 4);
    assert!(to_hand(&game).is_empty());
}

#[test]
fn miraculous_shine_devolves_each_evolved_pokemon_of_theirs_into_their_hand() {
    // Espeon 30C 69 Miraculous Shine ([P][C], 0).
    let espeon = || with_energy(print("30C", "69"), &[Psychic, Psychic]);
    let s = devolve_board(espeon());
    let mut game = Game::from_state(s.clone(), 1);
    game.step(&Action::Attack(0)).unwrap();
    // No choice: both evolved Pokémon lose their top card to their hand, Active first.
    assert_eq!(
        to_hand(&game),
        vec![(1, Some(alakazam()), 0), (1, Some(kadabra()), 0)]
    );
    let opp = &game.state.players[1];
    let now = opp.active.as_ref().unwrap();
    assert_eq!(now.cards, vec![abra(), kadabra()]);
    assert_eq!((now.damage, now.poisoned, now.energy.len()), (40, false, 1));
    // The Benched Kadabra (60 damage) is Knocked Out as Abra; the Basic Charmander is left alone.
    assert_eq!(opp.bench.len(), 1);
    assert_eq!(opp.bench[0].top_card(), charmander());
    assert!(opp.discard.contains(&abra()));
    assert!(opp.hand.contains(&alakazam()) && opp.hand.contains(&kadabra()));
    assert_eq!(game.state.players[0].prizes.len(), 5);
    // Not shuffled into the deck.
    assert!(logged(&game, EventKind::Shuffle).is_empty());

    // A Pokémon shielded from effects keeps its stack.
    let mut shielded = s;
    shielded.players[1].bench[0].markers.push(shield());
    let mut game = Game::from_state(shielded, 1);
    game.step(&Action::Attack(0)).unwrap();
    let opp = &game.state.players[1];
    assert_eq!(opp.bench[0].cards, vec![abra(), kadabra()]);
    assert_eq!(opp.active.as_ref().unwrap().cards.len(), 2);
    assert_eq!(to_hand(&game), vec![(1, Some(alakazam()), 0)]);

    // Nothing evolved: nothing happens.
    let mut game = Game::from_state(setup(espeon(), InPlay::new(charmander(), 0)), 1);
    game.step(&Action::Attack(0)).unwrap();
    assert!(to_hand(&game).is_empty());
    assert_eq!(game.state.turn, 4);
}

#[test]
fn archeops_is_not_offered_without_an_evolved_opposing_pokemon() {
    let mut s = setup(InPlay::new(archeops(), 1), InPlay::new(charmander(), 0));
    s.players[1].bench = vec![InPlay::new(froakie(), 0)];
    assert!(!can_use(&Game::from_state(s.clone(), 1), Slot::Active));
    s.players[1].bench = vec![evolved(&[charmander(), print("PFL", "12")], &[])];
    assert!(can_use(&Game::from_state(s, 1), Slot::Active));
}

#[test]
fn rare_candy_is_not_playable_under_a_pokemon_with_a_potent_glare() {
    // Team Rocket's Arbok: no Pokémon with an Ability (Alakazam's Psychic Draw) from the hand.
    let mut s = board(abra());
    s.players[0].hand = vec![rare_candy(), alakazam()];
    assert!(can_play(&Game::from_state(s.clone(), 1), rare_candy()));
    let mut locked = s.clone();
    locked.players[1].active = Some(InPlay::new(print("DRI", "113"), 0));
    assert!(!can_play(&Game::from_state(locked, 1), rare_candy()));
    // On the Bench it does nothing.
    s.players[1].bench = vec![InPlay::new(print("DRI", "113"), 0)];
    assert!(can_play(&Game::from_state(s, 1), rare_candy()));
}

#[test]
fn evolving_forgets_the_attacks_used_during_the_last_turn() {
    // An evolved Pokémon is a new Pokémon: what the Koffing used (Pervasive Gas in turn 1, set by
    // hand) does not count for the Weezing it becomes.
    let mut mon = with_energy(koffing(), &[Darkness, Darkness]);
    mon.used_attacks = vec![(1, "Pervasive Gas")];
    let mut s = setup(mon, InPlay::new(dragapult(), 0));
    s.players[0].hand = vec![weezing()];
    let mut game = Game::from_state(s, 1);
    let evolve = Action::Evolve {
        card: weezing(),
        target: Slot::Active,
    };
    game.step(&evolve).unwrap();
    let now = game.state.players[0].active.as_ref().unwrap();
    assert!(now.used_attacks.is_empty());
    game.step(&Action::Attack(1)).unwrap();
    assert_eq!(hits(&game, 1), vec![(Some(dragapult()), 50)]);
}

#[test]
fn devolving_forgets_the_attacks_used_during_the_last_turn() {
    // My Weezing uses Pervasive Gas in turn 3; in turn 4 their Espathra SSP 95 (Mystical Eyes)
    // devolves it: the Koffing left is a new Pokémon and used no attack.
    let weezing = evolved(
        &[koffing(), weezing()],
        &[energy(Darkness), energy(Darkness)],
    );
    let espathra = with_energy(print("SSP", "95"), &[Psychic]);
    let mut game = Game::from_state(setup(weezing, espathra), 1);
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!((game.state.turn, game.state.current), (4, 1));
    game.step(&Action::Attack(0)).unwrap();
    game.step(&theirs(Slot::Active)).unwrap();
    let now = game.state.players[0].active.as_ref().unwrap();
    assert_eq!(now.cards, vec![koffing()]);
    assert!(now.used_attacks.is_empty());
}
