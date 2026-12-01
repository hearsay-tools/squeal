# Row 026-98 Notes

## Scope

- `src/core/runner-host/remote/machine-share.ts`: remember an unclosed lease loss (`{ machine, incarnation }`) when `leaseLost`'s `sleepAll` answers `{ busy }` or rejects, and retry closing the lanes' channels and SSH master from `activity()` (one retry in flight at a time) until it answers `"slept"` or `machine`, `incarnation`, `awake`, or `exited()` no longer matches.
- `test/runner-host/remote/machine-share-lease-lost.test.ts`: five tests covering probe E2, state-read pins 1 and 2, immediate close when no lane is busy, single-flight retry, and retry after rejection.

## Decisions the design did not settle

1. **Guarding the initial write in `leaseLost`.** When `leaseLost`'s `sleepAll` resolves `{ busy }` or rejects, we check `machine === m && incarnation === at && !awake && !exited()` before recording `unclosedLoss`, in addition to dropping stale memory in `activity()`. This avoids storing an already-stale loss if a `reach()` or `beginExit()` ran while `sleepAll` was settling.
2. **Identity check when clearing on `"slept"`.** `retryLeaseLoss` clears `unclosedLoss` only when `slept === "slept" && unclosedLoss === loss`, so a late-settling retry cannot clear a newer loss recorded on a later incarnation.
3. **Rejection inside a retry.** If `closeChannels` rejects during `retryLeaseLoss`, the rejection is swallowed (matching `leaseLost`), `unclosedLoss` stays remembered, and `retryingLoss` resets in `.finally()` so the next `activity()` can retry again.
4. **Shared helper `closeChannels`.** Both `leaseLost` and `retryLeaseLoss` call `closeChannels(m)` (`sleepAll` closing the SSH master without sleeping the machine), so `releaseOnce()` still awaits an in-flight retry through `sleeping`.

## New test red output before the fix

Command: `timeout 600 pnpm exec vitest run test/runner-host/remote/machine-share-lease-lost.test.ts --maxWorkers=2`

```text
 ❯ |isolated| test/runner-host/remote/machine-share-lease-lost.test.ts (5 tests | 3 failed) 6560ms
   ❯ a daemon that lost its lease while busy lets go when the run ends (row 026-98) (5)
     × closes the lane's channel on the first free activity() and claims another machine on the next reach() 1168ms
     × pin 1: activity() reads every lane's busy() only while a loss is remembered, and no extra clock calls 147ms
     ✓ pin 2: a reach that makes the share awake on the same machine again drops the memory 146ms
     ✓ closes at once when no lane is busy at the lease loss 94ms
     × runs only one retry in flight at a time and retries after a rejection 5003ms

 FAIL  |isolated| test/runner-host/remote/machine-share-lease-lost.test.ts > a daemon that lost its lease while busy lets go when the run ends (row 026-98) > closes the lane's channel on the first free activity() and claims another machine on the next reach()
Error: until: not met
 ❯ Module.until test/runner-host/remote/lane-fixture.ts:373:33
 ❯ test/runner-host/remote/machine-share-lease-lost.test.ts:138:5

 FAIL  |isolated| test/runner-host/remote/machine-share-lease-lost.test.ts > a daemon that lost its lease while busy lets go when the run ends (row 026-98) > pin 1: activity() reads every lane's busy() only while a loss is remembered, and no extra clock calls
AssertionError: expected +0 to be 1 // Object.is equality
- Expected: 1
+ Received: 0
 ❯ test/runner-host/remote/machine-share-lease-lost.test.ts:212:24

 FAIL  |isolated| test/runner-host/remote/machine-share-lease-lost.test.ts > a daemon that lost its lease while busy lets go when the run ends (row 026-98) > runs only one retry in flight at a time and retries after a rejection
Error: Test timed out in 5000ms.
 ❯ test/runner-host/remote/machine-share-lease-lost.test.ts:309:3

 Test Files  1 failed (1)
      Tests  3 failed | 2 passed (5)
```

(Note: pin 2 and the non-busy case assert behaviour that already held before the fix: closing nothing after an intervening `reach()`, and closing immediately when idle. The three new-behaviour cases all failed red before the fix and passed green after.)

## What I did not verify

- Full test suite (skipped per worker rules; CI runs the full suite).
- Real remote machines or real SSH `ControlMaster` close (fake cloud fixture only, per brief).
- `pnpm run build` and `plugins/*/dist` (excluded by brief).
- Node 22.19 floor run (change is pure in-memory promise/state control flow with no Node runtime, process, or filesystem API changes).
- Performance benchmark (`bench/boat-run.sh`): design explicitly states no daemon loop code runs here, so no benchmark comparison is needed.
- Squeal background second opinion (`squeal status --wait 60000 src/core/runner-host/remote/machine-share.ts test/runner-host/remote/machine-share-lease-lost.test.ts`): exited 3 after 60.3 s at revision 5 with 70 current passing, 384 still pending (200 running, 184 queued), and 0 known failures.
