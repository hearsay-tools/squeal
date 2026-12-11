# Restart profile after Waves 17 and 18: a no-change daemon restart, 0.1.790 against 0.1.793

Research for spec 025, 2026-12-11. Repeats `restart-profile-after.md` on two releases in one sandbox on one store:
- 0.1.790 (`squeal--v0.1.790`), before rows 025-59, 025-62 and 025-52;
- 0.1.793 (`squeal--v0.1.793`), which holds 025-59 (stored packages), 025-62 (states upsert) and 025-52 (serve before the dormant lookup ends).

The (b1) lock timeline uses `start-writes.md`'s trace. Row 025-58 (directory views) is in neither release.

**Answer in one line:** 0.1.793 serves 1.1 s sooner on (a), 0.8 s sooner on (b0) and 5.9 s sooner on (b1), where `serving` drops from 9.66 to 3.79 s. On (b1) the dormant lookup also ends 1.2 s sooner, at 8.36 s instead of 9.56 s. That comes from the `deferredStart` write, 2.31 s before and 0.97 s now. First-lookup misses drop from 212 to 9 on (a) and (b1). The (a) recheck walks drop from 211 files (0.84 s) to 8 (0.07 s). What remains on (a) is the walk of the same 13 files at every start, 5.0 to 5.2 s, which row 025-58 targets.

## Numbers

Spawn to `serving` (`raw/restarts.txt`), restarts 2 to 8 of each series (n = 7). The first restart of each series is listed apart: it follows another path's or release's daemon. `verified by experiment`.

| Path | 0.1.790 median (range) | 0.1.793 median (range) | Change | First restart: 790 / 793 |
|---|---:|---:|---:|---|
| (a) local | **10.51 s** (10.12-11.92) | **9.40 s** (8.84-10.37) | −1.11 s | 19.90 / 11.68 s |
| (b0) dormant, no listing | **3.53 s** (3.28-3.85) | **2.72 s** (2.57-2.90) | −0.81 s | 8.40 / 3.55 s |
| (b1) dormant with listing | **9.66 s** (9.12-10.18) | **3.79 s** (3.50-4.89) | −5.87 s | 7.74 / 2.61 s |

The earlier probes, on the same CPU class but a different sandbox, measured:
- 0.1.784: 11.54 s (a), 3.83 s (b0), 12.38 s (b1);
- the repaired 0.1.785 candidate: 10.05 s (a), 9.78 s (b1).

0.1.790 reads close to the latter, as expected, since no start-path row landed between them (`inferred` from the board; not bisected).

### (b1): when `serving` comes and when the lookup ends

Medians of restarts 2 to 8, ms from process start. `verified by experiment` (`raw/w18.txt`, `raw/lock-timeline.txt`).

| Moment | 0.1.790 | 0.1.793 |
|---|---:|---:|
| Scheduler start done (`deferredStart` committed, lock free) | 4,702 | 3,447 |
| Feed watching | 5,021 | 3,760 |
| **`serving`** | **9,631** | **3,769** |
| Dormant lookup takes the lock ("applying the dormant listing") | 5,211 | 3,946 |
| Feed's start pass delivers its batch, asks for the lock | 6,753 | 5,570 |
| **Dormant lookup ends** (lock freed, `dormant.committed`) | **9,555** | **8,360** |
| Start pass through the scheduler | 9,606 | 8,403 |
| Scan mark written | 9,627 | 8,409 |
| Start pass's wait for the lock | 2,763 | 2,790 |
| Lookup's lock turn, take to free | 4,344 | 4,414 |

- On 0.1.793, `serving` came 135 to 214 ms **before** the lookup took the lock, in 7 of 7 restarts. On 0.1.790 it came 43 to 83 ms after the lookup freed it, also 7 of 7.
- The scan mark still follows the start pass on 0.1.793: 6 ms after it, which is the order 025-52 promised.
- The start pass still waits 2.8 s for the lock. Since 025-52, only requests that plan on the revision wait for it (`afterStartPass`, `src/core/daemon/running.ts` at 0.1.793, `read in source code`).
- The lookup ends 1.2 s earlier only because the scheduler start before it is 1.25 s shorter. The lookup's own lock turn is unchanged (4.3 to 4.4 s), and `trackUntracked` still takes 2.0 s of it.

### Phases, medians of restarts 2 to 8 (ms)

`verified by experiment`, marks from `instrument.py` (`raw/*-marks.txt`, `raw/w18.txt`).

| Phase | 0.1.790 | 0.1.793 |
|---|---:|---:|
| (a) stored closures set | 1,466 | 1,495 |
| (a) **walk of untrusted files** (13 files both) | **4,952** | **5,162** |
| (a) first-lookup misses / files the recheck walks | 212 / 211 | **9 / 8** |
| (a) recheck walk | 838 | **70** |
| (a) misses left after the recheck | 1 | 1 |
| (a) key rows written per start | 422 | 16 |
| (a) start pass after `serving` (no longer before it) | (before: 0) | 362 |
| (b0) `deferredStart` closures restored | 1,207 | 1,011 |
| (b0) `deferredStart` write (0 key rows) | 240 | 207 |
| (b0) start pass after `serving` | (before) | 348 |
| (b1) `deferredStart` closures restored | 1,036 | 1,106 |
| (b1) **`deferredStart` write, one transaction** | **2,311** (2,200-2,531) | **968** (933-1,111) |
| (b1) rows the long-write log counts in it | 48,816 | 78,134 |
| (b1) `dormantLookup` `setEnvironments` | 432 | 422 |
| (b1) `dormantLookup` files keyed | 812 | 903 |
| (b1) `dormantLookup` `trackUntracked` | 1,986 | 2,005 |
| (b1) **first-lookup misses** (`dormant.settled`) | **212** | **9** |
| (b1) recheck walks | 0 | 0 |
| (b1) the lookup's 14 slice commits, summed | 760 | 730 |
| (b1) key rows written per start / offered | 5,436 / 5,462 | 5,436 / 5,462 |

Unchanged phases: `keys.bootstrap` 690 to 780 ms, the environment read 390 to 420 ms, the lookup 170 to 180 ms.

**(b1) recheck walks.** No recheck walk runs on either release. The dormant lookup has none (`dormantLookup`, `bootstrap.ts`), and (b1) runs no baseline before the wake. No `baseline.commit-first` mark appears in any (b1) log. Its misses stay unknown until a wake runs a baseline. `verified by experiment`, read in source code.

## What each row changed

| Row | Effect seen | Evidence |
|---|---|---|
| 025-59 stored packages | **211 of the 212 first-lookup misses gone** on (a) and (b1): 212 down to 9. (a) recheck walk 838 to 70 ms (211 files to 8). (a) key rows written per start 422 to 16. Rows rewritten per (a) start: `test_files` 225 to 22, `test_file_list_walks` 224 to 21, `test_file_own_walks` 203 to 0. After the series the store held 203 `test_file_list_package_views` rows, written at the 0.1.793 (a) series' first restart (it walked the 211) and not rewritten after. | `raw/w18.txt`, `raw/a-b79*-storediff.txt`, `raw/a-b793-rewritten.txt`; verified by experiment |
| 025-62 states upsert | `deferredStart` write on (b1): 2.31 s to 0.97 s (−1.34 s). The probe on a store copy had predicted 2.05 to 0.58 s. On (b0), the first restart after an (a) series clears the 2,731 key rows a keyed daemon left: 3.96 s on 0.1.790, 0.96 s on 0.1.793. The lookup's 14 slice commits barely moved (760 to 730 ms): `refresh` is 15 to 55 ms a slice on both. So `start-writes.md`'s inferred proportional saving there did not appear. | `raw/w18.txt`, `ledger.write-end` lines in the logs; verified by experiment |
| 025-52 serve before the start pass | (b1) `serving` at the watch (3.77 s), before the lookup takes the lock. On (a) and (b0), `serving` comes 0.35 to 0.36 s sooner, since the start pass now runs after it. The scan mark waits for the pass in every series. | `raw/w18.txt` (`loopStarted`, `startPassIn`, `scanMarkWritten`); verified by experiment |

**The 9 misses that remain**:
- 8 files whose lists the recheck walks and then hits;
- `test/checkout/left-under.test.ts`, which has no result at any key, since the full run left it unknown.

None of the 8 has a `test_file_list_package_views` row (`raw/a-b793-rewritten.txt`, `verified by experiment`): `test/evals/bin-imports`, `test/harness/shared/names-no-harness`, `names-no-runner`, `test/lint/replay`, `test/runner-host/remote/provider-boundaries`, `test/runners/pytest/graph/derive-roots`, `search-path`, `test/version-sensitive`.
- `storeClosures` stores packages only where `walkViews` gives a view of the list. Without one it leaves no record (`revision.ts`, `list-packages.ts` at 0.1.793, `read in source code`).
- `restart-profile-after.md` found 8 proven files whose view is undefined because their lists name directory listings (`src/core/`, `test/`, `evals/bin/`). That these are the same 8 is `inferred`, not checked file by file. If so, row 025-58's directory views should turn them into hits too.
- The dormant lookup's 9 misses are taken to be the same 8 plus left-under (`inferred`; the dump names no files).

**The (b1) write counts more rows but takes less time.** The long-write log counts 78,134 rows against 48,816. Under the upsert, each existing state fires the `UPDATE` marker trigger, which writes the marker twice (`start-writes.md`, Q2). REPLACE's delete and insert counted differently (`inferred` from the trigger bodies; the row split was not traced here).

## What remains, by path

- **(a), 9.4 s.**
  - The walk of the same 13 files: 5.0 to 5.2 s, of which about 2.8 s is the cold Vite transform of the first file's graph and about 2 s is `trackUntracked` (`restart-profile-after.md`, not re-split here).
  - Then stored closures (1.5 s), `keys.bootstrap` (0.7 to 0.8 s) and the environment read (0.4 s).
  - The 13 files and their reasons are the same as before: 9 `resolved-target-absent`, 4 `no-writer-walk` (`verified by experiment`, the `why=` field).
  - This is row 025-58's target.
- **(b0), 2.7 s.** `deferredStart` restoring closures (1.0 s) and `keys.bootstrap` (0.7 s).
- **(b1), 3.8 s to `serving`, 8.4 s to the lookup's end.**
  - Before `serving`: `deferredStart` restore (1.1 s) and write (1.0 s), and `keys.bootstrap` (0.7 s).
  - After it, the lookup's turn: `trackUntracked` 2.0 s, files keyed 0.9 s, `setEnvironments` 0.4 s, the slices 0.7 s.

## Method

- **Machine:** boat.dev sandbox `bx_eqatkp6y`, `default` (4 vCPU, 8 GB), BogoMIPS 6290.54 (family 26, model 2), the class of all earlier restart probes.
  - 200 × 4 KiB `dd oflag=dsync` in 0.072 s (`/tmp`) and 0.045 s (`~`).
  - Two earlier starts drew other classes (5100.0 and 8583.85); both were deleted unused.
  - No tmpfs, no eatmydata; only the probe ran.
- **Project:** Squeal at `6dcc3038ae`, as in both earlier probes: a fresh one-commit repository (origin `https://example.invalid/squeal-probe.git`), Node 26.13.0, shipped `squeal.config.json`.
- **Store:** one `squeal run --all --wait` with 0.1.790 (`fullrun.sh`): 2,710 s, 9 known failures, 1 unknown file, 2,731 test files.
- **Builds:** each release's source with `instrument.py` and `instrument-sw.py` applied (`probes/restart-profile-wave18/`). The copies take 0.1.793's moved `loop.start` and feed start. Claude Code bundle built on the sandbox.
- **Order:** `sequence.sh` ran 0.1.790 (a, b0, b1), then 0.1.793 (a, b0, b1). Each path had 8 restarts with `restart.sh`, then 1 restart with store snapshots for `diff-store.sh`.
- **Restart:** as `ensureDaemonProcess` spawns the daemon. Page cache warm. 40 s after `serving`, the daemon stops.
- **Paths (b0) and (b1):** as before. `pools.json` names two `ssh` pools at `.invalid` hosts. (b1) adds the verified-machine `meta` row. No machine was contacted.
- **Order effect, first restarts:**
  - (a) 790 followed the full run's daemon and walked 710 files.
  - (a) 793 followed a 0.1.790 (b1) daemon. It rechecked 211 files and stored their packages.
  - (b0) on both releases followed an (a) series, so it cleared the key rows.
  - (b1) on both followed a (b0) series, which had left the keys null, so its write was 0.22 s.
  - None of these is in a median.

## Open questions

- Whether the 8 remaining recheck files lack a view because of directory listings, so that row 025-58 fixes them. This is `inferred` from `restart-profile-after.md`'s 8 undefined views, not checked per file.
- Why the upsert's (b1) write took 0.97 s here against 0.58 s on `start-writes.md`'s store copy. The daemon's transaction also writes the key rows and runs `sink.refresh`'s reads. The split was not traced here; `instrument-sw.py`'s `stmt` lines are in the logs but were not tabulated.
- `trackUntracked` (2.0 s) is now the largest single piece of the (b1) lookup and of the (a) walk phase. Its git wait was not re-profiled.

## Sources and data

- **Code read at `squeal--v0.1.793`:**
  - `src/core/daemon/daemon.ts` (`#run`, `#markScannedAfter`), `src/core/daemon-loop/index.ts` (`startLoop`, `watching`), `src/core/daemon/running.ts` (`afterStartPass`);
  - `src/core/scheduler/bootstrap.ts` (`storedOf`, `dormantLookup`), `src/core/scheduler/revision.ts` (`storeClosures`), `src/core/store/list-packages.ts`, `src/core/store/repos/states.ts` (`UPSERT_STATE`);
  - `git diff squeal--v0.1.790 squeal--v0.1.793 -- src`.
- **Probes and raw tables:** `probes/restart-profile-wave18/` (README).
- **Daemon logs** of all 54 restarts, with every mark, trace and statement line: [rpw18-logs.tgz](/p/squeal/tasks/65204ed8-620f-4bce-b6a6-23223e55b1ef/files?artifact=dcb875ea-0a7a-44df-b98a-eeea998b9f2e).
- **Sandbox** `bx_eqatkp6y`, 11:15:43 to 12:57:56 UTC: 6,133 s of `default`, about $0.06, inside the plan's included hours. Deleted. The two unused starts were deleted within a minute each.
