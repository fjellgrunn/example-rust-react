# Verify example-rust-react

## Reproduce from source

[Baseline 851c510f8b67](https://github.com/fjellgrunn/example-rust-react/tree/851c510f8b672db42cf3d2d0c16c23efc3a4627d) · [Evidence file](https://github.com/fjellgrunn/example-rust-react/blob/851c510f8b672db42cf3d2d0c16c23efc3a4627d/src/data/tests.rs)

Run source checks only from a clean, trusted checkout. An installed package may omit the test suite. Read the test file, fixtures, hooks and service requirements before running any commands. Installation may download dependencies and execute project build steps.

Use the documented private PostgreSQL lab for service tests. Check the Rust API and web client independently.

```sh
cargo test --locked
cd web
npm ci
npm test
```

## Test the consumer separately

The following is a proposed application exercise. The linked source check covers one part of the problem. It cannot certify the consuming application.

1. Start the isolated application with its fixtures. Fetch the same allowed entry through both transports and compare the fields the React view uses.
2. **Observe success.** Both transports agree on identity and the visible amount. One allowed edit at the observed revision is reflected on the next read.
3. **Break one assumption.** Replay the edit at its old revision and try another account. Require the winner to remain unchanged and keep private fields out of either response.
4. **Check the boundary.** The application defines its GraphQL schema and service policy. Fjell's graph selection API is a separate interface.

Start with an assertion that fails for the intended reason. A missing tool, permission failure or skipped case cannot serve as that failure. Restore the correct implementation, repeat both checks and keep the failing fixture in the suite.

## Handoff

Report the two response shapes, transaction outcome and rendered state without cookies or authorization headers.

Record the revision, runtime, command, exit status and skipped services. Separate the observed baseline, the observed application result and what remains unverified. Stop when the version or surface differs from the one reviewed. Request an updated source reference before proceeding.

[Integration](use.md) · [Machine contract](../FJELL_AGENT.json)
