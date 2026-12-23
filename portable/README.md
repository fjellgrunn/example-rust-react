# Can Python rebuild the same view?

A React tab shows seven purchases. The service has an eighth entry under a different
account and private fields the screen never sees. This optional lab checks that the
right information survives each step.

```text
                     Rust service ─── REST and GraphQL ─── React
                           │                   ▲
                  PostgreSQL snapshot          │ compare selected fields
                           │                   │
                 Python SqlStore ─→ files ─→ SQLite ─→ Python graph
                                              │
                                      evict and refetch
                                              │
                                            Cache
```

## Run the experiment

Start [the local Rust application](../README.md) and its disposable PostgreSQL database.
Leave them running. In a second terminal at the repository root, use Python 3.11+
on a POSIX system with Git. Activate a fresh environment.

```sh
python3 -m venv .venv
. .venv/bin/activate
python -m pip install -r portable/requirements.txt
python -m pip check
python -m unittest discover -s portable
python portable/verify.py
```

With the included fixture, expect this output.

```text
15 full Items survived PostgreSQL, files and SQLite. Cache eviction preserved entry zero.
7 public entries match Rust REST and GraphQL.
```

In React, recategorize entry zero and wait for Save to finish. Run the last command
again. Change the category back using the other API. The check should still pass.
The HTTP reads and database snapshot are separate observations. Pause edits while
comparing. If someone changes a category between reads, run a fresh comparison.

## Follow the data

1. **Read the scoped snapshot.** Python opens one read-only repeatable-read
   transaction on the local `fjell_demo` database created by the Rust service.
   The indexed rows include a primary account, its November statement, seven
   contained entries and six public merchants. Account 8’s entry zero is outside
   the selection. The graph schema lives in [fixtures](../fixtures/schema.json).
2. **Preserve the full Item.** `copy_verified` writes each Item to a new temporary
   directory. The retry verifies the first copy. Reopen the files and copy them
   into a temporary SQLite index. Verify complete records, links and order,
   including the private note that belongs only in trusted storage.
3. **Check cache semantics.** Load entry zero by its complete key, invalidate that
   cache entry and read it again. The SQLite copy and the original snapshot
   must agree.
4. **Rebuild the projection.** Python runs the same server-owned
   [graph selection](../fixtures/selection.json) as Rust. It checks account
   access separately from merchant visibility and sorts entries by date and
   number. Compare every selected field with the REST statement and the
   GraphQL data, including numeric IDs, revision and ordering.

The exercise uses only the local synthetic project. The verifier never requests
a write over HTTP or changes PostgreSQL. File copies are created in a private
temporary directory and removed at exit. The SQLite index lives in memory.
Keep this verifier on the trusted side of the service. An ordinary browser or
unprivileged client should receive a projection and never see private Items.
Production systems also need scoped read credentials, a secure export
location, encryption, retention policy and a stable snapshot or change stream.

## Notes for maintainers

- The [requirements](requirements.txt) pin eight independent Fjell Python
  components to their Git revisions. They have no effect on the Rust binary
  or web bundle.
- The CI suite runs the comparison after Playwright edits the statement. The
  local defaults match Compose. An isolated CI database can set
  `FJELL_DEMO_DB_PORT` and `FJELL_DEMO_DB_PASSWORD`. The verifier fixes the host
  to `127.0.0.1`, the role to `fjell` and the database to `fjell_demo`.
  `FJELL_DEMO_PORT` selects the local server.
- A mismatch leaves the original data available for investigation. Check
  fixture version, key order, caller scope, revision and field projection
  before considering retries. Keep connection strings and payloads out of logs.
