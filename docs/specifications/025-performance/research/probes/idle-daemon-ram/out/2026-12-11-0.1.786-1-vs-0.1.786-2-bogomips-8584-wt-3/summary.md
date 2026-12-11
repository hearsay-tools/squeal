# Idle daemon memory: 0.1.786-1 vs 0.1.786-2

Machine: AMD EPYC, BogoMIPS 8583.8 (family 26 model 68), 4 vCPU, 7.8 GiB, kernel 6.8.0-117-generic, ldd (Ubuntu GLIBC 2.39-0ubuntu8.8) 2.39. Node v26.13.0. SHA-256 2500/2532/2535 MiB/s. Started 2026-12-11T08:17:17.877Z, ended 2026-12-11T08:44:06.426Z.

Reading 1: 120 s after the last daemon's idle GC following the work; reading 2: 300 s after reading 1. MiB; PSS from smaps_rollup, RssAnon from status, classes from smaps (mem.mjs).

## wt-3

### Reading 1 (idle GC + after-gc)

| MiB, median (range) | 0.1.786 (runs 2, daemons 6) |
|---|---:|
| Daemon PSS | 172.5 (153.4–201.8) |
| Daemon RSS | 226.0 (207.0–255.4) |
| Daemon RssAnon | 163.5 (144.5–192.7) |
|   V8 heaps (anon below 0x4000_0000_0000, code range) | 44.4 (42.8–48.0) |
|   WebAssembly memory | 1.8 (1.8–1.9) |
|   glibc main arena ([heap]) | 48.4 (45.4–64.4) |
|   glibc thread arenas | 42.5 (38.0–78.3) |
|   other native anon (mmapped malloc chunks, stacks) | 16.0 (14.0–16.5) |
|   file-backed PSS (node binary, libraries) | 9.0 (8.9–9.0) |
| Daemon's child processes but store processes, PSS | 0.0 (0.0–0.0) |
| Store processes, PSS | 75.5 (75.1–76.0) |
| Total PSS (daemons, children, store processes) | 598.1 (582.8–613.4) |
| Total PSS per worktree | 199.4 (194.3–204.5) |

### Reading 2 (5 min later)

| MiB, median (range) | 0.1.786 (runs 2, daemons 6) |
|---|---:|
| Daemon PSS | 171.5 (154.7–201.4) |
| Daemon RSS | 225.1 (208.4–255.1) |
| Daemon RssAnon | 162.6 (145.8–192.4) |
|   V8 heaps (anon below 0x4000_0000_0000, code range) | 45.0 (43.8–47.8) |
|   WebAssembly memory | 1.8 (1.8–1.9) |
|   glibc main arena ([heap]) | 48.4 (45.4–64.4) |
|   glibc thread arenas | 42.5 (38.0–78.3) |
|   other native anon (mmapped malloc chunks, stacks) | 16.0 (14.0–16.5) |
|   file-backed PSS (node binary, libraries) | 9.0 (8.9–9.0) |
| Daemon's child processes but store processes, PSS | 0.0 (0.0–0.0) |
| Store processes, PSS | 75.2 (75.1–75.3) |
| Total PSS (daemons, children, store processes) | 598.9 (585.0–612.7) |
| Total PSS per worktree | 199.6 (195.0–204.2) |

## Runs

### wt-3@0.1.786-1

Work 318 s, run --all 37 s (exit 0), sessions exit 0/0/0. Daemon node: /home/user/.nvm/versions/node/v26.13.0/bin/node.

| Daemon | idle GC after its session | GC line | PSS before GC | after GC | reading 1 | reading 2 |
|---|---:|---|---:|---:|---:|---:|
| wt0 (208786) | 61 s | squeal daemon: no tier for 60 s: a last-resort GC took private memory from 206 to 205 MiB in a 18 ms pause | 212.5 | 211.9 | 201.8 | 201.4 |
| wt1 (213008) | 60 s | squeal daemon: no tier for 60 s: a last-resort GC took private memory from 206 to 155 MiB in a 63 ms pause | n/a | 161.3 | 153.4 | 154.7 |
| wt2 (213067) | 60 s | squeal daemon: no tier for 60 s: a last-resort GC took private memory from 187 to 186 MiB in a 17 ms pause | 193.9 | 193.4 | 183.1 | 181.4 |

Reading 1, MiB:

| Process | Daemon PSS | Daemon RSS | Daemon RssAnon | V8 heaps (anon below 0x4000_0000_0000, code range) | WebAssembly memory | glibc main arena ([heap]) | glibc thread arenas | other native anon (mmapped malloc chunks, stacks) | file-backed PSS (node binary, libraries) | Daemon's child processes but store processes, PSS |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| daemon wt0 | 201.8 | 255.4 | 192.7 | 44.9 | 1.9 | 53.3 | 78.3 | 14.0 | 9.0 | 0.0 |
| daemon wt1 | 153.4 | 207.0 | 144.5 | 42.8 | 1.8 | 45.4 | 38.0 | 16.0 | 9.0 | 0.0 |
| daemon wt2 | 183.1 | 236.7 | 174.1 | 47.1 | 1.8 | 64.4 | 44.4 | 16.0 | 9.0 | 0.0 |
| store process .git:code | 75.1 | 124.9 | 67.1 | 24.5 | 0.0 | 6.6 | 20.0 | 15.7 | 8.0 |  |

Total PSS 613.4 MiB; per worktree 204.5 MiB; store processes 1.

Reading 2, MiB:

| Process | Daemon PSS | Daemon RSS | Daemon RssAnon | V8 heaps (anon below 0x4000_0000_0000, code range) | WebAssembly memory | glibc main arena ([heap]) | glibc thread arenas | other native anon (mmapped malloc chunks, stacks) | file-backed PSS (node binary, libraries) | Daemon's child processes but store processes, PSS |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| daemon wt0 | 201.4 | 255.1 | 192.4 | 44.5 | 1.9 | 53.3 | 78.3 | 14.0 | 9.0 | 0.0 |
| daemon wt1 | 154.7 | 208.4 | 145.8 | 44.1 | 1.8 | 45.4 | 38.0 | 16.0 | 9.0 | 0.0 |
| daemon wt2 | 181.4 | 235.1 | 172.4 | 45.4 | 1.8 | 64.4 | 44.4 | 16.0 | 9.0 | 0.0 |
| store process .git:code | 75.1 | 124.9 | 67.1 | 24.5 | 0.0 | 6.6 | 20.0 | 15.7 | 8.0 |  |

Total PSS 612.7 MiB; per worktree 204.2 MiB; store processes 1.

Anonymous mappings over 1 MiB, daemon wt0, reading 1 (first 15 by size):

| Start | Size | Perms | Class | Anon MiB |
|---|---:|---|---|---:|
| 3a70e000 | 62.0 | rw-p | glibcMain | 53.3 |
| 75c524000000 | 43.8 | rw-p | glibcArena | 43.8 |
| 75c762dfa000 | 12.0 | rw-p | nativeMmap | 12.0 |
| 75c764000000 | 10.2 | rw-p | glibcArena | 10.0 |
| 75c768000000 | 7.9 | rw-p | glibcArena | 7.3 |
| 75c2e0000000 | 6.1 | rw-p | glibcArena | 6.1 |
| 75c76c000000 | 4.5 | rw-p | glibcArena | 4.5 |
| 75c784000000 | 509.8 | rwxp | v8 | 4.3 |
| 75c770000000 | 3.6 | rw-p | glibcArena | 3.5 |
| 75c75c000000 | 2.8 | rw-p | glibcArena | 2.7 |
| 75c2e4000000 | 32.0 | rw-p | wasm | 1.9 |
| 8ef7cb00000 | 1.2 | rw-p | v8 | 1.2 |
| 75c7b2ef0000 | 1.1 | rw-p | nativeMmap | 1.0 |

### wt-3@0.1.786-2

Work 313 s, run --all 36 s (exit 0), sessions exit 0/0/0. Daemon node: /home/user/.nvm/versions/node/v26.13.0/bin/node.

| Daemon | idle GC after its session | GC line | PSS before GC | after GC | reading 1 | reading 2 |
|---|---:|---|---:|---:|---:|---:|
| wt0 (236659) | 62 s | squeal daemon: no tier for 60 s: a last-resort GC took private memory from 226 to 184 MiB in a 27 ms pause | 232.9 | 190.2 | 184.3 | 187.5 |
| wt1 (240338) | 61 s | squeal daemon: no tier for 60 s: a last-resort GC took private memory from 218 to 161 MiB in a 36 ms pause | 224.0 | 167.2 | 160.7 | 160.6 |
| wt2 (240391) | 64 s | squeal daemon: no tier for 60 s: a last-resort GC took private memory from 150 to 148 MiB in a 21 ms pause | 155.9 | 154.9 | 161.8 | 161.6 |

Reading 1, MiB:

| Process | Daemon PSS | Daemon RSS | Daemon RssAnon | V8 heaps (anon below 0x4000_0000_0000, code range) | WebAssembly memory | glibc main arena ([heap]) | glibc thread arenas | other native anon (mmapped malloc chunks, stacks) | file-backed PSS (node binary, libraries) | Daemon's child processes but store processes, PSS |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| daemon wt0 | 184.3 | 238.0 | 175.3 | 43.2 | 1.9 | 47.7 | 65.7 | 16.5 | 9.0 | 0.0 |
| daemon wt1 | 160.7 | 214.3 | 151.8 | 44.0 | 1.8 | 49.1 | 40.5 | 16.0 | 9.0 | 0.0 |
| daemon wt2 | 161.8 | 215.3 | 152.9 | 48.0 | 1.8 | 46.9 | 39.8 | 16.0 | 8.9 | 0.0 |
| store process .git:code | 76.0 | 125.7 | 68.0 | 25.2 | 0.0 | 7.0 | 19.7 | 15.7 | 8.0 |  |

Total PSS 582.8 MiB; per worktree 194.3 MiB; store processes 1.

Reading 2, MiB:

| Process | Daemon PSS | Daemon RSS | Daemon RssAnon | V8 heaps (anon below 0x4000_0000_0000, code range) | WebAssembly memory | glibc main arena ([heap]) | glibc thread arenas | other native anon (mmapped malloc chunks, stacks) | file-backed PSS (node binary, libraries) | Daemon's child processes but store processes, PSS |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| daemon wt0 | 187.5 | 241.2 | 178.4 | 46.3 | 1.9 | 47.7 | 65.7 | 16.5 | 9.0 | 0.0 |
| daemon wt1 | 160.6 | 214.2 | 151.6 | 43.8 | 1.8 | 49.1 | 40.5 | 16.0 | 9.0 | 0.0 |
| daemon wt2 | 161.6 | 215.2 | 152.7 | 47.8 | 1.8 | 46.9 | 39.8 | 16.0 | 8.9 | 0.0 |
| store process .git:code | 75.3 | 125.1 | 67.3 | 24.6 | 0.0 | 7.0 | 19.7 | 15.7 | 8.0 |  |

Total PSS 585.0 MiB; per worktree 195.0 MiB; store processes 1.

Anonymous mappings over 1 MiB, daemon wt0, reading 1 (first 15 by size):

| Start | Size | Perms | Class | Anon MiB |
|---|---:|---|---|---:|
| 11612000 | 51.9 | rw-p | glibcMain | 47.7 |
| 7ef364000000 | 39.2 | rw-p | glibcArena | 39.1 |
| 7ef5a33fc000 | 14.5 | rw-p | nativeMmap | 14.5 |
| 7ef5b0000000 | 10.3 | rw-p | glibcArena | 10.2 |
| 7ef328000000 | 6.4 | rw-p | glibcArena | 6.3 |
| 7ef5a8000000 | 5.0 | rw-p | glibcArena | 4.9 |
| 7ef5c4000000 | 509.8 | rwxp | v8 | 4.1 |
| 7ef59c000000 | 2.8 | rw-p | glibcArena | 2.7 |
| 7ef5ac000000 | 2.0 | rw-p | glibcArena | 2.0 |
| 7ef124000000 | 32.0 | rw-p | wasm | 1.9 |
| 3b1e768c0000 | 1.2 | rw-p | v8 | 1.2 |
| 7ef5f3d0f000 | 1.1 | rw-p | nativeMmap | 1.0 |

