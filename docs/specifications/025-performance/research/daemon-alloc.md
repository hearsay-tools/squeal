# What a daemon allocates, the 100 ms process check, and work whose result is thrown away

Researcher, 2026-12-02. Brief: `daemon-alloc-brief.md` (commit `c139cd3c3a`). Squeal **0.1.735** (the `squeal--v0.1.735` tag, `77fcaacd62`, its committed `plugins/claude-code` bundle), Node 26.13.0. Every daemon, test and profile ran on boat.dev sandboxes; on this host only reading source, git history and the sandboxes' summaries, no daemon, no signal. Probes: `probes/daemon-alloc/` (README there). The replay is `probes/daemon-busy/`'s: one checkout of this repository at a pinned commit, three scripted edits (an edit that selects 167 test files, one that selects fewer, one that selects most), a commit and an idle minute; a "local" life runs the tests on the sandbox, a "remote" life sends them to a fake `ssh` remote on the same sandbox. This file proposes; it does not decide.

## The numbers for the decision

| | Local life (tests run on the machine) | Remote life (results from a remote) | Tag |
|---|---|---|---|
| Bytes allocated, start to idle, 459 test-file results | **17.7 GB** (17.68 to 17.87; EPYC 6290, 9950X class) | **16.45 GB** (16.41 to 16.56; class 6500, Zen 4c) | verified by experiment |
| Garbage collection: pauses / in a CPU profile | 7.7 to 8.7% / 16 to 40% of the main thread | 7.0 to 7.4% / not measured | verified by experiment |
| Full collections while three edits' results arrive | 341 to 426, each marking a 400 to 550 MB live heap | 80 to 126 | verified by experiment |
| Heap after the idle GC / RSS at the end | 464 to 536 MB / 732 to 874 MB | 518 to 564 MB / 904 to 925 MB | verified by experiment |
| **The 100 ms process walk**, over the three edits | **198 to 333 s of the daemon's CPU, 0.13 to 0.16 of a core; without it 49 to 62 s, 0.03 of a core** (−75 to −85%; main thread −59 to −77%; full collections 341 to 426 → 30 to 31) | the combined option with 1 s looks: main thread −30 to −50% | verified by experiment |
| Test-process threads at normal priority today | about 3,500 to 4,100 V8 worker threads a life, each for its process's whole life (up to 75 s); with priority set at spawn 0 to 5 | none (no local test process) | verified by experiment |
| **The closure cache without `imports`** | settled heap **−220 MB** (464 to 467 → 242 to 246 MB, four pairs), RSS at the end −196 to −264 MB, CPU −3 to −11% | not run | verified by experiment |
| Counted work thrown away or repeated | | 4.4 s a life (4.6% of its main thread; class 7100) | verified by experiment |

In one paragraph: a daemon running tests locally spends most of its CPU looking for its test processes. Every 100 ms, in the daemon and again in each runner host, it reads `/proc` to find new Vitest processes and lower their priority; the daemon's copy also scans every process on the machine about once a second and re-walks what the host already lowered (11,422 of the 11,462 processes it lowers a life were at `nice` 10 already). Lowering each test process as it is spawned and dropping the walks cut the daemon's whole CPU over the replay's three edits by three quarters, took the full garbage collections from about 390 to 30, and also lowered the test processes' threads, which today keep normal priority for their whole life. Memory is a separate lever: a cache of every runner closure keeps every import list, the largest thing in a settled heap; dropping the import lists from it saves 220 MB a daemon at no CPU cost. The wasted work the counters found is real but small: about 4.4 s of a remote life, no single place above 1 s.

## Answers

| # | Question | Answer | Tag |
|---|---|---|---|
| 1 | What allocates | 17.7 GB a local life, 16.45 GB a remote one. Local: the watcher 30%, keying 17%, the process walks 14%, the store 6%, the runner protocol 5%; remote: keying 19%, the watcher 16%, the remote lane (protocol, blob cache, tree) 16%. The cost is many full collections (one per 0.2 s of main thread while results arrive), each marking 400 to 550 MB, triggered by V8's old-generation limit, not by Squeal's forced GCs (15 of 177). Longest pause 99 to 228 ms in an edit; Squeal's last-resort GC 114 to 426 ms at idle. The sampler adds 8% (1 to 15%) main-thread CPU (section 2). | verified by experiment |
| 2 | What would cut it | Priority at spawn with no walk: daemon CPU −75 to −85%, full collections −92%. The closure cache without `imports`: settled heap −220 MB. A key memo kept per test file: 1,817 hits a life, two pairs −11 to −13%, one +43%: not settled. `toAbsolute` fast path, the repeated-statement skips and a larger heap step: within the replay's spread or small (section 3). None changes selection or results. | verified by experiment |
| 3 | The 100 ms process check | It holds 001 D11 (every test process at `nice` 10) for Vitest's forks, which Squeal does not spawn. Since spec 021 the forks are a runner host's children, the host runs at `nice` 0 and walks them, and the daemon walks them again as "orphans". Linux only; nothing runs on macOS, where Vitest's forks keep normal priority. It misses every thread a fork already has: about 3,500 V8 worker threads a life stay at normal priority. Cheapest safe form: set the priority as the process is spawned (or start the host at `nice` 10) and drop both walks (section 4). | verified by experiment; read in source code |
| 4 | Thrown-away and repeated work | 14 counted places plus 12 found by reading; the largest: import walks compressed again or for nothing (0.9 s a remote life, part of it row `stored-walk-skip-encode`'s), the consumers poll (0.4 to 0.7 s), result reads (0.3 to 0.6 s, not safe to skip), `ensureCheckId` (0.3 s, 60,294 inserts that store nothing), `meta` reads (0.3 s) (section 5). | verified by experiment |
| 5 | The answer | Section 6. | |

## 1. Method

- **Lives.** Fifteen `large` sandboxes (8 vCPU, 16 GB): two seeds (local `L`, remote `R`) and their forks, each fork a copy of a seeded worktree and store. Lives, by name (the first letter says local or remote; "short" = `SHORT=1`):
  - Local full lives: `l1h`, `l2h`, `l3h` (allocation sampling), `l1n`, `l2n`, `l3n` (none), `l4w` (counting), `l4c` (CPU profile).
  - Local short lives, in pairs on one sandbox: `l1b`/`l1o`/`l1w`/`l1l`/`l1m` (EPYC 6290), `l2b`/`l2o`/`l2w`/`l2l`/`l2m` and `l3b`/`l3o`/`l3w`/`l3l`/`l3m` (9950X class), `l4s1`/`l4s2` (snapshots), `l4k`, `l4p` (EPYC 6290), `l5a`/`l5p`/`l5k`/`l5s`/`l5g`/`l5h` (9950X class), `l6a2`/`l6k`/`l6p` and `l8a` (CPU profiles, Zen 4c), `l7a`/`l7k`/`l7p` (CPU profiles, 9700X class; this sandbox's disk was slow: 25.7 s of `l7p`'s profile is in a blocking checkpoint). `l6t` (`--trace-gc`) ran no test and is not used. `l8p`, `l8k2`, `l8a2` and `r10` ran but were not collected.
  - Remote full lives: `r1`, `r3`, `r5` (sampling), `r2`, `r4`, `r6` (none), `r7` (counting), `r8` (CPU profile and `--trace-gc`), `r9`, `r11` (`wastefix`); short: `r12` (counting with `wastefix`). Remote forks taken mid-life (their start is not comparable, their edits are): a base, the combined option and the combined option with sampling on each of three sandboxes (Zen 4c, 9950X, 9700X class).
- **Patched bundles.** `patch2.mjs` writes `squeal-<variant>.mjs` next to the release bundle from layers joined with `+`. `gc` only observes: one line per batch of `perf_hooks` `gc` entries and a memory line every 5 s, in the daemon process. `waste` counts every SQL statement (calls, ms, rows changed, repeated parameters, reads that return what the same read returned last time) and every `deflateRawSync`, `inflateRawSync` and `createHash` by bundle line; it costs CPU, so its lives give counts, not times. `low` counts the 100 ms looks, and for each process a look lowers whether it was still below `nice` 10 (exposed, with its age) or already at 10 (inherited). The options of questions 2 to 4 are layers too (`options.mjs`).
- **Profiles.** Allocation sampling through the inspector (`hprof.mjs`, every 32 KB, objects later collected included, one profile per phase); CPU profiles (`probes/watcher-cpu/prof.mjs`); heap snapshots at the end of the start and of the life (`snap.mjs`); `--trace-gc` for the reason of each collection. `threads.mjs` reads every 2 s the `nice` of every thread of every process carrying Squeal's run mark.
- **Main-thread CPU** is the daemon's own `/proc/<pid>/task/<pid>/stat` ticks at each phase mark; garbage-collection pauses are the `perf_hooks` entries; "busy" in a CPU profile is every non-idle sample, garbage collector included.
- **CPU class.** Sandboxes of one type land on different hosts; each is named by its BogoMIPS: 8584 = Ryzen 9950X class, 7586 = 9700X class, 7100 and 6500 = server parts not named here, 6290 = EPYC Zen 5 server, 5100 = Zen 4c. A comparison is always within one sandbox or one class.

## 2. What allocates (question 1)

### 2.1 How much, and when (verified by experiment)

Local lives, start to idle, three runs each: `l1n` (EPYC 6290), `l2n` and `l3n` (9950X class 8584) without a profiler; `l1h`, `l2h`, `l3h` the same machines with allocation sampling. 459 test-file results a life (167, 0 to a few, and the rest of the three edits' selections; equal in every life).

| | Median (range) |
|---|---|
| Bytes allocated a life (sampling) | **17.7 GB** (17.68 to 17.87): the start 4.4 GB, edit 1 4.7 to 4.8, edit 2 2.4 to 2.5, edit 3 5.3 to 5.4, the commit 0.2, the idle minute 0.1 |
| Per test-file result | 38.6 MB |
| Per second of main-thread CPU | about 190 MB |
| Main-thread CPU a life, no profiler | 85.5 s (84.6 to 93.9) |
| Garbage-collection pauses (`perf_hooks`) | 7.5 s (6.5 to 8.2), 8.7% (7.7 to 8.7) of main-thread CPU |
| Garbage collector in a CPU profile (pauses plus the incremental marking steps between them) | 16 to 40% of busy in the release's four profiled lives (`l4c` 40%, EPYC 6290; `l8a` 28% and `l6a2` 27%, Zen 4c 5100; `l7a` 16%, 9700X class); `daemon-busy.md` measured 27 to 35% |
| Full collections (mark-compact) in the three edits | 390 (368 to 392), one per 0.2 s of main-thread CPU while results arrive |
| Scavenges in the three edits | 960 to 1,260; 1.7 to 2.5 s of pauses |
| Longest pause in the edits | 151 ms (99 to 228); Squeal's own last-resort GCs at idle: 114 to 426 ms each |
| Heap in use at its peak / after the idle GC | 537 MB (523 to 583) / 533 MB (523 to 536) |
| RSS at its peak / at the end | 933 MB (920 to 941) / 857 MB (838 to 874) |
| The allocation profiler's own share | main-thread CPU +8% (+1 to +15%) with sampling on, same bytes and phases (the three pairs) |

### 2.2 Which collections cost the time (verified by experiment)

- **Many full collections, each marking the whole live heap.** In every edit, one incremental mark-compact runs per 0.17 to 0.2 s of main-thread CPU. Their pauses are short (median under 10 ms, the longest 99 to 228 ms), but each one first marks the 400 to 550 MB live heap in small steps on the main thread. Those steps are in the profile's "(garbage collector)" and not in `perf_hooks`: that is why the pauses are 8% and the collector 16 to 40%.
- **Why so many.** `--trace-gc` on the remote life `r8` (7100 class): 158 of 177 mark-compacts read "finalize incremental marking via task; GC in old space requested", 4 "via stack guard", 15 are Squeal's own forced GCs ("testing", the last-resort flavor runs three passes, 128 to 164 ms each, at a 465 MB heap freeing 0.1 MB). None says external memory. On average one frees 17 MB. So V8 reaches its old-generation limit every few tens of MB of promoted data: a high allocation rate on a large live heap (inferred from V8's reason text; the limit's arithmetic is V8's own heuristic, not traced). Every byte less of live heap makes each of these collections cheaper, and every byte less promoted makes them rarer.
- **Not Squeal's forced GCs.** They are 15 of 177, at idle or once a minute at most (`idle-gc.ts`, `BUSY_GC_EVERY_MS`).
- The local `--trace-gc` life (`l6t`) is not usable: the flag reaches the runner host too, whose trace lines then break its protocol ("the vitest runner host wrote a protocol line that does not parse"), so no test ran. A probe artifact, not a product defect.

### 2.3 The ten largest allocators, local life (verified by experiment)

By the nearest bundle module up the stack (`analyze-heap.mjs`), the three lives `l1h`, `l2h`, `l3h` (each within 0.4 points of the others):

| # | Module (and the frame that allocates) | Share | What it allocates |
|---|---|---|---|
| 1 | `daemon/terminate.ts` (`lifeOf`, `statOf`, `childrenOf`) | 10.4 to 10.5% | strings of `/proc/<pid>/stat` and `task/*/children` read every 100 ms, split into arrays: the process walk |
| 2 | chokidar `handler.js` | 8.2 to 8.5% | `fs.watch` handles, `lstat` results and path strings for every directory it watches and rescans |
| 3 | no bundle frame (Node internals called from timers and streams) | 6.5 to 6.8% | buffers and strings of `fs` and `child_process` |
| 4 | `watcher/candidates.ts` (`statReconcilePaths`) | 6.0 to 6.4% | path strings and `lstat` results for every changed path |
| 5 | `runner-host/protocol.ts` (`push`) | 5.4% | the runner host's protocol lines, concatenated and split |
| 6 | chokidar `index.js` (`normalizePath`) | 5.0 to 5.3% | normalized path strings |
| 7 | `scheduler/keying.ts` | 4.4 to 4.5% | closures and key inputs per test file |
| 8 | `store/connection.ts` (`get`, `all`) | 4.0% | rows read from the store |
| 9 | `keys/observed.ts` (`hashOf`) | 3.4 to 3.8% | hash inputs and digests |
| 10 | `daemon/escaped.ts` (`descendantsOf`, the orphan scan) | 3.2 to 3.5% | every `/proc/*/stat` on the machine, read about once a second |

Then `watcher/stat-chunks.ts` 3.1 to 3.5%, `keys/key-index.ts` 2.7 to 2.9% (`keyOf`), `keys/closure.ts` 2.7 to 2.8%, readdirp 2.5%, `store/import-edges.ts` 2.4% (`encodeImports`), `hash/hasher.ts` 1.9 to 2.0%, `fs/paths.ts` 1.6 to 1.9% (`toAbsolute`). Grouped: **the watcher 30%** (chokidar, readdirp and Squeal's candidates, stat chunks and paths), **keying 17%**, **the process walks 14%**, the store 6%, the runner protocol 5%. By Node module, `node:path` (`resolve`, `join`) is 14% of all bytes, called from the watcher and keying.

### 2.4 Remote life

Remote lives (tests run by the fake `ssh` remote; the daemon receives results), three with sampling: `r1`, `r5` (class 6500), `r3` (Zen 4c 5100); three without: `r2`, `r6` (6500), `r4` (5100).

| | Median (range) |
|---|---|
| Bytes allocated a life | **16.45 GB** (16.41 to 16.56) |
| Main-thread CPU a life, no profiler | 89.5 s (83.9 to 124.2) |
| Garbage-collection pauses | 7.3% (7.0 to 7.4) of main-thread CPU |
| Full collections in the three edits | 99 (80 to 126): a fourth of a local life's; the remote life runs no process walk |
| Longest pause in the edits | 193 ms (141 to 196) |
| Heap in use after the idle GC / RSS at the end | 526 MB (518 to 564) / 920 MB (904 to 925) |

The ten largest by nearest bundle module (each within 0.3 points across the three): `runner-host/protocol.ts` 9.9 to 10.1% (`push`: each protocol line joined and `JSON.parse`d, the results, closures and import lists the remote sends); Node internals with no bundle frame 8.2 to 8.5%; `watcher/candidates.ts` 7.2 to 7.5%; `scheduler/keying.ts` 4.7 to 4.9%; `store/connection.ts` 4.4 to 4.5%; `watcher/stat-chunks.ts` 3.5 to 3.7%; `keys/observed.ts` 3.4 to 3.6%; `daemon/terminate.ts` 3.4 to 3.7%; `remote/blob-cache.ts` 3.4%; `keys/key-index.ts` 3.0 to 3.1%. Then `remote/tree.ts` 3.0%, `keys/closure.ts` 2.9 to 3.0%, `store/import-edges.ts` 2.6%, `fs/paths.ts` (`toAbsolute`) 2.0 to 2.2%. Grouped: **keying 19%**, **the watcher 16%**, **the remote lane (protocol, blob cache, tree) 16%**, the store 7%, the process walks 3.5% (git and `ssh` children; no test process to walk).

### 2.5 What stays allocated: the settled heap (verified by experiment)

Heap snapshots of local short lives (`out/snapshots.txt`): 223 to 224 MB live after the start, 521 to 522 MB at the end of the three edits (`l5s` 9950X class, `l4s1` EPYC 6290). Of the growth:

- 156 MB are copies of strings already in the heap: `"src/core/keys/reverse-index.ts"` alone 69,891 times.
- 566,427 objects `{ path, sha1 }` (43 MB of their strings). Their retainers: `CompositeGate`'s closure cache (`composite-gate.ts:94`, `closures.set(id, closure)`) keeps every closure a runner returned with its `imports`, the direct imports of every module it walked. About 400 closures after the start, about 1,400 at the end: each edit re-resolves closures and the cache keeps each new one.
- The cache is read only when the runner is shut (deferred, or a remote lane dormant; spec 026 D1.2), and then only for the closure's paths, not its imports: keying already drops `imports` from what a worktree keeps (spec 021 D21.1, `keying.ts:95-106`, "no key reads them").

## 3. What would cut the allocation (question 2)

Each option is a layer on the release bundle (`options.mjs`) and was run on the replay beside the release on the same sandbox. Short lives (`SHORT=1`: each edit ends 20 s after its answer, no commit) compare the three edits' main-thread CPU, 459 test-file results each.

**A warning on the baseline.** The release's own short lives vary more than the options do: 73.5, 79.8, 104.3, 112.9, 115.2 and 141.0 s of main-thread CPU for the same three edits (EPYC 6290 and 9950X class); the full lives' edits 77.9 to 85.9 s. The spread is the walk's (section 4): every option below that slows the looks lands at 50 to 66 s. So the pairs are compared, and their medians named, not single differences.

| Option | Can it change selection or delivery? | Main-thread CPU, the three edits: release → option | Full collections in the edits | Heap after the idle GC | RSS end | Tag |
|---|---|---|---|---|---|---|
| **lean**: the closure cache keeps no `imports` (`composite-gate.ts:94`) | Selection no: no key reads imports. One effect: while a runner is shut, an import re-walk gets the cached closure without imports and records no import graph for it; the graph stored at the walk stays (`import-rewalk.ts:108`; inferred) | 73.5 → 71.0 s (`l1l`), 79.8 → 77.6 s (`l4s2`, snapshots taken), EPYC 6290; 112.9 → 100.0 s (`l2l`), 141.0 → 134.4 s (`l3l`), 9950X: −3 to −11% | 380 → 477, 396 → 512, 426 → 432, 341 → 553: more, each marking half the heap | **464 to 467 → 242 to 246 MB** in all four pairs; live at the end 521 → 300 MB | **766 → 502, 764 → 568, 732 → 558 MB** | verified by experiment |
| **keymemo + abspath**: `KeyIndex.keyOf` reuses the key while every input string is equal (memo on the `Keyed` record); `toAbsolute` joins with `/` when both parts are already normal | No: the same inputs give the same key; `toAbsolute`'s output was checked equal to `path.join`'s on 12 cases | 79.8 → 74.8 s (`l4s1`/`l4k`, EPYC 6290, one pair). **The memo never hit** (0 hits in every life: the record is made again when a closure is set again), so this pair measures `abspath` alone, within the release's spread | 396 → 347 | 465 → 478 MB | | verified by experiment |
| **keymemo2**: the same memo, kept in a map by test file and environment hash | No (same inputs, same key; inferred from `keyFromSegments` reading only them) | on top of spawn + no walk, to stay clear of the walk's spread: 29.8 → 25.8 s (EPYC 6290), 40.2 → 35.8 s and 31.9 → 45.5 s (9950X); 1,817 hits a life. Two pairs −11 to −13%, one +43% with its start also 4 s slower: not settled | 31 → 29, 31 → 36, 30 → 28 | 500 to 510 → 485 to 504 MB | 787 to 821 → 788 to 814 MB | verified by experiment |
| **spawn**: a marked child is set to `nice` 10 as `spawn()` returns, in the daemon and the runner host; the looks every 1 s | No for selection or results. Priority: see section 4.4 | 104.3 → 62.8 s (9950X), 106.5 → 75.8 s (9700X), 169.2 → 140.6 s (Zen 4c), all with the counting layer; without it 79.8 → 49.5 s (`l4s1`/`l4p`, EPYC 6290; the daemon process 206 → 117 s) | 363 → 215, 396 → 183 | 466 → 467 MB | 821 → 790 MB | verified by experiment |
| **keymemo + abspath + spawn** (the memo never hit: in effect abspath + spawn) | as above | local: 73.5 → 49.9 (EPYC 6290), 112.9 → 57.8 and 141.0 → 65.5 (9950X): median −49% (−32 to −54%); remote (forked mid-life, edits only): 86.6 → 60.8 (Zen 4c), 43.0 → 26.2 (9950X), 72.5 → 36.6 (9700X): median −39% (−30 to −50%) | local 380 → 168, 426 → 190, 341 → 153; remote 92 → 54, 84 → 38, 92 → 58 | local 465 to 467 → 476 to 479 MB; remote 467 to 473 → 481 to 509 MB | local 732 to 766 → 763 to 841 MB | verified by experiment |
| **wastefix** (question 4, rows 4 and 9) | No | Not measurable: in the counting life the statements it removes took 0.42 s a remote life; the two remote pairs (class 6500) moved +16.8 and +8.9 s with the start, which the option does not touch, also +5 s: drift between lives on one sandbox, larger than the option. The counting life `r12` shows the repeats gone: 0 repeated `checks` inserts (37,157 in `r7`) and 0 repeated touches (10,371) | 80 → 81, 99 → 89 | 564 → 568, 526 → 536 MB | 925 → 927, 904 → 911 MB | verified by experiment |
| **spawn + no walk** (section 4.4) | No for selection or results | 73.5 → 29.8, 112.9 → 40.2, 141.0 → 31.9 s: −59 to −77%; the daemon process −75 to −85% | 341 to 426 → 30 to 31 | 465 to 467 → 500 to 510 MB | 732 to 766 → 787 to 821 MB | verified by experiment |
| **A larger heap step** (`--heap-growing-percent=50`, a V8 flag, no code) | No | 73.6 → 79.0 s main thread, but the daemon process 190.9 → 155.9 s (`l5h`/`l5g`, 9950X, one pair): less work on V8's helper threads; the main thread within the spread | 383 → 172 | 466 → 464 MB | 797 → 765 MB (peak 948 → 905) | verified by experiment |

- **What cuts CPU is not cutting bytes alone.** The two allocators named first in section 2.3, the walk and the watcher, are also the two largest CPU costs; cutting the walk's looks (spawn, back off, no walk) is the only measured option that moves the daemon's CPU by more than the release's spread. It also takes the full collections from about 390 to 30 (no walk), because its per-look sets and strings live a few hundred ms, long enough to be promoted.
- **What cuts memory is the closure cache.** Dropping `imports` from it takes the settled heap from 464 to 467 MB to 242 to 246 MB in four pairs (EPYC 6290 and 9950X class), and the RSS at the end by 196 to 264 MB, at the same or slightly lower main-thread CPU (−3 to −11%). Full collections become more frequent but each marks half the heap. For many idle worktrees this is the memory lever: the cache grows with every re-resolved closure and stays until the daemon stops.
- **Options that cannot change selection or delivery:** lean (one effect while a runner is shut, above), keymemo and keymemo2 (same inputs, same key), abspath (same output), wastefix (the skipped statements change no row). The priority options change only when a process is lowered.
- **Not prototyped:** sending less on the runner protocol (10% of a remote life's bytes are the parsed results, closures and import lists); interning the repeated path strings (156 MB of copies at the end of a life; the cache's share of them goes with lean); the watcher (rows 025-36 to 025-40).

## 4. The 100 ms process check (question 3)

### 4.1 The rule and its history (read in source code)

- **The rule.** Spec 001 D11: every test process Squeal starts runs at `nice` 10; a run of priority `"low"` also gets `ionice -c 3` (019 D3). `"normal"` priority does not mean `nice` 0: it only leaves `ionice` out (`low-priority.ts:30-32`, 019 spec line 78).
- **Why a walk.** Squeal does not spawn a Vitest test process: Vitest's pool forks it, inside Squeal's process. So it cannot lower it as it spawns it, as it does for node:test, pytest and Jest (`lowerProcess` in `runners/process/group.ts:52`, `runners/jest/run/warm.ts:165`). Row 001-378 added the 100 ms look for the pool's forks; lowering from inside the test process (its recorder preload) was rejected because it works only while observing (001-378 notes). Then:
  - row 001-393 lowers what a fork already started;
  - row 001-437 walks each lowered fork again for 1 s, then once a second, because a child being cloned during a look keeps the old priority (a probe found 5 of 720 such children at `nice` 0, `11ec61ef44`);
  - review 001-401 S1 and wave-18 B1 added the scan for orphans: a fork whose parent exited leaves its children in the daemon's process group;
  - row 011-410 keeps the loop alive after errors.
- **Since spec 021 the topology changed.** Tests run in `squeal runner-host` processes, one per Vitest lane, children of the daemon (`channel.ts:56-70`). The forks are the host's children, and the host runs its own `lowerWhile` over them (`workers.ts:33-53`). The host itself runs at the daemon's priority, `nice` 0: it is spawned with no priority (`channel.ts:70`). No spec, row or note says why the host is not started at `nice` 10, which would make every fork inherit it (inferred: the walk predates the host; row 021-11's notes only say the daemon now looks at its own children).
- **The daemon still walks too.** Its `carriers` scan its process group for orphans: any member with the lane's mark whose parent is not the daemon (`escaped.ts:237-243`). The host's forks are such members. So the daemon walks the host's forks a second time (read in source code; measured in 4.2).
- **What a look reads** (`low-priority.ts:90-141`, `escaped.ts:175-243`, `terminate.ts:63-77`): `/proc/<self>/task` and each thread's `children` file; `/proc/<pid>/stat` for each child; `/proc/uptime`; `/proc/<pid>/environ` for each new child until it is 100 ms old; `/proc/<self>/stat` for the reaped children's page faults; when that count moved, at most once a second, every `/proc/*/stat` on the machine (64 a turn); for each fork in its first second and then once a second, its stat and its whole subtree (each process's 7 or so threads' `children` files, each descendant's stat); `getpriority` and `setpriority` for each new process; for a `"low"` run one `ionice` exec per batch.
- **macOS and other systems.** `lowerWhile` returns at once (`low-priority.ts:73`) and `carriers` returns nothing (`escaped.ts:176`): a Vitest test process is never lowered there, and a look costs nothing. `lowerProcess` has no platform check, so node:test, pytest and Jest processes are lowered at spawn there too. Not measured on a Mac (read in source code).
- **Threads.** On Linux `setpriority` on a pid changes that one thread (the man page `setpriority(2)`, "nice value" per thread in `sched(7)`; read in official docs). A thread made later copies the priority of the thread that makes it. Nothing in the code or docs handles the threads a test process already has when a look lowers it (read in source code).
- **Tests that pin it.** The only tight deadline: `test/daemon/low-priority.test.ts:141` expects a fork started 450 ms into a run, and its child 400 ms later, both at `nice` 10, so a look interval of about 400 ms or more breaks it. Line 161 pins the 1 s re-walk cadence. Every other priority test polls 3 to 20 s.

### 4.2 What it finds and what it misses (verified by experiment)

Life `l5a`, local, 9950X class (8584), the release's walk with counters (`gc+low`), 3,792 test processes seen:

| Process | Looks | Walks | Processes lowered | Still below 10 when found | Age then: median, max |
|---|---|---|---|---|---|
| Daemon | 15,821 | 35,877 | 11,462 | **40** (0.35%) | 30 ms, 60 ms |
| Runner host (the busy one) | 16,031 | 17,273 | 6,554 | 1,189 (18%) | 50 ms, 110 ms |

- The daemon's walk lowers almost nothing: 11,422 of its 11,462 processes were already at `nice` 10, lowered by the host's own walk. It is the host's work done again.
- The host's walk does its job for the main thread: no main thread ran at `nice` 0 longer than 110 ms.
- **It misses threads.** `threads.mjs` saw, in each life with the release's walk, about 3,500 to 4,100 `node-V8Worker` threads, about 900 `DelayedTaskScheduler` and 700 to 950 `SignalInspector` threads of test processes stay below `nice` 10 for as long as they were seen: up to 70 to 75 s, the whole life of the process (`l5a` 3,511 V8 workers of 3,792 processes, `l8a` 3,684 of 4,329, `l6k` 4,103 of 4,288). V8 runs its concurrent marking, sweeping and compiling on those threads. So today a part of every Vitest test process's CPU runs at normal priority for its whole life. This is a priority gap, not a wrong result.

### 4.3 What a look costs

| | Tag |
|---|---|
| One look's reads (`walkbench.mjs`, idle forked children with one child each, 7 threads each), EPYC 6290, median of four runs of 300 looks (range of the run medians): the carrier listing 0.068 ms (0.058 to 0.083), 0.081 ms (0.072 to 0.109), 0.114 ms (0.111 to 0.116) with 4, 8, 16 children; walking every child's subtree 0.19 ms (0.187 to 0.202), 0.34 ms (0.335 to 0.382), 0.65 ms (0.643 to 0.652). Linear in the children, about 0.04 ms a child. Other CPU classes not benched. The bench has none of the orphan scan's whole-machine reads, which dominate in a life (below) | verified by experiment |
| Spec 001 D11's own note: about 0.5 ms CPU a look with 8 children; with 12 workers about 3 ms a look in the first second, then 2.5 ms CPU a second | read in source code |
| The daemon's `lowerWhile` in a CPU profile, Zen 4c (5100), short local life: 15.5 s inclusive of 152.9 s busy (10.1%), of which the whole-machine orphan scan (`escaped.ts` `snapshot`) 8.4 s | verified by experiment |
| The host's walk is in another process, outside the daemon's profile: 16,031 looks a life; at the bench's 0.1 to 0.6 ms a look, 2 to 10 s of the host's main thread (inferred) | inferred |

### 4.4 Options

Each option was run as short local lives beside the release on the same sandbox: the three edits, 459 test-file results. "Daemon process" is every thread of the daemon (its `/proc/<pid>/stat` ticks), "main" its main thread. The longest time at normal priority is what the counting layer (`low`) and the thread sampler (`threads.mjs`, every 2 s) saw.

| Option | Daemon main thread, three edits | Daemon process, all threads | Full collections | Longest a test process's main thread ran at normal priority | Threads of test processes at normal priority | Tag |
|---|---|---|---|---|---|---|
| **The release** (100 ms looks, the host's walk and the daemon's) | 73.5 to 141.0 s, median 108 (six lives, EPYC 6290 and 9950X class) | 198 to 333 s (four lives) | 341 to 426 | 110 ms (the host found 1,189 of its 6,554 processes still at `nice` 0, median age 50 ms) | about 3,500 to 4,100 V8 worker threads a life, each for its process's whole life (seen up to 75 s) | verified by experiment |
| **Back off**: 100 ms for a run's first 2 s, then 1 s | 104.3 → 60.2 (9950X), 106.5 → 60.6 (9700X), 169.2 → 119.7 (Zen 4c) | 256.6 → 145.0 (9950X) | 363 → 206 | **1,000 ms** (host 1,023 found at `nice` 0, median 260 ms; daemon 341, at most 990 ms) | unchanged (4,103 V8 workers, `l6k`) | verified by experiment |
| **Priority at spawn**, looks every 1 s | 104.3 → 62.8 (9950X), 106.5 → 75.8 (9700X), 169.2 → 140.6 (Zen 4c) | 256.6 → 148.0 | 363 → 215 | **0** for the pool's forks: 1,234 forks lowered as spawned, no look found one below 10 (`l5p`) | 0 to 5 threads, at most 6 to 8 s (`l5p`, `l6p`, `l7p`) | verified by experiment |
| **Priority at spawn, no walk** (no look, no orphan scan, in the daemon and the host) | **73.5 → 29.8** (EPYC 6290), **112.9 → 40.2**, **141.0 → 31.9** (9950X): −59 to −77% | **198 → 49, 283 → 61, 333 → 50**: −75 to −85% | 341 to 426 → **30 to 31** | 1 process of 3,560 to 3,757 seen once below 10 (under 2 s) | 5 threads, 2 to 4 s | verified by experiment |
| One walk shared by all lanes (the daemon stops walking the host's forks) | not built: at most the no-walk row's saving | | | the 40 processes a life the daemon found first, by 60 ms more | unchanged | inferred |
| **The runner host started at `nice` 10** (it lowers itself before Vitest starts a pool) | not built: the no-walk row's saving, without the race between `spawn()` returning and the child's first threads | | | 0: every fork and every thread copies the host's priority | 0 | inferred from `sched(7)` and the runs above |

- **The walk is the daemon's largest single cost while tests run locally.** Removing it cuts the daemon's whole CPU over the three edits by three quarters, and its main thread by 60 to 77%. The CPU profile credits `lowerWhile` with only 10 to 11% of busy main-thread time (`l6a2` 15.3 s of 143 s, Zen 4c): most of its cost is elsewhere, in the asynchronous reads of every `/proc/*/stat` and `environ` on the libuv threads, and in the garbage its per-look `Set`s and strings promote to the old generation, which is what drives the full collections (390 → 30). The edits did not take longer: 1,526 → 1,562 s, 1,863 → 1,788 s, 2,078 → 1,621 s of wall time.
- **What a user could notice.** Under the no-walk form, test processes' threads also run at `nice` 10, so the tests load the user's own work less than today. The risk is a test process Squeal's mark does not reach at spawn: one process in 3,600 was seen at normal priority once, under 2 s. With the host itself at `nice` 10 there is no such race; its own main thread (Vitest's orchestration and the protocol to the daemon) would then also yield to the user's work, so on a busy machine results may arrive later. That was not measured: it needs load, and this research makes none.
- **macOS.** Nothing changes there: no walk runs today and Vitest's forks run at normal priority. A host started at `nice` 10 would lower them on macOS too (`setpriority` on the calling process; read in official docs, not measured).
- The 400 ms deadline of `low-priority.test.ts:141` holds for every option that lowers at spawn. The back-off option holds it only because that test's fork starts in the run's first 2 s; a fork started later waits up to 1 s.

## 5. Work whose result is thrown away or repeated (question 4)

Counted on the counting bundle (`waste` layer): remote life `r7` (CPU class 7100, 1 life, start to idle) and local life `l4w` (EPYC 6290, 1 life). A "same read" returned what the same statement with the same parameters returned the time before. "Same input" means the bytes hashed or compressed equal bytes seen earlier at that line. The ms are the statement's or call's own time on that machine. The counting layer adds its own cost, which the ms leave out. One life each: the counts are deterministic for the replay (the three local heap lives' allocations agree within 1%), the ms are not medians.

| # | Place | Remote life (7100) | Local life (6290) | Main-thread ms thrown away a life | Invisible to skip? | What could go wrong | Tag |
|---|---|---|---|---|---|---|---|
| 1 | Import walks compressed (`encodeImports`, `import-edges.ts`) | 2,493 deflates, 2,354 ms; 191 of 2,490 inserts stored nothing (7.7%); 809 inputs (32%) equal to an earlier one | 1,241 deflates after the start, 1.0 s; 27% equal inputs | about 180 ms stored nothing (pro rata); 764 ms re-compressed equal bytes | yes (no key reads imports) | none for selection; row `stored-walk-skip-encode` takes the first part | verified by experiment |
| 2 | The consumers poll (`lifecycle.ts:371,378`, `consumers.ts:55`: `SELECT * FROM consumers WHERE worktree_id = ?`) | 4,880 reads, 4,878 same, 724 ms | 3,339 reads, all same, 404 ms | 400 to 720 ms | yes if it reads `PRAGMA data_version` first and skips the read when no connection wrote since the last poll | a session that registers is seen one poll later: the idle stop and the wake are decided on it, not selection | verified by experiment |
| 3 | Result reads (`SELECT r.*, c.project ... FROM results`) | 15,671 reads, 10,373 same (66%), 606 ms | 9,950 reads after the start, 75% same, 327 ms; 5,602 at the start, half same | 330 to 610 ms | **no**: another worktree writes results | a stale cached read delivers an old result for new bytes: a wrong result | verified by experiment; risk inferred |
| 4 | `ensureCheckId` (`codec.ts:148`): `INSERT INTO checks ... DO NOTHING`, then `SELECT id` | 60,294 inserts, all stored nothing; 60,310 selects; 320 ms | 5,088 inserts at the start, 37,000 after, all stored nothing | 320 ms remote | yes: no `checks` row is ever deleted (no `DELETE FROM checks` in `src/`) | a store replaced under a running daemon gives stale ids: keep the cache per connection | verified by experiment; read in source code |
| 5 | `meta` reads (`SELECT value FROM meta WHERE key = ?`) | 8,109 reads, 97% same, 322 ms | 5,862 reads, 98% same, 288 ms | 290 to 320 ms | not known: which keys and which writers was not traced | a missed change of a stored flag | verified by experiment |
| 6 | Test-file keys hashed (`keyFromSegments`, `check-key.ts`, from `KeyIndex.keyOf`) | 5,857 hashes of 315 MB, 479 ms; 31% equal inputs (149 ms) | see 7 | 150 ms | yes: the same inputs give the same key | none if the memo compares every input | verified by experiment |
| 7 | `observed.ts` hashes | 80,249 hashes, 99.4% equal inputs, 188 ms | 66,698 hashes after the start (site not split), 98% equal inputs, 371 ms | 190 to 370 ms | yes | none if keyed by the input | verified by experiment |
| 8 | `environment_walks` query (`... NOT IN (SELECT environment FROM test_file_imports ...)`) | 49 runs, 46 same, 215 ms | | 200 ms | not known | | verified by experiment |
| 9 | Result touch (`UPDATE results SET last_used_at ...`, `results.ts:85`) | 14,411 updates, all changed nothing (by design: at most once an hour a key), 99 ms | 5,598 at the start, 8,706 after, all changed nothing | 100 ms | yes: skip when this connection touched the key within the hour | none: the row already holds a time at least that recent | verified by experiment; read in source code |
| 10 | Code-count lookups (`SELECT * FROM counts ...`) | 10,319, 5,192 same, 117 ms | | 120 ms | not known | | verified by experiment |
| 11 | File blobs hashed (`hash/blob.ts`) | 34,436, 25% equal inputs, 88 of 358 ms | | 90 ms | yes if keyed by the stat | a hash reused after a change the stat does not show (a false pass); keep as is | verified by experiment |
| 12 | Old import rows deleted (`DELETE FROM test_file_imports ... key <> ?`) | 2,490 runs, 1,061 deleted nothing, 59 ms | 1,241 after the start, 870 deleted nothing | 60 ms | yes when the key did not change | none | verified by experiment |
| 13 | `PRAGMA busy_timeout` set again | 3,799, same each time, 71 ms | | 70 ms | yes | none | verified by experiment |
| 14 | `test_files` rewritten (`INSERT OR REPLACE INTO test_files`) | 1,464, 380 with the same values (`updated_at` left out), 39 ms | 1,245, 373 same | 40 ms | yes when equal | none | verified by experiment |

**Corrected by review, 2026-12-02** (`reviews/wave-12.md`; row 025-43 dropped). The table's "yes" under "Invisible to skip?" is wrong for rows 4, 9, 13 and 14, and needs a condition for rows 1 and 12. Row 4: `checks` rows are deleted (`store/prune-unused.ts`, `dropUnusedChecks`; the statement is built from a table name, so a search for `DELETE FROM checks` finds nothing), and SQLite gives a removed id to a later row, so a remembered id can file a result under another check. Row 9: a skipped touch changes which rows a size-cap eviction running at the same time removes, so a lookup can miss a result it finds today. Row 13: code outside `Connection` sets `busy_timeout` on the raw database, so a remembered value can be stale. Row 14: `updated_at` and `updated_by` have readers (`reach/stale.ts`, `delivery/closure.ts`, `commit-side/daemon-store.ts`, `cli/stored-closures.ts`). Row 12: the `DELETE` removes rows even when the key did not change, so it stays. Row 1: stored bytes may be copied for an equal walk only after they are checked against the hash of the bytes that were compressed, since the row at a remembered key can be rolled back or written again with another walk (row 025-44). Row 7 held as written (row 025-45).

Not waste by this count, but large: `INSERT OR REPLACE INTO known_states` runs 50,889 times a remote life (2.9 s) and 27,740 times a local one (2.6 s), and no two calls had equal values even with times left out, so each writes something; which column changes was not traced. `PRAGMA wal_checkpoint(PASSIVE)` held the daemon's thread 4.3 s in 164 calls on the remote life (blocking disk time, not CPU); on one sandbox with a slow disk the passive checkpoint was 25.7 s of a 132 s busy profile (`l7p`, 9700X class).

Places found by reading the code, not counted: the start rewrites and refreshes every `test_file_keys` row (`bootstrap.ts:155`, then `ledger.ts:785,825`); `applyResults` then `refresh` read the same results two or three times; `writeRuntimeApplications` stores a snapshot of all files at each commit; the moves meta is parsed again each idle pass; the observed meta is polled every 5 s (`lifecycle.ts:476`); coverage `shareRecord` deflates records it then drops; a CRAP record is reassembled and hashed each epoch; lint's `movedOnDisk` hashes again; the wake hint reads all `test_files`; the lockfile is hashed again for `installedDependencies`; `createDeclaredInputs` and `unmatchedInputs` copy the file list per call (read in source code).

Together the counted waste is about 3.1 s of SQL and 1.3 s of hashing and compression a remote life: 4.4 s of the 94.7 s its main thread ran (4.6%, class 7100, counting layer on).

**Three prototyped** (the largest invisible ones that are not row `stored-walk-skip-encode`'s or need a cross-process check): rows 4 and 9 together (`wastefix`), and row 6 (`keymemo2`; the first try, `keymemo`, never hit). Results in section 3: `wastefix` removes the repeats but its 0.4 s is below the drift between lives; `keymemo2` hits 1,817 times a life with an unsettled effect. Row 2 (the consumers poll) is the largest invisible one left unbuilt.

## 6. The answer (question 5)

A daemon allocates 16 to 18 GB over the replay's life, 38 MB a test-file result; the watcher, keying and, when tests run locally, the process walks allocate most of it, and the cost is not the bytes but V8's 340 to 430 full collections over three edits, each marking a 400 to 550 MB live heap. What stays in that heap is mostly one cache: `CompositeGate` keeps every closure a runner returned with its import lists, which nothing reads; without them a settled daemon holds 220 MB less, with no change a user or agent can see. The 100 ms process check exists to put Vitest's forks at `nice` 10 (001 D11), because Squeal does not spawn them; since spec 021 the runner host walks its own forks and the daemon walks them again, and neither lowers the threads a fork already has, so about 3,500 V8 worker threads a life keep normal priority. Its cheapest safe form is no walk: set `nice` 10 as each process is spawned, or start the runner host at `nice` 10 so every fork and thread inherits it. That cut the daemon's CPU over three edits from 198 to 333 s to 49 to 62 s and its full collections from about 390 to 30, and no edit took longer. The wasted work, by size: import walks compressed again or for nothing (0.9 s a remote life), the consumers poll (0.4 to 0.7 s), result reads (0.3 to 0.6 s, not safe to cache), `ensureCheckId` (0.3 s), `meta` reads (0.3 s), repeated hashing in keying (0.3 to 0.5 s); together about 4.4 s, 5% of a remote life. **Build first: lowering at spawn and dropping both walks** (the largest saving, and it also closes the thread gap), then the closure cache without `imports` (the memory). Not measured: the runner host at `nice` 10 on a loaded machine (whether results arrive later), macOS, why the walk's cost sits outside its own profile frames, and V8's limit arithmetic.

## What rows 025-36 to 025-40 and `stored-walk-skip-encode` change here

- **Rows 025-36 to 025-40 (a directory-only watcher on Linux).** They change the watcher's allocation, not the process walk, the closure cache or the waste table. The watcher is 30% of a local life's bytes and 16% of a remote one's (section 2.3, 2.4): chokidar and readdirp 16% local, Squeal's candidates, stat chunks and paths 12 to 14%. The 31,000 `fs.watch` handles chokidar holds after the start (7.3 MB of `FSEventWrap` in the snapshot) are theirs. Every option measured here was measured on 0.1.735's chokidar watcher; their CPU savings are in the daemon's other work and add to the rows' (inferred).
- **Row `stored-walk-skip-encode` (issue #349).** It takes waste row 1's thrown-away part. In this replay that part is small: 191 of 2,490 inserts stored nothing on the remote life (7.7%, about 180 ms of 2.35 s of compression). The larger repeat is different: 32% of the walks compressed equal bytes compressed before for that file, then stored under a new key. `encodeImports` is 2.4 to 2.6% of the bytes allocated.

## Open questions

- **Why the walk costs the daemon more than its profile frames show.** Removing it cut the daemon's whole CPU by 75 to 85% and its main thread by 60 to 77%; the CPU profile credits `lowerWhile` with 10 to 11%. The rest is inferred to be its asynchronous `/proc` reads on the libuv threads and the garbage it promotes; a per-thread profile was not taken.
- **The runner host at `nice` 10** was not built. On a loaded machine its main thread would yield to the user's work too, so results might arrive later; this needs load to measure, and this research makes none.
- **macOS** was not measured: no walk runs there and Vitest's forks keep normal priority (read in source code).
- **V8's heap limit.** The trace shows the old-generation limit, not external memory, triggers the full collections; the arithmetic of the limit was not traced. The local `--trace-gc` life is unusable (the flag reached the runner host and broke its protocol); the next try passes the flag to the daemon only.
- **`known_states`** is rewritten 27,740 to 50,889 times a life with different values each time: which column changes, and whether the change matters, was not traced.
- **`meta` reads** repeat 97 to 98% of the time: which keys, and who writes them, was not traced.
- **Result reads** repeat 66 to 75% of the time; caching them is not safe without knowing when another worktree wrote (`PRAGMA data_version` per connection could tell; not built).
- **The release's own spread.** Its short lives took 73 to 141 s of main thread for the same edits; without the walk, 30 to 40 s. That the walk causes the spread is inferred from that contrast, not traced.
- **Threads of node:test, pytest and Jest processes.** They are lowered at spawn (`lowerProcess`), like the `spawn` option, so their gap should be as small (inferred); it was not measured separately.

## Sandboxes and cost

All `large` (8 vCPU, 16 GB, double rate), created 2026-12-02 between 07:23Z and 08:44Z, deleted between 11:15Z and 11:50Z (`boat delete`, `boat list` empty afterwards). Billed time read with `boat usage` just before each deletion; the two seeds were stopped while their forks were made.

| Id | Used for | CPU class (BogoMIPS) | Billed seconds | Cost |
|---|---|---|---|---|
| `bx_cseqszhk` (R (remote seed; R4)) | r7, r8, r12 | 7099.99, class 7100 | 27,882 | $0.279 |
| `bx_8g3c9v4g` (R1) | r1, r2, r9 | 6500.00, class 6500 | 20,495 | $0.205 |
| `bx_48jthct6` (R2) | r3, r4 (r10 not collected) | 5099.99, Zen 4c | 20,494 | $0.205 |
| `bx_jtrgav3c` (R3) | r5, r6, r11 | 6500.00, class 6500 | 20,494 | $0.205 |
| `bx_3vuqm67v` (R5) | remote forks: base, combined option, combined option with sampling | 5099.99, Zen 4c | 18,185 | $0.182 |
| `bx_ffv4wukw` (R6) | remote forks: base, combined option, combined option with sampling | 8583.83, 9950X class | 18,185 | $0.182 |
| `bx_52hqwuxe` (R7) | remote forks: base, combined option, combined option with sampling | 7585.71, 9700X class | 18,184 | $0.182 |
| `bx_7jx4vuv6` (L6) | l6p, l6k, l6t, l6a2 | 5099.96, Zen 4c | 23,026 | $0.230 |
| `bx_qt6593cu` (L7) | l7p, l7k, l7a | 7585.74, 9700X class | 23,026 | $0.230 |
| `bx_krmwmuv3` (L8) | l8a, l8p (l8k2, l8a2 not collected) | 5100.00, Zen 4c | 23,025 | $0.230 |
| `bx_umfgwgjk` (L (local seed; L4)) | l4w, l4c, l4s1, l4s2, l4k, l4p, walk bench | 6290.54, EPYC Zen 5 server | 29,302 | $0.293 |
| `bx_fv46j3ba` (L5) | l5s, l5a, l5p, l5k, l5g, l5h | 8583.88, 9950X class | 24,444 | $0.244 |
| `bx_p5z7bzcq` (L1) | l1h, l1n, l1b, l1o, l1w, l1l, l1m | 6290.53, EPYC Zen 5 server | 26,225 | $0.262 |
| `bx_geb92rdx` (L2) | l2h, l2n, l2o, l2b, l2w, l2l, l2m | 8583.87, 9950X class | 28,845 | $0.288 |
| `bx_n7rpq5em` (L3) | l3h, l3n, l3b, l3o, l3w, l3l, l3m | 8583.86, 9950X class | 28,845 | $0.288 |

Together 350,657 billed seconds, about 49 sandbox-hours of the large type, **$3.51**.

## Sources

- Code at `squeal--v0.1.735` (`77fcaacd62`): `src/core/daemon/low-priority.ts`, `escaped.ts`, `terminate.ts`, `idle-gc.ts`, `composite-gate.ts`, `lifecycle.ts`; `src/core/runner-host/workers.ts`, `channel.ts`; `src/core/scheduler/keying.ts`, `import-rewalk.ts`; `src/core/keys/key-index.ts`, `check-key.ts`; `src/core/fs/paths.ts`; `src/core/store/codec.ts`, `repos/results.ts`, `repos/consumers.ts`, `import-edges.ts`; `src/runners/process/group.ts`, `src/runners/jest/run/warm.ts`.
- Specs and rows: 001 D11 (Capacity, Priority) with rows 001-378, 001-393, 001-401, 001-437, 001-438 and their notes; 011-410; 019 D3; 021 D21.1 and row 021-11's notes; 026 D1.2.
- Commits: `76f38875fd`, `69cb2237e7`, `a34d10b062`, `27dc325ad7`, `11ec61ef44`, `d305e6246f`, `9fabd47ea7`, `84aeb654f2`.
- V8 and Node: `--trace-gc` output format and collector kinds (`perf_hooks` `PerformanceEntry.detail.kind`), Node's `os.setPriority` (one thread on Linux: `setpriority(2)` "PRIO_PROCESS" acts on a thread id; the `setpriority(2)` and `sched(7)` man pages, "nice value" is per thread).
- Prior work: `daemon-busy.md` and its probes, `watcher-cpu.md`.
