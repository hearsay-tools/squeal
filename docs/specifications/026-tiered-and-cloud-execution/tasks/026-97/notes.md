# Row 026-97 notes: a late heartbeat alone frees no lease

Task `1fa076c5-42e5-49f7-bc09-e8c78ebcf065`, branch `cez/1fa076c5`, base `HEAD` before commit.

## Changes

- `src/core/daemon/ensure.ts`: updated `recordedDaemonLiveness` and its comment; added helper `daemonLockLiveness`. After closing the store connection, any non-`alive` store result (stale heartbeat, no daemon row, or missing store file) probes `lockFileFor(commonDir, worktreeId)` with `lstatSync` + `lockFree` (`src/core/presence/marks.ts`). Missing lock file returns `"absent"` without creating it; free lock is taken and released at once and returns `"absent"`; held lock, unreadable lock path, or thrown probe returns `"unknown"`. Fresh heartbeat returns `"alive"` without touching the lock file.
- `src/core/runner-host/remote/lease.ts`: updated the doc comment above `leaseExpired` only (no code change).
- `test/daemon/recorded-liveness.test.ts`: new unit tests covering the four required cases, the three state-read pins (fresh heartbeat never touches lock, missing lock file is not created, store closes before lock probe), missing daemon row with held/released lock, and thrown lock probe.
- `test/runner-host/remote/lease-late-heartbeat.test.ts`: new test based on probe E1 using real `recordedDaemonLiveness`, real store, and real `acquireDaemonLock`.

## Decisions the design did not settle

1. **Reusing `lockFree` from `src/core/presence/marks.ts`**: `src/core/presence/marks.ts` imports `../daemon/lock.js` and `../daemon/terminate.js`, neither of which imports `ensure.ts`, so importing `lockFree` creates no import cycle. Because `lockFree` returns `false` when the lock file is missing (`!existsSync`), `daemonLockLiveness` checks `lstatSync(lockPath)` first (matching the existing `lstatSync` check on the store database, so `EACCES` yields `"unknown"` rather than `"absent"` and `ENOENT` yields `"absent"` without creating the file), then delegates to `lockFree(lockPath)`.
2. **Missing store file (`store.sqlite` absent)**: if `store.sqlite` is missing (`ENOENT` on `lstatSync` or `store.reason === "missing"`), `recordedDaemonLiveness` still checks `daemonLockLiveness` rather than returning `"absent"` directly. When no lock file exists this returns `"absent"` without creating anything (same as before); if a daemon has already acquired the lock before creating the store, it returns `"unknown"` rather than falsely reporting `"absent"`.
3. **No type changes**: `RecordedLiveness` and `recordedDaemonLiveness`'s signature are unchanged.

## Red test output before the fix

Command:

```text
timeout 600 pnpm exec vitest run test/daemon/recorded-liveness.test.ts test/runner-host/remote/lease-late-heartbeat.test.ts --maxWorkers=2
```

Result: 2 failed files, 6 failed | 2 passed (8 tests):

```text
 FAIL  |isolated| test/daemon/recorded-liveness.test.ts > recordedDaemonLiveness (row 026-97) > returns unknown when the heartbeat is 14.5 s old and a process holds the daemon lock
AssertionError: expected 'absent' to be 'unknown' // Object.is equality
 ❯ test/daemon/recorded-liveness.test.ts:101:47

 FAIL  |isolated| test/daemon/recorded-liveness.test.ts > recordedDaemonLiveness (row 026-97) > returns absent when the heartbeat is 14.5 s old and the daemon lock was released
AssertionError: expected [ 'store.close' ] to deeply equal [ 'store.close', 'acquireDaemonLock' ]
 ❯ test/daemon/recorded-liveness.test.ts:115:20

 FAIL  |isolated| test/daemon/recorded-liveness.test.ts > recordedDaemonLiveness (row 026-97) > checks the daemon lock when no daemon is recorded in the store
AssertionError: expected 'absent' to be 'unknown' // Object.is equality
 ❯ test/daemon/recorded-liveness.test.ts:161:47

 FAIL  |isolated| test/daemon/recorded-liveness.test.ts > recordedDaemonLiveness (row 026-97) > returns unknown when probing the lock file throws
AssertionError: expected 'absent' to be 'unknown' // Object.is equality
 ❯ test/daemon/recorded-liveness.test.ts:176:47

 FAIL  |isolated| test/runner-host/remote/lease-late-heartbeat.test.ts > a late heartbeat alone frees no lease (row 026-97) > keeps the holder's machine inside LEASE_TTL_MS while its daemon lock is held, and loses it past LEASE_TTL_MS
AssertionError: expected true to be false // Object.is equality
 ❯ test/runner-host/remote/lease-late-heartbeat.test.ts:97:44

 FAIL  |isolated| test/runner-host/remote/lease-late-heartbeat.test.ts > a late heartbeat alone frees no lease (row 026-97) > frees the holder's machine at once once its daemon lock is released
AssertionError: expected { provider: 'agent37', …(14) } to be undefined
 ❯ test/runner-host/remote/lease-late-heartbeat.test.ts:118:51
```

## What was verified

- New tests on Node 26 (`.node-version`): `timeout 600 pnpm exec vitest run test/daemon/recorded-liveness.test.ts test/runner-host/remote/lease-late-heartbeat.test.ts --maxWorkers=2` -> 2 files passed, 8 tests passed.
- New tests on Node 22.19.0 (`engines.node` floor): `PATH=~/.nvm/versions/node/v22.19.0/bin:$PATH timeout 600 pnpm exec vitest run test/daemon/recorded-liveness.test.ts test/runner-host/remote/lease-late-heartbeat.test.ts --maxWorkers=2` -> 2 files passed, 8 tests passed.
- Existing lease and prune tests: `timeout 600 pnpm exec vitest run test/runner-host/remote/lease.test.ts test/runner-host/remote/slot-lease.test.ts test/runner-host/remote/prune-keep.test.ts test/runner-host/remote/prune-pools.test.ts test/runner-host/remote/prune-unused.test.ts test/runner-host/remote/prune.test.ts test/runner-host/remote/machine-share-lease.test.ts --maxWorkers=2` -> 7 files passed, 84 tests passed.
- Harness ensure tests: `timeout 600 pnpm exec vitest run test/harness/ensure.test.ts --maxWorkers=2` -> 1 file passed, 12 tests passed.
- `pnpm run lint` -> exit 0 (0 errors; 3 pre-existing warnings and 2 infos in untouched files).
- `pnpm run typecheck` -> exit 0.
- `pnpm run check:private` -> exit 0 (354 added lines in 4 files over `52c346051b`, ok).
- Squeal second opinion (`squeal status --wait 60000 src/core/daemon/ensure.ts src/core/runner-host/remote/lease.ts test/daemon/recorded-liveness.test.ts test/runner-host/remote/lease-late-heartbeat.test.ts`): exited 3 after 60.4 s at revision 3 (`5b5b4f34`). Selected 853 test files: 4 current pass (`test/harness/ensure-label.test.ts`, `test/integration/pytest-environment.test.ts`, `test/runner-host/pytest-parity.test.ts`, `test/runner-host/remote/prune-keep.test.ts`), 849 pending (7 running, 7 queued promoted, 835 queued), 0 known failures.

## What was not verified

- Full test suite (per brief and repo rules, CI covers full suite).
- `pnpm run build` and `plugins/*/dist` (per brief, not run by this row).
- Real remote machines (per brief, fake/in-process fixtures only).
- Cross-process lock holding in a separate OS child process for `recordedDaemonLiveness` (tests hold the lock in-process via `acquireDaemonLock`, which takes an exclusive SQLite transaction on a separate connection; OS cross-process lock release is already tested in `test/daemon/`).
