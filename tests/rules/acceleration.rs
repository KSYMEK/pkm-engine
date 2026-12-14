//! Energy acceleration (attack templates): attach from the deck, the discard pile or the hand.

use crate::common::*;
use pkm_engine::actions::Action;
use pkm_engine::cards::CardId;
use pkm_engine::cards::EnergyType::{
    self, Fighting, Fire, Grass, Lightning, Metal, Psychic, Water,
};
use pkm_engine::effects::PromptKind;
use pkm_engine::game::Game;
use pkm_engine::observe::{effect_prompt, token};
use pkm_engine::state::{EventKind, InPlay, Slot, State};
use pkm_engine::testing::{energy, in_main, logged, options, print};

fn mist() -> CardId {
    print("TEF", "161")
}

fn ultra_ball() -> CardId {
    print("MEG", "131")
}

/// The attacker (with `types` attached) against Mega Kangaskhan ex, a Charmander on my Bench.
fn duel(card: CardId, types: &[EnergyType]) -> State {
    let mut s = setup(with_energy(card, types), with_energy(kangaskhan(), &[]));
    s.players[0].bench = vec![InPlay::new(charmander(), 0)];
    s
}

fn go(s: State, index: u8) -> Game {
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(index)).unwrap();
    game
}

fn pick(game: &mut Game, c: CardId) {
    game.step(&Action::ChooseCard(c)).unwrap();
}

fn done(game: &mut Game) {
    game.step(&Action::Done).unwrap();
}

fn on_bench(game: &Game, i: usize) -> Vec<CardId> {
    game.state.players[0].bench[i].energy.clone()
}

fn on_active(game: &Game) -> Vec<CardId> {
    game.state.players[0]
        .active
        .as_ref()
        .unwrap()
        .energy
        .clone()
}

fn shuffles(game: &Game) -> usize {
    logged(game, EventKind::Shuffle).len()
}

fn attaches(game: &Game) -> Vec<CardId> {
    let all = logged(game, EventKind::Attach);
    all.iter().filter_map(|a| a.1).collect()
}

#[test]
fn deck_energy_attaches_in_any_way() {
    let (grass, fire, water, lightning) = (
        energy(Grass),
        energy(Fire),
        energy(Water),
        energy(Lightning),
    );
    // Teal Mask Ogerpon DRI 26 Grass Kagura: any of my Pokémon.
    let mut s = duel(print("DRI", "26"), &[Grass]);
    s.players[0].deck = vec![grass, water, grass];
    let mut game = go(s, 0);
    assert_eq!(options(&game), (vec![grass], true));
    pick(&mut game, grass);
    assert_eq!(
        game.legal_actions(),
        vec![mine(Slot::Active), mine(Slot::Bench(0))]
    );
    game.step(&mine(Slot::Bench(0))).unwrap();
    assert_eq!(on_bench(&game, 0), vec![grass]);
    assert_eq!(logged(&game, EventKind::Attach)[0].1, Some(grass));
    assert_eq!(shuffles(&game), 1);
    assert_eq!(game.state.players[0].deck.len(), 2);
    // An empty deck: nothing is asked.
    let mut s = duel(print("DRI", "26"), &[Grass]);
    s.players[0].deck = Vec::new();
    assert!(in_main(&go(s, 0)));

    // Thundurus BLK 33 Charge: this Pokémon, no slot decision.
    let mut s = duel(print("BLK", "33"), &[Lightning]);
    s.players[0].deck = vec![lightning, water];
    let mut game = go(s, 0);
    assert_eq!(options(&game), (vec![lightning], true));
    pick(&mut game, lightning);
    assert_eq!(on_active(&game), vec![energy(Lightning), lightning]);
    assert_eq!(shuffles(&game), 1);

    // Bewear SFA 53 Power Charger: any Basic Energy to this Pokémon, after 30 damage.
    let mut s = duel(print("SFA", "53"), &[Water]);
    s.players[0].deck = vec![fire, water];
    let mut game = go(s, 0);
    assert_eq!(options(&game), (sorted(vec![fire, water]), true));
    pick(&mut game, fire);
    assert_eq!(on_active(&game), vec![water, fire]);
    assert_eq!(hits(&game, 1).len(), 1);

    // Articuno JTG 32 and Cresselia PFL 39: up to 2 of one type to this Pokémon.
    for (card, t) in [(print("JTG", "32"), Water), (print("PFL", "39"), Psychic)] {
        let e = energy(t);
        let mut s = duel(card, &[t]);
        s.players[0].deck = vec![e, e, e, fire];
        let mut game = go(s, 0);
        assert_eq!(options(&game), (vec![e], true));
        pick(&mut game, e);
        assert_eq!(options(&game), (vec![e], true));
        pick(&mut game, e);
        assert_eq!(on_active(&game).len(), 3);
        assert_eq!(shuffles(&game), 1);
    }

    // Altaria SSP 134 Humming Charge: any 2 Basic Energy, in any way.
    let mut s = duel(print("SSP", "134"), &[Water]);
    s.players[0].deck = vec![fire, water, fire];
    let mut game = go(s, 0);
    assert_eq!(options(&game), (sorted(vec![fire, water]), true));
    pick(&mut game, fire);
    game.step(&mine(Slot::Active)).unwrap();
    pick(&mut game, water);
    game.step(&mine(Slot::Bench(0))).unwrap();
    assert_eq!(on_bench(&game, 0), vec![water]);
    assert_eq!(on_active(&game), vec![energy(Water), fire]);
    assert_eq!(shuffles(&game), 1);
    assert!(in_main(&game));

    // Joltik SCR 150 Jolting Charge: up to 2 Grass, then up to 2 Lightning.
    let mut s = duel(print("SCR", "150"), &[Lightning]);
    s.players[0].deck = vec![grass, grass, grass, lightning];
    let mut game = go(s, 0);
    assert_eq!(options(&game), (vec![grass], true));
    pick(&mut game, grass);
    game.step(&mine(Slot::Active)).unwrap();
    pick(&mut game, grass);
    game.step(&mine(Slot::Active)).unwrap();
    assert_eq!(options(&game), (vec![lightning], true));
    done(&mut game);
    assert_eq!(on_active(&game).len(), 3);
    assert_eq!(game.state.players[0].deck.len(), 2);
    assert_eq!(shuffles(&game), 1);

    // Boltund TEF 59 Electrifying Dash with an empty Bench: 50 damage, no search and no Shuffle.
    let mut s = duel(print("TEF", "59"), &[Lightning]);
    s.players[0].bench.clear();
    s.players[0].deck = vec![lightning, lightning];
    let game = go(s, 0);
    assert_eq!(hits(&game, 1)[0].1, 50);
    assert!(in_main(&game));
    assert_eq!(shuffles(&game), 0);
    assert_eq!(game.state.players[0].deck.len(), 2);

    // Cinderace MEG 28 Turbo Flare: up to 3 Basic Energy to my Benched Pokémon.
    let mut s = duel(print("MEG", "28"), &[Fire]);
    s.players[0].deck = vec![fire, water];
    let mut game = go(s, 0);
    pick(&mut game, water);
    assert_eq!(game.legal_actions(), vec![mine(Slot::Bench(0))]);
    game.step(&mine(Slot::Bench(0))).unwrap();
    assert_eq!(on_bench(&game, 0), vec![water]);
}

fn sorted(mut cards: Vec<CardId>) -> Vec<CardId> {
    cards.sort();
    cards
}

#[test]
fn deck_attach_decision_hides_the_deck() {
    let (grass, water) = (energy(Grass), energy(Water));
    let deck = vec![grass, water, grass];
    let mut s = duel(print("DRI", "26"), &[Grass]);
    s.players[0].deck = deck.clone();
    let mut game = go(s, 0);
    let (mine_obs, theirs_obs) = (game.observe(0), game.observe(1));
    let mut seen: Vec<i32> = deck.iter().map(|&c| token(c)).collect();
    seen.sort();
    assert_eq!(mine_obs.deck_cards[..3], seen[..]);
    assert!(mine_obs.deck_cards[3..].iter().all(|&t| t == 0));
    assert!(theirs_obs.deck_cards.iter().all(|&t| t == 0));
    assert!(mine_obs.choices.iter().any(|&t| t != 0));
    assert!(theirs_obs.choices.iter().all(|&t| t == 0));
    // The same prompt kind (Search) for both.
    assert_eq!(mine_obs.decision[2], 3);
    assert_eq!(theirs_obs.decision[2], 3);
    // The card pick leaks nothing; the Attach event after the slot is in both logs.
    pick(&mut game, grass);
    assert!(game.observe(1).choices.iter().all(|&t| t == 0));
    game.step(&mine(Slot::Active)).unwrap();
    let attach = EventKind::Attach as i32 + 1;
    for p in [0, 1] {
        let obs = game.observe(p);
        let rows: Vec<_> = obs.events.iter().filter(|r| r[0] == attach).collect();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0][2], token(grass));
    }

    // No Grass in the deck: the decision still opens, with only Done.
    let mut s = duel(print("DRI", "26"), &[Grass]);
    s.players[0].deck = vec![water, water];
    let game = go(s, 0);
    assert_eq!(game.legal_actions(), vec![Action::Done]);
    assert!(game.observe(0).deck_cards.iter().any(|&t| t != 0));
    assert!(game.observe(1).deck_cards.iter().all(|&t| t == 0));
}

#[test]
fn deck_energy_to_one_benched_pokemon() {
    let (psychic, fire, water) = (energy(Psychic), energy(Fire), energy(Water));
    // Smoochum SSP 75 Delightful Kiss: up to 2 found, all to one Benched Pokémon.
    let mut s = setup(
        with_energy(print("SSP", "75"), &[]),
        with_energy(kangaskhan(), &[]),
    );
    s.players[0].bench = vec![InPlay::new(charmander(), 0), InPlay::new(froakie(), 0)];
    s.players[0].deck = vec![psychic, psychic, psychic];
    let mut game = go(s.clone(), 0);
    assert_eq!(options(&game), (vec![psychic], true));
    pick(&mut game, psychic);
    pick(&mut game, psychic);
    assert_eq!(
        game.legal_actions(),
        vec![mine(Slot::Bench(0)), mine(Slot::Bench(1))]
    );
    game.step(&mine(Slot::Bench(1))).unwrap();
    assert_eq!(on_bench(&game, 1), vec![psychic, psychic]);
    assert_eq!(attaches(&game), vec![psychic, psychic]);
    assert_eq!(shuffles(&game), 1);
    assert_eq!(game.state.players[0].deck.len(), 1);
    // An empty Bench: no decision, no Shuffle event, the deck order is unchanged.
    s.players[0].bench.clear();
    s.players[0].deck = vec![psychic, fire, psychic];
    let game = go(s, 0);
    assert!(in_main(&game));
    assert_eq!(shuffles(&game), 0);
    assert_eq!(game.state.players[0].deck, vec![psychic, fire, psychic]);

    // Flareon ex PRE 146 Burning Charge: 2 Basic Energy found, one Pokémon of mine gets both.
    let mut s = duel(print("PRE", "146"), &[Fire, Fire]);
    s.players[0].deck = vec![fire, water, mist()];
    let mut game = go(s, 0);
    assert_eq!(options(&game), (sorted(vec![fire, water]), true));
    pick(&mut game, fire);
    pick(&mut game, water);
    assert_eq!(
        game.legal_actions(),
        vec![mine(Slot::Active), mine(Slot::Bench(0))]
    );
    game.step(&mine(Slot::Bench(0))).unwrap();
    assert_eq!(on_bench(&game, 0), vec![fire, water]);
    assert_eq!(shuffles(&game), 1);

    // Azurill DLR 115: any Energy card to a Benched Pokémon; none on the Bench means no search.
    let mut s = duel(print("DLR", "115"), &[]);
    s.players[0].deck = vec![mist(), water];
    let mut game = go(s.clone(), 0);
    assert_eq!(options(&game), (sorted(vec![mist(), water]), true));
    pick(&mut game, mist());
    assert_eq!(game.legal_actions(), vec![mine(Slot::Bench(0))]);
    game.step(&mine(Slot::Bench(0))).unwrap();
    assert_eq!(on_bench(&game, 0), vec![mist()]);
    assert_eq!(shuffles(&game), 1);
    s.players[0].bench.clear();
    let game = go(s, 0);
    assert!(in_main(&game));
    assert_eq!(shuffles(&game), 0);
    assert_eq!(game.state.players[0].deck, vec![mist(), water]);
}

#[test]
fn discard_and_hand_energy_attaches() {
    let (f, water, fire, grass, psychic) = (
        energy(Fighting),
        energy(Water),
        energy(Fire),
        energy(Grass),
        energy(Psychic),
    );
    // Mega Lucario ex MEG 77 Aura Jab vs Dragapult ex: 130 damage, then up to 3 to the Bench.
    // An attack's "up to" may attach none (Rulings Compendium #2304): `Done` from the start.
    let mut s = setup(
        with_energy(print("MEG", "77"), &[Fighting]),
        with_energy(dragapult(), &[]),
    );
    s.players[0].bench = vec![InPlay::new(charmander(), 0), InPlay::new(froakie(), 0)];
    s.players[0].discard = vec![f; 4];
    let mut none = go(s.clone(), 0);
    assert_eq!(options(&none), (vec![f], true));
    done(&mut none);
    assert!(in_main(&none));
    assert_eq!(none.state.players[0].discard, vec![f; 4]);
    assert!(attaches(&none).is_empty());
    let mut game = go(s, 0);
    assert_eq!(hits(&game, 1)[0].1, 130);
    pick(&mut game, f);
    assert_eq!(
        game.legal_actions(),
        vec![mine(Slot::Bench(0)), mine(Slot::Bench(1))]
    );
    game.step(&mine(Slot::Bench(0))).unwrap();
    assert_eq!(options(&game), (vec![f], true));
    pick(&mut game, f);
    game.step(&mine(Slot::Bench(1))).unwrap();
    pick(&mut game, f);
    game.step(&mine(Slot::Bench(1))).unwrap();
    assert!(in_main(&game));
    assert_eq!(on_bench(&game, 0), vec![f]);
    assert_eq!(on_bench(&game, 1), vec![f, f]);
    assert_eq!(game.state.players[0].discard, vec![f]);
    assert_eq!(attaches(&game), vec![f, f, f]);

    // Registeel ex ASC 145 Regi Charge: 2 at most, all on my Active, no slot decision.
    let metal = energy(Metal);
    let mut s = duel(print("ASC", "145"), &[Metal]);
    s.players[0].discard = vec![metal; 3];
    let mut game = go(s, 0);
    assert_eq!(options(&game), (vec![metal], true));
    pick(&mut game, metal);
    assert_eq!(options(&game), (vec![metal], true));
    pick(&mut game, metal);
    assert!(in_main(&game));
    assert_eq!(on_active(&game).len(), 3);
    assert_eq!(game.state.players[0].discard, vec![metal]);

    // Varoom TWM 124: one Metal Energy; an empty discard pile asks nothing.
    let mut s = duel(print("TWM", "124"), &[Metal]);
    s.players[0].discard = vec![metal];
    let mut game = go(s, 0);
    pick(&mut game, metal);
    assert_eq!(on_active(&game), vec![metal, metal]);
    assert!(in_main(&game));
    let s = duel(print("TWM", "124"), &[Metal]);
    assert!(in_main(&go(s, 0)));

    // Landorus SSP 110 Fist of Focus: any Energy card (Mist Energy too).
    let mut s = duel(print("SSP", "110"), &[Fighting]);
    s.players[0].discard = vec![mist()];
    let mut game = go(s, 0);
    assert!(hits(&game, 1).len() == 1);
    assert_eq!(options(&game), (vec![mist()], false));
    pick(&mut game, mist());
    assert_eq!(on_active(&game), vec![f, mist()]);
    // Team Rocket's Energy goes only onto a Team Rocket's Pokémon: not offered for Landorus.
    let rocket = print("DRI", "182");
    let mut s = duel(print("SSP", "110"), &[Fighting]);
    s.players[0].discard = vec![rocket, mist()];
    let game = go(s.clone(), 0);
    assert_eq!(options(&game), (vec![mist()], false));
    s.players[0].discard = vec![rocket];
    let game = go(s, 0);
    assert!(in_main(&game));

    // Furfrou SFA 51: a Basic Energy to a Benched Pokémon; an empty Bench asks nothing.
    let mut s = duel(print("SFA", "51"), &[Water]);
    s.players[0].discard = vec![water];
    let mut game = go(s.clone(), 0);
    pick(&mut game, water);
    game.step(&mine(Slot::Bench(0))).unwrap();
    assert_eq!(on_bench(&game, 0), vec![water]);
    s.players[0].bench.clear();
    let game = go(s, 0);
    assert!(in_main(&game));
    assert_eq!(game.state.players[0].discard, vec![water]);

    // Oricorio SSP 26 Energy Assist: the Benched Pokémon first, then up to 2 cards onto it.
    let mut s = duel(print("SSP", "26"), &[Fire]);
    s.players[0].bench.push(InPlay::new(froakie(), 0));
    s.players[0].discard = vec![water, fire, water];
    let mut game = go(s, 0);
    assert_eq!(
        game.legal_actions(),
        vec![mine(Slot::Bench(0)), mine(Slot::Bench(1))]
    );
    game.step(&mine(Slot::Bench(1))).unwrap();
    assert_eq!(options(&game), (sorted(vec![water, fire]), true));
    pick(&mut game, water);
    assert_eq!(options(&game), (sorted(vec![water, fire]), true));
    pick(&mut game, fire);
    assert!(in_main(&game));
    assert_eq!(on_bench(&game, 1), vec![water, fire]);

    // Morpeko TWM 72 Pick and Stick: up to 2, in any way, from the discard pile.
    let mut s = duel(print("TWM", "72"), &[Lightning]);
    s.players[0].discard = vec![water, fire];
    let mut game = go(s, 0);
    pick(&mut game, water);
    game.step(&mine(Slot::Bench(0))).unwrap();
    pick(&mut game, fire);
    game.step(&mine(Slot::Active)).unwrap();
    assert_eq!(on_bench(&game, 0), vec![water]);
    assert!(in_main(&game));

    // Tornadus WHT 78 Wrapped in Wind: only a Basic Energy card of the hand, on this Pokémon.
    let mut s = duel(print("WHT", "78"), &[Water]);
    s.players[0].hand = vec![water, ultra_ball()];
    let mut game = go(s, 0);
    assert_eq!(game.legal_actions(), vec![Action::ChooseCard(water)]);
    pick(&mut game, water);
    assert_eq!(on_active(&game), vec![water, water]);
    assert_eq!(game.state.players[0].hand, vec![ultra_ball()]);

    // Chansey TWM 187: a Pokémon first, then the card.
    let mut s = duel(print("TWM", "187"), &[Water]);
    s.players[0].hand = vec![fire];
    let mut game = go(s, 0);
    assert_eq!(
        game.legal_actions(),
        vec![mine(Slot::Active), mine(Slot::Bench(0))]
    );
    game.step(&mine(Slot::Bench(0))).unwrap();
    pick(&mut game, fire);
    assert_eq!(on_bench(&game, 0), vec![fire]);

    // Mesprit SSP 204 Full Heart: 2 at most, in any way.
    let mut s = duel(print("SSP", "204"), &[Psychic]);
    s.players[0].hand = vec![psychic; 3];
    let mut game = go(s, 0);
    assert_eq!(options(&game), (vec![psychic], true));
    pick(&mut game, psychic);
    game.step(&mine(Slot::Bench(0))).unwrap();
    assert_eq!(options(&game), (vec![psychic], true));
    pick(&mut game, psychic);
    game.step(&mine(Slot::Active)).unwrap();
    assert!(in_main(&game));
    assert_eq!(game.state.players[0].hand, vec![psychic]);

    // Pikachu ex 30C 150 Zip-Zap Frenzy: Done is offered from the start.
    let mut s = duel(print("30C", "150"), &[Lightning]);
    s.players[0].hand = vec![fire, water, grass, ultra_ball()];
    let mut game = go(s, 0);
    assert_eq!(options(&game), (sorted(vec![fire, water, grass]), true));
    pick(&mut game, fire);
    game.step(&mine(Slot::Active)).unwrap();
    done(&mut game);
    assert_eq!(game.state.players[0].hand.len(), 3);
    assert!(in_main(&game));

    // Mewtwo 30C 63 Empower: up to 2 to one of my Pokémon (the Pokémon first).
    let mut s = duel(print("30C", "63"), &[Psychic]);
    s.players[0].discard = vec![water, fire];
    let mut game = go(s, 0);
    game.step(&mine(Slot::Bench(0))).unwrap();
    pick(&mut game, water);
    pick(&mut game, fire);
    assert_eq!(on_bench(&game, 0), vec![water, fire]);
}

#[test]
fn top_cards_energy_and_energy_moves() {
    let (water, fire, lightning, filler) =
        (energy(Water), energy(Fire), energy(Lightning), froakie());
    // Lapras ex SCR 158 Larimar Rain: the top 20 of a 25-card deck hold 3 Energy cards.
    let mut deck = vec![filler; 5];
    deck.extend(vec![filler; 17]);
    deck.extend([water, fire, lightning]);
    let mut s = duel(print("SCR", "158"), &[Water, Psychic, Metal]);
    s.players[0].deck = deck;
    let mut game = go(s, 1);
    let reveal = EventKind::Reveal as i32 + 1;
    let revealed = |g: &Game, p: usize| {
        g.observe(p)
            .events
            .iter()
            .filter(|r| r[0] == reveal)
            .count()
    };
    assert_eq!(revealed(&game, 0), 20);
    assert_eq!(revealed(&game, 1), 0);
    assert_eq!(options(&game), (sorted(vec![water, fire, lightning]), true));
    pick(&mut game, fire);
    game.step(&mine(Slot::Bench(0))).unwrap();
    pick(&mut game, water);
    game.step(&mine(Slot::Active)).unwrap();
    done(&mut game);
    assert!(in_main(&game));
    assert_eq!(game.state.players[0].deck.len(), 23);
    assert_eq!(shuffles(&game), 1);
    assert_eq!(on_bench(&game, 0), vec![fire]);

    // Tornadus WHT 78 Hurricane (index 1) with [water, fire, Mist Energy]: Basic Energy only.
    let mut s = duel(print("WHT", "78"), &[]);
    s.players[0].active.as_mut().unwrap().energy = vec![water, fire, mist()];
    let mut game = go(s, 1);
    assert_eq!(hits(&game, 1)[0].1, 100);
    assert_eq!(game.legal_actions().len(), 2);
    assert_eq!(options(&game), (sorted(vec![fire, water]), false));
    pick(&mut game, fire);
    assert_eq!(game.legal_actions(), vec![mine(Slot::Bench(0))]);
    game.step(&mine(Slot::Bench(0))).unwrap();
    assert_eq!(on_bench(&game, 0), vec![fire]);
    assert_eq!(on_active(&game), vec![water, mist()]);

    // Frosmoth ASC 53 Cold Cyclone: a Water Energy to a Benched Pokémon.
    let mut s = duel(print("ASC", "53"), &[]);
    s.players[0].active.as_mut().unwrap().energy = vec![water, water, fire];
    let mut game = go(s, 0);
    assert_eq!(options(&game), (vec![water], false));
    pick(&mut game, water);
    game.step(&mine(Slot::Bench(0))).unwrap();
    assert_eq!(on_bench(&game, 0), vec![water]);
    assert_eq!(on_active(&game), vec![water, fire]);
}

#[test]
fn attach_any_prompts_and_hand_attaches_reveal_late() {
    let (water, fire, psychic) = (energy(Water), energy(Fire), energy(Psychic));
    // This shape (Articuno JTG 32, up to 2): a card per attachment, no Pokémon step.
    let mut s = duel(print("JTG", "32"), &[Water]);
    s.players[0].deck = vec![water, water];
    let mut game = go(s, 0);
    let p = effect_prompt(&game.state).unwrap();
    assert_eq!((p.count, p.max), (0, 2));
    pick(&mut game, water);
    let p = effect_prompt(&game.state).unwrap();
    assert_eq!((p.count, p.max), (1, 2));
    // The slot-asking shape (Altaria SSP 134, 2 at most): a card, then its Pokémon.
    let mut s = duel(print("SSP", "134"), &[Water]);
    s.players[0].deck = vec![fire, water];
    let mut game = go(s, 0);
    let p = effect_prompt(&game.state).unwrap();
    assert_eq!((p.count, p.max), (0, 4));
    pick(&mut game, fire);
    let p = effect_prompt(&game.state).unwrap();
    assert_eq!((p.count, p.max), (1, 4));
    game.step(&mine(Slot::Active)).unwrap();
    let p = effect_prompt(&game.state).unwrap();
    assert_eq!((p.count, p.max), (2, 4));

    // A hand attach (Mesprit SSP 204) shows the opponent nothing until the Attach event.
    let mut s = duel(print("SSP", "204"), &[Psychic]);
    s.players[0].hand = vec![psychic; 2];
    let mut game = go(s, 0);
    let attach = EventKind::Attach as i32 + 1;
    let rows = |g: &Game| {
        g.observe(1)
            .events
            .iter()
            .filter(|r| r[0] == attach)
            .count()
    };
    assert!(game.observe(1).choices.iter().all(|&t| t == 0));
    pick(&mut game, psychic);
    assert!(game.observe(1).choices.iter().all(|&t| t == 0));
    assert_eq!(rows(&game), 0);
    game.step(&mine(Slot::Bench(0))).unwrap();
    assert_eq!(rows(&game), 1);

    // Pikachu ex 30C 150 with no Basic Energy in hand: no decision.
    let mut s = duel(print("30C", "150"), &[Lightning]);
    s.players[0].hand = vec![ultra_ball()];
    let game = go(s, 0);
    assert!(effect_prompt(&game.state).is_none());
    assert!(in_main(&game));
}

#[test]
fn return_charge_attaches_up_to_two_lightning_then_switches() {
    // Kilowattrel ex SSP 68: up to 2 Basic Lightning Energy from the hand on this Pokémon, then
    // the switch (the attach comes first, so it is still the Active Spot).
    let (lightning, kilowattrel) = (energy(Lightning), print("SSP", "68"));
    let mut s = duel(kilowattrel, &[Lightning]);
    s.players[0].hand = vec![lightning, energy(Fire), lightning, lightning];
    let mut game = go(s.clone(), 0);
    assert_eq!(options(&game), (vec![lightning], true));
    pick(&mut game, lightning);
    pick(&mut game, lightning);
    assert_eq!(game.legal_actions(), vec![mine(Slot::Bench(0))]);
    game.step(&mine(Slot::Bench(0))).unwrap();
    assert_eq!(attaches(&game), vec![lightning, lightning]);
    assert_eq!(on_bench(&game, 0), vec![lightning; 3]);
    assert_eq!(game.state.players[0].hand, vec![energy(Fire), lightning]);
    assert!(on_active(&game).is_empty());
    assert_eq!(game.state.turn, 4);

    // Done takes fewer (here none); the switch still happens.
    let mut game = go(s.clone(), 0);
    done(&mut game);
    game.step(&mine(Slot::Bench(0))).unwrap();
    assert_eq!(on_bench(&game, 0), vec![lightning]);
    assert_eq!(game.state.players[0].hand.len(), 4);

    // No Lightning Energy in the hand: only the switch is asked.
    s.players[0].hand = vec![energy(Fire)];
    let mut game = go(s.clone(), 0);
    assert_eq!(game.legal_actions(), vec![mine(Slot::Bench(0))]);
    game.step(&mine(Slot::Bench(0))).unwrap();
    assert_eq!(game.state.players[0].hand, vec![energy(Fire)]);

    // No Benched Pokémon: nothing is attached either.
    s.players[0].hand = vec![lightning];
    s.players[0].bench.clear();
    let game = go(s, 0);
    assert_eq!(game.state.players[0].hand, vec![lightning]);
    assert_eq!(on_active(&game), vec![lightning]);
    assert_eq!(game.state.turn, 4);
}

#[test]
fn crescendo_wave_attaches_water_from_the_hand_before_counting() {
    // Gorebyss DRI 56: before the damage, any number of Basic Water Energy from my hand go on it;
    // then 30 per Water Energy attached. 1 + 2 attached = 90; Fire is not offered.
    let (w, fire) = (energy(Water), energy(Fire));
    let mut s = duel(print("DRI", "56"), &[Water]);
    s.players[0].hand = vec![w, fire, w, w];
    let mut game = go(s.clone(), 0);
    assert_eq!(options(&game), (vec![w], true));
    pick(&mut game, w);
    pick(&mut game, w);
    done(&mut game);
    assert_eq!(on_active(&game), vec![w; 3]);
    assert_eq!(game.state.players[0].hand, vec![fire, w]);
    assert_eq!(attaches(&game), vec![w, w]);
    assert_eq!(hits(&game, 1), vec![(Some(kangaskhan()), 90)]);
    // Done at once: only the Energy already there counts.
    let mut game = go(s.clone(), 0);
    done(&mut game);
    assert_eq!(hits(&game, 1), vec![(Some(kangaskhan()), 30)]);
    assert_eq!(game.state.players[0].hand.len(), 4);
    // No Basic Water Energy in the hand: nothing is asked.
    s.players[0].hand = vec![fire];
    let game = go(s, 0);
    assert_eq!(hits(&game, 1), vec![(Some(kangaskhan()), 30)]);
    assert_eq!(game.state.players[0].hand, vec![fire]);
}

#[test]
fn zip_zap_frenzy_attaches_any_number_of_basic_energy() {
    // Pikachu ex 30C 54: any number of Basic Energy from my hand onto my Pokémon; the prompt has
    // no cap ("any number").
    let (lightning, fire) = (energy(Lightning), energy(Fire));
    let mut s = duel(print("30C", "54"), &[Lightning]);
    s.players[0].hand = vec![lightning, fire];
    let mut game = go(s, 0);
    assert_eq!(options(&game), (vec![fire, lightning], true));
    assert_eq!(effect_prompt(&game.state).unwrap().max, u8::MAX);
    pick(&mut game, fire);
    game.step(&mine(Slot::Bench(0))).unwrap();
    pick(&mut game, lightning);
    game.step(&mine(Slot::Active)).unwrap();
    assert!(game.state.players[0].hand.is_empty());
    assert_eq!(on_active(&game), vec![lightning; 2]);
    assert_eq!(game.state.players[0].bench[0].energy, vec![fire]);
}

#[test]
fn peak_acceleration_attaches_basic_energy_to_future_pokemon() {
    let (fire, water) = (energy(Fire), energy(Water));
    // Miraidon TEF 121 (Future, 40 damage) with a Charmander and an Iron Leaves ex TEF 25
    // (Future) on the Bench: any 2 Basic Energy, but only to the Future Pokémon.
    let mut s = duel(print("TEF", "121"), &[Lightning]);
    s.players[0].bench = vec![
        InPlay::new(charmander(), 0),
        InPlay::new(print("TEF", "25"), 0),
    ];
    s.players[0].deck = vec![fire, ultra_ball(), water, fire];
    let mut game = go(s.clone(), 0);
    assert_eq!(hits(&game, 1)[0].1, 40);
    assert_eq!(options(&game), (sorted(vec![fire, water]), true));
    pick(&mut game, fire);
    assert_eq!(
        game.legal_actions(),
        vec![mine(Slot::Active), mine(Slot::Bench(1))]
    );
    game.step(&mine(Slot::Bench(1))).unwrap();
    pick(&mut game, water);
    game.step(&mine(Slot::Active)).unwrap();
    assert_eq!(on_bench(&game, 1), vec![fire]);
    assert!(on_bench(&game, 0).is_empty());
    assert_eq!(on_active(&game), vec![energy(Lightning), water]);
    assert_eq!(shuffles(&game), 1);
    assert_eq!(game.state.players[0].deck.len(), 2);
    assert!(in_main(&game));

    // Done after the first card; an empty deck asks nothing.
    let mut game = go(s.clone(), 0);
    pick(&mut game, water);
    game.step(&mine(Slot::Active)).unwrap();
    done(&mut game);
    assert_eq!(on_active(&game), vec![energy(Lightning), water]);
    assert_eq!(attaches(&game), vec![water]);
    s.players[0].deck = Vec::new();
    assert!(in_main(&go(s, 0)));
}

#[test]
fn prism_charge_attaches_different_basic_energy_to_tera_pokemon() {
    let (fire, water, grass) = (energy(Fire), energy(Water), energy(Grass));
    // Terapagos SSP 161 is not a Tera Pokémon itself; Dragapult ex (Tera) and Charmander are on
    // the Bench: only Dragapult ex may get them. 3 Basic Energy cards of different types.
    let mut s = duel(print("SSP", "161"), &[Water]);
    s.players[0].bench = vec![InPlay::new(charmander(), 0), InPlay::new(dragapult(), 0)];
    s.players[0].deck = vec![fire, grass, fire, water, ultra_ball(), grass];
    let mut game = go(s.clone(), 0);
    assert_eq!(options(&game), (sorted(vec![fire, grass, water]), true));
    pick(&mut game, fire);
    // A different type each time.
    assert_eq!(options(&game), (sorted(vec![grass, water]), true));
    pick(&mut game, grass);
    pick(&mut game, water);
    // The cards are held; each goes to a Tera Pokémon.
    for _ in 0..3 {
        let cards = options(&game).0;
        pick(&mut game, cards[0]);
        assert_eq!(game.legal_actions(), vec![mine(Slot::Bench(1))]);
        game.step(&mine(Slot::Bench(1))).unwrap();
    }
    assert_eq!(on_bench(&game, 1).len(), 3);
    assert!(on_bench(&game, 0).is_empty());
    assert_eq!(on_active(&game), vec![energy(Water)]);
    assert_eq!(shuffles(&game), 1);
    assert_eq!(game.state.players[0].deck.len(), 3);
    assert!(in_main(&game));

    // Done after one card: only that card is attached; the deck is still shuffled.
    let mut game = go(s.clone(), 0);
    pick(&mut game, fire);
    done(&mut game);
    pick(&mut game, fire);
    game.step(&mine(Slot::Bench(1))).unwrap();
    assert_eq!(on_bench(&game, 1), vec![fire]);
    assert_eq!(shuffles(&game), 1);
    assert_eq!(game.state.players[0].deck.len(), 5);

    // No Tera Pokémon in play: nothing is searched and the deck is not shuffled.
    s.players[0].bench = vec![InPlay::new(charmander(), 0)];
    let game = go(s, 0);
    assert!(in_main(&game));
    assert_eq!(shuffles(&game), 0);
    assert_eq!(game.state.players[0].deck.len(), 6);
}

// ---- Abilities that attach or move Energy ----

fn en(t: EnergyType) -> CardId {
    energy(t)
}

#[test]
fn emboar_attaches_fire_energy_from_hand_as_often_as_you_like() {
    let emboar = print("WHT", "13");
    let mut s = ability_base();
    s.players[0].active = Some(InPlay::new(emboar, 0));
    s.players[0].bench = vec![InPlay::new(froakie(), 0)];
    s.players[0].hand = vec![en(Fire), en(Fire), en(Water)];
    let mut game = Game::from_state(s.clone(), 1);
    for n in 1..=2 {
        assert!(can_use(&game, Slot::Active));
        game.step(&use_ability(Slot::Active)).unwrap();
        // Any of my Pokémon, then only the Basic Fire Energy.
        assert_eq!(
            game.legal_actions(),
            vec![mine(Slot::Active), mine(Slot::Bench(0))]
        );
        game.step(&mine(Slot::Bench(0))).unwrap();
        assert_eq!(game.legal_actions(), vec![Action::ChooseCard(en(Fire))]);
        game.step(&Action::ChooseCard(en(Fire))).unwrap();
        assert!(in_main(&game));
        assert_eq!(on_bench(&game, 0), vec![en(Fire); n]);
    }
    // Not the turn's attachment; no Basic Fire Energy left in the hand: not offered.
    assert!(!game.state.flags.energy_attached);
    assert_eq!(game.state.players[0].hand, vec![en(Water)]);
    assert!(!can_use(&game, Slot::Active));
    // Basic Water only: not offered.
    s.players[0].hand = vec![en(Water)];
    assert!(!can_use(&Game::from_state(s, 1), Slot::Active));
}

#[test]
fn dewgong_moves_water_energy_from_bench_to_active() {
    let dewgong = print("POR", "19");
    let mut s = ability_base();
    s.players[0].active = Some(InPlay::new(charmander(), 0));
    let mut holder = InPlay::new(froakie(), 0);
    holder.energy = vec![en(Water), en(Fire), en(Water)];
    s.players[0].bench = vec![InPlay::new(dewgong, 0), holder];
    let mut game = Game::from_state(s.clone(), 1);
    for n in 1..=2 {
        assert!(can_use(&game, Slot::Bench(0)));
        game.step(&use_ability(Slot::Bench(0))).unwrap();
        // Only a Benched Pokémon with a Water Energy.
        assert_eq!(game.legal_actions(), vec![mine(Slot::Bench(1))]);
        game.step(&mine(Slot::Bench(1))).unwrap();
        assert_eq!(game.legal_actions(), vec![Action::ChooseCard(en(Water))]);
        game.step(&Action::ChooseCard(en(Water))).unwrap();
        game.step(&mine(Slot::Active)).unwrap();
        assert!(in_main(&game));
        assert_eq!(on_active(&game), vec![en(Water); n]);
    }
    // Only the Fire is left on the Bench: not offered.
    assert_eq!(on_bench(&game, 1), vec![en(Fire)]);
    assert!(!can_use(&game, Slot::Bench(0)));
    // No Energy on the Bench at all.
    s.players[0].bench[1].energy.clear();
    assert!(!can_use(&Game::from_state(s, 1), Slot::Bench(0)));
}

#[test]
fn azumarill_moves_energy_to_itself_as_often_as_you_like() {
    let azumarill = print("ASC", "84");
    let mut s = ability_base();
    s.players[0].active = Some(InPlay::new(azumarill, 0));
    let mut other = InPlay::new(froakie(), 0);
    other.energy = vec![en(Water), en(Fire)];
    s.players[0].bench = vec![other];
    let mut game = Game::from_state(s, 1);
    for n in 1..=2 {
        assert!(can_use(&game, Slot::Active));
        game.step(&use_ability(Slot::Active)).unwrap();
        game.step(&mine(Slot::Bench(0))).unwrap();
        assert_eq!(game.legal_actions().len(), 3 - n);
        let card = match game.legal_actions()[0] {
            Action::ChooseCard(c) => c,
            ref other => panic!("unexpected {other:?}"),
        };
        game.step(&Action::ChooseCard(card)).unwrap();
        game.step(&mine(Slot::Active)).unwrap();
        assert!(in_main(&game));
        assert_eq!(on_active(&game).len(), n);
        assert_eq!(on_bench(&game, 0).len(), 2 - n);
    }
    // Only Azumarill itself holds Energy now: not offered.
    assert_eq!(attaches(&game).len(), 2);
    assert_eq!(on_active(&game).len(), 2);
    assert!(!can_use(&game, Slot::Active));
    // Azumarill on the Bench, Energy on the Active: offered and it works.
    let mut s = ability_base();
    s.players[0].active = Some(with_energy(charmander(), &[Water]));
    s.players[0].bench = vec![InPlay::new(azumarill, 0)];
    let mut game = Game::from_state(s, 1);
    assert!(can_use(&game, Slot::Bench(0)));
    game.step(&use_ability(Slot::Bench(0))).unwrap();
    game.step(&mine(Slot::Active)).unwrap();
    game.step(&Action::ChooseCard(en(Water))).unwrap();
    game.step(&mine(Slot::Bench(0))).unwrap();
    assert_eq!(on_bench(&game, 0), vec![en(Water)]);
    assert!(on_active(&game).is_empty());
    assert!(!can_use(&game, Slot::Bench(0)));
}

#[test]
fn komala_attaches_energy_to_active_larrys_pokemon() {
    let komala = print("ASC", "175");
    let mut s = ability_base();
    s.players[0].active = Some(InPlay::new(komala, 0));
    s.players[0].bench = vec![InPlay::new(komala, 0)];
    s.players[0].hand = vec![en(Fire), en(Water)];
    let mut game = Game::from_state(s.clone(), 1);
    // The Active one is not on the Bench.
    assert!(!can_use(&game, Slot::Active));
    assert!(can_use(&game, Slot::Bench(0)));
    game.step(&use_ability(Slot::Bench(0))).unwrap();
    assert_eq!(game.legal_actions(), vec![mine(Slot::Active)]);
    game.step(&mine(Slot::Active)).unwrap();
    assert_eq!(options(&game), (sorted(vec![en(Fire), en(Water)]), false));
    game.step(&Action::ChooseCard(en(Fire))).unwrap();
    assert!(in_main(&game));
    assert_eq!(on_active(&game), vec![en(Fire)]);
    assert_eq!(game.state.players[0].hand, vec![en(Water)]);
    assert!(!game.state.flags.energy_attached);
    assert!(!can_use(&game, Slot::Bench(0)));
    // The Active Pokémon is not a Larry's Pokémon, or the hand has no Energy: not offered.
    s.players[0].active = Some(InPlay::new(charmander(), 0));
    assert!(!can_use(&Game::from_state(s.clone(), 1), Slot::Bench(0)));
    s.players[0].active = Some(InPlay::new(komala, 0));
    s.players[0].hand = vec![ultra_ball()];
    assert!(!can_use(&Game::from_state(s.clone(), 1), Slot::Bench(0)));
    // Team Rocket's Energy goes only onto a Team Rocket's Pokémon: not offered for Komala.
    let rocket = print("DRI", "182");
    s.players[0].hand = vec![rocket, en(Fire)];
    let mut game = Game::from_state(s.clone(), 1);
    game.step(&use_ability(Slot::Bench(0))).unwrap();
    game.step(&mine(Slot::Active)).unwrap();
    assert_eq!(options(&game), (vec![en(Fire)], false));
    game.step(&Action::ChooseCard(en(Fire))).unwrap();
    assert_eq!(game.state.players[0].hand, vec![rocket]);
    // Only that Energy in the hand: no Energy can be attached, so not offered.
    s.players[0].hand = vec![rocket];
    assert!(!can_use(&Game::from_state(s, 1), Slot::Bench(0)));
}

#[test]
fn solgaleo_attaches_two_metal_energy_from_the_deck_while_benched() {
    let solgaleo = print("30C", "105");
    let mut s = ability_base();
    s.players[0].bench = vec![InPlay::new(solgaleo, 0)];
    s.players[0].deck = vec![en(Fire), en(Metal), en(Metal), en(Metal), en(Water)];
    let mut game = Game::from_state(s.clone(), 1);
    assert!(can_use(&game, Slot::Bench(0)));
    game.step(&use_ability(Slot::Bench(0))).unwrap();
    assert_eq!(options(&game), (vec![en(Metal)], true));
    pick(&mut game, en(Metal));
    pick(&mut game, en(Metal));
    assert!(in_main(&game));
    assert_eq!(on_bench(&game, 0), vec![en(Metal); 2]);
    assert_eq!(game.state.players[0].deck.len(), 3);
    assert_eq!(shuffles(&game), 1);
    assert!(!can_use(&game, Slot::Bench(0)));
    // In the Active Spot, or with an empty deck: not offered.
    let mut on_top = s.clone();
    on_top.players[0].active = Some(InPlay::new(solgaleo, 0));
    on_top.players[0].bench.clear();
    assert!(!can_use(&Game::from_state(on_top, 1), Slot::Active));
    s.players[0].deck.clear();
    assert!(!can_use(&Game::from_state(s, 1), Slot::Bench(0)));
}

#[test]
fn zapdos_needs_moltres_and_articuno_to_attach_lightning() {
    // Moltres 30C 11, Articuno 30C 18, Zapdos 30C 55.
    let (moltres, articuno, zapdos) = (print("30C", "11"), print("30C", "18"), print("30C", "55"));
    let mut s = ability_base();
    s.players[0].active = Some(InPlay::new(zapdos, 0));
    s.players[0].hand = vec![en(Lightning), en(Water)];
    s.players[0].bench = vec![InPlay::new(moltres, 0)];
    assert!(!can_use(&Game::from_state(s.clone(), 1), Slot::Active));
    s.players[0].bench.push(InPlay::new(articuno, 0));
    let mut game = Game::from_state(s.clone(), 1);
    assert!(can_use(&game, Slot::Active));
    game.step(&use_ability(Slot::Active)).unwrap();
    assert_eq!(
        game.legal_actions(),
        vec![Action::ChooseCard(en(Lightning))]
    );
    game.step(&Action::ChooseCard(en(Lightning))).unwrap();
    assert!(in_main(&game));
    assert_eq!(on_active(&game), vec![en(Lightning)]);
    assert!(!game.state.flags.energy_attached);
    assert!(!can_use(&game, Slot::Active));
    // No Basic Lightning Energy in the hand: not offered.
    s.players[0].hand = vec![en(Water)];
    assert!(!can_use(&Game::from_state(s, 1), Slot::Active));
}

#[test]
fn articuno_needs_moltres_and_zapdos_to_attach_water() {
    let (moltres, articuno, zapdos) = (print("30C", "11"), print("30C", "18"), print("30C", "55"));
    let mut s = ability_base();
    s.players[0].active = Some(InPlay::new(articuno, 0));
    s.players[0].hand = vec![en(Lightning), en(Water)];
    s.players[0].bench = vec![InPlay::new(zapdos, 0)];
    assert!(!can_use(&Game::from_state(s.clone(), 1), Slot::Active));
    s.players[0].bench.push(InPlay::new(moltres, 0));
    let mut game = Game::from_state(s.clone(), 1);
    assert!(can_use(&game, Slot::Active));
    game.step(&use_ability(Slot::Active)).unwrap();
    assert_eq!(game.legal_actions(), vec![Action::ChooseCard(en(Water))]);
    game.step(&Action::ChooseCard(en(Water))).unwrap();
    assert!(in_main(&game));
    assert_eq!(on_active(&game), vec![en(Water)]);
    assert!(!can_use(&game, Slot::Active));
    s.players[0].hand = vec![en(Lightning)];
    assert!(!can_use(&Game::from_state(s, 1), Slot::Active));
}

#[test]
fn mud_stock_attaches_a_fighting_energy_to_each_benched_pokemon() {
    let fighting = energy(Fighting);
    let mut s = duel(print("TEF", "92"), &[Fighting]);
    s.players[0].bench = vec![InPlay::new(charmander(), 0), InPlay::new(froakie(), 0)];
    s.players[0].discard = vec![fighting, fighting, fighting, water()];
    let mut game = go(s.clone(), 0);
    assert_eq!(
        game.legal_actions(),
        vec![mine(Slot::Bench(0)), mine(Slot::Bench(1))]
    );
    game.step(&mine(Slot::Bench(1))).unwrap();
    // Only a Basic Fighting Energy card is offered, not the Water.
    assert_eq!(options(&game), (vec![fighting], false));
    pick(&mut game, fighting);
    // "Each": the other Benched Pokémon gets its card too, with no `Done` (the text is mandatory).
    assert_eq!(game.legal_actions(), vec![mine(Slot::Bench(0))]);
    game.step(&mine(Slot::Bench(0))).unwrap();
    assert_eq!(options(&game), (vec![fighting], false));
    pick(&mut game, fighting);
    assert!(in_main(&game));
    assert_eq!(on_bench(&game, 0), vec![fighting]);
    assert_eq!(on_bench(&game, 1), vec![fighting]);
    assert_eq!(game.state.players[0].discard, vec![fighting, water()]);
    assert_eq!(attaches(&game), vec![fighting, fighting]);

    // One card for two Benched Pokémon: the second gets nothing and nothing more is asked.
    s.players[0].discard = vec![fighting];
    let mut game = go(s.clone(), 0);
    game.step(&mine(Slot::Bench(0))).unwrap();
    pick(&mut game, fighting);
    assert!(in_main(&game));
    assert_eq!(on_bench(&game, 0), vec![fighting]);
    assert!(on_bench(&game, 1).is_empty());

    // No Basic Fighting Energy in the discard pile, or no Bench: nothing is asked.
    s.players[0].discard = vec![water()];
    let game = go(s.clone(), 0);
    assert!(in_main(&game));
    assert!(attaches(&game).is_empty());
    s.players[0].discard = vec![fighting];
    s.players[0].bench.clear();
    let game = go(s, 0);
    assert!(in_main(&game));
    assert_eq!(game.state.players[0].discard, vec![fighting]);
}

#[test]
fn dragons_fury_attaches_a_fire_energy_to_a_dragon_pokemon() {
    let fire = energy(Fire);
    let mut s = duel(print("JTG", "115"), &[Water]);
    s.players[0].bench = vec![InPlay::new(charmander(), 0), InPlay::new(dragapult(), 0)];
    s.players[0].discard = vec![fire, water()];
    let mut game = go(s.clone(), 0);
    assert_eq!(hits(&game, 1)[0].1, 20);
    // Druddigon and the Dragapult are Dragon Pokémon; the Charmander is not.
    assert_eq!(
        game.legal_actions(),
        vec![mine(Slot::Active), mine(Slot::Bench(1))]
    );
    game.step(&mine(Slot::Bench(1))).unwrap();
    assert_eq!(options(&game), (vec![fire], false));
    pick(&mut game, fire);
    assert!(in_main(&game));
    assert_eq!(on_bench(&game, 1), vec![fire]);
    assert_eq!(game.state.players[0].discard, vec![water()]);
    assert_eq!(attaches(&game), vec![fire]);

    // No Basic Fire Energy card in the discard pile: the damage only.
    s.players[0].discard = vec![water()];
    let game = go(s, 0);
    assert!(in_main(&game));
    assert_eq!(hits(&game, 1)[0].1, 20);
    assert!(attaches(&game).is_empty());
}

#[test]
fn mischievous_painting_attaches_up_to_3_energy_from_their_discard_pile_to_their_pokemon() {
    let (fire, water, psychic) = (energy(Fire), water(), energy(Psychic));
    // Grafaiai SSP 121 Mischievous Painting ([C], 0): Energy cards of any kind, from THEIR discard.
    let mut s = duel(print("SSP", "121"), &[Water]);
    s.players[1].bench = vec![InPlay::new(charmander(), 0)];
    s.players[1].discard = vec![fire, water, fire, mist(), ultra_ball(), psychic];
    s.players[0].discard = vec![psychic];
    let mut game = go(s.clone(), 0);
    // Energy cards only (distinct, ascending), and `Done` for "up to".
    let mut energies = vec![fire, water, psychic, mist()];
    energies.sort();
    assert_eq!(options(&game), (energies, true));
    pick(&mut game, fire);
    assert_eq!(
        game.legal_actions(),
        vec![theirs(Slot::Active), theirs(Slot::Bench(0))]
    );
    game.step(&theirs(Slot::Bench(0))).unwrap();
    pick(&mut game, water);
    game.step(&theirs(Slot::Active)).unwrap();
    pick(&mut game, fire);
    game.step(&theirs(Slot::Active)).unwrap();
    // Three attached: the effect is over.
    assert!(in_main(&game));
    let opp = &game.state.players[1];
    assert_eq!(opp.bench[0].energy, vec![fire]);
    assert_eq!(opp.active.as_ref().unwrap().energy, vec![water, fire]);
    assert_eq!(opp.discard.len(), 3);
    assert!(opp.discard.contains(&mist()) && opp.discard.contains(&ultra_ball()));
    // Their cards and their Pokémon: public Attach events for the opponent.
    let attached = logged(&game, EventKind::Attach);
    assert_eq!(
        attached,
        vec![(1, Some(fire), 0), (1, Some(water), 0), (1, Some(fire), 0)]
    );
    // My discard pile is not touched.
    assert_eq!(game.state.players[0].discard, vec![psychic]);

    // `Done` ends it early.
    let mut game = go(s.clone(), 0);
    pick(&mut game, psychic);
    game.step(&theirs(Slot::Active)).unwrap();
    done(&mut game);
    assert!(in_main(&game));
    assert_eq!(attaches(&game), vec![psychic]);

    // A Pokémon shielded from effects (Mist Energy) is not offered.
    let mut shielded = s.clone();
    shielded.players[1].bench[0].energy = vec![mist()];
    let mut game = go(shielded, 0);
    pick(&mut game, fire);
    assert_eq!(game.legal_actions(), vec![theirs(Slot::Active)]);

    // No Energy card in their discard pile: nothing is asked.
    let mut empty = s;
    empty.players[1].discard = vec![ultra_ball()];
    let game = go(empty, 0);
    assert!(in_main(&game));
    assert!(attaches(&game).is_empty());
}

#[test]
fn flip_coins_attach_energy_up_to_the_heads_to_the_bench() {
    // Pachirisu PR-SV 158 Crackling Charge (index 0, [C]): 3 coins; up to as many Basic
    // Lightning Energy from my discard pile as heads, onto my Benched Pokémon in any way.
    // Smeargle PFL 80 Energizing Sketch (index 0, [C]): the same, with any Basic Energy.
    let (lightning, fire, grass) = (energy(Lightning), energy(Fire), energy(Grass));
    let with_bench = |card: CardId, discard: Vec<CardId>| {
        let mut s = duel(card, &[Water]);
        s.players[0].bench = vec![InPlay::new(charmander(), 0), InPlay::new(froakie(), 0)];
        s.players[0].discard = discard;
        s
    };
    let seed_of = |s: &State, want: usize| {
        (0..512)
            .find(|&seed| {
                let mut game = Game::from_state(s.clone(), seed);
                game.step(&Action::Attack(0)).unwrap();
                logged(&game, EventKind::CoinFlip)
                    .iter()
                    .filter(|c| c.2 == 1)
                    .count()
                    == want
            })
            .unwrap()
    };
    let play = |s: &State, heads: usize| {
        let mut game = Game::from_state(s.clone(), seed_of(s, heads));
        game.step(&Action::Attack(0)).unwrap();
        game
    };

    // Pachirisu: only Basic Lightning is offered, at most `heads` cards, Benched Pokémon only.
    let s = with_bench(
        print("PR-SV", "158"),
        vec![lightning, lightning, lightning, fire],
    );
    let mut game = play(&s, 2);
    assert_eq!(options(&game), (vec![lightning], true));
    pick(&mut game, lightning);
    assert_eq!(
        game.legal_actions(),
        vec![mine(Slot::Bench(0)), mine(Slot::Bench(1))]
    );
    game.step(&mine(Slot::Bench(1))).unwrap();
    pick(&mut game, lightning);
    game.step(&mine(Slot::Bench(1))).unwrap();
    // Two attached: over.
    assert_eq!(on_bench(&game, 1), vec![lightning, lightning]);
    assert!(on_bench(&game, 0).is_empty());
    assert_eq!(on_active(&game), vec![energy(Water)]);
    assert_eq!(game.state.players[0].discard, vec![lightning, fire]);
    assert_eq!(game.state.turn, 4);
    // `Done` ends it early.
    let mut game = play(&s, 3);
    pick(&mut game, lightning);
    game.step(&mine(Slot::Bench(0))).unwrap();
    assert_eq!(options(&game), (vec![lightning], true));
    done(&mut game);
    assert_eq!(on_bench(&game, 0), vec![lightning]);
    assert_eq!(game.state.turn, 4);
    // 0 heads: nothing is asked.
    let game = play(&s, 0);
    assert_eq!(game.state.turn, 4);
    assert_eq!(game.state.players[0].discard.len(), 4);
    // No Basic Lightning in the discard pile, or no Bench: nothing is attached.
    let game = play(&with_bench(print("PR-SV", "158"), vec![fire]), 3);
    assert_eq!(game.state.turn, 4);
    assert_eq!(game.state.players[0].discard, vec![fire]);
    let mut no_bench = s.clone();
    no_bench.players[0].bench.clear();
    let game = play(&no_bench, 3);
    assert_eq!(game.state.turn, 4);
    assert_eq!(game.state.players[0].discard.len(), 4);

    // Smeargle: any Basic Energy.
    let s = with_bench(
        print("PFL", "80"),
        vec![fire, grass, lightning, ultra_ball()],
    );
    let mut game = play(&s, 3);
    assert_eq!(options(&game), (sorted(vec![fire, grass, lightning]), true));
    pick(&mut game, fire);
    game.step(&mine(Slot::Bench(0))).unwrap();
    pick(&mut game, grass);
    game.step(&mine(Slot::Bench(1))).unwrap();
    assert_eq!(on_bench(&game, 0), vec![fire]);
    assert_eq!(on_bench(&game, 1), vec![grass]);
    assert_eq!(attaches(&game), vec![fire, grass]);
    assert_eq!(options(&game), (vec![lightning], true));
}

/// Delibird CRI 18, Pleasing Present ([C], no damage).
fn delibird() -> CardId {
    print("CRI", "18")
}

/// Pleasing Present: the opponent first attaches up to 3 Basic Energy from their hand to their own
/// Pokémon (they decide, sides seen from them), then the attacker does the same from theirs.
#[test]
fn pleasing_present_lets_each_player_attach_opponent_first() {
    let (fire, water, grass) = (energy(Fire), energy(Water), energy(Grass));
    let mut s = setup(with_energy(delibird(), &[Water]), InPlay::new(froakie(), 0));
    s.players[1].bench = vec![InPlay::new(charmander(), 0)];
    s.players[1].hand = vec![fire, water, mist(), ultra_ball()];
    s.players[0].hand = vec![fire, grass, ultra_ball()];
    let mut game = go(s.clone(), 0);
    // The opponent decides first: their Basic Energy, `Done` any time.
    assert_eq!(game.state.pending.last().map(|p| p.player), Some(1));
    let p = effect_prompt(&game.state).unwrap();
    assert_eq!((p.kind, p.count, p.max), (PromptKind::AttachFromHand, 0, 6));
    assert_eq!(options(&game), (sorted(vec![fire, water]), true));
    pick(&mut game, water);
    // Then one of THEIR Pokémon, seen from their side.
    assert_eq!(
        game.legal_actions(),
        vec![mine(Slot::Active), mine(Slot::Bench(0))]
    );
    game.step(&mine(Slot::Bench(0))).unwrap();
    pick(&mut game, fire);
    game.step(&mine(Slot::Active)).unwrap();
    // No Basic Energy left in their hand: still asked, with only `Done` (the hand stays hidden).
    assert_eq!(game.legal_actions(), vec![Action::Done]);
    done(&mut game);
    // Then the attacker, from their own hand to their own Pokémon.
    assert_eq!(game.state.pending.last().map(|p| p.player), Some(0));
    assert_eq!(options(&game), (sorted(vec![fire, grass]), true));
    pick(&mut game, grass);
    game.step(&mine(Slot::Active)).unwrap();
    done(&mut game);
    assert_eq!(game.state.turn, 4);
    let theirs = &game.state.players[1];
    assert_eq!(theirs.active.as_ref().unwrap().energy, vec![fire]);
    assert_eq!(theirs.bench[0].energy, vec![water]);
    assert_eq!(on_active(&game), vec![water, grass]);
    assert_eq!(
        logged(&game, EventKind::Attach),
        vec![(1, Some(water), 0), (1, Some(fire), 0), (0, Some(grass), 0)]
    );

    // Up to 3: after the third the opponent is not asked again.
    s.players[1].hand = vec![water; 4];
    s.players[0].hand.clear();
    let mut game = go(s.clone(), 0);
    for _ in 0..3 {
        pick(&mut game, water);
        game.step(&mine(Slot::Active)).unwrap();
    }
    assert_eq!(game.state.turn, 4);
    assert_eq!(theirs_active_energy(&game), 3);

    // An empty hand is public: they are not asked, nothing is attached.
    s.players[1].hand.clear();
    let game = go(s, 0);
    assert_eq!(game.state.turn, 4);
    assert!(logged(&game, EventKind::Attach).is_empty());
}

fn theirs_active_energy(game: &Game) -> usize {
    game.state.players[1].active.as_ref().unwrap().energy.len()
}
