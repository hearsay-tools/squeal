"not shown": the medians differ by no more than the spread of one side's own runs. "-": fewer than 100 calls, no result, or a `run --all` without a verdict.

## vitest

| | stable, each run | beta, each run | beta against stable |
|---|---|---|---|
| first full pass, files/s | 7.8, 8.5, 10.4 | 11.1, 8.6, 9.7 | not shown |
| branch switch, files/s (median of the run's switches) | 6.0, 7.8, 10.6 | 10.8, 9.6, 9.5 | not shown |
| first full pass, files sent to a runner for each 100 to run | 100.0, 100.0, 100.0 | 100.0, 100.0, 100.0 | not shown |
| branch switch, files sent to a runner for each 100 to run (median of the run's switches) | 100.0, 100.0, 100.0 | 100.0, 100.0, 100.0 | not shown |
| PostToolBatch, first call after a branch switch, ms (median of the run's switches) | 282.9, 263.4, 202.7 | 56.1, 38.0, 47.7 | -215.7 (0.18x) |
| SessionStart, the first in the clone, no Squeal running, ms | 86.2, 99.7, 91.0 | 236.0, 219.6, 242.3 | +145.0 (2.59x) |
| SessionStart, Squeal running and idle, median of 20, ms | -, -, - | -, -, - | too few valid runs |
| PostToolBatch, idle, p50 ms | 106.7, 101.8, 104.8 | 31.0, 29.8, 32.5 | -73.8 (0.30x) |
| PostToolBatch, idle, p95 ms | 120.9, 118.6, 121.6 | 38.2, 39.1, 40.3 | -81.8 (0.32x) |
| PostToolBatch, idle, longest ms | 135.3, 138.4, 128.4 | 92.3, 73.4, 96.3 | -43.0 (0.68x) |
| PostToolBatch, tests run, p50 ms | 116.4, 114.8, 108.5 | 31.8, 32.2, 29.2 | -83.0 (0.28x) |
| PostToolBatch, tests run, p95 ms | 167.4, 157.1, 143.6 | 47.6, 43.5, 36.8 | -113.6 (0.28x) |
| PostToolBatch, tests run, longest ms | 215.0, 234.6, 234.8 | 64.5, 54.7, 46.1 | -179.9 (0.23x) |
| PreToolUse, idle, p50 ms | 80.0, 75.1, 77.8 | 27.8, 27.7, 29.0 | -50.0 (0.36x) |
| PreToolUse, idle, p95 ms | 97.7, 93.5, 92.5 | 35.3, 36.0, 34.8 | -58.2 (0.38x) |
| PreToolUse, idle, longest ms | 112.0, 109.7, 104.1 | 44.4, 41.9, 41.4 | -67.8 (0.38x) |
| PreToolUse, tests run, p50 ms | 73.7, 68.4, 66.5 | 28.1, 28.3, 24.7 | -40.3 (0.41x) |
| PreToolUse, tests run, p95 ms | 91.7, 91.0, 86.6 | 37.1, 37.7, 31.7 | -53.9 (0.41x) |
| PreToolUse, tests run, longest ms | 119.6, 117.5, 106.3 | 48.8, 49.2, 35.7 | -68.7 (0.42x) |

## mixed

| | stable, each run | beta, each run | beta against stable |
|---|---|---|---|
| first full pass, files/s | 7.9, 11.5, 11.3 | 16.0, 14.5, 7.8 | not shown |
| branch switch, files/s (median of the run's switches) | 5.2, 6.1, 6.3 | 14.8, 13.3, 6.8 | not shown |
| first full pass, files sent to a runner for each 100 to run | 100.0, 100.0, 100.0 | 100.0, 100.0, 100.0 | not shown |
| branch switch, files sent to a runner for each 100 to run (median of the run's switches) | 100.0, 100.0, 100.0 | 100.0, 100.0, 100.0 | not shown |
| PostToolBatch, first call after a branch switch, ms (median of the run's switches) | 220.1, 267.0, 244.4 | 30.9, 41.2, 79.0 | -203.2 (0.17x) |
| SessionStart, the first in the clone, no Squeal running, ms | 108.0, 71.6, 78.5 | 114.0, 109.9, 401.9 | not shown |
| SessionStart, Squeal running and idle, median of 20, ms | -, -, - | -, -, - | too few valid runs |
| PostToolBatch, idle, p50 ms | 86.3, 93.2, 127.0 | 13.2, 15.3, 47.1 | -77.9 (0.16x) |
| PostToolBatch, idle, p95 ms | 119.7, 126.1, 186.3 | 18.5, 19.7, 76.7 | -106.4 (0.16x) |
| PostToolBatch, idle, longest ms | 161.2, 176.0, 213.8 | 152.7, 112.0, 256.4 | not shown |
| PostToolBatch, tests run, p50 ms | 97.9, 100.9, 146.5 | 17.3, 18.8, 32.3 | -82.1 (0.19x) |
| PostToolBatch, tests run, p95 ms | 129.2, 166.4, 214.1 | 32.5, 28.7, 58.1 | -133.9 (0.20x) |
| PostToolBatch, tests run, longest ms | 180.5, 237.6, 328.4 | 42.5, 45.8, 79.6 | -191.8 (0.19x) |
| PreToolUse, idle, p50 ms | 62.6, 66.3, 89.3 | 11.8, 13.5, 36.8 | -52.8 (0.20x) |
| PreToolUse, idle, p95 ms | 86.1, 92.0, 125.1 | 16.3, 17.7, 61.1 | -74.3 (0.19x) |
| PreToolUse, idle, longest ms | 106.9, 116.7, 137.9 | 20.6, 19.8, 71.3 | -96.1 (0.18x) |
| PreToolUse, tests run, p50 ms | 63.6, 64.9, 89.5 | 14.9, 16.1, 25.2 | -48.8 (0.25x) |
| PreToolUse, tests run, p95 ms | 87.4, 114.0, 141.0 | 24.6, 27.4, 43.2 | -86.6 (0.24x) |
| PreToolUse, tests run, longest ms | 107.6, 142.3, 204.5 | 40.2, 34.4, 74.2 | -102.1 (0.28x) |

## jest

| | stable, each run | beta, each run | beta against stable |
|---|---|---|---|
| first full pass, files/s | 5.6, 7.2, 7.8 | 7.7, 6.0, 7.3 | not shown |
| branch switch, files/s (median of the run's switches) | 6.0, 7.8, 7.8 | 7.5, 8.0, 7.9 | not shown |
| first full pass, files sent to a runner for each 100 to run | 100.0, 100.0, 100.0 | 100.0, 100.0, 100.0 | not shown |
| branch switch, files sent to a runner for each 100 to run (median of the run's switches) | 100.0, 100.0, 100.0 | 100.0, 100.0, 100.0 | not shown |
| PostToolBatch, first call after a branch switch, ms (median of the run's switches) | 299.8, 265.9, 295.1 | 68.7, 66.2, 70.0 | -226.4 (0.23x) |
| SessionStart, the first in the clone, no Squeal running, ms | 101.9, 99.3, 118.1 | 198.6, 231.9, 188.0 | +96.7 (1.95x) |
| SessionStart, Squeal running and idle, median of 20, ms | -, -, - | -, -, - | too few valid runs |
| PostToolBatch, idle, p50 ms | 115.2, 112.2, 110.6 | 30.1, 29.0, 32.6 | -82.1 (0.27x) |
| PostToolBatch, idle, p95 ms | 142.2, 135.9, 130.1 | 36.6, 39.8, 39.2 | -96.7 (0.29x) |
| PostToolBatch, idle, longest ms | 217.0, 144.6, 141.3 | 137.4, 147.4, 133.9 | not shown |
| PostToolBatch, tests run, p50 ms | 133.3, 121.8, 122.4 | 35.1, 36.0, 31.7 | -87.3 (0.29x) |
| PostToolBatch, tests run, p95 ms | 176.7, 171.2, 182.3 | 52.3, 50.7, 43.5 | -126.0 (0.29x) |
| PostToolBatch, tests run, longest ms | 201.2, 187.4, 209.0 | 65.9, 72.8, 56.6 | -135.3 (0.33x) |
| PreToolUse, idle, p50 ms | 80.6, 77.6, 82.0 | 26.8, 26.3, 27.4 | -53.8 (0.33x) |
| PreToolUse, idle, p95 ms | 102.8, 93.5, 93.3 | 33.4, 33.6, 34.4 | -59.9 (0.36x) |
| PreToolUse, idle, longest ms | 149.5, 103.6, 100.6 | 40.1, 44.0, 42.0 | -61.6 (0.41x) |
| PreToolUse, tests run, p50 ms | 81.5, 74.0, 74.7 | 31.1, 30.9, 26.6 | -43.8 (0.41x) |
| PreToolUse, tests run, p95 ms | 116.3, 102.5, 103.0 | 41.8, 47.2, 35.3 | -61.2 (0.41x) |
| PreToolUse, tests run, longest ms | 131.4, 131.1, 139.3 | 52.9, 65.3, 51.1 | -78.5 (0.40x) |

## node-test

| | stable, each run | beta, each run | beta against stable |
|---|---|---|---|
| first full pass, files/s | 9.5, 11.9, 11.9 | 15.9, 14.3, 11.9 | not shown |
| branch switch, files/s (median of the run's switches) | 7.7, 6.9, 8.3 | 12.3, 14.9, 10.3 | not shown |
| first full pass, files sent to a runner for each 100 to run | 100.0, 100.0, 100.0 | 100.0, 100.0, 100.0 | not shown |
| branch switch, files sent to a runner for each 100 to run (median of the run's switches) | 100.0, 100.0, 100.0 | 100.0, 100.0, 100.0 | not shown |
| PostToolBatch, first call after a branch switch, ms (median of the run's switches) | 277.2, 224.1, 153.6 | 31.0, 25.7, 63.7 | -193.1 (0.14x) |
| SessionStart, the first in the clone, no Squeal running, ms | 103.4, 77.1, 93.9 | 110.4, 146.6, 196.3 | not shown |
| SessionStart, Squeal running and idle, median of 20, ms | -, -, - | -, -, - | too few valid runs |
| PostToolBatch, idle, p50 ms | 94.0, 87.5, 74.2 | 26.0, 23.4, 21.9 | -64.1 (0.27x) |
| PostToolBatch, idle, p95 ms | 128.8, 124.0, 94.0 | 36.1, 33.0, 35.2 | -88.8 (0.28x) |
| PostToolBatch, idle, longest ms | 191.3, 145.1, 125.1 | 75.1, 60.7, 57.6 | -84.4 (0.42x) |
| PostToolBatch, tests run, p50 ms | 116.1, 107.0, 124.2 | 26.2, 23.8, 22.3 | -92.3 (0.20x) |
| PostToolBatch, tests run, p95 ms | 207.1, 172.8, 207.4 | 45.8, 37.8, 44.4 | -162.7 (0.21x) |
| PostToolBatch, tests run, longest ms | 392.5, 269.6, 412.2 | 124.3, 54.1, 62.7 | -329.8 (0.16x) |
| PreToolUse, idle, p50 ms | 66.7, 66.4, 55.5 | 21.1, 19.4, 18.4 | -47.0 (0.29x) |
| PreToolUse, idle, p95 ms | 99.8, 90.4, 67.2 | 31.2, 27.3, 29.2 | -61.2 (0.32x) |
| PreToolUse, idle, longest ms | 121.3, 118.0, 82.9 | 36.2, 33.9, 47.1 | -81.8 (0.31x) |
| PreToolUse, tests run, p50 ms | 70.7, 64.9, 70.8 | 22.6, 19.9, 18.5 | -50.8 (0.28x) |
| PreToolUse, tests run, p95 ms | 104.4, 99.2, 104.7 | 38.1, 25.1, 30.2 | -74.2 (0.29x) |
| PreToolUse, tests run, longest ms | 137.8, 104.8, 120.4 | 54.3, 38.4, 57.8 | -66.1 (0.45x) |

## pytest

| | stable, each run | beta, each run | beta against stable |
|---|---|---|---|
| first full pass, files/s | 11.1, 13.8, 12.3 | 24.0, 22.8, 13.8 | +10.5 (1.86x) |
| branch switch, files/s (median of the run's switches) | 16.9, 16.9, 15.3 | 25.8, 27.0, 12.4 | not shown |
| first full pass, files sent to a runner for each 100 to run | 100.0, 100.0, 100.0 | 100.0, 100.0, 100.0 | not shown |
| branch switch, files sent to a runner for each 100 to run (median of the run's switches) | 100.0, 100.0, 100.0 | 100.0, 100.0, 100.0 | not shown |
| PostToolBatch, first call after a branch switch, ms (median of the run's switches) | 225.0, 209.4, 278.6 | 26.2, 22.6, 50.9 | -198.8 (0.12x) |
| SessionStart, the first in the clone, no Squeal running, ms | 101.1, 124.7, 92.1 | 99.3, 136.5, 293.1 | not shown |
| SessionStart, Squeal running and idle, median of 20, ms | -, -, - | -, -, - | too few valid runs |
| PostToolBatch, idle, p50 ms | 83.9, 89.6, 135.9 | 14.3, 16.2, 31.2 | -73.4 (0.18x) |
| PostToolBatch, idle, p95 ms | 119.9, 122.2, 185.1 | 19.1, 20.7, 63.2 | -101.5 (0.17x) |
| PostToolBatch, idle, longest ms | 171.1, 162.0, 253.3 | 101.1, 110.1, 161.1 | not shown |
| PostToolBatch, tests run, p50 ms | 111.3, 132.2, 160.9 | 19.3, 19.2, 28.5 | -112.9 (0.15x) |
| PostToolBatch, tests run, p95 ms | 156.7, 219.4, 260.6 | 27.9, 26.1, 62.1 | -191.5 (0.13x) |
| PostToolBatch, tests run, longest ms | 180.5, 294.1, 369.9 | 51.1, 44.1, 83.8 | -243.0 (0.17x) |
| PreToolUse, idle, p50 ms | 60.6, 66.3, 94.4 | 12.4, 14.7, 24.8 | -51.6 (0.22x) |
| PreToolUse, idle, p95 ms | 88.1, 92.0, 134.0 | 16.6, 19.0, 44.8 | -73.0 (0.21x) |
| PreToolUse, idle, longest ms | 137.0, 105.3, 188.7 | 17.9, 22.2, 67.1 | -114.8 (0.16x) |
| PreToolUse, tests run, p50 ms | 70.9, 75.7, 93.3 | 16.6, 16.0, 24.1 | -59.1 (0.22x) |
| PreToolUse, tests run, p95 ms | 97.9, 119.6, 157.7 | 26.4, 24.1, 47.7 | -93.2 (0.22x) |
| PreToolUse, tests run, longest ms | 112.9, 147.3, 214.0 | 30.6, 31.3, 142.9 | -116.0 (0.21x) |

## mixed against vitest, stable

| | vitest, each run | mixed, each run | mixed against vitest |
|---|---|---|---|
| first full pass, files/s | 7.8, 8.5, 10.4 | 7.9, 11.5, 11.3 | not shown |
| branch switch, files/s (median of the run's switches) | 6.0, 7.8, 10.6 | 5.2, 6.1, 6.3 | not shown |
| first full pass, files sent to a runner for each 100 to run | 100.0, 100.0, 100.0 | 100.0, 100.0, 100.0 | not shown |
| branch switch, files sent to a runner for each 100 to run (median of the run's switches) | 100.0, 100.0, 100.0 | 100.0, 100.0, 100.0 | not shown |
| PostToolBatch, first call after a branch switch, ms (median of the run's switches) | 282.9, 263.4, 202.7 | 220.1, 267.0, 244.4 | not shown |
| SessionStart, the first in the clone, no Squeal running, ms | 86.2, 99.7, 91.0 | 108.0, 71.6, 78.5 | not shown |
| SessionStart, Squeal running and idle, median of 20, ms | -, -, - | -, -, - | too few valid runs |
| PostToolBatch, idle, p50 ms | 106.7, 101.8, 104.8 | 86.3, 93.2, 127.0 | not shown |
| PostToolBatch, idle, p95 ms | 120.9, 118.6, 121.6 | 119.7, 126.1, 186.3 | not shown |
| PostToolBatch, idle, longest ms | 135.3, 138.4, 128.4 | 161.2, 176.0, 213.8 | not shown |
| PostToolBatch, tests run, p50 ms | 116.4, 114.8, 108.5 | 97.9, 100.9, 146.5 | not shown |
| PostToolBatch, tests run, p95 ms | 167.4, 157.1, 143.6 | 129.2, 166.4, 214.1 | not shown |
| PostToolBatch, tests run, longest ms | 215.0, 234.6, 234.8 | 180.5, 237.6, 328.4 | not shown |
| PreToolUse, idle, p50 ms | 80.0, 75.1, 77.8 | 62.6, 66.3, 89.3 | not shown |
| PreToolUse, idle, p95 ms | 97.7, 93.5, 92.5 | 86.1, 92.0, 125.1 | not shown |
| PreToolUse, idle, longest ms | 112.0, 109.7, 104.1 | 106.9, 116.7, 137.9 | not shown |
| PreToolUse, tests run, p50 ms | 73.7, 68.4, 66.5 | 63.6, 64.9, 89.5 | not shown |
| PreToolUse, tests run, p95 ms | 91.7, 91.0, 86.6 | 87.4, 114.0, 141.0 | not shown |
| PreToolUse, tests run, longest ms | 119.6, 117.5, 106.3 | 107.6, 142.3, 204.5 | not shown |

## mixed against vitest, beta

| | vitest, each run | mixed, each run | mixed against vitest |
|---|---|---|---|
| first full pass, files/s | 11.1, 8.6, 9.7 | 16.0, 14.5, 7.8 | not shown |
| branch switch, files/s (median of the run's switches) | 10.8, 9.6, 9.5 | 14.8, 13.3, 6.8 | not shown |
| first full pass, files sent to a runner for each 100 to run | 100.0, 100.0, 100.0 | 100.0, 100.0, 100.0 | not shown |
| branch switch, files sent to a runner for each 100 to run (median of the run's switches) | 100.0, 100.0, 100.0 | 100.0, 100.0, 100.0 | not shown |
| PostToolBatch, first call after a branch switch, ms (median of the run's switches) | 56.1, 38.0, 47.7 | 30.9, 41.2, 79.0 | not shown |
| SessionStart, the first in the clone, no Squeal running, ms | 236.0, 219.6, 242.3 | 114.0, 109.9, 401.9 | not shown |
| SessionStart, Squeal running and idle, median of 20, ms | -, -, - | -, -, - | too few valid runs |
| PostToolBatch, idle, p50 ms | 31.0, 29.8, 32.5 | 13.2, 15.3, 47.1 | not shown |
| PostToolBatch, idle, p95 ms | 38.2, 39.1, 40.3 | 18.5, 19.7, 76.7 | not shown |
| PostToolBatch, idle, longest ms | 92.3, 73.4, 96.3 | 152.7, 112.0, 256.4 | not shown |
| PostToolBatch, tests run, p50 ms | 31.8, 32.2, 29.2 | 17.3, 18.8, 32.3 | not shown |
| PostToolBatch, tests run, p95 ms | 47.6, 43.5, 36.8 | 32.5, 28.7, 58.1 | not shown |
| PostToolBatch, tests run, longest ms | 64.5, 54.7, 46.1 | 42.5, 45.8, 79.6 | not shown |
| PreToolUse, idle, p50 ms | 27.8, 27.7, 29.0 | 11.8, 13.5, 36.8 | not shown |
| PreToolUse, idle, p95 ms | 35.3, 36.0, 34.8 | 16.3, 17.7, 61.1 | not shown |
| PreToolUse, idle, longest ms | 44.4, 41.9, 41.4 | 20.6, 19.8, 71.3 | not shown |
| PreToolUse, tests run, p50 ms | 28.1, 28.3, 24.7 | 14.9, 16.1, 25.2 | -12.0 (0.57x) |
| PreToolUse, tests run, p95 ms | 37.1, 37.7, 31.7 | 24.6, 27.4, 43.2 | not shown |
| PreToolUse, tests run, longest ms | 48.8, 49.2, 35.7 | 40.2, 34.4, 74.2 | not shown |

No notes.
