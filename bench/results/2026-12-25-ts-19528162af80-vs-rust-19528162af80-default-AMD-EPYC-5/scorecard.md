# Squeal paired benchmark (squeal-pair/1)

ts-19528162af80 vs rust-19528162af80 · default · Node v26.13.0 · AMD EPYC
Calibration SHA-256 (MiB/s): 2187/2135/1932. Installed: {"p2000":{"vitest":"5.0.3","vite":"8.4.0","@vitest/coverage-v8":"5.0.3"}}

**Correctness: FAILED**

Added by hand: stable's leg failed on a crowded machine (12.8 % of the processor time went to other tenants): the edit that reaches every test had no verdict after 300 s. See [INCOMPLETE.md](INCOMPLETE.md).
failed size-l@ts-19528162af80 exit 1
- size-l@ts-19528162af80: wt0: wrong or late broad 23; wt0: crap 1999 expected 2001, uncovered 1999 expected 2001; Error: wt0: crap 1999 expected 2001, uncovered 1999 expected 2001
    at file:///home/user/bench/paired-start.mjs:99:30
    at Array.map (<anonymous>)
    at verified (file:///home/user/bench/paired-start.mjs:96:16)
    at offlineImpact (file:///home/user/bench/paired-cell.mjs:93:16)
    at measure (file:///home/user/bench/paired-cell.mjs:173:9)
    at runNextTicks (node:internal/process/task_queues:65:5)
    at listOnTimeout (node:internal/timers:644:9)
    at process.processTimers (node:internal/timers:618:7)
    at async pairedCell (file:///home/user/bench/paired-cell.mjs:207:5)
    at async file:///home/user/bench/run-cell.mjs:156:3; wrong or late broad 23; wrong backend, shape or exit; missing leg or unmatched clone, keys, work or edits
- size-l@rust-19528162af80: ENOENT: no such file or directory, open '/home/user/results/cells/size-l@rust-19528162af80/cell.json'; missing leg or unmatched clone, keys, work or edits

## Matched repetitions

| Cell | Metric | ts-19528162af80 | rust-19528162af80 | Δ% |
|---|---|---:|---:|---:|

## Diagnostics (not compared)

