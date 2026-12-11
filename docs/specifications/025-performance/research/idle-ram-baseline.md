# An idle daemon's settled memory: 0.1.786 and the Wave 16 candidate on one machine

Brief: `research/idle-ram-baseline-brief.md`. Researcher task e744a85b, 2026-12-11. The probe and every raw reading are in `research/probes/idle-daemon-ram/` (README there). Tags as `docs/process.md` asks: **verified by experiment**, **read in source code**, **inferred**. Versions: Squeal `squeal--v0.1.786` (`bb885f9508`, the base after the coordinator moved it from 0.1.785, which was never measured), and the Wave 16 candidate `47876a34b5` (branch `cand/0.1.789-wave16-r2`, plugin 0.1.789).

## Answers

| # | Question | Answer | Tag |
|---|---|---|---|
| 1 | Settled idle memory of a 0.1.786 daemon | Daemon PSS 261 MiB after the `size-l` session, 173 MiB per daemon in `wt-3`, 363 MiB in a dormant clone of Squeal. With the code store process: 364, 199 and 476 MiB per worktree. Two runs each; table below. | verified by experiment |
| 2 | Native against V8 heap | Native malloc memory is 50 to 70% of the daemon at rest: glibc's main arena 48 to 122 MiB, thread arenas 43 to 73 MiB, other native 14 to 16 MiB. V8's heap pages are 44 to 58 MiB after a session and 160 MiB in the dormant clone. | verified by experiment (split checked by `classify-check.mjs`) |
| 3 | What frees memory after the idle GC | The idle GC frees 1 to 310 MiB of private memory at once (its own log line). A second drop of 8 to 175 MiB PSS follows 25 to 50 s later, before reading 1. Between reading 1 and reading 2 (5 min later) each daemon moves by -8 to +7 MiB. | verified by experiment |
| 4 | Candidate against base | Daemon PSS -41 (size-l), -20 (wt-3), -19 MiB (clone); per worktree with the store process -54, -12, -43 MiB. Almost all of it is native memory and the store process. V8 falls only in the clone (-17 MiB). | verified by experiment |
| 5 | How to measure a later candidate | `boat-probe.sh --ref <base> --ref <candidate>`: one sandbox, scenarios alternating per ref (section "Run it again"). | verified by experiment |

## Method

- **Machine:** one boat.dev `default` sandbox, `bx_6gx2ttmz`: 4 vCPU, 7.8 GiB, CPU class BogoMIPS 8583.8 (family 26, model 68: the Ryzen 9 9950X class in `~/projects/notes/topics/boat-dev.md`), kernel 6.8.0-117, glibc 2.39. SHA-256 single-thread calibration was 2324 to 2535 MiB/s across the four invocations.
- **Node:** 26.13.0, the repository's `.node-version`, for the probe and every daemon (each run records `/proc/<pid>/exe`). `bench/` runs on the sandbox's Node 24.22.1; `--node system` gives that footing.
- **Scenarios** (README, "What it does"): `size-l` is bench's 2000-file project: cold `run --all --wait`, then one 24-step `bench/session.mjs` session. `wt-3` is the 500-file project in three worktrees: full run in the first, then three sessions at once. The `squeal` scenario is Squeal's own repository at that ref, dependencies installed, started and settled with no edits (5,425 counted files at 0.1.786, 5,482 at the candidate).
- **Open sessions:** each worktree keeps one open, idle agent session for the whole run (`keeper.mjs`, a SessionStart hook from a long-lived process). Without it, a daemon stops 3 s after the scripted session's process exits. The daemon log reads "daemon stopped: no session registered for 3 s after its last one ended"; the rule is in `src/core/daemon/lifecycle.ts` (read in source code, seen in the first smoke run).
- **Readings:** for each daemon the probe waits for its idle GC log line (`no tier for 60 s: a last-resort GC took ...`) after its own session ended. Reading 1 comes 120 s after the last daemon's GC, reading 2 300 s later. A PSS and RSS series runs every 5 s in between. Each reading covers the daemon, its children and the code store process.
- **Split** of anonymous memory by address and shape (`mem.mjs`): `v8` (below `0x400000000000`, or executable), `wasm`, `glibcMain` (`[heap]`), `glibcArena` (64 MiB-aligned), `nativeMmap` (other). `classify-check.mjs` put about 64 MiB of each kind in its class on this Node: JS objects, a two-byte string, Buffers, SQLite on the main thread and in a worker thread, and WebAssembly. V8's own malloc'd side tables count as glibc: 5 to 6 MiB per 120 MiB of JS objects in that check.
- **Runs:** base and candidate ran in the same sandbox, base first, each label twice (`0.1.786-1` and `-2`, then `0.1.789-1` and `-2`), from 06:13Z to 10:03Z. The base took three invocations: size-l, then the clone, then wt-3 again. Its first wt-3 runs waited for an idle GC that one daemon had already run before the last session ended, and were discarded; the fixed probe waits from each worktree's own session end. The candidate was not interleaved with the base. These readings come after a forced GC and depend little on CPU speed, and the two base runs agree to within 1 MiB in size-l (inferred).

## Results, reading 1 (MiB, median of the runs, range in brackets)

Daemon rows pool every daemon of a version: 2 in `size-l` and the clone, 6 in `wt-3`. Store and totals are per run. Full tables for both readings: `probes/idle-daemon-ram/out/compare-0.1.786-vs-0.1.789.md`.

| | size-l 0.1.786 | size-l cand | Δ | wt-3 0.1.786 | wt-3 cand | Δ | clone 0.1.786 | clone cand | Δ |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| Daemon PSS | 261.2 (260.7–261.8) | 220.4 (200.6–240.2) | -40.8 | 172.5 (153.4–201.8) | 152.4 (143.1–201.3) | -20.0 | 363.2 (352.4–373.9) | 343.7 (342.3–345.2) | -19.4 |
| V8 heaps | 58.3 | 57.8 | -0.5 | 44.4 (42.8–48.0) | 44.7 | +0.3 | 160.4 (151.7–169.1) | 143.2 | -17.2 |
| WebAssembly | 1.9 | 1.9 | 0 | 1.8 | 1.8 | 0 | 3.6 | 3.6 | 0 |
| glibc main arena | 95.7 (90.9–100.5) | 84.3 (64.4–104.2) | -11.4 | 48.4 (45.4–64.4) | 43.1 (40.4–55.8) | -5.3 | 122.3 | 125.9 | +3.6 |
| glibc thread arenas | 72.8 (68.2–77.4) | 49.9 | -22.9 | 42.5 (38.0–78.3) | 42.9 (30.9–79.9) | +0.4 | 43.9 | 40.6 | -3.3 |
| Other native anon | 14.0 | 8.1 | -6.0 | 16.0 | 10.1 | -5.9 | 14.0 | 11.4 | -2.6 |
| File-backed PSS | 18.2 | 18.2 | 0 | 9.0 | 9.0 | 0 | 18.6 | 18.7 | +0.1 |
| Store process PSS | 102.3 (100.6–104.0) | 88.9 (88.1–89.7) | -13.5 | 75.5 (75.1–76.0) | 69.3 (68.0–70.6) | -6.2 | 112.5 | 88.6 | -23.9 |
| **Total per worktree** | **363.6** (362.5–364.7) | **309.3** (290.4–328.3) | **-54.3** | **199.4** (194.3–204.5) | **187.1** (184.5–189.7) | **-12.3** | **475.7** (465.0–486.3) | **432.3** (430.9–433.7) | **-43.4** |

Reading 2, 5 min later, differs from reading 1 by -8 to +7 MiB per daemon. The deltas hold: daemon PSS -39, -20 and -9 MiB; per worktree -53, -13 and -33 MiB. File-backed PSS is the shared `node` binary and libraries; RSS counts them whole, 44 to 45 MiB more than PSS per daemon alone and 54 MiB in `wt-3`, where four processes share them (verified by experiment). In `wt-3` the per-daemon range mixes worktrees: the first one, which ran the full suite, holds 184 to 202 MiB, the others 143 to 183 (verified by experiment).

## Findings

1. **Native memory, not the JS heap, is most of a settled daemon.** In size-l the daemon's 261 MiB is 58 V8, 96 main arena, 73 thread arenas, 14 other native and 18 file-backed. Thread arenas belong to worker threads and libuv's pool; SQLite on those threads allocates there, as the check shows (verified by experiment). The dormant clone is the exception, with 160 MiB of V8 heap. smaps cannot tell the main thread's isolate from the relay or desk thread's, so it is not determined which isolate holds those 160 MiB.
2. **The bundle source is a 12 MiB native buffer, halved by the candidate.** Every 0.1.786 daemon and store process holds one 12,599,296-byte anonymous mapping outside V8's pages. That is twice the 0.1.786 bundle (`dist/cli/squeal.mjs`, 6,298,531 bytes, 13 lines with non-ASCII bytes), so it is a two-byte copy of the source (inferred from the size). In the candidate the same mapping is 6.1 MiB in every daemon and store process: the -6.0 MiB of "other native" in size-l and wt-3. That is D20's one-byte source (verified by experiment).
3. **What frees memory after the idle GC, in both versions.** Squeal's idle GC freed 180 to 310 MiB of private memory in the clone (log: 674 to 494 and 780 to 494 MiB base, 805 to 500 and 749 to 496 candidate), 77 to 108 MiB after size-l and 1 to 71 MiB in wt-3. A second PSS drop follows 25 to 50 s later: 140 to 175 MiB in the clone (base 508 to 368 at +50 s, candidate 515 to 341 at +49 s), 22 to 46 MiB in size-l, 8 to 18 MiB in wt-3. Its timing and size match the relay thread's V8 memory reducer in `research/idle-daemon-ram.md` 1 (inferred). The candidate does not bring that drop forward to the idle GC, so D17's target, the relay heap released at the idle GC, does not show here. Reading 1 comes after both drops, so the settled numbers include it either way. The candidate's history has the relay thread GC added (`0d4daaf804`), replaced (`5e645676e6`) and the replacement reverted to "only the fallback shrink" (`d33df23a3b`); only the commit subjects were read.
4. **The candidate's idle release runs.** Each candidate daemon logs "idle: gave back the page cache of 3 SQLite connections" within 10 s of its idle GC (verified by experiment). Its effect is mixed: size-l thread arenas -23 MiB and main arena -11 MiB (the candidate's two runs differ there, 64 and 104 MiB); wt-3 main arena -5; the clone +3.6 main and -3.3 arenas. The store process falls 6 to 24 MiB: 6 MiB of it is the bundle copy (finding 2), and in the clone its thread arenas fell from 44.5 to 44.9 MiB to 24.8 to 26.7 MiB (verified by experiment).
5. **Against Wave 16's expected levers** (`research/idle-daemon-ram.md`, table at the end): D20 -6 MiB is met in both daemon and store process. D18's -46 and -30 to -40 MiB do not show in this settled V8 heap: -17 MiB in the clone, about 0 after the bench sessions. Those expectations came from `cezar` and `squeal` worktrees with large stored `meta` values, which these scenarios may not reproduce (inferred). D19 shows as native and store-process drops of 5 to 35 MiB. D17's -150 to -180 MiB at the idle GC is not seen (finding 3).
6. **This baseline sits above the developer-host figures for dormant `squeal` worktrees.** `idle-daemon-ram.md` reported 151 to 212 MiB PSS on the host; here the clone settles at 352 to 374 MiB, with 160 MiB of V8 and 122 MiB of main arena. The clone starts on an empty store and counts all 5,425 files at start, a fresh start the host's long-lived daemons were past (inferred). So the clone is a worst case for a just-started worktree, not a long-idle one.

## Run it again (a later candidate)

```sh
docs/specifications/025-performance/research/probes/idle-daemon-ram/boat-probe.sh \
  --ref squeal--v0.1.786 --ref <candidate sha>
```

One fresh sandbox; each scenario runs once per ref, alternating which goes first; about 3 h for two refs. Add `--repeat 2` for two runs per ref (about 6 h). Results land in `out/<date>-<labels>-bogomips-<n>/summary.md`, with a Δ column for the second ref. To compare with this file's runs instead, run the candidate alone in a sandbox of the same class (BogoMIPS 8583.8) and use `node report.mjs out/<these dirs> out/<new dir>`. Same-class sandboxes were not compared in this work, so a fresh paired run is the safer reading. Use `--keep` and `--sandbox <id>` to add a ref to a sandbox you keep; the README says what to move aside first.

## Open questions

- Which isolate holds the clone's 143 to 160 MiB of V8 heap at rest: the main thread, the relay thread or the desk thread. smaps cannot tell; a heap statistic per thread, through the inspector, would. Not determined.
- Whether the second drop 25 to 50 s after the idle GC is the relay thread's reducer. The timing matches the earlier finding; it was not attributed per thread.
- n = 2 per version on one CPU class. The candidate's size-l main arena differed by 40 MiB between its two runs (64 and 104 MiB), so a -11 MiB median there is within noise.
- Node 24, `bench/`'s footing, was not measured; V8's memory reducer and heap sizing may differ.

## Sources

- Results: `probes/idle-daemon-ram/out/2026-12-11-0.1.786-1-vs-0.1.786-2-bogomips-8584-{size-l,wt-3,squeal}/` and `out/2026-12-11-0.1.789-1-vs-0.1.789-2-bogomips-8584/`. Each holds `summary.md`, `meta.json`, `probe.log` and per run `run.json`, `run.md`, `series.json`, `logs/`, `session-wt*.jsonl` and `keeper-wt*.json`. `out/compare-0.1.786-vs-0.1.789.md` is the combined table.
- Probe: `probes/idle-daemon-ram/` (`probe.mjs`, `mem.mjs`, `classify-check.mjs`, `keeper.mjs`, `report.mjs`, `boat-probe.sh`), reusing `bench/lib.mjs`, `bench/machine.mjs`, `bench/gen-project.mjs` and `bench/session.mjs`.
- Source read: `src/core/daemon/idle-gc.ts` (log line, at 0.1.785), `src/core/daemon/lifecycle.ts` (session departure), `src/harness/shared/harness-process.ts` (the hook's harness process), `src/core/daemon/log-file.ts` (log naming).
- Earlier findings: `research/idle-daemon-ram.md`; spec 025 D17 to D20 (`spec.md`).
