//! The action and observation encoding: fixed layout, known indices and a bijection over random games.

use pkm_engine::actions::{Action, Side};
use pkm_engine::cards::{EnergyType, card};
use pkm_engine::deck::Deck;
use pkm_engine::effects::PromptKind;
use pkm_engine::encode::{
    ACTION_SPACE, ATTACH_ENERGY, ATTACH_TOOL, ATTACK, ATTACK_WITH, CHOOSE_CARD, CHOOSE_NUMBER,
    CHOOSE_SLOT, DONE, ENCODING_VERSION, END_TURN, EVOLVE, PLAY_BASIC, PLAY_TRAINER, RETREAT,
    USE_ABILITY, USE_STADIUM, YES, action_mask, action_name, codes, decode_action, encode_action,
    mask_from,
};
use pkm_engine::game::Game;
use pkm_engine::observe::{EVENT_FEATS, EVENT_ROWS, GLOBAL_FEATS, POKEMON_FEATS, effect_prompt};
use pkm_engine::state::{InPlay, Slot, State};
use pkm_engine::testing::{blank_state, energy, print};
use rand::{RngExt, SeedableRng};
use rand_chacha::ChaCha8Rng;
use std::collections::BTreeSet;
use std::fs;
use std::ops::Range;

fn read(path: &str) -> Deck {
    Deck::parse(&fs::read_to_string(path).unwrap()).unwrap()
}

fn on(game: &Game) -> Vec<usize> {
    let mask = game.action_mask();
    (0..ACTION_SPACE).filter(|&i| mask[i]).collect()
}

/// Turn 3, player 0 to act; both have an active Charmander, 10 Water in the deck and 6 prizes.
fn base() -> State {
    let charmander = print("ASC", "20");
    let water = energy(EnergyType::Water);
    let mut s = blank_state(3, 0);
    for pl in &mut s.players {
        pl.active = Some(InPlay::new(charmander, 0));
        pl.deck = vec![water; 10];
        pl.prizes = vec![water; 6];
    }
    s
}

#[test]
fn layout_is_fixed() {
    // The layout of docs/interface.md; any change to it raises ENCODING_VERSION.
    assert_eq!(ENCODING_VERSION, 7);
    assert_eq!(ACTION_SPACE, 1951);
    let starts = [
        DONE,
        END_TURN,
        YES,
        USE_STADIUM,
        CHOOSE_NUMBER,
        CHOOSE_SLOT,
        RETREAT,
        ATTACK,
        ATTACK_WITH,
        USE_ABILITY,
        PLAY_BASIC,
        PLAY_TRAINER,
        ATTACH_ENERGY,
        ATTACH_TOOL,
        EVOLVE,
        CHOOSE_CARD,
    ];
    assert_eq!(
        starts,
        [
            2, 3, 4, 5, 6, 67, 85, 93, 97, 129, 147, 207, 267, 807, 1347, 1887
        ]
    );
}

/// The AI model reserves room for the observation to grow: 48 Pokémon columns, 32 global ones,
/// and events of (32, 4). Checked when the test compiles.
#[test]
fn v7_layout_fits_the_model_reserves() {
    const {
        assert!(POKEMON_FEATS <= 48);
        assert!(GLOBAL_FEATS <= 32);
        assert!(EVENT_ROWS == 32 && EVENT_FEATS == 4);
    }
}

#[test]
fn layout_edges() {
    // Hand of 60: 59 copies of the lower id, then the higher id at position 59.
    let (a, b) = (print("ASC", "20"), energy(EnergyType::Fire));
    let (lo, hi) = (a.min(b), a.max(b));
    let mut s = base();
    s.players[0].hand = vec![lo; 59];
    s.players[0].hand.push(hi);
    let last = Slot::Bench(7);
    let enc = |a: Action| encode_action(&s, &a);

    assert_eq!(enc(Action::ChooseNumber(0)), 6);
    assert_eq!(enc(Action::ChooseNumber(60)), 66);
    let mine_active = Action::ChooseSlot {
        side: Side::Mine,
        slot: Slot::Active,
    };
    assert_eq!(enc(mine_active), 67);
    let theirs_active = Action::ChooseSlot {
        side: Side::Theirs,
        slot: Slot::Active,
    };
    assert_eq!(enc(theirs_active), 76);
    let theirs_last = Action::ChooseSlot {
        side: Side::Theirs,
        slot: last,
    };
    assert_eq!(enc(theirs_last), 84);
    assert_eq!(enc(Action::Retreat { to: 7 }), 92);
    assert_eq!(enc(Action::Attack(3)), 96);
    let first_ability = Action::UseAbility {
        slot: Slot::Active,
        index: 0,
    };
    assert_eq!(enc(first_ability), 129);
    let last_ability = Action::UseAbility {
        slot: last,
        index: 1,
    };
    assert_eq!(enc(last_ability), 146);
    assert_eq!(enc(Action::PlayBasic(lo)), 147);
    assert_eq!(enc(Action::PlayBasic(hi)), 206);
    assert_eq!(enc(Action::PlayTrainer(hi)), 266);
    let energy_last = Action::AttachEnergy {
        card: hi,
        target: last,
    };
    assert_eq!(enc(energy_last), 806);
    let tool_last = Action::AttachTool {
        card: hi,
        target: last,
    };
    assert_eq!(enc(tool_last), 1346);
    let evolve_last = Action::Evolve {
        card: hi,
        target: last,
    };
    assert_eq!(enc(evolve_last), 1886);
    assert_eq!(enc(Action::Yes), YES);
    assert_eq!(enc(Action::UseStadium), USE_STADIUM);
}

#[test]
#[should_panic(expected = "Bench(8)")]
fn slot_outside_the_layout_panics() {
    let action = Action::ChooseSlot {
        side: Side::Mine,
        slot: Slot::Bench(8),
    };
    encode_action(&base(), &action);
}

#[test]
fn known_indices() {
    // Setup decision: ChooseTurnOrder allows exactly GoFirst and GoSecond.
    let game = Game::new(
        &read("decks/vanilla-fire.txt"),
        &read("decks/vanilla-water.txt"),
        1,
    )
    .unwrap();
    assert_eq!(game.action_mask().len(), ACTION_SPACE);
    assert_eq!(on(&game), vec![0, 1]);

    // Main phase: hand [Charmander, Charmander, Fire] (sorted by id).
    let charmander = print("ASC", "20");
    let fire_energy = energy(EnergyType::Fire);
    let mut s = base();
    s.players[0].hand = vec![fire_energy, charmander, charmander];
    let mut sorted = s.players[0].hand.clone();
    sorted.sort();
    let pos = |c| sorted.iter().position(|&x| x == c).unwrap();

    assert_eq!(
        encode_action(&s, &Action::PlayBasic(charmander)),
        PLAY_BASIC + pos(charmander)
    );
    assert_eq!(
        encode_action(
            &s,
            &Action::AttachEnergy {
                card: fire_energy,
                target: Slot::Bench(1)
            }
        ),
        ATTACH_ENERGY + pos(fire_energy) * 9 + 2
    );
    assert_eq!(
        action_name(&s, PLAY_BASIC + pos(charmander)),
        Some("PlayBasic(Charmander)".to_string())
    );
    assert_eq!(action_name(&s, ATTACK), None);
    assert_eq!(encode_action(&s, &Action::EndTurn), END_TURN);
    assert_eq!(END_TURN, 3);
    // No energy attached yet: the attack is not payable, so its slot is masked out.
    assert!(!action_mask(&s)[ATTACK]);
    assert_eq!(decode_action(&s, ATTACK), None);
    assert_eq!(
        decode_action(&s, PLAY_BASIC + pos(charmander)),
        Some(Action::PlayBasic(charmander))
    );
}

#[test]
fn evolve_and_retreat_payment_indices() {
    let (fire, water) = (energy(EnergyType::Fire), energy(EnergyType::Water));
    let charmander = print("ASC", "20");
    let charmeleon = print("PFL", "12");

    // Evolve: Charmeleon in hand onto a Charmander played on turn 1.
    let mut s = blank_state(3, 0);
    s.players[0].active = Some(InPlay::new(charmander, 1));
    s.players[1].active = Some(InPlay::new(charmander, 0));
    s.players[0].hand = vec![fire, charmeleon];
    let mut sorted = s.players[0].hand.clone();
    sorted.sort();
    let pos = sorted.iter().position(|&c| c == charmeleon).unwrap();
    let evolve = Action::Evolve {
        card: charmeleon,
        target: Slot::Active,
    };
    assert_eq!(encode_action(&s, &evolve), EVOLVE + pos * 9);
    assert_eq!(decode_action(&s, EVOLVE + pos * 9), Some(evolve));
    assert_eq!(
        action_name(&s, EVOLVE + pos * 9),
        Some("Evolve(Charmeleon, Active)".to_string())
    );

    // RetreatPayment: mask is exactly the two CHOOSE_CARD indices of the unique energies.
    let mut s = blank_state(3, 0);
    let mut active = InPlay::new(charmeleon, 0);
    active.energy = vec![fire, fire, water];
    s.players[0].active = Some(active);
    s.players[0].bench.push(InPlay::new(charmander, 0));
    s.players[1].active = Some(InPlay::new(charmander, 0));
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Retreat { to: 0 }).unwrap();
    assert_eq!(on(&game), vec![CHOOSE_CARD, CHOOSE_CARD + 1]);
    let mut unique = [fire, water];
    unique.sort();
    assert_eq!(
        game.action_from_index(CHOOSE_CARD + 1),
        Some(Action::ChooseCard(unique[1]))
    );
}

#[test]
fn effect_decision_indices() {
    let (boss, switch, ultra_ball) = (
        print("MEG", "114"),
        print("MEG", "130"),
        print("MEG", "131"),
    );
    let (drakloak, meowth, froakie) = (print("TWM", "129"), print("POR", "62"), print("SCR", "39"));
    let fire = energy(EnergyType::Fire);

    // Boss's Orders: PlayTrainer, then ChooseSlot on the opponent's Bench (side 1).
    let mut s = base();
    s.players[0].hand = vec![boss];
    s.players[1].bench = vec![InPlay::new(froakie, 0), InPlay::new(froakie, 0)];
    let mut game = Game::from_state(s, 1);
    assert!(on(&game).contains(&PLAY_TRAINER));
    assert_eq!(
        action_name(&game.state, PLAY_TRAINER),
        Some("PlayTrainer(Boss's Orders)".to_string())
    );
    game.step(&game.action_from_index(PLAY_TRAINER).unwrap())
        .unwrap();
    assert_eq!(on(&game), vec![CHOOSE_SLOT + 9 + 1, CHOOSE_SLOT + 9 + 2]);
    assert_eq!(
        action_name(&game.state, CHOOSE_SLOT + 9 + 2),
        Some("ChooseSlot(Theirs, Bench2)".to_string())
    );

    // Switch: ChooseSlot on my own Bench (side 0).
    let mut s = base();
    s.players[0].hand = vec![switch];
    s.players[0].bench = vec![InPlay::new(froakie, 0)];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::PlayTrainer(switch)).unwrap();
    assert_eq!(on(&game), vec![CHOOSE_SLOT + 1]);

    // Recon Directive on Bench 0: UseAbility(slot 1 · 2 + 0), then ChooseCard among the top 2.
    let mut s = base();
    s.players[0].bench = vec![InPlay::new(drakloak, 0)];
    s.players[0].deck = vec![fire, fire, ultra_ball, froakie];
    let mut game = Game::from_state(s, 1);
    assert!(on(&game).contains(&(USE_ABILITY + 2)));
    game.step(&game.action_from_index(USE_ABILITY + 2).unwrap())
        .unwrap();
    assert_eq!(on(&game), vec![CHOOSE_CARD, CHOOSE_CARD + 1]);
    let mut top = [ultra_ball, froakie];
    top.sort();
    assert_eq!(
        game.action_from_index(CHOOSE_CARD + 1),
        Some(Action::ChooseCard(top[1]))
    );

    // Meowth ex benched from the hand: its Ability is offered as Yes / Done.
    let mut s = base();
    s.players[0].hand = vec![meowth];
    s.players[0].deck = vec![boss];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::PlayBasic(meowth)).unwrap();
    assert_eq!(on(&game), vec![DONE, YES]);
    assert_eq!(action_name(&game.state, YES), Some("Yes".to_string()));
}

/// Plays random games and checks that encode/decode is a bijection on every decision.
/// Returns the action kinds seen and whether an opponent-side `ChooseSlot` came up.
fn check_bijection(
    deck_a: &Deck,
    deck_b: &Deck,
    seeds: Range<u64>,
    sweep: u64,
) -> (BTreeSet<String>, bool) {
    let mut seen: BTreeSet<String> = BTreeSet::new();
    let mut theirs = false;
    for seed in seeds.clone() {
        let mut game = Game::new(deck_a, deck_b, seed).unwrap();
        let mut rng = ChaCha8Rng::seed_from_u64(seed ^ 0x9E37_79B9_7F4A_7C15);
        while !game.is_over() {
            let actions = game.legal_actions();
            let mask = game.action_mask();
            assert_eq!(mask.len(), ACTION_SPACE);
            assert_eq!(mask.iter().filter(|&&b| b).count(), actions.len());
            let mut codes = Vec::new();
            let prompt = effect_prompt(&game.state).map(|q| q.kind);
            if prompt == Some(PromptKind::ChooseAttack) {
                seen.insert("ChooseAttack".to_string());
            }
            for a in &actions {
                let dbg = format!("{a:?}");
                // Combined keys: an action together with the card or prompt it answers.
                let extra = match a {
                    Action::PlayBasic(c) if card(*c).name.starts_with("Talonflame") => {
                        Some("PlayBasic/Talonflame")
                    }
                    Action::AttackWith { .. } if prompt == Some(PromptKind::ChooseAttack) => {
                        Some("AttackWith/ChooseAttack")
                    }
                    Action::ChooseSlot { .. } if prompt == Some(PromptKind::DiscardBench) => {
                        Some("ChooseSlot/DiscardBench")
                    }
                    // Evolution: Rare Candy's Stage 2 and Basic, the Pokémon a card
                    // found in the deck evolves (Cellular Evolution), a card for it.
                    Action::ChooseCard(_) if prompt == Some(PromptKind::AttachFromHand) => {
                        Some("ChooseCard/AttachFromHand")
                    }
                    Action::ChooseSlot { .. } if prompt == Some(PromptKind::AttachFromHand) => {
                        Some("ChooseSlot/AttachFromHand")
                    }
                    Action::ChooseSlot { .. } if prompt == Some(PromptKind::Search) => {
                        Some("ChooseSlot/Search")
                    }
                    Action::ChooseCard(_) if prompt == Some(PromptKind::Search) => {
                        Some("ChooseCard/Search")
                    }
                    // "Choose 1:": the answer is the number of the mode.
                    Action::ChooseNumber(_) if prompt == Some(PromptKind::ChooseMode) => {
                        Some("ChooseNumber/ChooseMode")
                    }
                    // Hand effects: look at the opponent's hand, discard from your own.
                    Action::ChooseCard(_) if prompt == Some(PromptKind::ChooseFromOppHand) => {
                        Some("ChooseCard/ChooseFromOppHand")
                    }
                    Action::ChooseCard(_) if prompt == Some(PromptKind::OppDiscardsFromHand) => {
                        Some("ChooseCard/OppDiscardsFromHand")
                    }
                    // Torment: the attacker picks one of the opponent's attacks.
                    Action::Attack(_) if prompt == Some(PromptKind::LockOppAttack) => {
                        Some("Attack/LockOppAttack")
                    }
                    _ => None,
                };
                seen.extend(extra.map(String::from));
                seen.insert(dbg.split(['(', ' ']).next().unwrap().to_string());
                theirs |= dbg.contains("Theirs");
                let code = encode_action(&game.state, a);
                assert!(code < ACTION_SPACE);
                assert!(mask[code]);
                assert_eq!(decode_action(&game.state, code).as_ref(), Some(a));
                codes.push(code);
            }
            codes.sort();
            codes.dedup();
            assert_eq!(codes.len(), actions.len(), "codes must be unique");
            // Expensive sweep (1951 decodes per step): only the first `sweep` games.
            if seed < seeds.start + sweep {
                for (i, &on) in mask.iter().enumerate() {
                    if !on {
                        assert_eq!(game.action_from_index(i), None);
                    }
                }
            }
            let pick = &actions[rng.random_range(0..actions.len())];
            game.step(pick).unwrap();
        }
    }
    (seen, theirs)
}

#[test]
fn encoding_is_a_bijection_over_random_games() {
    let fire = read("decks/vanilla-fire.txt");
    let water = read("decks/vanilla-water.txt");
    let one_basic = Deck::parse("1 Charmander ASC 20\n59 Basic Fire Energy SVE 2").unwrap();

    let mut seen = BTreeSet::new();
    for (deck_a, offset) in [(&fire, 0u64), (&one_basic, 1000)] {
        seen.extend(check_bijection(deck_a, &water, offset..offset + 300, 10).0);
    }
    for kind in [
        "GoFirst",
        "GoSecond",
        "Done",
        "EndTurn",
        "ChooseNumber",
        "ChooseCard",
        "ChooseSlot",
        "PlayBasic",
        "AttachEnergy",
        "Evolve",
        "Retreat",
        "Attack",
    ] {
        assert!(seen.contains(kind), "random games never offered {kind}");
    }
}

#[test]
fn encoding_is_a_bijection_with_effect_decisions() {
    let trainers = read("tests/fixtures/fire-trainers.txt");
    let water = read("decks/vanilla-water.txt");
    let (mut seen, mut theirs) = check_bijection(&trainers, &trainers, 0..150, 10);
    let (more, more_theirs) = check_bijection(&trainers, &water, 500..550, 0);
    seen.extend(more);
    theirs |= more_theirs;
    // Dragapult: PlaceCounters / DamageTo on their side, MoveCounters ChooseNumber.
    let dragapult = read("decks/meta/dragapult.txt");
    let (dragapult_seen, dragapult_theirs) = check_bijection(&dragapult, &dragapult, 700..800, 0);
    seen.extend(dragapult_seen);
    theirs |= dragapult_theirs;
    for kind in [
        "PlayTrainer",
        "UseAbility",
        "Yes",
        "ChooseSlot",
        "ChooseCard",
    ] {
        assert!(seen.contains(kind), "random games never offered {kind}");
    }
    assert!(theirs, "random games never offered an opponent's slot");
}

#[test]
fn encoding_is_a_bijection_with_slowking() {
    let slowking = read("decks/meta/slowking.txt");
    let dragapult = read("decks/meta/dragapult.txt");
    let (mut seen, mut theirs) = check_bijection(&slowking, &slowking, 0..100, 0);
    let (more, more_theirs) = check_bijection(&slowking, &dragapult, 100..150, 0);
    seen.extend(more);
    theirs |= more_theirs;
    for kind in ["AttackWith", "AttachTool", "UseStadium", "ChooseAttack"] {
        assert!(seen.contains(kind), "random games never offered {kind}");
    }
    assert!(theirs, "random games never offered an opponent's slot");
}

#[test]
fn encoding_is_a_bijection_with_abilities() {
    let deck = read("tests/fixtures/abilities.txt");
    let slowking = read("decks/meta/slowking.txt");
    let (mut seen, _) = check_bijection(&deck, &deck, 0..150, 10);
    seen.extend(check_bijection(&deck, &slowking, 150..200, 0).0);
    for kind in ["PlayBasic", "UseAbility", "Yes", "ChooseCard", "ChooseSlot"] {
        assert!(seen.contains(kind), "random games never offered {kind}");
    }
}

#[test]
fn encoding_is_a_bijection_with_choose_mode() {
    let deck = read("tests/fixtures/modes.txt");
    let (seen, _) = check_bijection(&deck, &deck, 0..200, 10);
    for kind in ["ChooseNumber/ChooseMode", "UseStadium", "ChooseCard/Search"] {
        assert!(seen.contains(kind), "random games never offered {kind}");
    }
}

/// Crustle, Mega Excadrill and Alakazam, in mirrors and against Dragapult: kinds 22, 23 and 24
/// all come up.
#[test]
fn encoding_is_a_bijection_with_crustle_excadrill_alakazam_decks() {
    let dragapult = read("decks/meta/dragapult.txt");
    let mut seen = BTreeSet::new();
    for (i, name) in ["crustle", "mega-excadrill", "alakazam"].iter().enumerate() {
        let deck = read(&format!("decks/meta/{name}.txt"));
        let start = 1000 * i as u64;
        seen.extend(check_bijection(&deck, &deck, start..start + 150, 5).0);
        seen.extend(check_bijection(&deck, &dragapult, start + 500..start + 600, 0).0);
    }
    for kind in [
        "ChooseNumber/ChooseMode",
        "ChooseCard/ChooseFromOppHand",
        "ChooseCard/OppDiscardsFromHand",
    ] {
        assert!(seen.contains(kind), "random games never offered {kind}");
    }
}

/// Hydrapple, Dhelmise and Honchkrow (mirror and against Dragapult) and the Festival Lead fixture:
/// kind 25 (Torment) comes up.
#[test]
fn encoding_is_a_bijection_with_hydrapple_dhelmise_honchkrow_decks() {
    let dragapult = read("decks/meta/dragapult.txt");
    let mut seen = BTreeSet::new();
    for (i, name) in ["hydrapple", "dhelmise", "honchkrow"].iter().enumerate() {
        let deck = read(&format!("decks/meta/{name}.txt"));
        let start = 1000 * i as u64;
        seen.extend(check_bijection(&deck, &deck, start..start + 150, 5).0);
        seen.extend(check_bijection(&deck, &dragapult, start + 500..start + 600, 0).0);
    }
    let festival = read("tests/fixtures/festival.txt");
    seen.extend(check_bijection(&festival, &festival, 0..50, 2).0);
    assert!(
        seen.contains("Attack/LockOppAttack"),
        "random games never answered LockOppAttack"
    );
}

#[test]
fn encoding_is_a_bijection_with_ns_zoroark() {
    let deck = read("tests/fixtures/ns-zoroark-playable.txt");
    let (seen, _) = check_bijection(&deck, &deck, 0..150, 10);
    assert!(
        seen.contains("ChooseAttack"),
        "random games never used Night Joker"
    );
}

/// Night Joker answers its `ChooseAttack` decision with `AttackWith { bench, index }`.
#[test]
fn night_joker_uses_the_attack_with_range() {
    let (zoroark, zekrom) = (print("JTG", "98"), print("ASC", "155"));
    let mut s = base();
    let mut attacker = InPlay::new(zoroark, 0);
    attacker.energy = vec![energy(EnergyType::Darkness); 2];
    s.players[0].active = Some(attacker);
    s.players[0].bench = vec![InPlay::new(zekrom, 0), InPlay::new(zekrom, 0)];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(0)).unwrap();
    let want: Vec<usize> = [0, 1, 4, 5].iter().map(|i| ATTACK_WITH + i).collect();
    assert_eq!(on(&game), want);
    assert_eq!(game.observe(0).decision[2], 15);
    for code in want {
        let action = decode_action(&game.state, code).unwrap();
        assert_eq!(encode_action(&game.state, &action), code);
    }
}

/// Talonflame ex is played from the hand with `PlayBasic` (hand position); attaching from the
/// hand is a new prompt kind (AttachFromHand = 19, decision[2] = 20).
#[test]
fn from_hand_ability_and_attach_from_hand_indices() {
    let (talonflame, kangaskhan) = (print("DLR", "88"), print("MEG", "104"));
    let (ogerpon, grass) = (print("TWM", "25"), energy(EnergyType::Grass));
    let mut s = base();
    s.players[0].active = Some(InPlay::new(kangaskhan, 0));
    s.players[0].hand = vec![talonflame, print("ASC", "20")];
    let mut game = Game::from_state(s, 1);
    let hand = [print("ASC", "20"), talonflame];
    let mut sorted = hand;
    sorted.sort();
    let pos = sorted.iter().position(|&c| c == talonflame).unwrap();
    assert_eq!(
        encode_action(&game.state, &Action::PlayBasic(talonflame)),
        PLAY_BASIC + pos
    );
    assert!(game.action_mask()[PLAY_BASIC + pos]);
    game.step(&Action::PlayBasic(talonflame)).unwrap();
    assert_eq!(game.state.players[0].bench.len(), 1);

    let mut s = base();
    s.players[0].active = Some(InPlay::new(ogerpon, 0));
    s.players[0].hand = vec![grass];
    let mut game = Game::from_state(s, 1);
    game.step(&Action::UseAbility {
        slot: Slot::Active,
        index: 0,
    })
    .unwrap();
    assert_eq!(game.observe(0).decision[2], 20);
    assert_eq!(on(&game), vec![CHOOSE_CARD]);
    assert_eq!(
        decode_action(&game.state, CHOOSE_CARD),
        Some(Action::ChooseCard(grass))
    );
}

#[test]
fn codes_agree_with_encode() {
    let fire = read("decks/vanilla-fire.txt");
    let water = read("decks/vanilla-water.txt");
    let trainers = read("tests/fixtures/fire-trainers.txt");
    let pairs: [(&Deck, &Deck); 2] = [(&fire, &water), (&trainers, &trainers)];
    for (a, b) in pairs {
        for seed in 0..50 {
            let mut game = Game::new(a, b, seed).unwrap();
            let mut rng = ChaCha8Rng::seed_from_u64(seed);
            while !game.is_over() {
                let c = codes(&game.state);
                assert_eq!(c.actions, game.legal_actions());
                for (a, &code) in c.actions.iter().zip(&c.codes) {
                    assert_eq!(code, encode_action(&game.state, a));
                }
                assert_eq!(mask_from(&c), action_mask(&game.state));
                let pick = c.actions[rng.random_range(0..c.actions.len())].clone();
                game.step(&pick).unwrap();
            }
            assert!(codes(&game.state).actions.is_empty());
        }
    }
}

#[test]
fn attack_with_and_choose_attack_indices() {
    let with_energy = |c, types: &[EnergyType]| {
        let mut mon = InPlay::new(c, 0);
        mon.energy = types.iter().map(|&t| energy(t)).collect();
        mon
    };
    let psychic_water = [EnergyType::Psychic, EnergyType::Water];

    // Mew ex Active, Bench [Charmander, Slowpoke]: Tackle of Bench 2 = 97 + 1 · 4 + 1.
    let mut s = base();
    s.players[0].active = Some(with_energy(print("30C", "66"), &psychic_water));
    s.players[0].bench = vec![
        InPlay::new(print("ASC", "20"), 0),
        InPlay::new(print("SCR", "57"), 0),
    ];
    let action = Action::AttackWith { bench: 1, index: 1 };
    assert_eq!(encode_action(&s, &action), 102);
    assert_eq!(ATTACK_WITH + 4 + 1, 102);
    assert_eq!(decode_action(&s, 102), Some(action));
    assert_eq!(
        action_name(&s, 102),
        Some("Attack: Tackle (Bench2)".to_string())
    );

    // Seek Inspiration discards Zeraora: ChooseAttack is answered with Attack(i) = 93 + i.
    let mut s = base();
    s.players[0].active = Some(with_energy(print("SCR", "58"), &psychic_water));
    s.players[0].deck.push(print("DRI", "78"));
    let mut game = Game::from_state(s, 1);
    game.step(&Action::Attack(0)).unwrap();
    assert_eq!(on(&game), vec![ATTACK, ATTACK + 1]);
    assert_eq!(encode_action(&game.state, &Action::Attack(1)), 94);
    assert_eq!(
        action_name(&game.state, 94),
        Some("Attack: Thunder Raid".to_string())
    );
}

#[test]
fn attach_tool_index() {
    let helmet = print("TWM", "158");
    let mut s = base();
    s.players[0].bench.push(InPlay::new(print("SCR", "39"), 0));
    s.players[0].hand = vec![helmet, energy(EnergyType::Fire)];
    let game = Game::from_state(s, 1);
    let mut hand = game.state.players[0].hand.clone();
    hand.sort();
    let pos = hand.iter().position(|&c| c == helmet).unwrap();
    let action = Action::AttachTool {
        card: helmet,
        target: Slot::Bench(0),
    };
    assert_eq!(
        encode_action(&game.state, &action),
        ATTACH_TOOL + pos * 9 + 1
    );
    assert!(on(&game).contains(&(ATTACH_TOOL + pos * 9 + 1)));
    assert_eq!(
        action_name(&game.state, ATTACH_TOOL + pos * 9 + 1),
        Some("AttachTool(Lucky Helmet, Bench1)".to_string())
    );
}

#[test]
fn use_stadium_and_hand_to_deck_top_indices() {
    let (academy, water) = (print("SFA", "54"), energy(EnergyType::Water));
    let mut s = base();
    s.stadium = Some((academy, 1));
    s.players[0].hand = vec![print("ASC", "20"), water];
    let mut game = Game::from_state(s, 1);
    assert!(game.action_mask()[USE_STADIUM]);
    assert_eq!(
        action_name(&game.state, USE_STADIUM),
        Some("UseStadium".to_string())
    );
    game.step(&Action::UseStadium).unwrap();
    assert!(!game.action_mask()[USE_STADIUM]);
    let mut choices = [print("ASC", "20"), water];
    choices.sort();
    let pos = choices.iter().position(|&c| c == water).unwrap();
    assert_eq!(
        encode_action(&game.state, &Action::ChooseCard(water)),
        CHOOSE_CARD + pos
    );
    assert_eq!(on(&game), vec![CHOOSE_CARD, CHOOSE_CARD + 1]);
    assert_eq!(game.observe(0).decision[2], 16);
}

/// Rare Candy (`AttachFromHand`: a Stage 2, then a Basic), evolving from the deck (`Search`: a
/// card, then for Cellular Evolution a Pokémon) and the evolve-from-hand offers (`Yes`) use the
/// existing ranges (docs/interface.md).
#[test]
fn encoding_is_a_bijection_with_evolution() {
    let deck = read("tests/fixtures/evolution.txt");
    let dragapult = read("decks/meta/dragapult.txt");
    let (mut seen, theirs) = check_bijection(&deck, &deck, 0..seeds(150, 400), 5);
    seen.extend(check_bijection(&deck, &dragapult, 1000..1000 + seeds(50, 150), 0).0);
    for kind in [
        "Evolve",
        "Yes",
        "ChooseCard/AttachFromHand",
        "ChooseSlot/AttachFromHand",
        "ChooseCard/Search",
        "ChooseSlot/Search",
    ] {
        assert!(seen.contains(kind), "random games never offered {kind}");
    }
    assert!(theirs, "random games never offered an opponent's slot");
}

/// Games per run, like `tests/fuzz/harness.rs`: the debug build (pre-commit hook) plays a prefix of the
/// release seeds, the release build all of them.
fn seeds(debug: u64, release: u64) -> u64 {
    if cfg!(debug_assertions) {
        debug
    } else {
        release
    }
}

#[test]
fn encoding_is_a_bijection_with_box_zoroark_rayquaza_greninja_decks() {
    let dragapult = read("decks/meta/dragapult.txt");
    let (mirror, versus, sweep) = (seeds(20, 60), seeds(10, 30), seeds(2, 5));
    let mut seen = BTreeSet::new();
    for (i, name) in ["basic-box", "ns-zoroark", "mega-rayquaza", "mega-greninja"]
        .iter()
        .enumerate()
    {
        let deck = read(&format!("decks/meta/{name}.txt"));
        let start = 200 * i as u64;
        seen.extend(check_bijection(&deck, &deck, start..start + mirror, sweep).0);
        let vs = start + 60..start + 60 + versus;
        seen.extend(check_bijection(&deck, &dragapult, vs, 0).0);
    }
    for kind in [
        "PlayBasic/Talonflame",
        "AttackWith/ChooseAttack",
        "ChooseSlot/DiscardBench",
    ] {
        assert!(seen.contains(kind), "random games never offered {kind}");
    }
}

/// Antique fossils use existing action ranges: PlayBasic for the card, UseAbility index 1 to
/// discard it from play (slot · 2 + 1).
#[test]
fn fossil_actions_encode_within_existing_ranges() {
    let cover = print("SCR", "129");
    let mut s = base();
    s.players[0].hand = vec![cover];
    s.players[0].bench = vec![InPlay::new(cover, 0)];
    let game = Game::from_state(s, 1);
    let actions = game.legal_actions();
    let discard = Action::UseAbility {
        slot: Slot::Bench(0),
        index: 1,
    };
    for a in [Action::PlayBasic(cover), discard.clone()] {
        assert!(actions.contains(&a), "{a:?}");
    }
    let mut codes_seen = Vec::new();
    for a in &actions {
        let code = encode_action(&game.state, a);
        assert!(code < ACTION_SPACE);
        assert_eq!(decode_action(&game.state, code).as_ref(), Some(a));
        codes_seen.push(code);
    }
    codes_seen.sort();
    codes_seen.dedup();
    assert_eq!(codes_seen.len(), actions.len());
    assert!(encode_action(&game.state, &discard) >= USE_ABILITY);
}

/// The six newest meta decks, in mirrors and against Dragapult.
#[test]
fn encoding_is_a_bijection_with_the_newest_meta_decks() {
    let dragapult = read("decks/meta/dragapult.txt");
    let (mirror, versus, sweep) = (seeds(20, 60), seeds(10, 30), seeds(2, 5));
    let names = [
        "talonflame-dusknoir",
        "mega-lucario",
        "festival-lead",
        "dragapult-blaziken",
        "lopunny-dudunsparce",
        "mega-charizard-x",
    ];
    for (i, name) in names.iter().enumerate() {
        let deck = read(&format!("decks/meta/{name}.txt"));
        let start = 200 * i as u64;
        check_bijection(&deck, &deck, start..start + mirror, sweep);
        let vs = start + 60..start + 60 + versus;
        check_bijection(&deck, &dragapult, vs, 0);
    }
}
