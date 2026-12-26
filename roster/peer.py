"""One scoped coach peer. A cached roster is never authority to submit."""

from __future__ import annotations

import json
import os
import sqlite3
from http.client import HTTPConnection
from typing import Any

PATH = "/api/tenants/north/teams/harbor/seasons/2026/roster"
HEADER = {"X-Fjell-Demo": "roster", "Content-Type": "application/json"}
SCOPE = {"tenant": "north", "team": "harbor", "season": "2026"}
PARENTS = [{"kt": kind, "lk": SCOPE[kind]} for kind in ("season", "team", "tenant")]
QUERY = """
query Read($tenant:String!, $team:String!, $season:String!) {
  roster(tenant:$tenant, team:$team, season:$season) {
    view tenant team season revision count
    players {registration {kt pk loc {kt lk}} player {kt pk} name}
  }
}"""
MAX_BYTES = 16_384
Document = dict[str, Any]


class Invalid(ValueError):
    """Do not cache or render a malformed, excessive or misplaced projection."""


class Denied(Exception):
    """A projection is unavailable to this coach. Expose no further details."""


class Stale(Exception):
    """Require a new review before attempting to submit again."""


def require(condition: bool) -> None:
    if not condition:
        raise Invalid("Invalid roster response.")


def unique(pairs: list[tuple[str, Any]]) -> Document:
    result = dict(pairs)
    require(len(result) == len(pairs))
    return result


def integer(n: Any, low: int, high: int = 2147483647) -> bool:
    return type(n) is int and low <= n <= high


def text(s: Any, size: int) -> bool:
    return isinstance(s, str) and bool(s.strip()) and len(s.encode()) <= size


def decode(raw: bytes) -> Document:
    require(len(raw) <= MAX_BYTES)
    obj = json.loads(raw, object_pairs_hook=unique)
    require(isinstance(obj, dict))
    return obj


def validate(view: Document) -> Document:
    require(
        isinstance(view, dict)
        and set(view) == {*SCOPE, "view", "revision", "players", "count"}
    )
    require(all(view[k] == value for k, value in SCOPE.items()))
    require(view["view"] == "eligible-roster/1" and integer(view["revision"], 1))
    players = view["players"]
    require(
        isinstance(players, list)
        and integer(view["count"], 0, 50)
        and len(players) == view["count"]
    )
    previous = -1
    seen = set()
    for member in players:
        require(
            isinstance(member, dict)
            and set(member) == {"registration", "player", "name"}
        )
        require(text(member["name"], 80))
        key = member["registration"]
        require(isinstance(key, dict) and set(key) == {"kt", "pk", "loc"})
        require(key["kt"] == "registration" and key["loc"] == PARENTS)
        require(integer(key["pk"], 0) and key["pk"] > previous)
        previous = key["pk"]
        identity = member["player"]
        require(isinstance(identity, dict) and set(identity) == {"kt", "pk"})
        require(identity["kt"] == "player" and text(identity["pk"], 64))
        require(identity["pk"] not in seen)
        seen.add(identity["pk"])
    return view


def lineup(view: Document) -> Document:
    validate(view)
    return {
        "expectedRevision": view["revision"],
        "players": [p["player"]["pk"] for p in view["players"]],
    }


def request(proposal: Document | None = None, *, graphql: bool = False) -> Document:
    """Only the loopback roster and its bounded GraphQL projection are reachable."""
    port = int(os.environ.get("FJELL_DEMO_PORT", "4317"))
    require(1024 <= port <= 65535 and not (graphql and proposal))
    conn = HTTPConnection("127.0.0.1", port, timeout=8)
    try:
        body = {"query": QUERY, "variables": SCOPE} if graphql else proposal
        conn.request(
            "POST" if body else "GET",
            "/api/graphql" if graphql else PATH,
            json.dumps(body) if body else None,
            HEADER,
        )
        response = conn.getresponse()
        if response.status in (403, 404):
            raise Denied
        if response.status == 409:
            raise Stale
        require(response.status == 200)
        result = decode(response.read(MAX_BYTES + 1))
        if not graphql:
            return result
        errors = result.get("errors")
        if errors:
            require(isinstance(errors, list) and isinstance(errors[0], dict))
            info = errors[0].get("extensions", {})
            if isinstance(info, dict) and info.get("code") == "NOT_FOUND":
                raise Denied
            raise Invalid("GraphQL read failed.")
        data = result.get("data")
        if not isinstance(data, dict) or set(data) != {"roster"}:
            raise Invalid("Missing GraphQL projection.")
        return validate(data["roster"])
    finally:
        conn.close()


class Peer:
    """A single-writer SQLite cache, scoped to one host-selected synthetic coach."""

    def __init__(self, db: sqlite3.Connection):
        self.db = db
        self.db.execute(
            "CREATE TABLE IF NOT EXISTS roster (slot TEXT PRIMARY KEY, revision INTEGER NOT NULL, status TEXT NOT NULL, body BLOB)"
        )
        self.slot = "eligible-roster/1:north:harbor:2026:coach"

    def _state(self) -> tuple[int, str, bytes | None]:
        return self.db.execute(
            "SELECT revision,status,body FROM roster WHERE slot=?", (self.slot,)
        ).fetchone() or (0, "missing", None)

    def _save(self, revision: int, status: str, body: bytes | None = None) -> None:
        with self.db:
            self.db.execute(
                "INSERT OR REPLACE INTO roster VALUES(?,?,?,?)",
                (self.slot, revision, status, body),
            )

    def offline(self) -> Document | None:
        """Return last observed evidence only, without any network request."""
        rev, status, body = self._state()
        if status != "observed" or body is None:
            return None
        view = validate(decode(body))
        require(view["revision"] == rev)
        return view

    def _observe(self, view: Document, *, fresh: bool = False) -> str:
        """Only a live, authorized refresh can reopen an explicitly denied scope."""
        validate(view)
        raw = json.dumps(view, sort_keys=True, ensure_ascii=False).encode()
        require(len(raw) <= MAX_BYTES)
        rev, status, previous = self._state()
        offered = view["revision"]
        if status == "denied" and not fresh:
            raise Denied
        if status == "review" and not fresh:
            raise Stale
        if offered < rev:
            return "older"
        if offered == rev:
            if status == "denied":
                raise Denied
            if previous == raw:
                if status == "review":
                    self._save(rev, "observed", raw)
                return "duplicate"
            self._save(rev, "disputed")
            return "disputed"
        self._save(offered, "observed", raw)
        return "updated"

    def refresh(self, *, graphql: bool = False) -> Document:
        rev, _, _ = self._state()
        try:
            view = request(graphql=graphql)
            status = self._observe(view, fresh=True)
        except Denied:
            self._save(rev, "denied")
            raise
        if status not in ("duplicate", "updated"):
            raise Stale
        return view

    def submit(self) -> int:
        """Never enqueue a write offline. An unknown outcome needs a fresh review."""
        observed = self.offline()
        if observed is None:
            raise Stale
        try:
            result = request(lineup(observed))
        except Stale:
            # A concurrent submission may leave this roster revision unchanged.
            # Keep its bytes for comparison, but require a live read before retry.
            rev, _, body = self._state()
            self._save(rev, "review", body)
            raise
        except Denied:
            self._save(observed["revision"], "denied")
            raise
        require(set(result) == {"accepted", "revision"} and result["accepted"] is True)
        require(
            integer(result["revision"], 1)
            and result["revision"] == observed["revision"]
        )
        return result["revision"]
