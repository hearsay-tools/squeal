"not shown": the medians differ by no more than the spread of one side's own runs. "-": fewer than 100 calls, no result, or a `run --all` without a verdict.

## vitest

| | stable, each run | beta, each run | beta against stable |
|---|---|---|---|
| first full pass, files/s | 10.3, 13.2, 10.8 | 10.2, 13.8, 10.7 | not shown |
| branch switch, files/s (median of the run's switches) | 8.0, 11.7, 11.1 | 9.9, 14.8, 13.7 | not shown |
| first full pass, files sent to a runner for each 100 to run | 100.0, 100.0, 100.0 | 100.0, 100.0, 100.0 | not shown |
| branch switch, files sent to a runner for each 100 to run (median of the run's switches) | 100.0, 100.0, 100.0 | 100.0, 100.0, 100.0 | not shown |
| PostToolBatch, first call after a branch switch, ms (median of the run's switches) | 189.5, 163.0, 218.4 | 62.9, 23.8, 29.8 | -159.7 (0.16x) |
| SessionStart, the first in the clone, no Squeal running, ms | 94.3, 69.4, 79.7 | 140.3, 98.7, 260.8 | not shown |
| SessionStart, Squeal running and idle, median of 20, ms | 131.6, 96.4, 108.4 | 74.7, 70.5, 82.8 | not shown |
| PostToolBatch, idle, p50 ms | 115.7, 84.2, 80.6 | 36.7, 16.6, 19.9 | -64.3 (0.24x) |
| PostToolBatch, idle, p95 ms | 153.3, 116.0, 102.4 | 55.1, 22.1, 42.7 | -73.3 (0.37x) |
| PostToolBatch, idle, longest ms | 227.0, 127.1, 123.7 | 70.7, 50.0, 52.5 | not shown |
| PostToolBatch, tests run, p50 ms | 126.8, 99.0, 103.2 | 24.9, 20.1, 22.2 | -81.0 (0.22x) |
| PostToolBatch, tests run, p95 ms | 176.9, 123.5, 124.2 | 40.4, 25.2, 32.3 | -91.9 (0.26x) |
| PostToolBatch, tests run, longest ms | 234.9, 161.9, 153.6 | 55.5, 29.0, 55.5 | -106.4 (0.34x) |
| PreToolUse, idle, p50 ms | 84.3, 60.1, 59.6 | 30.3, 14.4, 17.4 | -42.7 (0.29x) |
| PreToolUse, idle, p95 ms | 111.3, 78.5, 77.2 | 46.5, 19.1, 28.9 | -49.6 (0.37x) |
| PreToolUse, idle, longest ms | 129.1, 125.6, 92.0 | 57.6, 26.6, 41.1 | -84.5 (0.33x) |
| PreToolUse, tests run, p50 ms | 81.2, 60.1, 61.4 | 22.0, 17.1, 19.0 | -42.4 (0.31x) |
| PreToolUse, tests run, p95 ms | 127.2, 79.5, 78.9 | 33.8, 21.3, 26.9 | -52.6 (0.34x) |
| PreToolUse, tests run, longest ms | 158.7, 111.2, 85.8 | 56.4, 25.3, 39.8 | not shown |

## jest

| | stable, each run | beta, each run | beta against stable |
|---|---|---|---|
| first full pass, files/s | 5.5, 6.2, 7.2 | 6.8, 6.2, 7.8 | not shown |
| branch switch, files/s (median of the run's switches) | 5.9, 6.1, 8.0 | 7.4, 7.4, 9.0 | not shown |
| first full pass, files sent to a runner for each 100 to run | 100.0, 100.0, 100.0 | 100.0, 100.0, 100.0 | not shown |
| branch switch, files sent to a runner for each 100 to run (median of the run's switches) | 100.0, 100.0, 100.0 | 100.0, 100.0, 100.0 | not shown |
| PostToolBatch, first call after a branch switch, ms (median of the run's switches) | 405.3, 400.0, 222.1 | 62.8, 57.5, 54.9 | -342.5 (0.14x) |
| SessionStart, the first in the clone, no Squeal running, ms | 107.9, 100.7, 92.9 | 185.6, 259.4, 256.9 | +156.2 (2.55x) |
| SessionStart, Squeal running and idle, median of 20, ms | 141.4, 115.7, 142.6 | 182.8, 164.7, 87.6 | not shown |
| PostToolBatch, idle, p50 ms | 123.8, 102.0, 123.1 | 32.2, 36.6, 22.3 | -90.9 (0.26x) |
| PostToolBatch, idle, p95 ms | 161.5, 160.8, 165.2 | 51.0, 57.9, 34.5 | -110.5 (0.32x) |
| PostToolBatch, idle, longest ms | 182.4, 196.9, 238.9 | 142.4, 111.4, 92.4 | -85.5 (0.57x) |
| PostToolBatch, tests run, p50 ms | 134.9, 118.3, 113.6 | 31.7, 31.6, 22.1 | -86.7 (0.27x) |
| PostToolBatch, tests run, p95 ms | 218.6, 168.8, 155.6 | 52.7, 59.6, 37.1 | -116.1 (0.31x) |
| PostToolBatch, tests run, longest ms | 684.0, 254.2, 430.3 | 130.6, 69.8, 65.4 | not shown |
| PreToolUse, idle, p50 ms | 80.0, 71.3, 81.1 | 25.9, 30.7, 19.7 | -54.1 (0.32x) |
| PreToolUse, idle, p95 ms | 113.6, 108.0, 112.8 | 40.4, 48.4, 27.0 | -72.4 (0.36x) |
| PreToolUse, idle, longest ms | 142.0, 135.9, 130.2 | 52.9, 60.4, 32.8 | -83.0 (0.39x) |
| PreToolUse, tests run, p50 ms | 77.3, 69.0, 69.0 | 26.2, 26.9, 19.1 | -42.8 (0.38x) |
| PreToolUse, tests run, p95 ms | 124.0, 92.6, 96.9 | 49.3, 47.0, 28.6 | -49.9 (0.49x) |
| PreToolUse, tests run, longest ms | 179.3, 144.9, 141.2 | 80.7, 68.3, 35.7 | -76.6 (0.47x) |

## pytest

| | stable, each run | beta, each run | beta against stable |
|---|---|---|---|
| first full pass, files/s | 15.9, 18.4, 15.6 | 24.4, 27.6, 27.6 | +11.7 (1.73x) |
| branch switch, files/s (median of the run's switches) | 19.9, 17.4, 18.3 | 24.1, 21.9, 24.8 | +5.8 (1.32x) |
| first full pass, files sent to a runner for each 100 to run | 100.0, 100.0, 100.0 | 100.0, 100.0, 100.0 | not shown |
| branch switch, files sent to a runner for each 100 to run (median of the run's switches) | 100.0, 100.0, 100.0 | 100.0, 100.0, 100.0 | not shown |
| PostToolBatch, first call after a branch switch, ms (median of the run's switches) | 130.6, 244.8, 183.8 | 24.8, 29.5, 25.8 | -158.0 (0.14x) |
| SessionStart, the first in the clone, no Squeal running, ms | 87.2, 92.0, 73.7 | 128.5, 119.8, 115.0 | +32.6 (1.37x) |
| SessionStart, Squeal running and idle, median of 20, ms | 85.5, 83.4, 70.8 | 130.1, 126.1, 122.3 | +42.7 (1.51x) |
| PostToolBatch, idle, p50 ms | 58.7, 72.0, 70.6 | 16.2, 20.8, 17.2 | -53.4 (0.24x) |
| PostToolBatch, idle, p95 ms | 76.9, 98.5, 90.2 | 19.4, 27.5, 30.9 | -62.7 (0.30x) |
| PostToolBatch, idle, longest ms | 91.9, 129.9, 100.1 | 107.6, 147.2, 137.3 | not shown |
| PostToolBatch, tests run, p50 ms | 109.0, 95.7, 98.4 | 17.9, 17.5, 16.5 | -80.9 (0.18x) |
| PostToolBatch, tests run, p95 ms | 200.0, 133.4, 158.5 | 24.7, 28.5, 33.4 | -130.0 (0.18x) |
| PostToolBatch, tests run, longest ms | 1203.1, 171.1, 170.7 | 35.2, 40.7, 49.6 | not shown |
| PreToolUse, idle, p50 ms | 45.0, 53.9, 52.6 | 14.1, 18.5, 15.9 | -36.7 (0.30x) |
| PreToolUse, idle, p95 ms | 61.7, 70.3, 66.3 | 18.3, 23.4, 25.4 | -42.9 (0.35x) |
| PreToolUse, idle, longest ms | 68.5, 79.9, 71.9 | 19.5, 28.2, 32.0 | -43.7 (0.39x) |
| PreToolUse, tests run, p50 ms | 67.1, 58.9, 61.9 | 15.1, 14.5, 13.6 | -47.4 (0.23x) |
| PreToolUse, tests run, p95 ms | 98.0, 82.0, 83.7 | 21.4, 23.4, 27.6 | -60.3 (0.28x) |
| PreToolUse, tests run, longest ms | 130.3, 100.5, 94.2 | 28.0, 34.0, 41.2 | -66.5 (0.34x) |

No notes.
