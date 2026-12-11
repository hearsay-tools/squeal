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

