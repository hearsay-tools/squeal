# Golden `ps` model cases (spec 032 Wave 3b, row 032-20)

`ps-model.jsonl` holds what TypeScript's `ps` model stages give over fixture hosts, fixture stores and data. `rust/crates/squeal-ps` must reproduce every `output` (`tests/model.rs`). `ps-model.test.ts` regenerates the file in memory and fails on any difference. After a deliberate change, rewrite it and add a `rust-parity` row:

```sh
pnpm exec tsx test/contracts/ps-model/generate.ts --write
```

Line 1 is the header. Every other line is `{"kind","name","input","output"}`. A `Map` is written `{"$map":[[key,value],...]}`, a `Set` `{"$set":[...]}`, and a number JSON has no text for `{"$number":"NaN"}` (also `"-0"`, `"Infinity"`). This run's uid, in a process row or the places, is `"self"`.

## Kinds

| Kind | TypeScript | Input | Output |
|---|---|---|---|
| `parseMark` | `parseMark` (`processes.ts`) | marks | one `Mark` each |
| `hostOf` | `hostOf` (`processes.ts`) | command lines | one runner host or `null` each |
| `storeProcessOf` | `storeProcessOf` (`store-processes.ts`), pid `10 + index` | command lines | one store process or `null` each |
| `storeProcessLines` | `storeProcessLines` | none | the lines for none, and for the store processes above |
| `measure` | `below`, `measure`, `sumCosts` (`measure.ts`), `hostTotals`, `cpuShare`, `memoryShare` (`host.ts`) | two `/proc` trees (`tree.ts` entries) with their times, the row pids, and `childTicks: false` for a source that gives no children's times | `below`, the second table's pids, the costs, their sum, the host totals and both shares |
| `settings` | `daemonExits(readPolicy(root))`, `runner.timeoutMs`, `keyingDeferred` | a `squeal.config.json` text, or `null` for none | the exits, the timeout and whether keying is deferred |
| `host` | `discover`, `readWork`, `phaseOn`, `attribute`, `lockedAgain`, `readPool` over `createProcSource` | the host (below) | each stage's result |

`measure` writes each tree, reads the first sample with every process, then the second with the rows, what lies below them in the first, and what was born since, as `readWindow` reads it (`snapshot.ts`). The times are the case's: TypeScript's `takeSample` reads `performance.now`, and Rust's `take_sample` reads an injected clock that gives them.

## A host case

The generator builds the host under a temp directory: `/proc` with `test/ps/fixture.ts`, repositories, stores through `openStore` (`test/ps/fixture-stores.ts`), sockets, pool permits and configs (`host-busy.ts`, `host-cases.ts`). The input holds:

- `tree`: every entry but `proc/locks` and the stores recorded as rows (`../ps-source/tree.ts`).
- `stores`: each `store.sqlite` that is a whole database with no `-wal`, as its rows typed the way `../store/rows.jsonl` types them; Rust builds it from `../store/schema.sql`. A store that is no database, or has a `-wal`, stays a tree file.
- `locks` and `locksAgain`: the `/proc/locks` lines of the window's two readings (`null`: the file is missing). `{key:<path>}` is that file's lock key, which Rust reads with `file_key`.
- `ss`: the `ss -xle` output, `{ino:<path>}` being that file's inode.
- `mtimes`: files whose modification time a stage reads (epoch ms).
- `withoutLocks`: the source sees no fds, locks or `ss` (D10, `withoutLocks`).
- `now`, `places` and `roots`.

Paths are written with placeholders: the host directory `$FIXTURE`, this user's uid in the temp dir's user directory `$UID`, and the worktree id of a root under the host `$ID(<root>)`. The tree and each table's rows sort by text once the ids are placeholders, so the file does not hang on the run's temp directory. The host's CPU count is 8, never the machine's.

The stages run in `readWindow`'s order: `discover` over the first reading; `readWork`; `phaseOn` for each daemon at `now`; `attribute` with each daemon's token and tiers; then `/proc/locks` is rewritten to the second reading, and `lockedAgain` and `readPool` read both.

## Cases

- `host`: `daemons-tests-and-pool` (two daemons, test, git, escaped Chrome, runner-host and ssh-host processes, a store process, unowned processes, a store with runs, a checkpoint, a slow tier, consumers, harnesses, versions, last use and departures, the user config's capacity, pool permits, sockets); `waiting-starting-and-fallbacks` (a waiter, a daemon starting over a predecessor's row, a root found by its lock file, a relative root, a missing root, a supervisor, `--require`, Antigravity, Pi, a `bash` comm); `two-worktrees-one-store` (a main worktree and a linked one); `first-locks-reading-lost`, `second-locks-reading-lost`, `without-locks`; `unreadable-stores` (empty, not a database, a WAL with no `-shm`, `test_files` not a list, meta values of an unknown format, a heartbeat that is no number, no store).
- `measure`: `cpu-moves-between-samples`, `reapers-unknown`, `children-unread`, `no-window`.
- `settings`: no config, not JSON, exits set and bad, a timeout, deferred and eager group layouts over Vitest, node:test entries and pytest.

`rust/crates/squeal-ps/NOTES.md` maps each branch of the model files to these cases.

## What is not here, and why

- `takeSample`'s clock: TypeScript's is `performance.now`; Rust's injected clock is checked in its unit tests.
- Root: root reads a mode-000 file, so the drift test is skipped as root.
