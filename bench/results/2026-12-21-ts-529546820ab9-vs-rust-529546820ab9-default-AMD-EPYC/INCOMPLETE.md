# 032-435: beta.7 candidate 3 failed during Rust shutdown

Owner: Squawk worker @1825.132 for @1825, job `pair435r3`. One disposable
Boat sandbox, default size and profile. Both inputs were the staged
`0.2.0-beta.7` commit, including 032-457. The benchmark and clone socket
helper here matched that commit. See [meta.json](meta.json) for digests,
toolchains and schedule. This tests local synthetic Vitest projects, not a
remote outage, an installer or a live project.

```sh
export GIT_NO_REPLACE_OBJECTS=1
bench/boat-run.sh --ref 529546820ab91b362ce43aed4ea965ea0bfafab0 --rust 529546820ab91b362ce43aed4ea965ea0bfafab0 --cells ref,wt-3,stress,load-50,size-l --steps 24 --repeat 3
```

## Correctness

**Failed.** [Leg 14](cells/wt-3@rust-529546820ab9-r1/cell.json) failed on the
second of three serial `squeal stop` commands. This was not the session Stop
hook. `bench/bridge.mjs` runs the Rust commands in root order. None was killed.

| Root | Exit | ms | Result |
|---|---:|---:|---|
| wt0 | 0 | 359.158 | reported stopped |
| wt1 | 1 | 74.319 | empty stdout, stderr `squeal: daemon refused request: Busy` |
| wt2 | 0 | 265.122 | reported stopped |

`bench/paired-cell.mjs:39` raised `stop failure` before checking process
retirement or offline integrity. No `closed` marker or offline impact result.
The [driver](run.log) recorded 13 prior exits of 0, including TS `wt-3` r1.
The unmatched TS entry is not a second stop failure. The [partial](PARTIAL)
schedule omits `wt-3` r2 and r3 and all of `load-50` and `stress`. No rerun.

Rechecking `checkSession` on all 18 synthetic JSONL files returned no errors:
432 steps, 342 edits, 72 breaks and 72 fixes with the expected pushes and
verdicts. All 18 broad waits passed with the full selection current (500 files
per worktree, 2,000 for `size-l`). Rust `wt-3` ended at revision 19 on each
root. Its Stop hooks exited 0 in 148, 183 and 164 ms. All three session
processes exited 0. This does not clear the shutdown failure.

## Rust wt-3 timeline

Times are seconds since the cell origin. [Samples](cells/wt-3@rust-529546820ab9-r1/samples.json)
are observations, not exact process start or exit times.

- 5.108: first sample of daemon `470192:774398` (PID:start ticks).
- 412.088: last session Stop. The same server reported three host PIDs at
  +0 and none at +120 or +420. The last sampled child disappeared by 682.169.
- Before CLI stops, `preStop` showed all three roots active, ready and quiet,
  no pending or running work, no hosts, no intents and idle writers.
  `ownerFailures` and `cleanupFailures` were zero **before** shutdown.
- 834.211 to 834.812: foreground PIDs 502679, 502692 and 502705 appeared
  in succession. Only the daemon remained in the final sample.
- One additional read-only observation 52.7 s after the leg exit compared
  `procStat` against the sampled identities via `sameProcess`. The daemon
  still matched. None of those foreground processes did. No further stop
  was attempted. Eventual daemon retirement and the reason for `Busy` are
  unknown. The driver uses its normal disposable sandbox cleanup.

## Timing, matched repetitions only

Means from the [scorecard](scorecard.md), three repetitions per backend.
The `ref` score ranges overlap, and TS `ref` r2 recorded 6% CPU steal.
There is no matched `wt-3` comparison or overall performance conclusion.

| Cell | TS score | Rust score | TS / Rust PostToolBatch p95 | TS / Rust status p95 | TS / Rust broad verdict |
|---|---:|---:|---:|---:|---:|
| ref | 87 | 90 | 172 / 278 ms (noise) | 238 / 31 ms | 44 / 50 s (noise) |
| size-l | 66 | 84 | 173 / 791 ms | 164 / 97 ms | 173 / 139 s |
