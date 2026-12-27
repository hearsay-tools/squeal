# Beta.7 Linux candidate 9: independent review (032-432)

**FAIL `590d00a501afe8b07e31dfb26066639193de36ab`. Two proven Linux gate
failures.** B1: strict Ubuntu deadline. B2: uninterrupted installed Stop
without idle notification. Neither proves a bad test verdict or identifies
an introducing patch. No waiver for either. Managed evidence is separate.
435 incomplete at the agreed coordinator cutoff, 15:05 Europe/Warsaw on
22 December 2026. No publication or integration approval.

## Verification

`export GIT_NO_REPLACE_OBJECTS=1`. Host HEAD `241054fb9e` is the assigned
checklist, **not** the build. Isolated x64 Linux Boat, no inherited account
environment, snapshots or monitoring. Private HOME, XDG and temp. Transferred
Git objects rather than reconstructing a stamp. In the actual review checkout
(path with a space):

```text
$ git rev-parse HEAD; git write-tree; git status --short
590d00a501afe8b07e31dfb26066639193de36ab
daad8abc88bd0e71ccb6faafee53ca1ae680693c
[clean]
$ pnpm install --frozen-lockfile
Done in 4.7s using pnpm v12.15.0
$ pnpm run lint
Checked 5561 files in 7s. No fixes applied.
Found 3 warnings.
Found 2 infos.
$ pnpm run typecheck && pnpm run build && git diff --exit-code
[0]
$ cd rust; cargo fmt --all -- --check
[0]
$ cargo build --locked -p squeal-cli --bin squeal
[0, target/debug/squeal --version: 0.2.0-beta.7]
$ cargo clippy --locked -p squeal-daemon -p squeal-remote -p squeal-cli -p squeal-engine -p squeal-policy --features squeal-daemon/dev-harness --all-targets -- -D warnings
[0, Rust 1.100.1]
```

Checked both SHASUMS for Node 22.19.0 and 26.13.0. No validation daemon in
the disposable checkout. Targeted review checks, not a local full suite.
From reviewed R4 `6f326fb8652b` and published beta.6 `6378196b52` the Rust
changes each span 491 files +60400/-1114. `662076ccf435` checkpoint,
`063c060692` unstamped integration. No beta.6 waiver. From `a9ea7ce872`,
non-doc changes only `.github/workflows/rust.yml` and three installer fixture
files. 60987 adds `-- --test-threads=1` to macOS only. Empty Bash array
elsewhere, same test command, features and matrix. From `b20115f15d`,
`git diff --check` clean. Read the entire delta: 504 in those three files
plus the R8 review. No shipped, installer, workflow, benchmark, deadline,
scoring or other fixture change in R9. No evidence that serialization fixes
the Darwin problems or that those failures are necessarily Darwin-specific.

### Exact push, attempt 1

Read the coordinator's job metadata and Linux evidence. No rerun.

| Workflow | Result |
| --- | --- |
| CI 51069926680 | 11 success including all six floor shards and 24/26, three skips (bundle bump, nightly, earlier proof). 157687626096 ran the four writer cases at 2526/2145/2804/2957 ms, 35 other skips in the 90. |
| Rust 51069994096 | Ubuntu x64 157687858097 **failed**, arm64 157687857835 passed. Darwin 157687857495 **failed**, deferred, not investigated here. |
| Parity 51069925964 | Six success including floor-first and dev-first native hooks and clone daemon, CLI/engine and kit. |
| Private 51069925979 | 157687620629 success. |
| Bundles 51070001254 | Four success. Linux x64 157687881617 and arm64 157687881628 including CLI, daemon, node:test and hook smoke. Coordinator verified both 46-entry manifests identical to R8 including native executables. No local arm execution. |

Only Darwin deferred by 65484. Retain the earlier platform failures:
portability through 468, R5 missing watcher, rollback/PTY, direct wait
and six relay failures, R6 real late direct read, changed boundary and
expired moving pass. R7 boundary 2517, movement 961 and early release
pace 902 ms, all timeout unsynced. R8 **serial** boundary 2518, movement
905 and pending control 6009 unsynced rather than pending, no verdicts.
See 506 and prior reviews. Serialization did not turn these green. No
Darwin testing here and no extrapolation either way.

## B1. Proven: required Ubuntu Rust job red

`rust/crates/squeal-cli/tests/status_wait/movement.rs:118-133`,
`a_cut_that_stops_moving_in_time_settles_on_a_fresh_read`.
Job 157687858097, lines 1495-1533: `372 passed; 1 failed; 3 ignored`,
exit 101. At :126 the assertion is strictly `< 2500`. Both wait and
selection actually reported **2500**, exit 0, settled, pass. Different
from returning a late timeout with no verdict. Both Ubuntu jobs required.

Real relay, no first error. Flip second checkpoint when the pass call
arrives in [0,1500) ms. Stats 5, Refresh 7+4, first moved proof 20.
Plain at 82/1162/1304 each +70, moved proofs 161/1243/1387. Last plain
2393+72, readers 2467+8, checkpoints 2484+1 and 2501+0. Visible fields
agree at revision 1, total 1, passed 1, failed/unknown 0, pending false.
Five starts. The exercised, moved, delayed and non-moved last proof checks
ran. The stricter `assert_fresh_cut` and count assertion after :126 did
**not** run. Don't certify the entire pair from truncated frame text.

This was the recheck of another moved pass before the last ordinary gap,
not a fresh entitlement to skip that gap. Roughly 1.1 s left, last whole
pass roughly 83 ms; the new pass took appreciably longer. The relay clock
precedes CLI `execute`, and counters truncate. 2501 on one does not date
receipt against the other. `socket/client.rs:147-163` checks deadline
through decode. `status_wait/mod.rs:89-93,209-235,269-289,318-325` also
checks the store and asks, guards expiry specifically for **noncurrent**
selections, and samples elapsed **after** the outcome. A timely coherent
reply can spend the last fraction before that sample. Late proof acceptance,
wrong result, and a particular scheduling cause are not established.

**Dispatch if authorized:** one status-wait investigator. Reconstruct the
four moved passes and variable final cost on one monotonic origin. Bound
wake slip, decode, store comparison, decision and elapsed sample separately.
Determine whether usable budget went unspent or only reporting crossed.
Require unchanged strict deadline, fresh proof, caps and negative controls.
57743 covered 489, not a sixth pacing change. No clamping, assertion change,
CI retry, inferred stable match or silent extension.

## B2. Proven: installed idle gate failed, cause unresolved

433 `4a498cfb2f:research/beta-7-package-r9.md`, 510 reduced
timeline and driver diff. `bash r6/one fast`. First failure, active A/B
on distinct bound guests, ten keys each and zero results. Attended CLI,
no guard, default waitMs 0, same owner 21553/start 99666 and registration
`dd758592`. Current revision 1 title running after the edit batch, no
result. **Not a restart.** CC2 needs main Stop to save the turn, including
on silence. 40230/48304 do not cover it.

* Dispatch 19.126. The 350 ms was before the Fast stopwatch and shell,
  not inside Stop. L1 20.120. Unclassified exchange 20.819-20.823 with
  eight pending tokens fits Stats, not eight wait admissions. Exit syscall
  21.507, host 21.525 silent 0. No parsed Fast preflight, Admit, retry,
  decision or Busy. Slow Prepare 21.706, waiter Prepare 21.883, Pending
  21.891. L2 at 20.313 was **not** enrollment. Neither 464 collision nor
  intended 463 order proved.
* A still in-turn from the first 21.531 sample through 84.629, no idle
  key observed. Release 24.619, completed FAIL `ece79eca30e4` 24.947,
  flanked by Pending. No wake. 178 Pending, refusal 4 on poll and cancel
  after SessionEnd, exit syscall 0, waiter streams unknown. CC3 silence
  mid-turn is correct. This did not demonstrate losing a saved idle debt.
  Current before wait 1. Failure first delivered by Read at 85.371, repair
  `fd211b5f` PASS once before wait 0, B quiet. Clean stops, marks, releases,
  no lease. Delivery later doesn't pass the idle check.
* `squeal-cli/src/hook/mod.rs:69,104`, `hook/provider.rs:98-105,237-289,323`,
  daemon `invocation/plan.rs`: normally pinned connection, CheckLaunch,
  preflight, register if eligible, Admit. CC1 fail-open exit 0 alone cannot
  establish End. Shell elapsed 2044 ms exceeds installed 2 s, not simulated
  30 s. Native budget 1800 ms from native origin, not dispatch. Even the
  successful prior cell took 2198 ms outside. Late `strace -f` can disturb
  timing. No numeric tags, exec instant, native deadlines or watchdog cause
  in the reduction. Not proof of a within-budget product regression.

**Dispatch if authorized:** one Fast-path investigation, starting at that
connection and the gap before observed preflight. Distinguish cancellation,
watchdog, stamp conflict, owner refusal and End commit with passive native
clock evidence. Preserve shell and native bounds, command order, first
attempt and actual outcome. No generic retry, instrumentation assumption,
new provider action or treating registration as a successful Stop.

## 497, 498, 504: R8 blocker closed

R7's failed Node 22 positive was real. Daemon launch didn't establish that
the detached Code writer was ready. The second scan was not recorded. Do
not assert it saw a late store. `pnpm exec vitest run test/cli/install-sh-rust.test.ts --reporter=verbose`
with real native binary, matching bundle, checkout prerequisites: **90/90 on
each**, no skips. Late, lost-daemon, main, linked ms respectively:
1930/1748/2029/2293 on 22, 1762/1422/1621/1696 on 26.

Independent scratch cases on Boat (`pnpm exec vitest run test/cli/r9.test.ts -t review9`):

* Replayed R8's Python 8 s sleeper with one `watch <cli> store-process
  <root> --store code` argument, after successful relative linked drain.
  Alive before teardown, no exit or signal in the **next** case, reaped by
  me. Both Nodes. The committed stdin sentinel also survives pre-ping loss.
* At the actual `readyWriters` cut matched both answering PIDs to kernel
  **WRITE** locks by `/proc/locks` and inode, one per worktree and Code,
  and the detached PID to its marker. Main and linked, both Nodes. One
  installation, both named, both ESRCH before `stores.closed` even exists.
  Not fallback success. The TS cases package the fixture launcher, not a
  new native binary; these are real TS writers and the real installer.
* Both Nodes: a TERM-ignoring owned child took the KILL path. A late import
  after closure failed before the CLI body. In the orphan case, my extra
  immediate ESRCH assertion **failed** on 22 (5/6 scratch, remote 2, job 1).
  `kill(0)` still succeeded. No live node or fixture home on inspection.
  A zombie can satisfy that probe. State at that instant unknown. Separate
  diagnostic checking actual `/proc` state and absence of write locks at
  closure saw ENOENT on both (1/1 diagnostic on 22, 6/6 scratch on 26).
  No evidence of a live writer. Do not promise immediate reaping of orphans.

`install-ts-writers.ts:59-99,132-246`: ready phase, private endpoint across
pings, root, worktree, version, PID/start, lock FD, foreground PID and
separate live store. Endpoint and incarnation changes fail rather than
restarting setup. The helper's FD check is not itself a lock proof. 5 s
startup, 20 s installer, 30 s cases. Late negative pauses before store-open,
lets scan one through, gates only inventory two, resumes, proves both ready,
then execs real ps. Only daemon on original list. Changed-list refusal 1
before drain (`install.sh:1442-1459`), no switch or launcher, same ready
identities after. No installer retry or fallback signal to resolve drift.

`install-sh-rust.test.ts:901-956`, `install-store-owner.mjs:1-17`: per-child
file URL preload, not inherited by installer or observer. Only main-thread
`store-process` registers synchronously **before** CLI evaluation. Closing
admission renames the private directory: creation already linked is in the
renamed set, later opens by the old name fail. Even if the marker write
hasn't returned, its name is visible. The unref'ed timer sends TERM only
to itself on positive closed-marker evidence. Missing marker grants nothing.
In `node window.cjs` on both Nodes, held my child inside the actual
preload's synchronous write after opening the marker, before returning.
Renamed the directory under a path with spaces. The closed set already
contained just its PID. Resumed, saw preload finish, then self-TERM.
No process-list target. Recorded PIDs used only to check death (a reused
live number could fail the check, not be killed). Cleanup registered before
awaiting spawn. LIFO: direct child handle TERM/CONT, timed KILL on same
handle cleared at exit, closure in finally, waiter for registered stores,
then sentinel, then home removal. Normal signals precede closure; if daemon
already dead still close. A wedged event loop need not execute its own timer:
that would fail the bounded check, not authorize signalling a stranger.
500's TS loaded-writers shell and 507's two previously observed Rust
`update::loaded` dash stubs waiting for a removed gate are separate held
fixture defects. Neither is one of the two installer writers. Do not kill
by name. No host fixture or host 446 rerun.

## Installed Linux x64 and interrupted work

Supplied 451, 458 and 475 archives matched SHA-256 (`6e198a54`, `62463988`,
`a8c10a35`). Used only the stable Claude archive from 433. Independently
compared the supplied installer to Git, hashed both Linux archives and
descriptors, `bash verify.sh r9`, `pnpm exec tsx scripts/package-rust-bundle.ts --verify --archive … --descriptor …`
on x64: schema 1, 0.2.0-beta.7, linux-x64, x86_64-unknown-linux-musl,
exact R9 commit. x64 archive `96c17a38ff22787726933e0ffa424fc985ea59efb88405e006030be6136bfdd7`,
binary `716f13e379588ad102bbff3f198a8bdc1a21396f28b81093a772735f9568c9bf`.
No substitution of the debug build for installed controls.

Adapted 458 `bash scripts/run <22|26> <fresh-label> r9 --trace --after 2 --delay 1.15`
with counted gated test-body entries, B Read, `--prior` on prior pass,
`--only-stop` and waiter-first dispatch on early, 451-style explicit
restart on interrupted cells. `python3 v/check.py` on retained events and
local trace summaries. No remote drop, extra Stop to arm or forced retry.

**17 setups, 15 armed.** Keep both Node 22 misses:

1. Cold A SessionStart waiter exited 0 after 217 ms. Ready, Stats, tag 12
   Busy, no Pending. Registration succeeded. Listed lookup-only baseline,
   no edit, End, debt or verdict yet. My requested overlap could not be
   established. This does not show lost delivery or failed registration.
   Source of Busy unresolved. No inference that delayed enrollment proves
   cold behavior. Do not turn Busy into a generic retry.
2. Delayed SessionStart after registration reached Pending but my pidfd
   setup failed before edit on a traced task ID. Both aborted setups got
   separate successful CLI stops on both roots. No measured edit repeated.

All armed: real native hook redirects over stable, baseline wait 3 and
listed, prior wait 0 where used. Running title, silent Fast and Slow (0),
A durable idle owing the full running key, one pending Stop waiter, no
paid view at release. First-seen fail at revision 1 or PASS -> FAIL at 2.
Current failure, same key, pending cleared before final named wait (1),
one transition, one A failure view and one delivery through two Reads and
peer Read, no A news to B. B's own header isn't a duplicate. Both stops 0.
First/prior key prefixes 22 `8d9c770fd/c4dfb2467`, 26 `e45c24d12/fac034c50`.

| Uninterrupted: exit 2 ms after release | 22 | 26 |
| --- | ---: | ---: |
| Ordinary first / prior | 357 / 252 | 403 / 244 |
| Sole Pending before End first / prior | 501 / 335 | 518 / 524 |
| Pinned overlap first | 451 | 407 |
| Stopped offline edit after prior pass | 460 | 233 |

Early checked Pending before the in-turn sample and only then sent End.
Ordinary A SessionStart waiters were already out. In distinct registered
controls, held the actual SessionStart waiter by pidfd, executable, cwd and
waiter FD. Two outstanding invocations. 12/11 Stop flock conflicts. Resumed
older waiter exited 0. Newer delivered. No change of owner or serving stamp
from arming through wake. For 465 stopped A, changed source offline after
saved pass, explicit start, changed A serving stamp with same daemon,
new body before release. Not a cold baseline.

Three interruptions **after** arming. Original `proof.py` unchanged-owner
assertions failed on these, as expected. Checked restart predicates instead
on the same events. Both A-only stops 0, same daemon PID/start and B serving
stamp, changed A serving stamp. Gated entries 2 to 3. One 26 SIGKILL via
pidfd after unique holder, start time, private executable, serve arguments
and fixture checks. No holder, then new owner and A stamp, entries 1 to 2.
Explicit start 0 each, actual replacement body at the interrupted key before
release, no further entry to completion. Old waiter 0, no view at completion,
first Read paid it once. Delay only under 40230/48304. Keep 398 first.

## Older blockers and cutover contracts

Read 430, its disposition, ADR 0006, beta-5-validation, beta-6 and R1–8
verdicts. The early challenge was not an approval. Preserve their failed
checks, including beta.6's mismatched checkout host, skipped work and
hook and clone timeouts. Its approval 29608 says nothing about this build.

* R1 B1, R2 B1, R3 B1: daemon and policy FIFOs no longer depend on
  `mknodat`, Linux-only host-runtime imports and helpers match procfs
  consumers. 459 keeps real FIFO and link refusal, mode and bound.
  R4 B1 (468): canonical fixture parent before deriving all recorded-store
  paths. Canonical and symlink TMPDIR, 4/4 each per Node including negative
  identities. No change to production no-follow, missing-file or WAL rules.
* R4 separate 469: journal deadline before the depth cut did not prove
  rejected coverage. In `registration/remote_retirement.rs:71-109` only
  extraneous complexity disabled. Hold committed Main, one active Code job,
  zero depth and one submission. Let real remote coverage enqueue, then
  retire behind it. Depth two, not finished, DB empty. Release, successful
  retirement, exactly one fence and the captured result key. Before-submit
  case still empty. Both paired tests passed in both orders.
* R1 B2 was a committed stable write after switch, not just a cached
  command. Keep live stable session refusal on both routes, then future
  command rewrite after SessionEnd. PID lists alone cannot fence loaded
  hooks. 426 requires fresh **exact-root** evidence in list and manual
  prune, not any sibling. Preserve startup pruning as a separate path and
  unknown-owner TTL. Keep singleton through final cleanup. The lock
  alone cannot prove freshness to stable forever. Preserve 439 default
  lint selection with another tool present. 427/449 use one proven absent label, not authority to
  stop a reused path. 450 requires pinned Shutdown, positive drained reply,
  no failure flags and exit inside the original group deadline. No native
  signal rescue. Preserve the 15 s bound, launch and runner modes, cached
  runner seals and exact stamp on rollback. Restart open sessions both
  ways. Do not promise safety for older direct commands without shared
  runners. No substitution of a retained plugin for this build. An unresponsive remote walk is not license for local
  results. Distinguish a timely client refusal and progress on other roots
  from provider cancellation. No activation of 355. Keep 419's startup
  race as a prior risk, not an observed misregistration here.
* R1 B3 is not R3 B2. Retain 442's transactional queued clearance only
  at accepted matching keys, 443's owed handover then fence, 448's
  refinement on inventory commit not revision admission. 394 handover
  isn't a blanket solution for edits before planning. 453 must fence the
  previous root owner before taking dead running work. No sibling theft or
  assumption about an ambiguous legacy heartbeat. 465 and 011 C4/16784:
  the restart ledger distinguishes changed saved inputs from an initial
  lookup miss. Stable leaving changed misses idle isn't the target.
* Preserve the parity startup failure before R2's nonce test, the 10 s
  historical handover teardown (456) and R3 shard failure. A late Ready
  without an active joined root is not service. A teardown timeout alone
  doesn't locate a failed handover. No retroactive green from new CI.

## 470 and 471: manager selection

`git diff --exit-code ace84ed8f3 590d00a501 -- plugins/{codex,codex-runtime,antigravity}`
empty against 0.1.812 (trees `eca88ae7`, `5d3ba88f`, `6e3ef29e`). Rebuilt tree clean. `node manager.mjs` in scratch
on both Nodes: evaluated ten compiled `squeal`/`ps` bootstrap templates.
The six Claude, Pi and OpenCode scripts after the retained initializer and
unbundled `dist` matched the Rust `NODE_SCRIPT` byte for byte. The four
stable scripts still enable all. No stable shim migration. This verifies
runtime text, not just that the source mentions Yarn.

Used verified Node trees in fresh disposable homes. Matching executable
returned without creating files. Missing configured executable on 22:
real Corepack 0.34.0, node/npm/npx/corepack/yarn/yarnpkg, **no pnpm**.
The stable script created a pnpm shim, still there with the same target
inode after the new script. On 26 only node/npm/npx. Exercised built
`managerEnv` and `runOutput` with minimal frozen locks, cold then cached
12.15.0 and 12.30.1, four successful installs per Node. Existing PATH
command exiting 37 ran once and surfaced that error. No fallback package
install. Preserve SSH readiness, Node, bundle/tree setup, pinned manager
if missing and frozen install order. This does not repair machines where
an earlier bootstrap already left the broken shim.

## 472 and 486 against 487: live observations

[472](../research/beta-7-stats.md) can reproduce refusal of a fifth
observer on a healthy four-slot lane shared with Files. The failed R4
settle is missing its frame. Don't diagnose loss or Busy from that.

`bash flat/go 22`, `bash flat/go 26`: extracted R9 workflow binary and
runner host, flat checkout `bench/*.mjs` plus `clone-socket.mjs` from
`rust/shims/client/socket.mjs`, no adjacent source. One node:test and five
linked peers. First `driver.status` settlement without a pin, verified
actual PID executable. Start peers serially, align five real CLI returns
at a barrier before observing anything new. Ten groups. Per Node:

```text
owner 1
{ ready: 6, ok: 50, busy: 8, roots: 6, owner: 0, cleanup: 0 }
stops [ 0, 0, 0, 0, 0, 0 ] exists false
```

Same PID/server. Thus eight exact Busy replies recovered in eight extra
reads, no extra CLI calls. Fixture outer 8 s per group, real 5 s cap.
`settle-stats.mjs:3-55`, `bridge.mjs:40-85`, `paired-start.mjs`: 54390
only on pinned Rust settlement. One additional tag 7 on canonical
`[1,server,false,0]`, count even a second refusal. Same endpoint, clone,
version, server and absolute wall and monotonic deadline. CLI and import
consume the 300 s. No bootstrap, ordinary Stats, EOF, other refusal or
malformed-frame recovery. After await, check live sibling pins, unique
active set, trace and host PIDs and explicit zero counters. Abort further
observation on sibling error. Not cancellation of an existing CLI.

## 473 and 474: expiry is not a second stop request

[473](../research/beta-7-serial-stop.md) did not identify R3's Busy RPC.
A parent exiting can trigger expiry even after quiet Stats. Main removal
isn't the end of side cleanup. On fresh roots with the unmodified debug
binary, `python3 direct.py 590d00a501 <version>`: one pinned Unregister
accepted, surviving pins stable, three clean writers, outer roots stop 0,
no middle CLI mark from raw RPC, socket gone, both Nodes.
`python3 serial.py 590d00a501 <version> plain` and `timed 3.009`: 0/0/0,
progressive marks, socket gone and lifetime free. Consumer gone / middle
tag 6 / Code release seconds: 22 `3.0765/3.0785/3.1227`, 26
`3.1375/3.3070/3.1855`. Second missed the window. Even the first dates
send, not admission. Six Code busy attempts each timed case, no writer
failure or ambiguity.

`service/registry.rs:169-219,395-445`: only an exact active target behind
one supervisor expiry may wait, outside the mutex, no renewal. Up to one
second inside the request, no extension across spurious wakes. Same
Ready server, literal root, registration and Arc identity, recheck time,
acceptance, lifecycle and exclusivity before mutation. Not a queue across
a second reservation. Shutdown notifies without stealing the fence. No
promise of cancellation on disconnect. `hooks/expiry.rs` reserves through
side cleanup. Release notifies on drop, including failure. Lost Lint after
Main must fail closed, uncertain retirement retains Draining or quarantine.
Dead sweep under `checkouts.lock` through `retire_nonblocking` keeps its
record of attempted work. Immediate refusal throughout common
`squeal/checkouts`, even explicit `--at`. No uncertain replay.

## 475 and 476: prior exit or new Close failure?

Retain R4's accepted Unregister but failed retirement. In the [R5
outage](../research/beta-7-package-r5.md#offline-stop-475-and-476-separate-finding)
A was bound, B first registered 1057 ms after edit, no revision or g2.
Not evidence of losing observed helper work. A's wakes did not restore SSH.
Source, new-test and lint waits 3. Neither result nor revival. Both roots
active by stop, clean replies, actual per-root marks, survivor pin, release
0 and no leases or final owner. No evidence there of each child status at
Close. Not the synthetic control.

`python3 probes/probe.py <rust|ts> <mode> <version>` with supplied 475
local peer, no guest. Checked SQL and mark files, not driver exits. Each
Node: Rust mix and single × edit and idle, mix-vitest, single-up and stable
TS mix-edit all stop 0. Rust single-reject and single-break **on Close**
stop 1 with no mark. Single-failrelease stop 0 despite provider exit 7,
not a successful release. Each of 20 invoked release once, zero results
and transitions. Success marks had hashed worktree filenames, positive
`at` and 40-hex `tree`, not inferred from absence of a process.

`connect/channel.rs:57-69,124-138,250-282` and `lane/sleep.rs`: only a
unique idle published session on local retirement with confirmed child
status on **first** loss strictly before shutdown and pump completion.
No upgrading EOF, timeout or unknown loss from later exit. Keep in-flight,
new Close, callback, comparison and consumed-completion errors. Public
close and shared close remain strict. No provider policy or verdict change.

## Joining the waiter and planner repairs

* 460, daemon `service/hooks/drive/idle/wake.rs:15-104`: Claude, fresh
  observation and confirmed Main movement **before** an offer. Poll an
  empty observation on the same clock, not the rejected draft. Abandon
  the read lease and rotate. Policy failure, refusal, missed output or
  uncertain commit are not movement. A lost offer doesn't spend a view or
  grant another delivery. Require original engine, generation, durable
  epoch, turn, key and receipt. Preserve cancellation before repark, 250 ms
  polls, 60 s news window and grace for touch only.
* 461, `native/admission.rs`: only a live, stamped main Wait may enroll
  during its matching End or RecordWait. Park one continuation without
  blocking the service on the writer. No SQL lease across polls. Duplicate
  Busy, old token Conflict after rotation, encoding failure cancels an
  unseen wait. No blanket lifecycle wait or re-admission. The attended
  and movement tests distinguish fresh changed pin from invalid read,
  expired window, separate session movement, changed key and lost offer.
* 463: keep the debug `tr4` and `p22green` in-turn misses. They don't
  show that an idle record was paid or lost. The injected p7 preflight
  Busy and f3 stamped Admit Busy identify possible earlier failure points,
  not B2's cause. R3 had a real debt. In 464 only live Slow stamp reads
  take the live requester path. Ran `pin_entry` Fast preflight and Admit
  versus Slow both ways, both running-key orders, idle poll and cancel,
  replacement and expiry. Genuine lifecycle mutation and bind conflicts
  remain refusals. Do not retry RecordWait or bypass comparison.
* 466, `hook/provider/handoff.rs:9-138`, `invocation/exchange.rs`: prior
  Pending displaced by confirmed Poll Conflict, lock still held, adjacent
  new turn verified after batch. Never inherit a continuation. Stop loser
  only, same Ready incarnation, registration, generation, turn digest and
  marker identity. No launch, up to 1 s inside original clock. Recheck
  stamp and cancellation. A same-turn loser does **not** retry even if the
  winning offer later hits rejected stderr. No notice from death, timeout,
  leave, ordinary unlock or an uncertain vote. A prompt, further turn,
  reopened generation, replaced pin, marker removal or intervening winner
  invalidates the grant. Covered shipping restart waiter and lock tests.
* 467, `assembly/{plan,writer,remote/mod}.rs`: consumption at a deciding
  publication, not warm provisional inventory. Retain `changed` across
  tentative acknowledgments. Separate hint to wake for new work. Exercised
  bind before submission, before ack and after ack, trusted hit reuse,
  unchanged dirty restart, first seed then edit, manual and clean revert
  with/without listing. Revert against the saved ledger needs retention,
  not an automatic walk on every reconciliation. Explicit wake can then
  decide. No duplicate schedule or broadening of initial lookups.

## 481, 484 and 485 against 487

481 changes the rename fixture's blob cardinality (`counted(4)`), not the
128 paths, both readers, staged intermediate counts, order of removal and
visibility, or 5 s bound. Keep R3/R5 floor timeout and closed DB errors.
A recount outliving teardown can explain closure, not prove a torn switch.

484 preserves the 100 ms primer then real body entry before timed spawn,
1950 release, 2500 wait, direct settled pass, child under 3000 ms, negative
1800/1500 and second short wait. Outside-tree consumption, read-only exact
new running key until reap. Bound publication by negative read **start**
and positive **finish**, not exit time or a read error. A bracket spanning
the deadline is inconclusive. This does not date the CLI's last read.

`tests/status_wait/relay/transport.rs:14-127`: force nonblocking acceptance
on Linux then restore blocking before cloning. Listener unchanged. Allow a
greeting-only ping, not a partial frame. Track forwarding, actual writes,
shutdown and first error. No early EOF credit; after expiry no-reply or
broken pipe needn't be a relay error but cannot prove a successful write.
All six boundary/movement cases require answered Stats and forwarded
Refresh. A late release can outlast Refresh itself. Do not claim a delayed
plain in that case. The moving controls require an **answered** delayed
Status (70 ms), successful Refresh and a real first flipped proof. Last
moved on perpetual movement, fresh complete written pair for a settled
result, crossing case no stale verdict. Keep 600/900 too. Local successes
don't cure B1.

485: on Linux `status_at/mod.rs` enables TS. Five `compare_live` sites:
`live.rs:104,223,320`, `live/regressions.rs:191`, `live/provenance.rs:14`.
Compare live stop, join pending, wait after stop, cap and background finish.
No R9 workflow or watcher change. Prior isolated production Parcel install
without scripts, actual subscription from bundle, no root tsx or packer
activation, not a Linux workaround. `tests/update/removed.rs:233-368`:
terminal stdin, prompt read independently before confirmation, stderr to
EOF. Wrapper 0, updater 1 and exact `squeal update: daemon inventory changed; check again`.
60/90/5 s. Third registration, four entries to five. Same server/PID and
previous active registrations. Changed set including removed label, phases
and pins unchanged through refusal. Same original listing, launcher bytes
and link target. Distinct from unreadable refusal, replacement protection
and successful restoration (WAL, version, TS pass and stop).

## 489 versus 488 and 490

Standalone `rustc --edition 2024 replay.rs; ./replay` on Boat. Compiled
R6 and R9 `status_wait/pace.rs` in parallel modules. Two unused-code
warnings on old module. 2500 ms, discovery 10, base 60, Refresh then two
plain reads after 1000 each, movement only at last cut unless stable.
Actual old and new **next pause** in ms:

| First / plain | Left | Cut | R6 | R9 |
| --- | ---: | --- | ---: | ---: |
| 400 / 20 | 50 | moved | end | 0 |
| 395 / 20 | 55 | moved | end | 0 |
| 290 / 60 | 80 | moved | 30 | 0 |
| 411 / 10 | 59 | pending | end | 30 |
| 260 / 60 | 110 | moved | 30 | 30 |

Swept 720,288 first decisions (0..2500 left, four page bases, nine call
costs, refresh/plain, stable/moved, wait/snapshot). 28,876 changed, only
wait tails. No snapshot change. Repeated movement, fixed 0..1000 ms work:
at most one immediate, max 8 starts at 2500 and 40 at 20000 (caps 8/44).
This sweep isn't a proof over arbitrary costs or non-paced operations.
10 ms starts, 1 ns less doesn't. `pace.rs:78-132` and `pace_final_tests`:

* Movement elsewhere may precede the selected publication. Keep the 30
  pause at 110/60, not 80/60. One immediate per wait, not per change.
  80 to 79 to 30 left can go immediate, 48, end, never immediate twice.
* Unknown first plain: one 60 allowance plus other work, not Refresh cost
  or one call per page. A cheap Refresh can hide an 85 pass. Even immediate
  cannot pay a 70 call in 65. At 425 after a slow Refresh preserve the
  option for 45 later. Stable 59/29 fits, 59/30 doesn't. Stable then moved
  can start at 60/29/28. Period still max(1000, base) on waits; 1200 base
  still pages at 1200 outside the tail. No busy loop. Wake guard again
  after sleep, including zero sleep. Keep the last cut on a late wake.
* No change to reader selection or proof. Missing proof isn't movement.
  Compare both checkpoints, live revision, phase, inventory, selection,
  rows and unchanged store before a verdict. Reject expired replies.
  `ask.rs:61-145` decides once, source readers promoted rather than forced,
  fresh read after mutation. Real 9 and 62 readers and manual exclusion
  separate from the pacing model. A correct snapshot isn't a timely wait.

## Installed and managed evidence, not reviewer reruns

433 **partial FAIL** at `4a498cfb2f`. Six driver exits 0. No fresh R9
conclusion about `r12`, `warmprior`, stopped `seen` or `fresh`, `outage`
and offline shutdown, `bound`, `first`, `post` or `drop`. No extra drops
by reviewer. Do not clear the three earlier traced 482 starts or the
279 ms prelaunch miss from a later successful list.

* `r11n` sole waiter first seen, idle `ece79eca`, exit 2, recovery
  `fd211b5f` before wait. `r11np` prior `33813478`, failure `63d097e7`,
  recovery `33813478`. Pending **after** idle. `r11s` SessionStart waiter
  exited before Stop. Pending after Fast send, before answer. External
  edit: new L1 34.52859 before older exit syscall 34.56231. Process
  overlap, L2 only at 34.57932, not demonstrated lock contention. Pending
  34.763 before send 35.320. Both `ece79eca` to `fd211b5f`, one alert
  each way, waits 1/0. None erases B2. Keep no-store watcher 1 and gated
  baseline 3 separate from actual title verdicts.
* Rollback: 446 refused live stable waiter 1 before switch, unchanged hook
  hashes. Successful switch only after SessionEnd. Mixed work **before**
  waits: title `8d2affd9` failed, independent `f3a3271f` passed, three B
  failures `38a9faad/76144465/787ef528`, unused variable and CC 25. One
  recovery each, repair `4689123c`, `a67b1f34/52a3c130/9b428918`, source
  1/0, new test alone 0. Rollback named missing B, both releases 0,
  restored hashes and 0.1.812. Cached native commands 127 after removal.
  Fresh stable real edits `6f93cb53/4c8151d5` delivered before waits 1/0,
  not just an old hit. Not the earlier cached stable write defect.
* R7 and R9 executables match, generated keys **do not**. Even the stable
  rollback differs. R9 six matching locks `249867f8`, dependency prefixes
  `a18c4bbb/74d5a3b3`. Generator is not a frozen lock from R7 or 502. No
  earlier comparable dependency digests. Neither input identity nor a
  change to key logic follows. No relabeling these as a matched rerun.

434 `4687b99458:research/beta-7-managed-r9.md`: positive
on both Nodes **with 9.39.5 only** (54157). Cold 28.554/19.176 s. Three
queued samples, zero B runs, same owned guest after A stopped, B verdict
and producer checks +13.485/+13.771 s. Each 6 pass 1 fail then 7 pass,
independent result retained, six current at both named waits, 1 then 0,
once-only transitions, stored 9.39.5 finding then clean, CC 25 to 1.
Stops, prune and deletion checked. R4 cold pnpm setup failed. R5 floor
9.39.1 failed before config import, no reused or dev trial there. Stable
shares missing `require.cache`. No claim that a loader substitution under
the same v6 identity preserves observations. Keep both failures visible.

### 501 and 502: two exit 3s, different waits

Read `f54be85196`, [501](../research/beta-7-post-loss.md) and
[502](../research/beta-7-stable-post-loss.md). First-connect R7 unbound
failure released g1 then acquired g3 after 60.014 s. Bound **before**
edit loss at 20.104, restored 95.131, A results 114.905 on original g1.
Both had repairs before waits 0. Neither answers this comparison. Nor does
R7's stopped edit: ledger and disk `8fb5c761`, saved pass `5a6a7539`,
changed offline source, revision 4 new serving A with B still live,
new run and notification before wait 1 for both `80f55de4` and never-seen
`254fcef6`. No manual start there, unlike my explicit-start control.

R7 post: **completed** title `80f55de4` failure and independent `7826ed73`
pass at 10.415, B failures 10.509, both batches before kill 11.181.
Restore 86.201, no new work proved merely by awake. Prior A and B
requests saw failures, separate new test 0. A repair 349.405, Vitest 255
already visible 350.032, not first detected by the 350.511 source wait.
G1 wake 380.077, Vitest back 380.917. Node-test unreachable since 381.249.
Earliest +30 there is 411.249. Wait returned **3 at 410.518**, 60.007 s,
11 unknown. Wake 411.962, node-test back 412.920. PASS `5a6a7539` saved
413.111 (+2.593), once on first Read 420.559, no second request. B repaired
before wait 0, same guests, good stops/releases. Not a missed last read.

A pump exit isn't a lane's `down`. In `assembly/scan.rs` Vitest first,
`not-planned` can end this scan before touching node:test. Incomplete
planning loses the cut, not the binding. One-second reconciliation doesn't
restart either clock. Two successive first losses on separate sessions
fit two 30 s delays. Wake count alone doesn't identify either triggering
call. Preserve 30/60/120/300/600, not an interrupted-run retry. A source
wait can `Refresh` and drive reconciliation. A problem precludes synced
selection. Even a promoted reader is queue-only `MoveUp`, not a forced
retry. No claim of unassisted recovery or a need for more calls.

Stable socket check miss, reversed acquisition, preparation anchor miss:
none measured a repair. In the actual ordered trial A pinned first, both
listed, title `80f55de46ccc` failed and `7826ed7381cc` passed, B failed,
alerts and nine completed runs before kill 7.456. Retain marker rename
ENOENT. Both exits 255. Restored after 75.032 s. A UNKNOWN before wait,
exit **3 after 382 ms** on repair, `5a6a75397e0b` unknown through three
Reads and stop. No wake. B inherited three passes, delivered once, wait
0. Stable stopped before the corresponding second wake. D13 applies to
**no repair verdict**, not identical causes or elapsed time. Rust held the
caller longer. Preserve both misses. 503 after 398. Not cleared by an idle
comparison, the stress decision, R9 healthy switch or an unrun R9 `post`.

### 492, 494, 026 D8.1 and 032 D15

[492](../research/beta-7-remote-survivors.md) saw two original hosts at
+133 s. [494](../research/beta-7-ssh-comparison.md) actually matched a
75 s isolated idle drop after both positive keyed lists, active identities
and zero results. Original runner PID/start pairs still present through
release +141.149 s stable, +140.333 R6. Two each. Stable shared one SSH
master, Rust used two direct connections. **D8.1 divergence**, extra SSH
processes and sockets, not extra runner count. No sampled child, child CPU
or storage-write increase for originals. R6 still had paired 8-byte node:test
traffic after release, unknown purpose, no ticks through +135. Not literal
inactivity. 15/3 client keepalives don't enforce guest EOF or server exit.

Stable misleading progress and no A result by 353.510 before named waits.
R6 failure and independent pass at 120.357 before requests. Degraded disk
warning 84 ms/sync. Repairs during waits, not before. R7 separately both
ready 17.607, drop 17.667, A results 108.620, both repairs and batches
before waits. Original pair still there at +145.259. One user tick and 16
small pairs by +135. No observed old test overlap or storage writes. Longer
co-residence than stable isn't proof of active duplicate work. Stops and
release succeeded; detached leases, no measured natural exit. 59498 fits
that observed idle retention and absent sharing only. Disclose both. 495
and 496 after 398. No safety claim for loss in flight, brief unseen work,
reusing a guest or the unmeasured R9 drop. Hold on insufficient evidence.

## 435. Failed comparisons stay failed

**R9 preliminary, not a report.** Coordinator owns default Boat pairs,
TS and Rust `590d00a501`, unchanged 24 steps, three repetitions, grouped
`ref,size-l`, `load-50,stress`, `wt-3`. TS first in first cell, Rust first
in second, fail fast. At cutoff the first reference pair matched 19 edits,
baseline and final key digests, clean `checkSession`, 16/16 pushes, both
500 current passes at revision 19 (52.286/55.212 s). Closed clean with
integrity, 3500 checks, 500 manifests, counts 501 each, impact 500, Rust
Stats Busy `[0]`. TS load-50 first exit 0 only. All other results pending
or unverified **here**, no Rust size-l or stress conclusion, score, median
or clearance. No benchmark rerun by reviewer. Keep any later failures.

### B3 from R7 and R8: one worktree, not stress

Rechecked retained `session-wt0.jsonl`, `cell.json` and reports
`35d6e7f463` / `252c7f0848`. First TS size-l leg each, no injected load.
Cold checkpoints passed. Same 19 edits and baseline `13cc8e61` as the six
R6 passing legs. Step 23 `f860ee68` revision 19, 2000 selected, exit 3,
pending, no verdict. Eight earlier pushes matched each.

* R7 300437 ms, 1404 current, 596 pending including queued `m10`.
  Later live and closed proofs both stale or missing `m10`. Cannot count
  all misses or infer completion.
* R8 300176 ms, 1804 current, 196 pending in a running tier. Both later
  checks passed all 2000 test files, 14000 checks and 2000 manifests, then
  failed: complexity 2001, CRAP and uncovered each **2000 not 2001**.
  One shared function plus 2000 module functions. Can't name the missing
  functions, say they coincide or distinguish missing from stale. Not a
  final digest, impact timing or retroactive on-time test verdict.
* Both logged session inactivity. CLI stop 0 meant no daemon, closed store
  and code integrity OK. Steal 22.54/11.60% is a confound, not attribution.
  No Rust measured on either schedule, each has 17 unrun legs. D13: record
  TS shortfalls for Rust follow-up after 398. Compare actual paired Rust,
  not machines, policy or R6. No TS repair, stress waiver or implied match.
  R6's complete scheduler still had slower PostToolBatch (size-l p95
  251 to 1088 ms). R8 separate ref score 87 to 91 masks 125 to 342 ms.

### Startup and broad-edit stress are distinct

R2 `112085c2a870` TS **startup**: retained `cell.json` wt0 checkpoint at
revision 0 exited 3 in 600521.53 ms. 200 done, 200 running (160 ended
without confirmation), 100 queued. Publication around 137 s, first result
404 s. No wrong verdict or failed write shown, no lost sampling interval
that explains the time, store/code intact. CPU work still progressing
under load is compatible with a capacity miss. One sample, no completion
proof, no Rust stress leg. Not evidence of a current correctness regression,
not excused and not a clean startup. No rerun. R4/R5 invalid Stats at peer
4 also preceded sessions. Neither is the following failure.

491/493/509: used Python on saved `cells/stress@*-r1/{cell.json,session-*.jsonl}`.
Compared **full** hashes in order (`f860ee68`, `4ca8bdc6`, `e452288d`,
`1686d075`, `d487fd1c`, `d2f00595`). Exactly m0 through m499 per root.
All five schedules at step 23, same six `src/core.ts` edits under full
load on four cores, revision 19. All six waits per row **failed**, 300 s,
exit 3, none. At individual cutoffs:

| First leg | Current passes wt0..5 | Further failure |
| --- | --- | --- |
| TS main `5ccbbc7cc169` | 4/4/4/81/4/4 | two earlier break timeouts too, lost daemon during idle |
| TS R1 `f5d84456cfeb` | 4/4/4/105/4/4 | lost daemon during idle |
| Rust R6 `14073f2a7746` | 404/404/404/404/204/204 | no additional proof miss |
| Rust R7 `a9ea7ce8727c` | 399/404/204/404/204/204 | live check failed |
| Rust R8 `b20115f15dd4` | 404/404/204/404/204/204 | live and closed checks failed |

45436 extends only to the TS broad misses and consequent idle exits. TS
neither reached closed proof nor demonstrated the same cause. On each
Rust leg: all 48 prior push checks matched, no wrong verdict. No second
run request. Six clean CLI stops, closed, integrity OK and zero foreign
key violations. Post-hook and pre-shutdown Stats zero owner and cleanup
failures and no failed or ambiguous writes. No TS stress leg on those
builds. No scorecard repaired by a later sample.

1. R6 [491](../research/beta-7-broad-stress.md): active children 68-123 s
   after their own cutoffs. Live proof then closed 3000 current passes,
   21000 passing checks, same revisions. 58756 fits. Not a 489 tail fix.
2. R7 `b71eb077bf`: extra 120 s live check failed on wt5 `m0`, originally
   pending at revision 19. Its execution trace 204 to 404. Closed copies
   prove 500 current passes and 3500 checks on **each** root at revision
   19, matching keys. 62579 fits both misses. Doesn't date publication
   before shutdown.
3. R8 `ecc5038819`: waits 300082/300078/300015/300000/300000/300000 ms.
   First three unsynced, others pending. First two had 96 stale passes
   each, not current. Live and closed **both** stopped at wt4 `m17`,
   revision 19, in the original 296 pending. Earlier roots proved complete,
   including those 192 stale observations. Path order proves m0..16 on
   wt4, including previously pending 0/1/4/11/12/15. Not wt4 witnesses or
   later files. Trace 204 to 404 there, still executing. Checked
   `samples.json` relative to `lastStop`: 39 children of host 129056 in
   the late burst, last at +122.825 s, inside that root's CLI stop 183109
   sampled +122.423 to +123.028. More than a live daemon, not a test
   identity. 66144 fits this active shutdown only. **Completion unknown**
   for wt4 and wt5, no final impact, no count of all missing rows and no
   claim of inevitable recovery. Keep eight failures.

All exceptions are Linux opt-in beta.7 limits here. No deferral for a
stall, loss, false verdict, insufficient evidence, startup, normal load,
CI, B1 or B2. Retain the three failed Rust scorecards, investigate 493
after 398 and compare each new leg independently.

## Independent verification details

Disposable checkout only. Matching built host and paired Node executables,
22 first then 26 first. `cargo test --locked -p squeal-<crate> <target> -- <filters> --test-threads=1 --nocapture`,
daemon `--features dev-harness`. Explicitly selected prerequisite tests,
not a workspace run. Each order:

```text
cli --bin squeal update::active::recorded::tests             4 + 4 alias
policy --lib refusal_tests                                    7
daemon --lib remote_retirement --ignored                      2
cli --bin squeal status_wait:: lifecycle::native             60
cli --test cli status_wait:: status_at::live update::removed 64, 3 ignored
cli --test cli status_wait::readers --ignored                 3
remote --test remote agent37::node lane::{close,concurrent,lifecycle,peer} connect::transport::loss 30
remote --lib connect::channel::tests                          2
daemon --lib stop_expiry driver::idle control::slow waiter_lock retirement_drops_certain --include-ignored 96
daemon --test hook_protocol waiter_lock                       8
daemon --test hook_process endings::slow history::idle fixture::start codex_quiet_and_interrupt history::arrival --ignored 21
cli --test cli daemon::restart::{waiter,handover} remote_walk update::channel remote::pools::native run::owed 28
engine --test assembly remote::routing ignored_seed owed recovery --include-ignored 88
```

All above passed, three ignored readers run separately as shown. Direct
body-entry clock and CLI durations (ms, rounded):

| Node | Spawn | Release | Consumed by | Absent start | Present by | Reaped | waitedMs |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 22 | 0.36 | 1952.51 | 1954.19 | 2033.25 | 2038.76 | 2086.64 | 2078 |
| 26 | 0.36 | 1950.79 | 1969.26 | 2036.03 | 2041.32 | 2084.10 | 2079 |

Both before deadline. Both late boundary trials had Stats, two expired
Refresh, no completed plain call, no relay error. Crossing variants at
about 1350 and 1450 ms also logged no completed plain. Both last-second
positives and all three movement cases passed locally, including B1.
Six-second pending test required reason pending, at most 20 reads and a
fresh pass after release. These were independent controls, not CI retries.

417 Rust passes per order including repeated alias tests. Separately,
`pnpm exec vitest run` with these explicit paths: 14 files, **137 passed**
per Node, in addition to the 90 installer cases.

```text
test/runner-host/remote/{providers/agent37-node,providers/bootstrap-node,package-manager,tree-install,connect-setup,lane-install,lane-setup,remote-setup}.test.ts
test/cli/install-sh-native-stop.test.ts test/version-sensitive.test.ts
test/bench/{bridge,settle}.test.ts test/code/pass/staged.test.ts test/keys/key-format.test.ts
```

### Additional challenge controls

Separate disposable tests only, not attributed to the clean-checkout run.
No product source changes. `cargo test --locked -p squeal-daemon --features dev-harness --lib --test hook_protocol -- review9 --test-threads=1`:
**2 library and 1 protocol passed per Node**.

* Joined 461 and 460. Hold Fast End at Main, first Wait Pending, duplicate
  Busy, rotate once, release writer. Confirm saved running key, finish
  test, change Main via another session at fresh pre-offer comparison.
  Pending rotates again. Old token Conflict, same key still owed. Cancel
  leaves it owed and invalidates the new token. In the other branch one
  accepted wake clears it without a second Admit.
* 466: deliberately mismatched contender before and after the matching
  transfer. No consumption by a mismatch, no acquisition during handoff,
  no reuse by the third contender after unlock.
* 474: hold supervisor expiry past a 100 ms Unregister deadline, release
  into a foreground change. Unavailable for expired caller, Busy for new
  one, target still active. Ordinary controls also exercised shutdown,
  second expiry, replacement, lost Lint fence and checkout sweep.
* Node 26, adapted 475 `mix-vitest`: previous Vitest exit 255 followed by
  **another** lane rejecting or breaking on Close. Both stops 1, daemon
  cleanup failed, marks 0, results and transitions 0, one release each.
  A prior exit did not hide the second failure.
* Node 26, instrumented just the late installer invocation with
  `strace -f -e trace=kill,tkill,tgkill`. Linked refusal passed, 1 selected
  of 90. No such signal call. Not a trace of teardown or the positive drain.

Restored scratch tests. Boat HEAD exact, `git status --short` empty. No
live fixture process or installer temp home in final sample. Verified
sandbox deletion completed. No raw traces retained.

## Handoff

Host docs worktree only, `squeal checks` listed zero test files.
`squeal status --wait 60000 docs/specifications/032-rust-core/reviews/beta-7-r9.md`:
exit 3 after 60 s, remote dormant, tests not listed, **unverified**. No
provider start, full suite or retry. This is not the staged CI failure.

Hold R9 on B1 and B2. Keep 504 closed on this evidence. No other blocking
finding or cosmetic change requested. No change to a reference surface.
Keep the incomplete 433 and 435 record, failed measurements and managed
version distinction visible. Any successor still needs an independent
review, both Ubuntu checks, verified Linux payloads, complete installed,
managed and paired evidence at its own stamp, and a fresh D15 assessment.
398 remains first after any authorized beta.7. No TS change or waiver for
an unmeasured, different or worse Rust outcome.
