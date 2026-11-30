# Research: the local listing of a dormant worktree (row 026-63)

Researcher task ec73590d, 2026-11-30. Source read at Squeal `7d932df3dc` (this branch's base). Hosts measured: the installed Squeal 0.1.677 bundle's `runner-host`, Node v26.13.0. Repositories: Squawk (main checkout at `6abbbcd1a0`, and one clean worktree at `3b58356330`) and Squeal (main checkout at `0a6ea3b7bc`, and one clean worktree at `2fe32048ba`). This host: 16 CPUs, 62 GB RAM; one-minute load 3.5 to 11.9 during the runs (it is shared; no load was made on purpose). Probes and raw data: `probes/dormant-local-listing/`.

## Questions answered

| # | Question | Answer |
|---|---|---|
| 1 | Wall time | **verified by experiment.** Spawn to host closed, median / worst of 7: Squawk Vitest 1,437 / 2,268 ms; Squawk `node:test` 286 / 323 ms and 339 / 1,090 ms; all three Squawk hosts at once 1,526 / 1,599 ms; Squeal Vitest 578 / 947 ms. `testFiles()` answers 20 to 60 ms after `environment()`; the host's `start` is most of the time. |
| 2 | Memory | **verified by experiment.** Peak private (PSS within 10 MB): Squeal Vitest 146 / 151 MB; Squawk Vitest 324 / 332 MB, `node:test` 56 / 68 and 71 / 73 MB, about 450 MB for the three at once (sum of peaks). With `closure()` on 20 files: Squawk +65 MB and +450 ms, Squeal +280 MB and +2.2 s. |
| 3 | What a lookup leaves | **verified by experiment, store copies.** Squawk: of 2,149 listed files, 101 are runtime-selected (`e2e`), 2,048 have a stored closure; 604 of the 605 whose key could be rebuilt from the stored closure alone find a result; 1,443 have a folder-listing path and were not rebuilt. Squeal: 2,405 listed, all with a stored closure, and **none** of the 2,129 rebuilt keys finds a result. Held failures: 0 in both. |
| 4 | Fit | **verified by experiment** for the deadline, **inferred** for the lock. A 10 s deadline covers the worst listing (2.3 s) with a margin of 4x at today's load. A 1-slot host lock does delay a second worktree by more than its own listing when a small listing waits behind a large one; running both at once cost 3 to 14 percent. `closure()` is the call that would force a longer bound. |

## Findings

### Q1. Wall time (`results/summary.md`, `results/series.jsonl`)

Each run starts the host as the daemon does (`channel.ts` `spawnRunnerHost`: `node <cli> runner-host <root> --runner <name>`, cwd outside the root), sends `start`, `environment`, `testFiles`, then `close`. Times are from the spawn. 7 rounds, one-minute load 3.5 to 11.9 on 16 CPUs (`load1` is on every line of `series.jsonl`).

| Run (median / worst, ms) | `start` answered | `environment()` | `testFiles()` | host closed | files |
|---|---|---|---|---|---|
| Squawk Vitest, 5 projects | 1,015 / 1,967 | 1,349 / 2,187 | 1,371 / 2,203 | 1,437 / 2,268 | 1,985 |
| Squawk `node:test` `test:unit` | 274 / 309 | 275 / 310 | 275 / 312 | 286 / 323 | 8 |
| Squawk `node:test` `root:test:unit` | 324 / 1,034 | 326 / 1,035 | 327 / 1,036 | 339 / 1,090 | 146 |
| Squawk, the three at once (wall, first spawn to last exit) | | | | 1,526 / 1,599 | 2,139 |
| Squeal Vitest, 3 projects | 473 / 716 | 511 / 881 | 533 / 908 | 578 / 947 | 2,413 |

`verified by experiment`. The Vitest `start` (config load and instance creation) is about three quarters of the time (50 to 87 percent per run); a `node:test` host answers in about 0.3 s. Starting all hosts of a repository at once costs no more than its Vitest host alone. All runs had a warm page cache; a cold start (after a reboot, or the first after an install) was **not measured**. One extra run in a Squeal worktree with no `node_modules` listed 2,418 files in 650 ms (`results/no-install.json`).

### Q2. Memory

Sampled every 50 ms over the host's process tree, `Private_Clean + Private_Dirty` and `Pss` from `smaps_rollup`. `verified by experiment`.

| Run (median / worst) | peak private MB | with `closure()` on 20 files |
|---|---|---|
| Squeal Vitest | 146 / 151 | 426 / 471 (+280 MB); `closure()` answered 2.2 s after `testFiles()` (median), 3.5 s worst |
| Squawk Vitest | 324 / 332 | 389 / 402 (+65 MB); `closure()` answered 442 ms after `testFiles()` (median), 595 ms worst |
| Squawk `node:test` (each) | 56 / 68, 71 / 73 | not run: `node:test` closures are static and not the cost |

Leaving out `closure()` saves the larger part in Squeal: 20 files already double the host's memory and quadruple its time. The 023-46 notes measured the full recheck of 2,105 Squeal files at about 25 s (`023-results-at-commit/tasks/023-46-notes.md`, line 13; `read in source code`, not re-measured here).

### Q3. What a lookup leaves (`results/count-*.json`, `results/key-*.json`)

Stores copied with `VACUUM INTO` (15 to 18 s each) and opened read-only. One clean worktree per repository whose last recorded revision equals its `HEAD` and is not dirty (the main checkouts hold no keys of their own: the Squeal main checkout has 0 keyed files). How I counted, two ways:

- **Upper bound (`count.mjs`).** The worktree's own stored key (`test_file_keys`) and the results at it. A fresh worktree at the same commit and environment computes the same key only if its start can rebuild it.
- **What a start without `closure()` rebuilds (`keycheck.mjs`).** As `bootstrap.ts` `baseline` does with `store.testFiles.get(ref)` and `keys.setClosure(..., true)`: the key from the stored closure's paths, this worktree's Git blob ids, its stored environment hash, and the dependency segment a stored closure gets (`dependencies.ts`: `""`, or `whole:<fingerprint>` with a package graph). Files whose closure holds a folder-listing path (`dir/`, row 023-76) were not rebuilt; their hash reads the names on disk.

| | Squawk (`3b58356330`) | Squeal (`2fe32048ba`) |
|---|---|---|
| Listed (Vitest + `node:test`) | 2,149 (1,995 + 8 + 146) | 2,405 |
| Runtime-selected (`runtimeFiles`, `e2e`) | 101 | 0 |
| Stored closure (start's test) / 001 D6 strict subset | 2,048 / 964 | 2,405 / 532 |
| Own stored key has results (upper bound) | 2,048, all pass | 2,402, all pass |
| Rebuilt from the stored closure alone | 605 | 2,129 |
| ... equal to the worktree's own key, with results | 604 | **0** |
| ... a miss that would need `closure()` | 1 | 2,129 |
| Not rebuilt (a folder-listing path) | 1,443 (`server` 1,438, `web` 5) | 276 |
| Held (inherited failing) results at these keys | 0 | 0 |

`verified by experiment` for every count. The rebuild is right where it is checkable: in Squawk 604 of 605 rebuilt keys equal the stored key exactly, and the environment hash used equals the one on each stored walk (`test_file_imports.environment`). In Squeal no rebuilt key equals the stored one under either dependency segment tried.

Why Squeal misses: **inferred**, not proven. The remaining difference is the dependency segment. `dependencies.ts` gives a stored closure, which carries no `packages`, the segment `whole:<fingerprint>` when the install has a package graph, while a walked closure keys per test file. The 023-46 notes say so: "Where packages are keyed per test file (scoped mode, task 001-105), its key takes the whole fingerprint and never equals a walked key" (line 24), and found Squeal's keys equal at that time; Squeal installs with pnpm now. I did not recompute the fingerprint, so `whole:` was tried with the descriptor's `installedDependencies`, which may be a different hash. What decides it: one daemon-side log of the first lookup's hits in a Squeal worktree, or the key index's `dependencies` value for one file.

Held failures: no result at any of these keys failed, so a fresh worktree (which has no `failure-keys:` row) would find 0 held failures too. One clean worktree per repository is a small sample.

### Q4. Fit

**10 s deadline.** Worst listing seen: 2,268 ms (Squawk Vitest alone, load 11.5 on 16 CPUs); worst pair at once: 2,206 ms wall. `verified by experiment`. 10 s covers it 4x over at today's load. Not covered by this data: a cold cache, a load above about 12, a slower machine. The hosts' own `start` deadline today is 300 s (`proxy.ts` `HOST_DEADLINES.startMs`; `read in source code`), set for full runs.

**1-slot host lock.** `read in source code`: `slot.ts` `takePermit` is SQLite exclusive locking that never blocks; a daemon that gets no permit retries on its next pass, so a waiter waits the holder's whole listing plus up to one pass interval (the interval is not determined here). Measured (`verified by experiment`, 7 rounds, load 6.9 to 11.9):

| Two worktrees' Vitest listings | Squawk closed | Squeal closed | wall |
|---|---|---|---|
| at once | 1,474 / 2,121 | 658 / 832 | 1,579 / 2,206 |
| one after the other | 1,306 / 2,397 | 562 / 713 | 1,995 / 3,244 |

At once, each listing is 3 percent (Squawk) and 14 percent (Squeal) slower than alone. Under a 1-slot lock, a Squeal listing behind a Squawk one would wait 1.3 s median (2.4 s worst) before its own 0.56 s: more than its own listing. `inferred` from the serial runs. N worktrees starting together (a machine restart, a plugin update) would wait (N-1) listings each in the worst order.

**Calls that would force a longer bound.** `closure()`: +2.2 s for 20 Squeal files, about 25 s for all of them (023-46). `start` on a cold cache: not measured. `environment()` and `testFiles()` together never took more than 850 ms past `start` in any run.

## Recommendation for Squeal

1. The listing is cheap: 0.6 to 1.5 s and 150 to 450 MB on these two repositories, for about 1.5 s. A 10 s deadline fits; a missed deadline can fall back to today's `tests not listed: remote dormant` line.
2. Skip the 1-slot host lock: concurrency cost 3 to 14 percent here, while the lock makes small listings wait for large ones. If a cap is wanted for many starts at once, derive it from the machine (a share of its CPUs), not one slot.
3. Before Part 5 is written, settle Q3's Squeal result: in a repository whose keys carry a per-file dependency segment, a listing with no `closure()` finds no stored result, so every file stays unknown and the listing buys only the file count. The choices the coordinator weighs: store what the key needs with the closure (its dependency segment or packages), allow a bounded `closure()` recheck (seconds to tens of seconds, hundreds of MB), or accept unknown files for such repositories.

## Open questions

- Is Squeal's miss the dependency segment? One log line of the first lookup's hits, or the `dependencies` value of one file, settles it.
- The folder-listing files (Squawk `server`, 1,438 of 2,149): this probe did not rebuild their keys; their hash needs the names on disk (`observed.ts` `Listings`).
- Cold-cache listing time and a load above 12: not measured.
- The pass interval a permit waiter retries at: not determined.

## Sources

- Squeal at `7d932df3dc`: `src/core/runner-host/{channel,protocol,host,proxy,vitest-host,process-host}.ts`, `src/core/daemon/daemon.ts` (Vitest instances, about lines 985 to 1085), `src/core/daemon/node-test-runners.ts`, `src/core/scheduler/{bootstrap,proven-walks,keying}.ts`, `src/core/keys/{check-key,key-index,dependencies,environment,observed}.ts`, `src/core/store/schema.ts`, `src/core/slow/slot.ts`, `src/runners/vitest/adapter.ts` (`testFiles`, `environment`).
- `docs/specifications/023-results-at-commit/tasks/023-46-notes.md`, lines 13 and 24.
- Squeal 0.1.677 bundle `dist/cli/squeal.mjs` (`runner-host`), the installed plugin.
- Squawk `squeal.config.json` and `vitest.config.ts` at `6abbbcd1a0`.
- Store copies of both repositories' `store.sqlite`, 2026-11-30, not committed.
