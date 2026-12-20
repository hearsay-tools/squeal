# Squeal paired benchmark (squeal-pair/1)

ts-5ccbbc7cc169 vs rust-121af592d029 · default · Node v26.13.0 · AMD EPYC
Calibration SHA-256 (MiB/s): 2132/2144/2130. Installed: {"p500":{"vitest":"5.0.3","vite":"8.4.0","@vitest/coverage-v8":"5.0.3"}}

**Correctness: FAILED**
failed ref@rust-121af592d029-r1 exit 1
- ref@ts-5ccbbc7cc169-r1: missing leg or unmatched clone, keys, work or edits
- ref@rust-121af592d029-r1: wt0: wrong or late break 3; wt0: wrong or late fix 4; wt0: wrong or late benign 5; wt0: wrong or late benign 7; wt0: wrong or late benign 10; wt0: wrong or late benign 12; wt0: wrong or late benign 15; wt0: wrong or late break 18; wt0: wrong or late fix 19; wt0: wrong or late broad 23; stale or missing result e915ac9fd02ce6fb/m0 revision 19; Error: stale or missing result e915ac9fd02ce6fb/m0 revision 19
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
- ref@rust-121af592d029-r2: ENOENT: no such file or directory, open '/home/user/results/cells/ref@rust-121af592d029-r2/cell.json'; missing leg or unmatched clone, keys, work or edits
- ref@ts-5ccbbc7cc169-r2: ENOENT: no such file or directory, open '/home/user/results/cells/ref@ts-5ccbbc7cc169-r2/cell.json'; missing leg or unmatched clone, keys, work or edits
- ref@ts-5ccbbc7cc169-r3: ENOENT: no such file or directory, open '/home/user/results/cells/ref@ts-5ccbbc7cc169-r3/cell.json'; missing leg or unmatched clone, keys, work or edits
- ref@rust-121af592d029-r3: ENOENT: no such file or directory, open '/home/user/results/cells/ref@rust-121af592d029-r3/cell.json'; missing leg or unmatched clone, keys, work or edits
- wt-3@rust-121af592d029-r1: ENOENT: no such file or directory, open '/home/user/results/cells/wt-3@rust-121af592d029-r1/cell.json'; missing leg or unmatched clone, keys, work or edits
- wt-3@ts-5ccbbc7cc169-r1: ENOENT: no such file or directory, open '/home/user/results/cells/wt-3@ts-5ccbbc7cc169-r1/cell.json'; missing leg or unmatched clone, keys, work or edits
- wt-3@ts-5ccbbc7cc169-r2: ENOENT: no such file or directory, open '/home/user/results/cells/wt-3@ts-5ccbbc7cc169-r2/cell.json'; missing leg or unmatched clone, keys, work or edits
- wt-3@rust-121af592d029-r2: ENOENT: no such file or directory, open '/home/user/results/cells/wt-3@rust-121af592d029-r2/cell.json'; missing leg or unmatched clone, keys, work or edits
- wt-3@rust-121af592d029-r3: ENOENT: no such file or directory, open '/home/user/results/cells/wt-3@rust-121af592d029-r3/cell.json'; missing leg or unmatched clone, keys, work or edits
- wt-3@ts-5ccbbc7cc169-r3: ENOENT: no such file or directory, open '/home/user/results/cells/wt-3@ts-5ccbbc7cc169-r3/cell.json'; missing leg or unmatched clone, keys, work or edits
- stress@ts-5ccbbc7cc169-r1: ENOENT: no such file or directory, open '/home/user/results/cells/stress@ts-5ccbbc7cc169-r1/cell.json'; missing leg or unmatched clone, keys, work or edits
- stress@rust-121af592d029-r1: ENOENT: no such file or directory, open '/home/user/results/cells/stress@rust-121af592d029-r1/cell.json'; missing leg or unmatched clone, keys, work or edits
- stress@rust-121af592d029-r2: ENOENT: no such file or directory, open '/home/user/results/cells/stress@rust-121af592d029-r2/cell.json'; missing leg or unmatched clone, keys, work or edits
- stress@ts-5ccbbc7cc169-r2: ENOENT: no such file or directory, open '/home/user/results/cells/stress@ts-5ccbbc7cc169-r2/cell.json'; missing leg or unmatched clone, keys, work or edits
- stress@ts-5ccbbc7cc169-r3: ENOENT: no such file or directory, open '/home/user/results/cells/stress@ts-5ccbbc7cc169-r3/cell.json'; missing leg or unmatched clone, keys, work or edits
- stress@rust-121af592d029-r3: ENOENT: no such file or directory, open '/home/user/results/cells/stress@rust-121af592d029-r3/cell.json'; missing leg or unmatched clone, keys, work or edits

## Matched repetitions

| Cell | Metric | ts-5ccbbc7cc169 | rust-121af592d029 | Δ% |
|---|---|---:|---:|---:|

## Diagnostics (not compared)

- ref@ts-5ccbbc7cc169-r1: {"lockFailures":0,"storeExecutionMs":1186,"hookWriteWait":{"seen":true,"taken":50,"p95MaxMs":8,"maxMs":8,"longWaitsMs":[]},"sqliteBusyUs":null}
