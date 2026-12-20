FAIL b6d9926561048ac4b0f6ceedb835e1a20926af60

Three proven blockers: R5-B12 (wrong daemon inventory in both directions), R5-B10 (missing OpenCode registration), R5-B13 (macOS Clippy). No additional should-fix items or nits. Rows 032-346 and 032-347. Narrow delta `eec3e07ae7..b6d9926561` against `wave-11c-r4.md` and `tasks/wave-11c.md`. The exact R4 examples pass. The repairs introduce new failures.

## Verification

Linux x64. `export GIT_NO_REPLACE_OBJECTS=1 CARGO_PROFILE_DEV_DEBUG=0 RUST_TEST_THREADS=3`. Isolated HOME, XDG data/config/state/cache/runtime and temp directories. No live install, local full suite or benchmark.

```text
git rev-parse HEAD HEAD^{tree}
b6d9926561048ac4b0f6ceedb835e1a20926af60
c7cd0dae4d4e3802609744fe202773df0277de42
git diff --shortstat eec3e07ae7..HEAD     8 files changed, 642 insertions(+), 169 deletions(-)
git diff --check eec3e07ae7..HEAD         empty
git status --short                         empty before and after build and probes
pnpm install --frozen-lockfile --store-dir=<pnpm store>   Done in 1.8s using pnpm v12.15.0
pnpm run build                              exit 0 (Node 26)
```

On **both v26.13.0 and v22.19.0**, `node -v` and `pnpm exec node -v` agreed. Selected Node first on PATH and in `SQUEAL_NODE`, peer in `SQUEAL_PEER_NODE`. Cargo 1.100.1 in `rust/`. Task-required Vitest commands prefixed with `SQUEAL_BIN=$PWD/rust/target/debug/squeal squeal hold -- pnpm exec vitest run`:

```text
sh -n install.sh; cargo fmt --check                                    both 0
cargo build --locked -j 2 -p squeal-cli                                exit 0
cargo clippy --locked -j 2 -p squeal-cli --all-targets -- -D warnings    exit 0
cargo test --locked -j 2 -p squeal-cli --bin squeal -- update::         12 passed, 52 filtered
cargo test --locked -j 2 -p squeal-cli --test cli -- update:: remote::pools::help:: status_at::usage_and_clean_head
                                                                        38 passed, 226 filtered
test/cli/install-sh-rust.test.ts test/cli/update-cutover.test.ts test/cli/install-antigravity.test.ts
                                                                        35 passed, 3 files
test/contracts/cli/cli.parity.test.ts -t cli/help                       1 passed, 297 skipped
pnpm run lint                                                           5528 files, 3 warnings, 2 infos, exit 0
pnpm run typecheck                                                      exit 0
pnpm run check:private                                                  6950 added lines in 44 files, ok (local denylist empty, skipped)
pnpm run check:version origin/main                                      0.1.812 -> 0.1.812, adapter 1.0.4 -> 1.0.4, ok
```

`squeal status --wait 60000` on the eight delta paths at revision 9: no combined verdict (six Rust paths unmatched). `install.sh test/cli/install-sh-rust.test.ts`: all 15 selected current, no known failures. Worktree: 1 unknown of 2905.

`gh run view <id> --json databaseId,name,attempt,headBranch,headSha,status,conclusion,jobs` on `cand/032w11c-r5`, all exact HEAD above:

| Workflow | Run | Result |
| --- | --- | --- |
| Private material | 50558944609 | Attempt 1 success |
| Rust release bundles | 50558944623 | Attempt 1 success, Linux and Darwin x64/arm64 |
| Rust parity | 50558944600 | Attempt 1 success, all six jobs |
| Rust | 50558944618 | Attempt 1 failure, macOS 26 Clippy (R5-B13) and Ubuntu x64 `status_at::live::zero_wait_continues_setup_and_stops_pending_run` (`tests/status_at/live.rs:226`, `Unavailable`, 263 passed, 1 failed, unchanged and not attributed to this delta). ARM passed. |
| CI | 50558944601 | Attempt 1 failure. Node 22 shard 1 `test/code/pass/staged.test.ts:157` (5000 ms timeout), shard 5 `test/daemon/serve-before-lookup.test.ts:183` (apply turn not met in 60000 ms), CI result failed. Both tests unchanged, no attribution to R5. Other four shards, Node 24 and 26 passed. Export and publish skipped. |

Step 6c **unverified**. No benchmark pair or job owner on these rows. No new daemon/store implementation in the R5 repair range. No benchmark run here.

## Independent reproduction setup

Use the R4 isolated git fixture (`$HOME/work tree`, `node_modules/`, committed `squeal.config.json` with `nodeTest` for `*.test.mjs` and passing `a.test.mjs`). New home per switch, except for consecutive refusals with the same live pair. Set `XDG_RUNTIME_DIR=$HOME/run`, `SQUEAL_NATIVE_HOME=$HOME/native`, `SQUEAL_RELEASE_SOURCE=$asset`, `XDG_DATA_HOME=$HOME/data`, `XDG_CONFIG_HOME=$HOME/config`. Create runtime and bin directories. From the checkout:

```sh
native=$PWD/rust/target/debug/squeal
strip -o "$tmp/squeal" "$native"
node --import tsx scripts/package-rust-bundle.ts --target x86_64-unknown-linux-musl \
  --binary "$tmp/squeal" --out "$asset" --version 0.1.812
```

`check` and `switch` below are `"$native" update --version 0.1.812 --check` and the same with `--yes` instead. All three product reproductions below were observed on both Nodes.

## Proven blockers

### R5-B12. Native serve flags lose a live daemon and invent another

`rust/crates/squeal-cli/src/update/active.rs:51-65,175-192,224-236`. Row 032-346 requires census and drain before publication. R5 requires the exact basename `squeal` even for the private serve flags. R4 recognized those flags at argv[1] independently of the executable name. The real launch uses `current_exe()` (`rust/crates/squeal-daemon/src/launch/mod.rs:206-207`).

```sh
mkdir "$HOME/My App"
tar xzf "$asset/squeal-linux-x64.tar.gz" -C "$HOME/My App"
mv "$HOME/My App/bin/squeal" "$HOME/My App/bin/squeal-beta"
cd "$HOME/work tree"
"$HOME/My App/bin/squeal-beta" start
```

Start exited 0. After bind, `ps -ww` showed `squeal-beta --serve-live-inherited <repo>/.git` and the Node runner host. `/proc/<pid>/fd` showed `daemon-lifetime.lock`. Check and switch reported `daemons (0)`. Switch exited 0, `Activated 0.1.812`. Both processes were still alive (26: 1730594/1730614, 22: 1729916/1729936). Direct `squeal-beta --serve-live <repo>/.git` also survived on Linux. The reviewer cleaned up the fixtures.

Conversely, make `$HOME/My App/squeal` executable with `#!/usr/bin/env node` and `setInterval(()=>{},1000);`. Run `node "$HOME/My App/squeal" --serve-live "$HOME/repo"` with an empty git repo and no Squeal lock or socket. Repeat with `--serve-live-inherited`. Check said `native clone daemon PID` for both. Switch exited 1, `missing native socket` (26: 1696987/1697261, 22: 1728186/1728299). `daemon` saw zero as expected. Line 225 restricts the split evidence check to `daemon`, so both serve flags bypass it. The negative shebang test at lines 572-583 covers only `daemon`.

Recognize the two serve flags without relying on basename. Corroborate ambiguous launchers with PID-pinned native Stats or lifetime-lock evidence, preserving real split executable detection before bind. Do not treat serve flags as TS roles. Test the public renamed start, both Node negatives and all three split shebang cases. Retain the namespace and pre-stop identity checks.

### R5-B10. A path in another setting suppresses OpenCode registration

`install.sh:1296-1311,1327`. With only `$XDG_CONFIG_HOME/opencode/opencode.jsonc`, substitute the real absolute data path in either fixture:

```text
{ disabled: ['file:<XDG_DATA_HOME>/squeal/opencode/current'], plugin: [] }
{ plugin: [['other', {example: 'file:<XDG_DATA_HOME>/squeal/opencode/current'}]] }
```

`sh install.sh --native --version 0.1.812 --yes --opencode` exited 0, `Installed native Squeal 0.1.812`. JSONC unchanged, no `opencode.json`, no active Squeal registration. R4's extracted guard returned false for the first input. R5 counts any whole single-quoted spec regardless of location when parsing fails. This concerns the installer's malformed-input fallback, not a claim that OpenCode parses JSON5.

Track whether the matching token is a top-level `plugin` array item or the first element of its tuple. Keep comments and example strings opaque. Preserve detection in an incomplete active array. Assert both fixtures create exactly one primary registration without altering the secondary.

### R5-B13. macOS cannot pass required Clippy

`rust/crates/squeal-cli/src/update/active.rs:213-222`. `gh run view 50558944618 --attempt 1 --log-failed`, macOS job `156004798730`: `cargo clippy --locked --features squeal-daemon/dev-harness --all-targets -- -D warnings` exits 101. `-D unused-mut` on `let mut path` fails the binary and test builds. Only Linux compiles the assignment. Shadow an immutable path in the Linux branch or return the resolved path from a platform helper. Require D1/D2 Clippy on macOS and all three Rust jobs on the repair SHA.

## What fits

- **R4-B8 closed.** `install/history.rs:40-113` samples up to 16 KiB at the head and 4 KiB at the tail. Regular switch snapshots still read full bytes for rollback (`install.rs:47-60,199-206`); the predicate uses only the windows. Links and files share the predicate, without executing the old target or trusting a basename. With independent live TS daemon/store PIDs 1714238/1714292 (26), 1721567/1721621 (22), each of the three-line header, renamed `ps.mjs`, 11-line wrapper and header plus fake version function was rejected as both copy and link. Check said `Current: unrecognized`; switch exited 1 before drain. Both PIDs, launcher inode, mode, bytes and link targets survived. Shell also refused both truncated wrappers. No native current link.
- **12 round trips per Node.** `Current: TypeScript`, switch, working native `--version`, `update --rollback --yes`, identical bytes, mode, link text and working original `--version`. Claude wrapper absolute link, relative link and copy (`.local/dist` points at plugin dist); Claude and Codex seed CLI each direct link, renamed `.mjs` link and copy; format 8 from `0be01d8924`, shipped format 10 and legacy `exec node ".../dist/cli/squeal.mjs" "$@"`. Claude returned 0.1.812, seed 0.1.368.
- **R4-B12 original cases.** Ordinary `node .../myapp/dist/cli/index.js daemon <dir>` saw zero and survived successful switches for both git and non-git directories. `squeal.mjs`, `bin/squeal`, built `dist/cli/index.js`, copied `node22` and `node22` with `dist` moved to `dist.old` all reported both independently observed PIDs and drained both with no nonempty SQLite WAL. Spaced native `My App/squeal daemon` and `--serve-live` were identified and stopped. Unresponsive writer test passed. Split argv with comm `My` and no fds passed for the three positive roles in the Linux fixture. This is not a Darwin execution claim. Only `daemon` actually consulted binary evidence.
- **R4-B10 original cases.** Single-quoted URL before an active entry, single-quoted entry, apostrophe in a preceding comment and active tuple wrote no duplicate. Comments only, comment plus malformed input, quoted `plugin` example and block comment created exactly one primary registration. All secondary bytes preserved.
- **D3 frozen.** No delta to SQLite v1 schemas, key inputs or `KEY_FORMAT_VERSION = 21`, protocol, shims, bundles, package or 47-line `inventory.txt`. Package and stable `SQUEAL_VERSION` remain `0.1.812`.

## Next wave

Do not land this SHA. Apply the repair budget in `docs/process.md` step 6. Keep verification and ownership before drain, worktree before store, the Rust 60 s stop budget and shell 15 s per group. Require a new independent review and exact-SHA workflows.
