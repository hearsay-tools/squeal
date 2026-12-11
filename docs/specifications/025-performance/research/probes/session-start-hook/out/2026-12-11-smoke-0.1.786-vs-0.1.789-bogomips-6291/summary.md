# Session-start hook probe

0.1.786 vs 0.1.789 · Node v24.22.1 · AMD EPYC · BogoMIPS 6290.54 (family 26 model 2) · 4 vCPU · SHA-256 2038/2022/2024 MiB/s · 1 runs per version and shape, 1 cycles each · 2026-12-11T10:44:25.695Z to 2026-12-11T10:48:49.723Z

Failed hook calls: 0; missing idle GC or failed session end: 0.

## wt-3

| Sample | Version | n | median ms | mean | p25 to p75 | min to max | median per run | Δ median vs 0.1.786 (95% CI) |
|---|---|---:|---:|---:|---|---|---|---|
| A0: cold cache, 1 to 4 s after the idle GC, wt0 (the bench's SessionStart) | 0.1.786 | 1 | 89.3 | 89.3 | 89.3 to 89.3 | 89.3 to 89.3 | 89 |  |
| A0: cold cache, 1 to 4 s after the idle GC, wt0 (the bench's SessionStart) | 0.1.789 | 1 | 97.2 | 97.2 | 97.2 to 97.2 | 97.2 to 97.2 | 97 | 7.9 (7.9 to 7.9) |
| Amax: slowest A of the cycle over all worktrees (the bench's max) | 0.1.786 | 1 | 95.5 | 95.5 | 95.5 to 95.5 | 95.5 to 95.5 | 96 |  |
| Amax: slowest A of the cycle over all worktrees (the bench's max) | 0.1.789 | 1 | 107.6 | 107.6 | 107.6 to 107.6 | 107.6 to 107.6 | 108 | 12.1 (12.1 to 12.1) |
| C: cold cache, idle, before the idle GC | 0.1.786 | 1 | 105.2 | 105.2 | 105.2 to 105.2 | 105.2 to 105.2 | 105 |  |
| C: cold cache, idle, before the idle GC | 0.1.789 | 1 | 98.8 | 98.8 | 98.8 to 98.8 | 98.8 to 98.8 | 99 | -6.4 (-6.4 to -6.4) |
| K: cold cache, about 10 s after the idle GC | 0.1.786 | 1 | 93.2 | 93.2 | 93.2 to 93.2 | 93.2 to 93.2 | 93 |  |
| K: cold cache, about 10 s after the idle GC | 0.1.789 | 1 | 90.2 | 90.2 | 90.2 to 90.2 | 90.2 to 90.2 | 90 | -3.0 (-3.0 to -3.0) |
| W: warm cache, 5 to 7 s after the idle GC | 0.1.786 | 2 | 78.7 | 78.7 | 78.0 to 79.4 | 77.3 to 80.1 | 79 |  |
| W: warm cache, 5 to 7 s after the idle GC | 0.1.789 | 2 | 92.5 | 92.5 | 88.3 to 96.8 | 84.0 to 101.1 | 93 | 13.8 (3.9 to 23.8) |
| E: hook bundle outside Squeal (Node start, bundle load) | 0.1.786 | 1 | 38.9 | 38.9 | 38.9 to 38.9 | 38.9 to 38.9 | 39 |  |
| E: hook bundle outside Squeal (Node start, bundle load) | 0.1.789 | 1 | 30.7 | 30.7 | 30.7 to 30.7 | 30.7 to 30.7 | 31 | -8.3 (-8.3 to -8.3) |
| N: bare node -e 0 through hooks/run | 0.1.786 | 1 | 17.9 | 17.9 | 17.9 to 17.9 | 17.9 to 17.9 | 18 |  |
| N: bare node -e 0 through hooks/run | 0.1.789 | 1 | 17.7 | 17.7 | 17.7 to 17.7 | 17.7 to 17.7 | 18 | -0.2 (-0.2 to -0.2) |

## Daemon lines during the probe

- wt-3@0.1.786-r1: 3 idle GC lines, 0 idle release lines, hook write wait max per minute: 0 to 1 ms
- wt-3@0.1.789-r1: 3 idle GC lines, 3 idle release lines, hook write wait max per minute: 0 to 3 ms
