# Squeal paired benchmark (squeal-pair/1)

ts-19528162af80 vs rust-19528162af80 · default · Node v26.13.0 · AMD EPYC 9355P 32-Core Processor
Calibration SHA-256 (MiB/s): 1898/1906/1889. Installed: {"p2000":{"vitest":"5.0.3","vite":"8.4.0","@vitest/coverage-v8":"5.0.3"}}

**Correctness: FAILED**

Added by hand: Rust's leg failed on a crowded machine (22.9 % of the processor time went to other tenants): the edit that reaches every test had no verdict after 300 s. See [INCOMPLETE.md](INCOMPLETE.md).
failed size-l@rust-19528162af80 exit 1
- size-l@ts-19528162af80: missing leg or unmatched clone, keys, work or edits
- size-l@rust-19528162af80: wt0: wrong or late broad 23; stale or missing result e977562890919d96/m11 revision 19; Error: stale or missing result e977562890919d96/m11 revision 19
    at testProof (file:///home/user/bench/evidence.mjs:177:13)
    at file:///home/user/bench/evidence.mjs:109:44
    at read (file:///home/user/bench/evidence.mjs:17:12)
    at evidence (file:///home/user/bench/evidence.mjs:109:17)
    at file:///home/user/bench/paired-start.mjs:97:19
    at Array.map (<anonymous>)
    at verified (file:///home/user/bench/paired-start.mjs:96:16)
    at offlineImpact (file:///home/user/bench/paired-cell.mjs:93:16)
    at measure (file:///home/user/bench/paired-cell.mjs:173:9)
    at process.processTicksAndRejections (node:internal/process/task_queues:104:5); wrong or late broad 23; wrong backend, shape or exit; missing leg or unmatched clone, keys, work or edits

## Matched repetitions

| Cell | Metric | ts-19528162af80 | rust-19528162af80 | Δ% |
|---|---|---:|---:|---:|

## Diagnostics (not compared)

- size-l@ts-19528162af80: {"lockFailures":0,"storeExecutionMs":6986,"hookWriteWait":{"seen":true,"taken":51,"p95MaxMs":61,"maxMs":61,"longWaitsMs":[]},"sqliteBusyUs":null}
