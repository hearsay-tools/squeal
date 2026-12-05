# Issue 140 diagnosis: why a small oxlint part passes the 5 s guard under load

Row 017-41, brief W1 (`tasks/wave-11.md`). Researcher, 2026-12-05. Released
code examined: 0.1.759 (`squeal--v0.1.759`, bundle blob `d786fda3`, matches the
installed copy); source at this branch, `cez/0faa0e61` (`d190c36c1f`). Project
measured: a checkout of the cezar repository at `39efa00d3`, oxlint 1.90.0, one
local TypeScript JS plugin (`jsPlugins`, about 50 `cez/*` rules), 4,544 lintable
files. Node 26.13.0. Host: 16 vCPUs; one-minute load during the probes 1.3 to
5.96 (each reading is in the output files). No load was created: starvation is
a CPU quota, a busy daemon is `Atomics.wait` (asleep).

**Verdict.** The guard measures the daemon, not oxlint. It is a wall-clock
`setTimeout` on the daemon's main thread, which also runs synchronous SQLite
writes. When that thread stalls across the deadline, libuv runs the due timer
before it reads the child's exit. A part that finished in 0.36 s with exit 0
and a full report then reads `timed out after 5 s`. The daemons on this host
stall that long often: 793 of 4,213 logged main-thread waits in the cezar
daemons were 4 s or more. CPU starvation of the child alone would need it held
under about 15 % of one CPU, which load 21 to 46 on 16 cores at nice 0 does
not explain by itself.

## Questions answered

| # | Question | Answer | Tag |
|---|---|---|---|
| 1 | Which children, at what nice, at what cost | Per lint part one `--format json --threads 1 -- <≤16 paths>`. `--debug files` (16 paths, or 128 KiB chunks) only on a cold memo or a count mismatch. `--print-config` only on a config-cache miss. Each child has its own 5 s guard. All run at nice 0 (the daemon's). Idle cost with the real plugin and preload: 0.35 to 0.53 s wall, 0.59 to 0.94 CPU-s; the preload adds nothing measurable | verified by experiment (cost, nice); read in source code (which children) |
| 2 | Hypotheses | Niced child: **ruled out**, nice 0. Daemon loop blocked: **confirmed as a mechanism**, reproduced on `runInGroup` and the released provider. Several children back to back for one part: **ruled out** as a sum, each child has its own guard. Slow preload: **ruled out**, under 0.04 s difference. CPU starvation: possible only below about 15 to 19 % of one CPU | verified by experiment; read in source code |
| 3 | Real evidence on this host | The stores show timed-out files in groups of 16 (128 worktrees) and 32 (48 worktrees), so the 16-file lint part is the child that times out. The daemon logs show the main thread unavailable for 4 s or more 793 times in cezar daemons. No record names the child, argv, elapsed time or load of any timeout | read in stores and logs (read only) |
| 4 | Cold pass and config re-key repro | Reproduced on 0.1.759 with a main-thread stall: lint part, `--debug files` and `--print-config` each time out; the third failure turns oxlint off; a later unblocked lint stays off until `refresh("config")` | verified by experiment |
| 5 | Policies with fixtures | Table in Q5. A check that the child already exited fixes the measured cause at no cost; a CPU-time guard also survives starvation; a load-scaled wall does not survive starvation that load does not show | verified by experiment, 0.1.759 shapes copied into fixtures |

## Q1. Children and their cost

**read in source code, `d190c36c1f`:** `provider.ts` `lint` runs one child per
part (`run.ts:runOxlint`, args `--format json --threads 1 -- <paths>`), parts
of at most `PART_FILES` = 16 (`pass/parts.ts:23`). `inputs` runs `--debug files
--threads 1` (`run.ts:debugFiles`) only for paths the memo does not know; once
the memo is warm, a new file with a linted extension is taken as linted unasked
(`provider.ts:linted`). `lint` runs `--debug files` again only when oxlint
counts fewer files than named (`ignoredNow`). `--print-config --threads 1`
runs on a config-cache miss (`config-set.ts:printConfig`). Each `runInGroup`
call starts its own `setTimeout(guardMs)` (`spawn.ts:52`), so children for one
part never share a budget. `spawn.ts` starts the child with `detached: true`
and no priority change; the oxlint provider is built on the daemon's main
thread (`cli/daemon.ts:52`, no worker), so the child inherits the daemon's nice.

**verified on this host:** every live daemon runs at NI 0 (`ps -eo pid,ni,args`,
nine `squeal … daemon` processes, 0.1.759).

**verified by experiment** (`child-cost.mjs`, `idle.jsonl`, load 1.46):

| Child | Wall s | CPU s (user+sys) | Peak RSS MB | Preload reads |
|---|---:|---:|---:|---:|
| `--print-config` | 0.36 / 0.35 | 0.63 / 0.59 | 156 | 105 |
| `--debug files`, 16 paths | 0.32 / 0.35 | 0.56 / 0.60 | 150 | 105 |
| `--debug files`, 2,547 paths (one 128 KiB chunk) | 0.41 / 0.41 | 0.69 / 0.67 | 156 | 105 |
| `--format json`, 1 file | 0.39 / 0.41 | 0.69 / 0.68 | 151 | 111 |
| `--format json`, 16 files | 0.53 / 0.52 | 0.94 / 0.92 | 156 | 118 |

Pairs are without / with the `--import` preload. CPU exceeds wall: oxlint uses
more than one thread despite `--threads 1`. Most of each child is Node start
and the TypeScript plugin's load; 15 more files add 0.25 CPU-s.

## Q2. Hypotheses

**Starvation** (`quota-run.jsonl`, CPU quota through `systemd-run --user
--scope -p CPUQuota=`, load 1.7 to 4.3), **verified by experiment**:

| Quota | 1-file part wall s | 16-file part wall s | `--print-config` wall s |
|---:|---:|---:|---:|
| 50 % | – | 1.61 / 1.69 | 1.05 |
| 25 % | – | 3.55 / 3.47 | 2.40 / 2.49 |
| 15 % | 5.06 / 5.15 | 6.77 / 6.47 | – |
| 10 % | 7.97 / 7.84 | 9.71 / 10.04 | – |

A 1-file part needs less than about 15 % of one CPU to pass 5 s; a 16-file
part less than about 19 %. **inferred:** at nice 0, CFS gives a runnable
thread about cores/load of a CPU, 16/46 = 35 % at the worst reported load and
76 % at load 21, so the reports' load does not by itself starve a 1-file part
to 5 s. A real-contention run (boat.dev) was not made; it would settle whether
memory pressure or I/O at that load adds more than the share predicts.

**Blocked daemon loop**, **verified by experiment** (`block-loop.mjs`, the
product's `runInGroup` unchanged, child wrapped in `/usr/bin/time`):

| Main thread asleep | Files | Child's own elapsed | Exit | Linted | Guard verdict |
|---|---:|---:|---:|---:|---|
| none | 1 | 0.36 s | 0 | 1 | ok, 373 ms |
| 0.1 to 4.8 s | 1 | 0.35 s | 0 | 1 | ok, 4,805 ms |
| 0.1 to 5.3 s | 1 | 0.36 s | 0 | 1 | **timedOut**, 5,305 ms |
| 2.0 to 5.2 s | 16 | 0.47 s | 0 | 16 | ok (exit read before the stall) |
| 0.1 to 5.3 s | 16 | 0.50 s | 0 | 16 | **timedOut**, 5,307 ms |

The child finished and printed its whole report; `run.ts:failureOf` checks
`timedOut` first, so the part's files become `unknown` and the failure counts
toward D9's 3 in 10 minutes. The window: a stall that starts while the child
runs or before its exit is read, and lasts past spawn + 5 s.

## Q3. Evidence from this host (read only)

**Lint store** (`~/projects/cezar/.git/squeal/lint.sqlite`, 2.4 GB, read with
`node:sqlite` `readOnly`): `states.reason = 'timed out after 5 s'` in 213
worktrees. Files per worktree: 16 in 128, 32 in 48, 17 to 19 in 8, 1 in 12, 2
to 15 in 14, 31 and 39 in one each, 2,826 in one (a failed keying, `rekey.ts:
failKeying`). `the oxlint run failed 3 times; timed out after 5 s` in 93
worktrees, up to 3,390 files each. Meta `lint-failures:<wt>:oxlint` counts up
to 338 in one worktree. Also 2,756 files `oxlint did not start: spawn …/node
ENOENT` (a removed Node version: a different defect).

**Daemon logs** (`~/projects/{cezar,squeal}/.git/squeal/logs/daemon-*.log*`):
no line for any oxlint timeout. `long write wait: hook write waited N ms for
the daemon main thread` (`daemon/write-wait.ts`, logged above 250 ms):

| Repo daemons | Waits logged | p50 | p90 | p99 | max | ≥ 4 s |
|---|---:|---:|---:|---:|---:|---:|
| cezar | 4,213 | 1,155 ms | 10,072 ms | 25,805 ms | 262,453 ms | 793 |
| squeal | 1,816 | 1,014 ms | 4,063 ms | 10,745 ms | 30,973 ms | 190 |

Waits of 4.5 s or more in cezar daemons per day: 8 (11-28), 23, 42, 72, 95,
152 (12-03), 190 (12-04), 92 (12-05 so far). `long write: … write lock held
N ms` reached 4 s or more 3,349 times (cezar) and 1,035 (squeal); max 130.9 s.

**Not recorded anywhere:** which child timed out, its argv, path count (only
implied by the count of states that share the reason), elapsed time, the
child's own exit (finished or killed), the host load, the oxlint version of a
failure, or a timestamp (`states.changed_at` is a revision). So no single
recorded timeout can be tied to a recorded stall. **inferred:** the link is
the mechanism in Q2 plus the frequency here; the stall log rises with the same
host load as the reports.

## Q4. Cold pass and config re-key on the released provider

**verified by experiment** (`provider-repro.mjs`, 0.1.759 provider unchanged,
a cache whose store backing never hits (its in-memory entry still does), main thread asleep 0.1 to 5.3 s on marked steps;
`provider-repro.jsonl`, load 3.6 to 4.6):

| Step | Stalled | Result |
|---|---|---|
| warm: lint 16 | yes | 16 `unknown: timed out after 5 s` |
| warm: lint 1, then lint 16 | no | 1 pass in 408 ms; 16 pass in 493 ms |
| warm: `inputs(16)`, `refresh("config")` of an unchanged config | yes | no child started (memo warm; the printed config held in memory, 21 ms unstalled): nothing to time out |
| cold: `open()` (`--print-config`, the config-miss case a config edit hits) | yes | the printed config was not kept: the next `open()` ran `--print-config` again (379 ms). Read in source: the timeout counts a failure and open continues with no printed config (`config-set.ts:printConfig`); `open()` resets the count |
| cold: `inputs(16)` (`--debug files`) | yes | throws `timed out after 5 s` (failure 1, `open` reset the count) |
| cold: lint 16, lint 16 | yes | 16 unknown; then `off: the oxlint run failed 3 times; timed out after 5 s` |
| cold: lint 1, `refresh("none")` | no | still off, in 3 ms and 0 ms |
| cold: `refresh("config")`, lint 16 | no | declaration in 48 ms; 16 pass in 527 ms |

So the same finished run that reads as a timeout under a stall passes at once
without one; off holds until a refresh above `none` (D9: "until the next config
or package change"), which matches the "off for the whole session" reports.

## Q5. Policies, measured

Fixture: `policies.mjs`, each policy a copy of `runInGroup` with one change.
`spin` is a plugin rule that loops (`for(;;)`), run under a 10 % quota so it
adds at most a tenth of a core; `sleep` blocks without CPU (`Atomics.wait`).
`policies.jsonl`, load 1.3 to 3.4.

| Case | current (5 s wall) | exited-first (5 s wall, no kill once exited) | cpu (5 CPU-s, 60 s wall ceiling, exited-first) | scaled (5 s × max(1, load/cores) + 250 ms/file, exited-first) |
|---|---|---|---|---|
| normal, 1 file | ok 354 ms | – | ok 362 ms | ok 360 ms |
| blocked loop 0.1 to 5.3 s | **timeout** 5,303 ms, exit 0 | ok 5,312 ms | ok 5,310 ms | ok 5,309 ms |
| starved, 16 files at 10 % | **timeout** 5,079 ms | **timeout** 5,116 ms | ok 10,176 ms, 16 linted | **timeout** 9,161 ms (guard 9.0 s) |
| spin (stall with CPU) | ends 5,037 ms | ends 5,043 ms | ends at 5.01 CPU-s, 50,183 ms wall at 10 % | ends 5,346 ms |
| sleep (stall, no CPU) | ends 5,010 ms | ends 5,013 ms | ends at the ceiling, 60,180 ms | ends 5,264 ms |

Costs and bounds:

- **exited-first** (a part of any policy). When the guard fires, read whether
  the child already exited (`/proc/<pid>/stat` state `Z`, or let one poll
  phase run first with `setImmediate`) and let `close` decide. Cost: one read
  per fired guard, none per normal run. Fixes the stall case only. Stall bound
  unchanged: 5 s wall.
- **cpu**: the group's user+sys CPU (summed over its pgid in `/proc`) against
  5 s, polled every 250 ms, plus a wall ceiling. Cost: a `/proc` scan every
  250 ms of a child's life (about 2 per part). A spinning plugin ends at 5
  CPU-s, so its wall bound is 5 s ÷ its CPU share, at most the ceiling; a
  no-CPU stall ends at the ceiling (60 s measured). The provider is serial
  (`provider.ts:serial`), so such a stall holds that worktree's oxlint for the
  ceiling instead of 5 s. Linux only as built; macOS needs another CPU source
  (**not determined**: `ps -o time` or `proc_pidinfo`, not probed).
- **scaled**: survives the stall (through exited-first) but not starvation
  that load does not show; at the reports' load 46 on 16 cores the guard
  would be 18.4 s for 16 files (**inferred** from the formula). Stall bound:
  that guard.
- **pending, not counted** (a D9 change, combinable with any guard): a
  timeout leaves the part's files `pending` and re-queues them, perhaps split
  smaller, and only throws and bad exits count toward 3 in 10 minutes. Q4
  shows the retry succeeding at once after a stall (408 to 527 ms). **inferred,
  not built:** a genuine stall then repeats forever unless capped; a cap of
  k timeouts per file key, then `unknown`, bounds it at k × the guard per
  file and keeps unknown from ever counting as a pass. `off` would no longer
  be reachable through timeouts alone.

## Recommendation for Squeal

Make the guard judge the child, not the daemon: exited-first in every case
(the measured cause, near-zero cost), and a CPU-time limit of 5 s with a wall
ceiling for starvation. Keep timeouts out of the off count, or count a part
only once a retry of it also timed out. The wider defect is the daemon's
main thread stalling for seconds (p90 10 s in cezar daemons); it delays every
timer and is out of this row's scope, but a fix there would shrink this
issue too.

## Open questions

1. Whether real contention at load 21 to 46 (memory pressure, I/O) starves a
   1-file part below 15 % of a CPU: needs one boat.dev run with real load.
2. Whether a timed-out file's `unknown` is retried at the same key, or stays
   until its bytes or key change. The 0.1.733 report (restart did not clear 4
   files) suggests it stays; not traced.
3. Which daemon work holds the main thread for seconds (store writes on the
   2.4 GB shared `lint.sqlite`, busy waits, or both): out of scope here.

## Decision the human must take

1. **Guard policy:** (A) exited-first only; (B) exited-first plus a 5 CPU-s
   limit with a wall ceiling (60 s measured; the ceiling's value is part of
   the choice); or (C) exited-first plus a load- and size-scaled wall guard.
2. **Timeouts and the off rule (D9):** keep counting every timeout toward 3
   in 10 minutes, or leave timed-out files `pending` for a capped retry and
   count only throws and bad exits (and, if so, the cap: k timeouts per file
   key before `unknown`).

## Sources

- Issue [#140](https://github.com/hearsay-tools/squeal/issues/140) and its
  comments since 2026-11-12, `gh issue view 140 --comments`.
- Source at `d190c36c1f`: `src/core/lint/provider/oxlint/{provider,run,spawn,
  config-set,preload}.ts`, `src/core/lint/pass/{parts,lint-part}.ts`,
  `src/cli/daemon.ts`, `src/core/daemon/{low-priority,write-wait}.ts`,
  `src/core/store/long-write.ts`; spec D9.
- Released bundle 0.1.759, blob `d786fda3a57f2087ad6bad870da2cc9bd92140a1`
  = `git rev-parse squeal--v0.1.759:plugins/claude-code/dist/cli/squeal.mjs`.
- Prior probe: [`issue-140.md`](issue-140.md) (0.1.392).
- Probes and outputs: [`probes/issue-140-diagnosis/`](probes/issue-140-diagnosis/README.md).
