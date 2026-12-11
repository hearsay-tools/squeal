# Restart profile after Wave 15: a no-change daemon restart, 0.1.784 against cand/0.1.785

Research for spec 025, 2026-12-11. Repeats `restart-profile.md` on the release (0.1.784, `squeal--v0.1.784`), the candidate as first built (`0106b5aa8a`) and the candidate after its review repair (`23c64bcb38`, review 0.1.785 B1), all in one sandbox on one store.

**Answer in one line:** the candidate starts 1.5 s faster on (a), 0.7 s on (b0) and 2.6 s on (b1). The triple closure assembly is mostly gone. The walk at every start drops from 53 files to 13, but its phase only drops from 5.7 to 4.7 s. Of what is left, 2.7 to 3.2 s is Vite transforming the first walked file's 1,411-path graph, and 1.9 to 2.3 s is `trackUntracked`; the other 12 files take 0.15 s together. The unchanged key-row writes are gone on (a) and (b0) but not on (b1). The `deferredStart` write stays, 2.2 to 2.3 s.

## Numbers

Start to `serving`, restarts 2 to 8 of each series (n = 7). The first restart of each series is listed apart: it follows another path's or build's daemon, and on (a) it is the one that records the lists (025-49).

| Path | 0.1.784 median (range) | `0106b5aa8a` | `23c64bcb38` (repaired) | First restart: 784 / 0106 / 23c6 |
|---|---:|---:|---:|---|
| (a) local | **11.54 s** (11.01-11.87) | 10.26 s (9.82-10.88) | **10.05 s** (9.80-10.24) | 18.90 / 12.09 / 11.58 s |
| (b0) dormant, no listing | **3.83 s** (3.33-3.97) | 3.10 s (2.89-3.26) | not run | 7.09 / 5.93 s |
| (b1) dormant with listing | **12.38 s** (11.99-14.30) | 9.48 s (9.16-10.05) | **9.78 s** (9.23-10.16) | 11.32 / 7.87 / 10.52 s |

The 2026-12-10 probe measured 0.1.783 at 11.37 s (a), 4.20 s (b0) and 12.05 s (b1) on the same CPU class. 0.1.784 reads the same here, so the two files compare.

The first restarts, `verified by experiment`:
- (a) 0.1.784: 710 files walked, after the full-run daemon. (a) on both candidates: 53 walked, after a 0.1.784 (b1) or 0106 (b1) daemon. That first walk records the own-walk lists; restarts 2 to 8 walk 13.
- (b0): one 3.0 to 3.2 s write of 2,731 key rows. The keys a keyed daemon left are cleared, on both builds.
- (b1) 784 and 0106: these follow a (b0) series, which left the keys null, so `deferredStart` has nothing to clear (0.23 to 0.25 s write). (b1) 23c6 follows an (a) series: its write took 2.9 s.

### Phases, medians of restarts 2 to 8 (ms)

`verified by experiment`, marks from `instrument.py` (`raw/*-marks.txt`).

| Phase | 784 | 0106 | 23c6 |
|---|---:|---:|---:|
| (a) stored closures set (`setClosure` > `#assemble`) | 1,875 | 1,501 | 1,401 |
| (a) **walk of untrusted files** | **5,669** (53 files) | **4,894** (13) | **4,733** (13) |
| (a) walk of recheck misses (211) | 768 | 779 | 818 |
| (a) key rows written per start / offered | 2,942 / 2,942 | 422 / 2,942 | 422 / 2,942 |
| (b0) `deferredStart` closures restored | 1,531 | 1,010 | not run |
| (b0) `deferredStart` write | 257 (2,731 key rows) | 204 (0 key rows) | not run |
| (b1) `deferredStart` closures restored (first assembly) | 1,471 | 1,023 | 1,067 |
| (b1) **`deferredStart` write, one transaction** | **2,240** | **2,180** | **2,321** |
| (b1) `dormantLookup` `setEnvironments` (second assembly) | 1,676 | 420 | 410 |
| (b1) `dormantLookup` files keyed (third assembly) | 2,052 | 816 | 838 |
| (b1) `dormantLookup` `trackUntracked` | 2,045 | 2,012 | 1,992 |
| (b1) key rows written per start / offered | 5,462 / 5,462 | 5,436 / 5,462 | 5,436 / 5,462 |

Unchanged phases: `keys.bootstrap` 660 to 750 ms, the environment read 370 to 400 ms, the lookup 170 ms, and the watcher start before `loop.start` returns 650 ms.

### The three costs the wave targeted

| Cost | Gone? | Evidence |
|---|---|---|
| Walk of the same 53 files at every (a) start (025-49) | **Partly.** 13 of the 53 are still walked at every start; the phase is 4.7 s, not 0 | `baseline.closures-set unresolved=13` in every restart 2 to 8; `raw/a-walk-split.txt` |
| Three closure assemblies on (b1) (025-50) | **Mostly.** Passes two and three are 0.4 and 0.8 s instead of 1.7 and 2.1 s. The first pass is 1.0 to 1.5 s instead of 1.5 to 1.9 s | phase table |
| Unchanged key-row writes (025-51) | **On (a) and (b0) yes; on (b1) no.** (a) 2,942 to 422 rows; (b0) 2,731 to 0. (b1) 5,462 to 5,436: `deferredStart` still sets every key to null and the listing sets it back, so each row has changed when it is written | `keyRowsWritten=` per `Ledger.#write` |
| `deferredStart` write (kept by 025-51) | **Stays**, 2.18 to 2.32 s (refresh 2.1 s of it) | `refresh=` lap |

### Rows that differ after one restart

`verified by experiment`, `diff-store.sh` (`raw/*-storediff.txt`).

| Path | 784 | 0106 | 23c6 |
|---|---|---|---|
| (a) | `test_files` 264, `test_file_list_walks` 264, `checkpoints` +1, `meta` 9 | `test_files` 225, `list_walks` 224, `test_file_own_walks` 203, `checkpoints` +1, `meta` 9 | as 0106, plus `results` 1,799 (`last_used_at` only) |
| (b0) | `meta` 8 | `meta` 7 | not run |
| (b1) | `meta` 8, `results` 1,485 | `meta` 8, `results` 1,054 | `meta` 8 |

The `results` rows differ only in `last_used_at`; `recorded_at` is unchanged in all of them (checked on (a) 23c6). The touch appears in some restarts and not in others. That suggests a time-based refresh, not a per-start write (`inferred`).

## The walk that remains, split

`verified by experiment`. The repaired build with per-call marks (`instrument-walk.py`), 4 restarts plus 1 with `--cpu-prof` (`raw/a-walk-split.txt`, `raw/a-walk-prof.txt`):

| Part of the (a) walk phase | Restarts 2-4 (ms) | Profiled restart (ms) | What it is |
|---|---:|---:|---|
| First closure call: `test/cli/setup/jest.test.ts`, 1,411 paths | 2,696-2,786 | 2,857 | Vitest child busy 2,822 of 2,857 ms. Vite transforms the file's graph (`ssrTransformScript` 568, `jsonParseAst` 591 self, `transformSync` 194), plus Squeal's walk in the child (`walk`, `moduleSpecifiers` 275). The daemon is idle (7 ms busy). |
| The other 12 calls | 138-147 | 177 | 3 to 41 ms each: their modules are already transformed |
| `keys.trackUntracked` | 1,932-1,972 | 1,949 | Daemon busy 367 ms, idle 1,583 ms: waits on spawned git (`spawn`, `readCleanIndexHashes`, `lstat` in the profile) |
| `storeClosures` | 12-15 | 16 | |
| **Phase** | **4,782-4,875** | **4,999** | |

**Not runner start.** The Vitest child started 1.04 s into the daemon, before the environment read (0.38 s), so it was up before the walk began; the 2.7 to 2.9 s of the first call come after that. It goes to transforming the modules of the first file walked; the later files reuse them.

**What that means for 53 against 13 files** (`inferred`): the walk phase is about one cold transform of the union of the walked files' graphs, plus one `trackUntracked`. It is not a per-file cost. The 40 files the candidate no longer walks share their modules with the 13 it still walks, so dropping them saved 0.8 to 0.9 s, not 40/53 of the phase.
- Proving the 13 too would remove the cold transform, about 2.8 s.
- Removing 12 of the 13 would save almost nothing.
- `trackUntracked` (1.9 to 2.3 s) runs at the first walk of a start. At the recheck walk right after, it takes 0 ms. With no first walk, the 2 s may move to the recheck walk rather than vanish. Not measured.
- The (b1) `dormantLookup` `trackUntracked` is the same 2.0 s.

## Why the 13 files are still walked

`verified by experiment` (`raw/a-own-why.txt`; identical in all 4 restarts):

- Every one of the 13 is unproven by `listTrust`: 9 `resolved-target-absent` and 4 `no-writer-walk`. The own-walk record never rescues them: `provenHere` answers `no-record` for all 13.
- There is no record because the start walk does not write one. `ownWalksOf` drops all 13 with **`view-undefined-before`**: the view of the stored list could not be made before the walk.
- The view is undefined because each list names a directory listing path that the stat cache has not listed then (`walkViews`: "A listing path the cache has not listed"). It is `test/fixtures/jest/jest-29/` for 12 files and `src/core/code/` for `test/runners/boundaries.test.ts`.
- None was `view-mismatch`, `key-mismatch` or runtime-selected.

Eight more files have the same undefined view (listings such as `src/core/`, `test/`, `evals/bin/`). Their lists name no absent path, so `listTrust` proves them without an own-walk record and they are not walked. So the rule catches exactly the files with both an absent path and a directory listing in their list.

## Method

- **Machine:** boat.dev sandbox `bx_xc6h68qf`, `default` (4 vCPU, 8 GB), AMD EPYC, BogoMIPS 6290.54: the class of the 2026-12-10 probe. Its disk syncs were slower: 200 4 KiB `dd oflag=dsync` writes in 0.89 s (4.5 ms each, against 1.42). No tmpfs, no eatmydata; only the probe ran.
- **Project:** Squeal at `6dcc3038ae`, as in the first probe: a fresh one-commit repository (origin `https://example.invalid/squeal-probe.git`), Node 26.13.0, shipped `squeal.config.json`.
- **Store:** one `squeal run --all --wait` with 0.1.784 (`fullrun.sh`): 2,791 s, 9 known failures, 1 unknown file, 24,489 checks, 118 MB, as on 2026-12-10.
- **Builds:** each build's source with `instrument.py` applied (copied from `../restart-profile/`; the ledger anchor takes either of 0.1.784's or 025-51's key-row write, and the mark counts rows written). Claude Code bundle built on the sandbox.
- **Order:** `sequence.sh` ran 0.1.784 (a, b0, b1), then 0106 (a, b0, b1). `sequence-repair.sh` ran 23c6 (a, b1), and `sequence-walk.sh` ran 23c6 with `instrument-walk.py` (a). Each path had 8 restarts with `restart.sh`, then 1 restart with store snapshots for `diff-store.sh`.
- **Restart:** as `ensureDaemonProcess` spawns the daemon. Page cache warm. 40 s after `serving`, the daemon stops.
- **Paths (b0) and (b1):** `pools.json` with two `ssh` pools at `.invalid` hosts. (b1) adds the `remote-key` verified-machine `meta` row (`verified-machine.ts`). No machine was contacted.
- **Order effect:** the 0106 and 23c6 series ran on a store their own earlier series had keyed or walked, so each first restart differs (see above). Restarts 2 to 8 are steady within each series.
- **Possible disturbances:**
  - Two input copies to the sandbox overlapped restarts: the 23c6 (a) first restart, and the 23c6 (b1) snapshot restart. Neither is in a median.
  - The `-snap` restarts copy the store before starting; they are only for the row diffs.

## Open questions

- Whether `trackUntracked`'s 2 s moves to the recheck walk, or goes, when no file is walked first (`inferred` above, not measured).
- What git work `trackUntracked` waits on for 1.6 s at the first walk of every start, on (a) and (b1) alike.
- Whether 23c6 (b0) differs from 0106 (b0). It was not run: the repair touches only the walk view, which (b0) does not walk.

## Benchmark (step 6c)

`bench/boat-run.sh --ref squeal--v0.1.784 --ref origin/cand/0.1.785 --cells @quick`, run on sandbox `bx_e98mpq73` (AMD EPYC, 2026-12-11). The branch was at `0106b5aa8a` when the run took its copy of the plugin; the repair was pushed later. Results: `bench/results/2026-12-11-0.1.784-vs-0.1.785-default-AMD-EPYC/`.

- **Correctness:** PASS.
- **`ref`:** 93 (92-94) on both versions, noise.
- **`wt-3`:** 85 (82-87) on 0.1.784, 83 (82-87) on 0.1.785, -2, noise.
- **Raw numbers:** no unmarked move; hook p95 85 to 124 ms on both.

The cells do not restart a daemon on a large store, so they could not show this wave's start-time change.

## Sources and data

- **Code read:**
  - at `23c64bcb38`: `src/core/scheduler/revision.ts` (`resolveClosures`), `src/core/scheduler/walk-view.ts` (`walkViews`, `ownWalksOf`), `src/core/scheduler/proven-walks.ts` (`listTrust`, `provenHere`, `unprovenBy`);
  - at `0106b5aa8a`: `src/core/scheduler/ledger.ts` (`changedRows`).
- **Probes and raw tables:** `probes/restart-profile-after/` (README).
- **Task artifacts:**
  - [rpa-logs.tgz](/p/squeal/tasks/ea5923a9-0a0a-4ba4-bb44-50473a9c82f9/files?artifact=eba0233b-9e75-4d9e-9359-dd88f7a0b87c): every restart's daemon log with all marks;
  - [rpa-prof.tgz](/p/squeal/tasks/ea5923a9-0a0a-4ba4-bb44-50473a9c82f9/files?artifact=f4ec1fac-a3ed-431b-86df-9b058c6ba127): the profiled restart's 4 CPU profiles (daemon main, 2 daemon workers, Vitest child).
- **Sandboxes, both deleted:**
  - `bx_xc6h68qf` (restart probe), 04:10 to 06:19 UTC: 7,751 s, $0.078;
  - `bx_e98mpq73` (benchmark), 04:07 to 05:27 UTC: 4,782 s billed, $0.048.
  - Total $0.13, inside the plan's included hours.
