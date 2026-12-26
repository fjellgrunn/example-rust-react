# Verify example-rust-react

## Reproduce from source

[Baseline f79396b6cdf3](https://github.com/fjellgrunn/example-rust-react/tree/f79396b6cdf3ceb127f1408731f363d9dddf19c7) · [Evidence file](https://github.com/fjellgrunn/example-rust-react/blob/f79396b6cdf3ceb127f1408731f363d9dddf19c7/src/data/tests.rs)

Run source checks only from a clean, trusted checkout. An installed package may omit the test suite. Read the test file, fixtures, hooks and service requirements before running any commands. Installation may download dependencies and execute project build steps.

Set up the [disposable PostgreSQL lab](../docs/roster.md) and export
`FJELL_TEST_DATABASE_URL`. Use Python 3.12 and Playwright Chromium. These
commands change local synthetic fixtures. Stop other demo services first.

```sh
cargo test --locked -- --include-ignored
npm --prefix web ci
npm --prefix web run check
npm --prefix web test
(cd web && npx playwright install chromium)
bash scripts/roster.sh
```

## Test the consumer separately

The following is a proposed application exercise. The linked source check covers one part of the problem. It cannot certify the consuming application.

1. Start the isolated application with its fixtures. Fetch the same allowed entry through both transports and compare the fields the React view uses.
2. **Observe success.** Both transports agree on identity and the visible amount. One allowed edit at the observed revision is reflected on the next read.
3. **Break one assumption.** Replay the edit at its old revision and try another account. Require the winner to remain unchanged and keep private fields out of either response.
4. **Check the boundary.** The application defines its GraphQL schema and service policy. Fjell's graph selection API is a separate interface.

Start with an assertion that fails for the intended reason. A missing tool, permission failure or skipped case cannot serve as that failure. Restore the correct implementation, repeat both checks and keep the failing fixture in the suite.

## Verify a roster withdrawal

Two owner processes racing a correction must produce one winner. The SQLite peer may
retain its last observation while disconnected. After reconnect, it must
replace the changed identity even at the same count. A denied refresh must
clear the projection. Test the same registration number under the other
tenant and confirm both hosts reject a caller crossing scope.

## Handoff

Report the two response shapes, transaction outcome and rendered state without cookies or authorization headers.

Record the revision, runtime, command, exit status and skipped services. Separate the observed baseline, the observed application result and what remains unverified. Stop when the version or surface differs from the one reviewed. Request an updated source reference before proceeding.

[Integration](use.md) · [Machine contract](../FJELL_AGENT.json)
