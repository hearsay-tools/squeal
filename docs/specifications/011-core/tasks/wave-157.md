# Wave 157: `squeal start` reads command holds before it writes (gh-371 slice 1)

Use `/worker`. Shape: slice.

## Row 011-497: start takes no store write lock when no command hold needs ending

**Outcome:** `squeal start` in a worktree whose command holds need no removal (none, or only live remote `exec` holds) takes no SQLite write lock, so a peer daemon holding the shared store's lock no longer makes it exit 1 after 10 s before any daemon starts.

**Read:** `docs/specifications/011-core/research/issue-371.md` (finding 1 and the 2026-12-11 addendum, finding 1); spec 011 C9 *Hold command*; spec 030 D7.3; spec 021 D1 and D15; row 021-39's pattern in `src/cli/stopped-mark.ts` (`clearStoppedMark`, `legacyStop`).

**Starting seam:** `endCommandHolds` in `src/cli/hold.ts:75`. Lead: split `readCommandHolds` (`src/core/scheduler/hold-rows.ts:91`) into a pure parser of the `meta` value plus the store read; in `endCommandHolds`, read the `command-hold:<worktree>` row first through `openReadOnly` (`src/core/store/open.ts:268`), like `legacyStop`. With a missing store: `[]`. With no entry that `clearLocalCommandHolds` would clear: return the kept-remote lines, no write. Otherwise (or when the read-only open fails) run today's `withStore(... clearLocalCommandHolds ...)` unchanged: it re-reads inside its transaction, so a hold added between the two reads is still decided there. Same output lines as today.

**Owns:** `src/cli/hold.ts`, `src/cli/start.ts`, `src/cli/hold-life.ts`, `src/core/scheduler/hold-rows.ts`, `src/core/scheduler/command-hold.ts`, their tests, and one new test file. Leave alone (slice 2, row 011-498): `src/core/scheduler/{bootstrap,omitted-test-files,refinement,dormant-listing,runner-wake-open}.ts`. No board, spec or status edits.

**Done when (test first):** in `test/cli/start-stop-busy.test.ts` or a new `test/cli/start-holds-busy.test.ts`, a second connection holds `BEGIN IMMEDIATE` across `squeal start` (small `busyBoundMs`, as the existing cases do):
1. no command hold: start passes `endStops` at once (well under the bound) with no write; fails before the change;
2. only a live remote `exec` hold: kept, its "Kept the hold" line printed, no write;
3. a local hold, lock freed within the bound: cleared;
4. a local hold, lock held past the bound: exit 1, names the holder, hold still there, nothing started.
Existing `test/cli/hold*.test.ts`, `test/cli/start-stop-busy.test.ts`, exec and daemon hold-pruning tests pass. Lint, typecheck, touched tests on Node 26 and on the 22.19 floor (`PATH=$HOME/.nvm/versions/node/v22.19.0/bin:$PATH pnpm exec vitest run <paths>`), `squeal status --wait 60000 <changed paths>`. Do not run `pnpm run build` or a full suite. Bench: CLI `start` is not a benchmark cell area; no bench run.
