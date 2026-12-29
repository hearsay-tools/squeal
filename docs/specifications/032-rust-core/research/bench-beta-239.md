# Beta.239 beside stable 0.1.812: the full benchmark

Measured on 27 and 28 December 2026. The question: is any part of the Rust beta slower than 1.1 times stable on the same machine, and does an edit with six busy worktrees ever get no answer in time?

**In short**

- **Answers.** 828 ordinary edits per version. Wrong answers: none on either side. Answers that were never told: none on either side. Answers after more than 60 s: beta 0, stable 9.
- **Six busy worktrees.** The beta answered each of its 216 ordinary edits, the slowest after 39.6 s. Stable was over 60 s for 8 of 216. Neither version finished the last, very large edit in the five minutes that the benchmark allows.
- **Typical edit to result.** The beta needs 0.46 to 0.81 of stable's time in eight of the nine parts. With three worktrees it is level (1.00).
- **Yes, some parts are over 1.1.** The largest are in the first use of a store that stable filled. The others that repeat in every pair: a further worktree gets all its results later, processor use at rest, and some of the slowest single waits. Those single waits differ by less than 0.4 s.

## What was compared

- Stable: the commit of the tag `squeal--v0.1.812` itself (`ace84ed8f3`), so its product code is the published one.
- Beta: the commit of the tag `squeal--v0.2.0-beta.239` (`934b835899`), with the test runner parts of the same tag.
- Both ran in turn on the same rented machine, 4 processors and 8 GB, and the order changed from pair to pair. The number of test files is 500 unless the table says otherwise.
- "Stable" and "Beta" are the middle value over the pairs. "Ratio" is beta divided by stable, so above 1 means that the beta is slower or uses more. With two or three pairs, a ratio is only a sign when each pair shows it.

The table has every part of the beta.77 tables, and each other part that is over 1.1. 38 of 285 measured values are over 1.1.

| Part | Stable | Beta | Ratio | Pairs (ratio of each) |
|---|---:|---:|---:|---|
| used store: `squeal start`, first worktree | 1.24 s | 15 s | 11.75 | 2 (9.46, 13.18) |
| used store: full run | 85 s | 649 s | 7.61 | 2 (4.41, 10.64) |
| used store: `squeal start`, a further worktree, slowest | 464 ms | 2.42 s | 5.21 | 2 (2.80, 9.23) |
| used store: all results after a cold start | 190 s | 670 s | 3.52 | 2 (2.00, 5.03) |
| used store: a further worktree has all its results, slowest | 27 s | 81 s | 3.00 | 2 (1.53, 4.70) |
| three worktrees: idle processor, 2 to 7 minutes after the last session | 0.66% | 1.35% | 2.04 | 2 (2.10, 1.99) |
| six worktrees, all processors busy: a further worktree has all its results, slowest | 15 s | 28 s | 1.93 | 2 (1.97, 1.89) |
| three worktrees: failure message, typical | 1.41 s | 2.24 s | 1.59 | 2 (1.60, 1.57) |
| three worktrees: a further worktree has all its results, slowest | 4.88 s | 7.50 s | 1.54 | 2 (1.67, 1.42) |
| half of the processors busy: wait at session start, slowest one | 168 ms | 257 ms | 1.53 | 2 (1.29, 2.03) |
| 100 files, one worktree: idle processor, first minute | 0.99% | 1.50% | 1.51 | 2 (1.50, 1.53) |
| six worktrees: wait after a tool call, slowest one | 376 ms | 554 ms | 1.47 | 2 (1.31, 1.70) |
| half of the processors busy: message that a fix worked, slowest | 1.56 s | 2.21 s | 1.42 | 2 (1.37, 1.48) |
| six worktrees: wait when the agent stops, slowest one | 235 ms | 314 ms | 1.34 | 2 (1.28, 1.40) |
| used store: wait when the agent stops, slowest one | 1.17 s | 1.54 s | 1.32 | 2 (1.49, 1.22) |
| 2,000 files, one worktree: wait at session start, slowest one | 290 ms | 382 ms | 1.32 | 3 (1.40, 1.32, 1.43) |
| six worktrees: a further worktree has all its results, slowest | 6.47 s | 8.41 s | 1.30 | 2 (1.46, 1.14) |
| three worktrees: wait before a tool call, slowest one | 251 ms | 314 ms | 1.25 | 2 (1.20, 1.32) |
| six worktrees: message that a fix worked, typical | 1.33 s | 1.65 s | 1.24 | 2 (1.64, 0.85) |
| three worktrees: wait after a tool call, slowest one | 502 ms | 619 ms | 1.23 | 2 (1.23, 1.24) |
| all processors busy: wait when the agent stops, slowest one | 459 ms | 565 ms | 1.23 | 2 (0.64, 1.90) |
| six worktrees: failure message, typical | 1.35 s | 1.64 s | 1.21 | 2 (1.59, 0.84) |
| 2,000 files, one worktree: wait when the agent stops, slowest one | 318 ms | 382 ms | 1.20 | 3 (0.61, 1.20, 1.89) |
| six worktrees, all processors busy: wait when the agent stops, slowest one | 404 ms | 484 ms | 1.20 | 2 (1.18, 1.22) |
| three worktrees: message that a fix worked, typical | 1.40 s | 1.67 s | 1.19 | 2 (1.58, 0.81) |
| half of the processors busy: failure message, slowest | 2.00 s | 2.33 s | 1.17 | 2 (0.87, 1.73) |
| 500 files, one worktree: first result after a cold start | 22 s | 25 s | 1.17 | 3 (1.04, 0.97, 1.20) |
| six worktrees, all processors busy: processor time of the whole session | 480 s | 559 s | 1.16 | 2 (1.21, 1.11) |
| three worktrees: processor time of the whole session | 801 s | 920 s | 1.15 | 2 (1.21, 1.08) |
| three worktrees: wait after a tool call, slowest 5% | 288 ms | 327 ms | 1.14 | 2 (1.13, 1.14) |
| 100 files, one worktree: processor time of the whole session | 60 s | 68 s | 1.13 | 2 (1.09, 1.19) |
| 500 files, one worktree: all results after a cold start | 51 s | 57 s | 1.13 | 3 (1.12, 1.03, 1.20) |
| all processors busy: message that a fix worked, typical | 4.78 s | 5.40 s | 1.13 | 2 (1.16, 1.09) |
| half of the processors busy: failure message, typical | 1.73 s | 1.95 s | 1.12 | 2 (1.03, 1.28) |
| 500 files, one worktree: full run | 50 s | 56 s | 1.12 | 3 (1.14, 1.03, 1.19) |
| half of the processors busy: full run | 91 s | 101 s | 1.11 | 2 (1.02, 1.23) |
| three worktrees: full run | 76 s | 84 s | 1.11 | 2 (1.54, 0.86) |
| 100 files, one worktree: size of the code store | 1.4 MiB | 1.5 MiB | 1.11 | 2 (1.11, 1.11) |
| half of the processors busy: idle processor, first minute | 0.78% | 0.86% | 1.10 | 2 (0.98, 1.29) |
| 500 files, one worktree: idle processor, first minute | 0.65% | 0.70% | 1.08 | 3 (0.81, 1.18, 1.40) |
| three worktrees: edit that reaches every test | 198 s | 211 s | 1.07 | 2 (1.12, 1.01) |
| three worktrees: edit that 25 files read | 7.40 s | 7.62 s | 1.03 | 2 (1.19, 0.85) |
| 2,000 files, one worktree: full run | 208 s | 209 s | 1.01 | 3 (1.07, 1.01, 0.93) |
| three worktrees: typical edit to result | 1.98 s | 1.98 s | 1.00 | 2 (1.18, 0.81) |
| three worktrees: idle processor, first minute | 3.57% | 3.58% | 1.00 | 2 (1.28, 0.80) |
| six worktrees: full run | 59 s | 59 s | 1.00 | 2 (1.03, 0.96) |
| 100 files, one worktree: edit that reaches every test | 12 s | 12 s | 0.98 | 2 (0.92, 1.05) |
| half of the processors busy: edit that 25 files read | 7.67 s | 7.48 s | 0.98 | 2 (0.88, 1.10) |
| six worktrees, all processors busy: full run | 409 s | 395 s | 0.97 | 2 (0.95, 0.98) |
| 500 files, one worktree: edit that reaches every test | 49 s | 46 s | 0.94 | 3 (0.95, 0.94, 0.96) |
| 100 files, one worktree: full run | 14 s | 13 s | 0.93 | 2 (0.89, 0.97) |
| six worktrees, all processors busy: failure message, typical | 5.95 s | 5.50 s | 0.93 | 2 (0.85, 1.02) |
| 2,000 files, one worktree: idle processor, first minute | 1.03% | 0.95% | 0.92 | 3 (1.00, 0.66, 0.78) |
| used store: idle memory | 1,315 MiB | 1,203 MiB | 0.91 | 2 (1.12, 0.72) |
| 100 files, one worktree: failure message, typical | 1.22 s | 1.11 s | 0.91 | 2 (0.89, 0.93) |
| 2,000 files, one worktree: edit that 25 files read | 5.38 s | 4.88 s | 0.91 | 3 (1.05, 0.71, 0.89) |
| six worktrees: wait before a tool call, slowest 5% | 190 ms | 173 ms | 0.91 | 2 (0.91, 0.90) |
| 2,000 files, one worktree: edit that reaches every test | 223 s | 201 s | 0.90 | 3 (0.90, 0.90, 1.10) |
| 500 files, one worktree: failure message, typical | 1.21 s | 1.07 s | 0.88 | 3 (0.85, 0.87, 0.90) |
| all processors busy: full run | 501 s | 440 s | 0.88 | 2 (1.05, 0.72) |
| six worktrees: edit that 25 files read | 7.46 s | 6.46 s | 0.87 | 2 (0.83, 0.90) |
| 100 files, one worktree: peak memory | 458 MiB | 395 MiB | 0.86 | 2 (0.88, 0.84) |
| three worktrees: wait before a tool call, slowest 5% | 226 ms | 192 ms | 0.85 | 2 (0.84, 0.87) |
| used store: idle processor, first minute | 3.01% | 2.52% | 0.84 | 2 (0.83, 0.84) |
| used store: failure message, typical | 4.20 s | 3.50 s | 0.83 | 2 (0.74, 0.89) |
| six worktrees, all processors busy: wait before a tool call, slowest 5% | 319 ms | 266 ms | 0.83 | 2 (0.93, 0.74) |
| all processors busy: failure message, typical | 5.87 s | 4.85 s | 0.83 | 2 (0.86, 0.79) |
| all processors busy: idle processor, first minute | 0.54% | 0.44% | 0.82 | 2 (0.78, 0.87) |
| used store: wait before a tool call, slowest 5% | 883 ms | 719 ms | 0.81 | 2 (0.96, 0.73) |
| all processors busy: peak memory | 546 MiB | 443 MiB | 0.81 | 2 (0.82, 0.80) |
| half of the processors busy: typical edit to result | 2.74 s | 2.23 s | 0.81 | 2 (0.74, 0.90) |
| six worktrees, all processors busy: typical edit to result | 6.26 s | 5.06 s | 0.81 | 2 (0.87, 0.75) |
| 2,000 files, one worktree: failure message, typical | 1.41 s | 1.13 s | 0.81 | 3 (0.87, 0.79, 1.19) |
| six worktrees: idle processor, first minute | 4.77% | 3.80% | 0.80 | 2 (0.92, 0.70) |
| six worktrees, all processors busy: peak memory | 2,239 MiB | 1,778 MiB | 0.79 | 2 (0.75, 0.83) |
| six worktrees: typical edit to result | 1.90 s | 1.48 s | 0.78 | 2 (0.91, 0.65) |
| half of the processors busy: peak memory | 591 MiB | 453 MiB | 0.77 | 2 (0.76, 0.77) |
| all processors busy: edit that 25 files read | 35 s | 26 s | 0.76 | 2 (0.83, 0.67) |
| 500 files, one worktree: peak memory | 637 MiB | 480 MiB | 0.75 | 3 (0.75, 0.71, 0.77) |
| six worktrees, all processors busy: edit that 25 files read | 42 s | 31 s | 0.74 | 2 (0.77, 0.71) |
| 500 files, one worktree: edit that 25 files read | 4.60 s | 3.32 s | 0.72 | 3 (0.68, 0.72, 0.80) |
| half of the processors busy: edit that reaches every test | 189 s | 136 s | 0.72 | 2 (0.70, 0.74) |
| 2,000 files, one worktree: peak memory | 921 MiB | 655 MiB | 0.71 | 3 (0.71, 0.71, 0.73) |
| three worktrees: peak memory | 1,254 MiB | 871 MiB | 0.70 | 2 (0.71, 0.68) |
| six worktrees: wait after a tool call, slowest 5% | 256 ms | 175 ms | 0.68 | 2 (0.74, 0.63) |
| 100 files, one worktree: typical edit to result | 1.65 s | 1.13 s | 0.68 | 2 (0.67, 0.71) |
| all processors busy: typical edit to result | 10 s | 6.77 s | 0.68 | 2 (0.70, 0.65) |
| 2,000 files, one worktree: typical edit to result | 1.99 s | 1.34 s | 0.68 | 3 (0.72, 0.65, 0.77) |
| half of the processors busy: idle memory | 388 MiB | 262 MiB | 0.68 | 2 (0.64, 0.71) |
| 500 files, one worktree: typical edit to result | 1.68 s | 1.12 s | 0.67 | 3 (0.70, 0.67, 0.67) |
| 500 files, one worktree: wait before a tool call, slowest 5% | 110 ms | 73 ms | 0.66 | 3 (0.64, 0.65, 0.84) |
| used store: edit that 25 files read | 19 s | 12 s | 0.65 | 2 (0.82, 0.56) |
| six worktrees: peak memory | 2,152 MiB | 1,399 MiB | 0.65 | 2 (0.66, 0.64) |
| used store: wait after a tool call, slowest 5% | 1.13 s | 716 ms | 0.63 | 2 (0.69, 0.59) |
| all processors busy: wait before a tool call, slowest 5% | 304 ms | 188 ms | 0.62 | 2 (0.53, 0.75) |
| half of the processors busy: wait before a tool call, slowest 5% | 211 ms | 128 ms | 0.61 | 2 (0.48, 0.81) |
| 2,000 files, one worktree: idle memory | 581 MiB | 352 MiB | 0.61 | 3 (0.55, 0.64, 0.61) |
| used store: peak memory | 3,455 MiB | 2,092 MiB | 0.61 | 2 (0.57, 0.64) |
| 100 files, one worktree: wait after a tool call, slowest 5% | 139 ms | 83 ms | 0.60 | 2 (0.62, 0.56) |
| 100 files, one worktree: idle memory | 310 MiB | 177 MiB | 0.57 | 2 (0.56, 0.58) |
| six worktrees, all processors busy: wait after a tool call, slowest 5% | 414 ms | 232 ms | 0.56 | 2 (0.61, 0.50) |
| six worktrees, all processors busy: idle processor, first minute | 3.37% | 1.74% | 0.52 | 2 (0.50, 0.53) |
| six worktrees: idle memory | 1,876 MiB | 938 MiB | 0.50 | 2 (0.50, 0.50) |
| all processors busy: idle memory | 398 MiB | 196 MiB | 0.49 | 2 (0.46, 0.53) |
| three worktrees: idle memory | 1,094 MiB | 512 MiB | 0.47 | 2 (0.46, 0.48) |
| used store: typical edit to result | 8.33 s | 3.86 s | 0.46 | 2 (0.44, 0.48) |
| six worktrees, all processors busy: idle memory | 1,760 MiB | 799 MiB | 0.45 | 2 (0.45, 0.46) |
| 500 files, one worktree: idle memory | 485 MiB | 216 MiB | 0.45 | 3 (0.45, 0.39, 0.49) |
| 2,000 files, one worktree: wait before a tool call, slowest 5% | 104 ms | 45 ms | 0.43 | 3 (0.43, 0.32, 0.57) |
| half of the processors busy: wait after a tool call, slowest 5% | 330 ms | 140 ms | 0.42 | 2 (0.36, 0.52) |
| 500 files, one worktree: wait after a tool call, slowest 5% | 135 ms | 53 ms | 0.39 | 3 (0.41, 0.39, 0.39) |
| 2,000 files, one worktree: wait after a tool call, slowest 5% | 297 ms | 113 ms | 0.38 | 3 (0.49, 0.31, 0.45) |
| 2,000 files, one worktree: `squeal status`, slowest 5% | 264 ms | 96 ms | 0.36 | 3 (0.42, 0.34, 0.40) |
| all processors busy: wait after a tool call, slowest 5% | 382 ms | 138 ms | 0.36 | 2 (0.35, 0.38) |
| 500 files, one worktree: `squeal start`, first worktree | 465 ms | 167 ms | 0.36 | 3 (0.25, 0.35, 0.48) |
| six worktrees: `squeal start`, first worktree | 713 ms | 249 ms | 0.35 | 2 (0.41, 0.29) |
| 100 files, one worktree: wait after a tool call, typical | 104 ms | 36 ms | 0.35 | 2 (0.33, 0.37) |
| 100 files, one worktree: wait before a tool call, slowest 5% | 130 ms | 43 ms | 0.33 | 2 (0.29, 0.38) |
| half of the processors busy: wait before a tool call, typical | 111 ms | 37 ms | 0.33 | 2 (0.27, 0.41) |
| three worktrees: wait after a tool call, typical | 166 ms | 54 ms | 0.32 | 2 (0.38, 0.27) |
| three worktrees: wait before a tool call, typical | 114 ms | 36 ms | 0.32 | 2 (0.34, 0.30) |
| three worktrees: `squeal start`, first worktree | 720 ms | 225 ms | 0.31 | 2 (0.39, 0.27) |
| 100 files, one worktree: wait before a tool call, typical | 89 ms | 28 ms | 0.31 | 2 (0.29, 0.35) |
| 2,000 files, one worktree: `squeal start`, first worktree | 612 ms | 188 ms | 0.31 | 3 (0.31, 0.36, 0.28) |
| six worktrees: wait after a tool call, typical | 141 ms | 41 ms | 0.29 | 2 (0.30, 0.28) |
| half of the processors busy: wait after a tool call, typical | 165 ms | 48 ms | 0.29 | 2 (0.21, 0.40) |
| six worktrees, all processors busy: wait after a tool call, typical | 238 ms | 64 ms | 0.27 | 2 (0.28, 0.26) |
| half of the processors busy: `squeal status`, slowest 5% | 285 ms | 76 ms | 0.27 | 2 (0.24, 0.29) |
| six worktrees, all processors busy: wait before a tool call, typical | 176 ms | 47 ms | 0.27 | 2 (0.27, 0.26) |
| 2,000 files, one worktree: wait after a tool call, typical | 120 ms | 31 ms | 0.26 | 3 (0.31, 0.20, 0.24) |
| all processors busy: `squeal status`, slowest 5% | 457 ms | 117 ms | 0.26 | 2 (0.33, 0.17) |
| six worktrees: wait before a tool call, typical | 101 ms | 26 ms | 0.25 | 2 (0.27, 0.24) |
| all processors busy: wait after a tool call, typical | 204 ms | 50 ms | 0.25 | 2 (0.23, 0.27) |
| 2,000 files, one worktree: wait before a tool call, typical | 75 ms | 18 ms | 0.24 | 3 (0.28, 0.18, 0.25) |
| 500 files, one worktree: wait after a tool call, typical | 90 ms | 21 ms | 0.23 | 3 (0.22, 0.19, 0.23) |
| all processors busy: wait before a tool call, typical | 162 ms | 36 ms | 0.22 | 2 (0.22, 0.23) |
| used store: `squeal status`, slowest 5% | 1.34 s | 288 ms | 0.22 | 2 (0.21, 0.22) |
| 500 files, one worktree: wait before a tool call, typical | 66 ms | 14 ms | 0.21 | 3 (0.23, 0.21, 0.21) |
| half of the processors busy: `squeal start`, first worktree | 747 ms | 156 ms | 0.21 | 2 (0.18, 0.25) |
| 100 files, one worktree: `squeal status`, slowest 5% | 201 ms | 41 ms | 0.20 | 2 (0.21, 0.20) |
| three worktrees: `squeal status`, slowest 5% | 400 ms | 81 ms | 0.20 | 2 (0.26, 0.15) |
| 100 files, one worktree: `squeal start`, first worktree | 745 ms | 150 ms | 0.20 | 2 (0.17, 0.24) |
| used store: wait after a tool call, typical | 352 ms | 70 ms | 0.20 | 2 (0.17, 0.22) |
| all processors busy: `squeal start`, first worktree | 1.32 s | 259 ms | 0.20 | 2 (0.23, 0.17) |
| six worktrees, all processors busy: `squeal start`, first worktree | 1.20 s | 236 ms | 0.20 | 2 (0.23, 0.17) |
| six worktrees: `squeal status`, slowest 5% | 341 ms | 66 ms | 0.19 | 2 (0.22, 0.17) |
| six worktrees, all processors busy: `squeal status`, slowest 5% | 601 ms | 104 ms | 0.17 | 2 (0.18, 0.17) |
| 500 files, one worktree: `squeal status`, slowest 5% | 197 ms | 31 ms | 0.16 | 3 (0.18, 0.16, 0.16) |
| used store: wait before a tool call, typical | 159 ms | 25 ms | 0.16 | 2 (0.12, 0.18) |
| used store: edit that reaches every test | 1,876 s | 1,401 s | 0.75 | 1 |
| six worktrees: edit that reaches every test | not finished | not finished | - | 2 |
| six worktrees, all processors busy: edit that reaches every test | not finished | not finished | - | 2 |
| all processors busy: edit that reaches every test | not finished | not finished | - | 2 |

The used store's last row has one pair, because the benchmark stopped the beta's edit after five minutes in the first pair (see the end). In the second pair the whole session's processor time was 5,060 s with stable and 3,433 s with the beta (0.68).

## What is over 1.1, and why

### The first use of a store that stable filled

The repository has 2,550 test files and the store is 5 GB. These costs come once, after the change from stable to the beta.

- **`squeal start` in the first worktree: 9 and 20 s, stable 1 and 1.5 s.** The beta copies stable's results into its own form. Its log gives 16.3 of the 20 s to that copy. It tells the user that it does this.
- **Full run: 366 and 933 s, stable 83 and 88 s.** Stable had nothing to run. The beta ran all 2,550 files, because recorded Vitest results of the older format are not reused. That was decided on 24 December. A fairer comparison is stable's own full run without recorded results, on the same machine: 359 and 541 s. Against that the beta is at 1.02 and 1.73.
- **Worth a look: the size of the beta's writes in that full run.** It wrote its results in 13 large steps with 11 million changed rows in all, the same number in both pairs. A later run of all files changed about 15,000 rows per step. The 13 steps locked the store for 49 s in the first pair and 156 s in the second, the longest for 22 s. This is a part of the 933 s, not all of it: the second machine also lost 22% of its processor time to other users (first pair 1%).
- **A further worktree: 45 and 118 s until all its results are there, stable 29 and 25 s.** The first result came after about 34 and 88 s, stable's after about 13 s. We did not find what the beta does in that time.

### A further worktree gets all its results later

Over 1.1 in each pair with three worktrees (7.5 against 4.9 s), six (8.4 against 6.5 s) and six on a busy machine (28 against 15 s). `squeal start` itself is faster with the beta (0.3 against 0.9 s on the busy machine). The time is lost before the first result: on the busy machine it came after 22 to 26 s, with stable after 7 to 11 s. The raw data does not say why.

### Processor use at rest

- With three worktrees, from 2 to 7 minutes after the last session: 1.35% of one processor against 0.66%, about double in both pairs. This is 4 against 2 seconds of processor time in five minutes.
- 100 test files, first minute: 1.50% against 0.99%, in both pairs. This is 0.9 against 0.6 seconds of processor time in one minute.
- In the other parts the first minute is level or better for the beta. The longer rest was measured only with three worktrees.

### Processor time of a whole session

1.13 with 100 files, 1.15 with three worktrees and 1.16 with six on a busy machine, over 1 in each pair. On the busy machine the beta finished about 2.7 times as many test files of the last edit in the same time, which explains more than the difference. With 100 files it started 280 to 285 test processes, stable 256 to 260. For three worktrees we have no explanation. In the largest repositories the beta uses less: 0.96 with 2,000 files, 0.68 with the used store.

### The slowest single waits

These rows are the one slowest call of a whole session, so they vary much. The typical wait before or after a tool call is 0.16 to 0.35 of stable's.

- **Session start, 2,000 files: 382 against 290 ms**, over 1.3 in all three pairs. Most of it is the write that records the session (0.21 to 0.28 s).
- **When the agent stops: 1.2 to 1.3 in five parts**, 60 to 370 ms more. The beta reads the store for 0.2 to 0.5 s. Two of the five parts have a pair in which the beta is faster.
- **After a tool call, six worktrees: 554 against 376 ms.** The hook waited up to 0.42 s for an answer of the running service.
- **After a tool call, three worktrees, slowest 5%: 327 against 288 ms**, in both pairs. This is the only row of the slowest 5% that is over 1.1.

### Messages about a failure or a fix

With three worktrees the typical failure message came after 2.24 s, stable's after 1.41 s, in both pairs. With six worktrees one pair is slower (1.59) and one faster (0.84).

Most of this comes from how the benchmark asks. It looks for news about once a second. The beta's hooks are shorter, so its second question comes earlier after the edit (1.04 to 1.07 s, stable 1.13 to 1.15 s). When the result is not there yet, the message waits for the next second. A smaller part may be real: with six worktrees the test run of a small failing edit ended after 1.04 and 0.84 s in the middle case, stable's after 0.73 and 0.78 s. The slowest failure message with three worktrees is faster with the beta (0.90).

### Probably the machine, not the beta

- Full run, 500 files: 1.12. Plain Vitest without Squeal was also 1.11 to 1.20 slower just before the beta's runs. Against plain Vitest both versions are at 1.34.
- Full run with half of the processors busy: 1.11, but 0.90 against plain Vitest.
- Full run with three worktrees: 1.54 in one pair, 0.86 in the other. Other users took 9 to 18% of the processor time.
- First and all results after a cold start, 500 files: the same runs as the full run above.

The code store of the beta is up to 11% larger in the smallest repository, and 1 to 7% in the others.

## Late answers

| | Stable | Beta |
|---|---:|---:|
| Ordinary edits | 828 | 828 |
| Wrong answer | 0 | 0 |
| Failure or fix never told | 0 | 0 |
| Result after more than 60 s, six busy worktrees | 8 of 216 | 0 of 216 |
| Result after more than 60 s, used store | 1 of 72 | 0 of 72 |

- Stable's 8 are all breaking edits that 25 test files read. Seven had no complete result when the benchmark stopped waiting. The failure message itself came after 7 to 13 s each time.
- Stable's one late answer with the used store took 127 s, for an edit that one test file reads. The other worktree was then running all tests for its last edit. In the beta's run both worktrees reached that edit at the same time, so the beta was not in the same situation.
- Beta.209 once told a fix after 90 to 103 s with six busy worktrees. This did not come back in 48 fixes under the same load: the slowest fix message came after 6.6 s. The cause of the old case is still not known, so this is no proof that it is gone.
- The very large last edit with six worktrees was finished in five minutes by 6 of 12 worktrees with the beta and 5 of 12 with stable. On the busy machine by none, but the beta had 268 and 263 test files done, stable 100 and 95.

## Runs that the benchmark marked as failed

No failed run was repeated, except the beta's half of the used store after a repair of the benchmark itself.

- **2,000 files, stable, first pair:** the coverage result of 1 of 2,001 functions was missing. The test results were right. This is a fault of stable.
- **Six worktrees, six busy worktrees and all processors busy:** the last edit was not finished in five minutes, on both sides.
- **Six worktrees, stable:** the benchmark expects each worktree's service to run until the last session ends. Stable ends it 3 s after its own session. The numbers are complete.
- **Used store, beta, first pair:** the benchmark demanded that the beta keeps the keys of stable's results, which it does not do by design, and then allowed 5 instead of 40 minutes for the last edit. The benchmark is repaired. The other numbers of this pair are complete.

## What could not be measured

- The time of the very large edit with six worktrees, and with all processors busy, on either side.
- The longer rest (2 to 7 minutes) in other parts than three worktrees.
- Where the time goes before the first result in a further worktree.
- Containers, pytest, Jest and node:test, and Squeal's own repository. This benchmark has none of them.
- Small differences. With two or three pairs on shared machines, a ratio from 0.9 to 1.1 says "about equal".

## Raw data

In `bench/results/`: the five folders `2026-12-28-ts-ace84ed8f3eb-vs-rust-934b8358993f-default-AMD-EPYC` and the same name with `-2` to `-5`. In this order: 500 and 2,000 files; six worktrees; the used store's first pair; 100 files, three worktrees and the busy machine; the used store's second pair. The folder of 27 December is the quick check before them and is not in the numbers above.
