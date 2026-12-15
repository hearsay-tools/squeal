# Wave 9.5b Repair (R1): Close Review Blockers B1–B4, B5 Ruling & S1

Review: `docs/specifications/032-rust-core/reviews/wave-9.5b.md` (FAIL on `5d00141ef0a9ac31d81b4e102184dacaf6164f89`).
Spec: `docs/specifications/032-rust-core/spec.md` (D9, D14, D15).

## Coordinator Ruling on B5 (`TreeHost::logs` 2 MiB cap traversal order)
`src/core/runner-host/remote/tree-host.ts:359` iterates `fs.promises.readdir(dir, { withFileTypes: true, recursive: true })`, whose traversal order is unspecified by POSIX/Node and already differs between Node 22.19 and Node 26.13 on identical filesystems (`b` vs `a`). Following Spec 032 D14/D15 and the Wave 9b B4 precedent (`status.md`), **Rust's deterministic sorted traversal** (`src/tree/runs.rs:42-65`, matching Node 26) is the canonical cross-version contract. Do NOT imitate Node 22's incidental unspecified `readdir` order; record the ruling in `status.md` and pin above/below-cap deterministic tests in `tests/remote/tree/host.rs`.

## Hard Invariants
- Zero edits to TypeScript `src/`, `plugins/`, `docs/board/**`, `Cargo.toml`, or `rust/Cargo.lock`.
- Keep `unsafe_code = "deny"`, files <= ~300 lines, and ONE consolidated integration test binary `tests/remote.rs`.
- Every blocker fix MUST add an explicit regression test reproducing the reviewer's exact counterexample.

## Parallel Repair Workers (Disjoint Ownership)

### Repair Worker A (`032-294` + `032-295` seam: B1, B2, B5 pin)
- **Shape:** repair.
- **Owned files:**
  - `rust/crates/squeal-remote/src/blob_cache/**` (and `src/blob_cache.rs` if needed)
  - `rust/crates/squeal-remote/tests/remote/bundle/cache.rs`
  - `rust/crates/squeal-remote/tests/remote/tree/host.rs`
- **Sibling-owned files to leave strictly alone:** `src/connect/**`, `src/prune.rs`, `src/registry/**`, `tests/remote/connect/**`.
- **Required fixes:**
  1. **B1 (`src/blob_cache/installed.rs`):** Handle non-UTF-8 directory entries individually in `Disk::list` instead of rejecting the entire directory before dotfile filtering (never open a U+FFFD replacement alias; keep all valid siblings; retain hard observation errors through key construction as `squeal-engine/src/install/mod.rs` does). Add cold, warm, direct, and install-repair tests for (a) pnpm `.modules.yaml` + `.pnpm/lock.yaml` + unlisted `node_modules/a/package.json` + raw `node_modules/.junk<ff>` returning stale `044926a5eb748c9f…` (not clean `8993832f…`), (b) `bun.lock` (`a`) + `patches/k<ff>` (`x`) returning `572a2df0983268f8…` without erroring, and (c) a real U+FFFD sibling file. Gate raw non-UTF-8 filename creation on `#[cfg(target_os = "linux")]` so macOS APFS does not hit `EILSEQ`.
  2. **B2 (`tests/remote/bundle/cache.rs`):** Keep the racy-edit, retarget, and eviction assertions portable across macOS and Linux; run the raw non-UTF-8 filename (`b"a\xff"`) subtest under `#[cfg(target_os = "linux")]` so macOS CI passes cleanly.
  3. **B5 test pin (`tests/remote/tree/host.rs`):** Add explicit tests for `TreeHost::logs` above and below the 2 MiB `LOG_BYTES` cap pinning deterministic sorted selection (e.g. `node-test/a/events-0.ndjson` before `node-test/b/events-0.ndjson`, documenting the D14/D15 ruling).
- **Done when:** `cd rust && ~/.cargo/bin/cargo fmt --check && ~/.cargo/bin/cargo clippy --locked -j 2 -p squeal-remote --all-targets -- -D warnings && ~/.cargo/bin/cargo test --locked -j 2 -p squeal-remote --test remote` pass on both normal and symlinked `TMPDIR` (and Node 26 & 22.19).
- **Role:** Use `/worker`.

### Repair Worker B (`032-296` seam: B3, B4, S1)
- **Shape:** repair.
- **Owned files:**
  - `rust/crates/squeal-remote/src/connect/**`
  - `rust/crates/squeal-remote/src/prune.rs`
  - `rust/crates/squeal-remote/src/registry/sweep.rs`
  - `rust/crates/squeal-remote/tests/remote/connect/**`
  - `rust/crates/squeal-remote/tests/remote/connect.rs`
- **Sibling-owned files to leave strictly alone:** `src/blob_cache/**`, `src/blob_cache.rs`, `tests/remote/bundle/**`, `tests/remote/tree/**`.
- **Required fixes:**
  1. **B3 (`src/connect/{pump,channel,run,session,mod}.rs`):** On unexpected SSH host exit (e.g. exit 255 with stderr `remote closed connection\n` without a reply):
     - Wait (bounded, keeping leader-only cleanup when a shared ControlMaster retains pipes) to collect exit status and the bounded diagnostic stderr tail rather than letting stdout EOF win.
     - Preserve runner identity (`the <runner> runner host exited (code 255): <tail>`), fire one unexpected-loss callback/log note (`; a new one starts at the next call`) after start (never on intentional close), and convert BOTH the interrupted run AND subsequent `run()` calls on that lost host to the same `crashed` (or timed-out) `RunReport` with empty results/completed files/file errors instead of returning `Err(Lost)`.
     - Test first call, second call on the lost host, idle loss, and normal intentional close.
  2. **B4 (`src/prune.rs`, `src/registry/sweep.rs`):** Keep `JsString` through orphan pool formatting (`orphaned: pools.json has no pool "…" of its provider`), unknown-provider `reattach` errors (`no remote provider "…" in this Squeal`), and both live callback and returned prune outcomes until final text output. Test high (`\ud800`) and low (`\udfff`) lone surrogates against literal `U+FFFD`.
  3. **S1 (`src/connect/{mod,pump}.rs`):** Give the `beforeForce` event hook a completion/notice path keyed by run so `forced` is sent only after the hook completes, without blocking other pump traffic. Add a gated test proving other traffic advances while `forced` waits for the gate.
- **Done when:** `cd rust && ~/.cargo/bin/cargo fmt --check && ~/.cargo/bin/cargo clippy --locked -j 2 -p squeal-remote --all-targets -- -D warnings && ~/.cargo/bin/cargo test --locked -j 2 -p squeal-remote --test remote` pass on both normal and symlinked `TMPDIR` (and Node 26 & 22.19).
- **Role:** Use `/worker`.
