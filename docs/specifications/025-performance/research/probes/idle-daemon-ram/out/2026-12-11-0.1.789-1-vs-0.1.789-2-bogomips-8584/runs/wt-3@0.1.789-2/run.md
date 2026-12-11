### wt-3@0.1.789-2

Work 324 s, run --all 36 s (exit 0), sessions exit 0/0/0. Daemon node: /home/user/.nvm/versions/node/v26.13.0/bin/node.

| Daemon | idle GC after its session | GC line | PSS before GC | after GC | reading 1 | reading 2 |
|---|---:|---|---:|---:|---:|---:|
| wt0 (342186) | 64 s | squeal daemon: no tier for 60 s: a last-resort GC took private memory from 210 to 209 MiB in a 17 ms pause | 216.0 | 215.3 | 201.3 | 201.8 |
| wt1 (346249) | 63 s | squeal daemon: no tier for 60 s: a last-resort GC took private memory from 226 to 155 MiB in a 39 ms pause | n/a | 161.0 | 154.2 | 154.9 |
| wt2 (346308) | 62 s | squeal daemon: no tier for 60 s: a last-resort GC took private memory from 211 to 151 MiB in a 24 ms pause | 217.7 | 158.2 | 143.1 | 143.6 |

Other lines within 10 s of the idle GC:

- `342186: squeal daemon: idle: gave back the page cache of 3 SQLite connections`
- `346249: squeal daemon: idle: gave back the page cache of 3 SQLite connections`
- `346308: squeal daemon: idle: gave back the page cache of 3 SQLite connections`

Reading 1, MiB:

| Process | Daemon PSS | Daemon RSS | Daemon RssAnon | V8 heaps (anon below 0x4000_0000_0000, code range) | WebAssembly memory | glibc main arena ([heap]) | glibc thread arenas | other native anon (mmapped malloc chunks, stacks) | file-backed PSS (node binary, libraries) | Daemon's child processes but store processes, PSS |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| daemon wt0 | 201.3 | 255.0 | 192.3 | 44.4 | 1.9 | 55.8 | 77.7 | 12.2 | 9.0 | 0.0 |
| daemon wt1 | 154.2 | 207.7 | 145.2 | 42.7 | 1.8 | 45.1 | 45.1 | 10.1 | 9.0 | 0.0 |
| daemon wt2 | 143.1 | 196.7 | 134.1 | 43.1 | 1.8 | 40.4 | 30.9 | 17.5 | 9.0 | 0.0 |
| store process .git:code | 70.6 | 120.4 | 62.6 | 25.2 | 0.0 | 7.0 | 20.3 | 9.8 | 8.0 |  |

Total PSS 569.2 MiB; per worktree 189.7 MiB; store processes 1.

Reading 2, MiB:

| Process | Daemon PSS | Daemon RSS | Daemon RssAnon | V8 heaps (anon below 0x4000_0000_0000, code range) | WebAssembly memory | glibc main arena ([heap]) | glibc thread arenas | other native anon (mmapped malloc chunks, stacks) | file-backed PSS (node binary, libraries) | Daemon's child processes but store processes, PSS |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| daemon wt0 | 201.8 | 255.4 | 192.8 | 44.9 | 1.9 | 55.8 | 77.7 | 12.2 | 9.0 | 0.0 |
| daemon wt1 | 154.9 | 208.5 | 146.0 | 43.5 | 1.8 | 45.1 | 45.1 | 10.1 | 8.9 | 0.0 |
| daemon wt2 | 143.6 | 197.2 | 134.6 | 43.6 | 1.8 | 40.4 | 30.9 | 17.5 | 9.0 | 0.0 |
| store process .git:code | 71.1 | 120.9 | 63.1 | 25.6 | 0.0 | 7.0 | 20.3 | 9.8 | 8.0 |  |

Total PSS 571.4 MiB; per worktree 190.5 MiB; store processes 1.

Anonymous mappings over 1 MiB, daemon wt0, reading 1 (first 15 by size):

| Start | Size | Perms | Class | Anon MiB |
|---|---:|---|---|---:|
| 17c41000 | 59.3 | rw-p | glibcMain | 55.8 |
| 7862ec000000 | 47.0 | rw-p | glibcArena | 46.5 |
| 78652b9ea000 | 10.3 | rw-p | nativeMmap | 10.2 |
| 786534000000 | 10.2 | rw-p | glibcArena | 10.1 |
| 786530000000 | 8.0 | rw-p | glibcArena | 7.4 |
| 7862b0000000 | 6.3 | rw-p | glibcArena | 6.2 |
| 786538000000 | 4.6 | rw-p | glibcArena | 4.5 |
| 78654c000000 | 509.8 | rwxp | v8 | 4.2 |
| 786524000000 | 2.7 | rw-p | glibcArena | 2.7 |
| 7860ac000000 | 32.0 | rw-p | wasm | 1.9 |
| 2314de580000 | 1.3 | rw-p | v8 | 1.3 |
| 78657b2f0000 | 1.1 | rw-p | nativeMmap | 1.0 |

