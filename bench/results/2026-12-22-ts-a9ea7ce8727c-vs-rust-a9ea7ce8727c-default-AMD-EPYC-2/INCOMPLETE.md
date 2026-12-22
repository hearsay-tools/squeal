# 032-435: candidate 7 Rust stress failed six waits and the live proof

**Failed, exit 1.** All six broad waits timed out. Unlike candidate 6,
**the later live check also failed** on wt5 at revision 19. All 3,000
files were current passes in the closed copies. That does not backdate a
verdict or erase the extra failure. Do not assume decision 58756 covers
it. Decision 45436 concerns only TS. No TypeScript stress leg ran here.

Worker @1825.179 for @1825, Squawk job `hooks435`. Separate four-vCPU
default Boat and build from `scheduler435`. Default profile. The clean
checkout and both 0.2.0-beta.7 [inputs](meta.json) were the exact stamp
below. Before launch `git diff --exit-code` against it was empty for
`bench/*.sh`, `bench/*.mjs` and `rust/shims/client/socket.mjs`. The
[SHA-256 manifest](harness.sha256) covers all 29 disk files including the
shim staged as `clone-socket.mjs`. Same files as candidate 6.

```sh
export GIT_NO_REPLACE_OBJECTS=1
bench/boat-run.sh --ref a9ea7ce8727c3d97bdfe4fe10ee7d2def1151515 --rust a9ea7ce8727c3d97bdfe4fe10ee7d2def1151515 --steps 24 --repeat 3 --cells ref,stress
```

## Reference

All six legs exited 0. Each pair matched on all edits, baseline and final
key hashes. `checkSession` on the saved logs returned no errors across
144 steps. All 48 break and repair pushes matched. Every broad wait
settled 500 current passes. First pair TS 43.987 s, Rust 40.938 s.
Rust wt0 `statsBusy` by repetition: **0, 0, 0**. TS has no such poll.

[Matched means](scorecard.md), TS to Rust: score 91 to 90 (both ranges
88–93), status p95 263 to 37 ms, broad verdict 48 to 39 s, PostToolBatch
p95 212 to 271 ms (overlap). No 15-point score drop. This is the only
complete cell. There is no paired stress score.

## First Rust stress startup

[Cell](cells/stress@rust-a9ea7ce8727c-r1/cell.json): all six starts exited
0, cold checkpoint exit 0 in 79.630 s. Last settle status exit 0 with 500
current per worktree, no pending, stale or unknown. Each peer inherited
500 files with no local executions at join. Seconds from each spawn.
Visibility intervals are observations, not commit instants.

| wt | Inventory | First result | Settled | statsBusy |
|---|---|---|---:|---:|
| 0 | 8.429–8.632 | 36.584–36.791 | 81.356 | 0 |
| 1 | 9.272–9.500 | 9.272–9.500 | 12.090 | 0 |
| 2 | 11.825–12.065 | 11.825–12.065 | 14.434 | 0 |
| 3 | 11.385–11.695 | 11.385–11.695 | 14.278 | 0 |
| 4 | 9.587–9.959 | 9.587–9.959 | 12.856 | 0 |
| 5 | 10.045–10.360 | 10.045–10.360 | 12.540 | 0 |

[Candidate 4](../2026-12-21-ts-4cee5957666c-vs-rust-4cee5957666c-default-AMD-EPYC/INCOMPLETE.md)
and [candidate 5](../2026-12-22-ts-af03e530a813-vs-rust-af03e530a813-default-AMD-EPYC/INCOMPLETE.md)
settled wt0 in 92.814 and 94.901 s, then failed on missing or invalid
Stats at peer 4 before sessions. Neither captured the frame. Do not call
it Busy. Candidate 6 settled wt0 in 87.140 s, all six roots current, zero
Busy replies as here. No second Busy-triggered read needed.

## Step 23: six no-verdict timeouts

All six session processes exited 0. Rechecking `checkSession` returned
only `wrong or late broad 23` in each. All 108 earlier edits had the
expected verdict, all 24 breaks and 24 repairs the expected push. All
303 hooks exited 0, maximum 1,837 ms. No rerun or extra daemon probe.

Each `src/core.ts` wait returned `timeout`, exit 3, result `none` at
revision 19. Checked `selection.testFiles` against the exact 500 paths
`test/m0.test.ts` through `test/m499.test.ts` in each session. No failed,
stale or unknown files. Running is listed separately from other pending.
`complete` is a selection flag, not proof the tests finished. Each row
is a separate cutoff, not a simultaneous queue measurement.

| wt | Wait ms | Reason / complete | Current pass | Running | Other pending |
|---|---:|---|---:|---:|---:|
| [0](cells/stress@rust-a9ea7ce8727c-r1/session-wt0.jsonl) | 300000 | pending / yes | 399 | 0 | 101 |
| [1](cells/stress@rust-a9ea7ce8727c-r1/session-wt1.jsonl) | 300000 | pending / yes | 404 | 0 | 96 |
| [2](cells/stress@rust-a9ea7ce8727c-r1/session-wt2.jsonl) | 300000 | pending / yes | 204 | 200 | 96 |
| [3](cells/stress@rust-a9ea7ce8727c-r1/session-wt3.jsonl) | 300100 | unsynced / no | 404 | 0 | 96 |
| [4](cells/stress@rust-a9ea7ce8727c-r1/session-wt4.jsonl) | 300014 | unsynced / no | 204 | 197 | 99 |
| [5](cells/stress@rust-a9ea7ce8727c-r1/session-wt5.jsonl) | 300000 | pending / yes | 204 | 0 | 296 |

Full step-23 hashes in wt0–5 order. Compared directly with the saved
[TS main](../2026-12-21-ts-5ccbbc7cc169-vs-rust-6f326fb8652b-default-AMD-EPYC/INCOMPLETE.md),
[TS candidate 1](../2026-12-21-ts-f5d84456cfeb-vs-rust-f5d84456cfeb-default-AMD-EPYC/INCOMPLETE.md)
and Rust candidate 6 (`d4861524bc81448ba705e7b3c2fb58160aff61dc`,
`2026-12-22-ts-14073f2a7746-vs-rust-14073f2a7746-default-AMD-EPYC`)
first stress session logs. All six hashes and exact selections of paths
matched across all four runs.

```text
f860ee688b9dc47a9c492bf34f224fae17eba48c418bdfd2e2bdde4022dfe440
4ca8bdc60d23fdc512ece81285600c822aab2776ed7abd53a579716d016c886a
e452288db50476c754d90122c22fdf4e460c6f58ecefe5b059252b5e6e569dcf
1686d075c602baaf6ca0c3260c4b2feba94410d2b7494ddc3b39c93ee75664ae
d487fd1cce6548b0ea29fad6b499e6c6c8f58777ace5923e83b46fe73928417a
d2f0059538f5f8ea7d69a9df178c38075d39e5aab326acc2b585d2a841ccbd07
```

All three controls timed out on all six broad edits. Current passes in
order: TS main 4/4/4/81/4/4, TS candidate 1 4/4/4/105/4/4, Rust candidate 6
404/404/404/404/204/204. Different machines and schedules. This matches
the timeout symptom, not cause or speed. The new live-proof failure below
was not present in the Rust candidate 6 cell.

## Live proof: failed

The harness checks existing store evidence after the last hook Stop for
up to 120 s. It does not request another run or extend a wait. Here that
[check failed](cell-stress@rust-a9ea7ce8727c-r1.log): `stale or missing result
532ee6bb920d68ac/m0 revision 19`. This is wt5 by `baseline[5].id`. Its
`test/m0.test.ts` was pending in the timeout selection. The proof reports
the first missing path, not how many are missing.

At `postStop[0]`, wt4 and wt5 were executing. By `preStop`, wt5 alone
was still running and pending, not ready, no longer executing. One local
slot charged. Its `observation.atMs` advanced from 741950 to 863526 ms,
`trace.executedFiles` from 204 to 404. The other five reported 500 each.
Execution counts do not prove current results. No owner, cleanup or
writer failures, ambiguous writes or maintenance errors reported.

[Samples](cells/stress@rust-a9ea7ce8727c-r1/samples.json) relative to
`lastStop`: 179 children of wt5 host PID 129033 first sampled afterwards,
the last still visible at +120.680 s. The first stop client appeared at
+121.764 s. The samples do not establish which test each child ran.

## Closed proof: passed later

Six serial CLI stops exited 0 in 358/360/286/167/301/307 ms. Owner PID
122325 last seen at +123.489 s. Last sample empty at +123.525 s.
`closed: true`. Store, code and lint integrity OK, zero foreign key
violations. No intervening request to run tests. The closed `final`
records proved **500 current passes, 3,500 checks, 500 coverage manifests
and zero inherited files per root at revision 19**. The baseline and final
key hashes and all edit hashes match Rust candidate 6 on every root.
[Offline impact](cells/stress@rust-a9ea7ce8727c-r1/impact.json) exited 0
with current coverage of 500 test files on wt0.

This is consistent with the same work finishing very late. It does not
establish completion before CLI shutdown, an exact publication time,
or a cause. The failed live check remains separate for operator review.

## TS stress wt0: unmeasured

The [driver](run.log) stopped on the first Rust stress leg. Rust stress
r2/r3 and **all** TS stress legs are missing. TS wt0 startup, progress
and result are unknown. [Candidate 2](../2026-12-22-ts-112085c2a870-vs-rust-112085c2a870-default-AMD-EPYC/INCOMPLETE.md)
failed its 600 s TS wt0 startup checkpoint at revision 0 with exit 3,
200 finished, 200 running and 100 queued. No R7 comparison or waiver.
The separate TS `size-l` failure was after startup, not this workload.
