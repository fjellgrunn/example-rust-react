"""Exercise the opt-in roster on a disposable loopback database only."""

from __future__ import annotations

import json
import os
import signal
import socket
import sqlite3
import subprocess
import sys
import time
from collections.abc import Iterator
from concurrent.futures import ThreadPoolExecutor
from contextlib import closing, contextmanager
from http.client import HTTPConnection
from pathlib import Path
from tempfile import TemporaryDirectory
from unittest import TestCase

from peer import HEADER, PATH, Denied, Peer, Stale, lineup

PORT = int(os.environ.get("FJELL_DEMO_PORT", "4317"))
BINARY = os.environ["FJELL_ROSTER_BIN"]


def require(condition: bool, failure: str) -> None:
    if not condition:
        raise RuntimeError(failure)


@contextmanager
def service(*, away: bool = False) -> Iterator[None]:
    require(1024 <= PORT <= 65535, "Choose an unprivileged port.")
    with socket.socket() as check:
        check.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
        check.bind(("127.0.0.1", PORT))
    with subprocess.Popen([BINARY, "--roster-away" if away else "--roster"]) as server:
        try:
            for _ in range(100):
                require(server.poll() is None, "Service failed to start.")
                try:
                    with socket.create_connection(("127.0.0.1", PORT), 1):
                        break
                except ConnectionRefusedError:
                    time.sleep(0.1)
            else:
                raise RuntimeError("Service was not ready.")
            yield
        finally:
            server.send_signal(signal.SIGINT)
            server.wait(timeout=10)


def exchange(method: str, path: str, expected: int, body: dict | None = None) -> dict:
    conn = HTTPConnection("127.0.0.1", PORT, timeout=8)
    try:
        conn.request(method, path, json.dumps(body) if body else None, HEADER)
        response = conn.getresponse()
        require(
            response.status == expected,
            f"Expected {expected}, received {response.status}",
        )
        raw = response.read(16385)
        require(len(raw) <= 16384, "Oversize reply.")
        for forbidden in (b"clearance", b"privateNote", b"suspended", b"restricted"):
            require(forbidden not in raw, "Private data escaped the service.")
        return json.loads(raw)
    finally:
        conn.close()


def decide(command: str, revision: int) -> bool:
    change = subprocess.run(
        [BINARY, "--roster-" + command, str(revision)],
        timeout=15,
        capture_output=True,
        check=False,
    )
    return change.returncode == 0


def trial(folder: Path) -> None:
    raises = TestCase().assertRaises
    cache = folder / "coach.sqlite"
    with service(), closing(sqlite3.connect(cache)) as db:
        peer = Peer(db)
        first = peer.refresh()
        require(first == peer.refresh(graphql=True), "REST and GraphQL differ.")
        require(first["count"] == 2, "Expected two eligible players.")
        stale = lineup(first)
        exchange("GET", PATH.replace("north", "south"), 404)
        exchange("POST", PATH.replace("north", "south"), 404, stale)

    with service(away=True):
        away_view = exchange("GET", PATH.replace("north", "south"), 200)
        require(away_view["players"][0]["player"]["pk"] == "away-0", "Wrong coach.")
        exchange("GET", PATH, 404)
        exchange("POST", PATH, 404, stale)
        print(
            "Two host principals · overlapping registration zero · both directions denied"
        )

    with closing(sqlite3.connect(cache)) as db:
        peer = Peer(db)
        require(peer.offline() == first, "Restart lost the offline roster.")
        with raises(ConnectionRefusedError):
            peer.submit()
        # Two independent owner processes race while the HTTP service is stopped.
        with ThreadPoolExecutor(max_workers=2) as pool:
            futures = [
                pool.submit(decide, "correct", first["revision"]) for _ in range(2)
            ]
            require(sum(f.result() for f in futures) == 1, "Expected one correction.")
        require(peer.offline() == first, "An offline read changed without a refresh.")
        print("Disconnected · 2 last observed · 1 conditional correction accepted")

    with service(), closing(sqlite3.connect(cache)) as db:
        peer = Peer(db)
        with raises(Stale):
            peer.submit()
        latest = peer.refresh(graphql=True)
        require(latest["revision"] == first["revision"] + 1, "Unexpected revision.")
        require(latest["count"] == 2, "Correction changed the count.")
        require(
            stale["players"] != lineup(latest)["players"], "Old identities survived."
        )
        require(
            peer._observe(first) == "older" and peer.offline() == latest,
            "Late reply won.",
        )
        require(peer._observe(latest) == "duplicate", "Duplicate was not deduplicated.")
        exchange("POST", PATH, 409, stale)
        forged = {**stale, "expectedRevision": latest["revision"]}
        exchange("POST", PATH, 409, forged)
        require(
            peer.submit() == peer.submit() == latest["revision"],
            "Submission not retry safe.",
        )
        print(
            "Reconnected · same eligible count · changed identities · stale lineup rejected"
        )

        # Simulate a policy change between a read and a conditional submit.
        require(decide("revoke", latest["revision"]), "Could not revoke.")
        try:
            with raises(Denied):
                peer.submit()
            with raises(Denied):
                peer.refresh(graphql=True)
            with raises(Denied):
                peer._observe(latest)
            require(peer.offline() is None, "Denied coach retained a roster.")
        finally:
            require(
                decide("restore", latest["revision"] + 1), "Could not restore grant."
            )
        restored = peer.refresh()
        require(
            restored["revision"] == latest["revision"] + 2,
            "Grant revision did not advance.",
        )
        exchange("POST", PATH, 409, lineup(latest))
        print(
            "Revoked · no offline identities · pre-revocation submission rejected after restore"
        )
        if "--browser" in sys.argv:
            subprocess.run(["npm", "--prefix", "web", "run", "test:roster"], check=True)


if __name__ == "__main__":
    with TemporaryDirectory() as folder:
        trial(Path(folder))
