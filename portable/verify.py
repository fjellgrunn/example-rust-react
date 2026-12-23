"""Reconstruct the local Rust ledger view in Python. All PostgreSQL access is read-only."""

from __future__ import annotations

import json
import os
import sqlite3
import sys
from contextlib import closing
from http.client import HTTPConnection
from pathlib import Path
from tempfile import TemporaryDirectory
from typing import Any

import psycopg
from fjell_cache import Cache
from fjell_core import Collection, Reader, copy_verified
from fjell_graph_api import Graph
from fjell_lib import MemoryStore
from fjell_lib_fs import FileStore
from fjell_lib_sql import SqlStore
from fjell_types import Item, Key
from fjell_validation import validate_snapshot

ROOT = Path(__file__).resolve().parents[1]
ACCOUNT = Key("account", "acct-7")
STATEMENT = ACCOUNT.child("statement", "2026-11")
ZERO = STATEMENT.child("entry", 0)
QUERY = """
query Read($a: String!, $m: String!) {
  statement(account: $a, month: $m) {
    key { kt pk loc { kt lk } }
    account { key { kt pk } label }
    currency status
    entries {
      key { kt pk loc { kt lk } }
      postedOn amountMinor currency category revision
      merchant { key { kt pk } name }
    }
  }
}
"""
Document = dict[str, Any]


class CheckFailed(Exception):
    """A comparison failed. Avoid printing row contents or connection details."""


def require(condition: bool, message: str) -> None:
    if not condition:
        raise CheckFailed(message)


def get(reader: Reader, key: Key) -> Item:
    item = reader.get(key)
    if item is None or item.key != key:
        raise CheckFailed("An expected Item is missing or misplaced.")
    return item


def scoped(store: Collection) -> list[Item]:
    """Read the two owners, one bounded page and the public directory."""
    account = get(store, ACCOUNT)
    statement = get(store, STATEMENT)
    entries = store.children("entry", STATEMENT, limit=51)
    merchants = store.children("merchant", None, limit=51)
    require(
        len(entries) <= 50 and len(merchants) <= 50,
        "An example collection exceeded its limit.",
    )
    require(
        all(r.key.kt == "entry" and r.key.parent() == STATEMENT for r in entries),
        "An entry escaped its statement.",
    )
    require(
        all(r.key.kt == "merchant" and not r.key.loc for r in merchants),
        "The public directory contained a different kind of Item.",
    )
    rows = [account, statement, *merchants, *entries]
    validate_snapshot(rows)
    return rows


def port(variable: str, default: str) -> int:
    value = int(os.environ.get(variable, default))
    require(1024 <= value <= 65535, "Choose an unprivileged loopback port.")
    return value


def database_snapshot() -> list[Item]:
    # Fixed synthetic database, account and role. No arbitrary network destination.
    with psycopg.connect(
        host="127.0.0.1",
        hostaddr="127.0.0.1",
        dbname="fjell_demo",
        user="fjell",
        password=os.environ.get("FJELL_DEMO_DB_PASSWORD", "local-demo"),
        port=port("FJELL_DEMO_DB_PORT", "55432"),
        connect_timeout=5,
        options="-c default_transaction_read_only=on -c statement_timeout=5000",
    ) as db:
        db.execute("SET TRANSACTION ISOLATION LEVEL REPEATABLE READ, READ ONLY")
        db.execute("SET LOCAL search_path = fjell_ledger, pg_catalog")
        require(
            db.execute("SHOW transaction_read_only").fetchone() == ("on",),
            "Expected a read-only transaction.",
        )
        require(
            db.execute("SELECT version FROM fixture_version LIMIT 2").fetchall() == [(1,)],
            "Unknown fixture version.",
        )
        return scoped(SqlStore.postgres(db))


def offline(rows: list[Item]) -> list[Item]:
    """Retry a complete copy, reopen it, build a local index, then evict and refetch."""
    validate_snapshot(rows)
    snapshot = MemoryStore(rows)
    with TemporaryDirectory() as folder:
        files = FileStore(Path(folder))
        for item in rows:
            require(copy_verified(snapshot, files, item.key), "Expected a fresh file.")
            require(
                not copy_verified(snapshot, files, item.key),
                "A retry rewrote the copy.",
            )
        reopened = FileStore(Path(folder))
        with closing(sqlite3.connect(":memory:")) as db:
            index = SqlStore(db)
            index.initialize()
            with db:
                for row in rows:
                    require(
                        copy_verified(reopened, index, row.key),
                        "Expected a fresh SQL row.",
                    )
            restored = scoped(index)
            cache = Cache(index, ttl=30, capacity=16)
            before = get(cache, ZERO)
            cache.invalidate(ZERO)
            require(
                get(cache, ZERO) == before == get(snapshot, ZERO),
                "Eviction changed entry zero.",
            )
            require(restored == rows, "The round trip changed an Item or its order.")
            return restored


def projection(rows: list[Item]) -> Document:
    """Apply the Rust example's graph selection to a scoped Python snapshot."""
    schema = json.loads((ROOT / "fixtures/schema.json").read_text())
    selection = json.loads((ROOT / "fixtures/selection.json").read_text())
    selection["root"] = STATEMENT.to_dict()
    active = {r.key for r in rows if r.to_dict()["events"]["deleted"]["at"] is None}

    def visible(key: Key) -> bool:
        if key not in active:
            return False
        if key.kt == "merchant":
            return not key.loc  # The demo's merchant directory is public.
        return key in (ACCOUNT, STATEMENT) or (key.kt == "entry" and key.parent() == STATEMENT)

    tree = Graph(schema, rows).query(selection, visible)
    if not tree or not tree["edges"]["account"]["nodes"]:
        raise CheckFailed("The demo statement is unavailable.")
    account = tree["edges"]["account"]["nodes"][0]
    page = tree["edges"]["entries"]
    require(page["nextOffset"] is None, "Refusing to verify an incomplete page.")
    entries = []
    for node in page["nodes"]:
        targets = node["edges"]["merchant"]["nodes"]
        merchant = {"key": targets[0]["key"], **targets[0]["fields"]} if targets else None
        entries.append({"key": node["key"], **node["fields"], "merchant": merchant})
    entries.sort(key=lambda row: (row["postedOn"], row["key"]["pk"]), reverse=True)
    return {
        "key": tree["key"],
        **tree["fields"],
        "account": {"key": account["key"], **account["fields"]},
        "entries": entries,
    }


def request(path: str, body: Document | None = None) -> Document:
    headers = {"X-Fjell-Demo": "ledger", "Content-Type": "application/json"}
    with closing(
        HTTPConnection("127.0.0.1", port("FJELL_DEMO_PORT", "4317"), timeout=8)
    ) as client:
        client.request(
            "POST" if body else "GET", path, json.dumps(body) if body else None, headers
        )
        response = client.getresponse()
        require(
            response.status == 200,
            "The local Rust server returned an unexpected status.",
        )
        payload = response.read(131073)
        require(len(payload) <= 131072, "The response exceeded the example's size limit.")
        data = json.loads(payload)
        if not isinstance(data, dict) or "errors" in data:
            raise CheckFailed("Unexpected API result.")
        return data


def compare(expected: Document, rest: Document, graphql: Document) -> None:
    # Canonical encoding distinguishes a boolean, number and string with similar spellings.
    reference = json.dumps(expected, sort_keys=True)
    require(
        json.dumps(rest, sort_keys=True) == reference,
        "REST and the offline view differ.",
    )
    wire = {"data": {"statement": expected}}
    require(
        json.dumps(graphql, sort_keys=True) == json.dumps(wire, sort_keys=True),
        "GraphQL and the offline view differ.",
    )


def run() -> None:
    rows = database_snapshot()
    restored = offline(rows)
    expected = projection(restored)
    rest = request("/api/accounts/acct-7/statements/2026-11")
    graphql = request(
        "/api/graphql",
        {"query": QUERY, "variables": {"a": ACCOUNT.pk, "m": STATEMENT.pk}},
    )
    compare(expected, rest, graphql)
    print(
        f"{len(rows)} full Items survived PostgreSQL, files and SQLite. Cache eviction preserved entry zero."
    )
    print(f"{len(expected['entries'])} public entries match Rust REST and GraphQL.")


if __name__ == "__main__":
    try:
        run()
    except CheckFailed as error:
        sys.exit(str(error) + " Pause edits and check the demo before retrying.")
    except (OSError, ValueError, psycopg.Error, sqlite3.Error):
        sys.exit("Could not verify this local ledger. Check the demo setup and sample data.")
