# Wave 9.5d R3 Single-Owner Repair Brief (`R3-B1`, `askSeq: 7479`)

**Prior review:** `docs/specifications/032-rust-core/reviews/wave-9.5d-r3.md` (`86a0a10010`, FAIL on `2479a1aeba1829c9f27c56dc3ae2028f39aec42b`).
**Human decision (`askSeq: 7479`):** Repair sole remaining blocker `R3-B1`, push `cand/032w9.5d` R4 + CI, run narrow R4 check on `R3-B1` only, then land Wave 9.5d on `main`.
**Already closed (do NOT regress):** ALL of `B1`–`B16`, `R2-B2`..`R2-B5`, `G1` (`pnpm run lint`), `N1` (forced Vitest pass error), macOS `proxmox/proxy.rs`, `9.5c R3-B1`, `9.5b N1`.

## Ownership & Hard Guardrails
- **Owned files:** `rust/crates/squeal-engine/{src,tests}/**`, `rust/crates/squeal-remote/src/{lane,daemon_lane}/**`, `rust/crates/squeal-remote/tests/remote/lane/**`.
- **Do NOT edit:** `rust/crates/squeal-cli/**`, `rust/crates/squeal-daemon/**`, `rust/crates/squeal-scheduler/**`, `Cargo.toml`, `Cargo.lock`, TypeScript `src/`, `plugins/`, or `docs/`.
- **Hard guardrails:**
  - Keep comparison off the owner turn and outside SQLite transactions.
  - Preserve Spec 029 D1 boundary suite (`boundaries.rs`), D2 CLI tree, pure-Rust TLS, consolidated test binaries, files `<= ~300` lines, `deny(unsafe_code)`, and `pnpm run lint` exit 0 (format any `.cjs` edits with Biome!).

## Sole Finding to Fix (`R3-B1`, Red-First)
- **Root cause:** On a live remote `pytest` runner-host (real 0.1.812 bundle over loopback SSH), `Method::Environment` returns the runner-host's cached `installedDependencies` even after a peer virtualenv dependency changes (e.g. `uv pip install six==1.16.0` with no worktree edit). `PeerInstall::current(false)` (`rust/crates/squeal-engine/src/assembly/host/routed/native.rs:190-210`) calls `native.environments(&live)` (`Method::Environment`) without calling `Method::Recheck` on the verified remote session first, and `Lane::plan` (`rust/crates/squeal-remote/src/lane/planning.rs`) excludes `Method::Recheck` from remote planning.
- **Fix:**
  1. Forward `Method::Recheck` to the verified remote session (or perform `Recheck` + `Environment` on the same verified remote session in `PeerInstall::current(false)`), failing closed (`Ok(false)`) on any changed/recreated project, session loss, local fallback substitution, or deadline expiry.
  2. Do NOT break existing `Lane::plan` semantics for non-recheck calls or local fallback controls.
- **Red-first regression:**
  1. Update `peer.cjs` (and Biome-format it!) AND/OR add a real-bundle loopback-SSH `pytest` regression (or a cached-peer regression where `Environment` returns the stale hash until `Recheck` is called, AND a real-bundle control if `pytest` is available in the test environment).
  2. Prove the regression fails red BEFORE production edits (`confirm_inputs` returns `Ok(true)` after peer dependency drift), then passes green AFTER: `confirm_inputs` withdraws BEFORE `quiet()`, rekeys, and reruns to the updated failing outcome, while preserving unchanged confirmation, quiet revalidation, and local `whenLost: "local"` fallback controls.

## Verification (Required Before Finishing)
- `~/.cargo/bin/cargo fmt --check`
- `~/.cargo/bin/cargo clippy --locked -j 2 -p squeal-wire -p squeal-remote -p squeal-scheduler -p squeal-engine -p squeal-daemon -p squeal-cli --all-targets -- -D warnings`
- `~/.cargo/bin/cargo clippy --locked -j 2 -p squeal-daemon --features daemon-allocator --all-targets -- -D warnings`
- `pnpm run lint` (MUST exit 0!), `pnpm run typecheck`, `pnpm run build`
- 4-cell Linux matrix (Node 26.13.0 & 22.19.0 × real & symlinked `TMPDIR`, `SQUEAL_NODE`/`SQUEAL_PEER_NODE`) on `squeal-remote --test remote`, `squeal-engine --test assembly` (normal + `-- remote --include-ignored --test-threads=1`), and `squeal-daemon --features daemon-allocator --test store_and_engine --test daemon_service -- remote --include-ignored --test-threads=1`
- `squeal status --wait 60000 <changed-paths>` (report actual outcome honestly)
- `git diff --check`, clean `git status`
