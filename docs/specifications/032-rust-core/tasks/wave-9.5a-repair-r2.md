# Wave 9.5a Repair R2 (Human-Approved, `askSeq: 1462`): Single-Owner Fixes for R2-B1 (+N1), R2-B2, R2-B3 (`url` crate), and R2-S1

Review: `docs/specifications/032-rust-core/reviews/wave-9.5a-r2.md` (FAIL on `90614a6638959f8056d1a21d2a5ceb18bfc5cfce`).
Human approval: `askSeq: 1462` ("Repair all with url crate (Recommended)").

## Hard Invariants
- Zero edits to TypeScript `src/`, `plugins/`, or `docs/board/**`.
- Pure-Rust `url` crate ONLY (zero `openssl-sys`, zero `native-tls`, static `musl`-clean) with a one-line comment justification in `rust/crates/squeal-remote/Cargo.toml` and committed `rust/Cargo.lock`.
- Keep `unsafe_code = "deny"`, files <= ~300 lines, and ONE consolidated integration test binary `tests/remote.rs`.
- Delete the obsolete ~600-line hand-rolled IDNA tables (`src/settings/providers/url/{context,domain,forbidden,mapped}.rs` and `tests/remote/settings/domain-table.mjs`) so `url` is the single owner of WHATWG URL / UTS #46 validation.

## Single Repair Worker (`032-291` + `032-293` seam)
- **Shape:** repair.
- **Owned files:**
  - `rust/Cargo.lock`, `rust/crates/squeal-remote/Cargo.toml`
  - `rust/crates/squeal-remote/src/provider.rs`
  - `rust/crates/squeal-remote/src/settings/**`
  - `rust/crates/squeal-remote/src/pools.rs`
  - `rust/crates/squeal-remote/src/registry/**`
  - `rust/crates/squeal-remote/src/lease/**`
  - `rust/crates/squeal-remote/src/prune_unused.rs`
  - `rust/crates/squeal-remote/tests/remote/settings/**`, `tests/remote/settings.rs`
  - `rust/crates/squeal-remote/tests/remote/registry/**`, `tests/remote/registry.rs`
- **Required single-owner fixes:**
  1. **R2-B1 + N1 (Delete `opaque` demotion split):** Make `MachineRecord` mirror `machines-store.ts`'s `isMachineRecord` 1:1 so NO valid v1 record is ever demoted to `opaque`. Specifically:
     - Allow any `JsString` `status` (e.g. `MachineStatus::Other(JsString)` or raw `JsString` with known-state helpers) and any JSON array `ssh_args` (preserving raw JSON `Value` items while extracting `Vec<String>` where needed for SSH launch) so `status: "future"`, `status: "\ud800"`, and `sshArgs: [1]` remain visible records and participate directly in `claim_slot` cap & lowest-free-index checks.
     - Preserve untouched numeric `slotIndex` values (such as `1e20`) losslessly without saturating to `usize::MAX` / `-1` on rewrite (N1).
     - Test all three B1 mutations (`status: "future"`, `status: "\ud800"`, `sshArgs: [1]`) plus `slotIndex: 1e20` no-op rewrite, asserting BOTH `db.read()` AND the **raw** JSON file bytes/records after `claim_slot`!
  2. **R2-B2 (Node-compatible symlink probe for `canonical_key`):** Resolve lexical `.` / `..` segments first, then probe the filesystem with UTF-8 replacement encoding ONLY to resolve symlinks (when `lstat`/link resolution follows a symlink to a real target, return the resolved canonical path; when the path is missing or an ordinary non-link directory without symlink traversal, preserve the exact UTF-16 `JsString` units so `/tmp/foo\ud800` never aliases `/tmp/foo\u{FFFD}`). Note: carefully verify the exact Node `realpathSync` semantics on all three filesystem states: (a) symlink `a/foo\u{FFFD} -> ../b` looked up via `a/foo\ud800` resolves to `b`, (b) ordinary directory `a/foo\u{FFFD}` with config key `a/foo\ud800` does NOT alias `a/foo\u{FFFD}`, (c) missing path `a/foo\ud800` does NOT alias `a/foo\u{FFFD}`. Test all three states with URL fallback, both legacy lanes and named stacks, and both overwrite orders against live Node!
  3. **R2-B3 (Single owner: pure-Rust `url` crate):** Add `url` (pure-Rust WHATWG URL + UTS #46 IDNA, no C deps) to `squeal-remote/Cargo.toml` with a one-line comment, remove the hand-rolled IDNA/domain tables (`src/settings/providers/url/{context,domain,forbidden,mapped}.rs`, `tests/remote/settings/domain-table.mjs`), and validate HTTP(S) / proxy URLs via `url::Url::parse` (preserving exact credential/scheme/host refusal rules matching Node `new URL()`). Verify all 4 callers (`agent37.apiBaseUrl`, `agent37.proxy`, `proxmox.apiUrl`, `proxmox.proxy`) match live Node 26 & 22 on `https://xn--ａ.com`, `https://xn--a.é`, `https://xn--bcher-kｖa.de`, `https://xn--bcher-kva.de`, `https://pve／.example`, `https://pve.0x10000000000000000`, and international names! (Note: check if `url::Url::parse` has any minor divergence from Node/Ada on IPv4/host edge cases across the 216-host corpus and handle any documented quirk cleanly in one tiny wrapper.)
  4. **R2-S1 (`tests/remote/settings/boundaries.rs`):** Track nested `{}` brace depth when scanning grouped `use` imports so `use super::{url::{secure, proxy}, proxmox as p};` is caught, and add it as a negative control.
- **Done when:** `cd rust && ~/.cargo/bin/cargo fmt --check && ~/.cargo/bin/cargo clippy --locked -j 2 -p squeal-remote --all-targets -- -D warnings && ~/.cargo/bin/cargo test --locked -j 2 -p squeal-remote --test remote` pass under both normal and symlinked `TMPDIR` (and Node 26 + 22.19 live comparison tests pass).
- **Role:** Use `/worker`.
