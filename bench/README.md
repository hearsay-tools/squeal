# Squeal performance benchmark

This benchmark measures what an agent feels when Squeal runs beside it: hook latency, command latency, how fast a verdict follows an edit, and what Squeal costs the machine. It also tests the shared store under several worktrees and under ambient CPU load. It makes no model calls: a scripted session calls the Claude Code plugin's hooks and the `squeal` CLI the same way a real session does.

## Run it

```sh
bench/boat-run.sh                                            # all cells on this worktree's plugin; about 4 h
bench/boat-run.sh --cells ref --steps 12                       # a quick check of the reference cell
bench/boat-run.sh --ref squeal--v0.1.572                       # the plugin as released at that tag
bench/boat-run.sh --ref squeal--v0.1.572 --ref origin/main --cells ref,wt-6   # two versions on one machine, three runs of each
bench/boat-run.sh --ref squeal--v0.1.572 --ref origin/main --cells ref --repeat 1   # one run of each, a rough first look
```

`boat-run.sh` creates a boat.dev sandbox and pushes `plugins/claude-code` (the committed plugin bundle, which is what users install) and `bench/` to it. It runs `run-all.mjs` there and copies the results to `bench/results/<date>-<version>-<type>-<cpu>/`. The sandbox is created with `--no-env`, so it holds none of the account's secrets. It is deleted at the end unless `--keep` is given.

Run only on boat.dev through `boat-run.sh`, not on a shared host or the lab VM.

One exception: the D17 table ([d17/README.md](d17/README.md)) compares a beta with stable in turn on one GitHub machine. Its numbers hold only inside that pair; they are no benchmark runs and do not go into `results/TREND.md`.

`beta-check/` is separate: it checks a built beta on a disposable clone of the Cezar repository, not performance ([README](beta-check/README.md)).

## Private Rust comparison (squeal-pair/1)

```sh
bench/boat-run.sh --ref ace84ed8f3 --rust . --profile oxlint --cells ref,wt-3,wt-6 --steps 24 --repeat 3
bench/boat-run.sh --ref ace84ed8f3 --rust . --profile oxlint --cells size-l --steps 24 --repeat 3
```

`--rust [ref]` pairs one committed TS plugin with a committed Rust tree. In this mode `.` means HEAD on both sides. The sandbox builds only the locked release `squeal` (jemalloc). `meta.json` identifies both SHAs, artifacts, installed dependencies, toolchains and calibration. When the two refs have different versions, as a stable release beside a beta, the Rust leg runs with the plugin committed at the Rust ref. The legs then compare by edits, counts and results, not by keys: two versions name the same key differently. Rust uses the matching plugin's runner host and drives `squeal start`, `run --all --wait 600000`, `status --json`, `status --wait`, `hook claude-code <name>` and `stop` in each isolated clone. Both legs use `<common>/squeal/`. Rust named waits without per-path lint require separate Oxlint store evidence for the same blob and revision. `--ref` runs without these options keep the original scorecard and cell set.

`--profile default` uses the ordinary project. `--profile oxlint` adds Oxlint 1.90.0 over `src/**` without turning off complexity or coverage. An unscored `debugger;` edit and restoration must produce a real lint failure and recovery before the first session. Profiled cells use fresh copies at one canonical path and private homes. They exclude aged stores, churn and fast-forwards; `used-store` below is the one large store a pair runs on. Each cell starts with stable, and the order reverses with each repetition. A failed leg does not end the run: the other leg and the next cells still run. Before each pair the driver budgets both legs, including long idle, using the slower of its estimate and observed pair times. A failed or time-limited run returns nonzero and keeps partial evidence. `--attach <id>` retrieves a detached run, including its `PARTIAL` marker and `run.log` on failure.

`cell.json` records monotonic startup times in ms. Publication and first matching result are observation intervals from 200 ms store polls, not claimed commit instants. The comparison uses the upper bounds measured from each spawn and the slowest warm join. Peer keys must all come from the cold owner with no local executions. Oxlint preflight follows that proof. `samples.json` records sampled PID lifetimes and simultaneous clone PSS and RSS in bytes, excluding foreground calls. Peaks are sampled lower bounds. A missing rollup makes that observation unknown. Averages use known samples and record gaps. A process entirely between 100 ms ticks can be missed. Per-root memory divides the simultaneous total by the number of worktrees.

For Rust startup only, `cell.json` records `startup[i].statsBusy` per worktree that entered settlement. This counts canonical Busy replies to passive Stats polls, including a refusal at bootstrap or on the second read, even if the leg fails. It is not a readiness count. Only a Busy from the already pinned Ready server permits one more tag 7 read on the same endpoint. Both reads share the original 5 s wall and monotonic deadlines, capped by the remaining 300 s settlement window. The owner and every registration must still match. No CLI call is replayed. Other refusals and all non-settle observations stay strict.

`wt-3` automatically keeps the session processes alive for 420 s after the last Stop. `--post-stop-idle` requests this for other profiled cells. The +120 and +420 s records include the boundary sample, preceding interval averages, observed children, passive writer counters and database, WAL and row counts. No refresh runs in those intervals. The Rust leg reads `Stats` on the live clone socket, checking the same server and worktree registrations. Its last sample (`preStop`) precedes the first `squeal stop`; it does not include shutdown writes. Each stop must succeed and the clone and its children must exit. After shutdown the harness checks consistency and integrity on private closed-store copies, then times `impact --json` there, excluding copying. No `reach` fallback.

### The used-store cell (row 032-560)

```sh
bench/boat-run.sh --ref <ts-ref> --rust <rust-ref> --cells used-store --repeat 1
bench/boat-run.sh --ref <ts-ref> --rust <rust-ref> --cells used-store-small --repeat 1   # harness check, no measurement
bench/boat-run.sh --ref <ts-ref> --rust <rust-ref> --cells used-store-plain --only rust --repeat 1   # one leg, no odd names
```

Every other paired cell starts on an empty store, which stays under 30 MB. On 2026-12-23 a Rust beta that had passed them refused hooks and held one lock for 20 s on the store of a real repository (5.4 GB, about 90 worktrees). `used-store` starts both backends on a store of that size. It is opt-in: only by name or `@used`, only with `--rust` or `--post-stop-idle`, and only in the default profile. `used-store-small` runs the same steps on 60 test files and 3 made worktrees, to check the harness.

`used-store-plain` is the same cell without the odd names below. A backend that cannot handle such a name may stop before it reaches its large writes: Rust beta.20 never finished listing the test files (032-546), so its longest lock on `used-store` was not the one its listing would take. Run it when `used-store` fails on the names. `--only ts|rust` measures one leg of a used-store run. The TS plugin still makes the store. The scorecard names the missing leg and never says pass.

**The project** has 2,550 test files of 17 cases: 45,900 checks in a worktree. The cases cost almost no CPU. The tests load and read about 1,300 files under `lib/` (`used-project.mjs`), so the large rows are Squeal's own recording of a real run. Two test files ask for a Windows path and for files inside a nested `.git`, as a test that fakes another system does.

**The store** is made once per run, at the path both legs use:

1. The TS plugin, which stands for the stable release, runs the whole project in `wt0` and stops.
2. `used-store.mjs` adds the history to the closed files. The made rows are 90 worktrees whose folders are gone, 80 older keys for each test file with their results and coverage, and 400 CI imports with their identities and rekeys. They are the same for the same seed, time and input store. The generator never changes a row of `wt0`, nor a row that decides a key or a selection: a made name there would change what each backend must run.
3. Each leg copies that store into its own clone.

| Per store | A real repository, 2026-12-23 | `used-store` |
|---|---|---|
| `store.sqlite`, `code.sqlite` | 5.4 GB, 2 GB | 5.0 GB, 2.2 GB |
| worktrees, all but one gone | about 90 | 91 |
| `known_states`, `state_born` | 3.4 M each, up to 45,800 per worktree | 3.47 M each, up to 45,900 |
| `test_file_keys`, `file_hashes` | 190,000, 480,000 | 193,035, 487,602 |
| `results`, `runs` | 3.7 M, 22,000 | 3.72 M, 20,413 |
| `imports`, `import_files`, `import_rekeys` | 815, 917,000, 686,000 | 815, 921,060, 717,764 |
| `test_files.closure_paths` | 77 MB, about 30 KB each | 82 MB, 32 KB each |
| `observed.*`, `observedModules.*`, `observedDirect.*` | 9, 29, 3 MB | 8.9, 29.6, 2.9 MB |

**A leg** starts the backend in `wt0`, which the store knows, asks for a first session message about once a second, requests a full run, then does the same in `wt1`, which is new to the store, and runs the scripted sessions in both. A daemon asks for a prune once an hour and would delete the rows of worktrees whose folders are gone, so the harness marks the store as pruned just now, as a store in daily use is.

**Correctness** is the pair's own check, with one rule changed: `wt1` may run test files itself instead of taking every result from `wt0`. A rerun is allowed and counted. A missing or wrong result, a key that differs from the made store's or from the other leg's, or a missed alert is not. Long steps have their own time limits (`LIMITS` in `used-cell.mjs`).

**Lost coverage records (TS leg only).** The present TS plugin loses coverage records after the broad edit at this size. Its coverage mapper is minutes behind the run. 60 s after the last test the daemon closes the Vitest host, and `InstanceCoverage.remove()` (`src/runners/vitest/coverage.ts`) deletes the host's coverage folder with the payloads that still wait. The daemon then logs `coverage: <test file>: ... ENOENT` for each. On 2026-12-23 beta.20's TS plugin lost 1,467 of 2,550 records in `wt0` and 1,372 in `wt1`. The TS leg may pass without these records, but only if the test files without a record are exactly those its own log names since the broad edit (`lost-coverage.mjs`). Coverage checks and coverage parts are then not compared for that leg. Results, keys, counts and complexity are. The scorecard says `PASS, with N coverage records lost by stable`, and `scores.json` has the number for each worktree. A Rust leg may lose none. The exception goes away when the TS plugin is fixed: remove `lost-coverage.mjs` then.

**Limits for one edit.** In every other cell an edit has 60 s for its alert and 60 s more for its result. Here the limit is 180 s from the edit, for the alert and the result together, and the same for both legs. The stable release needs it: after a broad edit one of its writes held the store lock for 28, 37 and 90 s on three sandboxes, and every edit in the other worktree waited. With 60 s the TS leg passed or failed by the speed of its sandbox. The longer limit is not a softer one for a beta:

- A wrong result, a missed alert, or no result within 180 s fails the leg. The report compares each edit's time with the limit recorded for it, so an answer that came after the limit fails the leg too, whatever the other leg did.
- The row "Edits slower than 60 s" names each such edit with its worktree, step and time, and the longest store lock that overlaps it. Broad edits have their own row and limit (40 min).
- The pair fails when the Rust leg has more of these edits than the TS leg of the same pair and repetition. The reason has both counts. With `--only` there is nothing to compare, and the row says so.
- After three edits in a row without a result, the limit in that worktree goes back to 60 s for the rest of the leg, and its broad edit gets 5 min. The row "Limit for one edit" says from which step. After a failed start both worktrees have these short limits from their first edit.

The check after the sessions waits up to 15 min for late coverage records, or 2 min after a failed start. When that time ends first, the reason is `coverage records not settled`: the records are then neither passed nor called lost.

**Wall time and cost.** One `used-store` pair takes 75 to 110 min on the default sandbox (4 vCPUs, 8 GB), by its speed: about 5 min to build and install, 8 to 10 min to make the store, 26 to 43 min for a TS leg, and 32 to 51 min for a Rust leg that fails (three pairs on 2026-12-23). At $0.036 an hour that is 5 to 7 cents. The sandbox's time limit is 6 hours. `used-store-small` takes 5 min for a correct leg.

**A failed leg is a result.** A step that fails is recorded with its reason, the next steps still run, and the other leg runs as well. The scorecard's "Used store" section has both legs side by side also then, and `scores.json` has the same numbers under `used`: the store before the start, the first message in each worktree, when its test files were listed, the longest store lock and the locks over 250 ms, the hooks that were silent where the scenario expects text, the refused hooks, the daemons started, and edit to result and to alert with the longest and the number that never came. Locks are counted twice: by the backend itself, and by `lock-watch.mjs`, which reads the kernel's lock table every 20 ms and still works when a daemon cannot answer. Holds with a gap shorter than that read as one. The backend also names the writes behind its longest locks. "Daemons started" counts the daemon processes that lived for 1 s or longer, with the shortest and the longest life. The TS plugin runs one daemon for each worktree, so 2 is normal there. A Rust leg has one for both. The number fails no leg: more than that means that daemons ended and were started again, as beta.20 did 14 times in one leg. A failed leg did less or other work than a correct one, so its locks, edits and alerts are marked `failed leg` and do not compare with the other leg's. A leg also fails, with the reason, when the lock watcher failed or when one of these numbers was not measured.

**The harness's own load.** The harness reads the memory of every process of the clone, from `smaps_rollup`. One pass costs more when the processes hold more memory: about 65 ms of CPU for a Rust leg (6 processes, 4 GB) and 95 ms for a TS leg (10 processes, 4.4 GB) on 2026-12-23. At the 100 ms of the other paired cells that took 0.44 of the 4 cores from a Rust leg and 0.74 from a TS leg on average, so it slowed both and the TS leg more. The used-store cells therefore sample every 500 ms (`SAMPLE_MS` in `used-cell.mjs`), which by the pass times costs 0.13 and 0.19 cores. A memory peak between two samples is missed, so the peaks are lower bounds. So is the CPU of a process that lives for less than 500 ms and whose parent the harness does not sample. `cell.json` (`sampleMs`), the scorecard, `scores.json` and `TREND.md` name the interval. Legs or repetitions with different intervals fail as a mismatch, and `TREND.md` never pools them. The first beta.20 runs of this cell, on 2026-12-23, sampled every 100 ms: they show behaviour (what passes, what fails, which lock is held), and their times are not a baseline.

Not covered: the stable release writing to the store again after the beta (mixed use), the prune and the daily integrity check of such a store, more than two active worktrees, Oxlint, and a file scattered by weeks of deletes.

Compare only complete, correct pairs with matching edits, keys and work. The table uses the existing limits where a common measure exists, not a pooled legacy score. TS store execution time and Rust busy retries are different diagnostics. `scores.json` keeps missing samples null and late observations as `late`. The raw session JSONL, snapshots, pre-stop counters, impact report and errors remain evidence even when a score is withheld.

## Subsets first

`--cells` takes cell names and named groups, mixed: `--cells @worktrees,churn`. For performance work, run the group a change is likely to move, as a pair with the release it starts from, and run every cell only when that group shows a change:

```sh
bench/boat-run.sh --ref squeal--v0.1.579 --ref . --cells @contention   # stage 1: the likely cells, three runs each
bench/boat-run.sh --ref squeal--v0.1.579 --ref .                       # stage 2: every cell, only if stage 1 moved
```

| Group | Cells | Use it for |
|---|---|---|
| `@quick` | ref, wt-3 | any change, a first check in about 1 h paired |
| `@hooks` | ref, wt-3, stress | hooks, delivery, `squeal status` |
| `@contention` | wt-3, wt-6, stress, store-7g-wt3 | store writes, locks, the store process |
| `@scheduler` | ref, wt-3, load-50, size-l | scheduling, catch-up, the edit cut |
| `@store` | ref, store-1.7g, store-7g, churn | store size, prune, the integrity check |
| `@lists` | store-7g, store-7g-wt3, store-7g-upgrade | the upgrade's one-time list cleanup (`loaded_modules`), against aged stores without lists |
| `@ff` | ff, ff-known, ff-ci, ff-load50, ff-rebase | fast-forwards, pulls and rebases from the base branch (issue 261) |
| `@size`, `@worktrees`, `@load` | one axis each, with ref | how one factor scales |
| `@scale` | size-l, scale-real | `status` and store reads at a real repository's check and function counts (opt-in) |
| `@used` | used-store | a paired run on a real repository's store size (opt-in, see "The used-store cell") |
| `@all` | every cell except the opt-in ones: `scale-real`, `used-store`, `used-store-small`, `used-store-plain` | the default |

A paired run repeats each cell 3 times per version unless `--repeat` says otherwise (row 025-27): one run per version cannot tell a change from run-to-run noise. On 2026-11-27 three `wt-3` runs of 0.1.640 in one sandbox gave a PreToolUse p95 of 116 to 157 ms and a longest hook write wait of 9 to 194 ms (`research/probes/hook-slowdown/bench/wt3/` in spec 025). A paired cell takes about 35 minutes per run and version (about 45 with an aged store), so the default three runs take three times as long as one. "Moved" means a change the comparison does not mark **noise** (see "The comparison" below). `--steps 12` halves the sessions for a rough first look; `--repeat 1` keeps one run per version. The groups live in `run-all.mjs` (`GROUPS`).

## The machine

The boat.dev $20 plan (`box_20`) offers three sizes:

| Type | vCPU | RAM | Rate |
|---|---:|---:|---|
| small | 2 | 4 GB | half |
| **default** | **4** | **8 GB** | $0.036 per hour |
| large | 8 | 16 GB | double |

`xlarge` (16 vCPU, 32 GB) needs the $100 plan. The plan includes 2,000,000 machine-seconds (555 default hours) a month.

**Reference: `default`, 4 vCPU, 8 GB.** It is close to a developer laptop, which is where Squeal runs. With 4 vCPUs, extra worktrees and ambient load show their effect early. `large` is the second machine, used to show whether a problem comes from Squeal's design or from too few CPUs: `bench/boat-run.sh --type large`.

**The CPU model is not fixed by the type.** In 15 sandboxes on 2026-11-19 we saw a Ryzen 9 9950X, a Ryzen 7 9700X, an EPYC 9455, an EPYC 4585PX and an EPYC 8224P, for default and large alike, and on 2026-11-20 twelve starts in a row gave a Ryzen 7 9700X. Hunting for one model wastes the plan's start limits (12 a minute, 60 an hour, 200 a day), so **compare versions in one sandbox**: give `--ref` once per version. Every cell then runs once per version, alternating which goes first, and the scorecard adds a table of the differences: mean scores, and the raw numbers behind them (hook and status times, lock holds, CPU, memory, `squeal impact`), since a change of a few hundred milliseconds rarely moves a score band. `--repeat N` runs each cell N times per version (3 by default when paired) and shows each mean with its range, which is the run-to-run noise. `meta.json` records the CPU model and a single-thread score (SHA-256 MiB/s); each cell's `cell.json` records the machine speed around it (see "The comparison"); `TREND.md` groups runs by CPU model, and only runs on the same model compare across sandboxes. `--cpu "<model>"` still retries starts until that model comes up.

## The project

`gen-project.mjs` writes a deterministic TypeScript + Vitest 5 project. There are modules `src/m<i>.ts`, each with one test file `test/m<i>.test.ts`. Each test file has 6 cases with about 15 ms of CPU each. The modules form groups of 25; each group is a binary tree of imports, and every module imports `src/core.ts`. So:

- an edit to a leaf module affects 1 test file;
- an edit to a group root affects 25 test files;
- an edit to `src/core.ts` affects every test file.

| Size | Test files | Plain `vitest run` on default (4 vCPU) |
|---|---:|---|
| S | 100 | about 7 s |
| **M (reference)** | **500** | about 35 s |
| L | 2000 | about 2.5 min |

`gen-project.mjs <dir> <files> --cases N --functions M` changes the shape: N cases per test file (default 6), and a module `src/h<i>.ts` with M one-line exported functions next to each `src/m<i>.ts` (default none). The test file imports `h<i>_0` and its first case checks it; the session never edits `src/h<i>.ts`. `run-all.mjs` builds one template per shape (`p2000`, `p2000-c10-f30`).

The project pins its test dependencies exactly: `vitest` 5.0.3, `vite` 8.4.0 and `@vitest/coverage-v8` 5.0.3 (`BENCH_DEPS` in `lib.mjs`). Vite is a peer of Vitest, so without its own pin a fresh install takes the newest Vite, and an upstream release changes the benchmark between two runs of the same refs: Vite 8.4.0, out on 2026-11-26, made Squeal 0.1.641 and older fail correctness (`research/bench-provider.md` in spec 025). Those versions still fail on the pin, as they should. `meta.json` records what each template installed under `deps`, and the scorecard's header line prints it. Change the pin on purpose, in its own commit, and compare runs across it only with that in mind.

The project uses Squeal's shipped defaults (`squeal.config.json` is `{}`), so coverage and complexity are on and `baseline.onStart` is `lookup-only`.

## The cells

The benchmark varies one factor at a time from the reference cell, and adds one corner case that combines the worst values:

| Cell | Test files | Active worktrees | Ambient load |
|---|---:|---:|---:|
| ref | 500 | 1 | 0% |
| size-s | 100 | 1 | 0% |
| size-l | 2000 | 1 | 0% |
| wt-3 | 500 | 3 | 0% |
| wt-6 | 500 | 6 | 0% |
| load-50 | 500 | 1 | 50% |
| load-100 | 500 | 1 | 100% |
| stress | 500 | 6 | 100% |
| store-1.7g | 500 | 1 | 0% (store aged 70 rounds) |
| store-7g | 500 | 1 | 0% (store aged 326 rounds, about 2 GB: 0.8 GB main store, 1.2 GB code store) |
| churn | 500 | 1 | 0% (as store-7g, history over 8 days, prune and integrity check due) |
| store-7g-wt3 | 500 | 3 | 0% (as store-7g) |
| store-7g-upgrade | 500 | 3 | 0% (as store-7g-wt3, with a week of module lists: about 10 GB, the store an upgrade from 0.1.586 or older leaves) |
| ff | 500 | 1 | 0% (a fast-forward mid-session, issue 261) |
| ff-known | 500 | 1 | 0% (the same, its commit already run by another worktree) |
| ff-ci | 500 | 1 | 0% (the same, its commit's results imported from a CI export) |
| ff-load50 | 500 | 1 | 50% (the cold fast-forward on a half-busy machine) |
| ff-rebase | 500 | 1 | 0% (the agent commits its edits and rebases instead) |
| scale-real | 2000 | 1 | 0% (10 cases and 30 helper functions per file: 20,000 checks, about 62,000 functions; opt-in) |
| used-store | 2550 | 2 | 0% (17 cases per file, on a 5 GB store with 90 more worktrees; paired runs only; opt-in) |
| used-store-small | 60 | 2 | 0% (the same steps on a small store, to check the harness; opt-in) |
| used-store-plain | 2550 | 2 | 0% (used-store without the odd names; opt-in) |

`scale-real` stands for a real repository's size: Squeal's own repository has about 20,000 checks. Its synthetic project has 2,000 test files of 10 cases (about 300 CPU-seconds for a full run) and 30 helper functions per module, so the store and `status` read at that scale. It is not part of a plain run or `@all`: name it (`--cells scale-real`) or its group (`--cells @scale`, with `size-l` beside it to compare).

The store cells run the reference cell on a store that already holds a week of history. After the full run, `age-store.mjs` adds rounds of history: every test file gets a new content key, with its results and the runs that recorded them. All of it is dated within the last 7 days and is older than the real rows. The shape follows Squeal's own store on 2026-11-20: 1.74M `results` rows. 326 rounds gives that store's key count; 70 rounds gives its rows per test file, scaled to 500 test files. The code store (`code.sqlite`, coverage and complexity) gets the same history: for every new key, a copy of that test file's real coverage record, dated like its results, and an 8 KB part that no record lists, standing for the larger records of a real repository. At 326 rounds that is about 1.2 GB; Squeal's own `code.sqlite` was 1.5 GB (coverage 193k rows) on 2026-11-20. The cell names keep the sizes of Squeal's own store at the time, which also held module lists (below).

The churn cell measures the daily upkeep of a large store. Its history spans 8 days, so about one day of it is past the 7-day retention, as after a day with no daemon running. `age-store.mjs --churn` also clears the store's record of the last prune and the last full integrity check. The restart then checks the whole file, and the first prune (prune runs at most once an hour per repository and is asked every 6 minutes) has to delete that day. The cell records, from the restart, when old results start to go and when none is left (`prune-watch.json`), and when the daemon logs "full integrity check: ok".

**Module lists and the upgrade cell (row 022-10).** Releases 0.1.496 to 0.1.586 stored one module list per result key in the shared store's `loaded_modules` table: 82% of Squeal's own 7.2 GB store on 2026-11-20 (163k rows, 46 KB each). From 0.1.591 no release stores a list (spec 022 D3), and the prune deletes the lists an older release left, once, in short slices (0.1.593, row 022-08). So the aged stores hold no lists (`age-store.mjs --lists none`, the default), and one cell measures the upgrade: `store-7g-upgrade` ages its store as `store-7g-wt3` does, plus one list of real-store size (about 50 KB) per aged key (`--lists 7d`). Its prune deletes them during the cell, and with 3 worktrees the other worktrees and their hooks wait for that lock time. `age-store.mjs --lists 1d` keeps only the newest day's lists, for a probe. Every aged cell reports `store.lists.aged` (lists the aged store held) and `store.lists.left` (lists left at the cell's end): a cell with no list cleanup shows 0 and 0, the upgrade cell shows the cleanup's progress. First pair, 0.1.659 against itself on 2026-11-27 (`2026-11-27-0.1.659-vs-0.1.659-default-AMD-EPYC`): `store-7g` 0 and 0 lists, 2 and 3 holds over 250 ms; `store-7g-upgrade` deleted 18,240 and 28,768 of 163,000 lists inside the cell, with 101 and 46 holds over 250 ms (longest 1.6 and 1.8 s) and a PreToolUse p95 of 360 and 249 ms against 141 and 144 ms.

Every cell also times `squeal impact`, a read of the store's history with no daemon, and records its peak memory. Up to 0.1.586 it also read every stored list (spec 022 D4); from 0.1.591 it reads none, so its time before and after that release does not compare. A release older than `impact` has only `squeal reach`, the same command's earlier name: the cell runs `reach` there, and records which name ran. Results saved before the rename keep the timing as `phases.reach`, and the scorecard reads either.

**Past runs whose aged stores held lists.** Before row 022-10, `age-store.mjs` gave every aged key a list by default, so these committed runs' `store-1.7g`, `store-7g`, `churn` and `store-7g-wt3` cells held lists, whatever release ran them. On 0.1.591 and later the cell also measured the one-time cleanup, so they compare with neither the earlier runs nor the later ones:

| Results directory | Cells with lists | Cleanup measured in the cell |
|---|---|---|
| `2026-11-20-0.1.570-…-EPYC-4584PX…-store` | store-1.7g, store-7g | no (0.1.570 stores lists) |
| `2026-11-20-0.1.570-…-Ryzen-9-9950X…-churn` | store-7g, churn | no |
| `2026-11-20-0.1.572-vs-0.1.577-…` | store-7g, churn | no |
| `2026-11-21-0.1.579-…` | store-7g, store-7g-wt3, store-7g-lists1d (newest day); not store-7g-wt3-nolists | no |
| `2026-11-21-0.1.587-vs-0.1.589-…` | store-7g, store-7g-wt3, store-7g-lists1d; not store-7g-wt3-nolists | 0.1.589 only |
| `2026-11-22-0.1.591-vs-0.1.593-…` (three runs) | store-7g, store-7g-wt3 | yes, both versions |
| `2026-11-22-0.1.597-vs-0.1.600-…` | store-7g-wt3 | yes |
| `2026-11-26-0.1.636-vs-0.1.638-…` | store-7g-wt3 | yes |

The cells `store-7g-wt3-nolists` and `store-7g-lists1d` were removed by row 022-10: without lists by default, the first is `store-7g-wt3`, and the second measured the lists' share of a store no release writes.

The `ff` cells measure issue 261: an agent's worktree brings in a large commit from its base branch (`git merge --ff-only`, a pull, or a rebase), and Squeal queues every test file it affects while the agent keeps working. After the full run, the cell commits a change to 125 of the 500 modules (every module with i % 4 == 3, five of them group roots) on a branch `upstream` in a worktree of its own. At step 6 the session in the main worktree brings it in; the session never edits those 125 modules, so its uncommitted edits never block the merge and a rebase never conflicts. In `ff-known`, the upstream worktree's own daemon runs every test file first, as the base branch's CI would, so the shared store holds the incoming commit's results and the fast-forward should cost almost nothing. Before each later step the session reads how many test files still wait.

`ff-ci` takes spec 018's path instead. After setting up the upstream checkout, the cell waits 2,200 ms outside the command timings. A read within 2 s of a write would cancel that input's evidence (018 D9/D31). The tests then run under `squeal ci record` with `CI=true`, `squeal ci export` writes one export, and the main worktree runs `squeal import` on it before the fast-forward.

`cell.json` keeps each attempted CI command's time, exit code and output tail under `phases.upstream.ci`. The first failure stops the chain and fails setup, including an export that exits zero without a file. Later steps say `skipped: true` and contribute neither failures nor times. On failure, `ci.part` summarizes the synthetic project's part (up to 16 MiB): test file, evidence, unstable and touched counts (`"all"` if withheld), plus up to three generated touched paths. No raw part or checkout is retained.

Ambient load (`load.mjs`) is busy-loop threads at normal priority on that share of the vCPUs. It stands for another agent's build or test run.

Each cell (`run-cell.mjs`) starts from a fresh store and runs these phases in order:

1. Copy the project and add the worktrees (`git worktree add`, with `node_modules` copied).
2. Start the load and wait 5 s.
3. In 1-worktree cells only: run plain `vitest run`, the reference without Squeal.
4. Run `squeal start`, then `squeal run --all --wait` in the main worktree: a cold full run on an empty store.
5. Run `squeal start` in every other worktree: each starts on the shared store and looks up results it does not have to run again. Then poll each of them with `squeal status --json` once a second until its start-up baseline is done: test files listed, and no check, test file without checks or code count pending (a field an older release does not print does not hold the wait). The wait shares a 5 minute bound; each worktree's `phases.startOthers[i].settle` records `{ ms, settled, polls }`. Before row 025-08 this baseline ran inside the idle minute, so `wt-3`'s idle CPU read 3.5% while the main worktree's daemon read 0.2%; `wt-3` and `wt-6` idle numbers from runs before it do not compare with later ones.
6. Wait 60 s with no edits, to measure idle CPU.
7. Run one scripted session per worktree, all at the same time, starting 3 s apart.
8. Read the store and daemon numbers, then run `squeal stop` in every worktree.

## The scripted session

`session.mjs` runs SessionStart, then 24 steps with 3–8 s of "thinking" before each one, then Stop. Each edit runs PreToolUse, writes the file and runs PostToolBatch, the same way Claude Code does. After each edit it calls `squeal status --wait 60000 <file> --json`, as `CLAUDE.md` tells agents to. The edits are seeded, so every run makes the same edits:

- **benign:** change a module's exported constant. Tests must pass. 80% of these edits go to leaf or mid-tree modules, 20% to group roots.
- **break**, then **fix** (four pairs): make a function off by one, then repair it with new content. The repair is not a revert, so Squeal must run the tests again instead of reusing a stored result. After each edit the session calls PostToolBatch about once a second, as later tool calls would, until the failure or the recovery is pushed.
- **status** (every fifth step): plain `squeal status` and `squeal status --json`.
- **broad** (the last step): change `src/core.ts` and wait up to 300 s for the whole suite's verdict.

## Metrics

### The comparison

A paired or repeated run's scorecard has a comparison section (`compare.mjs`). For each cell and version it shows the mean score with its range, and the mean of each raw number (hook p50 and p95, status, lock holds, CPU, memory, `squeal impact`) with its range across runs, `135 ms (116–157)`. Δ% is the change of the mean against the first version, one column per later version. A change is marked **noise** when the two versions ran at least twice each and their ranges overlap. This is an agreed, conservative rule, not a test of statistical significance. Only an unmarked change counts as a move. With one run per version nothing is marked, because there is no spread to compare with.

Each cell also records the machine speed around it in `cell.json` under `machine` (`machine.mjs`): the single-thread SHA-256 calibration just before and just after the cell (`sha256Before`, `sha256After`, MiB/s over 3 s) and the share of CPU time the hypervisor took during it (`stealPct`, from the `steal` column of `/proc/stat`). The scorecard lists it per cell under "Machine speed per cell", and `run.log` prints it with each cell's exit line. A cell whose calibration dropped or whose steal rose ran on a slower machine moment; read its numbers with that in mind. Runs from before row 025-27 show "No cell recorded its machine speed".

### Score

**Correctness is a gate.** A wrong verdict, a missed push (failure or recovery), a false alarm, a notice that names the wrong test or reaches the wrong session, a hook call over its 2 s timeout or a session that crashed, in any cell, marks the whole run **FAILED**, whatever its points. These metrics have no partial credit: Squeal's promise is "PASS → FAIL: notify", and a fast wrong answer is worse than a slow right one.

**Speed is scored in five areas of equal weight:** Hooks, Commands, Verdicts, Resources and Store. A metric within its healthy limit scores 1, within its warn limit 0.5, beyond it 0. An area's score is the mean of its scored metrics. A cell's score is the mean of its areas × 100, so an area with four metrics weighs the same as one with two. A metric that does not apply to a cell (starting other worktrees, with one worktree) is left out. The overall score is the mean of the cell scores, so it compares only between runs of the same cells; the cell scores always compare. "report" metrics have no limit: they are recorded so a change can be compared with an earlier run. `bench/results/TREND.md` lists every committed run.

| Metric | Healthy | Warn | Why this limit |
|---|---|---|---|
| **Hooks** (every tool call pays for these) | | | |
| `hook.preToolUse.p50`, `hook.postToolBatch.p50` | report | | The median call, beside each p95: a slower tail and a slower typical call read apart |
| `hook.preToolUse.p95` | ≤ 80 ms | ≤ 200 ms | Spec 001/012 budget for per-tool hooks: 80 ms p95, of which about 50 ms is Node start |
| `hook.postToolBatch.p95` | ≤ 80 ms | ≤ 200 ms | Same budget |
| `hook.preToolUse.p99`, `.max`, `hook.postToolBatch.p99`, `.max` | report | | The tails behind the p95s: the slowest 1% and the slowest call |
| `hook.writeWait.p95`, `hook.writeWait.max` | report | | How long a hook's write waited in the daemon's queue for its main thread (spec 025 D9): the highest per-minute p95 and the longest wait, from the daemon log lines `hook writes: N taken, queue wait p95 P ms max M ms` and `long write wait: hook write waited N ms ...`. n/a for a release that does not log them |
| `hook.longWriteWaits` | report | | Hook writes that waited over 250 ms for the daemon's main thread (`long write wait:` lines). These are not lock holds and do not count in `store.longWrites` |
| `hook.sessionStart.max` | ≤ 750 ms | ≤ 2000 ms | SessionStart waits up to 750 ms for the daemon; every hook has a 2 s timeout |
| `hook.stop.max` | ≤ 1500 ms | ≤ 2000 ms | `stop.waitMs` is capped at 1500 ms; 2 s timeout |
| **Commands** | | | |
| `cmd.status.p95`, `cmd.statusJson.p95` | ≤ 300 ms | ≤ 1 s | An agent polls status; Node starts in about 50 ms, so 300 ms leaves room for the store read |
| `cmd.start.main` | ≤ 2 s | ≤ 5 s | `squeal start` returns once the daemon is spawned |
| `cmd.start.others.max` | ≤ 2 s | ≤ 5 s | The same, for a new worktree on a store other worktrees fill |
| `cmd.runAll.overhead` | ≤ 1.3× | ≤ 2× | `run --all --wait` wall time divided by plain `vitest run` |
| `cmd.runAll` | report | | Cold full run, seconds |
| **Session** (what the agent sees) | | | |
| `session.pushFail.p50` | ≤ 3 s | ≤ 10 s | From the edit that breaks a test to the hook that pushes the failure |
| `session.pushFail.missed`, `session.pushRecovery.missed` | 0 (gate) | | A missed push breaks the product promise: "PASS → FAIL: notify" |
| `session.verdict.p50`, `.p95` | ≤ 3 s, ≤ 10 s | ≤ 10 s, ≤ 30 s | From a benign edit to `status --wait` settling; a wait timeout counts as infinite |
| `session.verdict.within60s` | ≥ 95% | ≥ 80% | Edits whose `status --wait 60000` settled before its timeout. In the used-store cells, whose waits are longer: edits with a correct result 60 s after the edit |
| `session.verdict.wrong` | 0 (gate) | | A settled verdict that disagrees with the truth. This should never happen |
| `session.failed` | 0 (gate) | | A scripted session that crashed or timed out |
| `hook.overTimeout` | 0 (gate) | | Hook calls over 2 s. Every hook in `hooks.json` has `timeout: 2`; Claude Code kills a slower call and drops its output. The scripted session allows 30 s, so it records the time instead of losing the call |
| `store.failedBatches` | 0 (gate) | | Code-store batches the store process or a daemon logged as failed: lost writes |
| `notice.falseAlarm` | 0 (gate) | | A FAIL line pushed while the session has broken nothing (after a benign edit, a status check or the broad edit). "Silence is a feature" |
| `notice.unnamed` | 0 (gate) | | A failure notice after a break that names neither the edited file nor a test the break reaches |
| `notice.wrongTest` | 0 (gate) | | A FAIL line for a test file the session's break does not reach (the module and the modules that import it) |
| `notice.wrongSession` | 0 (gate) | | A FAIL line for a test another worktree's open break reaches: a notice delivered to the wrong session |
| `session.broad.verdict` | ≤ 180 s | ≤ 300 s | Edit to `src/core.ts` until the whole suite is current. Catch-up waits 120 s of quiet by design, so 180 s allows about 60 s of running |
| **Resources** | | | |
| `res.idleCpu.maxPct` | ≤ 1% | ≤ 5% | CPU over 60 s with no edits, as % of one core: the busiest daemon with its children, plus the code store's process |
| `res.daemonRss.max` | ≤ 300 MiB | ≤ 600 MiB | Peak RSS of one daemon process; spec 021 measured 281 MiB idle on a large project |
| `res.treeRss.max` | ≤ 1200 MiB | ≤ 2400 MiB | Peak RSS of the daemons with all their children (test runners, workers), per worktree: the peak of the sum over all daemon trees, divided by the worktrees, so wt-3 compares with ref. On 2026-11-22 and -24 runs: ref 1028–1168 MiB, size-l 1557–1925, wt-3 709–752. The test runners dominate it, so the limit sits just above the reference cell |
| `res.cpuPerEdit` | report | | CPU during the sessions (daemons with their children, plus the code store's process), divided by the edits |
| `res.storeProcess.cpuS`, `res.storeProcess.rss` | report | | The code store's process (spec 021 D22, from 0.1.575): CPU during the sessions and peak memory. It is a separate process, not a daemon's child |
| **Store** | | | |
| `store.longWrite.maxMs`, `store.longWrite.totalS` | report | | The longest logged lock hold and the sum of all logged holds (Squeal logs only holds over 250 ms) |
| `store.lists.aged`, `store.lists.left` | report | | Aged cells: module lists the aged store held, and lists left in `loaded_modules` at the cell's end (row 022-10) |
| `cmd.impact.s`, `res.impact.rss` | report | | `squeal impact --json` (`squeal reach --json` on releases before it) after the sessions: time and peak memory; up to 0.1.586 it also read every stored module list; scorecards before the rename name them `cmd.reach.s`, `res.reach.rss` |
| `ff.queued` | report | | Fast-forward cells: test files queued 3 s after it |
| `ff.import.s` | report | | `ff-ci`: the `squeal import` of the CI export |
| `ff.drainS` | ≤ 120 s | ≤ 600 s | Fast-forward cells: until no test file waits, read before each later step (so to within one step, 5–10 s) |
| `ff.lateNotices` | 0 | ≤ 3 | Fast-forward cells: hook outputs after it that report its files as not run yet ("N of the M test files your edits affect have not run", with M at least 90% of what it queued); issue 261's agent saw one almost every turn for 9 hours |
| `ff.editVerdict.p50` | ≤ 3 s | ≤ 10 s | Fast-forward cells: the agent's own edits after it until their verdict; incoming files must not push the agent's work back |
| `ff.gitFailed` | 0 (gate) | | The fast-forward or rebase that git refused; the cell then measured no fast-forward |
| `store.longWrites` | 0 | ≤ 3 | Writes the daemon logs as held over 250 ms (`LONG_WRITE_MS`) |
| `store.lockFailures` | 0 | ≤ 3 | `SQLITE_BUSY` or "database is locked" in the daemon logs |
| `store.size`, `store.results` | report | | `store.sqlite` + WAL + `code.sqlite` in MiB, and rows in `results` |
| `store.prune.doneMin` | ≤ 12 min | ≤ 20 min | Churn cell: from the restart until no result past retention is left. Prune is asked every 6 minutes, so 12 allows two asks |
| `store.prune.s`, `store.fullCheck.s` | report | | Churn cell: how long the prune deleted for, and the restart until the integrity check passed |
| `store.process.queueWaitMax`, `.busy`, `.direct`, `.stops` | report | | From the store process's per-minute log and the daemons' matching lines: the longest wait of a batch in its queue, time spent writing, batches a daemon wrote itself because the process was gone, and its stops |

## Runners, Docker and Agent37

The other cells test only Vitest on the machine itself. `runners/run.sh` compares a published beta with a stable release on the setups that a stable release also needs: Vitest, Jest, node:test, pytest, a project half Vitest and half pytest (`mixed`), Jest, node:test and pytest in a Docker container, and all four runners on an Agent37 instance.

```sh
bench/runners/run.sh --beta squeal--v0.2.0-beta.98 --stable squeal--v0.1.812 --out <new directory> --agent37 <pool>
bench/runners/run.sh --beta <tag> --stable <tag> --out <new directory> --legs jest --files 60    # one setup, a quick look
bench/runners/run.sh --beta <tag> --stable <tag> --out <new directory> --legs none --agent37 <pool>
```

It takes both versions as users get them: the beta's release archive and the plugin at the stable tag. Each group of legs has its own boat.dev sandbox (4 vCPUs, 8 GB, no account secrets), and all groups run at the same time. In a sandbox the legs run one after another, stable first. The sandboxes are deleted at the end. A run that is killed cannot do that: delete the sandboxes named `squeal-bench-runners` by hand then.

**The Agent37 leg** starts from this host, but no test runs here. `<pool>` names an Agent37 pool in `~/.config/squeal/remote.json`. The leg copies it into a configuration of its own with one instance, no fallback to this host, and its own HOME and store. It runs once with a pytest project and once without, because a refused pytest project also stops the other runners. At the end it asks Agent37 whether every instance it used is gone. If one may be left, the report says so and the leg keeps its work directory, `bench37-*` in the temporary directory, whose state `squeal pools prune` needs.

**Each local leg** has a project of 100 test files (`--files`) in two worktrees: the first full pass, four breaks and fixes of a source file, a broken and fixed data file, a new failing test, a broken and fixed setup file, a return to an earlier branch, and a second worktree that should reuse the results. The edits go through the plugin's hooks, as in a Claude Code session.

**The report** (`report.md`) has stable and beta side by side. A result is wrong when it is the opposite of what the edit did; no verdict is counted apart. The command exits 1 only when the beta has more results than stable that are wrong, told to the agent twice or never told, and 2 when a setup compares nothing, because a leg is missing or cut short or stable itself never passed. With both, it exits 1 and the report also says INCOMPLETE. A beta that never gets a result ("never") exits 0 if nothing else is wrong, so read the table. It is one run, so a small time difference means nothing.

**Catch-up and hook times** (`--measure <runs>`, row 032-723) replace the scripted session above with a timed one; without the option nothing changes.

```sh
bench/runners/run.sh --beta <tag> --stable <tag> --out <new directory> --legs "vitest mixed,jest,node-test,pytest" --measure 3
```

Each side runs that many times, and the side that goes first alternates. Legs that are compared with each other (`vitest` and `mixed`) belong in one group, so they share a machine.

- **Catch-up, files a second:** from the session start (daemon start included) or the `git checkout` until every file passes, asked for with `squeal run --all`. The first full pass runs every file. A branch switch changes 30 modules to content never seen, three times in each run. When `squeal run --all` does not exit 0, the step has no speed; its note says when every file passed.
- **Hooks:** 120 calls each of `PostToolBatch` and `PreToolUse` around a Read, 100 ms apart, while idle and while tests run. A call counts only when `squeal status` gave that state before and after its group of four. While tests run, every file reruns because the shared module changed. The time includes starting the hook's process, and p95 is the 114th of 120 calls.
- **First call after a branch switch:** its own line, because it has three calls in each run and is in neither phase.
- **Report:** every run, then the difference of the medians, or "not shown" when it is no larger than the spread of one side's own runs. The command exits 1 for a wrong result and 2 when a run is missing or cut short or a `run --all` had no verdict. A time never changes the exit code.
- **Files:** one `<leg>-<side>-r<run>.json` for each run with every hook call, `machine-<group>.txt` with the CPU, and `meta.txt` with the commits of both versions and of the harness.

Not covered: Compose services, a container on a remote machine, a Proxmox pool, real projects.

## When to run

Agreed with the human on 2026-11-20 (paired runs the same day); `docs/process.md` step 6c holds the same rule.

1. **Weekly.** A full run (every cell) of the latest release tag paired with the release before it, in one sandbox: `bench/boat-run.sh --ref squeal--v<previous> --ref squeal--v<latest>`, about 8 hours of sandbox time. A cockpit automation starts it on Mondays at 06:00 Europe/Warsaw. The task commits the results directory and `results/TREND.md` as a docs commit and reports to the human.
2. **On demand, for performance work.** A row that changes the store, the daemon, the scheduler, the hooks or delivery runs `ref` and the cells it targets as one paired run: `--ref <the release it starts from> --ref <its candidate>`. Start beside review and track it through completion in the row notes (`docs/process.md` 6c), even if the release ships first.
3. **Performance is not a release gate.** A known correctness failure blocks landing and release.
4. **What a result triggers.** A correctness failure goes to the human at once. A cell where the newer version scores 15 points or more below the older one in the same paired run is run again as a pair (`--cells <that cell>`); if the drop holds, it goes to the human, who decides whether it becomes a row. Until run-to-run noise is measured (the first weekly run repeats `ref` three times as a pair), 15 points is a first guess.
5. **Where.** Only on boat.dev sandboxes, never on the shared development host or the lab VM. The D17 table alone runs on GitHub's machines, paired.

## Files

| File | Purpose |
|---|---|
| `boat-run.sh` | Local driver: sandbox, push, run, fetch, delete |
| `run-all.mjs` | Machine facts, calibration, templates, every cell, scorecard |
| `run-cell.mjs` | One cell |
| `session.mjs` | One scripted agent session |
| `gen-project.mjs` | The synthetic project |
| `age-store.mjs` | Adds a week of history to a store, for the store cells |
| `used-project.mjs`, `used-store.mjs`, `used-rows.mjs`, `used-imports.mjs` | The used-store cell's project and its made history |
| `used-cell.mjs`, `edit-limit.mjs`, `lock-watch.mjs`, `lost-coverage.mjs`, `used-facts.mjs`, `used-report.mjs` | The used-store cell's steps, the limits of its edits, its view of the store locks, the coverage records its TS leg may lose, what a leg left, and its scorecard section |
| `load.mjs` | Ambient CPU load |
| `summarize.mjs` | `scorecard.md` and `scores.json` from a results directory; the limits and the score live here |
| `compare.mjs` | The scorecard's comparison of paired or repeated runs: ranges and the noise mark |
| `machine.mjs` | The SHA-256 calibration and CPU steal around each cell |
| `trend.mjs` | `results/TREND.md`, every committed run by CPU model; `boat-run.sh` runs it |
| `lib.mjs` | Timing, `/proc` reading, the seeded random generator, the settle wait and the daemon-log parsers |
| `runners/` | The comparison on other runners, in Docker and on Agent37: `run.sh` (local driver), `sandbox.sh` (on the sandbox), `local.mjs` and `agent37.mjs` (one leg), `measure.mjs` (the timed leg), `project.mjs`, `side.mjs`, `report.mjs`, `measure-report.mjs` |
| `results/` | Committed scorecards and raw data of past runs |

## What it does not cover yet

- **Store fragmentation.** Aged rows are inserted in one go, so the file has few free pages and its pages are in order. A store that has lived for weeks is more scattered.
- **Other runners and harnesses.** The scored cells test only Vitest through the Claude Code plugin. `runners/` compares Jest, node:test and pytest without a score. Codex, OpenCode and Pi are not tested.
- **Disk and memory pressure.** The ambient load is CPU only.
- **Real model sessions.** The edit rhythm is scripted. `evals/` has real sessions.
