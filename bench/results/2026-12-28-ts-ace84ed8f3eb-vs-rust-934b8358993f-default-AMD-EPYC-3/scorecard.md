# Squeal paired benchmark (squeal-pair/1)

ts-ace84ed8f3eb vs rust-934b8358993f · default · Node v26.13.0 · AMD EPYC
Calibration SHA-256 (MiB/s): 1883/1872/1787. Installed: {"p2550-c17-f0-used":{"vitest":"5.0.3","vite":"8.4.0","@vitest/coverage-v8":"5.0.3"}}

**Correctness: FAILED**

- used-store@ts-ace84ed8f3eb: missing leg or unmatched clone, keys, work or edits
- used-store@rust-934b8358993f: start-up proof: keys differ from the made store's; final proof: stale or missing result e85277b3352d2f70/m0 revision 19; wrong backend, shape or exit; missing leg or unmatched clone, keys, work or edits; 2 failed checks of edits; first: wt0: wrong or late broad 23

## Used store: used-store, run 1

| | TS | Rust |
|---|---|---|
| Leg | **pass, with 2774 coverage records lost by stable** | **failed** at start-up proof |
| Harness samples each process's memory | every 500 ms | every 500 ms |
| store.sqlite before the start | 5.00 GB | 5.00 GB |
| store.worktrees rows | 91 | 91 |
| store.known_states rows | 3,474,630 | 3,474,630 |
| store.state_born rows | 3,474,630 | 3,474,630 |
| store.test_file_keys rows | 193,035 | 193,035 |
| store.file_hashes rows | 487,602 | 487,602 |
| store.results rows | 3,717,900 | 3,717,900 |
| store.runs rows | 20,413 | 20,413 |
| store.imports rows | 815 | 815 |
| store.import_files rows | 921,060 | 921,060 |
| store.import_rekeys rows | 717,764 | 717,764 |
| code.sqlite before the start | 2.23 GB | 2.23 GB |
| code.files rows | 471,915 | 471,915 |
| code.coverage rows | 206,550 | 206,550 |
| First session message, wt0 (known) | 1.71 s (ask 1) | 10 s (ask 1) |
| First session message, wt1 (new) | 0.79 s (ask 1) | 1.66 s (ask 1) |
| Test files listed, wt0 / wt1 | 3.03 s / 12 s | 10 s / 34 s |
| Longest store lock (own count; seen in the kernel) | 41 s; 41 s | failed leg: 5.81 s; 5.32 s |
| Locks over 250 ms (own count; seen in the kernel) | 100; 93 | failed leg: 66; 88 |
| Writes behind the longest locks (own count) | 41 s store reconcileBatch < #pass < withBusySlice, 142,804 rows; 39 s store reconcileBatch < #pass < withBusySlice, 142,804 rows; 8.68 s store storeClosures < applyRunnerPart < apply3, 12,750 rows | failed leg: 5.81 s store results, 910,080 rows; 5.56 s store results, 950,265 rows; 4.87 s store results, 865,107 rows |
| Failures the daemon counts itself (owner; cleanup) | not measured | 0; 0 |
| Daemons started (TS: one for each worktree) | 2; lived 1629 s to 1821 s | 1; lived 1171 s to 1171 s |
| Hooks silent where text is expected | 0 of 18 | 0 of 18 |
| Hooks refused or failed | 0 of 116 | 0 of 114 |
| Edit to result | p50 6.92 s, longest 44 s; 0 of 36 never | failed leg: p50 3.06 s, longest 16 s; 0 of 36 never |
| Limit for one edit | wt0 180 s; wt1 180 s | wt0 60 s after a failed start; wt1 60 s after a failed start |
| Edits slower than 60 s | 0 of 36 | failed leg: 0 of 36 |
| Edit to alert | p50 3.34 s, longest 4.99 s; 0 of 16 never | failed leg: p50 2.47 s, longest 4.24 s; 0 of 16 never |
| Broad edit to the whole result | longest 1000 s; 0 of 2 never | failed leg: longest not measured; 2 of 2 never |
| Coverage records lost, wt0 / wt1 | 1,352 / 1,422 | not measured |
| Test files run at the start, wt0 / wt1 | 13 / 0 | 26 / 0 |

A failed leg did less or other work than a correct one. Its locks, edits and alerts say what happened in it; do not compare them with the other leg's.

- used-store@rust-934b8358993f: start-up proof: keys differ from the made store's
- used-store@rust-934b8358993f: final proof: stale or missing result e85277b3352d2f70/m0 revision 19
- used-store@rust-934b8358993f: wrong backend, shape or exit
- used-store@rust-934b8358993f: 2 failed checks of edits; first: wt0: wrong or late broad 23

## Matched repetitions

| Cell | Metric | ts-ace84ed8f3eb | rust-934b8358993f | Δ% |
|---|---|---:|---:|---:|

## Diagnostics (not compared)

- used-store@ts-ace84ed8f3eb: {"lockFailures":0,"storeExecutionMs":86582,"hookWriteWait":{"seen":true,"taken":124,"p95MaxMs":40842,"maxMs":40842,"longWaitsMs":[603,298,561,40842]},"sqliteBusyUs":null}
