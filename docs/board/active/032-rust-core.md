# Open rows: Feature 032: Rust core

The coordinator keeps this file (`docs/board.md`, Layout); workers do not edit it. A finished row moves to `docs/board/archived/032-rust-core.md`.

## Feature 032: Rust core

Spec folder `specifications/032-rust-core/` (stage: approved 2026-12-11; ADR `decisions/0006-rust-core-rewrite.md`). Research: `research/frozen-store-and-keys.md`, `research/wire-and-cli-contracts.md`, `research/toolchain-and-platform.md`. Coordinator `4398b747`. Waves 3 to 12 are the roadmap of spec D12; their rows are written when the wave before them is reviewed. `rust-parity` rows (spec D3, D13) go under their own heading below as TypeScript fixes arrive.

### Wave 2c: Slice 1b, the inputs `status --json` still lacks, then the assembly (spec D7, D10; briefs `specifications/032-rust-core/tasks/wave-2b.md`, `wave-2c.md`)

`status --json` depends on about 12,000 to 15,000 lines of TypeScript. Wave 2b (rows 032-11 to 032-14, archived) proved its sections by golden contracts; the policy facts and host probes those take as recorded inputs come next, in parallel, then the assembly.

| Task | Status | Scope | Done when |
|---|---|---|---|
| 032-15 the policy facts in `squeal-policy` | running (worker 0d674342, claude opus high) | group resolution (`check-groups.ts`, `groupView`), slow classification (`slowPolicyView`, `classify.ts`), glob matching as a JavaScript `RegExp` on UTF-16 units, `stopWaitBoundMs`, runner kinds, `runsVitest`; the `PolicyView` adapter in `squeal-states`; review wave-2b-r2 N2 | `test/contracts/policy-facts/` generated from TypeScript reproduced by `cargo test`; `status-states`' Rust test computes the facts from each case's config |
| 032-16 host probes in `squeal-presence`; presence's readers into `squeal-store` | running (worker 22bb31f2, claude opus high) | `hostLoad`, `pidNamespace`, `harnessGone`, `pidRuns`, `heldPermits`, the slow slot's permits, as a real `squeal_states::Probes`; the start token, git dir and `normalize` copies moved into `squeal-store` | `test/contracts/host-probes/` compares TypeScript and Rust on live processes and permit locks; presence's golden unchanged; macOS coverage stated |
| 032-08 pathless `squeal status --json` at parity (1b) | planned | the snapshot's assembly and key order (`snapshot.ts`), `statusSnapshotJson`, exit codes and unavailable JSON, `sharedOf`; after 032-15 and 032-16 | every `status` case byte-identical in the `Rust parity` workflow; the old-store case and the pinned-Node probe (`shared.ref` with a Node mismatch) listed `KNOWN`; `cli/status-json` unlisted; a live-store smoke run in the notes |

### Later: rows the roadmap of spec D12 needs before cutover (briefed when their wave comes)

| Task | Status | Scope | Done when |
|---|---|---|---|
| 032-09 npm and pnpm lockfile readers in `squeal-keys` (installed fingerprint, dependency segments) | planned | the readers behind `installedDependencies` and `dependencyKeys` (`src/core/keys/packages.ts`, `pnpm-install.ts`, `pnpm-lockfile.ts`, `hidden-lockfile.ts`, about 1,050 lines); split from 032-06 on 2026-12-11 for size | `cargo test` reproduces the 16 `corpusKey` vectors and the pending list in `squeal-keys` is empty |
