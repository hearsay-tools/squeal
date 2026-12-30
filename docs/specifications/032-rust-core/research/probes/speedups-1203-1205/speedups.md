# 032-1203 to 1205: three independent measurements, 30 December 2026

Compare each change to `9cbea4dc3bdb255855e592cd075a651921bb7e78`. No combination measured. No change to public types. No latency gain of 10% on the target actions for either edit change.

- **1203 hook-resume** `7fdf44521c66137a3ebc29b635dc4a6d5e177cc4`. Median Pre + Post Read CPU with children 70 → 10 ms (0% steal), wall 26.87 → 24.69 ms. The writer may retain the news epoch only after proving both stamped patches equal on an active turn. See `src/settlement/NOTES.md` under `squeal-daemon`.
- **1204 code-progress** `6e1d79489d4abce7bf3183851d3d97f691e48f5c`. Median normal edit daemon CPU excluding children 100 → 70 ms (0% steal), including children 335 → 310 ms (0% steal). Only the former clears 10%. The code thread read 16,135,905 → 765,665 logical bytes. A high-pass workload, not evidence for smaller inventories or coverage-enabled projects.
- **1205 inventory-revision** `2bc9bec22779f462f6adc48b0070a668fdad1ff1`. Main writer logical bytes per recurring edit 432,600 → 315,180 (-27%). Tree 639,591.5 → 507,063.5 (-21%). The writer saved 15–16% per eight edits including the heavy writes in each round. The whole tree had much larger, intermittent background writes, so there is no corresponding claim for tree totals. No change to `dev.ledger.*.exact`, stamps or capture. First edit showed little benefit.

## Method

GitHub Linux, same AMD EPYC 9V74 runner throughout, Node 26.13.0. Order base, hook, code, inventory; reverse; forward. One isolated fresh Git clone per build and round. Main plus two linked worktrees joined. 500 node:test files, 17 tests each, 150,500 passing complexity checks per root. Runtime observation and coverage off. Main warmed with a full synthetic checkpoint. Wait for key publication and code files on all three roots, then unchanged runs, inventory and writer/active-code I/O plus a low activity window. Observe settled for 1 s. Six warm Claude Code Read calls (PreToolUse + PostToolBatch), first edit separate, eight ordinary single-source edits, Git commit + Post, resumed SessionStart. Verify exact code blob and revision, all keys and all 500 file and 8,500 test passes after each edit. All 12 clones finished with 509 completed runs, no pending keys and 150,500 passing code states on the edited root.

Wall time ends at CLI exit. The edit includes the write and named `status --wait 30000` verdict. CPU and logical byte windows extend 500 ms after exit (1 s after commit; no tail on idle). Daemon CPU from Linux stat, excluding children. Tree CPU adds waited and live descendants; CLI, caller Git and measurement process excluded. Tree I/O is `/proc/PID/io` plus live descendants. Writer and code thread CPU from schedstat, no children. `wchar` counts logical bytes, not physical storage writes. Steal is `/proc/stat` steal delta over aggregate elapsed CPU ticks, zero in every window. Stat time is tick-granular. No idle subtraction. Bursts remained even after settling. Commit window tree logical bytes were higher for code and inventory, with an unchanged main writer and no code-thread activity in that window. Do not infer a change in commit cost from three samples.

## Pooled medians

Times in ms. CPU columns show **CPU / steal %**. The first edit is not pooled with recurring edits. No samples discarded.

|Phase|Build|n|Wall|Daemon / steal|Tree / steal|Writer / steal|Code / steal|Tree wchar|Writer wchar|
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|
|settled|base|3|1000.11|10.000 / 0|10.000 / 0|0.000 / 0|0.000 / 0|0.0|0.0|
|settled|hook-resume|3|1000.10|10.000 / 0|10.000 / 0|0.000 / 0|0.000 / 0|0.0|0.0|
|settled|code-progress|3|1000.13|0.000 / 0|0.000 / 0|0.000 / 0|0.000 / 0|0.0|0.0|
|settled|inventory-revision|3|1000.11|10.000 / 0|10.000 / 0|0.000 / 0|0.000 / 0|0.0|0.0|
|read|base|18|26.87|70.000 / 0|70.000 / 0|2.300 / 0|0.000 / 0|4,120.0|4,120.0|
|read|hook-resume|18|24.69|10.000 / 0|10.000 / 0|0.687 / 0|0.000 / 0|4,120.0|4,120.0|
|read|code-progress|18|27.33|70.000 / 0|70.000 / 0|2.327 / 0|0.000 / 0|4,120.0|4,120.0|
|read|inventory-revision|18|26.53|70.000 / 0|70.000 / 0|2.245 / 0|0.000 / 0|4,120.0|4,120.0|
|first|base|3|496.72|230.000 / 0|470.000 / 0|79.702 / 0|30.726 / 0|3,166,102.0|3,003,480.0|
|first|hook-resume|3|481.88|210.000 / 0|450.000 / 0|79.390 / 0|34.964 / 0|3,141,401.0|2,987,000.0|
|first|code-progress|3|495.16|200.000 / 0|460.000 / 0|81.972 / 0|4.284 / 0|3,166,107.0|2,995,240.0|
|first|inventory-revision|3|490.76|210.000 / 0|450.000 / 0|79.272 / 0|28.222 / 0|3,157,871.0|3,003,480.0|
|edit|base|24|377.09|100.000 / 0|335.000 / 0|8.057 / 0|34.399 / 0|639,591.5|432,600.0|
|edit|hook-resume|24|373.07|110.000 / 0|350.000 / 0|7.909 / 0|34.719 / 0|645,677.0|434,660.0|
|edit|code-progress|24|373.84|70.000 / 0|310.000 / 0|8.290 / 0|4.152 / 0|631,946.0|426,420.0|
|edit|inventory-revision|24|371.08|100.000 / 0|335.000 / 0|7.198 / 0|34.531 / 0|507,063.5|315,180.0|
|commit|base|3|59.54|80.000 / 0|80.000 / 0|0.416 / 0|0.000 / 0|90,136.0|4,120.0|
|commit|hook-resume|3|60.16|70.000 / 0|70.000 / 0|0.439 / 0|0.000 / 0|90,136.0|4,120.0|
|commit|code-progress|3|60.06|80.000 / 0|80.000 / 0|0.437 / 0|0.000 / 0|262,168.0|4,120.0|
|commit|inventory-revision|3|59.38|80.000 / 0|80.000 / 0|0.409 / 0|0.000 / 0|184,344.0|4,120.0|
|resume|base|3|134.36|230.000 / 0|260.000 / 0|113.137 / 0|22.994 / 0|4,726,016.0|4,537,544.0|
|resume|hook-resume|3|134.25|240.000 / 0|270.000 / 0|114.802 / 0|23.834 / 0|4,717,824.0|4,529,352.0|
|resume|code-progress|3|135.03|210.000 / 0|240.000 / 0|114.208 / 0|3.115 / 0|4,713,728.0|4,525,256.0|
|resume|inventory-revision|3|129.94|230.000 / 0|250.000 / 0|110.694 / 0|23.338 / 0|4,664,576.0|4,476,104.0|

## Paired recurring edits

Medians per block of eight edits; sums in the last two columns. CPU ms / steal %.

|Round|Build|Wall|Daemon / steal|Tree / steal|Writer wchar|Tree wchar|Sum writer wchar|Sum tree wchar|
|---:|---|---:|---:|---:|---:|---:|---:|---:|
|1|base|377.31|100.0 / 0|330.0 / 0|426,420.0|603,877.0|5,229,776|6,688,994|
|1|hook-resume|331.51|110.0 / 0|305.0 / 0|432,600.0|640,441.5|5,336,872|110,353,960|
|1|code-progress|376.28|70.0 / 0|310.0 / 0|426,420.0|605,935.0|5,200,984|6,639,977|
|1|inventory-revision|373.66|105.0 / 0|360.0 / 0|309,000.0|530,731.5|4,450,688|100,044,867|
|2|inventory-revision|368.68|100.0 / 0|335.0 / 0|319,300.0|523,347.0|4,417,776|87,122,239|
|2|code-progress|372.28|80.0 / 0|335.0 / 0|428,480.0|758,385.0|5,262,760|98,360,011|
|2|hook-resume|371.97|105.0 / 0|375.0 / 0|434,660.0|631,967.5|5,303,912|99,171,815|
|2|base|374.69|100.0 / 0|335.0 / 0|436,720.0|643,717.0|5,271,024|99,752,813|
|3|base|376.37|105.0 / 0|365.0 / 0|434,660.0|645,579.0|5,324,512|96,074,409|
|3|hook-resume|375.53|105.0 / 0|370.0 / 0|432,600.0|685,125.5|5,291,552|102,592,496|
|3|code-progress|377.13|70.0 / 0|330.0 / 0|426,420.0|638,700.0|5,279,192|95,430,438|
|3|inventory-revision|364.94|100.0 / 0|365.0 / 0|323,420.0|501,954.0|4,479,528|99,702,541|

## Verification and reproduction

- GitHub Actions 52718989904. On the old guard the two expected cache tests failed. Hook candidate `cargo fmt --check`, targeted clippy with warnings denied, CLI build passed. `cargo test --locked -p squeal-hooks`: 139 passed. Daemon `--features dev-harness` library filters: 72 passed, 4 ignored. `hook_protocol` and `hooks_and_settlement`: 369 passed, 18 ignored. `hook_process -- --ignored --test-threads=1`: 118 passed, including concurrent calls and posts for parent and subagent, actual shutdown and restarts, and a simulated other-version greeting. No live upgrade claimed. An extra `daemon_service` filter selected zero tests.
- GitHub Actions 52721745837. `cargo build --release --locked -p squeal-cli`, once per Rust tree, checked Git tree IDs before each build. Both negative controls failed as expected without their implementation: progress work grew with passing rows; the inventory audit saw four keys rewritten instead of two. Both candidates separately passed fmt and `cargo clippy --locked -p squeal-daemon --features dev-harness --lib --tests -- -D warnings`. Same crate and features, `cargo test --locked --lib` with `surfaces:: registration::analysis::`: 28 passed, 1 ignored. With `inventory:: results:: journal::`: 97 passed, 2 ignored. Initial measurement failed on the base: fixture counted file rows as tests, and an activity barrier missed work on peers. No timings from that attempt used.
- GitHub Actions 52723675032. Corrected the fixture count and activity barrier; reused all four binaries, identical SHA-256 digests. All three rounds passed. `windows.csv` has every retained observation. To reproduce, build the four heads separately and place each `squeal` under `$TMPDIR/bin/` named for its Build column. From the base checkout with the matching committed host bundle, run `python3 -u measure.py <build> <round>` on an isolated Linux runner in the listed order. No real stores or checkout edits needed.
