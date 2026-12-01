# Row 005-131 notes: store trace of every delivery kind

## Files added

| File | Purpose | Cases |
| --- | --- | ---: |
| `test/delivery/trace-store.ts` | `traced(store)`, `tracedClock(start, trace)`, `metaRows(store, worktreeId)`, `calls`, `liveDaemonAt`, `emptyHeader` | helper |
| `test/delivery/trace-register.test.ts` | `register`: no daemon, live daemon with listed files, still registered, parked resume, `inTurn`, `owesText` | 6 |
| `test/delivery/trace-boundary.test.ts` | `onToolBoundary`: nothing new, new failure, daemon down, hold started, owed counts paid, not registered | 6 |
| `test/delivery/trace-boundary-edits.test.ts` | `onToolBoundary` own-edit lifecycle split to stay under ~300 lines: first-edit line, late, caught up | 3 |
| `test/delivery/trace-stop-prompt.test.ts` | Stop (nothing new, new failure, silent liveness change, stale `atRevision`), `startTurn` (idle, after Stop hold), `peek` (nothing, `pass-to-fail`), `endTurn` (without/with `handoff`) | 10 |
| `test/delivery/trace-idle.test.ts` | `waitForDelta` (`timeoutMs: 0`): in turn, idle owed nothing, owed with no result, owed failure landed, repeated empty poll | 5 |
| `test/delivery/trace-end.test.ts` | `unregister`, 12 h `expireConsumers`, waiterless `expireConsumers` with `locksDir`, `dropGoneHarnesses`, `dropLeft` | 5 |

Total: 35 cases (32 across the five named files plus 3 in `trace-boundary-edits.test.ts`), each asserting the ordered store/clock trace, the returned payload, and `metaRows(raw, WT)` afterwards with literal `toEqual` expectations (no `__snapshots__`).

## Seam notes for later waves

- **`connectionOf(store)` rejects a plain `Proxy`.** `src/core/store/store.ts` keeps `connections` in a module-private `WeakMap<Store, Connection>`. `readTransaction`, `changeMarker` and `storePathsOf` forward through `Symbol` properties, but `connectionOf(store)` (called by `statesToSeed`, `seedView`, `relevantStates`, `checksBornAfter`, `untoldBornAfter` and birth-mark helpers) looks up `store` by identity and throws `squeal store: not opened by openStore` on a `Proxy(store)`. Without editing `src/`, `traced(store)` builds a peer `Store` via `createStore(connectionOf(store), store.schemaVersion, paths)` on the same `Connection` (registering the peer in `connections`) and replaces every repo object on the peer with one generic `Proxy` plus a `begin`/`commit`/`rollback` wrapper on `transaction`. The caller's `store` stays untouched for test setup and `metaRows`.
- **Direct SQLite helpers outside repos.** Calls that go straight through `connectionOf(store)` (`statesToSeed`, `seedView`, `relevantStates`, `changeMarker`) do not pass through repo methods and therefore do not emit repo lines. In `trace-idle.test.ts`, the repeated empty poll's trace is `[]`, proving it reads only `changeMarker` and touches zero repos or clock readings.
- **Deterministic daemon heartbeat.** `liveDaemon` in `test/delivery/fakes.ts` stamps `heartbeatAt: Date.now()`. `trace-store.ts` adds `liveDaemonAt(store, worktreeId, at)` so every payload header and meta row is deterministic with injected clocks.
- **Session-end coverage in `trace-end.test.ts`.** `richSession()` populates a delivered failure in `consumer_views`, `commandHold`/`holdTold`, `edits` (`said: true`), `editsLate`, `uncoveredTold`, `leaving`, `harnessProcess`, `consumerVersion`, `turn`, `livenessTold`, `revisionTold`, `registered`, `registeredKeys`, `registrationOwed`, and `viewMark`. `unregister`, waiterless `expireConsumers`, `dropGoneHarnesses`, and `dropLeft` park `registered`, `edits`, and `uncoveredTold` into `registeredLeft`, clear the 12 `forget` rows, stamp `departed`, and leave `registrationOwed`, `viewMark`, and `registeredKeys` untouched. Twelve-hour `expireConsumers` runs `forget` and stamps `departed` without parking, leaving `registered` untouched. `slowTierTold` and `countsOwed` are read by `forget` without a write because `slowTier` was absent and the listed store owed no counts.

## Mutation proofs (scratch worktree on HEAD `06f96423a6`)

Both mutations were applied one at a time in a detached scratch worktree (`git worktree add --detach "$SCR" HEAD` with `node_modules` symlinked), run with `node_modules/.bin/vitest run test/delivery/trace-boundary.test.ts -t "in a turn with nothing new"`, and reverted before the next mutation.

### 1. Second `now()` in `deliver` (`src/core/delivery/delivery.ts:303`)

```diff
       if (heardFrom && !stop) markLeaving(store, consumer, null);
       const at = now();
+      now();
       const { states, all } = deliveryStates(store, consumer, idle);
```

Failing case (exit 1):

```text
 FAIL  |unit| test/delivery/trace-boundary.test.ts > store trace: tool boundary (row 005-131) > in a turn with nothing new
AssertionError: expected [ 'begin', 'consumers.get', …(25) ] to deeply equal [ 'begin', 'consumers.get', …(24) ]

- Expected
+ Received

@@ -2,10 +2,11 @@
    "begin",
    "consumers.get",
    "meta.get turn",
    "meta.get leaving",
    "now",
+   "now",
    "meta.get viewMark",
    "views.list",
    "revisions.latest",
    "meta.get viewMark",
    "meta.get baselineFindings",
```

### 2. Second `store.views.list(consumer)` after line 307 (`src/core/delivery/delivery.ts:307`)

```diff
       const selection = select(states);
       if (selection === "silent") return null;
       const view = store.views.list(consumer);
+      store.views.list(consumer);
       const delta = plan(consumer, states, at, selection.only, view);
```

Failing case (exit 1):

```text
 FAIL  |unit| test/delivery/trace-boundary.test.ts > store trace: tool boundary (row 005-131) > in a turn with nothing new
AssertionError: expected [ 'begin', 'consumers.get', …(25) ] to deeply equal [ 'begin', 'consumers.get', …(24) ]

- Expected
+ Received

@@ -4,10 +4,11 @@
    "meta.get turn",
    "meta.get leaving",
    "now",
    "meta.get viewMark",
    "views.list",
+   "views.list",
    "revisions.latest",
    "meta.get viewMark",
    "meta.get baselineFindings",
    "views.removeMany",
    "views.writeMany",
```
