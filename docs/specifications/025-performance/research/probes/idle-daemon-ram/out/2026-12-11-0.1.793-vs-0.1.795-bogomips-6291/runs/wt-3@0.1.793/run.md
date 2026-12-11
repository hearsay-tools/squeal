### wt-3@0.1.793

Work 362 s, run --all 47 s (exit 0), sessions exit 0/0/0. Daemon node: /home/user/.nvm/versions/node/v26.13.0/bin/node.

| Daemon | idle GC after its session | GC line | PSS before GC | after GC | reading 1 | reading 2 |
|---|---:|---|---:|---:|---:|---:|
| wt0 (111595) | 64 s | squeal daemon: no tier for 60 s: a last-resort GC took private memory from 205 to 204 MiB in a 19 ms pause | 211.7 | 210.8 | 208.0 | 204.7 |
| wt1 (115699) | 59 s | squeal daemon: no tier for 60 s: a last-resort GC took private memory from 163 to 160 MiB in a 28 ms pause | n/a | 166.4 | 158.5 | 159.6 |
| wt2 (115758) | 62 s | squeal daemon: no tier for 60 s: a last-resort GC took private memory from 163 to 162 MiB in a 20 ms pause | 169.5 | 169.0 | 172.4 | 173.0 |

Other lines within 10 s of the idle GC:

- `111595: squeal daemon: idle: gave back the page cache of 3 SQLite connections`
- `115699: squeal daemon: hook writes: 2 taken, queue wait p95 1 ms max 1 ms`
- `115699: squeal daemon: code store: last minute: 6 batches through the store process, 0 written here (none running 0, refused 0, lost 0, hung and ended 0), 0 failed`
- `115699: squeal daemon: idle: gave back the page cache of 3 SQLite connections`
- `115758: squeal daemon: idle: gave back the page cache of 3 SQLite connections`

Reading 1, MiB:

| Process | Daemon PSS | Daemon RSS | Daemon RssAnon | V8 heaps (anon below 0x4000_0000_0000, code range) | WebAssembly memory | glibc main arena ([heap]) | glibc thread arenas | other native anon (mmapped malloc chunks, stacks) | file-backed PSS (node binary, libraries) | Daemon's child processes but store processes, PSS |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| daemon wt0 | 208.0 | 261.7 | 199.0 | 48.1 | 1.9 | 63.6 | 72.0 | 13.1 | 9.0 | 0.0 |
| daemon wt1 | 158.5 | 212.1 | 149.6 | 43.5 | 1.8 | 52.2 | 41.6 | 10.1 | 8.9 | 0.0 |
| daemon wt2 | 172.4 | 225.9 | 163.4 | 58.4 | 1.8 | 51.6 | 41.2 | 10.1 | 8.9 | 0.0 |
| store process .git:code | 69.5 | 119.2 | 61.5 | 24.2 | 0.0 | 7.1 | 20.0 | 9.8 | 8.0 |  |

Total PSS 608.4 MiB; per worktree 202.8 MiB; store processes 1.

Reading 2, MiB:

| Process | Daemon PSS | Daemon RSS | Daemon RssAnon | V8 heaps (anon below 0x4000_0000_0000, code range) | WebAssembly memory | glibc main arena ([heap]) | glibc thread arenas | other native anon (mmapped malloc chunks, stacks) | file-backed PSS (node binary, libraries) | Daemon's child processes but store processes, PSS |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| daemon wt0 | 204.7 | 258.4 | 195.7 | 44.8 | 1.9 | 63.6 | 72.0 | 13.1 | 9.0 | 0.0 |
| daemon wt1 | 159.6 | 213.1 | 150.6 | 44.5 | 1.8 | 52.2 | 41.6 | 10.1 | 8.9 | 0.0 |
| daemon wt2 | 173.0 | 226.7 | 164.1 | 59.0 | 1.8 | 51.6 | 41.2 | 10.1 | 9.0 | 0.0 |
| store process .git:code | 69.9 | 119.7 | 61.9 | 24.6 | 0.0 | 7.1 | 20.1 | 9.8 | 8.0 |  |

Total PSS 607.2 MiB; per worktree 202.4 MiB; store processes 1.

Anonymous mappings over 1 MiB, daemon wt0, reading 1 (first 15 by size):

| Start | Size | Perms | Class | Anon MiB |
|---|---:|---|---|---:|
| 39b06000 | 67.0 | rw-p | glibcMain | 63.6 |
| 77e5b0000000 | 41.5 | rw-p | glibcArena | 41.5 |
| 77e7ef9e8000 | 11.1 | rw-p | nativeMmap | 11.1 |
| 77e7fc000000 | 10.2 | rw-p | glibcArena | 10.1 |
| 77e7f8000000 | 8.0 | rw-p | glibcArena | 7.2 |
| 77e574000000 | 6.2 | rw-p | glibcArena | 6.1 |
| 77e810000000 | 509.8 | rwxp | v8 | 4.4 |
| 77e7f4000000 | 4.2 | rw-p | glibcArena | 4.1 |
| 77e7e8000000 | 2.7 | rw-p | glibcArena | 2.7 |
| 77e370000000 | 32.0 | rw-p | wasm | 1.9 |
| 14f833800000 | 1.3 | rw-p | v8 | 1.3 |
| 77e83f6f0000 | 1.1 | rw-p | nativeMmap | 1.0 |

