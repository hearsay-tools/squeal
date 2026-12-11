# Restart profile after 0.1.800: a no-change daemon restart, 0.1.793 against 0.1.800

Research for spec 025, 2026-12-11. Repeats `restart-profile-wave18.md` on two releases in one sandbox, on one store filled by 0.1.793:
- 0.1.793 (`squeal--v0.1.793`, `f2ff4f02be`), the last one measured;
- 0.1.800 (`squeal--v0.1.800`, `25a6d996ea`), which holds row 025-65 (0.1.796: a start deletes stored records that name a path whose stat moved with the same bytes) and row 025-58 (stored lists that name a directory listing are proven through a per-worktree table of directory identities).

**Answer.** 0.1.800 serves path (a) about 3 to 4.4 s sooner than 0.1.793:
- 7.9 s against 10.9 s in the sequence;
- 8.8 s against 13.2 s when the two releases alternate restart by restart.

The 13 test files that 0.1.793 walks at every (a) start (5.6 to 6.8 s with `trackUntracked`) are still walked at the second no-change start after the upgrade. From the third start on, none are walked. The first lookup then misses only `test/checkout/left-under.test.ts`, which has no result at any key. The recheck walks no file. So the third start is the steady state. On (b0) and (b1), 0.1.800 changes nothing measurable: −0.24 s and −0.17 s alternated, both inside the ranges. The sequence showed both paths slower (+0.43 s and +0.84 s), but the alternated control puts that on the machine, which got slower over the session. The new start work is small:
- the listing table's read and check: 15 to 24 ms for 245 directories;
- the touch lookup: does not run when nothing is touched, 0 to 1 ms.

What remains on (a) at the steady state is no walk at all. `trackUntracked` takes 2.5 s at every start. It hands 5,177 closure paths to `checkIgnored`, and 5,176 of them do not exist. `git check-ignore` alone takes 1.6 to 2.0 s over them, against 15 ms with `--no-index`, with the same 90 paths ignored. The other large piece is restoring the 2,731 stored closures, 2.2 to 2.6 s.

## Numbers

Spawn to `serving` (`raw/restarts.txt`, `raw/ab-restarts.txt`), `verified by experiment`.

**Sequence.** As in wave 18: each path has 8 restarts, and restarts 2 to 8 are counted (n = 7). The first restart is listed apart, because it follows another path's or release's daemon.

| Path | 0.1.793 median (range) | 0.1.800 median (range) | Change | 0.1.800, restarts 3 to 8 | First restart: 793 / 800 |
|---|---:|---:|---:|---:|---|
| (a) local | **10.91 s** (10.00-12.13) | **7.92 s** (6.76-10.50) | −2.99 s | 7.81 s (6.76-8.32) | 20.95 / 12.90 s |
| (b0) dormant, no listing | **3.18 s** (2.73-3.82) | **3.61 s** (3.32-4.40) | +0.43 s | 3.54 s | 4.35 / 4.62 s |
| (b1) dormant with listing | **4.51 s** (4.07-8.05) | **5.35 s** (4.54-5.60) | +0.84 s | 5.40 s | 3.32 / 3.68 s |

**Interleaved control.** The 0.1.800 series ran 35 to 60 minutes after the 0.1.793 ones, and on (b0) and (b1) the gap spread over phases whose code did not change. So `ab.sh` alternated the releases:
- one restart each, 6 pairs per path;
- each restart from the store snapshot its own release's series left;
- pairs 2 to 6 counted (n = 5). Pair 1 was a warm-up after the rebuild, slow in every phase.

| Path | 0.1.793 median (range) | 0.1.800 median (range) | Change |
|---|---:|---:|---:|
| (a) local | **13.25 s** (12.16-14.05) | **8.83 s** (8.43-9.46) | −4.42 s |
| (b0) dormant, no listing | **3.62 s** (2.83-4.28) | **3.37 s** (3.29-3.85) | −0.24 s |
| (b1) dormant with listing | **4.30 s** (4.01-4.39) | **4.12 s** (3.83-4.29) | −0.17 s |
| (b1) dormant lookup ends (`dormant.committed`) | 9.82 s | 9.51 s | −0.31 s |

The same 0.1.793 (a) start took 13.2 s here against 10.9 s in the sequence, so the machine was slower in that hour. A store restored from a copy is the other difference (`inferred`). Both releases share both conditions.

The earlier probes, on the same CPU class but other sandboxes, measured 0.1.793 at:
- 9.40 s on (a);
- 2.72 s on (b0);
- 3.79 s on (b1).

Absolute times move by 10 to 40 % between sandboxes and hours. Compare releases only within one table.

### (a): walks at each start of 0.1.800

Sequence series `a-b800`, restart 1 following a 0.1.793 (b1) daemon. `verified by experiment` (`raw/w800.txt`, the `why=` and `files=` fields).

| Start | `serving` | Files walked before the lookup (reason) | Walk phase | First-lookup misses / recheck walks | Recheck walk | Listing table at the check |
|---|---:|---|---:|---|---:|---|
| 1 | 12.89 s | 54 (44 `resolved-target-absent`, 10 `no-writer-walk`) | 6,835 ms | 211 / 211 | 963 ms | empty; 245 rows written pending by the walks |
| 2 | 10.48 s | 13 (9 `resolved-target-absent`, 4 `no-writer-walk`) | 5,615 ms | 9 / 8 | 58 ms | 245 pending rows read and recorded |
| 3 to 8 | 6.74 to 8.31 s | **0** | 2,094 to 2,447 ms | **1 / 0** | 0 to 1 ms | 245 rows, 0 moved, 0 written |
| 0.1.793, every start | 10.0 to 12.1 s | 13 (13 `resolved-target-absent`) | 5,104 to 6,241 ms | 9 / 8 | 55 to 119 ms | (no table) |

- **Start 2's 13 files are the same 13 that 0.1.793 walks**: `test/runners/boundaries.test.ts`, 9 files under `test/runners/jest/`, `test/cli/setup/jest.test.ts`, `test/kit/jest.test.ts` and `test/runner-host/remote/jest-remote.test.ts`. Its 8 recheck walks are wave 18's 8, plus `left-under`. `verified by experiment`.
- **Why start 2 still walks them.** `listing-view.ts` gives a directory no start has read no view. The first start records each listed directory pending in `storeClosures` (`name`). "A walk while it is pending publishes no view proof (no own walk, no package view)." Start 2's check reads the 245 pending rows (229 listed directories, 16 components), and its walks then store own walks and package views that carry the directory views. Start 3 proves them. `read in source code` at `squeal--v0.1.800`; the counts are `verified by experiment`.
- **Why start 1 walks 54 files and rechecks 211.** `VIEW_ENCODING` moved from `squeal-walk-view/2` to `/7` (`walk-view.ts`), so no package view or own-walk view that 0.1.793 stored matches one. That is `read in source code`. That this accounts for the 41 extra files and the 211 rechecks is `inferred`.
- 4 of the 13 changed reason at start 2, from `resolved-target-absent` to `no-writer-walk`. Why was not determined: the list-walk rows of those 4 were not traced.
- **Steady-state store writes.** A start rewrites 1 `test_files` row (not identified) and no `test_file_list_walks` row. On 0.1.793 it rewrites 22 and 21 (`raw/a-b8*-storediff.txt`). It writes 0 key rows, against 16 on 0.1.793.

**First-lookup misses on the dormant path.** (b1) misses 1 (`left-under`) on 0.1.800 against 9 on 0.1.793, in 8 of 8 restarts each. The 9 are named in the logs: wave 18's 8 recheck files plus `left-under`. That confirms by experiment what `restart-profile-wave18.md` had inferred.

### The start's new work (0.1.800)

Medians of restarts 2 to 8 of each series, the range over all 21 restarts in brackets, `verified by experiment` (`raw/*-b800-marks.txt`).

| Piece | Cost | What it did |
|---|---:|---|
| Start reconciliation (`WorktreeKeys.reconcile` at start: diff, touch test, listing check, deletion, commit) | 34 to 40 ms (28-48) | 30,440 paths, 0 changes, 0 touched, in all 45 restarts |
| Listing table load (`readListingViews`) | 1 ms (1-2) | 245 rows, 229 listed |
| Directory reads (`check`: `readListing` / `readComponent`) | 16 to 19 ms (13-23) | 245 directories, 0 moved |
| Table write | 0 ms (0-1) | 0 rows; 245 at the second start, ≤ 1 ms |
| Touch lookup (`forgetListsNaming`) | 0 ms (0-1) | 0 paths, so no query runs |
| Late walk of touched lists (`walkTouchedLate`), `unkeyTouched` | 0 ms | nothing touched |

The stat read of the 30,440 paths before the reconciliation is 0.30 to 0.48 s on 0.1.800 (`statCandidates`; the step is not new, but 0.1.793 has no mark that separates it).

### Where the steady (a) start spends its time (0.1.800)

Interleaved series `ab-a-b800`, pairs 2 to 6, ms from process start, `verified by experiment` (`raw/ab-a-b800-marks.txt`, `raw/ab-w800.txt`):

| From → to | ms |
|---|---:|
| Process start → `keys.bootstrap` done (stat read, reconciliation, seed of the listed files) | 0 → 1,307 |
| Environment read | → 1,924 |
| **Stored closures set** for 2,731 files (`baseline.known` → `closures-set`) | 2,079 → 4,660 (**2,581**) |
| **`trackUntracked`**: hash 5,177 paths (365), **`checkIgnored`** (**1,983**), release and rekey of 2,731 files (168) | 4,662 → 7,178 (**2,516**) |
| First lookup | → 7,647 |
| `commitFirst`'s 14 slice writes, 0 key rows (they run because the recheck holds `left-under`) | → 8,352 |
| Scheduler done → watch → `serving` | 8,411 → 8,813 |

**`checkIgnored` over 5,177 paths** (`ignore-probe.sh`, on the steady store, `verified by experiment`, `raw/ignore-probe.txt`):
- The paths are what stored closures name and git does not track. 5,176 do not exist: snapshot files, config lookups such as `.postcssrc.js`, resolution candidates such as `m.ts.ts`. None is under `node_modules`.
- `git check-ignore --stdin` over them: 1,795, 1,674 and 1,633 ms (git 2.43.0, 30,416 tracked files), about 0.33 ms a path.
- 0.1.800's `checkIgnored`: 1,648 to 1,733 ms, of which the per-path symlink probe is 22 to 26 ms (no path lies beyond a link).
- `git check-ignore --no-index --stdin` over the same paths: 15 ms, 3 of 3, with the same 90 paths ignored (`cmp`).
- Two things are `inferred`, not tested:
  - Without the index, a path git tracks and that matches an ignore pattern would be answered "ignored". So `--no-index` answers the same only for paths the index does not hold, which here is all of them.
  - The paths are hashed and checked at every start because the stat cache keeps no absence across processes (`track` takes paths with no `hashOf`; the mark shows `unhashed=5177` at every start).

## What changed, by row

| Row | Effect seen | Evidence |
|---|---|---|
| 025-58 directory views | (a): from the third start, 0 walks before the lookup (13 before), 0 recheck walks (8 before), 1 first-lookup miss (9 before). −3.0 s in the sequence, −4.4 s alternated. (b1): first-lookup misses 9 → 1. Cost: the listing check, 15 to 24 ms a start. Upgrade cost: two starts that walk, 12.9 s and 10.5 s here. | `raw/w800.txt`, `raw/ab-restarts.txt`; verified by experiment |
| 025-65 touched paths | No touch found in 45 restarts, so no deletion ran; the touch test and the lookup cost 0 to 1 ms. Not exercised with a touch here. | `keys.reconcile-diffed touched=0`, `listings.forget-enter paths=0`; verified by experiment |
| Both, on (b0) and (b1) | No change outside the noise when alternated. The sequence's +0.43 s and +0.84 s spread over phases whose code did not change (`deferredStart` restore, `trackUntracked`, files keyed), and the alternated runs do not show them. | `raw/ab-w800.txt`; verified by experiment |

## What remains, by path (0.1.800, steady state)

- **(a), 7.9 s (sequence) / 8.8 s (alternated).**
  - `trackUntracked`: 2.5 s, of which `git check-ignore` over 5,176 absent paths is 2.0 s. `--no-index` answers the same set in 15 ms.
  - Stored closures set for 2,731 files: 2.2 to 2.6 s, CPU-bound (ELU 1.0). Not profiled here.
  - Start of keys and reconciliation: 1.3 s.
  - The environment read: 0.5 s.
  - `commitFirst`'s 14 slices: 0.6 to 0.7 s, written because `left-under` stays in the recheck at every start (`baseline`: `if (lookupOnly && recheck.length > 0) await commitFirst(...)`, `read in source code`).
- **(b0), 3.4 to 3.6 s.** The `deferredStart` closure restore (1.3 s) and the key start (1.2 s), as before.
- **(b1), 4.1 s to `serving`, 9.5 s to the lookup's end.**
  - Before `serving`: the `deferredStart` restore (1.2 s) and write (1.05 s).
  - In the lookup's lock turn: `trackUntracked` 2.2 s, of which the ignore check is 1.8 s; files keyed 1.3 s; `setEnvironments` 0.47 s.
  - The start pass still waits for the lookup's lock: 3.8 s in the sequence, 3.1 s on 0.1.793 (`raw/lock-timeline.txt`).
  - `serving` still comes before the lookup takes the lock, in every (b1) restart of both releases: 16 in the sequence, 12 alternated.

## Method

- **Machine:** boat.dev sandbox `bx_npd8pfv8`, `default` (4 vCPU, 8 GB), BogoMIPS 6290.54 (family 26, model 2), the class of all earlier restart probes.
  - 200 × 4 KiB `dd oflag=dsync`: 0.084 s (`/tmp`) and 0.067 s (`~`).
  - One earlier start drew BogoMIPS 8583.83 and was deleted after 16 s, unused.
  - No tmpfs, no eatmydata; only the probe ran.
- **Project:** Squeal at `6dcc3038ae`, as in all earlier restart probes: a fresh one-commit repository (origin `https://example.invalid/squeal-probe.git`), Node 26.13.0, shipped `squeal.config.json`.
- **Store:** one `squeal run --all --wait` with 0.1.793 (`fullrun.sh`): 2,777 s, exit 3 (known failures; the count was not kept).
- **Builds:** each release's source with `instrument.py` and `instrument-sw.py` applied; both typecheck but for one existing test-file error (`raw/setup.txt`). `instrument-track.py` was added to both before `ab.sh`.
- **Order:**
  - `sequence.sh` ran 0.1.793 (a, b0, b1), then 0.1.800 (a, b0, b1), each path 8 restarts and 1 snapshot restart.
  - Then `ab.sh`: per path, 6 alternated pairs, each from its own release's snapshot.
  - Then `ignore-probe.sh`.
- **Restart:** as `ensureDaemonProcess` spawns the daemon. Page cache warm. The daemon stops 40 s after `serving` (sequence) or 25 s after (alternated).
- **Paths (b0) and (b1):** as in wave 18. `pools.json` names two `ssh` pools at `.invalid` hosts. (b1) adds the verified-machine `meta` row. No machine was contacted.
- **Order effect, first restarts:**
  - (a) 793 followed the full run's daemon and walked 709 files.
  - (a) 800 followed a 0.1.793 (b1) daemon (see the walk table).
  - (b0) on both followed an (a) series, so it cleared the key rows.
  - (b1) on both followed a (b0) series.
  - None of these is in a median.

## Open questions

- Whether `git check-ignore` with the index is slow per path because of the index, the 76 `.gitignore` files outside `node_modules` or the absent paths, and how it scales with the index size. Not determined: only this repository and git 2.43.0 were measured.
- Whether `--no-index` is safe for every path `trackUntracked` can hold, for example a tracked file deleted in the worktree. `inferred` above, not tested.
- What the 2.2 to 2.6 s of stored-closure restoring spends its CPU on. Not profiled here (no CPU profile was taken).
- Why 4 of the 13 files changed reason to `no-writer-walk` at the second 0.1.800 start.
- Row 025-65's deletion path under a real touch. These starts found none.

## Sources and data

- **Code read at `squeal--v0.1.800`:**
  - `src/core/scheduler/listing-view.ts` (`StartListings.check`, `name`, `viewOf`, `forgetStartTouched`), `src/core/scheduler/listing-read.ts`, `src/core/store/listing-views.ts`, `src/core/store/forget-lists.ts`;
  - `src/core/scheduler/walk-view.ts` (`VIEW_ENCODING`), `src/core/scheduler/proven-walks.ts` (`listTrust`, `provenHere`, `namesStartTouched`);
  - `src/core/scheduler/keying.ts` (`reconcile`, `trackUntracked`, `track`), `src/core/scheduler/bootstrap.ts` (`scan`, `baseline`, `walkTouchedLate`, `dormantLookup`, `unkeyTouched`), `src/core/scheduler/revision.ts` (`resolveClosures`, `storeClosures`), `src/core/watcher/git.ts` (`checkIgnored`);
  - `git diff squeal--v0.1.793 squeal--v0.1.800 -- src`.
- **Probes and raw tables:** `probes/restart-profile-0.1.800/` (README).
- **Daemon logs** of all 54 sequence restarts and 36 alternated restarts, with every mark, trace and statement line: [rp800-logs.tgz](/p/squeal/tasks/0ec0e1c9-6424-46f9-a28e-765cbc0064b9/files?artifact=f6222dfb-7f32-488d-8ade-bd3b0c2ceee9).
- **Sandbox cost:**
  - `bx_npd8pfv8`, 17:09:36 to 19:14:15 UTC: 7,479 s of `default`, about $0.075 at $0.036 an hour, inside the plan's included hours. Deleted.
  - `bx_wxr3c26k`, the unused other class: 16 s. Deleted.
