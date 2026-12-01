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

## Benchmark, `@hooks` pair (process step 6c; coordinator, 2026-12-01)

`bench/boat-run.sh --ref 060579a886 --ref . --cells @hooks` on one boat.dev sandbox (4 vCPU): the three walks (labelled 0.1.715) against this row as first built (`17f3f524f0`, under the provisional label 0.1.720), three runs per cell and version, cells alternated. Results: `bench/results/2026-12-01-0.1.715-vs-0.1.720-default-AMD-EPYC/`.

Correctness: PASS in all 18 runs.

| Cell | Score, base to candidate (range of three runs) | The tool's reading |
|---|---|---|
| ref (1 worktree) | 82 (75 to 89) to 85 (84 to 87) | +3, noise |
| wt-3 (3 worktrees) | 83 (77 to 89) to 87 (82 to 94) | +4, noise |
| stress (6 worktrees, full load) | 72 (66 to 78) to 69 (68 to 71) | -3, noise |

What this row adds is at a session's start (one read) and end (the added clears), so the two numbers to look at:

| Cell | Hook at session start, slowest, base to candidate | Hook before each tool call, median per run |
|---|---|---|
| ref | 155 ms (144 to 167) to 256 ms (150 to 311) | 35, 46, 53 against 36, 45, 36 ms |
| wt-3 | 321 ms (115 to 565) to 162 ms (146 to 185) | 56, 56, 40 against 37, 35, 39 ms |
| stress | 232 ms (184 to 272) to 237 ms (178 to 333) | 87, 89, 92 against 83, 93, 104 ms |

Read plainly, and corrected after the reviewer's addendum (`../../reviews/told-end.md`): the scores and the medians show no change, and the slowest session start moved up in one cell and down in another by more than the row could cost (one row read is well under a millisecond). But the full-load cell is worse for this row in its tails and its lock holds, in all three runs:

| `stress`, per run | The walks (base) | This row |
|---|---|---|
| Hook before each tool call, slowest 5% | 215, 163, 170 ms | 514, 313, 237 ms |
| Hook before each tool call, slowest 1% | 299, 192, 299 ms | 965, 593, 485 ms |
| Hook after each batch of tool calls, slowest 5% | 247, 208, 246 ms | 867, 324, 277 ms |
| Store writes that held the lock over 250 ms | 15, 2, 7 | 43, 22, 14 |
| Longest logged lock hold | 629 ms mean (344 to 927) | 1319 ms mean (1004 to 1907) |
| Logged lock holds, total | 2.8 s mean (0.6 to 5.1) | 14 s mean (5.5 to 25) |

Beside the other pairs of this piece: over 15 earlier runs of that cell (main at 0.1.710, the per-session rows, the walks) the slowest 5% of the hook before a tool call read 161 to 252 ms with one run at 539, and the lock holds over 250 ms 2 to 17. Two of this row's three runs are outside all of that. It is a large difference on three runs, in the one cell that has six worktrees on one store at full load; it is not confirmed, and its cause is not known. The row adds no call on the path of the two hooks that read slower; it adds statements to the transaction that ends a session (79 against 69 in the hook's count, more in the daemon's own drops) and so holds the store's write lock a little longer each time a session ends, which is where a cause would be looked for first. The score moved by 3 points, far from the 15 that call for a second pair (`docs/process.md` step 6c); a second pair of that cell ran all the same, and it is recorded below. The benchmark has no number for the hook at a session's end; `test/harness/work-per-call.test.ts` counts it: 79 statements against 69.

The open observation of the pair before (`tasks/005-137/notes.md`): the store process's peak memory in `wt-3` read 258, 226 and 223 MiB for the walks against 212, 212 and 210 MiB for the build before them. Here the walks build is the base and reads 224, 200 and 231 MiB, and this row 199, 210 and 233 MiB. The walks build's own range now spans 200 to 258 MiB over six runs on two sandboxes, so the earlier difference does not hold as a step.

## After the rebase onto 0.1.729 (coordinator, 2026-12-01)

Other lanes landed between this row's review and its turn. Three adjustments, in the commit `fix(005-138): after the rebase onto 0.1.729`:

- `editsToPark` stays in `edits.ts`. Step 6 deleted it as unused; `test/delivery/own-count-held.test.ts`, landed in 0.1.727 by another lane, reads it.
- `test/harness/work-per-call.test.ts`: the committed limits rise by the measured excess, session start 187 to 188 statements (the read of the deny's row) and session end 69 to 79 (the six rows no end cleared before), with a comment naming this row. The worker's run of this row did not include that file; Squeal's background run and a direct run both showed it.
- `status.md`: this row's line joins the lines the other lanes added.

## The second pair of the full-load cell (coordinator, 2026-12-01)

`bench/boat-run.sh --ref 1ae4b850c9 --ref . --cells stress`: main at 0.1.729 (the walks, as landed) against this row rebased on it (labelled 0.1.733), three runs each on one sandbox. Results: `bench/results/2026-12-01-0.1.729-vs-0.1.733-default-AMD-EPYC/`. This sandbox was about half as fast as the first (SHA-256 1,370 against 2,560 MiB/s; 21 minutes a run against 15), so its numbers compare inside the pair and not with the first pair's.

Correctness: PASS in all 6 runs. Score 59 (57 to 60) to 61 (60 to 62).

| `stress`, per run | Main at 0.1.729 | This row |
|---|---|---|
| Hook before each tool call, median | 182, 198, 187 ms | 173, 183, 192 ms |
| Hook before each tool call, slowest 5% | 322, 356, 351 ms | 327, 328, 324 ms |
| Hook before each tool call, slowest 1% | 371, 436, 392 ms | 415, 392, 433 ms |
| Hook after each batch of tool calls, slowest 5% | 446, 490, 471 ms | 402, 439, 474 ms |
| Store writes that held the lock over 250 ms | 12, 8, 15 | 11, 12, 8 |
| Longest logged lock hold | 794 ms mean (745 to 834) | 721 ms mean (618 to 896) |
| Logged lock holds, total | 5.5 s mean (4.1 to 7.3) | 4.6 s mean (3.7 to 5.5) |

The difference of the first pair did not come back: the row reads level with main on every one of those numbers. Two facts fit that. The benchmark's session runs one session start per worktree and no session end (`bench/session.mjs`), so of what this row adds only one row read at each of six session starts runs inside the measured phase; and the first pair's two slow runs of this row were its first two of the cell, with the third already near the base. So the first pair's gap is read as spread between runs of a saturated machine. What the benchmark does not measure stays open: the cost of the added clears where sessions end often, on a store many worktrees share.

