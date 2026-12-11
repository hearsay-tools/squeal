# Idle daemon memory: 0.1.786-1 vs 0.1.786-2

Machine: AMD EPYC, BogoMIPS 8583.8 (family 26 model 68), 4 vCPU, 7.8 GiB, kernel 6.8.0-117-generic, ldd (Ubuntu GLIBC 2.39-0ubuntu8.8) 2.39. Node v26.13.0. SHA-256 2332/2324/2373 MiB/s. Started 2026-12-11T07:14:56.605Z, ended 2026-12-11T08:15:23.020Z.

Reading 1: 120 s after the last daemon's idle GC following the work; reading 2: 300 s after reading 1. MiB; PSS from smaps_rollup, RssAnon from status, classes from smaps (mem.mjs).

## squeal

### Reading 1 (idle GC + after-gc)

| MiB, median (range) | 0.1.786 (runs 2, daemons 2) |
|---|---:|
| Daemon PSS | 363.2 (352.4–373.9) |
| Daemon RSS | 407.8 (396.9–418.6) |
| Daemon RssAnon | 344.5 (333.8–355.3) |
|   V8 heaps (anon below 0x4000_0000_0000, code range) | 160.4 (151.7–169.1) |
|   WebAssembly memory | 3.6 (3.6–3.6) |
|   glibc main arena ([heap]) | 122.3 (120.2–124.4) |
|   glibc thread arenas | 43.9 (43.8–44.0) |
|   other native anon (mmapped malloc chunks, stacks) | 14.0 (14.0–14.0) |
|   file-backed PSS (node binary, libraries) | 18.6 (18.6–18.7) |
| Daemon's child processes but store processes, PSS | 0.0 (0.0–0.0) |
| Store processes, PSS | 112.5 (112.4–112.6) |
| Total PSS (daemons, children, store processes) | 475.7 (465.0–486.3) |
| Total PSS per worktree | 475.7 (465.0–486.3) |

### Reading 2 (5 min later)

| MiB, median (range) | 0.1.786 (runs 2, daemons 2) |
|---|---:|
| Daemon PSS | 358.7 (351.4–366.1) |
| Daemon RSS | 403.4 (395.9–410.8) |
| Daemon RssAnon | 340.1 (332.8–347.4) |
|   V8 heaps (anon below 0x4000_0000_0000, code range) | 155.9 (150.5–161.2) |
|   WebAssembly memory | 3.6 (3.6–3.6) |
|   glibc main arena ([heap]) | 122.3 (120.2–124.4) |
|   glibc thread arenas | 44.0 (43.8–44.2) |
|   other native anon (mmapped malloc chunks, stacks) | 14.0 (14.0–14.0) |
|   file-backed PSS (node binary, libraries) | 18.7 (18.6–18.7) |
| Daemon's child processes but store processes, PSS | 0.0 (0.0–0.0) |
| Store processes, PSS | 111.4 (111.1–111.6) |
| Total PSS (daemons, children, store processes) | 470.1 (463.0–477.2) |
| Total PSS per worktree | 470.1 (463.0–477.2) |

## Runs

### squeal@0.1.786-1

Work 62 s, baseline settled true in 62 s (waiting for nothing). Daemon node: /home/user/.nvm/versions/node/v26.13.0/bin/node.

| Daemon | idle GC after its session | GC line | PSS before GC | after GC | reading 1 | reading 2 |
|---|---:|---|---:|---:|---:|---:|
| wt0 (199919) | 55 s | squeal daemon: no tier for 60 s: a last-resort GC took private memory from 674 to 494 MiB in a 82 ms pause | 688.7 | 508.2 | 373.9 | 366.1 |

Reading 1, MiB:

| Process | Daemon PSS | Daemon RSS | Daemon RssAnon | V8 heaps (anon below 0x4000_0000_0000, code range) | WebAssembly memory | glibc main arena ([heap]) | glibc thread arenas | other native anon (mmapped malloc chunks, stacks) | file-backed PSS (node binary, libraries) | Daemon's child processes but store processes, PSS |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| daemon wt0 | 373.9 | 418.6 | 355.3 | 169.1 | 3.6 | 124.4 | 43.8 | 14.0 | 18.7 | 0.0 |
| store process .git:code | 112.4 | 154.9 | 97.2 | 29.8 | 0.0 | 6.8 | 44.5 | 15.7 | 15.3 |  |

Total PSS 486.3 MiB; per worktree 486.3 MiB; store processes 1.

Reading 2, MiB:

| Process | Daemon PSS | Daemon RSS | Daemon RssAnon | V8 heaps (anon below 0x4000_0000_0000, code range) | WebAssembly memory | glibc main arena ([heap]) | glibc thread arenas | other native anon (mmapped malloc chunks, stacks) | file-backed PSS (node binary, libraries) | Daemon's child processes but store processes, PSS |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| daemon wt0 | 366.1 | 410.8 | 347.4 | 161.2 | 3.6 | 124.4 | 43.8 | 14.0 | 18.7 | 0.0 |
| store process .git:code | 111.1 | 153.6 | 95.9 | 28.5 | 0.0 | 6.8 | 44.5 | 15.7 | 15.2 |  |

Total PSS 477.2 MiB; per worktree 477.2 MiB; store processes 1.

Anonymous mappings over 1 MiB, daemon wt0, reading 1 (first 15 by size):

| Start | Size | Perms | Class | Anon MiB |
|---|---:|---|---|---:|
| 36773000 | 126.4 | rw-p | glibcMain | 124.4 |
| 7687e05f5000 | 12.0 | rw-p | nativeMmap | 12.0 |
| 768790000000 | 11.6 | rw-p | glibcArena | 11.5 |
| 768798000000 | 10.1 | rw-p | glibcArena | 9.5 |
| 768554000000 | 8.7 | rw-p | glibcArena | 7.9 |
| 7687a0000000 | 7.1 | rw-p | glibcArena | 7.1 |
| 20dedc340000 | 4.8 | rw-p | v8 | 4.8 |
| 270cc8e00000 | 4.8 | rw-p | v8 | 4.8 |
| 76879c000000 | 4.3 | rw-p | glibcArena | 4.3 |
| 768314000000 | 32.0 | rw-p | wasm | 3.6 |
| 76878c000000 | 2.8 | rw-p | glibcArena | 2.7 |
| 7687b4000000 | 509.8 | rwxp | v8 | 2.3 |
| 605a0780000 | 1.8 | rw-p | v8 | 1.8 |
| 4af3e00000 | 1.3 | rw-p | v8 | 1.3 |
| 1f6762e00000 | 1.2 | rw-p | v8 | 1.2 |

### squeal@0.1.786-2

Work 84 s, baseline settled true in 83 s (waiting for nothing). Daemon node: /home/user/.nvm/versions/node/v26.13.0/bin/node.

| Daemon | idle GC after its session | GC line | PSS before GC | after GC | reading 1 | reading 2 |
|---|---:|---|---:|---:|---:|---:|
| wt0 (192363) | 53 s | squeal daemon: no tier for 60 s: a last-resort GC took private memory from 780 to 494 MiB in a 93 ms pause | 793.8 | 508.5 | 352.4 | 351.4 |

Reading 1, MiB:

| Process | Daemon PSS | Daemon RSS | Daemon RssAnon | V8 heaps (anon below 0x4000_0000_0000, code range) | WebAssembly memory | glibc main arena ([heap]) | glibc thread arenas | other native anon (mmapped malloc chunks, stacks) | file-backed PSS (node binary, libraries) | Daemon's child processes but store processes, PSS |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| daemon wt0 | 352.4 | 396.9 | 333.8 | 151.7 | 3.6 | 120.2 | 44.0 | 14.0 | 18.6 | 0.0 |
| store process .git:code | 112.6 | 155.1 | 97.4 | 29.7 | 0.0 | 6.7 | 44.9 | 15.7 | 15.3 |  |

Total PSS 465.0 MiB; per worktree 465.0 MiB; store processes 1.

Reading 2, MiB:

| Process | Daemon PSS | Daemon RSS | Daemon RssAnon | V8 heaps (anon below 0x4000_0000_0000, code range) | WebAssembly memory | glibc main arena ([heap]) | glibc thread arenas | other native anon (mmapped malloc chunks, stacks) | file-backed PSS (node binary, libraries) | Daemon's child processes but store processes, PSS |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| daemon wt0 | 351.4 | 395.9 | 332.8 | 150.5 | 3.6 | 120.2 | 44.2 | 14.0 | 18.6 | 0.0 |
| store process .git:code | 111.6 | 154.1 | 96.3 | 28.7 | 0.0 | 6.7 | 44.9 | 15.7 | 15.3 |  |

Total PSS 463.0 MiB; per worktree 463.0 MiB; store processes 1.

Anonymous mappings over 1 MiB, daemon wt0, reading 1 (first 15 by size):

| Start | Size | Perms | Class | Anon MiB |
|---|---:|---|---|---:|
| 35456000 | 122.4 | rw-p | glibcMain | 120.2 |
| 7997255f6000 | 12.0 | rw-p | nativeMmap | 12.0 |
| 799720000000 | 11.6 | rw-p | glibcArena | 11.5 |
| 799710000000 | 10.0 | rw-p | glibcArena | 9.3 |
| 7994d8000000 | 8.2 | rw-p | glibcArena | 7.1 |
| 799718000000 | 6.7 | rw-p | glibcArena | 6.7 |
| 79971c000000 | 5.9 | rw-p | glibcArena | 5.9 |
| 49ed10c0000 | 4.8 | rw-p | v8 | 4.8 |
| 170a89080000 | 4.8 | rw-p | v8 | 4.8 |
| 799294000000 | 32.0 | rw-p | wasm | 3.6 |
| 799714000000 | 2.7 | rw-p | glibcArena | 2.7 |
| 799736800000 | 509.5 | rwxp | v8 | 2.1 |
| 3ee612340000 | 1.8 | rw-p | v8 | 1.8 |
| 305eb4080000 | 1.3 | rw-p | v8 | 1.3 |
| 2ec7bf140000 | 1.2 | rw-p | v8 | 1.2 |

