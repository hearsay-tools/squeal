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

