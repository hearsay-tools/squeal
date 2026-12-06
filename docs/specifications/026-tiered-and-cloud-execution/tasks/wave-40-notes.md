# Wave 40 notes (row 026-108)

Worker W1 (slices S1 to S3). Base `2d464fe6de`; `src/` and `test/` at the wave's start (`6d3d286d16`) are identical to it (`git diff --stat 2d464fe6de 6d3d286d16 -- src test` is empty), so each reproduction ran on the base's code.

## S1. An ended machine is acquired again

**Reproduction.**

- `test/runner-host/remote/machine-share-gone.test.ts`, on a `command` (leased) and an `ssh` (unleased) share: reach, the lane loses it (`share.lost()`), the provider deleted the machine, so its wake throws. On the base code both "is dropped with its record, and the next reach acquires another" cases **failed**: after the failed wake `share.current()` was still the deleted machine, so every later reach would wake it again (`expected { id: 'command:m1', … } to be null`, and the same for `ssh:m3`). The two "kept when its wake fails for another reason" cases passed on the base and still pass: a wake failing with HTTP 502 keeps the machine.
- `test/runner-host/remote/lane-reach-now.test.ts`: within the backoff a lane answers the cached outage (`remote-unreachable`) and does not connect; there was no way for an explicit request to reach past it. All four cases **failed** on the base (`reachNow is not a function`).
- `test/daemon/remote-reach-now.test.ts`: `retry`, `run-all` and `run-group` reach the remote. With the base `daemon.ts` it **failed** (timed out waiting for the first reach).

**Fix.**

- `src/core/runner-host/remote/machine-gone.ts`: `MachineGone`, the typed error a provider's `wake` throws when it proved the machine gone. A leaf module, because providers extend it at load and `provider.ts` imports the providers' registry (an `extends` there would meet the import cycle).
- Agent37's `goneError` is a `MachineGone` now (its `release` checks `instanceof` instead of comparing the message); Proxmox's `ProxmoxGoneError` extends `MachineGone`.
- `machine-share.ts` `reachOnce`: a wake rejected with `MachineGone` while the machine is still the share's drops it (`dropGone`): the machine, `awake`, the disk verdict and the idle timer cleared, the lease dropped, the shared SSH connection closed, its registry record forgotten by `(provider, id)`. The reach still rejects; the next reach finds no machine and acquires (the claimed record is gone, so the provider makes another). A wake that fails for another reason keeps the machine, as before.
- `lane.ts` `RemoteLaneRunner.reachNow()`: a lane down after a loss or a refusal connects now, past its backoff. Left alone: a lane that never connected (dormant, lazy), a closed one, a ready, connecting or asleep one, and one waiting for a slow disk's recheck (that recheck has its own time, row 026-59). The loss policy is unchanged: under `not-run` a run waits for that connect, and when it fails the files stay not run, nothing here.
- `DaemonRemote.reachNow?()` (optional: stand-in remotes have no lanes): `poolRemote` calls it on each of its own lanes, the pool router on its bound pool's remote. `RunnerAssembly.reachRemote()` calls it. `daemon.ts` calls `reachRemote()` on `squeal retry` (`requestRetries`), `squeal run --all` (`requestFullSuite`), `squeal run <group>` (`requestGroup`) and a commit daemon's ask or wake (`commitAsk`, the proof's path). A status read (`sync`) and a named wait's promotion do not.

**Tests.** `machine-share-gone.test.ts` (4), `lane-reach-now.test.ts` (4: not-run reconnected, not-run failing again, local, untouched lanes), `daemon-lane-reach-now.test.ts` (1: `createDaemonRemote` over a `command` machine), `test/daemon/remote-reach-now.test.ts` (1: the daemon's requests); `agent37.test.ts` and `proxmox-machine.test.ts` assert the typed error.

**Decisions the spec did not settle.**

1. The gone wake drops the machine and rejects; the acquire waits for the next reach (the brief's wording) rather than acquiring in the same reach. With `reachNow`, the next explicit request reaches it at once; an ordinary edit after the backoff.
2. The registry record of a gone machine is forgotten outright, not marked: the provider proved it no longer exists, so no worktree can use it.
3. Which requests count as explicit: `retry`, `run --all`, `run <group>` (with or without paths) and a commit daemon's ask or wake. A named wait (`status --wait`) does not reach past the backoff; S3 makes it return instead.
4. `commitAsk`'s reach is covered by reading the code only: no test drives a commit daemon with a lost remote.

## S2. A new daemon recovers its predecessor's outage

**Reproduction.** `test/scheduler/restart-outage-recovery.test.ts`: a first daemon (scheduler over the catch-up fixture's store) loses the remote under `whenLost: "not-run"` during A's and D's runs (both UNKNOWN, `remote-lost`), C is not run for a reason no recovery heals (`lane-closed`), and a retry request is stored for A. The daemon ends; a successor starts on the same store, lookup-only.

- On the base, the successor's start already takes the stored request: A runs, the request ends (`passed` with the remote back, `unknown` when A's run is lost again). The request part of the slice needed no code; the test pins it.
- D stays UNKNOWN, and the recovery the first ready connect would call (`requeueUnknown(healsOnRecovery)`) **returned 0 on the base** (`expected +0 to be 1`; with the remote still lost at the start, `expected 1 to be 2`): a ledger learns a not-run reason only from its own `markUnknown`, so a predecessor's outage is invisible to it.
- The lane never calls `onRecovered` at its first connect (`hadOutage` starts false), so nothing would have called that recovery anyway. `test/runner-host/remote/lane-outage-before.test.ts` **failed on the base** lane (`recovered` 0).
- A recovery asked while the scheduler's start is in flight returned 0 and was dropped (`requeueUnknown` needs the start's context). "takes a recovery asked before its start settled" **failed on the base** scheduler (D not current).

**Fix.**

- `src/core/scheduler/stored-outages.ts` `storedOutages`: the files a predecessor's outage left UNKNOWN, as status attributes the reason (`unknownReasons`): the stored state is UNKNOWN and the unknown-run record of that summary carries a not-run reason `match` accepts (the complete `unknownRuns` table, never the 256-file sample). Only a file this ledger never marked, keyed, with no result at its key, not queued, running or blocked. `outage-recovery.ts` settles them again with the ledger's own matches; the pending requests are then taken as before.
- `lane.ts` option `outageBefore`: read at the lane's first ready connect; true makes that connect call `onRecovered` too. Later ready connects do not read it.
- `daemon/runner-assembly/remote.ts`: `outageBefore` reads, once per daemon, whether the store holds an unknown-run record whose stored not-run reason `healsOnRecovery`. `onRecovered` asks the scheduler's recovery; when the daemon has made no scheduler yet, it asks again each second, at most 300 times, until the exit.
- `Scheduler.requeueUnknown` asked before the start settled is kept and taken at the start's end.

**Tests.** `restart-outage-recovery.test.ts` (3), `lane-outage-before.test.ts` (3), `test/daemon/runner-assembly/remote-outage-before.test.ts` (3). `lane-fixture.ts` passes `outageBefore` through (one additive option).

**Decisions the spec did not settle.**

1. Which stored files a successor recovers: those status names UNKNOWN with a healing outage reason (the summary and its unknown-run record agree). A file whose state is UNKNOWN for another reason, or whose record is older than its state, stays.
2. The predecessor check runs once per daemon, at the first lane's first ready connect, not at each lane's: a later pass's lane would otherwise ask the scheduler for a recovery each time, since unknown-run records outlive the state they explain.
3. A recovery asked before the daemon made its scheduler waits up to 300 s (one ask per second) for it. The number is a bound, not a measured value.
4. Not in this slice: the daemon test the brief names end to end (seeded store, real daemon, remote ready). The three pieces are pinned separately: the store read, the lane's first-connect call, and the scheduler's recovery after a restart.

## S3. A wait nothing can answer ends, and the skill names the retry

**Reproduction.** `test/cli/remote-lost-idle-wait.test.ts` covers a named wait on a file that a recorded remote outage left UNKNOWN, with its run asked and stored. In every case no daemon acts on the request.

- **#343 fixture, failed on the base.** The remote summary is `unreachable`. The wait waited to its deadline because it was waiting for the daemon to ask the remote once more.
- **#351 fixture, failed on the base.** The remote summary is `awake`. The predecessor tried the request once, long before this wait. Since this wait's ask came after that try, the wait waited to its deadline.
- **Passed on the base, kept as guards.** A remote whose summary is `connecting` keeps the wait open until its timeout. A daemon that stamps the request within the ack window makes the wait end with the existing "asked the remote once more" text.

**Fix.**

- `src/cli/status-wait-ask.ts`: an asked run that an outage holds and that the daemon has not tried no longer holds the wait once it goes idle, which needs both of these:
  - the daemon had `OUTAGE_ACK_MS` (5 s) after this wait's ask to act;
  - the remote summary does not show a connect in flight (state `connecting`).
  The holding run is marked `HeldRun.idle`. The file stays UNKNOWN: no PASS or FAIL is stored or shown for it.
- `src/cli/status-wait-ask-lines.ts`: the end line says that the daemon has not acted on this wait's request and nothing is reaching the remote now. It follows the Remote line's blocker and its `squeal retry <file>` command. The multi-run line uses it when every held run is tried or idle.
- `NamedWaitOptions.outageAckMs` (tests only) and the `WaitAsks` constructor's `ackMs` set the window.
- **Skill step 7, four harness copies** (claude-code, antigravity, codex-runtime, pi). New line: a file that a lost remote left unknown (`unreachable`, `whenLost "not-run"`) is not a hand run; the remote has no answer, not the test; `squeal retry <file>` reaches it again. The skill size budget in `test/harness/skill.test.ts` goes from 7,250 to 7,400, because the skill is 7,391 characters now.

**Tests.**

- `remote-lost-idle-wait.test.ts` (4).
- `test/harness/skill-remote-lost.test.ts` (4): one per harness copy, pinning the line and its place in step 7.

**Not edited: the Codex seed** (`plugins/codex/seed/skills/squeal/SKILL.md`).

- The seed is runtime 0.1.368, frozen and hash-pinned in `seed/runtime.json`.
- That runtime has no remote support, so its users never meet this case.
- Editing the seed would break the pin.
- The brief listed the seed among the copies; that is a brief defect, reported to the coordinator.

**Decisions the spec did not settle.**

1. **How a wait tells a daemon that will not act from one that is about to.** The daemon gets an ack window of 5 s after the wait's ask; a CONNECTING summary means a connect is in flight. The 5 s is a bound, not a measured value.
   - With S1, a daemon that acts on the request does one of three things within that time: queues the file (the wait sees it pending), holds the scheduler lock, or stamps `outageTriedAt`.
2. **The lane does not write a status at the start of a connect.** The summary shows `connecting` only where the lane already reports it.
   - A new status line there would change the exact status sequences that the sibling row 026-107's lane tests pin.
3. **The wait's outcome stays `settled`, not a new outcome.** The file's state is UNKNOWN with its reason, and the end line says why the wait ended early.

## After S3: two checks Squeal's run found

- `test/scheduler/untracked-promises.test.ts` (row 011-352) failed on S2's `void this.requeueUnknown().catch` in `#takeOwedRecoveries`. That was work the scheduler's wake loop did not count. Commit `52581bc1e7` routes it through `#wakes.track`, as the scheduler's other background work does.
- `plugins/codex-runtime/runtime.json` pins the sha256 of each runtime file, so S3's edit to the codex-runtime skill failed its manifest checks (`runtime-release/limits`, and "its manifest as the build writes it"). Commit `28ac7e9d04` sets that one hash to the copy's own.
- **Left for the coordinator's build.** The bundles under `plugins/*` drift from the changed `src/`. The "has the bundles exactly as `npm run build:plugin` produces them" tests for codex-runtime, pi and opencode fail until `pnpm run build`, which this worker may not run.

## S4. Recovery is bounded and never stalls the daemon

Worker W2. Reproductions ran on the base's code in a detached worktree at `2d464fe6de` (its `node_modules` linked, `node_modules/.bin/vitest` called directly).

**Reproduction.** `test/scheduler/recovery-held.test.ts`, over the `remote-lost-request` setup: every file blocked by the lost remote under `whenLost: "not-run"`, a run of A asked and stored, then the remote back and the lane's recovery (`requeueUnknown(healsOnRecovery)`) asked.

- **Held planning, failed on the base.** The recovery's first planning call waits on a deferred promise. A status read (`Scheduler.readers`, what `squeal status` and a named wait's sync ask) did not answer within 2 s (`expected 'late' not to be 'late'`): the recovery's runner retry ran under the scheduler's lock through `afterRunnerWork`, each call bounded alone at `runnerPartBoundMs` (666 s with the default 600 s run timeout). An edit's batch waits on the same lock. The store's heartbeat write is not under that lock; the test pins it, it passed on the base.
- **Abandoned retry, failed on the base.** With a 1 s bound and the call held, the recovery ended at the bound, but the files were blocked again with `runner environment failed: no answer within 1 s; the call was abandoned`, a reason with no not-run cause: `healsOnRecovery` no longer matched, so no later recovery or request would ask for them again, and the asked run stayed pending for good.
- **Calls that add up, failed on the base.** Each planning call answers after 600 ms against a 1 s bound: no call passes it, and the retry took 2.4 s (`expected 2406 to be less than 2000`). With closures for every blocked file, a slow remote's retry grows with the file count.
- Not reproduced: the heartbeat silence of #341 (31 s) and #352 (58 s). The heartbeat has its own timer and takes no scheduler lock; nothing here shows what delayed it. This slice removes the lock wait that held status, edits and waits behind the recovery.

**Fix.** Both: the lock and the bound.

- `outage-recovery.ts`: the recovery's runner work is `unlocked`, and its calls share one bound (`runnerPartBound(context, { whole: true })`). A retry abandoned at that bound returns nothing to store: its blocked files keep their outage reason and stay UNKNOWN; `tryRunner` notes the abandoned call; the still-held requests are stamped tried, as after any recovery that asked.
- `request-intake.ts` `#unlocked`: for a `whenPending` rule marked `unlocked`, the runner is asked in the runner work's turn without the lock (`IntakeHost.runnerWorkTurn`), then the keying and the stage take the lock, as `#perTry` takes them. An install awaited by then drops what the runner said.
- `runner-work.ts` `RunnerWork.inTurn`: a task run in the runner work's order without the lock; while it runs it counts in `size`, so no tier is selected meanwhile, as before when it held the lock.
- `runner-work-bound.ts`: `RunnerPartBound` option `whole` (one wake for every call, stated at the first; `end()` drops it) and getter `abandoned`. `fetchRunnerRetry` takes the caller's bound as an optional fourth argument.
- `run --all`'s runner retry (`checkpoint-requests.ts`) is unchanged: still under the lock, bounded per call.

**Tests.** `recovery-held.test.ts` (3). `request-intake-probe.ts` implements the new host member.

**Decisions the spec did not settle.**

1. The whole bound reuses the runner-part bound's value (`runnerPartMs`, or the run timeout plus 66 s): no new config key. 666 s by default is long, but it no longer holds status, edits or waits, only the runner work queued behind it.
2. An abandoned recovery keeps the outage reason it found, though the lane says ready: nothing new is known of those files. The abandoned call is a note in status. The other choice, a new not-run reason for "the remote answered too slowly", would add a reason kind.
3. A recovery's closures are read before a batch that applies meanwhile. Its keying and stage run under the lock after that batch, and the batch's refinement is queued behind the recovery, so it reads the changed files' closures again. Not pinned by a test with a concurrent edit beyond the "an edit's pass is taken meanwhile" step.
4. Whether `run --all`'s runner retry should leave the lock too: left as it was, out of this slice.

## S5. `squeal start` names an older daemon with a late heartbeat

**Reproduction.** `test/daemon/start-older-late.test.ts`, beside `start-answered.test.ts`: a stand-in daemon answers its ping as Squeal 0.1.1, its store record's heartbeat 30 s old.

- **Failed on the base.** The first line was `Squeal daemon answered for <root>` alone (row 011-295 already kept it from saying alive). Neither the older version nor the command that replaces it was named; the status below says the heartbeat is late and to start one "once it has exited", which does not say to stop the old one.
- **Passed on the base, kept as guards.** A daemon of this version with a late heartbeat still reads `answered` with nothing added. An older daemon whose heartbeat is on time still reads `alive`. In every case `start` sends the daemon only ping and resume and spawns nothing.
- Not reproduced: #352's literal `Squeal daemon alive` beside a late heartbeat. `startedWord` says alive only while the status it read calls the daemon alive; a heartbeat late a moment after that read is the likeliest reading, not shown.

**Fix.** `src/cli/start-older.ts` `olderLateText`: when the daemon that answered runs an older Squeal than this CLI (its store record's version) and status calls its heartbeat late, the first line gains `: it runs Squeal <old>, older than this CLI (<new>), and its heartbeat is late: <detail>; to replace it, run \`<command> stop && <command> start\``. `start.ts` calls it for an `alive` result only (four lines). `ensure.ts` untouched.

**Tests.** `start-older-late.test.ts` (3).

**Decisions the spec did not settle.**

1. No replacement: the brief's rule. The exit code stays 0, since a daemon answered.
2. The version is the store record's, read after the status. The ping's version would need `ensureDaemonProcess` to return it, a change in `ensure.ts`.
3. An older daemon on time is not mentioned. A hook replaces an older daemon at the next turn (C9); only a stalled one keeps serving.

## R1. Unlocked recovery binds no pre-edit walk to a post-edit key (review 0.1.761, B1)

Repair wave 40.5, worker on the candidate branch. Reproductions ran with `src/` as at `dcaa4d19ff` (the changed `src/` files checked out from it, the test files new).

**Reproduction.** `test/scheduler/recovery-fresh-walks.test.ts`, over `lostThenBack` (moved, unchanged, from `recovery-held.test.ts` to `test/scheduler/recovery-fixture.ts`; the fixture can now answer closures with each walked file's imports and real sha1, hold one closure's answer once read, and hold `invalidate`).

- **Failed on `dcaa4d19ff`.** The recovery reads A's closure (`A -> src/a.ts`) and its answer is held. Meanwhile `src/new.ts` appears, A imports it, and `s.edit("watch", A)` reconciles the edit. With the answer released and the edit's refinement held at `invalidate`, `readImportGraph(...).walk(A)` at the key the edit set held the pre-edit walk (`test/a.test.ts -> src/a.ts`), as the review found. B's walk, which nothing changed underneath, is stored (guard against dropping every walk). After the refinement is released, A's walk names `src/new.ts` and A is current.
- **Passed on `dcaa4d19ff`, kept as a guard.** The same with only `src/new.ts` edited while the recovery's answer (which already names it) is held: the walk is dropped and the edit's refinement reads A again.

**Fix.** The existing rule, `bindWalks` (`fresh-walks.ts`), as `applyRunnerPart` applies it.

- `request-intake.ts` `#unlocked`: in the runner work's turn, before the runner is asked, `Ledger.refineChanges` collects the paths each reconciled revision changes, as a refinement's runner phase and the import re-walk do; under the lock they are read and cleared, and passed to the stage. Runner calls stay outside the lock, the aggregate bound is unchanged.
- `Recovery.store(ledger, changedMeanwhile)` returns the test files whose walk it did not store; the intake hands them to `IntakeHost.carry` after the stage commits, and `RunnerWork.carry` puts them in the set the next refinement resolves again (`#carried`).
- `revision.ts` `storeRunnerRetry(..., only?, changedMeanwhile = ∅)`: `bindWalks` over the retry's closures and environments; only the fresh walks are recorded (`storeClosures`, `recordImportGraph`); returns `stale`. Closures are still keyed as before (as `applyRunnerPart` keys a stale closure: the newest the runner gave). `run --all`'s retry (`checkpoint-requests.ts`) runs under the lock throughout, so its set is empty and nothing changes there.

**Decisions the spec did not settle.**

1. A stale walk is dropped, not refetched: the revision that changed its files queues a refinement behind the recovery, which reads them again (the brief's "drop ... A file whose walk was dropped stays queued for the edit's own refinement").
2. The carry is kept for parity with `applyRunnerPart`, though no test shows it needed: the edit's refinement already finds the file through the reverse index, which by then holds the recovery's keyed closure (removing the carry leaves both tests passing).

## R2. A wait ends early only when nothing works on its request (review 0.1.761, B2)

**Reproduction.** `test/scheduler/recovery-wait.test.ts`, over the R1 fixture: a 15 s `waitForNamed` on A, its ask told to the scheduler's `requestRetries` without awaiting it (the daemon's `retry` is a `send`), the production window (`OUTAGE_ACK_MS`, 5 s).

- **Failed on `dcaa4d19ff`, three cases.** Each wait ended `settled` at 5,006 to 5,045 ms, before the 5.5 s check:
  - a lane recovery whose planning is held, summary `awake` (the review's case);
  - no lane recovery, the wait's own request whose planning waits, summary `unreachable` (a lane connecting beside an unreachable sibling: the summary names the sibling);
  - the wait's request queued behind an edit's refinement held at `invalidate` (a busy scheduler).
- **Passed on `dcaa4d19ff`, kept as guards.**
  - A long tier: A's run held for 5.5 s; the wait reads A pending.
  - (Added after the fix.) Remote still lost: the request's attempt is refused, and the wait ends UNKNOWN before its deadline with "asked the remote once more ... still lost" and `` `squeal retry test/a.test.ts` ``.
- After release, each wait ends with A current and no pending request.

**Fix.** The daemon records where it knows the fact. The wait reads it.

- `src/core/retry/outage-work.ts` `OutageWork.track`: the scheduler wraps `requeueUnknown` (a lane's recovery, S2's owed ones too) and `requestRetries` (a `squeal retry`, a wait's ask) in it. From the request's acceptance, through its turn behind runner work, its connect and its planning, to its end, the meta row `outage-work:<worktreeId>` reads `{ since }`. When the last piece in flight ends, it reads `{ since, until }`. A write the store refuses is a background note and never fails the work.
- `status-wait-ask.ts` `quiet()`: a held run is idle only when all three hold: the ack window has passed, the summary shows no connect, and the record shows no work in flight (`outageWorkInFlight`). The window still bounds a daemon that never acknowledges: no daemon, or one that does not take the request. It no longer declares live work absent.
- `WORKTREE_META_ROWS.outageWork` (store.ts): the row goes with its worktree.

**Tests.**
- `recovery-wait.test.ts` (5).
- `test/retry/outage-work.test.ts` (4): nested work, a throw, a refused write, an unparsable row.
- `remote-lost-idle-wait.test.ts` gains one case: a record in flight holds the wait to its timeout, and once ended the wait ends idle. Its four S3 cases pass unchanged.

**Decisions the spec did not settle.**

1. **The record is per worktree, not per request.** `requestRetries` takes every stored request, so the daemon cannot say which one it is working on. A non-outage `squeal retry` in flight therefore also keeps an outage wait open. The cost is a wait that lasts as long as that retry: short, since the retry ends.
2. **A daemon that dies in flight leaves `until` absent.** A wait then holds to its deadline unless the daemon's absence ends it first. The successor's next retry or recovery writes the record again. No write at start was added.
3. **A lane's reconnect on its own backoff, with no request in flight, is not recorded.** The wait's ask always starts a request when a daemon serves, and S1's `reachRemote` on that request covers the connect. `lane.ts` still writes no status at a connect's start, and `summary.ts` still ranks an unreachable sibling above a connecting lane. Neither was changed; the fix does not depend on them.
4. **Two meta writes per retry or recovery.** The writes are outside the scheduler lock, as the heartbeat's are. `test/harness/work-per-call.test.ts` passes.

## R3. The in-flight record names its daemon (review 0.1.762, B2-R2)

**Reproduction.** `test/scheduler/recovery-handover.test.ts`, the review's `handover.test.ts` ported to the repository's layout. The predecessor is `test/scheduler/recovery-predecessor.ts`, forked under tsx (no build): it registers itself on the worktree with a start token, runs a real scheduler from source over the shared store, answers the environment and refuses all other planning with the outage. Over `lostThenBack()`, with the setup scheduler closed and its heartbeat stopped:

- a 15 s `waitForNamed` on A tells the predecessor's `requestRetries` once; that request's planning is held; the record reads in flight;
- the predecessor is SIGKILLed and reaped;
- a real successor (`catchUpSide`, token `successor`) answers the environment once, then refuses all planning; it reaches `quiet()` with no run; the summary reads `unreachable`; the predecessor's record still has no `until`.
- **Failed on `709e9c07e6`:** the open wait ended `timeout` at its 15 s deadline (Node 26).
- After the fix, it ends `settled` before 10 s with A UNKNOWN and `` `squeal retry test/a.test.ts` ``; the fresh wait told to the successor (the control) settles under 5 s.

**Fix.** `src/core/retry/outage-work.ts`: `OutageWorkRecord.by`, the incarnation (`daemonIncarnation`) of the daemon whose scheduler wrote it; `OutageWork` takes it as a fifth constructor argument and the scheduler passes `SchedulerOptions.incarnation`. `outageWorkInFlight(record, serving)` counts a record only while `until` is absent and its writer is `serving`, the daemon registered on the worktree; a record with no writer counts as R2's. `status-wait-ask.ts` `quiet()` reads `serving` from the worktree's daemon record, as `rekeyed-moves.ts` trusts its moves. The count of overlapping work and the 5 s window are unchanged; no expiry was added.

**Tests.**
- `recovery-handover.test.ts` (1): the reproduction and the fresh-wait control.
- `test/retry/outage-work.test.ts` (6): two new cases, a named record in flight only for its writer, and a record with no writer in flight for any.
- `remote-lost-idle-wait.test.ts` (6): one new case, a record by the serving daemon holds the wait, one by another incarnation does not.
- `catch-up-fixture.ts`: `CatchUpOptions.token`, which gives the registered daemon a token and the scheduler its incarnation. Absent, both stay as before.
- `recovery-wait.test.ts` (5) and the R2 case of `remote-lost-idle-wait.test.ts` pass unchanged: their schedulers have no incarnation, as R2's.

**Decisions the spec did not settle.**

1. **"Serving" is the worktree's registered daemon record**, read when the wait decides, not a ping. A daemon replaced by a successor stops counting at once, also if it is still finishing; it no longer serves the worktree, and the successor's own work writes the record again.
2. **No registered daemon, or one without a start token, and a named record:** not in flight. A record with no writer (no daemon, a scheduler in tests) counts as before.
3. **No write at the successor's start.** The record of a dead predecessor stays as it was; the reader qualifies it. A successor's next retry or recovery overwrites it with its own name.

## Benchmark (coordinator, 2026-12-06)

`bench/boat-run.sh --ref squeal--v0.1.759 --ref dcaa4d19ff --cells @scheduler`: one boat.dev sandbox (AMD EPYC, 4 vCPU), three runs of each cell per version, alternated. The candidate is the round-1 candidate `dcaa4d19ff` (S1 to S5, labelled 0.1.761 there; not the released 0.1.761 of row 023-108). Results: `bench/results/2026-12-06-0.1.759-vs-0.1.761-cand-026-108-default-AMD-EPYC/`.

Correctness PASS in every cell. Cell scores, 0.1.759 then the candidate: ref 93 / 93 (-1, noise), size-l 76 / 78 (+2, noise), wt-3 83 / 85 (+3, noise), load-50 89 / 91 (+2, noise). No cell dropped 15 points or more, so nothing goes to the human. R1 and R2 (the repair) add one freshness check under the lock and one store row write per retry or recovery; they were not benchmarked.
