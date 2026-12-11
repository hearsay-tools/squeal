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

