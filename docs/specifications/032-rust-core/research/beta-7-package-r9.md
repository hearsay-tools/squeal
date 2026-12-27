# Beta.7 installed package, candidate 9 (032-433)

2026-12-22. **FAIL, partial Linux x64 matrix.** In [fast](#fail-no-idle-turn-in-fast)
Fast launched, but the turn stayed in progress. No idle wake. The current
failure reached A once, only on the Read batch after the named wait. No
restart. Neither restart exception applies. The coordinator held the nine
remaining cases. All six driver exits were 0. No repeated scenarios.
Seconds from scenario start unless specified. IDs and keys abbreviated.

## Provenance and method

Coordinator's verified workflow `51070001254` handoff, commit
`590d00a501afe8b07e31dfb26066639193de36ab`, Linux x64 musl
`0.2.0-beta.7`. No separate CI query. With `GIT_NO_REPLACE_OBJECTS=1`,
`git rev-parse --verify`, `sh -n`, `cmp` with `git show <sha>:install.sh`
and `git archive squeal--v0.1.812 plugins/claude-code` passed. Both workflow
`sha256sum -c` checks OK. `python3 r6/verify` checked descriptor and bundle
commits, archive and binary sizes and hashes, 46 paths, modes, sizes and
digests. Exact manifest equality with R8 `b20115f15d` / `51054318950`,
including `bin/squeal` (0755, 38,573,528 bytes). No installer or bundle edits.

```text
96c17a38ff22787726933e0ffa424fc985ea59efb88405e006030be6136bfdd7  squeal-linux-x64.tar.gz
997ef7b8e483eb4e0e0e86e0b413492354649c5c7eabd0773fe75c033f2341cf  squeal-linux-x64.sha256.json
716f13e379588ad102bbff3f198a8bdc1a21396f28b81093a772735f9568c9bf  bin/squeal
ac1fd469510ab03e55109e90eb4f2c8f4f488ec23162e78d52889ee6390a2f58  dist/cli/runner-host.mjs
634db65e3cf934e4519d6046d8ed0237603683975855341dcee6a36c7d7dfcb3  staged-install.sh
a2e84a22727f425d65dfdd474a54d816007b5dd936c7400fe5ec40f27d7b6d26  stable-0.1.812-claude-code.tar
```

All four [R6 driver pins](beta-7-package-r6.md#provenance-and-controls)
matched. Followed `r6/REPEAT.md` with the R9 pair pins. All 41 inputs
and 10 delta checks OK before and after transfer. One large disposable
Boat `--no-env --no-snapshots --no-monitoring`. `bash scripts/boat-setup.sh`:
Node archive SHA OK, three distinct loopback OpenSSH users v26.13.0.
Fresh synthetic Git clone, two linked roots, isolated HOME/XDG/temp and
wiped guest caches per cell. Vitest 5.0.3, node:test and ESLint 9.39.1.
Command pool, planning remote, `whenLost: not-run`. No live installations,
projects or providers, floor run or full suite. This row does not verify
arm64 or waive either Linux job, artifact or core gate.

Simulated attended sessions with installed hooks. PreToolUse before session
writes, PostToolBatch, concurrent Fast, Slow and waiter dispatched in
installed order at Stop. Required version- and clone-pinned Ready greeting,
Stats with both exact worktree IDs active and registered, observation ready,
ten files and ten keys including title each, zero results and `status --full`
awake remote-key lists with ten unknown each on distinct guests before
native edits. Not inferred from SessionStart, waiter admission
or a saved hash. Does not resolve [482](beta-7-cold-registration.md)'s
three traced R5 misses or the separate 279 ms prelaunch miss. Not a test
of edits before readiness or proof of B admission before R5's outage ([483](beta-7-sibling-start.md)).

Initial pathless watcher status on each root exited 1 in `r11n`, `r11np`
and `fast` (no store yet). Not readiness evidence. All five gated baseline
`status --wait 60000 src/title.ts` calls returned 3, not a pass. These and
the subsequent source waits selected `test/title.test.ts`. Recorded result
times below use median command-file mtime minus matching completion time
as approximate clock origin (spread under 2 ms).

### Key comparability

Same [R7](beta-7-package-r7.md) native and runner-host digests. No R7 to R9
source diff under `rust/crates/*/src`, `src` or `install.sh`. Same verified
fixture generator, only `gc.auto=0` added at commit. It uses `npm install`
then offline `npm ci` in each worktree. All six generated lockfiles had
SHA-256 `249867f816b1beab0a0ef9c9a6aacc7c98950e31fba27a259ed45879f6dc8512`.
Stored Vitest and node:test `installedDependencies` prefixes `a18c4bbb` and
`74d5a3b3` throughout. Key format 21 in rollback. R7 and [502](beta-7-stable-post-loss.md)
do not give comparable lock or dependency digests. Mixed title, independent
and unit keys differ from those reports. Even unchanged stable produced
different postrollback keys than R7. Resolved dependency drift is possible,
not proved. Do not infer changed key logic or identical inputs across rounds.

## Untraced first title failure (458)

`bash r6/one r11n` first, `--no-stable-session --gated --attended --idle
--own-edits --observe 10`. No prior result. SessionStart output A/B
4.952/5.057, A waiter silent 0 at 4.803. Both ready 12.105 on g1/g2.
PID 7542, registrations `3d20cf0b`/`55fa5d63` unchanged. Baseline wait 3.
Vitest running revision 1 key `ece79eca`. Silent Slow and Fast. Saved idle
main turn with that key 13.461. Still running with no results at 16.502.
Released 16.503. Sole Stop waiter exited 2 with g1 FAIL at 17.087.
FAIL recorded 16.802. Idle key cleared before wait 1. Restored source,
revision 2 PASS `fd211b5f` recorded 77.308. One FAIL -> PASS
at 77.763 before wait 0. No wire admission claim. Both stops 0 and
release calls seen. Provider exit tracing starts with rollback.

## Upgrade, mixed verdicts and rollback

Second fixture `bash r6/one rollback`, `--attended --stable-stop --rollback
--settle-stable --nowait-for 30`. Stable daemon 9722 and waiter 10005 held
the store. `sh staged-install.sh --prerelease --version 0.2.0-beta.7
--release-source <assets> --yes` refused the live waiter (446, exit 1 in
5.910 s). Stable hook hashes `b48ccfe7`/`19ed6faa` unchanged. Only after
normal SessionEnd left no waiter did the same installer succeed (1.093 s).

PID 10266, registrations `7fde951f`/`c33c0c84`, both ready 25.339. Broke
A title, added independent test, lint error and complex function. B broke
three node tests via `lib/util.mjs`. One batch each at 26.641/26.708 on
g1/g2. Before waits, A listed 11 and completed revision 2 `8d2affd9` FAIL
and `f3a3271f` PASS. B three completed failures revision 1. `no-unused-vars`
2:9 and `grade` CC 25. Lint waits 1/0. Combined A and both source waits 1,
new test alone 0. One recovery each 62.955/63.063 before waits 0/0.

| Selected path | First result time / key | After source repairs |
| --- | --- | --- |
| `test/title.test.ts` via `src/title.ts` | 26.171 `8d2affd9` | 62.541 revision 3 `4689123c` PASS |
| `test/new.test.ts` | 26.171 `f3a3271f` | unchanged, not a new verdict |
| `test-node/u{1,2,3}.test.mjs` via `lib/util.mjs` | 26.268 `38a9faad`/`76144465`/`787ef528` | 62.619 revision 2 `a67b1f34`/`52a3c130`/`9b428918` PASS |

Ended B session, removed checkout without Git prune or manual stop. `sh
staged-install.sh --rollback --yes` named both including missing B, exit
0 in 459 ms. Releases `worktree-removed` g2 and `daemon-exit` g1 returned
0. Version 0.1.812 and hook hashes restored. Cached native batch, Stop,
Slow, waiter and end each exited 127 (removed wrapper). No holder sampled.
Fresh stable acquired g1. Not counting baseline wait 0: adding `-r2`
produced two sqg1 assertions with that suffix. New repair comment. Completed
title runs `34fa4aba`/`00e4a895` revisions 4/5 keys `6f93cb53`/`4c8151d5`.
One batch each way before waits 1/0. Final release 0, detached, zero leased.

## Waiter ownership

`python3 extra/edit.py; python3 r6/adapt; bash r6/one r11s`. Stable
unattended, cached prompt, waiter, batch and end returned 0 across the
switch. Native PID 13580. Reduced strace on A's host and descendants.
Both ready 27.022. SessionStart waiter 13981 acquired L2 17.622, Pending
turn 0 at 18.784, 24 polls, refusal 4 after PreToolUse, exited 27.933.
Stop dispatched 29.310. **No overlap**, as on R6/R7. Waiter 14554 took
L1/L2 29.695/29.841. Pending 30.029 after Fast send 29.988, before
silent answer 30.074. Idle key 30.088, release 33.133. Eleven polls,
Wake, confirmed vote, exit 2 at 33.691. Repair batch 96.048 before wait.

Separate `python3 r6/ext; bash r6/one r11s-external`, PID 16616. Both
ready 32.492. External writer 32.562, no Edit, installed Read batch, Stop
34.237. SessionStart waiter 16972 took L2 21.184, Pending 22.302, 30 polls,
refused 4 at 34.487. Stop waiter 17485 took L1 **34.52859 before 16972's
exit syscall 34.56231**. Actual process overlap like R6, unlike R7. L2
acquired 34.57932, no measured L2 contention. Pending 34.763 before Fast
send 35.320, silent reply 35.440, idle key 35.455. Release 38.535, eleven
polls, Wake, confirmed vote, exit 2 at 39.128. Recovery batch 100.944.
Both controls completed `test/title.test.ts` revision 1 `ece79eca` FAIL,
cleared the idle key before wait 1, delivered once on g1 and not to B,
then revision 2 `fd211b5f` PASS once before wait 0.

## Fast End (463)

Regenerated driver, `python3 r6/late`. Attached after both positive lists.
Compared Pending reply with the **send**, not just the silent reply.
Ordinary `r11np` did not prove early admission: Pending even
followed the saved idle key, unlike R7 where it fell between send and reply.

| Cell / waiter | Both ready | Pending | Fast send / silent | Idle key saved | Release / exit 2 |
| --- | ---: | ---: | --- | --- | --- |
| r11np / 19932 | 16.792 | 24.904 | 24.667 / 24.791 | `63d097e7` 24.803 | 27.848 / 28.500 |
| fast / 22223 | 15.696 | 21.891 | neither observed | none | 24.619 / none |

`r11np`: live prior edit revision 1 PASS `33813478`, wait 0. Silent Fast
and Slow. Running revision 2 through release. Wake, accepted vote confirmed,
one g1 PASS -> FAIL. Idle key cleared before wait 1. Revision 3 `33813478`
PASS. One recovery at 91.749 before wait 0. No title failure to B.

### FAIL: no idle turn in fast

`bash r6/one fast`. Same switches as r11n. No prior result or restart.
A/B hosts 21524/21526, attended CLI sessions. A SessionStart waiter exited
0 at 5.215, SessionStart commands 0 with output 5.437/5.605. Vitest and
node:test sampled on g1 (21816/22010) and g2 (21837/22044). Stats 15.640.
Service `791bfd6a`, PID 21553 start tick 99666. Registered worktrees A
`73146d1b` / `dd758592`, B `1849c0d0` / `dbffc0fe`. Same registrations
through the failure wait. Same owner and consumer timestamps through repair.

Attached `strace -f -ttt -yy -s 8192` at 15.717 to A's host and descendants,
not B or daemon startup. Reduced `execve` roles, `flock`, parseable
`sendto`/`recvfrom` tokens and `exit_group`. No raw frames. Aliases I1
for the target, E1 G1 turn 1 for the engine, generation and turn on parsed
admissions. Not every frame necessarily parsed. Wall clock for trace,
monotonic for driver. No `SQUEAL_*` overrides. No project `stop.waitMs`;
default 0 (`squeal-policy/src/defaults.rs:20`).

Gate closed 15.870. PreToolUse 0. Changed `src/title.ts` to `return t;`
17.088. PostToolBatch 18.088–19.109 exit 0. Preflight 18.872/18.877,
admit 18.916, context 18.985, accepted vote confirmed 19.082. No title
verdict. Stats 19.125 revision 1 running `ece79eca`, no results.

Stop dispatched at 19.126 with guard false. In `scenario-433.py:367`
only A's `stop` receives `delay=0.35`. `host.py:15` waits **before** its
stopwatch and `subprocess.run` of `/bin/sh -c` with the installed command.
No delay to Slow or waiter. Only Fast awaited by driver. Installed timeouts
2/3600/3600 s, simulated limits 30/3700/3700 s. CLI Fast budget 1800 ms
from native entry, not dispatch (`squeal-cli/src/hook/mod.rs:69,104`).
Slow and waiter budgets 3600 s; default waiter timeout 3,540,000 ms.
`Session::connect` takes the earlier of request deadline and now + 2 s.
Exact native entry and individual deadlines not retained.

| PID / role | Measured order |
| --- | --- |
| 22236 Fast | L1 20.12024. Unclassified I1 send 20.81915, reply 20.82296. No parsed preflight, admit, retry or Fast decision. Exit syscall 0 at 21.50724. Host 0 at 21.525, both streams empty. |
| 22226 Slow | L1 19.74441. I1 exchange 21.48156/21.48461. Admit `stopSlow` 21.70579, silent reply 21.71395. Host 0 at 21.743, both streams empty. |
| 22223 waiter | L1 19.82127, L2 20.31282. I1 exchange 21.83552/21.83667. Admit `wait` 21.88297, Pending 21.89116, first poll 22.35294. |

Each initial reply contained eight `pending` tokens. Consistent with Stats
(`Session::connected`, tag 7), not waiter admission. The reducer does not
retain numeric method tags. **Fast launched**. Host measured 2044 ms,
excluding the 350 ms. That exceeds the installed two seconds, not the
simulated limit. Tracing could affect timing. No proof of watchdog expiry:
`r11np` took 2198 ms and still produced the idle key.

- A main turn `in-turn` at 21.531, 21.601, 24.615 and 84.627/84.629.
  No saved idle key. Still running when released 24.619. Completed run
  `dd758592…0800-1` at 24.947, empty title FAIL `ece79eca`, plain title
  PASS. Polls Pending at 24.763, 25.139 and 84.657. **No Wake.** Current
  completed result and no pending field before wait 1 at 84.689–84.734.
- First Read batch 84.734–85.371, A only, one g1 failure, confirmed vote
  85.344. PreToolUse then restored empty fallback 85.621. Run suffix
  `0800-2`, revision 2 PASS `fd211b5f` recorded 86.393. One repair batch
  86.621–88.225, vote confirmed 88.184, then wait 0 at 88.225–88.281.
  Still `in-turn` at 88.291. Next A Read silent. No title verdict to B.
- 179 polls to I1. 178 Pending replies, last 89.56263. SessionEnd A
  89.283–89.869. Last poll refused 4 at 89.89629, cancel refused 4 at
  89.97791, exit syscall 0 at 90.03624. No host completion record for
  that waiter, streams unknown. No `r12` armed predicate in this case.
- Closed SQL: first-seen-fail then fail-to-pass only. Two completed runs,
  six results including file rows. Three own current passes, no pending.
  B unchanged revision 0. Both `turn`, `dev.consumer-turn`, `counts-owed`
  and `registration-owed` empty objects. Zero consumers or views **after**
  SessionEnd. Not evidence of whether a debt existed earlier.

Unlike [R6](beta-7-package-r6.md) and [R7](beta-7-package-r7.md), which
both showed Pending before Fast send and exit 2, the dedicated delay did
not establish that order. The external writer did, on a different path.
Do not treat this as losing a saved idle key, a successful idle alert,
or an established TypeScript match. No replay. No separate unarmed trial.

## Scope at hold and cleanup

Stopped on this miss per coordinator. **Unmeasured:** `r12` A-only restart,
`warmprior` strict delayed prior, `seen` and `fresh` after ordinary stop,
permanent `outage` and its offline stops, `bound` kill, `first` connect,
`post` kill and last `drop`. No R9 evidence for backoff, offline markers,
post-loss repair, spill or runner retention. No application of 59498.
R7's failed post-edit wait and stable's missing A verdict remain failures.
No change to the 398 commitment.

Final fast CLI stops A/B 0 at 92.114/92.312. Both stop files present,
`daemon-exit` releases returned 0, both detached, neither lease present,
no taken markers. Final non-zombie guest sample showed just three sshd
listeners. Sanitized timeline and driver delta handed to coordinator
(510). A diagnostic lookup found no fixture `.claude/settings.json`;
checked the actual installed hook table instead. Deleted the only Boat.
`boat deletion status` completed 15:02:51 Europe/Warsaw.
