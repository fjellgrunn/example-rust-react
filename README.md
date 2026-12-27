# Fjell Ledger · PostgreSQL, Rust and React

Fjell Ledger reads statement entries from PostgreSQL and updates their categories through REST or GraphQL. Both interfaces call the same Rust operation. It checks the account, full entry key and current revision before saving a change.

[Try the browser example](https://getfjell.com/ledger/index.html) · [Read the walkthrough](https://getfjell.com/rust-react.html) · [Inspect the GraphQL schema](docs/schema.graphql)

Entry `0` records a $12.50 purchase at North Pier Books. Change its category through REST.
Switch to GraphQL and read the same entry. Load the same revision in two tabs. Save a new category in the first tab, then submit a different category in the second. The second update must fail and a fresh read must show the first change.

![The React statement with entry zero selected and its three-level Item path](docs/ledger.png)

## Run on your computer

Use Git, stable Rust 1.89 or later, Node.js 24 with npm and Docker Compose v2.
Run these commands from a clean checkout. They start an isolated PostgreSQL 17 service,
build React and serve the UI and both APIs from one loopback origin.

```sh
git clone https://github.com/fjellgrunn/example-rust-react.git
cd example-rust-react
docker compose up -d --wait
npm --prefix web ci
npm --prefix web run build
cargo run --locked
```

Visit [127.0.0.1:4317](http://127.0.0.1:4317/). The initial November statement has
seven entries totaling $324.75. Use **Details** to edit a category. **Request** and
**Response** show the last successful exchange. After a save, use the API switch to
make a new read. The database persists across restarts. Stop the Rust process with
Ctrl+C, then run `docker compose down`. This leaves the local database volume intact.

The public web example runs a separate guide build in one tab. It uses the same React
components and a checked, synthetic [statement](web/src/fixture.json). Reloading that
page resets edits. Run the local project above to exercise actual SQL and HTTP.

## Follow one entry

| Step | Implementation | Responsibility |
| --- | --- | --- |
| 1 | [Web transport](web/src/api.ts) | Use a REST URL or GraphQL variables to name the same account, month and entry. |
| 2 | [Rust HTTP service](src/api.rs) | Axum maps routes and async-graphql resolves a typed query or mutation. |
| 3 | [Domain operation](src/data.rs) | Enforce account scope, entry identity, immutable amounts and a revision check. |
| 4 | [PostgresStore](https://github.com/fjellgrunn/rust-lib-sql) | Read and replace full Items in a PostgreSQL transaction. |
| 5 | [Graph projection](src/projection.rs) | Traverse a statement, its account, its entries and authorized merchant references. |
| 6 | [React view](web/src/main.tsx) | Validate the projected shape and key, render selected fields and handle stale writes. |

```text
Account acct-7                    Merchant m-9
  └─ Statement 2026-11                 ▲
       ├─ Entry 0 ─── reference ───────┤
       └─ Entry 1 ─── reference ───────┘
```

The two entries share a merchant. That reference is independent of their ownership.
A second account in the database also has a November entry zero. The sample principal
has no access to it. Each typed key records locations nearest first. HTTP paths start
at the account. See [the API contract](docs/interfaces.md) for runnable requests.

The backend uses the individual [Fjell Rust crates](https://github.com/fjellgrunn/rust/blob/main/docs/components.md)
at reviewed Git commits. The endpoint contracts use `fjell-types`, `fjell-core`,
`fjell-validation`, `fjell-http-api` and `fjell-lib`. `fjell-graph-api` plans a bounded
selection over a transaction's scoped rows. GraphQL is a separate client interface.
React uses the TypeScript `@fjell/types`, `@fjell/validation` and `@fjell/providers` packages.

## Read the same ledger in Python

[Run the optional portability exercise](portable/README.md). Using a read-only
PostgreSQL transaction, a separate Python process copies the scoped Items to
temporary files, rebuilds a SQLite index, evicts a cache entry and recomputes
the Rust graph projection. It compares the result with both APIs. No Python
dependencies are needed to run the React and Rust application.

<a id="try-a-disconnected-team-sheet"></a>

## Optional example · Validate an offline selection

The [roster application](docs/roster.md) compares a saved SQLite result with a fresh PostgreSQL query. Both results contain two IDs, but one ID changes. The service must check permission, revision and ordered IDs when the client reconnects. Run this example separately from the ledger.

## Limits and safeguards

- This is a **local teaching application with synthetic data**. Its server principal is
  fixed to `acct-7`. No user signs in. The custom header, loopback binding and origin
  restrictions help isolate the exercise. A deployed service needs authentication,
  per-user policy, TLS, connection pooling and proper secrets management.
- Only a loopback `127.0.0.1` PostgreSQL database named `fjell_demo` is accepted. The
  default URL is for the disposable Compose credentials. For an isolated test server,
  set `FJELL_DEMO_DATABASE_URL` and optionally `FJELL_DEMO_PORT`.
- The example bounds a statement and the public merchant directory at 50 rows each.
  It fetches one extra row and fails explicitly if a bound is exceeded. Large collections
  need indexed pagination and batched reference reads. No silent truncation.
- Reads share one repeatable-read transaction. Category changes use a conditional
  replacement and increase a server-managed revision. The sample never replaces a
  complete Item from a partial client response. It offers no transfer of funds.

See [AGENTS.md](AGENTS.md) and [the test and extension playbooks](docs/playbooks.md).
