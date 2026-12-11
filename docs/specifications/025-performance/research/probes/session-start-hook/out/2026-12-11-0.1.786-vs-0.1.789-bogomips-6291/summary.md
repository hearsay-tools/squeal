# Session-start hook probe

0.1.786 vs 0.1.789 · Node v24.22.1 · AMD EPYC · BogoMIPS 6290.54 (family 26 model 2) · 4 vCPU · SHA-256 1997/2047/2053 MiB/s · 3 runs per version and shape, 6 cycles each · 2026-12-11T10:51:07.291Z to 2026-12-11T12:40:31.760Z

Failed hook calls: 0; missing idle GC or failed session end: 0.

## size-l

| Sample | Version | n | median ms | mean | p25 to p75 | min to max | median per run | Δ median vs 0.1.786 (95% CI) |
|---|---|---:|---:|---:|---|---|---|---|
| A0: cold cache, 1 to 4 s after the idle GC, wt0 (the bench's SessionStart) | 0.1.786 | 18 | 202.2 | 207.3 | 188.8 to 218.2 | 167.2 to 276.8 | 219, 197, 189 |  |
| A0: cold cache, 1 to 4 s after the idle GC, wt0 (the bench's SessionStart) | 0.1.789 | 18 | 198.4 | 202.6 | 188.3 to 220.2 | 175.9 to 235.8 | 200, 202, 188 | -3.9 (-20.1 to 18.3) |
| Amax: slowest A of the cycle over all worktrees (the bench's max) | 0.1.786 | 18 | 202.2 | 207.3 | 188.8 to 218.2 | 167.2 to 276.8 | 219, 197, 189 |  |
| Amax: slowest A of the cycle over all worktrees (the bench's max) | 0.1.789 | 18 | 198.4 | 202.6 | 188.3 to 220.2 | 175.9 to 235.8 | 200, 202, 188 | -3.9 (-20.1 to 18.3) |
| C: cold cache, idle, before the idle GC | 0.1.786 | 18 | 198.3 | 201.1 | 186.8 to 203.7 | 162.9 to 257.8 | 212, 198, 184 |  |
| C: cold cache, idle, before the idle GC | 0.1.789 | 18 | 195.6 | 202.8 | 189.5 to 220.1 | 159.9 to 240.9 | 213, 206, 191 | -2.6 (-11.3 to 22.3) |
| K: cold cache, about 10 s after the idle GC | 0.1.786 | 18 | 183.8 | 186.7 | 170.4 to 197.4 | 161.5 to 241.7 | 200, 183, 170 |  |
| K: cold cache, about 10 s after the idle GC | 0.1.789 | 18 | 188.1 | 196.4 | 172.3 to 216.6 | 163.7 to 243.1 | 203, 202, 174 | 4.3 (-10.6 to 34.3) |
| W: warm cache, 5 to 7 s after the idle GC | 0.1.786 | 36 | 177.6 | 184.5 | 167.6 to 198.3 | 144.6 to 261.1 | 202, 170, 172 |  |
| W: warm cache, 5 to 7 s after the idle GC | 0.1.789 | 36 | 190.2 | 187.7 | 167.6 to 202.8 | 147.8 to 251.5 | 203, 191, 166 | 12.6 (-7.2 to 24.2) |
| E: hook bundle outside Squeal (Node start, bundle load) | 0.1.786 | 18 | 30.6 | 31.7 | 29.4 to 32.4 | 27.6 to 47.9 | 32, 30, 29 |  |
| E: hook bundle outside Squeal (Node start, bundle load) | 0.1.789 | 18 | 32.8 | 34.4 | 30.6 to 34.7 | 28.7 to 52.1 | 34, 32, 31 | 2.2 (-0.4 to 4.8) |
| N: bare node -e 0 through hooks/run | 0.1.786 | 18 | 17.1 | 17.5 | 16.3 to 17.9 | 14.3 to 22.5 | 17, 18, 16 |  |
| N: bare node -e 0 through hooks/run | 0.1.789 | 18 | 18.2 | 18.5 | 17.1 to 19.7 | 15.1 to 23.7 | 19, 18, 18 | 1.1 (0.1 to 2.6) |

## wt-3

| Sample | Version | n | median ms | mean | p25 to p75 | min to max | median per run | Δ median vs 0.1.786 (95% CI) |
|---|---|---:|---:|---:|---|---|---|---|
| A0: cold cache, 1 to 4 s after the idle GC, wt0 (the bench's SessionStart) | 0.1.786 | 18 | 95.8 | 98.5 | 91.4 to 100.5 | 84.0 to 128.2 | 96, 96, 96 |  |
| A0: cold cache, 1 to 4 s after the idle GC, wt0 (the bench's SessionStart) | 0.1.789 | 18 | 97.4 | 99.1 | 94.1 to 103.1 | 86.5 to 124.9 | 101, 94, 96 | 1.5 (-4.2 to 7.1) |
| Amax: slowest A of the cycle over all worktrees (the bench's max) | 0.1.786 | 18 | 98.8 | 100.0 | 92.8 to 100.7 | 84.6 to 128.2 | 96, 99, 99 |  |
| Amax: slowest A of the cycle over all worktrees (the bench's max) | 0.1.789 | 18 | 97.4 | 99.2 | 94.4 to 103.1 | 86.5 to 124.9 | 101, 95, 96 | -1.4 (-5.0 to 5.2) |
| C: cold cache, idle, before the idle GC | 0.1.786 | 18 | 94.9 | 98.6 | 90.8 to 101.7 | 84.4 to 145.0 | 94, 98, 93 |  |
| C: cold cache, idle, before the idle GC | 0.1.789 | 18 | 96.1 | 96.8 | 90.6 to 99.8 | 86.7 to 110.2 | 97, 96, 97 | 1.1 (-5.7 to 6.7) |
| K: cold cache, about 10 s after the idle GC | 0.1.786 | 18 | 97.4 | 96.8 | 92.4 to 100.9 | 86.7 to 107.0 | 99, 95, 98 |  |
| K: cold cache, about 10 s after the idle GC | 0.1.789 | 18 | 90.7 | 91.5 | 86.7 to 94.7 | 82.0 to 102.4 | 92, 88, 93 | -6.8 (-11.4 to -0.0) |
| W: warm cache, 5 to 7 s after the idle GC | 0.1.786 | 36 | 86.9 | 89.1 | 83.0 to 93.0 | 77.4 to 113.0 | 87, 84, 92 |  |
| W: warm cache, 5 to 7 s after the idle GC | 0.1.789 | 36 | 84.5 | 85.0 | 80.5 to 87.8 | 73.5 to 106.6 | 82, 86, 85 | -2.4 (-7.9 to 0.1) |
| E: hook bundle outside Squeal (Node start, bundle load) | 0.1.786 | 18 | 31.7 | 32.9 | 29.9 to 32.4 | 29.0 to 45.2 | 32, 30, 32 |  |
| E: hook bundle outside Squeal (Node start, bundle load) | 0.1.789 | 18 | 29.6 | 29.8 | 28.4 to 30.6 | 27.2 to 33.5 | 30, 30, 29 | -2.0 (-3.3 to -0.3) |
| N: bare node -e 0 through hooks/run | 0.1.786 | 18 | 17.2 | 18.3 | 16.7 to 19.4 | 15.6 to 25.3 | 17, 18, 17 |  |
| N: bare node -e 0 through hooks/run | 0.1.789 | 18 | 16.3 | 16.4 | 15.8 to 17.3 | 14.5 to 18.5 | 16, 16, 18 | -0.9 (-2.9 to -0.1) |

## Daemon lines during the probe

- size-l@0.1.786-r1: 6 idle GC lines, 0 idle release lines, hook write wait max per minute: 1 to 2 ms
- size-l@0.1.786-r2: 6 idle GC lines, 0 idle release lines, hook write wait max per minute: 0 to 1 ms
- size-l@0.1.786-r3: 6 idle GC lines, 0 idle release lines, hook write wait max per minute: 0 to 3 ms
- size-l@0.1.789-r1: 6 idle GC lines, 6 idle release lines, hook write wait max per minute: 1 to 3 ms
- size-l@0.1.789-r2: 6 idle GC lines, 6 idle release lines, hook write wait max per minute: 1 to 1 ms
- size-l@0.1.789-r3: 6 idle GC lines, 6 idle release lines, hook write wait max per minute: 0 to 1 ms
- wt-3@0.1.786-r1: 18 idle GC lines, 0 idle release lines, hook write wait max per minute: 0 to 1 ms
- wt-3@0.1.786-r2: 18 idle GC lines, 0 idle release lines, hook write wait max per minute: 0 to 4 ms
- wt-3@0.1.786-r3: 18 idle GC lines, 0 idle release lines, hook write wait max per minute: 0 to 1 ms
- wt-3@0.1.789-r1: 18 idle GC lines, 18 idle release lines, hook write wait max per minute: 0 to 3 ms
- wt-3@0.1.789-r2: 18 idle GC lines, 18 idle release lines, hook write wait max per minute: 0 to 1 ms
- wt-3@0.1.789-r3: 18 idle GC lines, 18 idle release lines, hook write wait max per minute: 0 to 7 ms
