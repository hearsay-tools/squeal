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

