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
