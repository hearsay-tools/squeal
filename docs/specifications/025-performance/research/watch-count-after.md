# The Linux watcher before and after 0.1.736 (row 025-40)

Researcher, 2026-12-02. Brief: `tasks/wave-9.md`, "Wave 9c: 025-40". **Before:** the committed `plugins/claude-code` bundle of tag `squeal--v0.1.735` (chokidar 5 on Linux). **After:** the candidate `cand/0.1.736-w9`, first at **`abe5eb0d53`** (rows 025-36 to 025-39), then, at the coordinator's request, the repaired candidate at **`1f190cc1d6`** (review B1 to B3: the start scan yields inside a directory listing; hard-link file watches under linked directories go through `LinkedWatches`). Both are Squeal 0.1.736; each is labelled by its SHA below. The repository measured is this one, `git archive` of `abe5eb0d53` as one commit. Probes: `probes/watch-count-after/` (README there; `out/summary.md` holds every table). Medians of three, ranges in brackets.

**Probe sandbox:** `bx_b964udpu`, large (8 vCPU, 16 GB), AMD family 25 model 160, BogoMIPS 5100.00 (the Zen 4c server class of `watch-count.md`'s `bx_ffcrvgz6`), Linux 6.8.0-117, Node 26.13.0 and 22.19.0, `fs.inotify.max_user_watches` 65,536, `max_user_instances` 128, `max_queued_events` 16,384 as delivered, none changed. **Benchmark sandbox:** `bx_djgc39r3`, default (4 vCPU, 8 GB), "AMD EPYC", section 6.

## The numbers

| Per daemon of this repository (27,096 tracked files, 4,656 directories) | 0.1.735 | 0.1.736 `abe5eb0d53` | 0.1.736 `1f190cc1d6` | Tag |
|---|---|---|---|---|
| Watches (`watches.mjs`) | **31,743**: 27,084 files, 4,656 directories, 3 `node_modules` directories; 1 instance | **4,659**: 4,656 directories, 3 `node_modules` directories; no file; 1 instance | **4,659**, the same | verified by experiment |
| Main-thread CPU to start watching (WCPU `watch`, Node 26.13) | **2,534 ms** (2,267–3,302) | **329 ms** (308–355); 327 (324–335) beside `1f190cc1d6` | **393 ms** (388–427) | verified by experiment |
| the same, the scan's own CPU (0.1.736 only) | – | 294 ms (279–323); 299 (297–306) | 331 ms (329–363) | verified by experiment |
| the same, Node 22.19 | **3,162 ms** (2,918–3,303) | **381 ms** (379–387) | not run | verified by experiment |
| One new exclusion: `update()` main-thread CPU, Node 26.13 | **2,321 ms** (2,092–2,637), n 9 | **5.9 ms** (2–7), n 9 | **6 ms** (2–8), n 9 | verified by experiment |
| the same, Node 22.19 | **3,217 ms** (2,924–3,429), n 3 | **10.4 ms** (4.6–11.7), n 3 | not run | verified by experiment |
| New ignored directory to quiet: main-thread CPU (window), Node 26.13 | 2.69 s (2.62–2.87) | 0.45 s (0.44–0.49) | 0.46 s (0.45–0.49) | verified by experiment |
| the same, Node 22.19 | 3.88 s (3.46–4.04) | 0.55 s (0.50–0.65) | not run | verified by experiment |
| `.gitignore` edit that adds an exclusion, to its revision | 3.0 s (2.9–3.1) | 0.4 s (0.4–0.4) | 0.4 s (0.4–0.4) | verified by experiment |
| **Write through a hard link outside the tree**, to its revision | watch, 0.2–0.3 s (batch 125 ms) | **watch, 0.2 s** (batch 121 ms) | **watch, 0.2 s** (batch 124 ms) | verified by experiment |
| In-place write (control), to its revision | watch, 0.2–0.3 s (batch 130 ms) | watch, 0.2–0.3 s (batch 125 ms) | watch, 0.2 s (batch 126 ms) | verified by experiment |
| Daemon RSS 30 s after the start (q1) | 405 MiB (350–706) | 241 MiB (240–241) | 241 MiB (241–245) | verified by experiment |
| 14 worktrees plus the repository, one daemon each, under 65,536 watches | not run (2 fit, `watch-count.md`) | **14 of 15 fully watched**; the 15th got 13 watches and logged the refused-watch note once | not run | verified by experiment |

"Watch" means a watch batch held the path (the WCPU `kept` line) and the revision's trigger was `watch`. The hard-link write was held by a watch batch in 3 of 3 runs on every bundle: the file watch for hard-linked files (row 025-39) closes the one gap `watch-count.md` found in the directory-only prototype (`fsdir`: pass, 28 to 31 s).

## 1. Watches per daemon

`q1.sh`: a worktree of the repository without the probe area or `node_modules`, three starts per tag. 0.1.735 holds 31,743 watches: every tracked file (27,084) besides every directory, and all 27,084 file watches sit in a directory it also watches. 0.1.736 at both SHAs holds 4,659: the directories only, one inotify instance per daemon, as before. The probe copy with its probe area (`cases.sh`) shows the hard-link watch: 0.1.736 holds 4,686 (`abe5eb0d53`) and 4,695 (`1f190cc1d6`, later, after more probe directories were made), of which exactly one is a file, `docs/probe/h.md`, the one file with two links; every pass's `files` line names it (32 lines per run). 0.1.735 held 31,914 there. Verified by experiment.

## 2. Main-thread CPU to start watching

Measured as `watch-count.md` did: main-thread CPU (`process.threadCpuUsage`) around the backend's first `watch` in `ChangeFeed.start`. 0.1.736's start scan yields every 10 ms (`STAT_CHUNK_MS`), so other work that runs during its yields counts too; `scanCpuMs` sums the scan's own steps alone. For 0.1.736 the two differ by 30 to 60 ms, and wall time is within 1 ms of the CPU: the scan is CPU-bound and is not waiting on the disk. Starts: 0.1.735 2.53 s, `abe5eb0d53` 0.33 s, `1f190cc1d6` 0.39 s, so the start costs 7.7 times less (6.4 times at `1f190cc1d6`). On Node 22.19: 3.16 s against 0.38 s. Verified by experiment.

**`1f190cc1d6` starts 60 ms (20%) slower than `abe5eb0d53`.** In `rep.sh`'s three rounds the two alternated on the same machine: 393 ms (388–427) against 327 ms (324–335), scan alone 331 against 299; the ranges do not overlap. The repair steps through a directory's listing in pieces (`stepListing`) so that a wide directory cannot hold the event loop past the chunk bound; the extra time is that bookkeeping (inferred from the diff `abe5eb0d53..1f190cc1d6` in `dir-backend.ts`, not profiled). The longest single block of the event loop was not measured.

The released 0.1.735 measured here (2.53 s) is below `watch-count.md`'s 0.1.733 (4.02 s) on the same CPU class: 0.1.735 changed chokidar's `.git` check (rows 025-33 to 025-35), and the repository has grown by about 450 files; the two runs do not compare beyond that (inferred).

## 3. One new exclusion

`cases.sh` adds exclusions three ways, three times each: a `.gitignore` line, a new directory that `ig*/` ignores, and a nested repository; all nine `update()` calls that added an exclusion are in the row. 0.1.735 replaces chokidar's watcher: 2.32 s of main thread, and the `.gitignore` edit's own revision waits for it (3.0 s). 0.1.736 changes the watches in place: 6 ms at both SHAs, and the edit reaches its revision in 0.4 s. The window from a new ignored directory until the daemon's main thread is quiet (5 s without a tick, `../watcher-cpu/lib.sh`) costs 2.69 CPU-s against 0.45; what remains is the full pass that follows every watch change (row 011-183). Wall time to quiet, which includes those 5 s: 10.4 s against 7.4 s. On Node 22.19: `update()` 3.22 s against 10 ms, window 3.88 against 0.55 CPU-s. Verified by experiment.

## 4. Every edit case

`cases.sh` ran every case of `watch-count.md` section 3, except the overflow, against `bef` and `aft`. It ran the cases that need no per-tag files against `rep` (the rename and delete cases were skipped). Every case behaves as in 0.1.735, three of three, timings within 0.1 s (`out/summary.md`): in-place write, atomic save, renames and deletes of a file and a directory, a write in a renamed directory, a new directory three levels deep, a later write in it, a checkout of 100 files (100 of 100 by the watch), a write through a symlinked directory, a write and a new file behind a linked directory, and the hard-link write. The `mmap` write and a write in a newly excluded directory still reach a revision only through the 30 s pass (27.7 to 28.9 s), as in 0.1.735. A nested repository's files are never recorded. One case, `gi-include`, shows 1 of 2 paths for every bundle: the `.gitignore` edit is recorded, the re-included `gi*/f.md` is not. The pass had already recorded that file's write made while it was excluded, so re-including it changes nothing (inferred). `watch-count.md`'s runs show the same 1 of 2 for every variant. Verified by experiment.

## 5. The limit: 14 worktrees

`limit.sh aft 14` on `abe5eb0d53`: the probe repository plus 14 worktrees of it, one daemon each, started one after another. The repository's daemon held 4,695 watches, wt1 to wt13 4,674 each, wt14 13: together 65,470 of the 65,536 allowed. So **14 of the 15 daemons were fully watched**. wt14 logged "the system refused a file watch" once and kept running. In-place writes to `docs/probe/w.md`, alternating:

- **wt14:** the 30 s pass found them, 7.4, 20.6 and 20.5 s after the write.
- **wt1:** a watch batch held each write within 0.12 to 0.28 s (`out/limit-aft/wt1-wcpu.txt`). The first reached its revision through the watch in 0.28 s. For the second and third, the 30 s pass ran 0.21 s after the write and recorded the revision first.

This matches `watch-count.md`'s prototype (14 fully watched). The same machine fits 2 daemons of 0.1.735, at 31,743 watches each (`watch-count.md`, not run again). The limit run's start CPU per daemon was 340 to 490 ms while earlier daemons ran their first passes. The script's line for the user's total watches failed: it read 1 watch and 2 instances while 15 daemons ran. It was not debugged, and the per-daemon rows above are the measure. Verified by experiment.

## 6. The benchmark

Step 6c, stage 1: `bench/boat-run.sh --ref squeal--v0.1.735 --ref . --cells @worktrees` from the candidate's tree at `abe5eb0d53` (the benchmark ran before the repair; `1f190cc1d6` was not benchmarked). Cells ref, wt-3 and wt-6, three runs per version, alternated on one default sandbox. Results: `bench/results/2026-12-02-0.1.735-vs-0.1.736-default-AMD-EPYC-2/` (`scorecard.md`). Verified by experiment.

**Correctness: PASS** in all 18 cell runs. Overall 78.

| Cell | 0.1.735 score | 0.1.736 (`abe5eb0d53`) score | Δ | Verdict |
|---|---:|---:|---:|---|
| ref | 89 (84–92) | 85 (84–87) | -4 | noise (ranges overlap) |
| wt-3 | 78 (74–82) | 77 (70–82) | -2 | noise |
| wt-6 | 68 (68–70) | 72 (68–78) | +3 | noise |

No cell moved, and none dropped by 15 points, so stage 2 (every cell) was not run (`bench/README.md`, "Subsets first"). Three raw numbers changed outside their ranges, the rest are marked noise:

- ref, PreToolUse hook, slowest 1%: 123 ms (115–127) to 141 ms (136–148), **+14%, worse**. The p95 and the median beside it are noise (116 to 127 ms, 71 to 72 ms).
- wt-3, `squeal impact`: 0.4 s (0.3–0.4) to 0.5 s (0.4–0.6), **+36%, worse**. This command reads the store with no daemon and no watcher, and wt-6 shows +1% (noise), so a watcher cause is unlikely (inferred).
- wt-6, `squeal status` slowest 5%: 387 ms (343–431) to 313 ms (287–339), **-19%, better**.

Idle CPU, CPU per edit, daemon memory and lock holds are noise in every cell; the daemon memory peak is 3 to 5% lower on 0.1.736 in all three cells, within the ranges. The benchmark's synthetic project has 500 test files, so its daemons hold few watches either way; the watch count and start differences show in sections 1 to 3, not here.

## What came out worse

- **`1f190cc1d6` starts 60 ms slower than `abe5eb0d53`** (393 against 327 ms of main thread, ranges apart). It is still 6.4 times cheaper than 0.1.735.
- **ref's PreToolUse hook, slowest 1%: 123 to 141 ms** (ranges 115–127 and 136–148). The PreToolUse hook does not touch the watcher, and its p95 is noise. A paired `--cells ref` run would show whether this holds.
- **wt-3's `squeal impact`: 0.4 to 0.5 s.** This command runs with no daemon. wt-6 shows no change.

Nothing else measured is worse than 0.1.735. Watches, start, exclusion, RSS and every edit case are equal or better. Every benchmark score change is noise.

## Open questions

1. The longest single event-loop block during 0.1.736's start scan (the repair's purpose) was not measured; only totals were.
2. `1f190cc1d6` on Node 22.19 and in the limit run was not run; the watch count is the same and its start is 60 ms dearer, so neither should move (inferred).
3. The limit script's user-total read failed (section 5); the per-daemon reads are complete.
4. The two benchmark numbers that came out worse (ref's PreToolUse p99, wt-3's `squeal impact`) were seen in one paired run only.

## Sandboxes and cost

| Id | Type | CPU | Used for | Created | Deleted | Cost |
|---|---|---|---|---|---|---|
| `bx_b964udpu` | large (8 vCPU, 16 GB, 2x rate) | AMD family 25 model 160, BogoMIPS 5100.00 (Zen 4c server class) | every probe (sections 1 to 5) | 2026-12-02 07:39:41Z | 2026-12-02 09:22:43Z | 12,362 billed seconds, **$0.12** (`boat usage` just before the delete) |
| `bx_djgc39r3` | default (4 vCPU, 8 GB) | "AMD EPYC" (model hidden; single-thread SHA-256 1,740–1,745 MiB/s; family and BogoMIPS not recorded) | the benchmark (section 6) | 2026-12-02 07:36:07Z | about 10:14:46Z, by `boat-run.sh` | about 9,520 seconds at the default rate, **about $0.10** (inferred from the times: `boat usage` answers 404 once a sandbox is deleted) |

About 4.3 sandbox-hours, about $0.22, inside the plan's included hours. Nothing else was created.

## Sources

- Bundles: `plugins/claude-code` at `squeal--v0.1.735` (`f2951772ac`), `abe5eb0d53` and `1f190cc1d6`; the code behind them: `src/core/watcher/dir-backend.ts`, `change-feed.ts`, `candidates.ts`, `linked-watch.ts`, `backend.ts`.
- Method and earlier numbers: `watch-count.md` (this folder) and its probes `probes/watch-count/`, `probes/watcher-cpu/`.
- Benchmark: `bench/README.md`, `bench/boat-run.sh`; results under `bench/results/` (section 6).
- Probes and outputs: `probes/watch-count-after/`.
