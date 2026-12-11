# Open rows: Feature 032: Rust core

The coordinator keeps this file (`docs/board.md`, Layout); workers do not edit it. A finished row moves to `docs/board/archived/032-rust-core.md`.

## Feature 032: Rust core

Spec folder `specifications/032-rust-core/` (stage: approved 2026-12-11; ADR `decisions/0006-rust-core-rewrite.md`). Research: `research/frozen-store-and-keys.md`, `research/wire-and-cli-contracts.md`, `research/toolchain-and-platform.md`. Coordinator `4398b747`. Waves 3 to 12 are the roadmap of spec D12; their rows are written when the wave before them is reviewed. `rust-parity` rows (spec D3, D13) go under their own heading below as TypeScript fixes arrive.

### Wave 0: scaffold, contracts and the binary hook (spec D1 to D7; brief `specifications/032-rust-core/tasks/wave-0.md`)

| Task | Status | Scope | Done when |
|---|---|---|---|
| 032-01 Cargo workspace under `rust/` and its own CI job | running (worker 87a66ca7, claude opus medium; spec approved by the human 2026-12-11) | `rust/` workspace with the four crates of D1 as stubs, toolchain pin 1.100.1, lints, `rustfmt.toml`, committed `Cargo.lock`; `.gitignore` `/rust/target/`; `.github/workflows/rust.yml` (D2); `"!rust/**"` in `ci.yml`'s paths | `cargo fmt --check`, `cargo clippy --locked --all-targets -- -D warnings` and `cargo test --locked` pass with the pinned toolchain; the `Rust` workflow is green on `ubuntu-24.04`, `ubuntu-24.04-arm` and `macos-26` for the candidate; `git status` after a build shows nothing under `rust/target`; no file outside the row's ownership changes |
| 032-02 Golden key vectors from TypeScript | running (worker 9f65a04c, claude opus high; spec approved by the human 2026-12-11) | `test/contracts/keys/` generator, `vectors.jsonl` and drift test (D4), over the validity corpus's `key` cases and the edge inputs of D4; named exports for `bodyHash` and `storeFailureText` only | the drift test passes; a one-character change to any key input in a scratch edit makes it fail (shown in the notes); every function listed in `research/frozen-store-and-keys.md` 3 has at least one vector; `test/keys/key-format.test.ts` and `test/version-sensitive.test.ts` pass; key format unchanged |
| 032-03 Store schema snapshot and typed row dump | running (worker deb186ec, claude opus high; spec approved by the human 2026-12-11) | `test/contracts/store/` generator, `schema.sql`, `rows.jsonl` and drift test (D5): every lazy table, index and trigger of the three stores forced; rows written through the real repositories with a pinned clock; encoded columns also in decoded form | the drift test passes; `schema.sql` holds every table of `research/frozen-store-and-keys.md` 1 (listed in the notes); a schema edit in a scratch change fails the test; no `src/` change |
| 032-04 `SQUEAL_BIN`, the test clock and the parity harness | running (worker 3c7a479c, claude opus medium; spec approved by the human 2026-12-11) | `test/helpers/squeal-bin.ts` used by the four spawn sites of D6; `test/contracts/binary-gaps.ts` on spec 016's `Gap` and `verdictOf`; `test/contracts/cli/` harness with one `code --json` and one `status --json` case on fixture stores (D7); `SQUEAL_TEST_NOW_MS` read where `src/cli/main.ts` builds `io.now` | with `SQUEAL_BIN` unset the harness is skipped and the four sites' tests pass as before; with `SQUEAL_BIN` set to the TypeScript bundle both cases pass byte for byte; a listed gap that passes is reported `UNEXPECTED PASS` and fails; a test proves `SQUEAL_TEST_NOW_MS` moves `status --json`'s clock fields |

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
