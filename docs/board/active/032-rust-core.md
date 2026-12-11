# Open rows: Feature 032: Rust core

The coordinator keeps this file (`docs/board.md`, Layout); workers do not edit it. A finished row moves to `docs/board/archived/032-rust-core.md`.

## Feature 032: Rust core

Spec folder `specifications/032-rust-core/` (stage: approved 2026-12-11; ADR `decisions/0006-rust-core-rewrite.md`). Research: `research/frozen-store-and-keys.md`, `research/wire-and-cli-contracts.md`, `research/toolchain-and-platform.md`. Coordinator `4398b747`. Waves 3 to 12 are the roadmap of spec D12; their rows are written when the wave before them is reviewed. `rust-parity` rows (spec D3, D13) go under their own heading below as TypeScript fixes arrive.

### Wave 2: Slice 1a, `squeal code` (spec D7, D10; brief `specifications/032-rust-core/tasks/wave-2.md`)

| Task | Status | Scope | Done when |
|---|---|---|---|
| 032-07 pathless `squeal code` at parity (1a) | repair (candidate `cand/032w2` at `21e36346d1`, review `reviews/wave-2.md` FAIL B1: an empty `LC_ALL` or `LC_MESSAGES` must select ICU's root locale; repair worker 18c6b69d, claude opus high, also N1 parity triggers and N2 notes) | `code`, `--json`, `--changed`, `--told`, no paths; the `Rust` workflow's parity leg (D2); new crates `squeal-policy` (the four keys `code` reads) and `squeal-code`; main-store readers in `squeal-store/src/repos/`; ICU-equal sorting | every `code` case under `test/contracts/cli/` byte-identical in the `Rust` job, listed gaps `KNOWN` (old `code.sqlite`, the `git status` notice); the collator proven on a 1,000-string corpus with binary sizes in the notes; a live-store smoke run in the notes |
| 032-10 Wave 1 review follow-ups | review passed its part (`reviews/wave-2.md`: no finding against 032-10); lands with 032-07 on `cand/032w2` | N1 ids half (one owner of worktree and clone id hashing), N4 (unused default features of `sha1`, `sha2`, `fancy-regex`), R2-N2 (the parser's nesting-limit docs) | `cargo test` green with 102 vectors and the rows round trip; `squeal-store` has no `sha2`; the feature diff in the notes |

### Wave 2b: Slice 1b, `status --json` (spec D7, D10; briefed after Wave 2's review)

`status --json` depends on about 12,000 to 15,000 lines of TypeScript, so 1b is four rows: three in parallel on the readers Wave 2 lands, then the assembly.

| Task | Status | Scope | Done when |
|---|---|---|---|
| 032-11 the full config validator in `squeal-policy` | planned | every key of `squeal.config.json` with TypeScript's defaults and problem texts (`src/core/daemon/policy.ts`, `config-file.ts`, `src/core/types/policy.ts`), `configProblems`, `ignoredConfig` | a golden contract `test/contracts/policy/` generated from TypeScript (valid, invalid and unknown keys) reproduced by `cargo test` |
| 032-12 presence in Rust | planned | `.git/HEAD`, loose and packed refs (`git-head.ts`); the daemon lock database, its marks and the `lockFree` probe (`BEGIN EXCLUSIVE` then `ROLLBACK`, as TypeScript); `/proc/<pid>/stat` and `kill(pid, 0)`; `readPresence` and `statusView` | a golden contract of presence views over fixture states generated from TypeScript, reproduced by `cargo test` |
| 032-13 the store sections of the status snapshot | planned | the sections `snapshot()` reads from `store.sqlite`, `code.sqlite` and `lint.sqlite` (`src/core/status/`, `src/core/state/`, `src/core/retry/pending.ts`, `src/core/store/status-reads.ts`, lint and code status) | each section's JSON equal to TypeScript's on the contract stores, by a golden file generated from TypeScript |
| 032-08 pathless `squeal status --json` at parity (1b) | planned | the snapshot's assembly and key order (`snapshot.ts`), `statusSnapshotJson`, exit codes and unavailable JSON; after 032-11 to 032-13 | every `status` case byte-identical in the `Rust` job; the old-store case and the pinned-Node probe (`shared.ref` with a Node mismatch) listed `KNOWN`; a live-store smoke run in the notes |

### Later: rows the roadmap of spec D12 needs before cutover (briefed when their wave comes)

| Task | Status | Scope | Done when |
|---|---|---|---|
| 032-09 npm and pnpm lockfile readers in `squeal-keys` (installed fingerprint, dependency segments) | planned | the readers behind `installedDependencies` and `dependencyKeys` (`src/core/keys/packages.ts`, `pnpm-install.ts`, `pnpm-lockfile.ts`, `hidden-lockfile.ts`, about 1,050 lines); split from 032-06 on 2026-12-11 for size | `cargo test` reproduces the 16 `corpusKey` vectors and the pending list in `squeal-keys` is empty |
