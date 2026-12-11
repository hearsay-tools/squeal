# Idle daemon memory: 0.1.786-1 vs 0.1.786-2

Machine: AMD EPYC, BogoMIPS 8583.8 (family 26 model 68), 4 vCPU, 7.8 GiB, kernel 6.8.0-117-generic, ldd (Ubuntu GLIBC 2.39-0ubuntu8.8) 2.39. Node v26.13.0. SHA-256 2396/2417/2379 MiB/s. Started 2026-12-11T06:13:23.924Z, ended running.

Reading 1: 120 s after the last daemon's idle GC following the work; reading 2: 300 s after reading 1. MiB; PSS from smaps_rollup, RssAnon from status, classes from smaps (mem.mjs).

## size-l

### Reading 1 (idle GC + after-gc)

| MiB, median (range) | 0.1.786 (runs 2, daemons 2) |
|---|---:|
| Daemon PSS | 261.2 (260.7–261.8) |
| Daemon RSS | 305.8 (305.3–306.2) |
| Daemon RssAnon | 243.0 (242.4–243.6) |
|   V8 heaps (anon below 0x4000_0000_0000, code range) | 58.3 (57.9–58.7) |
|   WebAssembly memory | 1.9 (1.9–1.9) |
|   glibc main arena ([heap]) | 95.7 (90.9–100.5) |
|   glibc thread arenas | 72.8 (68.2–77.4) |
|   other native anon (mmapped malloc chunks, stacks) | 14.0 (14.0–14.0) |
|   file-backed PSS (node binary, libraries) | 18.2 (18.2–18.2) |
| Daemon's child processes but store processes, PSS | 0.0 (0.0–0.0) |
| Store processes, PSS | 102.3 (100.6–104.0) |
| Total PSS (daemons, children, store processes) | 363.6 (362.5–364.7) |
| Total PSS per worktree | 363.6 (362.5–364.7) |

### Reading 2 (5 min later)

| MiB, median (range) | 0.1.786 (runs 2, daemons 2) |
|---|---:|
| Daemon PSS | 265.7 (263.5–267.9) |
| Daemon RSS | 310.2 (307.9–312.5) |
| Daemon RssAnon | 247.5 (245.3–249.7) |
|   V8 heaps (anon below 0x4000_0000_0000, code range) | 62.7 (60.4–65.1) |
|   WebAssembly memory | 1.9 (1.9–1.9) |
|   glibc main arena ([heap]) | 95.7 (90.9–100.5) |
|   glibc thread arenas | 72.8 (68.2–77.4) |
|   other native anon (mmapped malloc chunks, stacks) | 14.0 (14.0–14.0) |
|   file-backed PSS (node binary, libraries) | 18.2 (18.2–18.2) |
| Daemon's child processes but store processes, PSS | 0.0 (0.0–0.0) |
| Store processes, PSS | 101.4 (99.6–103.3) |
| Total PSS (daemons, children, store processes) | 367.1 (363.0–371.2) |
| Total PSS per worktree | 367.1 (363.0–371.2) |

## Runs

### size-l@0.1.786-1

Work 494 s, run --all 184 s (exit 0), sessions exit 0. Daemon node: /home/user/.nvm/versions/node/v26.13.0/bin/node.

| Daemon | idle GC after its session | GC line | PSS before GC | after GC | reading 1 | reading 2 |
|---|---:|---|---:|---:|---:|---:|
| wt0 (12146) | 63 s | squeal daemon: no tier for 60 s: a last-resort GC took private memory from 384 to 283 MiB in a 36 ms pause | 398.0 | 296.5 | 261.8 | 263.5 |

Reading 1, MiB:

| Process | Daemon PSS | Daemon RSS | Daemon RssAnon | V8 heaps (anon below 0x4000_0000_0000, code range) | WebAssembly memory | glibc main arena ([heap]) | glibc thread arenas | other native anon (mmapped malloc chunks, stacks) | file-backed PSS (node binary, libraries) | Daemon's child processes but store processes, PSS |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| daemon wt0 | 261.8 | 306.2 | 243.6 | 58.7 | 1.9 | 100.5 | 68.2 | 14.0 | 18.2 | 0.0 |
| store process .git:code | 100.6 | 143.1 | 85.2 | 27.4 | 0.0 | 9.6 | 32.1 | 15.7 | 15.4 |  |

Total PSS 362.5 MiB; per worktree 362.5 MiB; store processes 1.

Reading 2, MiB:

| Process | Daemon PSS | Daemon RSS | Daemon RssAnon | V8 heaps (anon below 0x4000_0000_0000, code range) | WebAssembly memory | glibc main arena ([heap]) | glibc thread arenas | other native anon (mmapped malloc chunks, stacks) | file-backed PSS (node binary, libraries) | Daemon's child processes but store processes, PSS |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| daemon wt0 | 263.5 | 307.9 | 245.3 | 60.4 | 1.9 | 100.5 | 68.2 | 14.0 | 18.2 | 0.0 |
| store process .git:code | 99.6 | 142.0 | 84.1 | 26.4 | 0.0 | 9.6 | 32.1 | 15.7 | 15.4 |  |

Total PSS 363.0 MiB; per worktree 363.0 MiB; store processes 1.

Anonymous mappings over 1 MiB, daemon wt0, reading 1 (first 15 by size):

| Start | Size | Perms | Class | Anon MiB |
|---|---:|---|---|---:|
| 28f45000 | 124.4 | rw-p | glibcMain | 100.5 |
| 741edc000000 | 42.9 | rw-p | glibcArena | 31.5 |
| 74212abf8000 | 12.0 | rw-p | nativeMmap | 12.0 |
| 74211c000000 | 10.5 | rw-p | glibcArena | 10.3 |
| 742114000000 | 7.9 | rw-p | glibcArena | 7.3 |
| 741e9c000000 | 6.4 | rw-p | glibcArena | 6.3 |
| 742120000000 | 4.9 | rw-p | glibcArena | 4.9 |
| 742124000000 | 4.7 | rw-p | glibcArena | 4.7 |
| 74213b800000 | 509.5 | rwxp | v8 | 4.4 |
| 742118000000 | 3.3 | rw-p | glibcArena | 2.9 |
| 741c98000000 | 32.0 | rw-p | wasm | 1.9 |
| 29f042c0000 | 1.2 | rw-p | v8 | 1.2 |
| 74216aebc000 | 1.1 | rw-p | nativeMmap | 1.0 |

### size-l@0.1.786-2

Work 486 s, run --all 164 s (exit 0), sessions exit 0. Daemon node: /home/user/.nvm/versions/node/v26.13.0/bin/node.

| Daemon | idle GC after its session | GC line | PSS before GC | after GC | reading 1 | reading 2 |
|---|---:|---|---:|---:|---:|---:|
| wt0 (50354) | 59 s | squeal daemon: no tier for 60 s: a last-resort GC took private memory from 378 to 270 MiB in a 43 ms pause | 391.7 | 284.2 | 260.7 | 267.9 |

Reading 1, MiB:

| Process | Daemon PSS | Daemon RSS | Daemon RssAnon | V8 heaps (anon below 0x4000_0000_0000, code range) | WebAssembly memory | glibc main arena ([heap]) | glibc thread arenas | other native anon (mmapped malloc chunks, stacks) | file-backed PSS (node binary, libraries) | Daemon's child processes but store processes, PSS |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| daemon wt0 | 260.7 | 305.3 | 242.4 | 57.9 | 1.9 | 90.9 | 77.4 | 14.0 | 18.2 | 0.0 |
| store process .git:code | 104.0 | 146.6 | 88.6 | 28.1 | 0.0 | 13.2 | 31.3 | 15.7 | 15.4 |  |

Total PSS 364.7 MiB; per worktree 364.7 MiB; store processes 1.

Reading 2, MiB:

| Process | Daemon PSS | Daemon RSS | Daemon RssAnon | V8 heaps (anon below 0x4000_0000_0000, code range) | WebAssembly memory | glibc main arena ([heap]) | glibc thread arenas | other native anon (mmapped malloc chunks, stacks) | file-backed PSS (node binary, libraries) | Daemon's child processes but store processes, PSS |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| daemon wt0 | 267.9 | 312.5 | 249.7 | 65.1 | 1.9 | 90.9 | 77.4 | 14.0 | 18.2 | 0.0 |
| store process .git:code | 103.3 | 145.8 | 87.9 | 27.3 | 0.0 | 13.2 | 31.3 | 15.7 | 15.4 |  |

Total PSS 371.2 MiB; per worktree 371.2 MiB; store processes 1.

Anonymous mappings over 1 MiB, daemon wt0, reading 1 (first 15 by size):

| Start | Size | Perms | Class | Anon MiB |
|---|---:|---|---|---:|
| 17955000 | 101.9 | rw-p | glibcMain | 90.9 |
| 781b28000000 | 40.6 | rw-p | glibcArena | 40.1 |
| 781d763f8000 | 12.0 | rw-p | nativeMmap | 12.0 |
| 781d68000000 | 10.4 | rw-p | glibcArena | 10.3 |
| 781d70000000 | 7.9 | rw-p | glibcArena | 7.3 |
| 781ae8000000 | 6.4 | rw-p | glibcArena | 6.2 |
| 781d6c000000 | 5.2 | rw-p | glibcArena | 5.1 |
| 781d60000000 | 4.7 | rw-p | glibcArena | 4.7 |
| 781d87000000 | 509.5 | rwxp | v8 | 4.3 |
| 781d64000000 | 3.2 | rw-p | glibcArena | 2.8 |
| 7818e4000000 | 32.0 | rw-p | wasm | 1.9 |
| 23b06d480000 | 1.2 | rw-p | v8 | 1.2 |
| 781db62b2000 | 1.1 | rw-p | nativeMmap | 1.0 |

