# Row 026-96 implementation notes

Branch: `cez/0dba53e7` (base `6bf8783a77`).
Contract: `docs/specifications/026-tiered-and-cloud-execution/research/remote-tree-owner.md`.
Brief: `docs/specifications/026-tiered-and-cloud-execution/tasks/wave-33.md`.

## Decisions not settled by the design

1. **Helper for the taken-tree error (`treeTakenError`)**: `remote-tree-owner.md` specifies that the single error sentence lives in `tree-host.ts` and `TreeHost` exposes `held(): boolean`, while `host.ts` throws `HostEnds` at M3 and M4. Exported `treeTakenError(root: string): HostEnds` from `src/core/runner-host/remote/tree-host.ts` so M1, M2, M3 and M4 all share that exact sentence without duplicating it in `host.ts`.
2. **`install()` and `setup(path)` made `async`**: previously returned Promises directly from synchronous bodies (`return locked(...)` / `return runSetup(...)`). Making them `async` ensures M2's `throw treeTakenError(root)` produces a rejected Promise (rather than a synchronous throw before returning a Promise).
3. **Atomic write filename in `tree-owner.ts`**: added `randomBytes(4).toString("hex")` beside `process.pid` in `writeRecord`'s `.squeal-part` temp path so concurrent in-process `TreeHost` instances sharing one PID cannot collide on the temp file name.
4. **Helper `checkTreeHeld` in `host.ts`**: extracted the two `options.tree !== undefined && !options.tree.held()` guards (M3 and M4) into a small helper inside `serveRunnerHost` to keep `runOf`'s ESLint cyclomatic complexity at 19 (under the 20 limit).
5. **No change to `test/runner-host/remote/lane-fixture.ts`**: existing options (`whenLost`, `planning`, `closure`, `files`, `unreachable`, `remoteRun`, `s.connects`, `s.remoteRuns`, `s.localFiles`) covered every scenario in `lane-tree-taken.test.ts` without extending the fixture.

## Names changed or added relative to the design

- No design names were changed (`TreeHold`, `HandOver.hold`, `holds`, `HostError.ends`, `HostEnds`, `TreeHost.held()` match `remote-tree-owner.md` verbatim).
- Added one exported helper in `src/core/runner-host/remote/tree-host.ts`: `treeTakenError(root: string): HostEnds`.

## Coordinator-approved existing assertion updates (Decision A)

Per coordinator `c600901c-51c5-49bf-9a0c-b6a34fa43786` reply `bd8cb491-9eba-4ff3-820b-49e4d4660b4e` to request `5dcc3b73-cbcd-4872-a80c-ae9fdf881860`, five strict `.toEqual({ worktreeId: X })` assertions on `owner.json` were updated to `.toEqual({ worktreeId: X, mark: expect.stringMatching(/^[0-9a-f]{16}$/) })`:

1. `test/runner-host/remote/tree-host-handover.test.ts`: line 133 (`worktreeId: B`)
2. `test/runner-host/remote/tree-host-handover.test.ts`: line 172 (`worktreeId: A`)
3. `test/runner-host/remote/connect-handover.test.ts`: line 111 (`worktreeId: worktreeIdOfRealPath(b)`)
4. `test/runner-host/remote/connect-handover.test.ts`: line 124 (`worktreeId: worktreeIdOfRealPath(root)`)
5. `test/runner-host/remote/connect-handover.test.ts`: line 172 (`worktreeId: worktreeIdOfRealPath(c)`)

No other existing test was modified.

## Red test outputs before each fix

### 1. `test/runner-host/remote/tree-owner.test.ts` (before editing `tree-owner.ts`)

Command: `timeout 600 pnpm exec vitest run test/runner-host/remote/tree-owner.test.ts --maxWorkers=2`
Result: 6 failed (6).

- `writes a taking record before sweeping and the final record with the same mark after`: `TypeError: Cannot read properties of undefined (reading 'worktreeId')` at `expect(a.hold.worktreeId).toBe(A)`.
- `sweeps again when a taking record was left behind, even for the same claimant`: `AssertionError: expected '' to be null` at `expect(readOwner(t.ownerPath)).toBeNull()`.
- `marks an older owner record that lacks a mark without removing anything`: `TypeError: Cannot read properties of undefined (reading 'worktreeId')` at `expect(a.hold.worktreeId).toBe(A)`.
- `returns the existing mark for the same owner without rewriting or sweeping`: `TypeError: holds is not a function`.
- `invalidates the first A's hold after A -> B -> A`: `TypeError: Cannot read properties of undefined (reading 'mark')`.
- `answers false from holds when owner.json is missing or unreadable`: `TypeError: holds is not a function`.

### 2. `test/runner-host/remote/lane-tree-taken.test.ts` (at untouched base, before any source edit)

Command: `timeout 600 pnpm exec vitest run test/runner-host/remote/lane-tree-taken.test.ts --maxWorkers=2`
Result: 6 failed (6).

- `E3a`: kept foreign build failure on `test/b.test.ts` (`Build failed with 1 error: src/a.ts: Could not resolve "./session-rows/io.js"`), expected `report.fileErrors` to equal `[]`.
- `E3b`: kept foreign read failure on `test/a.test.ts` (`A read: export { a } from "./session-rows/io.js";`), expected `report.fileErrors` to equal `[]`.
- `E3c`: kept missing-file failure on `test/b.test.ts` (`an entry selects no test file: test/c.test.ts`), expected `report.fileErrors` to equal `[]`.
- `E3d`: `AssertionError: expected [ 1796130074262 ] to have a length of 2 but got 1` on `expect(s.connects).toHaveLength(2)` (host was not lost or reconnected).
- `reports remote-lost naming another worktree when not-run reconnect is unreachable`: `AssertionError: expected 'completed' to be 'crashed'` (foreign run completed instead of failing as lost).
- `runs the files locally under whenLost local when another worktree takes the tree`: kept `foreign failure` on `test/b.test.ts` instead of falling back to local.

### 3. `test/runner-host/remote/tree-host-hold.test.ts` (before editing `tree-host.ts`)

Command: `timeout 600 pnpm exec vitest run test/runner-host/remote/tree-host-hold.test.ts --maxWorkers=2`
Result: 4 failed (4).

- All 4 tests failed with `TypeError: a.held is not a function` / `a1.held is not a function` / `unowned.held is not a function`.

### 4. `test/runner-host/host-tree-taken.test.ts` (before editing `host.ts`)

Command: `timeout 600 pnpm exec vitest run test/runner-host/host-tree-taken.test.ts --maxWorkers=2`
Result: 3 failed (3).

- `M3`: received `{ id: 4, r: { refused: ["test/a.test.ts"] } }` (ran `differing` instead of refusing with `{ e: { message: ..., ends: true } }`).
- `M4` (during `adapter.run`): `expect("r" in reply).toBe(false)` failed (received `true`; returned a report and proof instead of an `ends` error).
- `M4 order pin` (inside `blobs`): `expect("r" in reply).toBe(false)` failed (received `true`).

### 5. `test/runner-host/connection-ends.test.ts` (before editing `connection.ts`)

Command: `timeout 600 pnpm exec vitest run test/runner-host/connection-ends.test.ts --maxWorkers=2`
Result: 2 failed | 2 passed (4).

- `loses the host before settling, rejects all open requests with one HostLost, kills channel, calls lost once`: timed out at 5000ms waiting for the second pending request to reject (because `e.ends` did not lose the connection).
- `marks runnerHostGone(adapter) true before the proxy call's catch runs`: `AssertionError: expected Error: runner host: tree taken to be an instance of HostLost`.

## What was not verified

- Real remote machine / SSH / Agent37 end-to-end execution (prohibited by brief; all verification used in-process hosts and temp directories).
- Full Vitest suite (prohibited by brief and repo policy; CI runs full suite on candidate push).
- `pnpm run build` / `plugins/*/dist` (prohibited by brief).
