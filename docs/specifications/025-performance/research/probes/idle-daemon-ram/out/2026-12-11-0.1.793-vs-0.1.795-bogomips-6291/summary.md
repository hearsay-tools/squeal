# Idle daemon memory: 0.1.793 vs 0.1.795

Machine: AMD EPYC, BogoMIPS 6290.54 (family 26 model 2), 4 vCPU, 7.8 GiB, kernel 6.8.0-117-generic, ldd (Ubuntu GLIBC 2.39-0ubuntu8.8) 2.39. Node v26.13.0. SHA-256 2048/2041/2056 MiB/s. Started 2026-12-11T11:23:35.944Z, ended 2026-12-11T12:42:05.251Z.

Reading 1: 120 s after the last daemon's idle GC following the work; reading 2: 300 s after reading 1. MiB; PSS from smaps_rollup, RssAnon from status, classes from smaps (mem.mjs).

## size-l

### Reading 1 (idle GC + after-gc)

| MiB, median (range) | 0.1.793 (runs 1, daemons 1) | 0.1.795 (runs 1, daemons 1) | Δ 0.1.795 |
|---|---:|---:|---:|
| Daemon PSS | 280.8 | 209.0 | -71.7 |
| Daemon RSS | 325.4 | 253.7 | -71.7 |
| Daemon RssAnon | 262.5 | 190.8 | -71.6 |
|   V8 heaps (anon below 0x4000_0000_0000, code range) | 57.1 | 57.5 | +0.3 |
|   WebAssembly memory | 1.9 | 1.9 | +0.0 |
|   glibc main arena ([heap]) | 105.8 | 110.3 | +4.5 |
|   glibc thread arenas | 89.2 | 12.8 | -76.5 |
|   other native anon (mmapped malloc chunks, stacks) | 8.1 | 8.1 | +0.0 |
|   file-backed PSS (node binary, libraries) | 18.3 | 18.2 | -0.1 |
| Daemon's child processes but store processes, PSS | 0.0 | 0.0 | +0.0 |
| Store processes, PSS | 88.3 | 79.8 | -8.4 |
| Total PSS (daemons, children, store processes) | 369.0 | 288.9 | -80.2 |
| Total PSS per worktree | 369.0 | 288.9 | -80.2 |

### Reading 2 (5 min later)

| MiB, median (range) | 0.1.793 (runs 1, daemons 1) | 0.1.795 (runs 1, daemons 1) | Δ 0.1.795 |
|---|---:|---:|---:|
| Daemon PSS | 282.7 | 215.6 | -67.1 |
| Daemon RSS | 327.3 | 260.2 | -67.1 |
| Daemon RssAnon | 264.4 | 197.4 | -67.0 |
|   V8 heaps (anon below 0x4000_0000_0000, code range) | 59.1 | 64.0 | +4.9 |
|   WebAssembly memory | 1.9 | 1.9 | +0.0 |
|   glibc main arena ([heap]) | 105.8 | 110.3 | +4.5 |
|   glibc thread arenas | 89.2 | 12.8 | -76.5 |
|   other native anon (mmapped malloc chunks, stacks) | 8.1 | 8.1 | +0.0 |
|   file-backed PSS (node binary, libraries) | 18.3 | 18.2 | -0.1 |
| Daemon's child processes but store processes, PSS | 0.0 | 0.0 | +0.0 |
| Store processes, PSS | 86.6 | 78.1 | -8.5 |
| Total PSS (daemons, children, store processes) | 369.3 | 293.7 | -75.6 |
| Total PSS per worktree | 369.3 | 293.7 | -75.6 |

## wt-3

### Reading 1 (idle GC + after-gc)

| MiB, median (range) | 0.1.793 (runs 1, daemons 3) | 0.1.795 (runs 1, daemons 3) | Δ 0.1.795 |
|---|---:|---:|---:|
| Daemon PSS | 172.4 (158.5–208.0) | 150.6 (137.3–166.8) | -21.8 |
| Daemon RSS | 225.9 (212.1–261.7) | 204.1 (190.9–220.4) | -21.8 |
| Daemon RssAnon | 163.4 (149.6–199.0) | 141.6 (128.3–157.8) | -21.8 |
|   V8 heaps (anon below 0x4000_0000_0000, code range) | 48.1 (43.5–58.4) | 45.1 (43.2–59.0) | -3.1 |
|   WebAssembly memory | 1.8 (1.8–1.9) | 1.8 (1.8–1.9) | +0.0 |
|   glibc main arena ([heap]) | 52.2 (51.6–63.6) | 62.9 (60.6–90.5) | +10.7 |
|   glibc thread arenas | 41.6 (41.2–72.0) | 11.9 (7.4–12.3) | -29.7 |
|   other native anon (mmapped malloc chunks, stacks) | 10.1 (10.1–13.1) | 10.1 (8.1–10.1) | -0.0 |
|   file-backed PSS (node binary, libraries) | 8.9 (8.9–9.0) | 9.0 (9.0–9.0) | +0.0 |
| Daemon's child processes but store processes, PSS | 0.0 (0.0–0.0) | 0.0 (0.0–0.0) | +0.0 |
| Store processes, PSS | 69.5 | 64.1 | -5.4 |
| Total PSS (daemons, children, store processes) | 608.4 | 518.8 | -89.6 |
| Total PSS per worktree | 202.8 | 172.9 | -29.9 |

### Reading 2 (5 min later)

| MiB, median (range) | 0.1.793 (runs 1, daemons 3) | 0.1.795 (runs 1, daemons 3) | Δ 0.1.795 |
|---|---:|---:|---:|
| Daemon PSS | 173.0 (159.6–204.7) | 149.4 (138.4–167.2) | -23.6 |
| Daemon RSS | 226.7 (213.1–258.4) | 203.0 (191.9–220.8) | -23.6 |
| Daemon RssAnon | 164.1 (150.6–195.7) | 140.4 (129.4–158.2) | -23.6 |
|   V8 heaps (anon below 0x4000_0000_0000, code range) | 44.8 (44.5–59.0) | 45.4 (44.2–57.8) | +0.7 |
|   WebAssembly memory | 1.8 (1.8–1.9) | 1.8 (1.8–1.9) | +0.0 |
|   glibc main arena ([heap]) | 52.2 (51.6–63.6) | 62.9 (60.6–90.5) | +10.7 |
|   glibc thread arenas | 41.6 (41.2–72.0) | 11.9 (7.4–12.3) | -29.7 |
|   other native anon (mmapped malloc chunks, stacks) | 10.1 (10.1–13.1) | 10.1 (8.1–10.1) | -0.0 |
|   file-backed PSS (node binary, libraries) | 9.0 (8.9–9.0) | 9.0 (8.9–9.0) | +0.0 |
| Daemon's child processes but store processes, PSS | 0.0 (0.0–0.0) | 0.0 (0.0–0.0) | +0.0 |
| Store processes, PSS | 69.9 | 64.5 | -5.4 |
| Total PSS (daemons, children, store processes) | 607.2 | 519.5 | -87.7 |
| Total PSS per worktree | 202.4 | 173.2 | -29.2 |

## squeal

### Reading 1 (idle GC + after-gc)

| MiB, median (range) | 0.1.793 (runs 1, daemons 1) | 0.1.795 (runs 1, daemons 1) | Δ 0.1.795 |
|---|---:|---:|---:|
| Daemon PSS | 338.3 | 320.0 | -18.3 |
| Daemon RSS | 382.9 | 364.6 | -18.3 |
| Daemon RssAnon | 319.6 | 301.5 | -18.1 |
|   V8 heaps (anon below 0x4000_0000_0000, code range) | 143.8 | 144.2 | +0.4 |
|   WebAssembly memory | 3.6 | 3.6 | +0.0 |
|   glibc main arena ([heap]) | 120.2 | 131.5 | +11.3 |
|   glibc thread arenas | 43.6 | 13.9 | -29.7 |
|   other native anon (mmapped malloc chunks, stacks) | 8.1 | 8.1 | -0.0 |
|   file-backed PSS (node binary, libraries) | 18.7 | 18.4 | -0.3 |
| Daemon's child processes but store processes, PSS | 0.0 | 0.0 | +0.0 |
| Store processes, PSS | 89.0 | 84.1 | -4.9 |
| Total PSS (daemons, children, store processes) | 427.3 | 404.1 | -23.2 |
| Total PSS per worktree | 427.3 | 404.1 | -23.2 |

### Reading 2 (5 min later)

| MiB, median (range) | 0.1.793 (runs 1, daemons 1) | 0.1.795 (runs 1, daemons 1) | Δ 0.1.795 |
|---|---:|---:|---:|
| Daemon PSS | 342.2 | 325.3 | -16.9 |
| Daemon RSS | 386.8 | 370.0 | -16.8 |
| Daemon RssAnon | 323.5 | 306.9 | -16.6 |
|   V8 heaps (anon below 0x4000_0000_0000, code range) | 147.7 | 149.5 | +1.9 |
|   WebAssembly memory | 3.6 | 3.6 | +0.0 |
|   glibc main arena ([heap]) | 120.2 | 131.5 | +11.3 |
|   glibc thread arenas | 43.6 | 13.9 | -29.7 |
|   other native anon (mmapped malloc chunks, stacks) | 8.1 | 8.1 | -0.0 |
|   file-backed PSS (node binary, libraries) | 18.7 | 18.4 | -0.3 |
| Daemon's child processes but store processes, PSS | 0.0 | 0.0 | +0.0 |
| Store processes, PSS | 87.6 | 83.2 | -4.4 |
| Total PSS (daemons, children, store processes) | 429.8 | 408.5 | -21.2 |
| Total PSS per worktree | 429.8 | 408.5 | -21.2 |

## Runs

### size-l@0.1.793

Work 468 s, run --all 148 s (exit 0), sessions exit 0. Daemon node: /home/user/.nvm/versions/node/v26.13.0/bin/node.

| Daemon | idle GC after its session | GC line | PSS before GC | after GC | reading 1 | reading 2 |
|---|---:|---|---:|---:|---:|---:|
| wt0 (7991) | 63 s | squeal daemon: no tier for 60 s: a last-resort GC took private memory from 398 to 313 MiB in a 39 ms pause | 412.5 | 336.9 | 280.8 | 282.7 |

Other lines within 10 s of the idle GC:

- `7991: squeal daemon: idle: gave back the page cache of 3 SQLite connections`

Reading 1, MiB:

| Process | Daemon PSS | Daemon RSS | Daemon RssAnon | V8 heaps (anon below 0x4000_0000_0000, code range) | WebAssembly memory | glibc main arena ([heap]) | glibc thread arenas | other native anon (mmapped malloc chunks, stacks) | file-backed PSS (node binary, libraries) | Daemon's child processes but store processes, PSS |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| daemon wt0 | 280.8 | 325.4 | 262.5 | 57.1 | 1.9 | 105.8 | 89.2 | 8.1 | 18.3 | 0.0 |
| store process .git:code | 88.3 | 130.7 | 72.8 | 20.4 | 0.0 | 10.7 | 31.7 | 9.7 | 15.5 |  |

Total PSS 369.0 MiB; per worktree 369.0 MiB; store processes 1.

Reading 2, MiB:

| Process | Daemon PSS | Daemon RSS | Daemon RssAnon | V8 heaps (anon below 0x4000_0000_0000, code range) | WebAssembly memory | glibc main arena ([heap]) | glibc thread arenas | other native anon (mmapped malloc chunks, stacks) | file-backed PSS (node binary, libraries) | Daemon's child processes but store processes, PSS |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| daemon wt0 | 282.7 | 327.3 | 264.4 | 59.1 | 1.9 | 105.8 | 89.2 | 8.1 | 18.3 | 0.0 |
| store process .git:code | 86.6 | 129.0 | 71.1 | 18.7 | 0.0 | 10.7 | 31.7 | 9.7 | 15.5 |  |

Total PSS 369.3 MiB; per worktree 369.3 MiB; store processes 1.

Anonymous mappings over 1 MiB, daemon wt0, reading 1 (first 15 by size):

| Start | Size | Perms | Class | Anon MiB |
|---|---:|---|---|---:|
| 20ff0000 | 115.5 | rw-p | glibcMain | 105.8 |
| 743e3c000000 | 43.5 | rw-p | glibcArena | 43.0 |
| 744088000000 | 25.5 | rw-p | glibcArena | 17.4 |
| 74407c000000 | 10.5 | rw-p | glibcArena | 10.4 |
| 743e00000000 | 6.3 | rw-p | glibcArena | 6.3 |
| 7440c85cb000 | 6.1 | rw-p | nativeMmap | 6.1 |
| 744084000000 | 4.6 | rw-p | glibcArena | 4.6 |
| 74409c000000 | 509.8 | rwxp | v8 | 4.4 |
| 744080000000 | 4.4 | rw-p | glibcArena | 4.4 |
| 744074000000 | 3.3 | rw-p | glibcArena | 2.9 |
| 743bfc000000 | 32.0 | rw-p | wasm | 1.9 |
| 3a0eb62c0000 | 1.3 | rw-p | v8 | 1.3 |
| 7440cbcf0000 | 1.1 | rw-p | nativeMmap | 1.0 |

### size-l@0.1.795

Work 470 s, run --all 150 s (exit 0), sessions exit 0. Daemon node: /home/user/.nvm/versions/node/v26.13.0/bin/node.

| Daemon | idle GC after its session | GC line | PSS before GC | after GC | reading 1 | reading 2 |
|---|---:|---|---:|---:|---:|---:|
| wt0 (45951) | 61 s | squeal daemon: no tier for 60 s: a last-resort GC took private memory from 344 to 247 MiB in a 57 ms pause | 357.8 | 268.9 | 209.0 | 215.6 |

Other lines within 10 s of the idle GC:

- `45951: squeal daemon: idle: gave back the page cache of 3 SQLite connections`

Reading 1, MiB:

| Process | Daemon PSS | Daemon RSS | Daemon RssAnon | V8 heaps (anon below 0x4000_0000_0000, code range) | WebAssembly memory | glibc main arena ([heap]) | glibc thread arenas | other native anon (mmapped malloc chunks, stacks) | file-backed PSS (node binary, libraries) | Daemon's child processes but store processes, PSS |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| daemon wt0 | 209.0 | 253.7 | 190.8 | 57.5 | 1.9 | 110.3 | 12.8 | 8.1 | 18.2 | 0.0 |
| store process .git:code | 79.8 | 122.3 | 64.4 | 20.1 | 0.0 | 11.5 | 22.6 | 9.8 | 15.4 |  |

Total PSS 288.9 MiB; per worktree 288.9 MiB; store processes 1.

Reading 2, MiB:

| Process | Daemon PSS | Daemon RSS | Daemon RssAnon | V8 heaps (anon below 0x4000_0000_0000, code range) | WebAssembly memory | glibc main arena ([heap]) | glibc thread arenas | other native anon (mmapped malloc chunks, stacks) | file-backed PSS (node binary, libraries) | Daemon's child processes but store processes, PSS |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| daemon wt0 | 215.6 | 260.2 | 197.4 | 64.0 | 1.9 | 110.3 | 12.8 | 8.1 | 18.2 | 0.0 |
| store process .git:code | 78.1 | 120.5 | 62.7 | 18.4 | 0.0 | 11.5 | 22.6 | 9.8 | 15.4 |  |

Total PSS 293.7 MiB; per worktree 293.7 MiB; store processes 1.

Anonymous mappings over 1 MiB, daemon wt0, reading 1 (first 15 by size):

| Start | Size | Perms | Class | Anon MiB |
|---|---:|---|---|---:|
| 38bc9000 | 124.9 | rw-p | glibcMain | 110.3 |
| 7ec904000000 | 12.8 | rw-p | glibcArena | 12.8 |
| 7ec8cb1e4000 | 6.1 | rw-p | nativeMmap | 6.1 |
| 7ec8db800000 | 509.5 | rwxp | v8 | 4.6 |
| 7ec4685d0000 | 32.0 | rw-p | wasm | 1.9 |
| 3e34d4d80000 | 1.3 | rw-p | v8 | 1.3 |
| 7ec90aaf0000 | 1.1 | rw-p | nativeMmap | 1.0 |

### squeal@0.1.793

Work 70 s, baseline settled true in 70 s (waiting for nothing). Daemon node: /home/user/.nvm/versions/node/v26.13.0/bin/node.

| Daemon | idle GC after its session | GC line | PSS before GC | after GC | reading 1 | reading 2 |
|---|---:|---|---:|---:|---:|---:|
| wt0 (139642) | 49 s | squeal daemon: no tier for 60 s: a last-resort GC took private memory from 644 to 492 MiB in a 114 ms pause | 720.3 | 507.0 | 338.3 | 342.2 |

Other lines within 10 s of the idle GC:

- `139642: squeal daemon: idle: gave back the page cache of 2 SQLite connections`

Reading 1, MiB:

| Process | Daemon PSS | Daemon RSS | Daemon RssAnon | V8 heaps (anon below 0x4000_0000_0000, code range) | WebAssembly memory | glibc main arena ([heap]) | glibc thread arenas | other native anon (mmapped malloc chunks, stacks) | file-backed PSS (node binary, libraries) | Daemon's child processes but store processes, PSS |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| daemon wt0 | 338.3 | 382.9 | 319.6 | 143.8 | 3.6 | 120.2 | 43.6 | 8.1 | 18.7 | 0.0 |
| store process .git:code | 89.0 | 131.5 | 73.7 | 30.0 | 0.0 | 6.7 | 26.9 | 9.8 | 15.3 |  |

Total PSS 427.3 MiB; per worktree 427.3 MiB; store processes 1.

Reading 2, MiB:

| Process | Daemon PSS | Daemon RSS | Daemon RssAnon | V8 heaps (anon below 0x4000_0000_0000, code range) | WebAssembly memory | glibc main arena ([heap]) | glibc thread arenas | other native anon (mmapped malloc chunks, stacks) | file-backed PSS (node binary, libraries) | Daemon's child processes but store processes, PSS |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| daemon wt0 | 342.2 | 386.8 | 323.5 | 147.7 | 3.6 | 120.2 | 43.6 | 8.1 | 18.7 | 0.0 |
| store process .git:code | 87.6 | 130.1 | 72.3 | 28.6 | 0.0 | 6.7 | 26.9 | 9.8 | 15.3 |  |

Total PSS 429.8 MiB; per worktree 429.8 MiB; store processes 1.

Anonymous mappings over 1 MiB, daemon wt0, reading 1 (first 15 by size):

| Start | Size | Perms | Class | Anon MiB |
|---|---:|---|---|---:|
| 1f985000 | 122.6 | rw-p | glibcMain | 120.2 |
| 779bc8000000 | 11.5 | rw-p | glibcArena | 11.3 |
| 779bcc000000 | 9.9 | rw-p | glibcArena | 9.2 |
| 779bc0000000 | 7.0 | rw-p | glibcArena | 7.0 |
| 779988000000 | 8.9 | rw-p | glibcArena | 6.7 |
| 779bd61e4000 | 6.1 | rw-p | nativeMmap | 6.1 |
| 779bd0000000 | 5.8 | rw-p | glibcArena | 5.8 |
| 779744000000 | 32.0 | rw-p | wasm | 3.6 |
| 779bc4000000 | 2.8 | rw-p | glibcArena | 2.7 |
| 779be6800000 | 509.5 | rwxp | v8 | 2.2 |
| 2ef258e80000 | 1.8 | rw-p | v8 | 1.8 |
| d88c4240000 | 1.3 | rw-p | v8 | 1.3 |
| 32d84b400000 | 1.3 | rw-p | v8 | 1.3 |
| 779c15f23000 | 1.1 | rw-p | nativeMmap | 1.0 |

### squeal@0.1.795

Work 57 s, baseline settled true in 57 s (waiting for nothing). Daemon node: /home/user/.nvm/versions/node/v26.13.0/bin/node.

| Daemon | idle GC after its session | GC line | PSS before GC | after GC | reading 1 | reading 2 |
|---|---:|---|---:|---:|---:|---:|
| wt0 (146131) | 49 s | squeal daemon: no tier for 60 s: a last-resort GC took private memory from 749 to 478 MiB in a 142 ms pause | 763.5 | 492.8 | 320.0 | 325.3 |

Other lines within 10 s of the idle GC:

- `146131: squeal daemon: idle: gave back the page cache of 2 SQLite connections`

Reading 1, MiB:

| Process | Daemon PSS | Daemon RSS | Daemon RssAnon | V8 heaps (anon below 0x4000_0000_0000, code range) | WebAssembly memory | glibc main arena ([heap]) | glibc thread arenas | other native anon (mmapped malloc chunks, stacks) | file-backed PSS (node binary, libraries) | Daemon's child processes but store processes, PSS |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| daemon wt0 | 320.0 | 364.6 | 301.5 | 144.2 | 3.6 | 131.5 | 13.9 | 8.1 | 18.4 | 0.0 |
| store process .git:code | 84.1 | 126.7 | 68.9 | 29.8 | 0.0 | 8.9 | 20.0 | 9.7 | 15.2 |  |

Total PSS 404.1 MiB; per worktree 404.1 MiB; store processes 1.

Reading 2, MiB:

| Process | Daemon PSS | Daemon RSS | Daemon RssAnon | V8 heaps (anon below 0x4000_0000_0000, code range) | WebAssembly memory | glibc main arena ([heap]) | glibc thread arenas | other native anon (mmapped malloc chunks, stacks) | file-backed PSS (node binary, libraries) | Daemon's child processes but store processes, PSS |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| daemon wt0 | 325.3 | 370.0 | 306.9 | 149.5 | 3.6 | 131.5 | 13.9 | 8.1 | 18.4 | 0.0 |
| store process .git:code | 83.2 | 125.8 | 68.0 | 28.9 | 0.0 | 8.9 | 20.0 | 9.7 | 15.2 |  |

Total PSS 408.5 MiB; per worktree 408.5 MiB; store processes 1.

Anonymous mappings over 1 MiB, daemon wt0, reading 1 (first 15 by size):

| Start | Size | Perms | Class | Anon MiB |
|---|---:|---|---|---:|
| 3da29000 | 133.7 | rw-p | glibcMain | 131.5 |
| 7546b0000000 | 14.6 | rw-p | glibcArena | 13.9 |
| 7546b4dcb000 | 6.1 | rw-p | nativeMmap | 6.1 |
| 754215ff0000 | 32.0 | rw-p | wasm | 3.6 |
| 754688000000 | 509.8 | rwxp | v8 | 2.1 |
| c58aea80000 | 1.8 | rw-p | v8 | 1.8 |
| 12927aa00000 | 1.3 | rw-p | v8 | 1.3 |
| 25d95c700000 | 1.3 | rw-p | v8 | 1.3 |
| 7546b84f0000 | 1.1 | rw-p | nativeMmap | 1.0 |

### wt-3@0.1.793

Work 362 s, run --all 47 s (exit 0), sessions exit 0/0/0. Daemon node: /home/user/.nvm/versions/node/v26.13.0/bin/node.

| Daemon | idle GC after its session | GC line | PSS before GC | after GC | reading 1 | reading 2 |
|---|---:|---|---:|---:|---:|---:|
| wt0 (111595) | 64 s | squeal daemon: no tier for 60 s: a last-resort GC took private memory from 205 to 204 MiB in a 19 ms pause | 211.7 | 210.8 | 208.0 | 204.7 |
| wt1 (115699) | 59 s | squeal daemon: no tier for 60 s: a last-resort GC took private memory from 163 to 160 MiB in a 28 ms pause | n/a | 166.4 | 158.5 | 159.6 |
| wt2 (115758) | 62 s | squeal daemon: no tier for 60 s: a last-resort GC took private memory from 163 to 162 MiB in a 20 ms pause | 169.5 | 169.0 | 172.4 | 173.0 |

Other lines within 10 s of the idle GC:

- `111595: squeal daemon: idle: gave back the page cache of 3 SQLite connections`
- `115699: squeal daemon: hook writes: 2 taken, queue wait p95 1 ms max 1 ms`
- `115699: squeal daemon: code store: last minute: 6 batches through the store process, 0 written here (none running 0, refused 0, lost 0, hung and ended 0), 0 failed`
- `115699: squeal daemon: idle: gave back the page cache of 3 SQLite connections`
- `115758: squeal daemon: idle: gave back the page cache of 3 SQLite connections`

Reading 1, MiB:

| Process | Daemon PSS | Daemon RSS | Daemon RssAnon | V8 heaps (anon below 0x4000_0000_0000, code range) | WebAssembly memory | glibc main arena ([heap]) | glibc thread arenas | other native anon (mmapped malloc chunks, stacks) | file-backed PSS (node binary, libraries) | Daemon's child processes but store processes, PSS |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| daemon wt0 | 208.0 | 261.7 | 199.0 | 48.1 | 1.9 | 63.6 | 72.0 | 13.1 | 9.0 | 0.0 |
| daemon wt1 | 158.5 | 212.1 | 149.6 | 43.5 | 1.8 | 52.2 | 41.6 | 10.1 | 8.9 | 0.0 |
| daemon wt2 | 172.4 | 225.9 | 163.4 | 58.4 | 1.8 | 51.6 | 41.2 | 10.1 | 8.9 | 0.0 |
| store process .git:code | 69.5 | 119.2 | 61.5 | 24.2 | 0.0 | 7.1 | 20.0 | 9.8 | 8.0 |  |

Total PSS 608.4 MiB; per worktree 202.8 MiB; store processes 1.

Reading 2, MiB:

| Process | Daemon PSS | Daemon RSS | Daemon RssAnon | V8 heaps (anon below 0x4000_0000_0000, code range) | WebAssembly memory | glibc main arena ([heap]) | glibc thread arenas | other native anon (mmapped malloc chunks, stacks) | file-backed PSS (node binary, libraries) | Daemon's child processes but store processes, PSS |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| daemon wt0 | 204.7 | 258.4 | 195.7 | 44.8 | 1.9 | 63.6 | 72.0 | 13.1 | 9.0 | 0.0 |
| daemon wt1 | 159.6 | 213.1 | 150.6 | 44.5 | 1.8 | 52.2 | 41.6 | 10.1 | 8.9 | 0.0 |
| daemon wt2 | 173.0 | 226.7 | 164.1 | 59.0 | 1.8 | 51.6 | 41.2 | 10.1 | 9.0 | 0.0 |
| store process .git:code | 69.9 | 119.7 | 61.9 | 24.6 | 0.0 | 7.1 | 20.1 | 9.8 | 8.0 |  |

Total PSS 607.2 MiB; per worktree 202.4 MiB; store processes 1.

Anonymous mappings over 1 MiB, daemon wt0, reading 1 (first 15 by size):

| Start | Size | Perms | Class | Anon MiB |
|---|---:|---|---|---:|
| 39b06000 | 67.0 | rw-p | glibcMain | 63.6 |
| 77e5b0000000 | 41.5 | rw-p | glibcArena | 41.5 |
| 77e7ef9e8000 | 11.1 | rw-p | nativeMmap | 11.1 |
| 77e7fc000000 | 10.2 | rw-p | glibcArena | 10.1 |
| 77e7f8000000 | 8.0 | rw-p | glibcArena | 7.2 |
| 77e574000000 | 6.2 | rw-p | glibcArena | 6.1 |
| 77e810000000 | 509.8 | rwxp | v8 | 4.4 |
| 77e7f4000000 | 4.2 | rw-p | glibcArena | 4.1 |
| 77e7e8000000 | 2.7 | rw-p | glibcArena | 2.7 |
| 77e370000000 | 32.0 | rw-p | wasm | 1.9 |
| 14f833800000 | 1.3 | rw-p | v8 | 1.3 |
| 77e83f6f0000 | 1.1 | rw-p | nativeMmap | 1.0 |

### wt-3@0.1.795

Work 351 s, run --all 42 s (exit 0), sessions exit 0/0/0. Daemon node: /home/user/.nvm/versions/node/v26.13.0/bin/node.

| Daemon | idle GC after its session | GC line | PSS before GC | after GC | reading 1 | reading 2 |
|---|---:|---|---:|---:|---:|---:|
| wt0 (84007) | 64 s | squeal daemon: no tier for 60 s: a last-resort GC took private memory from 169 to 168 MiB in a 24 ms pause | 175.2 | 174.4 | 166.8 | 167.2 |
| wt1 (88200) | 61 s | squeal daemon: no tier for 60 s: a last-resort GC took private memory from 142 to 141 MiB in a 29 ms pause | n/a | 147.5 | 137.3 | 138.4 |
| wt2 (88260) | 63 s | squeal daemon: no tier for 60 s: a last-resort GC took private memory from 231 to 139 MiB in a 44 ms pause | 237.8 | 145.3 | 150.6 | 149.4 |

Other lines within 10 s of the idle GC:

- `84007: squeal daemon: idle: gave back the page cache of 3 SQLite connections`
- `88200: squeal daemon: idle: gave back the page cache of 3 SQLite connections`
- `88260: squeal daemon: idle: gave back the page cache of 3 SQLite connections`

Reading 1, MiB:

| Process | Daemon PSS | Daemon RSS | Daemon RssAnon | V8 heaps (anon below 0x4000_0000_0000, code range) | WebAssembly memory | glibc main arena ([heap]) | glibc thread arenas | other native anon (mmapped malloc chunks, stacks) | file-backed PSS (node binary, libraries) | Daemon's child processes but store processes, PSS |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| daemon wt0 | 166.8 | 220.4 | 157.8 | 45.1 | 1.9 | 90.5 | 11.9 | 8.1 | 9.0 | 0.0 |
| daemon wt1 | 137.3 | 190.9 | 128.3 | 43.2 | 1.8 | 60.6 | 12.3 | 10.1 | 9.0 | 0.0 |
| daemon wt2 | 150.6 | 204.1 | 141.6 | 59.0 | 1.8 | 62.9 | 7.4 | 10.1 | 9.0 | 0.0 |
| store process .git:code | 64.1 | 113.9 | 56.1 | 24.2 | 0.0 | 10.1 | 11.7 | 9.8 | 8.0 |  |

Total PSS 518.8 MiB; per worktree 172.9 MiB; store processes 1.

Reading 2, MiB:

| Process | Daemon PSS | Daemon RSS | Daemon RssAnon | V8 heaps (anon below 0x4000_0000_0000, code range) | WebAssembly memory | glibc main arena ([heap]) | glibc thread arenas | other native anon (mmapped malloc chunks, stacks) | file-backed PSS (node binary, libraries) | Daemon's child processes but store processes, PSS |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| daemon wt0 | 167.2 | 220.8 | 158.2 | 45.4 | 1.9 | 90.5 | 11.9 | 8.1 | 9.0 | 0.0 |
| daemon wt1 | 138.4 | 191.9 | 129.4 | 44.2 | 1.8 | 60.6 | 12.3 | 10.1 | 8.9 | 0.0 |
| daemon wt2 | 149.4 | 203.0 | 140.4 | 57.8 | 1.8 | 62.9 | 7.4 | 10.1 | 9.0 | 0.0 |
| store process .git:code | 64.5 | 114.4 | 56.5 | 24.7 | 0.0 | 10.1 | 11.7 | 9.8 | 8.0 |  |

Total PSS 519.5 MiB; per worktree 173.2 MiB; store processes 1.

Anonymous mappings over 1 MiB, daemon wt0, reading 1 (first 15 by size):

| Start | Size | Perms | Class | Anon MiB |
|---|---:|---|---|---:|
| 0dc98000 | 93.0 | rw-p | glibcMain | 90.5 |
| 780688000000 | 12.0 | rw-p | glibcArena | 11.9 |
| 78068d5cb000 | 6.1 | rw-p | nativeMmap | 6.1 |
| 780660000000 | 509.8 | rwxp | v8 | 4.3 |
| 7801ee7f0000 | 32.0 | rw-p | wasm | 1.9 |
| 13e598ec0000 | 1.3 | rw-p | v8 | 1.3 |
| 780690cf0000 | 1.1 | rw-p | nativeMmap | 1.0 |

