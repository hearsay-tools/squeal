# 032-435: candidate 6 scheduler comparison

**Passed, exit 0.** All 18 legs finished. This does not resolve the
[failed Rust stress waits](../2026-12-22-ts-14073f2a7746-vs-rust-14073f2a7746-default-AMD-EPYC/INCOMPLETE.md).

Worker @1825.168 for @1825, Squawk job `r6-scheduler`. One default Boat,
four vCPUs, default profile. Both inputs at the exact 0.2.0-beta.7 stamp.
Before launch the checkout was clean. `git diff --exit-code` for
`bench/*.sh`, `bench/*.mjs` and `rust/shims/client/socket.mjs` was empty.
All 29 on-disk files matched their committed blobs, including the socket
helper copied as `clone-socket.mjs`. [SHA-256 manifest](harness.sha256),
paths from repo root. No changes to budgets, workload or scoring. No rerun.

```sh
export GIT_NO_REPLACE_OBJECTS=1
bench/boat-run.sh --ref 14073f2a774674e88078ece649fa5de3106d4b91 --rust 14073f2a774674e88078ece649fa5de3106d4b91 --steps 24 --repeat 3 --cells size-l,wt-3,load-50
```

[Metadata](meta.json) and [driver log](run.log) identify the run. The two
schedules used separate machines and independent builds. The Rust source
archive and TS bundle hashes match across schedules. The Rust binary hashes
differ (`ae214c2ee298` here, `2c6de88bd323` for hooks). Compare only within
each schedule.

## Correctness

Rechecking `checkSession` on the saved logs found no errors in 30 sessions,
720 steps and 570 edits. All 120 breaks and 120 fixes delivered their
expected pushes and verdicts. All 30 broad edits returned current passes
for every selected test file: 2,000 in `size-l`, 500 elsewhere. No hook
exceeded two seconds. The longest took 1,543 ms in `size-l`.

Rust `startup[i].statsBusy` in worktree order, including wt0. Zero Busy
replies, so no extra Busy reads. TS has no such observation.

| Cell | r1 | r2 | r3 |
|---|---|---|---|
| size-l | 0 | 0 | 0 |
| wt-3 | 0/0/0 | 0/0/0 | 0/0/0 |
| load-50 | 0 | 0 | 0 |

## Rust wt-3 retirement

The first three sessions exited 0. After the last Stop hook the harness
observed the +420 s boundary at 420.005 s. It then released the session
parents. `preStop` showed no owner or cleanup failures. All serial CLI
stops returned 0, unlike candidate 3's 0/1/0 with a Busy middle stop and
no closed-store verdict. The [first process samples](cells/wt-3@rust-14073f2a7746-r1/samples.json)
last saw the owner (PID 347494, start ticks 520848) at 834.402 s from cell
origin. It was absent at 834.503 s. The last sample was empty at 834.518 s.

| Leg | Serial CLI exits | Duration ms, wt0/1/2 | Closed | Impact exit / files |
|---|---|---|---|---|
| [r1](cells/wt-3@rust-14073f2a7746-r1/cell.json) | 0/0/0 | 112.4/91.7/108.2 | yes | 0 / 500 |
| [r2](cells/wt-3@rust-14073f2a7746-r2/cell.json) | 0/0/0 | 119.7/117.2/91.3 | yes | 0 / 500 |
| [r3](cells/wt-3@rust-14073f2a7746-r3/cell.json) | 0/0/0 | 110.2/93.9/98.6 | yes | 0 / 500 |

No CLI stop was killed. Each repetition recorded owner exit, an empty
last sample, 500 current at revision 19 per root and clean integrity and
foreign key checks on all three store copies. This does not prove that
any call overlapped background expiry or exercised 474's admission wait.

## Timing

[Matched means](scorecard.md) over three repetitions, TS to Rust.

| Cell | Score | PostToolBatch p95 ms | Status p95 ms | Broad verdict s |
|---|---:|---:|---:|---:|
| size-l | 65 to 86 | 251 to 1,088 | 228 to 144 | 179 to 178 (overlap) |
| wt-3 | 75 to 88 | 150 to 561 | 194 to 57 | 135 to 119 |
| load-50 | 82 to 91 | 182 to 480 | 202 to 56 | 120 to 66 |

No 15-point score drop. Rust status was faster but PostToolBatch p95
was slower in all three cells.
