"not shown": the medians differ by no more than the spread of one side's own runs. "-": fewer than 100 calls, no result, or a `run --all` without a verdict.

## vitest

| | stable, each run | beta, each run | beta against stable |
|---|---|---|---|
| first full pass, files/s | 16.1, 19.2, 19.1 | -, -, - | too few valid runs |
| branch switch, files/s (median of the run's switches) | 12.3, 21.0, 21.0 | 23.4, 23.2, 22.8 | not shown |
| PostToolBatch, first call after a branch switch, ms (median of the run's switches) | 94.0, 113.2, 115.8 | 135.0, 138.1, 136.4 | +23.2 (1.20x) |
| PostToolBatch, idle, p50 ms | 43.2, 43.0, 41.8 | 10.3, 10.2, 9.6 | -32.8 (0.24x) |
| PostToolBatch, idle, p95 ms | 67.5, 47.6, 47.4 | 12.2, 14.7, 11.8 | -35.4 (0.26x) |
| PostToolBatch, idle, longest ms | 90.7, 81.0, 60.9 | 22.9, 27.5, 28.9 | -53.5 (0.34x) |
| PostToolBatch, tests run, p50 ms | 58.0, 58.3, 57.7 | 13.1, 13.2, 13.4 | -44.8 (0.23x) |
| PostToolBatch, tests run, p95 ms | 66.1, 68.3, 68.1 | 17.5, 17.7, 18.2 | -50.4 (0.26x) |
| PostToolBatch, tests run, longest ms | 78.9, 74.2, 73.6 | 25.2, 23.4, 23.3 | -50.8 (0.32x) |
| PreToolUse, idle, p50 ms | 31.9, 31.8, 31.5 | 9.2, 9.1, 8.4 | -22.7 (0.29x) |
| PreToolUse, idle, p95 ms | 46.0, 38.1, 38.6 | 10.5, 15.4, 9.8 | -28.1 (0.27x) |
| PreToolUse, idle, longest ms | 67.7, 57.6, 63.2 | 19.2, 24.6, 21.5 | -41.7 (0.34x) |
| PreToolUse, tests run, p50 ms | 36.2, 35.4, 35.6 | 11.0, 11.0, 10.9 | -24.6 (0.31x) |
| PreToolUse, tests run, p95 ms | 42.1, 43.4, 41.6 | 14.4, 14.4, 13.9 | -27.7 (0.34x) |
| PreToolUse, tests run, longest ms | 47.5, 62.6, 58.6 | 18.8, 16.2, 17.0 | -41.6 (0.29x) |

## mixed

| | stable, each run | beta, each run | beta against stable |
|---|---|---|---|
| first full pass, files/s | 19.9, 16.9, 16.7 | -, -, - | too few valid runs |
| branch switch, files/s (median of the run's switches) | 12.2, 12.3, 12.2 | 19.7, 20.1, 19.7 | +7.5 (1.61x) |
| PostToolBatch, first call after a branch switch, ms (median of the run's switches) | 131.4, 116.2, 114.6 | 323.5, 293.1, 293.7 | +177.5 (2.53x) |
| PostToolBatch, idle, p50 ms | 46.8, 42.8, 43.8 | 10.6, 10.1, 10.5 | -33.3 (0.24x) |
| PostToolBatch, idle, p95 ms | 52.7, 49.3, 71.5 | 26.7, 12.7, 26.3 | -26.4 (0.50x) |
| PostToolBatch, idle, longest ms | 76.9, 80.1, 95.0 | 30.1, 21.6, 28.3 | -51.8 (0.35x) |
| PostToolBatch, tests run, p50 ms | 51.7, 51.5, 51.5 | 11.5, 11.4, 11.4 | -40.1 (0.22x) |
| PostToolBatch, tests run, p95 ms | 57.3, 59.5, 59.7 | 15.1, 16.4, 19.4 | -43.1 (0.28x) |
| PostToolBatch, tests run, longest ms | 66.7, 71.7, 85.2 | 19.4, 19.2, 26.2 | -52.3 (0.27x) |
| PreToolUse, idle, p50 ms | 33.5, 31.8, 32.6 | 9.3, 8.8, 9.2 | -23.4 (0.28x) |
| PreToolUse, idle, p95 ms | 36.9, 35.2, 54.4 | 23.7, 9.8, 22.0 | not shown |
| PreToolUse, idle, longest ms | 67.9, 45.1, 70.3 | 26.3, 14.8, 24.7 | -43.2 (0.36x) |
| PreToolUse, tests run, p50 ms | 33.8, 34.3, 34.4 | 9.7, 9.6, 9.6 | -24.7 (0.28x) |
| PreToolUse, tests run, p95 ms | 37.9, 39.5, 40.0 | 12.8, 13.2, 13.1 | -26.4 (0.33x) |
| PreToolUse, tests run, longest ms | 40.6, 43.2, 82.6 | 16.9, 20.9, 20.3 | not shown |

## jest

| | stable, each run | beta, each run | beta against stable |
|---|---|---|---|
| first full pass, files/s | 12.3, 12.7, 12.8 | -, -, - | too few valid runs |
| branch switch, files/s (median of the run's switches) | 12.0, 12.3, 12.1 | 14.6, 14.3, 15.5 | +2.5 (1.20x) |
| PostToolBatch, first call after a branch switch, ms (median of the run's switches) | 143.3, 108.2, 125.9 | 192.0, 179.3, 170.4 | +53.4 (1.42x) |
| PostToolBatch, idle, p50 ms | 49.4, 46.5, 45.8 | 10.9, 10.3, 10.4 | -36.1 (0.22x) |
| PostToolBatch, idle, p95 ms | 57.6, 51.7, 50.1 | 14.1, 13.9, 12.9 | -37.8 (0.27x) |
| PostToolBatch, idle, longest ms | 85.7, 69.7, 53.8 | 21.8, 16.5, 14.3 | -53.2 (0.24x) |
| PostToolBatch, tests run, p50 ms | 70.8, 67.7, 69.4 | 17.3, 16.3, 16.8 | -52.6 (0.24x) |
| PostToolBatch, tests run, p95 ms | 88.6, 86.0, 85.7 | 25.6, 24.1, 24.5 | -61.5 (0.28x) |
| PostToolBatch, tests run, longest ms | 110.2, 107.8, 104.7 | 39.6, 31.4, 30.4 | -76.4 (0.29x) |
| PreToolUse, idle, p50 ms | 33.4, 32.2, 31.4 | 9.9, 8.6, 9.2 | -23.0 (0.29x) |
| PreToolUse, idle, p95 ms | 40.1, 35.7, 35.6 | 12.1, 12.0, 11.8 | -23.7 (0.34x) |
| PreToolUse, idle, longest ms | 48.0, 48.0, 50.6 | 14.0, 13.4, 12.3 | -34.6 (0.28x) |
| PreToolUse, tests run, p50 ms | 44.4, 43.1, 43.9 | 15.2, 14.0, 14.4 | -29.5 (0.33x) |
| PreToolUse, tests run, p95 ms | 57.9, 58.6, 60.0 | 21.0, 21.3, 21.8 | -37.3 (0.36x) |
| PreToolUse, tests run, longest ms | 73.7, 66.6, 88.6 | 24.7, 27.6, 32.1 | -46.1 (0.37x) |

## node-test

| | stable, each run | beta, each run | beta against stable |
|---|---|---|---|
| first full pass, files/s | 11.0, 8.6, 12.1 | 16.3, 12.2, 18.0 | not shown |
| branch switch, files/s (median of the run's switches) | 11.3, 7.6, 11.3 | 14.1, 12.6, 14.6 | not shown |
| PostToolBatch, first call after a branch switch, ms (median of the run's switches) | 184.7, 266.2, 221.3 | 182.2, 216.2, 151.6 | not shown |
| PostToolBatch, idle, p50 ms | 75.1, 86.8, 83.2 | 23.4, 24.7, 17.1 | -59.8 (0.28x) |
| PostToolBatch, idle, p95 ms | 92.5, 121.8, 121.8 | 32.9, 37.9, 23.6 | -88.9 (0.27x) |
| PostToolBatch, idle, longest ms | 100.2, 162.3, 151.1 | 54.3, 51.4, 35.0 | -99.7 (0.34x) |
| PostToolBatch, tests run, p50 ms | 94.1, 109.5, 101.9 | 24.1, 25.8, 19.9 | -77.8 (0.24x) |
| PostToolBatch, tests run, p95 ms | 130.7, 148.4, 148.9 | 44.9, 46.9, 30.0 | -103.5 (0.30x) |
| PostToolBatch, tests run, longest ms | 335.4, 201.5, 187.3 | 89.8, 90.3, 91.4 | not shown |
| PreToolUse, idle, p50 ms | 54.8, 62.0, 61.1 | 19.4, 20.4, 15.3 | -41.7 (0.32x) |
| PreToolUse, idle, p95 ms | 66.0, 89.3, 77.9 | 28.4, 31.7, 20.2 | -49.5 (0.36x) |
| PreToolUse, idle, longest ms | 70.2, 101.4, 96.9 | 42.0, 37.4, 26.3 | -59.5 (0.39x) |
| PreToolUse, tests run, p50 ms | 60.0, 63.3, 61.8 | 19.0, 20.7, 16.4 | -42.8 (0.31x) |
| PreToolUse, tests run, p95 ms | 79.2, 81.6, 84.9 | 27.4, 36.4, 26.9 | -54.2 (0.34x) |
| PreToolUse, tests run, longest ms | 162.8, 103.2, 111.0 | 43.7, 69.6, 44.6 | -66.4 (0.40x) |

## pytest

| | stable, each run | beta, each run | beta against stable |
|---|---|---|---|
| first full pass, files/s | 24.7, 26.6, 26.2 | 36.7, 37.1, 36.3 | +10.5 (1.40x) |
| branch switch, files/s (median of the run's switches) | 20.8, 20.7, 21.1 | 31.1, 31.5, 31.2 | +10.4 (1.50x) |
| PostToolBatch, first call after a branch switch, ms (median of the run's switches) | 132.6, 131.0, 104.7 | 336.4, 328.1, 330.2 | +199.2 (2.52x) |
| PostToolBatch, idle, p50 ms | 44.9, 44.3, 42.9 | 10.1, 10.2, 10.3 | -34.1 (0.23x) |
| PostToolBatch, idle, p95 ms | 71.2, 51.2, 57.8 | 20.5, 22.8, 12.2 | -37.3 (0.35x) |
| PostToolBatch, idle, longest ms | 103.0, 76.2, 91.5 | 25.7, 39.7, 39.2 | -52.3 (0.43x) |
| PostToolBatch, tests run, p50 ms | 63.4, 63.8, 64.0 | 10.9, 10.2, 10.4 | -53.4 (0.16x) |
| PostToolBatch, tests run, p95 ms | 85.6, 92.5, 92.8 | 14.9, 12.9, 13.4 | -79.1 (0.14x) |
| PostToolBatch, tests run, longest ms | 106.8, 115.4, 129.3 | 18.6, 15.3, 19.1 | -96.8 (0.16x) |
| PreToolUse, idle, p50 ms | 33.1, 33.1, 31.7 | 9.0, 8.9, 9.1 | -24.1 (0.27x) |
| PreToolUse, idle, p95 ms | 49.6, 42.2, 37.3 | 20.0, 17.8, 11.7 | -24.4 (0.42x) |
| PreToolUse, idle, longest ms | 76.2, 69.4, 51.2 | 22.6, 24.1, 23.2 | -46.2 (0.33x) |
| PreToolUse, tests run, p50 ms | 39.8, 39.0, 39.5 | 8.9, 8.8, 9.1 | -30.6 (0.23x) |
| PreToolUse, tests run, p95 ms | 51.5, 46.7, 49.2 | 10.0, 9.7, 10.8 | -39.2 (0.20x) |
| PreToolUse, tests run, longest ms | 67.6, 72.2, 56.8 | 14.0, 11.3, 17.8 | -53.6 (0.21x) |

## mixed against vitest, stable

| | vitest, each run | mixed, each run | mixed against vitest |
|---|---|---|---|
| first full pass, files/s | 16.1, 19.2, 19.1 | 19.9, 16.9, 16.7 | not shown |
| branch switch, files/s (median of the run's switches) | 12.3, 21.0, 21.0 | 12.2, 12.3, 12.2 | -8.7 (0.58x) |
| PostToolBatch, first call after a branch switch, ms (median of the run's switches) | 94.0, 113.2, 115.8 | 131.4, 116.2, 114.6 | not shown |
| PostToolBatch, idle, p50 ms | 43.2, 43.0, 41.8 | 46.8, 42.8, 43.8 | not shown |
| PostToolBatch, idle, p95 ms | 67.5, 47.6, 47.4 | 52.7, 49.3, 71.5 | not shown |
| PostToolBatch, idle, longest ms | 90.7, 81.0, 60.9 | 76.9, 80.1, 95.0 | not shown |
| PostToolBatch, tests run, p50 ms | 58.0, 58.3, 57.7 | 51.7, 51.5, 51.5 | -6.5 (0.89x) |
| PostToolBatch, tests run, p95 ms | 66.1, 68.3, 68.1 | 57.3, 59.5, 59.7 | -8.6 (0.87x) |
| PostToolBatch, tests run, longest ms | 78.9, 74.2, 73.6 | 66.7, 71.7, 85.2 | not shown |
| PreToolUse, idle, p50 ms | 31.9, 31.8, 31.5 | 33.5, 31.8, 32.6 | not shown |
| PreToolUse, idle, p95 ms | 46.0, 38.1, 38.6 | 36.9, 35.2, 54.4 | not shown |
| PreToolUse, idle, longest ms | 67.7, 57.6, 63.2 | 67.9, 45.1, 70.3 | not shown |
| PreToolUse, tests run, p50 ms | 36.2, 35.4, 35.6 | 33.8, 34.3, 34.4 | -1.3 (0.96x) |
| PreToolUse, tests run, p95 ms | 42.1, 43.4, 41.6 | 37.9, 39.5, 40.0 | -2.6 (0.94x) |
| PreToolUse, tests run, longest ms | 47.5, 62.6, 58.6 | 40.6, 43.2, 82.6 | not shown |

## mixed against vitest, beta

| | vitest, each run | mixed, each run | mixed against vitest |
|---|---|---|---|
| first full pass, files/s | -, -, - | -, -, - | too few valid runs |
| branch switch, files/s (median of the run's switches) | 23.4, 23.2, 22.8 | 19.7, 20.1, 19.7 | -3.5 (0.85x) |
| PostToolBatch, first call after a branch switch, ms (median of the run's switches) | 135.0, 138.1, 136.4 | 323.5, 293.1, 293.7 | +157.3 (2.15x) |
| PostToolBatch, idle, p50 ms | 10.3, 10.2, 9.6 | 10.6, 10.1, 10.5 | not shown |
| PostToolBatch, idle, p95 ms | 12.2, 14.7, 11.8 | 26.7, 12.7, 26.3 | +14.1 (2.16x) |
| PostToolBatch, idle, longest ms | 22.9, 27.5, 28.9 | 30.1, 21.6, 28.3 | not shown |
| PostToolBatch, tests run, p50 ms | 13.1, 13.2, 13.4 | 11.5, 11.4, 11.4 | -1.8 (0.86x) |
| PostToolBatch, tests run, p95 ms | 17.5, 17.7, 18.2 | 15.1, 16.4, 19.4 | not shown |
| PostToolBatch, tests run, longest ms | 25.2, 23.4, 23.3 | 19.4, 19.2, 26.2 | not shown |
| PreToolUse, idle, p50 ms | 9.2, 9.1, 8.4 | 9.3, 8.8, 9.2 | not shown |
| PreToolUse, idle, p95 ms | 10.5, 15.4, 9.8 | 23.7, 9.8, 22.0 | not shown |
| PreToolUse, idle, longest ms | 19.2, 24.6, 21.5 | 26.3, 14.8, 24.7 | not shown |
| PreToolUse, tests run, p50 ms | 11.0, 11.0, 10.9 | 9.7, 9.6, 9.6 | -1.4 (0.87x) |
| PreToolUse, tests run, p95 ms | 14.4, 14.4, 13.9 | 12.8, 13.2, 13.1 | -1.3 (0.91x) |
| PreToolUse, tests run, longest ms | 18.8, 16.2, 17.0 | 16.9, 20.9, 20.3 | not shown |

- vitest-beta-r1: no rate for "first full pass": `run --all` exited 3 after 4.5 s, has no verdict: checkpoint ended abandoned; every file passed after 4.5 s
- vitest-beta-r2: no rate for "first full pass": `run --all` exited 3 after 4.4 s, has no verdict: checkpoint ended abandoned; every file passed after 4.4 s
- vitest-beta-r3: no rate for "first full pass": `run --all` exited 3 after 4.5 s, has no verdict: checkpoint ended abandoned; every file passed after 4.5 s
- mixed-beta-r1: no rate for "first full pass": `run --all` exited 3 after 2.8 s, has no verdict: checkpoint ended abandoned; every file passed after 4.2 s
- mixed-beta-r2: no rate for "first full pass": `run --all` exited 3 after 2.9 s, has no verdict: checkpoint ended abandoned; every file passed after 4.3 s
- mixed-beta-r3: no rate for "first full pass": `run --all` exited 3 after 2.8 s, has no verdict: checkpoint ended abandoned; every file passed after 4.1 s
- jest-beta-r1: no rate for "first full pass": `run --all` exited 3 after 1.9 s, has no verdict: checkpoint ended abandoned; every file passed after 7.4 s
- jest-beta-r2: no rate for "first full pass": `run --all` exited 3 after 1.9 s, has no verdict: checkpoint ended abandoned; every file passed after 7.7 s
- jest-beta-r3: no rate for "first full pass": `run --all` exited 3 after 1.9 s, has no verdict: checkpoint ended abandoned; every file passed after 7.8 s

**INCOMPLETE: at least one run has no full result or no verdict.**
