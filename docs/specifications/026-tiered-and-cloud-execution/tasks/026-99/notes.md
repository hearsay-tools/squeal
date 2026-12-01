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
