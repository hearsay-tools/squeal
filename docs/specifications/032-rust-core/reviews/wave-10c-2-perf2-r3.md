# 032-321: Wave 10c-2 Perf Repair v2, R3 test delta

Verdict: PASS

Candidate: `d4e253b9faae5002a62b114c5a20f36732a1fe2c` (`cand/032w10c2-perf2-r2`). Zero blockers, should-fixes or nits.

## Verification

- With `GIT_NO_REPLACE_OBJECTS=1`, `git rev-parse HEAD` matched the candidate locally and on boat.dev. `git diff --name-only 589370dcc9..d4e253b9fa` listed only `docs/specifications/032-rust-core/reviews/wave-10c-2-perf2-r2.md` and `rust/crates/squeal-daemon/tests/registration/live.rs`. No production changes. `git diff --check 589370dcc9..d4e253b9fa` exited 0.
- On boat.dev, Node 26.13.0, pnpm 12.15.0: `pnpm install --frozen-lockfile`, `pnpm run lint` (5,519 files, 3 warnings, 2 infos), `pnpm run typecheck`, `pnpm run build`: exit 0. Checkout stayed clean.
- Cargo 1.100.1 in `rust/`, swapping `SQUEAL_NODE` and `SQUEAL_PEER_NODE` with matching PATH: `git diff --check`, `cargo fmt --check` and `cargo clippy --locked --features squeal-daemon/daemon-allocator --all-targets -- -D warnings` exited 0 in both orders.
- `cargo test --locked -p squeal-daemon --features daemon-allocator --test store_and_engine -- writer_delay_blocks_refresh --ignored --nocapture`: 1 passed, 0 failed, 178 filtered out per order. Node 26.13.0/22.19.0: 1.69 s. Reverse: 1.19 s. Sandbox deletion confirmed.
- `squeal status --wait 60000` on the two paths twice: exit 3, remote dormant, no verdict. Cargo ran directly. No kit, full daemon matrix, full Vitest suite or benchmark rerun.

## R2 should-fix closed

`live.rs:88-89` edits the tracked `x.test.mjs` after the writer gate activates. Refresh now needs to publish a revision instead of confirming an idle snapshot. Removing those two lines reproduces R2's file byte for byte. All 11 assertions in `writer_delay_blocks_refresh_and_replacement_not_last_observation_or_polls` remain, including the 150 ms timeout, pending/not-ready state, continued polling, retirement fence, cleanup and successor readiness.

`gh run list --commit d4e253b9faae5002a62b114c5a20f36732a1fe2c`: Private material 50015105861 passed. Rust 50015105875 and Rust parity 50015105890 were in progress. Require green exact-SHA CI before landing.
