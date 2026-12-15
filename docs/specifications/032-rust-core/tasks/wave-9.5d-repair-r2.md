# Wave 9.5d R2 Single-Owner Repair Brief (`R2-B1`..`R2-B5` + `G1`, `askSeq: 6922`)

**Prior review:** `docs/specifications/032-rust-core/reviews/wave-9.5d-r2.md` (`cffe733a55`, FAIL on `4e8978c7db158e63f7287a862d7d0d504a93f88e`).
**Human decision (`askSeq: 6922`):** Repair `R2-B1`..`R2-B5` + `G1` in one single-owner pass, then run a narrow R3 review.
**Already closed (do NOT regress):** `B1`–`B8`, `B12`–`B14`, `B16`, macOS `proxmox/proxy.rs`, `9.5c R3-B1`, `9.5b N1`.

## Single-Owner Scope & Guardrails
- **Owned files:**
  - `rust/crates/squeal-engine/{src,tests}/**`
  - Minimal additive hooks ONLY where needed for `R2-B3` (`rust/crates/squeal-wire/src/client/**` for interruptible handshake startup) and `R2-B4` (`rust/crates/squeal-remote/src/{daemon_lane,pool_router}/**`, `rust/crates/squeal-remote/tests/remote/lane/**` for lazy eligible first-host probe / non-intersecting fast tier), plus `rust/crates/squeal-daemon/tests/registration/remote*.rs` if exercising mixed-stack dormant/confirm end-to-end.
- **Do NOT edit:** `rust/crates/squeal-cli/**`, `Cargo.toml`, `Cargo.lock`, TypeScript `src/`, `plugins/`, or `docs/`.
- **Hard guardrails:**
  - Zero SQLite transaction held across SSH/HTTP/runner/external waits.
  - Preserve D2 (`squeal-cli` free of `squeal-daemon`/`squeal-engine`), pure-Rust TLS (`zero openssl/native-tls/aws-lc-rs/tokio/reqwest/hyper`), Spec 029 D1 boundary suite (`boundaries.rs`), consolidated test binaries, files `<= ~300` lines, and `deny(unsafe_code)`.
  - Run `pnpm run lint` and verify exit 0 (resolving `G1`).

## Findings to Fix (Red-First Regression Tests for Every Item)

1. **`R2-B1` (R1 B9) — Confirming an unchanged remote `pytest` result withdraws it:**
   - **Location:** `squeal-engine/src/assembly/remote/discover.rs:50-70,120-134`, `assembly/plan.rs:44-57`, `keying/reads/build.rs:36-47`, `assembly/quiet.rs:121-139`, `assembly/confirm.rs:63-84`.
   - **Fix:** Classify install proof by producer (native vs JS), NOT by the presence of a local admission. Keep D14 native identity, local fallback validation, and real install drift checks.
   - **Regression:** Continue the remote `pytest` success case (`python: "./forbidden"`, `remote-key`, peer install hash `py-install`) past results ack: `confirm_inputs` MUST return `Ok(true)` and quiet revalidation MUST keep the result current without starting local Python; then change the peer install hash and verify withdrawal.

2. **`R2-B2` (R1 B10) — A local pool disables the entire dormant lookup:**
   - **Location:** `squeal-engine/src/assembly/remote/dormant/mod.rs:67-78` (compare `src/core/daemon/dormant-listing-wiring.ts:64-85`, 026 D27/D28).
   - **Fix:** Determine dormant listing mode from remote pools ONLY, defaulting to `match-local`. Do NOT waive the verified-machine requirement for `remote-key`.
   - **Regression:** Exercise both a local-only stack and a mixed `[local, match-local SSH]` stack (`listWhenDormant: true`, `baseline.onStart: "lookup-then-run-missing"`, `start: "on-demand"`, `whenFull: "wait"`) with both a stored hit and a miss (verifying lookup-miss wake).

3. **`R2-B3` (R1 B10) — Shutdown (and wake) leaves the dormant listing child and host permit live:**
   - **Location:** `squeal-engine/src/assembly/remote/dormant/list.rs:97-117`, `dormant/mod.rs:48-61`, `assembly/mod.rs:286-305`, and `squeal-wire/src/client/mod.rs:165-166`.
   - **Fix:** Make dormant host startup interruptible (aborting an in-flight `Session::start` handshake on stop/wake/shutdown), own and reap the child process through cancellation, and bound the drain + `dormant-listing.lock` permit release within the 2 s close budget without blocking the owner on ordinary listing (026 D27.4).
   - **Regression:** Wrap registered Node for project `runner-host` starts to write its PID and `exec /bin/sleep 8` instead of answering the handshake. Test BOTH `WorktreeEngine::shutdown()` AND wake during a withheld handshake: assert the child PID is reaped AND a fresh `try_lock()` on `dormant-listing.lock` succeeds within the close budget.

4. **`R2-B4` (R1 B11/B15) — A group-only or slow-only Vitest pool binds without trying SSH:**
   - **Location:** `squeal-engine/src/assembly/remote/mod.rs:143-157`, `assembly/host/routed.rs:93-104`, `squeal-remote/src/daemon_lane/{runner.rs:35-56,92-111,pool.rs:188-190}`, `pool_router/walk.rs:231-242` (compare `src/core/runner-host/remote/{daemon-lane.ts:551-558,830-858,pool-router.ts:614-631}`, 026 D20.3-4).
   - **Fix:** Provide a lazy eligible first-host probe even when fast tiers (`Edit`/`Background`) do not intersect the pool's configured tiers (`lanes: ["group"]` or `lanes: ["slow"]`). Keep per-pass Vitest lifetimes (`B15`) and true exec-only reach strictly separate.
   - **Regression:** Repeat BOTH eager and on-demand (`whenFull: "wait"`) failover (`[offline_down_pool, healthy_pool]`), slot cleanup, and refusal-without-spill with group-only AND slow-only first pools.

5. **`R2-B5` (R1 B15) — An automatic all-remote Vitest group waits for local capacity:**
   - **Location:** `squeal-engine/src/assembly/remote/mod.rs:242-267`, `assembly/host/routed.rs:176-200`, `squeal-scheduler/src/groups.rs:200-230`.
   - **Fix:** Route scheduling by the pass's eligibility and remote width BEFORE asking for local capacity, without starting a pass merely to query placement.
   - **Regression:** Single healthy `box` (all lanes, remote planning, `whenLost: "not-run"`), Vitest `suite` at `edit`, returning `None` for all local capacity offers: assert zero local `Slow` asks blocking dispatch and that the automatic group and slow passes execute on `box` with distinct pass-owned hosts; also verify real local placement and fallback with capacity handoff, plus (note `N1`) a forced Vitest pass error through engine dispatch asserting pass-owned close without closing the fast host.

6. **`G1` (Lint gate) — Biome formatting error on `peer.cjs`:**
   - Run `pnpm exec biome format --write rust/crates/squeal-engine/tests/assembly/remote/peer.cjs` from the repo root and verify `pnpm run lint` exits 0!

## Verification (Required Before Finishing)
- `~/.cargo/bin/cargo fmt --check`
- `~/.cargo/bin/cargo clippy --locked -j 2 -p squeal-wire -p squeal-remote -p squeal-scheduler -p squeal-engine -p squeal-daemon -p squeal-cli --all-targets -- -D warnings`
- `~/.cargo/bin/cargo clippy --locked -j 2 -p squeal-daemon --features daemon-allocator --all-targets -- -D warnings`
- `pnpm run lint` (MUST exit 0!), `pnpm run typecheck`, `pnpm run build`
- 4-cell Linux matrix (Node 26.13.0 & 22.19.0 × real & symlinked `TMPDIR`, `SQUEAL_NODE`/`SQUEAL_PEER_NODE`):
  - `cargo test --locked -j 2 -p squeal-remote --test remote` (verify boundaries & all lane/pool tests pass)
  - `cargo test --locked -j 2 -p squeal-engine --test assembly -- remote --include-ignored --test-threads=1` (plus non-ignored assembly tests)
  - `cargo test --locked -j 2 -p squeal-daemon --features daemon-allocator --test store_and_engine --test daemon_service -- remote --include-ignored --test-threads=1`
  - `cargo test --locked -j 2 -p squeal-wire` (if `squeal-wire` touched)
- `squeal status --wait 60000 <changed-paths>` (report actual outcome honestly)
- `git diff --check`, clean `git status`
