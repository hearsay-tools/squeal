# Beta.7 installed package, candidate 6 (032-433)

2026-12-22. Linux x64, Node 26.13.0. **Installed observations only.**

**Partial, not a clean matrix.** Automatic verdicts returned on the same
guest after both kinds of bound loss. After dropped SSH, two original
runner hosts still held memory 133 s after successful provider release.
The coordinator stopped the matrix there. First-connect failure and
post-edit kill remain unrun. Wall times below use Europe/Warsaw.

## Provenance and controls

Coordinator's verified release-bundles handoff `51008485918`, commit
`14073f2a774674e88078ece649fa5de3106d4b91`, `0.2.0-beta.7`. No second
CI query. `git rev-parse`, `sh -n`, `cmp` against `git show <sha>:install.sh`
and `git archive squeal--v0.1.812 plugins/claude-code` succeeded with
replacement objects disabled. Both `sha256sum -c` checks passed. Verified
archive size and digest, descriptor binary size and digest, both commit
fields, and every payload path, mode, size and digest against both supplied
Linux x64 manifests. Same 46 payloads as [R5](beta-7-package-r5.md).
No installer, binary or bundle changes.

```text
aec667894fad1dde8b934a0a4b424391a0b89fd17dce81d8d81a03ffb4851ae3  squeal-linux-x64.tar.gz
4c63e962e933e7f8c6886e243e8d691add193a7ff8750be35a662a08cb92ff7d  squeal-linux-x64.sha256.json
edd26f0fab1a35fafb600ca00d0d09eaa27cd64254b5ab539e850b206a9bedb7  bin/squeal
ac1fd469510ab03e55109e90eb4f2c8f4f488ec23162e78d52889ee6390a2f58  dist/cli/runner-host.mjs
634db65e3cf934e4519d6046d8ed0237603683975855341dcee6a36c7d7dfcb3  staged-install.sh
a2e84a22727f425d65dfdd474a54d816007b5dd936c7400fe5ec40f27d7b6d26  stable-0.1.812-claude-code.tar
d54058d55b5f75999d499f71b58d150b399e61435efd09f4ad9cd94d40494aee  driver-433-r2.tgz
a5b53f502d0cc30e4d5d1444dd7be3ace6d2bd2e8f73751e063964535279cfea  supplemental-433.tgz
3e4c1b9d0be6bfd2b84b56a2a6649e5e89babb40e8911d7f9a6dbdbf2794c88f  repro433r5.tgz
c171196455e894f7ae2e40e36066a1fd815c02cea183809e2bacc9471fa1e7ec  repro433r6.tgz
```

One disposable large Boat, `--no-env --no-snapshots --no-monitoring`.
Setup wrapper exited 1 before transfer: the CLI returned JSON lines rather
than a bare ID. Used that Ready ID, no second creation. All 41 original
inputs verified after transfer. `bash scripts/boat-setup.sh`: Node archive
SHA OK, three distinct loopback OpenSSH users reported v26.13.0. Fresh
HOME/XDG/temp, synthetic Git clone, two linked roots and wiped guest caches
per case. Vitest 5.0.3, node:test and ESLint 9.39.1, command pool, remote
planning, `whenLost: not-run`. No real project, harness account, managed
pool, floor run or full suite. No failed scenario retried.

Driver delta and `r6/REPEAT.md` supplied separately. Times are seconds
from scenario start unless specified. Simulated attended Claude sessions,
installed commands, PreToolUse before session edits and creates, then
PostToolBatch. Separate processes for Fast, Slow and waiter, dispatched in
installed order without waiting for Fast to finish. Read-only SQLite,
process samples and passive Stats pinned to the fixture clone and version.
Before native edits or bound loss, require both exact worktree IDs active
with registration, Ready greeting, `observation.ready`, ten files and ten
keys including title on each, distinct awake `status --full` remote-key
lists with ten unknown, zero results. IDs below are abbreviated only for
reporting. Neither SessionStart nor the saved hash proves admission.

## Gated title and idle delivery

`bash r6/one r11n` first, no tracing. `--no-stable-session --gated
--attended --idle --own-edits --observe 10`. No prior result. A and B
SessionStart commands returned output after 1407 and 75 ms. A's waiter
exited 0 at 4.884. Positive Stats at 11.065, PID 7726, registrations
`6f8ffcc5` and `63c33624`. Baseline source wait 3. Closed gate, broke
`empty title`, saw Vitest running revision 1 `b0da25fd`. Silent Slow and
Fast, durable idle key at 12.359. Still running with no result when
released at 15.379. Sole Stop waiter exited 2 at 15.964 with g1 FAIL.
Same registrations, completed failure and idle key cleared before wait 1.
Next batch silent, one FAIL -> PASS, wait 0. No wire claim for this case.

**Overlapping waiters.** `python3 extra/edit.py; python3 r6/adapt`.
`r11s` substitutes `--stable-unattended`. Cached stable prompt, waiter,
batch and end all exited 0 after the switch. Reduced strace on A's host
and descendants only. PID 13739. SessionStart waiter 14082 acquired L2,
admitted Pending on turn 0, polled 20 times and got refusal 4 at 19.293
just after PreToolUse. It exited 0 before Stop at 20.380. **No overlap.**
Stop waiter 14545 took L2, admitted Pending on turn 1, 13 polls, Wake,
confirmed vote, one exit 2 at 24.010.

Separate approved `python3 r6/ext; bash r6/one r11s-external`: external
write, no Edit tool, Read batch, Stop. PID 16495. SessionStart waiter
16833 took L2 at 13.574, Pending turn 0 at 13.742, 24 polls. Stop at
20.021. Refusal 4 at 20.061. New waiter 17285 already had L1 at 20.106
when 16833 exited at 20.117. L2 acquired at 20.141. Actual process overlap,
no measured L2 busy. Pending turn 1 at 20.219, silent Fast reply 20.242,
saved idle key 20.245. Released 23.273. Thirteen polls, Wake, accepted
vote confirmed, exit 2 at 23.681. Both cases delivered the current g1
failure once, no duplicate, one recovery, waits 1 then 0.

**Fast End (463).** `python3 r6/late` after regenerating the driver.
Attached to A's host only after positive listing. The prior controls
established revision 1 PASS `2186ba1b` by a live edit, wait 0. `fast`
and stable-served `warmprior` use the supplement's 350 ms Fast launch
delay. No product timer change. Compare Pending with the Fast request,
not just the silent reply or later idle snapshot.

| Cell / waiter | Pending | Fast admit sent / silent reply | Idle key | Gate released / exit 2 |
| --- | ---: | --- | --- | --- |
| r11np / 19663 | 12.555 | 12.524 / 12.584 | `f3ddffe8` | 15.626 / 16.076 |
| fast / 21680 | 12.734 | 13.015 / 13.087 | `b0da25fd` | 16.150 / 16.658 |
| warmprior / 26614 | 20.014 | 20.288 / 20.353 | `f3ddffe8` | 23.389 / 24.025 |

Ordinary prior did **not** prove admission before End. Both delayed
controls did. All three kept the idle key while running, then Wake,
positive vote reply, one g1 failure, cleared key before wait 1. One
recovery and wait 0. No title failure to B.

**r12, worktree restart, not daemon replacement.** `--restart-pending`.
Waiter 23830 acquired L2 and got Pending at 11.025. Fast answered silent.
Idle main turn with `b0da25fd` at 11.062. Same waiter in live sample at
11.109 when CLI stop began. Stop returned 0 at 11.275. Poll refused 4 at
11.309, waiter exited 0 silently. Start returned 0 at 11.464.

PID 23211, start tick 103604, service `586d920a`, B registration
`2279696a` on g2 unchanged. A `3d24f9e5` running → absent, key queued →
`37fb9d69` active but not ready → ready and running again before release
14.504. Only A released and reacquired g1. Same consumer registration and
idle key through restart. Current failure stored by a completed run at
the 74.531 sample before wait 1. No idle wake. First subsequent batch at
74.667 delivered once to A; only recovery on repair, wait 0. Within 48304,
not evidence for 40230 or a waiver for lost work.

## Upgrade, mixed verdicts and rollback

Second fixture, `bash r6/one rollback`, `--attended --stable-stop
--rollback --settle-stable --nowait-for 30`. Stable daemon 9891 and idle
waiter 10173 both held the store. `sh staged-install.sh --prerelease
--version 0.2.0-beta.7 --release-source <assets> --yes` refused the live
waiter (446, exit 1, 5.868 s). Version 0.1.812 and hook hashes `b48ccfe7`
and `19ed6faa` unchanged. Normal SessionEnd left no waiter. Only then
the same installer exited 0 in 1.077 s. Native PID 10429.

A broke the title reader, added an independent passing test, lint error
and complex function. B broke the helper used by three node:test files.
First batches at 26.045 and 26.097 delivered one g1 and three g2 failures
respectively. Before any named wait, A listed 11 and completed revision 2
with `80f55de4` FAIL and `7826ed73` PASS. B stored three failures at
revision 1. Local runner-host processes sampled at startup are not proof
of local test execution. `lint`: `no-unused-vars` 2:9. `code`: `grade`
CC 25. Lint waits 1/0, combined A and source-only A and B waits 1, new
test alone 0. Source repairs reported once each before both waits 0.

Ended B session and removed its checkout without Git prune or manual
stops. `sh staged-install.sh --rollback --yes` named both including
missing B, exit 0 in 266 ms. Releases g2 `worktree-removed` and g1
`daemon-exit` returned 0. Stable launcher version and both hook hashes
restored. Cached native batch, Stop, Slow, waiter and end each exited 127
(wrapper gone), no store holder sampled. Fresh stable acquired g1. Not
counting baseline wait 0: adding `-r2` to the return produced two sqg1
assertions with that suffix. Repair added a new comment. Completed new
stable runs `96587de4` and `1327690b` after rollback, revisions 4/5,
keys `fa565df3` and `e2d37343`. One batch each way, waits 1/0. Final
release 0, detached and zero leased.

## Ordinary stop, then edit (465)

`bash r6/one seen` and `bash r6/one fresh`, stable-unattended and native
attended, `--nowait-for 20 --observe 0`. After mixed failure and repair,
A revision 3 current PASS `5a6a7539`, ledger and disk `8fb5c761` on both
sides of stop (exit 0). B stayed registered, A absent. PreToolUse then
write changed disk alone. PostToolBatch observed revision 4 `start`, old
pass stale, key null, exact marker absent. Before wait 1, a new completed
run, current FAIL and pending cleared. Same service and B registration,
new A registration. No manual start.

| Cell / PID | A registration | Disk / exact marker before → after | Failure key | Alert / wait start |
| --- | --- | --- | --- | --- |
| seen / 28286 | `93d40527` → `59a1af25` | `af98fc50` / `22ada255` → `f8193cd6` | `80f55de4` | 86.636 / 137.205 |
| fresh / 32189 | `d0c64326` → `0cb1581e` | `87bf423c` / `4ba373ed` → `d425c8f4` | `254fcef6` | 87.430 / 138.031 |

First repeated revision 2's key. Second appended `-fresh` and failed
both title tests. One g1 batch per cell. Separate B harness loss: wait 1
without session, three failures once at replacement SessionStart. One
repair batch per session, waits 0.

## Permanent outage and offline stops (475, 476)

`python3 extra/loss.py; python3 repro/off; python3 r6/adapt; python3
r6/loss` with `repro/add` already applied. `bash extra/runloss outage`.
Stable-unattended then native attended, 15 s A head start. B's SessionStart
returned output at 28.529. PID 36589 tick 172104 service `0ef34716`.
Both runners sampled on each guest. Stats at 33.542 and 33.593: active
`1e5064e9` A/g1 and `0b64322a` B/g2, ready, ten keys each. All three guests
down at 33.645, acquisitions disabled. First write at 35.692. Same active
registrations but no longer ready at each of five roughly minute-spaced
samples, through 367.931. No release or replacement until stop.

Before manual checks, **five g1 wakes and three g2 wakes**. First two g1
calls at 09:55:05.342 and 09:55:05.365 (Europe/Warsaw), 23 ms apart,
different PIDs 37569/37581, same parent, owner and machine. Both returned
0. Two unreachable-since timestamps 09:55:05.359 and 09:55:05.385, 17
and 20 ms after the respective calls. `testFiles` cited the first; a later zero-files
notice during manual checks used the second. No per-runner identity in
provider logs. Next g1 gaps 30.531, 60.062 and 120.208 s. g2 gaps 60.062
and 120.165 s. Two more g1 and one g2 wake during manual checks. All
returned 0 without restoring SSH. `status --full` showed connection
refused and no remote plan. A combined and B source waits returned 3 in
60.011 and 60.009 s; new test alone 3 in 60.013 s. Lint waits 3 in 20.003
and 20.004 s. Explicit no verdict, no failure or pass delivered.

SessionEnd then CLI stop A and B once each. No hook or retry between.
Reduced stop-client strace replies: both exit 0, `failed:false`,
`cleanupFailed:false`. Stats `ownerFailures:0`, `cleanupFailures:0`
before A, after A and before B. B retained the same registration after A.
Legacy `daemon-stopped:<id>` absent for both at every cut. File marks
below are `locks/<id>.sqlite.stopped` tree prefixes, not provider state.

| Cut | CLI A / B | SQLite lock holder 36589 | Provider taken / leased |
| --- | --- | --- | --- |
| Before A | absent / absent | both | g1,g2 / 2 |
| After A | `ba3e2e5f` / absent | B | g2 / 1 |
| Before B | `ba3e2e5f` / absent | B | g2 / 1 |
| After B | `ba3e2e5f` / `16310dcc` | neither | none / 0 |
| After pidfd exit | same | neither | none / 0 |

Both `daemon-exit` releases returned 0. Both detached, no lease objects,
store holders or non-zombie guest processes left. `ps`: 0 daemons, 0 test
processes. No evidence of an owner or cleanup error. Both were bound,
not the R4 acquiring sibling. Cannot identify a prior runner exit, Close,
drain or retirement cause from this run.

A interval revisions 1/2 saved title `af98fc50`, complexity `36a485c4`,
lint `f03879c8` and new test `4bbaf35e`. B watch revision 1 saved helper
`4249d122`. All matched disk before and after each stop. Ten file rows
per root, zero keys or pending fields set, zero known states, runs or
results. Final owed metadata values `{}`. Persistence is not proof of
future scheduling. No restoration or replay in this permanent outage.

## Loss after binding (457)

`bash extra/runloss bound` then `bash extra/runloss drop`, each followed
by `python3 r6/report <cell>`. Both exited 0. `--stable-unattended
--attended --bound-before --nowait-for 330 --recover-after 75`.

| Cell | PID / start tick / service | A / B registrations | Both ready | Loss / title edit / restored | First FAIL batch A / B | First wait |
| --- | --- | --- | ---: | --- | --- | ---: |
| bound | 43802 / 230310 / `dd90ea79` | `2e776022` / `5370c921` | 18.224 | 18.305 / 18.653 / 93.333 | 120.569 / 19.836 | 357.362 |
| drop | 49123 / 270226 / `53d8377a` | `478d3bb7` / `aa8e6cf1` | 18.875 | 18.941 / 19.289 / 93.971 | 111.092 / 20.462 | 357.929 |

- `--lose kill --restore-kill`: g1 down, `testFiles` connection refused.
  Four g1 wakes: 10:04:29.660 and 10:04:29.682 (44683 and 44695, 22 ms
  apart, no runner attribution), then 10:05:00.225 and 10:06:00.350.
  Backoff gaps 30.543 and 60.125 s after the pair. Same guest's sshd
  restarted. Vitest and node-test hosts sampled at 111.508 and 112.815.
- `--lose drop`: fixture blackholed only g1 loopback SSH in both directions
  (INPUT TCP destination 2231, OUTPUT TCP source 2231). No guest kill.
  One g1 wake at 10:12:00.782. No second interval to measure. No specific
  client exit cause or timeout captured. New hosts at 108.008 and 109.050.

All wakes returned 0 for g1. No release, reacquisition or spare guest
before teardown. Same clone and registrations across samples. Around 80 s
A was not ready, then ready with 11 keys. B stayed ready on g2 with ten.
Before manual checks, A revision 2 `80f55de4` FAIL and `7826ed73` PASS,
B revision 1 three failures. One batch each, g1 and g2 respectively.
A combined and both source waits 1, independent test 0. Same lint 2:9
and CC 25, lint waits 1/0. One repair batch each then waits 0. Four
completed runs, 20 results. No internal request or inventory trace.

Both cells: CLI marks A/B absent before A, A only after A and before B,
both after B (`892a59b2`/`3021a148` bound, `263a9956`/`39e4e594` drop).
No legacy marks. Each stop exited 0, `failed:false`, `cleanupFailed:false`,
zero owner and cleanup failure counters at pre-stop samples. Both releases
`daemon-exit` returned 0. Locked roots, leases and taken markers 2 → 1 → 0.
Both detached. pidfd confirmed exit. CLI `ps` showed zero daemons and test
processes. Guest OS sample after bound showed just the three listeners.

### Drop: successful release did not close the old guest sessions

Same sqg1 tree `cf599f1a9121b71c`. Replacement hosts were gone at final
inspection. **Both pre-drop beta.7 hosts survived** with unchanged parents.

| Runner | Started / first sampled | PID / sshd / privileged parent | Replacement PID / sshd | Final age / RSS KiB |
| --- | --- | --- | --- | --- |
| node-test | 10:10:58 / 10.252 | 49309 / 49308 / 49302 | 50789 / 50788 | 515 s / 72,628 |
| Vitest | 10:10:59 / 11.317 | 49363 / 49361 / 49355 | 50721 / 50720 | 514 s / 141,736 |

Fixture release removed the taken marker, returning 0 at 10:17:21.600.
At 10:19:01 each sleeping host's stdin pipe still had a writer in its
sshd parent. `ss` showed two server-side ESTAB sockets, no client peers,
empty queues, keepalive about 111 minutes. Still present at 10:19:35,
beyond 133 s after release. No active tests, continuing writes, wrong
results or lease leak observed. Retained processes and memory could
overlap later reuse. No proof of corruption, natural exit or stable behavior.

`sshd -T`: ClientAliveInterval 0, ChannelTimeout none, TCPKeepAlive yes.
Kernel keepalive 7200 s / 75 s / 9 probes. Client ServerAliveInterval 15
and ServerAliveCountMax 3 do not bound server lifetime. [021 D20.5](../../021-remote-store-and-execution/spec.md#d20-idle-local-runner-hosts-close)
excludes remote hosts from idle close. At the staged commit, the 5 s in
`src/core/runner-host/host.ts` bounds adapter shutdown after Close or EOF.
The 500 ms in `src/cli/runner-host.ts` follows host return. Neither starts
on packet loss. Neither Close nor EOF proved here. R5 checked release,
locks, leases and service exit, not the original remote PIDs' deaths.

Keep [482](beta-7-cold-registration.md) and [483](beta-7-sibling-start.md)
open. Three traced R5 cold starts lacked A at the gate. The separate
279 ms prelaunch miss remains unexplained. R5 B admission before outage
is unknown. R6 required both ready and did not test a pre-ready write.
No signals or workaround after drop. Keepalive exceeded the Boat TTL.
Deleted the sole Boat and verified deletion completed at 10:19:46.
No `--first-connect-dead` or `--lose-after-edits` run on R6.
