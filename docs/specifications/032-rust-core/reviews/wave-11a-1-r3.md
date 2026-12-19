# Wave 11a-1 R3 review: PASS

**0 blockers, 0 should-fix, 0 nits.** Candidate `b2423856cb4437bc2b9bbc9efa3c30fa60bb4abc`, range `bf54751b5a..b2423856cb`. This review closes [R2's B2 and macOS CI note](wave-11a-1-r2.md) for 032-336. No D15 exception needed.

## Verification on the clean candidate

- `export GIT_NO_REPLACE_OBJECTS=1; git rev-parse HEAD origin/cand/032w11a-1-r3; git ls-remote origin refs/heads/cand/032w11a-1-r3`: all three matched the candidate. `git diff --stat bf54751b5a..HEAD`: 4 files, +20/-4. `git diff --check bf54751b5a..HEAD` and `git status --short`: empty, including after the probes.
- `gh run list --commit b2423856cb4437bc2b9bbc9efa3c30fa60bb4abc` and `gh run view 50476878093 --json jobs`: Private material `50476878035` and Rust `50476878093` passed on attempt 1. Ubuntu x64, Ubuntu ARM and macOS 26 all passed. `gh api --allow-escape-sequences repos/{owner}/{repo}/actions/jobs/155750162500/logs` confirmed both tests on macOS 26:

  ```text
  test setup::codex::launcher_config_names_the_plugin_beside_the_binary_and_writes_nothing ... ok
  test setup::choices::verification_accepts_both_a_code_span_and_a_labelled_imperative ... ok
  ```

- `gh run view 50476878063 --attempt 1 --json jobs`: Rust parity's CLI parity and engine passed. Native hook processes (floor-first) failed on `history::waiting::private_lost_output` (job `155750162963`, outside this delta). `gh run view 50476878063 --json status,conclusion,attempt,headSha,jobs`: that job (`155753377105`) and the whole run passed on attempt 2 at the same SHA.
- `squeal checks` and `squeal status --wait 60000`: revision 1 returned on quiet with no affected test files. The remote stayed dormant. Two `squeal status --wait 60000 docs/specifications/032-rust-core/reviews/wave-11a-1-r3.md` waits timed out with the selection unknown. No local Rust verdict from Squeal. This narrow Rust-only review used CI and local CLI probes, not a local workspace build, pnpm gates, full Vitest suite or benchmark.
- `squeal hold -- python3 -` ran the supplied debug binary (its worktree at the candidate, `rust/` clean) and `node --disable-warning=ExperimentalWarning plugins/claude-code/dist/cli/squeal.mjs` from the checked-in bundle on Node 22.19.0 and 26.13.0. Temporary directories, isolated homes and no live harness writes.

## Blockers, should-fix and nits

None.

## What fits

### B2: gate classification and reword

`rust/crates/squeal-cli/src/setup/gates.rs:119-127` tests `prefix[m.end()..]`. The prefix stops before the test command's opening backtick, just like `src/cli/setup/gates.ts:208-212,273-274`. An earlier lint span satisfies the direct lookahead. Without one, the labelled imperative still gets a chance.

Staged each line alone in `AGENTS.md` in a fresh Git repo. Ran all three `setup --plan --json` commands before applying edits. Restored the original line before each `init --gate AGENTS.md:1=reword`. Plan stdout, apply exit and resulting file bytes matched for all seven inputs.

| Input | Gates / mentions | Apply |
| --- | --- | --- |
| ``Verification: `npm run lint`, `npm test`.`` | 1 / 0 | 0, lint preserved |
| ``Verification: run `npm test`.`` | 1 / 0 | 0, reworded |
| ``**Verification:** Run `npm test`.`` | 1 / 0 | 0, reworded |
| ``Verification: Run `npx vitest run` before committing.`` | 1 / 0 | 0, reworded |
| ``Verification: `npm test`.`` | 0 / 1 | 1, unchanged |
| ``Verification: never run `npm test`.`` | 0 / 1 | 1, unchanged |
| ``Verification: Run `npm test` as an example.`` | 0 / 1 | 1, unchanged |

Every edit replaced only the test command with `squeal run --all --wait 110000` and added the original-command fallback. Each refusal reported `no gate line AGENTS.md:1`. `tests/setup/choices.rs:246-284` checks the single-span refusal and exact bytes alongside the positive cases.

### macOS: executable aliases and plugin data

`rust/crates/squeal-cli/src/init/codex/launcher.rs:17-20` canonicalizes the executable before taking its parent, retaining the original path if resolution fails. `paths.rs:53-63` still takes `PLUGIN_DATA` or the Codex home spelling unchanged. `tests/setup/codex.rs:75-118` now enters through a symlink outside the plugin and checks every exported command.

Locally, ran `init --harness codex --print-launcher-config` through file and checkout symlinks with a symlinked `HOME`, then with explicit `PLUGIN_DATA` through that same alias. Both cases exited 0 with empty stderr. All 10 commands used the canonical plugin root and lexical data path. Stdout, including all 10 trust entries, matched TypeScript byte for byte. The temporary home stayed empty and no project config appeared.

## Next-wave inputs

No further repair for either R2 item. Preserve the prefix boundary and keep executable resolution separate from data path selection. This review covers only the pinned SHA.
