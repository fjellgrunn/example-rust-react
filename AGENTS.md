# Using example-rust-react with an agent

A browser may receive the same business view through REST and GraphQL. A real end-to-end test must exercise the shared server-side decision.

**Read first.** Open [FJELL_AGENT.json](FJELL_AGENT.json) beside this file. Check `distribution` against the application before selecting `src/api.rs`, `web/src/api.ts`. Use the project as a demonstration. Inspect its pinned dependencies before applying any example to an application.

Inspect the Rust data boundary and the typed front-end client together. Compare GraphQL variables with the REST parameters. Run the service test on a private PostgreSQL instance.

**Skip it when appropriate.** A project adopting one type or one adapter need not copy a complete application.

**First test.** Replay the edit at its old revision and try another account. Require the winner to remain unchanged and keep private fields out of either response.

Choose the [API references](agent/api.md), [integration guide](agent/use.md), [verification steps](agent/verify.md) or [task instructions](agent/SKILL.md). Use the source instructions only in a matching checkout. This guidance grants no access or permission to change a service.

---

## Working in the source repository

The following project notes apply to the source checkout. Some commands and links refer to tests or tools omitted from installed packages. Check the cited revision before comparing results.

# Work on Fjell Ledger

This is a runnable local example. Read [the walkthrough](README.md),
[the API contract](docs/interfaces.md) and [the playbooks](docs/playbooks.md).
The same React source has two builds. Keep the public guide independent of the service.

## Opt-in roster

Read [the roster playbook](docs/roster.md) and [the consumer trial](roster/trial.py).
Use only synthetic local PostgreSQL. Keep `--roster` and `--roster-away` separate
from the default ledger service. The host selects the coach. Before a submission,
the authority must recheck the grant, revision and exact ordered player identities.
Preserve the distinction between registration number 0 and player text "0".
A revoked client must clear its local projection on the next authority contact.
Report the observed count, revision and outcome. Omit restricted decisions.
Use `bash scripts/roster.sh` after the browser and database setup.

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
