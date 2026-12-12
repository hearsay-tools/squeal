# Open rows: Feature 032: Rust core

The coordinator keeps this file (`docs/board.md`, Layout); workers do not edit it. A finished row moves to `docs/board/archived/032-rust-core.md`.

## Feature 032: Rust core

Spec folder `specifications/032-rust-core/` (stage: approved 2026-12-11; ADR `decisions/0006-rust-core-rewrite.md`). Research: `research/frozen-store-and-keys.md`, `research/wire-and-cli-contracts.md`, `research/toolchain-and-platform.md`. Coordinator `4398b747`. Waves 3 to 12 are the roadmap of spec D12; their rows are written when the wave before them is reviewed. `rust-parity` rows (spec D3, D13) go under their own heading below as TypeScript fixes arrive.

### Carried to Wave 4 and later (coordinator `4398b747`, 2026-12-12)

Spec D12's Wave 3 is done (Waves 3, 3b, 3c). The human plans a quality scan over `rust/` and a fresh coordinator for Waves 4 to 6 (daemon core, Open question 1). Notes the next briefs must carry (details in `specifications/032-rust-core/status.md`):

- Before Wave 4's brief: `CheckError` text in UTF-16. The VtPattern decision goes to the human before the daemon wave. Each root's policy is leaked once (`Box::leak`), which a daemon must own instead. The states are read twice. The SQLite error variants the port does not map are not proven unreachable.
- Before Wave 5: Open question 1 (the environment hash under Rust), and `pinnedNode` (spec D10). Older code and lint stores stay `KNOWN` gaps until cutover (D8). The command path that harness lines print is decided at cutover (D12 Wave 11; three `KNOWN` gaps on both binaries).
- Running commands: path lists go to git on stdin or under a byte bound, never unbounded argv (rows 032-24, 032-27 to 032-29). `squeal-exec` copies Node's `execFile`/`spawnSync` exactly, so a `docker` or `git` that ignores SIGTERM hangs TypeScript and Rust alike. A bounded wait belongs in both, as a TypeScript fix plus a rust-parity row.
- Accepted exceptions: the local time zone under a `TZ` Node rejects (`squeal-zone` NOTES), and `compare_utf16`'s private-use clamp next to a lone surrogate (`squeal-code` NOTES).
- Known divergences recorded in NOTES: `ps-source`'s `tree.ts` drops a BOM; `ps-model` deep JSON and a lone-surrogate escape in store values. Text `ps` (without `--json` or `--locks`) exits 2 in this build.
- TypeScript wording bug: `src/core/ps/work.ts` prints "its record, token and last use are has a format this release does not know"; a maintenance fix regenerates six lines of `test/contracts/ps-snapshot/`.
- Row 032-09 (the lockfile readers) is still open below; the rust-parity rows wait for their ports.

### rust-parity: TypeScript fixes the Rust port must carry (spec D3, D13)

Each row names a TypeScript behaviour fix that landed in maintenance mode and the cases both implementations must pass. The Rust `ci` commands do not exist yet, so the CLI cases are KNOWN gaps in `test/contracts/binary-gaps.ts` ("ci commands not in Rust yet (spec 032 rust-parity row)"); the row is done when the Rust `ci` port passes them and the gap entries are removed (an UNEXPECTED PASS fails until then).

| Task | Status | Scope | Done when |
|---|---|---|---|
| 032-24 rust-parity for 018-108: `ci export` with more rewritten paths than one command line holds, byte-exact git name matching (0.1.804) | planned (with the Rust `ci` port) | fixture contract `test/contracts/ci/` kind `git-names` (7 cases); path lists go to git on stdin, never argv (coordinator `ee5e5c6c`) | the Rust `ci export` reproduces the `git-names` cases |
| 032-25 rust-parity for 018-109: `ci record`'s end-hash child that cannot start rejects once (0.1.804) | planned (with the Rust `ci` port) | fixture contract `test/contracts/ci/` kind `end-child-start` (1 case) | the Rust `ci record` reproduces it |
| 032-26 rust-parity for 018-110: `ci record` and `ci export` say when a part is withheld whole (0.1.805) | planned (with the Rust `ci` port) | fixture contract `test/contracts/ci/` kinds `withheld-record` (14) and `withheld-export` (6); CLI parity cases `cli/ci-export-withheld-shard` and `cli/ci-export-withheld-all` (`test/contracts/cli/ci-cases.ts`), both KNOWN Rust gaps | the Rust `ci` commands reproduce the fixture cases, both CLI cases pass byte for byte and their gap entries are gone |
| 032-27 rust-parity for 018-111: `squeal code`'s keeper lists moves with a bounded pathspec list (0.1.806) | planned (with the Rust run-evidence port) | fixture contract `test/contracts/path-bounds/` kind `listing-pathspecs`: pathspecs while they fit 100 paths and 16 KiB (`COMMAND_LINE_PATH_BYTES`, each path's UTF-8 bytes + 1, `src/core/fs/command-line.ts`, spec 018 D44), none past it, names kept by bytes; no CLI case, since `squeal code` prints the same on both sides of the bound (coordinator `ee5e5c6c`) | the Rust keeper reproduces the `listing-pathspecs` cases |
| 032-28 rust-parity for 018-111: pytest's file list on its command line is bounded (0.1.806) | planned (with the Rust pytest port, spec D12 Wave 8) | fixture contract `test/contracts/path-bounds/` kind `pytest-argv`: a tier's batches by `batchSize` and 16 KiB of cwd-relative argv; a file alone past the bound runs alone. Jest's split stays in the Node runner host and has no shared case | the Rust pytest runner reproduces the `pytest-argv` cases |
| 032-29 rust-parity for 018-111: the runner-host client's tree paths and membership (0.1.806) | planned (with the Rust runner-host client, spec D12 Wave 4) | fixture contract `test/contracts/path-bounds/` kinds `tree-paths` (`treePathsFor`: literal pathspecs, or the whole tree past 256 paths or 16 KiB) and `tree-members` (membership of asked paths from git's raw name bytes, the same on both sides of both caps; an invalid-UTF-8 tracked name never makes the U+FFFD-spelled path a member). Behaviour to carry: the first full sync (`treePaths`/`treeEntries`, clean-index entries) leaves out names no UTF-8 reads | the Rust client reproduces both kinds and its first full sync leaves out non-UTF-8 names |

### Later: rows the roadmap of spec D12 needs before cutover (briefed when their wave comes)

| Task | Status | Scope | Done when |
|---|---|---|---|
| 032-09 npm and pnpm lockfile readers in `squeal-keys` (installed fingerprint, dependency segments) | planned | the readers behind `installedDependencies` and `dependencyKeys` (`src/core/keys/packages.ts`, `pnpm-install.ts`, `pnpm-lockfile.ts`, `hidden-lockfile.ts`, about 1,050 lines); split from 032-06 on 2026-12-11 for size | `cargo test` reproduces the 16 `corpusKey` vectors and the pending list in `squeal-keys` is empty |
