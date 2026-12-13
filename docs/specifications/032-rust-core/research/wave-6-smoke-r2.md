# 032-71: R2 three-worktree smoke, 2026-12-13

**Recommendation (inferred):** keep this as evidence of progress and low settled memory on [R2 `cca4bcd06cbcddec1be262787b10b2b47209f05e`](https://github.com/hearsay-tools/squeal/tree/cca4bcd06cbcddec1be262787b10b2b47209f05e), not a fairness guarantee or a cutover comparison. One release-mode `squeal-dev` lifetime. No shipping launcher, live stores or paired benchmark. [Brief](../tasks/wave-6.md#032-71-repeat-after-the-writer-and-scheduling-repairs) · [233 readings](wave-6-smoke-r2.jsonl).

| Question | R2 answer | Evidence |
|---|---|---|
| Did split root C run before A and B drained? | Yes. Its first result came at 10.181 s, over 45 minutes before either finished. | verified by experiment |
| Were the results right? | All 1,500 files current on verification. Exactly 18 expected failures, then 18 recoveries. No correctness failure observed. | verified by experiment |
| What stayed resident? | 30.70 then 30.63 MiB total PSS with three quiet roots. 26.61 MiB after retiring C. | verified by experiment |
| Did the writers contend? | Main queued for 2.617 s in aggregate. No busy BEGIN. Code and lint took no jobs. | verified by experiment |
| Did first discovery lose time to peer growth? | Not determined. No timestamp of first publication, queued file, admission ask or withdrawal. | inferred |

## Cold progress and the missed window (verified by experiment, R2)

[Driver](wave-6-smoke-r2.py.txt): same synthetic fixture as `174a9756b3:docs/specifications/032-rust-core/research/wave-6-smoke.py.txt`. One clone, A main, B/C detached. Each has 500 node:test files, six assertions and one file check each, groups of 25 modules in binary trees. A/B project `app`, C `left` and `right` (250 each). Distinct core comments force separate inputs. Empty `node_modules`, runtime input observation and coverage off, `lookup-then-run-missing`, two Local slots. Concurrent registration finished at +1.325 s. Passive pinned `status … files` with 250 ms sleeps, plus compact `status` for all three each minute only during cold verification (46 rounds, no promotions). `compact.abc` tuples are clone ms, quiet, hosts, events.

Seconds from just before init (14:21:00.883 Europe/Warsaw). SQL times subtract the start epoch, 1797168060883 ms. Driver `s` is monotonic. `atMs` and `clocks` are on the daemon's separate clone clock. End-to-end wall and driver elapsed both 3219.875 s. Each first observation had one known and current file.

| Root | SQL first start | SQL first end | First seen | SQL end #100 | End #500 | Longest end gap | First host PIDs |
|---|---:|---:|---:|---:|---:|---:|---|
| A | 4.494 | 9.980 | 10.213 | 548.770 | 2741.114 | 6.046 | 13692 |
| B | 4.409 | 7.325 | 7.613 | 546.115 | 2743.780 | 8.534 | 13689 |
| C | 7.369 | 10.181 | 10.426 | 548.961 | 2744.046 | 5.970 | 13691, 13749 |

Known A/B/C: 10/10/10 at +61 s, 55/55/55 at +301 s, 492/492/492 at +2701 s. The largest spread in any minute round was one file. Contrast [R1 at `5655d1733d`](wave-6-fairness.md#smoke-evidence-verified-by-experiment-supplied-by-032-71): 116/116/0 settled at 322 s. Different runs and sampling points, not a causal test.

**Missed:** by +2761 s all had 500 known, quiet, zero hosts. The passive loop never saw all 500 current on any root before quiet. After cold work ended, the [one-shot helper](wave-6-smoke-r2.window.py.txt) checked that alignment and edits had not started. It confirmed revision 0, all passes, no loss, no current claims, then explicitly woke all three together with pinned `refresh … files`. These are its readings, separate from the driver log:

| A / B / C | Clone ms | Current files | Host PIDs |
|---|---|---|---|
| Passive before | 2775968 / 2775968 / 2775971 | 0 / 0 / 0 | none |
| Fresh, exact passes | 2779523 / 2779591 / 2780004 | 500 / 500 / 500 | 163216 / 163218 / 163215, 163275 |

The driver's passive checks now succeeded (+2779.832/2779.865/2780.261 s). Its original alignment refresh verified all files again by +2782.995 s. The validated reading measures the hosts after both refresh rounds, not the original cold hosts. No helper during edits or idle. No second daemon lifetime.

**Clock limits (read in source code, R2):** `squeal-engine/src/assembly/drive.rs` and `squeal-daemon/src/{registration/drive,results/mod,results/write}.rs` under `rust/crates/`: launch-turn and result-batch epoch times, not SQL commit or client visibility. `squeal-daemon/src/{registration,service}/NOTES.md`: a quiet inventory does not claim currentness. The missed window does not measure when all results first became current.

## Edits, memory and quiet (verified by experiment, R2)

Atomic replacements in parallel on A/B/C leaves 24/274/499, first off by one, then fixed with new content. Replacement to verified current (seconds): 5.751/6.035/6.008 broken, 6.016/5.744/6.006 repaired. Each round required all 500 settled keys per root, exact project and counts, new target keys and revision. Failures per root 0 → 6 → 0, cumulative notifications 0 → 6 → 12. No delivery tested.

MiB PSS/RSS from `/proc/*/smaps_rollup`, including descendants. The raw `KiB` map gives every PID pair; `hosts` groups PIDs in A/B/C order. Per-root means the total divided by registered roots, not unique cost. RSS double-counts shared pages. Snapshots, not peaks.

| +s | State | Daemon 13590 | A child | B child | C children (163215; 163275) | Total | Per root |
|---:|---|---|---|---|---|---|---|
| 1.320 | Before | 6.68/8.87 | 0 | 0 | 0 | 6.68/8.87 | n/a |
| 2783.082 | Validated | 40.05/42.27 | 86.04/127.84 | 87.70/129.10 | 77.68/119.08; 75.72/117.61 | 367.19/535.89 | 122.40/178.63 |
| 2789.139 | Broken | 41.72/43.94 | 91.17/133.09 | 92.80/134.33 | 77.85/119.25; 76.39/118.40 | 379.93/549.01 | 126.64/183.00 |
| 2795.167 | Fixed | 41.70/43.91 | 92.25/134.17 | 94.60/136.12 | 77.89/119.29; 76.52/118.53 | 382.95/552.03 | 127.65/184.01 |
| 2798.251 | Parked | 32.49/34.71 | 0 | 0 | 0 | 32.49/34.71 | 10.83/11.57 |
| 2918.255 | +120 s | 30.70/32.91 | 0 | 0 | 0 | 30.70/32.91 | 10.23/10.97 |
| 3218.281 | +420 s | 30.63/32.84 | 0 | 0 | 0 | 30.63/32.84 | 10.21/10.95 |
| 3219.543 | C retired | 26.61/28.82 | 0 | 0 | 0 | 26.61/28.82 | 13.30/14.41 |

Both idle readings landed, using only stats and `/proc` after parking. **Unrequested activity:** PID 164361 appeared as a direct child at +2882.348 s (park +84.097 s), absent a second later. No executable or memory captured for it. No confirmed host wake, but one-second sampling cannot exclude others. No extra test run in the database. Quiet was not write-free.

## Writer deltas and exit (verified by experiment, R2)

Main writer and allocator deltas from preceding reading. Initial sample: one shrink per DB and one purge. Jemalloc background thread on, dirty decay 1000 ms. Main peak queue depth two. All writer failures, ambiguous completions, full rejections, busy attempts and µs, checkpoint busy, maintenance errors, purge failures, owner and cleanup failures zero through the last sample. Code/lint zero deltas. Shutdown counters unavailable.

| Through | Submitted | Commits | Fences | Queue µs | Shrinks / purges |
|---|---:|---:|---:|---:|---:|
| Validated | 6552 | 6549 | 3 | 2221507 | 1006 / 1006 |
| Broken | 21 | 21 | 0 | 162461 | 2 / 2 |
| Fixed | 21 | 21 | 0 | 230885 | 2 / 2 |
| Parked | 0 | 0 | 0 | 0 | 1 / 1 |
| +120 s | 12 | 12 | 0 | 856 | 4 / 4 |
| +420 s | 30 | 30 | 0 | 1078 | 10 / 10 |
| C retired | 1 | 0 | 1 | 19 | 1 / 1 |

**Read in source code, R2:** `rust/crates/squeal-daemon/src/writer/{queue,transaction}.rs` and `NOTES.md`. Queue residence includes fences. Busy counts only busy `BEGIN IMMEDIATE` attempts including backoff, not lock hold or commit duration. No wait distribution, idle job attribution or proof that purge caused the memory drop.

**Verified by experiment, R2:** C retirement succeeded. Foreground exit 0 at +3219.613 s, lifetime lock reacquired, no socket, registration temp, live `.git/squeal` or remaining observed PID (including the transient child). Under the lock, read-only `integrity_check` returned `ok` and `foreign_key_check` no rows for store, code and lint. Main: 1506 completed runs. Additional post-exit SQL: zero `runs` with `json_array_length(test_files)!=1`; grouping `results` by revision gave 1500/3/3 distinct run IDs and keys each, 10500/3/21 passes, 0/18/0 failures. Grouping `transitions` by revision and kind gave 18 PASS -> FAIL at 1, 18 FAIL -> PASS at 2. All 10500 `known_states` were `current,pass`.

## Historical context, not a delta

**Read in source code:** the committed [wt-3 readings](../../025-performance/research/probes/idle-daemon-ram/out/compare-0.1.786-vs-0.1.789.md#wt-3), [method](../../025-performance/research/idle-ram-baseline.md) and [fixture](../../../../bench/README.md#the-project). Median total PSS per worktree including store at +120/+420: TS 0.1.786 `bb885f9508` 199.4/199.6 MiB, 0.1.789 candidate `47876a34b5` 187.1/186.9. Two runs each. Same Node, CPU class, root count, file count and import shape. Different sandbox and kernel (6.8.0-117 there). Three TS daemons and code store, Vitest/TypeScript with CPU work, coverage and complexity, main full run and peer reuse, 24-step hook sessions including broad edits, open keepers and timing from last idle GC. Here one private foreground owner, three scratch writers, only main processing jobs, four node:test hosts until quiet, no equivalent code or lint load, three distinct cold backlogs, two leaf edits per root, timing from parked writers and quiet engines. **Inferred:** the smaller footprint warrants a matched comparison later. Neither a production saving nor freedom from contention follows from this one run.

## Reproduce (verified by experiment, R2)

Fresh boat.dev default, 4 vCPU, 8127440 KiB RAM, Ryzen 9 9950X family 26 model 68, 8583.84 BogoMIPS, Linux 7.0.0-44-generic x86_64, glibc 2.39, Python 3.12.3, git 2.43.0. `/tmp` 20 × 4096-byte `dd oflag=dsync`: 14.377 ms total. No sync bypass. Bash from repository root with these companions:

```sh
set -eo pipefail; export GIT_NO_REPLACE_OBJECTS=1
r2=cca4bcd06cbcddec1be262787b10b2b47209f05e
p=docs/specifications/032-rust-core/research/wave-6-smoke-r2
stage=$(mktemp -d /tmp/r2-smoke71.XXXXXX)
git archive "$r2" package.json .node-version rust/{Cargo.toml,Cargo.lock,rust-toolchain.toml} \
  'rust/crates/*/Cargo.toml' rust/crates/squeal-cli/build.rs 'rust/crates/*/src/*.rs' \
  test/contracts/store/schema.sql plugins/claude-code/dist/{cli/squeal.mjs,node-test} | gzip -1 > "$stage/pin.gz"
cp "$p.py.txt" "$stage/smoke.py"
boat new --type default --no-env --no-monitoring --no-snapshots --ttl 7200
# Set id to the new sandbox only. Compare the next two hashes with the remote pair.
(cd "$stage"; sha256sum pin.gz smoke.py)
boat push "$id" "$stage" --to /tmp/src71
boat ssh "$id" -- 'export GIT_NO_REPLACE_OBJECTS=1; cd /tmp/src71 && sha256sum pin.gz smoke.py'
```

In a Squawk job over `boat ssh "$id" --`, run this remote body:

```sh
set -e; export GIT_NO_REPLACE_OBJECTS=1; cd /tmp/src71
tar xzf pin.gz; cd rust; rustc -V
cargo build --release --locked -j 2 -p squeal-daemon --features daemon-allocator --bin squeal-dev
sha256sum target/release/squeal-dev
source ~/.nvm/nvm.sh; nvm install 26.13.0 >/dev/null 2>&1; node -v
ln -s "$(command -v node)" /tmp/src71/node; cd /tmp/src71; set -o pipefail
env -i PATH=/usr/bin:/bin GIT_NO_REPLACE_OBJECTS=1 python3 -u smoke.py | tee readings.jsonl
```

Watch local job log events. **Only** if all roots are settled or report 500 known, one missed current and the driver has not emitted `align`, run once from the original shell. Use the daemon PID from `before.KiB`. No helper if alignment already started.

```sh
boat ssh "$id" -- "set -e; export GIT_NO_REPLACE_OBJECTS=1; cd /tmp/src71; env -i PATH=/usr/bin:/bin GIT_NO_REPLACE_OBJECTS=1 python3 - $pid" < "$p.window.py.txt"
```

Remote and local SHA-256 matched: archive `15841ef7e454b3672fa027bd91e49f0349b1d6e8bf3c20e56cfe1930769fd982`, driver `edc0cef2e45c83237feb402af98242ec4b92d69b8fb1182aced4687b1ddd0019`, readings `da85ce57480bb2df934321b264ec222edf10e4b45414643fb8d5e48b03988871`. Bundle `squeal.mjs`, `recorder.cjs` and `reporter.mjs` matched tracked bytes. Rustc 1.100.1, release build 95 s, binary `6e859876b0498d1fc7c1a09caad42966e1be19c534b20a4ad48d408daf6eb4f1`, Node v26.13.0. Job exit 0. After collection `boat delete "$id" --yes`, `boat info "$id"` returned 404 and `boat deletion status <operation>` returned `completed` for `bx_rjsxdbqn` at 15:15:15 Europe/Warsaw.
