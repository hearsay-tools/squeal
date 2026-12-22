# 032-502: stable post-edit loss control stopped at setup

**Keep the [R7 repair wait](../tasks/beta-7.md#501-bound-guest-lost-after-a-completed-edit)
failed and the stable comparison open.** My disposable driver rejected its
own socket check before either edit. There was no fault or second trial.
This is a failed setup, not a measured failure of 0.1.812.

[Decision 62929](../tasks/beta-7.md#502-stable-post-edit-loss-control),
2026-12-22. **Verified by experiment, stable 0.1.812:**

| Question | Answer |
| --- | --- |
| Both listed, registered and bound? | Both daemons logged binding, positive lists and serving. Both had registered rows, ten keys and two remote runners. Full readiness gate **not met**. |
| Completed mixed results, both alerts and idle before kill? | Not reached. No PreToolUse, write, PostToolBatch or post-edit kill. |
| Loss recognition, wakes or replacement? | Not tested. Only two initial acquisitions in the retained provider log. No g3 assignment or indication of local test execution. No post-loss fallback check possible. |
| First return within 60 s, later verdict, notifications? | Not determined. No repair, source wait, subsequent Reads or result evidence. This was not a timeout or a missing recovery. |
| Stops and release? | SessionEnd and stop sequence not reached. No provider release observed. Sandbox deletion verified separately. |

## What the single attempt established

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

## Why the driver stopped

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

**Inferred, 0.1.812.** Two minimal driver corrections, neither applied:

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

## Provenance and disposition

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
PASS was saved 2.593 s later and reported once. No evidence here of a
match, regression or exception. No second attempt.
