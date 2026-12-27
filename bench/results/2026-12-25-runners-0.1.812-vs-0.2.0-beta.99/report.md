"not shown": the medians differ by no more than the spread of one side's own runs. "-": fewer than 100 calls, no result, or a `run --all` without a verdict.

## vitest

| | stable, each run | beta, each run | beta against stable |
|---|---|---|---|
| first full pass, files/s | 8.6, 7.7, 8.6 | -, -, - | too few valid runs |
| branch switch, files/s (median of the run's switches) | 7.9, 7.7, 7.9 | 9.0, 8.6, 9.0 | +1.1 (1.15x) |
| PostToolBatch, first call after a branch switch, ms (median of the run's switches) | 179.3, 250.6, 247.3 | 309.2, 316.6, 350.5 | not shown |
| PostToolBatch, idle, p50 ms | 101.4, 102.6, 102.6 | 29.2, 29.7, 28.0 | -73.4 (0.28x) |
| PostToolBatch, idle, p95 ms | 123.4, 131.6, 119.7 | 39.2, 41.8, 37.6 | -84.2 (0.32x) |
| PostToolBatch, idle, longest ms | 175.8, 226.6, 194.6 | 46.5, 432.0, 60.1 | not shown |
| PostToolBatch, tests run, p50 ms | 134.9, 134.1, 135.1 | 29.5, 32.1, 29.9 | -105.0 (0.22x) |
| PostToolBatch, tests run, p95 ms | 173.5, 174.5, 188.6 | 37.2, 46.5, 40.4 | -134.1 (0.23x) |
| PostToolBatch, tests run, longest ms | 231.7, 266.2, 623.9 | 42.5, 56.4, 50.1 | not shown |
| PreToolUse, idle, p50 ms | 78.1, 75.8, 73.1 | 26.7, 26.8, 25.5 | -49.1 (0.35x) |
| PreToolUse, idle, p95 ms | 94.7, 92.8, 90.9 | 34.8, 37.8, 35.6 | -57.2 (0.38x) |
| PreToolUse, idle, longest ms | 191.7, 113.0, 99.4 | 39.4, 42.1, 45.4 | not shown |
| PreToolUse, tests run, p50 ms | 79.7, 77.1, 80.9 | 26.5, 29.1, 26.7 | -53.0 (0.34x) |
| PreToolUse, tests run, p95 ms | 104.0, 99.4, 135.6 | 33.7, 40.0, 33.5 | -70.3 (0.32x) |
| PreToolUse, tests run, longest ms | 108.4, 119.1, 319.0 | 39.6, 51.9, 37.1 | not shown |

## mixed

| | stable, each run | beta, each run | beta against stable |
|---|---|---|---|
| first full pass, files/s | 9.8, 9.9, 8.0 | -, -, - | too few valid runs |
| branch switch, files/s (median of the run's switches) | 5.1, 5.3, 5.1 | 4.1, 3.8, 4.0 | -1.1 (0.79x) |
| PostToolBatch, first call after a branch switch, ms (median of the run's switches) | 236.4, 188.0, 236.2 | 691.4, 695.0, 666.2 | +455.2 (2.93x) |
| PostToolBatch, idle, p50 ms | 103.1, 98.9, 114.6 | 30.3, 28.2, 28.3 | -74.8 (0.27x) |
| PostToolBatch, idle, p95 ms | 125.2, 119.9, 137.6 | 39.6, 38.5, 38.3 | -86.7 (0.31x) |
| PostToolBatch, idle, longest ms | 133.9, 134.6, 352.9 | 47.4, 46.7, 41.0 | not shown |
| PostToolBatch, tests run, p50 ms | 123.9, 108.7, 123.8 | 33.9, 29.6, 30.2 | -93.6 (0.24x) |
| PostToolBatch, tests run, p95 ms | 150.9, 137.6, 176.9 | 47.7, 42.7, 40.2 | -108.2 (0.28x) |
| PostToolBatch, tests run, longest ms | 388.5, 178.6, 234.7 | 179.6, 52.8, 90.1 | not shown |
| PreToolUse, idle, p50 ms | 78.6, 76.0, 83.0 | 26.1, 25.5, 25.8 | -52.8 (0.33x) |
| PreToolUse, idle, p95 ms | 95.0, 94.3, 99.4 | 36.2, 32.5, 36.7 | -58.8 (0.38x) |
| PreToolUse, idle, longest ms | 103.5, 102.5, 114.1 | 42.4, 38.4, 39.7 | -63.8 (0.38x) |
| PreToolUse, tests run, p50 ms | 81.8, 73.9, 82.6 | 30.1, 25.3, 27.3 | -54.5 (0.33x) |
| PreToolUse, tests run, p95 ms | 97.6, 92.2, 101.8 | 41.2, 33.3, 35.8 | -61.8 (0.37x) |
| PreToolUse, tests run, longest ms | 144.1, 103.7, 128.2 | 50.8, 51.3, 38.5 | -77.4 (0.40x) |

## jest

| | stable, each run | beta, each run | beta against stable |
|---|---|---|---|
| first full pass, files/s | 5.2, 7.5, 7.0 | -, -, - | too few valid runs |
| branch switch, files/s (median of the run's switches) | 6.1, 8.0, 7.8 | 3.9, 5.3, 4.5 | -3.3 (0.57x) |
| PostToolBatch, first call after a branch switch, ms (median of the run's switches) | 198.7, 216.1, 204.3 | 211.6, 216.1, 226.7 | not shown |
| PostToolBatch, idle, p50 ms | 100.4, 62.5, 72.0 | 25.9, 13.4, 13.9 | -58.1 (0.19x) |
| PostToolBatch, idle, p95 ms | 151.5, 84.6, 112.7 | 48.3, 18.6, 21.0 | -91.7 (0.19x) |
| PostToolBatch, idle, longest ms | 236.5, 97.2, 146.4 | 72.8, 21.2, 24.3 | not shown |
| PostToolBatch, tests run, p50 ms | 121.8, 115.8, 107.4 | 32.9, 16.6, 28.4 | -87.4 (0.25x) |
| PostToolBatch, tests run, p95 ms | 175.0, 162.6, 178.1 | 61.0, 21.8, 45.3 | -129.7 (0.26x) |
| PostToolBatch, tests run, longest ms | 214.1, 196.5, 219.8 | 68.7, 25.6, 62.7 | -151.4 (0.29x) |
| PreToolUse, idle, p50 ms | 70.8, 41.3, 51.5 | 22.6, 12.1, 12.8 | -38.7 (0.25x) |
| PreToolUse, idle, p95 ms | 107.5, 61.8, 76.6 | 42.3, 16.1, 19.0 | -57.6 (0.25x) |
| PreToolUse, idle, longest ms | 139.5, 75.9, 89.4 | 68.0, 19.6, 22.7 | -66.7 (0.25x) |
| PreToolUse, tests run, p50 ms | 72.7, 68.4, 65.0 | 30.5, 14.2, 23.9 | -44.5 (0.35x) |
| PreToolUse, tests run, p95 ms | 117.1, 108.2, 98.8 | 60.4, 21.4, 41.0 | -67.2 (0.38x) |
| PreToolUse, tests run, longest ms | 161.8, 161.7, 127.8 | 77.9, 25.5, 60.4 | -101.3 (0.37x) |

## node-test

| | stable, each run | beta, each run | beta against stable |
|---|---|---|---|
| first full pass, files/s | 9.6, 10.6, 9.4 | 3.9, 4.4, 3.5 | -5.7 (0.41x) |
| branch switch, files/s (median of the run's switches) | 11.1, 10.8, 7.9 | 14.6, 15.6, 12.7 | +3.8 (1.35x) |
| PostToolBatch, first call after a branch switch, ms (median of the run's switches) | 185.7, 230.0, 207.8 | 201.9, 175.9, 221.0 | not shown |
| PostToolBatch, idle, p50 ms | 86.2, 76.3, 97.6 | 17.4, 29.2, 22.2 | -64.0 (0.26x) |
| PostToolBatch, idle, p95 ms | 121.0, 102.5, 151.8 | 23.1, 47.7, 36.0 | -85.0 (0.30x) |
| PostToolBatch, idle, longest ms | 160.7, 119.6, 182.2 | 28.6, 64.7, 55.1 | -105.6 (0.34x) |
| PostToolBatch, tests run, p50 ms | 130.9, 118.6, 139.2 | 18.1, 34.6, 23.1 | -107.8 (0.18x) |
| PostToolBatch, tests run, p95 ms | 184.1, 160.5, 201.4 | 23.4, 66.7, 31.4 | -152.7 (0.17x) |
| PostToolBatch, tests run, longest ms | 335.4, 309.6, 291.2 | 27.1, 87.0, 40.1 | -269.5 (0.13x) |
| PreToolUse, idle, p50 ms | 60.5, 56.3, 72.9 | 15.5, 24.5, 19.8 | -40.7 (0.33x) |
| PreToolUse, idle, p95 ms | 79.3, 72.1, 113.1 | 20.4, 39.9, 33.1 | -46.2 (0.42x) |
| PreToolUse, idle, longest ms | 113.7, 94.7, 135.7 | 23.2, 49.3, 39.4 | -74.3 (0.35x) |
| PreToolUse, tests run, p50 ms | 78.6, 72.6, 77.7 | 15.6, 28.6, 18.9 | -58.8 (0.24x) |
| PreToolUse, tests run, p95 ms | 117.5, 101.0, 113.5 | 18.8, 58.3, 26.6 | -86.9 (0.23x) |
| PreToolUse, tests run, longest ms | 142.9, 119.1, 181.1 | 20.2, 63.7, 36.9 | -106.0 (0.26x) |

## pytest

| | stable, each run | beta, each run | beta against stable |
|---|---|---|---|
| first full pass, files/s | 19.3, 19.1, 14.6 | 2.4, 2.9, 2.5 | -16.6 (0.13x) |
| branch switch, files/s (median of the run's switches) | 18.4, 18.7, 17.4 | 2.0, 2.1, 1.9 | -16.4 (0.11x) |
| PostToolBatch, first call after a branch switch, ms (median of the run's switches) | 158.1, 152.2, 250.0 | 576.9, 541.6, 592.4 | +418.8 (3.65x) |
| PostToolBatch, idle, p50 ms | 74.3, 75.7, 109.7 | 25.4, 18.6, 18.5 | -57.1 (0.25x) |
| PostToolBatch, idle, p95 ms | 90.0, 102.4, 143.9 | 41.5, 30.0, 31.6 | -70.8 (0.31x) |
| PostToolBatch, idle, longest ms | 97.7, 126.3, 191.6 | 64.8, 43.6, 45.7 | not shown |
| PostToolBatch, tests run, p50 ms | 118.1, 119.0, 119.0 | 25.7, 19.1, 19.9 | -99.1 (0.17x) |
| PostToolBatch, tests run, p95 ms | 171.8, 169.0, 175.6 | 40.9, 25.8, 29.8 | -142.0 (0.17x) |
| PostToolBatch, tests run, longest ms | 250.7, 216.0, 229.1 | 55.3, 38.7, 48.4 | -180.7 (0.21x) |
| PreToolUse, idle, p50 ms | 55.9, 56.5, 78.4 | 21.4, 16.1, 16.6 | -39.9 (0.29x) |
| PreToolUse, idle, p95 ms | 66.2, 75.6, 109.0 | 33.5, 29.5, 26.9 | -46.1 (0.39x) |
| PreToolUse, idle, longest ms | 79.3, 87.0, 152.9 | 41.9, 39.8, 45.0 | not shown |
| PreToolUse, tests run, p50 ms | 70.5, 67.0, 67.8 | 21.6, 16.7, 17.7 | -50.1 (0.26x) |
| PreToolUse, tests run, p95 ms | 118.0, 96.6, 122.1 | 41.9, 23.8, 24.1 | -93.9 (0.20x) |
| PreToolUse, tests run, longest ms | 169.3, 146.5, 163.7 | 53.0, 24.9, 29.5 | -134.2 (0.18x) |

## mixed against vitest, stable

| | vitest, each run | mixed, each run | mixed against vitest |
|---|---|---|---|
| first full pass, files/s | 8.6, 7.7, 8.6 | 9.8, 9.9, 8.0 | not shown |
| branch switch, files/s (median of the run's switches) | 7.9, 7.7, 7.9 | 5.1, 5.3, 5.1 | -2.8 (0.65x) |
| PostToolBatch, first call after a branch switch, ms (median of the run's switches) | 179.3, 250.6, 247.3 | 236.4, 188.0, 236.2 | not shown |
| PostToolBatch, idle, p50 ms | 101.4, 102.6, 102.6 | 103.1, 98.9, 114.6 | not shown |
| PostToolBatch, idle, p95 ms | 123.4, 131.6, 119.7 | 125.2, 119.9, 137.6 | not shown |
| PostToolBatch, idle, longest ms | 175.8, 226.6, 194.6 | 133.9, 134.6, 352.9 | not shown |
| PostToolBatch, tests run, p50 ms | 134.9, 134.1, 135.1 | 123.9, 108.7, 123.8 | not shown |
| PostToolBatch, tests run, p95 ms | 173.5, 174.5, 188.6 | 150.9, 137.6, 176.9 | not shown |
| PostToolBatch, tests run, longest ms | 231.7, 266.2, 623.9 | 388.5, 178.6, 234.7 | not shown |
| PreToolUse, idle, p50 ms | 78.1, 75.8, 73.1 | 78.6, 76.0, 83.0 | not shown |
| PreToolUse, idle, p95 ms | 94.7, 92.8, 90.9 | 95.0, 94.3, 99.4 | not shown |
| PreToolUse, idle, longest ms | 191.7, 113.0, 99.4 | 103.5, 102.5, 114.1 | not shown |
| PreToolUse, tests run, p50 ms | 79.7, 77.1, 80.9 | 81.8, 73.9, 82.6 | not shown |
| PreToolUse, tests run, p95 ms | 104.0, 99.4, 135.6 | 97.6, 92.2, 101.8 | not shown |
| PreToolUse, tests run, longest ms | 108.4, 119.1, 319.0 | 144.1, 103.7, 128.2 | not shown |

## mixed against vitest, beta

| | vitest, each run | mixed, each run | mixed against vitest |
|---|---|---|---|
| first full pass, files/s | -, -, - | -, -, - | too few valid runs |
| branch switch, files/s (median of the run's switches) | 9.0, 8.6, 9.0 | 4.1, 3.8, 4.0 | -5.0 (0.45x) |
| PostToolBatch, first call after a branch switch, ms (median of the run's switches) | 309.2, 316.6, 350.5 | 691.4, 695.0, 666.2 | +374.8 (2.18x) |
| PostToolBatch, idle, p50 ms | 29.2, 29.7, 28.0 | 30.3, 28.2, 28.3 | not shown |
| PostToolBatch, idle, p95 ms | 39.2, 41.8, 37.6 | 39.6, 38.5, 38.3 | not shown |
| PostToolBatch, idle, longest ms | 46.5, 432.0, 60.1 | 47.4, 46.7, 41.0 | not shown |
| PostToolBatch, tests run, p50 ms | 29.5, 32.1, 29.9 | 33.9, 29.6, 30.2 | not shown |
| PostToolBatch, tests run, p95 ms | 37.2, 46.5, 40.4 | 47.7, 42.7, 40.2 | not shown |
| PostToolBatch, tests run, longest ms | 42.5, 56.4, 50.1 | 179.6, 52.8, 90.1 | not shown |
| PreToolUse, idle, p50 ms | 26.7, 26.8, 25.5 | 26.1, 25.5, 25.8 | not shown |
| PreToolUse, idle, p95 ms | 34.8, 37.8, 35.6 | 36.2, 32.5, 36.7 | not shown |
| PreToolUse, idle, longest ms | 39.4, 42.1, 45.4 | 42.4, 38.4, 39.7 | not shown |
| PreToolUse, tests run, p50 ms | 26.5, 29.1, 26.7 | 30.1, 25.3, 27.3 | not shown |
| PreToolUse, tests run, p95 ms | 33.7, 40.0, 33.5 | 41.2, 33.3, 35.8 | not shown |
| PreToolUse, tests run, longest ms | 39.6, 51.9, 37.1 | 50.8, 51.3, 38.5 | not shown |

- vitest-beta-r1: no rate for "first full pass": `run --all` exited 3 after 11.2 s, has no verdict: checkpoint ended abandoned; every file passed after 11.2 s
- vitest-beta-r2: no rate for "first full pass": `run --all` exited 3 after 12.1 s, has no verdict: checkpoint ended abandoned; every file passed after 12.1 s
- vitest-beta-r3: no rate for "first full pass": `run --all` exited 3 after 12.1 s, has no verdict: checkpoint ended abandoned; every file passed after 12.1 s
- mixed-beta-r1: no rate for "first full pass": `run --all` exited 3 after 6.4 s, has no verdict: checkpoint ended abandoned; every file passed after 25.9 s
- mixed-beta-r2: no rate for "first full pass": `run --all` exited 3 after 6.4 s, has no verdict: checkpoint ended abandoned; every file passed after 26.6 s
- mixed-beta-r3: no rate for "first full pass": `run --all` exited 3 after 6.2 s, has no verdict: checkpoint ended abandoned; every file passed after 25.1 s
- jest-beta-r1: no rate for "first full pass": `run --all` exited 3 after 3.0 s, has no verdict: checkpoint ended abandoned; every file passed after 36.6 s
- jest-beta-r2: no rate for "first full pass": `run --all` exited 3 after 3.1 s, has no verdict: checkpoint ended abandoned; every file passed after 30.5 s
- jest-beta-r3: no rate for "first full pass": `run --all` exited 3 after 2.3 s, has no verdict: checkpoint ended abandoned; every file passed after 28.0 s

**INCOMPLETE: at least one run has no full result or no verdict.**

The branch switches here are timed from after the `git checkout`, which took 7 to 17 ms on both sides (measured in the review). Later runs start before it.
