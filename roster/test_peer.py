"""Deterministic consumer fixtures, independent of the authority's source rows."""

import json
import sqlite3
import unittest
from copy import deepcopy
from unittest.mock import patch

from peer import (
    Denied,
    Document,
    Invalid,
    Peer,
    Stale,
    decode,
    lineup,
    request,
    validate,
)


def view(revision: int = 1) -> Document:
    return {
        "view": "eligible-roster/1",
        "tenant": "north",
        "team": "harbor",
        "season": "2026",
        "revision": revision,
        "count": 1,
        "players": [
            {
                "registration": {
                    "kt": "registration",
                    "pk": 0,
                    "loc": [
                        {"kt": "season", "lk": "2026"},
                        {"kt": "team", "lk": "harbor"},
                        {"kt": "tenant", "lk": "north"},
                    ],
                },
                "player": {"kt": "player", "pk": "0"},
                "name": "Example",
            }
        ],
    }


class Consumer(unittest.TestCase):
    def setUp(self) -> None:
        self.db = sqlite3.connect(":memory:")
        self.addCleanup(self.db.close)
        self.peer = Peer(self.db)

    def test_projection_is_exact_and_scoped(self) -> None:
        self.assertEqual(lineup(view()), {"expectedRevision": 1, "players": ["0"]})
        cases: list[Document] = [
            {"tenant": "south"},
            {"view": "eligible-roster/2"},
            {"season": 2026},
            {"revision": True},
            {"count": False},
            {"count": 2},
            {"extra": "private"},
            {"players": None},
        ]
        for change in cases:
            with self.assertRaises(Invalid):
                self.peer._observe({**view(), **change})
        for key, bad in [
            ("pk", "0"),
            ("pk", False),
            ("pk", -1),
            ("loc", list(reversed(view()["players"][0]["registration"]["loc"]))),
        ]:
            invalid = view()
            invalid["players"][0]["registration"][key] = bad
            with self.assertRaises(Invalid):
                validate(invalid)
        for key, bad in [
            ("name", " "),
            ("privateNote", "data"),
            ("player", {"kt": "player", "pk": 0}),
        ]:
            invalid = view()
            invalid["players"][0][key] = bad
            with self.assertRaises(Invalid):
                validate(invalid)
        duplicate = view()
        duplicate["count"] = 2
        second = deepcopy(duplicate["players"][0])
        second["registration"]["pk"] = 1
        duplicate["players"].append(second)
        with self.assertRaises(Invalid):
            validate(duplicate)
        for raw in [b'{"n":0,"n":1}', b"[]", b"x" * 16385]:
            with self.assertRaises(Invalid):
                decode(raw)
        self.assertIsNone(self.peer.offline())

    def test_late_packets_and_disputes_cannot_reinstate_claims(self) -> None:
        self.assertEqual(self.peer._observe(view(2)), "updated")
        self.assertEqual(self.peer._observe(view()), "older")
        self.assertEqual(self.peer._observe(view(2)), "duplicate")
        conflict = view(2)
        conflict["players"][0]["name"] = "Other"
        self.assertEqual(self.peer._observe(conflict), "disputed")
        self.assertEqual(self.peer._observe(view(2)), "disputed")
        self.assertIsNone(self.peer.offline())
        with self.assertRaises(Stale):
            self.peer.submit()
        with patch("peer.request", return_value=view()), self.assertRaises(Stale):
            self.peer.refresh()
        self.assertEqual(self.peer._observe(view(3)), "updated")
        self.assertEqual(self.peer.offline(), view(3))
        self.db.execute("UPDATE roster SET revision=4")
        with self.assertRaises(Invalid):
            self.peer.offline()

    def test_denial_erases_and_requires_a_newer_authority_read(self) -> None:
        self.peer._observe(view())
        with patch("peer.request", side_effect=Denied), self.assertRaises(Denied):
            self.peer.submit()
        self.assertIsNone(self.peer.offline())
        with self.assertRaises(Denied):
            self.peer._observe(view(2))
        with patch("peer.request", return_value=view()), self.assertRaises(Denied):
            self.peer.refresh()
        with patch("peer.request", return_value=view(3)):
            self.assertEqual(self.peer.refresh(), view(3))
        self.assertEqual(self.peer.offline(), view(3))

    def test_no_automatic_retry_or_optimistic_success(self) -> None:
        self.peer._observe(view())
        with patch("peer.request", side_effect=TimeoutError) as send:
            with self.assertRaises(TimeoutError):
                self.peer.submit()
            send.assert_called_once_with(lineup(view()))
        for receipt in [
            {"accepted": True, "revision": True},
            {"accepted": True, "revision": 2},
            {"accepted": False, "revision": 1},
        ]:
            with (
                patch("peer.request", return_value=receipt),
                self.assertRaises(Invalid),
            ):
                self.peer.submit()

    def test_graphql_and_http_denials(self) -> None:
        with patch("peer.HTTPConnection") as conn:
            response = conn.return_value.getresponse.return_value
            response.status = 200
            for body in [
                {"data": None},
                {"errors": ["bad"]},
                {"errors": [{"message": "bad"}]},
            ]:
                response.read.return_value = json.dumps(body).encode()
                with self.assertRaises(Invalid):
                    request(graphql=True)
            response.read.return_value = (
                b'{"errors":[{"extensions":{"code":"NOT_FOUND"}}]}'
            )
            with self.assertRaises(Denied):
                request(graphql=True)
            response.read.return_value = json.dumps(
                {"data": {"roster": view()}}
            ).encode()
            self.assertEqual(self.peer.refresh(graphql=True), view())
            response.read.return_value = b'{"accepted":true,"revision":1}'
            self.assertEqual(self.peer.submit(), 1)
            for status, problem in [
                (404, Denied),
                (403, Denied),
                (409, Stale),
                (503, Invalid),
            ]:
                response.status = status
                with self.assertRaises(problem):
                    request()
            self.assertEqual(conn.call_count, conn.return_value.close.call_count)

    def test_conflict_requires_a_fresh_review_at_the_same_or_a_newer_revision(
        self,
    ) -> None:
        self.peer._observe(view())
        with patch("peer.request", side_effect=Stale) as send:
            with self.assertRaises(Stale):
                self.peer.submit()
            with self.assertRaises(Stale):
                Peer(self.db).submit()
            send.assert_called_once_with(lineup(view()))
        self.assertIsNone(self.peer.offline())
        with self.assertRaises(Stale):
            self.peer._observe(view())
        with patch("peer.request", return_value=view()):
            self.assertEqual(self.peer.refresh(), view())
        self.assertEqual(self.peer.offline(), view())
