# Wave 11b: Versioned Platform Bundles, `sha256` Descriptors, and Four Static/Release Targets

- **Spec:** `docs/specifications/032-rust-core/spec.md` (D3, D12 Wave 11, Open Question #4) and `docs/decisions/0006-rust-core-rewrite.md` (D2, D5, D6)
- **Base:** `origin/main` (`65d9c42bdc`, after Wave 11a-1..4 landed)
- **Rows:** `032-344` and `032-345` (disjoint file ownership, integrated together on `cand/032w11b`)
- **Standing models:** Codex `gpt-6.3-astra` @ `high` for implementation workers and independent reviewers.

## Hard Invariants (Both Workers)

1. Keep `unsafe_code = "deny"` and pure-Rust TLS (`rustls` + `ring` + macOS-only `security-framework`); **zero** `openssl-sys`, `native-tls`, `aws-lc-rs`, `tokio`, `reqwest`, or `hyper` across all four target dependency trees.
2. Keep SQLite schemas (`store.sqlite`, `code.sqlite`, `lint.sqlite`), `KEY_FORMAT_VERSION`, and the JS runner-host wire protocol frozen (zero schema bumps).
3. **NEVER** edit `package.json` version (`0.1.812`), `plugins/*/dist/`, `install.sh` (Wave 11c), or TypeScript daemon/core `src/` files; **NEVER** publish any GitHub release tag, push to `hearsay-tools/marketplace`, or delete TypeScript `src/`.
4. **NEVER** write to live user stores or harness directories (`~/.claude`, `~/.codex`, `~/.pi`, `~/.gemini`, `~/.local/bin`, `~/.local/share/squeal`, `~/.local/state/squeal`) during tests or smoke runs — isolate `HOME`, `TMPDIR`, `XDG_RUNTIME_DIR`, `XDG_STATE_HOME`, `XDG_CACHE_HOME`, and `GIT_NO_REPLACE_OBJECTS=1`.
5. **NEVER** run full Vitest suites locally or spin up `boat.dev` sandboxes.
6. Keep `pnpm run check:private` clean (never embed home paths or recorded session logs).

## Shared Packaging Contract (`032-344` <-> `032-345`)

### Four Canonical Targets & Asset Names

| Rust target triple | Platform key | Archive asset | Descriptor asset |
|---|---|---|---|
| `x86_64-unknown-linux-musl` | `linux-x64` | `squeal-linux-x64.tar.gz` | `squeal-linux-x64.sha256.json` |
| `aarch64-unknown-linux-musl` | `linux-arm64` | `squeal-linux-arm64.tar.gz` | `squeal-linux-arm64.sha256.json` |
| `aarch64-apple-darwin` | `darwin-arm64` | `squeal-darwin-arm64.tar.gz` | `squeal-darwin-arm64.sha256.json` |
| `x86_64-apple-darwin` | `darwin-x64` | `squeal-darwin-x64.tar.gz` | `squeal-darwin-x64.sha256.json` |

### Versioned Bundle Directory Layout (inside `squeal-<platform>.tar.gz`)

Every platform archive extracts cleanly into a versioned directory (`<prefix>/versions/<version>/`) containing ONLY shipping artifacts (no `squeal-dev`, no TS daemon `cli/squeal.mjs`, no `@parcel/watcher`, no `web-tree-sitter` WASM, no pytest runtime):

- `bin/squeal` (`0755`, native Rust binary)
- `dist/cli/runner-host.mjs` (slim Node JS runner-host bundle for Vitest, Jest, `node:test`, and ESLint ONLY — ADR 0006 D2, built from `src/cli/runner-host-index.ts`)
- `dist/cli/lint-worker.mjs` (ESLint provider worker thread — resolved beside `runner-host.mjs` by `squeal-daemon/src/registration/analysis/lint.rs`)
- `dist/cli/coverage-map.mjs` (Vitest coverage mapper worker — resolved beside `runner-host.mjs` by `squeal-daemon/src/registration/coverage/worker.rs`, `squeal-cli/src/code_gate/coverage.rs`, `squeal-ci/src/record/start.rs`)
- `dist/node-test/*` (`.mjs`/`.cjs` reporter and recorder)
- `dist/jest/*` (`.cjs` reporter and observer)
- `dist/observe/*` (`.cjs` runtime input recorder)
- `dist/coverage/*` (`provider.mjs`)
- `dist/ci/*` (`.cjs`/`.mjs` `squeal ci record` hooks)
- `shims/client/*.mjs`, `shims/pi/*.mjs`, `shims/opencode/*.mjs` (thin JS shims talking directly to the Rust clone daemon socket from `rust/shims/{client,pi,opencode}/`, excluding `*.test.mjs`, `fixture.mjs`, and `NOTES.md`)
- `LICENSE`, `THIRD_PARTY_NOTICES`
- `bundle.json` (versioned bundle manifest: `schemaVersion: 1`, `version`, `platform`, `target`, `commit`, `files: [{ path, sha256, mode, size }]` sorted lexicographically by `path`, covering every regular file in the bundle except `bundle.json`)

### External `sha256` Descriptor (`squeal-<platform>.sha256.json`)

```json
{
  "schemaVersion": 1,
  "version": "<version>",
  "tag": "squeal--v<version>",
  "platform": "<platform>",
  "target": "<rust-triple>",
  "commit": "<40-lowercase-hex-sha>",
  "asset": "squeal-<platform>.tar.gz",
  "sha256": "<64-hex-sha256-of-tar-gz>",
  "size": 12345678,
  "binarySha256": "<64-hex-sha256-of-bin/squeal>",
  "binarySize": 12345678
}
```

### Shared CLI Invocation Contract

- **Pack:** `pnpm exec tsx scripts/package-rust-bundle.ts --target <triple> --binary <path> --out <dir> [--version <ver>] [--commit <40-hex-sha>]`
  - Defaults `--version` from root `package.json` and `--commit` from `git --no-replace-objects rev-parse HEAD`.
  - Produces deterministic `.tar.gz` bytes (sorted entries, mtime 0, uid/gid 0, gzip mtime 0) and writes `<out>/squeal-<platform>.tar.gz` + `<out>/squeal-<platform>.sha256.json` (refusing unsafe paths or overwriting existing output files).
- **Verify:** `pnpm exec tsx scripts/package-rust-bundle.ts --verify --archive <tar.gz> --descriptor <sha256.json>`
  - Verifies archive `sha256` + `size`, extracts to private scratch, validates `bundle.json` schema/metadata/per-file `sha256`/`mode`/`size`, rejects symlinks/hardlinks/traversal/extra unlisted files/mismatches.
- **Extract (verified):** `pnpm exec tsx scripts/package-rust-bundle.ts --extract <dest-dir> --archive <tar.gz> --descriptor <sha256.json>`
  - Performs full `--verify` in private staging and only then activates `<dest-dir>` (atomic rename / clean fail leaving `<dest-dir>` untouched on any error).
- **Binary & Dependency Verifier:** `node --experimental-strip-types --disable-warning=ExperimentalWarning scripts/verify-rust-binary.ts --target <triple> --binary <path> [--check-tree]`
  - Prints exact binary size (bytes + MiB) and raw linkage output (`readelf -d`/`readelf -l` on Linux musl, `otool -L` on macOS).
  - Linux musl (`*-unknown-linux-musl`): asserts zero `NEEDED` dynamic libraries and zero `INTERP` program header (100% static musl).
  - macOS (`*-apple-darwin`): asserts every linked dylib/framework starts with `/usr/lib/` or `/System/Library/` (zero Homebrew, zero `/usr/local`, zero OpenSSL, zero non-system dylibs).
  - With `--check-tree`: runs `cargo tree --locked --target <triple> -e normal -p squeal-cli --prefix none --color never` in `rust/` and asserts zero matches for `openssl-sys`, `native-tls`, `aws-lc-rs`, `tokio`, `reqwest`, or `hyper`.

---

## Row `032-344`: Versioned Platform Bundle Packager, `sha256` Descriptor & Verifiers

### File Ownership (exclusive)
- `src/cli/runner-host-index.ts` (new)
- `rust/crates/squeal-ci/src/parts/job.rs` (accept `cli/runner-host.mjs` alongside `cli/squeal.mjs` in `dist()` + unit test)
- `scripts/package-rust-bundle.ts` (new)
- `scripts/verify-rust-binary.ts` (new)
- `test/cli/rust-bundle.test.ts` (new)

### Requirements
1. **`src/cli/runner-host-index.ts`:** minimal standalone ESM entry point for `dist/cli/runner-host.mjs` that invokes `runnerHostCommand` (accepting `runner-host <root> --runner <kind> ...` exactly as `squeal-wire` and `squeal-cli` spawn `node <bundle> runner-host ...`). Bundles cleanly via esbuild with `external: ["vitest", "vitest/*", "@parcel/watcher"]` and pulls in ZERO TS daemon/store-process/front-desk/web-tree-sitter code.
2. **`rust/crates/squeal-ci/src/parts/job.rs`:** update `dist()` to match `path.join("cli/runner-host.mjs").is_file() || path.join("cli/squeal.mjs").is_file()` so `squeal ci record` locates `dist/ci/` and `dist/coverage/` inside a Rust bundle directory without `cli/squeal.mjs`, with a unit test.
3. **`scripts/package-rust-bundle.ts`:** implement `packageRustBundle`, `verifyRustBundle`, `extractVerifiedRustBundle`, and the CLI (`--target`/`--binary`/`--out`/`--version`/`--commit`, `--verify`, `--extract`) following the Shared Contract above. Reuse `src/harness/build.ts` helpers (`copyNodeTestRuntime`, `copyJestRuntime`, `copyObserveRuntime`, `copyCoverageRuntime`, `copyCiRuntime`, `nodeFloor`, `rootVersion`, `asciiBundles`) without modifying `src/harness/build.ts`. Reject non-regular/symlinked binary inputs, `squeal-dev` inputs, path traversal, extra unlisted files, and any checksum/mode/size mismatch.
4. **`scripts/verify-rust-binary.ts`:** implement pure testable parsers for `readelf -d`/`-l`, `otool -L`, and `cargo tree` output plus CLI execution printing exact binary size and linkage output for CI logs and failing non-zero on any violation.
5. **`test/cli/rust-bundle.test.ts`:** test on BOTH Node `v26.13.0` and `v22.19.0`:
   - Deterministic archive bytes across two independent pack runs,
   - Full pack -> `--verify` -> `--extract` round-trip, verifying exact file inventory (includes `bin/squeal`, `dist/cli/{runner-host,lint-worker,coverage-map}.mjs`, `dist/{node-test,jest,observe,coverage,ci}/`, `shims/{client,pi,opencode}/*.mjs`, `LICENSE`, `THIRD_PARTY_NOTICES`, `bundle.json`; excludes `*.test.mjs`, `fixture.mjs`, `NOTES.md`, `cli/squeal.mjs`, `front-desk.mjs`, `store-writer.mjs`, `web-tree-sitter.wasm`, `squeal_pytest.py`, `@parcel/watcher`),
   - Live smoke against unpacked `dist/cli/runner-host.mjs` running a real `node:test` fixture (proving the slim JS runner-host bundle executes tests end-to-end without the TS daemon!),
   - Negative tamper tests: altered archive byte, mismatched descriptor `sha256`, altered `bundle.json` hash, tampered file inside archive, extra unlisted file in archive, symlink entry in archive, path traversal entry (`../escape`) — every one rejected cleanly without leaving partial files in `--extract` destination,
   - Unit tests for `verify-rust-binary.ts` parsers (static musl pass vs dynamic glibc/libssl/INTERP fail; Darwin `/usr/lib` + `/System/Library` pass vs `/opt/homebrew`/`/usr/local` fail; `cargo tree` clean pass vs `openssl-sys`/`native-tls`/`tokio` fail).

### Required Verification (`032-344`)
- `cargo fmt --check`, `cargo clippy --locked -j 2 -p squeal-ci --all-targets -- -D warnings`, `cargo test --locked -j 2 -p squeal-ci --lib`
- On BOTH Node `v26.13.0` and `v22.19.0`: `pnpm exec vitest run test/cli/rust-bundle.test.ts`
- `pnpm run lint`, `pnpm run typecheck`, `pnpm run check:private`, `pnpm run check:version origin/main`, `git diff --check`

---

## Row `032-345`: Four Static/Release Targets in CI, Live `ubuntu-24.04-arm` Smoke & Optional macOS Signing

### File Ownership (exclusive)
- `.github/workflows/rust-release.yml` (new)
- `scripts/smoke-rust-bundle.sh` (new, `0755`)
- `scripts/macos-sign-binary.sh` (new, `0755`)
- `rust/Cargo.toml` (add `[profile.release]` symbol stripping if helpful; do NOT change workspace deps or `Cargo.lock`)
- `test/cli/rust-release-scripts.test.ts` (new — tests `macos-sign-binary.sh` no-op/ad-hoc path and `smoke-rust-bundle.sh` against locally built `squeal` if available, plus workflow YAML structural checks)

### Requirements
1. **`.github/workflows/rust-release.yml`:**
   - Triggers: `push` on `[main, "cand/**"]` with paths `["rust/**", "scripts/package-rust-bundle.ts", "scripts/verify-rust-binary.ts", "scripts/smoke-rust-bundle.sh", "scripts/macos-sign-binary.sh", "src/cli/runner-host*.ts", "rust/shims/**", ".github/workflows/rust-release.yml"]`, `pull_request` on same paths, and `workflow_dispatch` (optional `version` / `commit` inputs).
   - Permissions: `contents: read`. Concurrency matching `.github/workflows/rust.yml`.
   - Builds, verifies linkage & pure-Rust `cargo tree`, packs versioned bundle + `sha256` descriptor, verifies bundle, and runs live smoke across ALL FOUR targets:
     1. **`linux-x64` (`x86_64-unknown-linux-musl`) on `ubuntu-24.04`:**
        - Installs `musl-tools`, adds `x86_64-unknown-linux-musl` target, uses `CC_x86_64_unknown_linux_musl=musl-gcc`, `CARGO_TARGET_X86_64_UNKNOWN_LINUX_MUSL_LINKER=musl-gcc`, `RUSTFLAGS="-C target-feature=+crt-static"`.
        - Builds `cargo build --locked --release --target x86_64-unknown-linux-musl -p squeal-cli` (asserts `squeal` exists, `squeal-dev` does NOT exist).
        - Runs `scripts/verify-rust-binary.ts --target x86_64-unknown-linux-musl --binary ... --check-tree` (logs binary size + `readelf -d`/`-l`).
        - Packs + verifies + extracts with `scripts/package-rust-bundle.ts` and runs `scripts/smoke-rust-bundle.sh` against the unpacked bundle!
     2. **`linux-arm64` (`aarch64-unknown-linux-musl`) on `ubuntu-24.04-arm`:**
        - Installs `musl-tools`, adds `aarch64-unknown-linux-musl` target, sets **`JEMALLOC_SYS_WITH_LG_PAGE=16`**, `CC_aarch64_unknown_linux_musl=musl-gcc`, `CARGO_TARGET_AARCH64_UNKNOWN_LINUX_MUSL_LINKER=musl-gcc`, `RUSTFLAGS="-C target-feature=+crt-static"`.
        - Builds `cargo build --locked --release --target aarch64-unknown-linux-musl -p squeal-cli` (asserts `squeal` exists, `squeal-dev` does NOT exist).
        - Runs `scripts/verify-rust-binary.ts --target aarch64-unknown-linux-musl --binary ... --check-tree` (logs binary size + `readelf -d`/`-l`).
        - Packs + verifies + extracts with `scripts/package-rust-bundle.ts` and runs **REAL LIVE BINARY SMOKE TEST ON `ubuntu-24.04-arm`** via `scripts/smoke-rust-bundle.sh` (proving CLI + daemon + SQLite + hook + `runner-host.mjs` work on 4k/64k-safe jemalloc)!
     3. **`darwin-arm64` (`aarch64-apple-darwin`) on `macos-26`:**
        - Adds `aarch64-apple-darwin` target, builds `cargo build --locked --release --target aarch64-apple-darwin -p squeal-cli` (asserts no `squeal-dev`).
        - Runs `scripts/macos-sign-binary.sh` (ad-hoc/no-op cleanly when signing secrets are absent).
        - Runs `scripts/verify-rust-binary.ts --target aarch64-apple-darwin --binary ... --check-tree` (logs binary size + `otool -L` system-only check).
        - Packs + verifies + extracts with `scripts/package-rust-bundle.ts` and runs live `scripts/smoke-rust-bundle.sh` on `macos-26`!
     4. **`darwin-x64` (`x86_64-apple-darwin`) on `macos-26`:**
        - Adds `x86_64-apple-darwin` target, cross-compiles `cargo build --locked --release --target x86_64-apple-darwin -p squeal-cli` (asserts no `squeal-dev`).
        - Runs `scripts/macos-sign-binary.sh` (ad-hoc/no-op cleanly when signing secrets are absent).
        - Runs `scripts/verify-rust-binary.ts --target x86_64-apple-darwin --binary ... --check-tree` (logs binary size + `otool -L` + `lipo -info` confirming `x86_64`).
        - Packs + verifies + extracts with `scripts/package-rust-bundle.ts` (and runs `smoke-rust-bundle.sh` if Rosetta executes `x86_64` on the runner, else logs cleanly without failing).
   - Uses `actions/cache@v4` per target triple and `pnpm/action-setup` + `actions/setup-node` (pinning `.node-version`) + `pnpm install --frozen-lockfile` so `tsx` / `esbuild` are available for `package-rust-bundle.ts`.
   - Uploads `squeal-<platform>.tar.gz` and `squeal-<platform>.sha256.json` via `actions/upload-artifact@v4` (never creates/publishes any GitHub release or tag!).
2. **`scripts/smoke-rust-bundle.sh`:**
   - Takes `<unpacked-bundle-dir>` as `$1`.
   - Creates a private temp workspace (`mktemp -d`) with isolated `HOME`, `TMPDIR`, `XDG_RUNTIME_DIR` (`0700`), `XDG_STATE_HOME`, `XDG_CACHE_HOME`, and `GIT_NO_REPLACE_OBJECTS=1` (cleaning up on `EXIT` trap, never touching real user directories!).
   - Asserts `bin/squeal` is executable, `bin/squeal-dev` does NOT exist, `dist/cli/runner-host.mjs` exists, `dist/cli/squeal.mjs` does NOT exist, and `shims/{client,pi,opencode}/index.mjs` exist.
   - Runs in a fresh disposable Git repo configured with `nodeTest` (`a.test.mjs` passing):
     - `<bundle>/bin/squeal --version`
     - `<bundle>/bin/squeal start`
     - `<bundle>/bin/squeal status --wait 20000 a.test.mjs` -> asserts exit 0 and `store.sqlite` exists with recorded pass result (proving live native daemon + SQLite + bundled `dist/cli/runner-host.mjs` end-to-end!)
     - `<bundle>/bin/squeal hook claude-code session-start` (feeding minimal synthetic JSON via stdin, asserting exit 0)
     - `<bundle>/bin/squeal stop` -> asserts exit 0 and zero leftover daemon processes!
3. **`scripts/macos-sign-binary.sh`:**
   - Takes `<binary-path>` as `$1`.
   - If `APPLE_SIGNING_CERTIFICATE_P12` and `APPLE_SIGNING_IDENTITY` (plus `APPLE_SIGNING_CERTIFICATE_PASSWORD`) are set on macOS: imports cert into a temporary keychain (removed on `EXIT` trap), runs `codesign --force --options runtime --timestamp --sign "$APPLE_SIGNING_IDENTITY" "$1"`, verifies with `codesign --verify --strict "$1"`, and if `APPLE_NOTARY_KEY` + `APPLE_NOTARY_KEY_ID` + `APPLE_NOTARY_ISSUER_ID` are set, submits a temp zip to `xcrun notarytool submit --wait`.
   - When secrets are absent on macOS: runs ad-hoc `codesign --force --sign - "$1"` and logs `macos-sign-binary: no Apple signing secrets configured; applied ad-hoc signature`.
   - Off macOS (or with `--dry-run`): exits 0 cleanly with clear status line. Never echoes or prints any secret!
4. **`rust/Cargo.toml`:** add `[profile.release]` with `strip = "symbols"` so all 4 release binaries stay lean without blowing up CI compile times.
5. **`test/cli/rust-release-scripts.test.ts`:** verifies `bash -n` on both scripts, tests `macos-sign-binary.sh` clean no-op behavior with no secrets, checks `.github/workflows/rust-release.yml` contains all 4 targets, `JEMALLOC_SYS_WITH_LG_PAGE=16` on `aarch64-unknown-linux-musl`, `verify-rust-binary.ts`, `package-rust-bundle.ts`, and `smoke-rust-bundle.sh` on `ubuntu-24.04-arm`, and exercises `smoke-rust-bundle.sh` in isolation if a local binary + mock bundle can be assembled.

### Required Verification (`032-345`)
- `bash -n scripts/smoke-rust-bundle.sh scripts/macos-sign-binary.sh`
- `cargo fmt --check`, `cargo check --locked -j 2 -p squeal-cli` (verify `[profile.release]` parses cleanly)
- On BOTH Node `v26.13.0` and `v22.19.0`: `pnpm exec vitest run test/cli/rust-release-scripts.test.ts`
- `pnpm run lint`, `pnpm run typecheck`, `pnpm run check:private`, `pnpm run check:version origin/main`, `git diff --check`
