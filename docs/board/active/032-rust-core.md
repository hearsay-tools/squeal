# Open rows: Feature 032: Rust core

The coordinator keeps this file (`docs/board.md`, Layout); workers do not edit it. A finished row moves to `docs/board/archived/032-rust-core.md`.

## Feature 032: Rust core

Spec folder `specifications/032-rust-core/` (stage: approved 2026-12-11; ADR `decisions/0006-rust-core-rewrite.md`). Research: `research/frozen-store-and-keys.md`, `research/wire-and-cli-contracts.md`, `research/toolchain-and-platform.md`. Coordinator `4398b747`. Waves 3 to 12 are the roadmap of spec D12; their rows are written when the wave before them is reviewed. `rust-parity` rows (spec D3, D13) go under their own heading below as TypeScript fixes arrive.

### Wave 1: Rust foundations (spec D4, D8, D9; brief written after Wave 0's review)

| Task | Status | Scope | Done when |
|---|---|---|---|
| 032-05 `squeal-json`, `squeal-store`, layout and ids, `--version` | planned | JSON writer of D9; read-only store access of D8 with the tolerance cases of D5; worktree root, common dir, worktree and clone ids; `squeal --version` from `package.json` | `cargo test` passes, including `store/rows.jsonl` decoded identically and the four tolerance cases; `--version` matches TypeScript |
| 032-06 `squeal-keys` reproduces the vectors | planned | every hash of D4 with the three traps as explicit functions | `cargo test` reproduces every line of `keys/vectors.jsonl` |

### Wave 2: Slice 1 (spec D7, D10; brief written after Wave 1's review)

| Task | Status | Scope | Done when |
|---|---|---|---|
| 032-07 pathless `squeal code` at parity (1a) | planned | `code`, `--json`, `--changed`, `--told`, no paths | every `code` case under `test/contracts/cli/` byte-identical in the `Rust` job; a live-store smoke run in the notes |
| 032-08 pathless `squeal status --json` at parity (1b) | planned | presence rules, daemon lock probe, code and lint sections | every `status` case byte-identical in the `Rust` job; the old-store case is a listed `KNOWN` gap (D8); a live-store smoke run in the notes |
