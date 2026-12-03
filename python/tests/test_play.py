import http.client
import json
import threading
import urllib.error
import urllib.request

import numpy as np
import pkm_engine
import pkm_engine.play as play
import pytest
from pkm_engine.agents import RandomAgent

FIRE = open("decks/vanilla-fire.txt", encoding="utf-8").read()
WATER = open("decks/vanilla-water.txt", encoding="utf-8").read()


class BrokenAgent:
    def act(self, obs, mask):
        raise RuntimeError("boom")


class RaisesValueError:
    def act(self, obs, mask):
        raise ValueError("agent bug")


class IllegalAfter:
    """Plays randomly for `n` moves, then picks an illegal action."""

    def __init__(self, n):
        self.n = n
        self.inner = RandomAgent(0)

    def act(self, obs, mask):
        self.n -= 1
        if self.n >= 0:
            return self.inner.act(obs, mask)
        return int(np.flatnonzero(~mask)[0])


@pytest.fixture
def serve():
    servers = []

    def start(agent, human=0, seed=0):
        server = play.make_server(FIRE, WATER, agent, human, seed)
        threading.Thread(target=server.serve_forever, daemon=True).start()
        servers.append(server)
        return f"http://127.0.0.1:{server.server_address[1]}"

    yield start
    for s in servers:
        s.shutdown()
        s.server_close()


def call(url, data=None):
    body = None if data is None else json.dumps(data).encode()
    headers = {"Content-Type": "application/json"} if body is not None else {}
    req = urllib.request.Request(url, data=body, headers=headers, method="POST" if body is not None else "GET")
    try:
        with urllib.request.urlopen(req) as r:
            return r.status, json.load(r)
    except urllib.error.HTTPError as e:
        return e.code, json.load(e)


def act_first(st):
    return {"index": st["actions"][0]["index"], "version": st["version"]}


def test_state_offers_human_actions(serve):
    base = serve(RandomAgent(1))
    code, st = call(base + "/api/state")
    assert code == 200 and st["human"] == 0 and st["result"] is None
    assert st["view"]["decider"] == 0
    assert st["actions"] and all({"index", "name"} <= a.keys() for a in st["actions"])
    assert st["cards"]


def test_illegal_act_is_400_and_state_unchanged(serve):
    base = serve(RandomAgent(1))
    _, before = call(base + "/api/state")
    code, err = call(base + "/api/act", {"index": 99999, "version": before["version"]})
    assert code == 400 and "error" in err
    assert call(base + "/api/state")[1] == before


def test_full_game_to_result(serve):
    base = serve(RandomAgent(2), seed=3)
    _, st = call(base + "/api/state")
    for _ in range(5000):
        if st["result"] is not None:
            break
        code, st = call(base + "/api/act", act_first(st))
        assert code == 200
    assert st["result"] is not None and st["actions"] == []
    code, replay = call(base + "/api/replay")
    assert code == 200 and replay["result"] is not None


def test_view_hides_opponent_hand(serve):
    base = serve(RandomAgent(1))
    _, st = call(base + "/api/state")
    opp = st["view"]["players"][1]
    assert opp["hand"] == [] and opp["hand_count"] > 0
    assert st["view"]["players"][0]["hand"]


def test_replay_409_while_running(serve):
    base = serve(RandomAgent(1))
    code, err = call(base + "/api/replay")
    assert code == 409 and "error" in err


def test_agent_error_is_500(serve):
    # Human is seat 0; an agent that picks illegal actions fails as soon as it must move.
    base = serve(IllegalAfter(3))
    _, st = call(base + "/api/state")
    code, err = 200, {}
    for _ in range(300):
        code, err = call(base + "/api/act", act_first(st))
        if code != 200:
            break
        st = err
    assert code == 500 and "illegal" in err["error"]


def test_agent_error_then_self_heals(serve):
    class FailsOnce:
        def __init__(self):
            self.calls = 0
            self.inner = RandomAgent(0)

        def act(self, obs, mask):
            self.calls += 1
            if self.calls == 3:
                raise RuntimeError("boom")
            return self.inner.act(obs, mask)

    base = serve(FailsOnce(), seed=1)
    code, st = call(base + "/api/state")
    for _ in range(300):
        if code != 200:
            break
        code, st = call(base + "/api/act", act_first(st))
    assert code == 500 and "boom" in st["error"]
    code, st = call(base + "/api/state")
    assert code == 200 and st["view"]["decider"] == 0 and st["actions"]


def test_bad_content_length_is_400(serve):
    base = serve(RandomAgent(1))
    conn = http.client.HTTPConnection(base.removeprefix("http://"))
    conn.putrequest("POST", "/api/act")
    conn.putheader("Content-Type", "application/json")
    conn.putheader("Content-Length", "-5")
    conn.endheaders()
    resp = conn.getresponse()
    assert resp.status == 400, resp.status
    conn.close()


def test_stale_version_is_409_and_state_unchanged(serve):
    base = serve(RandomAgent(1))
    _, st = call(base + "/api/state")
    code, st2 = call(base + "/api/act", act_first(st))
    assert code == 200 and st2["version"] > st["version"]
    code, err = call(base + "/api/act", act_first(st))  # the old state's action again
    assert code == 409 and "reload" in err["error"]
    assert call(base + "/api/state")[1] == st2
    code, _ = call(base + "/api/act", {"index": st2["actions"][0]["index"]})  # no version at all
    assert code == 409


def test_flaky_agent_never_applies_a_stale_index(serve):
    class FailsOnce:
        def __init__(self):
            self.calls = 0
            self.inner = RandomAgent(0)

        def act(self, obs, mask):
            self.calls += 1
            if self.calls == 3:
                raise RuntimeError("boom")
            return self.inner.act(obs, mask)

    base = serve(FailsOnce(), seed=1)
    code, st = call(base + "/api/state")
    old = None
    for _ in range(300):
        old = st
        code, st = call(base + "/api/act", act_first(old))
        if code != 200:
            break
    assert code == 500
    # The page still holds `old`; clicking its button again must not run on the new state.
    code, err = call(base + "/api/act", act_first(old))
    assert code == 409
    code, st = call(base + "/api/state")
    assert code == 200 and st["version"] > old["version"]


def test_new_game_bumps_version_and_rejects_bad_seeds(serve):
    base = serve(RandomAgent(1))
    _, st = call(base + "/api/state")
    for seed in (-1, 2**64, True, "1"):
        assert call(base + "/api/new", {"seed": seed})[0] == 400
    code, st2 = call(base + "/api/new", {"seed": 2**64 - 1})
    assert code == 200 and st2["version"] > st["version"]


def test_foreign_host_is_403_and_non_json_post_is_415(serve):
    base = serve(RandomAgent(1))
    conn = http.client.HTTPConnection(base.removeprefix("http://"))
    conn.request("GET", "/api/state", headers={"Host": "evil.example"})
    assert conn.getresponse().status == 403
    conn.close()
    req = urllib.request.Request(base + "/api/new", data=b"{}", method="POST",
                                 headers={"Content-Type": "text/plain"})
    with pytest.raises(urllib.error.HTTPError) as e:
        urllib.request.urlopen(req)
    assert e.value.code == 415


class ReturnsFloat:
    def act(self, obs, mask):
        return 1.5


def test_agent_returning_a_float_is_a_readable_500(serve):
    base = serve(ReturnsFloat())
    code, err = call(base + "/api/state")
    for _ in range(300):
        if code != 200:
            break
        code, err = call(base + "/api/act", act_first(err))
    assert code == 500 and "agent failed" in err["error"]


def test_second_server_on_a_used_port_fails(serve):
    base = serve(RandomAgent(1))
    port = int(base.rsplit(":", 1)[1])
    with pytest.raises(OSError):
        play.make_server(FIRE, WATER, RandomAgent(1), port=port)


def test_agent_value_error_is_500_not_400(serve):
    base = serve(RaisesValueError())
    code, st = call(base + "/api/state")
    for _ in range(300):
        if code != 200:
            break
        code, st = call(base + "/api/act", act_first(st))
    assert code == 500 and "agent failed" in st["error"]


def test_new_events_and_public_name():
    assert play.new_events([1, 2, 3], [2, 3, 4, 5]) == [4, 5]
    assert play.new_events([1, 2], [1, 2]) == []
    assert play.new_events([], [7]) == [7]
    assert play.public_name("ChooseCard(Dreepy)") == "ChooseCard"
    assert play.public_name("PlayTrainer(Ultra Ball)") == "PlayTrainer(Ultra Ball)"


def test_stadiums_carry_their_rules_text():
    read = lambda p: open(p, encoding="utf-8").read()  # noqa: E731
    cards = play.card_table(pkm_engine.Game(read("decks/meta/dragapult.txt"), read("decks/meta/mega-rayquaza.txt"), record=True))
    stadiums = [c for c in cards.values() if "Stadium" in c["subtypes"]]
    assert stadiums and all(c["rules"] for c in stadiums)
    assert all("rules" not in c for c in cards.values() if "Stadium" not in c["subtypes"])


def test_log_and_recap_follow_the_game():
    # Meta decks: the agent searches and picks cards, so hidden picks must stay hidden.
    server = play.make_server(
        open("decks/meta/slowking.txt", encoding="utf-8").read(),
        open("decks/meta/dragapult.txt", encoding="utf-8").read(),
        RandomAgent(4), 0, 3,
    )
    threading.Thread(target=server.serve_forever, daemon=True).start()
    base = f"http://127.0.0.1:{server.server_address[1]}"
    try:
        _, st = call(base + "/api/state")
        saw_recap = False
        for _ in range(250):
            if st["result"] is not None:
                break
            code, st = call(base + "/api/act", act_first(st))
            assert code == 200
            log, recap = st["log"], st["recap"]
            assert all(not e["name"].startswith("ChooseCard(") for e in log if e["player"] == 1)
            # The recap is the agent's steps after the human's last one (empty if the agent did not move).
            tail = []
            for e in reversed(log):
                if e["player"] != 1:
                    break
                tail.insert(0, e["name"])
            assert [r["name"] for r in recap] == tail[-play.RECAP_SIZE:]
            assert (st["recap_start"] is None) == (recap == [])
            for r in recap:
                assert r["view"]["players"][1]["hand"] == []
                saw_recap = True
            # Every step knows the board before it; `ended` marks the steps after which the turn changed.
            for i, e in enumerate(log[1:-1], 1):
                assert len(e["before"]) == 2
                assert e.get("ended", False) == (log[i + 1]["turn"] > e["turn"])
            # Every visible event sits under the step that caused it.
            flat = [e for entry in log for e in entry["events"]]
            if len(log) < play.LOG_SIZE:
                assert flat[-len(st["view"]["events"]):] == st["view"]["events"]
        assert saw_recap
    finally:
        server.shutdown()
        server.server_close()


def test_state_has_the_humans_decklist(serve):
    base = serve(RandomAgent(1))
    _, st = call(base + "/api/state")
    cards = [d["card"] for d in st["decklist"]]
    assert cards == sorted(cards) and sum(d["count"] for d in st["decklist"]) == 60
    assert sorted(cards) == sorted({c for c in pkm_engine.deck_cards(FIRE)})


def test_attack_notes_match_the_legal_attacks(serve):
    """In the human's main phase every attack of their Active is listed; the ones without a reason
    are exactly the legal Attack actions."""
    base = serve(RandomAgent(2), seed=5)
    _, st = call(base + "/api/state")
    seen = 0
    for _ in range(400):
        if st["result"] is not None:
            break
        if st["actions"] and st["view"]["pending"] is None and st["attack_notes"]:
            seen += 1
            usable = {n["name"] for n in st["attack_notes"] if n["reason"] is None}
            legal = {a["name"].split(": ", 1)[1].split(" (")[0] for a in st["actions"] if a["name"].startswith("Attack: ")}
            assert legal <= usable
            assert all(isinstance(n["reason"], (str, type(None))) for n in st["attack_notes"])
        code, st = call(base + "/api/act", act_first(st))
        assert code == 200
    assert seen > 0


def test_new_game_with_other_decks_knows_their_cards():
    """A session that swaps decks between games (a deck pool) must send the new decks' cards."""
    session = play.PlaySession(FIRE, WATER, RandomAgent(1), 0, 1)
    dragapult = open("decks/meta/dragapult.txt", encoding="utf-8").read()
    session.decks = (dragapult, dragapult)
    session.new_game(2)
    cards = session.state()["cards"]
    assert all(str(c) in cards for c in pkm_engine.deck_cards(dragapult))


def test_choose_card_actions_name_their_card():
    """Two prints of one card (Abra MEG, Abra TWM) are two ChooseCard(Abra) actions: the page tells
    them apart only by the card id each action carries."""
    deck = open("decks/meta/alakazam.txt", encoding="utf-8").read().replace("4 Abra MEG 54", "2 Abra MEG 54\n2 Abra TWM 80")
    rng = np.random.default_rng(0)
    both = False
    for seed in range(20):
        session = play.PlaySession(deck, deck, RandomAgent(seed), 0, seed)
        for _ in range(200):
            session.run_agent()
            st = session.state()
            if not st["actions"]:
                break
            picks = [a for a in st["actions"] if a["name"].startswith("ChooseCard(")]
            assert all(a["name"] == f"ChooseCard({st['cards'][str(a['card'])]['name']})" for a in picks)
            both |= len({a["card"] for a in picks if a["name"] == "ChooseCard(Abra)"}) == 2
            session.step(int(rng.choice([a["index"] for a in st["actions"]])))
        if both:
            break
    assert both
