import pkm_engine
import pytest

FIRE = open("decks/vanilla-fire.txt", encoding="utf-8").read()
WATER = open("decks/vanilla-water.txt", encoding="utf-8").read()


def new_game(seed=1):
    return pkm_engine.Game(FIRE, WATER, seed=seed)


def test_hidden_returns_hand_prizes_and_deck_top_first():
    g = new_game()
    hand, prizes, deck = g.hidden(0)
    assert hand == [] and prizes == [] and len(deck) == 60


def test_set_hidden_reorders_the_deck_top_first():
    g = new_game()
    deck = g.hidden(0)[2]
    g.set_hidden(0, [], [], list(reversed(deck)))
    assert g.hidden(0)[2] == list(reversed(deck))


def test_set_hidden_rejects_other_cards_and_keeps_the_state():
    g = new_game()
    before = g.hidden(0)
    with pytest.raises(ValueError):
        g.set_hidden(0, [], [], before[2][1:])
    with pytest.raises(ValueError):
        g.set_hidden(2, [], [], before[2])
    assert g.hidden(0) == before


def test_unknown_card_id_is_a_value_error():
    g = new_game()
    with pytest.raises(ValueError):
        g.set_hidden(0, [10**6], [], [])
    with pytest.raises(ValueError):
        g.force_random_cards([-1])


def test_toss_winner_and_mulligans_only_before_the_deal():
    g = new_game()
    g.set_toss_winner(1)
    assert g.decision_player() == 1
    g.set_mulligans(0, 2)
    g.set_mulligans(1, 0)
    g.step(g.legal_actions()[0])
    with pytest.raises(ValueError):
        g.set_toss_winner(0)
    with pytest.raises(ValueError):
        g.set_mulligans(0, 1)


def test_force_calls_accept_empty_and_filled_queues():
    g = new_game()
    g.force_coins([])
    g.force_coins([True, False])
    g.force_random_cards([])
    g.force_random_cards(g.hidden(1)[2][:1])
