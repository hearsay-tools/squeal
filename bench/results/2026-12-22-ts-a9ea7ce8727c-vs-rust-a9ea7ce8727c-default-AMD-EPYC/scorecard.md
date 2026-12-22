# Squeal paired benchmark (squeal-pair/1)

ts-a9ea7ce8727c vs rust-a9ea7ce8727c · default · Node v26.13.0 · AMD EPYC
Calibration SHA-256 (MiB/s): 1987/2158/2202. Installed: {"p2000":{"vitest":"5.0.3","vite":"8.4.0","@vitest/coverage-v8":"5.0.3"},"p500":{"vitest":"5.0.3","vite":"8.4.0","@vitest/coverage-v8":"5.0.3"}}

**Correctness: FAILED**
failed size-l@ts-a9ea7ce8727c-r1 exit 1
- size-l@ts-a9ea7ce8727c-r1: wt0: wrong or late broad 23; stale or missing result 3be4fb8a00e23081/m10 revision 19; Error: stale or missing result 3be4fb8a00e23081/m10 revision 19
    at testProof (file:///home/user/bench/evidence.mjs:155:13)
    at file:///home/user/bench/evidence.mjs:96:44
    at read (file:///home/user/bench/evidence.mjs:17:12)
    at evidence (file:///home/user/bench/evidence.mjs:96:17)
    at file:///home/user/bench/paired-start.mjs:97:19
    at Array.map (<anonymous>)
    at verified (file:///home/user/bench/paired-start.mjs:96:16)
    at offlineImpact (file:///home/user/bench/paired-cell.mjs:90:16)
    at measure (file:///home/user/bench/paired-cell.mjs:164:9)
    at async pairedCell (file:///home/user/bench/paired-cell.mjs:198:5); wrong or late broad 23; wrong backend, shape or exit; missing leg or unmatched clone, keys, work or edits
- size-l@rust-a9ea7ce8727c-r1: ENOENT: no such file or directory, open '/home/user/results/cells/size-l@rust-a9ea7ce8727c-r1/cell.json'; missing leg or unmatched clone, keys, work or edits
- size-l@rust-a9ea7ce8727c-r2: ENOENT: no such file or directory, open '/home/user/results/cells/size-l@rust-a9ea7ce8727c-r2/cell.json'; missing leg or unmatched clone, keys, work or edits
- size-l@ts-a9ea7ce8727c-r2: ENOENT: no such file or directory, open '/home/user/results/cells/size-l@ts-a9ea7ce8727c-r2/cell.json'; missing leg or unmatched clone, keys, work or edits
- size-l@ts-a9ea7ce8727c-r3: ENOENT: no such file or directory, open '/home/user/results/cells/size-l@ts-a9ea7ce8727c-r3/cell.json'; missing leg or unmatched clone, keys, work or edits
- size-l@rust-a9ea7ce8727c-r3: ENOENT: no such file or directory, open '/home/user/results/cells/size-l@rust-a9ea7ce8727c-r3/cell.json'; missing leg or unmatched clone, keys, work or edits
- wt-3@rust-a9ea7ce8727c-r1: ENOENT: no such file or directory, open '/home/user/results/cells/wt-3@rust-a9ea7ce8727c-r1/cell.json'; missing leg or unmatched clone, keys, work or edits
- wt-3@ts-a9ea7ce8727c-r1: ENOENT: no such file or directory, open '/home/user/results/cells/wt-3@ts-a9ea7ce8727c-r1/cell.json'; missing leg or unmatched clone, keys, work or edits
- wt-3@ts-a9ea7ce8727c-r2: ENOENT: no such file or directory, open '/home/user/results/cells/wt-3@ts-a9ea7ce8727c-r2/cell.json'; missing leg or unmatched clone, keys, work or edits
- wt-3@rust-a9ea7ce8727c-r2: ENOENT: no such file or directory, open '/home/user/results/cells/wt-3@rust-a9ea7ce8727c-r2/cell.json'; missing leg or unmatched clone, keys, work or edits
- wt-3@rust-a9ea7ce8727c-r3: ENOENT: no such file or directory, open '/home/user/results/cells/wt-3@rust-a9ea7ce8727c-r3/cell.json'; missing leg or unmatched clone, keys, work or edits
- wt-3@ts-a9ea7ce8727c-r3: ENOENT: no such file or directory, open '/home/user/results/cells/wt-3@ts-a9ea7ce8727c-r3/cell.json'; missing leg or unmatched clone, keys, work or edits
- load-50@ts-a9ea7ce8727c-r1: ENOENT: no such file or directory, open '/home/user/results/cells/load-50@ts-a9ea7ce8727c-r1/cell.json'; missing leg or unmatched clone, keys, work or edits
- load-50@rust-a9ea7ce8727c-r1: ENOENT: no such file or directory, open '/home/user/results/cells/load-50@rust-a9ea7ce8727c-r1/cell.json'; missing leg or unmatched clone, keys, work or edits
- load-50@rust-a9ea7ce8727c-r2: ENOENT: no such file or directory, open '/home/user/results/cells/load-50@rust-a9ea7ce8727c-r2/cell.json'; missing leg or unmatched clone, keys, work or edits
- load-50@ts-a9ea7ce8727c-r2: ENOENT: no such file or directory, open '/home/user/results/cells/load-50@ts-a9ea7ce8727c-r2/cell.json'; missing leg or unmatched clone, keys, work or edits
- load-50@ts-a9ea7ce8727c-r3: ENOENT: no such file or directory, open '/home/user/results/cells/load-50@ts-a9ea7ce8727c-r3/cell.json'; missing leg or unmatched clone, keys, work or edits
- load-50@rust-a9ea7ce8727c-r3: ENOENT: no such file or directory, open '/home/user/results/cells/load-50@rust-a9ea7ce8727c-r3/cell.json'; missing leg or unmatched clone, keys, work or edits

## Matched repetitions

| Cell | Metric | ts-a9ea7ce8727c | rust-a9ea7ce8727c | Δ% |
|---|---|---:|---:|---:|

## Diagnostics (not compared)

