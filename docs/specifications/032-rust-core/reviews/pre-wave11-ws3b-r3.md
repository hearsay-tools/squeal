FAIL 1c409725b2fb47cbc32b2e7d6954b30879640a98

# WS3b R3 independent review

**One proven blocker, residual B1. No separate should-fix findings or nits. Do not land.** Both exact R2 cases now pass. A tracked edit that adds a runtime import alongside the same npm opacity change still leaves seven obsolete sibling keys current. The siblings import only the package manifest. A second probe found a lazy scan error the replay does not reject. B2, B3 and S1 stay closed.

## Verification

- `export GIT_NO_REPLACE_OBJECTS=1; git rev-parse HEAD` returned `1c409725b2fb47cbc32b2e7d6954b30879640a98`. `git status --porcelain` empty before and after verification. `git diff --shortstat d21f0d7a658870f53f28219e06dfdb0f0bda1e14..HEAD`: 6 files, +300/-17. `7aea339ac3` added the two integration test changes before `1c409725b2` changed four engine files. The intervening R2 review and brief since `fe65c0b538` were docs only. I verified green here, not a separate execution at the red commit.
- `git diff --shortstat 170b7c34bca78584f5e9f3b0fea3f2c307893405..HEAD`: 57 files, +3106/-216. `git diff --check` clean on both ranges. Full-range `git log --oneline` and `git diff --exit-code` empty for root `src/`, `plugins/`, Cargo manifests and locks, `rust/crates/squeal-cli/`, `docs/board/`, `**/tests/service/fast/passes.rs` and `**/tests/assembly/cancel/terminal.rs`. No daemon source change in the repair.
- `pnpm install --frozen-lockfile` (12.15.0), `pnpm run lint` (5519 files, 3 warnings, 2 infos), `pnpm run typecheck`, `pnpm run build`: exit 0, no drift. `pnpm run check:private`: 3106 added lines in 56 files OK, empty local denylist skipped. `squeal status --wait 60000 <57 paths>`: no verdict, no test closure holds these files. Pathless wait: 0 known failures, 2/2900 unknown (`test/bench/paired-report.test.ts`, `test/checkout/left-under.test.ts`), nothing queued. No local full suite.
- From `rust/`: `~/.cargo/bin/cargo fmt --check` and `cargo clippy --locked --workspace --all-targets [--features daemon-allocator] -- -D warnings` passed. Both Clippy profiles in each Node order. Default Cargo manifest warning: unused dependency `squeal-status`. `rust/Cargo.toml:15`: `unsafe_code = "deny"`. `cargo tree --locked -p squeal-cli`: 519 lines, no engine or daemon. `cargo tree --locked --workspace`: rustls 0.23.49, no openssl-sys, native-tls or aws-lc-rs.
- `gh run list -b cand/032-pre11-ws3b-r3 -c 1c409725b2fb47cbc32b2e7d6954b30879640a98 --json databaseId,name,status,conclusion,headSha`: Rust 50390463348, Private material 50390463468 and Rust parity 50390463452 all completed successfully at the reviewed SHA.

`cd rust`, `CARGO_BUILD_JOBS=2 RUST_TEST_THREADS=2 CARGO_PROFILE_DEV_DEBUG=0`, `SQUEAL_NODE` primary first on PATH, `SQUEAL_PEER_NODE` peer. `~/.cargo/bin/cargo test --locked -p <crate> ...` under `squeal hold`. Passed/selected:

| Target and arguments | 26.13.0 / 22.19.0 | 22.19.0 / 26.13.0 |
| --- | ---: | ---: |
| squeal-engine `--lib keying::` | 2/2 | 2/2 |
| squeal-engine `--test keying -- --include-ignored` | 35/35 | 35/35 |
| squeal-engine `--test assembly -- --include-ignored` | 201/201 | 201/201 |
| squeal-daemon `--test store_and_engine -- --include-ignored journal::revision:: inventory:: results:: confirmation::` | 37/37 | 37/37 |
| Same with `--features daemon-allocator` | 37/37 | 37/37 |
| squeal-daemon `--features daemon-allocator --lib unchanged_hook_passes -- --include-ignored --nocapture` | 1/1 | 1/1 |

Both orders passed the unchanged `crash_before_missing_receipt`, `stalled_after_failure`, `routed_vitest_stop_during_pass_teardown` and `split_local_stop_during_pass_teardown`. The allocator test asserted silent replies, exactly 2/2/3 porcelain passes and zero full listings.

## B1: old package observations do not prove the retained segments (proven)

`tasks/pre-wave11.md:292-295,339-346` requires positive proof before narrow withdrawal, otherwise `None`. D15 preserves stale versus current even if discovery cannot finish. Paths below are relative to `rust/crates/`.

`squeal-engine/src/keying/reads.rs:188-190,217-240,247-276` correctly preserves the published traversal order. But it also replays the **old imports of the edited file**. That is not proof for later manifest readers. `squeal-keys/src/packages/npm.rs:179-187,205-228` records a package location on a runtime traversal, not on a manifest lookup. `packages/scans.rs:23-35` answers non-opaque without a location. Once a runtime import registers one, even a later manifest lookup can see opaque code and switch to `whole:<fingerprint>` (`packages/segments.rs:109-130`). Not coalescing manifests does not solve this dependency on earlier files.

### Tracked reproduction

I used `rustc --edition=2024` from stdin in `rust/`, linking the default test-profile candidate libraries and including the existing `squeal-daemon/tests/common/engine/journal.rs`. Scratch stores only. To reproduce with `squeal-daemon/tests/journal/revision.rs:334-461`:

1. Keep `Repo::live(PASS, true)` and the exact `Install::Npm` package, lock and in-place `p/index.js` edit. Name the seven siblings `y0.test.mjs` through `y6.test.mjs`. Prefix their `PASS` with `import pkg from 'p/package.json' with {type:'json'}; `. Query `y1.test.mjs` in `durable()`.
2. Start the owner, settle eight files. Replace `module.exports = 1;` with `require('node:child_process'); module.exports = 2;`. Change tracked `x.test.mjs` from `PASS` to `import 'p'; ` followed by `PASS`. The new runtime import precedes all seven manifest readers. Fresh fingerprints before and after were `eeda456f1f1df31fd9982933f6ac9f63264559aebd0e1a93f34e7701bede1309`, both without a stale note.
3. Run each of `reconcile(); step(1, 1000)` and `confirm_inputs(1000)` on fresh fixtures. Read `pending_withdrawal()`, commit once and query before discovery. Continue directly or break the config with `{`, step, verify the problem, retire, query, restore and restart. Force the fixture's seven busy attempts on pending Inventory, read after rollback, retry and compare with cold startup.

**All eight runs** (two entry points, two Node orders, direct and broken discovery) granted `Some([app:x.test.mjs])`. `(count(key), current file states)` went **(8,8) → (7,7)** at Revision, expected **(0,0)**. The old `y1` key remained. Direct Inventory rollback still showed (7,7). Broken discovery and retirement still showed (7,7); restart withdrew all before that branch's Inventory rollback (0,0). Retry and cold startup both showed (8,0) with the new sibling key. Prefixes:

| Primary / peer | Old and Revision | Retry and cold |
| --- | --- | --- |
| 26 / 22 | `b9f90b4c85555d86` | `fdc429f450f72114` |
| 22 / 26 | `7360317c1dff0fb7` | `6fbe7f6a72ac1ce9` |

Control in each order: identical tracked import edit via confirm **without** changing `p/index.js` kept the old sibling key through retry and cold (8,7). The ignored opacity edit matters. Neither writer lineage nor the SQL growth stamp detects it.

### Missing lazy scan evidence (proven, same B1 gate)

`reads.rs:268-271` calls `finish()` in the right place, but not every failed lazy scan is latched. In the npm fixture use `node_modules/p -> .real`, with `.real/package.json` pointing at `lib/index.js`, initially opaque. Keep the same npm lock, seven `import 'p';` siblings and original tracked comment edit. Rename `.real` to `.gone` before confirm. The link still passes npm's folder check. In a direct `DiskInstall` probe `entries("node_modules/p")` changed from `Ok` to `Err(NotFound)`, yet both reads had `note=None`, `whole:eeda456f...`, `finish=Ok(())`. `squeal-engine/src/install/mod.rs:162-180` deliberately permits absence for optional scopes. `squeal-keys/src/packages/scans.rs:38-57` also consumes the error for a required lazy scan. The journal probe (26 / 22) narrowed to `x.test.mjs` and kept (7,7). **Cold key unchanged** here: this proves the missing scan veto, not another cold-key mismatch. In contrast, moving a transparent regular package's only `lib/index.js` out or making it unreadable (mode 000) each gave `None` and (0,0).

### Repair for one owner

Fail closed when a file's published imports include a manifest lookup whose opacity could depend on an edited runtime closure. Conservatively declining the shortcut for any file manifest import is sufficient for the demonstrated ordering hole. Separately distinguish optional lock discovery from required lazy scans, for example with a replay-only `InstallSource` wrapper that latches missing directory or file reads after `installed_dependencies` returns, including during `dependency_keys`. Reject that proof even for equal opaque bytes. Keep D3 encoding, the common journal gate, transaction checks and the runtime-only fast path. Add the tracked matrix above and the dangling-link case. Require (0,0) before discovery and through rollback. Follow the repair budget in `docs/process.md` step 6 before another attempt.

## What fits and what to retain

- `squeal-engine/src/assembly/writer.rs:56-111,213-287`, `confirm.rs:79-120`, `complete.rs:196-215`: watch, forced reconcile, confirm and completion converge on the final replay. `squeal-daemon/src/journal/batch.rs:52-77` captures it outside SQL and still requires verified lineage and a matching stamp inside SQL. No new SQL or key encoding. Watch and completion traced, not separately probed for the new variant.
- `keying/reads/build.rs:82-85,106-120` captures packages before memo selection and computes the segment even on a hit. `reads/memo.rs:104-123` requires segment equality. Replay uses the original project root and same ancestor search, checks both notes, fingerprint, effective environment and every owned slot, and rejects missing observations. The late invalid-name scan test passed. Both exact R2 variants passed on all four daemon runs, including (8,8) → (0,0) before discovery, broken discovery, restart, rollback, retry and cold map equality. The ignored patch test and the unchanged-install 1/8 control passed too.
- **Reuse verified structurally, not timed.** One fresh source and graph per project, not per file. `reads/build.rs:179-210` tests 2,000 identical runtime observations as one range `8..2008`; `reads.rs:253-267` calls `of` once for that range and compares all rows. Even separate runs share `Scans` caches for types-only and opacity by folder (`scans.rs:7-35`). This is not a measured latency claim. No benchmark or boat.dev run here. `tasks/pre-wave11.md:206-213` records base `170b7c34bc` postToolBatch p50 502 ms (`ref`), 427 ms (`wt-3 --post-stop-idle`) and four `size-l` r3 timeouts. No pair result for this candidate verified.
