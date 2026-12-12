# Open rows: Feature 032: Rust core

The coordinator keeps this file (`docs/board.md`, Layout); workers do not edit it. A finished row moves to `docs/board/archived/032-rust-core.md`.

## Feature 032: Rust core

Spec folder `specifications/032-rust-core/` (stage: approved 2026-12-11; ADR `decisions/0006-rust-core-rewrite.md`). Research: `research/frozen-store-and-keys.md`, `research/wire-and-cli-contracts.md`, `research/toolchain-and-platform.md`. Coordinator `4398b747`. Waves 3 to 12 are the roadmap of spec D12; their rows are written when the wave before them is reviewed. `rust-parity` rows (spec D3, D13) go under their own heading below as TypeScript fixes arrive.

### Wave 3: text `status` and `ps --json`, first rows (spec D12; brief `specifications/032-rust-core/tasks/wave-3.md`)

Wave 3 runs in sub-waves like Slice 1b. Next after these two: 3b, the status section renderers (032-19) and the `ps` snapshot with `ps --json` at parity (032-20); then 3c, the text `status` assembly (032-21). Those rows are written after this wave's review.

| Task | Status | Scope | Done when |
|---|---|---|---|
| 032-17 status text helpers and local time in a new `squeal-text` crate | planned | the exports `formatStatus` and the status renderers call from `src/core/text.ts`, `state/check-name.ts`, `state/slow-text.ts`, `state/group-text.ts`, `retry/text.ts`; an injected zone with `localtime_r` in production | golden `test/contracts/status-text/` matches in `cargo test`; Rust's local offsets equal Node's under six `TZ` values |
| 032-18 the `ps` host source in a new `squeal-ps` crate | planned | `src/core/ps/source.ts`, `proc.ts` (root and command runner injected), `darwin.ts`; presence's `/proc` stat reader becomes the same reader | golden `test/contracts/ps-source/` over `test/ps/fixture.ts` trees matches in `cargo test`; presence and host-probes contracts unchanged |

### Later: rows the roadmap of spec D12 needs before cutover (briefed when their wave comes)

| Task | Status | Scope | Done when |
|---|---|---|---|
| 032-09 npm and pnpm lockfile readers in `squeal-keys` (installed fingerprint, dependency segments) | planned | the readers behind `installedDependencies` and `dependencyKeys` (`src/core/keys/packages.ts`, `pnpm-install.ts`, `pnpm-lockfile.ts`, `hidden-lockfile.ts`, about 1,050 lines); split from 032-06 on 2026-12-11 for size | `cargo test` reproduces the 16 `corpusKey` vectors and the pending list in `squeal-keys` is empty |
