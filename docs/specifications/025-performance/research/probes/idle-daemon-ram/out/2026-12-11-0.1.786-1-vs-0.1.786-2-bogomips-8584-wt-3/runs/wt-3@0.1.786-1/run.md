### wt-3@0.1.786-1

Work 318 s, run --all 37 s (exit 0), sessions exit 0/0/0. Daemon node: /home/user/.nvm/versions/node/v26.13.0/bin/node.

| Daemon | idle GC after its session | GC line | PSS before GC | after GC | reading 1 | reading 2 |
|---|---:|---|---:|---:|---:|---:|
| wt0 (208786) | 61 s | squeal daemon: no tier for 60 s: a last-resort GC took private memory from 206 to 205 MiB in a 18 ms pause | 212.5 | 211.9 | 201.8 | 201.4 |
| wt1 (213008) | 60 s | squeal daemon: no tier for 60 s: a last-resort GC took private memory from 206 to 155 MiB in a 63 ms pause | n/a | 161.3 | 153.4 | 154.7 |
| wt2 (213067) | 60 s | squeal daemon: no tier for 60 s: a last-resort GC took private memory from 187 to 186 MiB in a 17 ms pause | 193.9 | 193.4 | 183.1 | 181.4 |

Reading 1, MiB:

| Process | Daemon PSS | Daemon RSS | Daemon RssAnon | V8 heaps (anon below 0x4000_0000_0000, code range) | WebAssembly memory | glibc main arena ([heap]) | glibc thread arenas | other native anon (mmapped malloc chunks, stacks) | file-backed PSS (node binary, libraries) | Daemon's child processes but store processes, PSS |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| daemon wt0 | 201.8 | 255.4 | 192.7 | 44.9 | 1.9 | 53.3 | 78.3 | 14.0 | 9.0 | 0.0 |
| daemon wt1 | 153.4 | 207.0 | 144.5 | 42.8 | 1.8 | 45.4 | 38.0 | 16.0 | 9.0 | 0.0 |
| daemon wt2 | 183.1 | 236.7 | 174.1 | 47.1 | 1.8 | 64.4 | 44.4 | 16.0 | 9.0 | 0.0 |
| store process .git:code | 75.1 | 124.9 | 67.1 | 24.5 | 0.0 | 6.6 | 20.0 | 15.7 | 8.0 |  |

Total PSS 613.4 MiB; per worktree 204.5 MiB; store processes 1.

Reading 2, MiB:

| Process | Daemon PSS | Daemon RSS | Daemon RssAnon | V8 heaps (anon below 0x4000_0000_0000, code range) | WebAssembly memory | glibc main arena ([heap]) | glibc thread arenas | other native anon (mmapped malloc chunks, stacks) | file-backed PSS (node binary, libraries) | Daemon's child processes but store processes, PSS |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| daemon wt0 | 201.4 | 255.1 | 192.4 | 44.5 | 1.9 | 53.3 | 78.3 | 14.0 | 9.0 | 0.0 |
| daemon wt1 | 154.7 | 208.4 | 145.8 | 44.1 | 1.8 | 45.4 | 38.0 | 16.0 | 9.0 | 0.0 |
| daemon wt2 | 181.4 | 235.1 | 172.4 | 45.4 | 1.8 | 64.4 | 44.4 | 16.0 | 9.0 | 0.0 |
| store process .git:code | 75.1 | 124.9 | 67.1 | 24.5 | 0.0 | 6.6 | 20.0 | 15.7 | 8.0 |  |

Total PSS 612.7 MiB; per worktree 204.2 MiB; store processes 1.

Anonymous mappings over 1 MiB, daemon wt0, reading 1 (first 15 by size):

| Start | Size | Perms | Class | Anon MiB |
|---|---:|---|---|---:|
| 3a70e000 | 62.0 | rw-p | glibcMain | 53.3 |
| 75c524000000 | 43.8 | rw-p | glibcArena | 43.8 |
| 75c762dfa000 | 12.0 | rw-p | nativeMmap | 12.0 |
| 75c764000000 | 10.2 | rw-p | glibcArena | 10.0 |
| 75c768000000 | 7.9 | rw-p | glibcArena | 7.3 |
| 75c2e0000000 | 6.1 | rw-p | glibcArena | 6.1 |
| 75c76c000000 | 4.5 | rw-p | glibcArena | 4.5 |
| 75c784000000 | 509.8 | rwxp | v8 | 4.3 |
| 75c770000000 | 3.6 | rw-p | glibcArena | 3.5 |
| 75c75c000000 | 2.8 | rw-p | glibcArena | 2.7 |
| 75c2e4000000 | 32.0 | rw-p | wasm | 1.9 |
| 8ef7cb00000 | 1.2 | rw-p | v8 | 1.2 |
| 75c7b2ef0000 | 1.1 | rw-p | nativeMmap | 1.0 |

