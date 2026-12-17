# 032-321: Wave 10c-2 Perf Repair v5, R3

**PASS `7a0f1b0bc8fd1385fa94b5d2507a2f4fb645f332`: 0 blockers, 0 should-fix, 0 nits.** [R2-B1](wave-10c-2-perf5-r2.md) is closed. An omitted query can no longer become a negative ignore answer when a checkout boundary disappears.

## Verification

- `export GIT_NO_REPLACE_OBJECTS=1`. `git rev-parse HEAD HEAD^{tree} HEAD^ origin/cand/032w10c2-perf5-r3`: both tips match the candidate above, tree `16b7d570fd03fe2c714283b7018f8f3c98edb592`, parent `8827518091867b4670599686caa10008cb743836`. `git status --porcelain` empty before and after the gates.
- `git diff --numstat 8827518091..HEAD`: one commit, only `rust/crates/squeal-engine/src/listing/inspect.rs` (+7/-4), `src/listing/mod.rs` (+8/-4) and `tests/listing/comparison.rs` (+42/-0) in that crate. From `730dae8b46` add only the R2 review and brief. `git diff --check` clean for both ranges and the working tree.
- Linux, Node 26.13.0: `pnpm install --frozen-lockfile` (12.15.0), `pnpm run lint` (5,519 files, 3 warnings, 2 infos, no fixes), `pnpm run typecheck` and `pnpm run build` exited 0 with no tracked drift.
- Both Node orders (26.13.0 / 22.19.0 and reverse): `pnpm run check:board` reported `161 files, 326 open and Triage rows, ok`. `pnpm run check:private` reported 1,306 added lines in 17 files, `ok`; with `8827518091`, 57 in 3, `ok`. Empty denylist skipped locally.
- Local `squeal hold`, Rust/Cargo 1.100.1 in `rust/`, debug symbols off, first Node on PATH and `SQUEAL_NODE`, second `SQUEAL_PEER_NODE`, `RUST_TEST_THREADS=1`, `SQUEAL_REAL_HOSTS=1`. Both orders: `cargo fmt --all -- --check` clean; `cargo clippy --locked -j 2 --workspace --all-targets --features squeal-daemon/daemon-allocator -- -D warnings` exited 0.

`cargo test --locked -j 2 -p <crate> <targets> -- --include-ignored [filter]`. Pass counts, zero failed or ignored in each selection:

| Crate and targets | Filter | 26 / 22 | 22 / 26 |
| --- | --- | ---: | ---: |
| `squeal-engine --lib --test listing` | none | 16 / 27 | 16 / 27 |
| `squeal-engine --test assembly` | `check_ignore_edit` | 1 | 1 |
| `squeal-daemon --features daemon-allocator --lib` | `unchanged_hook_passes` | 1 | 1 |

- `squeal checks` lists Vitest, not Cargo. `squeal status --wait 60000` on the three Rust paths and separately on the draft review each exited 3 twice: no test closure covers them. Unscoped wait returned quiet, 0 known failures, 1 of 2,900 files unknown (`test/checkout/left-under.test.ts`). No affected Vitest verdict or local full-suite claim.
- `gh run list --commit <candidate>` and `gh run view`: Private material `50186928856` passed. Rust `50186929125` and Rust parity `50186928615` still in progress at review. Ubuntu x64 and ARM passed. macOS and native hook results pending.

## What fits

- `listing/inspect.rs:163-210` decides holds in sorted, deduplicated order. Only non-held `CheckIgnore` IDs observed as `Outside` enter the new set. Their names stay off stdin. No-follow descent still stops at symlink ancestors and checkout markers. Only directory stamps, not leaf stats or open parent handles, survive the preflight spill. `squeal-wire/src/tree/mod.rs:132-137` skips empty input or runs one batched `check-ignore`.
- `listing/mod.rs:159-219,240-246` skips held IDs and checks the fresh entry before collecting reusable leaf evidence or staging the ledger. For an omitted ID, anything but `Outside` returns `WouldBlock`. A stable boundary takes the existing opaque absence path. The second `hold_temp` site runs only without preflight. Both `stage` and `stage_attached` request reconciliation on error (`mod.rs:121-122`, `subscription.rs:48-53`). The next observation reads status afresh, not a second Git wait in this pass.
- `tests/listing/comparison.rs:210-250` reproduces the tracked sibling, absent exact input and marker removal during Git. The first stage fails without changing the accepted absence. Retry produces exactly one addition with `ignored: true` and accepts the `xyz` hash.
- Independent Linux probe: `rustc --edition=2024 --test` against the candidate engine using temporary copies of the listing helpers. Captured and replayed Git stdin in the same nested fixture. All six cases sent only `./missing` plus NUL once. Leaving the checkout intact allowed acceptance without an `inner/file` edit. Removing its marker with a missing leaf, regular file, symlink, directory or FIFO returned `WouldBlock` in all five cases. Each next watch drain requested reconciliation and the accepted hash stayed absent. Probe removed.
- B1 hash, hard-link and settled-pass withdrawal tests and both B2 low-FD children passed. Before / PostToolBatch / Stop still assert 2 / 2 / 3 status calls and zero `ls-files` each.

## Next inputs

No further R2-B1 repair. Check exact-candidate CI before landing, including native hooks. No `bench/` run or timing claim here. The coordinator owns paired Run 6 (TS `ace84ed8f3` vs landed Rust, `ref`, `wt-3`, `wt-6` and `size-l`) after Run 5 and landing.
