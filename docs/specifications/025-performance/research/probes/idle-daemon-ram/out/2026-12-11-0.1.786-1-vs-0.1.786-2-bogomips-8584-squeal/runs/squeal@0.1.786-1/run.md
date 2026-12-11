### squeal@0.1.786-1

Work 62 s, baseline settled true in 62 s (waiting for nothing). Daemon node: /home/user/.nvm/versions/node/v26.13.0/bin/node.

| Daemon | idle GC after its session | GC line | PSS before GC | after GC | reading 1 | reading 2 |
|---|---:|---|---:|---:|---:|---:|
| wt0 (199919) | 55 s | squeal daemon: no tier for 60 s: a last-resort GC took private memory from 674 to 494 MiB in a 82 ms pause | 688.7 | 508.2 | 373.9 | 366.1 |

Reading 1, MiB:

| Process | Daemon PSS | Daemon RSS | Daemon RssAnon | V8 heaps (anon below 0x4000_0000_0000, code range) | WebAssembly memory | glibc main arena ([heap]) | glibc thread arenas | other native anon (mmapped malloc chunks, stacks) | file-backed PSS (node binary, libraries) | Daemon's child processes but store processes, PSS |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| daemon wt0 | 373.9 | 418.6 | 355.3 | 169.1 | 3.6 | 124.4 | 43.8 | 14.0 | 18.7 | 0.0 |
| store process .git:code | 112.4 | 154.9 | 97.2 | 29.8 | 0.0 | 6.8 | 44.5 | 15.7 | 15.3 |  |

Total PSS 486.3 MiB; per worktree 486.3 MiB; store processes 1.

Reading 2, MiB:

| Process | Daemon PSS | Daemon RSS | Daemon RssAnon | V8 heaps (anon below 0x4000_0000_0000, code range) | WebAssembly memory | glibc main arena ([heap]) | glibc thread arenas | other native anon (mmapped malloc chunks, stacks) | file-backed PSS (node binary, libraries) | Daemon's child processes but store processes, PSS |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| daemon wt0 | 366.1 | 410.8 | 347.4 | 161.2 | 3.6 | 124.4 | 43.8 | 14.0 | 18.7 | 0.0 |
| store process .git:code | 111.1 | 153.6 | 95.9 | 28.5 | 0.0 | 6.8 | 44.5 | 15.7 | 15.2 |  |

Total PSS 477.2 MiB; per worktree 477.2 MiB; store processes 1.

Anonymous mappings over 1 MiB, daemon wt0, reading 1 (first 15 by size):

| Start | Size | Perms | Class | Anon MiB |
|---|---:|---|---|---:|
| 36773000 | 126.4 | rw-p | glibcMain | 124.4 |
| 7687e05f5000 | 12.0 | rw-p | nativeMmap | 12.0 |
| 768790000000 | 11.6 | rw-p | glibcArena | 11.5 |
| 768798000000 | 10.1 | rw-p | glibcArena | 9.5 |
| 768554000000 | 8.7 | rw-p | glibcArena | 7.9 |
| 7687a0000000 | 7.1 | rw-p | glibcArena | 7.1 |
| 20dedc340000 | 4.8 | rw-p | v8 | 4.8 |
| 270cc8e00000 | 4.8 | rw-p | v8 | 4.8 |
| 76879c000000 | 4.3 | rw-p | glibcArena | 4.3 |
| 768314000000 | 32.0 | rw-p | wasm | 3.6 |
| 76878c000000 | 2.8 | rw-p | glibcArena | 2.7 |
| 7687b4000000 | 509.8 | rwxp | v8 | 2.3 |
| 605a0780000 | 1.8 | rw-p | v8 | 1.8 |
| 4af3e00000 | 1.3 | rw-p | v8 | 1.3 |
| 1f6762e00000 | 1.2 | rw-p | v8 | 1.2 |

