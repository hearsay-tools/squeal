# Golden presence and identity cases (spec 032 Wave 2b, row 032-12)

`presence.jsonl` holds what TypeScript's daemon presence and git identity readers give over fixed cases. `rust/crates/squeal-presence` must reproduce every `output` (`tests/golden.rs`). `presence.test.ts` regenerates the file in memory and fails on any difference. After a deliberate change, rewrite it and add a `rust-parity` row:

```sh
pnpm exec tsx test/contracts/presence/generate.ts --write
```

Line 1 is the header: the constants the rules read (`HEARTBEAT_GRACE_INTERVALS`, `DAEMON_START_GRACE_MS`, `DAEMON_START_SLOW_MS`, `HANDOFF_BOUND_MS`, `FEED_LATE_MS`, `MAX_PERSISTED_NOTES`). Every other line is `{"kind","name","input","output"}`.

## Sections and where they come from

| Kind | Status section | TypeScript | Rust |
|---|---|---|---|
| `daemon` | `daemon` (the payload's view), and `liveDaemonVersion`, the input of `ignoredConfig` | `daemonOf` in `src/core/status/snapshot.ts`: `statusView(readPresence(...))` (`src/core/presence/views.ts`, `decide.ts`, `findings.ts`, `facts.ts`, `marks.ts`, `stored.ts`, `heartbeat.ts`); `liveDaemonVersion` in `src/core/status/ignored-config.ts` | `daemon_view`, `live_daemon_version` |
| `gitHead` | the `HEAD` status reads | `readGitHead` in `src/core/status/git-head.ts` | `read_git_head` |
| `identity` | `head`, `dirty`, `dirtyObservedAt`, `headMovedSince` | `statusIdentity` in `src/core/status/identity.ts` | `status_identity` |

`statusIdentity` spreads exactly those four fields; there is no `branch` or `commit` field among them (`commit` is the header's, row 032-13). The other sections that take presence read only `daemon.state === "alive"` or `liveDaemonVersion` from it, so the view is the input they need.

## `daemon`

`daemonOf` is not exported, so `fixture.ts` repeats its three lines: the row as `store.worktrees.get` reads it, `resolveCommonDir(root)` for a worktree with no row, `readPresenceFacts`, then `statusView(decidePresence(...))` with `lockFree` wrapped to count whether it ran. `output` is `{"daemon","liveDaemonVersion","lockProbed"}`: `lockProbed` pins that the probe (`BEGIN EXCLUSIVE` then `ROLLBACK` on the lock database, spec 032 D10) runs exactly when TypeScript runs it.

`input`:

- `now`: the pinned clock (2025-12-10T21:33:20Z); `worktreeId`: a fixed id, not the fixture's hash.
- `root`: `worktree` (has `.git`, the common dir every store lives in) or `plain` (no `.git`, so a rowless read finds no common dir).
- `rows`: every row of `worktrees`, `meta` and `runs` the real repositories wrote, typed as `test/contracts/store/rows.jsonl` types them, the fixture's directory written `$FIXTURE`. Load `schema.sql`'s `store.sqlite` section, then insert them. The start token is the `daemon-token:` `meta` row.
- `marks`: the text of `.starting`, `.spawned` and `.stopped` beside `<commonDir>/squeal/locks/<id>.sqlite` (the row's common dir, else the fixture's), and `startingMtimeMs`, the `.starting` file's mtime.
- `lock`: `none` (no lock database), `free` (made, then released) or `held` (this process holds `BEGIN EXCLUSIVE` in exclusive locking mode while the case is read).
- `processes`: the process a start mark names, by pid: its `/proc` state, start time and flags.

### Processes, and why they are recorded as an outcome

`marks.ts` reads `/proc/<pid>/stat` through `lifeOf` and `process.kill` with no injection point, and no `export` would add one. So the generator starts real children (`processes.ts`): a sleeping one, a stopped one (`SIGSTOP`), a zombie (`sh -c 'sleep 0 & echo $!; exec sleep 600'`, whose `sleep` never reaps it) and a reaped one whose pid is free. It writes the real start mark with the real pid and start time (or the start time plus one, null or absent), waits until `/proc` shows each state, and kills and reaps every child at the end. The golden records only what the reader classified: the mark with pid `4242` and start time `1000` (or `1001`, `null`, absent) and pid `4242` as state `S`, `T` or `Z` with start `1000`, or no entry for a free pid. Rust supplies that table through its `Probes` trait. `PF_EXITING` (a leader in the kernel's exit) cannot be driven from a test; `Life::of_stat`'s unit test covers it. All cases run the Linux branch; `kill(pid, 0)` (every other platform) has no golden case.

Cases: never registered (with and without a common dir, a stop file found by the store's own lock path, a held lock), spawn marks (within, at and past the grace, in the future, malformed, infinite, before and after the last heartbeat), start marks (alive, slow, at the slow bound, stopped process, replaced process, zombie, dead process, start time absent or null, not JSON, an array, a text or zero or fractional pid, over a spawn mark, a dead one beside a current spawn), a recorded daemon (alive, at the inclusive heartbeat bound, late with the lock held or no lock file, dead with the lock free and runs in flight, no token, a replaced or live start mark, a spawn mark, a removed worktree (its row's common dir is gone) with and without its record, cleared, another interval), stops by request (file, until start, voided by a heartbeat, legacy `meta`, malformed file, text `at`, alive, with a current start or spawn, over a dead or late daemon), shutdowns (exit row, exit note with a claim, overdue, another daemon's claim, lock free, no lock file, a start mark, alive), handoffs with the record cleared (live, with a spawn, expired, `from` without `@` or starting with it, malformed), short handoffs (named, another, no token), a late change feed (late, at the bound, a predecessor's, and `Number()` of spaces, exponent, hex, empty, text, `-Infinity`, stopping), the start token (absent, malformed, another start, a whole number written `.0`) and notes (exit note past the cap, superseded by its topic, malformed items, not JSON).

## `gitHead` and `identity`

`input.files` maps paths under the fixture to their text; `null` is a directory. `input.root` is the worktree root under the fixture. No git is spawned: the files are what git would write. `identity` adds `latest` (the revision's `number`, `head`, `dirty`, or `null`), `commit` (the header's `RevisionCommit`, absent when the header has none) and `daemon` (`alive` or `down`; only the state is read).

Cases: a branch through a loose ref, a packed ref only, loose over packed, detached (hex, digits, sha256, uppercase refused), unborn, `ref:` without a space, CRLF, two words, garbage, empty, missing or directory `HEAD`, an empty, garbage or directory loose ref, symbolic chains of 4 (followed) and 5 (refused), `packed-refs` with CRLF (only the last line's is trimmed away), an extra field and a bad sha, no `.git`, a `.git` file without `gitdir:`, a linked worktree (ref in the common dir, in the git dir first, packed, detached, no `commondir`, a missing git dir).

## Left to row 032-08

- Wiring: `daemon_view` with the real `System` probes, inside the status read transaction, given `layout::resolve_common_dir(root)`; `status_identity` with the latest revision and the header's `RevisionCommit` (row 032-13); `live_daemon_version` into `ignoredConfig` (row 032-11); `runsOpen` and the other sections that read `daemon.state`.
- A `git` file that exists but cannot be read: TypeScript's `readGitHead` throws out of `status`; Rust returns the `io::Error`. The `status --json` shape for it is a parity case.
- The `kill(pid, 0)` branch (macOS) and a real live-store smoke run, which this contract cannot pin.
