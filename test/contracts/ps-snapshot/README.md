# Golden `squeal ps` command cases (spec 032 Wave 3c, row 032-23)

`ps-snapshot.jsonl` holds what TypeScript's `psCommand` (`src/cli/ps.ts`) prints and exits with for `squeal ps --json`, `--repo --json`, `--full --json` and `--locks [--repo] --json` over fixture hosts. The Rust `squeal ps` must reproduce every `output` byte for byte. `ps-snapshot.test.ts` regenerates the file in memory and fails on any difference. After a deliberate change, rewrite it and add a `rust-parity` row:

```sh
pnpm exec tsx test/contracts/ps-snapshot/generate.ts --write
```

Without `--write` the generator prints the lines. Generation reads fixtures only: it runs inside `withoutHostProc` (`../ps-model/host-proc.ts`), which fails it on any read of the host's `/proc`.

## Format

Line 1 is `{"contract":"squeal-ps-snapshot"}`. Every other line is `{"name","input","output"}`, with keys in this order.

`input`:

| Key | What it is |
|---|---|
| `argv` | the arguments after `ps` |
| `platform` | `linux`, `darwin` or `win32`; `win32` has no source |
| `cwd` | where the command runs (absolute) |
| `env` | `io.env`; by default `HOME`, `XDG_RUNTIME_DIR`, `XDG_CONFIG_HOME` and `XDG_STATE_HOME` under the host |
| `xdgCacheHome` | `XDG_CACHE_HOME` while it runs; `null`: unset. The checkouts reader takes it from the process environment, not `io.env` |
| `uid` | `"self"` (this run's uid, `$UID`) or `"other"` (that uid plus one, another user's) |
| `tempDir` | the temp directory the places name (`$FIXTURE/tmp`) |
| `now` | what `io.now()` returns (epoch ms) |
| `clock` | the fake monotonic clock behind `performance.now`: `{start, elapsed, window}` (below) |
| `tree` | every entry of the host before the run, but `proc/locks` and the stores recorded as rows (`../ps-model/tree.ts` entries; an unreadable file or folder has `mode`) |
| `stores` | each `store.sqlite` that is a whole database with `meta` and `worktrees` and no `-wal`, as its rows typed as `../store/rows.jsonl` types them. Only the database file is rows: its `-shm`, `-wal` and `-journal` stay tree files |
| `locks`, `locksAgain` | the `/proc/locks` lines of the window's first and second readings (`null`: the file is missing). `{key:<path>}` is that file's lock key |
| `ss` | the `ss -xle` output (`null`: `ss` cannot run); `{ino:<path>}` is that file's inode |
| `mtimes` | files whose modification time the output may show (epoch ms) |
| `second` | the second-sample change, applied inside the wait: `tree` (entries written or changed), `removed` (paths), `mtimes` (of the files it wrote) and `stores` (stores whose rows changed, as whole row sets) |
| `withoutLocks` | the source sees no fds, locks or `ss` (D10, `withoutLocks` of `test/ps/fixture-stores.ts`); it also drops `processTable`'s `since` |
| `withoutMarks` | the source reads no marks, as macOS's (D10) |
| `tableFails` | the source's `processTable` throws `new Error("the process table cannot be read: ps failed, is missing or timed out")` |
| `containers` | a Docker lister: `{output, alive}`, `docker ps`'s stdout (`null`: Docker fails with `spawn docker ENOENT`) and the owner pids that are alive; `null`: no lister is given, so none runs |
| `signals` | pids that answer signal 0 (checkout leases); any other gets `ESRCH` |
| `pidNamespace` | `/proc/self/ns/pid` of the fixture tree (`pid:[4026531836]`) |
| `collation` | the folders under a `checkouts` folder, absolute, in `localeCompare` order as groups of equal ones; `[]` outside the checkouts cases |

`output`: `code`, `stdout`, `stderr`, `waits` (each `wait(ms)` the command asked for), `docker` (each argument list the lister ran) and `signalled` (the pids given signal 0, sorted).

The host has 8 CPUs, never the machine's. The source is `createProcSource` over `$FIXTURE/proc`.

### Placeholders

As in `../ps-model/host.ts`: the host directory is `$FIXTURE`, this user's uid in the temp dir's user directory (`tmp/squeal-$UID`) is `$UID`, and the worktree id of a root under the host is `$ID(<root>)` (of a root that is gone, the hash of its path). The home's cache folder is `home/$CACHE`, as in `../ps-model/`: `.cache`, or `Library/Caches` on macOS (`cacheHome`, `location.ts`); the tree drops the folders between `home` and it, so `checkouts-home-cache` (`XDG_CACHE_HOME` unset) is one line that replays on both (review wave-3c B1). The Rust replay expands it to its platform's folder before it builds the host and writes it back in the output. The trees, `second.removed`, each table's rows, and the keys of `stores` and `mtimes` sort by text once the ids are placeholders, so the file does not hang on the run's temp directory.

### The clock

`performance.now` returns `clock.start` (default 1000). The first `io.now()` call adds `clock.elapsed`, the time the first reading takes. Each `wait(ms)` applies the second-sample change, writes the second `/proc/locks` reading, then adds `clock.window` or, when that is `null`, `ms`. `io.now()` always returns `now`.

### Rules for a case

- Every daemon script path lies under the host.
- Every `.sock` and `pool.mark.*` file has an `mtimes` entry; the runner fails a case without one.
- No folder above the host may hold `.git`: `--repo` outside a repository walks up from it.
- `pidNamespace` is recorded but never read: checkout leases carry no start time, so the reader never compares namespaces.

## Cases (58 lines: the header and 57 cases)

| File | Cases |
|---|---|
| `cases-command.ts` | `unknown-option`, `locks-with-full` (exit 2); `win32-not-covered`, `locks-on-darwin`, `no-snapshot` (exit 3); `repo-outside-repository`; `locks-json`, `locks-repo-json`, `locks-unread-outside-repository`, `locks-table-fails`, `locks-repo-table-fails`, `snapshot-of-lock-host` over a host with write-lock holders and waiters, a relative root and `-shm` lock lines |
| `cases-snapshot.ts` | `busy-json`, `busy-repo-json` (from a linked worktree), `busy-full-json`, `busy-other-user`: daemons with runs, a checkpoint, consumers, Codex, a relative root, a missing record, a script outside any install; test, git, escaped, runner-host, ssh and store processes; a process with no memory lines; remote machines with a slot; pool permits; session roots; a waiter lock; sockets and `ss`; processes that end, start and move CPU in the window |
| `cases-window.ts` | `window-orphan-claimed`, `window-sub-second`, `window-wait-asks-zero`, `window-no-boot-time`, `crowded-no-boot-time`, `crowded-with-boot-time`, `crowded-without-locks`, `second-locks-reading-missing`, `first-locks-reading-missing`, `without-marks`, `host-files-unread`, `host-idle-window`, `window-reaper-unknown`, `window-one-reaper-unknown`, `home-with-trailing-slash` |
| `cases-flags.ts` | `flags-install-and-older` (root-gone both ways, none for an unreadable `.git` file, install-gone, older by Claude Code, Codex and Antigravity, session holds, draining and older, the unknown older names); `flags-life` (hung, past-departure both forms, draining, past-idle, past-unused, dead-consumer, a predecessor's departure, their unknowns); `flags-locks`, `flags-locks-one-reading`, `flags-locks-without-locks` (no-lock with and without `--await-lock`, duplicate by lock file) |
| `cases-processes.ts` | `processes-and-files-full`, `processes-and-files-repo`, `processes-and-files-no-runtime-dir` (overdue tests, orphans, waiters, a foreign permit, a permit held by a missing pid, pool marks, sockets, unflagged files); `overdue-store-lost-in-window` (the store gains a `-wal` with bytes and no `-shm` in the window, so the overdue flag reads the first reading's work); `held-commands`, `held-commands-repo` |
| `cases-edges.ts` | `containers-listed`, `containers-docker-fails`; `checkouts`, `checkouts-repo`, `checkouts-home-cache` (`XDG_CACHE_HOME` unset), `checkouts-cache-unreadable` |
| `cases-codex.ts` | `codex-runtimes` (a legacy plugin's cache version; a fixed plugin's current runtime without a seed, the seed newer, the seed older, the seed only, neither ready, `current.json` invalid or unreadable; session pins), `codex-runtimes-refused` (26 runtimes `checkRoot` refuses: each `parseManifest`, `parseInventory`, `isInventoryPath` and plugin manifest refusal, a version other than the selected one, a required entry that is a folder), `codex-runtime-node-floor` |
| `cases-places.ts` | `claude-installs` (`installed_plugins.json` entries: none, not a list, a non-object, null version or scope, another project, local scope, its own project before a user entry, a relative root, a pre-release; files that are a list, have `plugins` as a list, or are not JSON); `machines-missing-relative-dirs` (relative `XDG_RUNTIME_DIR`, `XDG_CONFIG_HOME` and `XDG_STATE_HOME`: the user config and the machines file are read under `HOME`), `machines-unreadable`, `machines-not-json`, `machines-other-version`, `machines-not-a-list` |

`host.ts` is the runner (with `host-parts.ts`: the stores as rows, the source wrappers, placeholders and order), `common.ts` the fixture builder (`Host`) the case files share.

## What is not here, and why

- Text output (`render`, `renderLocks`): out of this row's scope; every case but the usage errors passes `--json`.
- `psCommand`'s defaults (`process.platform`, the platform sources, `process.cwd()`, `process.env`, `Date.now`, `sleep`, the real uid, `homedir()`, `/tmp`, the real Docker lister): every case injects them, so the golden never reads the machine.
- A non-`Error` throw from the snapshot, the locks reader or the checkouts reader (`String(error)`): no source or reader throws one.
- `flags.ts`: `drainLeftMs` without a departure (its only caller passes one); `installed === null` and `plugins`/`marketplace === null` (a known version always comes with them).
- `flags-processes.ts` and `snapshot-shape.ts`: `??` and `undefined` fallbacks of rows, costs, work, `heldCommands` and `remoteMachines` that the model always fills; `--repo` with no current repository (exit 2 before any snapshot).
- macOS and darwin-only arms: memory read as RSS ("the source reads no swap per process"), a source without children's CPU (`blind` in `snapshot.ts`); the darwin cases here only reach the platform message.
- Root: root reads mode-000 files and folders, so the drift test is skipped as root.
- The Codex Node floor: every floor a case meets is `0.0.1` and the one it does not is `99.0.0`, so the result is the same on every Node. `codex-runtime-node-floor` depends on TypeScript reading `process.versions.node`: it refuses the selected runtime and installs the seed's 0.1.400. A floor equal to the running Node (`meetsFloor`'s last `return true`) would tie the golden to one Node, so no case has one.
- `?? 0` in `isNewerVersion` and `meetsFloor`: both sides always have three parts. `readPin` of a pin file that is gone: `pinnedVersions` only reads names it listed. The adapter's selection, publication and pruning (`selectRuntime`, `verifyTree`, `samePayload`): `ps` reads readiness only.
- A runner host whose machine no record names has no `machine` key (`machineOf` returns `{}`), not `machine: null`.

## Seen in TypeScript, kept as it is

`work.ts` builds a predecessor's row note from `UNKNOWN`, which in that file is the phrase "has a format this release does not know", so the golden holds "its record, token and last use are has a format this release does not know until it registers" (6 places). The Rust replay must print the same until `src/` changes.
