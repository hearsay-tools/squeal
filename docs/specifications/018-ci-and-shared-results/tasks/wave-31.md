# Wave 31: batch async closure notifications and coalesce `RekeyHere.relisted()` bursts

Use `/worker`. Shape: **slice**.

## Row `018-86`

**Outcome:** Eliminate the 200+× full kept-export decode storm during async closure walks (`resolveClosures()`) and streaming list-change bursts (`SharedReader.listsChanged()`), reducing multi-hundred-file walk re-keying from hundreds of full `decodeBundle()` calls (~5 min, 100%+ CPU, 1.4 GiB RAM) to one coalesced decode.

**Spec sections to read:**
- `docs/specifications/018-ci-and-shared-results/spec.md` (D11, D14 as amended 2026-12-07)
- `docs/specifications/018-ci-and-shared-results/status.md` (2026-12-07 `018-86` entry)

**Starting seams and contract:**
1. **`src/core/scheduler/context.ts`, `src/core/scheduler/scheduler.ts`, `src/core/scheduler/revision.ts`:**
   - Do **not** edit `src/core/scheduler/keying.ts` (`keying.ts` is covered by `test/keys/validity/`).
   - Add an optional `readonly batchListChanges?: <T>(work: () => Promise<T>) => Promise<T>` to `SchedulerContext`.
   - In `Scheduler` (`src/core/scheduler/scheduler.ts` around line 500), back `onListChanged` passed to `WorktreeKeys` and `batchListChanges` on `SchedulerContext` with a small nested-safe buffer (`depth` counter + `Map<string, TestFileRef>` keyed by `testFileId`): when `depth > 0`, buffer changed refs; when `depth` returns to `0` (in `finally`), flush deduplicated refs once via `options.onListsChanged?.(flushed)`. When `depth === 0`, forward `[testFile]` directly as before.
   - In `resolveClosures()` (`src/core/scheduler/revision.ts:376-397`), wrap the async walk, `trackUntracked()`, and `storeClosures()` in `(context.batchListChanges ?? ((work) => work()))(async () => { ... })`. Any closures already installed before a throw/abort still flush once in `finally`.
2. **`src/core/shared/rekey-here.ts`, `src/core/shared/reader.ts`:**
   - Add `pending(): boolean { return this.#current !== null && this.#changed.size > 0; }` on `RekeyHere` as the single source of truth for queued re-key work.
   - Export `REKEY_COALESCE_MS = 500` and `REKEY_MAX_WAIT_MS = 2_000` from `src/core/shared/reader.ts`, and add optional `rekeyCoalesceMs?: number` and `rekeyMaxWaitMs?: number` on `SharedReaderOptions`.
   - Replace `queueMicrotask(() => this.#kick())` in `Reader.listsChanged()` with trailing coalescing using `this.o.timer ?? unrefTimer` and `this.o.now`:
     - If `this.#stop.signal.aborted || this.o.policy().shared.ref === null`, return.
     - If `this.#running !== null`, do **not** set `#again = true` for pure list changes (a `#pass()` in flight already runs `relisted()` right after; if `listsChanged()` arrives after `relisted()` drained `#changed`, `#loop()`'s `.finally()` sees `this.#rekey.pending()` and schedules `#scheduleRekey()` instead of tight-looping back-to-back!).
     - `#scheduleRekey()` records `#rekeyFirstAt ??= now`, clamps `elapsed = Math.max(0, now - firstAt)`, computes `delay = Math.min(coalesceMs, Math.max(0, maxWaitMs - elapsed))`, cancels any prior timer, and arms a timer (guarding synchronous test-timer callbacks with a `fired` flag) that clears `#rekeyTimer`/`#rekeyFirstAt` and calls `#kick()`.
     - `nudge()` clears `#rekeyTimer`/`#rekeyFirstAt` before `#kick()`.
     - `close()` clears `#rekeyTimer`/`#rekeyFirstAt` alongside `#stop.abort()` and `#looks.stop()`.
     - `idle()` loops `while (true)`: if `#rekeyTimer !== null`, cancels it and calls `#kick()` immediately; if `#running === null`, returns; otherwise `await this.#running`. This preserves immediate deterministic settlement for `await reader.idle()` in existing tests while coalescing bursts in live daemons.

**Owned files:**
- `src/core/scheduler/context.ts`
- `src/core/scheduler/scheduler.ts`
- `src/core/scheduler/revision.ts`
- `src/core/shared/rekey-here.ts`
- `src/core/shared/reader.ts`
- New/updated tests under `test/shared/` and `test/scheduler/`

**Do not touch:** `docs/board/*`, `package.json`, `plugins/*`, `src/core/scheduler/keying.ts`, or run `pnpm run build` (coordinator handles version bump & build).

**Done when:**
- Tests prove:
  1. Async multi-file `resolveClosures()` emits one deduplicated `onListsChanged` batch after the walk completes (not per-file mid-walk), and flushes partial progress if an error/abort interrupts the walk.
  2. `SharedReader.listsChanged()` bursts coalesce under `rekeyCoalesceMs` and cap at `rekeyMaxWaitMs` (virtual timer), decoding the kept export once instead of per call.
  3. List changes arriving mid-`relisted()` do not tight-loop back-to-back without coalescing, and settle cleanly on the next coalesced pass or on `idle()`.
  4. `nudge()`, `close()`, and `idle()` clear/flush the coalesce timer cleanly with no leaked timer or post-close re-key.
  5. End-to-end daemon/reader test: walking N closures with a kept export decodes/logs `re-keyed ... whose list changed here` once instead of N times.
- Targeted Vitest runs pass on Node 26 and Node 22.19: `test/shared/*.test.ts`, new/touched `test/scheduler/` test, and `test/keys/key-format.test.ts` (12/12, no key-format change).
- `pnpm run lint` and `pnpm run typecheck` pass cleanly.
