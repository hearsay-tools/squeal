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

