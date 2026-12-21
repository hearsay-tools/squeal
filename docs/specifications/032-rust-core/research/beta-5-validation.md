# Beta.5: what the published package proved and what it did not

On 2026-12-20 the operator requested publication before checks completed. The
opt-in tag `squeal--v0.2.0-beta.5` points to `e56310278255`, not any of the
later repairs. Compared with `121af592d029` it changes only the root package
version and `install.sh` version stamp. The stable plugins stayed at `0.1.812`.

## Packaged test

All four builds passed (`50681153032`); the eight published archives and
metadata files matched the staged digests. Documentation drift passed
(`50681906483`). In an isolated Linux x64 sandbox the tagged installer used
the published Linux x64 assets. The test ran `squeal start`, added a task-only
environment variable, registered Antigravity, then edited one Vitest test to
fail intentionally. The on-demand remote used the runner protocol through a
local shell standing in for SSH, not a network connection.

With 2,906 files the cold run stored the failure at revision 1 after 143.6 s,
before any status invocation or manual run. The first PreInvocation delivered
it in 0.4 s. The named test wait returned `current`, `fail`, exit 1 in 470 ms.
That proves delivery for one named file, not completion for all readers of a
source edit.

## Multi-file counterexample

The [paired run](../../../../bench/results/2026-12-20-ts-5ccbbc7cc169-vs-rust-121af592d029-default-AMD-EPYC/scorecard.md)
compared stable TypeScript against the Rust candidate, not the stamped tag.
The default-profile `@hooks` run stopped after the first `ref` pair. TypeScript
passed. Rust delivered notifications but returned 10 incomplete verdicts in
24 steps. A `core.ts` edit returned exit 3 with 4 current and 496 stale files.
This was not a false pass. Neither `wt-3` nor `stress` ran; no speed conclusion
is justified. The release page warns users to keep testing isolated.

The [pre-change control](../../../../bench/results/2026-12-20-ts-5ccbbc7cc169-vs-rust-5ccbbc7cc169-default-AMD-EPYC/scorecard.md)
ran both arms at `5ccbbc7cc169` on another CPU class. Rust failed the same
steps (3, 4, 5, 7, 10, 12, 15, 18, 19, 23). The TypeScript leg completed
without incorrect verdicts. The scorecard marks the pair incomplete because
the Rust leg failed. The defect thus predates the beta.5 changes. The session
logs show the CLI output; the Rust daemon logs do not survive cell teardown.

## CI and repair boundary

- Release CI `50681158177` failed. It checked the still-stable marketplace
  bundles against the prerelease stamp. Failures included version and package
  assertions, shipped hooks, a container runner listing no file and duplicate
  installer fixture packaging. Do not count this as a green CI run.
- R1 (`121af592d029`) and R2 (`1e069df9e27d`) have separate [first](../reviews/beta-5-fixes-r1.md)
  and [second](../reviews/beta-5-fixes-r2.md) reviews. R2 fixed the synthetic
  successor version. Its Node CI `50682339807` passed, but Rust `50682340007`
  and parity `50682339933` failed. A disappeared engine produced the wrong
  refusal; a large-walk projection encountered `WouldBlock`.
- `768935c3ae` restores the checked-open conflict. `d2f908b9c4` waits for
  baseline settlement and takes the cut after installing the synthetic walk;
  the guard still has to reject a changed tail. The original race was not
  independently reproduced. On this tree the isolated large-walk test passed
  ten times each with Node 26.13.0 and 22.19.0 as primary and the other as peer.
  The three checked-open tests passed, as did `daemon_service` (154 passed,
  12 ignored), daemon Clippy with warnings denied and `cargo fmt --check`.
  These checks do not validate the multi-file wait or change the shipped tag.

## Why R3 is not a release candidate

The native engine can keep readers in its in-memory edit catch-up queue
without writing `queued` in the store. A source wait saw stale rows, nothing
to wait for, and returned exit 3. Adding just the Vitest reproducer to
`82d2b842e8` left 8 of 9 and 8 of 62 readers current. R3 (`5b05b619bff4`)
checked live phases against the stored keys and revision. Both cases passed.

But [R3 review](../reviews/beta-5-fixes-r3.md) found that moving readers
through a run request could start work outside its group's moment. In a
sandbox, after an edit, plain status left a manual node:test reader alone.
The R3 source wait wrote the reader's execution marker and passed in 309 ms.
That regression was in **unreleased R3**, not the published beta.5.

`04bcab9734` replaces both source-reader requests with one queue operation.
At the observed revision the scheduler can reorder fast work still queued
at the observed key. It cannot request a run. A reader left for its group's
moment does not hold a wait or count as a pass. The mixed test now returns
exit 3 without the marker. In isolation the three reader tests and 18 engine
group tests passed on both Node 22.19 and 26.13. The scheduler, engine and
daemon suites, CLI unit and status-wait tests, Rustfmt and Clippy passed.
A moved revision cancels the reorder, so the wait can still time out.

R3 Rust `50686788036`, bundles `50686788001` and private material `50686787990`
passed. Parity `50686787991` passed the new reader checks but failed the
floor-first combined hook envelope assertion (42,476 vs 10,000 UTF-16 units).
Node CI `50686788065` passed Node 24 and 26 and four of six Node 22 shards.
`test/code/pass/staged.test.ts:157` and `test/watcher/change-feed.test.ts:242`
hit 5 s timeouts. Neither `src/` nor `test/` changed from green R2; both
files had current passing Squeal results at revision 37. That does not
establish why CI timed out or substitute for passing exact-candidate CI.

The superseded [R3 first pair](../../../../bench/results/2026-12-20-ts-5ccbbc7cc169-vs-rust-5b05b619bff4-default-AMD-EPYC/SUPERSEDED.md)
matched all break, fix and benign verdicts. The broad edit reached 500/500
current on each side. The generated trend marks the schedule failed because
we stopped before the remaining 16 legs, not because of a wrong verdict.
One repetition with uneven CPU steal supports no timing comparison. This
run does not exercise the subsequent queue-only repair or managed remotes.

The R3 envelope mismatch did not recur in a separate sandbox: 60 isolated
runs, 72 floor-first and 71 dev-first single-CPU runs, and three floor-first
ignored library runs passed. Diagnostic logging showed normal deltas of
32,640 or 16,642 units before trimming to 10,000. The original 42,476-unit
text was not captured. Delays before offers or votes produced request errors,
not the CI assertion. Cause unresolved; no readiness or assertion change.

## R4: reviewed native candidate, not an update to beta.5

[Independent review](../reviews/beta-5-fixes-r4.md) passed on
`6f326fb8652b40d28c030305910078032ebabfff`. The same SHA passed CI
`50690513845` (all six Node 22 shards, Node 24 and 26, export and publish),
Rust `50690513626`, parity `50690513434`, bundles `50690513555` and private
material `50690513657`. The unrelated earlier main nightly failure on
Node 26.15 is tracked as `ci-50607748560` on the repository board.

The Linux x64 build from that bundle run passed automatic failure delivery,
current source waits and recovery over [OpenSSH and command](beta-5-remote-ssh.md)
and [Proxmox LXC and Agent37 EU VM](beta-5-remote-managed.md). The SSH
transport was real but on loopback. Managed guests ran on the providers.
Agent37 required two automatic retries after tunnel HTTP 502s. The first
verdict took 140.5 seconds. Cleanup was confirmed, including the two failed
acquisitions. These are isolated Vitest cases, not guarantees about every
runner, network or installation. They do not change the published package.

### Why R4 did not land

The provider checks above used one worktree at a time. The separate local
runner benchmark drove six worktrees at once with competing CPU load. Its
correctness gate failed. Worker `@1825.9` paired TS `5ccbbc7cc169` with Rust
`6f326fb8652b` on Boat. The three machines had different CPU models. None
of the schedules finished both stress legs, so they cannot rank the two
implementations under stress.

| Run | Evidence |
| --- | --- |
| [Default, three repetitions](../../../../bench/results/2026-12-21-ts-5ccbbc7cc169-vs-rust-6f326fb8652b-default-AMD-EPYC/INCOMPLETE.md) | All 12 reference and three-worktree legs passed. Rust's mean three-worktree PostToolBatch p95 was 1,053 ms against TS's 275 ms. TS then timed out on all six broad edits and two breaks and lost its daemons before the idle check. Rust stress did not start. |
| [Default, Rust first in stress](../../../../bench/results/2026-12-21-ts-5ccbbc7cc169-vs-rust-6f326fb8652b-default-AMD-EPYC-2/INCOMPLETE.md) | The reference pair passed. Three Rust broad edits had 404, 204 and 204 of 500 files current at 300 seconds. One recovery missed the notice window. |
| [Large, Rust first in stress](../../../../bench/results/2026-12-21-ts-5ccbbc7cc169-vs-rust-6f326fb8652b-large-AMD-EPYC/INCOMPLETE.md) | The reference pair passed. Rust had one broad timeout (423/500), two missed recovery windows and seven PostToolBatch calls above two seconds. Worktree 5's registration appeared at the first PostToolBatch, not at SessionStart. |

No settled verdict was wrong. A timeout is not a pass. In the [default
stress trace](beta-5-r4-stress.md), one message summarized 24 passes in
its overflow line and 102 recoveries appeared only at Stop. The harness
waits for explicit recovery text before asking for the verdict. The 65 s
step includes that wait; it does not establish when the runner finished.

A [separate live reproduction](beta-5-r5-post-edit.md) with `node:test`
showed how a subsequent edit can hide a recovery until a busy adapter
finishes. With no running test, the hook delivered it within 82 ms. With
a three-second test running, the engine could not confirm the changed
inventory in the two-second hook budget. A later hook delivered it once.
The Rust benchmark did not capture daemon logs, so this does not prove
which refusal each silent Vitest hook took. Neither the reproduction nor
the benchmark justifies reporting an unconfirmed result as current.

## R5: reducing wait cost and reserving exit time

The [early challenge](../reviews/beta-5-r5-early.md) asked how to confirm
fresh results within the existing deadline. The busy-adapter reproduction
above put publication outside that deadline. R5 does not wait with a news
reservation, serve an earlier snapshot or change scheduling. Its two live
boundary tests document the difference between idle and busy delivery.
They do not repair that delay. SessionStart silence under load also remains
unexplained.

The Claude Code PostToolBatch watchdog now leaves 200 ms of its two seconds
for launch and exit, like Stop. On an isolated Linux Boat host a stopped
fixture daemon took the real hook past the limit in three of three attempts
(2,004–2,010 ms). With the change, six of six returned silently within
1,808–1,811 ms. After resuming the daemon, the next hook delivered the owed
failure. Normal calls took 65–230 ms. Formatting and Clippy passed.

The parallel CLI checks were not consistently green. The existing
`fast_stop_does_not_wait_for_a_dormant_remote` assertion (under 1,500 ms)
failed before and after the watchdog change and twice in six runs with
the new test skipped. It passed ten isolated attempts. Neither the assertion
nor the Stop path changed. This does not establish a cause or exclude other
timing failures on busy machines.

### Named waits

The [pacing change](../../../../rust/crates/squeal-cli/src/status_wait/NOTES.md)
applies the one-second cadence to pending and refused reads, and reserves
time for a last read before the deadline. The initial read and the one
reread after promotion stay immediate. On one isolated Boat machine (Node
24.22), three alternating pairs waited on a directory with 200 new blocked
`node:test` files. All six timed out as expected after 20 seconds. Client
CPU fell from 2.21–2.33 s to 0.17–0.18 s. Store reads fell from 287–289 to
21. The two read-count checks failed on the old loop. The new loop passed
14 unit and 27 CLI checks, including 9 and 62 readers, mixed manual work,
rekeying and deadline cases, plus formatting and Clippy.

This limits how often each pass reads the full snapshot, not the work per
pass. The result does not predict the six-worktree score. Two other probes
edited an existing source or rewrote the test files while four tests were
held. Both builds spent the entire timeout in the first refresh, without a
confirmed cut. Those probes did not measure repeated polling.

### R5 checks on `ac1358675531409db6b34b2889a8a7c0e4ba419e`

The [independent review](../reviews/beta-5-fixes-r5.md) passed the code
and test changes from R4. All 44 targeted tests passed on Linux. That is
not a passing candidate. CI `50722575083` passed all six Node 22 shards,
Node 24 and 26, export and publish. Bundles `50722575084` and private material
`50722575153` passed, but two required workflows failed:

- Rust `50722575118`: both Linux jobs passed. On macOS, the new deadline
  case returned exit 3 after 2,503 ms. The snapshot showed a passing file
  but the freshness proof was incomplete (`unsynced`). The log doesn't say
  when the file became current. In a separate `status --at` test, the join
  after two concurrent requests returned one unknown and one failure
  instead of two failures. The history path is unchanged from main.
- Parity `50722575094`: five jobs passed. The dev-first native hook job
  failed during setup for `first_poll_rotates_once_then_holds_on_the_new_nonce`,
  before checking the poll. The hook faulted at 2.000 s. The daemon was
  starting at 2.009 s and ready at 2.094 s with no registered roots. This
  does not explain the earlier 666 ms SessionStart without text.

### R5 remote verification

Both reports used the Linux x64 package from `50722575084`, with the same
archive and executable digests. The version field is the candidate's root
stamp, not the published beta.5 build. The tests used synthetic Vitest
repositories and isolated state. None showed stale results or local fallback.

- [OpenSSH and command](beta-5-r5-remote-ssh.md): real OpenSSH on loopback
  to a separate user. SSH with 9 and 62 readers and command with 9 all
  stored a cold failure before any wait or run. Claude Code and Antigravity
  hooks delivered it. Source waits returned current failures, then current
  passes after correction, and the hooks reported recovery. The sandbox
  was deleted.
- [Proxmox and Agent37](beta-5-r5-remote-managed.md): one live LXC and one
  EU VM, in sequence. Both recorded 10 failures automatically (14.3 and
  15.2 s from the edit). Both delivered those failures and all 10 recoveries.
  The corrected source waits took 2.1 and 8.0 s. The separate checkpoint
  brought all 11 files current. Both guests were confirmed gone. Agent37's
  SessionStart exited 0 but its text was not captured. The earlier HTTP 502s
  did not recur; no provider code changed.

These runs do not cover sleep, wake, lost hosts or six simultaneous worktrees.

### New blocker after review: missed confirmation

The [controlled follow-up](beta-5-r5-confirmation.md) established a product
regression after the code review. A Linux fixture published a pass about
420 ms before the deadline. Both versions correctly rejected a read that
spanned publication. R4 tried again after 60 ms. R5 left only one short
attempt, priced from a previous pass that excluded the blocking refresh
without accounting for the ordinary status request that would replace it.
Adding 70 ms to that request alone produced four timeouts in four R5 runs
and none in four R4 runs. With no added delay both passed eight of eight.
The failure is a missed confirmation, not a false pass. The original macOS
log does not show whether it hit the same race. A fourth named-wait repair
requires a human decision. R5 is not a landing or release candidate.

### R5 paired benchmarks: two correctness failures

On 2026-12-21 both default-profile schedules used TypeScript `5ccbbc7cc169`
and Rust `ac1358675531`. They ran on different CPU models. Compare only
within a schedule. Neither ran TypeScript stress. Neither recorded a wrong
settled verdict.

- [Hooks, 24 steps, three repetitions](../../../../bench/results/2026-12-21-ts-5ccbbc7cc169-vs-rust-ac1358675531-default-AMD-EPYC/INCOMPLETE.md):
  all six reference legs and the first three `wt-3` legs passed. On leg 10
  the first Rust PreToolUse in worktree 0 took 2,010 ms during startup.
  It exited 0 but exceeded the 2,000 ms limit. No hook was missing. The
  supervisor stopped before stress. The R5 watchdog change covers
  PostToolBatch, not PreToolUse.
- [Reference and stress, 24 steps, one repetition](../../../../bench/results/2026-12-21-ts-5ccbbc7cc169-vs-rust-ac1358675531-default-AMD-EPYC-2/INCOMPLETE.md):
  both reference legs passed. Rust ran first in stress. All 48 break and
  fix steps delivered the correct verdict and push. All hooks met the limit.
  On the broad edit at step 23, all six waits timed out at 300 seconds.
  At revision 19, worktrees 0 through 5 reported 404, 404, 204, 404, 404
  and 204 current passes out of 500 each. The rest were pending, except for
  96 stale passes in worktree 3. The supervisor stopped there.

Those snapshots show incomplete work, not a fully current set awaiting
confirmation. The controlled wait regression alone does not explain the
stress results. The benchmark did not retain Rust daemon logs. The cause
of the remaining delay is open. Neither schedule clears R5 for landing.

## Which failures did stable 0.1.812 avoid?

`bench/boat-run.sh` archives `plugins/claude-code` from the TypeScript ref.
`git rev-parse` gives the same tree `39ebef4aa495248293737d0db271d445f3b82943`
for that directory at `squeal--v0.1.812` (`ace84ed8f3eb`) and `5ccbbc7cc169`.
The paired results above apply to that plugin. These source comparisons
are not repeat runs on the operator's remote.

- **Discovery.** Stable allowed 120 s per remote call (`src/core/runner-host/remote/connect.ts:92`).
  Cold discovery reused known dependencies and could resolve missing ones
  sequentially. Later edit refinement allowed 16 in flight (`src/core/scheduler/refinement.ts:33-38`,
  row 026-32). [Beta.4](beta-4-validation.md) gave the whole sequential
  remote scan 30 s. The observed loss fits that limit, though the exact
  last request is unknown.
- **Session identity.** Stable registered the listener before starting or
  joining validation (`src/harness/shared/session.ts:45-61`). The native
  clone daemon checked engine settings before admitting the observer.
  [One extra environment variable](beta-4-hooks.md) could silence it.
  Separately, launching Rust from a Node forwarder put a short-lived
  process where the Codex adapter previously saw the harness parent.
- **Source waits.** Stable promoted affected readers without asking for
  new work (`src/cli/wait/named.ts`, `promotion.ts`). Beta.5 did not see
  all queued readers in the store. R4 restored queue-only promotion, but
  only for work already queued at the observed key and revision. Stable
  could also retain a promotion for later arrivals.
- **Deadline.** Stable took a final transactional read at the deadline
  (`src/cli/wait/wait.ts:267-301`). Rust checks the daemon before and after
  reading the store. R5 lowered polling cost but underestimated the cost
  of repeating that proof. Copying stable's polling period alone does not
  preserve its result.

[ADR 0006](../../../decisions/0006-rust-core-rewrite.md) moved ownership
from per-worktree daemons to one per clone to reduce memory and lock waits.
Matching the schema and runner protocol did not test these interactions.
Neither implementation reliably met the six-worktree stress deadline.
That shared symptom does not establish a shared cause.

## R6 local repairs (2026-12-21, not a release)

### 032-348: bounded fourth wait repair

The operator approved one more wait repair. With 70 ms added to plain
`Status` only, the [relay test](../../../../rust/crates/squeal-cli/tests/status_wait/boundary.rs)
reproduced the timeout on R5. The observer saw the pass in the store by
2,044 ms of a 2,500 ms wait. The two checkpoints disagreed. R5 rejected
that read correctly, then left insufficient time to confirm a new one.
A separate 600 ms refresh in a 900 ms wait reproduced the same problem.

`c77d15af04` keeps ordinary one-second polling. It allows one fresh check
after the state moves during a read, not consecutive fast retries. It
budgets for the replacement status call and measures one earlier if the
only estimate is the initial refresh. No deadline or proof rule changed.
Both regressions passed. Continuous movement yielded no verdict. Results
published during a final read still need consistent checkpoints.

The worker reported 18 unit and 33 CLI status-wait tests passing, including
9 and 62 readers and the manual group. The test-only follow-up `b8c9bb5e64`
logs replies before forwarding and makes an incomplete checkpoint fail
the test. On Boat, `cargo fmt --check`, Clippy with warnings denied and
18 unit tests passed. Three CLI rounds each passed 30 tests and skipped
the three reader cases requiring installed dependencies. These Linux
results do not establish macOS behavior or resolve the stress timeouts.

### 032-349: hook budget repair 3 and cold registration

R5 left room for launch and exit only for Stop and PostToolBatch. Its
blocked PreToolUse took 2.004 to 2.009 s on Boat in three reproductions.
`01e82f2888` leaves 200 ms for every event with a two-second host limit.
The 3 s, 5 s and long limits did not change. Across five runs, blocked
representatives of all three harnesses took 1.804 to 1.811 s. Healthy
parallel calls took 27 to 228 ms. A blocked PreToolUse left the failure
for the next batch, which delivered it once. Five cold SessionStarts
registered within 99 to 431 ms. The R5 benchmark lacked daemon timing,
so the reason that particular worktree stalled is unknown.

The DEV probe in parity `50722575094` timed out before Ready. It does not
use this CLI budget. In five instrumented cold launches the socket bound
at 28 to 88 ms and Ready arrived at 137 to 813 ms. Registration then took
3 to 6 ms. One store startup spent 340 ms in 33 syncs. There is no proof
that storage caused the CI failure. `d4cb0215e1` adds timing diagnostics,
not a daemon fix. Starting validation unconditionally at launch would
skip eligibility checks. Check recovery in 032-352 before deciding.

Boat: formatting, Clippy, budget unit and 13 daemon CLI tests passed.
The dev-first hook process run passed 95/95. Floor-first passed 94/95:
`private_waiter_trims_a_rekey_then_reselects_for_timeout_seen` hit a
fixture barrier timeout. Alone it passed 5/5 on each build. One earlier
16-way probe saw seven early silent exits, not seen in nine more runs.
Neither observation has an established cause. No macOS evidence yet.

### 032-350: concurrent request admission, repair 1

[Linux reproduction and controls](beta-5-r6-history.md): in 29 of 390
attempts a named request met a write and failed before entering the
current worktree queue. The subsequent comparison correctly showed no
result. Stable records the request even if it cannot run immediately.
`005cac99a6` instead reports Busy before admission so the existing client
can retry. All 11 such retries in 240 patched attempts succeeded. There
is no retry on ambiguous acceptance. No wait or join code changed.

The strengthened CLI cases passed 90/90, including reverse order and
shared keys. The full targeted CLI selection passed 30/30 and the engine
groups passed 19/19 with Vitest installed. Formatting and Clippy passed.
Still unexplained: one historical-side missing result before the change
and one stopped commit daemon before registration in 480 patched probes.
These are distinct from the current-side refusal. Neither the macOS cause
nor a fix for these other observations is established.

### 032-351 and 032-352: which failures stable avoided

[Loaded edits](beta-5-r6-load.md): neither version reliably finishes the
six broad changes on time. Stable defers background work when host CPU is
busy. Rust uses clone slots without that host check. In one Rust trace,
35 queue withdrawals coincided with timer reconciliation, not expiry.
One root waited 229 s before its first tier. Separately, a small edit
during a Vitest backlog took 7.9 s in Rust versus 1.4 s in stable. Rust
blocked discovery on that flight, and the engine did not consult the
existing backlog cancellation rule while the tier ran. These are separate
from the total capacity required by a broad edit.

[Cold first edit](beta-5-r6-start.md): stable 0.1.812 launched its daemon
with the worktree. Even though SessionStart registered no consumer, the
daemon watched the edit. The first PostToolBatch registered the consumer
at revision 1 and reported the failure once. Rust starts a clone daemon
and depends on a later registration call from the hook. With Ready delayed
past SessionStart, the daemon kept running with no registered root. A
real PreToolUse(Edit) did not register it. The first PostToolBatch then
registered at revision 0, after the write. Under the same lookup-only
baseline policy, the test never ran. This happened on R5 and R6. An
interactive prompt before the write recovered R6. The stable control used
the same session sequence, not an artificial delay. This proves a lost
edit, not the cause of the parity runner's startup delay. See 032-356.

### 032-353: equal-priority queue order, repair 1

`2576f90551` and `a041c6074e` keep a waiting worktree's place across a
30 s timer reconciliation and journal acknowledgement without adding a
wake or renewing its 250 ms expiry. A ready planner with no demand still
withdraws. With three engines and injected times, reverting either site
let C overtake B. Always keeping B instead blocked C under a hold.

Boat: formatting, Clippy, scheduler tests (20 capacity), 329 daemon unit
tests, 15 registration tests in both Node 26 and 22.19 primary orders,
101 selected Node and 78 non-Node store/engine cases passed. The Node
selection initially lacked oxlint and passed after installing dependencies.
The real-engine order test passed 10 repeats. No macOS evidence here.

The daemon uses state after the step, not a record of planning. A new
reconciliation or lost host can keep a prior place until the next planned
turn or original expiry. A ready error-retry step can still withdraw
without planning. Checkpoint-opening refusal lacks a live-owner test.
This addresses timer overtaking, not per-host CPU policy or total throughput.

### 032-354: edits during local Vitest backlog

[Busy runs and controls](beta-5-r6-busy.md). Listing on another instance
was insufficient. After re-keying, the running backlog must yield to the
edit. The measured build through `bb645a98f1` reduced median edit-to-failure
from 16.5 to 5.3 s (three runs per build), and hook delivery from 17.7–18.1
to 6.9–7.3 s (two). Median broad completion took 18.4 s longer, including
backlog quiet. Peak PSS rose 43 MiB. CPU rose 2 s within a 10 s spread.
`5560e51b2b` separately prevents a completed run still proving its inputs
from starting a 20 s quiet period without sending a cut. That regression
failed without the guard and passed with it. Boat: 35 focused engine cases,
10 busy cases after test formatting, scheduler tests, 20 wire tests, fmt and
workspace Clippy passed. These are not integrated benchmark results.

### 032-362: restart policy

[Ordinary stop](beta-5-r6-stop.md) is separate from missed registration.
Both implementations saw the changes. With a saved worktree snapshot,
0.1.812 ran none of four cases and R6 ran all four and told each failure
once. Decision 16784 keeps the latter, not a general run of uncached tests.

### 032-361 and 364: return permits and CPU sampling

The routing slice through `3c44d373f8` keeps a dispatch's local entitlement
across remote attempts. A returning lease waits in clone order; an unleased
edit need not wait. On Boat, 33 scheduler capacity tests, 371 remote tests
and six fake-SSH controls passed. Before the fix a slow tier asked as
background and an edit returning under saturation timed out. Node 22.19
passed 48 routing/terminal and 37 lane tests. This is not a live-provider
run. The planner may lack a routed runner's real floor. An impossible
minimum currently appears cancelled. Investigate both in 367.

`bdf7b1e1b3` samples the clone tree and host together. On Linux 13 capacity
tests passed and the live Node 24 oracle matched 19 TypeScript scenarios.
Four deliberate changes to child accounting and reset behaviour failed.
A sample averaged 66 microseconds with one process and 615 with 51. The
sampler is not yet wired into admission. Floor and development Node oracle
checks and the macOS no-tree control remain for verification.

### 032-363: local host permit driver

Through `84602222b5`, the driver joins the scheduler policy to the SQLite
permits and marks. It is not enabled in the daemon yet. An in-memory sibling
that stopped asking used to halve a four-slot offer long after its mark
expired. Apply the same 30 s freshness rule as for the file. On Boat, 20
policy and 22 driver tests passed, plus the live TypeScript checks for 359,
360 and 363 on Node 22.19.0 and 26.13.0. Five deliberate faults failed the
corresponding checks. Formatting and daemon and scheduler Clippy passed.

Keep the TypeScript rule for overlapping waits: one mark per worktree,
latest refused demand, not the sum. Releasing the last lease can clear that
mark without losing the wait's age. The agent must promptly recheck a
surviving waiter after release, withdrawal or retirement. A quiet-only mark
needs its own refresh. See the [driver contract](../../../../rust/crates/squeal-daemon/src/host_pool/NOTES.md).

### 032-356 and 368: startup and stop authority

[356 through `81a5eb9775`](beta-5-r6-start-repair.md) accepts a bounded
SessionStart request after bind, not before it. The intent starts only from
its own reserved slot after fresh stop and expiry checks. Boat: six
ownership and size counterexamples went red then green. The seven startup
tests passed twice at four threads. This is **not** a pass under load. A
seven-thread run overran the 2 s budget and missed a headless edit (370).
The concurrent stop test hit `invalid data` once in 12 runs and recorded
no stop. The before and after cases do not replace that race (369).

[368](beta-5-r6-stop-authority.md) found that simply skipping the daemon
while stopped would lose owed messages. Separately, 366 reproduced that
`hook bind pi` after `stop --until-start` registered an engine, OpenCode
received the same registration and a subsequent edit ran without a hook.
The bind bypass is a blocker whichever process handles pending messages.

### 032-366: affected edits while stopped

[Six shipping CLI controls](beta-5-r6-stop-launch.md) passed on Node 22.19
and 26.13. The ordinary restart ran the changed test once, reported its
failure once and left the unrelated file alone. The negative controls
cover first scan and held stop. Both scheduling mutations failed the tests.
Only these passing controls are integrated (`4d1942cb62`, fixture layout
`f650a41989`). Keep four failing cases for repair. On both Node versions:

- Held stop and unchanged ordinary stop: a Claude prompt launched an empty
  clone daemon. Stable started no process.
- Held stop after a change: the status lead suggested the next hook could
  resume validation. Stable gives the same incorrect advice.
- Pi and OpenCode bind bypassed the hold. A later edit actually ran. This
  is distinct from merely launching a process to deliver old results.

### 032-367: routed runner width

[Fake SSH and real Vitest](beta-5-r6-width.md) showed why width matters.
With four files and a known floor and ceiling of two, routed Rust asked for
four workers with a minimum of one instead of two with a minimum of two.
Vitest can run two processes on that one permit. One file uses one process.
Restore the local table (371), but do not integrate it alone: a permanent
shortfall on fallback would currently be reported as cancellation and park
the files as unknown. Temporary contention, permanent capacity and a cold
remote-only start with no local table are different cases. Group width
above capacity can also leave a tier waiting indefinitely.

Decision 19219 retains 026-33. With a known Vitest minimum above the
permanent host or project cap, take the achievable grant and run the
batch intact. Do not split or wait forever. With temporary pressure wait
for the minimum. This is the contract for 376, not a passing result.

### 032-370: loaded startup rerun

[Eleven seven-thread runs](beta-5-r6-loaded-start.md) passed on 8 vCPUs
with the committed JS bundle, Node 24 and a debug CLI. All 64 traced
handoffs were accepted. SessionStart took 1.66 to 1.73 s wall time, leaving
136 to 150 ms of the internal budget at handoff. The prior loss remains
unattributed. This is a different machine class. Retain the deadlines and
capture per-hook timings and registration state on any recurrence.

### 032-373: stop advice

Reversing the fix on Node 26 failed eight of nine new unit checks and the
live-sibling CLI case. With `f448102f81` on Linux, Node 22.19 and 26.13:
35 status tests plus one other, seven restart tests and 71 targeted CLI
tests passed on each (three ignored). Fmt and Clippy passed. This covers
`status` and the shared notice, not CLI invocations of `code` and `lint`.
The parent removed a test import used only on Linux. No macOS verdict yet.
The two process cases and bind bypass from 366 are still open.

### 032-365: in-memory host admission

Through `77faf55613`, not wired into the daemon yet. Five additional
regressions failed before the clock and retirement repair. On Boat,
`cargo test -p squeal-scheduler` passed (24 bridge, 33 capacity, 16 host
plus one ignored). Fmt and workspace Clippy passed with a manifest warning.
Engine routing and groups 56/56, peer admission 8/8. Daemon registration
and mixed flight 52/56. Four `registration::coverage` tests timed out at
`coverage.rs:105` even after restoring the pre-365 scheduler and running
serially. Cause open (380). Claims must survive stalled owners. A lint
lease outlives the registration until its permit drops.

### 032-374 and 377: the cost and behavior of a stopped clone

[Release comparison](beta-5-r6-stop-cost.md): 22 direct Claude hooks after
stop used about 0.65 to 0.8 CPU seconds in Rust including idle time versus
1.24 to 1.59 in stable. A process held the shared stores and lock for
120 s after the last hook. This was not a comparison of two Rust designs.
No test ran. Stable printed a stopped warning on the next prompt of the
same session. Rust printed nothing (379). A process alone does not prove
delivery. [JS source trace](beta-5-r6-stopped-js.md): Pi and OpenCode have
no working history-only route today. Suppressing their binding alone would
lose news. OpenCode also needs recovery after the daemon changes. Neither
issue is a waiver of D15. The actual held-stop validation bypass from 366
is separate and must be fixed.

### 032-372: registration settings

Local through `f4ec831714`, no production caller. On Boat, eight policy
loader tests, three layout tests and the policy and store library checks
passed. `host_settings` passed 10/10 on Node 26.13 and 22.19 including
comparison to stable. A wrong diagnostic and a missing real-path lookup
both failed the checks. Fmt and strict policy and store Clippy passed.
Standalone strict daemon Clippy failed on existing unused `Explicit`,
`page` and `explicit` in `registration/handle.rs`. Recheck the integrated
workspace with CI's `squeal-daemon/dev-harness` and warnings denied.

[Wiring inputs and limits](../../../../rust/crates/squeal-daemon/src/host_pool/settings/NOTES.md):
use the registered real root, its environment and stored id, and the last
policy note for that path. The remote lane's parser is unchanged. The new
reader treats special files and files above 1 MiB as unreadable. Stable can
block on a FIFO or read a larger file. A valid large file could therefore
lose a host or project cap. Resolve that before enabling the caller.

### 032-375: clone CPU split

`1494ae111b`, not activated. Boat `cargo test -p squeal-daemon --test
host_cpu`: 24/24. Five mutations failed, including splitting host load
and charging the whole tree to each worktree. Two equal roots measuring
four cores together published two each and gated at four, not eight.
Fmt passed. Daemon Clippy passed only allowing dead code (standalone
`registration/handle.rs` and `socket/intake.rs`); strict workspace check
pending. No Node test for this component.

[Accounting](../../../../rust/crates/squeal-daemon/src/host_pool/cpu/NOTES.md)
approximates each pool's use by its fraction of executing workers over
time. Idle daemon CPU has no claimant. Asynchronous marks cover different
windows and need not sum to the instantaneous total. Sample on existing
agent wakes, at most once per 500 ms. Keep one live share per resolved
pool, count no unclaimed stages and set the weight to zero before the
last retirement. Verify these obligations when wiring the agent.

### 032-376: Vitest minimum, scheduler only

Decision 19219, `33b3edbb0c`. Five new cases failed before the change.
On Boat, `cargo test -p squeal-scheduler` passed (34 capacity, 30 bridge,
12 plan and eight promoted tests among them). Fmt, strict scheduler Clippy
and `cargo check --workspace --all-targets` passed. No Node involved.
With registered host limits, the real host policy and bridge agree on a
minimum of one when a host or project cap makes two impossible. The
four-file tier stays intact. A smaller background budget or a temporary
shortage does not reduce the minimum. Group multipliers are unchanged.
Without registered limits the previous singleton and unsatisfiable
controls still apply. Production must not dispatch before limits are
known. Still need the direct and returning engine proof with 371.

### 032-379: stop warning timing

[Release experiment](beta-5-r6-stop-warning.md) on Linux, Node 24.22.1.
A held stop 6.5 s after a told start reached delivery but the 10 s grace
changed the stopped view to starting. At 18.5 s the stop was told. Inside
the window an owed failure arrived with the wrong state and no remedy.
Stable spoke the stop in the same sequence but had not told a start in
these runs. By source its stored heartbeat ends the grace. Rust has no
such publisher. A registered worktree is not proof of validation. Preserve
grace for an unresolved start. The choice of evidence remains open.

### 032-380: coverage timeout disposition

[Controlled run](beta-5-r6-coverage.md) at `ee03c09f67`: the exact same
Node 26.13.0 passed 6/6 by real path and failed four mapper barriers via a
symlink. Node 22.19.0 and 24.22.1 also passed by real path. The fixture
compares its literal expected path to the resolved executable. The 365
52/56 run used a symlink to Node 24, not either required version. No
product change or weaker assertion. Use a canonical `SQUEAL_NODE` and put
that directory first on `PATH` when checking the integrated branch.

### 032-371: routed widths and one snapshot per destination ask

Integrated through `a7d94a212a`. On Boat the initial routed-width controls
failed 5/9 without the change. The local adapter's start and Values table
now feeds the planner and remote asks. A deterministic writer produced
want 1, least 2 with per-call reads. The snapshot gives 1/1 then 2/2 on
the next ask. On Node 26.13.0 and 22.19.0, `routing::width` passed 9/9,
`remote::` 50/50 and `cancel::routed` 1/1 after installing dependencies,
uv and Python 3.13 in the sandbox. Engine routed units 12/12, remote sizing
3/3 and lane 37/37. Fmt and strict Clippy passed (Clippy before a final
test line wrap). These are not measurements of actual process counts.
386 checks 376 with this engine and the remaining plan-to-dispatch gap.

### Stopped hooks: decision 20370

History only, one 60 s idle period. No delivery waiver. The [early source
review](../reviews/beta-5-r6-stop-early.md) found that ledger registration
can precede a startup failure and `stop` writes a mark even on absence.
Neither timestamp proves the engine published. Keep real start precedence.
383–385 cover lifetime and the stopped JS route, 387 the evidence design.

### 032-378: synchronous host agent

Through `5f1bd8f03d`. The initial 19 controls were written after the code;
three deliberately broken behaviors failed on Boat. 161 offers 25 ms apart
against a full pool gave 17 rounds, three looks, one generation and one
wake. Three duplicate-registration cases failed before the follow-up.
Registration now sets limits once, and one driver check returns refused
worktrees with their CPU readers. The double-check race itself was not
forced. `host_agent` passed 24/24 three times, `host_pool` 22/22. Fmt and
strict Clippy with dev-harness passed. Squeal gave no Rust verdict. No
production activation. 388 adds the CPU source and 389 the thread.

### 032-382: quiet catch-up

Through `01071c2e9f`. Without the owner change the injected-clock daemon
received no statement instead of five. On Boat, `quiet_demand` 8/8,
`quiet_owner` 4/4, bridge 24/24, runs 10/10, backlog cancellation 5/5,
plan 12/12. `registration::drive::` passed 6/6 in both Node 22.19.0 and
26.13.0 pairings with Vitest. Fmt and strict Clippy with dev-harness
passed. Squeal gave no Rust verdict. Check the cost of walking the queue
at the lead in the integrated measurements. A statement takes no permit.

### 032-369: stop racing first registration

Through `a900f347da`. A stop could reject its own Starting row as malformed.
Even after waiting for that row, one of 24 Node 22 trials answered no daemon
with a root active afterwards. The interval was between Ready and the deferred
startup intent reserving its row. Stop now also checks pending intents in the
same private Stats snapshot, without treating them as engine registrations.
The stopped target stays on the original clone. Tests exposed an Unregister
sent to a successor and an unwinding batch leaving its second intent pending.
Both failed at `02d43abfb5` before their corrections.

On disposable Boat, the restored concurrent case passed 24/24 on each of
22.19.0 and 26.13.0. Startup passed 8/8 and CLI lifecycle and daemon 23/23
on each. Daemon lib 301 passed, 137 ignored. CLI units 34 passed. Fmt and
strict Clippy passed. Squeal gave no Rust verdict. A normal concurrent
Register still has the existing 011-20 window. The conflicted intent filter
was not tested directly. Check the last History expiry against pending
intents when combining with 383.

A different failure from the earlier 1,500 ms Stop bound: `remote.rs:73`
found `ssh.log` in the dormant fixture on both Nodes, also on the base in
3/6 attempts. The next machine passed 6/6 in isolation. No cause established.
See 391. Neither assertion was changed.

### 032-383: one idle period

Through `bf1884e554`. Five new cases failed before the repair. On disposable
Boat, `cargo test -p squeal-daemon --features dev-harness --lib service::`
passed 252/252 on each Node. History and peer-fast passed 20/20 loops.
A sibling engine added Main writes in the exact-count test (0/20), so that
test uses a sibling History. Fmt and strict daemon and CLI Clippy passed.
Squeal supplied no Rust verdict.

The paired release CLI test measured process lifetime via Linux `/proc`,
without socket probes after the last use. Held and ordinary stops took
120.05 and 119.96 s on the base, 60.08 and 60.00 s on Node 26.13.0 and
60.05 and 60.06 s on 22.19.0 after the fix. No registration or change to
runs or revisions. After respawn a refused failure was told once, an accepted
one not repeated. Restart passed 8/8 on Node 26. Ordinary stop still said
“A daemon is starting” on the first cold prompt (393).

These runs predate `09d20f86d6`: combining with 369, both the last-History
exit and ordinary empty expiry must spare an intent taken at Ready before
its slot exists. Added an injected-clock test and gated the `/proc` test on
Linux. Integrated verification pending.

### 032-386: hosted routed widths

Through `8103585c8a`. The real bridge and host policy with a fake agent and
SSH peer measure permits and `workers` options, **not** Vitest processes.
With a permanent host or project cap of one, all four files ran together at
one locally or on return. Remote admission asked for two of two without a
local charge. One temporarily free slot of two waited for two. Partial
remote completion returned only the remaining files. Cancellation released
the charge at acknowledgement. Before registration a tier may wait silently:
production must supply limits before planning (389).

W7: when the local table changed from 2/2 to 3/3 after launch, the destination
asked 3/3, a return kept the staged two, and a waiting direct tier received
the new table only in response to its run. As in stable, the Vitest floor
can exceed the charge. Separately, Rust sets unleased edit workers to file
count where stable omits the option. The adapter caps both at its ceiling.

Disposable Boat on both Node 26.13.0 and 22.19.0: 11/11 three times each,
`remote::` 61/61 and `cancel::routed` 1/1. The pytest stop fixture needed
Python 3.13 installed. Reverting 376 failed 5/8 original cases, reverting
371 failed 6/8. Fmt and Clippy clean. No Rust verdict from Squeal. These
checks do not replace the live host and remote proofs or the benchmarks.

### 032-381, 388 and 389: host agent components, not activation

These are worker checks on disposable Boat, **not** tests of the joined
production daemon. Squeal gave no Rust verdict. The join keeps both
`AnalysisWait` and `Prepared`/`Wake` exports in scheduler capacity.

- Lint through `70ae36122c`. A 2 s retry missed the 250 ms staging window.
  Pending is not a refusal. Renew at 100 ms while waiting, with at most
  four 25 ms sleeps inline outside locks. Six new regressions exposed stale
  claims or abandoned demand before the generation fix. Replacement, hold,
  stop and clone refusal withdraw interest. Work claimed before replacement
  keeps its charge through completion. Node-backed analysis 6/6 and lint
  82/82 on both 22.19.0 and 26.13.0. Rust registration 33 passed, 15 ignored,
  analysis 18/18 three times. Scheduler tests, fmt and strict Clippy passed.
  Host refusal detail, CPU waits and failure notes still need checking.
- Thread through `8821e514df`. Initial limits are set once without retaining
  a retired registration. Consuming a kick before parking or marking a
  submission known broke the wake and queue bounds tests. Bridge 39/39,
  thread 14/14 three times, host agent 24/24. Scheduler tests, fmt and strict
  Clippy passed. No Node runs. A failed thread must stop the clone, not
  authorize fallback. Retain uncertain leases to process exit.
- CPU through `6377fdec8b`. Serving a registration can activate a reader
  before the first round. This holds for a retry too: with no other served
  root and 59 refusals over two minutes, both retry cases granted ten
  instead of two and three. Sample on success before activation, respecting
  the 500 ms gap. CPU rounds 19/19, agent 24/24, CPU split 24/24, pool 22/22
  on the Node 24.22 host, fmt and strict daemon Clippy with `dev-harness`
  passed. Not the Node floor proof. Charges include claim through exact ack.

### Integration controls

- 383: the private-material guard flagged a duplicate synthetic hook input
  in the lifetime test. Reuse the same input builder for both writes
  (`981a4b1049`). No allowlist change. Verification with 396.
- 384 at `3f2d9b78ad` saw 100/101 paired ignored tests. The combined
  envelope case failed with `operation would block` even on `0aff6b3b42`.
  This is after `005cac99a6` (350) replaced the pre-admission `Other`
  message with `WouldBlock`. At `c73f85590f` the local fixture matches the
  new Busy sentinel, never a timeout or unknown answer. Output, acceptance
  and count assertions unchanged. Paired verification pending.
- [391](beta-5-r6-dormant-contact.md): the fixture left tracked config dirty.
  On both Nodes combined, all 40 dirty starts woke the remote. None of 22
  clean starts did within 12 s. All 16 clean starts followed by an edit
  woke it. The separate 1,500 ms Stop overrun is not explained. See 396.
- [392](beta-5-r6-rust-waiter.md): the shipping Rust waiter exited in
  0.10–0.11 s after stop, while the interrupted file lost its pending mark.
  Restoring `queued` by hand was not sufficient: restart erased it again.
  Distinguish both from the no-stop control (wake in 4.8 s). Node 26.13.0
  only. [395](../reviews/beta-5-r6-handover-early.md) gives joined controls;
  it is source analysis, not a verdict.

### 032-393: registration ends the startup notice

Decision 22294. The private serving timestamp is written in the engine's
registration transaction. A rollback restores the old value. A failure
just after commit keeps the new one. It does not publish a heartbeat or
change the stop decision, public JSON, freshness or the guard comparison.

On disposable Boat, both Node 22.19.0 and 26.13.0, shipping Claude Code
hooks with no intervening hook between SessionStart and stop:

- Before: 0/3. The next prompt was silent after ordinary and held stops,
  or said a daemon was starting beside an owed failure.
- At worker `c17ee9567e`: 3/3. The first prompt named the stop, carried
  the failure when owed, and did not repeat it. The next prompt was quiet.
  The registration time followed the told start by 30–46 ms across the
  worker's 12 observations. The first prompt was 227–1,009 ms after the
  told start. History controls 4/4, journal 3/3, restart module 10/10.
- Follow-up `f017317036`: a STRICT SQLite TEXT row can contain invalid
  UTF-8. A malformed private value caused a read error instead of preserving
  grace. Five invalid encodings now count as no witness; real SQL errors
  still propagate. Ledger unit tests 4/4, fmt and strict Clippy passed on
  Boat. The shipping checks above predate this byte-reader fix and the join
  with 383. No Pi or OpenCode grace claim.

### 032-396: clean and dirty starts

The first report claimed status checks in all three tests. Only the
failure-delivery case had one. The follow-up added the other two. Verified
`remote.rs` blob `0c339305c0` on Boat and at the join (`c0d56beeb8`).
These are fake SSH checks, not the live provider gate.

| Worker check | Node 22.19.0 | Node 26.13.0 |
| --- | --- | --- |
| All three remote cases | 3/3 | 3/3 |
| Clean config, silent Stop under 1,500 ms | 10/10, 13–20 ms | 10/10, 15–21 ms |
| Wake after edit in those runs | 241–263 ms | 241–261 ms |
| Dirty config, unprompted wake | 5/5, 100–120 ms | 5/5, 80–120 ms |
| Automatic failure delivery | 3/3 | 3/3 |
| Old dirty fixture in clean test | 3/3 failed, SSH 56–75 ms after Stop | 3/3 failed, SSH 73–75 ms after Stop |

The clean case checks no SSH for 3 s, a dormant status snapshot and no SSH
for another second. The dirty case requires SSH and a real non-dormant
remote line. Fmt and strict CLI Clippy passed. The original latency overrun
under load remains unexplained. In an earlier run on the same parent base,
the integrated 383 `daemon::restart::lifetime` passed on both Nodes (61.2 s
and 61.3 s including setup). Neither run included 393.

### 032-383–385: stopped Pi and OpenCode sessions

The Rust resolver checks eligibility on the ready owner. A JS Open pins
its engine registration or history epoch. On history, a Wait makes one
immediate probe. It does not keep the clone alive. An End with a missing
JS generation cannot delete the current one. A failed filesystem probe
is not an opt-out. The unphased CLI keeps its old behavior.

Worker overlay, not the integrated candidate: `3d24ef50fe` with 383 through
`7205857a4f`, 384 through `988d65fbff` and 393 through `d7d1e019e5`.
On disposable Boat, **each** of Node 22.19.0 and 26.13.0 passed 33 CLI
checks (including installed tests), 12 hook-process checks, 22 service
checks and 168 daemon library tests including the nine history idle tests.
Fmt and strict Clippy passed. Node 26 also passed 17 serving and presence
and 33 header tests. An earlier filter matched zero tests. Separately,
394 ran `service::faults::hooks_test::history::` with the 369/383 intent
join: 34/34 on both Nodes. The old envelope test failed on the 384 base
and worker with `WouldBlock`. The test-only matcher correction `c73f85590f`
passed that exact test with each Node as caller and the other as peer.

- EndTurn has no report. Pi refusal leaves the failure owed by the daemon.
  OpenCode accepts Stop at the plugin, then keeps a local copy if the SDK
  refuses. An unresolved chat cannot distinguish another checkout from an
  unavailable server. Hold that copy until the next confirmed chat. Stable
  can deliver it earlier. The extra shim test `2464639c69` was not in the
  Boat overlay. The worker reports 113/113 shim tests on each Node.
- Pi and OpenCode did not record `startingSince` here. A prompt soon after
  stop tests timing only. This is not a JS grace test or proof of a later
  idle wake after an external start. That continuation remains open.

### 032-400: host factory before activation

Local `20e720a7b1` constructs the execution host. It is not in service.
The worker verified a common clock, actual permits from another process,
CPU sources, sibling retirement, parking and shutdown. A Linux CPU smoke
test once got zero on Node 22. An isolated backlog ask has a floor of one,
so the gate alone does not explain it. There were no counters in that run.
Do not infer a cause from passing reruns.

`eb47c54ff4` separates real process sampling from elapsed owner time. It
requires two real permits and tests a distinct refusal beside an older mark
and a stale stage after a 300 ms clock advance. A FIFO with no reader now
fails the test instead of hanging. Boat, both Nodes: `agent_cpu` 22/22 and
`host_runtime` 9/9, five parallel and two serial runs of each on each Node
(28/28 runs), then both passed after formatting. Fmt and strict daemon
Clippy with `dev-harness` passed. No macOS or service activation claim.

### 032-402: large Git config, not the user settings file

A linked worktree of a submodule missed the checkout's project cap when
its common Git config exceeded 1 MiB. Three of four new tests failed before
`223b512368`. Stream the file in 64 KiB pieces. Keep reading after a match:
a later read error or a size rejection still invalidates it. The Boat probe
on Node 22.19.0 and 26.13.0 found the last accepted byte count was
536,870,887 even with multibyte input. The first rejected size fell back
to the common directory in both implementations. That boundary probe is
not a committed test. No time bound for a stalled file system.

Settings 13 passed, 2 ignored. Unit tests 5 passed. Stable comparisons
3/3 on each Node. Fmt and strict Clippy passed. For long interior spaces
stable's regex took minutes before the worker stopped it. The comparison
uses 16 KiB, Rust alone covers 1 MiB. User capacity parsing stays with 403.

### 032-404: demand at a withdrawn key

`28b60c541c` preserves actual queued or running work as `queued` without a
key, at the same revision. A second withdrawal of that row alone causes no
peer invalidation. The withdrawal still makes checks stale or unknown. A
**later** result arriving at NULL can now be pending, not current, as in
stable `src/core/state/derive.ts`. The effect on idle scope is with 406.

Boat on Node 22.19.0 and 26.13.0: 4/8 focused cases before, 8/8 after.
Daemon lib 393 passed, filtered store/engine 110 and hook/settlement 72
on each Node. Fmt and strict daemon Clippy passed. Overlay on 394 worker
`077334821d`: 8/8 before, **7/8 after** on both. The one failing control
explicitly required seeing `(NULL,NULL)` in a sample. The observed sequence
now went from `(K,queued)` to `(NULL,queued)` then `(K,queued)` and
`(K,running)`. Require actual transition evidence in the 394 follow-up.
This does not prove recovery on a kill or delivery without a new prompt.

### 032-398 first waiter controls: not ready to join

Worker `bb3bf9c8e7` on `b20a0249e5`, not integrated. Before: the prompt
waiter exited about 0.3 s after either stop (3/3 red, Node 26). After:
32/32 native caller on Node 26.13.0 and 22.19.0. CLI successes include a
12 s held stop without a start, SIGTERM, a live sibling and real 60 s
history expiry. These were **not** consistently green. Joined tests on
`2464639c69` plus this worker and `ebc7d96aeb..077334821d` (before 404)
saw a wake for A1 and B2 on both Nodes. Fmt and strict Clippy passed.

- A stop lost the waiter about 5 times in 33 serial runs. A2 and rejected
  output hit this too. Seeing Active before Busy does not locate the race.
- A new prompt stranded the waiter on every run. A prompt clears the old
  wait token. [408](beta-5-r6-poll-refusal.md) shows why even the old
  waiter's Cancel can get Conflict. The log did not distinguish that from
  a refused Poll.
- After rekey and start the next prompt told the new failure, but the
  waiter exited early in three of four tagged runs. Neither Busy nor
  Unavailable proves that the waiter made no change.

One green run of five joined cases is not closure. Keep lost replies
terminal. Require the site and effect, not just the error code. See 411.

### 032-410: hosted registration, not activated

`00e5aaee3d` and `05c3164878` add a constructor. The service still uses
`Owners::new`. With the hosted constructor each root resolves its own
settings on its owner thread. Submission precedes the journal and the
first plan. A refused root that never submitted leaves a prior running
claim alone. A handle alone is not proof of admission.

Boat, `dev-harness`, ignored cases included, one test thread, Node 26.13.0
and 22.19.0: on each, hosted registration 9/9 (including the child helper),
registration lib 49/49, registration in store/engine 56/56, host runtime
9/9, agent CPU 22/22 and host thread 15/15. Fmt and strict daemon Clippy
passed. Under a two-slot cap, no file started with both permits held by
another process. All four ran once after release. The ordering proof is
separate: moving submission after journal start failed four tests, and
clearing claims unconditionally failed three. No macOS claim. Join the
403 fallible reader in the test resolver. The service still needs to
surface refusal reasons, persist the settings note and own teardown.

### 032-394: handing work over on normal stop

`224acb55f7` through `a168dab6ca`, including the two 404 test changes.
Before, normal and held stops left no result and no pending work for the
interrupted test. After, the restart looks up the file under its newly
proven inputs. It runs the eligible miss once and leaves an unrelated
miss idle. The real writer's temporary audit triggers show `(NULL,queued)`
then `(K,queued)` before the run, replacing the sampled window check. A
late old pass remains history: the TS reader sees pending while work is
owed, stale at the changed key after removing demand, never current.

Boat on Node 26.13.0 and 22.19.0, `239ce914dc` over `ebc7d96aeb`:
engine assembly 239 passed including 6 owed cases, journal 40, daemon lib
371 with 138 ignored, history 34 and CLI restart 15. Fmt and strict Clippy
passed. On that tree with 404 and the two assertion changes, journal 40,
KEYS 8 and restart 15 passed on each Node. These were not the integrated
CLI module list. The original revision test also passed at base on both.

A verified result committed before a lost acknowledgement did not run
again. The handover re-marked one beyond its 1 MiB read budget, but the
next lookup verified it and avoided a run. A damaged witness led to one
run. Inferred, **not tested**: a sibling's older result cannot settle the
claim. Unknown with a lost acknowledgement can run again, unlike an
acknowledged Unknown. Require distinct cancellation and Unknown controls.

A tentative peer hit can still remove the durable queue mark before the
writer rejects that hit. A kill before claim can then lose work. This is
a source finding for 397, not covered by normal retirement. Keep the
current inventory revision for Fresh. Original ordering, abrupt exit and
pre-planning recovery remain with 397 and 416. This is not a wake proof.

### 032-412: local permits and estimates, before the final settings join

On the old reader a third command ran on permit 2 of 7 while two stable
0.1.812 commands held permits 0 and 1 under `hostSlots: 2.0`. On Boat
(8 vCPUs), `d386b6abf2` with 403 through `14147c4637` and 412 through
`5a75aadfa6`, the 2 MiB file limited Rust to two. The third command waited
at zero grants for 2 s and started after release. No locks, marks or child
processes remained. Both Node 26.13.0 and 22.19.0: CLI hold/exec and
status-at 52/52, unit tests 11/11, host settings 14 passed, 3 ignored.
Fmt and strict Clippy passed. Not yet the final loader or the service.

A settings refusal exits 125 without starting the command or removing an
existing hold. The status estimate is null, with a diagnostic in text mode
only. One prior-hold test failure on Node 22 did not recur in 37 reruns.
The suspected race was reading before child registration. After waiting for
the child pid on Linux, six group repeats passed on each Node. This does
not establish the original cause. Stable holders use a normal release: the
worker observed a child surviving SIGTERM of its wrapper.

### 032-403: final personal settings reader and the local join

Integrated through `a3a31e5800`, then the hosted test resolver at
`885308bfdd` and the CLI consumers at `164b7c8af7`. The production daemon
still does not use this host pool. Decision 25924 applies to personal
settings only. No new project policy or Git file limit.

On disposable Boat, the old reader overflowed a 256 KiB stack in four
cases. Processing 100,000 project keys with two spellings took 528 s.
With the iterative reader and indexed project lookup, policy 45/45, host
settings 14 passed, 3 ignored, then the three Node checks passed separately
on each Node. Against stable, 32/32 identical on Node 26.13.0. On 22.19.0,
30/32 identical: in two cases stable threw while quoting an invalid value
100,000 levels deep. Rust kept valid fields and gave the Node 26 note.
These comparisons used `4552265d4e`. After the comment change, policy
user 29/29, host settings 14/14, fmt and strict Clippy passed.

Peak RSS in the worker's release measurements: 1.54 GB versus stable's
1.11 GB on a 500 MiB file and 461 MB versus 6.63 GB on a 64 million deep
unknown array. These are observations, not memory bounds. The input and
UTF-16 copy can refuse allocation. Later allocations can still abort, and
there is no deadline for a stalled file system. For the other cases and
costs see [the reader notes](../../../../rust/crates/squeal-daemon/src/host_pool/settings/NOTES.md).

### 032-398 r1: hold the waiter change out of integration

`ce9d8f4587` passed 40/40 native caller tests with Node 26.13.0 and
22.19.0 on Boat. An inconclusive owner check now keeps the same wait ID
without sending a poll. That does not close the races. On the temporary
join with `a168dab6ca`, the CLI cases passed 11/16 and 12/16 respectively.
In two instrumented runs per Node, 18/64 cases failed. Of 19 refusals,
eight accompanied stop, six a new prompt and five a concurrent hook in
the same session. Five of the six prompt refusals were cancellations,
not polls. None of the observed refusals followed a confirmed effect.
That observation does not authorize a retry after an ambiguous reply.

414 must prove that a particular observation started no effect. A change
of owner, transient write or prompt advance does not excuse a different
error. Lifecycle contention without proof stays terminal. A lost ticket
never authorizes replay or clearing quarantine. A separate fresh request
may see the writing slot and make no progress. The client must pause
before reselection and preserve the original deadline.

### 032-419: registration is not proof of service

[Source analysis](beta-5-r6-host-start.md), not a runtime reproduction.
An explicit start waits for status. If the registration vanishes before
publication, it can register again. With a sibling keeping the clone alive,
a start racing a later held stop could therefore run under that stop. R4
also has the retry loop. Do not infer this from a failed benchmark, or
attribute it to the new settings reader. Test this ordering separately.

The hosted path is not active. Before enabling it, require a reason tied
to the actual failed registration, not a note selected by timestamp alone.
Do not undo a later stop, call an uncertain retirement fenced, or interpret
an accepted registration as a served root. The report's proposals are not
implementation decisions. Its claim that stable never throws on malformed
settings needs the Node 22 deep-value exception recorded in 403 above.
