FAIL fe65c0b538f887d72127b260743941bbd0609e83

# WS3b R2 independent review

One proven blocker (B1 still open), no other should-fix findings or nits. B2, B3 and S1 closed. **Do not land.** The original patch case passes, but the replacement proof still permits seven obsolete sibling results to remain current between Revision and Inventory.

## Verification

- `export GIT_NO_REPLACE_OBJECTS=1; git rev-parse HEAD` returned `fe65c0b538f887d72127b260743941bbd0609e83`. `git status --porcelain` empty before and after checks. `git diff 466a9828bd93b2aff48109281d21769052e6c5b4..HEAD` (repair): 23 files, +687/-35. `git diff 170b7c34bca78584f5e9f3b0fea3f2c307893405..HEAD` (full): 56 files, +2708/-215. `git diff --check` over the full range: exit 0. `git diff --exit-code` and `git log --oneline` over that range restricted to root `src/`, `plugins/`, all Cargo manifests and locks, `rust/crates/squeal-cli/`, `docs/board/`, `**/tests/service/fast/passes.rs` and `**/tests/assembly/cancel/terminal.rs`: empty, exit 0.
- `pnpm install --frozen-lockfile` completed with pnpm 12.15.0. `pnpm run lint`: 5519 files, 3 warnings, 2 infos, exit 0. `pnpm run typecheck` and `pnpm run build`: exit 0, no drift. `pnpm run check:private`: 2708 added lines in 55 files OK, private denylist skipped (empty). `squeal status --wait 60000 <56 changed paths>`: no verdict, no test closure holds these files. Worktree: 0 known failures, 2/2900 unknown (`test/bench/paired-report.test.ts`, `test/checkout/left-under.test.ts`). No local full suite.
- From `rust/`, `~/.cargo/bin/cargo fmt --check` and `cargo clippy --locked --workspace --all-targets [--features daemon-allocator] -- -D warnings`: exit 0 in both Clippy profiles. Default Cargo manifest warning: unused dependency `squeal-status`. `cargo tree --locked -p squeal-cli`: zero engine/daemon. `cargo tree --locked --workspace`: rustls 0.23.49, zero openssl-sys, native-tls, aws-lc-rs, tokio, reqwest or hyper. `rust/Cargo.toml:15`: `unsafe_code = "deny"`.
- `gh run list -b cand/032-pre11-ws3b-r2 -c fe65c0b538f887d72127b260743941bbd0609e83 --json databaseId,name,status,conclusion,headSha`: Rust 50383336709, Rust parity 50383336744, Private material 50383336725 all completed successfully at the reviewed SHA.

`cd rust` then `~/.cargo/bin/cargo test --locked -p <crate> ...`, `CARGO_BUILD_JOBS=2 RUST_TEST_THREADS=2 CARGO_PROFILE_DEV_DEBUG=0`, primary first on PATH, `SQUEAL_NODE` primary and `SQUEAL_PEER_NODE` peer. Passed/selected below. “Both” means each profile separately, default and `--features daemon-allocator`.

| Target and arguments | 26.13.0 / 22.19.0 | 22.19.0 / 26.13.0 |
| --- | ---: | ---: |
| squeal-engine `--lib keying::` | 1/1 | 1/1 |
| squeal-engine `--test keying -- --include-ignored` | 35/35 | 35/35 |
| squeal-engine `--test assembly -- --include-ignored` | 200/200 | 200/200 |
| squeal-daemon both `--lib -- test_news:: inventory::tests:: results:: writer::transaction::` | 30/30 | 30/30 |
| squeal-daemon both `--test hooks_and_settlement -- --include-ignored` | 280/280 | 280/280 |
| squeal-daemon both `--test store_and_engine -- --include-ignored inventory:: journal:: results:: hook_read:: confirmation:: context_confirm::` | 68/68 | 68/68 |
| squeal-daemon allocator `--lib unchanged_hook_passes -- --include-ignored --nocapture` | 1/1 | 1/1 |

The protected service test is allocator-only (`squeal-daemon/src/lib.rs:22-23`). Both executions asserted silence, 2/2/3 porcelain passes and zero full listings.

**Performance unverified on this SHA.** The coordinator reports `cargo test --locked --release -p squeal-daemon --lib inventory::tests::size_l -- --ignored --nocapture` max hold 98.183941 ms at `bf102d7d40`, not HEAD (only `tests/assembly/cancel/deadline.rs` differs). No isolated measurement or boat.dev run here. `tasks/pre-wave11.md:206-213` records base `170b7c34bc` Rust postToolBatch p50 502 ms (`ref`), 427 ms (`wt-3 --post-stop-idle`), four timeouts in `size-l` r3. No candidate pair result. The coordinator plans paired measurements after landing.

## B1 remains blocking: equal install fingerprints do not imply equal keys (proven)

WS3b Repair R1 item 1 requires positive install proof for this observation, otherwise whole-root withdrawal. D15 preserves the distinction between stale and current. Paths below are relative to `rust/crates/`.

The new gate is wired in. Watch and forced reconciliation use `squeal-engine/src/assembly/writer.rs:208-241,268-282`; completion's `full_pass` uses the same helper (`writer.rs:243-261`, `complete.rs:196-215`). Confirm checks producers, settings, install and project nodes before its observation (`confirm.rs:79-120`). `pending_withdrawal` requires the flag, live complete local JS hosts, health and a fresh index (`writer.rs:56-103`). Settings compare loaded policy, hosts, session Node and variables. A changed or unreadable project executable latches restart (`config.rs:27-41`, `executable.rs:207-224`). Config failures cannot grant a subset. The eight-file ignored-patch test at `squeal-daemon/tests/journal/revision.rs:287-356` passed in all four daemon runs, including broken discovery, restart and Inventory rollback/retry.

**The comparison proves too little.** `assembly/quiet.rs:168-189` checks only `installed_dependencies(...).fingerprint` for each install. `squeal-engine/src/keying/reads/build.rs:42-61,103-119` also derives the effective environment and per-file dependency segments. They can change independently of that fingerprint:

- `squeal-keys/src/packages/pnpm/mod.rs:32-51,88-100` returns the same normalized lock text with or without a graph. Ignored `.modules.yaml` selects between them. `packages/segments.rs:76-105` uses a different environment input when scoped.
- Even with the graph still present, `packages/segments.rs:109-130` can switch a file to `whole:<fingerprint>` after scanning package code (`packages/scans.rs:27-61`). Checking only the graph mode or adding just `.modules.yaml` would miss this case.

The Main writer's verified lineage and stamp check (`squeal-daemon/src/journal/batch.rs:52-77`) cannot see either disk change. It accepts the subset and commits it. This is the original B1 failure window, not a request to change the key format.

### Reproduction and observations

I compiled a throwaway probe with `rustc --edition=2024` from stdin in `rust/`, linking the default-profile candidate libraries and importing the unchanged `squeal-daemon/tests/common/engine/journal.rs` fixture. Only scratch stores. The probe reused the `drive` and `durable` query from `patch_and_edit` in `tests/journal/revision.rs`. No source edits. Reproduce in that test with these substitutions:

1. `Repo::live(PASS, true)` plus `0.test.mjs` through `6.test.mjs`. Keep the fixture's ignored `node_modules/`. Start `owner` only after preparing one of these installs:
   - **pnpm:** seven `PASS` siblings. Use the fixture in `squeal-engine/src/install/faults.rs:18-29`: `node_modules/.pnpm/lock.yaml` = `"lockfileVersion: '9.0'\nimporters:\n  .: {}\n"`, `node_modules/.modules.yaml` = `{"nodeLinker":"isolated","virtualStoreDir":".pnpm"}`. For the install edit replace `isolated` with `hoisted` only.
   - **npm:** prefix the seven siblings with `import 'p'; `. Write `node_modules/p/package.json` = `{"name":"p","version":"1.0.0","main":"index.js"}`, `p/index.js` under `node_modules` = `module.exports = 1;`, then `node_modules/.package-lock.json` = `{"lockfileVersion":3,"packages":{"node_modules/p":{"version":"1.0.0"}}}`. For the install edit overwrite that JS file in place with `require('node:child_process'); module.exports = 2;`.
2. Drive until ready and all eight current. Sample `durable()` and a fresh `DiskInstall` fingerprint. Make the install edit and append `\n// edit` to `x.test.mjs`. Assert fresh fingerprint equality, calling `finish()` each time.
3. Run `reconcile(); step(1, 1000)` or, in a fresh fixture, `assert!(!confirm_inputs(1000).unwrap())`. Capture `pending_withdrawal()`, `commit(&mut j)` once and read `durable()` **before** discovery. Then `ready(&mut j)` and read again with scheduling held.

All eight runs (two installs × two entry points × two Node orders) returned `Some([TestFileRef { project: "app", path: "x.test.mjs" }])`. `(count(key), current file states)` went **(8,8) → (7,7) → (8,0)**. Expected `(0,0)` at the middle read. `1.test.mjs` retained its original key until Inventory. Hex prefixes below were identical for both entry points:

| Install | Unchanged fingerprint | 26 primary: old → new sibling key | 22 primary: old → new sibling key |
| --- | --- | --- | --- |
| pnpm | `8307260a35f92dcc` | `9f8e495e292452c5` → `142ab2e5e4d0e5dc` | `3cd3f4af910e147a` → `e313a7c4d155b67b` |
| npm | `eeda456f1f1df31f` | `bf6a88276d9e6310` → `2432c57122c9b4ab` | `8fdfb801595e9515` → `51ef9a2c37be8856` |

Watch and completion share the insufficient predicate by inspection, not separate reproductions. Discovery failure can leave this committed state indefinitely. A later Inventory correcting it is not proof of safe withdrawal.

**Repair for one owner:** Before granting narrow withdrawal, replay the installed part of keying outside SQL using the published runner package observations and fresh disk sources. Compare the effective environment input and every retained file's dependency segment, and finish the source after the lazy scans. Deny the subset on missing evidence, drift or error. A conservative fallback for installs without that proof is sufficient. Keep the existing key encoding, scope checks and in-transaction stamp check. Add both variants above, including the failing-discovery and rollback branch, and retain a positive narrow control.

## Closed findings and next checks

- **B2 closed.** `squeal-engine/src/assembly/mod.rs:76-90` defaults close to 5 s and caps cancellation at `min(close_timeout, 2 s)`. `drive.rs:170`, `run/flight.rs:64,99,123-144,189-193`, `run/poll.rs:32` and `run/launch.rs:143` use the short budget. `host/worker/retirement.rs:21,50,86-98` cancels on the short budget but retires and drains on close. Routed `host/routed.rs:79-80` and `host/routed/local.rs:133-136,195-205,241-260` keep distinct budgets through forks, run, receipt and close. Local `cancel/deadline.rs` covers 1999/2000 and 99/100 ms; routed `remote/routing/passes.rs:277-284` checks the 2 s boundary. `container/lifetime.rs` overrides remain intact. Both orders passed `crash_before_missing_receipt`, `stalled_after_failure`, `routed_vitest_stop_during_pass_teardown` and `split_local_stop_during_pass_teardown` unchanged.
- **B3 closed.** `squeal-daemon/src/settlement/turn.rs:212-216,326-332` admits only `Seen`, which writes `consumers`. `settlement/mod.rs:134-144` classifies after appending guards. `bundle.rs:247-289` excludes advance, cleanup, changed slots, Turn and nonempty Leaving. Remaining equal guards cannot take a write or prune branch in `consumers/slots.rs:210-229`. View writes are `consumer_views` and `view-mark:*`. `receipts/submission.rs:73-84` leaves all other applies untagged (Unknown). Real `Authority` jobs in `test_news/parity/settlement/jobs.rs:4-222` check zero refetches for Seen and view/mark/contact, two for RecordWait, CountHold, ResetPrompt, rekey pruning, idle resume and cleanup. Peer rekey/heal refetches one, then zero after contact. `settlement.rs:125-152` compares both consumers, cold view/history, `same_digest`, full `[u8; 32]` and guard revalidation. Retired and setup identities and over-budget rejection are exercised.
- **S1 closed.** `squeal-daemon/src/writer/transaction.rs:78-110,281-304,350-356` requires a trusted schema before using the epoch and rechecks it before commit. No prior means a fresh empty epoch, even for Unchanged. Neither Settlement nor the common Files effect for Revision, Inventory and Results can seed it. `test_news/parity.rs:173-271` covers the dropped shadow, TEMP trigger on `main.consumers`, guarded `touch(tx, 4, false)`, next pinned history `changed`, cold digest equality, one refetch and a subsequent narrow Files job. The read-only guard still ends before apply.

For R3, check Revision first, then failed discovery, restart, Inventory rollback/retry and final key parity. Keep the local/routed Stop boundaries, protected 2/2/3 and both Node orders. Repeat exact-SHA CI. Green CI on this SHA did not cover the two B1 variants.
