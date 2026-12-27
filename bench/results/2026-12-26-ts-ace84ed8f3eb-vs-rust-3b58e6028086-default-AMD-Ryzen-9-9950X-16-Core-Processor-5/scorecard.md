# Squeal paired benchmark (squeal-pair/1)

ts-ace84ed8f3eb vs rust-3b58e6028086 · default · Node v26.13.0 · AMD Ryzen 9 9950X 16-Core Processor
Calibration SHA-256 (MiB/s): 2298/2203/2151. Installed: {"p500":{"vitest":"5.0.3","vite":"8.4.0","@vitest/coverage-v8":"5.0.3"}}

**Correctness: FAILED**
failed stress@ts-ace84ed8f3eb exit 1
- stress@ts-ace84ed8f3eb: Error: lost daemon during idle
    at boundary (file:///home/user/bench/paired-sessions.mjs:182:58)
    at async sessions (file:///home/user/bench/paired-sessions.mjs:223:26)
    at async measure (file:///home/user/bench/paired-cell.mjs:139:17)
    at async pairedCell (file:///home/user/bench/paired-cell.mjs:207:5)
    at async file:///home/user/bench/run-cell.mjs:156:3; wrong or late break 3; wrong or late benign 5; wrong or late broad 23; wt0: mismatched edit log; wrong or late break 8; wrong or late break 18; wrong or late broad 23; wt1: mismatched edit log; wrong or late broad 23; wt2: mismatched edit log; wrong or late broad 23; wt3: mismatched edit log; wrong or late benign 2; wrong or late break 3; wrong or late broad 23; wt4: mismatched edit log; wrong or late benign 20; wrong or late broad 23; wt5: mismatched edit log; wrong backend, shape or exit; missing leg or unmatched clone, keys, work or edits

## Matched repetitions

| Cell | Metric | ts-ace84ed8f3eb | rust-3b58e6028086 | Δ% |
|---|---|---:|---:|---:|

## Diagnostics (not compared)

