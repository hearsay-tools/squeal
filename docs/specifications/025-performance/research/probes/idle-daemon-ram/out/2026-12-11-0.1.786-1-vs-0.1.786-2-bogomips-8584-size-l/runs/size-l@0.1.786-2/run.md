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

