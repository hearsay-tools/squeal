# Benchmark: beta.209 against stable 0.1.812

2026-12-26, boat.dev. Ended early to save machine time: six worktrees (`wt-6`) have no number, and the large project has one pair.

## In short

- The beta is faster or lighter than stable in most of what is measured, in every cell that has a pair. Its hooks take 13 to 39 ms in the median where stable takes 65 to 105 ms. `squeal status` is 3 to 6 times faster, except in the large project. Idle memory is about half.
- No result was wrong on either side, in any run.
- **Slower than stable:** the hook at session start (up to 2.3 times, one call for each session), and in the large project the slowest edits (7.0 against 4.8 s, one pair only).
- **Open, and new against beta.77:** with six worktrees at 100% load, one fix in the main worktree took 103 s in the first run and 90 s in the second. The affected fix had 3 test files in one run and 15 in the other. Fixes in the other five worktrees took 5 to 21 s at that time, also with 25 files. The message came with the next edit or later, after the 60 s that the harness waits for it. The cause is not known. Stable's one run had no late fix message.
- With 100% load neither side finishes the last edit, which touches all 500 test files, within the harness's 300 s. So `load-100` and `stress` count as failed for both. beta.77 and the stable build of then failed `stress` in the same way.

## How to read it

Each number is the median of the runs. A ratio below 1 is good for the beta. The scorecards in `bench/results/2026-12-26-ts-ace84ed8f3eb-vs-rust-3b58e6028086-*` have every metric. Here are the rows from 0.95 up, worst first, and the ones that a user feels.

beta.77 ran on 2026-12-25 on other machines, against the TypeScript code of its own commit and not 0.1.812. Compare its ratio, not its milliseconds.

Differences of 10 to 15% are within the spread. `squeal run --all` in `ref` took the beta 58, 45 and 57 s, and stable 51, 49 and 47 s. Plain Vitest on the same machine took 33 to 46 s, and the time over plain Vitest is the same (1.36 and 1.34).

CPU at idle is measured for 60 s right after the first results are in, before the beta's 120 s rest. In `wt-3`, from 120 to 420 s after the last session, three daemons together take 0.67 and 0.58% of one core, stable 0.36 and 0.44%, beta.77 0.93 and 1.19%.

`ref` is 500 test files and one worktree. `size-s` has 100 and `size-l` 2,000. `wt-3` is `ref` with three worktrees, `load-50` with half of the CPUs busy.

## With a pair on one machine

### ref

3 runs of the beta, 3 of stable, AMD EPYC. Score: beta 95, stable 83, beta.77 93.

| what | beta.209 | stable | beta / stable | beta.77 | beta.77 / its stable |
|---|---:|---:|---:|---:|---:|
| hook at session start, max (ms) | 177 | 148 | 1.19 | 158 | 1.65 |
| all results after a cold start (ms) | 58024 | 49639 | 1.17 | 47817 | 1.01 |
| `squeal run --all` (s) | 57 | 49 | 1.15 | 47 | 1.00 |
| CPU at idle (% of one core) | 0.7 | 0.6 | 1.10 | 0.4 | 0.74 |
| first result after a cold start (ms) | 23635 | 21721 | 1.09 | 19237 | 0.97 |
| size of the store | 7.1 MiB | 7.2 MiB | 1.00 | 7.1 MiB | 1.16 |
| CPU of the session (s) | 218 | 226 | 0.96 | 190 | 1.04 |
| edit to the failure message, median (ms) | 1091 | 1222 | 0.89 | 1072 | 0.94 |
| memory, peak (MiB) | 445 | 655 | 0.68 | 454 | 0.69 |
| edit to all results, p95 (ms) | 3714 | 5865 | 0.63 | 3558 | 0.87 |
| edit to all results, median (ms) | 939 | 1634 | 0.57 | 1323 | 0.88 |
| hook before a tool, p95 (ms) | 75 | 132 | 0.57 | 89 | 1.05 |
| hook after tools, p95 (ms) | 103 | 203 | 0.51 | 164 | 1.63 |
| memory, idle (MiB) | 194 | 493 | 0.39 | 201 | 0.40 |
| `squeal status`, p95 (ms) | 62 | 195 | 0.32 | 39 | 0.24 |
| hook after tools, median (ms) | 19 | 91 | 0.21 | 15 | 0.22 |
| hook before a tool, median (ms) | 14 | 70 | 0.20 | 74 | 1.42 |

### size-s

4 runs of the beta, 4 of stable, AMD EPYC 9355P 32-Core Processor, AMD Ryzen 9 9950X 16-Core Processor. Score: beta 98, stable 93.

| what | beta.209 | stable | beta / stable | beta.77 | beta.77 / its stable |
|---|---:|---:|---:|---:|---:|
| CPU at idle (% of one core) | 0.8 | 0.6 | 1.28 | - | - |
| size of the store | 1.4 MiB | 1.3 MiB | 1.05 | - | - |
| CPU of the session (s) | 54 | 53 | 1.02 | - | - |
| `squeal run --all` (s) | 11 | 12 | 0.94 | - | - |
| edit to the failure message, median (ms) | 1064 | 1166 | 0.91 | - | - |
| memory, peak (MiB) | 399 | 453 | 0.88 | - | - |
| edit to all results, p95 (ms) | 1539 | 2426 | 0.63 | - | - |
| hook after tools, p95 (ms) | 61 | 108 | 0.56 | - | - |
| memory, idle (MiB) | 165 | 312 | 0.53 | - | - |
| edit to all results, median (ms) | 535 | 1508 | 0.35 | - | - |
| hook before a tool, p95 (ms) | 23 | 92 | 0.25 | - | - |
| hook after tools, median (ms) | 19 | 78 | 0.24 | - | - |
| hook before a tool, median (ms) | 14 | 66 | 0.21 | - | - |
| `squeal status`, p95 (ms) | 27 | 165 | 0.17 | - | - |
| longest write to the store (ms) | 0.0 | 0.0 | - | - | - |

### size-l

1 runs of the beta, 1 of stable, AMD EPYC. Score: beta 93, stable 68, beta.77 90.

| what | beta.209 | stable | beta / stable | beta.77 | beta.77 / its stable |
|---|---:|---:|---:|---:|---:|
| hook at session start, max (ms) | 680 | 293 | 2.32 | 324 | 1.12 |
| CPU at idle (% of one core) | 1.3 | 0.8 | 1.56 | 0.4 | 0.55 |
| edit to all results, p95 (ms) | 7008 | 4797 | 1.46 | 4662 | 0.81 |
| `squeal status`, p95 (ms) | 249 | 224 | 1.11 | 134 | 0.40 |
| CPU of the session (s) | 710 | 642 | 1.10 | 568 | 0.78 |
| `squeal run --all` (s) | 263 | 239 | 1.10 | 177 | 0.83 |
| all results after a cold start (ms) | 265178 | 243330 | 1.09 | 177995 | 0.82 |
| size of the store | 25.2 MiB | 23.4 MiB | 1.08 | 25.1 MiB | 1.07 |
| edit that touches every test (s) | 202 | 195 | 1.03 | 168 | 0.75 |
| hook at stop, max (ms) | 295 | 306 | 0.96 | 273 | 0.88 |
| edit to all results, median (ms) | 2241 | 2330 | 0.96 | 2138 | 0.87 |
| edit to the failure message, median (ms) | 1232 | 1378 | 0.89 | 1156 | 0.80 |
| memory, peak (MiB) | 635 | 863 | 0.74 | 616 | 0.69 |
| hook after tools, p95 (ms) | 190 | 287 | 0.66 | 160 | 0.48 |
| memory, idle (MiB) | 339 | 576 | 0.59 | 339 | 0.52 |
| hook before a tool, p95 (ms) | 52 | 110 | 0.47 | 266 | 2.95 |
| hook after tools, median (ms) | 39 | 105 | 0.37 | 19 | 0.17 |
| hook before a tool, median (ms) | 21 | 67 | 0.31 | 205 | 2.99 |

### wt-3

2 runs of the beta, 2 of stable, AMD EPYC 9355P 32-Core Processor. Score: beta 90, stable 74, beta.77 95.

| what | beta.209 | stable | beta / stable | beta.77 | beta.77 / its stable |
|---|---:|---:|---:|---:|---:|
| hook at session start, max (ms) | 311 | 138 | 2.26 | 207 | 0.75 |
| size of the store | 16.7 MiB | 15.8 MiB | 1.05 | 16.4 MiB | 1.04 |
| first result after a cold start (ms) | 19732 | 20433 | 0.97 | 25065 | 0.99 |
| `squeal run --all` (s) | 46 | 48 | 0.96 | 57 | 1.01 |
| edit to the failure message, median (ms) | 1096 | 1241 | 0.88 | 1113 | 0.67 |
| hook after tools, p95 (ms) | 144 | 193 | 0.75 | 171 | 0.57 |
| hook before a tool, p95 (ms) | 85 | 126 | 0.68 | 136 | 0.67 |
| memory, peak (MiB) | 812 | 1320 | 0.62 | 751 | 0.59 |
| edit to all results, p95 (ms) | 3586 | 5942 | 0.60 | 4224 | 0.49 |
| edit to all results, median (ms) | 755 | 1608 | 0.47 | 1351 | 0.73 |
| memory, idle (MiB) | 484 | 1125 | 0.43 | 480 | 0.46 |
| `squeal status`, p95 (ms) | 59 | 222 | 0.26 | 64 | 0.19 |
| hook after tools, median (ms) | 19 | 100 | 0.19 | 22 | 0.14 |
| hook before a tool, median (ms) | 13 | 74 | 0.17 | 93 | 0.91 |

### load-50

3 runs of the beta, 3 of stable, AMD EPYC 9355P 32-Core Processor. Score: beta 85, stable 83, beta.77 90.

| what | beta.209 | stable | beta / stable | beta.77 | beta.77 / its stable |
|---|---:|---:|---:|---:|---:|
| size of the store | 7.1 MiB | 6.8 MiB | 1.05 | 7.3 MiB | 1.07 |
| CPU at idle (% of one core) | 0.5 | 0.5 | 1.00 | 0.6 | 0.72 |
| CPU of the session (s) | 199 | 208 | 0.96 | 240 | 1.05 |
| hook at session start, max (ms) | 193 | 203 | 0.95 | 189 | 1.14 |
| `squeal run --all` (s) | 68 | 73 | 0.94 | 80 | 0.91 |
| edit to all results, p95 (ms) | 5752 | 6201 | 0.93 | 7400 | 0.82 |
| edit to the failure message, median (ms) | 1110 | 1266 | 0.88 | 1696 | 1.26 |
| hook before a tool, p95 (ms) | 88 | 113 | 0.78 | 148 | 0.91 |
| memory, peak (MiB) | 451 | 596 | 0.76 | 432 | 0.72 |
| hook after tools, p95 (ms) | 114 | 186 | 0.61 | 208 | 0.78 |
| edit to all results, median (ms) | 1215 | 2088 | 0.58 | 1977 | 0.87 |
| memory, idle (MiB) | 198 | 412 | 0.48 | 213 | 0.51 |
| `squeal status`, p95 (ms) | 60 | 200 | 0.30 | 62 | 0.22 |
| hook after tools, median (ms) | 22 | 94 | 0.23 | 34 | 0.27 |
| hook before a tool, median (ms) | 14 | 65 | 0.22 | 106 | 1.21 |

## At 100% load, from the sessions alone

One leg on each machine, all AMD Ryzen 9 9950X. The report refuses these runs, so the numbers come from the session logs, without the last edit.

| cell | what | beta.209 | stable | beta / stable | beta.77 |
|---|---|---:|---:|---:|---:|
| load-100 | edit to the failure message, median (ms) | 3206 | 3663 | 0.88 | - |
| load-100 | edit to all results, median (ms) | 4345 | 7861 | 0.55 | - |
| load-100 | edit to all results, max (ms) | 18139 | 47954 | 0.38 | - |
| load-100 | hook after tools, p95 (ms) | 95 | 343 | 0.28 | - |
| load-100 | test files of the last edit done in 300 s | 209 of 500 | 146 of 500 | | - |
| stress | edit to all results, max (ms) | 102699, 89667 | 78735 | 1.30, 1.14 | 55742 |
| stress | edit to the failure message, median (ms) | 5658, 5340 | 8736 | 0.65, 0.61 | 7690 |
| stress | edit to all results, median (ms) | 5759, 5596 | 9414 | 0.61, 0.59 | 8153 |
| stress | edit to all results, p95 (ms) | 35073, 32419 | 61260 | 0.57, 0.53 | 50796 |
| stress | hook after tools, p95 (ms) | 306, 195 | 649 | 0.47, 0.30 | 472 |
| stress | fix messages later than 60 s | 1, 1 of 24 | 0 of 24 | | 0 of 24 |

## Not measured

- `wt-6`; repetitions 2 and 3 of `size-l`; repetition 3 of `wt-3`.
- `load-100` more than once, `stress` as a pair on one machine.
- A used store of a real repository. The beta checks do that.
