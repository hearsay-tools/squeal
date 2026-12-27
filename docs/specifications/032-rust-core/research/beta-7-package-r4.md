# Beta.7 installed package, candidate 4 (032-433)

2026-12-22. **Recovery and rollback worked. Offline stop still returned 1.**
The service reported an owner failure, not failed scratch cleanup. Both
provider releases returned 0. No held lease, stuck process, lost recorded
edit or false pass was evident at shutdown. The failure site is unknown.
This is not a clean stop or release approval.

Unlike [candidate 3](beta-7-package-r3.md), every uninterrupted gated
failure woke A once, and both stopped edits ran automatically. Restarting
only A delayed the alert until its very next tool batch. That case fits
operator decision **48304** for beta.7, not the original narrower 40230.

## Inputs and method

Linux x64 musl `0.2.0-beta.7`, commit
`4cee5957666c2bfbbbd032e31bc1d684412871ca`, coordinator's verified workflow
`50920565126` handoff. No separate network CI query. `sha256sum -c` passed
for the pair. Both descriptor and bundle name that commit. Checked the
archive size and digest, descriptor binary fields, manifest against the
workflow copy and all 46 payload paths, modes, sizes and digests. Binary
38,553,048 bytes. `cmp` matched `git show <commit>:install.sh` and `sh -n`
succeeded. Stable matched `git archive squeal--v0.1.812 plugins/claude-code`.
No rebuilt or patched installation files.

```text
fcf99999b3631aa161b3ea0158055f15ffed225330695ae2e10221ed3c4d18fb  squeal-linux-x64.tar.gz
0566d7d0c5dec143291579339905557898ce099bcff03218b4027ba9f0224deb  squeal-linux-x64.sha256.json
7c30fccfb434d9d524edac60ab54bdb35af0911b2abce4b85e5bcf10663ee74d  bin/squeal
634db65e3cf934e4519d6046d8ed0237603683975855341dcee6a36c7d7dfcb3  staged-install.sh
a2e84a22727f425d65dfdd474a54d816007b5dd936c7400fe5ec40f27d7b6d26  stable-0.1.812-claude-code.tar
d54058d55b5f75999d499f71b58d150b399e61435efd09f4ad9cd94d40494aee  driver-433-r2.tgz
a5b53f502d0cc30e4d5d1444dd7be3ace6d2bd2e8f73751e063964535279cfea  supplemental-433.tgz
```

One disposable large Boat, `--no-env --no-snapshots`. All four inputs
and 24 original driver files passed transfer checks before fixture changes.
`bash scripts/boat-setup.sh` checked Node 26.13.0 against SHASUMS256 and
verified it over all three loopback OpenSSH connections. Each run used a
new stable Claude Code fixture, isolated HOME/XDG/temp and synthetic clone,
linked roots A and B, clean guest caches, Vitest 5.0.3, node:test and ESLint
9.39.1. Command pool, remote planning, `whenLost: not-run`. Provider wake
returns success without changing the address. No live harness or managed
provider, Node 22 run, or full suite. `boat deletion status`: completed.

`run433.sh` selectors below. The supplement handed to the coordinator
contains the external driver changes and repeat instructions. One run per
cell. Times in seconds from each scenario's start. Process samples every
250 ms, read-only SQLite checks, hook exits and provider logs. Traced
fixture A host children only in the indicated idle cases. Reduced lock
and socket traffic to per-run aliases and dispositions in memory. Tracing
can affect scheduling. A wrapper SSH command exited 255 after `seen`,
`fresh` and `fast` finished; all three fixture logs ended `done`, exit 0.
Read the preserved evidence directly. Did not rerun them as green retries.

## No restart: first failure, prior pass and waiter contention

```sh
export GIT_NO_REPLACE_OBJECTS=1
G='--no-stable-session --gated --attended --idle --own-edits --observe 10'
bash scripts/chain433.sh "r11n:$G"
# After the separate upgrade and rollback below, enable the trace supplement.
bash scripts/chain433.sh 'r11s:--stable-unattended --gated --attended --idle --own-edits --observe 10' "r11np:$G --gated-prior-pass" "r12:$G --restart-pending"
# fast: delay only A's Fast launch 350 ms in the simulator.
bash scripts/chain433.sh "fast:$G"
```

The first run was the untraced R2 `r11n` schedule. Both simulated native
sessions were attended (`1`, `cli`). The driver submits the installed
SessionStart and waiter commands independently, likewise Fast, Slow and
waiter at Stop. A changed the title reader with the test gate closed and
sent PostToolBatch. `status --full` showed `test/title.test.ts` running
in Vitest. Fast and Slow returned 0 empty. The stored main turn was idle
with that exact test and key before release. Baseline wait 3, ten unknown;
only `r11np` first established a pass (revision 1, `2186ba1b`, wait 0).

| Cell | Service PID | Revision / idle key | Gate released | Stop waiter exit 2 | Result |
| --- | ---: | --- | ---: | ---: | --- |
| r11n | 7623 | 1 / b0da25fd | 14.503 | 15.202 | first FAIL |
| r11s | 13259 | 1 / b0da25fd | 19.615 | 20.015 | first FAIL |
| r11np | 15283 | 2 / f3ddffe8 | 25.418 | 26.814 | PASS -> FAIL |
| fast | 26717 | 1 / b0da25fd | 22.286 | 23.605 | first FAIL |

All four: one A alert from g1, cleared idle key, no duplicate on the next
batch, one repair notification, source waits 1 then 0. No sibling delivery.
In the sole-waiter cases A's SessionStart waiter had already exited 0.
No restart observed. The three traced Stop winners polled 12, 13 and 15
times respectively, got Wake, voted accepted and received confirmation.

- **r11s:** stable served A first. Cached stable prompt, batch, waiter and
  end returned 0 after cutover. Only native held the store at the snapshot.
  SessionStart waiter 13595 took lock L2 at 14.571, Admit Pending on turn 0,
  six polls. The batch advanced the turn. Stop dispatched at 16.341.
  Old waiter got Conflict at 16.409. Stop waiter 13853 found L2 busy at
  16.442, then acquired L2 at 16.502 after 13595 exited 0 at 16.450.
  Same engine and generation, turn 1. Pending at 16.543, Fast Answer Silent
  at 16.568. Saved turn confirmed at 16.598. Wake 19.989, vote confirmed
  20.012. A and B registration and service identity stayed fixed.
- **r11np:** Stop waiter Pending at 21.098, Fast Answer Silent at 22.313.
  The prior pass became a current failure, not a second first observation.
- **463 / fast:** waiter acquired the lock at 17.775, Pending at 17.895,
  Slow answered silent at 17.932. Fast sent Admit only at 18.250, answered
  silent at 19.219. Durable idle key at 19.272 and 22.285. This proves
  admission before Fast End and the saved turn separately from shell exit.

## Explicit A stop with B live (r12)

SessionStart waiter 17012 took L2 and exited 0 at 5.112. Stop waiter 17639
acquired L2 at 18.179, Pending at 18.349, then three Pending polls. Fast
answered silent at 19.457. Read back the idle revision 1 key `b0da25fd`
at 19.516 and again immediately before CLI stop.

- `squeal stop` started 19.526. The same waiter polled at 19.554, got Busy,
  cancellation also Busy, exited 0 silent at 19.597. Stop returned 0 at
  19.793. `squeal start` returned 0 at 20.356. The key persisted throughout.
- Same service PID 17023, process start tick 69814 and socket incarnation.
  A changed E1 to E2. `registered_at` advanced 13,483 ms and ledger serving
  stamp 13,478 ms. Consumer registration and generation stayed fixed. B's
  registration and serving stamp stayed fixed, g2 awake with ten unknown.
  Only A released and reacquired g1. **Not a clone process exit.**
- Gate opened 23.404. At 83.418, before the named wait, completed run
  `cad8c46b…e38e-1` had stored the revision 1 failure, still owed. Status
  showed one failure and remote proof. Wait 1 confirmed current. The first
  subsequent tool batch (83.781 to 84.812) delivered it once to A, E2,
  same generation, turn 1. Accepted vote confirmed at 84.809. The next
  edit brought only FAIL -> PASS, wait 0. **Delayed wake**, not lost work.
  48304 defers only this timing difference for beta.7.

## Stable-served upgrade and actual rollback

`--attended --stable-stop --rollback --settle-stable --nowait-for 30`.
Skip the independent relaunch controls here. Stable served A. The attended
idle waiter 9920 held the store. `sh staged-install.sh --prerelease
--version 0.2.0-beta.7 --release-source <assets> --yes` refused in 5.961 s
(exit 1, 446). Version 0.1.812 and both original hook hashes unchanged.
Normal SessionEnd left no waiter. Same installer then succeeded in 1.321 s.

At 20.932 A broke the empty-title reader, added an independent passing test,
a lint error and `grade`. B broke the helper used by three node:test files.
A got one failure at 32.126 on g1 and B three at 32.205 on g2. Before manual
requests, 11 listed in A and completed run `a73d5106…7bfe-1` linked title
FAIL `80f55de4` and new PASS `7826ed73`. Status counted one lint file and
one function over 20. `lint`: `no-unused-vars` 2:9. `code`: `grade` CC 25.
`run lint --wait 20000`: A/B 1/0. A source plus new test and B source waits
1; new test alone 0. Each session got one recovery batch before waits 0.

Removed B's checkout without pruning Git or manually stopping either root.
`sh staged-install.sh --rollback --yes` named both roots including missing
B, exit 0 in 440 ms. B released g2 (`worktree-removed`), A released g1
(`daemon-exit`). Version 0.1.812 and both stable hook hashes returned.
Cached native batch, Stop, Slow, waiter and end returned 127 (removed
wrapper; installer instructs restart). Fresh stable session acquired g1.

Do **not** count its baseline 0. Returning `t + "-r2"` gave two failures
with the new suffix on g1. Repair with a new comment gave two passes.
Completed postrollback runs `f401d15b` and `22b37ceb` stored keys `fa565df3`
and `e2d37343` at revisions 3 and 4. One batch each way, waits 1 then 0.
Final pool count zero leased.

## Ordinary stop, edit and automatic restart (465)

`--attended --stable-unattended --nowait-for 20 --observe 0` on two fresh
clones. After mixed failure and repair, A's ordinary `stop` returned 0.
Before and after stop, ledger and `git hash-object src/title.ts` matched
`8fb5c761`; own revision 2 PASS `5a6a7539` current. Changed disk alone,
waited one second, sent PostToolBatch. A registered anew in the same service,
B stayed active. Revision 3 `start` recorded the old and new hashes. First
batch snapshot: prior pass stale, key null, exact marker absent. The driver
continued ordinary batches for 60 s without a named wait or manual run.

| Edit / PID | Disk | Exact before → later | Revision 3 key / new run | A alert / wait started |
| --- | --- | --- | --- | --- |
| Return `t` / 19483 | af98fc50 | 90d2be93 → f5360202 | 80f55de4 / ad552fcf…87c9-1 | 84.492 / 135.551 |
| Append `-fresh` / 23315 | 87bf423c | f26d9332 → 4cdfa44e | 254fcef6 / 955074de…ac89-1 | 84.792 / 135.755 |

Both had a completed new run, current failure and cleared pending field
**before** wait 1. The first reran revision 1's failing key. The second
had never seen that key. One g1 notification batch each (one and two
failed checks respectively). After B's separate harness loss, wait 1
with no session, three failures once at replacement SessionStart on B.
Repairs delivered once to each session, source waits 0.

## OpenSSH loss matrix (457)

`--attended --nowait-for 330`. Used `--stable-unattended` for bound, drop
and outage, `--no-stable-session` for first and post. Reset guest processes
between cells. Fresh provider assignments, not R3's sticky shortcut. Added
an EXIT trap to record the provider's return code. For bound and drop,
`--bound-before` required revision 0 `status --full` on **both** roots,
ten unknown, remote keys, awake on distinct machines. Used A's worktree
mapping to target g1. During automatic observation: edit batch after 1 s,
read batches about every 10 s and plain status samples. No named wait,
manual run or restart. Counted actual provider calls.

| Cell / service | Automatic wakes | First failure batch A / B | First named wait started | A revision 1 run |
| --- | --- | --- | ---: | --- |
| Bound / 28952 | 3 g1 | 153.020 g1 / 21.509 g2 | 360.615 | a2668259…5608-1 |
| Drop / 34611 | 1 g1 | 116.188 g1 / 25.154 g2 | 364.620 | c435f71d…85c2-1 |
| First / 39701 | 1 g1 | 73.605 g3 / 73.714 g2 | 414.035 | d027b2c9…b44d-1 |
| Post / 44584 | 1 g1 | 77.196 g3 / 16.540 g2 | 346.013 | 3b2c6076…e7da-1 |
| Outage / 49347 | 3 g1, 1 g2 | neither | 357.824 | none |

- **Bound:** `--lose kill --restore-kill --recover-after 75`. Killed g1 at
  20.091, edited at 20.392. SSH refused. First wake about 31 s later,
  next after 60.239 s. Restored at 95.126. Vitest back at 112.786. Old
  node:test channel exited 255. Third wake 31.816 s after the second,
  node:test back at 144.588.
- **Drop:** `--lose drop --recover-after 75`. Blackholed traffic from
  23.737 to 98.777, edited at 24.038. Routed invalidate timed out at
  30 s. Vitest and node:test back at 113.091 and 114.441. In both bound
  cells B reported on healthy g2 during loss. No release, reacquisition
  or spare use before teardown. A recovered automatically on g1.
- **First:** `--first-connect-dead`. SSH down before acquire. A got g1,
  woke it after 35 ms and released it after 46 ms. No g1 runner observed.
  B got g2. After 60.048 s of rest A acquired g3, listed and edited at
  72.508. Replacement, not same-machine recovery.
- **Post:** `--lose kill --lose-after-edits --restore-kill --recover-after 75`.
  Edit 5.379, kill 6.717. One wake, release 15 ms later. A acquired g3
  after 60.032 s of rest, reported before g1 returned at 81.757. No g1
  runner sampled. The driver's initial listing heuristic does not prove
  binding here. This is not the bound-loss control.

All four recovered cells: before manual checks A listed 11 and stored
`80f55de4` FAIL and `7826ed73` PASS in the completed runs above. Remote
keys and matching before/after blobs. One A failure and three B failures,
each reported once in its own session. Source waits 1, new test alone 0,
lint waits A/B 1/0, `no-unused-vars` 2:9 and `grade` CC 25. Each recovery
arrived once before source waits 0. No local verdict observed. A local
runner-host process during setup alone does not establish test execution.
Both stops returned 0, markers cleared, registry detached, services exited.

## Permanent outage and the stop error

For a repeat use `--attended --stable-unattended --lose outage --nowait-for
330` without the two-root barrier. Capture `status --full` just before
loss. Require A already bound to g1 but B still acquiring. Take all three
loopback guests down and exclude them from future acquisitions. Keep them
down through both stops. Use the actual installed CLI. Observe its Stats
and Unregister replies, both statuses, `pools list`, registry and provider
return codes at each step. An empty provider directory alone is not proof.

At 18.605 A had ten unknown and remote keys; B was finding a pool. All down
at 18.713, edits 20.714. A stayed on g1. First wake 30.594 s after the
reported unreachable start, then gaps 60.245 and 120.470 s. The start did
not move across full snapshots. One further wake during manual checks. B
woke g2 once and released it 137 ms after acquire (provider exit 0), then
five unsuccessful acquire pairs about 60 s apart before manual checks.

No title or helper verdict. Both source waits returned 3 in 60.014 s,
new test alone 3 in 60.015 s. Lint waits 3: A deadline in 20.005 s,
B dormant in 57 ms. No pass inferred from zero known failures.

| Point | Service and CLI | Provider and registry |
| --- | --- | --- |
| Before stops | PID 49347. A and B active, registration prefixes `2134e9` and `3ce525`. `ownerFailures=0`, `cleanupFailures=0`. Both heartbeats 0 s old. | Only g1 taken. Pool counted two leased. |
| Stop A | Exit 1, `daemon cleanup failed`. Unregister `failed:true`, `cleanupFailed:false`. | g1 release `daemon-exit`, provider exit 0. Detached, no lease object. Neither marker remained. |
| After A | A no daemon. B still running but dormant awaiting a lease, heartbeat 0 s old. Before B unregister, same PID, only B active with unchanged registration, `ownerFailures=1`, `cleanupFailures=0`. | g2 still `awake`, one counted lease. |
| Stop B | Exit 0, both reply flags false. PID exit observed by pidfd. No store holder. Final `ps`: 0 daemons, 0 test processes. | Zero counted leases. g2 still `awake` with B's lease object. No further release call. |

Last A observation at 500.128: revision 1 unlisted, ten unknown without
keys, no queued or running checks. Last runner note was `testFiles` failure
with SSH refused. No more specific native owner or teardown diagnostic in
the fixture logs. Both revision 1 change sets and file hashes remained,
including A's new test and B's helper. Zero results. This does not establish
what would run on a later restart after permanent loss.

**Interpretation from the staged source.** `squeal-daemon/src/registration/NOTES.md`
and `service/registry.rs` distinguish a fenced owner failure from scratch
left behind. `squeal-cli/src/lifecycle/native.rs` maps either flag to the
same error (lines 246 and 584). The reply establishes owner failure, not
its cause. No evidence that the provider refused release or that A remained
registered. The sibling keeping the process alive was expected.

The retained g2 record is not a held lease. Its same-scope `leaseSeenAt`
was about 57 s old, not past the ten-minute TTL. For this uncapped pool,
`squeal-cli/src/remote/list.rs` counts machines with `held_by`, not non-null
lease objects. Machine `leaseHeld` is rendered only for shareable entries;
we observed the aggregate 2 → 1 → 0, not a per-machine JSON flag. Under
`remote/owner.rs` and `squeal-remote/src/lease/clock.rs`, confirmed local
owner absence expires a fresh same-scope lease. The final count agrees with
shutdown. Stale metadata remained, but no live fixture allocation was evident.
