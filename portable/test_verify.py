"""Run with python -m unittest discover -s portable. Only the local integration needs a server."""

import json
import os
import unittest
from copy import deepcopy
from unittest.mock import MagicMock, patch

import verify
from fjell_lib import MemoryStore
from fjell_types import Invalid, Item, Key, loads


class LedgerVerification(unittest.TestCase):
    def setUp(self):
        self.all_rows = loads((verify.ROOT / "fixtures/ledger.json").read_text())
        self.rows = verify.scoped(MemoryStore(self.all_rows))
        self.snapshot = json.loads((verify.ROOT / "web/src/fixture.json").read_text())

    def test_offline_preserves_full_items_and_projects_the_checked_fixture(self):
        restored = verify.offline(self.rows)
        self.assertEqual(len(restored), 15)
        self.assertEqual(restored, self.rows)
        first = verify.get(MemoryStore(restored), verify.ZERO)
        self.assertIn("privateNote", first.to_dict())
        view = verify.projection(restored)
        self.assertEqual(view, self.snapshot)
        self.assertNotIn("privateNote", json.dumps(view))

    def test_foreign_zero_never_reaches_the_export_or_the_view(self):
        foreign = Key("account", "acct-8").child("statement", "2026-11").child("entry", 0)
        self.assertIsNotNone(MemoryStore(self.all_rows).get(foreign))
        self.assertIsNone(MemoryStore(self.rows).get(foreign))
        self.assertEqual(verify.projection(self.all_rows), self.snapshot)
        original = MemoryStore(self.all_rows)
        with (
            patch.object(original, "children", return_value=[verify.get(original, foreign)]),
            self.assertRaises(verify.CheckFailed),
        ):
            verify.scoped(original)

    def test_reject_broken_reference_missing_parent_and_incomplete_export(self):
        for key in (verify.ACCOUNT, verify.STATEMENT, Key("merchant", "m-9")):
            subset = [row for row in self.rows if row.key != key]
            with self.assertRaises(Invalid):
                verify.offline(subset)
        with self.assertRaises(verify.CheckFailed):
            verify.scoped(MemoryStore())
        with self.assertRaises(verify.CheckFailed):
            verify.projection([])

    def test_reject_extra_rows_before_copying_anything(self):
        expanded = MemoryStore(self.rows)
        row = verify.get(expanded, verify.ZERO)
        for number in range(20, 65):
            body = row.to_dict()
            body["key"]["pk"] = number
            expanded.create(Item(body))
        with self.assertRaises(verify.CheckFailed):
            verify.scoped(expanded)

    def test_merchant_can_disappear_without_changing_its_entries(self):
        key = Key("merchant", "m-9")
        rows = []
        for row in self.rows:
            if row.key == key:
                events = row.to_dict()["events"]
                events["deleted"]["at"] = "2026-12-01T00:00:00.000Z"
                row = row.with_fields(events=events)
            rows.append(row)
        entries = verify.projection(rows)["entries"]
        self.assertEqual(len(entries), 7)
        self.assertEqual([e["key"]["pk"] for e in entries if e["merchant"] is None], [1, 0])

    def test_changed_and_extra_fields_fail_without_leaking_values(self):
        expected = self.snapshot
        verify.compare(expected, expected, {"data": {"statement": expected}})
        for source in ("REST", "GraphQL"):
            for name, value in (
                ("amountMinor", True),
                ("revision", True),
                ("privateNote", "danger"),
            ):
                changed = deepcopy(expected)
                changed["entries"][-1][name] = value
                with self.assertRaises(verify.CheckFailed) as caught:
                    verify.compare(
                        expected,
                        changed if source == "REST" else expected,
                        {"data": {"statement": changed if source == "GraphQL" else expected}},
                    )
                self.assertNotIn("danger", str(caught.exception))

    def test_live_reader_rejects_non_readonly_connection(self):
        transaction = MagicMock()
        transaction.execute.return_value.fetchone.return_value = ("off",)
        with patch.object(verify.psycopg, "connect") as connect:
            connect.return_value.__enter__.return_value = transaction
            with self.assertRaises(verify.CheckFailed):
                verify.database_snapshot()
        self.assertEqual(connect.call_args.kwargs["hostaddr"], "127.0.0.1")
        self.assertEqual(connect.call_args.kwargs["dbname"], "fjell_demo")
        self.assertIn("READ ONLY", transaction.execute.call_args_list[0].args[0])

    def test_badly_formed_or_oversized_responses_and_redirects_are_rejected(self):
        for status, payload in (
            (302, b"{}"),
            (200, b"[]"),
            (200, b'{"errors":[]}'),
            (200, b"x" * 131073),
        ):
            with patch.object(verify, "HTTPConnection") as conn:
                response = conn.return_value.getresponse.return_value
                response.status = status
                response.read.return_value = payload
                with self.assertRaises(verify.CheckFailed):
                    verify.request("/api/graphql", {"query": verify.QUERY})
                conn.return_value.close.assert_called_once()
        for number in ("0", "1023", "65536"):
            with (
                patch.dict(os.environ, {"FJELL_DEMO_PORT": number}),
                self.assertRaises(verify.CheckFailed),
            ):
                verify.port("FJELL_DEMO_PORT", "4317")


if __name__ == "__main__":
    unittest.main()
