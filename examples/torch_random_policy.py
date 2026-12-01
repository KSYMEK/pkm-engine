"""A random PyTorch policy (torch.multinomial over the legal-action mask) plays
1000 games against the built-in random opponent; the win rate should be ~50%.
Needs torch: uv pip install torch
"""
import pkm_engine
import torch

FIRE = open("decks/vanilla-fire.txt", encoding="utf-8").read()
WATER = open("decks/vanilla-water.txt", encoding="utf-8").read()

env = pkm_engine.VecEnv([(FIRE, WATER), (WATER, FIRE)], num_envs=64, seed=0, opponent="random")
batch = env.reset()
wins = games = 0
while games < 1000:
    mask = torch.from_numpy(batch["mask"])
    actions = torch.multinomial(mask.float(), 1).squeeze(1)  # uniform over legal actions
    batch = env.step(actions.numpy())
    done = batch["done"]
    games += int(done.sum())
    wins += int((batch["reward"][done, 0] > 0).sum())
print(f"games: {games}, win rate: {wins / games:.1%}")
