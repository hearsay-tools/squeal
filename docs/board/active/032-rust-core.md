# Open rows: Feature 032: Rust core

The coordinator keeps this file (`docs/board.md`, Layout); workers do not edit it. A finished row moves to `docs/board/archived/032-rust-core.md`.

## Feature 032: Rust core

Spec folder `specifications/032-rust-core/` (stage: approved 2026-12-11; ADR `decisions/0006-rust-core-rewrite.md`). Research: `research/frozen-store-and-keys.md`, `research/wire-and-cli-contracts.md`, `research/toolchain-and-platform.md`. Coordinator `4398b747`. Waves 3 to 12 are the roadmap of spec D12; their rows are written when the wave before them is reviewed. `rust-parity` rows (spec D3, D13) go under their own heading below as TypeScript fixes arrive.

### Wave 3c: text `status` and `ps --json` at parity (spec D12; brief `specifications/032-rust-core/tasks/wave-3c.md`)

The last rows of spec D12's Wave 3, in parallel on disjoint files. Wave 4 is briefed by the next coordinator session (the human, 2026-12-12).

| Task | Status | Scope | Done when |
|---|---|---|---|
| 032-22 pathless text `squeal status` (`--full`, `--notes`) at parity | planned | the assembly from the snapshot through `squeal-text`, the no-daemon notice with `git status` (also closes the gap `cli/code-dead-daemon-hashes`), the harness lines and `statusCommand`, `timedStatus`, `--full`'s imports; `squeal-sections`' `iso.rs` and `squeal-states`' lease-wait parser onto the shared ones | new parity cases in `test/contracts/cli/status-text-cases.ts` pass byte for byte; harness cases that print the bundle path are KNOWN gaps until cutover; a live-store smoke run is in the NOTES |
| 032-23 `squeal ps --json`, `--repo`, `--locks` at parity | planned | the `ps` snapshot, shape, flags and lock holders over `squeal-ps`'s model, with production sources wired in the CLI | golden `test/contracts/ps-snapshot/` matches TypeScript's stdout bytes in `cargo test`; the binary's live `ps --json` parses; a masked live diff against TypeScript is in the NOTES |

### rust-parity: TypeScript fixes the Rust port must carry (spec D3, D13)

Each row names a TypeScript behaviour fix that landed in maintenance mode and the cases both implementations must pass. The Rust `ci` commands do not exist yet, so the CLI cases are KNOWN gaps in `test/contracts/binary-gaps.ts` ("ci commands not in Rust yet (spec 032 rust-parity row)"); the row is done when the Rust `ci` port passes them and the gap entries are removed (an UNEXPECTED PASS fails until then).

| Task | Status | Scope | Done when |
|---|---|---|---|
| 032-24 rust-parity for 018-108: `ci export` with more rewritten paths than one command line holds, byte-exact git name matching (0.1.804) | planned (with the Rust `ci` port) | fixture contract `test/contracts/ci/` kind `git-names` (7 cases); path lists go to git on stdin, never argv (coordinator `ee5e5c6c`) | the Rust `ci export` reproduces the `git-names` cases |
| 032-25 rust-parity for 018-109: `ci record`'s end-hash child that cannot start rejects once (0.1.804) | planned (with the Rust `ci` port) | fixture contract `test/contracts/ci/` kind `end-child-start` (1 case) | the Rust `ci record` reproduces it |
| 032-26 rust-parity for 018-110: `ci record` and `ci export` say when a part is withheld whole (0.1.805) | planned (with the Rust `ci` port) | fixture contract `test/contracts/ci/` kinds `withheld-record` (14) and `withheld-export` (6); CLI parity cases `cli/ci-export-withheld-shard` and `cli/ci-export-withheld-all` (`test/contracts/cli/ci-cases.ts`), both KNOWN Rust gaps | the Rust `ci` commands reproduce the fixture cases, both CLI cases pass byte for byte and their gap entries are gone |

### Later: rows the roadmap of spec D12 needs before cutover (briefed when their wave comes)

| Task | Status | Scope | Done when |
|---|---|---|---|
| 032-09 npm and pnpm lockfile readers in `squeal-keys` (installed fingerprint, dependency segments) | planned | the readers behind `installedDependencies` and `dependencyKeys` (`src/core/keys/packages.ts`, `pnpm-install.ts`, `pnpm-lockfile.ts`, `hidden-lockfile.ts`, about 1,050 lines); split from 032-06 on 2026-12-11 for size | `cargo test` reproduces the 16 `corpusKey` vectors and the pending list in `squeal-keys` is empty |
