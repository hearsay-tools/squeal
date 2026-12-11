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

