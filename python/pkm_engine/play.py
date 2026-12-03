"""Local game server: a human plays in the browser against a Python agent.

Run: python -m pkm_engine.play --deck-a A.txt --deck-b B.txt [--agent module:attr]
"""
import argparse
import collections
import json
import mimetypes
import operator
import sys
import threading
import webbrowser
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
from typing import Any, Callable

from pkm_engine import Game, card_data_json, deck_cards
from pkm_engine.agents import Agent, load_agent

DEFAULT_VIEWER_DIR = Path(__file__).resolve().parents[2] / "viewer"
CONTENT_TYPES = {
    ".html": "text/html; charset=utf-8",
    ".js": "text/javascript; charset=utf-8",
    ".css": "text/css; charset=utf-8",
    ".json": "application/json",
    ".png": "image/png",
}


LOG_SIZE = 200  # action groups kept for the page's log
RECAP_SIZE = 40  # agent actions kept for the page's turn recap


def new_events(old: list[Any], new: list[Any]) -> list[Any]:
    """Events in `new` that were not in `old`. Both are the last visible events (capped), so the end
    of `old` overlaps the start of `new`: take the longest such overlap and return the rest."""
    for k in range(min(len(old), len(new)), 0, -1):
        if old[len(old) - k :] == new[:k]:
            return new[k:]
    return new


def public_name(name: str) -> str:
    """The agent's action as the human may see it: which card it picked stays hidden (like the
    replay viewer's "chose a card")."""
    return "ChooseCard" if name.startswith("ChooseCard(") else name


def board(view: dict[str, Any]) -> list[list[Any]]:
    """Per player, the Pokémon in play as [top card, Special Conditions]: the Active first (None
    when empty), then the Bench. The page names the places an action names ("Bench2") with it."""

    def mon(m: dict[str, Any] | None) -> list[Any] | None:
        return None if m is None else [m["cards"][-1], m["conditions"]]

    return [[mon(p["active"])] + [mon(m) for m in p["bench"]] for p in view["players"]]


def card_table(game: Game) -> dict[str, Any]:
    """The cards of both decks for the page; a Stadium also gets its rules text."""
    cards = json.loads(game.cards_json())
    data = {c["id"]: c for c in json.loads(card_data_json())["cards"]}
    for cid, c in cards.items():
        if "Stadium" in c["subtypes"]:
            c["rules"] = data[int(cid)]["rules"]
    return cards


class AgentError(Exception):
    """The agent raised or returned an illegal action."""


class StaleError(Exception):
    """The browser acted on a state that is no longer current."""


class PlayServer(ThreadingHTTPServer):
    # On Windows SO_REUSEADDR lets a second server steal a port that is in use.
    allow_reuse_address = sys.platform != "win32"


class PlaySession:
    """One game: the human at seat `human`, the agent at the other seat. Guarded by `lock`."""

    def __init__(self, deck_a: str, deck_b: str, agent: Agent, human: int, seed: int) -> None:
        self.decks = (deck_a, deck_b)
        self.agent = agent
        self.human = human
        self.lock = threading.Lock()
        self.game = Game(deck_a, deck_b, seed=seed, record=True)
        self.cards = card_table(self.game)  # rebuilt by new_game: a subclass may swap the decks
        self.version = 0  # +1 on every applied step and new game: lets the page detect a stale view
        # The human's own decklist is public to them (the page deduces Prize cards from it).
        counts = collections.Counter(deck_cards(self.decks[human]))
        self.decklist = [{"card": c, "count": n} for c, n in sorted(counts.items())]
        self.reset_log()

    def view(self) -> dict[str, Any]:
        return json.loads(self.game.view_json(self.human))

    def reset_log(self) -> None:
        """Every step is logged as {turn, player, name, events, before}: the events it caused that
        the human can see and the Pokémon in play before it (`board`). Optional keys: `prompt` (the
        decision it answered), `forced` (it was the only legal action) and `ended` (the turn ended
        during it, so its last events are the end of the turn and the next turn's draw). `recap`
        holds the agent's steps since the human's last one, each with the human's view after it
        (`recap_start` = the view before the first)."""
        self.last_view = self.view()
        self.log: list[dict[str, Any]] = [
            {"turn": 0, "player": None, "name": "Start of the game", "events": self.last_view["events"]}
        ]
        self.recap: list[dict[str, Any]] = []
        self.recap_start: dict[str, Any] | None = None

    def new_game(self, seed: int) -> None:
        self.game = Game(*self.decks, seed=seed, record=True)
        self.cards = card_table(self.game)
        self.version += 1
        self.reset_log()

    def step(self, index: int) -> None:
        game = self.game
        player, turn, name = game.decision_player(), game.turn(), game.action_name(index)
        # The decision being answered: its text names the card (public, unlike the agent's picks).
        prompt = json.loads(game.view_json(player))["pending"]
        forced = len(game.legal_actions()) == 1
        game.step(index)
        self.version += 1
        before, self.last_view = self.last_view, self.view()
        if player != self.human:
            name = public_name(name)
        events = new_events(before["events"], self.last_view["events"])
        entry = {"turn": turn, "player": player, "name": name, "events": events, "before": board(before)}
        if prompt:
            entry["prompt"] = prompt
        if forced:
            entry["forced"] = True
        if game.turn() > turn:
            entry["ended"] = True
        self.log = (self.log + [entry])[-LOG_SIZE:]
        if player == self.human:
            self.recap, self.recap_start = [], None
            return
        snapshot = {**self.last_view, "events": []}  # the entry already has the events
        if not self.recap:
            self.recap_start = {**before, "events": []}
        self.recap.append({**entry, "view": snapshot})
        if len(self.recap) > RECAP_SIZE:
            self.recap_start = self.recap.pop(0)["view"]

    def run_agent(self) -> None:
        """Play agent decisions until the human decides or the game ends."""
        seat = 1 - self.human
        while not self.game.is_over() and self.game.decision_player() == seat:
            mask = self.game.action_mask()
            try:
                index = operator.index(self.agent.act(self.game.observe(seat), mask))
            except Exception as e:
                raise AgentError(f"agent failed: {e!r}") from e
            if not 0 <= index < len(mask) or not mask[index]:
                raise AgentError(f"agent chose illegal action {index}")
            self.step(index)

    def state(self) -> dict[str, Any]:
        game = self.game
        mine = game.decision_player() == self.human and not game.is_over()
        names = game.legal_action_names() if mine else []
        actions = [{"index": i, "name": n} for i, n in names]
        # A ChooseCard action also gets its card's id: the page can't tell two prints with one name
        # apart. `choices` holds them as id + 1 (0 = empty), in the order of the actions' indices.
        picks = sorted((a for a in actions if a["name"].startswith("ChooseCard(")), key=lambda a: a["index"])
        if picks:
            ids = [int(c) - 1 for c in game.observe(self.human)["choices"] if c]
            for a, card in zip(picks, ids, strict=True):
                a["card"] = card
        result = json.loads(game.replay_json())["result"] if game.is_over() else None
        return {
            "view": json.loads(game.view_json(self.human)),
            "cards": self.cards,
            "human": self.human,
            "actions": actions,
            "result": result,
            "version": self.version,
            "log": self.log,
            "recap": self.recap,
            "recap_start": self.recap_start,
            "decklist": self.decklist,
            # Each attack of the human's Active and why it can't be used now (None: it can).
            "attack_notes": [{"name": n, "reason": r} for n, r in game.attack_blockers(self.human)] if mine else [],
        }


def make_server(
    deck_a: str,
    deck_b: str,
    agent: Agent,
    human_seat: int = 0,
    seed: int = 0,
    port: int = 0,
    viewer_dir: Path | None = None,
) -> PlayServer:
    """Build the server (not started). The agent first moves on the first request."""
    session = PlaySession(deck_a, deck_b, agent, human_seat, seed)
    root = (viewer_dir or DEFAULT_VIEWER_DIR).resolve()

    class Handler(BaseHTTPRequestHandler):
        def log_message(self, format: str, *args: Any) -> None:
            pass

        def send(self, code: int, body: bytes, content_type: str) -> None:
            self.send_response(code)
            self.send_header("Content-Type", content_type)
            self.send_header("Content-Length", str(len(body)))
            self.send_header("Cache-Control", "no-store")
            self.end_headers()
            self.wfile.write(body)

        def send_json(self, code: int, data: Any) -> None:
            self.send(code, json.dumps(data).encode("utf-8"), "application/json")

        def send_error_json(self, e: Exception) -> None:
            if isinstance(e, AgentError):  # first: an agent's own ValueError is never a bad request
                self.send_json(500, {"error": str(e)})
            elif isinstance(e, StaleError):
                self.send_json(409, {"error": str(e)})
            elif isinstance(e, ValueError):
                self.send_json(400, {"error": str(e)})
            else:
                self.send_json(500, {"error": f"internal error: {type(e).__name__}: {e}"})

        def send_file(self, rel: str) -> None:
            path = (root / rel).resolve()
            if not path.is_relative_to(root) or not path.is_file():
                self.send_json(404, {"error": f"not found: {rel} (viewer dir: {root})"})
                return
            kind = CONTENT_TYPES.get(path.suffix) or mimetypes.guess_type(path.name)[0]
            self.send(200, path.read_bytes(), kind or "application/octet-stream")

        def allowed_host(self) -> bool:
            """Only our own address: a web page on another origin cannot reach this server by DNS rebinding."""
            port = self.server.server_address[1]
            if self.headers.get("Host") in (f"127.0.0.1:{port}", f"localhost:{port}"):
                return True
            self.send_json(403, {"error": "bad Host header"})
            return False

        def do_GET(self) -> None:
            if not self.allowed_host():
                return
            path = self.path.split("?")[0]
            if path == "/":
                self.send_file("play.html")
            elif path.startswith("/viewer/"):
                self.send_file(path[len("/viewer/") :])
            elif path == "/api/state":
                with session.lock:
                    try:
                        session.run_agent()  # self-heals after an earlier agent error
                        self.send_json(200, session.state())
                    except Exception as e:
                        self.send_error_json(e)
            elif path == "/api/replay":
                with session.lock:
                    if not session.game.is_over():
                        self.send_json(409, {"error": "the replay is available after the game ends"})
                    else:
                        try:
                            self.send(200, session.game.replay_json().encode("utf-8"), "application/json")
                        except Exception as e:
                            self.send_error_json(e)
            else:
                self.send_json(404, {"error": f"not found: {path}"})

        def do_POST(self) -> None:
            if not self.allowed_host():
                return
            if (self.headers.get("Content-Type") or "").split(";")[0].strip().lower() != "application/json":
                self.send_json(415, {"error": "Content-Type must be application/json"})
                return
            try:
                length = int(self.headers.get("Content-Length") or 0)
                if length < 0:
                    raise ValueError("negative Content-Length")
                body = json.loads(self.rfile.read(length) or b"{}")
                if not isinstance(body, dict):
                    raise ValueError("body must be a JSON object")
            except ValueError as e:
                self.send_json(400, {"error": f"bad JSON: {e}"})
                return
            path = self.path.split("?")[0]
            if path not in ("/api/act", "/api/new"):
                self.send_json(404, {"error": f"not found: {path}"})
                return
            with session.lock:
                try:
                    if path == "/api/act":
                        self.act(body)
                    else:
                        self.new(body)
                except Exception as e:
                    self.send_error_json(e)
                    return
                self.send_json(200, session.state())

        def act(self, body: dict[str, Any]) -> None:
            index = body.get("index")
            version = body.get("version")
            session.run_agent()  # a retry after an agent error must unstick the game
            if version != session.version:
                raise StaleError("state changed, reload")
            game = session.game
            if game.is_over() or game.decision_player() != session.human:
                raise ValueError("it is not your move")
            legal = [i for i, _ in game.legal_action_names()]
            if not isinstance(index, int) or isinstance(index, bool) or index not in legal:
                raise ValueError(f"action {index!r} is not legal now")
            session.step(index)
            session.run_agent()

        def new(self, body: dict[str, Any]) -> None:
            seed = body.get("seed", 0)
            if not isinstance(seed, int) or isinstance(seed, bool) or not 0 <= seed < 2**64:
                raise ValueError("seed must be an integer from 0 to 2**64 - 1")
            session.new_game(seed)
            session.run_agent()

    return PlayServer(("127.0.0.1", port), Handler)


def main(load: Callable[[str], Agent] = load_agent) -> None:
    p = argparse.ArgumentParser(description="Play pkm-engine in the browser against an agent.")
    p.add_argument("--deck-a", required=True, type=Path)
    p.add_argument("--deck-b", required=True, type=Path)
    p.add_argument("--agent", default="pkm_engine.agents:RandomAgent")
    p.add_argument("--human-seat", type=int, default=0, choices=[0, 1])
    p.add_argument("--seed", type=int, default=0)
    p.add_argument("--port", type=int, default=8766)
    p.add_argument("--viewer-dir", type=Path, default=DEFAULT_VIEWER_DIR)
    p.add_argument("--open", action="store_true", help="open the browser")
    args = p.parse_args()
    if not args.viewer_dir.is_dir():
        p.error(f"viewer dir not found: {args.viewer_dir}")
    try:
        deck_a = args.deck_a.read_text(encoding="utf-8")
        deck_b = args.deck_b.read_text(encoding="utf-8")
        agent = load(args.agent)
        server = make_server(deck_a, deck_b, agent, args.human_seat, args.seed, args.port, args.viewer_dir)
    except OSError as e:
        if e.filename is None:  # not a file error, so the bind failed
            p.error(f"port {args.port} is in use, choose another with --port")
        p.error(str(e))
    except ValueError as e:
        p.error(str(e))
    url = f"http://127.0.0.1:{server.server_address[1]}/"
    print(f"pkm-engine play server: {url}  (Ctrl+C to stop)", flush=True)
    if args.open:
        webbrowser.open(url)
    try:
        server.serve_forever()
    except KeyboardInterrupt:
        pass
    finally:
        server.server_close()


if __name__ == "__main__":
    main()
