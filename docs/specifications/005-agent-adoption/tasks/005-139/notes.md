# Row 005-139 notes: direct store statements and global clock in delivery traces

Closes wave-33 review notes N1, N2 and N3 in tests only (no file under `src/` changed).

## Trace line format

- **Direct connection statements (N1):** `traced(store)` builds its peer `Store` on a `Proxy` around `connectionOf(store)` (`test/delivery/trace-store.ts`). Every `run`, `get` or `all` call on the connection executes with `this` bound to the real `Connection` (which holds private fields `#statements`, `#depth`, `#closed`). Repo methods increment a `repoDepth` counter while running (`try` / `finally`), so statements run inside repo methods emit no `sql` line. Any statement run directly on the connection with `repoDepth === 0` appends:

  ```text
  sql <verb> <table>
  ```

  where `<verb>` is the statement's leading SQL keyword lowercased and `<table>` is the first table name after `FROM`, `INTO`, or `UPDATE [OR ...]`. Subqueries such as `FROM ( SELECT check_id FROM known_states ... )` skip the opening `(` and pick the first table (`known_states`).

- **Global clock (N2):** `traced(store)` returns `watchClock(): () => () => void`. Calling `watchClock()` installs a `vi.spyOn(Date, "now")` that appends `"Date.now"` and calls through to the original `Date.now`. The returned `stop()` restores the spy idempotently. No `vi.mock` is used (the `unit` Vitest project runs with `isolate: false`). Every measured call in the 35 trace cases wraps `watchClock()` in `try { ... } finally { stop(); }`.

## Direct statements and `Date.now` lines found on the unchanged source

Zero `Date.now` lines appeared across all 35 trace cases: today's delivery paths read only their injected `now` clock.

Every direct statement line that appeared in today's traces and its source:

| Trace line | Source function and location | Where it appears in the 35 trace cases |
| --- | --- | --- |
| `sql select known_states` | `statesToSeed` (`src/core/store/view-seed.ts:34`) | All 6 cases of `trace-register.test.ts` (between `meta.get leaving` and `currentBirthMark`) |
| `sql select sqlite_master` then `sql select sqlite_sequence` | `currentBirthMark` (`src/core/store/state-born.ts:74,124`): `armed(conn)` checks `sqlite_master` for `state_born` and its two triggers, then reads `seq` from `sqlite_sequence` | `trace-register.test.ts` (once per registration); `trace-boundary.test.ts`, `trace-boundary-edits.test.ts`, `trace-stop-prompt.test.ts` Stop/Prompt (3 times: `deliveryStates`, `markedView`, `markedWrites`); `trace-stop-prompt.test.ts` `peek` (2 times: `deliveryStates`, `markedView`); `trace-stop-prompt.test.ts` `endTurn` (once: `markedView`); `trace-idle.test.ts` cases 3-5 (`markedView`, twice in case 4) |
| `sql insert consumer_views` | `seedView` (`src/core/store/view-seed.ts:64`) | All 6 cases of `trace-register.test.ts` |
| `sql select sqlite_master` then `sql select known_states` | `relevantStates` (`src/core/store/view-seed.ts:113,119`): checks `sqlite_master` for index `known_states_non_pass`, then queries `known_states` | Every `deliver` call with a registered consumer (`trace-boundary.test.ts` cases 1-5, `trace-boundary-edits.test.ts` cases 1-3, `trace-stop-prompt.test.ts` Stop/Prompt/peek) |
| `sql select state_born` | `checksBornAfter` (`src/core/store/view-seed.ts:88`) | Every `markedView` call (`trace-boundary.test.ts` cases 1-5, `trace-boundary-edits.test.ts` cases 1-3, `trace-stop-prompt.test.ts` except `atRevision` mismatch, `trace-idle.test.ts` cases 3-5) |
| `sql select pragma_data_version` | `changeMarker` (`src/core/store/store.ts:54`) | All 5 cases of `trace-idle.test.ts`: at start of `deliverIdle`, at end when returning `null`, and alone (`["sql select pragma_data_version"]`) on the repeated empty poll in case 5 |

`trace-end.test.ts` (all 5 session-end cases) emitted zero direct statements and zero `Date.now` calls.

## Review note N3 (comment row numbers)

Updated comments naming rows `005-135` / `005-136` to row `005-138` without changing any assertion:

- `test/delivery/session-rows-life.test.ts` lines 43 and 45
- `test/harness/test-command-deny-resume.test.ts` line 13

## Four mutation probes (detached scratch worktree on `e397489007`)

Each mutation was applied alone to `src/` in a detached scratch worktree (`git worktree add --detach "$SCR" HEAD` with `node_modules` symlinked), run with `node_modules/.bin/vitest run`, reverted with `git -C "$SCR" checkout -- src`, and the scratch worktree was removed and pruned afterwards.

### 1. `statesToSeed` moved to before `consumers.register` (`src/core/delivery/register.ts`)

```diff
     const registered = store.consumers.get(consumer) !== null;
     // Read before the registration replaces it (review 0.1.538 B1).
     const toldView = registered ? store.views.list(consumer) : null;
+    const { states, seed } = statesToSeed(store, consumer.worktreeId);
     store.consumers.register(consumer, at);
     oweRegistration(store, consumer, owesText ?? null);
     // Review wave 13ba, B1: the waiting Stop entry's evidence is this registration's alone.
     forgetStopWait(store, consumer);
     // Review 001-423, B1: a mark left by an earlier SubagentStop is not this registration's.
     markLeaving(store, consumer, null);
     // Row 005-103: the view is seeded from this read, so it holds what the text is made from.
-    const { states, seed } = statesToSeed(store, consumer.worktreeId);
```

Failing case (exit 1): `test/delivery/trace-register.test.ts > store trace: register (row 005-131) > fresh session with no daemon`

```text
@@ -1,15 +1,15 @@
  [
    "begin",
    "now",
    "consumers.get",
+   "sql select known_states",
    "consumers.register",
    "meta.get registrationOwed",
    "consumers.list",
    "meta.get stopWait",
    "meta.get leaving",
-   "sql select known_states",
    "sql select sqlite_master",
    "sql select sqlite_sequence",
    "sql insert consumer_views",
```

### 2. `seedView` called twice (`src/core/delivery/register.ts`)

```diff
     const { rows, mark } = registrationSeed(store, seed);
     seedView(store, consumer, rows, at);
+    seedView(store, consumer, rows, at);
     recordViewMark(store, consumer, mark === null ? null : { mark, at });
```

Failing case (exit 1): `test/delivery/trace-register.test.ts > store trace: register (row 005-131) > fresh session with no daemon`

```text
@@ -9,10 +9,11 @@
    "meta.get leaving",
    "sql select known_states",
    "sql select sqlite_master",
    "sql select sqlite_sequence",
    "sql insert consumer_views",
+   "sql insert consumer_views",
    "consumers.list",
    "meta.get viewMark",
```

### 3. Second `changeMarker(store)` after `deliverIdle` reads `before` (`src/core/delivery/delivery.ts`)

```diff
   function deliverIdle(consumer: Consumer): Delta | null {
     const key = JSON.stringify([consumer.worktreeId, consumer.sessionId, consumer.agentId]);
     const before = changeMarker(store);
+    changeMarker(store);
     const last = quietAt.get(key);
```

Failing case (exit 1): `test/delivery/trace-idle.test.ts > store trace: waiter (waitForDelta, row 005-131) > in a turn`

```text
  [
    "sql select pragma_data_version",
+   "sql select pragma_data_version",
    "consumers.get",
    "meta.get turn",
    "sql select pragma_data_version",
  ]
```

### 4. `Date.now();` after `const at = now()` in `deliver` (`src/core/delivery/delivery.ts`)

```diff
       if (heardFrom && !stop) markLeaving(store, consumer, null);
       const at = now();
+      Date.now();
       const { states, all } = deliveryStates(store, consumer, idle);
```

Failing case (exit 1): `test/delivery/trace-boundary.test.ts > store trace: tool boundary (row 005-131) > in a turn with nothing new`

```text
@@ -2,10 +2,11 @@
    "begin",
    "consumers.get",
    "meta.get turn",
    "meta.get leaving",
    "now",
+   "Date.now",
    "meta.get viewMark",
    "sql select sqlite_master",
    "sql select sqlite_sequence",
    "sql select sqlite_master",
    "sql select known_states",
```

## Non-isolated single-worker check (`test/delivery`)

Ran `timeout 900 pnpm exec vitest run --project unit --maxWorkers=1 --no-file-parallelism test/delivery`:

- 83 of 85 files passed (779 of 781 tests), including all 6 `test/delivery/trace-*.test.ts` files (35/35) and all ~60 files that ran after them in the same worker.
- Two pre-existing/unrelated failures:
  1. `test/delivery/order-rules-register.test.ts` (`rule 59`): uses `vi.mock("../../src/core/daemon/terminate.js")` at line 31 on the base commit `bc3c12daaa` (known row 005-133 non-isolated `vi.mock` issue).
  2. `test/delivery/listing-equivalence.test.ts`: `Hook timed out in 10000ms` in `afterEach(drainCleanups)` at `test/unit-cleanup.ts:37`.
