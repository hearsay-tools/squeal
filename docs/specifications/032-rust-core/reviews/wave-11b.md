# Wave 11b review: 032-344 and 032-345

**FAIL `38b9cd80315bfa76d60db09d09613f59a6051159`**. One proven blocker (B1, 032-344), one should-fix, no nits. The four release jobs passed on attempt 1. The actual Linux x64 artifact records a passing test but cannot export it. Reported B1 to the coordinator during review.

## Verification

`GIT_NO_REPLACE_OBJECTS=1 git rev-parse HEAD origin/cand/032w11b` gave the SHA above for both. Range `65d9c42bdc..38b9cd8031`. `git status --short` and `git diff --check 65d9c42bdc..HEAD`: no output. Used private HOME, temp and XDG directories. Squeal reported remote dormant and no test results at registration. Affected status unverified: no live store access, remote wake or boat.dev allowed. Ran the requested targeted checks directly. No local full suite. No change to a performance path requiring a 6c benchmark.

| Command | Observed |
| --- | --- |
| `pnpm install --frozen-lockfile` | pnpm 12.15.0, lockfile up to date, 325 packages |
| `pnpm run lint`; `pnpm run typecheck` | 5,526 files, no fixes, 3 warnings and 2 infos in unchanged tests; typecheck exit 0 |
| `pnpm run build` in a private `git archive HEAD` copy after frozen install | exit 0; `cmp` of every tracked plugin file against the checkout found no drift |
| `pnpm run check:version origin/main`; `pnpm run check:private` | `0.1.812 -> 0.1.812, ok`, adapter `1.0.4 -> 1.0.4, ok`; 1,576 added lines in 12 files, ok (local denylist unset) |
| `bash -n` separately on `scripts/{macos-sign-binary,smoke-rust-bundle}.sh` | both exit 0, git modes 100755 |
| `cargo fmt --check`; `cargo clippy --locked -j 2 -p squeal-ci --all-targets -- -D warnings` in `rust/` | both exit 0 |
| `cargo test --locked -j 2 -p squeal-ci --lib` in `rust/` | 12 passed, 0 failed on each Node PATH, including `finds_dist_beside_native_and_legacy_binaries` |
| `pnpm exec vitest run test/cli/rust-bundle.test.ts test/cli/rust-release-scripts.test.ts` | Node v26.13.0 and v22.19.0 each 2 files, 25 passed, none skipped. Supplied prebuilt binary copied to ignored `rust/target/debug/squeal` for conditional smoke. |

`pnpm exec tsx scripts/package-rust-bundle.ts --target x86_64-unknown-linux-musl --binary "$BIN" --out "$out"` on both Nodes with the supplied debug binary gave identical archive SHA-256 `86f0cf6b68b8ab2fdcf88b829f738eb56110019225f8e16758da1b1db06151ef`. On each, `--verify` then `--extract "$dest"` with `--archive` and `--descriptor` returned schema 1, version 0.1.812 and this commit. `scripts/smoke-rust-bundle.sh "$dest"`: `recorded pass: a.test.mjs`, SessionStart, `stopped; no fixture processes left`. This proves local integration only. The supplied binary predates the candidate and is dynamic: `scripts/verify-rust-binary.ts` rejected it with `musl binary has NEEDED libraries`. Release evidence below uses the actual CI binaries.

### Exact-SHA Actions

Read `gh run view` for all five runs, job logs via `gh api` and artifacts via `gh run download`. No dispatch or rerun.

- `Rust release bundles` 50542039518: **success**, attempt 1, all four jobs. Sizes, linkage and live smoke evidence below.
- `Private material` 50542039481: **success**, attempt 1.
- `Rust` 50542039461: **success**, attempt 1, Ubuntu x64, Ubuntu ARM and macOS.
- `Rust parity` 50542039572: **failure**, attempt 1, 5 of 6 jobs passed. Native hook processes (dev-first), job 155951874407: `endings::slow::first_poll_rotates_once_then_holds_on_the_new_nonce` at `rust/crates/squeal-daemon/tests/hook_process/fixture.rs:176` (94 passed, 1 failed, 3 filtered). Native fault at 2.000 s, ready at 3.714 s with empty roots. Floor-first passed. This is the unchanged dev harness, not a packaged host. Reported the apparent timing flake to the coordinator for rerun; not a finding on this diff.
- `CI` 50542039635: **success**, attempt 1, all six Node 22 shards, Node 24, Node 26 and CI result. The export job uses the `./ci` action from the checkout, not the unpacked Rust artifact. It does not cover B1.

## B1 (proven, blocking): the shipping CI exporter starts the removed CLI

`rust/crates/squeal-ci/src/parts/job.rs:29-42` now selects a dist with only `cli/runner-host.mjs`. `scripts/package-rust-bundle.ts:35-55` intentionally excludes `cli/squeal.mjs`. But `rust/crates/squeal-ci/src/export/host.rs:29-32` takes that new dist and appends the old filename unconditionally. `export/mod.rs:75,105,114` sends both Vitest and node:test through this launch. This is a new mismatch at the changed boundary: the checkout fallback and its full CLI are not the shipping layout. D15 requires the exit and side effect, not just a successful `ci record`.

Reproduced on **both Nodes** with the verified `squeal-linux-x64` from artifact `17331881377`, no host or dist override. Use a clean disposable Git repo with committed `package.json` (`{"name":"fixture","private":true,"type":"module"}`), `squeal.config.json` (`{"nodeTest":[{"name":"node","include":["*.test.mjs"]}]}`) and `a.test.mjs` (`import test from 'node:test'; test('green',()=>{});`). As in `rust/crates/squeal-ci/tests/ci/record.rs:87-190`, use the settled fixture clock setting. `$cli` is the absolute extracted `bin/squeal`.

```sh
export CI=true SQUEAL_TEST_SETTLED_MS=-Infinity
"$cli" ci record --shard=1/1 --out ../parts -- sh -c 'exec node --test --test-reporter="$SQUEAL_NODE_TEST_REPORTER" --test-reporter-destination=stderr a.test.mjs'
"$cli" ci export --parts ../parts --out ../results.gz
```

Record exits 0: `wrote 1 part with 1 test file`. Export exits 1: `Cannot find module '<bundle>/dist/cli/squeal.mjs'`, `MODULE_NOT_FOUND`, `wrote nothing`. No results file. Control: point `SQUEAL_CI_DIST` at a scratch copy of the same dist with the identical slim host also named `cli/squeal.mjs`. The same parts yield `Exported 1 test file, 2 results` and exit 0 on both Nodes.

**Repair:** Give `squeal-ci` one host resolver for the selected dist. Prefer `cli/runner-host.mjs`, fall back to `cli/squeal.mjs` for legacy dist, including `SQUEAL_CI_DIST`. Use it in export. Keep the old CLI out of the bundle. Add this record-to-export assertion against an extracted bundle without overrides. The new unit test stops at finding the directory and the smoke exercises the daemon, not this caller.

## Should-fix

**S1 (proven, nonblocking): distinguish metadata agreement from executable identity.** `scripts/package-rust-bundle.ts:229-244,276-289` accepts a caller's version and hashes the supplied binary without deriving its version. Repacking the CI x64 binary with `--version 0.1.813` made verify and extract report 0.1.813 and embedded that version in the JS host, while `bin/squeal --version` printed 0.1.812. This is not a failure of the specified digest checks. The workflow builds from the checkout, pins dispatch inputs at `.github/workflows/rust-release.yml:146-154` and exercises the exact-version handshake. Make the trusted smoke at `scripts/smoke-rust-bundle.sh:56` compare the binary output to the manifest explicitly. Do not execute untrusted binaries in the archive verifier.

## Nits

None.

## What fits

- Downloaded and verified all four archives. Independently checked the tar entries with Python `tarfile` and `hashlib`: 47 sorted regular files, uid/gid/mtime zero, 46 manifest entries with matching sizes, modes and SHA-256. All nonbinary payload entries agree across platforms. Repacking the CI Linux x64 executable locally reproduced its archive and descriptor byte for byte.
- `bin/squeal` 0755, `dist/cli/{runner-host,lint-worker,coverage-map}.mjs`, `dist/{node-test,jest,observe,coverage,ci}`, all three shim trees, both legal files and `bundle.json` present. No dev binary, old CLI, TS daemon entry, front desk, store process, watcher, tree-sitter WASM, pytest runtime, tests, fixture or notes. The slim host reuses shared TS helpers including policy and priority code, not the daemon service. No change to D3 schemas, encodings, key inputs or protocol. The wrapper passes the existing `runner-host <root> --runner <kind>` shape and refuses pytest.
- Header equality, padding and strict end checks reject wrong modes, symlinks, hardlinks, traversal and extra entries. Tests alter internal files and manifest hashes with the outer digest refreshed. Additional checks rejected wrong descriptor size, binary hash/size, version, tag, commit, platform, asset and schema without activation. A gzip stream expanding to 256 MiB + 1 byte with correct outer digest hit `ERR_BUFFER_TOO_LARGE` before activation. A private sibling stage precedes the final rename. Existing destinations are refused.
- Workflow has read-only contents permission, per-target caches, stripped shipping builds, artifact uploads only. No tag or release. `env -i` isolates Git and every smoke invocation. `status --wait 20000` is followed by a read-only SQLite join for the named passing test. A fake green status with a failed test was rejected. Cleanup calls stop on the failure path and checks for surviving fixture processes on success.
- Signing secrets are main-only. Both macOS jobs verified ad-hoc signatures. Tracing is disabled, sensitive tool diagnostics redirected, private temporary keychain and files cleaned by EXIT. Mock Accepted and Invalid notary paths showed no secret markers, called `delete-keychain` and left no signing directory. Actual Developer ID credentials, notarization and macOS keychain deletion under real credentials are unverified.

## Inputs for the next wave

Repair B1 and re-review the new SHA before landing. For 11c select the expected platform, version and commit from trusted release metadata before accepting the descriptor. Verify archive and binary hashes and sizes, then the closed inventory and each file, before activating a fresh version directory. Use the slim entry for JS hosts, keep the exact protocol/version handshake and do not infer cutover consent from successful verification. Launcher, update, stop/flush, rollback and publication were not exercised here.

## Linkage evidence: Rust release bundles 50542039518, attempt 1

| Platform and target | Job | Binary bytes (MiB) | Archive bytes |
| --- | --- | ---: | ---: |
| linux-x64 `x86_64-unknown-linux-musl` | 155951874777 | 37,692,888 (35.947) | 16,072,395 |
| linux-arm64 `aarch64-unknown-linux-musl` | 155951874446 | 32,204,152 (30.712) | 14,973,290 |
| darwin-arm64 `aarch64-apple-darwin` | 155951874658 | 32,541,808 (31.034) | 14,492,229 |
| darwin-x64 `x86_64-apple-darwin` | 155951874748 | 35,771,248 (34.114) | 15,815,813 |

All four logged `0.1.812`, daemon spawn, `recorded pass: a.test.mjs`, SessionStart and `stopped; no fixture processes left`. ARM Linux: image `ubuntu-24.04-arm`, `JEMALLOC_SYS_WITH_LG_PAGE: 16` in build environment, real native smoke. This does not measure a second kernel page size. Both Mac jobs ran on `macos-26-arm64`; `lipo` reported `Non-fat file: rust/target/x86_64-apple-darwin/release/squeal is architecture: x86_64`. Rosetta smoke ran, not skipped.

Each `cargo tree --locked --target <triple> -e normal -p squeal-cli --prefix none --color never` showed `rustls v0.23.49` and `ring v0.17.14`, plus `security-framework v3.7.0` only on Darwin. No `openssl-sys`, `native-tls`, `aws-lc-rs`, `tokio`, `reqwest` or `hyper`. Negative parser tests cover each, independent NEEDED and INTERP, and non-system dylibs. Neither ELF has NEEDED or INTERP. The x64 DYNAMIC segment belongs to static PIE. Both `otool -L` dependency lists were identical. Below are the job outputs with runner paths shortened to `bin/squeal` and log timestamps and trailing spaces removed.

### linux-x64

```text
$ readelf -d bin/squeal

Dynamic section at offset 0x23e1990 contains 21 entries:
  Tag        Type                         Name/Value
 0x000000000000000c (INIT)               0xea000
 0x000000000000000d (FINI)               0x1ac6de2
 0x0000000000000019 (INIT_ARRAY)         0x233baa8
 0x000000000000001b (INIT_ARRAYSZ)       16 (bytes)
 0x000000000000001a (FINI_ARRAY)         0x233bab8
 0x000000000000001c (FINI_ARRAYSZ)       8 (bytes)
 0x0000000000000004 (HASH)               0x238
 0x000000006ffffef5 (GNU_HASH)           0x248
 0x0000000000000005 (STRTAB)             0x280
 0x0000000000000006 (SYMTAB)             0x268
 0x000000000000000a (STRSZ)              1 (bytes)
 0x000000000000000b (SYMENT)             24 (bytes)
 0x0000000000000015 (DEBUG)              0x0
 0x0000000000000003 (PLTGOT)             0x23e1b20
 0x0000000000000007 (RELA)               0x288
 0x0000000000000008 (RELASZ)             956568 (bytes)
 0x0000000000000009 (RELAENT)            24 (bytes)
 0x000000000000001e (FLAGS)              BIND_NOW
 0x000000006ffffffb (FLAGS_1)            Flags: NOW PIE
 0x000000006ffffff9 (RELACOUNT)          39857
 0x0000000000000000 (NULL)               0x0
$ readelf -l bin/squeal

Elf file type is DYN (Position-Independent Executable file)
Entry point 0x1a7d44
There are 9 program headers, starting at offset 64

Program Headers:
  Type           Offset             VirtAddr           PhysAddr
                 FileSiz            MemSiz              Flags  Align
  LOAD           0x0000000000000000 0x0000000000000000 0x0000000000000000
                 0x00000000000e9b20 0x00000000000e9b20  R      0x1000
  LOAD           0x00000000000ea000 0x00000000000ea000 0x00000000000ea000
                 0x00000000019dcde5 0x00000000019dcde5  R E    0x1000
  LOAD           0x0000000001ac7000 0x0000000001ac7000 0x0000000001ac7000
                 0x00000000008733d0 0x00000000008733d0  R      0x1000
  LOAD           0x000000000233b238 0x000000000233b238 0x000000000233b238
                 0x00000000000b6be0 0x0000000000102d10  RW     0x1000
  DYNAMIC        0x00000000023e1990 0x00000000023e1990 0x00000000023e1990
                 0x0000000000000190 0x0000000000000190  RW     0x8
  TLS            0x000000000233b238 0x000000000233b238 0x000000000233b238
                 0x0000000000000870 0x0000000000000978  R      0x8
  GNU_EH_FRAME   0x0000000001f5aca4 0x0000000001f5aca4 0x0000000001f5aca4
                 0x000000000004eeac 0x000000000004eeac  R      0x4
  GNU_STACK      0x0000000000000000 0x0000000000000000 0x0000000000000000
                 0x0000000000000000 0x0000000000000000  RW     0x10
  GNU_RELRO      0x000000000233b238 0x000000000233b238 0x000000000233b238
                 0x00000000000b0dc8 0x00000000000b0dc8  R      0x1

 Section to Segment mapping:
  Segment Sections...
   00     .hash .gnu.hash .dynsym .dynstr .rela.dyn
   01     .init .plt .plt.got .text .fini
   02     .rodata .eh_frame_hdr .eh_frame .gcc_except_table
   03     .tdata .init_array .fini_array .data.rel.ro .dynamic .got .data .bss
   04     .dynamic
   05     .tdata .tbss
   06     .eh_frame_hdr
   07
   08     .tdata .init_array .fini_array .data.rel.ro .dynamic .got
```

### linux-arm64

```text
$ readelf -d bin/squeal

There is no dynamic section in this file.
$ readelf -l bin/squeal

Elf file type is EXEC (Executable file)
Entry point 0x4a78d8
There are 6 program headers, starting at offset 64

Program Headers:
  Type           Offset             VirtAddr           PhysAddr
                 FileSiz            MemSiz              Flags  Align
  LOAD           0x0000000000000000 0x0000000000400000 0x0000000000400000
                 0x0000000001e049bc 0x0000000001e049bc  R E    0x10000
  LOAD           0x0000000001e09150 0x0000000002219150 0x0000000002219150
                 0x00000000000acea0 0x0000000000139a80  RW     0x10000
  TLS            0x0000000001e09150 0x0000000002219150 0x0000000002219150
                 0x0000000000000a48 0x0000000000000b50  R      0x10
  GNU_EH_FRAME   0x0000000001a0f00c 0x0000000001e0f00c 0x0000000001e0f00c
                 0x000000000004e974 0x000000000004e974  R      0x4
  GNU_STACK      0x0000000000000000 0x0000000000000000 0x0000000000000000
                 0x0000000000000000 0x0000000000000000  RW     0x10
  GNU_RELRO      0x0000000001e09150 0x0000000002219150 0x0000000002219150
                 0x00000000000a6eb0 0x00000000000a6eb0  R      0x1

 Section to Segment mapping:
  Segment Sections...
   00     .init .text .fini .rodata .eh_frame_hdr .eh_frame .gcc_except_table
   01     .tdata .init_array .fini_array .data.rel.ro .got .data .bss
   02     .tdata .tbss
   03     .eh_frame_hdr
   04
   05     .tdata .init_array .fini_array .data.rel.ro .got
```

### darwin-arm64 and darwin-x64

```text
$ otool -L bin/squeal
bin/squeal:
	/System/Library/Frameworks/Security.framework/Versions/A/Security (compatibility version 1.0.0, current version 61901.120.67)
	/System/Library/Frameworks/CoreFoundation.framework/Versions/A/CoreFoundation (compatibility version 150.0.0, current version 5026.5.4)
	/System/Library/Frameworks/CoreServices.framework/Versions/A/CoreServices (compatibility version 1.0.0, current version 1226.0.0)
	/usr/lib/libSystem.B.dylib (compatibility version 1.0.0, current version 1356.0.0)
	/usr/lib/libiconv.2.dylib (compatibility version 7.0.0, current version 7.0.0)
```
