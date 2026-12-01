import numpy as np
import pkm_engine
import pytest
from pkm_engine.agents import RandomAgent, load_agent

FIRE = open("decks/vanilla-fire.txt", encoding="utf-8").read()
WATER = open("decks/vanilla-water.txt", encoding="utf-8").read()


class ClassAgent:
    def act(self, obs, mask):
        return int(np.flatnonzero(mask)[0])


OBJ_AGENT = ClassAgent()


def func_agent(obs, mask):
    return int(np.flatnonzero(mask)[-1])


def test_random_agent_picks_legal():
    g = pkm_engine.Game(FIRE, WATER, seed=3)
    agent = RandomAgent(seed=3)
    for _ in range(100):
        if g.is_over():
            break
        mask = g.action_mask()
        a = agent.act(g.observe(g.decision_player()), mask)
        assert mask[a]
        g.step(a)


def test_load_agent_variants():
    mask = np.array([False, True, True])
    assert load_agent("test_agents:ClassAgent").act({}, mask) == 1
    assert load_agent("test_agents:OBJ_AGENT").act({}, mask) == 1
    assert load_agent("test_agents:func_agent").act({}, mask) == 2
    assert load_agent("pkm_engine.agents:RandomAgent").act({}, mask) in (1, 2)


@pytest.mark.parametrize(
    "spec, text",
    [
        ("x", "must look like 'module:attr', got 'x'"),
        ("no_such_mod_xyz:a", "module 'no_such_mod_xyz' not found"),
        ("test_agents:nope", "'test_agents' has no attribute 'nope'"),
        ("test_agents:FIRE", "not callable and has no act()"),
    ],
)
def test_load_agent_errors(spec, text):
    with pytest.raises(ValueError, match=text):
        load_agent(spec)


DRAGAPULT = open("decks/meta/dragapult.txt", encoding="utf-8").read()
SLOWKING = open("decks/meta/slowking.txt", encoding="utf-8").read()


def test_random_act_batch_is_legal():
    env = pkm_engine.VecEnv((DRAGAPULT, SLOWKING), 16, seed=1, opponent="self")
    agent = RandomAgent(1)
    b = env.reset()
    for _ in range(200):
        a = agent.act_batch(b, b["mask"])
        assert a.shape == (16,) and a.dtype == np.int64
        assert b["mask"][np.arange(16), a].all()
        b = env.step(a)
