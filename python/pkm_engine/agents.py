"""Agent interface: anything with act(obs, mask) -> action index."""
import importlib
import inspect
from typing import Callable, Protocol

import numpy as np


class Agent(Protocol):
    """Documentation only: picks a legal action index."""

    def act(self, obs: dict[str, np.ndarray], mask: np.ndarray) -> int: ...


class RandomAgent:
    """Uniform choice among legal actions."""

    def __init__(self, seed: int = 0) -> None:
        self.rng = np.random.default_rng(seed)

    def act(self, obs: dict[str, np.ndarray], mask: np.ndarray) -> int:
        return int(self.rng.choice(np.flatnonzero(mask)))

    def act_batch(self, obs: dict[str, np.ndarray], mask: np.ndarray) -> np.ndarray:
        return np.array([self.rng.choice(np.flatnonzero(row)) for row in mask], dtype=np.int64)


class _FunctionAgent:
    def __init__(self, fn: Callable[[dict[str, np.ndarray], np.ndarray], int]) -> None:
        self.fn = fn

    def act(self, obs: dict[str, np.ndarray], mask: np.ndarray) -> int:
        return int(self.fn(obs, mask))


def load_agent(spec: str) -> Agent:
    """Load 'module:attr': a class (called with no args), an object with act(), or a function."""
    module_name, sep, attr = spec.partition(":")
    if not sep or not module_name or not attr:
        raise ValueError(f"agent spec must look like 'module:attr', got '{spec}'")
    try:
        module = importlib.import_module(module_name)
    except ModuleNotFoundError as e:
        if e.name != module_name.split(".")[0] and e.name != module_name:
            raise  # a missing dependency inside the module, not the module itself
        raise ValueError(f"module '{module_name}' not found") from e
    if not hasattr(module, attr):
        raise ValueError(f"'{module_name}' has no attribute '{attr}'")
    obj = getattr(module, attr)
    if inspect.isclass(obj):
        obj = obj()
    if hasattr(obj, "act"):
        return obj
    if callable(obj):
        return _FunctionAgent(obj)
    raise ValueError(f"'{spec}': attribute is not callable and has no act()")
