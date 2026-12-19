# Wave 11b R2: 032-344 and 032-345

PASS c5cfc1b218215934c7a95bdd4078810d8a1d199c

Zero blockers, should-fixes or nits. [R1](wave-11b.md) B1 and S1 closed. Narrow review of `bf821e4c18..c5cfc1b218` (four files), wave base `65d9c42bdc1635e70801b6bd2588fbc5253c68f5`.

## Verification

`GIT_NO_REPLACE_OBJECTS=1 git rev-parse HEAD origin/cand/032w11b-r2` returned the candidate twice. `git diff --check origin/main..HEAD` and `git status --short`: empty. Used a clean private checkout of the same commit, isolated HOME, TMPDIR and XDG directories. Squeal registration reported a dormant remote. In isolation, `squeal checks` listed default tests; `squeal status --wait 60000` on the two test paths reported no store. No affected verdict. Used `squeal hold` for the targeted runs, no live stores, remote wake or local full suite. No step 6c performance path changed.

| Command | Observed |
| --- | --- |
| `pnpm install --frozen-lockfile` (local store); `pnpm run build` | pnpm 12.15.0, both exit 0, clean tree after build |
| `pnpm run lint`; `pnpm run typecheck` | 5,532 files, no fixes, 3 warnings and 2 infos in unchanged tests; both exit 0 |
| `pnpm run check:private`; `pnpm run check:version origin/main` | 1,826 added lines in 14 files, ok (local denylist unset); 0.1.812 and adapter 1.0.4 unchanged, ok |
| `bash -n` on `scripts/smoke-rust-bundle.sh` and `scripts/macos-sign-binary.sh` | both exit 0 |
| In `rust/`: `cargo fmt --check`; `cargo clippy --locked -j 2 -p squeal-ci --all-targets -- -D warnings`; `cargo test --locked -j 2 -p squeal-ci --lib` | all exit 0, 12 passed including `finds_dist_and_prefers_native_runner_host_beside_binaries` |
| `pnpm exec vitest run test/cli/rust-bundle.test.ts test/cli/rust-release-scripts.test.ts` | v26.13.0 and v22.19.0 each 2 files, 26 passed, 0 skipped. Copied the verified CI executable to ignored `rust/target/release/squeal` for the conditional test. |

## What fits

**B1 (proven closed).** `rust/crates/squeal-ci/src/parts/job.rs:24-48` selects the override or discovers dist. Both discovery and `rust/crates/squeal-ci/src/export/host.rs:29-32` use `host_cli`: prefer `cli/runner-host.mjs`, else `cli/squeal.mjs`. `rg 'squeal\.mjs' rust/crates/squeal-ci` found only that fallback, its unit fixture and TypeScript oracle paths in tests. No other shipping caller assumes the old CLI.

On **both Nodes**, ran the R1 commands against verified Linux x64 artifact `17332688173`, without `SQUEAL_CI_DIST` or a host override. Used fresh committed repos, `CI=true SQUEAL_TEST_SETTLED_MS=-Infinity`, `bin/squeal ci record --shard=1/1 --out ../parts -- ...` then `bin/squeal ci export --parts ../parts --out ../results.gz`. Tested both the node:test reporter from R1 and `node "$modules/vitest/vitest.mjs" run a.test.mjs` with Vitest 5.0.3. All four recorded one part and exported `1 test file, 2 results` (exit 0). `gzip -t` and decoded JSON confirmed `squeal-results/1`, each fixture's HEAD, `a.test.mjs`, file pass and test `green` pass. Separate node:test controls on both Nodes re-exported successfully with `SQUEAL_CI_DIST` pointing to the legacy-only plugin dist and to a dual-entry dist whose legacy entry throws.

**S1 (proven closed).** `scripts/smoke-rust-bundle.sh:6-11,59-65,92-113` checks the regular manifest and executable version before start. With the actual binary, removing the manifest or setting version `0.1.813` in scratch copies exited 1 (`expected regular file: bundle.json`; `bin/squeal --version (0.1.812) != bundle.json version (0.1.813)`). The unchanged extracted bundle passed the script on both Nodes. After stop it records and exports with the two fixture variables, requires nonempty `results.gz` and checks for surviving processes. `test/cli/rust-release-scripts.test.ts:155-183` covers the mismatch and conditional live export. The latter uses a renamed legacy host; the unpacked artifact runs above and in CI exercised the real slim host.

## Exact-commit Actions

`gh run view` on `cand/032w11b-r2`, `gh api` job logs and `gh run download`. No dispatch or rerun. All five workflows passed on attempt 1:

- `Rust` 50544789715: Ubuntu x64, Ubuntu ARM and macOS 26.
- `Rust parity` 50544789618: 6/6, including both native hook jobs.
- `CI` 50544789603: six Node 22 shards, Node 24, Node 26, export, publish and CI result.
- `Private material` 50544789551: no private material added.
- `Rust release bundles` 50544789645: 4/4, detailed below.

`pnpm exec tsx scripts/package-rust-bundle.ts --verify --archive ... --descriptor ...` verified all four downloaded archives at the reviewed commit and version 0.1.812. Sizes below are executable and tar.gz bytes, not artifact zip sizes.

| Target | Job | Binary bytes | Archive bytes |
| --- | --- | ---: | ---: |
| linux-x64 `x86_64-unknown-linux-musl` | 155960443756 | 37,684,696 | 16,073,637 |
| linux-arm64 `aarch64-unknown-linux-musl` | 155960443779 | 32,204,152 | 14,973,377 |
| darwin-arm64 `aarch64-apple-darwin` | 155960443618 | 32,541,808 | 14,492,180 |
| darwin-x64 `x86_64-apple-darwin` | 155960443755 | 35,775,360 | 15,816,734 |

All four logs showed manifest and executable `0.1.812`, daemon spawn, `recorded pass: a.test.mjs`, SessionStart, `Exported 1 test file, 2 results`, `ci record + export ok` and `stopped; no fixture processes left`. Both Linux `readelf -d/-l` outputs had no NEEDED or INTERP. ARM ran natively on `ubuntu-24.04-arm`, build `JEMALLOC_SYS_WITH_LG_PAGE=16`. Both Macs used ad-hoc signing. Intel `lipo` reported x86_64 and Rosetta smoke ran. Both `otool -L` lists contained only system Security, CoreFoundation, CoreServices, libSystem.B and libiconv.2. All four normal `cargo tree` logs included rustls 0.23.49 and ring 0.17.14, security-framework 3.7.0 only on Darwin. No openssl-sys, native-tls, aws-lc-rs, tokio, reqwest or hyper.

## Next wave

Keep R1's 11c ordering: pin platform, commit and version from trusted metadata, verify before activation and keep the exact host handshake. No launcher, cutover, rollback or publication approval implied.
