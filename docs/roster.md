# Validate an offline selection against PostgreSQL

The roster example stores an ordered list of player IDs and a revision. A local SQLite read can show the last observed list while the client is offline. Before accepting a submission, the Rust service rechecks the current grant, revision and ordered IDs in PostgreSQL.

The fixture replaces Mina with Liv. The count remains two, so a count comparison alone would accept an obsolete selection. A submission using the old revision must return a conflict.

![Harbor FC at the first revision in the local React application](roster.png)

This is an opt-in companion to [Fjell Ledger](../README.md). Use the same Rust,
Node.js and Docker Compose prerequisites. Keep it on loopback with synthetic
data and a disposable PostgreSQL 17 instance. The host fixes the demo coach on
startup. Any local process that can reach this teaching service can act as that
coach. A deployment needs real authentication, session isolation, transport
security and a retention policy for disconnected devices.

## Reproduce a stale submission

Run from the repository root, with the ledger service stopped.

```sh
docker compose up -d --wait
npm --prefix web ci
npm --prefix web run build:roster
cargo run --locked -- --roster
```

1. Visit [the local team sheet](http://127.0.0.1:4317/). Compare REST and
   GraphQL. Note the revision, then choose **Go offline**. The tab retains the
   last observed lineup and disables submission.
2. Open **Try a change while offline** and run the displayed command as the
   fixture owner in a second terminal. On a fresh fixture it reads
   `cargo run --locked -- --roster-correct 1`. A repeated command at revision 1
   must fail. Only this local owner command changes the suspension decisions.
3. Choose **Reconnect**. The count stays at two. Review Liv and Theo before
   pressing **Submit lineup**. The service reads the current authority again.
4. To see a stale submission, open another tab and run the correction at the
   current revision. Submit the old tab without refreshing. Expect a conflict
   and an empty team sheet until the coach reads again.

Each correction swaps the first two suspension decisions. Subsequent runs
alternate between the two lineups. The fixed tenant is `north`. Run
`FJELL_DEMO_PORT=4319 cargo run --locked -- --roster-away` to serve the second
tenant's API on another loopback port. Replace `north` with `south` in the REST
path below and use port 4319. Each server rejects the other tenant.

## Model the owners before counting

```text
tenant north
└─ team harbor
   └─ season "2026"      revision, coach grant, last accepted submission
      └─ registration 0 ── references ──► player "0" (Mina)
         ├─ suspension 0
         └─ clearance 0                      restricted

tenant south
└─ team harbor
   └─ season "2026"
      └─ registration 0 ── references ──► player "away-0"
```

The numeric registration key has three ordered locations, nearest first.
The independent player key has a text identifier and no parent. A player on
an active registration qualifies only if a current suspension is absent and
the clearance decision approves participation. The projector reads both
decision records and fails closed on a missing decision. It rejects ambiguous
active registrations for a player, invalid typed keys and references across
tenants. The roster includes only eligible identities and display names.
Decision text and the excluded players stay on the authority.

| Component | Role | Guarantee |
| --- | --- | --- |
| [Rust](../src/roster.rs) and Fjell PostgresStore | Host authority and conditional writes | A repeatable-read transaction per operation. A correction, grant change or new submission conditionally replaces the same season Item. |
| [REST and GraphQL](../src/roster/transport.rs) | Two ways to call that operation | Scope is checked on every call. Inputs are bounded and responses omit decision fields. |
| [React / TypeScript](../web/src/roster/client.ts) | Validate a projection and submit reviewed identities | In-memory observation, a revision floor, explicit reconnect and no automatic write retries. |
| [Python / SQLite](../roster/peer.py) | Persist one coach's last observation | One local writer. Duplicate deliveries are quiet. Older deliveries lose. Conflicting equal revisions withdraw the answer until a newer read. |

The fixture contains five registrations per season. The projector requests
51 registration rows so a scope larger than 50 fails explicitly. It performs
one season read, two ancestor reads, a bounded collection read, two decision
reads per registered player and a lookup for each eligible identity. A fresh
fixture therefore uses 14 logical store reads for either interface. A GraphQL
count selection reduces the response size while doing the same work on the
server. Large rosters need batching and explicit pagination.

## Use the APIs

The fixed header helps isolate the browser demo. The server owns the grant.
The [GraphQL schema](http://127.0.0.1:4317/schema.graphql) is served by the
roster process. The default ledger schema stays separate.

```sh
base=http://127.0.0.1:4317
path=/api/tenants/north/teams/harbor/seasons/2026/roster
curl -fsS -H 'X-Fjell-Demo: roster' "$base$path"
curl -fsS -H 'X-Fjell-Demo: roster' -H 'Content-Type: application/json' \
  --data '{"query":"query($t:String!){roster(tenant:$t,team:\"harbor\",season:\"2026\"){revision count}}","variables":{"t":"north"}}' \
  "$base/api/graphql"
```

On a fresh fixture the player IDs are `["0","2"]`. Run the correction once
to move to revision 2. Both old IDs at revision 1 and the old IDs relabeled
as revision 2 must fail. The ordered, reviewed IDs at revision 2 succeed.

```sh
for payload in \
  '{"expectedRevision":1,"players":["0","2"]}' \
  '{"expectedRevision":2,"players":["0","2"]}' \
  '{"expectedRevision":2,"players":["1","2"]}'
do
  curl -sS -w ' HTTP %{http_code}\n' -H 'X-Fjell-Demo: roster' \
    -H 'Content-Type: application/json' --data "$payload" "$base$path"
done
```

Expect 409, 409 and 200. Inspect GraphQL `errors` even on HTTP 200. A retry of
the same accepted lineup returns the same receipt while the revision, grant
and identities remain valid. The receipt records the last submission. It
confers no eligibility and triggers no external action. Lost replies have
an unknown outcome. Refresh and review before deciding whether to retry.

Two concurrent submissions can also conflict while eligibility stays unchanged.
A fresh identical roster at the observed revision permits another review. If two
reads disagree at the same revision, the client waits for a newer revision.
A denial clears the cached players and requires a fresh grant.

## Run the Python peer and browser checks

Use Python 3.12, Chromium for Playwright and a clean installation in `web`.
Stop manually started demo services. These commands change **only** local
synthetic fixtures. They require no additional Python packages for the roster.

```sh
export FJELL_TEST_DATABASE_URL=postgresql://fjell:local-demo@127.0.0.1:55432/fjell_demo
cargo test --locked -- --include-ignored
(cd web && npx playwright install chromium)
bash scripts/roster.sh
```

[The trial](../roster/trial.py) runs real Rust processes against PostgreSQL.
It closes the HTTP service, reopens a SQLite file from a temporary directory,
races two owner corrections and reconnects. It exercises two server principals,
delayed and duplicate observations, stale submission, revocation and restoration.
[The browser tests](../web/tests/coach.roster.ts) exercise actual offline mode,
a stale tab, a lost acknowledgement, multiple viewport sizes and accessibility.
The Python unit cases supply malformed and disputed data locally. No production
identity, third-party provider or customer database participates.

To revoke the north grant, run `cargo run --locked -- --roster-revoke N` at the
current revision N. The next read or write returns an unavailable result and
the connected client clears the local projection. An offline copy cannot learn
of a revocation until it contacts the host. Restore with
`cargo run --locked -- --roster-restore M` using the revision M printed by the
revocation command. A fresh read is required. The example has no background
subscription or claim of remote erasure.

## Migration and rollback

- The default command still starts Ledger. Roster uses `web/dist-roster` and a
  separate `fjell_roster` schema initialized once. It leaves `fjell_ledger`
  unchanged. Existing Ledger users have no data migration.
- Stop if either API leaks a restriction, returns a different lineup, accepts a
  superseded roster or lets another tenant read. Stop the local process with
  Ctrl+C. Run `cargo run --locked` with the ledger build to disable this path.
- To restore the prior source, use a fresh checkout of
  [the preceding Ledger revision](https://github.com/fjellgrunn/example-rust-react/tree/5e5a8bec99dce672192531cb0815ccfa781b565b).
  Rebuild using its lockfiles and run the [ledger checks](playbooks.md).
  Retain the disposable volume. The earlier code ignores the roster schema.
  To resume, restart the reviewed roster source and read the current revision
  before taking any other action.
