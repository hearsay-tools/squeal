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

