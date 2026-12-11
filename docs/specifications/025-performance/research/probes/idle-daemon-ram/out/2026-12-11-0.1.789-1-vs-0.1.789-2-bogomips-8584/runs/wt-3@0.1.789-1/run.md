### wt-3@0.1.789-1

Work 333 s, run --all 34 s (exit 0), sessions exit 0/0/0. Daemon node: /home/user/.nvm/versions/node/v26.13.0/bin/node.

| Daemon | idle GC after its session | GC line | PSS before GC | after GC | reading 1 | reading 2 |
|---|---:|---|---:|---:|---:|---:|
| wt0 (369736) | 60 s | squeal daemon: no tier for 60 s: a last-resort GC took private memory from 244 to 192 MiB in a 19 ms pause | 250.4 | 198.6 | 187.6 | 186.8 |
| wt1 (373466) | 60 s | squeal daemon: no tier for 60 s: a last-resort GC took private memory from 156 to 153 MiB in a 19 ms pause | n/a | 159.3 | 147.1 | 145.8 |
| wt2 (373525) | 61 s | squeal daemon: no tier for 60 s: a last-resort GC took private memory from 160 to 154 MiB in a 17 ms pause | 167.4 | 160.8 | 150.7 | 148.9 |

Other lines within 10 s of the idle GC:

- `369736: squeal daemon: idle: gave back the page cache of 3 SQLite connections`
- `373466: squeal daemon: idle: gave back the page cache of 3 SQLite connections`
- `373525: squeal daemon: idle: gave back the page cache of 3 SQLite connections`

Reading 1, MiB:

| Process | Daemon PSS | Daemon RSS | Daemon RssAnon | V8 heaps (anon below 0x4000_0000_0000, code range) | WebAssembly memory | glibc main arena ([heap]) | glibc thread arenas | other native anon (mmapped malloc chunks, stacks) | file-backed PSS (node binary, libraries) | Daemon's child processes but store processes, PSS |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| daemon wt0 | 187.6 | 241.3 | 178.6 | 45.1 | 1.9 | 43.3 | 79.9 | 8.1 | 9.0 | 0.0 |
| daemon wt1 | 147.1 | 200.8 | 138.2 | 45.0 | 1.8 | 42.5 | 38.4 | 10.1 | 9.0 | 0.0 |
| daemon wt2 | 150.7 | 204.3 | 141.7 | 46.0 | 1.8 | 42.9 | 40.6 | 10.1 | 9.0 | 0.0 |
| store process .git:code | 68.0 | 117.8 | 60.0 | 23.2 | 0.0 | 6.6 | 20.1 | 9.7 | 8.0 |  |

Total PSS 553.5 MiB; per worktree 184.5 MiB; store processes 1.

Reading 2, MiB:

| Process | Daemon PSS | Daemon RSS | Daemon RssAnon | V8 heaps (anon below 0x4000_0000_0000, code range) | WebAssembly memory | glibc main arena ([heap]) | glibc thread arenas | other native anon (mmapped malloc chunks, stacks) | file-backed PSS (node binary, libraries) | Daemon's child processes but store processes, PSS |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| daemon wt0 | 186.8 | 240.5 | 177.8 | 44.3 | 1.9 | 43.3 | 79.9 | 8.1 | 9.0 | 0.0 |
| daemon wt1 | 145.8 | 199.5 | 136.8 | 43.7 | 1.8 | 42.5 | 38.4 | 10.1 | 9.0 | 0.0 |
| daemon wt2 | 148.9 | 202.6 | 140.0 | 44.2 | 1.8 | 42.9 | 40.6 | 10.1 | 9.0 | 0.0 |
| store process .git:code | 68.5 | 118.3 | 60.5 | 23.7 | 0.0 | 6.6 | 20.1 | 9.7 | 8.0 |  |

Total PSS 550.0 MiB; per worktree 183.3 MiB; store processes 1.

Anonymous mappings over 1 MiB, daemon wt0, reading 1 (first 15 by size):

| Start | Size | Perms | Class | Anon MiB |
|---|---:|---|---|---:|
| 787fdc000000 | 45.3 | rw-p | glibcArena | 45.2 |
| 2386f000 | 50.1 | rw-p | glibcMain | 43.3 |
| 78821c000000 | 10.3 | rw-p | glibcArena | 10.1 |
| 788220000000 | 7.9 | rw-p | glibcArena | 7.3 |
| 7882293d0000 | 6.1 | rw-p | nativeMmap | 6.1 |
| 787f9c000000 | 6.1 | rw-p | glibcArena | 6.0 |
| 788224000000 | 4.8 | rw-p | glibcArena | 4.8 |
| 78823a000000 | 509.5 | rwxp | v8 | 4.4 |
| 788214000000 | 4.0 | rw-p | glibcArena | 3.6 |
| 788218000000 | 2.7 | rw-p | glibcArena | 2.7 |
| 787d98000000 | 32.0 | rw-p | wasm | 1.9 |
| 36310940000 | 1.3 | rw-p | v8 | 1.3 |
| 7882690f0000 | 1.1 | rw-p | nativeMmap | 1.0 |

