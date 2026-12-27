# Squeal paired benchmark (squeal-pair/1)

ts-ace84ed8f3eb vs rust-3b58e6028086 · default · Node v26.13.0 · AMD Ryzen 9 9950X 16-Core Processor
Calibration SHA-256 (MiB/s): 2157/2130/2157. Installed: {"p500":{"vitest":"5.0.3","vite":"8.4.0","@vitest/coverage-v8":"5.0.3"}}

**Correctness: FAILED**
failed stress@rust-3b58e6028086 exit 1
- stress@rust-3b58e6028086: wt0: missing recovery delivery 4; wt0: missed fix 4; wt0: wrong or late broad 23; wt1: wrong or late broad 23; wt2: wrong or late broad 23; wt3: wrong or late broad 23; wt4: wrong or late broad 23; wt5: wrong or late broad 23; stale or missing result 285fe1e7db1b3aa0/m0 revision 19; Error: stale or missing result 285fe1e7db1b3aa0/m0 revision 19
    at testProof (file:///home/user/bench/evidence.mjs:177:13)
    at file:///home/user/bench/evidence.mjs:109:44
    at read (file:///home/user/bench/evidence.mjs:17:12)
    at evidence (file:///home/user/bench/evidence.mjs:109:17)
    at file:///home/user/bench/paired-start.mjs:97:19
    at Array.map (<anonymous>)
    at verified (file:///home/user/bench/paired-start.mjs:96:16)
    at offlineImpact (file:///home/user/bench/paired-cell.mjs:93:16)
    at measure (file:///home/user/bench/paired-cell.mjs:173:9)
    at process.processTicksAndRejections (node:internal/process/task_queues:104:5); missing recovery delivery 4; missed fix 4; wrong or late broad 23; wrong or late broad 23; wrong or late broad 23; wrong or late broad 23; wrong or late broad 23; wrong or late broad 23; wrong backend, shape or exit; missing leg or unmatched clone, keys, work or edits

## Matched repetitions

| Cell | Metric | ts-ace84ed8f3eb | rust-3b58e6028086 | Δ% |
|---|---|---:|---:|---:|

## Diagnostics (not compared)

