# 032 research: toolchain and platform

Topic `toolchain-and-platform` of `README.md`. Read at commit `9793c268d6` (2026-12-11). Host: x86_64, Ubuntu 24.04, glibc 2.39, systemd 255, rustc and cargo 1.99.1, rustup 1.29.2. Probes are throwaway, under `probes/toolchain-and-platform/`; their build output went to `$TMPDIR`.

## Questions answered

| # | Question | Answer in one line | Tag |
|---|---|---|---|
| 1 | Toolchain here and on CI; a `rust` job | Host: stable 1.99.1, one target, no clippy, not on PATH. Runners: Rust 1.100.1 on Ubuntu and macOS arm64, 1.98.0 on the Intel macOS images. Put a separate `rust.yml` on `rust/**` plus the shared fixtures, and add `!rust/**` to `ci.yml` | verified by experiment (host); read in official docs (runners); read in source code (CI) |
| 2 | Targets, static or not, shipping | Native runners for all four targets. Linux: static musl. darwin-x64: cross-built on the arm64 runner. Ship as release assets with a sha256 descriptor, like the Codex runtime. Never commit binaries | inferred from read docs and source; glibc floor verified |
| 3 | Allocator | `tikv-jemallocator` 0.8.0 with `background_thread` and a short `dirty_decay_ms`, plus an explicit idle purge. It was the only allocator that gave memory back by itself while idle. mimalloc 0.1.52 (v3.3.2) kept 218 to 285 MiB in every variant | verified by experiment (Linux); read in crate docs (macOS, musl) |
| 4 | Detaching from the harness cgroup | Linux: `systemd-run --user --scope` when the user bus answers, else `setsid`. A scoped child survived a stop of its parent unit. A `setsid` child did not. macOS: `setsid` alone; not launchd | verified by experiment (Linux); read in official docs (systemd, launchd) |
| 5 | Isolating `rust/` from the TypeScript side | One required change: `/rust/target/` in `.gitignore`. Add `!rust/**` to `ci.yml`'s paths. No `package.json` script. Fixtures as `.jsonl`, not `.json`. The full list is below | read in source code; biome behaviour verified by experiment |
| 6 | Workspace layout and crates | `rust/` workspace: resolver 3, edition 2024, workspace lints, `rust-toolchain.toml`, committed `Cargo.lock`. Crates: `squeal-keys`, `squeal-store`, `squeal-cli`, later `squeal-daemon`. Use `rusqlite` bundled, RustCrypto `sha1`/`sha2`, `serde_json` with `preserve_order` and a JS number formatter | verified by experiment (workspace, JSON); read in crate source |

## Findings

### 1. Toolchain

**Host** (verified by experiment, `rustup show`, `rustup component list --installed`): one toolchain, `stable-x86_64-unknown-linux-gnu` 1.99.1 (2026-10-13), LLVM 23.1.1. The only target is `x86_64-unknown-linux-gnu`. The components are cargo, rust-std, rustc and rustfmt. `cargo clippy` fails: "'cargo-clippy' is not installed". `~/.cargo/bin` is not on the default PATH. The registry cache holds 485 crates, including `serde_json` 1.0.151, `sha2` 0.10.9, `libc`, `nix` and `rustix`. There is no `zig`, `musl-gcc` or `cross`. `rustup toolchain install` with no argument installs "by default the active toolchain" (local `--help`), so a `rust-toolchain.toml` pin is one command on any machine.

**Runners** (read in official docs: `actions/runner-images` README and image readmes, fetched 2026-12-11):

| Label | Image | Rust | Notes |
|---|---|---|---|
| `ubuntu-latest` = `ubuntu-26.04` | 20261129.15.1 | 1.100.1, rustup 1.29.3 | Rustfmt is listed. Clippy is not listed. systemd 259 |
| `ubuntu-24.04` / `ubuntu-24.04-arm` | 20261129.29.1 / .199.1 | 1.100.1 | glibc 2.39 like this host |
| `ubuntu-22.04` | 20261129.378.1 | 1.100.1 | the oldest Ubuntu offered |
| `macos-latest` = `macos-26` (arm64) | 20261130.0538.1 | 1.100.1, Clippy 0.1.100 | |
| `macos-26-intel`, `macos-15-intel` (x64) | 20260824.x | 1.98.0 | Both readmes are dated August, while arm64's is dated November. The README lists no `macos-13` |

The Ubuntu readmes list no clippy, so the toolchain file must name `clippy` and `rustfmt` in its components.

**CI today** (read in source code): the path filter sits at workflow level, `paths: ["**", "!docs/**", "docs/**/probes/**"]` (`.github/workflows/ci.yml:9,11`). A change only under `docs/` starts no run. Probes do start one, because `test/cli/codex-hash.test.ts` reads one (`ci.yml:3-5`). The private-material and board checks run on every push, with no filter (`private-guard.yml:7-10`). Today a change only under `rust/**` would start the full run: six Node 22 shards plus the Node 24 and Node 26 jobs.

**Proposed** (inferred; the `paths` semantics are as `ci.yml:3-5` describes them, and GitHub's own docs were not fetched):

- `ci.yml`: append `"!rust/**"` to both `paths` lists. The shared contract fixtures live outside `rust/`, so a fixture change still starts the TypeScript run. A `node-version` line whose major is 22 must say `"22.19"` (`test/node-floor.test.ts:24,58`).
- A new `.github/workflows/rust.yml` with the same triggers and concurrency as `ci.yml`. Paths: `rust/**`, the fixture directory, and the workflow itself. Matrix: `ubuntu-24.04`, `ubuntu-24.04-arm`, `macos-26`. Steps:
  1. checkout;
  2. `rustup toolchain install` in `rust/`;
  3. `actions/cache@v4`, which `ci.yml` already uses: `~/.cargo/registry/{index,cache}`, `~/.cargo/git/db` and `rust/target`, keyed on `runner.os`, `runner.arch` and `hashFiles('rust/rust-toolchain.toml','rust/Cargo.lock')`;
  4. `cargo fmt --check`, then `cargo clippy --locked --all-targets -- -D warnings`, then `cargo test --locked`;
  5. on one Linux leg, Node 22.19 with pnpm, and the Vitest side of the contract tests plus the `SQUEAL_BIN` black-box subset.

  Name the workflow `Rust`, so a reader of branch CI by test name can tell it apart.

### 2. Targets and shipping

- **glibc floor** (verified by experiment): every probe binary built here needs `GLIBC_2.34` at most (`objdump -T`). That excludes RHEL 8, Debian 11 and Amazon Linux 2. A build on `ubuntu-latest` (26.04) would need a newer glibc still (inferred).
- **musl static**: one file with no libc floor. It also runs in Alpine and in other containers. The cost is musl's own allocator, which jemalloc replaces anyway. `rusqlite` `bundled` and jemalloc compile C, so a musl C compiler is needed: `musl-tools` on the native x64 and arm64 Ubuntu runners (inferred, not run). `tikv-jemallocator`'s CI builds and tests `x86_64-unknown-linux-musl`. It does not list `aarch64-unknown-linux-musl` (read in crate README 0.8.0, "Platform support").
- **cross and cargo-zigbuild** (read in crate READMEs): `cargo-zigbuild` 0.24.1 can pin a glibc floor with a target suffix, as in `aarch64-unknown-linux-gnu.2.17`. It warns that `+crt-static` with glibc "is not supported... Use a `*-musl` target instead". It builds macOS targets only with an SDK, either in its Docker image or on a Mac. `cross` 0.2.5 needs Docker or Podman. With native arm64 Linux runners, neither tool is needed.
- **darwin-x64**: the Intel images look frozen (August 2026, Rust 1.98; inferred). Build `x86_64-apple-darwin` on the arm64 runner with `rustup target add`. Whether that runner can run the x64 binary for a smoke test is not determined: the readme does not mention Rosetta.
- **Shipping today** (read in source code): plugins reach users as git trees at a release tag. `install.sh` downloads the tag's source archive (`install.sh:283-298`). The plugin dirs hold 10 to 17 MB of committed JS each. The Codex runtime is the one release asset. It is fetched from `releases/download/<tag>/<asset>` and checked by a sha256 descriptor (`src/harness/codex/runtime-release/descriptor.ts:14-16,28`, `release.ts:22-33`).
- **Shipping outline** (inferred): four assets per release, `squeal-<version>-<target>.tar.gz`, plus one descriptor holding each sha256. The descriptor is committed under a `check:version` bundle directory, so a binary change forces a version bump (`scripts/check-version-bump.ts:18-24`). `squeal-launcher` and `install.sh` map `uname -s`/`uname -m` to a target. They download, verify and cache under `~/.cache/squeal/bin/<version>/`. Until cutover they fall back to Node. Do not commit binaries: at about 1 to 6 MB times 4 targets for each of 796 releases, the clone would grow without bound.

### 3. Allocator

**Probe** (verified by experiment, `probes/toolchain-and-platform/alloc-probe/`, Linux x86_64, glibc 2.39, one run per variant, load 3 to 12 on 16 vCPUs). Four threads each build about 64 MiB of strings of 64 to 4064 B. Each keeps one in ten (fragmented) or none, then parks alive, as a daemon's pool does. The probe then samples RSS for 20 s of idle.

| Variant | RSS at 0 s | 2 s | 5 s | 20 s (MiB) |
|---|---|---|---|---|
| glibc malloc (Rust's default) | 261-268 | same | same | 261-268 |
| glibc, `MALLOC_TRIM_THRESHOLD_=0` | 261-268 | | | 261-268 |
| glibc, `malloc_trim(0)` at 5 s | 261-268 | | 83-91 | 83-91 |
| jemalloc 5.4.0, defaults | 294-295 | | | 294-295 |
| jemalloc `background_thread:true` | 294 | 294 | 294 | 144-149 |
| jemalloc bg + `dirty_decay_ms:1000` | 294 | 144-152 | 137-144 | 137-144 |
| jemalloc `arena.4096.purge` at 5 s | 294-295 | | 137-145 | 137-145 |
| mimalloc v3.3.2, defaults | 256-285 | | | 256-285 |
| mimalloc `MIMALLOC_PURGE_DELAY=0` | 230-238 | | | 230-238 |
| mimalloc `mi_collect(true)`, main thread or each worker | 231-241 | | | 231-241 |
| keep none: glibc / jemalloc / mimalloc | 260 / 294 / 218 | | | 260 / 294 / 218 |
| keep none: jemalloc bg / mimalloc worker collect | 294 / 124 | | | 27 / 124 |

**Clean build at `-j 2`, release** (verified by experiment): system allocator 2.9 s with a 573 KB binary. jemalloc 38.0 s with 1.11 MB: it runs jemalloc's `configure` and `make`. mimalloc 4.3 s with 735 KB: a single `cc` file.

**Docs** (read in crate source):

- jemalloc's default `dirty_decay_ms` is 10 s. Without background threads, purging waits for allocator activity. TUNING.md: background threads avoid "unintended purging delay caused by application inactivity".
- Background threads have "no effect" on Apple targets (tikv-jemalloc-sys README, `background_threads`). On macOS the idle purge must be an explicit `arena.<all>.purge` (through `tikv-jemalloc-ctl` 0.8.0).
- `JEMALLOC_SYS_WITH_MALLOC_CONF` embeds options at build time.
- mimalloc's purge delay is 1000 ms in v3 (`MIMALLOC_PURGE_DELAY`, mimalloc readme). Why idle parked threads kept their pages is not determined.

**Context**: the TypeScript idle daemon is 152 to 363 MiB PSS, 50 to 70% of it native malloc (`../../025-performance/research/idle-ram-baseline.md:9-10`).

### 4. Cgroup detachment

**Today** (read in source code): the daemon is spawned `detached: true` (Node calls `setsid`), with stdio to the log, then `unref` (`src/core/daemon/ensure.ts:269-339`). It stays in the spawner's cgroup. At a signal it names its unit (`src/core/daemon/signals.ts:39-69`, row 011-250). `../../011-core/research/issue-1.md:11` found that "`setsid` does not leave it" the cockpit's control group. 021-34 (`tasks/021-34/design.md:35`) says one project daemon makes that blast radius clone-wide. Proposed row `daemon-dies-with-service` asks exactly this question.

**Probe** (verified by experiment, `detach.sh`, systemd 255, lingering user manager). This session itself runs in `.../app.slice/cezar.service/squawk-worker-.../squawk-session-...`. A transient user service stood in for the harness unit and started three children:

- a plain background child;
- a `setsid -f` child;
- a `systemd-run --user --scope --collect` child.

Before the stop, the plain and setsid children sat in the parent's `.service` cgroup and the scoped child in its own `app.slice/<name>.scope`. After `systemctl --user stop <parent>`, only the scoped child was alive.

- `systemd-run --user --scope -q --collect true` took 29 ms.
- With `XDG_RUNTIME_DIR` unset it failed fast: "Failed to connect to bus: No medium found", exit 1. That is the fallback signal.
- Systemd-run expands `$$` in a service's arguments. Under `--scope`, expansion is off by default (read in `man systemd-run` 255, `--expand-environment`). Use `--scope`, not a service.
- "If a command is run as transient scope unit, it will be executed by systemd-run itself as parent process and will thus inherit the execution environment of the caller" (same page). So spec 001 D11's "inherits the environment of the hook" holds. A transient service would not.

**Recommendation** (inferred): Linux spawns `systemd-run --user --scope --collect -q -- <bin> daemon ...` in a new session. Without a unique `--unit` name, a step-down overlap cannot collide. When `systemd-run` is missing or the bus fails, fall back to a `setsid` spawn and record the unit in the exit note as today. Containers and CI usually have no user bus (inferred; not measured on GitHub). The fallback covers them, and a container's lifetime bounds the daemon anyway.

**macOS** (read in official docs):

- Apple's launchd guide says a launchd job "must not daemonize your process" (Daemons and Services Programming Guide, updated 2016-09-13).
- `launchctl submit` is under "LEGACY SUBCOMMANDS" and "tells launchd to keep the program alive in the event of failure" (launchctl(1)). An idle-exiting daemon would be respawned.
- launchd.plist(5) `AbandonProcessGroup`: "When a job dies, launchd kills any remaining processes with the same process group ID as the job". A `setsid` child has its own group, so plain `setsid` detach is enough on macOS.

The man pages were read through the keith.github.io mirror of Xcode's pages, not apple.com, which returned 404.

### 5. Isolation of `rust/`, file by file

| File | Change | Why (source) |
|---|---|---|
| `.gitignore` | add `/rust/target/` with the first `rust/` commit | Ignored directories leave Squeal's watch spec (`src/core/watcher/watch-spec.ts:12-46`) and the complexity pass (`src/core/code/pass/included.ts:17-29`), and biome reads the VCS ignore (`biome.json:3-7`). Otherwise every cargo build churns each worktree's watcher |
| `squeal.config.json` | none for complexity. `.rs` is not in `CODE_EXTENSIONS` (`src/core/types/code.ts:14-22`). Add an `inputs` entry only for a Vitest file that reads fixtures at runtime (pattern of `test/harness/plugin.test.ts`). Never declare `rust/**` | `test/policy/repository-inputs.test.ts:114-118` fails a glob that matches no file |
| `tsconfig.json`, `tsconfig.build.json` | none | include only `src`, `test`, `vitest.config.ts` (`tsconfig.json:22`, `tsconfig.build.json:10`) |
| `vitest.config.ts` | none. Put the `SQUEAL_BIN` runs in a separate config, as `vitest.real-cli.config.ts` does | includes only `test/**` and `src/**` (`:18-41`, `:113`). The daemon must not run a stale binary's tests |
| `biome.json` | none if fixtures are `.jsonl`. Add `"!rust"` only if `.json` files land there | verified: biome 2.5.15 checks `.json` and ignores `.jsonl`, `.toml` and `.rs` (`ignoreUnknown`) |
| `.github/workflows/ci.yml` | `"!rust/**"` in both `paths` (`:9,11`); new `rust.yml` | section 1 |
| `package.json` | add no `rust:*` script | it is a key source; a script there re-pins the key format (`vitest.real-cli.config.ts:9-11`) |
| `scripts/check-private.ts` | none | it reads every added text line (`:5-21`). Fixtures must use `/home/user` or non-home paths (`:38`) |
| `scripts/check-board.ts` | none | board files only |
| `scripts/check-version-bump.ts` | none now | `BUNDLES` (`:18-24`) excludes `rust/`. At shipping, the descriptor goes inside a bundle directory (section 2) |
| `plugins/*/dist` drift steps (`ci.yml:115-125`) | none | the build writes nothing from `rust/` |
| `pnpm-workspace.yaml`, `.node-version`, `SHARD_ARGS` | none | |

### 6. Workspace and crates

- **Workspace** (verified by experiment, cargo 1.99.1): `resolver = "3"`, `edition = "2024"`, `rust-version` and `[workspace.lints]` with `[lints] workspace = true` all work. A `deny` `unsafe_code` failed a member's `unsafe` block.
- **Proposed** (inferred):
  - `rust/rust-toolchain.toml` with an exact channel plus components `clippy`, `rustfmt` and the four targets;
  - `rust/Cargo.lock` committed, with `--locked` in CI. Rustup's docs: when the toolchain is pinned, "Cargo.lock should probably be tracked too";
  - `rustfmt.toml` with `max_width = 100`, biome's `lineWidth` (`biome.json:24`);
  - clippy at `-D warnings`;
  - `unsafe_code = "deny"`, except an allow in the allocator, FFI and `setsid` module.
- **Crates**:
  - `squeal-keys`: pure byte sequences and hashing, no I/O; golden vectors.
  - `squeal-store`: `rusqlite`, read-only connections before cutover.
  - `squeal-cli`: the `squeal` binary, text and JSON rendering.
  - later `squeal-daemon`, and the runner-host protocol types (owned by `wire-and-cli-contracts`).
- **Dependencies**, one line each:
  - `rusqlite` 0.44.0 `bundled` (SQLite 3.55.0, edition 2024, MSRV 1.89): the same SQLite on all four targets and in a static musl binary. Node 22.19 runs 3.50.4 and Node 26.13 runs 3.54.0 (verified); both have `foreign_keys` 1, as the bundled build's `SQLITE_DEFAULT_FOREIGN_KEYS=1` does (`libsqlite3-sys` 0.41.0 `build.rs:201`).
  - `sha1` 0.11.0 and `sha2` 0.11.3: TypeScript's `src/core` hashes with only `sha1` (16 calls) and `sha256` (54) (grep).
  - `serde` 1.0.230 and `serde_json` 1.0.157 with `preserve_order`: keeps JS key order (verified). Plain `serde_json` differs from `JSON.stringify` on floats, so JSON parity needs a JS number formatter for `f64` (verified, `json-probe/`): `1.0`→`1`, `1.2345678901234568e+20`→`123456789012345680000`, `-0.0`→`0`. Strings with U+2028 and control characters matched.
  - `tikv-jemallocator` and `tikv-jemalloc-ctl` 0.8.0: the idle memory return of section 3.
  - `libc` (or `rustix` 1.1.6): `setsid` in `pre_exec`. std's `process_group` does not start a session (inferred).
  - Argument parsing: not determined. `clap` 4.6.10's usage and error text would differ from TypeScript's.
  - Git index: shell out to `git` as TypeScript does before adding `gix-index` 0.59.0 (inferred).

## Recommendation

- Build Linux as static musl on native runners, and darwin-x64 on the arm64 runner.
- Use jemalloc with background threads, a short decay, and an explicit idle purge, which macOS needs.
- Detach through a `systemd-run --user --scope`, with `setsid` as the fallback and the only path on macOS.
- Isolate with one `.gitignore` line, a `!rust/**` path filter and a separate `Rust` workflow.

The deciding tradeoff for the allocator is idle memory against build cost: jemalloc costs about 35 s more per clean build, which the CI cache absorbs, and was the only allocator that returned idle memory without a call. glibc's `malloc_trim` returned the most (83 to 91 MiB) but needs explicit calls and is absent under musl.

## Open questions for the human

1. Static musl (one Linux binary for every distribution and container) or glibc built on `ubuntu-22.04` (floor 2.34 at best, per the probe)? Recommend musl.
2. darwin-x64: cross-build only, or also test on a `macos-*-intel` runner while one exists?
3. The toolchain pin: this host has 1.99.1 and the runners have 1.100.1. Either way one side downloads a toolchain, and this host needs `rustup component add clippy`.
4. Committing these probes under `docs/**/probes/**` starts a full CI run (`ci.yml:9`). Drop `alloc-probe/` and `json-probe/` before commit if that cost matters.

**What a boat.dev run would measure** (`~/projects/notes/topics/boat-dev.md`):

- clean and cached build time and stripped size per target, with `rusqlite` bundled, jemalloc and musl;
- `squeal --version` cold start against the Node launcher;
- the allocator probe repeated on a real Slice 1 workload over 10 minutes, as PSS against the 025 baseline cells;
- `systemd-run` in a Docker container with and without systemd;
- jemalloc on `aarch64-unknown-linux-musl`;
- whether mimalloc `v2` returns memory where v3 did not.

## Sources

- Host: `rustup show`, `rustup component list --installed`, `rustup toolchain install --help` (rustup 1.29.2), `man systemd-run` (systemd 255), `objdump -T`.
- https://github.com/actions/runner-images README and `images/ubuntu/Ubuntu{2604,2604-Arm64,2404,2404-Arm64,2204}-Readme.md`, `images/macos/macos-{26-arm64,26,15}-Readme.md` (raw.githubusercontent.com, main, fetched 2026-12-11).
- https://rust-lang.github.io/rustup/overrides.html ("The toolchain file").
- Crate sources from static.crates.io, as docs.rs serves them: `tikv-jemallocator` 0.8.0, `tikv-jemalloc-sys` 0.8.0+5.4.0 (README, `jemalloc/TUNING.md`, `jemalloc/doc/jemalloc.xml.in`), `tikv-jemalloc-ctl` 0.8.0, `mimalloc` 0.1.52, `libmimalloc-sys` 0.1.49 (`build.rs`, `c_src/mimalloc/v3/readme.md`, `include/mimalloc.h`), `rusqlite` 0.44.0, `libsqlite3-sys` 0.41.0 (`build.rs`, `sqlite3/sqlite3.h`), `cargo-zigbuild` 0.24.1, `cross` 0.2.5.
- https://developer.apple.com/library/archive/documentation/MacOSX/Conceptual/BPSystemStartup/Chapters/CreatingLaunchdJobs.html; launchctl(1) and launchd.plist(5) at https://keith.github.io/xcode-man-pages/ (a mirror of Xcode's man pages).
- Repository at `9793c268d6`: `.github/workflows/ci.yml`, `.github/workflows/private-guard.yml`, `.gitignore`, `squeal.config.json`, `biome.json`, `tsconfig*.json`, `vitest*.config.ts`, `package.json`, `install.sh`, `plugins/claude-code/bin/*`, `scripts/check-{version-bump,private,board}.ts`, `src/core/daemon/{ensure,signals}.ts`, `src/core/watcher/watch-spec.ts`, `src/core/code/pass/included.ts`, `src/core/types/code.ts`, `src/harness/codex/runtime-release/*.ts`, `test/node-floor.test.ts`, `test/policy/repository-inputs.test.ts`, `../../011-core/research/issue-1.md`, `../../021-remote-store-and-execution/tasks/021-34/design.md`, `../../025-performance/research/idle-ram-baseline.md`.
- Probes: `probes/toolchain-and-platform/detach.sh`, `alloc-probe/` (`run.sh`), `json-probe/` (README).
