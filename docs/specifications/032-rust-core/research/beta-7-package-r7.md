# Beta.7 installed package, candidate 7 (032-433)

2026-12-22. **FAIL.** After a post-edit kill, A's repair wait returned 3.
The pass came 2.593 s too late. [501 chronology](#fail-post-edit-kill-repair-wait-3-501).
Neither installed two-waiter control proved overlap. The independent drop
recovered but left two original guest runners after successful release.
Times in seconds from scenario start unless marked. Hashes, service and
registration IDs in observations are prefixes.

## Inputs and method

Coordinator's verified release-bundles handoff `51032180966`, Linux x64
musl `0.2.0-beta.7`, `a9ea7ce8727c3d97bdfe4fe10ee7d2def1151515`.
No new CI query. `GIT_NO_REPLACE_OBJECTS=1`. `git rev-parse --verify`,
`sh -n`, `cmp` with `git show <sha>:install.sh` and `git archive
squeal--v0.1.812 plugins/claude-code`, both workflow `sha256sum -c`
checks passed. Confirmed both commit fields, archive and descriptor
binary sizes/digests, all 46 payload paths, modes, sizes and digests
against bundle and supplied R7 manifest. Compared the whole R6 manifest
allowing only native size/hash to change: `bin/squeal` mode 0755,
38,577,624 → 38,573,528 bytes. No installer or payload edits.

```text
9307f8a4aed019074bd0d285ca907c700e633aa3daa01a13d8511d28b464b5a1  squeal-linux-x64.tar.gz
fb6cde4ff01405f266bc5cfe9941bf4e5d0d16df32ceacc3173a7f13bc37d9ca  squeal-linux-x64.sha256.json
716f13e379588ad102bbff3f198a8bdc1a21396f28b81093a772735f9568c9bf  bin/squeal
ac1fd469510ab03e55109e90eb4f2c8f4f488ec23162e78d52889ee6390a2f58  dist/cli/runner-host.mjs
634db65e3cf934e4519d6046d8ed0237603683975855341dcee6a36c7d7dfcb3  staged-install.sh
a2e84a22727f425d65dfdd474a54d816007b5dd936c7400fe5ec40f27d7b6d26  stable-0.1.812-claude-code.tar
```

All four [R6 driver pins](beta-7-package-r6.md#provenance-and-controls)
matched. Followed `r6/REPEAT.md` with updated asset pins and preflight
comparison. 41 input and 10 delta checks OK before and after transfer.
One large disposable Boat, `--no-env --no-snapshots --no-monitoring`.
`bash scripts/boat-setup.sh`: Node archive SHA OK, three distinct loopback
OpenSSH users v26.13.0. Fresh isolated HOME/XDG/temp, synthetic Git clone
and linked roots A/B, clean guest caches per cell. Vitest 5.0.3, node:test,
ESLint 9.39.1. Command pool, remote planning and `whenLost: not-run`.
No live project or provider. Installed checks only, no floor or full suite.
All 15 driver exits 0. No scenario retries. First pathless watcher status
exited 1 on **both** roots in r11n, r11np, fast, r12, first and post:
status unavailable, no store yet. None counted as ready.

Simulated attended Claude sessions, installed command lines, PreToolUse
before session writes, PostToolBatch, concurrent Fast, Slow and waiter
commands dispatched in installed order at Stop. Read-only SQLite plus
process samples and pinned Stats. Required **both** exact worktree IDs
active with registration, Ready greeting, `observation.ready`, ten files
and ten keys including title each, zero results and `status --full` awake
remote-key lists with ten unknown on distinct guests before native edits.
Not inferred from SessionStart, a starting message or a hash. This does
not close [482](beta-7-cold-registration.md)'s three traced startup misses
or the separate unexplained 279 ms prelaunch miss. Nor does it establish
B admission before R5's outage or cover a write before readiness ([483](beta-7-sibling-start.md)).

## First title failure (458)

`bash r6/one r11n` first, no tracing. `--no-stable-session --gated
--attended --idle --own-edits --observe 10`. No prior result. A/B starts
returned output at 5.239/5.320, A SessionStart waiter exited 0 at 5.008.
Both ready 12.388, PID 7429, registrations `b4fa2787`/`d7b854b8` stable.
Baseline wait 3. Broke `empty title`. Vitest running revision 1 `b0da25fd`.
Silent Slow and Fast. Saved idle main turn with that key 13.738, still
running without results immediately before release 16.785. Sole Stop
waiter exited 2 with g1 FAIL at 17.399. Completed failure and idle key
cleared before wait 1. No wire admission claim. One recovery batch
78.056 before wait 0.

## Stable-served upgrade and rollback

Second fixture `bash r6/one rollback`, `--attended --stable-stop
--rollback --settle-stable --nowait-for 30`. Stable daemon 9460. `sh
staged-install.sh --prerelease --version 0.2.0-beta.7 --release-source
<assets> --yes` refused idle waiter 9758 (446, exit 1, 5.898 s). Hook
hashes `b48ccfe7`/`19ed6faa` unchanged. Only after normal SessionEnd
and no waiter left did the same installer succeed (1.199 s).

PID 10019, registrations `d01b98f6`/`211f050b`, both ready 30.218. A
broke the title reader, added an independent passing test, lint error
and complex function. B broke three node tests via `lib/util.mjs`.
One failure batch each at 31.586/31.661, g1/g2. Before waits A listed
11, completed revision 2 FAIL `80f55de4` and PASS `7826ed73`, B three
failures revision 1. `no-unused-vars` 2:9 and `grade` CC 25. Lint waits
1/0, combined A and source-only A/B waits 1, new test alone 0. By the
rollback wall clock anchor, A/B repair passes recorded about 68.655/68.726,
before repair waits (68.829/68.830, both 0). B recovery batch by 68.829,
A **after** waits at 79.040. No duplicate.

Ended B session and removed checkout without Git prune or manual stop.
`sh staged-install.sh --rollback --yes` named both including missing B,
exit 0 in 598 ms. Releases `worktree-removed` g2 and `daemon-exit` g1
returned 0. Version 0.1.812 and hook hashes restored. Cached native batch,
Stop, Slow, waiter and end each exited 127 (wrapper gone). No holder
sampled. Fresh stable acquired g1. Not counting baseline wait 0: adding
`-r2` produced two sqg1 assertions with that suffix. New repair comment.
Completed postrollback runs `b1174901`/`5fa64d86`, revisions 4/5, keys
`fa565df3`/`e2d37343`. One batch each way before waits 1/0. Final
release 0, detached and zero leased.

## Waiter ownership

`python3 extra/edit.py; python3 r6/adapt`, `r11s` uses stable unattended
before native. Cached stable prompt, waiter, batch and end returned 0.
Reduced strace on A's host and descendants. Both ready 28.103. PID 13495.
SessionStart waiter 13845 took L2 at 20.634, Pending turn 0, 27 polls,
refused 4 after PreToolUse and exited 28.652 before Stop at 29.612. Stop
waiter 14334 took L2 at 29.854, Pending turn 1, 13 polls, Wake and
confirmed vote, exit 2 at 33.727. **No overlap**, as on R6.

Separate `python3 r6/ext`, `r11s-external`, PID 16172. Both ready 18.845.
External write 18.901, no Edit, installed Read batch, Stop. SessionStart
waiter 16510 took L2 13.613, Pending 13.750, 24 polls, refused 4 at
19.987, exit syscall 20.00021. Driver reported overlap at 20.001. But
16968 first observed on L1 20.01968, L2 20.027, Pending 20.056. Unlike
R6, **no demonstrated process overlap**. No measured L2 contention.
Silent Fast answer 20.117, idle key 20.120. Released 23.149. Fourteen
polls, Wake, confirmed vote and exit 2 at 23.752. Both controls stored
current g1 failure and cleared the idle key before wait 1. One failure
and recovery each, recovery before wait 0. Neither sent title failure to B.

## Fast End (463) and worktree restart

Regenerated driver, `python3 r6/late`. Attached only after positive
listing on A and B. Prior means revision 1 live edit PASS `2186ba1b`,
wait 0. `fast` and stable-served `warmprior` delay A Fast launch 350 ms,
not a product timer. Compare Pending with **send**, not just silent reply.

| Cell / waiter | Both ready | Pending | Fast send / silent | Idle key saved | Release / exit 2 |
| --- | ---: | ---: | --- | --- | --- |
| r11np / 19206 | 8.214 | 10.637 | 10.626 / 10.682 | `f3ddffe8` 10.684 | 13.714 / 14.056 |
| fast / 21303 | 9.316 | 10.671 | 11.004 / 11.075 | `b0da25fd` 11.078 | 14.117 / 14.656 |
| warmprior / 26116 | 18.295 | 20.826 | 21.179 / 21.245 | `f3ddffe8` 21.248 | 24.284 / 24.803 |

Only the delayed cells proved admission before End. Each of the three
kept the idle key while running, then Wake, accepted vote confirmed,
one g1 failure and cleared key before wait 1. One recovery each before
wait 0. No title failure to B.

`r12 --restart-pending`: both ready 12.400. Stop waiter 23397 took L2,
Pending 13.731. Silent Fast. Saved idle main turn `b0da25fd` 13.791.
That waiter still sampled live at CLI stop start 13.857, poll refusal 0,
cancel refusal 3, exit 0 silent at 13.991. Stop returned 0 at 14.044,
start 0 at 14.230. Same PID 22751 tick 97772, service `8e120ad6`, B
registration `67202c6b` on g2. A `0077b854` running → absent, key queued
→ `3a28b3e2` active but not ready → ready and running before release
17.272. Only A released and reacquired g1. Consumer registration and idle
key persisted. Completed current failure by 77.306 before wait 1. **No
idle wake.** First subsequent tool batch delivered once to A at 77.435.
Only recovery on repair, before wait 0. Within decision 48304, unlike R6
refusal 4 but same outcome. Not daemon replacement (40230).

## Ordinary stop then edit (465)

`bash r6/one seen` and `fresh`, stable-unattended then native attended,
`--nowait-for 20 --observe 0`. Both ready at 19.540/14.014 respectively.
Initial mixed failures and recoveries in each session before named waits
1 then 0. Both sides of A's ordinary stop (exit 0): disk and ledger
`8fb5c761`, revision 3 current PASS `5a6a7539`. Same daemon and B
registration, A absent. PreToolUse then write changed disk alone. After
PostToolBatch revision 4 `start`, old pass stale, key null and exact
marker absent. Before wait 1: new A registration, newly completed run,
current FAIL, pending cleared. No manual start.

| Cell / PID | A before → after / B | Disk / exact marker before → after | Failure key / run suffix | Alert / wait start |
| --- | --- | --- | --- | --- |
| seen / 27893 | `040c00df` → `6efceaf3` / `db75d9f2` | `af98fc50` / `deccad7b` → `1278afae` | `80f55de4` / `3b21-1` | 88.605 / 139.230 |
| fresh / 31816 | `870e705a` → `49814b72` / `57234614` | `87bf423c` / `f8803478` → `94f87f4a` | `254fcef6` / `f48b-1` | 82.464 / 133.022 |

First repeated revision 2's key. Second appended `-fresh` and failed
both title tests. One g1 batch per cell. Separate B harness loss: wait 1
without session, three failures once at replacement SessionStart. One
repair batch per session before source waits 0.

## Permanent outage and offline stops (475, 476)

Applied `repro/add` earlier, then `extra/loss.py`, `repro/off`, `r6/adapt`,
`r6/loss` as prescribed. `bash extra/runloss outage` plus `python3 r6/report
outage`. Stable unattended then native attended, 15 s A head start. B
SessionStart returned output at 27.612. PID 35928 tick 167373 service
`b5a945e8`. Both runners sampled on both guests. Stats 32.626 and 32.679:
active and ready `77ef3fff` A/g1, `c91a8e97` B/g2. All three guests down,
acquisition disabled 32.739. First edit 34.788. Same active registrations
but not ready, no keys at five samples 96.059 to 337.093 and 367.211.

Five automatic g1 wakes and three g2 as on R6. Wall times Europe/Warsaw.
First g1 pair 11:57:42.294 and 11:57:42.315 (PIDs 36870/36882, same
parent, worktree and guest), 21 ms apart vs R6 23. Next g1 wakes 11:58:12.848,
11:59:13.002 and 12:01:13.420. Gaps 30.533, 60.154, 120.418 s.
G2 11:58:11.995, 11:59:12.105, 12:01:12.540.
Two more g1 calls at 12:04:17.822/.859, g2 at 12:04:37.860 during manual
checks. All returned 0 without restoring SSH. Unlike R6's two g1 times,
both `testFiles` and later zero-files notice cited unreachable since
11:57:42.311. G2 cited 11:57:41.446. No runner attribution. Connection
refused, not planned, no alert. A combined and B source waits returned 3
in 60.013/60.012 s, new test alone 3 in 60.009 s. Lint waits 3 in
20.005/20.003 s. No false pass.

SessionEnd then CLI stops A/B once each. No intervening hook. Both exit 0,
reduced strace Unregister replies `failed:false`, `cleanupFailed:false`.
Stats `ownerFailures:0`, `cleanupFailures:0` before A, after A and before
B. B unchanged after A. Legacy `daemon-stopped:<id>` absent throughout.
File marks are `locks/<id>.sqlite.stopped` tree prefixes, not provider state.

| Cut | CLI A / B | SQLite lock holder 35928 | Provider taken / leased |
| --- | --- | --- | --- |
| Before A | absent / absent | both | g1,g2 / 2 |
| After A | `3535f248` / absent | B | g2 / 1 |
| Before B | `3535f248` / absent | B | g2 / 1 |
| After B | `3535f248` / `de945346` | neither | none / 0 |
| After pidfd exit | same | neither | none / 0 |

Both `daemon-exit` releases returned 0 at 533.902/534.425. Both detached, no lease objects,
store holders or non-zombie guest processes. `ps`: 0 daemons, 0 test
processes. No owner or cleanup error observed. Not R4's acquiring B.
No inference about a previous runner exit, Close, drain or retirement
cause. A interval revisions 1/2 saved title `af98fc50`, complexity
`36a485c4`, lint `f03879c8` and new test `4bbaf35e`. B watch revision 1
helper `4249d122`. Matched disk at each cut. Ten file rows each, zero
keys or pending fields set, zero known states, runs or results. Final
owed values `{}`. No restoration here. Persistence does not prove replay.

## Recovery with and without binding (457)

`bash extra/runloss <cell>` and `python3 r6/report <cell>`. All use
`--attended --nowait-for 330`. Ordinary hooks, pathless status watcher,
33 Read batches. SQLite and provider times aligned by median of command
output mtimes minus corresponding completion times (approximate).

| Cell | PID / tick / service | A / B registrations | Both ready | A/B failure batch | First wait |
| --- | --- | --- | ---: | --- | ---: |
| bound | 43110 / 226607 / `09e6ab6a` | `a9cf1ef1` / `93d07019` | 20.028 | 122.418 / 21.689 | 360.112 |
| first | 48116 / 269972 / `902a85e0` | `fa241f5c` / `9812d7c9` | 68.004 | 69.186 / 69.224 | 406.935 |
| post | 53151 / 316923 / `bbed9abd` | `c1d7b6e8` / `cffd4694` | 9.665 | 10.916 / 10.973 | 349.023 |
| drop | 58779 / 370086 / `cb85ac29` | `a53cb472` / `1557a115` | 17.607 | 109.747 / 19.217 | 356.318 |

All four: by first wait A revision 2 `80f55de4` FAIL and `7826ed73`
independent PASS, B revision 1 three failures. One failure batch each,
A on g1 (first: g3), B on g2. Combined A and both source waits 1, new
test alone 0, `no-unused-vars` 2:9, `grade` CC 25, lint waits 1/0. One
recovery batch each. No guest switch after binding, no cross-delivery.

- `bound --stable-unattended --bound-before --lose kill --restore-kill
  --recover-after 75`. Killed g1 at 20.104, title edit 20.463, restored
  95.131. A not ready 82.041, B ready. Four g1 wakes 21.539/21.572
  (33 ms apart vs R6 22), 52.113 and 112.254. Gaps after pair 30.541,
  60.141 s. Same tree on g1, Vitest and node-test hosts back at 113.233
  and 114.280. A results 114.905. A/B repair passes 361.235/361.218,
  batches by 361.709 before waits 0.
- `first --no-stable-session --first-connect-dead`. SSH down at 0.380
  before acquisition 4.837. A woke g1 once at 4.859, released at 4.866
  (return 0 at 4.869). G3 acquired 64.883, 60.014 s after return.
  No bound g1 runner sampled. G3 Vitest/node-test 66.075/67.881. Edit
  68.061. A results 68.587. Repair passes 408.442/408.489, batches by
  408.827 before waits 0. No first-connect or post result on R6.

### FAIL: post-edit kill, repair wait 3 (501)

`bash extra/runloss post`: `--attended --nowait-for 330 --no-stable-session
--lose kill --lose-after-edits --restore-kill --recover-after 75`. Same
generated loss script SHA-256 `ae9e637e3a306103ff8c3648c206070be2e7c5057295d32412dfccba0762c19c`.
Fresh command pool. Native A/B SessionStart 4.402–4.564/4.565–4.631.
SessionStart waiters 0 at 4.445/10.035. No Stop before repair.
A `583ddd` acquired g1 at 4.713, B `1a476a` g2 at 4.768. No reassignment.
G1 tree `f94fcfd7eb911599`, Vitest 53409 and node-test 53589. G2 tree
`60ecb9e56cf730be`, 53417 and 53581. Installed PreToolUse before each
write (starts 9.681/9.735/9.769/9.787/9.806).
A changed `src/title.ts` to `return t;` at 9.735,
created `lib/lintbad.mjs`, `lib/complex.mjs`, `test/new.test.ts` at
9.769/9.787/9.806. Respectively unused `const unused = 1`, 24 branches
in `grade`, unstaged Vitest `new` expecting 2 + 2 to be 4.
B `lib/util.mjs` to `return a + b + 1;` at 9.854.
A title FAIL and new PASS both recorded 10.415, B three failures 10.509.
PostToolBatch A 10.854–10.916 and B 10.917–10.973 reported them **before**
kill at 11.181. A also reported lint. Not an interrupted run.

Restored g1 at 86.201. No wake or replacement before the first wait.
Stats still showed A ready at 71.398 despite loss. Last Read batch ended
344.937. `status --full`, `ps` A then B and A `failures` 344.955–349.010.
A showed current failure, no queued or running work. `status --wait 60000`
A title plus new test and B helper 349.023–349.048 both 1. `status --full`,
`lint`, `run lint --wait 20000`, `code` A then B through 349.283 (lint
waits started 349.071/349.184, exits 1/0). A title alone 349.283–349.306 exit 1.
A `failures` 349.306, `code src/title.ts lib/lintbad.mjs lib/complex.mjs`
349.309, B `code lib/util.mjs` 349.322. A new test alone 349.335–349.358
exit 0.

Only two repairs. PreToolUse 349.358, restored title at 349.405 to
`return t === "" ? "Untitled" : t;`. B PreToolUse 349.405, restored
`return a + b;` at 349.449. Three new files unchanged. At 350.032–350.043
plain status already showed revision 3 unlisted, stale failure and Vitest
exit 255. A PostToolBatch silent 350.449–350.462. B passed 349.986,
recovery batch by 350.510. Concurrent `status --wait 60000` on the two
repaired source paths at 350.511. B exit 0 at 350.534.

G1 wakes 380.077 (30.672 s after edit) and 411.962, gap 31.885 s.
Both returned 0. Vitest host 57024 sampled 380.917. Later `testFiles` diagnostic cited unreachable
since 381.249, node-test exited 255. Still unlisted at 410.107. **A wait
exited 3 at 410.518** (60.007 s), no closure for title, 11 unknown, no
verdict. Second wake after that deadline. Node-test host 57372 sampled
412.920. Same g1. PASS `5a6a7539` recorded 413.111, 2.593 s late. First
Read batch 420.518–420.559 reported recovery once, next two silent through
440.721. B silent through 440.766. SessionEnd A/B 440.767/441.788,
then stops. Last `ps` ended 445.566. No further execution check.

Detection preceded the repair wait, not successful reconnection. No proof
whether recovery would complete without that wait. No per-wake runner ID.
Not R5's unproven binding and g3 replacement. No matching stable control.
Keep this failed despite driver exit 0. Neither 59498 nor 62579 covers it.

### Drop last (492, 494)

`python3 -I observe.py` ran `bash extra/runloss drop` once with passive
sampling. Both exits 0. Observer SHA-256
`a0a6b80ab0a7715e5a13d058c3226cd6ae149919a47faccfbfb4637f0d001a5c`.
`--stable-unattended --bound-before --lose drop
--recover-after 75`. Stable preparation g1 release 6.139, not the measured
pair. Native g1/g2 acquired at 8.478/13.689, roots `a4a222`/`593c64`.
G1 loopback INPUT destination and OUTPUT source 2231 dropped 17.667,
title edit 18.023, restore 92.692. No guest kill or in-flight control.
B failures 18.695. One g1 wake 70.475, no second gap to measure. A not
ready, zero keys at 79.485. B ready. A results 108.620. Failure batch
included lint and complexity. A ready with eleven keys at 139.980.
Unlike [494 R6](beta-7-ssh-comparison.md) no degraded disk warning seen.

A/B repairs 356.794/356.841, passes 357.420/357.475, recovery batches
357.899/357.954, waits 357.955/357.956 both 0. As in 433 R6, both before
waits. In 494 R6 the repairs completed **during** waits, alerts afterward.
Both Rust drops recovered automatically before failure waits. In 494
stable 0.1.812, no A result by 353.510 despite progress claiming the test
had run. First wake after named wait start. Keep that TypeScript defect,
not a passing verdict. No matching stable post-edit kill evidence.

#### Both original runner hosts survived

`/proc` every ~250 ms, `ss -ntapo` and `-xnap` every eighth sample.
Clock origin spread 1.1 ms. 2,161 samples, 2,074 from last pre-drop cut,
max gap there <256 ms. Presence bounds, not birth/death. Server column:
sshd session/parent under listener 58367. All runner clients parent 58779.
N node:test, V Vitest. Both generations `runner-host.mjs`, same g1 tree
`e7527b8b83a8c98d`. No stable preparation host counted.

| A | Host PID/tick | Server | SSH client PID/tick, port | Host samples |
| --- | --- | --- | --- | --- |
| Old N | 58964/370215 | 58963/58956 | 58952/370198, 56666 | 17.459–535.709 |
| Old V | 59019/370289 | 59018/59012 | 59007/370273, 56706 | 17.459–535.709 |
| New V | 60447/379965 | 60445/60439 | 60435/379948, 40118 | 107.209–390.209 |
| New N | 60516/380060 | 60515/60509 | 60504/380043, 40154 | 108.209–390.209 |

`-T`, BatchMode yes, ServerAliveInterval 15, ServerAliveCountMax 3. As
on R6 no ControlMaster/Path/Persist options or master socket seen. Direct
owners, two server connections vs stable's one shared connection. B also
direct: V 59329 and N 59434 via clients 59317/59421 through 390.459.
Old N/V clients last seen 47.959/70.459, FIN-WAIT-1 first 48.459/70.709,
last 125.959 both. Separate client 60125 spanned restore 70.709–106.209
(port 37898). Also brief 60416, 60482, 60496. No specific exit cause.
In every sample old parents and start ticks unchanged, stdin pipes still
had matching sshd writers. Server sockets 285058/283557 ESTAB, empty
queues, no client peers at release, ~111 min keepalive at last `ss`.
No independent server configuration probe, Close, EOF or natural exit proof.

First to last sampled deltas. CPU user/system at 100 Hz excluding children,
RSS last KiB, not unique. Storage `read_bytes` zero throughout these four
deltas. Storage columns `write_bytes` and `cancelled_write_bytes`.

| Host | CPU | rchar / wchar | syscr / syscw | Storage | Children | RSS |
| --- | --- | --- | --- | --- | ---: | ---: |
| Old N | 1/0 | 488 / 488 | 61 / 61 | 0 / 0 | 0 | 72040 |
| Old V | 6/0 | 7496 / 7496 | 937 / 937 | 0 / 0 | 0 | 139564 |
| New V | 73/13 | 8094835 / 241801 | 4831 / 3931 | 245760 / 49152 | 3 | 136676 |
| New N | 2/0 | 2421 / 10188 | 69 / 69 | 8192 / 4096 | 0 | 72244 |

494 R6 old N/V added 496/9672 characters each way, CPU 1/1 and 11/0.
Stable added 3976/15088 each way, CPU 5/1 and 11/0. As in 494 R6 only
new V had sampled A children. Both replacements did on stable.
All R7 originals sleeping at every cut (494 R6 V once runnable). No old
child CPU, sampled children or storage writes. Both old server pairs flat
in CPU and all I/O. Old V changed only at 40.709/41.209. N paired 8-byte
reads/writes started at 39.959 (~30 s old), as on healthy B at 47.459
and new N at 138.459. Seven pairs during loss. B stopped singles by
218.709, bursts at 120.459/226.709. New N continued through 390.209.
Old N through 527.960. Not zero activity.

At restore +30 s and release −15 s four g1 hosts. Co-residence ~283 s
from first replacement vs 494 R6 ~291 s, stable ~38 s. Old N +35 pairs,
no ticks then (R6 +36, two ticks, stable flat). Four pairs in last 30 s
before release. New V children 60549/60550 at 108.459, 63091 at 357.212
around the two A runs. B N three children each at 18.459 and 357.212.
No observed test work by old hosts during replacement. Some local Node
`runner-host` launches also sampled during setup or re-registration.
A local argv containing `vitest` is not proof of local test execution.

A release +0.009, +1, +30, +60, +135.009 and +145.259: only old pair on
g1 besides SSH. By +1 no B host. Through +135 from first release cut old
N added 128 rchar and wchar each, 16 syscr and syscw each, **one user
tick** at 519.709 vs R6 same transfers but no tick, stable flat. One more
pair by last cut. At +135 old RSS 211,604 KiB vs 494 R6 208,764 and stable
248,764. Associated servers 28,692 vs 28,608 and 14,876. Same two retained
runners over the shared window. Character I/O does not identify a file
write. Cannot rule out brief children, cached writes or other side effects.
[59498](../tasks/beta-7.md#decision-59498-2026-12-22) comparison supports
only the idle retention and absent sharing exception for this drop. Keep
both limitations after 398. Not safe-reuse evidence or a release pass.

### Actual stop results for the four recovery cells

SessionEnd, CLI stop A then B. No hook in between. CLI A/B marks absent
before A, A only after A and before B, both after B and at final. No
legacy marks. Times below are final `daemon-exit` release returns, all 0.

| Cell | Mark A / B | Release A / B |
| --- | --- | --- |
| bound | `9710db17` / `59a93eb1` | 394.360 / 394.647 |
| first | `4105db47` / `d944b5f4` | 441.403 / 441.677 |
| post | `b2fd746c` / `126e606c` | 443.028 / 443.339 |
| drop | `d3f3c48a` / `a94d03d0` | 390.450 / 390.703 |

All provider calls returned 0. Stops 0, `failed:false`, `cleanupFailed:false`,
`ownerFailures:0`, `cleanupFailures:0` at available Stats cuts. Taken
markers, locks and leases both → B alone (unchanged) → none. Detached,
pidfd exit confirmed, no final store holder. At each cut 11/10 keyed,
no pending fields set, tracked hashes matched disk. Four completed runs,
20 results each cell. Final `ps`: zero daemons and test processes. Only
listeners sampled on guests except the drop survivors above.

Evidence handling misses: grep parsed a leading dash as an option twice,
a preview truncated JSON and a scratch observer lookup used the wrong
path. Used existing event, SQLite and sampler evidence. No rerun or
intervention on survivors. Observer and instructions only handed off,
tar SHA-256 `ff3b7ee9db38e8ce81f0980af324007e326cb0370164473cdd1871df553214d8`.
Deleted the sole Boat. `boat deletion status`: completed, 12:43:24 Europe/Warsaw.
