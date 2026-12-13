# Open rows: Feature 032: Rust core

The coordinator keeps this file (`docs/board.md`, Layout); workers do not edit it. A finished row moves to `docs/board/archived/032-rust-core.md`.

## Feature 032: Rust core

Spec folder `specifications/032-rust-core/` (stage: approved 2026-12-11; ADR `decisions/0006-rust-core-rewrite.md`). Research: `research/frozen-store-and-keys.md`, `research/wire-and-cli-contracts.md`, `research/toolchain-and-platform.md`. Coordinator `4ff61713` for Waves 4 to 6. Waves 7 to 12 are the roadmap of spec D12; their rows are written when the wave before them is reviewed. `rust-parity` rows (spec D3, D13) go under their own heading below as TypeScript fixes arrive.

### Carried to Wave 6 and later (coordinator `4ff61713`, 2026-12-13)

Waves 0 through 5 are on main. See `quality/2026-12.md`, `quality/2026-12-2.md` and `quality/2026-12-3.md`. D14 settles the environment and VT decisions. Notes the next briefs must carry (details in `specifications/032-rust-core/status.md`):

- Wave 6: read `reviews/wave-5*.md` and `squeal-engine/src/assembly/NOTES.md`. Preserve exact write acknowledgements including unnumbered observations. Restore `Seed::exact` only with a proven matching inventory and complete file snapshot, including after a crash at the same revision. Keep registration temp cleanup bounded. Correct S1 estimates to `max(file, sum(tests))`.
- D14: #379 tracks the replacement patch exception. Triage decides timing relative to cutover. The original hard-link edits are covered.
- Wave 6: retain path ids and metadata digests rather than trees of strings; no transaction spans an external wait. The SQLite errors the reader does not map are not proven unreachable. `worktree_exits` applies to one engine, not the clone.
- Later: 032-24 to 032-28 wait for their own ports. Older code and lint stores stay `KNOWN` gaps until cutover (D8). The command path that harness lines print is decided at cutover (D12 Wave 11; three `KNOWN` gaps on both binaries).
- Running commands: path lists go to git on stdin or under a byte bound, never unbounded argv (rows 032-24, 032-27, 032-28; 032-29 landed). `squeal-exec` copies Node's `execFile`/`spawnSync` exactly, so a `docker` or `git` that ignores SIGTERM hangs TypeScript and Rust alike. A bounded wait belongs in both, as a TypeScript fix plus a rust-parity row.
- Accepted exceptions: the local time zone under a `TZ` Node rejects (`squeal-zone` NOTES), and `compare_utf16`'s private-use clamp next to a lone surrogate (`squeal-code` NOTES).
- Known divergences recorded in NOTES: `ps-source`'s `tree.ts` drops a BOM; `ps-model` deep JSON and a lone-surrogate escape in store values. Text `ps` (without `--json` or `--locks`) exits 2 in this build.
- TypeScript wording bug: `src/core/ps/work.ts` prints "its record, token and last use are has a format this release does not know"; a maintenance fix regenerates six lines of `test/contracts/ps-snapshot/`.

### Wave 6: one development daemon per clone

Briefs in `specifications/032-rust-core/tasks/wave-6.md`. Scratch only. The development entrypoint does not ship.

| Task | Status | Scope | Done when |
|---|---|---|---|
| 032-58 Scratch boundary and allocator | review | `squeal-daemon`, private clone layout, dependencies and jemalloc | Linked roots share private paths, live aliases fail closed, background and explicit purge controls verified. |
| 032-59 Estimate and quiet engine | review | `squeal-engine` assembly, Wave 5 S1 and idle release | File and case time are not double counted. Quiet releases hosts, not evidence or scheduled work. Edits and requests wake validation. |
| 032-60 Shared admission | review | `squeal-scheduler` clone capacity | Simultaneous offers respect the budget, prefer edits and return slots exactly once even on panic. |
| 032-72 Terminal settlement and run identity | review | engine flight after 59, quality Q2 and Q12 | A report under conflict reaches stale ack without new dispatch. The writer sees original run facts even on loss. |
| 032-73 Keyed closure and module glob evidence | review | engine keying after 59, quality Q4 and Q5 | Pending inventory exposes ordered closure paths distinct from stability inputs. Restored module globs still affect importers. |
| 032-74 Shared input growth | review | engine assembly after 72–73, live peer evidence at refinement | A peer's new observed input revokes readiness and refresh rekeys like restart, without changing an outstanding write. |
| 032-61 Three independent writers | review | `writer`, after 58 | Each contract database runs atomic jobs in root order with priority across roots, bounded retry, metrics and idle shrink. |
| 032-62 Revisions and exact restart evidence | review | `ledger`, after 58 | Hashes and revisions commit together. Only exact membership proven against complete rows survives same-revision crash tests. |
| 032-63 Inventory and learned inputs | review | `inventory`, after 58 and 73 | Replacement, removal, durable observed sets and environment records round trip across roots. |
| 032-64 Results and trusted history | review | `results`, after 58 and 72 | Atomic runs, states, transitions and only accepted keyed results restore provenance without borrowing a peer's state. |
| 032-65 Socket and client | review | `socket`, after 58 | Slow or malformed clients cannot block ping. Routing, deadlines, lifecycle, clone and version checks hold. |
| 032-66 Singleton and launch | running (`692a2c0b`) | `launch`, after 58 | Concurrent ensures join one successor. Linux scope and setsid fallback have bounded outcomes and safe restart. |
| 032-67 Journal and recovery | review | `journal`, after 61–64 | Exact token ack, rollback, ambiguous commit and restart proven against real engine batches. |
| 032-68 Independent engine owners | review | `registration`, after 59, 60 and 67 | Each engine progresses independently through waits, panic, retirement and re-registration. Fresh reads await reconciliation. |
| 032-69 Clone service | review | `service` and development binary, after 65, 66 and 68 | One guarded daemon serves registered roots with isolated configuration and lifecycle, idle release and safe drain. |
| 032-70 Process proof | review | daemon live tests and Rust parity, after 69 | Both Node pairings drive actual linked roots through edits, validation, idle, crash and recovery without touching live stores. |
| 032-71 Initial memory and lock smoke | running (`51e401b8`) | boat.dev research after integration | Record measured idle PSS including children, writer queue and SQLite contention against the historical wt-3 baseline, with limitations. |

032-71 pending (2026-12-13). Historical TS `wt-3` reference `47876a34b5` (spec 025 `research/idle-ram-baseline.md`), not a paired launcher benchmark (Wave 10). Both development daemon runs on boat.dev use three linked 500-file roots, one split across two projects, concurrent edits, idle twice and retirement. Compare PSS including children, writer queue and SQLite contention.

- `c34308e1` measures superseded `5655d1733d` (review `51203332`, FAIL). Two roots had 481 known files each while the split root still had none. The latter progressed near drain. See `research/wave-6-fairness.md` for the reproduced loss of admission.
- `51e401b8` repeats on `cca4bcd06c` (base `45b2490a07`) alongside independent review `37ef1c3f`. Journal revocation and unrelated peer growth changed the measured paths. Check the first progress of each root as well as settlement.

### rust-parity: TypeScript fixes the Rust port must carry (spec D3, D13)

Each row names a TypeScript behaviour fix that landed in maintenance mode and the cases both implementations must pass. The Rust `ci` commands do not exist yet, so the CLI cases are KNOWN gaps in `test/contracts/binary-gaps.ts` ("ci commands not in Rust yet (spec 032 rust-parity row)"); the row is done when the Rust `ci` port passes them and the gap entries are removed (an UNEXPECTED PASS fails until then).

| Task | Status | Scope | Done when |
|---|---|---|---|
| 032-24 rust-parity for 018-108: `ci export` with more rewritten paths than one command line holds, byte-exact git name matching (0.1.804) | planned (with the Rust `ci` port) | fixture contract `test/contracts/ci/` kind `git-names` (7 cases); path lists go to git on stdin, never argv (coordinator `ee5e5c6c`) | the Rust `ci export` reproduces the `git-names` cases |
| 032-25 rust-parity for 018-109: `ci record`'s end-hash child that cannot start rejects once (0.1.804) | planned (with the Rust `ci` port) | fixture contract `test/contracts/ci/` kind `end-child-start` (1 case) | the Rust `ci record` reproduces it |
| 032-26 rust-parity for 018-110: `ci record` and `ci export` say when a part is withheld whole (0.1.805) | planned (with the Rust `ci` port) | fixture contract `test/contracts/ci/` kinds `withheld-record` (14) and `withheld-export` (6); CLI parity cases `cli/ci-export-withheld-shard` and `cli/ci-export-withheld-all` (`test/contracts/cli/ci-cases.ts`), both KNOWN Rust gaps | the Rust `ci` commands reproduce the fixture cases, both CLI cases pass byte for byte and their gap entries are gone |
| 032-27 rust-parity for 018-111: `squeal code`'s keeper lists moves with a bounded pathspec list (0.1.806) | planned (with the Rust run-evidence port) | fixture contract `test/contracts/path-bounds/` kind `listing-pathspecs`: pathspecs while they fit 100 paths and 16 KiB (`COMMAND_LINE_PATH_BYTES`, each path's UTF-8 bytes + 1, `src/core/fs/command-line.ts`, spec 018 D44), none past it, names kept by bytes; no CLI case, since `squeal code` prints the same on both sides of the bound (coordinator `ee5e5c6c`) | the Rust keeper reproduces the `listing-pathspecs` cases |
| 032-28 rust-parity for 018-111: pytest's file list on its command line is bounded (0.1.806) | planned (with the Rust pytest port, spec D12 Wave 8) | fixture contract `test/contracts/path-bounds/` kind `pytest-argv`: a tier's batches by `batchSize` and 16 KiB of cwd-relative argv; a file alone past the bound runs alone. Jest's split stays in the Node runner host and has no shared case | the Rust pytest runner reproduces the `pytest-argv` cases |
| 032-56 rust-parity for 005-164: rejected check groups | planned (with the Rust `checks` port) | `test/contracts/cli/`: rejected-only and mixed groups | Rust shows the config problems and effective checks byte for byte and the corresponding binary gaps are removed. |
| 032-57 rust-parity for 011-304: `start` joins a live handoff | planned (Rust daemon lifecycle and launcher) | `test/contracts/start-handoff/cases.json`, TypeScript replay `test/cli/start-handoff.test.ts`, 011 C9 | Replay cleared and retained predecessor records, pre-registration pings, registration during the decision, equal start times and socket replacement. Only the proven predecessor receives stop. No second lock waiter or claim from the successor. The registered successor serves. |
