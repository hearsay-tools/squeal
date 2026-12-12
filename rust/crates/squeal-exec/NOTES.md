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

### After `SIGTERM` (review wave-3c r2 B3; Node 26.13.0, 2026-12-12, 200 ms timeout)

The child writes `good`, then runs until `SIGTERM` (`term0.js`: `process.on("SIGTERM", ...)`).

| Case | `execFile` (`utf8`) | `spawnSync` |
|---|---|---|
| 1. exits 0 on `SIGTERM` | `error: null`, `"good"`, 209 ms | `status: 0`, `ETIMEDOUT`, `"good"`, 206 ms |
| 2. exits 0 one second after `SIGTERM` | `error: null`, `"good"`, 1,206 ms | `status: 0`, `ETIMEDOUT`, `"good"`, 1,205 ms |
| 3. exits 0 on `SIGTERM`, a grandchild (`sleep 3 &`) holding stdout | `error: null`, `"good"`, 207 ms | `status: 0`, `ETIMEDOUT`, `"good"`, 205 ms |
| 4. writes `late` on `SIGTERM`, then exits 0 | the write fails (`EPIPE`), exit 1: error `code: 1`, `killed: true`, `"good"` | `status: 1`, `ETIMEDOUT`, `"good"` |
| 5. 2,000,000 bytes to stderr, exits 0 on `SIGTERM` (no timeout) | `ERR_CHILD_PROCESS_STDIO_MAXBUFFER` | `status: 0`, `ENOBUFS`, `""` |

So Node closes its pipe ends at the deadline (or past the limit), sends `SIGTERM` to a child still running, and waits for its exit without bound; the answer is that exit. The collector does the same:

- the pipes close, so a later write fails and a grandchild holding one cannot hold the caller (case 3). The order is Node's: `execFile` destroys its streams and then kills; `spawnSync` kills and then closes its pipes. With `execFile`'s order a `spawnSync` child could reach a write to a closed pipe, and die of `SIGPIPE`, before the `SIGTERM` it answers with exit 0 arrives (case 5 failed 1 run in 120 under load until the order followed Node);
- a child that already exited keeps its exit and gets no signal;
- a running child gets `SIGTERM`, and `child.wait()` waits for it (case 2);
- `Collected::output` reads the real exit: `execFile` answers on exit 0 unless past the limit, `execFileSync` never answers after a timeout or `ENOBUFS`, `spawnSync` answers on `status === 0` alone, `ENOBUFS` included (case 5).

**A child that ignores `SIGTERM` hangs both implementations**: Node's `execFile` and `spawnSync` wait for its exit forever, and so does the collector. That is TypeScript's behaviour today, kept for parity (the coordinator's decision, option A, 2026-12-12); a later fix in both is the coordinator's note, not an exception here.

### Incomplete UTF-8 at the end (review wave-3c r2 B3)

`execFile`'s decoder flushes an incomplete sequence at the stream's end as one U+FFFD, and that flush counts against `maxBuffer`. Measured on Node 26.13.0, stderr of `a` bytes then raw `E2 82`:

| `a` bytes | decoded stderr | `execFile` |
|---|---|---|
| 1,048,573 | 1,048,576 bytes | no error |
| 1,048,574 | 1,048,577 bytes | `ERR_CHILD_PROCESS_STDIO_MAXBUFFER` |
| 1,048,575 | 1,048,578 bytes | `ERR_CHILD_PROCESS_STDIO_MAXBUFFER` |

`DecodedLen::finish` counts it at the stream's end. A stream cut at the deadline is not flushed: Node destroys it, which emits no `end`.

So:

- **Limits.** `execFile` counts each stream on its own as the UTF-8 length of the text its `StringDecoder` gave (`utf8.rs`). `execFileSync` and `spawnSync` count stdout and stderr together, raw. Past the limit `execFile` and `execFileSync` fail; `spawnSync` sets `ENOBUFS` and its `status` is the child's real exit (case 5).
- **The deadline.** At the deadline the collector closes its pipe ends; a running child gets `SIGTERM`, and its exit is waited for ("After `SIGTERM`" above). A grandchild holding an inherited pipe never holds the caller.
- **Reading.** One thread reads both pipes with `poll(2)`, a chunk of at most 64 KiB at a time, and counts each chunk as it arrives, as Node counts each `data` event. Counting after a whole drain let a fast child finish past the limit unseen.
- **The command line.** No shell: the program is found as `execvp` finds it, and the argv is passed as given. The environment is this process's, with variables set and removed (`{ ...process.env, X }` with `delete`), or an exact set. Stdin is `/dev/null`; Node's is an unused pipe (`execFile`, `spawnSync`) or ignored (`runCommand`), the same to a command that never reads it.
- **A race in Node.** Past `maxBuffer`, `spawnSync`'s `status` is the child's real exit: an exit before the read that went over, or the one after `SIGTERM`. A child still writing gets `EPIPE` or `SIGPIPE` and no `status` of 0; one that already exited, or exits 0 on `SIGTERM` (case 5), keeps 0. The collector reads the exit the same way.
