PASS e2e6ad7fd7f159e3e36ee72f1fc78f884d2bdd9e

Independent review of `57765c695f..e2e6ad7fd7`, row 981 part one. **0 blockers.** Read all 20 changed files and the affected admission, completion, confirmation, discovery and writer paths before the author's invariant list. No product edits.

## Verification

- Exact base and head, separate release target directories and binaries, one reused boat.dev machine. Node 26.13.0; Python 3.10.20 and 3.13.14; Jest 30.5.2.
- Both trees: `pnpm install --frozen-lockfile`, `pnpm run build`, `cargo build --locked --release -j2 -p squeal-daemon`: exit 0. No generated plugin drift.
- Head: `pnpm run lint`, `pnpm run typecheck`, and `cargo fmt --check` from `rust/`: exit 0; lint reported 7 warnings and 2 informational messages.
- `pnpm exec vitest run test/contracts/keys/keys.test.ts`: 3 passed. `pnpm exec vitest run test/keys/key-format.test.ts`: 12 passed, including the release comparison with uv and both Python versions. Early attempts lacked transferred Git fixtures; the completed run passed after those were supplied, with an unrelated missing-object warning.
- `cargo test --locked --release -j2 -p squeal-engine --lib assembly::host::python::tests -- --nocapture`: 2 passed.
- `cargo test --locked --release -j2 -p squeal-engine --test assembly pytest_stands -- --nocapture`: both tests initially timed out establishing their baseline while the other jobs were active. Each then passed alone with `--test-threads=1` (3.46 s and 49.84 s). The first timeout is retained in the evidence; its cause was not established.
- `cargo test --locked --release -j2 -p squeal-engine --test assembly jest_looks -- --include-ignored --nocapture`: 2 passed. Six early/late repair, rebreak and revert cases prove the intended same-worker behavior; the long second look is cut.

## Required independent runs

For every snapshot, compared current pass/fail with a plain runner: the selected Python's `python -m pytest -q -p no:cacheprovider FILE`, or `npx --no-install jest --runInBand --no-cache FILE`. Plain runs omit only fixture gates and tracing. Saved status JSON and judge answers together. No missing current result counted as an answer.

- **A:** 64 randomized pytest histories, **270 judged answers**, including 4 seed answers; **266 after edits, 0 wrong passes, 0 stale failures called current**. Changes cover source, new/removed tests, conftest, pytest.ini, pyproject, requirements/lock, actual wheel install/removal, interpreter, environment, package shadowing, .pth and namespace imports. Moments include an open gated run, a writer lock released after mutation, and before the hook. Hooks were captured; sampled old failures were explicitly marked stale.
- **B:** **100 post-edit Jest answers, 0 mismatches** (seed excluded). Random delays of 0–750 ms after a new current failure; repair, another break, repair/revert, setup and manual mock changes. Tests mutate globals and mocks to catch state carried into the next run. Worker continuity for the intended second look is established by the focused tests, not inferred from randomized-run PIDs.
- **C:** **40 paired edits, 320 answers, 0 mismatches**, two simultaneous Git worktrees with shared daemon HOME/runtime. One installs alternating actual wheel versions; the other remains broken. The initial fixture used different runtime roots and was rejected; it was stopped and replaced before the counted run.
- Base controls: 16 pytest histories and 10 Jest rounds, 79 judged answers including seeds, 0 mismatches. Early smoke snapshots without an explicit status selection were excluded.

## Import graph and boundaries

Eight independent base/head comparisons across Python 3.10 and 3.13 matched: a cyclic 1,200-module tree, namespaces, directory links, latin-1/invalid source, nested imports and mapped modules produced equal output; unreadable directories and file links gave the same refusal. Graph times were lower on head, but concurrent work makes these unsuitable as a benchmark score.

The local pytest reuse path requires the published environment and keys, an affirmative producer answer, then the disk fence. Withdrawals and doubt force fresh work. An install after the producer answers is found by the next question, as before. Jest's grace keeps a qualifying worker, while the affected old result remains barred. No new correctness failure found at these boundaries.

## CI and limits

Exact-head parity [52032522438](https://github.com/hearsay-tools/squeal/actions/runs/52032522438) was cancelled: 10 jobs passed, 4 cancelled, none failed. Replacement [52034954679](https://github.com/hearsay-tools/squeal/actions/runs/52034954679): 13 jobs passed; **Engine host tests (dev-first, rest) pending at 02:25 Europe/Warsaw on 2026-12-27**. Exact-head Private material passed. This review does not supply a full-suite CI pass.

Not tested here: a scored benchmark, local Node 22 repetition, macOS/Windows, container/remote reuse, or large-project Jest coverage. A–C are complete. Squeal's host checks do not cover the changed Rust assembly suite; explicit focused release checks supplied that evidence. The final `squeal status --wait 60000` for the report was unverified: the isolated documentation worktree has no running daemon or test inventory. No runtime files changed there.

Evidence: published `review981-evidence.tar.gz` contains probes, per-snapshot judgments, hooks, build/test output, counts and CI snapshots. The same machine is retained for the coordinator's immediately following container review, then must be deleted. No implementation change or follow-up fix requested.
