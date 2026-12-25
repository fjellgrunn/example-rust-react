# Rust service and React client in Project · example-rust-react

A browser may receive the same business view through REST and GraphQL. A real end-to-end test must exercise the shared server-side decision.

## Check the fit

A project adopting one type or one adapter need not copy a complete application.

The application defines its GraphQL schema and service policy. Fjell's graph selection API is a separate interface.

## Locate the implementation

Start at the root of the checked-out project. Match its revision to the consuming lockfile or the example's edition. The expected entry in the distributed project is `AGENTS.md`. If an older artifact has no guide, compare the version and revision with the [reference checkout](https://github.com/fjellgrunn/example-rust-react/tree/851c510f8b672db42cf3d2d0c16c23efc3a4627d). Use the matching guide as an external reference.

Use the project as a demonstration. Inspect its pinned dependencies before applying any example to an application.

## Start with the public surface

`src/api.rs`, `web/src/api.ts`

Inspect the Rust data boundary and the typed front-end client together. Compare GraphQL variables with the REST parameters. Run the service test on a private PostgreSQL instance.

Find the relevant definitions in [the source map](api.md). Inspect [the source example or test](https://github.com/fjellgrunn/example-rust-react/blob/851c510f8b672db42cf3d2d0c16c23efc3a4627d/src/data/tests.rs) for concrete argument shapes. Confirm imports with the package's own exports. Avoid paths inside an implementation just because an example can reach them from its source checkout.

## Ask for a bounded change

Start the isolated application with its fixtures. Fetch the same allowed entry through both transports and compare the fields the React view uses.

Keep application policy separate from what a library demonstrates. Both transports agree on identity and the visible amount. One allowed edit at the observed revision is reflected on the next read. Confirm the counterexample in [the verification guide](verify.md) before enabling the change.

## Give the agent a starting point

In a project-aware coding tool such as Claude Code, point to the exact installed directory. In ChatGPT, share the contract file, public declarations or cited test, and a small synthetic input. Omit customer data and credentials. Without a runner, ask for a test and label its result as predicted.

> Read the installed example-rust-react manifest and FJELL_AGENT.json or the attached copies. State the revision and one reason to skip this dependency. Start the isolated application with its fixtures. Fetch the same allowed entry through both transports and compare the fields the React view uses. First propose a failing check. Replay the edit at its old revision and try another account. Require the winner to remain unchanged and keep private fields out of either response. Use only synthetic data. Ask before any external write or new service. Separate predictions from tests you actually ran. Report the two response shapes, transaction outcome and rendered state without cookies or authorization headers.

[Read the machine contract](../FJELL_AGENT.json) · [Open the workflow](SKILL.md)
