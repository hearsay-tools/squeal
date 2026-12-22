# 032-435: candidate 6 failed all six Rust stress broad waits

**Failed, exit 1.** All six Rust sessions reached the 300 s broad edit.
None returned a current verdict in time. Later store closure does not
turn a timeout into a pass. Decision 45436 concerns only TS broad edits.
There is no Rust waiver and no stress comparison.

Worker @1825.168 for @1825, Squawk job `r6-hooks`. One default Boat,
four vCPUs, default profile. Separate machine and build from `r6-scheduler`.
[Metadata](meta.json) identifies both 0.2.0-beta.7 inputs and artifacts.
Before launch the checkout was clean at this exact commit. `git diff
--exit-code` for `bench/*.sh`, `bench/*.mjs` and `rust/shims/client/socket.mjs`
was empty. All 29 disk blobs matched, including the shim staged as
`clone-socket.mjs`. [SHA-256 manifest](harness.sha256), paths from repo root.

```sh
export GIT_NO_REPLACE_OBJECTS=1
bench/boat-run.sh --ref 14073f2a774674e88078ece649fa5de3106d4b91 --rust 14073f2a774674e88078ece649fa5de3106d4b91 --steps 24 --repeat 3 --cells ref,stress
```

## Reference

All six legs exited 0. Rechecking `checkSession` on the saved logs found
no errors in 144 steps, 114 edits and 48 break/fix pushes. All six broad
waits returned 500 current passes. First pair: TS 41.89 s, Rust 39.93 s.
Rust wt0 `statsBusy` by repetition: **0, 0, 0**. TS does not use this poll.

[Matched means](scorecard.md), TS to Rust: score 90 to 91 (overlapping
ranges), PostToolBatch p95 113 to 272 ms, status p95 155 to 43 ms, broad
verdict 42 to 40 s (overlap). No 15-point score drop.

## First Rust stress startup

[Cell](cells/stress@rust-14073f2a7746-r1/cell.json): all six starts exited
0. The wt0 checkpoint exited 0 in 85.815 s. Each last settle status exited
0 with 500 current, none pending, stale or unknown. Each peer inherited
500 files and executed none at join. Unlike candidates 4 and 5, which
failed a wt4 Stats observation before sessions, all roots settled. No Busy
or extra Busy read occurred. This does not identify either earlier reply.

Seconds from each spawn, rounded. Inventory and first result are startup
observation intervals, not commit times or broad-edit measurements.

| wt | Inventory | First result | Settled | statsBusy |
|---|---|---|---:|---:|
| 0 | 16.414–16.616 | 43.159–43.360 | 87.140 | 0 |
| 1 | 8.433–8.646 | 8.433–8.646 | 9.927 | 0 |
| 2 | 7.079–7.300 | 7.079–7.300 | 9.203 | 0 |
| 3 | 7.546–7.776 | 7.546–7.776 | 10.177 | 0 |
| 4 | 5.960–6.173 | 5.960–6.173 | 7.813 | 0 |
| 5 | 8.266–8.482 | 8.266–8.482 | 10.849 | 0 |

## Cutoff versus later evidence

All six session processes exited 0. All 24 breaks and 24 fixes produced
the expected push and verdict. The longest hook took 1,842 ms. The only
[session errors](cell-stress@rust-14073f2a7746-r1.log) were step 23 in
each root: `src/core.ts`, revision 19, 500 files, exit 3, `timeout`, result
`none`, late, not a wrong settled verdict. Each had zero failed or unknown
files. Counts from `selection.testFiles` separate `running` from the rest
of `pending`. Stale passes do not count as current.

| wt | Wait ms | CLI reason | Current pass | Pending other | Running | Stale | CLI reads | Executed at Stop+0 |
|---|---:|---|---:|---:|---:|---:|---:|---:|
| [0](cells/stress@rust-14073f2a7746-r1/session-wt0.jsonl) | 300059 | unsynced | 404 | 96 | 0 | 0 | 263 | 404 |
| [1](cells/stress@rust-14073f2a7746-r1/session-wt1.jsonl) | 300001 | pending | 404 | 96 | 0 | 0 | 262 | 404 |
| [2](cells/stress@rust-14073f2a7746-r1/session-wt2.jsonl) | 300074 | unsynced | 404 | 96 | 0 | 0 | 264 | 404 |
| [3](cells/stress@rust-14073f2a7746-r1/session-wt3.jsonl) | 300100 | unsynced | 404 | 0 | 0 | 96 | 263 | 500 |
| [4](cells/stress@rust-14073f2a7746-r1/session-wt4.jsonl) | 300001 | unsynced | 204 | 96 | 200 | 0 | 265 | 204 |
| [5](cells/stress@rust-14073f2a7746-r1/session-wt5.jsonl) | 300000 | pending | 204 | 96 | 200 | 0 | 262 | 404 |

The separate worktree summaries on stderr show 96 stale in each root,
plus 200 running in wt4 and wt5. The six `slowStatusCall` records each
show zero `busyRetries` and `busyAttempts`. Repeated reads within one
wait are not replays of the CLI. No rerun or extra daemon probe.

`postStop[0]` follows the last session Stop hook, not each CLI deadline.
The last column joins `baseline[i].id` to `roots[].worktree` and reads
`trace.executedFiles`, not a current-file count. Only wt4 still showed
`running` and `executing` there. About 107.5 s later by `observation.atMs`,
`preStop` showed 500 executed per root at revision 19, none running or
pending. No owner or cleanup failures. Writer `busyAttempts` remained
zero. Distinct `checkpointBusy` counters went from 9/9/0 at Stop+0 to
11/9/0 at `preStop` (main/code/lint).

The snapshots show incomplete work, then progress. They do not show six
fully current sets awaiting proof at cutoff. They cannot date publication
of each broad result or separate scheduling, execution and proof costs.
There is no Rust daemon log. The harness's ordinary post-session store
check can wait up to 120 s. It does not extend an edit's verdict deadline.

All six serial CLI stops exited 0 (290/301/355/340/295/252 ms). The
[process samples](cells/stress@rust-14073f2a7746-r1/samples.json) last
showed the owner (PID 120800, start ticks 257600) at 854.616 s from cell
origin. The next and last sample was empty at 854.684 s. `closed: true`.
Store, code and lint copies passed integrity with zero foreign key
violations. `final` proved 500 current at revision 19 in each root.
[Offline impact](cells/stress@rust-14073f2a7746-r1/impact.json) exited 0
and covered 500 test files.

## TypeScript stress: unmeasured

The [driver](run.log) stopped at the first Rust failure. The [partial
schedule](PARTIAL) did not run Rust stress r2/r3 or any TS stress leg.
TS wt0 startup, progress and result are unknown. No comparison is possible
with candidate 2's unwaived 600 s TS startup timeout (200 finished, 200
running and 100 queued), or with candidate 1's six-root TS 300 s broad
failure. The trend marks the whole schedule failed, not a TS observation.
