# Squeal paired benchmark (squeal-pair/1)

ts-19528162af80 vs rust-19528162af80 · default · Node v26.13.0 · AMD EPYC
Calibration SHA-256 (MiB/s): 1779/1790/1809. Installed: {"p500":{"vitest":"5.0.3","vite":"8.4.0","@vitest/coverage-v8":"5.0.3"}}

**Correctness: FAILED**

Added by hand: stable's leg of `stress` alone. The edit that reaches every test had no verdict after 300 s in any worktree. The harness also ended the leg because stable stops a worktree's daemon when its last session ends. See [INCOMPLETE.md](INCOMPLETE.md).
failed stress@ts-19528162af80 exit 1
- stress@ts-19528162af80: Error: lost daemon during idle
    at boundary (file:///home/user/bench/paired-sessions.mjs:182:58)
    at async sessions (file:///home/user/bench/paired-sessions.mjs:223:26)
    at async measure (file:///home/user/bench/paired-cell.mjs:139:17)
    at async pairedCell (file:///home/user/bench/paired-cell.mjs:207:5)
    at async file:///home/user/bench/run-cell.mjs:156:3; wrong or late broad 23; wt0: mismatched edit log; wrong or late break 8; wrong or late break 18; wrong or late broad 23; wt1: mismatched edit log; wrong or late broad 23; wt2: mismatched edit log; wrong or late broad 23; wt3: mismatched edit log; wrong or late break 3; wrong or late broad 23; wt4: mismatched edit log; wrong or late broad 23; wt5: mismatched edit log; wrong backend, shape or exit; missing leg or unmatched clone, keys, work or edits
- stress@rust-19528162af80: ENOENT: no such file or directory, open '/home/user/results/cells/stress@rust-19528162af80/cell.json'; missing leg or unmatched clone, keys, work or edits

## Matched repetitions

| Cell | Metric | ts-19528162af80 | rust-19528162af80 | Δ% |
|---|---|---:|---:|---:|

## Diagnostics (not compared)

