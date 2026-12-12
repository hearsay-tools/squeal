# Open rows: Feature 032: Rust core

The coordinator keeps this file (`docs/board.md`, Layout); workers do not edit it. A finished row moves to `docs/board/archived/032-rust-core.md`.

## Feature 032: Rust core

Spec folder `specifications/032-rust-core/` (stage: approved 2026-12-11; ADR `decisions/0006-rust-core-rewrite.md`). Research: `research/frozen-store-and-keys.md`, `research/wire-and-cli-contracts.md`, `research/toolchain-and-platform.md`. Coordinator `4ff61713` for Waves 4 to 6. Waves 5 to 12 are the roadmap of spec D12; their rows are written when the wave before them is reviewed. `rust-parity` rows (spec D3, D13) go under their own heading below as TypeScript fixes arrive.

### Carried to Wave 5 and later (coordinator `4ff61713`, 2026-12-12)

Waves 0 through 4 are on main. The quality scan is in `quality/2026-12.md`. D14 settles the environment and VT decisions. Notes the next briefs must carry (details in `specifications/032-rust-core/status.md`):

- Wave 5: `pinnedNode` (D10), `WorktreeEnv`, explicit temp roots. Read `reviews/wave-4.md` and `reviews/wave-4-r2.md` Wave 5 inputs. Reap a host that outlives the bounded kill poll in the background (S1). Use verified host identity before JS keying, `JsString` imports and per-observation `InstallSource`. Reject patch cycles and escapes, including missing targets. Preserve logical link names. Carry 032-43 into tier scheduling.
- Wave 6: retain path ids and metadata digests rather than trees of strings; no transaction spans an external wait. The SQLite errors the reader does not map are not proven unreachable. `worktree_exits` applies to one engine, not the clone.
- Later: 032-24 to 032-28 wait for their own ports. Older code and lint stores stay `KNOWN` gaps until cutover (D8). The command path that harness lines print is decided at cutover (D12 Wave 11; three `KNOWN` gaps on both binaries).
- Running commands: path lists go to git on stdin or under a byte bound, never unbounded argv (rows 032-24, 032-27, 032-28; 032-29 landed). `squeal-exec` copies Node's `execFile`/`spawnSync` exactly, so a `docker` or `git` that ignores SIGTERM hangs TypeScript and Rust alike. A bounded wait belongs in both, as a TypeScript fix plus a rust-parity row.
- Accepted exceptions: the local time zone under a `TZ` Node rejects (`squeal-zone` NOTES), and `compare_utf16`'s private-use clamp next to a lone surrogate (`squeal-code` NOTES).
- Known divergences recorded in NOTES: `ps-source`'s `tree.ts` drops a BOM; `ps-model` deep JSON and a lone-surrogate escape in store values. Text `ps` (without `--json` or `--locks`) exits 2 in this build.
- TypeScript wording bug: `src/core/ps/work.ts` prints "its record, token and last use are has a format this release does not know"; a maintenance fix regenerates six lines of `test/contracts/ps-snapshot/`.

### rust-parity: TypeScript fixes the Rust port must carry (spec D3, D13)

Each row names a TypeScript behaviour fix that landed in maintenance mode and the cases both implementations must pass. The Rust `ci` commands do not exist yet, so the CLI cases are KNOWN gaps in `test/contracts/binary-gaps.ts` ("ci commands not in Rust yet (spec 032 rust-parity row)"); the row is done when the Rust `ci` port passes them and the gap entries are removed (an UNEXPECTED PASS fails until then).

| Task | Status | Scope | Done when |
|---|---|---|---|
| 032-24 rust-parity for 018-108: `ci export` with more rewritten paths than one command line holds, byte-exact git name matching (0.1.804) | planned (with the Rust `ci` port) | fixture contract `test/contracts/ci/` kind `git-names` (7 cases); path lists go to git on stdin, never argv (coordinator `ee5e5c6c`) | the Rust `ci export` reproduces the `git-names` cases |
| 032-25 rust-parity for 018-109: `ci record`'s end-hash child that cannot start rejects once (0.1.804) | planned (with the Rust `ci` port) | fixture contract `test/contracts/ci/` kind `end-child-start` (1 case) | the Rust `ci record` reproduces it |
| 032-26 rust-parity for 018-110: `ci record` and `ci export` say when a part is withheld whole (0.1.805) | planned (with the Rust `ci` port) | fixture contract `test/contracts/ci/` kinds `withheld-record` (14) and `withheld-export` (6); CLI parity cases `cli/ci-export-withheld-shard` and `cli/ci-export-withheld-all` (`test/contracts/cli/ci-cases.ts`), both KNOWN Rust gaps | the Rust `ci` commands reproduce the fixture cases, both CLI cases pass byte for byte and their gap entries are gone |
| 032-27 rust-parity for 018-111: `squeal code`'s keeper lists moves with a bounded pathspec list (0.1.806) | planned (with the Rust run-evidence port) | fixture contract `test/contracts/path-bounds/` kind `listing-pathspecs`: pathspecs while they fit 100 paths and 16 KiB (`COMMAND_LINE_PATH_BYTES`, each path's UTF-8 bytes + 1, `src/core/fs/command-line.ts`, spec 018 D44), none past it, names kept by bytes; no CLI case, since `squeal code` prints the same on both sides of the bound (coordinator `ee5e5c6c`) | the Rust keeper reproduces the `listing-pathspecs` cases |
| 032-28 rust-parity for 018-111: pytest's file list on its command line is bounded (0.1.806) | planned (with the Rust pytest port, spec D12 Wave 8) | fixture contract `test/contracts/path-bounds/` kind `pytest-argv`: a tier's batches by `batchSize` and 16 KiB of cwd-relative argv; a file alone past the bound runs alone. Jest's split stays in the Node runner host and has no shared case | the Rust pytest runner reproduces the `pytest-argv` cases |
| 032-43 rust-parity for 011-499 (#375): promoted tiers on a narrower remote | planned (Wave 5 scheduler, D12) | `test/contracts/promoted-tier/`: remote grant, no local lease, half-timeout wall budget and estimated end | Rust reproduces the chunk boundaries and estimates and does not claim local slots for fully remote batches. |
| 032-56 rust-parity for 005-164: rejected check groups | planned (with the Rust `checks` port) | `test/contracts/cli/`: rejected-only and mixed groups | Rust shows the config problems and effective checks byte for byte and the corresponding binary gaps are removed. |

### Wave 5: per-worktree observation, keys and scheduling (D10, D12, D14; `tasks/wave-5.md`)

Also 032-43 above, after 032-47 and the TypeScript regression fixture.

| Task | Status | Scope | Done when |
|---|---|---|---|
| 032-44 WorktreeEnv and pinned Node | running (`4d1bc023`) | `squeal-worktree`: registration inputs, project pin search and bounded child settings | Two roots have independent HOME, PATH, cwd, temp and Node answers. Pin reasons, managers, shims and timeouts tested. |
| 032-45 Native watcher and debounce | running (`792fe521`) | `squeal-watch`: inotify and FSEvents, bounded feed and loss recovery signal | Native create, rename, delete, new subtrees and teardown pass on Linux and macOS. Clock tests cover save holds, max latency, exclusions, overflow and periodic reconciliation. |
| 032-46 Content revision ledger | running (`594ae0b0`) | `squeal-engine` paths and revisions: per-root u32 ids, settled reads and staged changes | Seed, races, retries, conflicts, no-ops, deletes and restarts keep provenance and monotonic numbering. |
| 032-47 Tier planner and quiet timers | running (`67ed93cd`) | `squeal-scheduler`: queues, lane admission, grant widths, priorities, cancellations, wakeups and retries | Deterministic clock tests cover supersession, promotion, slow tiers, quiet boundaries, holds and partial runs. |
| 032-48 Worktree install reader | planned (after 46) | engine disk `InstallSource` | Real npm/pnpm, aliases, cycles, missing and existing escapes and reinstall prove the D3 adapter. |
| 032-49 Pinned Node in pathless status | planned (after 44) | D10 status consumer, conditional post-read probe, gap removals | JSON/text parity on both Nodes, no probe for agreement, no WAL held during probe. |
| 032-50 Runner session | running (`893f2de2`) | `squeal-wire`: eventful host calls, Wave 4 S1 | Real discovery, closure and run APIs keep events and loss visible. Delayed exit reaped off caller path. |
| 032-51 Content keys and impact | planned (after 46, 48, 50) | engine keying, reverse dependencies, environment and closure assembly | Verified host and native identities, actual TS bytes, config, listings, packages and missing inputs drive precise or conservative invalidation. |
| 032-52 Listing reconciliation | planned (after 45, 46) | engine membership, directory views, bounded git and recovery | Hints and full passes agree after overflow, ignore changes, HEAD moves, additions, renames and deletion. |
| 032-53 Accept results | planned (after 46, 50) | engine result validation, known state and transitions | Stale, unstable, incomplete, duplicate and cancelled evidence never masquerades as current. Fail, changed fail and recovery are distinct. |
| 032-54 WorktreeEngine | planned (after 43–53) | bind observation, scheduler, keys and real JS host into a single driveable engine | Two worktrees make progress independently; edits supersede runs, timers fire, loss is visible and state is ready for Wave 6 persistence. |
| 032-55 Live engine proof | planned (after 54) | engine integration tests, CI and Wave 6 handoff | Real git and bundled Node on both versions: edit, fail, repeat, recovery, stale rejection, relisting and teardown without injected hints. |
