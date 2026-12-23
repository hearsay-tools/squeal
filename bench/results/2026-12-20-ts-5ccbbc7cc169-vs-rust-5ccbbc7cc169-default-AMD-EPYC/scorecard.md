# Squeal paired benchmark (squeal-pair/1)

ts-5ccbbc7cc169 vs rust-5ccbbc7cc169 · default · Node v26.13.0 · AMD EPYC
Calibration SHA-256 (MiB/s): 2040/2018/2039. Installed: {"p500":{"vitest":"5.0.3","vite":"8.4.0","@vitest/coverage-v8":"5.0.3"}}

**Correctness: FAILED**
failed ref@rust-5ccbbc7cc169 exit 1
- ref@ts-5ccbbc7cc169: missing leg or unmatched clone, keys, work or edits
- ref@rust-5ccbbc7cc169: wt0: wrong or late break 3; wt0: wrong or late fix 4; wt0: wrong or late benign 5; wt0: wrong or late benign 7; wt0: wrong or late benign 10; wt0: wrong or late benign 12; wt0: wrong or late benign 15; wt0: wrong or late break 18; wt0: wrong or late fix 19; wt0: wrong or late broad 23; stale or missing result 2324578bf1ea3a18/m0 revision 19; Error: stale or missing result 2324578bf1ea3a18/m0 revision 19
    at testProof (file:///home/user/bench/evidence.mjs:155:13)
    at file:///home/user/bench/evidence.mjs:96:44
    at read (file:///home/user/bench/evidence.mjs:17:12)
    at evidence (file:///home/user/bench/evidence.mjs:96:17)
    at file:///home/user/bench/paired-start.mjs:88:19
    at Array.map (<anonymous>)
    at verified (file:///home/user/bench/paired-start.mjs:87:16)
    at offlineImpact (file:///home/user/bench/paired-cell.mjs:90:16)
    at measure (file:///home/user/bench/paired-cell.mjs:164:9)
    at process.processTicksAndRejections (node:internal/process/task_queues:104:5); wrong or late break 3; wrong or late fix 4; wrong or late benign 5; wrong or late benign 7; wrong or late benign 10; wrong or late benign 12; wrong or late benign 15; wrong or late break 18; wrong or late fix 19; wrong or late broad 23; wrong backend, shape or exit; missing leg or unmatched clone, keys, work or edits

## Matched repetitions

| Cell | Metric | ts-5ccbbc7cc169 | rust-5ccbbc7cc169 | Δ% |
|---|---|---:|---:|---:|

## Diagnostics (not compared)

- ref@ts-5ccbbc7cc169: {"lockFailures":0,"storeExecutionMs":1101,"hookWriteWait":{"seen":true,"taken":50,"p95MaxMs":7,"maxMs":7,"longWaitsMs":[]},"sqliteBusyUs":null}
