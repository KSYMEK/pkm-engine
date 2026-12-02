"""Search helpers: Game.determinize, Game.clone_many and VecEnv.from_games."""
import glob

import numpy as np
import pkm_engine
import pytest

DECKS = [open(p, encoding="utf-8").read() for p in sorted(glob.glob("decks/meta/*.txt"))]


def random_actions(mask, rng):
    return np.array([rng.choice(np.flatnonzero(row)) for row in mask], dtype=np.int64)


def mid_game_positions(n, rng):
    """`n` copies of random positions after the setup, from random games of the meta decks."""
    out = []
    g = 0
    while len(out) < n:
        game = pkm_engine.Game(DECKS[g % len(DECKS)], DECKS[(g * 7 + 3) % len(DECKS)], seed=g)
        g += 1
        while not game.is_over() and len(out) < n:
            if game.turn() > 0 and rng.random() < 0.05:
                out.append(game.clone())
            game.step(int(rng.choice(game.legal_actions())))
    return out


def test_determinize_keeps_the_movers_actions_and_hand():
    rng = np.random.default_rng(0)
    for i, game in enumerate(mid_game_positions(1000, rng)):
        p = game.decision_player()
        copy = game.clone()
        copy.determinize(p, seed=i)
        assert copy.legal_actions() == game.legal_actions()
        assert copy.hidden(p)[0] == game.hidden(p)[0]
        seen, now = game.observe(p), copy.observe(p)
        assert all(np.array_equal(seen[k], now[k]) for k in seen)


def test_determinize_refuses_the_setup_and_a_bad_player():
    game = pkm_engine.Game(DECKS[0], DECKS[1], seed=0)
    with pytest.raises(ValueError):
        game.determinize(0, seed=1)
    game = mid_game_positions(1, np.random.default_rng(2))[0]
    with pytest.raises(ValueError):
        game.determinize(2, seed=1)


def test_clone_many_gives_independent_copies():
    game = mid_game_positions(1, np.random.default_rng(3))[0]
    copies = game.clone_many(3)
    assert len(copies) == 3
    copies[0].step(copies[0].legal_actions()[0])
    assert copies[1].legal_actions() == game.legal_actions()


@pytest.mark.parametrize("skip_forced", [False, True])
def test_from_games_steps_like_the_games_one_by_one(skip_forced):
    rng = np.random.default_rng(4)
    games = mid_game_positions(8, rng)
    env = pkm_engine.VecEnv.from_games(games, skip_forced=skip_forced)
    first = env.reset()
    b = first
    while True:
        for i, g in enumerate(games):
            obs = g.observe(g.decision_player())
            assert all(np.array_equal(b[k][i], obs[k]) for k in obs)
            assert b["player"][i] == g.decision_player() and b["done"][i] == g.is_over()
            if g.is_over():
                assert b["mask"][i].all()  # any index, ignored
                expected = {0: [1, -1], 1: [-1, 1], -1: [0, 0]}[g.result()]
                assert b["reward"][i].tolist() == expected
            else:
                assert np.array_equal(b["mask"][i], g.action_mask())
        if all(g.is_over() for g in games):
            break
        actions = random_actions(b["mask"], rng)
        for g, a in zip(games, actions):
            if g.is_over():
                continue
            g.step(int(a))
            while skip_forced and len(g.legal_actions()) == 1:
                g.step(g.legal_actions()[0])
        b = env.step(actions)
    again = env.reset()  # back to the given positions
    assert all(np.array_equal(first[k], again[k]) for k in first)


def test_from_games_has_no_decks():
    env = pkm_engine.VecEnv.from_games(mid_game_positions(2, np.random.default_rng(5)))
    with pytest.raises(ValueError):
        env.set_decks((DECKS[0], DECKS[1]))
