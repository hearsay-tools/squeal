# S5. Runner, host, key, policy and reach titles

## Counts (read in source code)

[TSV](stable-02-titles-runners.tsv) IDs count data rows from 1. Stable 0.1.812 (`ace84ed8f3`), S3 literal-title extractor at `b54a6eee41`, versus 0.2.0-beta.255 (`cd67d09146`). Shared shipped JS counts as code. A test of a library alone does not establish daemon parity. All 2,954 entries read, including parameter placeholders as listed. No expansion of generated names. I checked every sixth helper entry against source plus all reported differences.

| test/ | rust-test | rust-code | decided | inner | missing |
|---|---:|---:|---:|---:|---:|
| keys | 54 | 169 | 5 | 94 | 1 |
| policy | 50 | 28 | 17 | 19 | 0 |
| reach | 51 | 55 | 0 | 0 | 0 |
| runner-host | 746 | 471 | 11 | 9 | 18 |
| runners | 159 | 888 | 18 | 45 | 46 |
| Total | 1,060 | 1,611 | 51 | 167 | 65 |

## Missing

**Verified by experiment.** Stable built from the tag, published Linux x64 beta with SHA-256 checked. `s5.py` on `probe/s5-6524.180`: [A, 759b1a451e](https://github.com/hearsay-tools/squeal/actions/runs/52680144907), [B, 0dedbddaa0](https://github.com/hearsay-tools/squeal/actions/runs/52680665664), [C, 2a094b50d6](https://github.com/hearsay-tools/squeal/actions/runs/52681542604). All 19 jobs first proved both daemons executed one red test (exit 1 and one known failure). Below, stable then beta. Unless noted: start, `run --all --wait`, `status --notes`. Counts of stored results use separate read-only processes.

| Class | IDs | Smallest observation |
|---|---|---|
| **1. Block stable** | 2881, 2883–2885 | **Silent Vitest global setup failure and recovery.** C `alert`: register the Claude hooks, one passing test, `globalSetup` throws on first invocation only. Two runs without edits: both exit 3 then 0, setup called twice. Stable records 2 setup transitions and delivers FAIL then PASS on PostToolBatch. Beta records 0 and delivers neither. A `setup`: 1 vs 0 known failures; both name the cause, leave the file unknown and blame no test. `engine/src/outcomes/report.rs:100` returns before indexing. This proves loss of the check, not each restart, workspace or timeout variant separately. |
| 2 | 2438 | B `plugin`: `tests/conftest.py` sets `pytest_plugins = make()` returning `['plug']`. One test consumes its fixture. Stable 1 pass; beta lists no files, exits 3 at `graph.py:163` (`ast.literal_eval`). |
| 2 | 2445, 2521 | C `batch`: one edit group, three pytest files, batch size 5, maxParallel and maxWorkers 3. Stable 3 process IDs, beta 1. Three passes each. Session isolation is lost. |
| 2 | 2320, 2325–2329, 2496 | B `skip`: fresh module calls `pytest.skip(..., allow_module_level=True)` before a function, class and parameterized test. Both exit 0. Stable stores 3 named skips and 1 file pass; beta only 1 file skip. The all-skipped status note goes from 1 to 0. Custom naming variants not separately run. |
| 2 | 2300, 2303, 2308, 2310, 2323 | B `skip`, `listing`: `tests/build/test_b.py` excluded on both, only stable names the skipped directory. With a broken `.venv` and `norecursedirs` empty then `build`, stable lists 2 then 1 unknown files; beta cannot list either time. Both refuse a verdict. |
| 2 | 2283–2284, 2297–2298 | B `settle`: put the pytest directory back 1.7 s after starting. Stable passes in 4.028 s; beta exits 3 at 1.062 s before it arrives. B `absent`: never put it back, both exit 3 after 21.783 vs 1.052 s. |
| 2 | 687, 2311, 2313–2314, 2383 | A `python`: missing `.venv`, then install pytest 8.4.2 and restart. Both exit 3 then 0. Stable explains lost inheritance and adds one ready note, beta gives a venv command but neither explanation nor recovery note. No simulated legacy store. |
| 2 | 2427, 2431, 2434–2436 | B `graph`: edit a type-only import, then a shadowed module, then `tests/typing/Any.py`. Stored keys for one test: 1→1→2→2 vs 1→2→3→4. C `fixture`: add `app.py` over `src/app`, then edit `src/app/version.py`: 1→1→2 vs 1→2→3. All exits 0. More invalidations, not a proven bad result. The daemon uses `graph.py`, not the tested Rust graph library. |
| 2 | 2021, 2678 | C `marker`: with complexity off, change explicit coverage off to default. Stored result rows across node:test and Vitest stay 4 vs grow 4→8. Both report 2 current on the next run. |
| 2 | 642–643, 645, 2500 | A `priority`, B `groups`: `limits.priority:low` gives idle I/O for Vitest, node:test and pytest on stable, none on beta. Normal unaffected. Distinct Vitest hosts on both. Edit `runner.nice` 11→15 and add a file: new test sees 11 vs 15 before restart. |
| 2 | 545 | A `priority`: `VITEST_MAX_WORKERS=many` removed by both. Fork sees `SQUEAL_VITEST_MAX_WORKERS` absent vs `many`. Invalid cap ignored. |
| 2 | 105, 736 | A `notes`: add unlisted package to npm hidden-lock install and require an absent command. Before and after restart, each warning appears once vs zero. One pass on each version. |
| 2 | 1534, 1538, 1578 | C `prune`: aged awake command-provider record of another repo with no daemon, same scope, one-hour retention. Simulated release writes a marker. After startup, 0 vs 1 records remain. Manual prune releases the beta record. No-scope variant inferred from `prune_unused.rs:42`. |

**Read in source code or inferred. Not counted as proven faults.** Class 2 candidates unless otherwise noted.

| IDs | What remains unproved |
|---|---|
| 1050 | Split local and remote setup errors. `remote/src/lane/reports.rs:158` keeps the first startup failure. Stable's test injects two failures. C proves the missing transition locally, not the two-machine case. Potential class 1. |
| 664–666 | No renewable 30-minute local idle watchdog found. `engine/src/assembly/run/launch.rs:183` budgets one hour plus cut time when timeout is null. Stable tests shorten a private timer. Real durations exceed short jobs. |
| 912–914 | No independent idle close found for a local fallback host during continued remote edits. `remote/src/lane/planning.rs:131` still invalidates it. No remote machine used. |
| 1610–1611 | Cross-machine fallback: `outcomes/other.rs:34` sets Unknown, `assembly/host/events.rs:176` takes only Accepted local coverage. No second architecture or real fallback run. |
| 2280–2282, 2291–2295 | Could not find stable's exact 1 s quiet and 20 s unsettled windows. B `churn`: 106 `.pth` writes 200 ms apart, both passed after churn (23.574 vs 22.889 s). No premature verdict shown. |
| 2790–2791, 2793 | No beta note found naming an unmarked surviving child on forced cancellation. C `cancel`: both timed out and both children were present, neither status named the PID. The stable adapter's injected cancellation differs from the public timeout. |

## Highest-risk rust-code rows (read in source code)

| IDs | What a regression could do |
|---|---|
| 3, 15, 167 | Reuse a result across projects, after a declared input changed or after a missing package appeared. |
| 587, 1171 | Remove another worktree's container or lose a concurrent machine record. |
| 923, 986, 1049 | Certify a remote run without a local-only input, or rerun part of a failed setup. |
| 1595 | Credit coverage to a lost run. |
| 2233, 2472 | Misattribute a child's reads or hide the failing pytest phase. |
| 2804, 2864, 2930 | Let a stale Vitest transform, package manifest or touch survive an edit. |
