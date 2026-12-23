# Beta.7 candidate 8: independent review (032-432)

**FAIL `b20115f15dd4ced4b2f3acc513bb041ed8b76a44`. One proven Linux blocker.**
498 kills an unrelated process even after a successful install. This is the new
fixture, not the installer. Serial Darwin still fails three wait controls.
Operator 65484 defers macOS for Linux beta.7 only, not a Linux failure.
TS size-l missed its bound and later code checks. The measurement gate
remains failed, not a Rust finding or a requirement to fix TS. No repair
or later stamp is covered here.

## Verification

Checklist `c7a490a49bbf1fb71bb21cff7150a5167621ea79` only. `export GIT_NO_REPLACE_OBJECTS=1`.
Fresh Linux x64 Boat, no inherited environment, snapshots or monitoring. Private
synthetic roots, homes, XDG and temp. In the actual check checkout:

```text
$ git rev-parse HEAD
b20115f15dd4ced4b2f3acc513bb041ed8b76a44
$ git write-tree
92f59dbd7ea83515e05fdbe599b847f039739853
$ git status --short
[empty]
$ pnpm install --frozen-lockfile
Done in 2.9s using pnpm v12.15.0
$ pnpm run lint
Checked 5555 files in 4s. No fixes applied.
Found 3 warnings.
Found 2 infos.
$ pnpm run typecheck && pnpm run build && git diff --exit-code
[0, no plugin drift]
```

First setup exited 1: rustup installed the pinned toolchain then failed its
self-check under isolated HOME (not installed there). Confirmed active Rust and
Cargo 1.100.1 before testing. In `rust`, `cargo fmt --all -- --check`,
`cargo build --locked -p squeal-cli --bin squeal` and
`cargo clippy --locked -p squeal-daemon -p squeal-remote -p squeal-cli -p squeal-engine -p squeal-policy --features squeal-daemon/dev-harness --all-targets -- -D warnings`
all exited 0. Both checkout CLIs reported 0.2.0-beta.7.

Read all four changes from `a9ea7ce872`, +816/-16. `git diff --check` clean.
R7 review, Rust workflow, installer test and new helper only. 60987/61400:
no changes to shipped inputs, assertions outside these cases, product TS,
installer or pace. 499 changes only the final macOS test invocation by
`-- --test-threads=1`. Same matrix, Linux arguments, selectors, harness
features, concurrent workloads, deadlines and strict warnings. A serial pass
cannot explain a parallel failure. Compared with reviewed R4 `6f326fb8652b`
and beta.6 `6378196b52`: each Rust delta 491 files +60400/-1114. Checkpoint
`662076ccf435`, unstamped integration `063c060692`. No beta.6 waiver carries.

`git diff --exit-code ace84ed8f3 HEAD -- plugins/{codex,codex-runtime,antigravity}`
(at candidate) empty. Compared staged installer with Git and all four workflow
51054318950 manifests with R7 51032180966. Same 46 entries per target, native
included. Commit metadata is not payload identity. Independently checked Linux
x64 SHA-256 archive `6cfed883e2da247a628cfbc991daf48d96d20e5d862a9305efd5377b564c46ab`,
descriptor `82ea71875862209e4f9b0d4bd0cadf67c820864b08692947a86daa9d4c5a512e`,
`bash verify.sh r8` and `pnpm exec tsx scripts/package-rust-bundle.ts --verify`
against exact version, platform and commit. Other package verification by coordinator.

Documentation checkout only: `squeal checks` listed zero test files.
`squeal status --wait 60000 docs/specifications/032-rust-core/reviews/beta-7-r8.md`
exited 3 after 60 s. Revision 7 not listed, remote dormant. Affected result
**unverified**, separate from the staged checks.

## B1. Proven, blocking 498: an argv suffix is not ownership

`test/cli/install-ts-writers.ts:124-144` always scans for a detached writer in
`finally`. Even after proving both real processes dead it calls `killProcesses`
on *every* flattened command ending in the CLI/store suffix.
`test/daemon/strays.ts:105-149` reads `ps -A -ww`, ignores executable, argument
boundaries, parentage and creation time, sends TERM by PID and escalates after
five seconds using liveness. Knowing the exact private path does not make an
observer a fixture child. No PID reuse, symlink or fabricated ps output needed.

Minimal scratch reproduction on Node 26.13.0, checkout path with a space.
Append two cases to `test/cli/install-sh-rust.test.ts`, sharing `observer`.
In the first:

```ts
const f = tsLaunch("linked");
await drainWriters(f, version);
const cli = resolve("plugins/claude-code/dist/cli/squeal.mjs");
observer = spawn("/usr/bin/python3", ["-c", "import time; time.sleep(8)",
  `watch ${cli} store-process ${f.root} --store code`],
  { cwd: "/tmp", env: { HOME: "/tmp" }, stdio: "ignore" });
await once(observer, "spawn");
expect(process.kill(observer.pid!, 0)).toBe(true);
```

The pattern is **one argument**. No fixture access, lock or socket. Let
`onTestFinished` run. In the next case require `observer.signalCode` null
and retire the sentinel. `pnpm exec vitest run test/cli/install-sh-rust.test.ts -t 'review8 unrelated'`:
1 passed, 1 failed, observer alive before teardown, then **SIGTERM**.
The parent reports a separate reproduction on both Nodes, including early
failure. The other risk, PID reuse between enumeration and either signal, is
plausible, not needed to prove this defect.

**One-worker fix (504):** track the actual owned store from launch, including
before any successful ping. Revalidate incarnation before each signal, including
escalation. Fail closed on ambiguous ownership. Test unrelated suffixes, spaces,
pre-ready failure, paused startup, already exited and normal teardown. Retain the
real inventories, lock evidence and deadlines. Do not change the installer.

### What 497, 498 and 500 establish

R7's positive Node 22 drain failed. Starting the daemon does not establish that
its shared Code writer has arrived. A late store fits the old observation but
the second inventory is missing. Do not reconstruct it as fact.

`pnpm exec vitest run test/cli/install-sh-rust.test.ts --reporter=verbose`
with real native binary, checkout host and packer: **89/89 each**, no skips.
Late/main/linked ms: 1239/1275/1199 on 22.19.0 and 1149/1142/1072 on 26.13.0.
`readyWriters` pins private socket identity across pings, schema, version,
root, worktree ID, PID and start, ready phase and open lock FD. Distinct live
holders including the foreground child. `holds` proves the answering PID
has the lock file open, not kernel lock acquisition on its own. Both PIDs
reported on one real switch,
current link correct, foreground ESRCH and store no longer live (not a promise
of immediate zombie reaping). Five-second setup, 20 s installer and 30 s cases.
No observed writer or fixture home left in these positives.

Negative: paused daemon holds worktree lock, first scan lists it alone, gate
holds the second real scan before exec of system ps. No store socket yet.
Resume and prove both writers before letting it proceed. `install.sh:1442-1459`
refuses drift before drain. Exit 1, no current or launcher, same two ready
identities still holding locks. Independent Node 26 installer-only subprocess
trace: no nonzero signals. Scratch forced failures before readiness in both
layouts and while paused (three intentional failures per Node) left no such
writers or homes. That does not clear B1. No retry. 500's separate loaded-hook
fixture can leave a shell stub, neither one of these two writers nor evidence
of a real installer leak. No host rerun of 446.

## B2. Proven: Darwin still fails three wait contracts (deferred)

Coordinator-supplied push metadata and job logs at this SHA, attempt 1:

- CI 51054198686 succeeded. All six Node 22 shards, Node 24, 26, export,
  aggregate and publish succeeded. Bundle bump, prior proof and nightly skipped.
  Job 157633698984 reports 35 skipped of 89 installer cases (existing native
  gates), **not** 498: late/main/linked passed in 4665/4500/4106 ms. Local
  execution with prerequisites above. Neither test run checked the observer.
- Private 51054198638 and four bundles 51054318950 green per coordinator.
  Parity 51054198626 all six passed, including both clone and hook orders.
- Rust 51054198676 **failed**. Ubuntu x64/arm64 passed. Job 157633695681
  used the new serial macOS 26 invocation (lines 989-991). CLI **349 passed,
  3 failed, 3 ignored**, 999.15 s. No credit for later unrun targets.

Read lines 1619-1675 against `rust/crates/squeal-cli/tests/status_wait/`.
All three selections say timeout, exit 3, unsynced, result none.

1. `boundary.rs:184` expected 0. Stats 22 ms. Refresh at 30 expired,
   another at 1782 +611 across release at 2079.51. Readers 2397 +46.
   Checkpoints 2454 pending then 2464 pass. Status at 2474 expired.
   First saw increased pass count 2497.31, waited 2518. No completed plain Status.
   Stats started before 23 ms. Even removing post-proof sleep, 2464+70
   exceeds the <2523 cutoff on the relay clock.
   Right not to accept a split proof. Wrong to count this as settlement.
2. `movement.rs:60`, 900 ms. Stats 17 +1. Refresh at 29 expired. No
   answered Refresh, no moved pair. Waited 905. A current stored pass in
   both cases is not the selected verdict. This case never demonstrated
   the 600 ms delayed Refresh to 70 ms plain replacement it was to test.
   Neither relay reports a first error. EXPIRED alone tests the envelope
   at inspection. With drain, open calls and no relay error,
   `relay/transport.rs:76-108` indicates complete upstream writes and EOF
   before reply, not dispatch time or cause. Starts precede the delays.
   No injected delay on boundary Refresh.
3. `pace.rs:117` **new red**. Four running and eight pending, but reason `unsynced`, not
   `pending`, after 6009 ms. Assertion precedes read-count extraction and
   post-release settlement. Not evidence of >20 reads or early return.
   Selection detail is consistent with a successful overlay followed by a
   lost proof or marker disagreement. Neither that nor a single stalled
   initial Refresh is demonstrated by timing.

R7's first two gates still red. R7 short direct 200/900 and R6 direct
1950/2500 now green, as are the late and moving negatives. No positive
Darwin publication timestamps inferred. 499 neither removed workload nor
isolated a common cause. R6 direct had a pass visible at 2372.56 and
R6 movement actually wrote the flip. R7's short direct red lacked commit
timing. These are not interchangeable. 57743 covered 489 only. As in 505
`d738d5b908`, local first Refresh can have the 750 ms cap. Failure means
no promotion to plain Status yet. The 1752 gap is start-to-start, not
measured daemon time. Preserve these failures, including earlier parallel
ones, for the deferred macOS work. 65484 does not establish a Darwin-only
cause or relax Linux controls.
**Bounded next investigation if approved:** bracket actual request forward,
response and interruption, remaining budget at wake and per-pass proof, plus
last synchronized vs returned selection on the pending case. Separate a lost
Refresh from a late publication or too little time left to prove a result.
Keep all three failures. No deadline, reason, selector or retry changes.

### 489 versus 488 and 490

Independently compiled a disposable driver importing R6 and R8 `pace.rs`
(`rustc +1.100.1 --edition 2024 replay.rs && ./replay`). Wait 2500, discovery
10, base 60, Refresh followed by two plain passes with 1000 gaps. Whole
plain work as below, plain call 2. Only last cut moves unless marked stable.

| Refresh | Plain | Left | R6 next | R8 next |
| ---: | ---: | ---: | ---: | ---: |
| 400 | 20 | 50 | end | 0 |
| 395 | 20 | 55 | end | 0 |
| 290 | 60 | 80 | 30 | 0 |
| 411 | 10 | 59 stable | end | 30 |
| 260 | 60 | 110 | 30 | 30 |

The last pause matters: movement might be another file's and a selected
pass at +15 could miss an immediate cut. Stable admission below 30 budget
requires the **whole** pass after sleep and at least 10 left. `may_start`
accepted 10 ms and rejected 1 ns less. Rechecked on actual wake including
zero sleeps. A late wake keeps the cut to timeout. One immediate moved
recheck total, not per alternation. Independent successive budgets
1730/425/355/45 gave sleeps 865/30/285/0. For the first plain call the
Refresh is fallback, half-remaining reserve capped at period, tight test
charges one 60 plus other work and cushion, not 60 per page. Neither cheap
nor slow Refresh guarantees a subsequent answer.

31,485 of 720,576 first decisions differed (0..2501 ms, four page bases,
nine costs, Refresh/plain, moved/stable, wait/snapshot). Only last-period
waits changed: immediate movement or a newly feasible sleep and pass.
No snapshot difference. Continuous movement with fixed costs 0..1000 and
bases 60/120/600/1200 gave maxima 8/40 starts for 2500/20000, at most
one immediate. The unit test start caps are 8/44. Neither is a store read
count. Real `tests/status_wait/pace.rs:125,267-268` caps pending at 20 reads
in 6 s, moving at twice elapsed whole seconds plus six.
`status_wait/mod.rs:209-235,270-330` requires this pass's before/proof,
revision, file counts, selected rows, phase and unchanged store. A missing
proof is not movement. A changed cut is not promoted, even with cached
passes. Expiry cannot turn an unasked noncurrent selection into settlement.
Reader promotion still needs the live reader cut. No extra allowance for
failed calls, snapshots or crossing the deadline. None of this proves the
positive Darwin budgets fit.

### 481 and 484-486 versus 487

- 481 shares four input blobs only for the rename recount. Still 128 paths,
  two readers, intermediate visibility, removal before switch, same 5 s.
  R3/R5 Node 22 timeout and subsequent closed DB remain failed. Counting
  outliving teardown can explain the latter, not establish a torn switch.
- 484 preserves 100 ms primer, external body, consumption and actual
  1950 release target, 2500 wait, <3000 child, separate 1800/1500 negative.
  Read-only observation of the changed running key through reap bounds
  publication by negative **start** and positive **finish**, not the final
  client read. Boundary's count is weaker. Relay resets accepted streams
  to blocking before cloning, distinguishes greeting-only from partial
  frames, retains first error, requires Stats answer and forwarded Refresh,
  drains separately. Success needs written replies. Movement checks a real
  changed pending bit, answered delayed Status, fresh pair on settlement,
  final moved proof on perpetual movement, not just arrival inside a window.
  The R5 empty-timeline failure is not what the two R8 logs show.
- 485: Darwin exercised Python PTY and frozen isolated production Parcel
  2.6.0 with scripts off, root modules and tsx absent. Resolution from
  CLAUDE bundle, actual subscribe/unsubscribe, link left for Cargo.
  Job lines 1474-1502: all five `compare_live` callers passed with those
  prerequisites: live parity and stop, join pending, wait after stop,
  cap timeout, background completion. No evidence of enabling packer-only
  tests. Lines 1587-1589: three removal tests green. `update/removed.rs`
  drains the exact non-newline prompt, adds third root, compares four to
  five entries on pinned server/PID and prior active registrations. PTY
  wrapper 0, updater 1 and exact `squeal update: daemon inventory changed; check again`
  through EOF, 60/90/5 s limits. Original listing, launcher bytes and link
  target retained, changed inventory including removed label and all tokens
  unchanged after refusal. Distinct from unreadable refusal and successful
  WAL-preserving rollback through restored TS pass. 486 below.

## B3. Proven failed scheduler gate, not a Rust regression finding

435 `252c7f0848` (worker @1825.186), `bench/boat-run.sh --ref <R8> --rust <R8> --steps 24 --repeat 3 --cells size-l,wt-3,load-50`
exited 1. Checked the saved cell and session. R8 TS size-l repetition 1 step 23, same `f860ee68`,
revision 19, **300176 ms**, exit 3, 1804 current, 196 pending of 2000,
no verdict. All 2000 selected, including pending `m10`. 27 ended is not
27 more confirmations. All hooks exit 0, eight matched pushes. Both 120 s
follow-up and closed proof failed: CRAP 2000 expected 2001, uncovered 2000
expected 2001. `paired-start.mjs:96-99`, `evidence.mjs:69-167,214-285`:
reaching those counts means testProof and coverage succeeded, 2000 files
current, 14000 passing checks, 2000 manifests, revision 19, 2001 complexity.
Not proof at timeout, nor proof which function(s) were absent, stale or
nonpassing. Daemon last sampled +35.07 s, stop client first +120.29 s.
Stop 0 meant no daemon. Closed, integrity and FKs OK, no logged write or
lock failure. No final key digest or impact. No Rust measurement on this
pair. Other 17 legs unrun, including wt-3 and load-50. One root, not stress.

R8 first reference pair only: matched baseline, edits and final keys, 48
steps and 16 pushes, both 500 current passes at revision 19 (TS 48.170 s,
Rust 55.553 s), Stats Busy [0], clean stop, closure, integrity and impact.
Not the paired medians or the remaining gates. No substitution of R6 scores.

Read `35d6e7f463` cell and session. R7 TS size-l first leg failed after
300437 ms. Same step/hash, 1404 current, 596 pending. `m10` queued in the
original selection, missing in both later proofs. Eight matched pushes,
stop 0 with no daemon, integrity OK. No Rust counterpart. R6 `20dc2fd4fe` passed three
pairs with matching baseline `13cc8e61` and all 19 edit hashes. Same TS launcher and
bundle across these three stamps. Those passes, CPU steal and plain Vitest timing don't resolve it. **Keep both scorecards
failed.** D13: document, do not fix TS. Isolate time in the queue, actual
execution, publication, exit and remaining work from retained evidence.
Require a new authorized 435 comparison for a release stamp. No current
Rust parity claim or stress exception.

### Three distinct stress failures

1. R2 `112085c2a870` TS **startup**: `INCOMPLETE.md`, only wt0. Exit 3 at
   600.5 s, 200 done, 200 running, 100 queued. Publication by ~137 s and
   first result by ~404 s, continued CPU work, no reported writer loss,
   store/code checks OK. No sibling workload, Rust or broad edit yet.
   No evidence of a current correctness break, wrong verdict or completion.
   No rerun or waiver.
2. 491/493: checked actual first-leg session selections. All six step-23
   `src/core.ts` edit hashes agree across TS main `5ccbbc7cc169`, TS R1,
   Rust R6 and R7. Prefixes in order: `f860ee68 4ca8bdc6 e452288d 1686d075
   d487fd1c d2f00595`. Each selected exactly `test/m0.test.ts` through
   `test/m499.test.ts` and exited 3 without a verdict. Main and R1 had
   four current per root except wt3 (81/105). Main also missed two earlier
   breaks. 45436 concerns only TS broad timeout and consequent idle exits.
   R6 current 404/404/404/404/204/204. Child work sampled 68-123 s beyond
   timeouts, 48 pushes correct, six stops 0 and later 3000 current passes.
   Not a missed last read. Different schedules, not a speed comparison.
3. `b71eb077bf`: **R7 failed both** 300 s broad and subsequent 120 s live
   proof. Six starts settled, no Stats Busy. My extraction from `cell.json`
   and six sessions: revision 19, 300000/300000/300000/300100/300014/300000
   ms, 399/404/204/404/204/204 current. Eight earlier push checks per root
   true, no hook failure. Missing `532ee6bb920d68ac/m0` is wt5's original
   pending selection, not another edit. Execution grew 204 to 404. No new
   test request. Six CLI stops 0. No owner/cleanup failures, three integrity
   checks OK. **Closed** proof only: six times 500 current passes, 3500
   checks per root, status and store revisions 19, each keys digest matches
   R6. No evidence that all passed before shutdown. No other error outside
   these misses. 58756 and 62579 permit deferring precisely this late
   completion and same-edit live miss for opt-in beta.7, with both failures
   disclosed, after 398. Not R8 evidence or a scoring change.

## Installed remote evidence: three different loss points

Reviewed reports, no reviewer SSH drops or live access. R7 installed report
`f54be85196`, 501 and **final** stable 502 at `79eb2d5bd6`. Setup-only
`13584a2d96` and reversed guest order do not measure recovery. The corrected
stable control ordered acquisition for A/g1. No conclusion from driver exit.

- R7 first connection dead: no bound g1 runner, release then g3 ~60 s later.
  Bound loss **before edit**: g1 killed 20.104, edit 20.463, restored 95.131.
  First pair of wakes 33 ms apart then ~30/60 s gaps, results 114.905.
  Same guest after binding. Both cells reported A title failure and separate
  new pass, B three failures, one failure and one recovery batch each,
  source waits 1 then 0, lint and complexity. Neither is the next case.
- R7 **post-edit**: A title fail and independent pass at 10.415, B failures
  10.509, both alerts complete before kill 11.181. Restored at 86.201.
  No interrupted test established. Repair at 349.405. A lost listing before
  the source wait, which ran 350.511-410.518 and **failed after 60.007 s**,
  exit 3, 11 unknown. First wake 380.077, Vitest back by 380.917, node:test
  loss since 381.249. Even +30 s from there misses the deadline. Second
  wake 411.962, host back by 412.920. Current PASS `5a6a7539` at 413.111
  on g1 without a second named request, delivered once at 420.559. B 0.
  Both stops 0, real marks and release, no residual lease. This is not a
  489 tail case. Sequential discovery can expose two independent first
  delays even on one restored machine. No per-wake runner ID. Incomplete
  planning, a dormant-stack wake and a test retry are different. Ordinary
  status is not a request for work, but the named wait can reconcile. No
  proof recovery was unassisted. Preserve 457 backoff and the 60 s bound.
- Stable also finished mixed work and alerted before the 75 s outage.
  Repair +1.182 s: same A source wait returned **3 in 382 ms**, unknown,
  not timeout. An UNKNOWN batch preceded it. Still no PASS at that key,
  wake or A recovery through three Read pairs and shutdown. B 0 with three
  inherited passes, not fresh runs. Clean stops and release. Stable observed
  for less time. D13 applies to **no verdict**, not mechanism. D15: Rust
  held the caller longer, but showed subsequent correct recovery. Retain
  and disclose the failed wait and longer delay per 502. Neither 59498 nor
  62579 excuses this. Require fresh installed evidence, no extra requests,
  no fallback, correct result and one delivery. Follow-up 503 after 398.

### 492/494, 026 D8.1 and 032 D15

The original [survivors](../research/beta-7-remote-survivors.md) at +133 s
alone are insufficient. The [matched comparison](../research/beta-7-ssh-comparison.md)
used installed stable and R6, both registered, awake and listed before a
75 s bilateral idle g1 drop, B on g2. No in-flight challenge. PID/start,
parents, pipes, TCP and process sampling show **two old runners each**
still present at release +135 s. Stable one server connection, Rust two.
R7 repeats the two old runners through +145 s. More sockets and server
processes, longer coexistence, small old node:test I/O (R7 also one CPU
tick). Not zero activity. No sampled test children or conflicting test
work from the originals. No worse runner count or observed active test
overlap over the shared window. Cannot exclude brief work, buffered input,
continued writes or a worse eventual lifetime. No safe reuse inference.

026 D8.1 requires shared ControlMaster. Native `ssh/mod.rs:38-81` reserves
18 of 104 bytes. The private owners/registration/socket suffix alone is
24+46+28 = 98 >86. Canonicalizing cannot rescue that layout. Stable used
master/ControlPath/Persist 600, Rust used direct channels. ServerAlive
15/3 is not a server-side cleanup deadline. Session release, detached
leases and even local owner exit do not deliver Close or EOF to a guest.

Stable A had no result by 353.510 despite progress claiming the affected
test had run. Wake **after** first named wait. Preserve this TS defect.
R6/R7 recovered on g1 before manual failure waits, B continued, correct
pushes, repairs and release. R6 comparison repairs completed during waits,
R7 before. Locks, leases and taken markers 2 to 1 to 0, real marks, stops
0, owner exit, replacements gone, originals not reaped by release.
59498 permits only these matched idle survivors and missing sharing with
disclosure and follow-up 495/496 after 398, opt-in beta.7 only. Not a
waiver for worse overlap, unknown release or work already in flight.

## Independent Linux controls

Isolated pinned checkout on Boat, no validating daemon there. Not a full
suite. Commands below with 22.19.0 first, 26.13.0 peer, then reversed.
`pnpm exec vitest run` on `test/runner-host/remote/` (providers/agent37-node,
providers/bootstrap-node, package-manager, tree-install, connect-setup,
lane-install, lane-setup, remote-setup), `cli/install-sh-native-stop`,
`version-sensitive`, `bench/{bridge,settle}`, `code/pass/staged` and
`keys/key-format` test files: Node 22 **125 passed, 12 skipped, one failed
suite**. Key-format lacked historical tag in isolated Git. Archive setup
also needed missing trees and blobs. Supplied history, ran just that file,
12 passed. Node 26 **137 passed** across 14. Clean checkout after.

`cargo test --locked -p squeal-<crate> <target> -- <filters> --test-threads=1 --nocapture`
with harness feature for daemon. Same counts per Node, zero failures:

| Target and filters | Passed |
| --- | ---: |
| cli bin update::active::recorded::tests, real temp then symlink TMPDIR | 4+4 |
| daemon lib remote_retirement --ignored | 2 |
| policy lib refusal_tests | 7 |
| cli bin status_wait:: lifecycle::native | 60 |
| cli integration status_wait:: status_at::live update::removed | 64, 3 ignored |
| cli integration status_wait::readers --ignored | 3 |
| remote integration agent37::node, lane close/concurrent/lifecycle/peer, connect::transport::loss | 30 |
| remote lib connect::channel::tests | 2 |
| daemon lib stop_expiry driver::idle control::slow waiter_lock retirement_drops_certain --include-ignored | 96 |
| hook_protocol waiter_lock | 8 |
| hook_process endings::slow history::idle fixture::start codex_quiet_and_interrupt history::arrival --ignored | 21 |
| cli integration restart waiter/handover, remote_walk, update loaded/channel, remote pools native, run owed | 31 |
| engine assembly remote::routing ignored_seed owed recovery --include-ignored | 88 |

484 direct from body entry in ms. Both relays, pending cadence, pass/read
caps, strict expiry and reader controls passed here. Does not resolve B2.

| Node | Release | Consumed by | Absent from | Present by | Reaped | Waited |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 22 | 1950.64 | 1973.15 | 2040.16 | 2045.59 | 2086.17 | 2082 |
| 26 | 1950.82 | 1962.08 | 2034.41 | 2039.80 | 2083.15 | 2078 |

### 459, 468, 469 and earlier build reds

Guarding the Linux helpers and removing the platform lint failure did not
bypass the policy refusal. Private `mkfifo -m 600`, validate type, link and
mode, both no-writer errors with text and 5 s protection. Recorded store
canonicalizes the temporary parent only. Explicit alias and WAL/hash checks
still run. R4 reds preserved, no recurrence on either local path.

Before submission retirement retains Main only. After submission excludes
unrelated complexity, not remote execution or coverage. Real committed
Main, Code entered with depth 0, submitted once, queued sidecar depth 1,
fence depth 2 after stop. Owner unfinished and no coverage before release.
Then exactly one keyed coverage result and completed fence. Neither a
fast empty queue nor elapsed time substitutes for that barrier.

## Installed interruption and waiter controls

Rechecked supplied 458/451 inputs (SHA-256 prefixes `62463988`, `6e198a54`).
Adapted the gated 458 script on Boat. `bash scripts/run <22|26> <label> r8
--trace --after 2 --delay 1.15` with `--prior` on prior-pass cells and
`--only-stop` on early cells. Real private install over original 0.1.812,
`sh staged-install.sh --prerelease --version 0.2.0-beta.7` with local
release source. Fresh two-linked-root fixtures, attendance, counted body
entries, waiter enrollment and actual invocation results. `python3
examine/validate.py` checked the stored state, full keys and pins. No
provider, forced job, additional drop or rejected trial.

**15/15 armed.** Initial lookup-only wait 3, listed without results. Prior
cells first waited 0 on a separate passing edit. All saw the gated body
running, both Stop actions silent exit 0, A idle with the running key in
its durable owed set and no paid view. On release first failure at revision
1 or PASS -> FAIL at revision 2. Full key in `test_file_keys` matched
owed and result, pending cleared, `empty title` current fail **before**
final source wait (1). Prefixes 22 first/prior `239ff05c2/375825d6c`, 26
`cd2dab9d2/6f8e7f7f2`. One transition, one A view, no repeat across Reads.
B waiter 0, no A delivery or view in B. B's own first revision-0 status
header on Read is not empty output. CLI stops 0 on both roots throughout.

| Uninterrupted: Stop waiter exit 2, ms after release | 22 | 26 |
| --- | ---: | ---: |
| Ordinary first / prior | 458 / 404 | 401 / 410 |
| Sole waiter before Fast End, first / prior | 252 / 293 | 282 / 276 |
| Overlap, first | 183 | 451 |
| Ordinary stop then offline edit, prior | 371 | 417 |

- Ordinary SessionStart waiters had already left, **not overlap**. Early
  control observed Pending and in-turn before sending End. Held overlap
  paused the identified SessionStart waiter with pending admission and a
  waiter FD. Two outstanding invocations, 11 contended flock attempts by
  Stop on each Node. Resumed older waiter exited 0, newer owned Pending
  and delivered. No owner or registration change between arming and Read.
- 465: A stopped with a stored prior PASS. B registration stayed active.
  `git hash-object src/title.ts` changed from `d893c394` to `4ee0558a`
  while A absent. Ledger still old, then new at gated restart. This is
  011 C4 and 16784, not guessing debt from a first cold lookup.
- A-only explicit stop/start **after arming** on both Nodes: same server,
  PID and B registration, A absent then new registration. One daemon kill
  (26, first failure), gated after checking unique store owner, private
  executable, serve arguments, common directory and process start. Socket
  refused, explicit start returned 0 with changed PID and server. In all
  three interruptions a new body entered at the identical running key
  before release (2 to 3 entries with prior, 1 to 2 on kill). Old waiter
  exited 0, no paid view at completion, first Read delivered once. Delay
  only under 40230/48304. A generic uninterrupted proof assertion failed
  when applied to the changed A incarnation. Checked replacement predicates
  separately on those same observations. Not evidence of recovery without
  restart, nor permission to defer under an unchanged owner. Keep 398.

### 460, 461, 463, 464, 466 and 467

Read 463's `tr4` and `p22green` separately: Pending in-turn without saved
End does not prove missed delivery. The earlier R3 uninterrupted red had
actual debt. `hooks/drive/idle/wake.rs` permits an empty poll only for fresh
successful Claude pre-offer movement on Main. Release the read lease, no
partial draft, no reroll on refusal or uncertain effect. Preserve the turn
and original clock. `native/admission.rs` handles only live stamped main
Wait during the matching writer. One inert pending token, duplicate Busy,
rotation, no service thread waiting on End or holding SQL across polls.
Check the original durable epoch, generation, receipt, engine, policy and
key on checkout. Cancel unseen tokens on encoding failure. Cancellation
wins before repark, ambiguity stays fenced. Poll at most 250 ms, original
news cutoff, extra grace for touch only.

464 uses live requester for Slow prior stamp lookup, not a bypass for
RecordWait, policy or mutations. Tested that read against Fast preflight
and Admit in both orders, replacement, expiry, cancellation and genuine
lifecycle/binding Busy. No general Busy queue.

466 `hook/provider/handoff.rs` with `invocation/exchange.rs`: Pending
Poll displacement, same Ready owner, registration and generation, exactly
adjacent changed turn, pin and marker inode, within one second and original
budget. Not a relaunch. A duplicate during a same-turn offer loses, even
if the winner's stderr is later rejected. Departure, holder death, ordinary
unlock, prompt, changed pins and replacement generation are not permission
to follow another owner.

467 `assembly/plan.rs` retains edits through provisional lists. The gate
uses a separate wake hint. Checked warm provisional around bind/ack,
repeated movement, manual work, trusted hits, initial seed and clean revert.
Retaining work does not itself wake a guest. Revert does not invent an
edit, discard other debt or prevent explicit wake. Do not select a new
guest after binding to hide a lost one.

Joined controls, separate scratch copy. `cargo test --locked -p squeal-daemon
--features dev-harness --lib --test hook_protocol -- review8 --test-threads=1`.
First 22: expiry collision passed but join failed at `hooks.rs:181`,
Conflict before reaching End. My scratch used session `waiter` with the
helper that hardcodes `s`. Matched `s` and omitted the completed collision
on 22. **1+1 passed**, then **2+1 on 26**.

1. Held actual End with saved running key. Pending while writer held,
   duplicate Busy, rotation. Released, finished gated body, changed Main
   via a second session immediately before idle revalidation. Rotated,
   obsolete token Conflict. Vote cleared debt or cancel made the new token
   unusable without consuming idle. No new Admit required.
2. Contender on wrong pin both before and after the matching handoff.
   First mismatch did not consume it. Once transferred, excluded ordinary
   acquisition. The waiting extra contender could not use it after unlock.
3. Deadline and new foreground reservation during expiry, below.

## 472 and 486: real settlement observations

[Stats](../research/beta-7-stats.md) and [487](../research/beta-7-r6-challenge.md):
four shared observer slots without a queue. File status can occupy a slot
needed by Stats. The missing frame in older stress evidence does not prove
Busy or a lost daemon. No retroactive change to those failed legs.

`python3 flat/seed.py r8 <version>` with the workflow binary and runner
host, flat `bench/*.mjs` and unchanged `rust/shims/client/socket.mjs` as
`clone-socket.mjs`. Six synthetic linked roots, no benchmark or run-all.
Used direct Stats to establish the owner, aligned returns from five real
status CLIs in ten groups. Eight-second outer fixture budget per group,
shipping five-second observation limit. Actual `bridge.mjs` settlement:

```text
22  { ready: 6, ok: 50, busy: 8, roots: 6, owner: 0, cleanup: 0 }
26  { ready: 6, ok: 50, busy: 5, roots: 6, owner: 0, cleanup: 0 }
```

All 50 status calls per Node succeeded. Same server and live PID before
and after. Thus the counted Busy frames recovered within one extra read,
not extra CLI calls. In a separate owner-first control, `python3 flat/owner.py
r8 <version>`, used settlement on the first root **without** a prior pin,
then started peers serially and aligned five observations before any had
pinned the siblings. Counted actual decoded tag 7 frames with the canonical
exchange. On each Node six successes, zero Busy, pin counts 1/6/6/6/6/6,
owner registration retained, same six pins across concurrent responses.
Verified PID executable against the extracted binary. Both controls six
serial stops 0 per Node. Socket absent after owner-first shutdown.

`settle-stats.mjs:3-55`, `bridge.mjs:40-80`, `paired-start.mjs:60-91`:
54390 only for Rust startup settlement. Count each exact `[1,server,false,0]`.
Bootstrap or second Busy fails. Reuse endpoint, server, version, clone,
absolute wall and monotonic deadline. CLI and import consume the 300 s;
cap both reads together at remaining time or 5 s. Require Ready identity,
zero owner and cleanup failures, same PID, complete unique active roots,
registrations and trace/host telemetry. Compare live pins after await.
Tests cover malformed bytes, sibling replacement, expiry including a late
success, abort and stalled sockets. Sibling failure cancels observation,
not a spawned CLI. Ordinary snapshots stay strict. No general Busy retry.

## 473 and 474: stop during cleanup

[Serial stop](../research/beta-7-serial-stop.md): the original R3 failure
could not identify the RPC. Later direct pinned Unregister did reproduce
Busy. Ran the supplied controls against the unmodified R8 debug build,
each on fresh fixtures and each Node:

- `python3 pack/direct.py b20115f15d <version>`: one pinned Unregister
  accepted after sibling consumer removal, owner and surviving pins stable,
  zero busy attempts, failures or ambiguity on all three writers. CLI stops
  on roots 0 and 2 returned 0. No middle CLI mark expected from raw RPC.
- `python3 pack/serial.py b20115f15d <version> plain` and `timed 3.008`:
  all **0/0/0**, one middle tag 6 per run, progressive marks, lifetime
  free, socket gone. Timed consumer gone / tag 6 / Code release in seconds
  from socket ctime: 22 `3.0462/3.0579/3.0924`, 26 `3.0379/3.0429/3.0840`.
  Both sends inside the intended window. Six Code busy attempts each,
  no failed or ambiguous writes. Send time is not proof of admission.

`service/registry.rs:160-187,395-446` and service tests check the actual
waiter. Only the captured background expiry condition. Wait outside the
mutex, no renewal, at most 1 s within the RPC deadline. Same Ready server,
literal root, active incarnation and engine pointer. Recheck time, lifecycle,
stopping and reservation. New expiry or foreground change is not a second
wait. My added collision: short 32 ms attempt returned Unavailable with
another still waiting. Released into foreground change, first returned Busy,
target still active. Fresh stop succeeded. Shutdown wakes without stealing
the fence. Client disappearance is not cancellation of accepted work.

`hooks/expiry.rs`: keep the fence through side cleanup. Release and notify
on drop including errors, fail closed before notification on lost Lint
cleanup after Main removal. Retire timeout retains Draining, unproven receipt
fence quarantines. `stop/checkout.rs:141-161` verifies dead under
`checkouts.lock`, calls `retire_nonblocking` within 30 s and verifies again
before removal. `lifecycle/native.rs:207-292` records attempted worktree
before sending. Inspect uncertainty, never replay on successor. Registry
exempts no caller inside the common `squeal/checkouts` subtree from fast
refusal, including explicit `--at`. No wait on expiry under the sweep lock.

## 475 and 476: prior exit versus new failure

[475](../research/beta-7-offline-stop.md) and [R5 installed outage](../research/beta-7-package-r5.md):
keep the R4 failed stop despite retirement. In R5 only A had proven binding
before loss. B first durable registration 1057 ms after edit, revision 0,
no allocated guest. Not proof it observed then lost the edit. A wake calls
did not restore SSH. Source, new-test and lint waits 3, not verdicts. Both
roots active by stop, two successful replies, actual per-root marks, one
then zero lock holders by root, A release 0, no leases or owner. No evidence
identifying which child had exited before which Close. The three cold setup
failures and the outage are not the synthetic experiment below.

Checked `a8c10a35…` repeat source per `probes/README.md`. `python3
probes/probe.py <rust|ts> <mode> <version>` on local command-pool peers.
Checked real starts and lists, loss counts, command exits, SQL, file marks
and operations. Both Nodes, same observations:

- Rust single and mixed idle/edit after earlier 255, mixed losing Vitest
  only, healthy single and stable 0.1.812 TS mixed edit: stop 0. Positive
  `at`, 40-hex `tree` under the correct root lock name. No legacy mark.
- New rejection or break **on Close**: exit 1, daemon cleanup failed, no
  mark. Added mixed cases with Vitest already gone, then rejection or break
  on the other Close: still 1 and no mark. First scratch mixed generator
  produced a SyntaxError before launching a fixture. Corrected the sed
  delimiter and continued unrun cases only.
- All 24: zero results and transitions, one release invocation each.
  Deliberate provider exit 7 remains log-only (CLI 0 and mark), not proof
  of successful external release. These were local stand-ins, not SSH.

`connect/channel.rs:121-150,249-282` records exit only with actual child
status on first loss, strictly before retirement. Only idle, uniquely
owned published session retirement can avoid Close, and it still requires
bounded pump completion. EOF alone, in-flight work, subsequent loss, public
Close, cached errors, local cleanup errors, rejection and teardown timeout
stay distinct. Checked the lane and channel negatives on both orders. A
stored earlier loss cannot certify a later drain or prove remote death.

## Bootstrap and managed controls (470, 471 and 54157)

[Managed](../research/beta-7-managed.md) failed on 22 before Start. No
floor test verdict. [470](../research/beta-7-remote-pnpm.md) reproduced
Corepack 0.34.0 selecting missing `bin/pnpm.cjs` for both pins. Fits that
failure, does not identify the original guest's shim. Changing just the
pin or fixing only Rust manager selection misses the JS tree host.

- Stable tag trees `plugins/{codex,codex-runtime,antigravity}` match exactly
  (`eca88ae7`, `5d3ba88f`, `6e3ef29e`). `node26/bin/node test/checkliteral.mjs`
  compared evaluated Node script from both CLI and ps. Pi, Claude Code and
  OpenCode all six equal unbundled TS and Rust. Codex runtime and
  Antigravity all four preserve the old enable-all literal. Not a rebuild
  of stable at the beta version.
- `sh node.script /missing <version>` with fresh private homes, extracted
  checksum-verified Node trees and no manager on PATH. Real Node 22.19.0
  Corepack 0.34.0, Yarn enabled, no pnpm. Official 26.13.0 no bundled
  Corepack. `node --experimental-strip-types test/mgr.mjs` used actual
  `hostTools`, `managerEnv`, `runOutput`: exact pnpm 12.15.0 then 12.30.1,
  frozen installs cold and warm per pin (minimal empty importer), all
  eight successful. Existing PATH tool failed 37, called exactly once
  per Node. Re-entering setup preserved the wrapper and on 22 a prior
  Corepack pnpm link. Matching Node returned without creating `.local`.
- Keep bootstrap before optional setup and PATH-first selection after
  setup. Provision an absent manager only. Tree install before Start, no
  retry on install failure. No migration of old broken shims. Yarn enable
  remains intentional; not a claim that Corepack never writes Yarn links.
- 54157: **ESLint 9.39.1 on 22.19.0 can fail before importing config,
  no lint verdict**. Retain the R5 managed failure. Reproduced on stable
  per 479, local loader, not remote pnpm. No shared v6 identity or loader
  change. R7 managed passed separately with 9.39.5 on both Nodes, including
  queue, guest reuse, delivery and release. Not a correction of 9.39.1 or
  a substitute for the locked managed proof on a release candidate.

## Prior review dispositions and remaining work

Read 430, the seven candidate verdicts and the beta.6 and earlier
validation record. D15 and ADR 0006 apply to ownership, transitions and
machine output, not just stored keys. No product delta from R7.

- 425/431/437/457: accepting Wake is not completed publication. Walk
  progress outside the owner protects snapshot and sibling responsiveness.
  Stop must fence late arrival, not imply cancellation of an external
  provider that has not returned. First connection can change guest;
  once bound preserve the guest and loss backoff. No local fallback.
  Preserve default lint selection when another tool is present (439).
- 426/436: list and manual prune ask about this exact root in its clone.
  Not sibling liveness. Missing or inconclusive evidence retains the TTL
  path. Stable automatic startup is a different reader. Keep per-root
  singleton before exposing a lease through final cleanup. A held lock
  can mean unknown to stable, not proven live forever. Do not infer this
  protects against expiry after missed renewals. No 355 activation:
  `service/mod.rs:76` still calls `Owners::new` without a host.
- 441-443, 448: require committed joined inventory before refinement,
  queue and side-writer fences, interrupted work handed over even across
  withdrawal, trusted results not replayed as new. Same-key delivery
  after launch retains unpaid debt until accepted. Broken stderr is not
  acceptance. Not a waiver for the three R1 cross-launch reds. R2 late
  Ready (455) preceded nonce checks, separate from 456's 10 s released
  daemon cleanup failure. Intent is not registration or watch readiness.
  R2 teardown is not a failed handover assertion. Focused launch,
  interruption and channel controls above. Preserve prior reds.
- 424/427/428/438/446/449/450: exact stamped channel and host version,
  no substitution of retained plugin versions. Refuse loaded stable
  writers before stopping and at the final check. Seal cached runner
  entry points too. A missing label can aid inventory, not authorize
  signalling a reused path. Pin registration and server, recompare
  inventory, require Shutdown and verified exit within 15 s, no signal
  fallback. Preserve launcher and runner modes on rollback. Restart
  open sessions in both directions. No claim for direct commands predating
  shared runners. Original stable mixed upgrade/rollback remains a separate
  installed gate. Local synthetic tests are not that matrix.

### Proven prior fixture leak, not a second 498 writer defect

`rust/crates/squeal-cli/tests/update/loaded.rs:24-27,38-48,217-226`.
The last native-entry acceptance case holds a Node forwarder. The stub
shell loops on `GO` without a deadline. Unlike `release`, Drop writes
`GO`, kills and waits just the direct child. The temp directory can vanish
before the shell sees the file. **Two** live `dash` processes after two
Linux selections despite all three tests green each. Ages 1400 and 697 s,
PPID 1, deleted Rust temp cwd, `hook codex stop-slow`, fd 10 on deleted
`native/versions/0.2.0/bin/squeal`, `1.go` and `1.loaded` both absent.
Not the TS `sq-446-` fixture reported under 500. Same lifetime hazard,
distinct test and roots. Not a release daemon, installer or store writer.
498 checks ran before these selections. Incidental background cost during
later controls possible, no observed cross-root effect or evidence tying
those stubs to Darwin. Unchanged since R7, nonblocking note outside the
new delta. If authorized separately, bound the child and join both before
temp removal on all paths. Preserve exact native acceptance. No killing
by name. No host rerun. Boat deletion completed, lookup 404.

### Handoff

- **Block R8** on B1. Test-only repair with identity and early teardown
  controls. No review of any successor commit here. Keep 500 and the Rust
  fixture note distinct. No unapproved production change or TS correction.
- Retain the failed macOS job under 65484, Linux beta.7 only. No timing
  exemption for Linux. Preserve the incomplete 435 evidence including the
  separate failed TS control. Require exact release evidence on a new SHA,
  including CI, paired measurements, package, managed and installed gates.
  R8 full 433/434 and remaining 435 outcomes not supplied at cutoff are
  **unverified**, not a pass or extra findings. Coordinator reserved long
  repeats for the repaired stamp. No stable clearance. Keep 398 first.
