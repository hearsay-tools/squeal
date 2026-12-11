### squeal@0.1.789-2

Work 37 s, baseline settled true in 36 s (waiting for nothing). Daemon node: /home/user/.nvm/versions/node/v26.13.0/bin/node.

| Daemon | idle GC after its session | GC line | PSS before GC | after GC | reading 1 | reading 2 |
|---|---:|---|---:|---:|---:|---:|
| wt0 (402809) | 54 s | squeal daemon: no tier for 60 s: a last-resort GC took private memory from 749 to 496 MiB in a 63 ms pause | 763.7 | 510.3 | 342.3 | 347.8 |

Other lines within 10 s of the idle GC:

- `402809: squeal daemon: idle: gave back the page cache of 2 SQLite connections`

Reading 1, MiB:

| Process | Daemon PSS | Daemon RSS | Daemon RssAnon | V8 heaps (anon below 0x4000_0000_0000, code range) | WebAssembly memory | glibc main arena ([heap]) | glibc thread arenas | other native anon (mmapped malloc chunks, stacks) | file-backed PSS (node binary, libraries) | Daemon's child processes but store processes, PSS |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| daemon wt0 | 342.3 | 386.8 | 323.6 | 143.1 | 3.6 | 124.5 | 37.4 | 14.7 | 18.7 | 0.0 |
| store process .git:code | 88.7 | 131.2 | 73.4 | 29.8 | 0.0 | 6.6 | 24.8 | 11.8 | 15.3 |  |

Total PSS 430.9 MiB; per worktree 430.9 MiB; store processes 1.

Reading 2, MiB:

| Process | Daemon PSS | Daemon RSS | Daemon RssAnon | V8 heaps (anon below 0x4000_0000_0000, code range) | WebAssembly memory | glibc main arena ([heap]) | glibc thread arenas | other native anon (mmapped malloc chunks, stacks) | file-backed PSS (node binary, libraries) | Daemon's child processes but store processes, PSS |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| daemon wt0 | 347.8 | 392.4 | 329.2 | 148.7 | 3.6 | 124.5 | 37.4 | 14.7 | 18.7 | 0.0 |
| store process .git:code | 87.2 | 129.7 | 72.0 | 28.4 | 0.0 | 6.6 | 24.8 | 11.8 | 15.3 |  |

Total PSS 435.1 MiB; per worktree 435.1 MiB; store processes 1.

Anonymous mappings over 1 MiB, daemon wt0, reading 1 (first 15 by size):

| Start | Size | Perms | Class | Anon MiB |
|---|---:|---|---|---:|
| 3d302000 | 126.7 | rw-p | glibcMain | 124.5 |
| 70ba879ea000 | 12.7 | rw-p | nativeMmap | 12.7 |
| 70ba90000000 | 11.9 | rw-p | glibcArena | 11.7 |
| 70ba8c000000 | 10.3 | rw-p | glibcArena | 9.6 |
| 70b848000000 | 8.8 | rw-p | glibcArena | 7.1 |
| 70ba94000000 | 5.7 | rw-p | glibcArena | 5.4 |
| 70b608000000 | 32.0 | rw-p | wasm | 3.6 |
| 70ba80000000 | 2.8 | rw-p | glibcArena | 2.7 |
| 70baa8000000 | 509.8 | rwxp | v8 | 2.1 |
| 26f279a80000 | 1.8 | rw-p | v8 | 1.8 |
| 231323000000 | 1.3 | rw-p | v8 | 1.3 |
| 259a9280000 | 1.3 | rw-p | v8 | 1.3 |
| 70bad78ed000 | 1.1 | rw-p | nativeMmap | 1.0 |

