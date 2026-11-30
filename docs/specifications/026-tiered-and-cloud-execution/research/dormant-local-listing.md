# Research: the local listing of a dormant worktree (row 026-63)

Researcher task ec73590d, 2026-11-30. Source read at Squeal `7d932df3dc` (this branch's base). Hosts measured: the installed Squeal 0.1.677 bundle's `runner-host`, Node v26.13.0. Repositories: Squawk (main checkout at `6abbbcd1a0`, and one clean worktree at `3b58356330`) and Squeal (main checkout at `0a6ea3b7bc`, and one clean worktree at `2fe32048ba`). This host: 16 CPUs, 62 GB RAM; one-minute load 3.5 to 11.9 during the runs (it is shared; no load was made on purpose). Probes and raw data: `probes/dormant-local-listing/`.

## Questions answered

| # | Question | Answer |
|---|---|---|
| 1 | Wall time | **verified by experiment.** Spawn to host closed, median / worst of 7: Squawk Vitest 1,437 / 2,268 ms; Squawk `node:test` 286 / 323 ms and 339 / 1,090 ms; all three Squawk hosts at once 1,526 / 1,599 ms; Squeal Vitest 578 / 947 ms. `testFiles()` answers 20 to 60 ms after `environment()`; the host's `start` is most of the time. |
| 2 | Memory | **verified by experiment.** Peak private (PSS within 10 MB): Squeal Vitest 146 / 151 MB; Squawk Vitest 324 / 332 MB, `node:test` 56 / 68 and 71 / 73 MB, about 450 MB for the three at once (sum of peaks). With `closure()` on 20 files: Squawk +65 MB and +450 ms, Squeal +280 MB and +2.2 s. |
| 3 | What a lookup leaves | **verified by experiment, store copies.** Squawk: of 2,149 listed files, 101 are runtime-selected (`e2e`), 2,048 have a stored closure; 604 of the 605 whose key could be rebuilt from the stored closure alone find a result; 1,443 have a folder-listing path and were not rebuilt. Squeal: 2,405 listed, all with a stored closure. **Corrected in the follow-up below:** with Squeal's own key code, 1,600 of 2,405 Squeal keys (67 percent) and 1,856 of 1,894 non-runtime Squawk Vitest keys (98 percent) rebuilt from the stored closure alone find a result; my first rebuild's Squeal 0 used the wrong fingerprint. Held failures: 0 in both. |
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
| ... equal to the worktree's own key, with results | 604 | 0 (wrong: see the follow-up) |
| ... a miss that would need `closure()` | 1 | 2,129 |
| Not rebuilt (a folder-listing path) | 1,443 (`server` 1,438, `web` 5) | 276 |
| Held (inherited failing) results at these keys | 0 | 0 |

`verified by experiment` for every count. The rebuild is right where it is checkable: in Squawk 604 of 605 rebuilt keys equal the stored key exactly, and the environment hash used equals the one on each stored walk (`test_file_imports.environment`). In Squeal no rebuilt key equals the stored one under either dependency segment tried.

Why Squeal misses: **superseded by the follow-up below**, which settles it with Squeal's own key code. The first reading, kept for the record: The remaining difference is the dependency segment. `dependencies.ts` gives a stored closure, which carries no `packages`, the segment `whole:<fingerprint>` when the install has a package graph, while a walked closure keys per test file. The 023-46 notes say so: "Where packages are keyed per test file (scoped mode, task 001-105), its key takes the whole fingerprint and never equals a walked key" (line 24), and found Squeal's keys equal at that time; Squeal installs with pnpm now. I did not recompute the fingerprint, so `whole:` was tried with the descriptor's `installedDependencies`, which may be a different hash. What decides it: one daemon-side log of the first lookup's hits in a Squeal worktree, or the key index's `dependencies` value for one file.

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
3. Q3 as corrected by the follow-up: a listing with no `closure()` finds a result for 67 percent of Squeal's files and 98 percent of Squawk's Vitest files at their current commit. The rest miss for two reasons: a stored list written at another commit (most), and, in a repository keyed per file (scoped), a file whose key carries its own packages. The choices for the rest: keep the packages with the stored closure (closes the second reason only), allow a bounded `closure()` recheck, or leave them unknown.

## Open questions

- Cold-cache listing time and a load above 12: not measured.
- The pass interval a permit waiter retries at: not determined.

## Sources

- Squeal at `7d932df3dc`: `src/core/runner-host/{channel,protocol,host,proxy,vitest-host,process-host}.ts`, `src/core/daemon/daemon.ts` (Vitest instances, about lines 985 to 1085), `src/core/daemon/node-test-runners.ts`, `src/core/scheduler/{bootstrap,proven-walks,keying}.ts`, `src/core/keys/{check-key,key-index,dependencies,environment,observed}.ts`, `src/core/store/schema.ts`, `src/core/slow/slot.ts`, `src/runners/vitest/adapter.ts` (`testFiles`, `environment`).
- `docs/specifications/023-results-at-commit/tasks/023-46-notes.md`, lines 13 and 24.
- Squeal 0.1.677 bundle `dist/cli/squeal.mjs` (`runner-host`), the installed plugin.
- Squawk `squeal.config.json` and `vitest.config.ts` at `6abbbcd1a0`.
- Store copies of both repositories' `store.sqlite`, 2026-11-30, not committed.

## Follow-up: why stored closures miss

Asked by the coordinator after Q3. Settled with Squeal's own key code, not my rebuild: `probes/dormant-local-listing/keys-product.mts` loads `installedDependencies`, `dependencyKeys`, `encodeSegment`, `keyFromSegments`, `Listings` and `gitEntryByKind` from the installed Squeal checkout at `0a6ea3b7bc` (its `src/core/keys` and `src/core/scheduler` equal `7d932df3dc`, `git diff --quiet`), run with that checkout's tsx. The environments and `closure()` answers come from a runner host (`listing.mjs`, `ENV_DUMP`, `CLOSURE_DUMP`). Fresh store copies (`VACUUM INTO`), the same two clean worktrees at the same `HEAD`s. Check of the method: the computed `dependencyKeys(...).environment` equals the stored descriptor's `installedDependencies` for all 8 projects (3 Squeal, 5 Squawk), and every key below that should match does.

**Correction of Q3.** My first rebuild's Squeal "0 of 2,129" was my error: I used the descriptor's `installedDependencies` as the fingerprint, which in scoped mode is the scoped hash, not the fingerprint, and I skipped folder-listing paths. With the product code:

| Lookup from the stored closure alone (no `closure()`) | Squeal | Squawk Vitest |
|---|---|---|
| Keyed files (not runtime-selected) | 2,405 | 1,894 (101 `e2e` are runtime-selected) |
| Key equal to the worktree's own key | 1,602 | 1,842 |
| Results at the key | 1,600 (67 percent) | 1,856 (98 percent) |
| Misses: the stored list's writer holds the same key (same list) | 53 | not split |
| Misses: the stored list was written at another key | 750 | not split |

`verified by experiment` (`results/product-keys-*.json`, `results/split-squeal.json`). The store moves under these counts: Squawk `web` had 415 of 415 equal at the first copy and 377 of 415 an hour later, because `test_files` keeps one row per file and the last worktree to write it wins.

### (1) Cause

Five Squeal files, `closure()` asked of the runner host; both keys from the stored path list, with the stored closure's dependency segment (`of(undefined)`) and with the walked closure's (`of(closure.packages)`). `verified by experiment` (`results/product-keys-squeal-5.json`, `results/squeal-5-list-diff.txt`).

| File | Opaque builtins in its packages | Segment: stored / walked | Stored key = own | Walked segment = own | Why |
|---|---|---|---|---|---|
| `unit` `test/capacity/ceiling.test.ts` | `child_process` | whole / whole | yes | yes | hit |
| `unit` `test/delivery/runner-collision.test.ts` | `child_process`, `module` | whole / whole | no | no | stored list from another commit: 382 paths, the walk gives 381; `src/core/status/standing-facts.ts` is listed, present here, not imported here |
| `unit` `test/proof/own-home.test.ts` | none | whole / per-file | no | yes | the dependency segment alone |
| `isolated` `test/cli/stop-at.test.ts` | `child_process`, `module` | whole / whole | no | no | stored list from another commit: 510 paths, the walk gives 504; some of the 6 extra are present here |
| `isolated` `test/lint/transition.test.ts` | `child_process` | whole / whole | yes | yes | hit |

Two causes, then. A file whose packages are not opaque keys by its own packages in a scoped repository, and a stored closure carries none (`dependencies.ts` `of`, `keying.ts` `#dependencySegment`; `read in source code`). And the stored list may be another commit's: a path it names that exists here enters the key with its bytes. In Squeal the second is the larger: 750 of 803 misses have a list written at another key; 53 have the same list, so the segment is their only difference.

**Branch per repository** (`verified by experiment`, `results/product-keys-*.json` `projects`):

- Squeal, all 3 projects: **scoped**. pnpm package graph present; environment packages 2 or 3 imports, no opaque builtin.
- Squawk, all 5 projects: **whole fingerprint**, `of()` gives `""`. pnpm graph present, but each project's environment packages hold the builtin `module` (and `child_process` for `server` and `e2e`). `dependencies.ts` takes the whole branch when `isOpaque(environment)` (lines 37 to 45). Why: the root `vitest.config.ts` imports `scripts/check-workspace-resolution.mjs`, which imports `findPackageJSON` from `node:module` (`read in source code`, Squawk at `3b58356330`).

### (2) How common

`read in source code` (`environment.ts` `LOCKFILES`, `dependencies.ts`). A package graph exists only for npm's hidden lockfile (`node_modules/.package-lock.json`, `npmReading`) and pnpm's (`pnpmReading`), and only while it is not stale. Yarn (state file, PnP, classic integrity), Rush and Bun key by the whole fingerprint and have no per-file segment. With a graph, a project is scoped unless its environment packages (config and setup closure) reach `child_process`, `worker_threads`, `module` or `cluster`. Inside a scoped project, a test file whose packages reach one of those, or that reports none, still keys by the whole fingerprint. So scoped is the default for an npm or pnpm repository with a plain Vitest config. `inferred`: the files it affects are the tests that import no process or module machinery; in Squeal at least 53 of 2,405 (2 percent) miss by the segment alone. An upper bound is not determined: the 750 other-list misses may carry the segment too.

### (3) Today

`read in source code`: `bootstrap.ts` `baseline` keys every stored closure with `keys.setClosure({ testFile, paths }, true)`, which has no `packages`, so its segment is `of(undefined)` (`keying.ts` lines 370 and 461 to 463): `whole:<fingerprint>` in a scoped project. The first lookup therefore hits every file whose real key is whole-based (opaque packages, or none) and whose stored list is this commit's. Measured as above: 1,600 of 2,405 Squeal keys from stored closures have results. A miss is rechecked; `unprovenWalks` skips `closure()` only when a walk is stored at the stored-closure key, and a scoped file's walk is stored at its per-file key, so such a file is always walked.

The daemon log of the Squeal worktree has no hit counts. Its first start shows the walk count: `2026-11-30T09:33:35.860Z ... long write: store.sqlite write lock held 1215 ms by storeClosures < resolveClosures < process.processTicksAndRejections; 2391 rows written` (`daemon-8a4a441281cdc0d7.log`, read only). `inferred`: that start walked 2,391 of 2,405 files. It was the worktree's first start, at an earlier commit, so it does not measure today's hit rate.

### (4) What the store would need

`read in source code` and `verified by experiment`: the per-file packages of a walk are kept nowhere. `test_file_imports.imports` is deflated JSON of `[path, static, dynamic]`, project files only (`import-edges.ts` `encodeImports`, lines 76 to 80); decoded rows in both stores have those three fields. `environment_walks` is the same shape, `loaded_modules` holds observed modules, `test_files.closure_paths` holds paths.

With the walked packages, the key from the stored list equals the worktree's own key in 3 of the 5 Squeal files: every file whose stored list is this commit's (the table above). The 2 others still miss on their list. In Squawk all 5 `server` files are equal either way (no per-file segment).

Size, `verified by experiment` on the 10 files: `RunnerPackages` as JSON is 210 to 360 bytes per Squeal file (mean 300) and 194 to 835 bytes per Squawk file (mean 372). A stored `closure_paths` averages 14,359 bytes (Squeal, 5,162 rows) and 21,675 bytes (Squawk, 3,247 rows), so carrying packages adds about 2 percent. `inferred`: storing the packages, not the computed segment, keeps the key right across installs, since the segment hashes graph identities of the current install.

### (5) Folder-listing closures

`verified by experiment`: yes, with no runner call. `Listings.hashOf` reads the names on disk and the tracked names below the folder, as the start does. All 5 sampled Squawk `server` files rebuild to their own key; across `server`, 1,424 of 1,438 keys are equal and 1,435 have results. In Squeal, 234 of 276 files with a folder-listing path rebuild equal; the rest are among the other-list misses.

### Follow-up sources

- Squeal `src/core/keys/{dependencies,environment,check-key,observed,packages}.ts`, `src/core/scheduler/{bootstrap,keying,lockfiles,proven-walks}.ts`, `src/core/store/import-edges.ts` at `7d932df3dc` (run from `0a6ea3b7bc`, equal for these folders).
- Squawk `vitest.config.ts` and `scripts/check-workspace-resolution.mjs` at `3b58356330`.
- The Squeal store's daemon log of worktree `8a4a441281cdc0d7`, line 98, read only.
