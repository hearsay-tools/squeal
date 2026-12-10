# Restart profile: where a no-change daemon restart spends its time

Research for spec 025, 2026-12-10. Question: a daemon restarted on a worktree with no change took 5.9 to 18.6 s to `serving` on the development host (Squeal 0.1.783, its own repository, 2,731 test files). Where does the time go?

**Answer in one line:** on both start paths, most of the time goes to work that produces what the store already holds. The normal path asks Vitest again, at every restart, for the lists of the same 53 test files and gets back the same lists (5.7 s of 11.4 s). The dormant-remote path clears every file's key at start (a 2.1 s write of 48,324 rows), then keys the files again from the dormant listing and assembles the same closures three times. `serving` waits for that lookup (12.0 s in all).

## Setup

| | |
|---|---|
| Machine | boat.dev sandbox `bx_53jr65am`, `default` (4 vCPU, 8 GB), BogoMIPS 6290.54 (family 26, model 2, Zen 5 EPYC); 4 KiB `dd oflag=dsync`: 200 writes in 0.285 s, 1.42 ms each. No tmpfs, no eatmydata. Quiet: only the probe ran. |
| Squeal | `6dcc3038ae` (0.1.783), the Claude Code bundle built on the sandbox, with the temporary marks below |
| Project | Squeal's own repository at the same commit, as a fresh one-commit git repo (origin `https://example.invalid/squeal-probe.git`), `pnpm install --frozen-lockfile`, Node 26.13.0 (`.node-version`), shipped `squeal.config.json` (`baseline.onStart: lookup-only`, complexity on, coverage off) |
| Store | filled by one `squeal run --all --wait` on the sandbox: 2,757 s, 9 known failures, 1 unknown file; then 118 MB `store.sqlite`, 24,489 checks |
| Restart | `restart.sh`: `squeal stop`, wait 5 s, then `node <cli> daemon <root>` with the store directory as cwd and detached, as `ensureDaemonProcess` starts it; time until the log line `serving`; 40 s after it, stop. Page cache warm (not dropped). |

Why the real repository and not the synthetic `scale-real` project: the host's slow starts were on this repository, and the costs found below depend on its real closures (runtime-observed paths, absent probe paths, 660-path lists). The synthetic project has none of those.

Path (b) on the sandbox: a `pools.json` with two `ssh` pools at `.invalid` hosts, stacked for the repository with `start: "on-demand"`. No machine was contacted. Without a recorded remote machine, `remote-key` stacks skip the dormant listing ("no remote machine verified"), so the host's shape needed one `meta` row as a remote-key connect writes it (`verified-machine.ts`, `recordVerifiedMachine`'s key and value). Measured both ways: (b0) dormant, no listing; (b1) dormant with the listing, the host's case.

**Temporary instrumentation** (not product code, not committed in `src/`; `probes/restart-profile/marks.patch`, made by `instrument.py`): `src/core/start-marks.ts` writes `start-mark <label> t= cpu= elu= hr=` with `SQUEAL_START_MARKS=1`. Marks are in `startDaemon`, `Daemon.start`, `#run` (`daemon.ts`), `Scheduler.start` (`scheduler.ts`), `scan`, `baseline`, `deferredStart`, `dormantLookup` (`bootstrap.ts`), and `Ledger.#write` (`ledger.ts`: rows and ms per part). One more line names why each walked file's stored list was not trusted.

## Q1, Q2: phases per path

Start to `serving`, restarts after the first, CPU profile runs excluded (they read about 0.5 s slower):

| Path | n | Median | Range | First restart of the series |
|---|---:|---:|---|---|
| (a) local Vitest, `baseline` lookup | 8 | 11.37 s | 11.06 to 11.80 s | 19.3 s (after the full-run daemon) |
| (b0) dormant stack, no listing | 8 | 4.20 s | 3.76 to 4.83 s | 6.9 s (after a local daemon: 54,442-row write, 3.3 s) |
| (b1) dormant stack with listing | 8 | 12.05 s | 11.63 to 13.30 s | 3.7 s (listing applied after `serving`, see below) |

Phases at or above 50 ms, medians of 6 restarts (runs 2 to 7) with range. CPU is the process's (all threads), ELU the main thread's busy share; ELU near 0 is waiting. Full tables: `probes/restart-profile/raw/*-marks.txt`.

**(a) normal local path, 11.4 s:**

| Phase | Wall ms | CPU ms | ELU | What it is (profile) |
|---|---:|---:|---:|---|
| process start to `startDaemon` | 127 (118-128) | 139 | | code load |
| lock, store open, registration, policy, runner assembly, loop made | 44 | 80 | 1.0 | |
| scheduler lock to keys made | 64 (58-69) | 99 | 1.0 | |
| `scan`: `keys.bootstrap` | 708 (646-751) | 1026 | 0.84 | lstat of every tracked file (`isLinkedDir`, `toAbsolute`) |
| `readEnvironments` | 387 (378-413) | 43 | 0.08 | waits for the runner's environment read |
| stored closures set (2,678 files) | 1797 (1773-1884) | 2064 | 1.0 | `setClosure` > `#assemble` 1.25 s; `isObservedToolArtifact` 0.36 s self; `unprovenBy` 0.40 s |
| **walk of 53 untrusted files** | **5671 (5441-5902)** | 853 | **0.11** | Vitest/Vite closure walk in the runner process (`ssrTransformScript`, `parseAst`), then `trackUntracked` |
| lookup | 176 (161-186) | 209 | 1.0 | `results.byKey` |
| first commit, 14 slices of 200 files | about 510 | about 620 | 1.0 | 21,901 lookup results re-applied, 26 to 61 ms a slice |
| walk of unproven recheck misses (211 rechecked) | 801 (720-822) | 129 | 0.14 | waits on the runner again |
| last commit, 2 slices | 109 | 135 | 1.0 | |
| scheduler done to `loop.start` returned | 667 | 563 | 0.69 | watcher start: `runDrain`, `statReconcilePaths`, `stepListing`, `scanFolder` |
| shared reader, nudges, `gitHead`, `markScanned`, `serving` | 2 | 2 | | |

**(b1) dormant with listing, 12.0 s** (b0 is the same up to `sched.pumped`, minus 1.9 s of write, and serves about 0.8 s later):

| Phase | Wall ms | CPU ms | ELU | What it is (profile) |
|---|---:|---:|---:|---|
| up to the scheduler's `scan` (as in (a)) | about 1,080 | about 1,280 | | `keys.bootstrap` 649 (579-740) |
| `deferredStart`: known checks, 2,731 key rows read | 95 + 3 | 128 | 1.0 | |
| `deferredStart`: closures restored from the store | 1391 (1291-1433) | 1618 | 1.0 | `setClosure` > `#assemble` 1.45 s; `isObservedToolArtifact` 0.49 s |
| **`deferredStart` commit, one transaction** | **2148 (2111-2205)** | 2228 | 1.0 | `Ledger.#refresh` 2.08 s; `changes` (statement run) 1.90 s self |
| scheduler pumped to dormant lookup | 531 (507-548) | 446 | 0.64 | the listing (log: "2731 test files in 489 ms") beside the watcher start |
| `dormantLookup`: `setEnvironments` | 1543 (1486-1623) | 1721 | 1.0 | `#reobserve` > `#assemble` 1.50 s: every closure assembled again |
| `dormantLookup`: files keyed | 2057 (1907-2139) | 2171 | 1.0 | `setClosure` > `#assemble` 1.52 s (third time), `unprovenBy` 0.44 s |
| `dormantLookup`: `trackUntracked` | 2030 (1934-2108) | 685 | 0.23 | waits (git spawns, `readCleanIndexHashes`) |
| `dormantLookup`: lookup, then 14 commit slices | 165 + about 700 | about 900 | 1.0 | the lookup's results re-applied (`applyResults`) |
| to `loop.start` returned and `serving` | 45 | 45 | | |

The host's 18.6 s start has the same shape: 7.8 s to the listing (here about 5.1 s) with the long `deferredStart` write in it (host 3.2 to 3.9 s for about 43,000 rows, here 2.1 s for 48,324), then 10.8 s to `serving` (here 7.0 s). The host was loaded and its store is larger; both stretch every phase above.

**`serving` waits for the dormant lookup when the listing answers first** (inferred from the marks). In 8 of 9 (b1) restarts the listing answered while the watcher's start was still running. `loop.start` then returned only 38 to 55 ms after `dormantLookup` committed, and it did not progress during the lookup's 1.7 s of idle time in `trackUntracked`. That suggests a wait on the scheduler's lock, not on the CPU (not traced further). In the one restart where the listing answered late (b1 run 1), `serving` came at 3.7 s and the lookup ran after it, until 11.7 s.

## Q3: the start writes and what they change

Store snapshots before and after one restart, per table (`diff-store.sh`, `raw/*-storediff.txt`). Each restart was the second of its series.

| Path | Rows written at start (marks, long-write log) | Rows that differ after the restart |
|---|---|---|
| (a) | 16 slices: 24,489 results re-applied (every check), about 3,100 key rows; 264 `test_files` rows and 264 list walks (`storeClosures`) | `test_files` 264 and `test_file_list_walks` 264: only `updated_at` and `recorded_at` differ, the 264 lists are identical; `checkpoints` +1 (the abandoned baseline), `meta` 9, `worktrees` 1 |
| (b0) | 5,464 (2,731 key rows plus 2,731 others in the same transaction) | `meta` 8, `worktrees` 1 |
| (b1) | 48,324 in `deferredStart`'s one transaction (2.1 s), then the lookup's results (about 24,000) and 2,731 key rows in `dormantLookup`'s 14 slices | `meta` 8, `worktrees` 1 |

The (b1) start writes about 75,000 rows and leaves the store as it was. The cause:
- `deferredStart` sets every file's key to null ("no file has a key, so each is unknown", `bootstrap.ts`). `#refresh` then rewrites every check's known state: 2.04 of the 2.11 s, and about 42,900 of the 48,324 rows.
- The dormant listing then keys the same files with the same keys, and the lookup writes the same results back.
- (b0) has no listing, so its keys stay null between restarts and its later starts rewrite only the 5,464 unchanged rows. Its first start after a keyed daemon wrote 54,442 rows in 3.3 s.

On the host every slow start logged the big write. That fits (b1): every start there ran the listing, so every next start found keyed files to clear.

## Q4: top functions

Main thread, by phase, from `--cpu-prof` (500 µs sampling) sliced at the marks (`prof.mjs`; `raw/a-local-prof1.txt`, `raw/b-listing-prof2.txt`).

- Closure assembly (`KeyIndex.setClosure` > `#assemble`) is the largest CPU cost. It runs once per start on (a), 1.25 to 1.45 s, and three times on (b1), 4.5 s in all. Within it, `isObservedToolArtifact` (`src/core/keys/observed.ts:70`) costs 0.36 to 0.49 s self per pass. It splits each path and checks every segment, for every path of every list (lists of up to 1,242 paths). Next come a `Map.set` (0.18 to 0.25 s), `unlink` (0.26 s) and `hashOf` (0.17 s).
- `Ledger.#refresh` in `deferredStart`: 1.90 s self in the SQLite statement run (`changes`), 2.08 s in all.
- `keys.bootstrap`: `lstat` 0.25 s self, `worker` 0.34 s in all.
- Watcher start before `loop.start` returns: `runDrain` 0.19 s, `statReconcilePaths` 0.13 s, `scanFolder` 0.08 s.
- The walk of the 53 files, in the Vitest runner process (separate profile): Vite's `ssrTransformScript` 0.72 s, `jsonParseAst` 0.82 s self, `transformWithOxc` 0.31 s. That is about 4.5 s of CPU over the whole 50 s profile, and the daemon's main thread is idle in that phase. The phase is the runner's work plus round trips, not daemon CPU.

## Why the same 53 files are walked at every restart

The reason line (`raw/a-why-unproven.txt`) gives `listTrust`'s answer for each: 38 `resolved-target-absent` and 15 `no-writer-walk`. Their stored lists name paths that do not exist when no test runs, all of them read while a test ran (`raw/a-why-unproven.txt`, last lines):
- files a test writes and removes (`test/keys/validity/cases/observe/dep.cjs`, `test/runners/observe/deep.cjs`, `test/runners/lib/b.cjs`, with their resolver extensions);
- build outputs absent from a source checkout (`src/runners/jest/jest/squeal-reporter.cjs`, `src/runners/node-test/reporter.mjs`);
- `--user-data-dir=/tmp/...` command-line arguments recorded as paths (`test/checkout/left-under.test.ts`).

The walk returns the list again unchanged (264 of 264 lists identical, Q3), with the same absent paths, and the next start distrusts it again. The walk can never prove these lists, so it repeats at every start. By this probe's file test (`absent.mjs`, an approximation of `listTrust`'s), 706 of the 2,731 stored lists hold an absent path; the writer walk proves all but these 53.

## Candidates and estimated savings

Estimates are this sandbox's medians. They are not additive where they share a phase.

| # | Candidate | Path | Saving (est.) | Basis |
|---|---|---|---|---|
| 1 | Stop walking, at every start, a file whose walk returned the same list last time; or leave paths read only while a test ran, and arguments that are not paths, out of the absent-path test | (a) | about 5.5 s of 11.4 | the walk phase, 5,671 ms, with identical results (verified) |
| 2 | Do not clear keys in `deferredStart` when a dormant listing will run, or skip known-state rows that do not change. Either way the `#refresh` write and the slices that undo it both go | (b1) | 2.1 s write plus about 0.7 s of slices; ends 2 s write-lock holds that hooks wait behind | Q3, verified net-zero |
| 3 | Assemble each closure once per start: `deferredStart`, `setEnvironments`' `#reobserve` and the keyed loop each assemble all 2,731 | (b1) | about 3 s CPU | profile, 1.45 + 1.50 + 1.52 s |
| 4 | Make `isObservedToolArtifact` cheap per path (cache by directory, or test once per list path rather than per assembly) | both | 0.4 to 1.3 s CPU (one pass on (a), three on (b1)) | profile self time |
| 5 | Serve without waiting for the dormant lookup (it waited in 8 of 9 unprofiled restarts and all 3 profiled ones) | (b1) | up to about 7 s to `serving`; the main thread stays busy after it, so hooks still wait unless 2 to 4 also land | run 1 served at 3.7 s |
| 6 | Re-apply only lookup results that differ from the stored state (24,489 per start now) | (a), (b1) | about 0.5 to 0.7 s and 14 write transactions | Q3: 24,489 results re-applied, none changed |
| 7 | Re-walk of the recheck misses (211 every restart) | (a) | up to 0.8 s | not looked into |

Not avoidable as measured, or small: code load 0.13 s; `keys.bootstrap` 0.65 to 0.75 s (it is how a start sees a change made while no daemon ran); the environment read 0.39 s; the watcher's start 0.65 to 0.8 s.

## Open questions

- Why the same 211 files miss the first lookup and hit on the recheck at every (a) start (candidate 7). The same files miss in (b1)'s `dormantLookup`.
- What holds `loop.start` while `dormantLookup` runs (inferred scheduler lock, not traced).
- The split of `deferredStart`'s 42,900 refresh rows by table (only the total and the net-zero result were measured).
- Cold page cache was not measured. Disk flushes were not isolated beyond the 1.42 ms `dsync` figure; on this machine the writes are CPU-bound (`changes` at ELU 1.0).

## Sources and data

- Code read at `6dcc3038ae`: `src/core/daemon/daemon.ts` (`startDaemon`, `Daemon.start`, `#run`), `src/core/scheduler/scheduler.ts` (`start`), `src/core/scheduler/bootstrap.ts` (`scan`, `baseline`, `deferredStart`, `dormantLookup`), `src/core/scheduler/ledger.ts` (`commit`, `commitInSlices`, `#write`), `src/core/scheduler/proven-walks.ts` (`listTrust`, `unprovenBy`), `src/core/scheduler/revision.ts` (`resolveClosures`, `storeClosures`), `src/core/daemon/dormant-listing-wiring.ts`, `src/core/runner-host/remote/machine-record.ts`, `src/core/keys/observed.ts`.
- Probes and raw timings: `probes/restart-profile/` (README lists each file).
- Task artifacts: [rp-logs.tgz](/p/squeal/tasks/f20731b1-c28b-477a-b7b8-42e43c6cf622/files?artifact=2b733fb8-35ca-4bd9-af14-b6d8177e90a8), every restart's daemon log with all marks (45 KB); [rp-prof.tgz](/p/squeal/tasks/f20731b1-c28b-477a-b7b8-42e43c6cf622/files?artifact=06145431-399f-47bc-9963-dab3b8df1dfb), the 9 CPU profiles of the daemon and its child processes (3 MB).
- Sandbox `bx_53jr65am`, 21:13 to 22:47 UTC (1 h 33 min of `default`, about $0.06 at $0.036 an hour, inside the plan's included hours), deleted.
