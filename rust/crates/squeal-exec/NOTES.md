# squeal-exec: notes (review wave-3c B3, 2026-12-12)

One bounded command collector, `collect(call, policy)`, for every subprocess the Rust core runs where TypeScript calls Node's `child_process`. The caller names the Node call it mirrors (`Node::ExecFile`, `Node::ExecFileSync`, `Node::SpawnSyncStatus`), its `timeout`, `maxBuffer` and whether stderr is read. `Collected::output(node)` gives the stdout that call hands back, or `None` where it fails.

## Callers and their policies

| Caller | TypeScript | Policy |
|---|---|---|
| `squeal-ps` `run_command` (`ss`, `ps`, `vm_stat`, `sysctl`) | `runCommand`: `execFileSync`, `stdio: ["ignore", "pipe", "ignore"]`, 2 s, 16 MiB | `Policy::exec_file_sync_stdout(2 s, 16 MiB)` |
| `squeal-ps` `docker ps` | `dockerPs`: `execFile("docker", args, { timeout: PS_MS, encoding: "utf8" })` | `Policy::exec_file(3 s)` |
| The no-daemon notice's `git status` (`squeal-status`, row 032-22) | `gitStatusPaths`: `spawnSync("git", [...], { cwd, env, encoding: "utf8", timeout })`, read as `status === 0` | `Policy::spawn_sync(timeout)` |

## Node, measured (Node 26.13.0, this host, 2026-12-12)

| Command | `execFile` (`utf8`) | `execFileSync` (stderr ignored) | `spawnSync` |
|---|---|---|---|
| 600,000 bytes to stdout, then 600,000 to stderr, 1 MiB limit | no error, 600,000 bytes | answers (stderr not counted) | `status: null`, `ENOBUFS` |
| 1,048,577 bytes to stderr, then `x` to stdout | `ERR_CHILD_PROCESS_STDIO_MAXBUFFER` | answers | `status: null`, `ENOBUFS` |
| exactly 1,048,576 bytes to stdout | no error | answers | `status: 0` |
| `sleep 2 & printf good`, 200 ms timeout | no error, `"good"`, after 202 ms | throws `ETIMEDOUT` after 200 ms | `status: 0`, `ETIMEDOUT`, `"good"`, after 200 ms |
| `\377\377` to stdout, limit 4 / 6 | error / no error: counted as decoded text, 6 bytes | — | limit 2: `status: 0` (raw bytes) |
| `sleep 5`, 100 ms timeout | `killed: true`, `SIGTERM` | | |

So:

- **Limits.** `execFile` counts each stream on its own as the UTF-8 length of the text its `StringDecoder` gave (`utf8.rs`). `execFileSync` and `spawnSync` count stdout and stderr together, raw. Past the limit every call fails.
- **The deadline.** At the deadline a running child gets `SIGTERM`. Reading stops at once, even when a grandchild holds an inherited pipe. Its readers stay blocked on their own threads, which end with the pipe. When the child itself exited before the deadline:
  - `execFile` answers with what was read by then;
  - `spawnSync`'s `status` is that exit;
  - `execFileSync` throws.
- **The child after the kill.** It is reaped on a thread of its own. The caller does not wait for a child that ignores `SIGTERM`, as `execFile` does not. `spawnSync` would wait; no output depends on it.
- **The command line.** No shell: the program is found as `execvp` finds it, and the argv is passed as given. The environment is this process's, with variables set and removed (`{ ...process.env, X }` with `delete`), or an exact set. Stdin is `/dev/null`; Node's is an unused pipe (`execFile`, `spawnSync`) or ignored (`runCommand`), the same to a command that never reads it.
- **A race in Node.** After `ENOBUFS`, `spawnSync`'s `status` is the exit when Node's exit callback ran before the read that went over. That is a race inside Node. Every measured run gave `null`, and the collector reads it as `null`.
