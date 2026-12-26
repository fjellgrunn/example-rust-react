# Source map · example-rust-react

Follow the source paths in the checked revision and the setup instructions for this project.

## Start here

- [`src/api.rs`](https://github.com/fjellgrunn/example-rust-react/blob/f79396b6cdf3ceb127f1408731f363d9dddf19c7/src/api.rs) · file
- [`web/src/api.ts`](https://github.com/fjellgrunn/example-rust-react/blob/f79396b6cdf3ceb127f1408731f363d9dddf19c7/web/src/api.ts) · file

Inspect the Rust data boundary and the typed front-end client together. Compare GraphQL variables with the REST parameters. Run the service test on a private PostgreSQL instance.

Use these anchors to inspect the declarations and the relevant examples in a single revision. A file path is a reference for reading source. It does not grant a supported deep import. Confirm argument and return types before editing the caller.

## Read a check before implementing

- [`restricted_connection_and_routes`](https://github.com/fjellgrunn/example-rust-react/blob/f79396b6cdf3ceb127f1408731f363d9dddf19c7/src/data/tests.rs#L42)
- [`graph_maintains_scope_and_redacts_private_fields`](https://github.com/fjellgrunn/example-rust-react/blob/f79396b6cdf3ceb127f1408731f363d9dddf19c7/src/data/tests.rs#L66)
- [`corrupt_or_misplaced_values_fail_closed`](https://github.com/fjellgrunn/example-rust-react/blob/f79396b6cdf3ceb127f1408731f363d9dddf19c7/src/data/tests.rs#L106)
- [`graphql_schema_is_an_explicit_contract`](https://github.com/fjellgrunn/example-rust-react/blob/f79396b6cdf3ceb127f1408731f363d9dddf19c7/src/data/tests.rs#L379)
- [`monotonic_utc_milliseconds_even_when_the_clock_is_behind`](https://github.com/fjellgrunn/example-rust-react/blob/f79396b6cdf3ceb127f1408731f363d9dddf19c7/src/data/tests.rs#L388)

The [reference file](https://github.com/fjellgrunn/example-rust-react/blob/f79396b6cdf3ceb127f1408731f363d9dddf19c7/src/data/tests.rs) comes from `f79396b6cdf3ceb127f1408731f363d9dddf19c7`. Its SHA-256 is `577eb1f5dcb0f91b925fb53777ea6d152ead0b3d096138efa669c7fe98f7ce59`. Compare the complete file at that commit with the recorded bytes if there is a version discrepancy.

## Inspect the opt-in roster

- [Authority and submission check](https://github.com/fjellgrunn/example-rust-react/blob/f79396b6cdf3ceb127f1408731f363d9dddf19c7/src/roster.rs)
- [HTTP routes and GraphQL](https://github.com/fjellgrunn/example-rust-react/blob/f79396b6cdf3ceb127f1408731f363d9dddf19c7/src/roster/transport.rs)
- [React projection parser](https://github.com/fjellgrunn/example-rust-react/blob/f79396b6cdf3ceb127f1408731f363d9dddf19c7/web/src/roster/client.ts)
- [Python SQLite peer](https://github.com/fjellgrunn/example-rust-react/blob/f79396b6cdf3ceb127f1408731f363d9dddf19c7/roster/peer.py)
- [Two coaches, correction and revocation](https://github.com/fjellgrunn/example-rust-react/blob/f79396b6cdf3ceb127f1408731f363d9dddf19c7/src/roster/tests.rs#L168)

The complete roster test file at this revision has SHA-256
`eb2ac1d8d4c99932b5ca72a6e8cf907b58d493d73a8291f7a3ac78fe149c4945`. Use the
[roster walkthrough](../docs/roster.md) for local setup.

## Catch the wrong result

Replay the edit at its old revision and try another account. Require the winner to remain unchanged and keep private fields out of either response.

[Run the source checks](verify.md) · [Plan an integration](use.md)
