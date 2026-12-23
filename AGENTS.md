# Work on Fjell Ledger

This is a runnable local example. Read [the walkthrough](README.md),
[the API contract](docs/interfaces.md) and [the playbooks](docs/playbooks.md).
The same React source has two builds. Keep the public guide independent of the service.

## Trace the change

1. Start with a specific ledger operation and a failing test. Map its typed key,
   parent order, actor, returned fields and failure cases.
2. For storage or policy work, inspect `src/data.rs`, `fixtures/ledger.json` and
   `src/data/tests.rs`. The caller can only recategorize an open entry with its current
   revision. Preserve its key, amount, currency, merchant and private fields.
3. For read shape changes, inspect `fixtures/schema.json`, `fixtures/selection.json`,
   `src/projection.rs`, `docs/schema.graphql` and `web/src/model.ts`. Keep the public
   selection explicit. Check a missing merchant, a second owner and numeric zero.
4. For transport changes, compare `src/api.rs` with `web/src/api.ts`. Use variables.
   Never log bodies, query text, connection strings or driver errors. Exercise both
   REST and GraphQL and check that transport failures cannot silently trigger writes.
5. Run the clean verification playbook. Record tested commits, Rust and Node versions,
   commands, outcomes and any untested behavior. Review lockfile changes explicitly.

## Boundaries

Use disposable local PostgreSQL 17 and synthetic fixtures only. Do not point the
example at a shared database, run schema cleanup outside the generated test schema,
or publish the local service. The fixed account is a teaching device. The server
must enforce it, regardless of the account in the URL or query.
Keep dependencies pinned to reviewed upstream commits, retain both lockfiles
and verify the application from a checkout without sibling directories.

## Cross-language regression check

For any change to storage, keys or projection, use the [Python exercise](portable/README.md).
Preserve its explicit read-only database transaction and temporary directory.
Compare the full trusted copies first and the public views separately. The
independent reader must reject another account's entry and a malformed or
truncated snapshot. The CI browser job runs this check after both APIs write.
