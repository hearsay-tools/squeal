# Open rows: Feature 032: Rust core

The coordinator keeps this file (`docs/board.md`, Layout); workers do not edit it. A finished row moves to `docs/board/archived/032-rust-core.md`.

## Feature 032: Rust core

Spec folder `specifications/032-rust-core/` (stage: approved 2026-12-11; ADR `decisions/0006-rust-core-rewrite.md`). Research: `research/frozen-store-and-keys.md`, `research/wire-and-cli-contracts.md`, `research/toolchain-and-platform.md`. Coordinator `4398b747`. Waves 3 to 12 are the roadmap of spec D12; their rows are written when the wave before them is reviewed. `rust-parity` rows (spec D3, D13) go under their own heading below as TypeScript fixes arrive.

### Wave 2d: Slice 1b, the assembly of `status --json` (spec D7, D10; brief `specifications/032-rust-core/tasks/wave-2d.md`)

Waves 2b and 2c (archived) proved every section of the snapshot, and the facts and probes they read, against golden contracts generated from TypeScript; row 032-08 assembles them into the command.

| Task | Status | Scope | Done when |
|---|---|---|---|
| 032-08 pathless `squeal status --json` at parity (1b) | running (worker b9e75069, claude opus high) | the snapshot's assembly and key order (`snapshot.ts`), `statusSnapshotJson`, exit codes and unavailable JSON, `sharedOf`; review wave-2c-r2 N3 and the clean-ups the brief lists | every `status` case byte-identical in the `Rust parity` workflow; the old-store case and the pinned-Node probe (`shared.ref` with a Node mismatch) listed `KNOWN`; `cli/status-json` unlisted; a live-store smoke run in the notes |

### Later: rows the roadmap of spec D12 needs before cutover (briefed when their wave comes)

| Task | Status | Scope | Done when |
|---|---|---|---|
| 032-09 npm and pnpm lockfile readers in `squeal-keys` (installed fingerprint, dependency segments) | planned | the readers behind `installedDependencies` and `dependencyKeys` (`src/core/keys/packages.ts`, `pnpm-install.ts`, `pnpm-lockfile.ts`, `hidden-lockfile.ts`, about 1,050 lines); split from 032-06 on 2026-12-11 for size | `cargo test` reproduces the 16 `corpusKey` vectors and the pending list in `squeal-keys` is empty |
