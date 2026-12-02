# The daemon's heap and resident memory with the closure cache keeping no import lists (row 025-42)

Researcher, 2026-12-02. The measurement the coordinator required before row 025-42 lands: a daemon's settled heap and resident memory after the benchmark replay's three edits, release **0.1.737** (`squeal--v0.1.737`, `87f154fe04`) against candidate **cand/0.1.739**. The candidate was rebuilt mid-measurement after a review repair. One pair ran against the first build, `d93bbe9768`. Five pairs then ran against the repaired build, **`8b7b4aa636`**, which decides the row (the coordinator's change of plan at 13:40Z). Both candidate bundles differ from the release's `dist/cli/squeal.mjs` in `CompositeGate`'s `closures.set(id, withoutImports(closure))`. The repaired one also adds the `test_file_closure_paths` table, which is written only while Vitest is shut. Every daemon ran on one boat.dev sandbox; on this host only reading and summaries. Probes: `probes/closure-cache-heap/` (README there), built on `probes/daemon-alloc/` and `probes/daemon-busy/`. This file proposes; it does not decide.

## The numbers for the decision

Five pairs, 0.1.737 → 8b7b4aa636, one sandbox (EPYC Zen 5 server class, BogoMIPS 6290.54), 459 test-file results a life in every life. RSS and the main thread are over the four plain pairs. The fifth pair took heap snapshots, which add to RSS. It is listed apart.

| | 0.1.737, median (range) | 8b7b4aa636, median (range) | Change per pair, median (range) | Tag |
|---|---|---|---|---|
| **Settled heap** (heap used at the life's end, after Squeal's idle GC), five pairs | **410.1 MB** (409.6 to 449.7) | **187.6 MB** (187.3 to 190.7) | **−222.0 MB** (−219.4 to −262.4), −54% | verified by experiment |
| Live heap at the end (heap snapshot, self sizes; pair 5) | 459.2 MB | 237.2 MB | −222.0 MB | verified by experiment |
| **RSS at the end**, four plain pairs | **713.8 MB** (690.4 to 754.1) | **457.4 MB** (446.6 to 465.4) | **−259.3 MB** (−237.9 to −288.7), −36% | verified by experiment |
| RSS peak, four plain pairs | 847.8 MB (823.2 to 875.5) | 797.5 MB (781.0 to 815.6) | −45.2 MB (−17.6 to −94.5), −5% | verified by experiment |
| Main-thread CPU of the three edits, four plain pairs | 65.9 s (62.9 to 66.8) | 57.5 s (56.4 to 64.8) | −7.9 s (−0.3 to −9.2), −12% (−0.5 to −14%) | verified by experiment |
| `{ path, sha1 }` objects in the heap at the end (pair 5) | 566,428; 336,547 of them traced to `CompositeGate`'s closures map | 8, none in the closure cache | | verified by experiment |
| `test_file_closure_paths` at the end of every life | the table does not exist | does not exist: 0 rows, 0 bytes | | verified by experiment |

**Does the product build match the research's lean layer?** Yes, in the change. The research measured 464 to 467 → 242 to 246 MB on 0.1.735 with the `lean` patch: −220 MB. The product build cuts the same amount on 0.1.737: −222 MB median (−219 to −262), and −222.0 MB in the live heap (521.2 → 299.6 MB then, 459.2 → 237.2 MB now). Both ends are about 55 MB lower than the research's, in the release and the candidate alike. 0.1.737 also brought rows 025-36 to 025-39, the directory-only Linux watcher. The release's heap after the start is 162.5 MB here against 223 to 224 MB on 0.1.735 (inferred: the watcher's 31,000 watch handles are gone; not traced).

## Answers

| # | Question | Answer | Tag |
|---|---|---|---|
| 1 | Settled heap, release → candidate | 410.1 → 187.6 MB median, −222 MB in every pair (−219 to −262) | verified by experiment |
| 2 | Live heap at the end | 459.2 → 237.2 MB (one snapshot pair) | verified by experiment |
| 3 | RSS at the end and peak | end 713.8 → 457.4 MB (−259 MB); peak 847.8 → 797.5 MB (−45 MB) | verified by experiment |
| 4 | Main-thread CPU of the three edits | 65.9 → 57.5 s, −12% median; one pair −0.5% | verified by experiment |
| 5 | Same as the research's lean layer? | Same change (−222 vs −220 MB); both ends about 55 MB lower than on 0.1.735 | verified by experiment; the cause of the lower base inferred |
| 6 | Does `CompositeGate` still keep `{ path, sha1 }` entries? | No. Release: 566,428 such objects, the cache holds 1,077 closures carrying `imports`. Candidate: 8 objects, none in the cache | verified by experiment |
| 7 | `test_file_closure_paths` rows and bytes | 0 and 0: the table was never created, because Vitest never shut in these lives | verified by experiment; why, read in source code |

## 1. Method

- **Sandbox.** One boat.dev `large` sandbox (8 vCPU, 16 GB), `bx_rr9prn6e`. `model name` reads "AMD EPYC", cpu family 26, BogoMIPS 6290.54: the "EPYC Zen 5 server" class of `daemon-alloc.md`, the class of two of the research's four lean pairs (`l1b`/`l1l`, `l4s1`/`l4s2`). Node 26.13.0. Created 13:00Z, deleted 18:58Z.
- **Replay.** `probes/daemon-busy/`'s, unchanged from `daemon-alloc.md`. The repository is `git archive squeal--v0.1.735` as one commit, so the edits select the same test files as there. The seed is the release daemon of the main checkout running `squeal run --all --wait` once: 2,592 test files in 22.7 min. A few tests fail because the archive has no git history (8 known failures midway, such as `no squeal--v* tag is an ancestor of HEAD`), the same in every life and in the research's seeds. Each life is `life2.sh` with `SHORT=1`. It starts a fresh worktree and the daemon as `ensure` starts it. Then it makes three edits (fan-out 97, 229 and 693 closures), each answered by `status --wait`, with 20 s after each answer and no commit. A life took 25 to 29 min wall.
- **Builds.** Each version's whole `plugins/claude-code` (`git archive` at the tag or commit) with `patch2.mjs squeal.mjs gc`. The `gc` layer only observes: `perf_hooks` collections and `process.memoryUsage()` every 5 s, on the daemon's stderr. Before each life `chain3.sh`/`chain4.sh` copies that version's plugin in place. The CLI that asks `status --wait` and the daemon are then one version.
- **Pairs, order alternated.** a1: 0.1.737 then d93bbe9768. b1: release first. b2: candidate first. b3: release first. b4: candidate first. t5: release first, `snap` (`snap.mjs` after the start and at the end). The other pairs ran with no inspector.
- **Measures.** `gc-phases.mjs` and `table.mjs`: the settled heap is the last `DMEM` heap-used before the end mark, after Squeal's idle GC (`forcedGcMs` in `out/table.tsv`: 97 to 198 ms at idle in every life). RSS at the end and peak are `/proc/<pid>/status` VmRSS and VmHWM at the end mark. Main-thread CPU is the daemon's `/proc/<pid>/task/<pid>/stat` ticks from the first edit to the end. `snap-summary.mjs` summarized the snapshots. So did `snap-who.mjs`, the same with array indices and object ids folded out of the retainer chains, so that `--who` counts per chain. `cpaths.mjs` reads the store's `test_file_closure_paths` read-only before and after each life of the second set.

## 2. The pairs (verified by experiment)

Release 0.1.737 → candidate. MB unless stated. Main thread = the three edits. MC = mark-compact collections in the edits. Pause = the longest collection pause in the edits.

| Pair (first) | Settled heap | RSS end | RSS peak | Heap peak | Main thread, s | MC | Pause, ms |
|---|---|---|---|---|---|---|---|
| a1 (rel), d93bbe9768 | 460.5 → 187.5 | 764.0 → 458.8 | 997.8 → 788.8 | 646.4 → 465.6 | 69.13 → 57.59 | 343 → 556 | 104.7 → 55.7 |
| b1 (rel) | 409.6 → 187.9 | 701.8 → 462.3 | 854.6 → 789.4 | 513.2 → 388.3 | 62.92 → 56.39 | 443 → 569 | 93.5 → 58.2 |
| b2 (cand) | 449.7 → 187.3 | 754.1 → 465.4 | 823.2 → 805.6 | 477.2 → 494.3 | 66.75 → 57.53 | 446 → 618 | 141.3 → 52.5 |
| b3 (rel) | 410.1 → 190.7 | 690.4 → 452.5 | 875.5 → 781.0 | 533.7 → 464.8 | 66.78 → 57.56 | 416 → 555 | 87.7 → 74.2 |
| b4 (cand) | 420.5 → 187.5 | 725.7 → 446.6 | 840.9 → 815.6 | 509.2 → 423.3 | 65.10 → 64.80 | 448 → 626 | 105.8 → 64.2 |
| t5 (rel), snapshots | 409.6 → 187.6 | 1120.8 → 917.7 | 1300.1 → 1256.2 | 468.3 → 467.7 | 70.29 → 63.62 | 474 → 592 | 129.0 → 58.3 |
| **Median b1 to b4** (range) | 415.3 (409.6–449.7) → 187.7 (187.3–190.7) | 713.8 (690.4–754.1) → 457.4 (446.6–465.4) | 847.8 (823.2–875.5) → 797.5 (781.0–815.6) | 511.2 → 444.1 | 65.9 (62.9–66.8) → 57.5 (56.4–64.8) | 444.5 → 593.5 | 99.7 → 61.2 |
| **Median b1 to t5** (range), settled heap | 410.1 (409.6–449.7) → 187.6 (187.3–190.7) | | | | 66.8 → 57.6 | 446 → 592 | 105.8 → 58.3 |

- **Settled heap.** The candidate settles at 187.3 to 190.7 MB in all six of its lives, a spread of 3.4 MB. The release settles at 409.6 to 460.5 MB. The first build (pair a1) and the repaired one land on the same value: the repair's table changes nothing in these lives (section 4).
- **RSS.** At the end it drops by about as much as the heap (−238 to −289 MB): the pages go back. The peak drops less (−18 to −95 MB), because it comes in the edits, before the cache is full.
- **CPU and collections.** As in the research: more full collections (+126 to +178), each marking about half the heap. The longest pause is shorter (99.7 → 61.2 ms median) and the edits' main thread is lower by 0 to 14%. Collection pauses in the edits are up by 0.1 to 0.9 s (4.6 → 5.1 s). The release's spread is narrower than in `daemon-alloc.md` (62.9 to 70.3 s here, 73.5 to 141.0 s there), so the CPU difference is visible but small. Pair b4 (−0.5%) shows it is not certain in every life.
- **Snapshots add RSS.** The snapshot pair's RSS at the end is 400 to 460 MB above the plain pairs' in both versions (the inspector's copy). Its RSS difference (−203 MB) is not used in the medians.

## 3. What the heap still holds (verified by experiment)

End-of-life heap snapshots of pair t5 (`out/snap/`):

| | 0.1.737 (t5r) | 8b7b4aa636 (t5c) |
|---|---|---|
| Live after the start / at the end (self sizes) | 162.5 / 459.2 MB | 160.1 / 237.2 MB |
| Strings / bytes in repeated copies | 192.1 MB / 151.8 MB | 60.9 MB / 20.8 MB |
| Objects with `.sha1` | **566,428**: 336,547 under `closures` → `Map` → closure `.imports` → `Array`; 229,873 under `Map` → closure `.imports` → `Array.elements` (the backing store of larger import arrays; the five-level chain stops at the `Map`, so its owner is inferred to be the same cache); 7 in a runner environment entry; 1 in Node | **8**: 7 in a runner environment entry (`environment` → `.imports`), 1 in Node's crypto module |
| Closure objects with `.imports` in `CompositeGate`'s cache (`WeakMap` member entry → `closures` → `Map`) | 1,077 | 0 (the 889 objects with `.imports` under that cache in the candidate, and 290 in the release, are `packages` entries: a package manifest's own `imports` field) |
| String held by `.sha1` | 30.3 MB (566,427) | none in the top retainers |

`CompositeGate` no longer keeps any `{ path, sha1 }` import entry. The release's count (566,428) equals the research's on 0.1.735 (566,427): the import lists are the same, only the watcher's share of the heap changed in between.

## 4. `test_file_closure_paths` (verified by experiment; read in source code)

Before and after each of the ten lives of the second set, `cpaths.mjs` read `{"exists":false}` (`out/cpaths/`). The table was never created. At `8b7b4aa636`, `writeClosurePaths` (`src/core/store/import-edges.ts`, about line 352) runs `CREATE TABLE IF NOT EXISTS test_file_closure_paths` only before the first path list it stores. It stores one only for a closure answered from the cache while Vitest is shut, and only when the key holds no stored walk. In this replay Vitest never shut: every closure came from the open runner. So the measured cost of the repair here is 0 rows and 0 bytes, and its memory effect is none (pair a1 against the first build settles at 187.5 MB, the five repaired lives at 187.3 to 190.7 MB). A life where Vitest is shut (deferred, or a dormant remote lane) was not measured.

## Recommendation for Squeal

The product build delivers the research's memory saving in full: about 222 MB less settled heap and about 260 MB less resident memory per daemon after the replay, at no CPU cost (−12% median, 0 to −14%). The closure cache keeps no import entries. On this measurement, nothing argues against landing row 025-42.

## Open questions

- A life with Vitest shut (a deferred runner or a dormant remote lane), where `test_file_closure_paths` is written, was not run. Its rows, bytes and heap are not determined.
- The ~55 MB lower base of 0.1.737 against 0.1.735 is inferred to be the directory-only watcher (rows 025-36 to 025-39). It was not traced.
- Remote lives were not run, here or for the research's `lean` layer.
- One sandbox and one CPU class only, as the brief asked.

## Sandbox and cost

| Id | Used for | CPU class (BogoMIPS) | Billed seconds | Cost |
|---|---|---|---|---|
| `bx_rr9prn6e` (`large`, 8 vCPU, 16 GB, double rate) | seed, pair a1, pairs b1 to b4 and t5 | 6290.54, EPYC Zen 5 server | 42,937 (13:00:07Z to 18:57:57Z, `boat usage` just before deletion) | **$0.429** |

Deleted with `boat delete bx_rr9prn6e --yes` at 18:58Z. It was no longer in `boat list` afterwards. The three planned pairs a2 to a4 and the snapshot pair s5 against `d93bbe9768` never ran. The coordinator dropped them for the repaired build.

## Sources

- Bundles: `plugins/claude-code` at `squeal--v0.1.737` (`87f154fe04`), `d93bbe9768` and `8b7b4aa636`; `git diff squeal--v0.1.737 d93bbe9768 -- plugins/claude-code/dist/cli/squeal.mjs` (version string and `withoutImports`).
- Code at `8b7b4aa636`: `src/core/daemon/composite-gate.ts` (`withoutImports`), `src/core/store/import-edges.ts` (`CLOSURE_PATHS_TABLE`, `writeClosurePaths`).
- Prior work: `daemon-alloc.md` sections 1, 2.5 and 3 (the `lean` layer, `probes/daemon-alloc/out/lives.tsv` and `snapshots.txt`), `daemon-busy.md`.
- Raw summaries: `probes/closure-cache-heap/out/` (`table.tsv`, `gc/<life>.json`, `snap/`, `cpaths/`, `seed-phases.jsonl`).
