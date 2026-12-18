PASS 614b0e544db6c55382c18ee282eb0e7fd810d288

# WS3b R4 independent review

**0 blockers, 0 should-fix, 0 nits.** Both residual B1 cases in `pre-wave11-ws3b-r3.md` are closed. No regression found in the repair delta. B2, B3 and S1 stay closed.

## Verification

- `export GIT_NO_REPLACE_OBJECTS=1; git rev-parse HEAD` returned `614b0e544db6c55382c18ee282eb0e7fd810d288`. `git status --porcelain` empty before and after verification. `git diff --shortstat 97e754e2db8b5f9ff464c2a7046cc7fb01c41481..HEAD`: 4 files, +209/-40. `git log --stat` shows tests first (`aef13f91d3`, `da84591fd4`), then the engine repair (`614b0e544d`). I ran the green candidate, not those earlier test-only commits.
- `git diff --shortstat 170b7c34bca78584f5e9f3b0fea3f2c307893405..HEAD`: 58 files, +3366/-216. `git diff --check` clean on both ranges. No commits in either range touching root `src/`, `plugins/`, Cargo manifests or locks, `rust/crates/squeal-cli/`, `docs/board/`, `tests/service/fast/passes.rs` or `tests/assembly/cancel/terminal.rs`. No `squeal-daemon/src/` change in the repair. `git diff --exit-code` clean for all protected paths in that delta.
- `pnpm install --frozen-lockfile` (12.15.0), `pnpm run lint` (5519 files, 3 warnings, 2 infos), `pnpm run typecheck`, `pnpm run build`: exit 0, no drift. `pnpm run check:private` in both Node orders: 3366 added lines in 57 files OK, empty local denylist skipped.
- `squeal checks` does not cover Cargo. Repeated `squeal status --wait 60000 <four repair paths>`: **no verdict**, remote dormant, tests not listed. Pathless wait returned on quiet at revision 0, 0 known failures, listing unknown. No local full suite or checkpoint.
- `gh run list -b cand/032-pre11-ws3b-r4 -c 614b0e544db6c55382c18ee282eb0e7fd810d288 --json databaseId,name,status,conclusion,headSha`: Rust `50397216137`, Rust parity `50397216107`, Private material `50397216095` all completed successfully at that SHA.

From `rust/` under `squeal hold`, `CARGO_BUILD_JOBS=2 RUST_TEST_THREADS=2 CARGO_PROFILE_DEV_DEBUG=0`, primary `SQUEAL_NODE` first on PATH, peer `SQUEAL_PEER_NODE`. In both orders `~/.cargo/bin/cargo fmt --check` and `cargo clippy --locked --workspace --all-targets [--features daemon-allocator] -- -D warnings` exited 0 in the applicable profiles. Cargo warned of unused manifest dependency `squeal-status`. `Cargo.toml:15` retains `unsafe_code = "deny"`. `cargo tree --locked -p squeal-cli`: 519 lines, no engine or daemon. `cargo tree --locked --workspace`: rustls 0.23.49, no openssl-sys, native-tls or aws-lc-rs.

`cargo test --locked -p <crate> ...`, passed/selected, 0 failed and 0 ignored in every run:

| Target and arguments | 26.13.0 / 22.19.0 | 22.19.0 / 26.13.0 |
| --- | ---: | ---: |
| squeal-engine `--lib keying::` | 2/2 | 2/2 |
| squeal-engine `--test keying -- --include-ignored` | 35/35 | 35/35 |
| squeal-engine `--test assembly -- --include-ignored` | 203/203 | 203/203 |
| squeal-daemon `--test store_and_engine -- --include-ignored journal::revision:: inventory:: results:: confirmation::` | 42/42 | 42/42 |
| Same with `--features daemon-allocator` | 42/42 | 42/42 |
| squeal-daemon `--features daemon-allocator --lib unchanged_hook_passes -- --include-ignored --nocapture` | 1/1 | 1/1 |

## B1 closure

Paths below are relative to `rust/crates/`. Counts are `(non-null keys, current file states)` from the scratch store. The withdrawal must hold at Revision, not rely on successful discovery to repair stale state (032 D15).

**Manifest ordering.** `squeal-engine/src/keying/reads/build.rs:82-85,106-120` captures actual file observations before memo reuse. `reads.rs:216-255` checks every file's imports and runner entries for `manifest` **before** comparing or extending a run. One match discards the entire project replay, not just that file. `reads.rs:297-302` then returns false. This removes the dependency on which earlier runtime closure populated `Scans.locations` (`squeal-keys/src/packages/scans.rs:23-35`). The single late manifest test also declined the shortcut with no install drift.

`squeal-daemon/tests/journal/revision.rs:324-346,403-531` ran all four combinations of reconcile/confirm and direct/broken discovery in each daemon run. `x` adds `import 'p'` before `y0..y6` manifest readers while ignored `p/index.js` becomes opaque at the same fingerprint. All 16 cases: `(8,8)` to `None` and `(0,0)` immediately after Revision. Still `(0,0)` on broken discovery and retirement where applicable, and after seven busy attempts rolled back Inventory. Successful retry published `(8,0)` with a changed sibling key and the same map as cold startup. The earlier patch, pnpm graph and npm opacity cases also passed.

**Missing lazy scan.** There are two distinct vetoes:

1. `node_modules/p -> .real`, then `.real` renamed to `.gone`: the host's unnamed load marker is `module` (`src/runners/js-graph/{modules.ts:182-188,packages.ts:10,45-53}` at repository root). `reads.rs:238-245` refuses replay without needing a named scan. `revision.rs:348-352,389-402,459-531` proved `None`, `(0,0)` at Revision and rollback, then `(8,7)` on retry with equal sibling key and cold map parity in all four daemon runs.
2. A published named runtime lookup does reach the scan. `reads.rs:258-329` arms `ReplaySource` once after optional lock discovery, before environment and file keying. Every `entries` error and every `read` other than `Ok(Some(_))` clears the flag. Later successes cannot reset it. These are the two operations whose failures `scans.rs:38-57` converts to opaque. Both `disk.finish()` and the flag must pass after the last `of`. `squeal-engine/tests/assembly.rs:398-425` covers the named replacement and manifest veto. The adjacent invalid-name control remains green.

**Independent durable check.** The named assembly test stops at `None`. I also used `rustc --edition=2024` from stdin with the candidate's default test libraries and `tests/common/engine/journal.rs`, scratch stores only. In `install_and_edit(Dangling, true, false)` start with a real opaque `p/lib/index.js` and create `.replacement -> missing` before writing the npm lock. After the tracked comment edit and confirmation, check the subset, then rename `p` to `.gone` and `.replacement` to `p` on that same pending Revision. Both Node orders gave:

```text
entries error=None           segment=whole:eeda456f1f1df31fd9982933f6ac9f63264559aebd0e1a93f34e7701bede1309
entries error=Some(NotFound) segment=whole:eeda456f1f1df31fd9982933f6ac9f63264559aebd0e1a93f34e7701bede1309
subset [app:x.test.mjs] -> None
Revision (0,0), Inventory rollback (0,0), retry (8,7)
```

The plain `DiskInstall` had no stale note and finished successfully both times. The fingerprint and opaque segment matched. The journal's retried map equaled cold startup. The missing read, not a byte mismatch, vetoed narrowing.

## What fits and next-wave inputs

- Keep `squeal-engine/src/assembly/writer.rs:56-110` as the shared gate outside SQL. Only `Ok(true)` permits narrowing. `squeal-daemon/src/journal/batch.rs:52-77` still requires verified lineage and a matching stamp inside the transaction. A revoking Revision without a subset invalidates the whole root. No D3 encoding or protocol changes.
- Runtime-only controls passed in both orders. The journal withdrew only `x.test.mjs` out of eight. The existing Vitest control (`assembly/discovery.rs:74-105`) selected one of **35** with no relist. I additionally used `Repo::init`, linked Vitest, eight `*.test.mjs` files and only `0.test.mjs` importing `./n.mjs`. Changing that module and confirming returned only `0.test.mjs` (1/8) in both orders.
- `reads/build.rs:179-212` proves 2,000 identical runtime observations form one range `8..2008`. `reads.rs:303-321` uses one graph per project and one `of` per range, comparing all owned rows. This is structural evidence, not a timing result. Preserve the silent 2/2/3 porcelain passes and zero full listings asserted by `unchanged_hook_passes`. All protected cancellation cases passed.
- No benchmark or boat.dev run here. `tasks/pre-wave11.md:206-213` records base `170b7c34bc` postToolBatch p50 502 ms (`ref`), 427 ms (`wt-3 --post-stop-idle`) and four `size-l` r3 timeouts. No paired result verified for `614b0e544d`. Performance follow-up remains with the coordinator.
