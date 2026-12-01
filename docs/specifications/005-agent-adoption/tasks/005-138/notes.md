# Row 005-138 notes: the end of a session clears every row; a session start resets the test-command deny

## Brief defect

`docs/specifications/005-agent-adoption/tasks/wave-36.md` did not exist in this worktree (branched from `cand/0.1.715`, `060579a886`). Lines 1–37 (all sections before `## Review brief`) were read from commit `4af4fb9093` (`git show 4af4fb9093:docs/specifications/005-agent-adoption/tasks/wave-36.md`). `docs/specifications/005-agent-adoption/reviews/0.1.712.md` was likewise absent; its two rules were supplied in the prompt.

## What the row did not change and why

Row 005-138 did not clear `registered` at the 12-hour expiry (`endRows` with `kind: "expire"`). On the 2 s Stop path (`src/harness/shared/stop.ts:143, 161-163`), an expired main-agent consumer with `quiet` off runs `readTree` (`src/harness/shared/no-edit.ts:67`: `registration(store, consumer)`) **before** `newsText` (`src/harness/shared/stop.ts:166, 316-317`) registers it again. When `seesEveryChange` is false (for example after a daemon restart during the 12-hour silence or when the initial registration preceded the start scan) and no revision landed since, `readTree` today reads the surviving `registered` row's `head`, runs `git status`, caches a clean tree, and `unchangedSinceRegistration` (`src/harness/shared/no-edit.ts:43-51`) allows Stop to end the turn without blocking. Clearing `registered` at the 12-hour expiry makes `readTree` see `null` and skip Git; because `newsText` re-registers without `atStart: true` (omitting `scanned`), `unchangedSinceRegistration` then returns `false` and Stop blocks on open required checks (a second visible change outside row 005-138's approved scope). Per coordinator `8690bf64`'s decision on request `ada5ae62-3dc7-4a61-ba24-11142e386761`, `registered` stays cleared by `park` at a drop and kept across the 12-hour expiry (rewritten by the session's next registration, or dropped by `writeSlot` when another session writes `registered`). `test/harness/stop-expired-registered.test.ts` pins this Stop behaviour on `claude-code` and `codex` and passes unchanged before and after row 005-138.

## Step 4 audit: which hooks read `registered` or `registeredKeys` for an expired consumer

### `registered`

1. **2 s Stop entry (`src/harness/shared/stop.ts`) — reads before registering.**
   - `stop.ts:143`: `if ((!main || quiet) && !isRegistered(context)) return null;` lets an expired main-agent consumer (`main && !quiet`) proceed.
   - `stop.ts:161-163`: when `rules.read().required !== null` (`stop-decide.ts:58-84`; `stopWaitRuns` at `src/core/slow/stop-wait.ts:161-162` returns `false` while unregistered), calls `readTree`, which reads `registration(store, consumer)` at `src/harness/shared/no-edit.ts:67`.
   - `stop.ts:165`: `holdsNow` (`stop-decide.ts:175`) returns `false` while `!isRegistered(context)`.
   - `stop.ts:166`: `newsText` (`stop.ts:316-317`) registers via `delivery.register(consumer, { inTurn: true, ...starting })` (no `atStart`).
   - `stop.ts:167`: `decideTurn` calls `decide` (`stop-decide.ts:251`) -> `heldReason` -> `requiredStep` (`stop-required.ts:143`) and `stoppedText` (`stop-required.ts:262`), both reading `unchangedSinceRegistration` (`no-edit.ts:43-51`); `codeStopReason` (`stop-code.ts:54`) and `lintStopReasons` (`stop-lint.ts:24`) also run inside `decide`, after `newsText`.
2. **Waiting Stop entry (`src/harness/shared/stop-slow.ts`) — registers before reading.**
   - `stop-slow.ts:151` waits on `handedOver`, whose transaction checks `store.consumers.get(consumer) === null` (`stop-slow.ts:214`) before reaching `readTree` (`stop-slow.ts:152`) or `unchangedSinceRegistration` (`stop-slow.ts:153`).
3. **Tool-boundary delivery and uncovered-edit hook (`src/harness/shared/deliver.ts`, `src/harness/shared/uncovered-edit.ts`) — registers before reading.**
   - `deliver.ts:72-75` checks `isRegistered(context)` first; for an expired consumer it calls `registerSaying` (`src/harness/shared/owed.ts:63-71`), which registers and always returns a non-null `string`, returning at `deliver.ts:75` before `uncoveredEditLine` (`deliver.ts:83` -> `uncovered-edit.ts:33` -> `tellUncovered` -> `uncovered.ts:73`).
4. **Other hooks (`prompt.ts`, `deny.ts`, `session.ts`) — do not read `registered` before registering.**
   - `turnNews` (`src/harness/shared/prompt.ts:50-62`), `denyOnRegression`/`denyCurrentTestCommand` (`src/harness/shared/deny.ts:58, 113`), and `startSession` (`src/harness/shared/session.ts:65-91`) either check `consumers.get(consumer) !== null` first or register directly.

### `registeredKeys`

- Its only reader under `src/` is `beforeEditsFor` (`src/core/state/before-edits.ts:127`), called solely from `annotate` at `src/core/delivery/attribution.ts:78`.
- `annotate` is called only from `src/core/delivery/delivery.ts` inside `deliver`'s transaction, after `store.consumers.get(consumer) === null` returns `null`.
- Nothing reads `registeredKeys` for an expired consumer before it registers again; forgetting it at the 12-hour expiry via `forgetRegisteredKeys` (`src/core/state/before-edits.ts:134`) causes no visible change.

## What each harness passes as `atStart`

| Harness / path | Where | `atStart` value |
|---|---|---|
| Claude Code `SessionStart` / `SubagentStart` | `src/harness/claude-code/hooks/session-start.ts:13` -> `src/harness/shared/session.ts:87` | `input.source !== "compact"` (`true` for `startup`, `resume`, `clear`, and `SubagentStart` where `source` is `undefined`; `false` for `compact`, and a still-registered main agent on `compact` returns the primer without calling `register` at `session.ts:75-76`) |
| Codex `SessionStart` / `SubagentStart` | `src/harness/codex/handlers.ts:25-28, 37, 141` -> `src/harness/shared/session.ts:87` | `clear` is mapped to `startup`, then `input.source !== "compact"` (`true` for `startup`, `resume`, `clear`, `SubagentStart`; `false` for `compact`) |
| Antigravity `session-start` | `src/harness/antigravity/handlers.ts:50` -> `src/harness/shared/session.ts:87` | `source: "startup"` -> `atStart: true` |
| Pi `session_start` | `src/harness/pi/session.ts:74` | `!reload` (`true` for `startup`, `resume`, `new`, `fork`; `false` for `reload`, and a still-registered consumer on `reload` returns `null` without calling `register` at `pi/session.ts:64`) |
| OpenCode `register` | `src/harness/opencode/bridge.ts:91` | `atStart: true` |
| Tool boundary / prompt / Stop re-registrations | `src/harness/shared/deliver.ts:71`, `prompt.ts:61`, `stop.ts:317` (and OpenCode `prompt` via `bridge.ts:120`) | omitted (`undefined`, so `atStart !== true`) |

Note on subagents: in Claude Code and Codex, a parent `SessionStart` with `source: "resume"` or `"startup"` sweeps the session's other consumers via `unregisterSession` (`src/harness/shared/session.ts:77-82`), ending any earlier run's subagent; `source: "clear"` (and OpenCode's `register`) does not sweep, leaving an active subagent registered with its `testCommandDenied` mark untouched. `test/harness/test-command-deny-resume.test.ts` pins both.

## Step 6: deleted vs kept per-row functions

### Deleted (zero callers under `src/` and zero test imports)

From the brief's candidate list (13):
- `src/core/delivery/counts-owed.ts`: `forgetCounts`, `oweCounts`, `payCounts`
- `src/core/delivery/edits.ts`: `forgetEdits`, `startEdits`, `editsToPark`
- `src/core/delivery/late.ts`: `forgetLate` (previously called only by `forgetEdits`)
- `src/core/delivery/slow-told.ts`: `tellSlowTier`, `tellGroupTiers`
- `src/core/delivery/hold-told.ts`: `tellHolds`
- `src/core/slow/stop-wait.ts`: `forgetStopWait` (only this function in `stop-wait.ts`)
- `src/core/delivery/commit-told.ts`: `tellCommit` (previously called only by `commitNews`), `commitNews`

Additional dead per-row exports whose only callers were deleted or none (4):
- `src/core/delivery/counts-owed.ts`: `owesCounts` (previously called only by `payCounts`)
- `src/core/delivery/commit-told.ts`: `commitChanged` (previously called only by `commitNews`)
- `src/core/delivery/slow-told.ts`: `slowTierChanged`, `changedGroups` (no callers anywhere)

### Kept (imported by tests)

- `tellRevision` (`src/core/delivery/liveness.ts`): `test/cli/opencode-status-wait.test.ts`, `test/cli/status-wait-window.test.ts`, `test/scheduler/environment-growth-same-revision.test.ts`
- `tellLiveness` (`src/core/delivery/liveness.ts`): `test/delivery/session-rows/tell-walk.test.ts`, `test/presence/told.test.ts`, `test/presence/trace.ts`
- `recordVersion` (`src/core/delivery/consumer-version.ts`): `test/ps/work.test.ts`
- `recordHarness` (`src/core/delivery/harness-process.ts`): `test/daemon/departure-timers.test.ts`, `test/delivery/harness-process.test.ts`, `test/ps/work.test.ts`

## Changed test expectations

- `test/harness/test-command-deny-resume.test.ts`: case (a) (ended + resumed) now expects deny once more with the same reason text, then silent; case (b) keeps its result without the old `writeSlot` workaround comment; case (c) (`resume`, `startup`, `clear` while still registered) now expects deny once more with the same reason text, then silent; case (d) (`compact`) stays not denied; added subagent test verifying parent `clear` keeps the subagent's deny mark and parent `resume` does not deny an un-re-registered subagent.
- `test/harness/test-command-listing.test.ts`: previously called `session-start` a second time before the second `pre-tool-use` inside `"denies a suite it lists completely, once"`; split `start` and `run` so `session-start` runs once per session and `pre-tool-use` runs twice within the same run.
- `test/delivery/commit-told-resume.test.ts`: case (b) now expects the commit report once after resume without `checks` when `checks` is added before the first boundary, then `null`.
- `test/delivery/session-rows-life.test.ts`: removed `LEFT_AT_END`; `groupTiersTold`, `commitTold`, `viewMark`, `stopWait`, `registrationOwed`, and `testCommandDenied` changed from `untouched` to `cleared` for both `unregister` and `expire12h`; `testCommandDenied` `registerStill` changed from `untouched` to `cleared`; `registeredKeys` `expire12h` changed from `untouched` to `cleared`; `registered` `expire12h` stays `untouched`; final check allows only `registeredLeft` and `registeredKeys` after `unregister`.
- `test/delivery/trace-end.test.ts`: five end traces gained the added clears (`groupTiersTold`, `commitTold`, `registrationOwed`, `stopWait`, `viewMark`, `testCommandDenied`, plus `registeredKeys` at 12-hour expiry) at their exact `SESSION_ROWS` positions; `droppedRows` now expects `registrationOwed: {}` and `viewMark: {}`; 12-hour expiry expects `registeredKeys: { snapshots: [], slots: {} }`.
- `test/delivery/trace-register.test.ts`: the four `atStart: true` registrations gained `meta.get testCommandDenied` in the opened phase right after `meta.get leaving`; the two registrations without `atStart` are unchanged.
- `test/delivery/session-rows-bytes-end.test.ts`: step 18 (`unregister`) gained `groupTiersTold` and `viewMark` clears; step 19 (parked resume) gained `groupTiersTold` re-write and updated `viewMark` key order (`s2` before `s1`); step 20 (12-hour expiry) gained `groupTiersTold`, `registeredKeys`, and `viewMark` clears; `seen` gained `groupTiersTold` and `registeredKeys`.
- `test/delivery/session-rows/end-walk.test.ts`: drop cleared order gained the 6 newly cleared rows; 12-hour expiry cleared order gained those 6 plus `registeredKeys`.
- `test/delivery/session-rows/register-walk.test.ts`: `opened` gained `testCommandDenied`; `kept` became `[]`.
- `test/delivery/session-rows/tell-walk.test.ts`: updated test fixture's `end` from removed `{ left: "a test row" }` to `{ clears: true }`.

## Verification

- `pnpm run lint`: clean (`Checked 4754 files`, 0 errors).
- `pnpm run typecheck`: clean (`tsrs --fast --noEmit`, exit 0).
- Direct one-file vitest runs (`timeout 600 pnpm exec vitest run <file>` for all 97 files under `test/delivery/`, `test/harness/test-command-deny*.test.ts`, `test/harness/test-command-listing.test.ts`, `test/harness/stop-slow-wait.test.ts`, `test/harness/registration-owed.test.ts`, `test/harness/uncovered-edit*.test.ts`, `test/harness/subagent-leaving.test.ts`, `test/harness/stop-expired-registered.test.ts`, and `test/keys/key-format.test.ts`): **107/107 files passed, 0 failed**.
- `test/delivery/session-rows/option-reads.test.ts` (3/3), `test/delivery/session-rows/stored-as-given.test.ts` (4/4), `test/delivery/session-rows-bytes.test.ts` (1/1), `test/delivery/session-rows-bytes-hooks.test.ts` (1/1): passed unchanged.
- `git diff 060579a886 -- 'test/delivery/trace-*.test.ts'`: only added clears in `trace-end.test.ts` and `meta.get testCommandDenied` in the 4 `atStart: true` cases of `trace-register.test.ts`.

## After review `told-end` (coordinator, 2026-12-01)

Review `../../reviews/told-end.md` FAIL on `17f3f524f0`, B1 and N1.

- B1 measured the brief's sentence "one read of the slot at a session start, a write only when a deny is stored" against a session start with a deny stored, and found two reads of the row, a listing of the registered consumers and the write. The sentence was the coordinator's and was imprecise: the write of a per-session row always lists the registered consumers and reads the row (`writeSlot`, the one storage rule of every row, design decision 7), so a conditional clear of a stored value is the presence read and then that write, exactly as the clear of a `leaving` mark at every registration. The repair the review sketches (clear from the one read, with no listing) would be a second way to write a row, which drops no slot of a session that is gone and exists nowhere else. Decided: the code stays; the contract is restated in the design file and the wave brief (no deny stored: one read; a deny stored: that read and the row's ordinary write), and `test/delivery/session-rows/deny-reset-trace.test.ts` pins both sequences and that another session's deny is kept. How often: a session start of a session that was denied in its last run, with `testCommand.denyWhenCurrent` on, costs one more row read and one consumer listing inside a registration that already makes dozens of store calls.
- N1: the comment in `src/core/slow/stop-wait.ts` names the row's registration step in place of the deleted `forgetStopWait`.
