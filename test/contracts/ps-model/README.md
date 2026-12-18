# Golden `ps` model cases (spec 032 Wave 3b, row 032-20)

`ps-model.jsonl` holds what TypeScript's `ps` model stages give over fixture hosts, fixture stores and data. `rust/crates/squeal-ps` must reproduce every `output` (`tests/model.rs`). `ps-model.test.ts` regenerates the file in memory and fails on any difference. After a deliberate change, rewrite it and add a `rust-parity` row:

```sh
pnpm exec tsx test/contracts/ps-model/generate.ts --write
```

Line 1 is the header. Every other line is `{"kind","name","input","output"}`. A `Map` is written `{"$map":[[key,value],...]}`, a `Set` `{"$set":[...]}`, and a number JSON has no text for `{"$number":"NaN"}` (also `"-0"`, `"Infinity"`). This run's uid, in a process row or the places, is `"self"`; `"other"` in the places is that uid plus one, another user's. Generation reads fixtures only: `host-proc.ts` fails it on any read of the host's `/proc` (review wave-3b B5).

## Kinds

| Kind | TypeScript | Input | Output |
|---|---|---|---|
| `parseMark` | `parseMark` (`processes.ts`) | marks | one `Mark` each |
| `hostOf` | `hostOf` (`processes.ts`) | command lines | one runner host or `null` each |
| `storeProcessOf` | `storeProcessOf` (`store-processes.ts`), pid `10 + index` | command lines | one store process or `null` each |
| `storeProcessLines` | `storeProcessLines` | none | the lines for none, and for the store processes above |
| `measure` | `below`, `measure`, `sumCosts` (`measure.ts`), `hostTotals`, `cpuShare`, `memoryShare` (`host.ts`) | two `/proc` trees (`tree.ts` entries) with their times, the row pids, and `childTicks: false` for a source that gives no children's times | `below`, the second table's pids, the costs, their sum, the host totals and both shares |
| `settings` | `daemonExits(readPolicy(root))`, `runner.timeoutMs`, `keyingDeferred` | a `squeal.config.json` text, or `null` for none | the exits, the timeout and whether keying is deferred |
| `antigravityInstalled` | `antigravityInstalled` (`discover.ts`) | manifests under the host (`tree`) and daemon scripts | one manifest and version, or `null`, each |
| `host` | `discover`, `readWork`, `phaseOn`, `attribute`, `lockedAgain`, `readPool`, `readLocks` and `renderLocks` (`locks.ts`), and `readHeldCommands`, `withPermits`, `heldPids`, `measuredPids` and `heldShape` (`held-commands.ts`), over `createProcSource` | the host (below) | each stage's result |
| `containers` | `listManagedContainers` (`containers.ts`) | a fake `docker ps` output (`null`: Docker fails or is absent) and which pids answer signal 0 | the arguments `docker` was given, the containers, the pids signalled |
| `containerBlock` | `containerBlock` | containers | the block's lines |
| `checkouts` | `readCheckouts` (`checkouts.ts`) | a tree with a repository, cache and home folders, the places, `repo`, `XDG_CACHE_HOME`, which pids answer signal 0, the host's PID namespace (`pidNamespace`, served for `/proc/self/ns/pid`) and `collation`, the folders in `localeCompare` order as groups of equal ones | the checkouts or the message it threw, the pids signalled |

`measure` writes each tree, reads the first sample with every process, then the second with the rows, what lies below them in the first, and what was born since, as `readWindow` reads it (`snapshot.ts`). The times are the case's: TypeScript's `takeSample` reads `performance.now`, and Rust's `take_sample` reads an injected clock that gives them.

## A host case

The generator builds the host under a temp directory: `/proc` with `test/ps/fixture.ts`, repositories, stores through `openStore` (`test/ps/fixture-stores.ts`), sockets, pool permits and configs (`host-busy.ts`, `host-cases.ts`). The input holds:

- `tree`: every entry but `proc/locks` and the stores recorded as rows (`../ps-source/tree.ts`).
- `stores`: each `store.sqlite` that is a whole database with no `-wal`, as its rows typed the way `../store/rows.jsonl` types them; Rust builds it from `../store/schema.sql`. A store that is no database, or has a `-wal`, stays a tree file.
- `locks` and `locksAgain`: the `/proc/locks` lines of the window's two readings (`null`: the file is missing). `{key:<path>}` is that file's lock key, which Rust reads with `file_key`.
- `ss`: the `ss -xle` output, `{ino:<path>}` being that file's inode.
- `mtimes`: files whose modification time a stage reads (epoch ms).
- `withoutLocks`: the source sees no fds, locks or `ss` (D10, `withoutLocks`).
- `withoutMarks`: the source reads no marks, as macOS's (D10).
- `now`, `places` and `roots`.

Paths are written with placeholders: the host directory `$FIXTURE`, this user's uid in the temp dir's user directory `$UID`, and the worktree id of a root under the host `$ID(<root>)`. The tree and each table's rows sort by text once the ids are placeholders, so the file does not hang on the run's temp directory. `socket-name-order` writes the lower of two fixed socket names last in the input tree so Rust, like TypeScript, creates them in reverse order. Discovery must return them in UTF-16 order. Hashed socket names stay in separate directories from one another and from the fixed names: sorting happens before placeholder substitution. The host's CPU count is 8, never the machine's.

The stages run in `readWindow`'s order: `discover` over the first reading; `readWork`; `phaseOn` for each daemon at `now`; `attribute` with each daemon's token and tiers; `readHeldCommands`; `readLocks` (every store, then the current repository's, from `/work/elsewhere`) and `renderLocks`; then `/proc/locks` is rewritten to the second reading, and `lockedAgain`, `readPool` and `withPermits` read both. A held command's cost is the case's own (`costOf` in `host.ts`), never measured.

## Cases

- `host` (`host-busy.ts`, `host-cases.ts`): `daemons-tests-and-pool` (two daemons, test, git, escaped Chrome, runner-host and ssh-host processes, a store process, unowned processes, a store with runs, a checkpoint, a slow tier, consumers, harnesses, versions, last use and departures, the user config's capacity, pool permits, sockets); `waiting-starting-and-fallbacks` (a waiter, a daemon starting over a predecessor's row, a root found by its lock file, a relative root, a missing root, a supervisor, `--require`, Antigravity, Pi, a `bash` comm); `two-worktrees-one-store` (a main worktree and a linked one); `first-locks-reading-lost` (with a socket whose holder stands), `second-locks-reading-lost`, `without-locks`; `unreadable-stores` (empty, not a database, a WAL with no `-shm`, `test_files` not a list, meta values of an unknown format, a heartbeat that is no number, no store).
- `host` (`host-edges.ts`): `second-reading-and-edges` (a lock seen only in the second reading, a socket link whose target is gone); `marks-of-no-daemon` (marks of a token no daemon has, an unmarked process below them, a parent cycle, a daemon's unmarked child with no command line); `lane-unknown` (one run while the slow tier's record is of an unknown format); `without-marks` (a source that reads no marks; no boot time); `daemon-variants` (Antigravity's own plugin with `--await-lock` last, a stopped record, unknown harness and slow-tier records, a run's file that is no record, a relative root whose store has no row, a root that is no repository); `store-without-tables`; `without-locks-permits` (permits, no runtime dir, a socket in the temp user dir, a `-shm` no key finds); `daemons-of-another-user` (the busy host read with another uid: no daemon).
- `host` (`held-cases.ts`, `locks-cases.ts`): `held-commands` and `held-commands-second-reading-lost` (command holds of three stores, exec marks, permits); `held-commands-lone-surrogates` (a hold's command and remote machine id, an exec mark's command and worktree id, and the daemon token, each with a lone surrogate); `store-write-locks` (holders and waiters of the stores' `-shm` locks, an inode on another device, long, astral and empty command lines), `store-write-locks-unread`, `no-store-to-show`.
- `measure`: `cpu-moves-between-samples`, `reapers-unknown`, `children-unread`, `host-unread-and-orphans` (no CPU line, no `MemTotal`, a row whose reaper ended, a process born under a parent no sample holds), `no-window` (no memory in use).
- `settings`: no config, not JSON, exits set and bad, a timeout, deferred and eager group layouts over Vitest, node:test entries and pytest.
- `containers`: `present`, `none-listed`, `blank-lines-only`, `docker-fails-or-absent`; `containerBlock`: `none`, `some`.
- `checkouts`: `all-checkouts`, `repo-only`, the cache root from `XDG_CACHE_HOME` (absolute, relative, empty, unset), outside a repository, a bare repository, a cache root that is a file or unreadable, a repository folder that is unreadable; `canonically-equivalent-folders` and `ignorable-variation-folders` (names that collate equal, in `readdirSync`'s byte order; a file system that folds canonically equivalent names, as macOS's, skips the first). The home's cache folder is `home/$CACHE`: `.cache`, or `Library/Caches` on macOS.
- `antigravityInstalled`: a manifest with a version, an empty one, a number, not JSON, missing, `null`, a lone surrogate, a byte-order mark; scripts under two `.gemini` folders, beside the plugin and elsewhere.

`rust/crates/squeal-ps/BRANCHES.md` maps each branch of the model files to these cases.

## What is not here, and why

- `takeSample`'s clock: TypeScript's is `performance.now`; Rust's injected clock is checked in its unit tests.
- Root: root reads a mode-000 file, so the drift test is skipped as root.
- A store with both `-wal` and `-shm`: its whole database would be a hex tree file; `squeal-store/tests/read_only.rs` reads one.
- `tree.ts` keeps a file's leading byte-order mark, which `../ps-source/tree.ts`'s `readTree` drops (its `TextDecoder` strips one), and reads any well-formed UTF-8 name, not ASCII only.
