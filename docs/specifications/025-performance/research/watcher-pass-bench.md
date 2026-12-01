# Watcher pass benchmark: 0.1.733 vs cand/0.1.735 (rows 025-34 and 025-35)

Worker, 2026-12-01. Benchmark for spec 025 Wave 8 (rows 025-34 and 025-35), comparing the released `squeal--v0.1.733` (`67d80e919e`) against `cand/0.1.735` at two commits:

- **`e3f1a841c4`** (`e3f1a841c4d4a4dac5a43a49239d9218a274b5cc`): initial Wave 8 candidate. Measured in both the Step 6c `wt-3` paired run and the first per-pass CPU probe.
- **`12507db377`** (`12507db377a19f6de90c4f33c596a98adc7cfc7a`): revised candidate after review repairs (`b9bc29c7fe` unifying the nested-repo memo across pass, walks and fallback; `2b486f9aef` carrying the chunk clock across phases). Measured in the second per-pass CPU probe.

Every daemon, probe and benchmark cell ran on fresh boat.dev sandboxes, never on this host. All sandboxes were deleted after fetching results.

## 1. Per-pass CPU, rescan and lost-event: 0.1.733 vs `e3f1a841c4`

Probe repository: this repository archived at `e3f1a841c4` as one commit on `main` (26,658 tracked files in 4,347 directories), `pnpm install --frozen-lockfile`, Node v26.13.0. Both daemons ran their unmodified committed `plugins/claude-code/dist/cli/squeal.mjs` bundles with `count.mjs` preloaded (`node --import`), alternating versions across three rounds (0.1.733 then 0.1.735).

Machine: sandbox `bx_hd44kbj5` (`large`, 8 vCPU, 16 GB). `/proc/cpuinfo`: `AMD EPYC`, CPU family 25, model 160, BogoMIPS `5099.99` (Zen 4c server, about 2.55 GHz base; not Zen 5 desktop family 26 model 68). `CLK_TCK=100`, `fs.inotify.max_user_watches=65536`. Raw outputs: `probes/watcher-pass-bench/out/e3f1a841c4/`.

### Ten asked passes (`squeal status --wait 60000`, 3 alternating runs per version)

All 60 `status --wait` calls exited 0 with `gitSpawns = 110` per 10-pass window (exact 10 passes, no stray idle pass).

| Version (bundle) | Main thread CPU-s/pass, median (range) | Daemon process CPU-s/pass, median (range) | 10-pass wall time, median (range) | `lstat`/pass (async + sync) | git/pass |
|---|---|---|---|---|---|
| `squeal--v0.1.733` | 0.798 (0.785–0.833) | 1.470 (1.459–1.535) | 16.55 s (16.37–17.14) | 31,461 (31,455 + 6) | 11 |
| `cand/0.1.735` (`e3f1a841c4`) | **0.432 (0.397–0.457)** | **0.549 (0.544–0.608)** | **12.48 s (12.07–12.84)** | 31,484 (185 + 31,299) | 11 |
| Delta | **-45.9%** | **-62.7%** | **-24.6%** | +23 (+0.07%) | 0 |

Ranges do not overlap on main-thread CPU, process CPU or wall time. Synchronous `lstatSync` replaced 31,299 of the 31,484 per-pass `lstat` calls.

### New-ignored-directory rescan (`mkdir -p coverage && echo 1 > coverage/x.txt`, 1 window per version)

| Version (bundle) | `existsSync` | Main thread CPU-s | Daemon process CPU-s | Window span | `lstat` (async + sync) | `readdir` | git |
|---|---|---|---|---|---|---|---|
| `squeal--v0.1.733` | 479,222 | 5.37 | 9.78 | 18.48 s | 94,064 (94,062 + 2) | 4,669 | 22 |
| `cand/0.1.735` (`e3f1a841c4`) | **4,571** | **3.51** | **6.85** | **10.39 s** | 94,095 (62,741 + 31,354) | 4,674 | 24 |
| Delta | **-99.0%** | **-34.6%** | **-30.0%** | **-43.8%** | +31 | +5 | +2 |

### Lost-event check (`mmap-write.py` on `docs/vision.md`, `e3f1a841c4`)

**PASS.** Rewrote byte offset 2 (`S` -> `X`) through shared `mmap` (no inotify event), then restored (`X` -> `S`) through shared `mmap` (no inotify event, clean `git status`), asking `squeal status --wait 60000` after each:

- Before: no revision (`none`).
- After mmap edit: revision **1**, `changes` includes `docs/vision.md` (`editRc=0`).
- After mmap restore: revision **2**, `changes` includes `docs/vision.md` (`restoreRc=0`, `git status --porcelain docs/vision.md` empty).

## 2. Per-pass CPU, rescan and lost-event: 0.1.733 vs `12507db377` (revised candidate)

Probe repository: this repository archived at `12507db377` as one commit on `main`, `pnpm install --frozen-lockfile`, Node v26.13.0. Same script, alternating 3 rounds (0.1.733 then 0.1.735).

Machine: sandbox `bx_a4wfc9jt` (`large`, 8 vCPU, 16 GB). `/proc/cpuinfo`: `AMD EPYC`, CPU family 25, model 160, BogoMIPS `5100.00` (same Zen 4c server class as `bx_hd44kbj5`, about 2.55 GHz base). `CLK_TCK=100`, `fs.inotify.max_user_watches=65536`. Raw outputs: `probes/watcher-pass-bench/out/12507db377/`.

### Ten asked passes (`squeal status --wait 60000`, 3 alternating runs per version)

All 60 `status --wait` calls exited 0 with `gitSpawns = 110` per 10-pass window.

| Version (bundle) | Main thread CPU-s/pass, median (range) | Daemon process CPU-s/pass, median (range) | 10-pass wall time, median (range) | `lstat`/pass (async + sync) | git/pass |
|---|---|---|---|---|---|
| `squeal--v0.1.733` | 0.796 (0.753–0.802) | 1.513 (1.481–1.543) | 16.89 s (16.00–17.08) | 31,472 (31,466 + 6) | 11 |
| `cand/0.1.735` (`12507db377`) | **0.397 (0.397–0.421)** | **0.546 (0.529–0.581)** | **12.07 s (12.07–12.12)** | 31,472 (162 + 31,310) | 11 |
| Delta | **-50.1%** | **-63.9%** | **-28.5%** | 0 (exact match) | 0 |

Unifying the nested-repo memo (`b9bc29c7fe`) removed the +23 `lstat`/pass overhead seen on `e3f1a841c4` (async `lstat`/pass fell from 185 to 162, total `lstat`/pass matches `0.1.733` exactly at 31,472), and main-thread CPU per pass fell from 0.432 s to 0.397 s (-50.1% against 0.1.733).

Note on absolute seconds vs `watcher-cpu.md`: `watcher-cpu.md` measured 0.36 -> 0.14 CPU-s/pass (-61%) on Zen 5 desktop (4.3 GHz base, BogoMIPS 8583.87) with count-based 2,048-path chunks; here both probe sandboxes landed on Zen 4c server cores (about 2.55 GHz base, BogoMIPS 5100), and the shipped `StatChunks` checks `performance.now()` around each `lstatSync` (plus `count.mjs` JS wrapper overhead on every synchronous call).

### New-ignored-directory rescan (`mkdir -p coverage && echo 1 > coverage/x.txt`, 1 window per version)

| Version (bundle) | `existsSync` | Main thread CPU-s | Daemon process CPU-s | Window span | `lstat` (async + sync) | `readdir` | git |
|---|---|---|---|---|---|---|---|
| `squeal--v0.1.733` | 479,357 | 4.80 | 8.99 | 18.48 s | 94,097 (94,095 + 2) | 4,671 | 22 |
| `cand/0.1.735` (`12507db377`) | **4,573** | **2.96** | **6.28** | **10.40 s** | 94,097 (62,734 + 31,363) | 4,672 | 22 |
| Delta | **-99.0%** | **-38.3%** | **-30.1%** | **-43.7%** | 0 | +1 | 0 |

### Lost-event check (`mmap-write.py` on `docs/vision.md`, `12507db377`)

**PASS.**

- Before: no revision (`none`).
- After mmap edit: revision **1**, `changes` includes `docs/vision.md` (`editRc=0`).
- After mmap restore: revision **2**, `changes` includes `docs/vision.md` (`restoreRc=0`, `git status --porcelain docs/vision.md` empty).

## 3. Step 6c `wt-3` comparison: 0.1.733 vs `e3f1a841c4`

Ran `bench/boat-run.sh --ref squeal--v0.1.733 --ref origin/cand/0.1.735 --cells wt-3` (3 alternating runs per version; `origin/cand/0.1.735` resolved to `e3f1a841c4` at launch; kept running as instructed when the candidate moved to `12507db377`).

Machine: sandbox `bx_uydz7y9x` (`default`, 4 vCPU, 8 GB). `/proc/cpuinfo`: `AMD EPYC`, CPU family 26, model 68, BogoMIPS `8583.84` (Ryzen 9 9950X class, 4.3 GHz base). Node v24.22.1, Vitest 5.0.3, Vite 8.4.0, coverage-v8 5.0.3, SHA-256 2467 MiB/s.

Committed results: `bench/results/2026-12-01-0.1.733-vs-0.1.735-default-AMD-EPYC/scorecard.md` and `bench/results/TREND.md`.

**Correctness: PASS** across all 6 cells (0 wrong verdicts, 0 missed fail/recovery pushes, 0 false alarms, 0 misaddressed notices, 0 hook calls over 2 s, 0 failed sessions, 0 failed store batches).

### Score deltas (`wt-3`, 3 runs per version)

| Version | Runs | Correct | Score (range) | Score delta | Hooks delta | Commands delta | Verdicts delta | Resources delta | Store delta |
|---|---:|---|---:|---:|---:|---:|---:|---:|---:|
| 0.1.733 | 3 | PASS | 82 (79–84) | | | | | | |
| 0.1.735 (`e3f1a841c4`) | 3 | PASS | 75 (72–80) | -7 noise | +4 | -4 | -10 | +0 | -25 |

### Raw metric deltas (`wt-3`, mean and min–max range)

| Metric | 0.1.733 | 0.1.735 (`e3f1a841c4`) | Delta |
|---|---:|---:|---:|
| Hook before each tool call (median) | 68 ms (65–72) | 76 ms (73–81) | +13% |
| Hook before each tool call (p95) | 130 ms (125–135) | 170 ms (141–189) | +31% |
| Hook after each tool batch (median) | 97 ms (93–103) | 115 ms (110–121) | +18% |
| Hook after each tool batch (p95) | 220 ms (207–231) | 231 ms (190–272) | +5% noise |
| Hook before each tool call (p99) | 174 ms (164–188) | 198 ms (146–249) | +14% noise |
| Hook after each tool batch (p99) | 303 ms (252–382) | 289 ms (232–369) | -5% noise |
| Hook write wait for daemon main thread (max) | 45 ms (20–64) | 87 ms (11–217) | +93% noise |
| Hook writes waiting over 250 ms | 0 | 0 | 0 |
| Hook at session start (max) | 150 ms (101–182) | 137 ms (93–161) | -9% noise |
| `squeal status` (p95) | 318 ms (237–359) | 305 ms (250–359) | -4% noise |
| Break edit until agent told (median) | 1235 ms (1208–1265) | 1273 ms (1242–1297) | +3% noise |
| Edits with verdict within 60 s | 100% | 100% | +0% noise |
| Broad edit (`src/core.ts`) until suite current | 129 s (122–138) | 214 s (186–241) | +66% |
| Idle CPU (busiest daemon + store process) | 0.7% core (0.5–0.9) | 0.6% core (0.4–0.8) | -13% noise |
| CPU per edit (daemons + tests + store process) | 0.5 s (0.4–0.6) | 0.8 s (0.5–1.3) | +65% noise |
| Daemon memory, peak | 424 MiB (385–466) | 395 MiB (388–408) | -7% noise |
| Tree memory per worktree, peak | 712 MiB (692–730) | 750 MiB (695–816) | +5% noise |
| Store process memory, peak | 206 MiB (204–211) | 194 MiB (185–200) | -6% |
| Store writes holding lock over 250 ms | 2.3 (1–3) | 7 (6–8) | +200% |
| Longest logged lock hold (> 250 ms) | 284 ms (268–306) | 499 ms (413–569) | +75% |
| Logged lock holds, total | 0.6 s (0.3–0.8) | 2.6 s (2.1–3.0) | +309% |
| `squeal impact` time | 0.3 s (0.2–0.3) | 0.4 s (0.3–0.6) | +67% noise |
| `squeal impact` memory, peak | 143 MiB (132–150) | 144 MiB (135–149) | +1% noise |

### Notes on the `wt-3` regressions

- Overall score delta is `-7 noise` (below step 6c's 15-point rerun threshold).
- Three non-noise moves went against `0.1.735` (`e3f1a841c4`): `store.longWrites` (2.3 -> 7, Store -25), `session.broad.verdict` (122–138 s -> 186–241 s, Verdicts -10), and hook latencies (`preToolUse` p50 +13%, p95 +31%; `postToolBatch` p50 +18%).
- **Machine steal confounder:** all three `0.1.735` runs saw elevated hypervisor CPU steal (`3.4%`, `1.6%`, `4.0%`, wall 9.0–9.3 min) while all three `0.1.733` runs saw `0.1%`, `0.4%`, `0.1%` (wall 7.5–7.8 min), even though runs alternated (`733-r1`, `735-r1`, `735-r2`, `733-r2`, `733-r3`, `735-r3`). `cmd.runAll` was identical on r1 and r3 (49 s vs 49 s; 46 s vs 47 s). The logged lock holds in `0.1.735` were `#write < #record` (4,603 rows, 300–569 ms, same caller as `0.1.733`'s 251–306 ms holds) plus `reconcileBatch < #pass` (8,005 rows, 265–335 ms) in `735-r1` and `735-r3`.
- Whether the elevated steal and slower `wt-3` broad verdict / lock holds came from `e3f1a841c4` (before `12507db377`'s chunk-clock and memo fixes) or from host-side contention during those three windows is not determined by this run alone.

## 4. Sandboxes, cost and commands

| Sandbox ID | Type | CPU class (BogoMIPS rule) | Used for | Created (UTC) | Deleted (UTC) | Billed time and cost |
|---|---|---|---|---|---|---|
| `bx_uydz7y9x` | `default` (4 vCPU, 8 GB, 1x) | AMD EPYC fam 26 mod 68, BogoMIPS 8583.84 (Ryzen 9 9950X class) | Step 6c `wt-3` x3 (`0.1.733` vs `e3f1a841c4`) | 2026-12-01T21:14:37Z | 2026-12-01T22:09:47Z | ~3,310 s (~$0.0331; `boat usage` is 404 after `boat-run.sh` deletes the sandbox; 2,617 s / $0.0262 measured live at 21:58:15Z) |
| `bx_hd44kbj5` | `large` (8 vCPU, 16 GB, 2x) | AMD EPYC fam 25 mod 160, BogoMIPS 5099.99 (Zen 4c server, ~2.55 GHz) | Per-pass CPU + rescan + mmap (`0.1.733` vs `e3f1a841c4`) | 2026-12-01T21:17:25Z | 2026-12-01T21:32:12Z | 1,773 billed s, **$0.01773** (`boat usage --json`) |
| `bx_a4wfc9jt` | `large` (8 vCPU, 16 GB, 2x) | AMD EPYC fam 25 mod 160, BogoMIPS 5100.00 (Zen 4c server, ~2.55 GHz) | Per-pass CPU + rescan + mmap (`0.1.733` vs `12507db377`) | 2026-12-01T21:43:19Z | 2026-12-01T21:58:06Z | 1,773 billed s, **$0.01773** (`boat usage --json`) |

Total across all three sandboxes: about 6,856 billed machine-seconds, **~$0.0686** (within plan hours). Verified all three absent from `boat list` at `2026-12-01T22:09:56Z`.

### Commands run

```sh
# Job 1: Step 6c wt-3 paired benchmark (hsq job outside task temp dir)
hsq job start wt3-bench --dir /tmp/squeal-bench-job-6288d5a2 -- \
  bench/boat-run.sh --ref squeal--v0.1.733 --ref origin/cand/0.1.735 --cells wt-3

# Job 2a: Per-pass CPU, new-ignored rescan and mmap lost-event (0.1.733 vs e3f1a841c4)
hsq job start watcher-pass-probe --dir /tmp/squeal-bench-job-6288d5a2 -- \
  bash docs/specifications/025-performance/research/probes/watcher-pass-bench/driver.sh

# Job 2b: Per-pass CPU, new-ignored rescan and mmap lost-event (0.1.733 vs 12507db377)
hsq job start watcher-pass-probe-r2 --dir /tmp/squeal-bench-job-6288d5a2 -- \
  bash docs/specifications/025-performance/research/probes/watcher-pass-bench/driver.sh \
  12507db377a19f6de90c4f33c596a98adc7cfc7a 12507db377
```
