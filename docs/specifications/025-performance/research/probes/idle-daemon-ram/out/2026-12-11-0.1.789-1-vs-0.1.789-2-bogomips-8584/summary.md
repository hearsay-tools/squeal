# Idle daemon memory: 0.1.789-1 vs 0.1.789-2

Machine: AMD EPYC, BogoMIPS 8583.8 (family 26 model 68), 4 vCPU, 7.8 GiB, kernel 6.8.0-117-generic, ldd (Ubuntu GLIBC 2.39-0ubuntu8.8) 2.39. Node v26.13.0. SHA-256 2474/2448/2461 MiB/s. Started 2026-12-11T08:46:35.554Z, ended 2026-12-11T10:03:00.713Z.

Reading 1: 120 s after the last daemon's idle GC following the work; reading 2: 300 s after reading 1. MiB; PSS from smaps_rollup, RssAnon from status, classes from smaps (mem.mjs).

## size-l

### Reading 1 (idle GC + after-gc)

| MiB, median (range) | 0.1.789 (runs 2, daemons 2) |
|---|---:|
| Daemon PSS | 220.4 (200.6–240.2) |
| Daemon RSS | 264.9 (245.1–284.7) |
| Daemon RssAnon | 202.2 (182.4–222.0) |
|   V8 heaps (anon below 0x4000_0000_0000, code range) | 57.8 (57.6–57.9) |
|   WebAssembly memory | 1.9 (1.9–1.9) |
|   glibc main arena ([heap]) | 84.3 (64.4–104.2) |
|   glibc thread arenas | 49.9 (49.8–49.9) |
|   other native anon (mmapped malloc chunks, stacks) | 8.1 (8.0–8.1) |
|   file-backed PSS (node binary, libraries) | 18.2 (18.2–18.2) |
| Daemon's child processes but store processes, PSS | 0.0 (0.0–0.0) |
| Store processes, PSS | 88.9 (88.1–89.7) |
| Total PSS (daemons, children, store processes) | 309.3 (290.4–328.3) |
| Total PSS per worktree | 309.3 (290.4–328.3) |

### Reading 2 (5 min later)

| MiB, median (range) | 0.1.789 (runs 2, daemons 2) |
|---|---:|
| Daemon PSS | 226.6 (206.5–246.6) |
| Daemon RSS | 271.1 (251.0–291.1) |
| Daemon RssAnon | 208.4 (188.3–228.4) |
|   V8 heaps (anon below 0x4000_0000_0000, code range) | 63.9 (63.8–64.0) |
|   WebAssembly memory | 1.9 (1.9–1.9) |
|   glibc main arena ([heap]) | 84.3 (64.4–104.2) |
|   glibc thread arenas | 49.9 (49.8–49.9) |
|   other native anon (mmapped malloc chunks, stacks) | 8.1 (8.0–8.1) |
|   file-backed PSS (node binary, libraries) | 18.2 (18.2–18.2) |
| Daemon's child processes but store processes, PSS | 0.0 (0.0–0.0) |
| Store processes, PSS | 87.3 (85.9–88.6) |
| Total PSS (daemons, children, store processes) | 313.9 (295.2–332.5) |
| Total PSS per worktree | 313.9 (295.2–332.5) |

## wt-3

### Reading 1 (idle GC + after-gc)

| MiB, median (range) | 0.1.789 (runs 2, daemons 6) |
|---|---:|
| Daemon PSS | 152.4 (143.1–201.3) |
| Daemon RSS | 206.0 (196.7–255.0) |
| Daemon RssAnon | 143.5 (134.1–192.3) |
|   V8 heaps (anon below 0x4000_0000_0000, code range) | 44.7 (42.7–46.0) |
|   WebAssembly memory | 1.8 (1.8–1.9) |
|   glibc main arena ([heap]) | 43.1 (40.4–55.8) |
|   glibc thread arenas | 42.9 (30.9–79.9) |
|   other native anon (mmapped malloc chunks, stacks) | 10.1 (8.1–17.5) |
|   file-backed PSS (node binary, libraries) | 9.0 (9.0–9.0) |
| Daemon's child processes but store processes, PSS | 0.0 (0.0–0.0) |
| Store processes, PSS | 69.3 (68.0–70.6) |
| Total PSS (daemons, children, store processes) | 561.3 (553.5–569.2) |
| Total PSS per worktree | 187.1 (184.5–189.7) |

### Reading 2 (5 min later)

| MiB, median (range) | 0.1.789 (runs 2, daemons 6) |
|---|---:|
| Daemon PSS | 151.9 (143.6–201.8) |
| Daemon RSS | 205.6 (197.2–255.4) |
| Daemon RssAnon | 143.0 (134.6–192.8) |
|   V8 heaps (anon below 0x4000_0000_0000, code range) | 43.9 (43.5–44.9) |
|   WebAssembly memory | 1.8 (1.8–1.9) |
|   glibc main arena ([heap]) | 43.1 (40.4–55.8) |
|   glibc thread arenas | 42.9 (30.9–79.9) |
|   other native anon (mmapped malloc chunks, stacks) | 10.1 (8.1–17.5) |
|   file-backed PSS (node binary, libraries) | 9.0 (8.9–9.0) |
| Daemon's child processes but store processes, PSS | 0.0 (0.0–0.0) |
| Store processes, PSS | 69.8 (68.5–71.1) |
| Total PSS (daemons, children, store processes) | 560.7 (550.0–571.4) |
| Total PSS per worktree | 186.9 (183.3–190.5) |

## squeal

### Reading 1 (idle GC + after-gc)

| MiB, median (range) | 0.1.789 (runs 2, daemons 2) |
|---|---:|
| Daemon PSS | 343.7 (342.3–345.2) |
| Daemon RSS | 388.3 (386.8–389.8) |
| Daemon RssAnon | 325.0 (323.6–326.4) |
|   V8 heaps (anon below 0x4000_0000_0000, code range) | 143.2 (143.1–143.3) |
|   WebAssembly memory | 3.6 (3.6–3.6) |
|   glibc main arena ([heap]) | 125.9 (124.5–127.2) |
|   glibc thread arenas | 40.6 (37.4–43.9) |
|   other native anon (mmapped malloc chunks, stacks) | 11.4 (8.1–14.7) |
|   file-backed PSS (node binary, libraries) | 18.7 (18.7–18.8) |
| Daemon's child processes but store processes, PSS | 0.0 (0.0–0.0) |
| Store processes, PSS | 88.6 (88.5–88.7) |
| Total PSS (daemons, children, store processes) | 432.3 (430.9–433.7) |
| Total PSS per worktree | 432.3 (430.9–433.7) |

### Reading 2 (5 min later)

| MiB, median (range) | 0.1.789 (runs 2, daemons 2) |
|---|---:|
| Daemon PSS | 349.5 (347.8–351.2) |
| Daemon RSS | 394.1 (392.4–395.9) |
| Daemon RssAnon | 330.8 (329.2–332.5) |
|   V8 heaps (anon below 0x4000_0000_0000, code range) | 149.0 (148.7–149.4) |
|   WebAssembly memory | 3.6 (3.6–3.6) |
|   glibc main arena ([heap]) | 125.9 (124.5–127.2) |
|   glibc thread arenas | 40.6 (37.4–43.9) |
|   other native anon (mmapped malloc chunks, stacks) | 11.4 (8.1–14.7) |
|   file-backed PSS (node binary, libraries) | 18.7 (18.7–18.8) |
| Daemon's child processes but store processes, PSS | 0.0 (0.0–0.0) |
| Store processes, PSS | 87.3 (87.2–87.3) |
| Total PSS (daemons, children, store processes) | 436.8 (435.1–438.5) |
| Total PSS per worktree | 436.8 (435.1–438.5) |

## Runs

### size-l@0.1.789-1

Work 451 s, run --all 146 s (exit 0), sessions exit 0. Daemon node: /home/user/.nvm/versions/node/v26.13.0/bin/node.

| Daemon | idle GC after its session | GC line | PSS before GC | after GC | reading 1 | reading 2 |
|---|---:|---|---:|---:|---:|---:|
| wt0 (266268) | 60 s | squeal daemon: no tier for 60 s: a last-resort GC took private memory from 305 to 228 MiB in a 38 ms pause | 318.5 | 242.2 | 200.6 | 206.5 |

Other lines within 10 s of the idle GC:

- `266268: squeal daemon: idle: gave back the page cache of 3 SQLite connections`

Reading 1, MiB:

| Process | Daemon PSS | Daemon RSS | Daemon RssAnon | V8 heaps (anon below 0x4000_0000_0000, code range) | WebAssembly memory | glibc main arena ([heap]) | glibc thread arenas | other native anon (mmapped malloc chunks, stacks) | file-backed PSS (node binary, libraries) | Daemon's child processes but store processes, PSS |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| daemon wt0 | 200.6 | 245.1 | 182.4 | 57.9 | 1.9 | 64.4 | 49.8 | 8.0 | 18.2 | 0.0 |
| store process .git:code | 89.7 | 132.2 | 74.3 | 24.8 | 0.0 | 9.0 | 30.3 | 9.7 | 15.4 |  |

Total PSS 290.4 MiB; per worktree 290.4 MiB; store processes 1.

Reading 2, MiB:

| Process | Daemon PSS | Daemon RSS | Daemon RssAnon | V8 heaps (anon below 0x4000_0000_0000, code range) | WebAssembly memory | glibc main arena ([heap]) | glibc thread arenas | other native anon (mmapped malloc chunks, stacks) | file-backed PSS (node binary, libraries) | Daemon's child processes but store processes, PSS |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| daemon wt0 | 206.5 | 251.0 | 188.3 | 63.8 | 1.9 | 64.4 | 49.8 | 8.0 | 18.2 | 0.0 |
| store process .git:code | 88.6 | 131.1 | 73.2 | 23.8 | 0.0 | 9.0 | 30.3 | 9.7 | 15.4 |  |

Total PSS 295.2 MiB; per worktree 295.2 MiB; store processes 1.

Anonymous mappings over 1 MiB, daemon wt0, reading 1 (first 15 by size):

| Start | Size | Perms | Class | Anon MiB |
|---|---:|---|---|---:|
| 0f31c000 | 64.6 | rw-p | glibcMain | 64.4 |
| 7d9114000000 | 43.4 | rw-p | glibcArena | 13.6 |
| 7d9118000000 | 10.4 | rw-p | glibcArena | 10.2 |
| 7d9124000000 | 8.0 | rw-p | glibcArena | 7.4 |
| 7d8e9c000000 | 6.3 | rw-p | glibcArena | 6.3 |
| 7d91653cf000 | 6.1 | rw-p | nativeMmap | 6.1 |
| 7d911c000000 | 4.8 | rw-p | glibcArena | 4.7 |
| 7d9120000000 | 4.4 | rw-p | glibcArena | 4.4 |
| 7d9138000000 | 509.8 | rwxp | v8 | 4.4 |
| 7d9110000000 | 3.3 | rw-p | glibcArena | 2.9 |
| 7d8c98000000 | 32.0 | rw-p | wasm | 1.9 |
| 379b0c540000 | 1.3 | rw-p | v8 | 1.3 |
| 7d9168ec8000 | 1.1 | rw-p | nativeMmap | 1.0 |

### size-l@0.1.789-2

Work 474 s, run --all 162 s (exit 0), sessions exit 0. Daemon node: /home/user/.nvm/versions/node/v26.13.0/bin/node.

| Daemon | idle GC after its session | GC line | PSS before GC | after GC | reading 1 | reading 2 |
|---|---:|---|---:|---:|---:|---:|
| wt0 (303944) | 62 s | squeal daemon: no tier for 60 s: a last-resort GC took private memory from 349 to 251 MiB in a 47 ms pause | 363.3 | 264.9 | 240.2 | 246.6 |

Other lines within 10 s of the idle GC:

- `303944: squeal daemon: idle: gave back the page cache of 3 SQLite connections`

Reading 1, MiB:

| Process | Daemon PSS | Daemon RSS | Daemon RssAnon | V8 heaps (anon below 0x4000_0000_0000, code range) | WebAssembly memory | glibc main arena ([heap]) | glibc thread arenas | other native anon (mmapped malloc chunks, stacks) | file-backed PSS (node binary, libraries) | Daemon's child processes but store processes, PSS |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| daemon wt0 | 240.2 | 284.7 | 222.0 | 57.6 | 1.9 | 104.2 | 49.9 | 8.1 | 18.2 | 0.0 |
| store process .git:code | 88.1 | 130.6 | 72.7 | 20.7 | 0.0 | 9.8 | 32.1 | 9.8 | 15.4 |  |

Total PSS 328.3 MiB; per worktree 328.3 MiB; store processes 1.

Reading 2, MiB:

| Process | Daemon PSS | Daemon RSS | Daemon RssAnon | V8 heaps (anon below 0x4000_0000_0000, code range) | WebAssembly memory | glibc main arena ([heap]) | glibc thread arenas | other native anon (mmapped malloc chunks, stacks) | file-backed PSS (node binary, libraries) | Daemon's child processes but store processes, PSS |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| daemon wt0 | 246.6 | 291.1 | 228.4 | 64.0 | 1.9 | 104.2 | 49.9 | 8.1 | 18.2 | 0.0 |
| store process .git:code | 85.9 | 128.5 | 70.6 | 18.6 | 0.0 | 9.8 | 32.1 | 9.8 | 15.4 |  |

Total PSS 332.5 MiB; per worktree 332.5 MiB; store processes 1.

Anonymous mappings over 1 MiB, daemon wt0, reading 1 (first 15 by size):

| Start | Size | Perms | Class | Anon MiB |
|---|---:|---|---|---:|
| 2ba53000 | 110.6 | rw-p | glibcMain | 104.2 |
| 754760000000 | 44.6 | rw-p | glibcArena | 14.3 |
| 7549a8000000 | 10.3 | rw-p | glibcArena | 10.2 |
| 7549a4000000 | 8.0 | rw-p | glibcArena | 7.4 |
| 754724000000 | 6.3 | rw-p | glibcArena | 6.3 |
| 7549ec3cf000 | 6.1 | rw-p | nativeMmap | 6.1 |
| 7549a0000000 | 4.7 | rw-p | glibcArena | 4.6 |
| 7549c0000000 | 509.8 | rwxp | v8 | 4.4 |
| 7549ac000000 | 4.2 | rw-p | glibcArena | 4.0 |
| 754998000000 | 3.2 | rw-p | glibcArena | 2.8 |
| 754520000000 | 32.0 | rw-p | wasm | 1.9 |
| 257411780000 | 1.3 | rw-p | v8 | 1.3 |
| 7549efecf000 | 1.1 | rw-p | nativeMmap | 1.0 |

### squeal@0.1.789-1

Work 46 s, baseline settled true in 46 s (waiting for nothing). Daemon node: /home/user/.nvm/versions/node/v26.13.0/bin/node.

| Daemon | idle GC after its session | GC line | PSS before GC | after GC | reading 1 | reading 2 |
|---|---:|---|---:|---:|---:|---:|
| wt0 (397805) | 56 s | squeal daemon: no tier for 60 s: a last-resort GC took private memory from 805 to 500 MiB in a 81 ms pause | 819.8 | 514.6 | 345.2 | 351.2 |

Other lines within 10 s of the idle GC:

- `397805: squeal daemon: idle: gave back the page cache of 2 SQLite connections`

Reading 1, MiB:

| Process | Daemon PSS | Daemon RSS | Daemon RssAnon | V8 heaps (anon below 0x4000_0000_0000, code range) | WebAssembly memory | glibc main arena ([heap]) | glibc thread arenas | other native anon (mmapped malloc chunks, stacks) | file-backed PSS (node binary, libraries) | Daemon's child processes but store processes, PSS |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| daemon wt0 | 345.2 | 389.8 | 326.4 | 143.3 | 3.6 | 127.2 | 43.9 | 8.1 | 18.8 | 0.0 |
| store process .git:code | 88.5 | 131.1 | 73.3 | 29.7 | 0.0 | 6.7 | 26.7 | 9.7 | 15.2 |  |

Total PSS 433.7 MiB; per worktree 433.7 MiB; store processes 1.

Reading 2, MiB:

| Process | Daemon PSS | Daemon RSS | Daemon RssAnon | V8 heaps (anon below 0x4000_0000_0000, code range) | WebAssembly memory | glibc main arena ([heap]) | glibc thread arenas | other native anon (mmapped malloc chunks, stacks) | file-backed PSS (node binary, libraries) | Daemon's child processes but store processes, PSS |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| daemon wt0 | 351.2 | 395.9 | 332.5 | 149.4 | 3.6 | 127.2 | 43.9 | 8.1 | 18.8 | 0.0 |
| store process .git:code | 87.3 | 129.9 | 72.0 | 28.5 | 0.0 | 6.7 | 26.7 | 9.7 | 15.2 |  |

Total PSS 438.5 MiB; per worktree 438.5 MiB; store processes 1.

Anonymous mappings over 1 MiB, daemon wt0, reading 1 (first 15 by size):

| Start | Size | Perms | Class | Anon MiB |
|---|---:|---|---|---:|
| 23f5c000 | 130.6 | rw-p | glibcMain | 127.2 |
| 739e84000000 | 12.0 | rw-p | glibcArena | 11.8 |
| 739e7c000000 | 9.6 | rw-p | glibcArena | 9.0 |
| 739c3c000000 | 8.9 | rw-p | glibcArena | 6.7 |
| 739e80000000 | 6.4 | rw-p | glibcArena | 6.4 |
| 739e74000000 | 6.4 | rw-p | glibcArena | 6.3 |
| 739e8a3d0000 | 6.1 | rw-p | nativeMmap | 6.1 |
| 7399f8000000 | 32.0 | rw-p | wasm | 3.6 |
| 739e78000000 | 2.7 | rw-p | glibcArena | 2.7 |
| 739e9b000000 | 509.5 | rwxp | v8 | 2.1 |
| e8dbeac0000 | 1.8 | rw-p | v8 | 1.8 |
| 324929f80000 | 1.3 | rw-p | v8 | 1.3 |
| 2ef4aa240000 | 1.3 | rw-p | v8 | 1.3 |
| 739ec9cb0000 | 1.1 | rw-p | nativeMmap | 1.0 |

### squeal@0.1.789-2

Work 37 s, baseline settled true in 36 s (waiting for nothing). Daemon node: /home/user/.nvm/versions/node/v26.13.0/bin/node.

| Daemon | idle GC after its session | GC line | PSS before GC | after GC | reading 1 | reading 2 |
|---|---:|---|---:|---:|---:|---:|
| wt0 (402809) | 54 s | squeal daemon: no tier for 60 s: a last-resort GC took private memory from 749 to 496 MiB in a 63 ms pause | 763.7 | 510.3 | 342.3 | 347.8 |

Other lines within 10 s of the idle GC:

- `402809: squeal daemon: idle: gave back the page cache of 2 SQLite connections`

Reading 1, MiB:

| Process | Daemon PSS | Daemon RSS | Daemon RssAnon | V8 heaps (anon below 0x4000_0000_0000, code range) | WebAssembly memory | glibc main arena ([heap]) | glibc thread arenas | other native anon (mmapped malloc chunks, stacks) | file-backed PSS (node binary, libraries) | Daemon's child processes but store processes, PSS |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| daemon wt0 | 342.3 | 386.8 | 323.6 | 143.1 | 3.6 | 124.5 | 37.4 | 14.7 | 18.7 | 0.0 |
| store process .git:code | 88.7 | 131.2 | 73.4 | 29.8 | 0.0 | 6.6 | 24.8 | 11.8 | 15.3 |  |

Total PSS 430.9 MiB; per worktree 430.9 MiB; store processes 1.

Reading 2, MiB:

| Process | Daemon PSS | Daemon RSS | Daemon RssAnon | V8 heaps (anon below 0x4000_0000_0000, code range) | WebAssembly memory | glibc main arena ([heap]) | glibc thread arenas | other native anon (mmapped malloc chunks, stacks) | file-backed PSS (node binary, libraries) | Daemon's child processes but store processes, PSS |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| daemon wt0 | 347.8 | 392.4 | 329.2 | 148.7 | 3.6 | 124.5 | 37.4 | 14.7 | 18.7 | 0.0 |
| store process .git:code | 87.2 | 129.7 | 72.0 | 28.4 | 0.0 | 6.6 | 24.8 | 11.8 | 15.3 |  |

Total PSS 435.1 MiB; per worktree 435.1 MiB; store processes 1.

Anonymous mappings over 1 MiB, daemon wt0, reading 1 (first 15 by size):

| Start | Size | Perms | Class | Anon MiB |
|---|---:|---|---|---:|
| 3d302000 | 126.7 | rw-p | glibcMain | 124.5 |
| 70ba879ea000 | 12.7 | rw-p | nativeMmap | 12.7 |
| 70ba90000000 | 11.9 | rw-p | glibcArena | 11.7 |
| 70ba8c000000 | 10.3 | rw-p | glibcArena | 9.6 |
| 70b848000000 | 8.8 | rw-p | glibcArena | 7.1 |
| 70ba94000000 | 5.7 | rw-p | glibcArena | 5.4 |
| 70b608000000 | 32.0 | rw-p | wasm | 3.6 |
| 70ba80000000 | 2.8 | rw-p | glibcArena | 2.7 |
| 70baa8000000 | 509.8 | rwxp | v8 | 2.1 |
| 26f279a80000 | 1.8 | rw-p | v8 | 1.8 |
| 231323000000 | 1.3 | rw-p | v8 | 1.3 |
| 259a9280000 | 1.3 | rw-p | v8 | 1.3 |
| 70bad78ed000 | 1.1 | rw-p | nativeMmap | 1.0 |

### wt-3@0.1.789-1

Work 333 s, run --all 34 s (exit 0), sessions exit 0/0/0. Daemon node: /home/user/.nvm/versions/node/v26.13.0/bin/node.

| Daemon | idle GC after its session | GC line | PSS before GC | after GC | reading 1 | reading 2 |
|---|---:|---|---:|---:|---:|---:|
| wt0 (369736) | 60 s | squeal daemon: no tier for 60 s: a last-resort GC took private memory from 244 to 192 MiB in a 19 ms pause | 250.4 | 198.6 | 187.6 | 186.8 |
| wt1 (373466) | 60 s | squeal daemon: no tier for 60 s: a last-resort GC took private memory from 156 to 153 MiB in a 19 ms pause | n/a | 159.3 | 147.1 | 145.8 |
| wt2 (373525) | 61 s | squeal daemon: no tier for 60 s: a last-resort GC took private memory from 160 to 154 MiB in a 17 ms pause | 167.4 | 160.8 | 150.7 | 148.9 |

Other lines within 10 s of the idle GC:

- `369736: squeal daemon: idle: gave back the page cache of 3 SQLite connections`
- `373466: squeal daemon: idle: gave back the page cache of 3 SQLite connections`
- `373525: squeal daemon: idle: gave back the page cache of 3 SQLite connections`

Reading 1, MiB:

| Process | Daemon PSS | Daemon RSS | Daemon RssAnon | V8 heaps (anon below 0x4000_0000_0000, code range) | WebAssembly memory | glibc main arena ([heap]) | glibc thread arenas | other native anon (mmapped malloc chunks, stacks) | file-backed PSS (node binary, libraries) | Daemon's child processes but store processes, PSS |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| daemon wt0 | 187.6 | 241.3 | 178.6 | 45.1 | 1.9 | 43.3 | 79.9 | 8.1 | 9.0 | 0.0 |
| daemon wt1 | 147.1 | 200.8 | 138.2 | 45.0 | 1.8 | 42.5 | 38.4 | 10.1 | 9.0 | 0.0 |
| daemon wt2 | 150.7 | 204.3 | 141.7 | 46.0 | 1.8 | 42.9 | 40.6 | 10.1 | 9.0 | 0.0 |
| store process .git:code | 68.0 | 117.8 | 60.0 | 23.2 | 0.0 | 6.6 | 20.1 | 9.7 | 8.0 |  |

Total PSS 553.5 MiB; per worktree 184.5 MiB; store processes 1.

Reading 2, MiB:

| Process | Daemon PSS | Daemon RSS | Daemon RssAnon | V8 heaps (anon below 0x4000_0000_0000, code range) | WebAssembly memory | glibc main arena ([heap]) | glibc thread arenas | other native anon (mmapped malloc chunks, stacks) | file-backed PSS (node binary, libraries) | Daemon's child processes but store processes, PSS |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| daemon wt0 | 186.8 | 240.5 | 177.8 | 44.3 | 1.9 | 43.3 | 79.9 | 8.1 | 9.0 | 0.0 |
| daemon wt1 | 145.8 | 199.5 | 136.8 | 43.7 | 1.8 | 42.5 | 38.4 | 10.1 | 9.0 | 0.0 |
| daemon wt2 | 148.9 | 202.6 | 140.0 | 44.2 | 1.8 | 42.9 | 40.6 | 10.1 | 9.0 | 0.0 |
| store process .git:code | 68.5 | 118.3 | 60.5 | 23.7 | 0.0 | 6.6 | 20.1 | 9.7 | 8.0 |  |

Total PSS 550.0 MiB; per worktree 183.3 MiB; store processes 1.

Anonymous mappings over 1 MiB, daemon wt0, reading 1 (first 15 by size):

| Start | Size | Perms | Class | Anon MiB |
|---|---:|---|---|---:|
| 787fdc000000 | 45.3 | rw-p | glibcArena | 45.2 |
| 2386f000 | 50.1 | rw-p | glibcMain | 43.3 |
| 78821c000000 | 10.3 | rw-p | glibcArena | 10.1 |
| 788220000000 | 7.9 | rw-p | glibcArena | 7.3 |
| 7882293d0000 | 6.1 | rw-p | nativeMmap | 6.1 |
| 787f9c000000 | 6.1 | rw-p | glibcArena | 6.0 |
| 788224000000 | 4.8 | rw-p | glibcArena | 4.8 |
| 78823a000000 | 509.5 | rwxp | v8 | 4.4 |
| 788214000000 | 4.0 | rw-p | glibcArena | 3.6 |
| 788218000000 | 2.7 | rw-p | glibcArena | 2.7 |
| 787d98000000 | 32.0 | rw-p | wasm | 1.9 |
| 36310940000 | 1.3 | rw-p | v8 | 1.3 |
| 7882690f0000 | 1.1 | rw-p | nativeMmap | 1.0 |

### wt-3@0.1.789-2

Work 324 s, run --all 36 s (exit 0), sessions exit 0/0/0. Daemon node: /home/user/.nvm/versions/node/v26.13.0/bin/node.

| Daemon | idle GC after its session | GC line | PSS before GC | after GC | reading 1 | reading 2 |
|---|---:|---|---:|---:|---:|---:|
| wt0 (342186) | 64 s | squeal daemon: no tier for 60 s: a last-resort GC took private memory from 210 to 209 MiB in a 17 ms pause | 216.0 | 215.3 | 201.3 | 201.8 |
| wt1 (346249) | 63 s | squeal daemon: no tier for 60 s: a last-resort GC took private memory from 226 to 155 MiB in a 39 ms pause | n/a | 161.0 | 154.2 | 154.9 |
| wt2 (346308) | 62 s | squeal daemon: no tier for 60 s: a last-resort GC took private memory from 211 to 151 MiB in a 24 ms pause | 217.7 | 158.2 | 143.1 | 143.6 |

Other lines within 10 s of the idle GC:

- `342186: squeal daemon: idle: gave back the page cache of 3 SQLite connections`
- `346249: squeal daemon: idle: gave back the page cache of 3 SQLite connections`
- `346308: squeal daemon: idle: gave back the page cache of 3 SQLite connections`

Reading 1, MiB:

| Process | Daemon PSS | Daemon RSS | Daemon RssAnon | V8 heaps (anon below 0x4000_0000_0000, code range) | WebAssembly memory | glibc main arena ([heap]) | glibc thread arenas | other native anon (mmapped malloc chunks, stacks) | file-backed PSS (node binary, libraries) | Daemon's child processes but store processes, PSS |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| daemon wt0 | 201.3 | 255.0 | 192.3 | 44.4 | 1.9 | 55.8 | 77.7 | 12.2 | 9.0 | 0.0 |
| daemon wt1 | 154.2 | 207.7 | 145.2 | 42.7 | 1.8 | 45.1 | 45.1 | 10.1 | 9.0 | 0.0 |
| daemon wt2 | 143.1 | 196.7 | 134.1 | 43.1 | 1.8 | 40.4 | 30.9 | 17.5 | 9.0 | 0.0 |
| store process .git:code | 70.6 | 120.4 | 62.6 | 25.2 | 0.0 | 7.0 | 20.3 | 9.8 | 8.0 |  |

Total PSS 569.2 MiB; per worktree 189.7 MiB; store processes 1.

Reading 2, MiB:

| Process | Daemon PSS | Daemon RSS | Daemon RssAnon | V8 heaps (anon below 0x4000_0000_0000, code range) | WebAssembly memory | glibc main arena ([heap]) | glibc thread arenas | other native anon (mmapped malloc chunks, stacks) | file-backed PSS (node binary, libraries) | Daemon's child processes but store processes, PSS |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| daemon wt0 | 201.8 | 255.4 | 192.8 | 44.9 | 1.9 | 55.8 | 77.7 | 12.2 | 9.0 | 0.0 |
| daemon wt1 | 154.9 | 208.5 | 146.0 | 43.5 | 1.8 | 45.1 | 45.1 | 10.1 | 8.9 | 0.0 |
| daemon wt2 | 143.6 | 197.2 | 134.6 | 43.6 | 1.8 | 40.4 | 30.9 | 17.5 | 9.0 | 0.0 |
| store process .git:code | 71.1 | 120.9 | 63.1 | 25.6 | 0.0 | 7.0 | 20.3 | 9.8 | 8.0 |  |

Total PSS 571.4 MiB; per worktree 190.5 MiB; store processes 1.

Anonymous mappings over 1 MiB, daemon wt0, reading 1 (first 15 by size):

| Start | Size | Perms | Class | Anon MiB |
|---|---:|---|---|---:|
| 17c41000 | 59.3 | rw-p | glibcMain | 55.8 |
| 7862ec000000 | 47.0 | rw-p | glibcArena | 46.5 |
| 78652b9ea000 | 10.3 | rw-p | nativeMmap | 10.2 |
| 786534000000 | 10.2 | rw-p | glibcArena | 10.1 |
| 786530000000 | 8.0 | rw-p | glibcArena | 7.4 |
| 7862b0000000 | 6.3 | rw-p | glibcArena | 6.2 |
| 786538000000 | 4.6 | rw-p | glibcArena | 4.5 |
| 78654c000000 | 509.8 | rwxp | v8 | 4.2 |
| 786524000000 | 2.7 | rw-p | glibcArena | 2.7 |
| 7860ac000000 | 32.0 | rw-p | wasm | 1.9 |
| 2314de580000 | 1.3 | rw-p | v8 | 1.3 |
| 78657b2f0000 | 1.1 | rw-p | nativeMmap | 1.0 |

