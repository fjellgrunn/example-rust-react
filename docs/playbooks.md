# Verification and change playbooks

## Clean local verification

Start in a fresh checkout with the prerequisites in [README](../README.md).
These commands use a disposable local database. The browser suite edits entry zero,
then restores its category. Successful changes increment its revision.

```sh
docker compose up -d --wait
export FJELL_TEST_DATABASE_URL=postgresql://fjell:local-demo@127.0.0.1:55432/fjell_demo
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked -- --include-ignored
npm --prefix web ci
npm --prefix web run check
npm --prefix web test
npm --prefix web run build
npm --prefix web run build:guide
(cd web && npx playwright install chromium)
bash scripts/browsers.sh
docker compose down
```

Install system libraries for Chromium if needed. On Linux the CI job uses
`npx playwright install --with-deps chromium` in `web`. The runner needs Bash,
curl, Python 3 and free ports 4317 and 4318. Set `FJELL_DEMO_PORT` to choose
another unprivileged service port. The guide uses 4318. Stop any manually started
app first. The runner stops only its own Rust process.

- The default `cargo test` skips the explicit PostgreSQL test. Use the full command
  above to cover initialization, reopening, REST and GraphQL, authorization,
  concurrent replacements, closed statements and rollback after a projection fails.
- The frontend suite checks the projection contract. Playwright exercises edits,
  conflicts, recovery after a lost reply, keyboard navigation and narrow screens.
  Check for zero API requests in the browser guide even after an edit.
- Keep `FJELL_TEST_DATABASE_URL` restricted to a loopback database named
  `fjell_demo`. If setup fails, run `docker compose ps` before retrying.
  Use the schema named `fjell_ledger` for manual read-only inspection.
  Each Rust integration test uses its own generated schema.
- To audit the resolved graphs, run `npm --prefix web audit` and `cargo audit`
  with an installed RustSec checker. Investigate results against the actual lockfiles.

## Verify a change across languages

Follow the [Python portability exercise](../portable/README.md) for an independent
check. To include it in the browser suite, activate the Python environment from
that exercise and run `FJELL_VERIFY_PORTABLE=1 bash scripts/browsers.sh`. CI runs
this combination after the Python unit tests. Use the same isolated PostgreSQL
instance for both processes. The verifier rejects a writable transaction.

## Add a field without exposing the full Item

1. Describe who may see the field and add a negative test for a second account.
   Keep private fields out of the public graph selection.
2. Update the server-owned graph schema and selection, then the Rust response type
   and its validation. Review the Python projection and GraphQL query in
   `portable/verify.py` as well. Test missing, malformed and oversized values.
3. Review the SDL diff from `cargo run --locked -- --schema`. Update the checked
   contract only for intended changes. Extend the React parser and query together.
4. Capture the statement from a pristine synthetic fixture using the GET in
   [interfaces](interfaces.md). Check the contents before updating
   `web/src/fixture.json`. A Rust test compares the entire guide fixture with the
   projected statement, including keys, nested fields and ordering.
5. Exercise both interfaces. Verify integer amounts and ensure a failed projection
   inside a mutation rolls back. Rebuild and test both UI modes.

## Diagnose a stale edit

Open two tabs on the same local statement. Edit the category using REST in the first.
Without reloading, submit a different category through GraphQL in the second.
Expect `CONFLICT`, a disabled Save button and a reload action. The newly read category
must match the first tab. Reapply an edit only after reviewing the winning revision.
A lost response has an unknown outcome. Read before deciding to retry.

## Restore or upgrade

Stop the service and keep the disposable volume until inspection is complete.
For a code rollback, check out a known good revision, reinstall from its lockfiles
and run the verification steps against an isolated fixture. A fresh Compose project
name creates a separate local volume. Start only one project on port 55432 at once.
The fixture marker makes startup idempotent and does not migrate existing data.
Plan explicit schema changes separately. Never overwrite an existing user's records
with example data to repair a demo.

## Check the disconnected roster

Follow [the roster walkthrough](roster.md). With an isolated test database and
the browser prerequisites installed, `bash scripts/roster.sh` runs the Python
peer, the Rust API and the dedicated React build. The full cross-language
command `FJELL_VERIFY_PORTABLE=1 bash scripts/browsers.sh` now checks both
examples in sequence, stopping the ledger process before starting the roster.
Reserve the port for the entire run. The tests advance the synthetic roster
revision and restore the grant before returning.
