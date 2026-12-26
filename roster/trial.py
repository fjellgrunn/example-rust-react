"""Exercise the opt-in roster on a disposable loopback database only."""

from __future__ import annotations

import json
import os
import socket
import subprocess
import time
from contextlib import contextmanager
from http.client import HTTPConnection
from typing import Iterator

PORT = int(os.environ.get("FJELL_DEMO_PORT", "4317"))
BINARY = os.environ["FJELL_ROSTER_BIN"]
PATH = "/api/tenants/north/teams/harbor/seasons/2026/roster"
HEADER = {"X-Fjell-Demo": "roster", "Content-Type": "application/json"}


def require(condition: bool, failure: str) -> None:
    if not condition:
        raise RuntimeError(failure)


@contextmanager
def service() -> Iterator[None]:
    require(1024 <= PORT <= 65535, "Choose an unprivileged port.")
    with socket.socket() as check:
        check.bind(("127.0.0.1", PORT))
    with subprocess.Popen([BINARY, "--roster"]) as server:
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
            server.terminate()
            server.wait(timeout=10)


def exchange(method: str, path: str, expected: int, body: dict | None = None) -> dict:
    conn = HTTPConnection("127.0.0.1", PORT, timeout=8)
    try:
        conn.request(method, path, json.dumps(body) if body else None, HEADER)
        response = conn.getresponse()
        require(response.status == expected, f"Expected {expected}, received {response.status}")
        raw = response.read(16385)
        require(len(raw) <= 16384, "Oversize reply.")
        for forbidden in (b"clearance", b"privateNote", b"suspended", b"restricted"):
            require(forbidden not in raw, "Private data escaped the service.")
        return json.loads(raw)
    finally:
        conn.close()


def lineup(view: dict) -> dict:
    return {
        "expectedRevision": view["revision"],
        "players": [p["player"]["pk"] for p in view["players"]],
    }


def main() -> None:
    with service():
        first = exchange("GET", PATH, 200)
        require(first["count"] == 2, "Expected two eligible players.")
        stale = lineup(first)
        subprocess.run(
            [BINARY, "--roster-correct", str(first["revision"])], timeout=15, check=True
        )
        latest = exchange("GET", PATH, 200)
        require(latest["count"] == 2, "Correction changed the count.")
        require(stale["players"] != lineup(latest)["players"], "Old identities survived.")
        exchange("POST", PATH, 409, stale)
        forged = {**stale, "expectedRevision": latest["revision"]}
        exchange("POST", PATH, 409, forged)
        exchange("POST", PATH, 200, lineup(latest))


if __name__ == "__main__":
    main()
