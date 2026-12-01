"""pkm-engine: Pokemon TCG rules engine (native core in `pkm_engine._core`)."""
# `import *` skips nothing public; the explicit names document the API and keep linters quiet.
from ._core import *  # noqa: F401,F403
from ._core import ACTION_SPACE_SIZE, ENCODING_VERSION, NUM_CARD_TOKENS, Game, VecEnv, card_data_json, card_names, deck_cards

__all__ = ["ACTION_SPACE_SIZE", "ENCODING_VERSION", "NUM_CARD_TOKENS", "Game", "VecEnv", "card_data_json", "card_names", "deck_cards"]
