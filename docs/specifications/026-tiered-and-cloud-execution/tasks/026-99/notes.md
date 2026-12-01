# Row 026-99 notes: failed-start remote release

Spec 026 Wave 35 (`docs/specifications/026-tiered-and-cloud-execution/tasks/wave-35.md`).

## Change

`src/core/daemon/runner-assembly/assemble.ts`:

- Added a local `remoteRelease: Promise<void> | undefined` slot in `assembleRunners`.
- Updated `closeRunner`: when `runnerSlot !== null`, it returns `runnerSlot.close()` as before (whose `withRemoteRelease` wrapper releases the remote once). When `runnerSlot === null` and `remoteSlot !== null` (build threw after the remote existed), it returns `remoteRelease ??= remoteSlot.release()`. When both are `null`, it returns `undefined` as before.
- No log line, note, wait, or microtask yield added; `src/core/daemon/daemon.ts` and `src/core/runner-host/` untouched.
- No public or internal type changes.
- `test/daemon/runner-assembly/host.ts`: added optional `onRelease?: () => Promise<void>` to `FakeRemoteOptions` and returned its promise directly from `remote.release()` so tests can assert exact promise identity and rejection/pending behavior.

## Moments (state reads and yields)

- No store, lease record, clock, or injected option read was added or moved.
- `closeRunner` reads `runnerSlot` (existing), `remoteSlot` (existing, populated synchronously in `createAndAdoptRemote` before `host.exiting()`), and `remoteRelease` (new local memoization slot so repeat `closeRunner` calls on a failed build invoke `remoteSlot.release()` once and return the same promise).
  - Pinned by:
    - `test/daemon/runner-assembly/order.test.ts`: pre-remote `closeRunner()` returns `undefined`; failed-build post-remote `closeRunner()` calls `release` once; normal `rule 3` releases once via composite close.
    - `test/daemon/runner-assembly/failed-start-release.test.ts`: all 5 tests covering in-flight acquire, acquired machine, rejecting/never-settling release, repeated `closeRunner()` calls, and open rejection with composite held.
- `test/daemon/runner-assembly/yields.test.ts` stays green unchanged (2/2 tests passed on Node 26 and Node 22.19; no yield added).

## Red proofs (with release removed)

### Tests 1-5: fallback release removed (`closeRunner: () => runnerSlot?.close()`)

Command:

```sh
timeout 300 pnpm exec vitest run test/daemon/runner-assembly/order.test.ts test/daemon/runner-assembly/failed-start-release.test.ts --maxWorkers=2
```

Result: 5 failed (tests 1-5), 9 passed (the other 8 tests in `order.test.ts` plus test 6, whose composite is held). Also produced 2 unhandled `Error: database is not open` rejections after the two Agent37 tests tore down because the unreleased remote lane stayed live after store close.

1. Done-when 1 (`test/daemon/runner-assembly/order.test.ts` — CORNER test):

```text
FAIL  |isolated| test/daemon/runner-assembly/order.test.ts > runner assembly order rules (row 011-482) > rejects opened when the build throws after remote creation, keeps beginExit live, and releases the remote once on closeRunner
AssertionError: expected undefined to be defined
 ❯ test/daemon/runner-assembly/order.test.ts:297:21
```

2. Done-when 2 (`test/daemon/runner-assembly/failed-start-release.test.ts` — acquire in flight):

```text
FAIL  |isolated| test/daemon/runner-assembly/failed-start-release.test.ts > failed-start remote release (row 026-99) > aborts an in-flight acquire and deletes the instance it delivers when a later wrap throws
AssertionError: expected [ 'POST /v1/instances' ] to have a length of 2 but got 1
- Expected: 2
+ Received: 1
 ❯ test/daemon/runner-assembly/failed-start-release.test.ts:158:26
```

3. Done-when 3 (`test/daemon/runner-assembly/failed-start-release.test.ts` — machine already acquired):

```text
FAIL  |isolated| test/daemon/runner-assembly/failed-start-release.test.ts > failed-start remote release (row 026-99) > puts an already-acquired machine to sleep and detaches it when a later wrap throws
AssertionError: expected 'running' to be 'sleeping' // Object.is equality
Expected: "sleeping"
Received: "running"
 ❯ test/daemon/runner-assembly/failed-start-release.test.ts:183:43
```

4. Done-when 4 (`test/daemon/runner-assembly/failed-start-release.test.ts` — release rejects / never settles):

```text
FAIL  |isolated| test/daemon/runner-assembly/failed-start-release.test.ts > failed-start remote release (row 026-99) > keeps opened rejecting with the build error and returns the release promise unchanged when release rejects or never settles
AssertionError: expected undefined to be null // Object.is equality
- Expected: null
+ Received: undefined
 ❯ test/daemon/runner-assembly/failed-start-release.test.ts:213:29
```

5. Done-when 5 (`test/daemon/runner-assembly/failed-start-release.test.ts` — `beginExit` then `closeRunner` twice):

```text
FAIL  |isolated| test/daemon/runner-assembly/failed-start-release.test.ts > failed-start remote release (row 026-99) > releases the remote once when beginExit is followed by two closeRunner calls on a failed build
AssertionError: expected undefined to be Promise{…} // Object.is equality
- Expected: Promise {}
+ Received: undefined
 ❯ test/daemon/runner-assembly/failed-start-release.test.ts:267:19
```

### Test 6: composite release removed (`withRemoteRelease(..., null)` in `assemble.ts`)

Command:

```sh
timeout 300 pnpm exec vitest run test/daemon/runner-assembly/failed-start-release.test.ts -t "composite close" --maxWorkers=2
```

6. Done-when 6 (`test/daemon/runner-assembly/failed-start-release.test.ts` — open rejects with composite held):

```text
FAIL  |isolated| test/daemon/runner-assembly/failed-start-release.test.ts > failed-start remote release (row 026-99) > releases the remote once through the composite close when an open rejects with the composite held
AssertionError: expected +0 to be 1 // Object.is equality
- Expected: 1
+ Received: 0
 ❯ test/daemon/runner-assembly/failed-start-release.test.ts:312:46
```

## Verification run

- Node 26 (`v26.13.0`): `timeout 300 pnpm exec vitest run test/daemon/runner-assembly test/runner-host/remote/daemon-lane-exit.test.ts test/daemon/assembly-exit-remote.test.ts --maxWorkers=2` -> 7 test files passed, 28 tests passed (5.64s).
- Node 22.19 (`v22.19.0`): `PATH=$HOME/.nvm/versions/node/v22.19.0/bin:$PATH timeout 300 pnpm exec vitest run test/daemon/runner-assembly test/runner-host/remote/daemon-lane-exit.test.ts test/daemon/assembly-exit-remote.test.ts --maxWorkers=2` -> 7 test files passed, 28 tests passed (4.88s).
- `pnpm run lint`: clean (exit 0; 0 warnings/errors in touched files).
- `pnpm run typecheck`: clean (`tsrs --fast --noEmit`, exit 0).
- `squeal status --wait 60000 src/core/daemon/runner-assembly/assemble.ts test/daemon/runner-assembly/order.test.ts test/daemon/runner-assembly/host.ts test/daemon/runner-assembly/failed-start-release.test.ts`: exited 3 (60.2 s deadline passed) at revision 6; 13 current passing (including all 5 `test/daemon/runner-assembly/*.test.ts` files), 0 known failures, 415 of 428 selected test files still pending (200 running in a vitest tier, 215 queued; worktree: 0 known failures, 1580 of 2586 not current).
- Subsequent Squeal background notification at revision 7 (after the 200-file vitest tier finished; 215 of 428 still pending): 2 expected bundle-drift failures (`test/harness/opencode/package.test.ts` and `test/harness/pi/package.test.ts`: `cli/squeal.mjs differs from the build`) because this row does not own `plugins/claude-code/dist` and did not run `pnpm run build` per brief.

## Not verified

- Full test suite and the 415 pending Squeal-selected test files beyond the targeted suite above (not waited/run per brief and repo policy; CI runs full-suite coverage on candidate and main pushes).
- Real remote provider / live Agent37 API / real SSH host (mock Agent37 API and fake `ssh` used, per brief).
- `pnpm run build` / plugin bundle drift (not run per brief; row does not own `plugins/claude-code/dist`).
- Performance benchmark (`bench/boat-run.sh`; change only executes on the failed-start `closeRunner` path when no composite is held, leaving successful starts and clean stops untouched).
- Full `startDaemon` process crash-during-assembly path (verified directly at `assembleRunners` over real `createDaemonRemote` + Agent37 mock + fake `ssh`, alongside existing `test/daemon/assembly-exit-remote.test.ts` and `test/runner-host/remote/daemon-lane-exit.test.ts`).

---

# Repair round 1 (Wave 35.5, review `reviews/0.1.734.md`)

Human decision (2026-12-01, task `8e9f68fe`): "Q31 Release: B: give up after 30 seconds".
- B1 accepted: failed start runs the same release a clean stop runs; daemon log and stored summary may carry its lines, and `shutdown: runner.close failed: <error>` is the accepted diagnostic on release rejection.
- B2 fixed: failed-start release fallback is capped at 30 s (`FAILED_START_RELEASE_CAP_MS = 30_000`); clean stops (`runnerSlot !== null`) remain uncapped.

## Repair changes

- `src/core/daemon/runner-assembly/assemble.ts`:
  - Exported `FAILED_START_RELEASE_CAP_MS = 30_000` and added test-only optional `AssemblyParts.failedStartReleaseCapMs?: number` (not passed by `daemon.ts`).
  - Added `remoteSilenced` boolean flag and `capFailedStartRelease(release)` on the `closeRunner` fallback path (`runnerSlot === null && remoteSlot !== null`).
  - On cap expiry: sets `remoteSilenced = true`, logs `remote release did not finish in 30 s; left to the unused-machine prune` through `host.log`, and resolves `closeRunner`'s memoized promise so `daemon.exited` settles with the original start error (`daemon exited: could not start: <build error>`). Late settlements or rejections of the underlying release are absorbed silently without unhandled rejections.
  - When `release` settles (resolves or rejects) within the cap: clears the timer immediately (`clearTimeout`) and settles `closeRunner`'s promise with the release's own outcome.
  - Clean stop (`runnerSlot !== null`) returns `runnerSlot.close()` directly with no cap.
- `src/core/daemon/runner-assembly/remote.ts`:
  - Added `silenced: () => boolean = () => false` parameter to `createAndAdoptRemote`, wired to `() => remoteSilenced` from `assemble.ts`.
  - Gated all remote callbacks (`note` including `REMOTE_SUMMARY_TOPIC` and `REMOTE_POOL_TOPIC`, `lastNote`, `log`, `remoteCoverage`, `onRecovered`, `onVerifiedMachine`, `onBound`) so nothing is written (or read from a potentially closed store) for the remote after the cap fires.
- Tests:
  - `test/daemon/failed-start-release-daemon.test.ts` (new): daemon-level tests via real `startDaemon` and `vi.mock` forwarding `AssemblyParts` to real `assembleRunners` (wave 35.5 done-when 1, 2, 4, 6).
  - `test/daemon/runner-assembly/failed-start-release-cap.test.ts` (new): assembly-level tests for the after-cap write gate over a live store and cap timer cleanup with fake timers (wave 35.5 done-when 3, 5).
  - `test/daemon/runner-assembly/failed-start-release.test.ts`: updated wave 35 done-when 4 and 5 assertions from raw promise reference identity to `toBeInstanceOf(Promise)` (still checking exact rejection error, pending-before-cap behavior, memoized repeat `closeRunner` identity, and `release` count 1).

## Repair moments (timer and write gate)

- **Cap timer (`setTimeout` / `clearTimeout`) in `assemble.ts`**:
  - Armed once inside `capFailedStartRelease` when `closeRunner()` runs on the failed-build fallback (`runnerSlot === null && remoteSlot !== null`). Never armed during build, never armed on a clean stop (`runnerSlot !== null`), never armed on pre-remote failure (`remoteSlot === null`).
  - Cleared synchronously in `release.then` on both fulfillment and rejection.
  - Pinned by:
    - `test/daemon/failed-start-release-daemon.test.ts`: cases 1 (never settles -> settles at cap with exact cap log line once), 4 (stop during capped wait -> one release, one exit at cap), 6 (clean stop slow release -> uncapped, waits for release, no cap line).
    - `test/daemon/runner-assembly/failed-start-release-cap.test.ts`: case 5 (`vi.getTimerCount()` is `1` while waiting and `0` after release settles within the cap; advancing past `FAILED_START_RELEASE_CAP_MS` logs no cap line).
- **After-cap write gate (`silenced()` in `remote.ts`)**:
  - Read at each remote callback (`note`, `lastNote`, `log`, `remoteCoverage`, `onRecovered`, `onVerifiedMachine`, `onBound`). Always `false` until the failed-start cap timer fires; flipped to `true` before logging the cap line and resolving `closeRunner`.
  - Pinned by: `test/daemon/runner-assembly/failed-start-release-cap.test.ts`, case 3 (after cap fires, remote `log`, `note`, `REMOTE_SUMMARY_TOPIC`, `REMOTE_POOL_TOPIC`, and `lastNote` write/read nothing on the still-open store, and a subsequent `closeRunner` leaves `release` count at 1).
- `test/daemon/runner-assembly/yields.test.ts`: unchanged and green (2/2 on Node 26 and Node 22.19; no yield added).

## Repair red proofs

1. **Done-when 1 & 4** (mutation: remove cap, `remoteRelease ??= remoteSlot.release()`):
   - Command: `timeout 300 pnpm exec vitest run test/daemon/failed-start-release-daemon.test.ts -t "never settles|stop requested" --maxWorkers=2`
   - Result: 2 failed:
     - Case 1 (`settles daemon.exited at the cap when a failed start's release never settles`): `AssertionError: expected 'still-waiting' not to be 'still-waiting'` at `test/daemon/failed-start-release-daemon.test.ts:92:25`.
     - Case 4 (`handles a stop requested during the capped wait with one release and one exit at the cap at the latest`): `AssertionError: expected 'still-waiting' not to be 'still-waiting'` at `test/daemon/failed-start-release-daemon.test.ts:183:25`.
2. **Done-when 2 & updated wave 35 cases 4-5** (mutation: remove fallback release, `closeRunner: () => runnerSlot?.close()`):
   - Command: `timeout 300 pnpm exec vitest run test/daemon/failed-start-release-daemon.test.ts test/daemon/runner-assembly/failed-start-release.test.ts -t "rejects" --maxWorkers=2`
   - Result: 2 failed:
     - Case 2 (`keeps the build exit text and logs the accepted shutdown diagnostic when a failed start's release rejects`): `AssertionError: expected [ Array(1) ] to include 'shutdown: runner.close failed: release boom'` at `test/daemon/failed-start-release-daemon.test.ts:131:18`.
     - Wave 35 case 4 (`keeps opened rejecting with the build error when release rejects or never settles`): `AssertionError: expected undefined to be an instance of Promise` at `test/daemon/runner-assembly/failed-start-release.test.ts:209:29`.
   - Squeal revision 13 also confirmed wave 35 cases 1, 2, 3, and 5 fail under the same mutation (`order.test.ts:297`, `failed-start-release.test.ts:158, 183, 265`).
3. **Done-when 3** (mutation: disable write gate, pass `() => false` to `createAndAdoptRemote`):
   - Command: `timeout 300 pnpm exec vitest run test/daemon/runner-assembly/failed-start-release-cap.test.ts --maxWorkers=2`
   - Result: Case 3 failed with `AssertionError: expected 'late remote summary' to be undefined` at `test/daemon/runner-assembly/failed-start-release-cap.test.ts:58:59`.
4. **Done-when 5** (mutation: remove `clearTimeout(timer)` in `capFailedStartRelease`):
   - Command: `timeout 300 pnpm exec vitest run test/daemon/runner-assembly/failed-start-release-cap.test.ts -t "clears the cap timer" --maxWorkers=2`
   - Result: Case 5 failed with `AssertionError: expected 1 to be +0` (`vi.getTimerCount()`) at `test/daemon/runner-assembly/failed-start-release-cap.test.ts:102:32`. (With cap removed entirely, Squeal revision 12 also failed case 5 at line 97: `expected +0 to be 1`.)
5. **Done-when 6** (mutation: apply `capFailedStartRelease` to `runnerSlot.close()` as well):
   - Command: `timeout 300 pnpm exec vitest run test/daemon/failed-start-release-daemon.test.ts -t "clean stop" --maxWorkers=2`
   - Result: Case 6 failed with `AssertionError: expected false to be true` (`releaseFinished`) at `test/daemon/failed-start-release-daemon.test.ts:226:29`.

## Repair verification

- Node 26 (`v26.13.0`): `timeout 300 pnpm exec vitest run test/version-sensitive.test.ts test/daemon/runner-assembly test/daemon/failed-start-release-daemon.test.ts test/runner-host/remote/daemon-lane-exit.test.ts test/daemon/assembly-exit-remote.test.ts --maxWorkers=2` -> 10 test files passed, 41 tests passed (6.42s), including unchanged `yields.test.ts` (2/2) and `test/version-sensitive.test.ts` (7/7).
- Node 22.19 (`v22.19.0`): `PATH=$HOME/.nvm/versions/node/v22.19.0/bin:$PATH timeout 300 pnpm exec vitest run test/version-sensitive.test.ts test/daemon/runner-assembly test/daemon/failed-start-release-daemon.test.ts test/runner-host/remote/daemon-lane-exit.test.ts test/daemon/assembly-exit-remote.test.ts --maxWorkers=2` -> 10 test files passed, 41 tests passed (6.29s).
- `pnpm run lint`: clean (exit 0; 0 warnings/errors in touched files).
- `pnpm run typecheck`: clean (`tsrs --fast --noEmit`, exit 0).
- `squeal status --wait 60000 src/core/daemon/runner-assembly/assemble.ts src/core/daemon/runner-assembly/remote.ts test/daemon/runner-assembly/failed-start-release.test.ts test/daemon/runner-assembly/failed-start-release-cap.test.ts test/daemon/failed-start-release-daemon.test.ts` (rev 23): exit 3 (60.7 s deadline), 74 current pass, 2 expected bundle-drift fails (`test/harness/opencode/package.test.ts`, `test/harness/pi/package.test.ts`), 354 pending.
- `squeal status --wait 60000 test/daemon/failed-start-release-daemon.test.ts test/daemon/runner-assembly/failed-start-release.test.ts test/daemon/runner-assembly/failed-start-release-cap.test.ts test/daemon/runner-assembly/order.test.ts test/daemon/runner-assembly/yields.test.ts test/version-sensitive.test.ts` (rev 27): exit 0 after 2.4 s; 6 test files current passing, 0 known failures among them (worktree: 2 known bundle-drift failures, 211 remaining pending/queued).

## Repair not verified

- Full test suite and the 211 remaining queued Squeal-selected test files beyond the targeted suite above (not run per brief and repo policy; CI runs full-suite coverage on candidate and main pushes).
- `pnpm run build` / plugin bundles (coordinator owns the bundle rebuild; causes the 2 expected `cli/squeal.mjs differs from the build` failures above).
- Real 30 s wall-clock wait in a test (tested via `AssemblyParts.failedStartReleaseCapMs` seam for fast daemon tests, fake timers over `FAILED_START_RELEASE_CAP_MS = 30_000` for timer cleanup, and an explicit assertion `FAILED_START_RELEASE_CAP_MS === 30_000`).
- Performance benchmark (`bench/boat-run.sh`).
