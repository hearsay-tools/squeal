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

