# squeal-presence: notes (row 032-12, 2026-12-11)

Daemon presence and git identity for pathless `status --json`, at parity with `daemonOf` (`readPresence` then `statusView`) and `statusIdentity`. Proven by `test/contracts/presence/presence.jsonl` (its `README.md` lists the cases); `tests/golden.rs` rebuilds each case on disk and reproduces every line.

## Where things are

- `facts.rs`: `PresenceFacts`, each fact read at its first use only (`OnceCell`), as `readPresenceFacts`. The token and the incarnation, the exit row and note, the claim, the short handoff, the stop (file beside the lock, else the store's own lock path, else the legacy `meta` row), the feed time, the marks, the lock probe, the in-flight runs.
- `decide.rs`: `Presence`, the rules of `decide.ts` and `findings.ts` that status reads (no rest: status reads none). Each decision memoized and asked in TypeScript's order, so the lock probe runs only where TypeScript's does (`lockProbed` in the golden).
- `view.rs`: `status_view` and the JSON, its properties in the order TypeScript's spreads add them.
- `marks.rs`: lock and mark paths, the start mark's process (`markedPid`), `startOf`, stop marks. `stored.rs`: the `meta` parsers, the start token, `readDaemonNotes`' exit note, `runs.inFlight`.
- `probes.rs`: the `Probes` trait (`linux`, `life`, `reaches`, `lock_free`) and `System`. `kill.rs`: `kill(pid, 0)` through `libc`, compiled only on Unix other than Linux, the crate's one `unsafe` call.
- `git_head.rs`, `identity.rs`: `readGitHead` and `statusIdentity`. `js.rs`: `Number(string)` and `ToInt32(x) & mask`.

## Rules kept on purpose

- The heartbeat bound is inclusive: `squeal_store::repos::daemon_liveness` (alive at exactly two intervals; case `alive-at-grace`).
- Numbers that come from `meta` JSON or mark files stay `f64` (a claim's `boundAt` may be any number); store integers stay `i64`. `readFeedDelivered` is `Number(raw)`: an empty string is `0`, `0x..` is hex, `-Infinity` is not finite.
- Strings parsed from JSON stay `JsString`, so a lone surrogate compares as TypeScript compares it; the incarnation is a `JsString` too.
- `.starting`'s time is `Math.floor` of Node's `sec * 1000 + nsec / 1e6` (`squeal_keys::js::stat_ms`), `now` when it cannot be stated.
- A start mark's pid must be a positive integer; on Linux a pid at or past 2^64 names no `/proc` entry, and off Linux a pid past `i32::MAX` is gone (Node's `process.kill` throws `ERR_INVALID_ARG_TYPE` there).
- The lock probe opens the lock database as `acquireDaemonLock` does (create flags, no busy timeout, exclusive locking mode, `BEGIN EXCLUSIVE`, `ROLLBACK`, close). Any failure is a lock not free, as `lockFree` catches every error.

## Moved into squeal-store (row 032-16, 2026-12-11)

- The daemon's start token is `squeal_store::repos::WorktreeRecord::token` (`DaemonToken`: the token and the executable), read with the row as TypeScript's `createWorktreeRepo.toRecord` does; the golden cases `token-absent`, `token-malformed`, `token-other-start`, `token-whole-real-start` still pass.
- `git_head` reads the git dir with `squeal_store::layout::git_dir_of` (`gitDirOf`), and `paths::node_join` normalizes with `layout::normalize`.
- `layout`'s `lstatOrNull` now treats `ENOTDIR` and `EISDIR` as missing (`isMissing`), as this crate's copy did and TypeScript does; before, `resolve_common_dir` failed on a root whose parent is a file. `.git` and `commondir` are read as Node reads `utf8` (invalid bytes become U+FFFD), not refused.

## Decisions the brief did not settle

- `daemon_view` takes the root's common dir as an argument (`layout::resolve_common_dir(root)`, which `status` reads for the code and lint sections too), so it returns only `StoreError` and runs inside `squeal_store::read`. A busy retry of that read runs the view, and its lock probe, again; TypeScript's read takes the store once.
- The lock probe is a `Probes` method next to the process reads, so the golden counts it while running the real probe.
- `liveDaemonVersion` is in this crate (`live_daemon_version`): it reads only the view and the row.
- Errors where TypeScript throws (a git file that exists and cannot be read, a run's `test_files` that is not JSON) return `io::Error` or `StoreError::Decode`; their printed form is 032-08's.

## Not covered by the golden

- The `kill(pid, 0)` branch: the generator runs on Linux. `kill.rs` compiles only on macOS in CI.
- `PF_EXITING` from a real process: `Life::of_stat`'s unit test reads the flag.
