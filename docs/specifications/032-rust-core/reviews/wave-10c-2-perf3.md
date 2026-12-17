# 032-321: Wave 10c-2 Perf Repair v3 review

Verdict: FAIL

Two proven product blockers, one proven CI test regression to fix, no nits. A fresh hook loses the conflict signal on key withdrawal. A five-test edit can hold its only direct failure for two minutes. Do not start paired Run 4 on this SHA.

## Independent verification

- `cand/032w10c2-perf3`: `99283d8fc23d711e126d48ace0f4a8fbe7f7d592..2b34651e518c9048d0288a1904ae2d0f23cd2080`. With `GIT_NO_REPLACE_OBJECTS=1`, `git rev-parse HEAD` matched the right endpoint locally and on boat.dev. Tree `991ab743541d04d398216c74f5dba5f5ab02f7ef`. `git diff --check 99283d8fc2..2b34651e51`: exit 0, no output. `git status --short`: clean before review edits and after sandbox checks.
- 36 changed files, +1,666/-249. Only Rust and the task brief. No TS `src/`, plugin dist, manifest, lockfile or new top-level integration binary. `rust/Cargo.toml:15` retains `unsafe_code = "deny"`. Scratch roots only, no live `~/.squeal` writes.
- Node 26.13.0, pnpm 12.15.0: `pnpm install --frozen-lockfile`, `pnpm run lint` (5,525 files, 3 warnings, 2 infos), `pnpm run typecheck`, `pnpm run check:board` (161 files, 325 open/Triage rows), `pnpm run build`: exit 0. `pnpm run check:private 99283d8fc2`: OK, 1,666 added lines in 36 files, empty local denylist skipped.
- `squeal checks` lists no Rust coverage. `squeal status --wait 60000 $(git diff --name-only 99283d8fc2..2b34651e51)` returned 3 repeatedly, not a pass. Output with home abbreviated:

```text
Revision: 0
Selection: unknown, not empty: tests not listed: remote dormant (starts on first code edit or squeal run); `~/.codex/plugins/data/squeal-hearsay/bin/squeal status --wait 60000 <same paths>` wakes it and waits for the test files these paths select
No verdict: Tests not listed: remote dormant (starts on first code edit or squeal run). Worktree: known failures 0; tests not listed: remote dormant (starts on first code edit or squeal run). A later pass is not reported. A failure arrives with a later tool call. For the verdict, wait again: `~/.codex/plugins/data/squeal-hearsay/bin/squeal status --wait 60000 <same paths>`
```

Including this review path returned 3 again, `Revision: 1 · 2b34651e + 1, dirty`, same unknown selection and no verdict.

One Linux boat.dev sandbox `bx_2d44khd3`, Cargo 1.100.1 in `rust/`. Ran both `SQUEAL_NODE` / `SQUEAL_PEER_NODE` orders, 26.13.0 / 22.19.0 and reverse, matching PATH, `SQUEAL_REAL_HOSTS=1`, `SQUEAL_BIN=$PWD/target/debug/squeal`. Two build jobs, debug info off for dev/test, no optimization for debug tests. Throwaway probes linked against these builds outside the checkout. `boat deletion status bdop_f6f485d587f04b0187afdd2a5ee82097`: completed. Sandbox absent from `boat list`, `boat info` returned 404.

Both orders: `cargo fmt --check`, `cargo tree --locked -p squeal-cli` (0 forbidden dependencies), `cargo clippy -j 2 --locked --features squeal-daemon/daemon-allocator --all-targets -- -D warnings`, `cargo build -j 2 --locked -p squeal-cli`: exit 0.

`cargo test -j 2 --locked --no-fail-fast`, `D` = `-p squeal-daemon --features daemon-allocator`. Counts **per order**. `--include-ignored` throughout. Two engine test threads, one daemon test thread. Daemon service/protocol skip the CI exclusions `launch::process::real_scope_` and `dev_hook::pair::respond`.

| Target and filters | Result |
| --- | --- |
| `-p squeal-engine --test assembly --test listing` | 182 and 19 passed |
| `D --test daemon_service --test hook_protocol` | 164 and 63 passed, 1 filtered each. Includes bench, wide_all, wide_named |
| `D --lib --test store_and_engine` with `--skip inventory::tests::size_l inventory:: journal:: results:: hook_read:: service::fast service::wide service::bench` | 9 library passed. Integration 55 passed, 1 failed (B1), exit 101 |
| `D --lib` with `::fast::` | 74 passed, including live hook passes, guarded End retries and recorded peers |
| `D --release --lib` with `--nocapture inventory::tests::scale inventory::tests::size_l` | 2 passed. Exact SQLite IDs, damaged sibling and 2,000 test/source pairs with 14,000 checks |

Release writer holds in ms, serial isolated test, not the paired benchmark:

| Node | Cold rollback / commit | One edit rollback / commit | Identical replay | Committed cold / edit / replay changes |
| --- | ---: | ---: | ---: | ---: |
| 26.13.0 | 8.780 / 9.238 | 56.671 / 72.649 | 27.586 | 12006 / 55983 / 0 |
| 22.19.0 | 9.880 / 10.820 | 59.751 / 86.891 | 27.973 | 12006 / 55983 / 0 |

`gh run list --commit 2b34651e518c9048d0288a1904ae2d0f23cd2080`: Private material 50048287896 passed. Rust parity 50048288145 failed (S1). Rust 50048287826 passed Ubuntu x64 and arm, failed macOS 26. No full-suite result listed. No full Vitest suite or `bench/` run here.

## Blockers

### B1. Proven: a withdrawn key becomes a SQL error instead of guard movement

`rust/crates/squeal-daemon/src/hook_read/guard.rs:60-71` and `hook_read/owner/mod.rs:270-280` now call the inventory check before the test-news check. `hook_read/owner/durable.rs:70-77` requires the captured key and revision to match. A legitimately revoked key fails that assertion with `InvalidQuery` before the test-news proof can return `false`. Its digest already covers the key (`test_news/proof.rs:36-47`). Peer growth can withdraw keys without advancing the affected worktree's revision (`results/inventory.rs:9-45`).

Reproduce in `rust/` with the paired environment above:

```sh
cargo test -j 2 --locked -p squeal-daemon --features daemon-allocator \
  --test store_and_engine hook_read::fresh_failure_and_withdrawal -- --ignored --nocapture
```

`tests/hook_read/mod.rs:46-54` first accepts the fresh failure, sets `test_file_keys.key=NULL` in the writer, then expects `Ok(false)`. Both orders failed at `tests/common/read.rs:32:13`, `Query is not read-only`. An independent probe compared all four guards in that same transaction on both orders:

```text
withdrawn=1 tests=Ok(false) owner=Err(InvalidQuery) facts=Err(InvalidQuery) peek=Err(InvalidQuery)
```

This fails closed, not as stale success. But `service/hooks/drive/slow.rs:251-255` cannot classify it as movement. In a guarded write `settlement/turn.rs:268-270` cannot return `Stale` for the expected conflict (`service/hooks/drive/effects.rs:15-23` distinguishes conflict from rollback). A **numbered** revision mismatch still returns `Moved` for End before this check at `settlement/turn.rs:254-267`.

**Fix:** retain the deadline, identity and live-handle checks. Compare test news before the inventory mark, once in the same transaction. Use `Check::Stop`'s existing comparison (`stop_facts/guard.rs:157`) or `Check::News` and put the standalone owner guard back in tests-first order. Do not turn arbitrary SQL errors into movement. Pin the four results above to `Ok(false)` after withdrawal.

### B2. Proven: the only direct importer can wait 120 s behind transitive passes

`rust/crates/squeal-engine/src/assembly/plan.rs:267-279` sends every non-group edit miss through the cut. `assembly/groups.rs:143-183` keeps edited paths and namesakes but sorts all other readers together by part, duration, project and path. It has no bare-source direct fallback. This changes observable scheduling, not just ties. Spec 011 C4 step 4 (`011-core/spec.md:128`), `src/core/scheduler/edit-cut.ts` and `edit-select.ts:94-108` keep runner-direct importers when a source has no reached namesake, then spend the short tier on other direct readers before transitive readers. The brief's short-tier summary omits this part of the TS cut it names.

**Reproduction:** use the real Vitest assembly fixture with default tier size 4, lookup-only start, no coverage, no namesake or prior durations. `n.mjs` exports default `1`, `mid.mjs` re-exports it. `a.test.mjs` through `d.test.mjs` import through `mid.mjs` and assert truthiness. `z.test.mjs` imports `n.mjs` directly and asserts `n === 1`. Hold dispatch through initial inventory, change only `n.mjs` to export `2`, call `confirm_inputs(1000)` (false), drive to inventory ack at engine time 0 and release the hold. Pump and ack with no named wait. Both Node orders gave the same result, with or without the kit (separate `kit_edit` run confirmed runner distances):

```text
a..d Transitive; z Direct
0 a..d Accepted [Pass, Pass] each
119999 running=false ready=true
120001 z.test.mjs Accepted [Fail, Pass]
```

These are scheduler clock ms. The sole direct reader went to `EditCatchUp`. `squeal-scheduler/src/queue.rs:4,30-48` holds it for two minutes, even with no other work running. Before the cut it remained edit work. An explicit backlog request releases the hold, but no request should be needed to surface this failure.

**Fix:** carry runner direct/transitive reach into the cut. Keep bare-source direct readers outside the budget, rank other direct readers before transitive readers, and keep edit work when reach is unavailable. Cover the five-file no-wait case. `squeal-daemon/tests/service/wide.rs:34-37,62-83` currently uses 51 direct imports without a namesake. Make the broad fixture transitive or give it a reached namesake so both broad waits still prove immediate wide backlog dispatch without requiring the wrong demotion.

## Should-fix before landing

**S1. Proven CI test regression, not evidence of a release hold regression.** `rust/crates/squeal-daemon/src/inventory/tests.rs:223-232` says release-only but `#[ignore]` selects it in the unoptimized parity job (`.github/workflows/rust-parity.yml:145-149`). Rust parity failed with `longest inventory hold: 503.031971ms`. On the same boat, Node 26, `cargo test --locked -j 2 -p squeal-daemon --features daemon-allocator --lib inventory::tests::size_l -- --ignored --nocapture` panicked at line 228, `200.769241ms`. Guard only the timing test or assertion with `#[cfg(not(debug_assertions))]`. Keep the small replay and damaged-proof checks in debug and run the isolated release test explicitly. Do not relax the 150 ms release bound.

**macOS attribution unverified.** Rust CI returned `Unavailable` in `tests/service/fast/dispatch.rs:27,76` (registered Fast rotation and marked child) and `tests/service/fast/peer_git.rs:80` (Git recheck). These use recorded peer history, not the new live `Mode::Fresh` shortcut. All three passed on Linux both orders. Require a green macOS rerun or investigate there. Not counted as a separate proven regression.

## What fits and next inputs

- **Writer:** reviewed revision withdrawal, membership diff, peer invalidation, shared list and walk retention, delisting, reclassification and ack. Reused statements stay transaction-local. Identical list bytes alone do not excuse a timestamp or producer change. Walk collisions do not borrow proof. Restoration collects actual SQLite IDs and discards a whole file's tentative IDs if the witness fails. Rollback snapshots, delayed peer writes, equal timestamps, stale removal and replay passed. The one-edit run still changed 55,983 rows; the measured improvement is hold time, not skipping D5 withdrawal.
- **Listing:** membership is reused only after acceptance with matching raw status and index identity on both sides. A full pass still checks disk entries. Only the root descriptor is shared. In addition to the suite's status-invisible tracked edits, throwaway probes passed force-add and cached removal of ignored files in main and linked indexes, ignore-rule reveal, untracked subtree rename, tracked directory replaced by symlink (old descendant absent, link bytes hashed), regular file to FIFO and back.
- **Status and waits:** nonwaiting `bench-status --fresh` no longer requests analysis. `--wait` retains selection and refresh, `bench-run --all --wait --settle-analysis` opts in. Both wide waits drained. `request_backlog` clears the planner sleep and releases catch-up without replacing named promotion or bypassing the revision and flight checks. Mid-run edit and running-batch tests passed.
- **Hooks apart from B1:** traced effect-time confirmation, SQL guard transfer, side checks and edited paths. Unneeded walk decoding is skipped, not the raw-byte mark. Only the internal fresh Precheck-to-News transition defers engine confirmation. Stop evidence is local to one attempt and reset after a tree probe or missed End, not carried across polls. The before/post/Stop pass-count test (2/2/3 status calls, zero membership relists), changed-revision, uncovered-edit, rollback, retirement and repeated End-miss cases passed. No stale success observed.
- Re-run the paired targets and require green exact-SHA CI after repair. Coordinator only, after PASS: paired Run 4 on boat.dev, TS `ace84ed8f3` vs the repaired SHA, `ref,wt-3,wt-6` and separate `size-l`, 24 steps, 3 repeats, oxlint profile. Hook latency at scale, score and writer tails remain unverified. Check pre/post under 150 ms, Stop under 400 ms and main inventory under 150 ms.
