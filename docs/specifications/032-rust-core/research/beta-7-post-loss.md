# 032-501: two lost runners on one bound guest

**Keep A's 60 s source wait failed.** Two successive first reconnect delays
fit R7. The repair eventually passed. Neither a matching stable failure nor
a worse Rust outcome is established. No [D15](../spec.md#d15-which-differences-matter-2026-12-13)
exception covers this wait.

Static comparison, 2026-12-22. `GIT_NO_REPLACE_OBJECTS=1 git show <ref>:<path>`:
R7 `a9ea7ce8727c3d97bdfe4fe10ee7d2def1151515` (`rust/crates/squeal-*/src`),
stable `squeal--v0.1.812` at `ace84ed8f3eb094a23aca0bf28fb20aa36366dfe`
(`src`). Paths below omit those prefixes, with `engine/` meaning
`rust/crates/squeal-engine/src/` and likewise for the other crates.
No experiment. Times below are scenario seconds from the
[501 brief](../tasks/beta-7.md#501-bound-guest-lost-after-a-completed-edit)
and coordinator-relayed initial 433 observations, not an independent log read.

| Question | Finding |
| --- | --- |
| Did the daemon miss the edit? | **Inferred, R7:** no. It detected the new edit and first loss before the named wait. Completion without that wait is unknown. |
| Can 30 + 30 exceed the budget? | **Inferred, R7:** yes. Vitest gates discovery of node:test. The second wake was already 1.444 s after the wait ended. |
| Should the wait bypass backoff? | **Read in source code, both:** not for these source readers during incomplete planning. Waking a dormant stack and requesting a test run are different operations. |
| Regression? | **Inferred, both:** a scheduling difference with a plausible cost, not a measured difference in exit or latency. |

## What the timing distinguishes

**Inferred, R7.** Both guests were active and A had its mixed results at
11.181 before g1 was killed. Restoration at 86.201 did not itself create
work. No g1 wake before repair is not evidence that owed tests were lost.
A PreToolUse at 349.358 preceded restoring only `src/title.ts` at 349.405.
B restored `lib/util.mjs` at 349.449. A's `zz-status-a-023` at
350.032–350.043 already showed revision 3, unlisted, stale failure and
Vitest exit 255, before silent PostToolBatch at 350.449–350.462 and the
350.511–410.518 wait. Assuming ordinary pathless status, the sample reads
stores and probes heartbeat with a non-wait, non-refresh checkpoint. It is
not a run or a named refresh (`cli/status.rs:39–68`, `cli/status_wait/mod.rs:52–59`,
`daemon/registration/analysis/checkpoint.rs:33–48,258–272`).

- Repair to first g1 wake at 380.077: 30.672 s. Vitest sampled back at 380.917.
- `testFiles` then named node-test exit 255, unreachable since about 381.249.
  Even a first 30 s delay from there puts eligibility at 411.249, too late.
  Still unlisted at 410.107. The wait exited 3 with 11 unknown, no verdict.
  Second g1 wake at 411.962: 30.713 s from that `since`, 31.885 s after the first wake.
- node:test sampled back at 412.920. PASS saved at 413.111, 2.593 s after
  exit, reported once at 420.559. Both releases and stops clean. Driver
  exit 0 does not change the wait. This was not a last read missing an
  already saved pass.

## Where the clocks start

**Read in source code, R7.** The SSH pump records exit even while idle.
The channel retains the error and logs it. That is not `Lane::down`.
A session call checks stored loss. A failed invalidation flush or planning
reach can then take **that lane** down. Each runner has its own session,
failure count and retry time on one machine share. Normal starts check
that time on demand. Delays are 30/60/120/300/600 s, capped. A proven run
resets the count. One immediate reconnect for a qualifying dropped run
is not the planning path (`remote/connect/{pump.rs:162–184,channel.rs:124–143}`,
`remote/daemon_lane/runner.rs:109–159`, `remote/lane/{mod.rs:281–305,planning.rs:108–187,231–263,lifecycle.rs:76–146,235–272,attempt.rs:155–166,placement.rs:137–186}`).

**Read in source code, R7.** The scan takes Vitest first. It invalidates,
lists, reads environments and closures before advancing to node:test.
Under `whenLost: not-run`, structured `not-planned` stops that scan.
Without a flight, sibling flight or restart, [457](../tasks/beta-7.md#457-guest-loss-just-before-an-edit)
keeps the lanes, discards the incomplete scan and schedules reconciliation
in 1 s. That poll does not reset or bypass either clock. The scan can
therefore leave the dead node:test session untouched until Vitest recovers
(`engine/assembly/{config.rs:53–84,scan.rs:77–122,remote/discover.rs:100–165,drive.rs:63–69,277–296}`).

**Read in source code, stable.** The proxy marks a dead host gone. `reach`
checks it on use. Invalidation skips an already gone proxy, but detects a
loss during send. The same per-lane delay ladder applies from `down`, not
from guest death. Open composite members receive concurrent invalidations,
listings, environments and affected calls, so recognition can overlap.
But a source edit need not relist. A blocked file can await another
request or recovery. Eligibility after 30 s is not a scheduled wake
(`core/runner-host/proxy.ts:118–123,175–178`, `core/runner-host/remote/lane.ts:357,573–588,723–740,1453–1483,1577–1581`,
`core/daemon/{composite-gate.ts:113–133,composite-runner.ts:87–92,162–175}`,
`core/scheduler/{refinement.ts:152–211,235–255,outage-recovery.ts:15–30}`).

**Read in source code, both.** Loss marks the shared machine not awake.
A later reach can wake it. A second lane loss can clear awake again.
Stable coalesces overlapping reaches. Wake count alone cannot identify lanes.
SSH exit 255 is not provider `MachineGone`. Under [026 D20–21](../../026-tiered-and-cloud-execution/spec.md#d20-the-pool-router-binding-and-spill)
first successful connection binds the pool. This is neither initial spill
nor a lease wait (`remote/machine_share/{owner.rs:187–193,acquire.rs:120–155,205–218}`;
stable `core/runner-host/remote/machine-share.ts:647–678,951–958,998–1005`).

## What the wait can change

**Read in source code, R7.** A named wait can reconcile via `Refresh`.
[026 D14.5](../../026-tiered-and-cloud-execution/spec.md#d14-dormant-remote-start)
concerns dormant startup. `Wake` does nothing here. An incomplete scan with a problem
cannot give the synchronized listing required to decide a run request.
Even then, source readers get queue-only `MoveUp`, not `Run` or a stored
retry. `reach_now` can skip rest for an already down lane, not a session
still installed. R7 `squeal-engine/tests/assembly/remote/routing/backoff.rs:132–150`
calls it directly (`cli/status_wait/{mod.rs:105–139,196–273,ask.rs:73–145}`,
`daemon/registration/drive.rs:299–325,371–400`, `engine/assembly/{status.rs:95–104,groups.rs:6–61}`,
`remote/lane/lifecycle.rs:76–98`).

**Read in source code, stable.** Sync and promotion do not call `reachRemote`.
A qualifying test named by its own path can instead ask or join an outage-held
request via `requestRetries`, which does. This is not a blanket override for
`status --wait 60000 src/title.ts` (`cli/wait/named.ts:161–185,222–235`,
`cli/status-wait-ask-store.ts:46–53,87`, `core/daemon/daemon.ts:1271–1318`,
`core/scheduler/{scheduler.ts:1175–1188,runner-wake-rules.ts:497–513}`,
`core/runner-host/remote/lane.ts:346–354,1615–1617`).

## Smallest discriminating evidence

**Inferred, both.** Compare one stable case with the same binding and
completed mixed results before kill, restoration, source-only repairs,
hooks and wait offset. Keep the 60 s limit. Capture both lanes' transport
exit, first `down`/`since`, retry eligibility, provider wakes, listing,
current key, run, wait exit and delivery. A timely stable verdict would
expose a worse R7 outcome. An earlier no-verdict or stalled stable run
is not proof of the same mechanism. [R3](beta-7-package-r3.md),
[R4](beta-7-package-r4.md) and [R5](beta-7-package-r5.md) post cases did
not prove binding. [494](beta-7-ssh-comparison.md) dropped traffic before edits.

Provider timestamps and process samples do not reveal both internal
clock starts or the precise triggering calls. Overlapping `down` times
would rule out serial recognition. To isolate automatic completion,
the separate contrast is the same bound R7 repair with no named wait or
other active request through publication, observing the same key and one
delivery. Neither comparison was run here.
