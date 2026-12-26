# Rust service and React client in Project · example-rust-react

A browser may receive the same business view through REST and GraphQL. A real end-to-end test must exercise the shared server-side decision.

## Check the fit

A project adopting one type or one adapter need not copy a complete application.

The application defines its GraphQL schema and service policy. Fjell's graph selection API is a separate interface.

## Locate the implementation

Start at the root of the checked-out project. Match its revision to the consuming lockfile or the example's edition. The expected entry in the distributed project is `AGENTS.md`. If an older artifact has no guide, compare the version and revision with the [reference checkout](https://github.com/fjellgrunn/example-rust-react/tree/f79396b6cdf3ceb127f1408731f363d9dddf19c7). Use the matching guide as an external reference.

Use the project as a demonstration. Inspect its pinned dependencies before applying any example to an application.

## Start with the public surface

`src/api.rs`, `web/src/api.ts`

Inspect the Rust data boundary and the typed front-end client together. Compare GraphQL variables with the REST parameters. Run the service test on a private PostgreSQL instance.

Find the relevant definitions in [the source map](api.md). Inspect [the source example or test](https://github.com/fjellgrunn/example-rust-react/blob/f79396b6cdf3ceb127f1408731f363d9dddf19c7/src/data/tests.rs) for concrete argument shapes. Confirm imports with the package's own exports. Avoid paths inside an implementation just because an example can reach them from its source checkout.

## Ask for a bounded change

Start the isolated application with its fixtures. Fetch the same allowed entry through both transports and compare the fields the React view uses.

Keep application policy separate from what a library demonstrates. Both transports agree on identity and the visible amount. One allowed edit at the observed revision is reflected on the next read. Confirm the counterexample in [the verification guide](verify.md) before enabling the change.

## Compare one disconnected answer

Use the [roster exercise](../docs/roster.md). Let the SQLite peer observe two
eligible players. Stop the Rust service, advance the fixture as its host and
start the service again. Try the old identities with the current revision.
Require HTTP 409 and a fresh review. Keep the tenant, team, season, grant and
ordered registration keys attached to the decision. Never export the source
records to a coach or send private decision text in a report.

## Give the agent a starting point

In a project-aware coding tool such as Claude Code, point to the exact installed directory. In ChatGPT, share the contract file, public declarations or cited test, and a small synthetic input. Omit customer data and credentials. Without a runner, ask for a test and label its result as predicted.

> Read the installed example-rust-react manifest and FJELL_AGENT.json or the attached copies. State the revision and one reason to skip this dependency. Start the isolated application with its fixtures. Fetch the same allowed entry through both transports and compare the fields the React view uses. First propose a failing check. Replay the edit at its old revision and try another account. Require the winner to remain unchanged and keep private fields out of either response. Use only synthetic data. Ask before any external write or new service. Separate predictions from tests you actually ran. Report the two response shapes, transaction outcome and rendered state without cookies or authorization headers.

[Read the machine contract](../FJELL_AGENT.json) · [Open the workflow](SKILL.md)
