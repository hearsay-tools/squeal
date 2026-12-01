# 005-143 worker notes

Row 005-143 (wave 38): `readOwn` (`src/core/delivery/own-count.ts`) leaves out held non-edit files and ignored-only revisions.

## Changes

- `firstEdit` (local, replaces `changedAfter` in `readOwn`): one `revisions.range(since - 1, revision)` read, as before. Skips gap revisions, `start` revisions and `number <= since`; returns the first revision with a change whose `ignored !== true`, or `null`. `null` makes `readOwn` return `null`.
- Re-key entries are kept when `entry.last >= firstEdit` (was `entry.last > since`); owed files start `from: Math.max(entry.open, firstEdit)`.
- `heldFiles`: reads nothing unless an entry has `open !== null`. Then one `worktrees.get` for the root, `readPolicy(root)`; excludes nothing unless `groupTextsShown && testsAtEdit`. An unrun file of a configured group is held when its group is `commit`/`manual` and it is on request (`onRequestFiles`) or not queued (`pending === null`), or its group is `stop`, it is not running, and no open `run --all` checkpoint, whole-group request or narrow ask at its key covers it. Held files leave both `rekeyed` and `owed`. One `laneReads` shared by `onRequestFiles` and the stop check.
- `runAllOpen` is copied from `src/core/state/groups.ts` (private there; that file is outside my ownership). A later row could export it once.

## Decisions the brief did not settle

- A held file that already ran (`open === null`) stays in `rekeyed` (it has a result for the edit); tested.
- Stop-group checks read `reads.requests()` and the checkpoint progress lazily, only when a stop file is met.

## Trace pins adjusted

`test/delivery/trace-boundary-edits.test.ts`, both tests "after the session's own edit (first-edit line)" and "after the session's own edit when late": one `worktrees.get` added after `meta.get rekeyed` (the root read in `heldFiles` while a file is owed). The line is now:
`testFileKeys.list | meta.get rekeyed | worktrees.get | meta.get editsLate | worktrees.get | meta.get daemonExit | meta.get notes`.
No other trace or session-rows pin changed.

## Commands and results

- `pnpm install --frozen-lockfile`: exit 0.
- `timeout 300 pnpm exec vitest run test/delivery/own-count-held.test.ts` before the change: 8 failed, 7 passed (the request and 019-49 cases pass on old code as expected). After: 15 passed.
- The mixed-repo test against the unfixed `own-count.ts` (patch reverted, then re-applied): fails at `expected { files: 2 } to deeply equal { files: 1 }`.
- `timeout 600 pnpm exec vitest run test/delivery/own-count-held.test.ts test/delivery/late*.test.ts test/delivery/edits*.test.ts test/delivery/ignored*.test.ts`: 13 files, 130 tests passed.
- `timeout 600 pnpm exec vitest run test/delivery/trace-*.test.ts`: before the pin update 2 failed (the `worktrees.get` line above), after 6 files, 35 tests passed.
- `timeout 600 pnpm exec vitest run test/delivery/session-rows`: 1 file, 86 tests passed.
- `pnpm run lint`: clean after `biome format --write` on the touched files (3 warnings, 2 infos in files outside this row, pre-existing).
- `pnpm run typecheck`: exit 0.
- `squeal status --wait ... src/core/delivery/own-count.ts test/delivery/own-count-held.test.ts test/delivery/trace-boundary-edits.test.ts` (the change selects 902 test files; waited 60 s, 300 s, 400 s, 400 s, 500 s): no verdict for every file within the waits; last read at revision 5 (commit 6147185): 862 current, 39 pending, 6 known failures, none in delivery:
  - 4 bundle-drift checks (`test/harness/plugin.test.ts`, `test/harness/codex/packaging/runtime.test.ts`, `test/harness/pi/package.test.ts`, `test/harness/opencode/package.test.ts`): `cli/squeal.mjs differs from the build`. Expected: `src` changed and the brief forbids `pnpm run build`; the coordinator's build closes it.
  - `test/cli/install-sh.test.ts`: `expected '0.1.714' to be '0.1.717'`. Pre-existing on the base: `install.sh` has `SQUEAL_VERSION=0.1.714`, `package.json` 0.1.717; this row touches neither.
  - `test/harness/antigravity/fast-path.test.ts`: `expected 10.162633000000142 to be less than 10` (a p95 timing bound under host load; it reads no delivery code). Reported as transient, not rerun.
