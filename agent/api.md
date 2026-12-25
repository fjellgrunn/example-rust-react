# Source map · example-rust-react

Follow the source paths in the checked revision and the setup instructions for this project.

## Start here

- [`src/api.rs`](https://github.com/fjellgrunn/example-rust-react/blob/851c510f8b672db42cf3d2d0c16c23efc3a4627d/src/api.rs) · file
- [`web/src/api.ts`](https://github.com/fjellgrunn/example-rust-react/blob/851c510f8b672db42cf3d2d0c16c23efc3a4627d/web/src/api.ts) · file

Inspect the Rust data boundary and the typed front-end client together. Compare GraphQL variables with the REST parameters. Run the service test on a private PostgreSQL instance.

Use these anchors to inspect the declarations and the relevant examples in a single revision. A file path is a reference for reading source. It does not grant a supported deep import. Confirm argument and return types before editing the caller.

## Read a check before implementing

- [`restricted_connection_and_routes`](https://github.com/fjellgrunn/example-rust-react/blob/851c510f8b672db42cf3d2d0c16c23efc3a4627d/src/data/tests.rs#L42)
- [`graph_maintains_scope_and_redacts_private_fields`](https://github.com/fjellgrunn/example-rust-react/blob/851c510f8b672db42cf3d2d0c16c23efc3a4627d/src/data/tests.rs#L66)
- [`corrupt_or_misplaced_values_fail_closed`](https://github.com/fjellgrunn/example-rust-react/blob/851c510f8b672db42cf3d2d0c16c23efc3a4627d/src/data/tests.rs#L106)
- [`graphql_schema_is_an_explicit_contract`](https://github.com/fjellgrunn/example-rust-react/blob/851c510f8b672db42cf3d2d0c16c23efc3a4627d/src/data/tests.rs#L384)
- [`monotonic_utc_milliseconds_even_when_the_clock_is_behind`](https://github.com/fjellgrunn/example-rust-react/blob/851c510f8b672db42cf3d2d0c16c23efc3a4627d/src/data/tests.rs#L393)

The [reference file](https://github.com/fjellgrunn/example-rust-react/blob/851c510f8b672db42cf3d2d0c16c23efc3a4627d/src/data/tests.rs) comes from `851c510f8b672db42cf3d2d0c16c23efc3a4627d`. Its SHA-256 is `004651773920c86f38d2763f57dfc9ce18fe15bb5df9fa5cb01ec0df795b20f9`. Compare the complete file at that commit with the recorded bytes if there is a version discrepancy.

## Catch the wrong result

Replay the edit at its old revision and try another account. Require the winner to remain unchanged and keep private fields out of either response.

[Run the source checks](verify.md) · [Plan an integration](use.md)
