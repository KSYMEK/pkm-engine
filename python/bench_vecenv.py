"""Throughput of VecEnv.step with random legal actions: 1024 envs, 200 steps."""
import time

import numpy as np
import pkm_engine

FIRE = open("decks/vanilla-fire.txt", encoding="utf-8").read()
WATER = open("decks/vanilla-water.txt", encoding="utf-8").read()
N, STEPS = 1024, 200

env = pkm_engine.VecEnv((FIRE, WATER), num_envs=N, seed=0)
rng = np.random.default_rng(0)
batch = env.reset()
step_time = 0.0
for _ in range(STEPS):
    actions = np.argmax(batch["mask"] * rng.random(batch["mask"].shape), axis=1)
    t = time.perf_counter()
    batch = env.step(actions)
    step_time += time.perf_counter() - t
print(f"env-steps/s: {N * STEPS / step_time:,.0f}")
print(f"env.step({N} envs): {step_time / STEPS * 1000:.2f} ms")
