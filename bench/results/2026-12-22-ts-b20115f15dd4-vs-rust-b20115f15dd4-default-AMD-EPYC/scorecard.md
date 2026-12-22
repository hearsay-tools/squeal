# Squeal paired benchmark (squeal-pair/1)

ts-b20115f15dd4 vs rust-b20115f15dd4 · default · Node v26.13.0 · AMD EPYC
Calibration SHA-256 (MiB/s): 2279/2297/2312. Installed: {"p2000":{"vitest":"5.0.3","vite":"8.4.0","@vitest/coverage-v8":"5.0.3"},"p500":{"vitest":"5.0.3","vite":"8.4.0","@vitest/coverage-v8":"5.0.3"}}

**Correctness: FAILED**
failed size-l@ts-b20115f15dd4-r1 exit 1
- size-l@ts-b20115f15dd4-r1: wt0: wrong or late broad 23; wt0: crap 2000 expected 2001, uncovered 2000 expected 2001; Error: wt0: crap 2000 expected 2001, uncovered 2000 expected 2001
    at file:///home/user/bench/paired-start.mjs:99:30
    at Array.map (<anonymous>)
    at verified (file:///home/user/bench/paired-start.mjs:96:16)
    at offlineImpact (file:///home/user/bench/paired-cell.mjs:90:16)
    at measure (file:///home/user/bench/paired-cell.mjs:164:9)
    at runNextTicks (node:internal/process/task_queues:65:5)
    at listOnTimeout (node:internal/timers:644:9)
    at process.processTimers (node:internal/timers:618:7)
    at async pairedCell (file:///home/user/bench/paired-cell.mjs:198:5)
    at async file:///home/user/bench/run-cell.mjs:150:3; wrong or late broad 23; wrong backend, shape or exit; missing leg or unmatched clone, keys, work or edits
- size-l@rust-b20115f15dd4-r1: ENOENT: no such file or directory, open '/home/user/results/cells/size-l@rust-b20115f15dd4-r1/cell.json'; missing leg or unmatched clone, keys, work or edits
- size-l@rust-b20115f15dd4-r2: ENOENT: no such file or directory, open '/home/user/results/cells/size-l@rust-b20115f15dd4-r2/cell.json'; missing leg or unmatched clone, keys, work or edits
- size-l@ts-b20115f15dd4-r2: ENOENT: no such file or directory, open '/home/user/results/cells/size-l@ts-b20115f15dd4-r2/cell.json'; missing leg or unmatched clone, keys, work or edits
- size-l@ts-b20115f15dd4-r3: ENOENT: no such file or directory, open '/home/user/results/cells/size-l@ts-b20115f15dd4-r3/cell.json'; missing leg or unmatched clone, keys, work or edits
- size-l@rust-b20115f15dd4-r3: ENOENT: no such file or directory, open '/home/user/results/cells/size-l@rust-b20115f15dd4-r3/cell.json'; missing leg or unmatched clone, keys, work or edits
- wt-3@rust-b20115f15dd4-r1: ENOENT: no such file or directory, open '/home/user/results/cells/wt-3@rust-b20115f15dd4-r1/cell.json'; missing leg or unmatched clone, keys, work or edits
- wt-3@ts-b20115f15dd4-r1: ENOENT: no such file or directory, open '/home/user/results/cells/wt-3@ts-b20115f15dd4-r1/cell.json'; missing leg or unmatched clone, keys, work or edits
- wt-3@ts-b20115f15dd4-r2: ENOENT: no such file or directory, open '/home/user/results/cells/wt-3@ts-b20115f15dd4-r2/cell.json'; missing leg or unmatched clone, keys, work or edits
- wt-3@rust-b20115f15dd4-r2: ENOENT: no such file or directory, open '/home/user/results/cells/wt-3@rust-b20115f15dd4-r2/cell.json'; missing leg or unmatched clone, keys, work or edits
- wt-3@rust-b20115f15dd4-r3: ENOENT: no such file or directory, open '/home/user/results/cells/wt-3@rust-b20115f15dd4-r3/cell.json'; missing leg or unmatched clone, keys, work or edits
- wt-3@ts-b20115f15dd4-r3: ENOENT: no such file or directory, open '/home/user/results/cells/wt-3@ts-b20115f15dd4-r3/cell.json'; missing leg or unmatched clone, keys, work or edits
- load-50@ts-b20115f15dd4-r1: ENOENT: no such file or directory, open '/home/user/results/cells/load-50@ts-b20115f15dd4-r1/cell.json'; missing leg or unmatched clone, keys, work or edits
- load-50@rust-b20115f15dd4-r1: ENOENT: no such file or directory, open '/home/user/results/cells/load-50@rust-b20115f15dd4-r1/cell.json'; missing leg or unmatched clone, keys, work or edits
- load-50@rust-b20115f15dd4-r2: ENOENT: no such file or directory, open '/home/user/results/cells/load-50@rust-b20115f15dd4-r2/cell.json'; missing leg or unmatched clone, keys, work or edits
- load-50@ts-b20115f15dd4-r2: ENOENT: no such file or directory, open '/home/user/results/cells/load-50@ts-b20115f15dd4-r2/cell.json'; missing leg or unmatched clone, keys, work or edits
- load-50@ts-b20115f15dd4-r3: ENOENT: no such file or directory, open '/home/user/results/cells/load-50@ts-b20115f15dd4-r3/cell.json'; missing leg or unmatched clone, keys, work or edits
- load-50@rust-b20115f15dd4-r3: ENOENT: no such file or directory, open '/home/user/results/cells/load-50@rust-b20115f15dd4-r3/cell.json'; missing leg or unmatched clone, keys, work or edits

## Matched repetitions

| Cell | Metric | ts-b20115f15dd4 | rust-b20115f15dd4 | Δ% |
|---|---|---:|---:|---:|

## Diagnostics (not compared)

