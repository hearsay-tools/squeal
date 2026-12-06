# Wave 41 notes: a runner host here that only ran closes when idle (row 026-109)

Worker for coordinator `d725e02b`, 2026-12-06. Brief: `wave-41.md`. Base commit `c1e6bb76f2`.

## Reproduction on the base

The new tests were written first and run against the base code (only the test files added):

- `test/runner-host/remote/lane-idle-here.test.ts`: 3 failed, 1 passed.
  - "closes at the idle limit while an edit comes every minute": `f.closed` was `[]` after 20 minutes of one edit a minute (expected `[1]` at minute 8).
  - "starts no host at an edit after the close; ...": the edit with `unit.config.ts` after the close reopened the host and reported `["unit"]` at once (expected nothing until a run here starts a host).
  - "is quiet again once planning reached the remote after a fallback here": `f.closed` was `[]`.
  - "reopens a closed host at an edit under whenLost local and reports drift in that batch" passed: it pins today's D20.3 behaviour, which must stay.
- `test/daemon/runner-quiet-invalidate.test.ts`: 11 failed, `adapter.invalidateIfLive is not a function`.

After the fix: all 15 pass on Node 26.13.0 and 22.19.0.

## The fix

- `RunnerAdapter.invalidateIfLive?(paths)` (`src/core/types/runner.ts`): an invalidation that neither holds the adapter up nor starts one. Absent, `invalidate` stands in (a runner with no idle close).
- `createRecoveringRunner` implements it (`src/core/daemon/runner.ts`), as the brief designed:
  - live adapter: hears the paths under `clock.begin(false)`, so it holds the adapter while it runs and never restarts the idle time (a time that ran out meanwhile closes after it ends, the `IdleClock` `due` path a recheck already uses);
  - closed when idle (`parked`): starts nothing; the paths are kept (`MissedPaths` in `runner-idle.ts`, one entry per path, its last change) and go, before the batch's own paths, to the first `reopened` report after a call started the next adapter, by `invalidate` or `invalidateIfLive`. They survive a second idle close with no batch between, as `parked.environment` does;
  - a creation in flight (a run's): awaited, and that adapter hears the paths, so a run and an invalidation meanwhile make one adapter;
  - failed creation or gone adapter with none live: nothing retried, nothing kept (the adapter that follows reports every project recreated anyway); a gone adapter replaced by a run's call is reported as `invalidate` does, every project.
  - `invalidate`'s reopen and replace branches now share `reopen` and `renew` with it, in the same order as before (state cleared before a creation that may fail); their behaviour is unchanged (`runner-idle.test.ts`, `host-idle.test.ts`, `idle-host.test.ts` unchanged and passing).
- `lane.ts`: `ours` in `invalidateThere` sends an opened runner here `invalidate` only while `plannedHere` and the remote is not `ready`; otherwise `invalidateIfLive` (or `invalidate` when the runner has none). `plannedHere` is set by the planning context's `opened()` (a planning call fell back here) and cleared when a planning call gets a remote host (`host` callback). Non-remote lanes and `planning: "local"` never reach `invalidateThere`: unchanged.
- `pool-router.ts`: the new member is async, so the compile-time list `ASYNC_MEMBERS` must name it (it failed `typecheck` without); an unbound router answers it nothing recreated, as `invalidate`. `pool-router-async-members.test.ts` lists twelve members now. Outside the brief's file list; forced by the type.

## Decisions the brief did not settle

1. **When planning "falls back here".** The brief says invalidations count "while planning falls back here". Chosen: the last planning call fell back here (`opened()`), and the remote is not `ready` now. A remote that came back, or a planning call that reached it, ends it. Rejected: sticky after the first fallback, which counts edits while the remote is asleep and would start a host here at an edit overnight (the "is quiet again" test puts the remote to sleep to pin this; it fails with the clearing disabled).
2. **The lane spreads `...here`**, so a lane object exposes the runner here's `invalidateIfLive`. Nothing above a lane calls it; the lane's own `invalidate` decides. Left as is: that spread is outside the lines this row owns.
3. **Wrappers.** The fast Vitest instance, slow and group lane instances, the beside instance and each node:test or pytest project's runner are `createRecoveringRunner` objects handed to the lane directly (`vitestOver`, `process-runners.ts`), so no wrapper sat between a runner and its lane. The pool router sits above lanes; it forwards the member by name.
4. **No `answered` environment under remote planning.** The scheduler keys from the remote's environment there, so a host here that only ran has no environment to compare at reopen: only the kept paths (a config file) report a recreate. Drift by environment is reported when planning here asked it (the fallback test and the runner unit test).

## Seams for whoever continues

- The idle clock, parked state and the missed paths all live in the closure of `createRecoveringRunner`; `runner-idle.ts` holds the pure parts (`IdleClock`, `reopened`, `driftedProjects`, `MissedPaths`). `runner.ts` is 418 lines; a split along that line would move `invalidate`/`invalidateIfLive`/`recheck` into one batch module.
- `test/daemon/quiet-invalidate-fixture.ts` gives recovering runners over fake adapters with a hold on `create`, usable for lane-level idle tests through `lane-fixture.ts`'s `here` option.

## Coordinator fix at collection (d725e02b, 2026-12-06)

`invalidateIfLive` on a runner whose creation failed returned nothing and left `retry` unset, so the next run here threw the old creation error until `run --all`, where each `invalidate` batch used to try again. It now sets `retry` (still starting nothing itself), and the next call tries the creation again. Test: `runner-quiet-invalidate.test.ts` "lets the next call retry a failed creation", which fails without the line.
