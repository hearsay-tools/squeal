# 032-494: two idle runners survived on each build

**Count runner retention as matched, not SSH cleanup.** In one drop each,
installed stable and R6 both kept the original node:test and Vitest processes
past release +135 s. R6 left **two** server connections instead of one.
Only R6 recovered without a named wait. No old runner showed test work
alongside its replacement. One R6 survivor still made small reads and writes.

**Inferred, stable vs R6, 2026-12-22.** For [59498](../tasks/beta-7.md#decision-59498-2026-12-22),
defer idle host cleanup and SSH sharing until after 398 for the opt-in
beta.7 only. Disclose and track both. This judges *active overlap* by evidence of
work, not mere simultaneous residence or zero system calls. R6 had longer
simultaneous residence, more server processes and some later I/O. Neither
a general equivalence claim nor a release decision. Keep stable's failure
below. No evidence here for R7 or for safe reuse during a run.

## Comparison and gates

**Verified by experiment, S = [0.1.812](https://github.com/hearsay-tools/squeal/tree/ace84ed8f3eb094a23aca0bf28fb20aa36366dfe),
R = [0.2.0-beta.7 R6](https://github.com/hearsay-tools/squeal/tree/14073f2a774674e88078ece649fa5de3106d4b91).**
All observations below refer to these two installations. Seconds from each
scenario start unless marked otherwise. PID/tick identifies a process;
hash and registration prefixes are abbreviated.

| Question | S | R |
| --- | --- | --- |
| Both ready before loss? | Yes, 17.080 | Yes, 28.145 |
| Drop / title edit / restore | 17.538 / 17.945 / 92.564 | 28.428 / 28.833 / 103.468 |
| A recovered automatically? | **No**. No A result at 353.510 | Yes. A results at 120.357, alert at 121.774 |
| B alert / first named wait | 19.468 / 357.989 | 30.087 / 371.175 |
| A / B release returned 0 | 396.804 / 397.645 | 407.922 / 408.794 |
| Original A runners / server sockets at A release +135 s | 2 / 1 | 2 / 2 |
| Last observation relative to A release | +141.149 s | +140.333 s |

One fresh large Boat each, sequential, `--no-env --no-monitoring --no-snapshots`.
Same isolated HOME/XDG/temp layout, synthetic linked roots, OpenSSH 9.6p1,
loopback sqg1–3 ports 2231–3, verified Node 26.13.0 on all three, Vitest
5.0.3, node:test and ESLint 9.39.1. Fresh `command` pool, all runners and
lanes, remote planning, `whenLost: not-run`. Same [433 R6](beta-7-package-r6.md#loss-after-binding-457)
drop driver with passive evidence and a stable registration check. Both
started with the tagged plugin cache and installed launcher, unattended A
and cached commands. S used `--stable-only`. R ran the exact staged
installer with `--prerelease --version 0.2.0-beta.7 --release-source <assets> --yes`.
It released the preparation daemon's g1 at 11.944, before native binding.
Its stable hosts 7481/7568 were **not** the originals measured below.

Both attended sessions started. Before loss, each root had ten keyed files
including title `5a6a7539`, zero results, and two `status --full` checks
showing running, ten unknown and awake remote-key on the correct guest.
A `a4a22207` held g1 and B `593c64ce` g2 by provider assignment, registry
lease and live hosts. S at 17.414: registered root rows, live sockets,
0.1.812 heartbeats and separate SQLite lock owners 7115/10138, 7520/11371.
R at 28.204: both locks held by 7764/12104, pinned Ready service `993ebe76`,
active registrations `92edb4ad` and `fe3ddc91`, observation ready and ten
files each. Same identities at subsequent checks until stop. B's initial
starting message on both builds was not the gate. No missed setup gate.

## What ran and what reached the sessions

**Verified by experiment, S/R.** One 75 s bilateral drop on g1 only
(loopback INPUT destination and OUTPUT source 2231), before any fault edits.
No keepalive changes, investigator SSH probes or retries. PreToolUse before
writes. A broke `empty title`, added a passing test, lint error and complex
function. B broke the helper used by three node tests. One edit batch then
33 read batches over the 330 s automatic window. Passive store reads and
pathless status, no manual waits until after that evidence.

- **S failed automatic recovery.** A reported lint and complexity at 19.358.
  At 70.111 it said “the 1 test file your edits affect has run”. Yet g1's
  `testFiles` was unreachable since 63.033. At 353.510 only B's three
  failures and their file rows existed. A had the changed title key but
  still ten files, ten unknown, no new test listed. The only wake was at
  358.106, **after** the named wait began. A revision 1 then stored new
  PASS `7826ed73` at 359.515 and title FAIL `80f55de4` at 359.707. The wait
  showed the sqg1 failure. No A test failure or recovery hook observed;
  there was no intervening tool batch between that wait and repair. Do not
  infer a separate lost notification after a delivered failure. The
  premature progress statement was not a passing verdict.
- **R recovered automatically.** One wake at 77.406 during loss. A not ready
  with zero keys at 90.883, ready with eleven at 152.312. The reconnect
  recorded degraded disk at 115.741 (84 ms/sync vs 10, `onSlowDisk: warn`);
  runs stayed on g1. Settings matched, disk performance did not necessarily
  match. Before waits, revision 2 stored the same failing and passing keys
  as S in a completed run. The single A failure batch named sqg1 and also
  reported lint and complexity. B stayed ready. Both builds stored three
  revision 1 B failures and delivered them once to B with sqg2 assertions.
  Neither used g3, released mid-loss, switched owners or showed cross-delivery.
- **Checks, not automatic evidence.** Both: combined A, A source and B
  source waits 1, new test alone 0, `no-unused-vars` 2:9, `grade` CC 25,
  lint waits A/B 1/0. After repair both source waits 0. S title PASS at
  362.352, B recovery batch 363.235; B had current passes at keys already
  produced on A, not proof of new B runs. R repair waits began 373.583,
  B/A passes recorded 373.839/373.877, waits returned 374.659/374.669.
  One recovery batch per session at 384.969/384.864 respectively. Not an intervention-free repair claim.
  Completed runs/results S 10/32, R 4/20. No wrong test verdict observed.

## Which processes survived

**Verified by experiment, S/R.** Matched `/proc` PID/start ticks, parentage,
FD targets and modes, TCP tuples and inodes every ~250 ms, plus `ss -ntapo`
and `ss -xnap` every eighth sample. S 2,083 samples starting 17.460,
R 2,081 starting 28.256. Largest observed gaps 258/280 ms rounded up.
Every sample had both original A hosts with the same parents, stdin pipes
and matching write ends in sshd. The server column gives session/parent PIDs.
V = Vitest, N = node:test. Client port connects to 2231. Times bound
sampled presence, not exact births or deaths.

| A channel | Runner PID/tick | Server | Local SSH PID(s), port | First–last passive sample |
| --- | --- | --- | --- | --- |
| S original N, V | 7212/10209, 7282/10422 | 7167/7156 | 7210, 7280 via master 7166, 54924 | 17.460–537.953 |
| S replacement V, N | 10951/45937, 11006/45976 | 10928/10922 | 10949, 11004 via 10927, 38502 | 358.455, 358.957–396.708 |
| R original V | 7954/12338 | 7953/7950 | 7942, 41662 | 28.256–548.255 |
| R original N | 8032/12507 | 8031/8026 | 8020, 41700 | 28.256–548.255 |
| R replacement V | 9491/22303 | 9489/9480 | 9477, 60646 | 116.533–407.755 |
| R replacement N | 9565/22530 | 9563/9559 | 9553, 47672 | 118.780–407.755 |

Same g1 tree across replacement within each Boat: S `d0d995b8`, R `55a885de`.
The remote Node argv named the matching version's `squeal.mjs` (S) or
`runner-host.mjs` (R), `runner-host <root> --runner <kind> --tree`.
Both clients used `ssh -T -o BatchMode=yes -F <fixture> -o ServerAliveInterval=15 -o ServerAliveCountMax=3`.
S appended `-o ControlMaster=auto -o ControlPath=/tmp/squeal-ssh-<16> -o ControlPersist=600`
before destination and command. Two connected Unix peers to one master,
one TCP connection. R had none of those three options, two direct TCP
owners. The table counts runner channels only. During recovery S client
10921 held port 38502 at 358.204 before master 10927. R client 9111
(port 52834) spanned restore, 77.501–113.522. Clients 9440, 9529 and
9543 also appeared briefly on separate ports. None was an original.
Same distinction on B: S hosts 7612/7674 shared master 7565;
R 8319/8464 had clients 8305/8450. Both B pairs lasted until B stop.

S's original clients last sampled 62.956, R N/V 59.001/77.251. Client
sockets outlasted the processes: FIN-WAIT-1 first seen 63.206, 59.253,
77.501 respectively, absent by 125.707, 136.507, 144.520. All original
server sockets remained ESTAB, empty queues, no matching client at release.
Final `ss` showed ~111 min keepalive. Server ClientAliveInterval 0,
ChannelTimeout none, TCPKeepAlive yes, kernel 7200/75/9. No measured client
exit reason, Close, EOF or natural guest exit.

## Activity and cleanup

**Verified by experiment, S/R.** First to last sample of each A PID. CPU
is user/system ticks at 100 Hz, excluding children. Character and syscall
columns are deltas, not storage writes. RSS is final sampled KiB per PID,
not unique memory. Children counts are distinct sampled direct children.

| PID | CPU | rchar / wchar | syscr / syscw | write_bytes | Children | RSS |
| --- | --- | --- | --- | ---: | ---: | ---: |
| S 7212 | 5/1 | 3976 / 3976 | 497 / 497 | 0 | 0 | 95460 |
| S 7282 | 11/0 | 15088 / 15088 | 1886 / 1886 | 0 | 0 | 153304 |
| S 10951 | 64/12 | 19768454 / 389161 | 4119 / 2167 | 491520 | 5 | 148668 |
| S 11006 | 11/1 | 767694 / 127171 | 1827 / 1281 | 163840 | 3 | 105340 |
| R 7954 | 11/0 | 9672 / 9672 | 1209 / 1209 | 0 | 0 | 136580 |
| R 8032 | 1/1 | 496 / 496 | 62 / 62 | 0 | 0 | 72184 |
| R 9491 | 242/60 | 9596661 / 211792 | 2685 / 1717 | 262144 | 3 | 135512 |
| R 9565 | 25/8 | 187239 / 32830 | 208 / 138 | 20480 | 0 | 71364 |

Every original had zero delta in child CPU, `read_bytes`, `write_bytes`
and cancelled writes. No observed descendants. All paired sshd processes
of those originals had unchanged CPU and I/O. R Vitest sampled runnable
once at 55.755; otherwise originals sleeping. Both old Vitest counters
stopped changing before restore. At restore +30 s S still had only the
originals; R had both generations. At release −15 s both had four. At
+1, +30, +60 and +135 s both had just the two originals. At +135 s these
summed to 248,764 KiB S vs 208,764 R; their sshd pairs added 14,876 vs
28,608 KiB. No replacement in the first sample after A release.

**Not zero activity.** Old N's first single paired 8-byte read/write came
at scenario 31.46/48.76, about 30.29/30.12 s after first sight (S/R).
Healthy B N showed the same at age ~30.29/30.37, replacement N at
~30.22/30.09. Ages start at the independent process watcher’s first
sighting, not birth. Repeated singles were roughly 8.1 s apart. S original N and both B N
showed bursts near age 103 and 210 s, then no more such singles. R original
N continued through age ~526 s, its replacement through ~282 s. In the
75 s loss S/R N added 8/7 pairs. From first replacement through release
(~38/~291 s), S originals flat, R N +36 pairs and two CPU ticks. In the
last 30 s before release, S/R N added 0/4 pairs, no CPU ticks. From
release to +135 s only R N changed: +128 rchar and wchar each, +16 syscr
and syscw each, zero CPU ticks. FD and cause undetermined. This is not
evidence of a test or a shared-tree write. Sampling cannot exclude brief
children, cached writes or other side effects.

SessionEnd then CLI stop A, B once each. Both exit 0. Stop marks absent →
A → both; actual locked roots, provider markers and leases 2 → 1 → 0,
B unchanged after A. Both `daemon-exit` releases returned 0, both detached.
R `failed` and `cleanupFailed` false, owner and cleanup failure counters
zero. No equivalent native flags inferred for S. All pinned owners exited
by pidfd, no final store holders, fixture SSH clients or master sockets;
`ps` reported zero daemons and test processes on each. The three listener
processes were separate from retained sessions. Both `boat deletion status`
operations completed and `boat info` returned 404. Deletion ended observation.

**Read in source code, S/R.** [492](beta-7-remote-survivors.md) traces
[026 D8.1](../../026-tiered-and-cloud-execution/spec.md) and
[029 D3](../../029-proxmox-remote-provider/spec.md). S `src/core/runner-host/remote/ssh.ts:179–230`
adds sharing. S `src/core/daemon/daemon.ts:825–846` and `lock.ts:16–28`
explain the registration and lifetime lock. R `rust/crates/squeal-remote/src/ssh/mod.rs:38–81` declines
long paths. [021 D20.5](../../021-remote-store-and-execution/spec.md) excludes
remote hosts. Unchanged `src/core/runner-host/host.ts:146–164,302–330,419–458`
scopes alive messages to Run and shutdown to Close or input end;
`src/cli/runner-host.ts:74–96` arms exit after serving. Neither the counters
nor release establishes a bound on a disconnected guest.

### Evidence integrity (verified by experiment, S/R)

`GIT_NO_REPLACE_OBJECTS=1`. [433 R6 pins](beta-7-package-r6.md#provenance-and-controls),
workflow handoff `51008485918`, no new CI query. Stable tar matched
`git archive squeal--v0.1.812 plugins/claude-code`; staged installer matched
`git show 14073f2a77:install.sh` and passed `sh -n`. Both Linux x64 sums,
archive and binary sizes/digests, both commit fields and all 46 payloads
(path, mode, size, SHA-256) matched the descriptor and current manifest.
No prior manifest used. All four driver pins, 41 input checks and R6 delta
verified, including after transfer for unpacked inputs. Disposable copies
only: `repro/add`, `extra/loss.py`, `repro/off`, `r6/adapt`, `r6/loss`,
registration/identity gates and passive sampler. `bash extra/runloss drop`
with `--stable-unattended --attended --bound-before --lose drop --recover-after 75 --nowait-for 330`;
S additionally `--stable-only`. Identical scenario hash below. Both scenario
exits 0. S supervisor job exited 1 **after** completion: `boat files get`
rejected an untrusted issuer. No TLS change. Read existing reduced evidence
by `boat exec` on each Boat, verified SHA-256 and `gzip -t`. No rerun.

```text
08cef97e41fe3024964134b0c61f0fc53732a7835d050273e252ec7376aaa043  scenario
a57898056019c4fcecbae3a273f42a91f945d6d3cde7a971f3e63a7c2582eb03  S reduced
7a376d27c37985e0900a5d0148f0297152c058219d47b029031fb6aedcff9663  R reduced
```
