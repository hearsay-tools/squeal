# Squeal paired benchmark (squeal-pair/1)

ts-ace84ed8f3eb vs rust-934b8358993f · default · Node v26.13.0 · AMD EPYC
Calibration SHA-256 (MiB/s): 1378/1372/1369. Installed: {"p500":{"vitest":"5.0.3","vite":"8.4.0","@vitest/coverage-v8":"5.0.3"}}

**Correctness: FAILED**

- wt-6@ts-ace84ed8f3eb-r1: Error: lost daemon during idle
    at boundary (file:///home/user/bench/paired-sessions.mjs:182:58)
    at async sessions (file:///home/user/bench/paired-sessions.mjs:223:26)
    at async measure (file:///home/user/bench/paired-cell.mjs:161:17)
    at async pairedCell (file:///home/user/bench/paired-cell.mjs:230:5)
    at async file:///home/user/bench/run-cell.mjs:156:3; wrong or late broad 23; wt0: mismatched edit log; wt1: mismatched edit log; wrong or late broad 23; wt2: mismatched edit log; wrong or late broad 23; wt3: mismatched edit log; wt4: mismatched edit log; wrong or late broad 23; wt5: mismatched edit log; wrong backend, shape or exit; missing leg or unmatched clone, keys, work or edits
- wt-6@rust-934b8358993f-r1: wt0: wrong or late broad 23; wt2: wrong or late broad 23; wt4: wrong or late broad 23; wt5: wrong or late broad 23; wrong or late broad 23; wrong or late broad 23; wrong or late broad 23; wrong or late broad 23; wrong backend, shape or exit; missing leg or unmatched clone, keys, work or edits
- wt-6@rust-934b8358993f-r2: wt2: wrong or late broad 23; wt5: wrong or late broad 23; wrong or late broad 23; wrong or late broad 23; wrong backend, shape or exit; missing leg or unmatched clone, keys, work or edits
- wt-6@ts-ace84ed8f3eb-r2: Error: lost daemon during idle
    at boundary (file:///home/user/bench/paired-sessions.mjs:182:58)
    at async sessions (file:///home/user/bench/paired-sessions.mjs:223:26)
    at async measure (file:///home/user/bench/paired-cell.mjs:161:17)
    at async pairedCell (file:///home/user/bench/paired-cell.mjs:230:5)
    at async file:///home/user/bench/run-cell.mjs:156:3; wrong or late broad 23; wt0: mismatched edit log; wrong or late broad 23; wt1: mismatched edit log; wrong or late broad 23; wt2: mismatched edit log; wt3: mismatched edit log; wt4: mismatched edit log; wt5: mismatched edit log; wrong backend, shape or exit; missing leg or unmatched clone, keys, work or edits
- stress@ts-ace84ed8f3eb-r1: Error: lost daemon during idle
    at boundary (file:///home/user/bench/paired-sessions.mjs:182:58)
    at async sessions (file:///home/user/bench/paired-sessions.mjs:223:26)
    at async measure (file:///home/user/bench/paired-cell.mjs:161:17)
    at async pairedCell (file:///home/user/bench/paired-cell.mjs:230:5)
    at async file:///home/user/bench/run-cell.mjs:156:3; wrong or late broad 23; wt0: mismatched edit log; wrong or late break 8; wrong or late break 18; wrong or late broad 23; wt1: mismatched edit log; wrong or late broad 23; wt2: mismatched edit log; wrong or late broad 23; wt3: mismatched edit log; wrong or late break 3; wrong or late broad 23; wt4: mismatched edit log; wrong or late broad 23; wt5: mismatched edit log; wrong backend, shape or exit; missing leg or unmatched clone, keys, work or edits
- stress@rust-934b8358993f-r1: wt0: wrong or late broad 23; wt1: wrong or late broad 23; wt2: wrong or late broad 23; wt3: wrong or late broad 23; wt4: wrong or late broad 23; wt5: wrong or late broad 23; stale or missing result 68afcfa5de16aef9/m0 revision 19; Error: stale or missing result 68afcfa5de16aef9/m0 revision 19
    at testProof (file:///home/user/bench/evidence.mjs:177:13)
    at file:///home/user/bench/evidence.mjs:109:44
    at read (file:///home/user/bench/evidence.mjs:17:12)
    at evidence (file:///home/user/bench/evidence.mjs:109:17)
    at file:///home/user/bench/paired-start.mjs:97:19
    at Array.map (<anonymous>)
    at verified (file:///home/user/bench/paired-start.mjs:96:16)
    at offlineImpact (file:///home/user/bench/paired-cell.mjs:102:16)
    at measure (file:///home/user/bench/paired-cell.mjs:196:9)
    at process.processTicksAndRejections (node:internal/process/task_queues:104:5); wrong or late broad 23; wrong or late broad 23; wrong or late broad 23; wrong or late broad 23; wrong or late broad 23; wrong or late broad 23; wrong backend, shape or exit; missing leg or unmatched clone, keys, work or edits
- stress@rust-934b8358993f-r2: wt0: wrong or late broad 23; wt1: wrong or late broad 23; wt2: wrong or late broad 23; wt3: wrong or late broad 23; wt4: wrong or late broad 23; wt5: wrong or late broad 23; stale or missing result 68afcfa5de16aef9/m0 revision 19; Error: stale or missing result 68afcfa5de16aef9/m0 revision 19
    at testProof (file:///home/user/bench/evidence.mjs:177:13)
    at file:///home/user/bench/evidence.mjs:109:44
    at read (file:///home/user/bench/evidence.mjs:17:12)
    at evidence (file:///home/user/bench/evidence.mjs:109:17)
    at file:///home/user/bench/paired-start.mjs:97:19
    at Array.map (<anonymous>)
    at verified (file:///home/user/bench/paired-start.mjs:96:16)
    at offlineImpact (file:///home/user/bench/paired-cell.mjs:102:16)
    at measure (file:///home/user/bench/paired-cell.mjs:196:9)
    at async pairedCell (file:///home/user/bench/paired-cell.mjs:230:5); wrong or late broad 23; wrong or late broad 23; wrong or late broad 23; wrong or late broad 23; wrong or late broad 23; wrong or late broad 23; wrong backend, shape or exit; missing leg or unmatched clone, keys, work or edits
- stress@ts-ace84ed8f3eb-r2: Error: lost daemon during idle
    at boundary (file:///home/user/bench/paired-sessions.mjs:182:58)
    at async sessions (file:///home/user/bench/paired-sessions.mjs:223:26)
    at async measure (file:///home/user/bench/paired-cell.mjs:161:17)
    at async pairedCell (file:///home/user/bench/paired-cell.mjs:230:5)
    at async file:///home/user/bench/run-cell.mjs:156:3; wrong or late broad 23; wt0: mismatched edit log; wrong or late break 8; wrong or late break 18; wrong or late broad 23; wt1: mismatched edit log; wrong or late broad 23; wt2: mismatched edit log; wrong or late broad 23; wt3: mismatched edit log; wrong or late break 3; wrong or late break 18; wrong or late broad 23; wt4: mismatched edit log; wrong or late broad 23; wt5: mismatched edit log; wrong backend, shape or exit; missing leg or unmatched clone, keys, work or edits

## Matched repetitions

| Cell | Metric | ts-ace84ed8f3eb | rust-934b8358993f | Δ% |
|---|---|---:|---:|---:|

## Diagnostics (not compared)

