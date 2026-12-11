### wt-3@0.1.795

Work 351 s, run --all 42 s (exit 0), sessions exit 0/0/0. Daemon node: /home/user/.nvm/versions/node/v26.13.0/bin/node.

| Daemon | idle GC after its session | GC line | PSS before GC | after GC | reading 1 | reading 2 |
|---|---:|---|---:|---:|---:|---:|
| wt0 (84007) | 64 s | squeal daemon: no tier for 60 s: a last-resort GC took private memory from 169 to 168 MiB in a 24 ms pause | 175.2 | 174.4 | 166.8 | 167.2 |
| wt1 (88200) | 61 s | squeal daemon: no tier for 60 s: a last-resort GC took private memory from 142 to 141 MiB in a 29 ms pause | n/a | 147.5 | 137.3 | 138.4 |
| wt2 (88260) | 63 s | squeal daemon: no tier for 60 s: a last-resort GC took private memory from 231 to 139 MiB in a 44 ms pause | 237.8 | 145.3 | 150.6 | 149.4 |

Other lines within 10 s of the idle GC:

- `84007: squeal daemon: idle: gave back the page cache of 3 SQLite connections`
- `88200: squeal daemon: idle: gave back the page cache of 3 SQLite connections`
- `88260: squeal daemon: idle: gave back the page cache of 3 SQLite connections`

Reading 1, MiB:

| Process | Daemon PSS | Daemon RSS | Daemon RssAnon | V8 heaps (anon below 0x4000_0000_0000, code range) | WebAssembly memory | glibc main arena ([heap]) | glibc thread arenas | other native anon (mmapped malloc chunks, stacks) | file-backed PSS (node binary, libraries) | Daemon's child processes but store processes, PSS |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| daemon wt0 | 166.8 | 220.4 | 157.8 | 45.1 | 1.9 | 90.5 | 11.9 | 8.1 | 9.0 | 0.0 |
| daemon wt1 | 137.3 | 190.9 | 128.3 | 43.2 | 1.8 | 60.6 | 12.3 | 10.1 | 9.0 | 0.0 |
| daemon wt2 | 150.6 | 204.1 | 141.6 | 59.0 | 1.8 | 62.9 | 7.4 | 10.1 | 9.0 | 0.0 |
| store process .git:code | 64.1 | 113.9 | 56.1 | 24.2 | 0.0 | 10.1 | 11.7 | 9.8 | 8.0 |  |

Total PSS 518.8 MiB; per worktree 172.9 MiB; store processes 1.

Reading 2, MiB:

| Process | Daemon PSS | Daemon RSS | Daemon RssAnon | V8 heaps (anon below 0x4000_0000_0000, code range) | WebAssembly memory | glibc main arena ([heap]) | glibc thread arenas | other native anon (mmapped malloc chunks, stacks) | file-backed PSS (node binary, libraries) | Daemon's child processes but store processes, PSS |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| daemon wt0 | 167.2 | 220.8 | 158.2 | 45.4 | 1.9 | 90.5 | 11.9 | 8.1 | 9.0 | 0.0 |
| daemon wt1 | 138.4 | 191.9 | 129.4 | 44.2 | 1.8 | 60.6 | 12.3 | 10.1 | 8.9 | 0.0 |
| daemon wt2 | 149.4 | 203.0 | 140.4 | 57.8 | 1.8 | 62.9 | 7.4 | 10.1 | 9.0 | 0.0 |
| store process .git:code | 64.5 | 114.4 | 56.5 | 24.7 | 0.0 | 10.1 | 11.7 | 9.8 | 8.0 |  |

Total PSS 519.5 MiB; per worktree 173.2 MiB; store processes 1.

Anonymous mappings over 1 MiB, daemon wt0, reading 1 (first 15 by size):

| Start | Size | Perms | Class | Anon MiB |
|---|---:|---|---|---:|
| 0dc98000 | 93.0 | rw-p | glibcMain | 90.5 |
| 780688000000 | 12.0 | rw-p | glibcArena | 11.9 |
| 78068d5cb000 | 6.1 | rw-p | nativeMmap | 6.1 |
| 780660000000 | 509.8 | rwxp | v8 | 4.3 |
| 7801ee7f0000 | 32.0 | rw-p | wasm | 1.9 |
| 13e598ec0000 | 1.3 | rw-p | v8 | 1.3 |
| 780690cf0000 | 1.1 | rw-p | nativeMmap | 1.0 |

