# What the file watcher costs a daemon's main thread, and what could replace its per-path checks

Researcher, 2026-12-01. Brief: `watcher-cpu-brief.md` (commit `1054dd2ad4`). Squeal **0.1.732** (main at `1054dd2ad4`, the committed `plugins/claude-code` bundle; nothing under `src/core/watcher` or `src/core/scheduler` changed since the `squeal--v0.1.731` tag), Node v26.13.0, chokidar 5.0.0 (the Linux backend). Every daemon, test and profile ran on two boat.dev sandboxes, none on this host. Probes: `probes/watcher-cpu/` (README there; `out/` holds the per-window lines, summaries and profile splits). This file proposes; it does not decide.

Machines (8 vCPU, 16 GB, `large`; CPU class by the notes' BogoMIPS rule):

- **A**: AMD EPYC family 26 model 2 (Zen 5 server), BogoMIPS 6290.54 (about 3.15 GHz base, inferred). Question 1, the three worktrees, option E.
- **B**: family 26 model 68 (Zen 5 desktop), BogoMIPS 8583.87, the Ryzen 9 9950X class. Question 3's options and the profiles. Options are compared only on B.

## The numbers for the decision

This repository tracks **26,490 files in 4,548 directories**; the stat cache holds 26,514 to 26,536 paths per worktree. Every **full reconciliation pass** re-stats all of them: about **31,300 `lstat` calls and 11 git processes per pass**, whatever changed.

| Per full pass, B (9950X), ten passes asked with `squeal status --wait`, three runs | Main thread, CPU-s per pass, median (range) | Daemon process | `lstat` | git | Wall time of a pass | Can it miss or delay an edit? | Tag |
|---|---|---|---|---|---|---|---|
| released 0.1.732 | **0.36** (0.33–0.43) | 0.66 | 31,274 | 11 | 350–860 ms | (today) | verified by experiment |
| **A: the same `lstat` calls, synchronous, 2,048 at a time** | **0.14** (0.14–0.17), −61% | 0.18, −73% | 31,297 | 11 | 194–489 ms | no | verified by experiment |
| C: the same calls on a worker thread | 0.10 (0.10–0.11), −73% | 0.24 | 215 on the main thread | 11 | 201–354 ms | no | verified by experiment |
| B: skip tracked paths the git index vouches for | 0.22 (0.17–0.22), −39% | 0.44 | 290 | 15 | | one pass later, in a narrow race (Q3) | verified by experiment |
| A and B together | 0.25 (0.25–0.31) | 0.52 | 313 | 15 | | as B | verified by experiment |
| D: trust the watcher, re-stat only what git lists | 0.03 (0.02–0.05) | 0.05 | 51 | 4 | 74–276 ms | **yes: missed a real edit** (below) | verified by experiment |

The pass costs the same with any change or none. The profile of the ten released passes (B): 3.78 s busy, **2.58 s (68%) in the watcher**: the re-stat loop (`mapConcurrent` 1.52 s inclusive, `lstatOrNull` 1.18 s, `toAbsolute` 0.36 s), the nested-repository probe (`isInside` 0.43 s, `hasGitEntry` 0.20 s), git (`runGit` 0.45 s), the link check's scratch tree (`askAsDirectories` 0.22 s), the watch spec rebuilt every pass (`buildWatchSpec` 0.11 s); garbage collection 0.34 s. Verified by experiment (profile).

What each kind of change costs a long-running daemon (A, one daemon, warm stores, three runs; main-thread CPU from the write until the daemon was quiet and no test ran):

| Kind (A) | Main thread, CPU-s, median (range) | Of it the watcher | `lstat` | git | Candidates (watch batch / passes) | Write to first test start | Tag |
|---|---|---|---|---|---|---|---|
| one saved test file | 0.10 (0.07–0.13) | the batch, about 0.01 s | 69 | 2 | 1 / none | **235 ms** (213–373) | verified by experiment |
| one saved source file | 6.35 (3.72–6.40) over 197 s | 3 idle passes (the backoff restarts at 30 s) and a 1-path batch; the rest is the 97 test files' results | 96,760 | 37 | 1 / 3 × 26,536 | 120.9 s (120.8–123.1): catch-up waits 120 s of quiet, by design | verified by experiment |
| an editor's atomic save (`.tmp.<pid>.<rand>`, then rename) | 6.19 (5.76–6.57) | as above; the temp file was held out (`TempHold`) | 96,774 | 37 | 1–2 / 3 × 26,536 | 121.3 s (121.3–121.5) | verified by experiment |
| checkout of a branch differing in 100 files | 2.00 (1.87–2.03) | the 100-path batch plus the pass the moved `HEAD` starts at the next idle tick, then the backoff's passes | 96,133 | 38 | 100 / up to 3 × 26,536 | 2.05 s (the changed test files run at once; the later checkouts found their results stored) | verified by experiment |
| `pnpm run build` (rewrites the committed bundles, identical bytes) | 4.05 (3.82–4.86) | three batches of 259–304 paths plus the passes; no revision | 96,086 | 39 | 304 / 3 × 26,536 | none (identical bytes) | verified by experiment |
| `pnpm install --force --offline` | 0.10 (0.06–0.10) | one batch: the installed lockfile, an extra file | 1,446 | 0 | 1 / none | none | verified by experiment |
| a fetch that moves refs only | 0.01 (0–0.01) | nothing: no event reaches the worktree's watch, `HEAD` stays | 0 | 0 | none | none | verified by experiment |
| a file written under an excluded directory (`node_modules/`) | under 0.1 | nothing | 0 | 0 | none | none | verified by experiment |
| **a new ignored directory** under a watched one (`dist/probe1/`, while `dist/` holds tracked files) | **2.66** in 9 s | the watch spec gains an exclusion, so chokidar's watcher is replaced and rescans the tree: **476,122 synchronous `existsSync`**, 93,550 `lstat`, one pass | 93,550 | 21 | 12 / 26,536 | none | verified by experiment |
| nothing for five minutes (three daemons, the healthy one) | **0.75** (0.67–1.04) per 5 min | one full pass (the 5-minute gap) and the idle floor | 31,350 | 11 | – / 1 × 26,536 | none | verified by experiment |

The rescan is the largest single cost the watcher has. On B it came three times in 185 batches, each a 1.8 to 2.9 s batch on its own (`rewatched` in the probe's lines): after the first build of a fresh tree (7.1 s of main thread for the build, 544k `existsSync`; profile: chokidar's tree walk `readdirp` 4.5 s, `_addToNodeFs` 3.9 s, Squeal's `inNestedRepo` 1.6 s inclusive), after a checkout whose tests made a new ignored directory (4.9 s, 484k `existsSync`), and inside an idle window while catch-up tests ran (11.5 s for the window). A later new directory below one already recorded does not rebuild again (`UnlistedDirs`, 001-299): the second and third `dist/probe<n>/` on A cost nothing. Verified by experiment.

In one paragraph: in steady state a daemon of this repository pays the watcher in two lumps, not per edit. Each **full pass** costs 0.36 CPU-s of the main thread on a 9950X (68% of it in the watcher, mostly the promise-per-path re-stat of 26.5k files), and a pass comes after every change several times over (the idle backoff restarts at 30 s, so one saved file brings three passes in the next 3.5 minutes), at every `squeal status --wait`, and every 5 minutes when idle. Each **new ignored directory** costs one chokidar rescan, 2.7 to 7 s. A single saved file's own batch is about 0.01 s and reaches its first test in a quarter second. Doing the pass's `lstat` calls synchronously in chunks (option A) cuts the pass by 61% on the main thread and 73% for the process, with the same calls and the same answers; nothing a user can observe changes except that `status --wait` answers sooner.

## Answers

| # | Question | Answer | Tag |
|---|---|---|---|
| 1 | Steady state, share per kind | Per kind above. The watcher's share of busy main-thread time (B profiles): asked passes 68%; a 100-file checkout's batch 8–12% (its `HEAD` pass adds 0.36 s, all watcher); a saved source file's batch under 5% (the rest is keying and the store); a build with a rescan 76% (28% Squeal's watcher code, 48% chokidar), without one 7%; nothing for five minutes about half (one 0.38 s pass in 0.75 s), at the watch limit about 90%. On A a saved source file's window is about 19% watcher (three passes and the batch, about 1.2 of 6.35 s), a checkout's about 60% (1.2 of 2.0 s; both inferred as passes × 0.38 s plus the batch). Three worktrees: a change in one costs the others nothing; a daemon past the inotify limit passes every 30 s (4.0–4.3 CPU-s per 5 min against 0.75). | verified by experiment |
| 2 | Why each check exists | 23 calls traced to their rows (section 2). Spec 001 D2 mandates the per-pass re-stat of every cached file; it does not mandate rebuilding the watch spec every pass, re-walking linked directories the cache already lists, or a per-directory `.git` probe for paths git lists. | read in source code, read in official docs (spec 001) |
| 3 | What could replace them | A (synchronous re-stat), C (worker thread), E (cached nested-repository check in chokidar's filter) change nothing a user can observe. B (index-vouched) can notice a lost-event edit one pass later. D (trust the watcher) missed a real edit. | verified by experiment |
| 4 | How often, on this host | 40–205 daemon starts and 10–81 logged daemon-hours a day; 1,425 revisions in 7 days in the worktrees that still exist; 6% of revisions change over 100 paths, mostly `bench/results` arriving with a merge or pull. Passes are not logged: at least 12 per daemon-hour, plus about 3 per change burst, plus one per `status --wait`. | read in stores and logs (counts), inferred (pass counts) |
| 5 | The answer | Option A first, then E (section 5). | inferred from the measurements |

## 1. Method and the steady-state kinds

**Daemon.** `squeal-<variant>.mjs daemon <root>` started as `ensure` spawns it, with `count.mjs` preloaded (`node --import`): it wraps the `node:fs`, `node:fs/promises` and `child_process.spawn` functions in the daemon's main thread and counts calls and git subcommands. A patched bundle (`patch.mjs`, variant `instr`) writes one line per pass and per watch batch: trigger, candidates, and the wall time of the git, re-stat and delivery phases. Main-thread CPU is `/proc/<pid>/task/<pid>/stat`, the process's `/proc/<pid>/stat`, both in 10 ms ticks. Each window: snapshot, the change, wait until the main thread had 5 quiet seconds and the store showed no run in flight (kinds that queue tests waited first for a run to start, at most 200 s), snapshot. Before each window the probe waited past the next idle pass. The stores were warm: the first daemon ran its clean start, its complexity count and 112 test files before any window. The baseline is lookup-only (this repository's config), so nothing ran in the background between windows.

**What the windows include.** A kind's window holds everything the change caused, test results included; the idle passes the change brought (at +30, +90, +210 s) fall in windows longer than 30 s. The idle floor of the main thread (presence polls, heartbeat, garbage collection) is in every window: about 0.35 CPU-s per 5 minutes on A (the healthy idle window less its one pass).

**Nothing for five minutes** (A, five consecutive 300 s windows with three daemons, after the changes below). A healthy daemon whose backoff reached its 5-minute gap: **0.75 CPU-s per 5 minutes** (0.67–1.04, `wt1`, five windows), of which one full pass (31,350 `lstat`, 11 git) and the idle floor (presence polls, heartbeat, garbage collection, about 0.35 s). A daemon at the system's watch limit passes every 30 s: **3.9–4.3 CPU-s per 5 minutes** (`wt0` 4.27, 4.05–4.34; `wt2` 3.88, 3.77–4.25; 10 passes, 313k `lstat`, 110 git each window). One full pass on A, ten asked in a row, three runs: **0.38 CPU-s** (0.36–0.40), process 0.70. Verified by experiment.

**Three worktrees, only one changing** (A: `wt0` = the repository, `wt1`, `wt2` from `git worktree add`, each with dependencies and a daemon; three runs per kind; `out/A/q1b.txt`). What the two unchanged daemons pay:

| Kind in `wt0` | `wt0` main CPU-s | `wt1` (healthy) | `wt2` (at the watch limit) |
|---|---|---|---|
| saved source file (320 s window) | 12.6 (4.2–14.3) | 0.82 (0.60–1.20): its own idle pass | 3.77 (3.50–4.64): its 30 s passes |
| saved test file | 0.13 | 0.005 | 0.005 |
| checkout of 100 files (207 s) | 2.85 (2.77–3.18) | 0.55 (0.36–0.66) | 2.75 (2.50–2.77) |
| new ignored directory (rescan in `wt0`) | 2.53 (2.53–2.60) | 0.01 | 0.38 |
| fetch moving refs | 0 | 0 | 0.33 (a pass of its own) |

A change in one worktree costs the other daemons nothing: no event crosses worktrees (each watches its own tree; the common git dir is outside both), and nothing in the store wakes them. They pay their own passes only. **But three worktrees of this repository do not fit the default inotify limit**: each daemon holds about 31,000 watches (30,773 and 30,916 read from `/proc/<pid>/fdinfo`), the sandbox allows 65,536 per user (`fs.inotify.max_user_watches`, a common default), so `wt2` got 3,781 watches and an ENOSPC at start, and `wt0` an ENOSPC at its next new directory. From then on, by design (`IdleBackoff`, row 025-04), each such daemon runs a full pass every 30 s for the rest of its life (about 1.3% of a core on A) and finds an edit behind a refused watch only at that pass, up to 30 s later; the daemon says so once ("Until the daemon restarts, changes to the paths it could not watch are found by the 30 s pass only"). This host allows 501,369 watches, so its daemons are not there (six daemons read, the largest at 31,079 watches). A rescan opens the new chokidar watcher before it closes the old one (`chokidar-backend.ts`, `update`), so for a moment a daemon holds twice its watches: two worktrees of this repository plus one rescan already pass 65,536 (inferred, not measured).

## 2. Why each check exists

Traced with `git log -S`/`-L` and the tests; the full table is the probe's `out/q2-trace.md`. In a full pass (`Feed.reconcileNow`):

| Call | Per pass, here | Rule it holds; origin | Already answered elsewhere? |
|---|---|---|---|
| `lstat` of every cached path, through `mapConcurrent` (64 in flight) | 26,536 | Spec 001 D2: "a re-stat of every file in the hash cache [...] bounds the damage of a lost event to latency, never to a false current" (`a1009c9559`; concurrency `4a1033dc50`; `reconcile-pass.test.ts`) | No: it is the net for lost events. For a clean tracked file, `git status` in the same pass already compared its stat with the index (option B). |
| `hasGitEntry` per ancestor directory (`NestedRepoProbe`) | about 4,550 | Spec 001 D1: a directory with its own `.git` is opaque (`4a1033dc50`; `change-feed.test.ts` "produces no candidates from inside a nested worktree") | Mostly: the spec's exclusions already hold `status.nestedRepos` and submodules; chokidar's filter asks the same question again, uncached. |
| `git status -uall`, `ls-files --ignored --directory`, `config --file .gitmodules`, `check-ignore` of the ignored directories | 4 git | D2's `git status`; the watch spec (`bd6570da00`) | The spec rebuild is mandated only when a `.gitignore` changes or a `.git` entry appears (D2); those are watched (`SPEC_INPUTS`). Every pass rebuilds it since the first change feed. Only `info/exclude`, `core.excludesFile` and `.gitmodules` edits are not watched. |
| `committedSince` (`git diff --name-only` or `ls-files`) | 0 unless `HEAD` moved | 011-199 (`8079257317`; `committed-add.test.ts`) | |
| links: `isLinkedDir`, `topLinks`, `inOtherRepository`, `ignoredLinks`, `ignoredAsDirectories` (scratch tree: `rm`, `mkdir`, `copyFile` of each `.gitignore`, `check-ignore --no-index`), walk and `stat` of the files under each observed link, `LinkedWatches.update` | 11 links; about 6 git, 25 `copyFile`, 87 `readdir` | 001-118, 001-120, 001-166, 001-300 (`5f42a46386`, `bfd85f7cb5`, `6d1c717874`) | Recomputed every pass for unchanged links; the files behind the links are also in the cache, so they are stat'ed twice. |
| `gitHead` | 1 in the feed, 2–3 more in the scheduler | 011-199, 011-239 | Read 3–4 times per pass. |
| `candidatesKey`: `JSON.stringify` of all 26.5k candidates | 1 | 025-04 (idle backoff; the code cites "row 024-04", a mislabel) | |

In a watch batch (`candidatesFromHints`): one `check-ignore` per batch (D2), a serial `lstat` per path, a walk of a directory hint, a scan of the whole tracked set per deleted path. chokidar has already `stat`'ed each path for its event, and the scheduler `lstat`s a changed path again before hashing: three stats per edited file. chokidar's `ignored` filter calls `inNestedRepo`, a **synchronous `existsSync` per ancestor per path, uncached** (001-299, `bc808b3d3a`; `watch-count.test.ts`), for every entry of every initial scan: that is the 476k calls of a rescan.

## 3. What could replace them

Each option is a patched copy of the 0.1.732 bundle (`patch.mjs`), not product code.

**A. The same `lstat` calls, synchronous, in chunks of 2,048 with a `setImmediate` between them** (`sync`). Same calls, same answers (absent, directory, symlink, stat), same nested-repository probe, in the same pass. Saves 0.22 CPU-s of main thread and 0.48 CPU-s of process per pass (B); the re-stat phase falls from 240–310 ms to 78–130 ms of wall time, so the longest synchronous stretch is about 10 ms per chunk (inferred: the phase over its 13 chunks). Kinds: every pass of every kind above, about 0.6 CPU-s per saved source file and per checkout on B (three passes), 0.22 s per `status --wait`. The time to the first test start does not change (passes do not gate a batch); `status --wait` answers about 0.2 s sooner. Misses nothing new. Verified by experiment, including the lost-event case.

**B. Skip the tracked paths the git index vouches for** (`index`): a path `git status` does not list, whose clean index oid (`readCleanIndexHashes`, the rule of spec 001 D3 that the start seed already trusts: not assume-unchanged or skip-worktree, no converting attribute, `core.autocrlf` off) equals the cached hash, is not re-stat'ed; the links the last pass saw and every path of the first pass still are. My first build vouched for symlinks too and dropped the link walk (readdir 870 → 38 per ten passes); fixed and measured again. Saves 0.14 CPU-s per pass on the main thread but adds 0.22 s of process CPU: its own `git status`, `ls-files --stage -v` and `check-attr` of 26.5k paths cost more than the `lstat` calls they save once A is in. **Can notice an edit one pass later**: one whose watcher event was lost and that landed during the pass's own `git status` (about 100 ms here); today's re-stat, which runs after the status, sees it in the same pass. Worth it only with the feed's own status reused and the index read without spawning git, which this probe did not build.

**C. The re-stat on a worker thread** (`worker`): A's loop in a `worker_threads` worker; the main thread posts 26.5k paths and receives the stats. Main thread 0.10 CPU-s per pass, but the process pays 0.24 (the copy both ways). No change a user can observe. Pays more on the main thread than A, less for the machine.

**D. Trust the watcher: re-stat only what git lists** (`trust`). **It missed an edit.** The case: `docs/vision.md` edited (seen), then put back to its committed bytes through a shared `mmap`, which inotify does not report (inotify(7), man-pages 6.7: "does not report file accesses and modifications that may occur because of mmap(2), msync(2), and munmap(2)"; read in official docs); `git status` is clean, so D never re-stats it and the cache keeps the edited hash: revision 51 before and after (and 83 before and after in the second run), against a new revision for the released watcher (11 → 12), A (19 → 20), C (27 → 28), B (67 → 68) and A+B (75 → 76) (`out/B/lost-event.jsonl`). Any test that reads that file keeps the result of the edited bytes. D also drops the link walk, so an edit behind a linked directory waits for the link's own watch. Not an option; it bounds what trusting events could save.

**E. Remember "does this directory hold `.git`" in chokidar's filter** (`nestcache`), forgotten whenever chokidar reports a path named `.git` (that entry stays watched, `chokidar-backend.ts`). A, the new-ignored-directory change three times each: `existsSync` per rescan 476,116 → 2, main thread **2.80 → 2.36 CPU-s** (2.75–3.00 against 2.03–2.41), process 4.75 → 4.53; asked passes unchanged (0.38 against 0.43 per pass, within the spread). No change a user can observe: the `.git` entry that would change an answer is watched, and its event clears the cache; a `.git` created during chokidar's own initial scan could be missed by the cache as today's uncached check can race it too (inferred). Verified by experiment. A rescan's other parts (chokidar's own walk and `lstat` per entry) remain; avoiding the rescan itself for a directory that was just created (the reason for replacing the watcher, 001-299, is chokidar's `unwatch` keeping descendants' watches, and a just-created directory has almost none) was not prototyped.

Not built: one git call per batch in place of the per-batch `check-ignore`, which is already one call; a directory-mtime cache (an in-place write does not change its directory's mtime, so it would miss edits whose event was lost); rebuilding the watch spec only on its watched inputs plus a stat of `info/exclude`, `core.excludesFile` and `.gitmodules` (saves 3 git processes per pass, about 0.03 s of main thread, inferred from `buildWatchSpec` 0.11 s per ten passes).

## 4. How often, on this host

Read-only, counts only; other repositories are named by number.

- **Size.** This repository: 26,490 tracked files; the stat cache holds up to 26,514 paths per worktree, in 34 worktrees (829,519 rows). The other repositories with stores here: 584 to 9,214 per worktree. A pass here re-stats 3 to 45 times what one there does.
- **Daemons.** Starts per day over the last 8 days: 92, 40, 149, 140, 99, 74, 205, 191; logged daemon-hours (first to last line per process, a lower bound): 30.8, 10.0, 48.2, 52.1, 22.6, 13.4, 71.0, 80.9.
- **Revisions.** 1,425 in 7 days, in the worktrees that still exist (a deleted worktree's revisions go with it): 1,207 on 12-01 in 30 worktrees, 206 on 11-30. By trigger: watch 1,320, interval 92, start 11, dropped events 2. Changed paths per revision: 1: 722 (51%); 2–5: 211; 6–20: 216; 21–100: 188; 101–1,000: 85; over 1,000: 3. Of the 88 over 100 paths, 68 came with a moved `HEAD` (merge, pull, checkout) and 20 without; most are `bench/results` (up to 1,177 files) and `plugins/*` bundles.
- **Passes.** Not logged and not stored (a pass that changes nothing makes no revision). Inferred from the code: at least 12 per daemon-hour when idle (5-minute gap), about 3 more per change burst (30, 60, 120 s gaps), one per `squeal status --wait` (270 slow ones logged in two days, median sync wait 48 s; the fast ones are not logged), `squeal code` and `run --all`, and one per `HEAD` move. At 71–81 daemon-hours a day that is at least 850–970 idle passes a day, plus bursts and asked passes: several thousand passes a day, each 0.36 CPU-s on a 9950X and 0.38 on A: roughly 6 to 30 CPU-minutes of main thread a day across all daemons (inferred). That is under 1% of the 1.9 to 3.0 cores the brief names as this host's steady daemon load; the passes are not what keeps the host's main threads busy (see open question 1).
- **Rescans.** Not countable from logs.

## 5. Recommendation

**Build option A first; it changes nothing a user can observe.** The re-stat of a pass, and of a watch batch (`candidatesFromHints` stats serially, one `await` per path), done with synchronous `lstat` calls in chunks, the `.git` probe of each ancestor with them. Same calls, same answers, same pass. It cuts a pass from 0.36 to 0.14 CPU-s of main thread on a 9950X (−61%, three runs each) and from 0.66 to 0.18 CPU-s of process time; on A a pass is 0.38 s today and would be about 0.15 (inferred from B's ratio). Per kind (A, three passes per change, inferred from the per-pass saving): a saved source file −0.7 s of 6.35 s busy (11%), a checkout −0.7 of 2.0 (35%), a build −0.7 of 4.05 (17%), five idle minutes −0.23 of 0.75 (31%), a daemon at the watch limit −2.3 of 4.3 per five minutes (53%), each `status --wait` −0.22 s and about 0.2 s sooner. The time from a write to the first test start does not change. Cost: `candidates.ts` (`candidatesForReconcile`, `candidatesFromHints`, `NestedRepoProbe`), about 60 lines; the tests that pin today's behaviour are `test/watcher/reconcile-pass.test.ts` ("re-stats 10,000 tracked paths within the budget"), `change-feed.test.ts` (nested worktrees, renamed directories), `linked-dirs.test.ts`, `foreign-links.test.ts`, `committed-add.test.ts`, and the lost-event case above as a new test. The risk is the event loop: a synchronous `lstat` blocks it, about 10 ms per 2,048 paths here, but seconds on a slow network filesystem; chunk by elapsed time (yield every few milliseconds) rather than by count, and measure on such a filesystem before release.

**Then E**, small and safe: 0.44 CPU-s and 476k synchronous calls off every rescan (−16%). The larger cost behind it, the rescan itself (2.4 to 7 s each), needs a design: replace the watcher only when the newly excluded directory existed before the batch, and unwatch a just-created one in place; not prototyped, and it touches the reason for 001-299, so it goes to the human with a measurement first.

**Not B or C as built.** B saves `lstat` calls but spends more on its own git calls than A leaves to save; it would pay only with the pass's own `git status` reused and the index read without spawning git, and it can notice a lost-event edit one pass later. C takes 0.04 s more off the main thread than A but costs the machine 0.06 s more per pass. **Not D**: it missed an edit.

Cheap items from question 2 that change nothing a user can observe, not measured one by one: rebuild the watch spec only when its watched inputs change, plus a stat of `info/exclude`, `core.excludesFile` and `.gitmodules` (3 git processes a pass, about 0.01 s of main thread from the profile's `buildWatchSpec`); remember the link answers and the scratch tree while no `.gitignore` above a link changed (`askAsDirectories` 0.02 s a pass); read `HEAD` once per pass; skip the second `git status -unormal` when a pass makes a revision.

## Open questions

1. **What the host's steady 1.9 to 3.0 cores of daemon main threads are.** By this file's arithmetic the watcher's passes are under 1% of it, and a healthy idle daemon costs 0.0025 of a core. Not determined, because no daemon may be profiled on this host; a profile of a busy daemon under this host's workload (many test results per hour) on a sandbox replaying it would decide. The coverage step is off here, so the remaining candidates are the scheduler's keying and store work around test results (`instr-src`: keying, store and scheduler 46% of a saved file's busy time).
2. **How many passes a day.** Passes are neither logged nor stored. A counter per trigger in the daemon's minute line would turn section 4's inference into a count.
3. **How many rescans a day.** Not countable from logs; the same counter would show them.
4. **Option A on slow filesystems and on macOS.** A synchronous `lstat` on NFS or a FUSE mount was not measured; the macOS backend (@parcel/watcher) was not run at all.
5. **This host's CPU class.** Every number is on Zen 5 (A, B); this host is Zen 3. The ratios between options should hold; the absolute seconds will differ.
6. **A rescan doubling the watches for a moment** (the fresh chokidar watcher opens before the old one closes): inferred from the code, not measured past the limit.
7. **The code comments citing "Row 024-04" for the idle backoff** mean row 025-04 (spec 025 D4.2); a comment fix, not a behaviour.

## Sandboxes and cost

| Id | Type | Used for | Created | Deleted | Cost |
|---|---|---|---|---|---|
| `bx_m8zdxph3` | large (8 vCPU, 16 GB, 2x rate) | B: options, profiles | 16:34:57Z | 18:27:23Z | 13,482 billed seconds, $0.135 (`boat usage`) |
| `bx_5ft7ummc` | large | A: question 1, three worktrees, option E | 16:17:27Z | 19:44:54Z | 24,893 billed seconds, $0.249 |

Together about 5.3 sandbox-hours of the large type, **$0.38**, inside the plan's included hours. One stop on A: its daemon stopped itself after 60 minutes with no registered consumer (`daemon.idleExitMinutes`), and an offline reinstall failed against the probe's own cache; the third repetition of question 1 ran after `daemon.idleExitMinutes` and `unusedExitMinutes` were set to 600 in that copy's `squeal.config.json` (a sandbox-only commit).

## Sources

- Code at `1054dd2ad4` (0.1.732): `src/core/watcher/` (`change-feed.ts`, `candidates.ts`, `git.ts`, `links.ts`, `linked-exclusions.ts`, `linked-watch.ts`, `watch-spec.ts`, `chokidar-backend.ts`, `atomic-save.ts`, `unlisted-dirs.ts`, `root-recheck.ts`), `src/core/fs/concurrency.ts`, `src/core/fs/git-layout.ts`, `src/core/hash/git-index.ts`, `src/core/hash/stat-cache.ts`, `src/core/daemon/daemon.ts` (`requestSync`), `src/core/daemon/lifecycle.ts`, `src/core/commit/boundary.ts`, `squeal.config.json`.
- Spec 001 D1, D2, D3 (`docs/specifications/001-core-loop/spec.md`); spec 025 D4.2 (`../spec.md`).
- inotify(7), man-pages 6.7 (read on sandbox A, NOTES): "The inotify API does not report file accesses and modifications that may occur because of mmap(2), msync(2), and munmap(2)."
- Prior work: `../../020-quality-gate/research/coverage-remote-cost.md` section 4 and its probes (`prof.mjs`, `analyze-prof.mjs`), `../../011-core/research/daemon-idle-cpu.md`.
- Probes and outputs: `probes/watcher-cpu/`.
