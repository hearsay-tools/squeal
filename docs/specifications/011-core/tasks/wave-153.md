# Wave 153: a newly added included test stays outside runner inventory (row 011-493)

Coordinator 14e13252. Row 011-493 (was gh-161, holds gh-252). The human approved the fix on 2026-12-06 through task db598f09.

## R1: diagnose the live 0.1.759 case (research)

**Outcome.** One findings file, `docs/specifications/011-core/research/issue-161-live.md`, that names the code path by which `packages/web/src/components/use-swipe-to-close.test.tsx` stayed out of the listing from revision 3 to revision 8, with a reproduction that fails on current main.

**Shape.** Research. Read-only on product code. Use /researcher.

**Evidence (read-only, never write, start or wake anything there).**
- Daemon log: `~/projects/cezar/.git/squeal/logs/daemon-4b7450710ac28641.log` (worktree id `4b7450710ac28641`, daemon pid 3750537, 19:27:55Z to 20:31:37Z on 2026-12-05). Look at 19:30 to 19:40: `CI results: database is locked`, `the store was busy ... the runner part of revision 2`, the reconnect `tree of 5441 files, 0 sent`.
- Agent transcript: `~/projects/cezar/.ai/squawk/runs/b3f598d5-7053-482e-a35c-9b847ebb147e.ndjson`, events 77 to 135 (the `squeal status --wait`, `squeal run tests`, `squeal status --full` outputs). Quote only short excerpts; never commit the transcript.
- Store: `~/projects/cezar/.git/squeal/store.sqlite` (4.6 GB, live, shared by other worktrees). Query only with a read-only URI (`file:...?mode=ro`); do not copy it. Rows for worktree `4b7450710ac28641`: revisions, refined revision, runner-part state, listed test files of the `web` Vitest project. `reference-squeal-store-forensics` in the agent memory describes the tables.
- The worktree is gone; its project config is in the cezar repository at the commit the log names (`git -C ~/projects/cezar show <sha>:packages/web/vitest.config.ts` etc.).

**Questions.** (1) Did the revision-3 add reach the runner part at all (watcher event, `stale.ts` path match, `clearSpecificationsCache`), and under `planning: "remote"` where does listing happen (spec 026 D8.3, `src/core/runner-host/remote/`, `src/core/daemon/runner-assembly/listing.ts`, `dormant-listing.ts`)? (2) Which file did the count rise 2294 to 2295 for, and why not this one? (3) Did the busy store (`runner part of revision 2` delayed 17.5 s) or the reconnect drop or overwrite the revision-3 listing, so later revisions never re-list it? (4) Is a stale Vitest `testFilesList` or a remote-side cache the holder? Tag every finding as `docs/process.md` requires.

**Reproduction.** A failing Vitest test in this repository (draft it under `research/probes/issue-161-live/`, named so the fix worker can move it into `test/`), smallest seam that shows the add never listed. Say which conditions it needs (remote planning, dormant start, busy store, a run in flight).

**Done when.** The findings file names the cause with evidence, or the ranked hypotheses with what rules each in or out; the probe test fails on main for the stated reason; a proposed fix seam (file, first edit) and whether it changes any spec decision. `pnpm run check:private` passes on the diff (no home paths; write `~`). Bounded to about 90 minutes. Run tests with `--maxWorkers=2` and a `timeout 600`.

**Owns.** `docs/specifications/011-core/research/issue-161-live.md`, `docs/specifications/011-core/research/probes/issue-161-live/`. Leave the board, specs and `src/` alone.
