# Wave 28 (row 020-70): card 4, the gate's pieces move to the core. Use /worker.

The human, 2026-11-30 (task 8e9f68fe: implement all Strong cards; coordinator ff9429e9). One row. Design: `research/gate-session.md`; read "Decisions", "The module" and "Counts that must move". The pins of row 020-69 are on your base: `test/cli/code-gate-moments.test.ts`, `code-gate-files-moments.test.ts`, `test/code/gate/collect-prerun.test.ts`.

## 020-70: the gate's pieces move to the core

Shape: slice. A move: no line of logic changes. If a move seems to need a logic change beyond the one parameter named below, stop and ask.

Outcome: everything a gate run needs besides its two drivers lives under `src/core/code/gate/`, so the next rows can build one session there; the CLI keeps the runners' table, the drivers and the words.

Why a parameter is needed: `src/core/code/` imports no runner's folder (row 016-36, `test/runners/boundaries.test.ts`). `storedFiles` calls `daemonAdapters`, which imports the Vitest and node:test adapters, and `code-gate-stored.ts` imports `OBSERVED_ADAPTER_SUFFIX` from the Vitest runner. Both stay in the CLI and reach the moved code as values.

Read: `src/cli/code-gate-stored.ts` (all), `code-gate-durations.ts` (all), `code-gate-files-env.ts` (all), `code-gate-log.ts` (all), `code-gate-progress.ts` (all), `src/cli/code-gate.ts:76-96` (`ADAPTERS`), `test/runners/boundaries.test.ts:1-40`.

First edit: create `src/cli/code-gate-runners.ts` and move into it `ADAPTERS` (from `code-gate.ts`) and `daemonAdapters` (from `code-gate-stored.ts`), unchanged; point their importers at it (`src/cli/code.ts`, `code-gate-files.ts`, `proof.ts`, `status-at-commit-run.ts`, `status-at.ts`, and the test helpers `test/cli/status-at-now-stand-in.ts`, `test/commit/at-keys-fixture.ts`, `at-keys-ci-fixture.ts`, `at-keys-killed-child.ts`). Typecheck, commit.

Then, one file at a time, each with a typecheck and a commit:
- `collectWithStores`, `Collected`, `storedFiles` and their private helpers (`told`, `inOrder` and the like) from `code-gate-stored.ts` to `src/core/code/gate/with-stores.ts`. The one logic-neutral change: where the moved code calls `daemonAdapters` or reads `OBSERVED_ADAPTER_SUFFIX`, it takes them as a parameter (one object, for example `keying: { adapters: (root, policy, tempDir) => Promise<RunnerAdapter[]>; observedSuffix: string }`), and its two callers (`code-gate.ts`, `code-gate-files.ts`) and the tests that call `storedFiles` (`test/cli/code-gate-stored.test.ts`, `code-gate-keep-stop.test.ts`, `code-gate-keep-kit.ts`) pass the CLI's values from `code-gate-runners.ts`. `code-gate-stored.ts` is deleted.
- `code-gate-durations.ts` to `src/core/code/gate/durations.ts` (`git mv`); importers: `code-gate.ts`, `code-gate-files.ts`, `status-at-call-run.ts`, `status-at-next.ts`, `test/cli/code-gate-durations.test.ts`, `test/code/gate/narrow-parity.test.ts`.
- `code-gate-files-env.ts` to `src/core/code/gate/session-env.ts` (`git mv`); importers: `code-gate-files.ts`, `test/cli/code-gate-files-env.test.ts`.
- From `code-gate-log.ts` to `src/core/code/gate/run-log.ts`: `LOG_BUSY_TIMEOUT_MS`, `LogRetention`, `LogKeeping`, `LogKeeper`, `runLogKeeper` and what they use. `keptLogsLine` is words and stays in `code-gate-log.ts`.
- From `code-gate-progress.ts` to `src/core/code/gate/run-times.ts`: `timed` and what it uses. `overrunText` is words and stays.
- Core tests stop importing the CLI: `test/code/gate/collect-fixture.ts` builds its adapters from the runners' factories as `ADAPTERS` does (the same four lines), not from `src/cli`; `test/code/gate/narrow-parity.test.ts` imports the durations from the core; `test/code/gate/narrow.test.ts`, which tests the CLI's argument parser and report words, moves to `test/cli/code-gate-narrow.test.ts` with `git mv` and its relative imports corrected.

If a moved file would import something under `src/cli` (a words function, the status command), that piece is words: leave it in the CLI file and pass its result in, and name it in your final message. If a moved file's test lives under `test/cli/` it may stay there; say which.

Owns: the files named above and import lines anywhere under `src/` and `test/`. Leave alone: `src/core/code/gate/collect.ts`, `stored.ts`, `keep*.ts`, `evaluate.ts`, `report.ts`, the bodies of `gate()` in `code-gate.ts` and `gateFiles()` in `code-gate-files.ts` beyond their import lines and the one new argument, `src/cli/code-gate-prerun.ts`, `code-gate-relaunch.ts`.

Do not edit `docs/`, `package.json`, `plugins/`. Do not run `pnpm run build`. No full suite: read `squeal status --wait 60000 <changed path>...`; a direct run only as `timeout 600 pnpm exec vitest run <explicit paths>`. Finish with `pnpm run lint` and `pnpm run typecheck`. Files under about 300 lines.

Done when:
- `src/cli/code-gate-stored.ts`, `code-gate-durations.ts` and `code-gate-files-env.ts` do not exist.
- `grep -rn 'from "\.\./\.\./\.\./cli\|from "\.\./\.\./cli\|src/cli' src/core/code/gate` finds nothing, and `timeout 600 pnpm exec vitest run test/runners/boundaries.test.ts` passes.
- `grep -rl "src/cli" test/code/gate` finds nothing.
- For each moved function, its body at your base and now differ only in import paths and the one parameter (say how you checked, for example `git diff -M --stat` showing renames with high similarity and a diff of each moved block).
- The pins of row 020-69 and these pass with import lines changed only (once directly with `timeout 600`): `test/cli/code-gate.test.ts`, `code-gate-stored.test.ts`, `code-gate-keep.test.ts`, `code-gate-keep-early.test.ts`, `code-gate-durations.test.ts`, `code-gate-files.test.ts`, `code-gate-files-env.test.ts`, `code-gate-files-environment.test.ts`, `code-gate-log.test.ts`, `code-gate-progress.test.ts`, `code-gate-prerun.test.ts`, `test/code/gate/collect.test.ts`, `narrow-parity.test.ts`, `test/cli/code-gate-narrow.test.ts`, `test/commit/at-keys.test.ts`.

Final message: the new files with what each holds and its line count, every moved symbol with its old and new place, the parameter's type and its callers, anything you left in the CLI as words, the checks with their real output.
