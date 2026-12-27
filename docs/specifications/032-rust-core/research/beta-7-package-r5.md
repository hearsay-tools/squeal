# Beta.7 installed package, candidate 5 (032-433)

2026-12-22. **Not a clean matrix.** Three cold starts under tracing did
not establish validation on A. The driver's `done` and `listed` are not
proof. Recovery and rollback worked. Offline stop returned 0 on both
roots, but B admission before loss is unknown. The two warm controls
confirmed failure delivery, not 463’s required ordering.

## Inputs and method

Linux x64 musl `0.2.0-beta.7`, `af03e530a81309ec097472d2398f80ad228f7e0d`.
Coordinator's verified workflow `50940606851` handoff, not a second CI
query. Verified local Git commit, pair via `sha256sum -c`, descriptor
archive size and digest, commit in both JSON documents, supplied manifest
and all 46 payload paths, modes, sizes and digests, including descriptor
binary fields (38,577,624 bytes). `sh -n` and `cmp` against `git show
<commit>:install.sh` succeeded. Stable matched `git archive
squeal--v0.1.812 plugins/claude-code`. No rebuild or patch to either.

```text
c9b5c029870a7c0e4b076c354fff2b5528c364532a8f5f821d5663244b92228c  squeal-linux-x64.tar.gz
1c51d30c0ad406ccad9c2f49ce6f413a8cdcc4d2d13c295750dc7c383a0caf4e  squeal-linux-x64.sha256.json
edd26f0fab1a35fafb600ca00d0d09eaa27cd64254b5ab539e850b206a9bedb7  bin/squeal
ac1fd469510ab03e55109e90eb4f2c8f4f488ec23162e78d52889ee6390a2f58  dist/cli/runner-host.mjs
634db65e3cf934e4519d6046d8ed0237603683975855341dcee6a36c7d7dfcb3  staged-install.sh
a2e84a22727f425d65dfdd474a54d816007b5dd936c7400fe5ec40f27d7b6d26  stable-0.1.812-claude-code.tar
d54058d55b5f75999d499f71b58d150b399e61435efd09f4ad9cd94d40494aee  driver-433-r2.tgz
a5b53f502d0cc30e4d5d1444dd7be3ace6d2bd2e8f73751e063964535279cfea  supplemental-433.tgz
```

One disposable large Boat, `--no-env --no-snapshots --no-monitoring`.
Transfer SHA checks passed for all four assets and 32 driver and supplement
files. `bash scripts/boat-setup.sh`: Node 26.13.0 tar SHA OK and version
confirmed on three loopback OpenSSH guests. No Node 22 run, live account,
managed pool or full suite. Each cell used fresh HOME, XDG, temp, synthetic
Git clone, linked roots A and B, clean guest caches, Vitest 5.0.3,
node:test and ESLint 9.39.1. Command pool, planning remote, `whenLost:
not-run`. Simulated attended Claude sessions using the installed lines.
Times below in seconds from each scenario start. Read SQLite, command
files, hook results, process samples and provider logs. No failed case
rerun. Optional early provider tracing setup failed before launching the
rollback fixture (missing Python import). Used the supplement's EXIT trap
only from the loss cells onward. `boat deletion status` confirmed deletion.
The coordinator verified the supplemental reproduction instructions and
probe deltas (`repro433r5.tgz`, SHA-256
`3e4c1b9d0be6bfd2b84b56a2a6649e5e89babb40e8911d7f9a6dbdbf2794c88f`).

## Gated idle delivery

`G='--no-stable-session --gated --attended --idle --own-edits --observe 10'`.
`bash scripts/chain433.sh "r11n:$G"` first, untraced. After rollback,
`python3 extra/edit.py` and the [R4](beta-7-package-r4.md) trace chain:
`r11s` replaces `--no-stable-session` with `--stable-unattended`,
`r11np` adds `--gated-prior-pass`, `r12` adds `--restart-pending` to G.
`fast` after the two stopped edits used G with only A's Fast delayed 350 ms.

- **r11n:** PID 7445. SessionStart waiter exited 0 at 4.737. Baseline
  wait 3, ten unknown. Gate closed at 11.105. Edited title and sent
  PostToolBatch. `status --full` showed Vitest running `test/title.test.ts`.
  Fast and Slow returned 0 empty. Stored idle main turn had that file and
  revision 1 key `b0da25fd` at 12.303. Gate opened 15.332. Sole Stop
  waiter exited 2 at 16.023, first FAIL on g1. Idle key cleared. Wait 1,
  silent next batch, one FAIL -> PASS and wait 0.
- **r11s:** Stable served A. Cached stable prompt, waiter, batch and end
  exited 0 after upgrade. Native held the store. Same service 13208 and
  both registrations throughout. Baseline wait 3. SessionStart waiter
  13544 took L2 at 14.263, admitted Pending on turn 0, polled six times.
  PostToolBatch advanced the turn. Stop dispatched at 16.325 while that
  waiter ran. It got refusal 4 at 16.663 and exited 0. Stop waiter 13820
  took L2 at 16.871. Actual overlap, no observed busy on L2. Fast answered
  silent 17.729. Same engine and generation, turn 1, Pending 17.782.
  Idle key `b0da25fd` present 17.806 through release 20.817. Twelve polls,
  Wake, accepted vote confirmed at 21.304, exit 2. First g1 FAIL once,
  completed run `832a006d`, idle key cleared. Wait 1, silent next batch,
  one repair alert, wait 0. Neither case sent the title failure to B.

### Cold failures, not idle delivery verdicts

`strace -f -ttt -yy -s 8192` attached to A's `host.py` before SessionStart,
following shells and descendants including the starting clone process.
B's host was not attached. The reducer retained hook roles from `execve`,
`flock` aliases, parseable `sendto`/`recvfrom` dispositions and `exit_group`,
not signal causes or daemon internals. Independent `/bin/sh -c` commands,
30 s sync timeout, 3700 s waiter and Slow. No host timeout. A SessionStart
exited 0 empty both streams in all three. Each acquired locks. Driver
`listed()` accepted `Revision: 0` with `still starting`; it excludes
`still listing` and `not listed` but does not require registration.

| Cell | A SessionStart ms / service sampled | Evidence |
| --- | --- | --- |
| r11np | 1839 / 15261 | Preflight reply then send, no confirmed admission. Only B registered, even in final DB. Prior-pass wait 3. |
| r12 | 2143 / 16838 | No parsed SessionStart reply. Neither root registered at gate. PID 17396 by CLI stop, which said no daemon running. Explicit start registered only A at revision 0 on already edited inputs. PID 18173 at repair sample. |
| fast | 1981 / 26476 | One parsed SessionStart send, no parsed reply. Neither root registered even in final DB. Later PIDs 27062 and 27400. No provider log. |

No title running, idle turn, earlier result or admitted Stop waiter before
release. Failure and repair waits 3, zero runs. In r12 the failure wait
said lookup-only, not a recovered pending edit. `r11np` and `r12` drivers
exited 0 anyway. `fast` exited 1 copying the absent log. No more specific
startup error captured. The cold untraced r11n and warm traced r11s are
controls, not proof of cause. Tracing may affect deadlines; no measured
internal expiry. Neither restart exception excuses a missing verdict.

### Two separate warm controls

After the 13 primary cases, two new stable-served fixtures. Explicit
`start` on each root before native sessions. Required both registrations,
`status --full` awake with remote keys and ten unknown on g1 and g2,
then title actually running before Stop. Traced only A's Stop waiter via
a shell barrier before exec. Neither case replaces a cold failure.

**Prior pass and delayed Fast.** PID 57012. Revision 1 PASS `2186ba1b`,
wait 0. Sole Stop waiter 57962. Despite delaying Fast by 350 ms, it
returned silent at 51.830 and the idle revision 2 `f3ddffe8` was present
at 51.833 **before** waiter admission at 52.022. **463's admission before
Fast End remains unproven.** Gate opened 54.938. Ten polls, Wake, vote
confirmed, exit 2 at 55.745, one g1 PASS -> FAIL. Wait 1, next batch
reported a code change but did not repeat the failure. Repair batch
returned before the revision 3 pass. Wait 0. No subsequent tool batch to
check recovery notification. Not a lost verdict.

**Restart A only.** No prior result. Fast returned silent. Saved idle
turn `b0da25fd` at 46.952. SessionStart waiter exited 0 at 47.050. Stop
waiter 60535 found L2 busy five times, acquired at 47.050, admitted
Pending at 47.101. Two Pending polls. Still in the process sample at
47.865. CLI stop started 47.866. That waiter polled again at 48.025,
received refusal 0 on poll and cancel, exited 0 silent at 48.094.
Stop and start returned 0 at 48.211 and 48.530.

Service PID 59611, start tick 426045 unchanged. A registration advanced
36,427 ms and serving stamp 36,428 ms. Consumer registration and idle key
persisted. B awake on g2, registration and serving stamp unchanged. Only
A released and reacquired g1. Gate opened at 51.607. At 111.617 completed
run `eccb23a7` had stored revision 1 FAIL with the exact key still owed,
before wait 1. First subsequent tool batch delivered the failure once to
A at 111.859. Only FAIL -> PASS on repair, wait 0. No sibling delivery.
Delayed wake within decision 48304, not daemon replacement (40230).

## Stable-served upgrade and rollback

`--attended --stable-stop --rollback --settle-stable --nowait-for 30`.
Skipped relaunch stages per supplement. Stable daemon 9552 and idle waiter
9847 held the store. `sh staged-install.sh --prerelease --version
0.2.0-beta.7 --release-source <assets> --yes` refused the running waiter
(446, exit 1 in 6.285 s). Version 0.1.812 and both hook hashes unchanged.
Normal SessionEnd left no waiter. Same installer then succeeded in 1.283 s.

A broke the empty-title reader, added an independent passing test, lint
error and `grade`. B broke the helper used by three node:test files.
First failure batches at 34.892 on g1 and 34.962 on g2. Before manual
requests A listed 11. Completed run `52842f33` linked title FAIL `80f55de4`
and new PASS `7826ed73`. B's three failures in `849a9c06`. Remote keys,
matching blobs. `lint`: `no-unused-vars` 2:9. `code`: `grade` CC 25.
Lint waits A/B 1/0. A source plus new test and B source waits 1; new test
alone 0. Each session got one recovery batch before waits 0.

Removed B without Git prune or manually stopping either root. `sh
staged-install.sh --rollback --yes` named both including missing B, exit 0
in 499 ms. Release calls for g2 (`worktree-removed`) and g1 (`daemon-exit`).
Version and hook hashes restored. Cached native batch, Stop, Slow, waiter
and end exited 127 (removed wrapper). Fresh stable session acquired g1.
Ignoring baseline wait 0, `return t + "-r2";` made two tests fail with
that suffix on g1. Repair with a new comment made both pass. Completed
postrollback runs `86b8d91b` and `8fe9acc5` wrote revision 3 and 4 keys
`fa565df3` and `e2d37343`. One batch each way, waits 1 then 0, final
leased count zero.

## Ordinary stop and changed inputs (465)

`--attended --stable-unattended --nowait-for 20 --observe 0` on two fresh
clones. After mixed failure and repair, A's `stop` returned 0. Before and
after, ledger and disk agreed on `8fb5c761`, revision 2 PASS `5a6a7539`.
Changed disk alone, then PostToolBatch one second later. A registered anew,
same service and B registration. Revision 3 `start` recorded both hashes.
Prior pass stale, key null, exact marker absent in first batch snapshot.

| Edit / PID | Disk | Exact before → later | Key / new run | Alert / wait start |
| --- | --- | --- | --- | --- |
| Return `t` / 19261 | af98fc50 | e0d2f406 → 5fba9c37 | 80f55de4 / 085c1122 | 99.092 / 150.563 |
| Append `-fresh` / 23060 | 87bf423c | 66173928 → 3cf9d6be | 254fcef6 / 65eb31fb | 94.109 / 145.515 |

Both had a completed new run, current failure and cleared pending field
before wait 1. The first repeated revision 1's key. The second was new.
One g1 failure batch each (one and two failures). After B's separate
harness loss, wait 1 without a session, three failures once at replacement
SessionStart. Repairs arrived once per session, source waits 0.

## OpenSSH recovery (457)

`python3 extra/loss.py`, `bash extra/runloss bound drop` and `bash
extra/runloss first post`. Fresh assignments. `--attended --nowait-for
330`, ordinary batches and plain status before manual checks. Provider
wake returned 0 without changing the address. First two cells used
`--stable-unattended --bound-before`: both roots awake, ten unknown and
remote keys on distinct guests. Last two used `--no-stable-session`.

| Cell / service | g1 wakes | First failure batch A / B | First wait start | A revision 1 run |
| --- | ---: | --- | ---: | --- |
| Bound / 28613 | 3 | 167.250 g1 / 44.586 g2 | 376.795 | 2c5c10a1 |
| Drop / 33880 | 1 | 130.635 g1 / 49.161 g2 | 381.105 | 7754a62b |
| First / 46936 | 1 | 73.797 g3 / 73.852 g2 | 411.978 | dc1c8595 |
| Post / 52014 | 1 | 76.184 g3 / 15.729 g2 | 344.888 | 67aa6e80 |

- **Bound:** `--lose kill --restore-kill --recover-after 75`. Killed g1
  at 32.752, edited 33.059, restored 107.821. Wake gaps 60.793 then
  33.882 s across runners. Vitest sampled back at 126.534. Old node:test
  channel reported exit 255. node:test sampled back at 160.672.
- **Drop:** `--lose drop --recover-after 75`. Blackholed traffic at
  36.844, edited 37.145. Routed invalidate timed out after 30 s. Restored
  111.910, runners back 122.763 and 124.697. In both bound cases A
  recovered without release, replacement or spill. B continued on g2.
- **First:** `--first-connect-dead`. SSH down before acquire. A woke g1
  after 59 ms and released it after 123 ms. A acquired g3 after 60.045 s
  of rest. Edited at 72.739.
- **Post:** `--lose kill --lose-after-edits --restore-kill --recover-after
  75`. Edit 4.634, kill 5.956. Released g1 8 ms after wake, acquired g3
  after 60.164 s of rest. Reported before g1 returned at 80.979. Neither
  replacement cell had a sampled g1 runner. No proof of prior binding here.

All four: before named waits A listed 11 and stored `80f55de4` FAIL and
`7826ed73` PASS together in the completed runs above. Both roots had remote
keys and matching before/after blobs. One A failure and three B failures,
each reported once in its own session. Source waits 1, new test alone 0,
lint waits A/B 1/0, `no-unused-vars` 2:9 and `grade` CC 25. Repairs gave
waits 0 and one recovery batch per session, not always before the wait.
Both stops and provider releases returned 0. CLI marks absent → A → both,
legacy absent. Locks and provider markers cleared, detached registry,
zero leased and service exit by pidfd. No claim about internal inventory
acknowledgements or request IDs from these external observations.

## Offline stop (475 and 476), separate finding

**Both stops succeeded.** No provider, lease, lock or process leak observed.
This tests [476](beta-7-retire-exited-runner.md) on a bound A with a live
sibling at stop. It does **not** reproduce [R4](beta-7-package-r4.md)'s
B acquisition timing. Neither root produced a result. No hook or retry
between stops. No post-outage replay attempted.

`bash extra/runloss outage` (`--stable-unattended --attended --lose outage
--nowait-for 330`). Gave A 15 s to settle before B's SessionStart, no
both-ready barrier. No hook tracing. A's Vitest and node:test processes
sampled on g1 at 21.887 and 23.577. At 39.919 A was awake on g1 with ten
unknown, remote keys. Disabled acquisitions and killed each guest's
processes, all down at 40.112. No live non-zombie guest processes in any
teardown snapshot. This is separate from SSH client state.

**B timeline.** Attended SessionStart and waiter dispatched at 39.732.
Start exited 0 empty at 39.826. At 39.920 to 39.941 `status --full` said
no daemon, not registered in store. No independent pre-loss Stats or
registration marker. Cannot exclude an accepted but unpublished engine.
No Before. At 42.114 changed `lib/util.mjs` to `return a + b + 1;`.
First PostToolBatch 43.140 to 43.212 said registered at revision 0.
SQLite `registered_at` was 1,057 ms after helper mtime. The first provider
acquire came after the edit. Sixteen attempts returned 1, none available.
No g2 allocation. SessionStart waiter exited 0 silent at 520.252. B's
hash `4249d122` matched disk as a baseline, **no revision row**. Not proof
that an observed edit survived, nor that stop lost one. No verdict expected
under permanent loss. First-edit coverage remains unresolved.

A edited at 42.113. The first g1 wake came 30.715 s after reported loss,
then gaps of 60.566 and 120.126 s. A fourth during manual checks. All
returned 0 without restoring SSH. Final `testFiles` note: connection
refused. No installed evidence separating per-runner prior exit status,
Close, drain or internal retirement path. Do not infer the [475](beta-7-offline-stop.md)
probe's precise cause. Source waits A/B exit 3 in 60.032/60.023 s, new
test alone 3 in 60.013 s, lint waits 3 in 20.013/0.073 s. No false pass.

`strace` on each installed CLI stop reduced Stats and Unregister replies.
PID 39484, start tick 263975. Both roots active before stop. Registration
prefixes A `1ae36c`, B `ff87f9`. Both replies `failed:false`,
`cleanupFailed:false`. `ownerFailures` and `cleanupFailures` zero before
A, after A and before B. Same B registration, dormant and awaiting a lease.
Both `daemon-stopped:<id>` legacy keys absent at every sample.

| Sample | CLI `.sqlite.stopped` tree A / B | SQLite lock holder | Provider `taken` / counted leases |
| --- | --- | --- | --- |
| Before A | absent / absent | PID on both | g1 / 1 |
| After A, exit 0 | 8eb9a40f / absent | PID on B | none / 0 |
| Before B | 8eb9a40f / absent | PID on B | none / 0 |
| After B, exit 0 | 8eb9a40f / 41c7ccf1 | none | none / 0 |
| After pidfd exit | same | none | none / 0 |

A released g1 (`daemon-exit`, provider exit 0), detached with no lease
object. Final `ps`: 0 daemons, 0 test processes. No store holder. At each
stop snapshot A retained the four revision 1 changes. Final hashes matched
Git: title `af98fc50`, new test `4bbaf35e`, lint `f03879c8`, complexity
`36a485c4`. A unlisted with ten test-file rows, no key or pending field
set. B zero such rows. Neither had known states, runs or results. These
counts do not prove future scheduling.
