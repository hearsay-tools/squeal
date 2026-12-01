# Coverage collected on the remote: what it costs here, what the gate then reads, and where the daemon's CPU goes (row `gate-run-place`, part 2, topic B)

Researcher, 2026-12-01. Brief: `gate-cpu-brief.md`, topic B, with the parent's question 4 (where a busy daemon's main thread spends its time). Squeal **0.1.709** (this branch, `a345f2b205`; the committed `plugins/claude-code` bundle), Node v26.13.0, Vitest 5.0.3. Every test, daemon and gate ran on boat.dev sandboxes, none on this host. Probes: `probes/coverage-remote-cost/` (README there).

This file proposes; it does not decide.

## Decided, 2026-12-01 (added by coordinator 0b48821d; the human through task 8e9f68fe)

- **Coverage in this repository stays off** ("Q20 Coverage: Yes, leave it off"). `squeal.config.json` is unchanged. The daemon's cost is paid on every change (+58% main-thread work here), the gate's saving twice in 11 days.
- **No spec for the gate sending its runs to the remote** ("Q21 Remote: Yes, no spec now"). Dropped for now; to be asked again if gate use grows, for example if agents are told to run the gate before every pull request. The small alternative noted then: the gate keeps its own runs also with coverage off.
- **The daemon's own CPU: the watcher first** ("Q22 CPU: Yes, the watcher first"). Work starts with the file watcher's per-path checks and git calls (section 4), as new work after the lanes of 2026-12-01 have landed: one researcher on boat.dev, then design and build. It is not part of row `gate-run-place`.

## The numbers for the decision

Machines (8 vCPU, 16 GB each, `large`; CPU class by the notes' BogoMIPS rule, neither of the two classes the notes list):

- **A**: AMD EPYC family 25 model 160 (Zen 4c), BogoMIPS 5099.99 (2.55 GHz base, inferred). This repository.
- **B**: AMD EPYC family 26 model 2 (Zen 5 server), BogoMIPS 6399.99 (3.2 GHz base, inferred). The bench's 500-file project in 3 worktrees.

The remote is the fake `ssh` of the repository's own remote tests (spec 029 D2.5, `test/runner-host/remote/providers/fake-ssh.ts`, as a script): a second login directory on the same sandbox, with its own HOME and `XDG_RUNTIME_DIR`, `lanes` and `runners` `"all"`, `whenLost: "not-run"`, `environmentMode` and `coverage` at their defaults (`remote-key`, `"remote"`). No credential, token or `remote.json` of the human left this host. Because the "remote" shares the sandbox's 8 vCPUs, the daemon's own CPU is measured per process and per thread, and the times from an edit to its result include the remote's test time on the same machine.

| What | Coverage off | Coverage on, collected on the remote | Machine | Tag |
|---|---|---|---|---|
| **This repository**, one change selecting 94 test files: daemon main thread | 41.3 CPU-s | 65.3 CPU-s (+24.0, +58%) | A, one run each | verified by experiment |
| same, whole daemon process (all its threads) | 80.7 CPU-s | 107.7 CPU-s (+27.0) | A | verified by experiment |
| same, daemon memory, peak / median | 1,170 / 949 MiB | 1,368 / 1,101 MiB | A | verified by experiment |
| same, of the main thread's busy time, the coverage step (records stored, CRAP judging) | 0 | 23.7 s, 35% | A | verified by experiment (profile) |
| **Bench project**, 12 edits (597 test-file runs): daemon main thread | 3.85 CPU-s (3.56–4.06) | 5.56 (5.37–6.20), +44% | B, median of 3 | verified by experiment |
| same, whole daemon process | 5.94 (4.80–6.25) | 8.95 (8.39–9.79), +51% | B | verified by experiment |
| same, daemon memory, peak / steady | 267 / 241 MiB | 321 / 299 MiB | B | verified by experiment |
| same, edit to result, 11 edits of 1 to 25 test files | median 1.5 s each | median 1.5 s each | B | verified by experiment |
| same, edit to result, `src/core.ts` (500 test files) | 22.2 s (22.2–23.2) | 26.3 s (24.2–27.4) | B | verified by experiment |
| same, test CPU on the remote (moves off this machine) | 41.1 CPU-s | 58.0 CPU-s (+41%) | B | verified by experiment |
| **Gate, this repository**, wide change (425 files): what runs here | 425 files, 436 to 438 s, 1,771 CPU-s, every run | first run after the daemon finished: 87 files, 169 s, 545 CPU-s (338 read); second: 10 files, 36 s, 60 CPU-s (415 read), and every later run the same 10 | A | verified by experiment |
| **Gate, this repository**, narrow change (94 files): what runs here | 94 files, 98 to 127 s, 278 to 414 CPU-s, every run | first run after the daemon finished: 1 file (an `alwaysLocal` latency test), 112 s, 143 CPU-s (93 read); second: 0 files, 17.7 s, 34 CPU-s (94 read) | A | verified by experiment |
| **Gate, bench**, 500 files / 25 files: what runs here | 500 files, 20.5 to 21.1 s, 132 to 137 CPU-s / 25 files, 2.4 s, 8.6 CPU-s, every run | 0 files: 500 read, 2.0 to 2.2 s, 3.3 to 3.6 CPU-s / 25 read, 1.7 to 1.8 s, 2.7 to 2.9 CPU-s | B | verified by experiment |

In one paragraph: coverage collected on the remote doubles the busy share of this machine's daemon main thread while it records a change's results in this repository (0.14 of a core with coverage off, 0.28 on; 24 CPU-s more for 94 test files, about 250 ms per test file), almost all of it in the coverage step that stays local wherever the tests run: writing the records to the code store and judging CRAP. In the bench project the same step costs about 2 to 3 ms per test file, so the cost is per record size, and this repository's records are large. In exchange the gate mostly stops running its selection here. In the bench it reads every file and runs nothing (2 s and 3 CPU-s instead of 21 s and 135 CPU-s). In this repository it still runs some files here on its first run after the daemon finished, and a few on every run: wide change 87 then 10 files (169 s then 36 s, against 437 s and 1,771 CPU-s with coverage off), narrow change 1 file then none (112 s then 18 s, against 98 to 127 s). With coverage off the gate runs its whole selection here every time, and a second run on the same bytes runs it again.

## Answers

| # | Question | Answer | Tag |
|---|---|---|---|
| 1 | Cost to the local daemon, coverage on (remote) against off | Main thread +44% on the bench (+1.7 CPU-s per 597 test-file runs), **+58% in this repository (+24 CPU-s for one 94-file change)**; whole daemon +51% / +27 CPU-s; memory +54 to +200 MiB; edit to result unchanged for small edits, +4 s (+19%) for a 500-file edit, which includes the remote's own coverage cost on the shared machine. The local part is the coverage step (store the records, judge CRAP); mapping the V8 data moved to the remote with row 026-13 (2026-11-24, spec 026 D9) and adds 41% to the remote's test CPU. | verified by experiment; mapping place read in source code |
| 2 | What a gate run reads after the remote's runs stored their results with coverage | Bench: 500 of 500 and 25 of 25, nothing run here, 2 s. This repository, once the daemon finished: wide 338 of 425 read and 87 run here (169 s, 545 CPU-s), the second run 415 read and 10 run (36 s, 60 CPU-s), the 10 never kept; narrow 93 of 94 read and 1 run (112 s, an `alwaysLocal` latency file), the second run 94 of 94 (18 s). Coverage off: 0 read, every file run here (425 files: 437 s, 1,771 CPU-s), the second run the same. | verified by experiment |
| 3 | Whether the machines must match | **Yes.** Remote on Node 24.22.1, gate on Node 26.13.0: the gate read 0 of 25 and ran all 25 here (3.0 s, 8.6 CPU-s), then kept them under its own key, so its second run read 25 of 25. Where the project pins Node exactly (this repository's `.node-version` 26.13.0) or not at all, a remote on another Node is refused, nothing runs remotely, and with `whenLost: "not-run"` the daemon does not even list its test files. | verified by experiment; refusal rule read in source code |
| 4 | Where a busy daemon's main thread goes | This repository, coverage off, 304 s profile: busy 40.2 s; **watching and hashing 16.7 s (42%)**, mostly `lstat` of watcher candidates; counting complexity 10.6 s (26%, the clean start's count of 5,072 files still running); store 1.1 s. Coverage on, 238 s: busy 67.8 s; **coverage step 23.7 s inclusive (35%)**, watching 18.1 s (27%), complexity 11.9 s, store 11.5 s (mostly the code store inside the coverage step). Bench: busy 4.6 to 7.2 s over 48 to 81 s, store a third. | verified by experiment (profiles) |

## 1. What coverage on costs the local daemon

**Work, bench (machine B).** `bench/gen-project.mjs` 500 test files, 6 cases each, the `wt-3` shape: worktrees `wt0` to `wt2`, each with a daemon and the remote. Each repetition starts from no store: `squeal run --all --wait` in `wt0` on the remote, `squeal stop`, then a clean start of all three daemons (the baseline lookup finds all 500), then 12 edits in `wt0`, one at a time, each changing one function's body: modules 15, 40, 190 (1 test file each), 57, 260 (3), 78, 203 (7), 127 (9), 101 (15), 150, 225 (25), and `src/core.ts` (500). After each edit, `squeal status --wait 600000 <path>` (the time to result), then `squeal status --wait` until quiet. Arms alternate (off, on / on, off / off, on), 3 repetitions each. `sampler.mjs` reads `/proc` every 500 ms: the daemon's CPU (all threads), its main thread's (`/proc/<pid>/task/<pid>`), its RSS, and its descendants', split by HOME into local and remote.

| Edit list (42 to 53 s) | Off, median (range) | On | Change |
|---|---|---|---|
| `wt0` daemon, main thread | 3.85 CPU-s (3.56–4.06) | 5.56 (5.37–6.20) | +1.71, +44% |
| `wt0` daemon, process | 5.94 (4.80–6.25) | 8.95 (8.39–9.79) | +3.01, +51% |
| `wt0` daemon's local children | 1.94 (1.56–2.74) | 3.74 (2.02–4.63) | +1.8 |
| three daemons, main / process | 4.08 / 6.41 | 5.95 / 9.53 | |
| remote test processes | 41.1 (39.5–42.1) | 58.0 (53.2–58.7) | +17, +41% |
| clean start to settled (5.9 to 6.4 s), `wt0` main / process | 1.26 / 1.78 | 1.65 / 2.47 | |
| `wt0` RSS, peak / median during the edits | 267 / 241 MiB | 321 / 299 MiB | +54 / +58 |
| edit to result, 11 small edits | 0.5 to 2.6 s, median 1.5 | 1.5 to 2.6 s, median 1.5 | none measurable |
| edit to result, `src/core.ts` | 22.2 s (22.2–23.2) | 26.3 s (24.2–27.4) | +4.1 s, +19% |
| sum of the 12 times | 38.3 s | 45.1 s | +6.8 s |

The local children are the daemon's store process (`squeal wt0 store`: 0.5 to 1.2 CPU-s off, 1.7 to 2.7 on, over a whole repetition), a short local Vitest process, and short-lived processes that ended before their command line was read: git calls and the fake `ssh` script's logging `node`, which a real ssh client replaces with its own cost. The edit-to-result times are counted in the poll steps of `status --wait`; a small edit's 0.5 to 1.5 s spread is that step, not the arm.

**Work, this repository (machine A).** One change, `void 0;` added to `keptAntigravityCli` (`src/harness/antigravity/kept.ts`), reached the daemon as a checkout of a branch: 94 test files ran on the remote and 2 `alwaysLocal` latency files here. One run per arm, from a fresh store, profiled (question 4), sampled from the checkout to quiet.

| One 94-file change | Off | On |
|---|---|---|
| span, checkout to quiet | 301 s | 236 s |
| daemon main thread | 41.3 CPU-s | 65.3 CPU-s |
| daemon process | 80.7 CPU-s | 107.7 CPU-s |
| daemon RSS, peak / median | 1,170 / 949 MiB | 1,368 / 1,101 MiB |
| remote test processes | 384 CPU-s | 444 CPU-s |

Local children here were 76 to 134 CPU-s: the two `alwaysLocal` latency files (`squeal.config.json`, `remote.alwaysLocal`) and the esbuild and Node processes they start, so they are test work, not daemon work. One run per arm: the spread is not known; the bench's ranges are about ±10%.

**Which part is local whatever the place of the tests** (read in source code, 0.1.709). A remote host maps each run's V8 data where it ran and sends records of about 25 KiB per file back with the run's reply (`src/core/runner-host/remote/coverage.ts`, spec 026 D9, commit `f50c76bae9`). The daemon here keeps a record only after the run's blob proof, writes it through the code store (`CoverageWriter`, `putPartsBatch`), and then runs the coverage step: `runCoverageStep` (`src/core/code/crap/step.ts`) judges each changed function's CRAP from the stored records (`judgeEarly`, `walk`, `coverageOf`, `joinCoverage`). Storing and judging stay here; mapping moved to the remote. With the tests run here, the mapping (`coverage-map.mjs`) would be local too; that case was not measured, since a remote could be set up.

## 2. What a gate run then reads

`squeal code --base <base> --json --timeout 3000`, under `/usr/bin/time -v` (CPU seconds include the gate's Vitest workers, 7 at once on 8 vCPUs). "Read" and "ran" are the gate's own lines (`N of M selected test files read from the stores`) and its report's `runs[].from`.

**This repository (machine A).** Wide: `void 0;` in `median` (`src/core/code/gate/estimate.ts`), 425 selected (020-38 had 160 at 0.1.451; 94 of today's 425 are selected by `squeal.config.json` inputs, not imports). Narrow: `keptAntigravityCli`, 94 selected (90 by declared inputs).

| Change | Coverage | Run | Selected | Read | Ran here | Wall | CPU-s | Peak RSS |
|---|---|---|---|---|---|---|---|---|
| narrow | off | 1 | 94 | 0 | 94 | 127 s | 414 | 844 MiB |
| narrow | off | 2 | 94 | 0 | 94 | 98 s | 278 | 824 MiB |
| wide | off | 1 | 425 | 0 | 425 | 438 s | 1,772 | 1,229 MiB |
| wide | off | 2 | 425 | 0 | 425 | 436 s | 1,771 | 1,232 MiB |
| narrow | on, daemon not finished | 1 | 94 | 75 | 19 | 77 s | 193 | 845 MiB |
| narrow | on | 2 | 94 | 94 | 0 | 18.7 s | 33 | 860 MiB |
| wide | on, daemon not finished | 1 | 425 | 92 | 333 | 504 s | 1,723 | 1,289 MiB |
| wide | on | 2 | 425 | 327 | 98 | 196 s | 609 | 1,382 MiB |

Repeated with coverage on (`q2b.sh`, `q2c.sh`), each gate started only once `status --wait` returned **on quiet** for the changed path and then for the worktree:

| Change | Coverage | Run | Selected | Read | Ran here | Wall | CPU-s | Peak RSS |
|---|---|---|---|---|---|---|---|---|
| narrow (daemon 325 s on the remote) | on | 1 | 94 | 93 | 1 | 112 s | 143 | 880 MiB |
| narrow | on | 2 | 94 | 94 | 0 | 17.7 s | 34 | 859 MiB |
| wide, remote lost during the daemon's runs (256 files not run) | on | 1 | 425 | 95 | 330 | 424 s | 1,623 | 1,339 MiB |
| wide, same | on | 2 | 425 | 328 | 97 | 185 s | 601 | 1,342 MiB |
| wide, fresh store, the daemon's 425 runs finished (1,266 s on the remote, one lost-and-reconnected remote inside) | on | 1 | 425 | 338 | 87 | 169 s | 545 | 1,319 MiB |
| wide, same | on | 2 | 425 | 415 | 10 | 36 s | 60 | 1,144 MiB |

The 10 files of the last row are never kept: "0 of 10 completed test files are kept in the stores; the next run on the same bytes runs all 10" (`test/status/*` 6, `test/delivery/*` 2, `test/evals/*` 2). Of the 87 the first run ran, 5 are `alwaysLocal` latency files and the rest mostly CLI tests (`test/cli/status-at*`, `code-gate-*`) and gate tests (`test/code/gate/collect-*`); why the daemon's results for them were not read is not determined (see open question 1).

The one file the narrow run ran here is `test/harness/opencode/latency.test.ts`, an `alwaysLocal` file that the daemon ran on this machine and passed. Why its stored result was not read is not determined; it alone took the run's 112 s and 143 CPU-s. In the wide repetition of `q2b.sh` the remote's Vitest runner host did not answer for 30 s and the daemon stopped it: "remote fakebox unreachable ... (the vitest runner host did not answer run, nor tell it is alive, within 30000 ms; Squeal stopped it)". With `whenLost: "not-run"`, 256 of the 425 files stayed without a result, and the gate ran them here. Squeal said so in `status` ("256 test files without a result: vitest: remote fakebox unreachable; not run here"); it is a liveness event of the loaded sandbox, not a wrong result.

The two "daemon not finished" runs started when `squeal status --wait` returned **on news** (failures arrived) while the daemon still had files running (narrow: 12 running) or queued (wide: 328 queued); the gate then ran those files here. The second runs read what the daemon and the first gate had stored since. Two more lines matter for this repository:

- The gate did not keep 88 of the 333 files it ran in the wide run: "88 completed test files were not kept in the stores, because they read paths first seen during the run (`.claude/plugins/installed_plugins.json`, `.codex-plugin/plugin.json`, `.corepack.env` and 139 more)". The next run ran them again (98 to run), then kept 88 of those 98: two runs to settle.
- Failed files are read, not run: "2 failed test files were read from the stores and did not run here", with `--rerun-stored-failures` to run them. One of them, `test/harness/codex/packaging/runtime.test.ts`, fails **only on the remote**: its `git check-ignore` exits 128 because the remote tree has no `.git`; every local gate run passed it. Not a wrong result for that machine; a test that needs a Git checkout. The other, `test/harness/opencode/bridge-client.test.ts`, failed in every run, local and remote, on these sandboxes.

**Bench (machine B).** Wide: `src/core.ts`, 500 selected. Narrow: module 150 (a group root), 25 selected. The daemon ran the change on the remote, the gate started after `status --wait` returned on quiet.

| Case | Read | Ran here | Wall | CPU-s |
|---|---|---|---|---|
| wide, off, runs 1 and 2 | 0 | 500 | 20.5, 21.1 s | 132, 137 |
| wide, on, runs 1 and 2 | 500 | 0 | 2.0, 2.2 s | 3.3, 3.6 |
| narrow, off, runs 1 and 2 | 0 | 25 | 2.4, 2.3 s | 8.6, 8.6 |
| narrow, on, runs 1 and 2 | 25 | 0 | 1.8, 1.7 s | 2.9, 2.7 |

**What still runs here once coverage is on and the stores are warm** (the addition to the brief), machine A, this repository, after the daemon's remote runs for the branch's bytes finished:

| | Wide change, 425 selected | Narrow change, 94 selected |
|---|---|---|
| coverage off, every gate run | 425 files run here, 437 s, 1,771 CPU-s | 94 files run here, 98 to 127 s, 278 to 414 CPU-s |
| coverage on, first gate run | 87 run here, 338 read; 169 s, 545 CPU-s | 1 run here, 93 read; 112 s, 143 CPU-s |
| coverage on, every later run | 10 run here, 415 read; 36 s, 60 CPU-s | 0 run here, 94 read; 18 s, 34 CPU-s |

In the bench (machine B) no file runs here on either run: 2 s, 3 CPU-s. The gate's own cost with nothing to run is keying, reading and judging: 2 s in the bench, 18 s and 34 CPU-s for 94 files here (020-38: 24 s for 160). Files still run here when (a) the daemon has not finished them (the "daemon not finished" rows: 19 and 333 files), (b) the daemon's remote was lost and `whenLost: "not-run"` left files without a result (330 files), (c) the remote keys under another machine (question 3: every file, once), (d) the file is `alwaysLocal` and the daemon's local result was not read (1 to 5 files, among them the 107 s `test/harness/opencode/latency.test.ts`), or (e) the gate's own runs read paths first seen during the run (here 10 files every run, and 87 to 88 on a first run of the wide change). With coverage off, every selected file runs here at every gate run.

## 3. Whether the two machines must match

Bench, coverage on, narrow change, `remote.json` `node` set to the sandbox's Node 24.22.1 while the daemon and the gate run Node 26.13.0, with `engines.node: ">=22"` added so that `remote-key` accepts it (D10.2, `nodeRefusal` in `src/core/runner-host/remote/remote-key.ts`):

- The daemon: `remote fakebox (linux/x64, Node v24.22.1); results keyed to remote environment`, all 25 results stored under that key.
- Gate run 1: "Vitest: 25 test files to run here", 0 read, 3.0 s, 8.6 CPU-s; then "all 25 completed test files are kept in the stores". Gate run 2: 25 of 25 read, 1.5 s, 2.5 CPU-s.

So a different remote machine costs the gate one full run here per set of bytes, after which the gate's own keep serves it (where the run reads no path first seen during the run, see 2). Without a pin that allows it, nothing gets that far: with no `engines` and no `.node-version`, the daemon answered `remote fakebox refused: Node v24.22.1 on the remote, v26.13.0 here; not planned here (whenLost "not-run")` and never listed its test files; `status --wait` waited its full 600 s. This repository pins `.node-version` 26.13.0, so its remote must run exactly Node 26.13.0 under `remote-key`; on another Node every lane is refused (read in source code: `nodeRefusal` requires every pin to be met). Platform and architecture were not varied: both sandboxes are linux/x64.

## 4. Where the daemon CPU goes

**Method.** `prof.mjs` sends `SIGUSR1` to the daemon and records its main thread through the inspector's `Profiler.start`/`stop` at a 1 ms sampling interval, as `daemon-idle-cpu.md` did. `analyze-prof.mjs` maps each frame to its source module through the bundle's `// src/...` markers and gives each sample to the step of its leaf-most frame in a non-generic module (`src/core/fs`, `types`, `shared`, `env` and `node_modules` are skipped, so `runGit` counts for its caller). Spans: this repository, from a checkout of the narrow branch until quiet (one run per arm); bench, the 12-edit list, once with one worktree editing (48 to 55 s) and twice per arm with all three worktrees editing at once (72 to 81 s).

**This repository, machine A, one 94-file change** (CPU seconds of the main thread; percent of its busy time):

| Step | Off, 304 s span | On, 238 s span |
|---|---|---|
| main thread busy | 40.2 s (13% of the span) | 67.8 s (28%) |
| watching and hashing (watcher reconcile, `lstat` of candidates, git calls) | 16.7 s, 42% | 18.1 s, 27% |
| coverage step (records, CRAP judging; `src/core/code/crap`, `coverage`) | 0 | 13.4 s leaf, **23.7 s inclusive**, 35% |
| code pass: complexity count (tree-sitter parse) and code store | 10.6 s, 26% | 11.9 s, 18% |
| store reads and writes | 1.1 s, 3% | 11.5 s, 17% (mostly the code store's transactions inside the coverage step) |
| garbage collector | 3.7 s, 9% | 4.8 s, 7% |
| V8 outside JS, Node internals | 4.0 s, 10% | 5.0 s, 7% |
| daemon loop, requests, capacity | 2.6 s, 6.5% | 1.3 s, 2% |
| keying | 0.6 s, 1.5% | 0.8 s, 1.2% |
| scheduler (tiers, store decisions) | 0.5 s | 0.5 s |
| remote lane bookkeeping | 0.2 s, 0.5% | 0.25 s, 0.4% |
| runner protocol and reports | 0.16 s | 0.21 s |
| delivery and status | 0.03 s | 0.14 s |
| lint | 0 | 0 |

Inside the coverage step (inclusive, on): `judgeEarly` 12.6 s, `coverageOf` 6.4 s, `writeJudgement` 3.7 s, `judgedFiles` 3.2 s; the code store transaction around it 16.9 s, of which `node:sqlite` `all` 6.7 s self. Inside watching (off and on alike): `lstat` 7.3 s self, `lstatOrNull` in `watcher/candidates.ts` 6.8 to 6.9 s inclusive, `runGit` 4.6 to 5.3 s, `askAsDirectories` 2.3 s, `reconcileNow` 2.0 s, `checkIgnoredBatch` 0.9 s. The complexity count is the clean start's: `status --wait` settled with "Complexity: counting, 1000 of 5072 files", and the count went on inside both profiles (`countFile` 10.1 to 10.7 s); a long-running daemon recounts only changed files.

**Bench, machine B** (main thread busy; percent of busy):

| Run | Span | Busy | Store | Watching, hashing | Coverage step | Daemon loop | GC | Scheduler |
|---|---|---|---|---|---|---|---|---|
| off, 1 worktree editing | 48.2 s | 4.59 s | 32% | 19% | 0 | 13% | 7% | 8.5% |
| on, 1 worktree editing | 55.2 s | 6.70 s | 34% | 14.5% | 11% leaf, 19% inclusive | 9% | 10% | 6% |
| off, 3 editing (2 runs) | 72.0–72.9 s | 4.72–5.65 s | 32–33% | 19–21% | 0 | 12% | 7–9% | 8% |
| on, 3 editing (2 runs) | 80.3–80.7 s | 6.50–7.23 s | 30–35% | 14–18% | 9% leaf | 10–11% | 8–9% | 5.5–6.5% |

In the bench the store's share is the scheduler's ledger and record writes (`ledger.commit`, `record.#write`, `states.upsertMany`), 1.3 to 2.3 s per run; the coverage step is 0.6 to 1.3 s for 597 test-file runs, about 2 ms each, against about 250 ms each in this repository. The bench's synthetic modules give one-line coverage records; this repository's test files each load hundreds of source files.

**What changed since the earlier profiles** (read in `daemon-idle-cpu.md`, `host-load.md`, and the 0.1.580 profile behind `54a0100a9b`, which is recorded only in a session record of task 140a6b65; its `.cpuprofile` is gone). 0.1.443 (row 011-313): a busy main thread was 98.9% `LineReader.push`, a quadratic read of long coverage lines; that is gone (`runner protocol and reports` is 0.2 s here). 0.1.580, a 20.7 s profile on this host: `runCoverageStep` 42.3% of the span, `judgeEarly` 26.9%, store transactions 32.6%. Since then the coverage wire carries executed sources only and records are written in batches (rows 024-03, `db01de0a0a`, `c191a60949`), remote coverage is mapped on the runner host (026-13, `f50c76bae9`), but no file under `src/core/code/crap/` changed after 2026-11-20. Today: `runCoverageStep` 35% of busy time in this repository with coverage on, `judgeEarly` its largest part, as at 0.1.580. New here: with coverage off, watching and hashing is the largest step (42%), which no earlier profile split out.

**The steps that would pay most to cut** (findings, not rows):

1. **The coverage step's judging, `judgeEarly` and the code store reads under it.** With coverage on it is 23.7 s of 67.8 s busy for one 94-file change in this repository, the whole difference between the arms (27.6 s), and it stays on this machine wherever the tests run. Its cost scales with the size of the records (about 250 ms per test file here, 2 ms in the bench), so a repository with test files that load much of the source pays most. The 0.1.580 profile named the same function; it has not changed since.
2. **The watcher's reconcile: `lstat` of every candidate and its git calls.** 16.7 to 18.1 s per change in this repository, 42% of the busy main thread with coverage off, and present in every arm; `lstat` alone 7.3 s. It is the largest step a daemon pays with coverage off, which is this repository's setting today.

## Open questions

1. Why the first coverage-on gate of the wide change ran 87 of 425 files here although the daemon had a current result for all 425, and why the narrow run ran the `alwaysLocal` `test/harness/opencode/latency.test.ts`, which the daemon had passed. Not determined: the sandbox was deleted before the store was read. Reading the store's coverage rows for those keys (is a record missing, or is the daemon's result at a key the gate does not compute) would decide it; `no-daemon-reuse.md` found the second cause for 123 of 160 files at 0.1.451.
2. The remote's Vitest runner host stopped answering for 30 s twice during this repository's wide change, about 6 minutes in, on machine A at a one-minute load of 6 to 10 on 8 vCPUs; the daemon reconnected the second time and finished. Which test file or step blocked it is not determined.
3. Whether the human's real remote changes the local numbers: a real `ssh` client replaces the fake script's `node` logger and adds encryption; the remote's test CPU no longer shares this machine, so the edit-to-result times would drop by the remote's contention. Not measured: no remote without the human's credentials.
4. One run per arm in this repository: the spread of the 24 CPU-s coverage cost is not known. The bench's three repetitions ranged ±10%.
5. Platform or architecture differing between the remote and the gate: not varied (both linux/x64); the Node case shows the key mechanism.
6. A steady-state profile of a long-running daemon in this repository (no clean-start complexity count) was not taken; the count's 10.6 to 11.9 s would shrink to the changed files.

## Sandboxes and cost

| Id | Type | Used for | Created | Deleted | Cost |
|---|---|---|---|---|---|
| `bx_tb3e3eh5` | large (8 vCPU, 16 GB, 2x rate) | this repository: questions 2 and 4 | 2026-12-01 11:24Z | 2026-12-01 13:33Z | about 2.15 h at $0.072/h, about $0.16 |
| `bx_8699c3w6` | large | bench project: questions 1, 2, 3, 4 | 2026-12-01 11:41Z | 2026-12-01 12:38Z | about 1.0 h at $0.072/h, about $0.07 |

Together about 3.1 sandbox-hours of the large type, about $0.23, inside the plan's included hours. Rates from `~/projects/notes/topics/boat-dev.md` (default $0.036 an hour, large double); the CLI printed no cost for a kept sandbox.

## Sources

- Code at `a345f2b205` (0.1.709): `src/core/runner-host/remote/coverage.ts`, `remote-key.ts`, `settings.ts`; `src/core/code/crap/step.ts`, `walk.ts`, `file.ts`; `src/core/code/pass/index.ts`; `src/core/code/gate/with-stores.ts`; `src/core/watcher/candidates.ts`; `test/runner-host/remote/providers/fake-ssh.ts`; `bench/gen-project.mjs`, `bench/README.md` (cell `wt-3`).
- Prior work: `gate-run-place.md` (and its addendum on main, `729d1cc7dc`), `no-daemon-reuse.md`, `../../011-core/research/daemon-idle-cpu.md`, `../../011-core/research/host-load.md`; commit `54a0100a9b`.
- Probes and raw outputs: `probes/coverage-remote-cost/` (`repo/`, `bench/`, `out/`).
