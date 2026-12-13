# 032-71: Wave 6 development daemon, first candidate

2026-12-13. **Only `5655d1733d37294621683772c2ff5f76c7173e2d`** (`origin/cand/032w6` at dispatch, 0.1.811). Not a result for the repair, a release comparison, or a correctness gate. [Driver as run](wave-6-smoke.py.txt) and [sanitized readings](wave-6-smoke.jsonl).

**Recommendation (inferred):** repeat the cold admission trace on the repaired candidate before drawing a fairness conclusion. The split root waited for both peers to drain. All three eventually ran, but only a separate warm restart gave three verified current roots for the edit and idle measurements.

| Question | Finding at this SHA | Tag |
|---|---|---|
| Did all three validate? | 500 cold runs each. After restart, 1,500 current before and after each round, 18 intentional failures then 18 recoveries. | verified by experiment |
| What stayed resident? | **9.65 then 9.61 MiB PSS per root**, no children. With four hosts after recovery: 124.34 MiB per root. | verified by experiment |
| Lock contention? | Zero SQLite busy attempts. Queuing was nonzero in both lifetimes. | verified by experiment |

## What ran? (verified by experiment)

One disposable clone. A primary, B and C detached linked worktrees. NUL session input: only synthetic HOME per owner, PATH to pinned Node and system tools, `GIT_NO_REPLACE_OBJECTS=1`. Concurrent registrations, two shared Local slots. Each root has 500 node:test files, six assertions per file plus its file check, a 500-module import forest in groups of 25 and a common core with a different comment per root. A and B: `app` covers `**/*.test.mjs`. C: `left` and `right` cover 250 each under their respective directories. No package or limit overrides. Empty `node_modules`, `lookup-then-run-missing`, `observe.runtimeInputs=false`, coverage off.

**Cold, PID 15637.** Driver seconds from monotonic start (includes init), distinct from clone `atMs` and stored epoch ms. Registration returned at 1.241 s. Known files A/B/C at ~61, 301, 1,321 s: 20/20/0, 108/108/0, 481/481/0. Non-atomic `stats` then passive `status files`:

| Approx. s | Local used / limit | A settled/running/queued | B | C | Host PIDs A; B; C |
|---:|---:|---|---|---|---|
| 257 | 2/2 | 92/1/407 | 92/1/407 | 0/0/500 | 15734; 15738; 15736,15785 |
| 322 | 2/2 | 116/1/383 | 116/1/383 | 0/0/500 | same |
| 1,474 | 1/2 | 500/0/0 | 500/0/0 | 36/1/463 | 102960; 102976; 15736,15785 |

At clone 322,354/322,357/322,356 ms (A/B/C), reserved/unleased 0, `running` true/true/false. Across all roots `unsatisfiable`, `ready`, `executing`, `pending`, `quiet`, `problem` and `lastLoss` false, zero current, events or notifications. Running phase is not proof of executing at that instant. One extra read-only scratch transaction (1,359 µs near clone 567,289 to 567,297 ms) saw 205 completed each A/B, none C, `dev.inventory.growth=205`, `observed.app` 205 top-level entries, no other observed project. Bracketing main stats identical: 2,276 submitted, 2,273 commits, 3 fences, 920,845 µs queue, 208 shrinks, idle, peak depth 3, zero busy or errors. No diagnostic SQL with the restarted daemon running.

A/B passed the driver's individual current checks before C showed 2 known at 1,381 s. Extra passive A/B statuses at ~1,815, 2,243 and 2,598 s showed idle due but not ready or quiet. C had 500 known by 2,761 s. By clone 3,539,306 ms only C remained, quiet with 3,500 known passes, **zero current**, zero hosts. PID 15637 alone measured 23,461/25,812 KiB PSS/RSS (daemon only). Driver exited 1: C at 3,601,039 ms ready and quiet, no problem or loss, still zero current. Whether C was briefly current before quiet is **not determined** by polling every 250 ms plus call time. No cold edit or three-root idle result.

`shutdown`, foreground exit 0. No sampled PIDs left, no node/squeal user processes found by `ps`, lifetime lock free, socket directory empty. Read-only `runs` grouped by worktree, revision and end state: 500 completed at revision 0 each. Relative to earliest stored start, min start to max end (ms): A 24 to 1,368,197; B 0 to 1,368,103; C 1,370,727 to 2,738,580. **First C start 2,530 ms after last peer end.** Each 3,500 pass results, no transitions. Final growth 1,000, observed app/left/right 500/250/250. Store/code/lint integrity `ok`, zero FK violations.

**Read in source code** (same SHA, paths under `rust/crates`): `squeal-policy/src/defaults.rs` sets `tierSize=4`, `backlogTierSize=200`. `squeal-daemon/src/journal/mod.rs` checks the shared stamp; `squeal-engine/src/assembly/learn.rs` requests reconciliation on merged growth. `assembly/quiet.rs` invalidates keying and closes hosts. `squeal-daemon/src/registration/drive.rs` can quiet immediately on idle due, otherwise after 3 s settled here. [Service notes](../../../../rust/crates/squeal-daemon/src/service/NOTES.md): 600 s unused plus settled quiet permits retirement. **Inferred:** peer growth is a candidate explanation for the skew and host churn, not a proven cause. No per-grant trace or bound on starvation under continuous arrivals.

## Did the edits validate? (verified by experiment)

New `serve` PID 161865, same unchanged binary, roots and closed scratch, no re-init. Reset clocks and counters. Concurrent `refresh files` for initial inventory, then passive `status files` only for changes. Each gate required every project/path, nonempty key, `current`, settled, known run ID, exact counts including zero skipped/unknown. Edited leaf keys had to change and their stored revisions match. Three concurrent atomic replacements per round: A `src/m24.mjs`, B `m274.mjs`, C `m499.mjs` under `src`. Add one, then repair with a new comment.

| Revision | Replace completion range (driver s) | All 1,500 checked by s | Failed cases A/B/C | Cumulative notifications A/B/C |
|---|---|---:|---|---|
| 0 | registration returned 1.236 | 4.808 | 0/0/0 | 0/0/0 |
| 1 | 4.816606 to 4.816701 | 10.466 | 6/6/6 | 6/6/6 |
| 2 | 10.473773 to 10.473839 | 16.097 | 0/0/0 | 12/12/12 |

Only the three intended leaves failed, each with its file check passing. These times bracket polling and verification, not engine latency. The three views are not atomic. Quiet status is not a new pass.

## What stayed resident? (verified by experiment, Q13)

PSS/RSS MiB from Linux `smaps_rollup`, walking `/proc/<pid>/task/*/children` recursively. Totals include one daemon and its descendants, not external clients. PSS apportions shared pages, summed RSS double counts. Per root is total divided by registered roots, **not** attribution. Each row is a point, not a peak. The readings file retains KiB by PID (daemon first), host lists in A/B/C order, clone clocks in ms and selected cold minute ticks.

| Driver s | Stage | Roots | Daemon | Children | Total | Per root |
|---:|---|---:|---:|---:|---:|---:|
| 1.238 | cold before | 0 | 6.97/9.23 | 0/0 | 6.97/9.23 | n/a |
| 1.232 | restart before | 0 | 7.08/9.36 | 0/0 | 7.08/9.36 | n/a |
| 4.816 | validated | 3 | 35.79/38.07 | 308.90/466.29 | 344.69/504.36 | 114.90/168.12 |
| 10.473 | broken | 3 | 38.20/40.48 | 323.97/481.85 | 362.17/522.33 | 120.72/174.11 |
| 16.105 | fixed | 3 | 42.89/45.17 | 330.13/488.07 | 373.02/533.24 | 124.34/177.75 |
| 19.205 | parked | 3 | 30.60/32.88 | 0/0 | 30.60/32.88 | 10.20/10.96 |
| 139.210 | idle +120 | 3 | 28.96/31.24 | 0/0 | 28.96/31.24 | 9.65/10.41 |
| 439.209 | idle +420 | 3 | 28.83/31.11 | 0/0 | 28.83/31.11 | 9.61/10.37 |
| 440.390 | C retired | 2 | 25.12/27.39 | 0/0 | 25.12/27.39 | 12.56/13.70 |

Exactly four children at each restart validation sample, all hosts. At fixed: A 161964 (89.46/129.00), B 161962 (90.17/129.71), C 161966 and 162015 (together 150.51/229.36). No hosts or other children at either pre-registration, parked, idle or post-retirement sample. Parked required three quiet roots and all writers idle, then 150 ms. No client refresh, status or diagnostic SQL between the two idle samples, just `stats` and `/proc`. `unregister` fenced C without failure before measuring A+B.

## Was the writer waiting on SQLite? (verified by experiment)

Main writer deltas, each row since the previous sample within its own lifetime. Both pre-registration snapshots had one shrink per writer and one allocator purge, no submissions. Busy attempts **and** busy µs were zero in every interval on all three writers.

| Interval ending | Accepted | Commits | Fences | Queue µs | Shrinks | Purges |
|---|---:|---:|---:|---:|---:|---:|
| Cold C only vs cold before | 9,891 | 9,886 | 5 | 7,241,777 | 1,046 | 1,046 |
| Restart validated vs restart before | 21 | 18 | 3 | 6,962 | 1 | 1 |
| Broken | 21 | 21 | 0 | 41,596 | 2 | 2 |
| Fixed | 21 | 21 | 0 | 35,015 | 2 | 2 |
| Parked | 0 | 0 | 0 | 0 | 1 | 1 |
| +120 | 12 | 12 | 0 | 251 | 4 | 4 |
| +420 | 30 | 30 | 0 | 975 | 10 | 10 |
| C retired | 1 | 0 | 1 | 11 | 1 | 1 |

Restart total: 106 accepted, 102 commits, 4 fences, 84,810 µs queue, 21 additional main shrinks and purges. Main peak queue depth 3 in each lifetime. Code/lint had no submissions or further shrinks. Zero observed full rejections, failures, ambiguous completions, busy checkpoints, maintenance errors, purge failures, owner or cleanup failures. Jemalloc dirty decay 1,000 ms, background thread on. Counters stop at the indicated samples, **not** shutdown.

**Read in source code:** [writer notes](../../../../rust/crates/squeal-daemon/src/writer/NOTES.md) define queue residence through dispatch, including fences (not SQL), separately from busy `BEGIN IMMEDIATE` attempts including backoff. Shrinks count successful maintenance after 1 s empty. Purge is clone-wide. **Inferred:** idle traffic fits the [30 s passes](../../../../rust/crates/squeal-engine/src/assembly/NOTES.md) that write even unchanged revisions. Totals cannot identify individual jobs, exclude all lock waits or attribute freed bytes to purge.

**After shutdown (verified by experiment):** foreground exit 0 confirmed by 440.424 s. Lock free, all sampled PIDs gone, no node/squeal user processes, sockets or registration directories left, no `.git/squeal`. No user-slice PID-limit hits or OOM kills. Store/code/lint `PRAGMA integrity_check` each `ok`, `foreign_key_check` empty. Same scratch now held 1,506 completed runs (only six new), 10,524 pass and 18 fail results, 10,500 pass states. In each root, revision 1 added one run, one pass, six fails and six transitions to fail; revision 2 added one run, seven passes and six transitions to pass. Stored run starts spanned 34 ms across roots at revision 1 and 43 ms at revision 2. Run intervals overlapped in both rounds. Binary, bundle, sidecars and both drivers rehashed unchanged. `boat delete --yes` followed by `boat deletion status`: **completed**. `boat info` returned 404 and `boat list` had zero matches.

## Historical context (read in source code and recorded experiments)

[TS wt-3](../../025-performance/research/idle-ram-baseline.md), [both readings](../../025-performance/research/probes/idle-daemon-ram/out/compare-0.1.786-vs-0.1.789.md): total PSS/root medians **199.4 then 199.6 MiB** at 0.1.786 (`bb885f9508`), **187.1 then 186.9** at 0.1.789 (`47876a34b5`). First reading per-daemon median PSS/RSS 172.5/226.0 and 152.4/206.0 respectively; separate store PSS 75.5 and 69.3 per clone. Three daemons, no other settled children. Two runs each on another default sandbox, kernel 6.8.0-117, same CPU class (8583.8), glibc and Node. Here one foreground Rust daemon with in-process writers, one warm restart, no continuous series, mapping breakdown or CPU calibration.

**Inferred:** the idle difference is descriptive, not a savings estimate. Both use three 500-test-file trees, groups of 25, six cases/file. [The earlier workload](../../025-performance/research/probes/idle-daemon-ram/README.md) used [benchmark defaults](../../../../bench/README.md), TypeScript/Vitest, 15 ms spins, installed dependencies, coverage and complexity, lookup-only, a first-root full run, then three 24-step sessions staggered 3 s, hooks and session keepers. It sampled 120 and 420 s after the last 60 s idle GC. This JS node:test smoke used no spin, one split root, no code/lint work, cold validations on all roots then a restart, two synchronized leaf rounds and the same offsets from parking, not GC. No shipping launcher, full benchmark, pressure test, paired control or repaired-candidate verdict.

## Setup and controls (verified by experiment)

Fresh boat.dev `default`, no account environment, snapshots or monitoring. Linux 7.0.0-44-generic x86_64, glibc 2.39, 4 vCPU, family 26 model 68, 8583.90 BogoMIPS, 8,127,440 KiB RAM. `/tmp` on the normal disk, 20 × 4096 B `dd oflag=dsync` in 26.76 ms. User slice memory.max 7,784,628,224 bytes, user pids.max 17,896, RLIMIT_NPROC 27,115, soft open files 1,024, address space and RSS unlimited. No live stores, hooks, installed plugin or developer environment. No Rust instrumentation.

Reproduce on a new private sandbox only. Export `GIT_NO_REPLACE_OBJECTS=1` on both sides. Archive tracked inputs from the named commit, not the working tree. Transfer the archive and driver only, check digests, extract in a new directory. Inside it, with Node 26.13.0 installed and `node` a symlink to that executable:

```sh
# On the source side, Bash:
git archive 5655d1733d37294621683772c2ff5f76c7173e2d package.json .node-version \
  rust/{Cargo.toml,Cargo.lock,rust-toolchain.toml} 'rust/crates/*/Cargo.toml' \
  rust/crates/squeal-cli/build.rs 'rust/crates/*/src/*.rs' test/contracts/store/schema.sql \
  plugins/claude-code/dist/{cli/squeal.mjs,node-test} | gzip -1 > "$stage/pin.gz"
# On boat.dev only, from the extracted tree:
(cd rust && rustc -V && cargo build --release --locked -j 2 -p squeal-daemon \
  --features daemon-allocator --bin squeal-dev)
env -i PATH=/usr/bin:/bin GIT_NO_REPLACE_OBJECTS=1 python3 -u wave-6-smoke.py.txt
```

Rust 1.100.1 (`20ddd0171`), release build 63 s. Python 3.12.3, Git 2.43.0. SHA-256:

```text
479fa08ff266846cd56ec533f24c63b78dcc786fcb98b27813f7c8a060c146f2  squeal-dev
7a53f2f8c38cc0c211732f0076792fbad659c068278957116fe66bba14628ce5  cli/squeal.mjs
92a2f3d2a1067ace08427f438b4385c6785840aef7636921cc69b61c32ba5ce0  node-test/recorder.cjs
ae755a8e18caed09837ce4224174f61057b39f3b83f93818e31c8690d83214aa  node-test/reporter.mjs
76e40dcc79f3e7ede94ca6c2536c6a61f8b9da9384531b1b34d5ad3b6413cc59  wave-6-smoke.py.txt
```

**Discarded setup attempt.** I transferred `cli/squeal.mjs` without its two node:test files. Same synthetic fixture, 360 s cold deadline instead of 3,600 s, no minute progress lines. A at clone 4,258 ms: revision 0, 500 files, `problem` and `lastLoss` true, no hosts, not ready. After shutdown (exit 0, PID 14100 gone), three `crashed` runs for `left/m0.test.mjs` (36, 39, 41 ms), 1,500 test keys, no results or known states, main integrity `ok`. Process disappearance was checked, not individual child exit codes. No VM OOM kill or user-slice PID-limit hit observed.

Minimal control: new A only, same policy, one `left/m0.test.mjs` with `import test from 'node:test';test('case',()=>{});`. Without the files: three crashed runs, zero results. At 291 ms both flags true, at 3,861 ms `problem=false`, `lastLoss=true`, ready but **not current**. Host PIDs 14831, 14892, 14948, 15004 all gone after exit. With just the two committed files restored beside the same CLI and unchanged binary: one completed run, two pass rows, current at 387 ms, zero hosts and not current at 3,442 ms, PID 15147 gone. Both owners exited 0. **Read in source code:** `src/runners/node-test/{runtime.ts,run/run.ts}` requires both at run time, not just handshake. `squeal-engine/src/assembly/{drive,writer}.rs` retries after 1 s and clears the active problem separately from loss history. The main measurement started anew with the complete runtime.

**Replay the second lifetime only after confirming the first has exited, with the original fixture still at revision 0.** Save A's absolute directory and the clone string locally inside the sandbox in `/tmp/run71/anchor` and `/tmp/run71/clone` (no trailing newline), never in readings. For example, to retain those values in a new run, insert `Path('/tmp/run71/anchor').write_text(str(a)); Path('/tmp/run71/clone').write_text(clone)` after line 170 in a throwaway copy, using an empty private `/tmp/run71`. Derive the actual restart driver from the **unmodified** adjacent file:

```sh
sed "11cbase = Path(Path('/tmp/run71/anchor').read_text().strip()).parent
15d;38,40d;42,61d;76d
170cclone = Path('/tmp/run71/clone').read_text()
191s/False/rev == 0/;193,195d" wave-6-smoke.py.txt > restart.py
# SHA-256 9874080c9af8dca81a2df4f45b6dfc14d06a7b974a3ca69470854c61fefeb1e7
env -i PATH=/usr/bin:/bin GIT_NO_REPLACE_OBJECTS=1 python3 -u restart.py
```
