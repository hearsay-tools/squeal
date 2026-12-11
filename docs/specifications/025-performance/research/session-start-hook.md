# The slowest session-start hook after Wave 16: no rise in 0.1.789

Brief: `tasks/wave-19.md`, row 025-64. Researcher task a81a87e8, 2026-12-11. Probe and raw samples: `research/probes/session-start-hook/` (README there). Tags as `docs/process.md` asks: **verified by experiment**, **read in source code**, **inferred**. Versions: `squeal--v0.1.786` (`bb885f9508`) and `squeal--v0.1.789` (`45439d435d`). The benchmark this row follows ran the first Wave 16 candidate, `cand/0.1.788` (`9fa4d05f97`).

## Answers

| # | Question | Answer | Tag |
|---|---|---|---|
| 1 | Does 0.1.789 still show the rise against 0.1.786? | **No.** In the benchmark's own condition, 18 session starts per version and shape: `size-l` 202 to 198 ms median (Δ −4, 95% interval −20 to +18), `wt-3` slowest of three 99 to 97 ms (Δ −1, interval −5 to +5). No other sample kind rose either. The benchmark's +14% and +10% fit its own noise: at the measured spread, its rule (3 runs per version, ranges not overlapping) separates two equal versions 9 to 10% of the time per cell. | verified by experiment |
| 2 | Which Wave 16 change costs it? | Not asked: question 1 answers. The hook's own code is unchanged (below), and its CPU profile is the same in both versions. | read in source code; verified by experiment |
| 3 | What a fix would be | No fix for a Wave 16 rise. Two follow-ups instead: (a) a benchmark rule that does not mark a one-sample-per-run metric as a move; (b) if the session start itself should be faster, its cost is the registration's per-check reads (below). | inferred |

## Method

- **Machine:** one boat.dev `default` sandbox, `bx_wjy5mfvk` (deleted after the fetch): 4 vCPU, 7.8 GiB, BogoMIPS 6290.54 (family 26 model 2, a Zen 5 EPYC class), SHA-256 1997 to 2053 MiB/s. The benchmark's machine read "AMD EPYC", SHA-256 1998 to 2047 MiB/s: likely the same class (inferred). Node v24.22.1, the sandbox's own, as the benchmark.
- **Runs:** per shape, three runs per version, alternating A B, B A, A B, 10:51Z to 12:40Z. Each run is set up as the bench cell (fresh HOME and store, cold `run --all --wait`, the other worktrees started and settled), then six cycles. Sandbox time: about 2 h (10:40Z to 12:41Z), smoke test included.
- **Samples per cycle** (probe README): an edit per worktree re-arms the 60 s idle GC; **C** a cold-cache start before the GC; **A** the benchmark's SessionStart, a HOME whose compile cache never held `session-start.mjs`, 2 s after every daemon's idle GC (the benchmark's starts came 1 to 4 s after it, read from its daemon logs), then the other worktrees 3 s apart; **W** two warm starts; **K** a cold start about 10 s after the GC; **E** the bundle outside Squeal; **N** bare `node -e 0`; **P** a profiled start. 0 failed hook calls, every idle GC found; each 0.1.789 cycle logged its idle release ("gave back the page cache of N SQLite connections").

## Findings

### 1. 0.1.789 is not slower (verified by experiment)

Medians in ms, 18 samples per cell (W: 36). Interval: bootstrap 95% of the difference of medians (`report.mjs`).

| Sample | size-l 0.1.786 | size-l 0.1.789 | Δ (95%) | wt-3 0.1.786 | wt-3 0.1.789 | Δ (95%) |
|---|---:|---:|---|---:|---:|---|
| A, the benchmark's start (wt-3: slowest of the three) | 202.2 | 198.4 | −3.9 (−20.1 to 18.3) | 98.8 | 97.4 | −1.4 (−5.0 to 5.2) |
| C, cold, before the idle GC | 198.3 | 195.6 | −2.6 (−11.3 to 22.3) | 94.9 | 96.1 | +1.1 (−5.7 to 6.7) |
| K, cold, 10 s after the GC | 183.8 | 188.1 | +4.3 (−10.6 to 34.3) | 97.4 | 90.7 | −6.8 (−11.4 to 0.0) |
| W, warm | 177.6 | 190.2 | +12.6 (−7.2 to 24.2) | 86.9 | 84.5 | −2.4 (−7.9 to 0.1) |
| E, bundle load only | 30.6 | 32.8 | +2.2 (−0.4 to 4.8) | 31.7 | 29.6 | −2.0 (−3.3 to −0.3) |
| N, bare Node | 17.1 | 18.2 | +1.1 (0.1 to 2.6) | 17.2 | 16.3 | −0.9 (−2.9 to −0.1) |

- Per-run medians of A: `size-l` 219, 197, 189 against 200, 202, 188; `wt-3` 96, 99, 99 against 101, 95, 96.
- Means of A (`null-rate.mjs`): `size-l` 207.3 to 202.6 ms (Δ −4.7, 95% −20.7 to +10.3), `wt-3` 100.0 to 99.2 (Δ −0.8, 95% −7.3 to +5.2). The benchmark's +9 ms in `wt-3` lies outside the interval; its +22 ms in `size-l` lies outside the interval of the means and just outside that of the medians.
- The idle release does not reach the hook: A (2 s after the release) is no slower than C (before it) in 0.1.789, and the hook writes waited at most 7 ms for any daemon's main thread in any run (daemon log, `hook writes: ... max`).
- Absolute `size-l` times here (A median 200 ms) are above the benchmark's 163 to 209 ms: this store had one edit per cycle and a session ended before each start. They compare between versions, not with the benchmark's numbers (inferred).

### 2. The spread a difference needs (verified by experiment)

- One A sample's standard deviation: `size-l` 20 to 30 ms, `wt-3` 9 to 11 ms (`null-rate.mjs`). The benchmark took one session start per run in `size-l` and three (the max is kept) in `wt-3`.
- Drawing 3 + 3 samples from one pooled version, the two ranges do not overlap in 9.0% (`size-l`) and 9.9% (`wt-3`) of draws: the benchmark's "not noise" mark for this metric fires about once in ten cells with no change, and about once in five when two cells are read (inferred from the draw).
- To call a difference real here: with 18 samples per version, about ±6 ms in `wt-3` and ±15 to 20 ms in `size-l` (the 95% intervals above). Detecting a 10 ms change in `size-l` would take roughly 4 times as many samples (inferred: the interval shrinks with the square root of n).

### 3. The hook's code and timeline did not change (read in source code; verified by experiment)

- `plugins/claude-code/dist/session-start.mjs` differs between 0.1.786 and 0.1.789 only in the version string and the lint store's connection pragmas (`LINT_CONNECTION_PRAGMAS`, 2 MiB cache, row 025-56) plus `options.connection` (`git diff squeal--v0.1.786 squeal--v0.1.789 -- plugins/claude-code/dist/session-start.mjs`: 14 lines). The benchmarked candidate's `session-start.mjs` equals 0.1.789's but for the version string (`git diff squeal--v0.1.789 origin/cand/0.1.788`). The 6.30 to 6.38 MB `cli/squeal.mjs` is not loaded by a session start that finds its daemon alive (`ensure` probes the socket, `src/harness/shared/ensure.ts`).
- CPU profiles (P, 18 per cell, `prof.mjs`): the same functions at the same self time in both versions. `size-l` 0.1.786 / 0.1.789: SQLite `all` 34.9 / 35.6 ms, GC 25.2 / 26.9, `countStates` 10.1 / 10.9, `identity2` 10.0 / 10.3, internal loader compile 4.4 / 4.4. `wt-3`: `all` 9.7 / 9.8, GC 9.2 / 7.1.
- The rise the benchmark saw therefore had to come from outside the hook (daemon, store or machine) or from chance; finding 1 shows no daemon or store effect in 0.1.789.

### 4. Where a session start spends its time (verified by experiment, read in source code)

Not a Wave 16 effect, for whoever wants the start faster. In `size-l` (12,000 checks) a warm session start takes 178 to 190 ms against 85 to 87 ms in `wt-3` (3,000 checks per worktree), and bundle load plus Node start (E) is only about 31 ms of either. The rest grows with the check count: `registerNow` (`src/core/delivery/register.ts`) reads every state of the worktree (`statesToSeed`), seeds the consumer's view, counts states for the header (`countStates`) and builds identities, in one transaction in the hook process; in `size-l` about 35 ms in SQLite `all`, 10 ms in `countStates` and 25 ms of GC per start.

## Recommendation

- Close row 025-64 with no fix: 0.1.789 does not show the rise, and the hook's code and profile are unchanged.
- Treat `hook.sessionStart.max` as one sample per run. Either read it only with more runs, or have `bench/session.mjs` time several session starts per cell (for example the benchmark's start plus 5 more, as this probe does) and report their median beside the max. Inferred cost: about 1 s per extra start per cell.
- If session-start cost at large check counts matters to users (`size-l` near 200 ms, with a 2 s hook timeout), it is a separate row: the registration's whole-worktree state read and view seed (finding 4). Not measured further here.

## Open questions

- Whether the benchmarked candidate `cand/0.1.788` (with the relay-thread GC that 0.1.789 dropped) was slower is not determined: it was not run here. Its hook bundle is the same as 0.1.789's, and in the `size-l` cell read (`size-l@0.1.788-r2`) its relay GC ran 14 ms after the idle GC, about 1 s before the session start, so a cost reaching the hook is unlikely (inferred).
- The coordinator's note: `test/harness/latency.test.ts` fails its 80 ms session-start p95 on the development host on current main. Not checked here: this probe finds no 0.1.786 to 0.1.789 rise, and its warm `wt-3` starts (500 files) take 85 to 87 ms on both versions on this machine, above 80 ms already in 0.1.786. That test's store is smaller (50 test files), so the numbers do not compare directly.

## Sources

- Brief: `docs/specifications/025-performance/tasks/wave-19.md`, row 025-64.
- Benchmark: `bench/results/2026-12-11-0.1.786-vs-0.1.788-default-AMD-EPYC/` (scorecard, `cells/*/session-wt*.jsonl`, `cells/*/logs/daemon-*.log`), `bench/README.md`.
- Probe and data: `research/probes/session-start-hook/` (`probe.mjs`, `report.mjs`, `prof.mjs`, `null-rate.mjs`, `boat-probe.sh`; `out/2026-12-11-0.1.786-vs-0.1.789-bogomips-6291/summary.md`).
- Code: `src/harness/shared/session.ts`, `src/harness/shared/owed.ts`, `src/harness/shared/ensure.ts`, `src/core/delivery/register.ts`, `src/core/daemon/idle-gc.ts`; bundles at the two tags.
- boat.dev: `~/projects/notes/topics/boat-dev.md`.
