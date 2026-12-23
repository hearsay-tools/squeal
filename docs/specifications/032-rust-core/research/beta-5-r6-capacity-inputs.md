# R6 capacity settings at the read bound (032-399)

Researcher, source only, 2026-12-21. Rust read at `b20a0249e5` (372 is
`c6d7e96bc0`, `63d29b68ac`, `f4ec831714`, all in that base). Stable read at
tag `squeal--v0.1.812` (`ace84ed8f3`). No experiment, build, Boat or live
read. Every timing or memory figure below is inferred, not measured.

## Questions answered

| # | Question | Answer | Tag |
|---|---|---|---|
| 1 | Smallest real bypass of a cap | Native CLI exec permit: a 30-byte `{"capacity":{"hostSlots":2.0}}` gives Rust `cpus-1` slots where stable gives 2. In 372 itself: a valid file of about 2 KB, one value nested 1,001 deep, loses every cap. A file over 1 MiB does too. | read in source code |
| 2 | Effective bounds today | 372: one nonblocking descriptor, regular file, at most 1 MiB, JSON depth 1,000. No time bound. Other native readers: no byte bound, and a FIFO blocks them. | read in source code |
| 3 | Malformed vs valid large vs special | Missing, malformed and unreadable files are defaults in both versions, so no cap is lost. A valid file Rust refuses (too large, too deep) is the only cap loss. A special file is defaults in Rust; stable hangs on a FIFO and parses a device's bytes. | read in source code |
| 4 | `.git` file and common config | Refusing a large `.git` file is harmless in practice. A common `config` over 1 MiB is plausible, but it changes the key only for a worktree whose root needs `core.worktree`, such as a linked worktree of a submodule. | read in source code, inferred |
| 5 | Other native permit consumers | `hold/permit` (exec) and `status_at/estimate/pool.rs` drop real numbers and read without bounds. The estimate also skips key normalization. `squeal-ps` and the group-scope reader have no byte bound. | read in source code |
| 6 | Route | Keep the bounded read. A Rust-only refusal falls back to one host slot, never to the defaults. Stream the common `config` by line, exactly. Fix the exec reader before activation. The fallback is a human decision. | inferred |

## Findings

**F1. What 372 does on a refusal.** `load_user_config` (`squeal-policy/src/user.rs:82-117`) loads `read_bounded` (`:247-277`). A missing file or a directory is `Missing`. A special file is "is not a regular file", and a file over 1 MiB is "is larger than 1 MiB". Both are `Unreadable`, which means one problem and the defaults: `max(1, cpus-1)` slots, share 0.75, no projects. `resolve` (`squeal-daemon/src/host_pool/settings.rs:71-94`) passes those values on unchanged. Stable `loadUserConfig` (`src/core/daemon/user-config.ts:45-72`) uses `readFileSync`, which reads the whole file, so it keeps a valid `hostSlots: 2` at any size. 032-372's validation note says the same (`beta-5-validation.md`, "032-372"). Read in source code.

**F2. Depth is a smaller bypass than size.** `squeal_json::parse` fails at the 1,001st nested array or object. Its doc says this is "where `JSON.parse` would go on" (`squeal-json/src/parse.rs:46-49`). `parse_config` then reports a parse problem and uses the defaults. So `{"capacity":{"hostSlots":2},"x":[[[…1,001…]]]}`, about 2 KB, keeps 2 slots in stable and gets `cpus-1` in Rust. 372's tests (`tests/host_settings/values.rs`) cover extreme values and the 1 MiB case but not depth. Read in source code. That stable parses this file was not run here; it rests on the quoted doc.

**F3. How a lost cap becomes real load.** `take_up_to` tries `pool.0.lock` upward while `index < slots` (`squeal-presence/src/host/pool/permit.rs:121-139`). Each process uses its own `slots`. Take a 16-CPU host where stable daemons hold permits 0 and 1 under `hostSlots: 2`. A Rust daemon on the defaults can still take permits 2 through 14. Project caps travel in marks as `project: {id, slots}` (`beta-5-r6-host.md` line 25). When the project id or cap is missing, the peers stop sharing that project's cap. Read in source code.

**F4. The exec permit is a smaller bypass and needs no 372.** `hold/permit/mod.rs:25-34` reads `capacity.hostSlots` through `as_i64`. That returns only `Value::Int` (`squeal-json/src/lib.rs:62-67`). JSON `2.0` or `2e0` parses as `Value::Real` (`parse.rs:278-287`), so the reader falls back to `cpus-1`. Stable `local-permit.ts:52` gets 2 (`positiveInteger` is `Number.isInteger`, `config-file.ts:39`). The same reader uses `fs::read_to_string`: no byte bound, and it blocks forever on a FIFO with no writer (stable does too). `status_at/estimate/pool.rs:139-152` has the same `as_i64` rule. It also matches `projects[repo]` by the exact string, where stable normalizes every key by real path (`user-config.ts:195-197, 212-218`). The estimate only reports a number, so it overstates the width but takes no permit. `squeal-ps` `capacity_of` (`model/host.rs:240-262`) accepts reals but has no byte or FIFO bound. The same holds for `group_slot_scope` (`squeal-presence/src/host/slot.rs:70-82`), which only status probes read. Read in source code.

**F5. The repository key.** `settings/repository.rs:112-127` reads the `.git` file (`NOFOLLOW`) and `<common>/config` through the same 1 MiB regular-file rule.
- *`.git` file.* A refusal makes `git_dir_is` false. Git resolves the common dir itself, and the gitdir line is short, so a real worktree whose `.git` is over 1 MiB is unlikely. Whether Git accepts such a file was not read: not determined.
- *Common config.* About 12,000 `[branch]` sections reach 1 MiB, so a large file is realistic. A refused config loses only the `core.worktree` candidate. The parent-of-common-dir candidate needs no read, so an ordinary linked worktree keeps its key. A main worktree also returns at the first check. What changes is a worktree whose main root needs `core.worktree`, such as a linked worktree of a submodule. Its key becomes the common dir, so a cap keyed by the root is missed, and stable and Rust marks name different projects.
- *Parse.* Stable parses the file line by line, keeps only whether it is inside `[core]`, and stops at the first non-empty `worktree` (`user-config.ts:153-171`). So a bounded-memory streaming reader can match it exactly. One edge: a value longer than `PATH_MAX` after trimming cannot name a path in either version, so a reader may stop buffering past that length. Leading whitespace must be skipped before it counts.

Read in source code; the branch count is inferred.

**F6. Costs inside the bound.** The read keeps at most 1 MiB plus a lossy UTF-8 copy and the parsed tree. For 1 MiB of `[],` the tree is on the order of 10 MiB, briefly (inferred from the `Value` layout). The `projects` leaf (`user.rs:177-204`) calls `Object::get` and `insert` for each key, and both are linear scans (`squeal-json/src/object.rs:22-52`). With about 50,000 valid keys in 1 MiB, that is on the order of 10^9 comparisons. It also calls `canonicalize` once per key, as stable calls `realpathSync`. Parse itself is linear, because it indexes keys with a hash map (`parse.rs:147-170`). Without a bound, both the memory and the quadratic step would grow with the file. Inferred from source.

**F7. No time bound, and where to run it.** `O_NONBLOCK` stops a FIFO but not a regular file on a stalled network or FUSE home. `canonicalize` and `symlink_metadata` have no time bound either. Stable has the same exposure. 372 says "runs off the owner thread" (`settings.rs:6-8`). Two places can run it:
- *The host agent thread.* It already does permit and mark I/O. A stall there stops refreshes for every root, peers see stale marks after 30 s (`host_pool/NOTES.md`, "Refresh"), and they over-admit.
- *The registering root's own start path.* That is where `context/external.rs:160` already reads `squeal.config.json` under the same 1 MiB rule. A stall there delays only that root.

Read in source code; the consequence is inferred.

## Options

The table covers the user config. All five options keep missing, malformed and unreadable files on the defaults, as stable does.

| Option | When the file is too large or too deep | Memory | Registration cost | Scope |
|---|---|---|---|---|
| A. As 372 now | Defaults: caps lost (F1–F3) | ≤1 MiB plus tree | bounded, quadratic in keys | none |
| B. Read the whole file (parity) | Caps kept. Raising the depth limit needs an iterative parser. | unbounded | unbounded | `user.rs`, `squeal-json` |
| C. Fail closed (recommended) | 1 host slot, the note says why. Every valid cap is a positive integer, so 1 never exceeds one. | ≤1 MiB plus tree | bounded | `user.rs` (a refused variant), `settings.rs` |
| D. Larger bound, then C | Caps kept up to the new bound | bound-sized | bound-sized | C plus a constant |
| E. Streaming extractor for `capacity.*` | Caps kept | O(depth), but the note's problem list must be capped | one pass, N real paths | new parser; risk of a note mismatch |

For special files, C has two variants. Refuse them all with 1 slot (simplest, never over a cap). Or give the defaults, as stable gets from `/dev/null`: its empty text fails to parse and stable falls back to the defaults. Only a FIFO that has a writer can give stable a valid cap.

## Recommendation for Squeal

1. **Before activating 372, fix the exec reader.** Route `hold/permit` `slots()` and the estimate's capacity read through `squeal_policy::user::load_user_config`. That accepts `2.0`, normalizes `projects` keys and bounds the read.
2. **User config: option C.** Keep the 1 MiB descriptor read. Add a `Refused` outcome for size, depth and special files, separate from `Unreadable`, `Malformed` and `Missing`, which keep stable's defaults and note. Map `Refused` to `host_slots = 1`, no project entry (1 already fits under any project cap) and the configured or default share. The note names the file and the reason. Index the `projects` leaf with a hash map to remove the quadratic step.
3. **Common config: stream it.** Read it line by line, exactly, in memory bounded by about `PATH_MAX` per value. Keep the `.git` file's 1 MiB refusal. Leave `daemon_lane/factory.rs` unchanged, as the parent decided.
4. **Run `resolve` on the registering root's start path**, before that root's limits are published. Never run it on the agent thread or the socket thread. This is the coordinator's call (repo-local).
5. **Regression tests.** Compare to stable in `tests/host_settings` where stable terminates:
   - a 2 KB file nested 1,001 deep with `hostSlots: 2`: Rust ≤ 2;
   - a valid file just over 1 MiB with a host and a project cap: Rust ≤ each cap;
   - a FIFO with no writer: returns within a timeout, Rust only;
   - `/dev/null`: the variant the human chooses;
   - a malformed small file: unchanged defaults and note;
   - a linked worktree of a submodule whose common config is over 1 MiB, with `core.worktree` last: the same key as stable;
   - about 50,000 `projects` keys: `resolve` within a fixed time;
   - CLI exec with `2.0` and `2e0`: 2 slots;
   - estimate with a trailing-slash or symlinked key: the cap applies.

## Open questions for the human

1. **A user config Rust will not read: one slot or the defaults?** This happens when the file is over 1 MiB or nested more than 1,000 deep, while stable reads it whole. With one slot (recommended), validation is slow on that machine until the file is fixed, and a note says why. With the defaults (as 372 is now), Squeal can run up to CPUs−1 tests at once, past a limit the user wrote down. Example: `hostSlots: 2` on 16 CPUs gives up to 15 Rust permits. How often this happens is not measured. Either choice is a D15 difference.
2. **A config that is a device or a FIFO: one slot, or stable's defaults?** Stable falls back to the defaults for an empty device such as `/dev/null`, and hangs on a FIFO that has no writer.

## Sources

- Rust at `b20a0249e5`:
  - `rust/crates/squeal-daemon/src/host_pool/settings.rs`, `settings/repository.rs`, `settings/NOTES.md`, `host_pool/NOTES.md`
  - `rust/crates/squeal-policy/src/user.rs`, `file.rs:50-72`, `text.rs:109-135`
  - `rust/crates/squeal-json/src/parse.rs`, `object.rs`, `lib.rs`
  - `rust/crates/squeal-presence/src/host/pool/permit.rs`, `host/slot.rs`
  - `rust/crates/squeal-cli/src/hold/permit/mod.rs`, `status_at/estimate/pool.rs`
  - `rust/crates/squeal-ps/src/model/host.rs`, `squeal-daemon/src/context/external.rs`, `registration/mod.rs`
- Stable `squeal--v0.1.812`: `src/core/daemon/user-config.ts`, `config-file.ts`, `daemon.ts:414-433`, `src/core/fs/git-layout.ts`, `src/cli/local-permit.ts`.
- 032 spec D14 to D16. `tasks/beta-5-r6-host.md` (372 brief and disposition, 389, 400). `research/beta-5-r6-host.md`, `research/beta-5-validation.md` "032-372".
