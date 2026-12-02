# What a busy daemon's main thread spends its time on, and what would cut it

Researcher, 2026-12-01 to 12-02. Brief: `daemon-busy-brief.md` (commit `854b754fa6`). Squeal **0.1.733** (the `squeal--v0.1.733` tag, `ce6f9b4994`, its committed `plugins/claude-code` bundle), Node 26.13.0. The watcher changes of rows 025-33 to 025-35 (0.1.735, released during this work) are not in it, so every watcher share below is 0.1.733's. Every daemon, test and profile ran on boat.dev sandboxes; on this host only read-only store queries, log reads and `/proc` reads, no signal. Probes: `probes/daemon-busy/` (README there; `out/` holds every life's phase file). This file proposes; it does not decide.

## The numbers for the decision

| | Remote life (results arrive from a remote, as on this host) | Worker life, tests run locally | Long-lived, tests local | Tag |
|---|---|---|---|---|
| Lives, machine | r1 to r3; EPYC Zen 5 server (BogoMIPS 6290) | w1 to w3; 9950X class (8584) | l1 (Zen 5, 6787), l2 (9950X), l3 (EPYC 6290) | |
| Life | 39 to 43 min, 1,242 to 1,256 test-file results | 45 to 53 min, 1,250 to 1,251 results | 58 to 73 min, 1,248 to 1,257 results | verified by experiment |
| Main thread busy (profile), median (range) | **58.9 CPU-s** (53.5–59.3) | 200 (191–223) | 114 to 226 | verified by experiment |
| Per test-file result | **47 ms** (43–47) | 160 ms (153–178) | 91 to 180 ms | verified by experiment |
| Largest steps of the busy time | watcher 19%, garbage collection 18 to 19%, store 16 to 17%, keying 9 to 10%, V8 8 to 9% | garbage collection 28 to 35%, daemon loop 23 to 25% (mostly the process-tree walks), watcher (chokidar rescans and passes) 14 to 17%, store 7 to 8% | garbage collection 27 to 35%, daemon loop 18 to 24%, watcher 14 to 19%, store 8% | verified by experiment |
| **Recording each result's closure and import graph** (`applyRunnerPart`, `setClosure` at the start, the tier records) | **9.4 CPU-s (8.4–9.8), 16% (15.7–16.5)** | 12.5 CPU-s (11.0–17.7), 6% (5.7–7.9) | 10 to 14 CPU-s, 6 to 8% | verified by experiment (instrumented bundle) |
| of which encoding import walks (`encodeImports`) | 1.4 to 1.5 s (2.4 to 2.6%) | 1.9 to 2.7 s | 2.3 to 3.2 s | verified by experiment |
| The start (until `status --wait` and quiet) | 9.1 to 11.8 CPU-s, 17 to 20% of the life | 8.9 to 21.5 s, 4 to 10% | 12.8 to 14.3 s, 6 to 11% | verified by experiment |

In one paragraph: in this replay a busy daemon's main thread is not mostly recording import graphs and closures. With results arriving from a remote, as on this host, it spends 43 to 47 ms of main thread per test-file result (three lives); the closure and walk recording is 16% of that, garbage collection, the watcher and the store (the ledger's commit first) each about as much. With tests run locally, the main thread also walks the test processes' tree every 100 ms (`lowerWhile`, most of a daemon-loop step of 18 to 25%) and rescans after tests make new ignored directories, and garbage collection rises to a third. The host sample that pointed at import graphs (39% `applyRunnerPart`) was a 60 s window in which one large refinement landed; across a life that step is 4 to 9%. The three encoding options, prototyped and run, save under 1% of a worker's life (0.1 to 0.6 s), and up to 3 s on an edit whose results another worktree already stored; a larger young generation did not move garbage collection at all. The larger levers are not prototyped: what allocates (garbage collection is a fifth to a third of every life), the per-edit re-resolution of every closure that names the edited file (it can change selection), and, for local runs, the process walks.

## Answers

| # | Question | Answer | Tag |
|---|---|---|---|
| 1 | What this host's daemons do in a day | 40 to 219 starts and 10 to 87 logged daemon-hours a day; median life 11.5 min (13.9 for lives that ran tests); median 160 test-file results per running life, 893 per daemon-hour, 13% in the first five minutes; 2 to 3 daemons alive at the median minute, 12 to 15 at the busiest; 61% of current results inherited from another worktree (section 1). | read in stores and logs |
| 2 | The replay | Worker ×3, long-lived ×3, three worktrees ×3, remote (fake `ssh`) ×3, 11 option lives, two garbage-collector pairs, on nine sandboxes (section 2). | verified by experiment |
| 3 | Where the main thread goes | Table above and section 3. Per result: 43 to 47 ms remote, 82 to 180 ms local; a closure stored 1.2 to 1.7 ms, a `setClosure` 0.8 to 1.4 ms, a tier record 2.0 to 3.3 ms per file, one walk encoded 1.9 ms (723 entries). | verified by experiment |
| 4 | Why each large step exists | Section 4. Repeated work: 30% of `setClosure` calls had unchanged paths; 28 to 65% of the walks a life encodes repeat the bytes it encoded last for that file; a worktree that takes results another stored re-encodes every walk and inserts none (987 of 987). | read in source code; verified by experiment |
| 5 | What would cut it | Section 5. Built and run, all invisible: skip encoding when the key's walk is stored (A), reuse the last bytes (B), deflate off the thread (C, bench only), a larger young generation (D, no effect). Each saves under 1% of a worker's life; A saves 2 to 3 s on a taken-over edit. Not built: not re-resolving closures whose edited file's imports did not change (E, can change selection, up to 3 to 8% of a life). | verified by experiment; inferred where marked |
| 6 | The answer | Section 6. | |

## 1. What this host's daemons do in a day

Read-only: this repository's daemon logs (one file per worktree id) and the store's `runs` table through a read-only connection, the 7 days to 2026-12-01 21:35Z (`probes/daemon-busy/host-lives.mjs`, `host-lives-summary.mjs`). A life is one daemon process, first to last log line (a lower bound: a quiet minute writes no line). Counts only; no other repository was read.

| Day | Daemon starts | Logged daemon-hours | Test-file results run in a daemon life | Per daemon-hour |
|---|---|---|---|---|
| 11-25 | 40 | 10.0 | 7,455 | 745 |
| 11-26 | 152 | 52.7 | 54,247 | 1,030 |
| 11-27 | 140 | 49.2 | 42,497 | 863 |
| 11-28 | 98 | 21.0 | 16,090 | 766 |
| 11-29 | 74 | 13.4 | 11,978 | 891 |
| 11-30 | 205 | 77.0 | 69,577 | 904 |
| 12-01 (to 21:35Z) | 219 | 86.6 | 64,866 | 749 |

- **How long a daemon lives.** 968 lives: median 11.5 minutes (p10 1.7, p25 5.6, p75 23.5, p90 41.4, longest 515). 748 ended "no session registered for 3 s after its last one ended": a daemon lives as long as its agent session. The 525 that ran tests: median 13.9 minutes (p10 5.4, p90 53.1).
- **What a life records.** Of those 525: test-file results per life median 160 (p25 26, p75 516, p90 1,408, most 17,553), in a median 14 runs of 5 files (p90 50, at most 200); median 8 in the first five minutes, 13% of all results. Per daemon-hour (lives of 10 minutes or more): median 893 (p25 295, p75 1,589, p90 2,319).
- **Run, read or from another worktree.** Every run here goes to the remote. Of the test files whose current result the 20 registered worktrees hold, 61% are inherited (25,360 against 15,915 own), all from another worktree's run. Neither is counted per life in the logs or the store.
- **Alive at once** (sampled each minute): 12-01 median 3, p90 12, most 15; 11-30 median 2, p90 7, most 12.
- **What the logs say about the hot step.** A write transaction over 250 ms names itself. `storeClosures < applyRunnerPart`: 651 on 11-30 (702 s, 1,326,459 rows) and 608 on 12-01 (797 s, 1,358,664 rows), about 2,000 rows each, so about 700 to 1,000 closures per refinement; at starts (`< resolveClosures`) 100 and 105 more (123 s, 156 s). Tier records (`#write < #record`) 222 and 375 (151 s, 261 s); ledger commits (`#write < Ledger.commit`) 90 and 129 (385 s, 444 s, about 33,000 rows each).
- **The stored walks.** `test_file_imports` holds 33,031 rows for 5,110 test files, 224 MB; 20,146 are distinct per file: 39% of the rows are byte for byte another key's walk of the same file.
- **The live daemons** (`/proc/<pid>/stat` and `/proc/<pid>/task/<pid>/stat`, read, no signal): five of this repository's daemons, 10 to 81 minutes old, had used 14 to 222 CPU-s on their main threads, **0.011 to 0.056 of a core over their lives** (0.034 together). The replay's remote lives come to 0.023 to 0.025 (busy time) and 0.030 to 0.032 (`/proc`, which includes the profiler's sampling).

## 2. The replay (method)

Sandboxes of the `large` type (8 vCPU, 16 GB), CPU class by BogoMIPS (`~/projects/notes/topics/boat-dev.md`): A 8583.85 (9950X class), l1 6787.20 (family 26 model 68), l2 8583.84, l3 6290.54 (EPYC Zen 5 server), m 5100.00 (family 25 model 160, Zen 4c), r 6290.54, o1 8583.87, o2 7585.71 (9700X class), o3 6290.53. `fs.inotify.max_user_watches` raised to this host's 501,369 on each, so no daemon fell back to 30 s passes (`watcher-cpu.md` section 1).

- **The repository** is `git archive` of `squeal--v0.1.733` as one commit, `pnpm install --frozen-lockfile`, the release's `plugins/claude-code` bundle. `squeal.config.json` as committed: lookup-only baseline, coverage off.
- **Seed** (`seed.sh`): the main checkout's daemon runs `squeal run --all --wait` once (2,585 test files; 26 to 31 minutes; 9 known failures from the archive having no history), then stops. A worktree started after it finds every result stored, as worktrees here do.
- **A life** (`life.sh`): `git worktree add`, `pnpm install --offline`, the daemon started as `ensure` does (cwd the common dir's `squeal/`), the main thread profiled from its first second through the inspector at a 1 ms interval (`prof.mjs` from `watcher-cpu`), then three edits, each a comment line appended to a source file named by 97, 229 and 693 of the 2,585 stored closures (`src/core/daemon/desk-messages.ts`, `src/harness/build.ts`, `src/core/scheduler/refinement.ts`), each followed by `squeal status --wait 600000 <file>`, quiet, then a pause (150 s for a worker, 600 s for the long-lived life), then a commit, `status --wait`, 60 s idle. Each edit's answer waited for every file its reach selected (the daemon's own log: "promotion: ... 167, 292, 781 selected, capped: yes"), so catch-up had nothing left.
- **Several worktrees** (`multi.sh`): three worktrees, three daemons, all profiled. `a` edits four source files; 5 s later `c` makes the same edit (same bytes); after both are quiet, `b` makes it.
- **Remote** (`fake-ssh.sh`, from 020's `coverage-remote-cost` probes): the fake `ssh` of spec 029 D2.5, a second login directory on the same sandbox; `lanes` and `runners` `"all"`. No credential or remote configuration left this host. The remote shares the sandbox's CPUs.
- **Measurement.** A patched copy of the bundle (`patch.mjs`, variant `instr`) writes one `DBUSY` line per `applyRunnerPart`, `storeClosures` and tier record, with the wall time of each synchronous section (main-thread time) and counts; `encodeImports` and `setClosure` keep running totals. Main-thread CPU by `/proc/<pid>/task/<pid>/stat` at each phase boundary; the profile is split per phase (`phases.mjs`, `analyze-prof.mjs` with a time window). **The 1 ms profiler costs the main thread 0.3 to 1.2 CPU-s a minute** (an idle minute: `/proc` 0.88 to 2.72 s against 0.54 to 1.59 s busy), so per-life costs use the profile's busy time, and the options are compared on their instrumented sections. Repetitions: three lives of each kind (medians and ranges), two pairs for the garbage-collector option, one to three lives per encoding option; the per-walk costs from three runs of five rounds.
- **What did not finish in the budget**: the option lives of `pre` alone and the third pair of each encoding option (section 5 says which ran).

## 3. Where the main thread goes

**Per phase** (remote lives r1 to r3; EPYC Zen 5 server):

| Phase | Main thread busy | What |
|---|---|---|
| Start, 24 to 30 s of wall | 9.1 to 11.8 s | key every test file from its stored closure (2,794 to 2,805 `setClosure`, 1.5 to 1.6 s), `baseline` 2.0 s, chokidar's first scan 1.9 s, stat cache, 209 walks re-checked (`unprovenWalks`) |
| Three edits until answered (1,242 to 1,256 results) | 39.7 to 44.0 s | per edit: one refinement re-resolving every closure that names the edited file (167, 292, 781 closures), the results' tier records, the ledger commits, the watcher's passes |
| The pauses (quiet, 500 s) | 2.2 to 3.3 s | idle passes, garbage collection |
| Idle minute | 0.54 to 0.55 s | watcher |

**By step over a remote life** (profile): watcher 10.3 to 11.5 s (19%), garbage collection 10.2 to 10.9 s (18 to 19%), store reads and writes 8.3 to 9.8 s (16 to 17%; `Ledger.#write` 4.4 s, the closure transactions), keying 5.1 to 6.0 s (9 to 10%), V8 4.8 to 5.2 s, daemon loop 3.4 to 4.7 s. Locally (w1 to w3): garbage collection 60 to 71 s (28 to 35%), "daemon loop" 44 to 52 s, of it `lowerWhile` (`src/core/daemon/low-priority.ts`) with `statOf`, `lifeOf`, `childrenOf` (`terminate.ts`) and `escaped.ts`'s snapshot 16 to 19 s inclusive: every 100 ms per running lane it lists each test process's descendants from `/proc` to lower their priority (001 D11, rows 001-378, 001-437); watcher 28 to 31 s, much of it chokidar rescans (`readdirp`, `_addToNodeFs`, Squeal's `inNestedRepo`) after tests created ignored directories, the cost `watcher-cpu.md` option E and 0.1.735 address.

**Inside the closure and walk recording** (instrumented, all lives agree within 30%):

| Step | Per unit | Per life | Scales with |
|---|---|---|---|
| `storeClosures` (the `test_files` row and the walk's `INSERT` and `DELETE`) | 1.2 to 1.7 ms per closure | 1.8 to 3.3 s | the walk's size: 723 import entries and 13.5 KB deflated per walk here |
| of it `encodeImports` | 1.9 ms per walk (bench, 1.84 to 1.94), 87% deflate, 13% `JSON.stringify` | 1.4 to 3.2 s, 1,450 to 2,490 walks | entries per walk |
| `setClosure` (keying's, with `KeyIndex.setClosure`, reverse index `unlink`/`set`) | 0.8 to 1.4 ms per call (2.7 on Zen 4c) | 3.8 to 6.2 s, 4,600 calls | closure paths (417 per test file here) |
| `applyRunnerPart` in all | 3.5 to 6.3 ms per closure re-resolved | 4.3 to 7.8 s for 1,240 closures | closures naming the edited file |
| tier record (`recordTier`) | 2.0 to 3.3 ms per test file | 2.5 to 4.2 s | checks per file (6.5 here) |
| the walk's `DELETE` with its subquery | 0.01 to 0.02 ms per walk | 0.02 s | not worth batching |

Per result, by kind (busy main thread, all costs of the phase over its results): **ran on the remote, 32 to 35 ms** (r1 to r3, the edit phases); **ran locally, 75 to 158 ms** (w1 to w3, l1 to l3, edit phases, the local extras above); **read from the stores at a start, 3.5 to 4.6 ms** (9.1 to 11.8 s for 2,585 files); **read from the stores after another worktree recorded the same edit, 23 to 37 ms** on the Zen 4c machine (m1 `b`: 35.8 s busy for 977 results, m2 `b`: 22.3 s for 981, m3 `b`: 34.2 s for 981; `applyRunnerPart` 10.6 s and 6.4 s of it, 2.8 s and 2.4 s of that encoding 987 walks that inserted no row); **arriving from a worktree running the same edit at the same moment**: not separable, because `c`, 5 s behind `a`, ran 417 to 636 of the 987 files itself (or `a` did, when `c`'s run started first) instead of waiting for the other's results (a duplicate run, not a wrong result). Results another worktree records at keys this one does not hold cost it nothing beyond its own idle passes (`b` while `a` ran: 12.9 to 25.6 s busy in 28 to 30 minutes, mostly its own watcher passes). The number of registered sessions was not varied: every replay daemon had none.

## 4. Why each large step exists

| Step | Rule it holds; origin | What reads what it writes | Without it | Repeated work measured |
|---|---|---|---|---|
| Re-resolving every closure that names an edited file (`fetchRunnerPart`: `pick(content.rekeyed)`) | Spec 001 D5: "D5 re-resolves the closures of the test files `KeyIndex.rekey` reports, because an edited file may import something new" (`closuresToReresolve`, `src/core/keys/resolution.ts`; `ff7cc77fc4`, `b6635b78fd`) | `setClosure`, then every step below | A test file whose edited import now pulls a new file keeps a closure without it: its key ignores that file, a false pass | Of 4,600 `setClosure` calls a life, 1,390 (30%) had paths equal to the last ones; the edit-phase closures change only when the edited file's imports change, which a comment never does |
| `setClosure` (keying, `KeyIndex`) | Spec 001 D2: a key covers every closure path's bytes; 016 D4 observed paths; `f71511c69b` | the key, the reverse index (`rekey`, `closuresToReresolve`) | No key | See above |
| `storeClosures`: `test_files.put` | Spec 001 D8 ("the newest closure path list, stored once per test file"), `718f65088b` | the next daemon's start keys from it (`bootstrap.ts`), `closureFor` (`delivery/closure.ts`, its `updatedBy` is part of `closureTrust`), reach, `status` imports | Every start asks the runner for every closure (the seed's cold start: 2,585 walks, 3.1 s of storing alone) | A row is rewritten with the same paths for the 30% above |
| `recordImportGraph`: one deflated walk per test file and key | Spec 015 D11, row 015-108 (`d1858e086f`); review 0.1.415-r2 B2 put it under the result key (`de9ec6fb7d`); row 015-119 (`2b6bf748b8`) never stores a walk read before an edit | `askAffected` (`stored-affected.ts`, row 021-30): a revision's affected set from the walks at each file's key **before** the revision, without the runner host (9 s cold on this repository); `proven-walks.ts` at a start; `squeal` walks command | The next edit's `affected` falls back to the runner's walk: slower, not wrong | Each key needs its own row, but the bytes repeat: 39% of the host's rows equal another key's walk of the file; 28 to 65% of the walks a life encodes equal the last it encoded for that file; a worktree reading another's results encodes 987 walks and inserts **0 rows** (`ON CONFLICT DO NOTHING`; m1 `b` and `c`, m2 `a` and `b`), 2.1 to 3.1 s on Zen 4c |
| Tier record (`recordTier`) | 011 C9; one transaction per tier already | status, delivery, the next lookup | No result | Already batched per tier |
| `Ledger.#write` | 001 D5 keys per worktree (`test_file_keys`) | status, other worktrees | | Not studied: 4.4 s a remote life; host logs 90 to 129 commits a day over 250 ms, about 33,000 rows each |

## 5. What would cut it

Each prototype is a patched copy of the 0.1.733 bundle (`patch.mjs`), not product code, run on the replay; per-walk costs from `bench-encode.mjs` on 800 real walks (l1, Zen 5 desktop class, three runs of five rounds). A whole life's busy time varies by 10 to 15 s between lives of one machine, so the options are compared on the steps they change (the instrumented sections), each paired with `instr` lives on the same sandbox.

| Option | Selection or delivery can change? | Saved, per unit | Saved, per life (replay) | Tag |
|---|---|---|---|---|
| **A. `exists`**: no encoding and no `INSERT` when the store holds the key's walk | **No** | 1.9 ms per stored walk; costs 0.02 ms per new one | start: 4 to 5 walks encoded instead of 216 to 219 (10 to 40 ms); own edits: none (new keys); **an edit another worktree already ran: 2.1 to 3.1 s** (987 walks, 0 rows inserted, Zen 4c) | verified by experiment (o1, o3 and the multi runs) |
| **B. `reuse`**: the last bytes when the walk's JSON is unchanged | **No** | 1.6 ms of deflate per hit (bench) | 340 to 360 of 1,240 edit walks hit; encoding 1.31 → 1.10 s (o1), 1.50 → 1.38 s (o3): **0.1 to 0.2 s** | verified by experiment |
| **C. `pre`**: deflate on libuv's pool before the lock | **No** (the bytes are the same; they are ready a few ms earlier) | main thread 0.65 to 1.13 ms per walk instead of 1.9 (bench) | inferred 1.0 to 1.5 s for 1,240 to 1,450 walks; not run alone in a life (its lives did not fit the budget, and in the combined variant `reuse`'s encode path bypassed it) | verified by experiment (bench); inferred (life) |
| **D. `--max-semi-space-size=64`** for the daemon | **No** | | garbage collection 40.6 vs 41.2 s (l2), 38.3 vs 36.9 s (l3), flag vs none: **no change** | verified by experiment (two pairs, opposite orders) |
| **E. Keep the closures that name an edited file when the edited file's own imports did not change** (no re-resolve, re-key or re-store) | **Yes: too few test files selected if wrong** | 3.5 to 6.3 ms of main thread per closure, plus the runner host's walk of it | up to the whole `applyRunnerPart`: 4.3 to 10 s a life (3 to 8%), 3 to 6 s per host refinement of 700 to 1,000 closures | inferred (not built) |
| **F. Skip `setClosure` when the fetched closure equals the kept one** | **Yes: a stale hash keys a file, a false pass** | 0.8 to 1.4 ms per call | at most 30% of 3.8 to 10 s | inferred (not built) |

**A** changes nothing a user or agent can observe: today's `INSERT ... ON CONFLICT DO NOTHING` writes nothing in exactly the case A skips; the same rows and bytes. On this host 61% of current results are inherited, but how often a refinement meets keys already stored is not logged; it is every time a worktree takes a change another already ran (a pull, a cherry-pick, a rebase onto main, the same fix in two worktrees).

**B** keeps a per-file cache of the last JSON and bytes (13.5 KB a walk here, about 35 MB for 2,585 files; a hash of the JSON keeps it small). Its hits are lower than the walks that repeat bytes (28% against 65% in a life whose start encoded them), because only this daemon's own last encode counts.

**C** covers only refinements; the start's walks (`resolveClosures`, `unprovenWalks`, `import-rewalk`) stay on the thread.

**D** is not worth a launcher change: the young generation was not the cost. What allocates was not determined (a CPU profile does not say); an allocation profile of a remote life would.

**E** is the only lever here above 2% of a life. A kept closure that should have grown (a new import, a changed resolution, a template `import()` or `import.meta.glob`) selects too few files: a false pass. It needs the runner host's own answer to "did this module's imports change", which its module graph has but the core does not ask today, and a proof for dynamic imports and globs. **F** keys from hashes that `rekey` must already have refreshed; that is the rule today but not checked.

**Not worth building**: batching the per-walk `DELETE` (0.02 s a life) or the per-result transactions (already one per tier, 2.0 to 3.3 ms a file). Content-addressed walk storage (one blob per distinct walk, a pointer per key) would cut the 39% duplicate bytes on disk, not the CPU without B.

## 6. The answer

A busy daemon of this repository, in a replay of this host's work (lives of 39 to 43 minutes recording about 1,250 test-file results through three edits, results from a remote), spends **43 to 47 ms of main thread per test-file result** (EPYC Zen 5 server). Recording each result's closure and import graph (re-resolving, keying and storing every closure that names an edited file, plus the tier records) is **16%** of that; garbage collection (18 to 19%), the watcher (19%, before 0.1.735) and the store's other writes (16 to 17%, the ledger commit first) are each as large. With tests run locally a result costs 82 to 180 ms: garbage collection rises to a third, and process-tree walks and chokidar rescans add a third more. At the host's counts (65,000 to 70,000 results on a busy day, 893 per daemon-hour at the median), that is about 3,000 CPU-s a day for results plus about 2,800 for idle minutes, about 0.07 of a core averaged over a busy day and about 0.025 of a core per working daemon (inferred from the replay's unit costs), which matches the live daemons' lifetime average here (0.011 to 0.056 by `/proc`). The brief's 1.9 to 3.0 cores were samples of moments with up to 15 daemons alive; a refinement of 781 closures holds a main thread 2 to 3 s at once, so they read as bursts of this per-result work, about a sixth of it closure and walk recording, not a steady cost. **I would build A first**: it changes nothing a user can observe and costs 0.02 ms per walk, but it saves only 2 to 3 s per edit that another worktree already ran and nothing on a worker's own edits; B and C each save about 1% of a life, and D nothing. The work that would matter is E (3 to 8% of a life, and the host's largest logged writes), which can select too few test files and needs a design and the human's decision, and finding what allocates (garbage collection, a fifth to a third of every life). Not measured: this host's CPU class (Zen 3), sessions per daemon (every replay daemon had none), a real remote, how often the host's refinements meet stored keys, and C in a whole life.

## Open questions

1. **How often the host's refinements write walks whose keys are already stored**: decides A's saving here. A counter of `INSERT ... DO NOTHING` misses per refinement in the minute line would count it.
2. **What allocates**: garbage collection is 18 to 35% of every life and a larger young generation did not change it. An allocation-sampling profile (`HeapProfiler.startSampling`) of a remote life would name the allocators.
3. **Whether the runner host can say "this file's imports did not change"** cheaply and soundly (option E): its module graph has the edited module's imports before and after; dynamic imports, globs and resolution changes are the cases to prove.
4. **The ledger commit** (`Ledger.#write`, 4.4 s a remote life; 33,000 rows per long write on the host): not studied here.
5. **Process-tree walks every 100 ms per lane** (`lowerWhile`): 17 to 25% of a local life. Not this host's case (tests remote), but every user without a remote pays it.
6. **Two worktrees with the same edit run the same files twice** (m1 to m3: the later one ran 417 to 636 of the 987 files the other was running). Not a wrong result; a waste.
7. **Profiler overhead**: the 1 ms sampling costs 0.3 to 1.2 CPU-s a minute of main thread; `/proc` numbers in `out/` include it.

## Sandboxes and cost

All `large` (8 vCPU, 16 GB, double rate), created 2026-12-01 between 21:32Z and 21:49Z and deleted 2026-12-02 about 01:00Z (`boat delete`, `boat list` empty afterwards). Billed time read with `boat usage` just before deletion.

| Id | Used for | CPU class (BogoMIPS) | Billed seconds | Cost |
|---|---|---|---|---|
| `bx_scjndnr3` (A) | worker lives w1 to w3 | 8583.85, 9950X class | 24,782 | $0.248 |
| `bx_5eh359x4` (l1) | long-lived l1, encoding bench | 6787.20, family 26 model 68 | 23,246 | $0.232 |
| `bx_2dc29d84` (l2) | long-lived l2, garbage-collector pair | 8583.84, 9950X class | 23,244 | $0.232 |
| `bx_546tpfuf` (l3) | long-lived l3, garbage-collector pair | 6290.54, EPYC Zen 5 server | 23,243 | $0.232 |
| `bx_4bej62ev` (m) | three worktrees m1 to m3 | 5100.00, family 25 model 160 (Zen 4c) | 23,241 | $0.232 |
| `bx_mqbtt5t6` (r) | remote lives r1 to r3 (fake `ssh`) | 6290.54, EPYC Zen 5 server | 23,005 | $0.230 |
| `bx_65hkwfd5` (o1) | option lives | 8583.87, 9950X class | 22,850 | $0.229 |
| `bx_mbxb2pnk` (o2) | option lives | 7585.71, 9700X class | 22,848 | $0.228 |
| `bx_mmz96qxf` (o3) | option lives | 6290.53, EPYC Zen 5 server | 22,846 | $0.228 |

Together 209,305 billed seconds, about 29 sandbox-hours of the large type, **$2.09**, inside the plan's included hours.

## Sources

- Code at `squeal--v0.1.733` (`ce6f9b4994`): `src/core/scheduler/refinement.ts`, `revision.ts` (`storeClosures`), `keying.ts`, `bootstrap.ts`, `stored-affected.ts`, `proven-walks.ts`, `ledger.ts`, `record-tier.ts`, `tiers.ts`; `src/core/store/import-edges.ts`; `src/core/keys/key-index.ts`, `reverse-index.ts`, `resolution.ts`; `src/core/delivery/closure.ts`; `src/core/daemon/low-priority.ts`, `terminate.ts`, `escaped.ts`; `src/core/store/long-write.ts`.
- Commits: `ff7cc77fc4`, `b6635b78fd`, `f71511c69b`, `718f65088b`, `d1858e086f`, `de9ec6fb7d`, `2b6bf748b8`.
- Specs 001 (D2, D5, D8, D11), 015 D11, 021 D21.3 (row 021-30).
- Prior work: `watcher-cpu.md` and its probes (`prof.mjs`, `analyze-prof.mjs`, the window method), `../../020-quality-gate/research/coverage-remote-cost.md` (the fake `ssh` remote), the host samples `probes/daemon-busy/host-sample-1.txt`, `host-sample-2.txt`.
- Probes and outputs: `probes/daemon-busy/`.
