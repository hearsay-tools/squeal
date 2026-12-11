# Open rows: Feature 032: Rust core

The coordinator keeps this file (`docs/board.md`, Layout); workers do not edit it. A finished row moves to `docs/board/archived/032-rust-core.md`.

## Feature 032: Rust core

Spec folder `specifications/032-rust-core/` (stage: approved 2026-12-11; ADR `decisions/0006-rust-core-rewrite.md`). Research: `research/frozen-store-and-keys.md`, `research/wire-and-cli-contracts.md`, `research/toolchain-and-platform.md`. Coordinator `4398b747`. Waves 3 to 12 are the roadmap of spec D12; their rows are written when the wave before them is reviewed. `rust-parity` rows (spec D3, D13) go under their own heading below as TypeScript fixes arrive.

### Wave 2b: Slice 1b, `status --json` (spec D7, D10; brief `specifications/032-rust-core/tasks/wave-2b.md`)

`status --json` depends on about 12,000 to 15,000 lines of TypeScript, so 1b is five rows: four in parallel on the readers Wave 2 landed, each proven by a golden contract generated from TypeScript, then the assembly.

| Task | Status | Scope | Done when |
|---|---|---|---|
| 032-11 the full config validator in `squeal-policy` | running (worker 340a5b7a, claude opus high) | every key of `squeal.config.json` with TypeScript's defaults and problem texts (`src/core/daemon/policy.ts`, `config-file.ts`, `src/core/types/policy.ts`); `configProblems`, `ignoredConfig`, `vitestExcluded`; `tsconfig.json` in the parity workflow's paths (review wave-2-r2 R2-N1) | `test/contracts/policy/` generated from TypeScript (valid, invalid, unknown keys, invalid JSON on Node 22.19 and 26) reproduced by `cargo test` |
| 032-12 presence and identity in `squeal-presence` | running (worker 2512746a, claude opus high) | `.git/HEAD`, loose and packed refs (`git-head.ts`), `statusIdentity`; the daemon lock database, its marks and the `lockFree` probe (`BEGIN EXCLUSIVE` then `ROLLBACK`, as TypeScript); `/proc/<pid>/stat` and `kill(pid, 0)`; `readPresence`, `statusView` | `test/contracts/presence/` over every daemon state and HEAD form, generated from TypeScript, reproduced by `cargo test` |
| 032-13 the states sections in `squeal-states` | running (worker 935e4093, claude opus high) | the header, `knownFailures` with frames, `knownFailureCounts`, `inherited`, `breakdown`, `holds`, `runsOpen`, checkpoint, retries, `pendingTestFiles`, `focused`, `slowSlot`, `outstanding` | `test/contracts/status-states/` generated from TypeScript reproduced by `cargo test` |
| 032-14 the other store sections in `squeal-sections` | running (worker 86194e6f, claude opus high) | `notes`, `daemonNotes`, imports, remote and `listingFailed`, containers, `runtimeFiles`, `unknownTestFiles`, the `code` and `lint` blocks in every store state | `test/contracts/status-sections/` generated from TypeScript reproduced by `cargo test` |
| 032-08 pathless `squeal status --json` at parity (1b) | planned | the snapshot's assembly and key order (`snapshot.ts`), `statusSnapshotJson`, exit codes and unavailable JSON, `sharedOf`; after 032-11 to 032-14 | every `status` case byte-identical in the `Rust parity` workflow; the old-store case and the pinned-Node probe (`shared.ref` with a Node mismatch) listed `KNOWN`; `cli/status-json` unlisted; a live-store smoke run in the notes |

### Later: rows the roadmap of spec D12 needs before cutover (briefed when their wave comes)

| Task | Status | Scope | Done when |
|---|---|---|---|
| 032-09 npm and pnpm lockfile readers in `squeal-keys` (installed fingerprint, dependency segments) | planned | the readers behind `installedDependencies` and `dependencyKeys` (`src/core/keys/packages.ts`, `pnpm-install.ts`, `pnpm-lockfile.ts`, `hidden-lockfile.ts`, about 1,050 lines); split from 032-06 on 2026-12-11 for size | `cargo test` reproduces the 16 `corpusKey` vectors and the pending list in `squeal-keys` is empty |
