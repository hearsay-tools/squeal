# Squeal paired benchmark (squeal-pair/1)

ts-ace84ed8f3eb vs rust-3b58e6028086 · default · Node v26.13.0 · AMD Ryzen 9 9950X 16-Core Processor
Calibration SHA-256 (MiB/s): 2322/2359/2318. Installed: {"p500":{"vitest":"5.0.3","vite":"8.4.0","@vitest/coverage-v8":"5.0.3"}}

**Correctness: FAILED**
failed load-100@ts-ace84ed8f3eb-r1 exit 1
- load-100@ts-ace84ed8f3eb-r1: wt0: wrong or late broad 23; stale or missing result 167ad699d9b48b94/m0 revision 19; Error: stale or missing result 167ad699d9b48b94/m0 revision 19
    at testProof (file:///home/user/bench/evidence.mjs:177:13)
    at file:///home/user/bench/evidence.mjs:109:44
    at read (file:///home/user/bench/evidence.mjs:17:12)
    at evidence (file:///home/user/bench/evidence.mjs:109:17)
    at file:///home/user/bench/paired-start.mjs:97:19
    at Array.map (<anonymous>)
    at verified (file:///home/user/bench/paired-start.mjs:96:16)
    at offlineImpact (file:///home/user/bench/paired-cell.mjs:93:16)
    at measure (file:///home/user/bench/paired-cell.mjs:173:9)
    at async pairedCell (file:///home/user/bench/paired-cell.mjs:207:5); wrong or late broad 23; wrong backend, shape or exit; missing leg or unmatched clone, keys, work or edits
- load-100@rust-3b58e6028086-r1: ENOENT: no such file or directory, open '/home/user/results/cells/load-100@rust-3b58e6028086-r1/cell.json'; missing leg or unmatched clone, keys, work or edits
- load-100@rust-3b58e6028086-r2: ENOENT: no such file or directory, open '/home/user/results/cells/load-100@rust-3b58e6028086-r2/cell.json'; missing leg or unmatched clone, keys, work or edits
- load-100@ts-ace84ed8f3eb-r2: ENOENT: no such file or directory, open '/home/user/results/cells/load-100@ts-ace84ed8f3eb-r2/cell.json'; missing leg or unmatched clone, keys, work or edits
- load-100@ts-ace84ed8f3eb-r3: ENOENT: no such file or directory, open '/home/user/results/cells/load-100@ts-ace84ed8f3eb-r3/cell.json'; missing leg or unmatched clone, keys, work or edits
- load-100@rust-3b58e6028086-r3: ENOENT: no such file or directory, open '/home/user/results/cells/load-100@rust-3b58e6028086-r3/cell.json'; missing leg or unmatched clone, keys, work or edits

## Matched repetitions

| Cell | Metric | ts-ace84ed8f3eb | rust-3b58e6028086 | Δ% |
|---|---|---:|---:|---:|

## Diagnostics (not compared)

