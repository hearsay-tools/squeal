### wt-3@0.1.786-2

Work 313 s, run --all 36 s (exit 0), sessions exit 0/0/0. Daemon node: /home/user/.nvm/versions/node/v26.13.0/bin/node.

| Daemon | idle GC after its session | GC line | PSS before GC | after GC | reading 1 | reading 2 |
|---|---:|---|---:|---:|---:|---:|
| wt0 (236659) | 62 s | squeal daemon: no tier for 60 s: a last-resort GC took private memory from 226 to 184 MiB in a 27 ms pause | 232.9 | 190.2 | 184.3 | 187.5 |
| wt1 (240338) | 61 s | squeal daemon: no tier for 60 s: a last-resort GC took private memory from 218 to 161 MiB in a 36 ms pause | 224.0 | 167.2 | 160.7 | 160.6 |
| wt2 (240391) | 64 s | squeal daemon: no tier for 60 s: a last-resort GC took private memory from 150 to 148 MiB in a 21 ms pause | 155.9 | 154.9 | 161.8 | 161.6 |

Reading 1, MiB:

| Process | Daemon PSS | Daemon RSS | Daemon RssAnon | V8 heaps (anon below 0x4000_0000_0000, code range) | WebAssembly memory | glibc main arena ([heap]) | glibc thread arenas | other native anon (mmapped malloc chunks, stacks) | file-backed PSS (node binary, libraries) | Daemon's child processes but store processes, PSS |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| daemon wt0 | 184.3 | 238.0 | 175.3 | 43.2 | 1.9 | 47.7 | 65.7 | 16.5 | 9.0 | 0.0 |
| daemon wt1 | 160.7 | 214.3 | 151.8 | 44.0 | 1.8 | 49.1 | 40.5 | 16.0 | 9.0 | 0.0 |
| daemon wt2 | 161.8 | 215.3 | 152.9 | 48.0 | 1.8 | 46.9 | 39.8 | 16.0 | 8.9 | 0.0 |
| store process .git:code | 76.0 | 125.7 | 68.0 | 25.2 | 0.0 | 7.0 | 19.7 | 15.7 | 8.0 |  |

Total PSS 582.8 MiB; per worktree 194.3 MiB; store processes 1.

Reading 2, MiB:

| Process | Daemon PSS | Daemon RSS | Daemon RssAnon | V8 heaps (anon below 0x4000_0000_0000, code range) | WebAssembly memory | glibc main arena ([heap]) | glibc thread arenas | other native anon (mmapped malloc chunks, stacks) | file-backed PSS (node binary, libraries) | Daemon's child processes but store processes, PSS |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| daemon wt0 | 187.5 | 241.2 | 178.4 | 46.3 | 1.9 | 47.7 | 65.7 | 16.5 | 9.0 | 0.0 |
| daemon wt1 | 160.6 | 214.2 | 151.6 | 43.8 | 1.8 | 49.1 | 40.5 | 16.0 | 9.0 | 0.0 |
| daemon wt2 | 161.6 | 215.2 | 152.7 | 47.8 | 1.8 | 46.9 | 39.8 | 16.0 | 8.9 | 0.0 |
| store process .git:code | 75.3 | 125.1 | 67.3 | 24.6 | 0.0 | 7.0 | 19.7 | 15.7 | 8.0 |  |

Total PSS 585.0 MiB; per worktree 195.0 MiB; store processes 1.

Anonymous mappings over 1 MiB, daemon wt0, reading 1 (first 15 by size):

| Start | Size | Perms | Class | Anon MiB |
|---|---:|---|---|---:|
| 11612000 | 51.9 | rw-p | glibcMain | 47.7 |
| 7ef364000000 | 39.2 | rw-p | glibcArena | 39.1 |
| 7ef5a33fc000 | 14.5 | rw-p | nativeMmap | 14.5 |
| 7ef5b0000000 | 10.3 | rw-p | glibcArena | 10.2 |
| 7ef328000000 | 6.4 | rw-p | glibcArena | 6.3 |
| 7ef5a8000000 | 5.0 | rw-p | glibcArena | 4.9 |
| 7ef5c4000000 | 509.8 | rwxp | v8 | 4.1 |
| 7ef59c000000 | 2.8 | rw-p | glibcArena | 2.7 |
| 7ef5ac000000 | 2.0 | rw-p | glibcArena | 2.0 |
| 7ef124000000 | 32.0 | rw-p | wasm | 1.9 |
| 3b1e768c0000 | 1.2 | rw-p | v8 | 1.2 |
| 7ef5f3d0f000 | 1.1 | rw-p | nativeMmap | 1.0 |

