import random

import numpy as np
import pkm_engine
import pytest

FIRE = open("decks/vanilla-fire.txt", encoding="utf-8").read()
WATER = open("decks/vanilla-water.txt", encoding="utf-8").read()


TRAINERS = open("tests/fixtures/fire-trainers.txt", encoding="utf-8").read()


def test_constants():
    assert pkm_engine.ENCODING_VERSION == 7 and pkm_engine.ACTION_SPACE_SIZE == 1951 and pkm_engine.NUM_CARD_TOKENS > 2000


def test_full_random_game():
    g = pkm_engine.Game(FIRE, WATER, seed=1)
    rng = random.Random(1)
    steps = 0
    while not g.is_over():
        acts = g.legal_actions()
        m = g.action_mask()
        assert m.dtype == bool and m.shape == (1951,) and sorted(np.flatnonzero(m).tolist()) == sorted(acts)
        g.step(rng.choice(acts))
        steps += 1
    assert g.result() in (0, 1, -1) and steps > 10


V7_SHAPES = {"hand": ((60,), np.int32), "discard": ((2, 60), np.int32), "decklist": ((60,), np.int32),
             "deck_cards": ((60,), np.int32), "pokemon": ((2, 9, 5), np.int32),
             "energy": ((2, 9, 16), np.int32), "pokemon_feats": ((2, 9, 34), np.float32),
             "global": ((29,), np.float32), "stadium": ((1,), np.int32), "decision": ((3,), np.int32),
             "choices": ((64,), np.int32), "events": ((32, 4), np.int32),
             "deck_top": ((1,), np.int32), "deck_top_2": ((1,), np.int32), "prizes": ((2, 6), np.int32)}


def test_observation_shapes():
    o = pkm_engine.Game(FIRE, WATER, seed=2).observe(0)
    assert {k: (v.shape, v.dtype) for k, v in o.items()} == V7_SHAPES
    assert list(o)[-1] == "prizes"  # new keys go at the end


def sorted_tokens(deck_text):
    return sorted(card + 1 for card in pkm_engine.deck_cards(deck_text))


def test_decklist_and_deck_cards_stay_with_their_owner():
    """Each seat sees only its own list; its deck (sorted) only while it decides in its own deck search."""
    rng = random.Random(3)
    lists = {0: sorted_tokens(TRAINERS), 1: sorted_tokens(FIRE)}
    assert lists[0] != lists[1]
    searches = 0
    for seed in range(10):
        g = pkm_engine.Game(TRAINERS, FIRE, seed=seed)
        while not g.is_over():
            me = g.decision_player()
            for p in (0, 1):
                o = g.observe(p)
                assert o["decklist"].tolist() == lists[p]
                deck = o["deck_cards"]
                if p != me or not deck.any():
                    assert not deck.any()
                    continue
                searches += 1
                assert o["decision"][0] == 8 and o["decision"][2] in (3, 4)  # Search / SearchEach + 1
                cards = deck[deck > 0]
                assert len(cards) == o["global"][4] and (np.diff(cards) >= 0).all()  # whole deck, sorted
                assert not deck[len(cards):].any()
                assert set(cards.tolist()) <= set(lists[p])
            g.step(rng.choice(g.legal_actions()))
    assert searches > 5


def test_effect_decisions_show_source_and_choices():
    """Random games with Trainers and Abilities reach effect decisions (code 8)."""
    rng = random.Random(7)
    effects = 0
    for seed in range(20):
        g = pkm_engine.Game(TRAINERS, TRAINERS, seed=seed)
        while not g.is_over():
            me = g.decision_player()
            mine, theirs = g.observe(me), g.observe(1 - me)
            if mine["decision"][0] == 8:
                effects += 1
                # [code, source token, prompt kind + 1]: the same for both players.
                assert mine["decision"][1] > 0 and mine["decision"][2] > 0
                assert (theirs["decision"] == mine["decision"]).all()
                assert not theirs["choices"].any()
            g.step(rng.choice(g.legal_actions()))
    assert effects > 20


def test_illegal_action_raises_and_keeps_state():
    g = pkm_engine.Game(FIRE, WATER, seed=3)
    before = g.observe(0)
    with pytest.raises(ValueError):
        g.step(3)  # EndTurn during the turn-order choice
    after = g.observe(0)
    assert all(np.array_equal(before[k], after[k]) for k in before)


def test_bad_deck_message():
    with pytest.raises(ValueError, match="deck A"):
        pkm_engine.Game(open("tests/fixtures/bad-deck.txt", encoding="utf-8").read(), WATER)


def test_clone_is_independent():
    g = pkm_engine.Game(FIRE, WATER, seed=4)
    c = g.clone()
    c.step(c.legal_actions()[0])
    assert g.turn() == 0 and g.legal_actions() == [0, 1]


def test_action_name_and_result_ongoing():
    g = pkm_engine.Game(FIRE, WATER, seed=5)
    assert g.action_name(0) == "GoFirst" and g.result() is None
    with pytest.raises(ValueError, match="3"):
        g.action_name(3)
    with pytest.raises(ValueError, match="5000"):
        g.step(5000)


def test_card_names_map_tokens():
    names = pkm_engine.card_names()
    assert len(names) == pkm_engine.NUM_CARD_TOKENS and names[0] == ""
    g = pkm_engine.Game(open("decks/vanilla-fire.txt", encoding="utf-8").read(),
                      open("decks/vanilla-water.txt", encoding="utf-8").read(), seed=0)
    while g.observe(0)["hand"].max() == 0 and not g.is_over():  # setup: hands may not be dealt yet
        g.step(g.legal_actions()[0])
    token = int(g.observe(0)["hand"].max())
    assert names[token] != ""


def test_replay_json():
    import json

    g = pkm_engine.Game(FIRE, WATER, seed=4, record=True)
    rng = random.Random(4)
    steps = 0
    while not g.is_over():
        g.step(rng.choice(g.legal_actions()))
        steps += 1
    r = json.loads(g.replay_json())
    assert r["version"] == 1 and len(r["steps"]) == steps + 1 and r["labels"] == ["A", "B"]
    with pytest.raises(ValueError):
        pkm_engine.Game(FIRE, WATER).replay_json()


def test_opponent_hand_decisions_have_the_right_kind_and_decider():
    """Eri / Energy Swatter (23: the player looks), Xerosic / Hand Trimmer (24: THEY discard)."""
    deck = open("tests/fixtures/opp-hand.txt", encoding="utf-8").read()
    rng = random.Random(3)
    seen = {23: 0, 24: 0}
    for seed in range(60):
        g = pkm_engine.Game(deck, deck, seed=seed)
        while not g.is_over():
            me = g.decision_player()
            mine, theirs = g.observe(me), g.observe(1 - me)
            kind = int(mine["decision"][2])
            if mine["decision"][0] == 8 and kind in seen:
                seen[kind] += 1
                # Only the decider sees the candidates; the other player sees none.
                assert mine["choices"].any() and not theirs["choices"].any()
                if kind == 24:
                    # The candidates are cards of the decider's own hand.
                    hand = set(mine["hand"][mine["hand"] > 0].tolist())
                    assert set(mine["choices"][mine["choices"] > 0].tolist()) <= hand
            g.step(rng.choice(g.legal_actions()))
    assert seen[23] > 0 and seen[24] > 0, seen
