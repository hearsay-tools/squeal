# Row 005-138 notes: step 4 stopping condition (Stop reads `registered` before re-registering an expired session)

## Brief defect

`docs/specifications/005-agent-adoption/tasks/wave-36.md` does not exist in this worktree (branched from `cand/0.1.715`, `060579a886`). It exists in commit `4af4fb9093`; lines 1–37 (all sections before `## Review brief`) were read from `git show 4af4fb9093:docs/specifications/005-agent-adoption/tasks/wave-36.md`. `docs/specifications/005-agent-adoption/reviews/0.1.712.md` is likewise absent from this worktree; its two rules were provided in the prompt.

## Step 4 finding: Stop reads `registered` before re-registering an expired main-agent consumer

Checked every hook path for a consumer removed by the 12-hour expiry (`store.consumers.get(consumer) === null`):

1. **2 s Stop entry (`src/harness/shared/stop.ts`) — READS BEFORE REGISTERING (visible change if 12 h expiry clears `registered`).**
   - `src/harness/shared/stop.ts:143`: `if ((!main || quiet) && !isRegistered(context)) return null;` lets an expired main-agent consumer (`main === true`, `quiet === false`) proceed.
   - `src/harness/shared/stop.ts:161-163`:
     ```ts
     if (rules.read().required !== null) {
       await readTree(context, Math.min(NO_EDIT_GIT_TIMEOUT_MS, gitBy - performance.now()));
     }
     ```
     `stopRules` (`src/harness/shared/stop-decide.ts:58-84`) returns a non-null `required` whenever `stopRequired(project) !== null`, `readStopHolds(store, consumer) < required.maxHolds` (0 after expiry), and `elsewhere` is false (always true for `"claude-code"`, `"codex"` and `"pi"` when unregistered, because `stopWaitRuns` at `src/core/slow/stop-wait.ts:161-162` returns `false` when `store.consumers.get(consumer)` is `null`).
   - `readTree` (`src/harness/shared/no-edit.ts:60-72`) runs **before** `newsText`: at `src/harness/shared/no-edit.ts:67` it calls `registration(store, consumer)`, which reads the `registered` meta row.
     - **Today** (12-hour expiry leaves `registered` intact): when the expired row has `head` set, `!seesEveryChange(store, worktreeId, r)` (e.g. daemon restarted/stopped during the 12 hours or the consumer originally registered before the start scan / without `atStart: true`), and `latest revision === r.since`, `needed` is `true`. `readTree` runs `git status` and caches `{ head, clean: true }` in `trees` (`no-edit.ts:71`).
     - **If 12-hour expiry clears `registered`**: `registration(store, consumer)` returns `null`, `needed` is `false`, `readTree` skips Git, and `trees.get(context)` stays `undefined`.
   - `src/harness/shared/stop.ts:165`: `holdsNow(context, rules.read())` (`stop-decide.ts:175`) returns `false` when `!isRegistered(context)` (does not read `registered`).
   - `src/harness/shared/stop.ts:166`: `newsText(context, starting, deps.command)` (`stop.ts:316-317`) sees `!isRegistered(context)` and **registers** via `delivery.register(consumer, { inTurn: true, ...starting })` — without `atStart: true`, so `takeUp` (`src/core/delivery/registered.ts:233`) records `head` and omits `scanned`.
   - `src/harness/shared/stop.ts:167`: `decideTurn` calls `decide` (`stop-decide.ts:251`) -> `heldReason` (`stop-decide.ts:213`) -> `requiredStep` (`stop-required.ts:133`) -> `unchangedSinceRegistration` (`no-edit.ts:43-51`). Because the new registration has no `scanned`, `seesEveryChange` is `false`, so `unchangedSinceRegistration` relies solely on `trees.get(context)`:
     - **Today**: `trees.get(context)` was populated at `stop.ts:162` from the expired `registered` row -> `unchangedSinceRegistration` returns `true` -> `stopTurn` returns `null` (does not block).
     - **If 12-hour expiry clears `registered`**: `trees.get(context)` is `undefined` -> `unchangedSinceRegistration` returns `false` -> `stopTurn` returns `{ block: ... }` (holds the main agent for open required checks).
   - The same `unchangedSinceRegistration` call in `stoppedText` (`src/harness/shared/stop-required.ts:262`, reached from `stoppedLine` at `stop.ts:209, 244`) also flips when the daemon is stopped by request and `news !== null`.
   - `codeStopReason` (`src/harness/shared/stop-code.ts:54`) and `lintStopReasons` (`src/harness/shared/stop-lint.ts:24`) run inside `decide` (`stop-decide.ts:276, 279`), after `newsText` registers (`stop.ts:166`).

2. **Waiting Stop entry (`src/harness/shared/stop-slow.ts`) — REGISTERS BEFORE READING.**
   - `stopSlow` (`stop-slow.ts:151`) waits on `handedOver`, whose transaction checks `store.consumers.get(consumer) === null` (`stop-slow.ts:214`). It reaches `readTree` (`stop-slow.ts:152`) and `unchangedSinceRegistration` (`stop-slow.ts:153`) only after the consumer is registered.

3. **Tool-boundary delivery and uncovered-edit hook (`src/harness/shared/deliver.ts`, `src/harness/shared/uncovered-edit.ts`) — REGISTERS BEFORE READING.**
   - `deliver` (`deliver.ts:72-75`) checks `isRegistered(context)` first. For an expired consumer (`false`), it calls `registerSaying` (`src/harness/shared/owed.ts:63-71`), which registers (`context.delivery.register`) and always returns a non-null `string`. Line 75 (`if (owed !== null) return owed;`) returns before `uncoveredEditLine` (`deliver.ts:83` -> `uncovered-edit.ts:33` -> `tellUncovered` -> `uncovered.ts:73`).

4. **Other hooks (`prompt.ts`, `deny.ts`, `session.ts`) — DO NOT READ `registered` BEFORE REGISTERING.**
   - `turnNews` (`src/harness/shared/prompt.ts:50-62`): checks `isRegistered(context)` first and registers via `registerAndHandOver` when unregistered and `options.register` is true.
   - `denyOnRegression` / `denyCurrentTestCommand` (`src/harness/shared/deny.ts:58, 113`): `peek` and `denyCurrentTestCommand` return `null` when `store.consumers.get(consumer) === null`, without reading `registered`.
   - `startSession` (`src/harness/shared/session.ts:65-91`): registers via `registerAndHandOver` without reading `registered` beforehand.

## Proof test

Added `test/harness/stop-expired-registered.test.ts` (no `vi.mock`, `src/` unchanged) covering both `claude-code` and `codex`:
- Today: after `expireConsumers`, `registered` stays in `meta`, so `stopTurn` runs `readTree` before `newsText`, caches a clean Git tree, and returns `{}` (no block).
- If 12 h expiry clears `registered`: `readTree` sees `null`, skips Git, `newsText` re-registers without `scanned`, and `stopTurn` returns `{ decision: "block" }` naming `untouched.js`.

Command:
`timeout 600 pnpm exec vitest run test/harness/stop-expired-registered.test.ts` -> 4/4 passed.

## Stopped before editing `src/`

Per the brief and prompt ("If step 4 finds a hook that reads the registered row of an expired session before it registers again, stop after writing the test that shows it and tell the coordinator: do not land a second visible change"), no production code was modified. Awaiting coordinator 8690bf64's decision.
