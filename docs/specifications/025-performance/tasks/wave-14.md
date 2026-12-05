# Wave 14: a pending named wait stops rebuilding the status header (rows 025-47, 025-48)

One worker, two rows in order, one commit (or more) per row. Findings: `research/status-wait-cpu.md` (read all of it first; it names the hot path, the prototypes in `research/probes/status-wait-cpu/` and the tests). Read `docs/vision.md`, `docs/styleguide.md` and spec 025 `spec.md` for context. No user-visible change is allowed: same printed output, verdicts, wake time.

## 025-47 (shape: slice): options A and B

Outcome: a named wait's read builds no full status header for a named test-file path.

- **B, the single owner.** In `src/core/state/header.ts`, extract the five listing facts `unkeyedPath` uses (`revision`, `refinedRevision`, `runnerPartPending`, `testFilesListed`, `remoteState` via `dormantField`) into one exported read, and have `headerWith` take its values from it, so header and listing can never disagree (`testFilesListed` is `keys.length > 0 || (!awaiting && last !== null)`, `header-part.ts:91`). `unkeyedPath` (`src/cli/retry-unlisted.ts:116`) calls it in place of `readHeader`. Leave `remote-outage-text.ts:194` unless the same read fits without widening.
- **A.** `src/cli/named-selection.ts:177`: ask `notRun(rel)` only when `own.length === 0` (`kindOf` ignores it for a listed file).
- Read order: `test/presence/reads.test.ts` and `test/verdict/read-moments.test.ts` pin the header's and the named wait's store reads. Keep the header's order; the named wait's per-read calls shrink on purpose: update those pins and say so in the commit.
- Done when: a new case in `test/verdict/read-moments.test.ts` (or beside it) writes the named test files to disk (the existing fixture never does, so it never reached the header) and pins that no read of a pending named wait calls `knownStates.list` for the whole worktree, with listed, new-unlisted and dormant-remote paths; the unlisted/not-run tests the findings list stay green.

## 025-48 (shape: slice, after 025-47): option C

Outcome: a pending named wait whose path selects many test files does not re-read their states and keys every second.

- Keep `readSelected`'s result and the selected files' keys across reads while the worktree's states marker stands, the pattern `src/cli/wait/every-state.ts` uses (`statesMark`). With no trusted marker it reads every time, as now. The header and the reading are still made every read.
- Done when: a test shows a second read under an unchanged marker reads no states, and a state write (marker move) between two reads is seen by the next read (a verdict test, not only a call count). Name "a write lands between the marker read and the states read" as a case (memory of review rounds: concurrent cases fail first).
- Stop and report instead of building if the marker cannot prove every write that changes a selected file's state.

## For both

- Owns: `src/core/state/header.ts`, `src/cli/retry-unlisted.ts`, `src/cli/named-selection.ts`, `src/cli/wait/named.ts`, a new helper beside them if needed, and their tests. Leave `src/core/scheduler/**`, `src/core/daemon/**` and the hooks alone (sibling rows 011-491/492, 026-107/108).
- Measure each row's CPU as the findings did (`probes/status-wait-cpu/README.md`; a scratch store copy, one waiting CLI at a time, a patched copy of the committed bundle or a bundle built outside your worktree). Never `pnpm run build` in this worktree; the coordinator builds at integration. Put the before/after table in `docs/specifications/025-performance/tasks/025-47-notes.md`.
- Verify: `pnpm run lint`, `pnpm run typecheck`, `squeal status --wait 60000 <changed paths>`, and `pnpm exec vitest run test/keys/key-format.test.ts test/version-sensitive.test.ts`. No full suite. Kill any vitest you started before finishing.
- Final message: commits, tests, the CPU table, decisions the findings did not settle.

Use /worker.
