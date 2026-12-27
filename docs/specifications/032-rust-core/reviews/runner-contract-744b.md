# 032-744 part two: PASS

Reviewed range `c2c019078b7347eda389d38b565571eaccbcc6bd..d7291cc07f1128d5cbae66d663e8ed24b28ce9b5` at head `d7291cc07f1128d5cbae66d663e8ed24b28ce9b5`. This is a PASS. I found no changed behaviour and no affected cell left untested.

## Verification

The candidate SHA and a clean tree were checked before the review. A clean boat.dev checkout was used for every Rust command. `pnpm install --frozen-lockfile`, `pnpm run lint`, `pnpm run typecheck` and `pnpm run build` completed. Lint reported the repository's existing seven warnings and two infos; it made no changes. `cargo fmt --check` completed. `cargo clippy --locked -p squeal-engine -p squeal-remote --all-targets -- -D warnings` completed. The head tests completed with no failures: the squeal-engine test run passed, and squeal-remote passed 382 tests plus its empty doc-test set.

GitHub had no CI run listed for this exact SHA. Squeal's affected-test wait stayed unverified: the remote dormant test set was not listed after 60 seconds. No claim is made from that wait.

## Required run 1: change each affected cell

Each mutation was made in a clean copy, the named test was run, and the mutation was discarded. Every changed cell made its test fail. The Vitest slot mutation was repeated after `cargo clean -p squeal-engine` because the first incremental attempt reused the old test binary; the clean rerun was red.

| Cell changed | Test | Result |
| --- | --- | --- |
| `slot`: Vitest, node:test, Jest, pytest | `assembly::host::facts::tests::configured::slot` | 4/4 red |
| `separate_pass`: all four runners | `assembly::host::facts::tests::runs::separate_pass` | 4/4 red |
| Vitest `separate_pass` | `assembly::host::facts::tests::runs::two_fast_runs_of_a_part` | red |
| `dormant_listing`: all four runners | `assembly::host::facts::tests::listed::dormant_listing` | 4/4 red |
| `missing_imports_block_reuse`: all four runners | `assembly::host::facts::tests::listed::takes_stored_results` | 4/4 red |

The stored-result test still has a written answer. It checks the product result against the literal place answer `JsHere | PytestHere | Container`, and checks the runner exception separately with the literal node:test condition. It is not only a table-to-itself comparison.

## Required run 2: base and head contract drivers

I ran the same contract driver against the base and head, with `SQUEAL_NODE` set, after printing the revision and status for each side. The command was:

```text
cd rust && SQUEAL_NODE=$(command -v node) cargo test --locked -p squeal-engine --lib facts:: -- --include-ignored --test-threads=2
```

Both sides passed **29 tests, 0 failed**. The driver covers the required cases through the engine's project/host fixtures:

- `configured::slot` uses several files, `batchSize: 4`, and a JS project `batchSize: 3` for every runner.
- `listed::dormant_listing` covers a sleeping-machine listing and refuses it when a container or a non-listable runner is present.
- `runs::separate_pass` covers slow Vitest beside a listing; `runs::two_fast_runs_of_a_part` forces the second fast launch and checks both runs.
- `listed::takes_stored_results` supplies another worktree's stored result and checks node:test both with imports and with a walk without imports.
- The same command also covers command, container, routed and local forms in the full `At` matrix.

The base and head had equal test counts, verdicts and failure text: all 29 passed. The full head engine and remote test runs also passed. I did not use a real external Docker daemon or a real remote provider; the repository fixtures provide those host forms.

## Required run 3: branch inventory

Using `docs/specifications/032-rust-core/research/probes/runner-branches/check.mjs` and its inventory from the approved design:

```text
node .../runner-branches/check.mjs c2c019078b7347eda389d38b565571eaccbcc6bd
node .../runner-branches/check.mjs d7291cc07f1128d5cbae66d663e8ed24b28ce9b5
```

Both commands exit 1 because the inventory deliberately contains known stale and unclassified entries. The relevant count changed exactly as expected: set A went from **91 lines in 24 files** to **86 lines in 23 files**, a drop of five replaced branch lines. Sets B and C stayed at 18 and 257 lines. No new relevant classified line appeared.

## Findings

None.

## Not tested

No exact-SHA GitHub CI result was available. Squeal's remote dormant validation did not list a result. No real Docker daemon or remote provider was used; the engine's contract fixtures were used for the required base/head comparison. No benchmark was required for this pure fact-branch move.
