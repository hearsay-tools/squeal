# 032-502: stable post-edit loss control

**Keep the [501](beta-7-post-loss.md) repair wait failed.** Stable also gave no verdict
on the first title wait, but did **not** time out. Do not equate the two
exit codes or waive R7. One measured post-edit loss, after the setup
misses below. No retry of a measured outcome.

**Verified by experiment, 0.1.812 vs R7** (`beta-7-package-r7.md`,
report `f54be85196`, build `a9ea7ce872`). Both had a completed mixed
edit, both failure alerts and a bound g1 before loss.

| Question | Stable, ordered control | R7 post |
| --- | --- | --- |
| A `status --wait 60000 src/title.ts` | Exit 3 in **382 ms**. Lost remote, title unknown. | Exit 3 after **60.007 s**. Timed out, 11 unknown. |
| A delivery and eventual result | One UNKNOWN batch **before** the wait. No title PASS through three Reads and stop. No provider wake. | Two g1 wakes. PASS saved 2.593 s after timeout. First Read reported recovery once. |
| B `lib/util.mjs` | Exit 0 in 378 ms. Three inherited passes reported once before wait. | Exit 0 in about 23 ms. Recovery batch before wait. |

**Inferred.** R7 held the caller longer without a verdict. It also
showed a later recovery that stable did not show in its shorter window.
Three Read pairs followed each return, not equal elapsed time from repair.
Stable stopped before the equivalent of R7's second wake. Its behavior
at +60 s or without the prior requests is not determined.

## Original setup miss (13584a2d96)

The original driver rejected its socket check before either edit.
This was a setup miss, not a measured failure of 0.1.812.

[Decision 62929](../tasks/beta-7.md#502-stable-post-edit-loss-control),
2026-12-22. **Verified by experiment, stable 0.1.812:**

| Question | Answer |
| --- | --- |
| Both listed, registered and bound? | Both daemons logged binding, positive lists and serving. Both had registered rows, ten keys and two remote runners. Full readiness gate **not met**. |
| Completed mixed results, both alerts and idle before kill? | Not reached. No PreToolUse, write, PostToolBatch or post-edit kill. |
| Loss recognition, wakes or replacement? | Not tested. Only two initial acquisitions in the retained provider log. No g3 assignment or indication of local test execution. No post-loss fallback check possible. |
| First return within 60 s, later verdict, notifications? | Not determined. No repair, source wait, subsequent Reads or result evidence. This was not a timeout or a missing recovery. |
| Stops and release? | SessionEnd and stop sequence not reached. No provider release observed. Sandbox deletion verified separately. |

### What the original setup established

**Verified by experiment, 0.1.812.** Seconds from driver start. The
installed launcher returned `0.1.812` twice. No preliminary session.
Attended A/B SessionStart ran 3.520–3.587 and 3.588–3.631. Both and their
waiters exited 0 silently. First pathless status: A 3.519–3.606 exit 1,
no store; B 3.606–3.704 exit 0, revision 0 still starting. Neither proves
readiness. Provider times and daemon logs below use the driver clock anchor.

| Observation | A | B |
| --- | --- | --- |
| Root prefix, registration / heartbeat | `583ddd`, 3.689 / 3.694 | `1a476a`, 3.722 / 3.731 |
| SQLite lock owner PID/start tick | 7514/13299 | 7547/13303 |
| Acquire start–return, exit 0 | g1 3.722–3.727 | g2 3.758–3.767 |
| Bound / awake remote-key | 5.596 / 6.154 | 5.690 / 6.231 |
| Listed unit 3 / root 7; serving | 6.186 / 6.187; 6.337 | 6.265 / 6.267; 6.339 |
| Tree prefix, sshd session PID | `3b2c91cf`, 7624 | `66c42c17`, 7629 |
| node:test PID/tick | 7715/13358 | 7727/13359 |
| Vitest PID/tick | 7817/13510 | 7844/13518 |

At 5.858 two runner clients per guest (7711/7814, 7718/7841) shared a
ControlPath per pair. Two mux processes, one established loopback TCP
connection per guest (41066 → 2231, 50092 → 2232). ControlMaster auto,
ControlPersist 600, ServerAliveInterval 15, ServerAliveCountMax 3. Both
hosts per guest had the same sshd parent and tree. The 6.660 cut retained
all four, 0.1.812 heartbeats, both taken markers and two awake leases
owned by the corresponding worktrees. Ten file rows, ten keys including
title, zero pending per root. No claim of a completed test run.

### Why the original driver stopped

**Verified by experiment, 0.1.812.** `bash extra/runloss post` exited 1 in
`require_ready → stats('listed')`. The assertion at generated line 463
failed on A. `reg` contains registration time, socket path, daemon start,
heartbeat and version. Both roots had all fields and one owner. Both
`sock` values were false. The saved cut did not separate the terms.

```python
sock = bool(regs and regs[0][1] and os.path.exists(regs[0][1])
            and stat.S_ISSOCK(os.stat(regs[0][1]).st_mode)
            and regs[0][1] in open('/proc/net/unix').read())
assert len(reg)==1 and reg[0][0] and reg[0][2] and reg[0][3] and reg[0][4]=='0.1.812' and sock and len(pids)==1
```

**Read in source code, [0.1.812](https://github.com/hearsay-tools/squeal/tree/ace84ed8f3eb094a23aca0bf28fb20aa36366dfe).**
`src/core/daemon/server.ts:70–87` listens at a random staging name, then
renames the socket. `daemon.ts:1118–1131` logs serving on the final path.
`src/core/runner-host/remote/providers/command.ts:44,171,200` prefixes
registry IDs with `cmd:` and removes that prefix for provider operations.

**Inferred, 0.1.812.** Two minimal driver corrections, not yet applied in this setup:

1. Do not require the final pathname in `/proc/net/unix`. It need not be
   the listen name. Retain the registered path and socket file/type checks,
   same owner, heartbeat and existing `status --full` checks. Both serving
   lines match the owner, root and registered path. The file/type subchecks
   cannot be reconstructed, so this does not establish which term failed.
2. The next assertion, not executed, was `mapped==g and any(r[0]==g and
   r[2]==wid[k] for r in leases)`. Change only `r[0]==g` to
   `r[0]=='cmd:'+g`. The saved provider mappings were `g1`/`g2`, registry
   IDs `cmd:g1`/`cmd:g2`. Both full worktree IDs match after that correction.

### Can all other predicates be checked statically?

**Inferred, 0.1.812: no.** The launch flags, version, title-key condition,
taken markers, registration fields, distinct owners, guest mappings and
exact runner sets check against this attempt. The two ready `status --full`
calls and zero-results query followed the assertion. [494](beta-7-ssh-comparison.md)
supports their expected shape, not their outcome here. See stable
`src/core/status/{checks.ts:145–179,status-detail.ts:95}`.

The fixture names, `kind='test'`, store joins and `completed`/`current`
values agree with `scripts/make-fixture.sh`, stable `test/contracts/store/schema.sql`,
`src/core/store/repos/{runs,states}.ts` and `src/runners/{vitest/results,node-test/run/report}.ts`.
No saved post-edit cut can establish unchanged identity, A's current title
FAIL plus independent PASS, three current B failures, no open run or
pending work, or both first batches naming the right tests and guest.
A matching output format is not evidence that those alerts arrived by
B's write +1.3 s or the end of that same pair, whichever was later.

### Original provenance and disposition

**Verified by experiment, 0.1.812.** `GIT_NO_REPLACE_OBJECTS=1`. `cmp` with
`git archive squeal--v0.1.812 plugins/claude-code` at `ace84ed8f3` matched.
[433 R6](beta-7-package-r6.md#provenance-and-controls) stable and four
archive SHA-256 pins matched. Initial unfiltered manifest check included
unstaged assets and used the wrong delta directory. Verified all 38
applicable inputs and 10 delta files before and after transfer. No Rust
assets. Generated R7 driver `ae9e637e…` matched before stable-only guards,
passive evidence and stable stop handling. Adapted SHA-256:
`126277d48e5be3731290fea5b3cf37ab55bb25feb784b331cd6f1afe9a15ba08`.

One fresh large Boat `--no-env --no-monitoring --no-snapshots`, isolated
HOME/XDG/temp, linked synthetic roots, OpenSSH 9.6p1, three loopback
fixture users, verified Node 26.13.0, Vitest 5.0.3, node:test and ESLint
9.39.1. Fresh command pool, all runners and lanes, remote planning,
`whenLost: not-run`. R7 post flags plus `--stable-only`. Evidence transfer
SHA and `gzip -t` passed. `boat info` returned 404 and `boat deletion status`
confirmed completion at 12:49:34 Europe/Warsaw.

**Inferred, stable vs R7.** Neither [501](beta-7-post-loss.md) nor a
pre-edit drop substitutes for the missing control. In `beta-7-package-r7.md`
(report `f54be85196`, build `a9ea7ce872`), A exited 3 after 60.007 s,
PASS was saved 2.593 s later and reported once. This first setup alone
supplied no evidence of a match, regression or exception.

## Corrected control (decision 63450)

**Read in source code, 0.1.812.** Before running, checked the socket and
lease corrections above against the retained cut and source. For the
later gate, `src/core/retry/remote.ts` keeps machine IDs for **failing**
files by run and project/path, not every pass. `src/core/store/repos/consumers.ts`
records the consumer view. The disposable driver checks both actual first
batch outputs and the corresponding session views. It joins completed
runs to current results and file keys and checks for pending work.
No format-only readiness inference. Each predicate is recorded separately.

**Verified by experiment, 0.1.812.** Same pins, setup, isolation and
flags as above. Times below are seconds from each fresh driver's start.
No runs of R7. No change to stable, SSH options, provider or budgets.
Each setup used a new isolated large Boat and verified all 38 + 10
inputs and the generated R7 driver before applying the disposable delta.

* **Reversed acquisition, not a match.** Driver `c55f5601…`. SessionStart
  A 3.624–3.738, B 3.738–3.802, both and waiters silent 0. Initial
  pathless statuses both 1, no store. Provider log: B → g1 4.075–4.095,
  A → g2 4.098–4.111. Both acquired, bound, listed 3 + 7 and served.
  At 8.834 the corrected path, existence, socket type, serving owner,
  heartbeat, version, registry, awake and runner checks passed. Ten keys
  each, none pending. Only `a.provider`, `a.leased`, `b.provider`,
  `b.leased` failed: provider files and awake lease owners agreed with
  each other, not the required A → g1 and B → g2. Exit 1 before full
  statuses or edits. No relabeling or kill. Deletion completed 12:58:30
  Europe/Warsaw, lookup 404.
* **Driver preparation only.** An edit anchor assumed SessionStart
  immediately followed the loop header. `repro/off` inserts a conditional
  there. Setup exited 1 before any scenario. Deletion completed 13:01:04
  Europe/Warsaw, lookup 404. Shortened the anchor to the header.
* **Ordered startup.** Driver SHA-256
  `07fb7973259c2381f86a36ab858b11a97ca5e0d648aff94dd0ea2760949b192e`.
  Unlike R7, opened B only after seeing A's existing g1 provider mapping
  and taken marker (passive file notifications, 20 s bound). No extra CLI
  call. Kept the ordinary pathless watcher and both readiness gates.

### Ordered startup and pre-kill evidence

**Verified by experiment, 0.1.812.** `bash extra/runloss post` with
`--attended --nowait-for 330 --stable-only --no-stable-session --lose kill
--lose-after-edits --restore-kill --recover-after 75`. Both launcher
checks returned 0.1.812. Ordinary pathless A/B status 3.404–3.552 both
exit 1, no store, before B SessionStart. A's mapping observed at 3.607
(141 ms wait). Start offset 203 ms vs R7's 163 ms. A waiter 0 at 3.465;
B registered at revision 0, no B waiter return captured. No Stop hook.

| Observation | A `583ddd`, cmd:g1 | B `1a476a`, cmd:g2 |
| --- | --- | --- |
| SessionStart exit 0 | 3.405–3.467 | 3.608–3.669 |
| Registration, owner PID/tick | 3.578, 7533/19641 | 3.748, 7602/19662 |
| Acquire exit 0 | 3.602–3.606 | 3.779–3.784 |
| Bound / awake remote-key | 5.034 / 5.385 | 5.186 / 5.539 |
| Listed unit 3 / root 7; serving | 5.408 / 5.409; 5.504 | 5.564 / 5.565; 5.608 |
| Tree prefix, sshd session | `af2bcb39`, 7616 | `6b55f630`, 7671 |
| node:test / Vitest PID | 7702 / 7828 | 7764 / 7869 |
| SSH clients; mux; loopback TCP | 7699/7825; 7615; 43726 → 2231 | 7762/7866; 7670; 50864 → 2232 |

`status --full` A/B 5.689–5.879 both 0, running, ten unknown and ten
keys each, zero results. Same owners, sockets, bindings, runner identities
and leases at 7.439. Each guest's two SSH clients shared a ControlPath
and one established connection at 6.829, same options as original.

Installed PreToolUse starts 5.890/5.940/5.985/6.023/6.069, all 0. Same
writes as R7: A title `return t;` at 5.940, added unused binding, grade
CC 25 and unstaged independent test at 5.985/6.023/6.068. B helper
`return a + b + 1;` at 6.123. A logged capacity marker rename ENOENT
at 6.268 and continued without a grant. No inference about its effect.

* A new PASS `7826ed7381cc` at 6.441. B unit 1/2/3 FAIL
  `d8cdfa6da2ed`/`4acc4cbc429b`/`504829a1a192` at 6.610–6.611.
  A empty title FAIL and plain title PASS `80f55de46ccc` at 6.635.
  These are retained result times, not first sightings. First-fail
  transitions were stamped 6.443 A and 6.456 B. All four failing paths
  matched their remote by run. Stable recorded new and title in distinct
  runs at different times. R7 reported both at 10.415.
* First PostToolBatch A 7.123–7.185 reported title on g1 and noted lint
  and complexity. B 7.185–7.234 reported all three on g2. Failure views
  stamped 7.164/7.217. B reported 5/10 files current, not a claim that
  all ten had run. At B +1.300 both batches were already back. No
  extension. All 27 final predicates passed at 7.442: nine completed
  runs, no open run or pending phase/key, required current results and
  session alerts. No interrupted test.

### Loss and prior activity

**Verified by experiment, 0.1.812.** Killed g1 at 7.456 (B +1.333).
A logged **both** Vitest and node:test host exits 255 at 7.456. At
7.604 its SSH clients, mux, established TCP connection and runners were
absent. Restarted sshd on g1 at 82.488 (75.032 s outage), new
listener PID 8882 sampled at 82.583. No sampled reconnect. Original
g2 runners still present at 383.954. Both leases still marked awake
at 67.820, 341.723 and 383.271, same owners and `leaseSeenAt` values.
No provider wake, sleep, g3 assignment or replacement acquisition.
No local test worker observed in 1,464 process samples. Sampling cannot
exclude a short process. No new test run was stored after the gate.

* 33 silent Read pairs through 341.704. Ordinary A status at 18.552 and
  339.098 still said awake, current failure. `status --full`, `ps` A
  then B, A `failures` 341.733–346.229: A 11 current, B 9/10 current,
  both idle. A's full status included both exit notes.
* Concurrent 60000 ms waits A title plus new test and B helper at
  346.240, both exit 1 by 346.634. `status --full`, `lint`, `run lint
  --wait 20000`, `code` A then B through 347.604. Lint waits 346.853
  and 347.323, exits 1/0. A title alone 347.604–347.993 exit 1, then
  A `failures`, A and B file `code`, A new test alone 348.269–348.636
  exit 0. No recovery in these requests.

### Repair, first returns and delivery

**Verified by experiment, 0.1.812.** Installed PreToolUse 348.639 and
348.689. A restored `return t === "" ? "Untitled" : t;` at 348.689,
B `return a + b;` at 348.738. Revision 2 watch rows name just those
sources; stored file hashes matched disk, all three additions retained.

* **Before waits:** A logged host ended at 348.809 and unreachable at
  348.810/348.811. No individual runner ID on those two messages.
  17 `to-unknown` transitions at 348.814. B three `fail-to-pass` at
  348.853. PostToolBatch A 349.738–349.799 said the affected file had
  run but had no result. It reported one FAIL and 16 passes becoming
  UNKNOWN across eight files, including the independent new test. Reason:
  title runner closure failed, `whenLost: not-run`. B 349.800–349.870
  reported all three recoveries inherited from A. Views 349.779/349.849.
* **First waits:** both real source commands started 349.871 (A +1.182,
  B +1.133). B exited 0 at 350.250, all three selected files current,
  one other file unknown. A exited 3 at 350.252, one selected file
  unknown, no verdict, **not** a 60 s timeout. Unlike R7, no pathless
  observation intervened between repair and return.
* **Store and later delivery:** 350.256, 380.697 and 385.130 cuts:
  repaired title key `5a6a75397e0b` (same prefix as R7), known state
  unknown, not pending, no PASS at this key. B's unit keys
  `0bb424103844`/`3124fc35d3be`/`fbb11d47e873` match A's revision 1
  passes. Current inherited states, **not** new executions. Still nine
  completed runs and 29 result rows, all revision 1. No manual query
  during the three Read pairs ending 360.458/370.584/380.694, all
  silent. Routine A status 354.304 and 369.659 still unknown. No
  later recovery notification for A or duplicate for B.

SessionEnd A/B 380.698/381.754, both 0. Before stop, A full status still
unreachable, 17 unknown, zero queued/running. Stop A 383.299–383.513
and B 383.979–384.251 both 0. Provider daemon-exit releases returned 0
at 383.463/384.177. Only B remained leased after A. Both owners exited
by 384.688. Final registry detached, no leases, taken markers, registered
sockets, lock owners or runner hosts. Final `ps` at 387.224: zero daemons
and test processes. Driver exit 0 is **not** a title verdict. Evidence
SHA-256 transfer check and `gzip -t` passed. Boat deletion completed
13:08:43 Europe/Warsaw, lookup 404.

**Inferred, stable vs R7.** This is a bound outage under
[026 D20.6–8](../../026-tiered-and-cloud-execution/spec.md#d20-the-pool-router-binding-and-spill),
not `whenFull` or a failed initial connect. Stored results, explicit
not-run status and transport samples support no local test fallback.
An awake lease did not prove a usable lane. Neither the common exit 3
nor this single comparison establishes identical recovery behavior.
