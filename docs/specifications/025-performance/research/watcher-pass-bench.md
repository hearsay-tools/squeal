# Watcher pass benchmark: 0.1.733 vs cand/0.1.735 (rows 025-34 and 025-35)

Worker, 2026-12-01. Benchmark for spec 025 Wave 8 (rows 025-34 and 025-35), comparing the released `squeal--v0.1.733` (`67d80e919e`) against `cand/0.1.735` at two commits:

- **`e3f1a841c4`** (`e3f1a841c4d4a4dac5a43a49239d9218a274b5cc`): initial Wave 8 candidate. Measured in the first Step 6c `wt-3` pair and the first per-pass CPU probe.
- **`12507db377`** (`12507db377a19f6de90c4f33c596a98adc7cfc7a`): revised candidate after review repairs (`b9bc29c7fe` unifying the nested-repo memo across pass, walks and fallback; `2b486f9aef` carrying the chunk clock across phases). Measured in the second per-pass CPU probe and the second Step 6c `wt-3` pair.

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

### Notes on Pair 1 (`e3f1a841c4`)

- Overall score delta is `-7 noise` (below step 6c's 15-point rerun threshold).
- Three non-noise moves went against `0.1.735` (`e3f1a841c4`): `store.longWrites` (2.3 -> 7, Store -25), `session.broad.verdict` (122–138 s -> 186–241 s, Verdicts -10), and hook latencies (`preToolUse` p50 +13%, p95 +31%; `postToolBatch` p50 +18%).
- See Section 5 for the broad-edit comparison with Pair 2 (`12507db377`), which resolves this slowdown.

## 4. Step 6c `wt-3` comparison (Pair 2): 0.1.733 vs `12507db377`

Ran `bench/boat-run.sh --ref squeal--v0.1.733 --ref origin/cand/0.1.735 --cells wt-3` with `origin/cand/0.1.735` at `12507db377` (3 alternating runs per version, fresh sandbox).

Machine: sandbox `bx_e5upy5w9` (`default`, 4 vCPU, 8 GB). `/proc/cpuinfo`: `AMD EPYC`, CPU family 26, model 2, BogoMIPS `6290.54` (Zen 5 server, about 3.15 GHz base). Node v24.22.1, Vitest 5.0.3, Vite 8.4.0, coverage-v8 5.0.3, SHA-256 2009 MiB/s.

Committed results: `bench/results/2026-12-01-0.1.733-vs-0.1.735-default-AMD-EPYC-2/scorecard.md` and `bench/results/TREND.md`.

**Correctness: PASS** across all 6 cells (0 wrong verdicts, 0 missed fail/recovery pushes, 0 false alarms, 0 misaddressed notices, 0 hook calls over 2 s, 0 failed sessions, 0 failed store batches).

### Score deltas (`wt-3` Pair 2, 3 runs per version)

| Version | Runs | Correct | Score (range) | Score delta | Hooks delta | Commands delta | Verdicts delta | Resources delta | Store delta |
|---|---:|---|---:|---:|---:|---:|---:|---:|---:|
| 0.1.733 | 3 | PASS | 82 (82–82) | | | | | | |
| 0.1.735 (`12507db377`) | 3 | PASS | 82 (82–82) | +0 noise | +0 | +0 | +0 | +0 | +0 |

### Raw metric deltas (`wt-3` Pair 2, mean and min–max range)

| Metric | 0.1.733 | 0.1.735 (`12507db377`) | Delta |
|---|---:|---:|---:|
| Hook before each tool call (median) | 54 ms (52–55) | 55 ms (53–59) | +2% noise |
| Hook before each tool call (p95) | 100 ms (87–108) | 96 ms (90–100) | -4% noise |
| Hook after each tool batch (median) | 75 ms (73–78) | 76 ms (71–80) | +2% noise |
| Hook after each tool batch (p95) | 121 ms (106–130) | 126 ms (122–133) | +4% noise |
| Hook before each tool call (p99) | 118 ms (99–140) | 144 ms (124–171) | +22% noise |
| Hook after each tool batch (p99) | 153 ms (131–184) | 170 ms (136–208) | +10% noise |
| Hook write wait for daemon main thread (max) | 26 ms (8–62) | 11 ms (9–15) | -58% noise |
| Hook writes waiting over 250 ms | 0 | 0 | 0 |
| Hook at session start (max) | 116 ms (114–119) | 119 ms (111–127) | +3% noise |
| `squeal status` (p95) | 196 ms (144–228) | 177 ms (157–195) | -10% noise |
| Break edit until agent told (median) | 1168 ms (1160–1177) | 1179 ms (1163–1194) | +1% noise |
| Edits with verdict within 60 s | 100% | 100% | +0% noise |
| Broad edit (`src/core.ts`) until suite current | 114 s (109–116) | 124 s (116–135) | +9% noise |
| Idle CPU (busiest daemon + store process) | 0.5% core (0.4–0.5) | 0.4% core (0.3–0.5) | -14% noise |
| CPU per edit (daemons + tests + store process) | 0.3 s (0.3–0.3) | 0.3 s (0.3–0.4) | +7% noise |
| Daemon memory, peak | 422 MiB (402–443) | 411 MiB (388–423) | -3% noise |
| Tree memory per worktree, peak | 732 MiB (715–760) | 707 MiB (678–735) | -3% noise |
| Store process memory, peak | 199 MiB (197–200) | 202 MiB (197–208) | +1% noise |
| Store writes holding lock over 250 ms | 4.3 (4–5) | 4.7 (4–5) | +8% noise |
| Longest logged lock hold (> 250 ms) | 300 ms (294–304) | 298 ms (269–345) | -1% noise |
| Logged lock holds, total | 1.2 s (1.1–1.4) | 1.3 s (1.1–1.5) | +6% noise |
| `squeal impact` time | 0.2 s (0.2–0.3) | 0.3 s (0.3–0.3) | +12% |
| `squeal impact` memory, peak | 135 MiB (133–136) | 127 MiB (124–131) | -5% |

## 5. Broad-edit (`src/core.ts`) comparison across both `wt-3` pairs

**Verdict: machine noise (hypervisor CPU steal on `bx_uydz7y9x`, 1.59%–4.03% on all three `0.1.735` cells vs 0.12%–0.44% on `0.1.733`), not the candidate code.** On the quiet Pair 2 sandbox (`bx_e5upy5w9`, 0.00%–0.01% steal across all 6 cells), `12507db377` matches `0.1.733` at 82 vs 82 (+0 in every area), `7.0–7.1 min` cell wall time on all 6 runs, `session.broad.verdict` 114 s vs 124 s (overlapping at 116 s), `store.longWrites` 4.3 vs 4.7 (noise, 0 `reconcileBatch` holds), and hook medians +2% noise.

### What the benchmark logs do and do not record

- **Reconciliation passes and watch batches:** production daemons do not log individual reconciliation passes or watch batches (no pass count, batch count, or per-pass duration is logged). The only pass-side evidence in the daemon logs is: (a) time from the broad edit to `promotion: 0 test files for ... 500 selected, capped: yes, catch-up woken: yes` (which fires once the watcher pass/batch delivers `src/core.ts`), and (b) `long write: ... reconcileBatch < #pass; 8005 rows written` when a pass's SQLite write exceeds `LONG_WRITE_MS` (250 ms).
- **Test runs relative to the edit:** individual Vitest process start/end lines are not logged. The daemon logs record when a worktree's first broad-edit tier starts (`promotion` with 0 s pool wait for the first worktree, or `the pool granted the vitest lane's tier after N s of waiting for CPU` for queued worktrees), when each 200-file batch finishes writing if its lock hold exceeded 250 ms (`#write < #record; 4603 rows written`), and `session-wt*.jsonl` records the exact edit and `settled` timestamps (completion of the final 100-file batch).

### Per-run summary across both pairs (in execution order)

| Pair / Cell | Steal | Cell wall | `store.process.busy` | Broad `promo` after edit (wt0/wt1/wt2) | First tier start after edit (wt0/wt1/wt2) | Broad verdict s (wt0/wt1/wt2; max) | `#write < #record` holds (4,603 rows) | `reconcileBatch < #pass` holds (8,005 rows) |
|---|---:|---:|---:|---|---|---|---|---|
| **P1** `0.1.733-r1` | 0.12% | 7.6 min | 5.8 s | +1.7 / +0.6 / +1.7 s | +9.7 / +0.6 / +3.8 s | 138.3 / 100.7 / 124.2 (**138.3**) | 3 (260, 276, 306 ms) | 0 |
| **P1** `0.1.735-r1` | **3.42%** | 9.3 min | 7.4 s | +2.1 / +1.9 / +2.1 s | +30.9 / +1.9 / +20.6 s | 240.7 / 166.2 / 231.4 (**240.7**) | 6 (300, 307, 340, 344, 504, 569 ms) | 2 (265, 335 ms) |
| **P1** `0.1.735-r2` | **1.59%** | 9.0 min | 6.8 s | +1.8 / +0.6 / +1.7 s | +19.8 / +0.6 / +11.8 s | 174.3 / 126.8 / 185.6 (**185.6**) | 6 (267, 312, 326, 380, 384, 413 ms) | 0 |
| **P1** `0.1.733-r2` | 0.44% | 7.8 min | 6.2 s | +0.6 / +0.5 / +0.6 s | +11.2 / +0.5 / +7.3 s | 115.0 / 86.4 / 122.1 (**122.1**) | 3 (251, 255, 279 ms) | 0 |
| **P1** `0.1.733-r3` | 0.15% | 7.5 min | 5.2 s | +0.6 / +0.6 / +1.7 s | +9.5 / +0.6 / +27.7 s | 95.9 / 71.6 / 127.7 (**127.7**) | 1 (268 ms) | 0 |
| **P1** `0.1.735-r3` | **4.03%** | 9.1 min | 8.2 s | +2.0 / +1.2 / +2.0 s | +2.0 / +26.0 / +18.2 s | 153.2 / 209.6 / 214.5 (**214.5**) | 6 (298, 343, 388, 395, 436, 515 ms) | 1 (334 ms) |
| **P2** `0.1.733-r1` | 0.01% | 7.1 min | 5.0 s | +1.7 / +0.6 / +1.7 s | +9.7 / +0.6 / +21.7 s | 109.1 / 63.2 / 116.4 (**116.4**) | 4 (254, 270, 291, 304 ms) | 0 |
| **P2** `0.1.735-r1` | 0.01% | 7.1 min | 4.1 s | +1.7 / +0.5 / +0.7 s | +15.9 / +0.5 / +0.7 s | 135.2 / 92.3 / 109.7 (**135.2**) | 5 (258, 264, 301, 313, 345 ms) | 0 |
| **P2** `0.1.735-r2` | 0.00% | 7.1 min | 4.0 s | +1.6 / +0.5 / +1.6 s | +11.6 / +0.5 / +21.7 s | 111.0 / 63.0 / 116.1 (**116.1**) | 5 (250, 252, 256, 258, 269 ms) | 0 |
| **P2** `0.1.733-r2` | 0.00% | 7.1 min | 4.1 s | +0.5 / +0.6 / +0.7 s | +11.2 / +0.6 / +21.3 s | 110.0 / 62.2 / 116.3 (**116.3**) | 5 (257, 260, 280, 289, 303 ms) | 0 |
| **P2** `0.1.733-r3` | 0.00% | 7.0 min | 3.8 s | +1.6 / +0.5 / +1.7 s | +7.7 / +0.5 / +15.7 s | 85.4 / 61.0 / 108.9 (**108.9**) | 4 (261, 275, 280, 294 ms) | 0 |
| **P2** `0.1.735-r3` | 0.00% | 7.1 min | 3.9 s | +1.7 / +0.5 / +1.7 s | +15.9 / +0.5 / +25.7 s | 97.1 / 63.1 / 121.4 (**121.4**) | 4 (251, 257, 276, 281 ms) | 0 |

### Logged lock-hold details and why Pair 1 slowed down

- **Every logged lock hold in both pairs was one of two callers:** `#write < #record` (always 4,603 rows written, completing a 200-file Vitest batch during the broad edit) or `reconcileBatch < #pass` (always 8,005 rows written, at `+0.4 s` to `+0.5 s` after the broad edit in Pair 1 `735-r1` wt1/wt2 and `735-r3` wt2 only; 0 occurrences in Pair 2).
- **Batch timing (first to last test batch):** in Pair 2 (0.00%–0.01% steal), the two 200-file `#write < #record` completions landed at `+50.6–71.9 s` (batch 1) and `+74.7–113.4 s` (batch 2) after the edit on both versions, and immediate-start worktrees (`wt1`) settled in `61.0–63.2 s` (`0.1.733`) vs `63.0–92.3 s` (`0.1.735`). In Pair 1, on the three `0.1.735` cells where hypervisor steal spiked (`1.59%`, `3.42%`, `4.03%`), batch 1 slipped to `+82.0–118.2 s` and batch 2 to `+146.8–201.3 s` (compared with `+46.6–63.0 s` and `+99.2–113.9 s` on Pair 1's `0.1.733` cells at `0.12%–0.44%` steal).
- **Unchanged code slowed by the same factor in Pair 1:** the separate `code.sqlite` store process (untouched by Wave 8) spent `7.4, 6.8, 8.2 s` busy during Pair 1's `0.1.735` runs vs `5.8, 6.2, 5.2 s` on `0.1.733` (+30%), and `#write < #record` (untouched by Wave 8) stretched from `251–306 ms` to `267–569 ms`. On Pair 2 (0.00%–0.01% steal), both returned to parity (`4.1, 4.0, 3.9 s` vs `5.0, 4.1, 3.8 s`; `250–345 ms` vs `254–304 ms`).
- **Watcher delivery time was unchanged in both pairs:** `promotion: ... 500 selected` fired `+0.5–1.7 s` after edit on both versions in Pair 2 (`+0.5–1.7 s` on `0.1.733`, `+0.5–1.7 s` on `0.1.735`), and `+0.5–2.1 s` in Pair 1.
- Note on the two candidate SHAs: Pair 1 ran `e3f1a841c4` and Pair 2 ran `12507db377`; while Pair 1's 10x–30x steal jump explains the slowdown across untouched subsystems (`code.sqlite`, `#write < #record`, Vitest batch wall time), the final candidate `12507db377` itself showed zero regression on `bx_e5upy5w9`.

## 6. Sandboxes, cost and commands

| Sandbox ID | Type | CPU class (BogoMIPS rule) | Used for | Created (UTC) | Deleted (UTC) | Billed time and cost |
|---|---|---|---|---|---|---|
| `bx_uydz7y9x` | `default` (4 vCPU, 8 GB, 1x) | AMD EPYC fam 26 mod 68, BogoMIPS 8583.84 (Ryzen 9 9950X class) | Step 6c `wt-3` x3 Pair 1 (`0.1.733` vs `e3f1a841c4`) | 2026-12-01T21:14:37Z | 2026-12-01T22:09:47Z | ~3,310 s (~$0.0331; live `boat usage` was 2,617 s / $0.0262 at 21:58:15Z) |
| `bx_hd44kbj5` | `large` (8 vCPU, 16 GB, 2x) | AMD EPYC fam 25 mod 160, BogoMIPS 5099.99 (Zen 4c server, ~2.55 GHz) | Per-pass CPU + rescan + mmap (`0.1.733` vs `e3f1a841c4`) | 2026-12-01T21:17:25Z | 2026-12-01T21:32:12Z | 1,773 billed s, **$0.01773** (`boat usage --json`) |
| `bx_a4wfc9jt` | `large` (8 vCPU, 16 GB, 2x) | AMD EPYC fam 25 mod 160, BogoMIPS 5100.00 (Zen 4c server, ~2.55 GHz) | Per-pass CPU + rescan + mmap (`0.1.733` vs `12507db377`) | 2026-12-01T21:43:19Z | 2026-12-01T21:58:06Z | 1,773 billed s, **$0.01773** (`boat usage --json`) |
| `bx_e5upy5w9` | `default` (4 vCPU, 8 GB, 1x) | AMD EPYC fam 26 mod 2, BogoMIPS 6290.54 (Zen 5 server, ~3.15 GHz) | Step 6c `wt-3` x3 Pair 2 (`0.1.733` vs `12507db377`) | 2026-12-01T22:15:37Z | 2026-12-01T23:00:51Z | ~2,714 s (~$0.0271; `boat usage` is 404 after `boat-run.sh` deletes the sandbox) |

Total across all four sandboxes: about 9,570 billed machine-seconds, **~$0.0957** (within plan hours). All four confirmed absent from `boat list`.

### Commands run

```sh
# Job 1 (Pair 1): Step 6c wt-3 paired benchmark (0.1.733 vs e3f1a841c4)
hsq job start wt3-bench --dir /tmp/squeal-bench-job-6288d5a2 -- \
  bench/boat-run.sh --ref squeal--v0.1.733 --ref origin/cand/0.1.735 --cells wt-3

# Job 2a: Per-pass CPU, new-ignored rescan and mmap lost-event (0.1.733 vs e3f1a841c4)
hsq job start watcher-pass-probe --dir /tmp/squeal-bench-job-6288d5a2 -- \
  bash docs/specifications/025-performance/research/probes/watcher-pass-bench/driver.sh

# Job 2b: Per-pass CPU, new-ignored rescan and mmap lost-event (0.1.733 vs 12507db377)
hsq job start watcher-pass-probe-r2 --dir /tmp/squeal-bench-job-6288d5a2 -- \
  bash docs/specifications/025-performance/research/probes/watcher-pass-bench/driver.sh \
  12507db377a19f6de90c4f33c596a98adc7cfc7a 12507db377

# Job 1b (Pair 2): Step 6c wt-3 paired benchmark (0.1.733 vs 12507db377)
hsq job start wt3-bench-r2 --dir /tmp/squeal-bench-job-6288d5a2 -- \
  bench/boat-run.sh --ref squeal--v0.1.733 --ref origin/cand/0.1.735 --cells wt-3
```
