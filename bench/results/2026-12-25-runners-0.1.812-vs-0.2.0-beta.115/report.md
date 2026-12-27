"not shown": the medians differ by no more than the spread of one side's own runs. "-": fewer than 100 calls, no result, or a `run --all` without a verdict.

## vitest

| | stable, each run | beta, each run | beta against stable |
|---|---|---|---|
| first full pass, files/s | 12.8, 12.8, 9.4 | 12.8, 20.2, 12.1 | not shown |
| branch switch, files/s (median of the run's switches) | 11.8, 12.1, 7.9 | 16.9, 21.5, 13.7 | not shown |
| PostToolBatch, first call after a branch switch, ms (median of the run's switches) | 140.9, 126.7, 183.5 | 178.2, 136.1, 233.0 | not shown |
| PostToolBatch, idle, p50 ms | 82.4, 61.1, 102.7 | 15.3, 15.1, 17.5 | -67.1 (0.19x) |
| PostToolBatch, idle, p95 ms | 135.0, 82.1, 149.3 | 24.6, 19.7, 24.5 | -110.5 (0.18x) |
| PostToolBatch, idle, longest ms | 169.9, 102.8, 185.2 | 37.0, 23.3, 34.4 | -135.5 (0.20x) |
| PostToolBatch, tests run, p50 ms | 89.8, 99.2, 96.1 | 17.5, 20.0, 19.1 | -77.0 (0.20x) |
| PostToolBatch, tests run, p95 ms | 116.2, 144.2, 125.2 | 24.5, 32.4, 28.4 | -96.8 (0.23x) |
| PostToolBatch, tests run, longest ms | 151.5, 156.0, 140.6 | 27.7, 123.3, 35.9 | -115.6 (0.24x) |
| PreToolUse, idle, p50 ms | 62.2, 45.6, 73.8 | 13.2, 13.3, 15.2 | -48.9 (0.21x) |
| PreToolUse, idle, p95 ms | 95.5, 59.8, 104.5 | 26.8, 17.8, 23.5 | -72.0 (0.25x) |
| PreToolUse, idle, longest ms | 121.1, 72.4, 134.8 | 29.7, 20.6, 27.8 | -93.3 (0.23x) |
| PreToolUse, tests run, p50 ms | 54.1, 57.8, 56.8 | 14.7, 17.4, 16.1 | -40.7 (0.28x) |
| PreToolUse, tests run, p95 ms | 73.4, 83.7, 80.2 | 21.8, 29.2, 23.7 | -56.5 (0.30x) |
| PreToolUse, tests run, longest ms | 82.7, 139.4, 92.8 | 26.0, 47.9, 26.3 | -66.5 (0.28x) |

## mixed

| | stable, each run | beta, each run | beta against stable |
|---|---|---|---|
| first full pass, files/s | 11.7, 7.4, 11.8 | 18.2, 10.4, 11.9 | not shown |
| branch switch, files/s (median of the run's switches) | 8.3, 4.4, 6.4 | 18.0, 7.4, 11.3 | not shown |
| PostToolBatch, first call after a branch switch, ms (median of the run's switches) | 164.7, 256.1, 200.2 | 335.5, 576.6, 456.5 | +256.3 (2.28x) |
| PostToolBatch, idle, p50 ms | 72.1, 103.0, 70.4 | 13.5, 23.1, 18.4 | -53.7 (0.26x) |
| PostToolBatch, idle, p95 ms | 98.0, 132.3, 85.8 | 17.0, 44.3, 24.2 | -73.8 (0.25x) |
| PostToolBatch, idle, longest ms | 113.0, 151.7, 92.4 | 19.6, 194.2, 147.5 | not shown |
| PostToolBatch, tests run, p50 ms | 74.6, 132.8, 95.6 | 15.2, 31.3, 16.8 | -78.8 (0.18x) |
| PostToolBatch, tests run, p95 ms | 102.1, 178.4, 132.8 | 23.9, 49.8, 24.6 | -108.2 (0.19x) |
| PostToolBatch, tests run, longest ms | 113.5, 234.0, 290.4 | 29.2, 68.8, 32.1 | -201.9 (0.14x) |
| PreToolUse, idle, p50 ms | 54.9, 75.0, 52.3 | 11.9, 20.0, 15.5 | -39.4 (0.28x) |
| PreToolUse, idle, p95 ms | 69.5, 94.9, 62.7 | 16.3, 32.1, 22.2 | -47.3 (0.32x) |
| PreToolUse, idle, longest ms | 88.3, 114.5, 75.0 | 18.6, 67.0, 24.6 | -63.7 (0.28x) |
| PreToolUse, tests run, p50 ms | 46.5, 85.2, 59.5 | 13.0, 26.6, 13.8 | -45.7 (0.23x) |
| PreToolUse, tests run, p95 ms | 62.9, 120.6, 79.2 | 18.7, 41.6, 20.1 | -59.1 (0.25x) |
| PreToolUse, tests run, longest ms | 87.5, 143.4, 92.2 | 33.6, 55.8, 26.8 | -58.6 (0.36x) |

## jest

| | stable, each run | beta, each run | beta against stable |
|---|---|---|---|
| first full pass, files/s | 7.4, 10.0, 8.9 | 12.2, 11.6, 7.5 | not shown |
| branch switch, files/s (median of the run's switches) | 8.2, 8.3, 7.9 | 13.4, 14.6, 8.8 | not shown |
| PostToolBatch, first call after a branch switch, ms (median of the run's switches) | 191.5, 227.4, 239.3 | 169.3, 165.1, 206.5 | -58.1 (0.74x) |
| PostToolBatch, idle, p50 ms | 57.7, 55.1, 59.6 | 11.0, 12.2, 14.9 | -45.5 (0.21x) |
| PostToolBatch, idle, p95 ms | 91.1, 72.9, 85.7 | 13.1, 15.9, 25.5 | -69.8 (0.19x) |
| PostToolBatch, idle, longest ms | 141.0, 85.5, 103.1 | 15.0, 17.1, 53.9 | -86.0 (0.17x) |
| PostToolBatch, tests run, p50 ms | 73.3, 85.4, 95.8 | 17.7, 20.4, 21.0 | -65.0 (0.24x) |
| PostToolBatch, tests run, p95 ms | 109.7, 120.4, 140.0 | 29.3, 29.9, 31.3 | -90.5 (0.25x) |
| PostToolBatch, tests run, longest ms | 211.4, 191.0, 184.8 | 57.0, 35.0, 41.0 | -150.0 (0.21x) |
| PreToolUse, idle, p50 ms | 38.7, 36.6, 41.9 | 9.7, 11.2, 13.7 | -27.5 (0.29x) |
| PreToolUse, idle, p95 ms | 66.7, 50.3, 55.3 | 13.1, 14.9, 19.0 | -40.4 (0.27x) |
| PreToolUse, idle, longest ms | 98.3, 62.0, 76.5 | 25.0, 17.3, 23.4 | -53.1 (0.31x) |
| PreToolUse, tests run, p50 ms | 43.5, 53.4, 58.4 | 15.2, 17.2, 19.2 | -36.2 (0.32x) |
| PreToolUse, tests run, p95 ms | 59.5, 75.8, 83.9 | 23.6, 27.2, 28.3 | -48.6 (0.36x) |
| PreToolUse, tests run, longest ms | 77.5, 93.8, 93.7 | 29.8, 33.2, 32.4 | -61.3 (0.35x) |

## mixed against vitest, stable

| | vitest, each run | mixed, each run | mixed against vitest |
|---|---|---|---|
| first full pass, files/s | 12.8, 12.8, 9.4 | 11.7, 7.4, 11.8 | not shown |
| branch switch, files/s (median of the run's switches) | 11.8, 12.1, 7.9 | 8.3, 4.4, 6.4 | -5.4 (0.54x) |
| PostToolBatch, first call after a branch switch, ms (median of the run's switches) | 140.9, 126.7, 183.5 | 164.7, 256.1, 200.2 | not shown |
| PostToolBatch, idle, p50 ms | 82.4, 61.1, 102.7 | 72.1, 103.0, 70.4 | not shown |
| PostToolBatch, idle, p95 ms | 135.0, 82.1, 149.3 | 98.0, 132.3, 85.8 | not shown |
| PostToolBatch, idle, longest ms | 169.9, 102.8, 185.2 | 113.0, 151.7, 92.4 | not shown |
| PostToolBatch, tests run, p50 ms | 89.8, 99.2, 96.1 | 74.6, 132.8, 95.6 | not shown |
| PostToolBatch, tests run, p95 ms | 116.2, 144.2, 125.2 | 102.1, 178.4, 132.8 | not shown |
| PostToolBatch, tests run, longest ms | 151.5, 156.0, 140.6 | 113.5, 234.0, 290.4 | not shown |
| PreToolUse, idle, p50 ms | 62.2, 45.6, 73.8 | 54.9, 75.0, 52.3 | not shown |
| PreToolUse, idle, p95 ms | 95.5, 59.8, 104.5 | 69.5, 94.9, 62.7 | not shown |
| PreToolUse, idle, longest ms | 121.1, 72.4, 134.8 | 88.3, 114.5, 75.0 | not shown |
| PreToolUse, tests run, p50 ms | 54.1, 57.8, 56.8 | 46.5, 85.2, 59.5 | not shown |
| PreToolUse, tests run, p95 ms | 73.4, 83.7, 80.2 | 62.9, 120.6, 79.2 | not shown |
| PreToolUse, tests run, longest ms | 82.7, 139.4, 92.8 | 87.5, 143.4, 92.2 | not shown |

## mixed against vitest, beta

| | vitest, each run | mixed, each run | mixed against vitest |
|---|---|---|---|
| first full pass, files/s | 12.8, 20.2, 12.1 | 18.2, 10.4, 11.9 | not shown |
| branch switch, files/s (median of the run's switches) | 16.9, 21.5, 13.7 | 18.0, 7.4, 11.3 | not shown |
| PostToolBatch, first call after a branch switch, ms (median of the run's switches) | 178.2, 136.1, 233.0 | 335.5, 576.6, 456.5 | +278.3 (2.56x) |
| PostToolBatch, idle, p50 ms | 15.3, 15.1, 17.5 | 13.5, 23.1, 18.4 | not shown |
| PostToolBatch, idle, p95 ms | 24.6, 19.7, 24.5 | 17.0, 44.3, 24.2 | not shown |
| PostToolBatch, idle, longest ms | 37.0, 23.3, 34.4 | 19.6, 194.2, 147.5 | not shown |
| PostToolBatch, tests run, p50 ms | 17.5, 20.0, 19.1 | 15.2, 31.3, 16.8 | not shown |
| PostToolBatch, tests run, p95 ms | 24.5, 32.4, 28.4 | 23.9, 49.8, 24.6 | not shown |
| PostToolBatch, tests run, longest ms | 27.7, 123.3, 35.9 | 29.2, 68.8, 32.1 | not shown |
| PreToolUse, idle, p50 ms | 13.2, 13.3, 15.2 | 11.9, 20.0, 15.5 | not shown |
| PreToolUse, idle, p95 ms | 26.8, 17.8, 23.5 | 16.3, 32.1, 22.2 | not shown |
| PreToolUse, idle, longest ms | 29.7, 20.6, 27.8 | 18.6, 67.0, 24.6 | not shown |
| PreToolUse, tests run, p50 ms | 14.7, 17.4, 16.1 | 13.0, 26.6, 13.8 | not shown |
| PreToolUse, tests run, p95 ms | 21.8, 29.2, 23.7 | 18.7, 41.6, 20.1 | not shown |
| PreToolUse, tests run, longest ms | 26.0, 47.9, 26.3 | 33.6, 55.8, 26.8 | not shown |

No notes.
