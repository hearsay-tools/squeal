# 005-174 notes (worker, 2026-12-13)

## What changed

- `src/core/daemon/policy-checks.ts`: the `runner` rule. Exactly `"jest"` gives
  `"checks[N].runner" must be one of "vitest", "nodeTest", "pytest"; Jest is supported through the top-level "jest" project list, not "checks[].runner", got "jest"; group "<name>" is left out`.
  The hint sits before `, got `, so `squeal checks` (`shown` in `src/cli/checks-config.ts`) keeps it and drops the value. `JEST_RUNNER_HINT` is exported for tests.
- `rust/crates/squeal-policy/src/checks.rs`: the same text, byte for byte (`tests/contract.rs` over `cases.jsonl`).
- No change to validation, effective checks, precedence or other diagnostics. `"Jest"`, `"jest "`, `"mocha"`, `["jest"]` keep the plain problem. A bad `at` or `name` on a jest group still reports first (rules run in key order: name, at, ..., runner). A group whose `after` names the rejected jest group is still left out.

## Tests

- `test/policy/checks-problems.test.ts`, `checks-after.test.ts`: the exact text; non-Jest variants; moment before runner.
- `test/contracts/policy/cases-lists.ts` + regenerated `cases.jsonl`: a case with a top-level `jest` list, a valid sibling, the non-Jest variants and the precedence cases.
- `test/cli/checks-config.test.ts`, `test/cli/setup/jest-runner-rejected.test.ts`: `checks` (no value shown) and `setup --check --json` `config.problems`.
- `test/contracts/cli/checks-cases.ts` `checks-rejected-jest` + Rust gap in `test/contracts/binary-gaps.ts` (032-256 removes it).
- `evals/discovery/discovery.json` d2-jest `setup.problems` and `test/evals/discovery-setup.test.ts`: Jest and Mocha now differ in `checks`; the strict gate still rejects Mocha.

## For the coordinator

- `test/evals/discovery-setup.test.ts` reads the committed `plugins/claude-code/dist` bundle: it fails (2 tests) until the bundle is rebuilt. Against a scratch bundle of this branch built outside the worktree it passed 11/11.
- Test files must not spell the runner list literally: `test/version-sensitive.test.ts` reads `nodeTest` in a test file as a node:test caller. The new tests build it from `CHECK_RUNNERS` or from discovery.json.
- `test/contracts/cli/README.md` still lists only the two older checks cases; not owned here.
