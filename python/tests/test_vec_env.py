import json

import numpy as np
import pkm_engine
import pytest

FIRE = open("decks/vanilla-fire.txt", encoding="utf-8").read()
WATER = open("decks/vanilla-water.txt", encoding="utf-8").read()


def random_actions(mask, rng):
    return np.array([rng.choice(np.flatnonzero(row)) for row in mask], dtype=np.int64)


TRAINERS = open("tests/fixtures/fire-trainers.txt", encoding="utf-8").read()
DRAGAPULT = open("decks/meta/dragapult.txt", encoding="utf-8").read()
NUM_EVENT_KINDS = 23  # docs/interface.md: event rows hold kind + 1 in 1..=23, 0 = empty row


def test_shapes_and_dtypes():
    env = pkm_engine.VecEnv((FIRE, WATER), num_envs=16, seed=0)
    b = env.reset()
    assert env.num_envs == 16
    assert b["hand"].shape == (16, 60) and b["mask"].shape == (16, 1951) and b["mask"].dtype == bool
    assert b["reward"].shape == (16, 2) and b["done"].dtype == bool and b["player"].dtype == np.int32
    assert b["reward"].dtype == np.float32 and b["player"].shape == (16,)
    assert b["truncated"].shape == (16,) and b["truncated"].dtype == bool
    assert b["pokemon"].shape == (16, 2, 9, 5) and b["pokemon_feats"].shape == (16, 2, 9, 34)
    assert b["global"].shape == (16, 29) and b["decision"].shape == (16, 3) and b["events"].shape == (16, 32, 4)
    assert b["decklist"].shape == (16, 60) and b["deck_cards"].shape == (16, 60)
    assert b["deck_top"].shape == (16, 1) and b["deck_top_2"].shape == (16, 1)
    assert b["prizes"].shape == (16, 2, 6) and b["prizes"].dtype == np.int32
    assert b["events"].dtype == np.int32


def test_effect_games_run_and_truncated_implies_done():
    env = pkm_engine.VecEnv((TRAINERS, TRAINERS), num_envs=16, seed=3, opponent="self")
    rng = np.random.default_rng(3)
    b = env.reset()
    effects = finished = 0
    for _ in range(2000):
        b = env.step(random_actions(b["mask"], rng))
        assert not (b["truncated"] & ~b["done"]).any()
        effects += int((b["decision"][:, 0] == 8).sum())
        finished += int(b["done"].sum())
    assert effects > 50 and finished > 0


def test_dragapult_events_are_logged():
    env = pkm_engine.VecEnv((DRAGAPULT, DRAGAPULT), num_envs=8, seed=5)
    rng = np.random.default_rng(5)
    b = env.reset()
    for _ in range(30):
        b = env.step(random_actions(b["mask"], rng))
    rows = b["events"]
    kinds = rows[:, :, 0]
    assert (kinds > 0).sum() > 8  # every env has logged something
    assert ((kinds >= 0) & (kinds <= NUM_EVENT_KINDS)).all()
    assert np.isin(rows[:, :, 1], [0, 1]).all()  # 0 me / 1 opponent
    assert (rows[kinds == 0] == 0).all()  # empty rows are all zero


@pytest.mark.parametrize("opponent", ["random", "self"])
@pytest.mark.parametrize("skip_forced", [False, True])
def test_buffers_under_right_keys(opponent, skip_forced):
    env = pkm_engine.VecEnv((FIRE, WATER), num_envs=8, seed=0, opponent=opponent, skip_forced=skip_forced)
    b = env.reset()
    if opponent == "self":  # a random bot may already have moved past ChooseTurnOrder
        assert (b["decision"] == [1, 0, 0]).all()  # every game starts at ChooseTurnOrder, no effect
    assert (b["stadium"] == 0).all()
    assert (b["global"][:, 2] == 1).all()  # i_decide


def test_many_games_finish():
    env = pkm_engine.VecEnv([(FIRE, WATER), (WATER, FIRE)], num_envs=32, seed=1, opponent="random")
    rng = np.random.default_rng(1)
    b = env.reset()
    finished = 0
    for _ in range(3000):
        b = env.step(random_actions(b["mask"], rng))
        finished += int(b["done"].sum())
        assert (b["player"] == 0).all()
    assert finished > 32


def test_illegal_action_raises():
    env = pkm_engine.VecEnv((FIRE, WATER), num_envs=4, seed=2)
    b = env.reset()
    bad = random_actions(b["mask"], np.random.default_rng(0))
    bad[2] = int(np.flatnonzero(~b["mask"][2])[0])
    with pytest.raises(ValueError, match="env 2"):
        env.step(bad)


def test_bad_arguments():
    with pytest.raises(ValueError):
        pkm_engine.VecEnv((FIRE, WATER), num_envs=2, opponent="nope")
    env = pkm_engine.VecEnv((FIRE, WATER), num_envs=2)
    env.reset()
    with pytest.raises(ValueError):
        env.step([0])


def test_negative_action_reports_original_value():
    env = pkm_engine.VecEnv((FIRE, WATER), num_envs=2)
    env.reset()
    with pytest.raises(ValueError, match="-1"):
        env.step([-1, 0])
    g = pkm_engine.Game(FIRE, WATER, seed=0)
    with pytest.raises(ValueError, match="-1"):
        g.step(-1)
    with pytest.raises(ValueError, match="-1"):
        g.action_name(-1)


def test_card_data_json_matches_tokens():
    assert len(json.loads(pkm_engine.card_data_json())["cards"]) == pkm_engine.NUM_CARD_TOKENS - 1


def test_set_decks_validates():
    env = pkm_engine.VecEnv((FIRE, WATER), num_envs=2)
    b = env.reset()
    with pytest.raises(ValueError):
        env.set_decks([])
    with pytest.raises(ValueError):
        env.set_decks((FIRE, "1 Nope XXX 1"))
    env.set_decks((WATER, WATER))
    env.step(random_actions(b["mask"], np.random.default_rng(0)))


def test_new_validates_every_pair():
    with pytest.raises(ValueError):
        pkm_engine.VecEnv([(FIRE, WATER), ("1 Nope XXX 1", WATER)], num_envs=1)
