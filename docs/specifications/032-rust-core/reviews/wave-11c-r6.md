FAIL b387388dc92146846cc960a4843d29509cfec9d1

One proven blocker, R6-B12 (shell direct launch). No additional should-fix items or nits. Rows 032-346 and 032-347. Narrow re-review of `65b8563ba5..b387388dc9` against `wave-11c-r5.md` and `tasks/wave-11c.md`.

## Verification

Linux x64. `export GIT_NO_REPLACE_OBJECTS=1 CARGO_PROFILE_DEV_DEBUG=0 RUST_TEST_THREADS=3`. Isolated HOME, XDG data/state/config/cache/runtime and temporary directories. No live install, local full suite or benchmark.

```text
git rev-parse HEAD HEAD^{tree}
b387388dc92146846cc960a4843d29509cfec9d1
dd836373d62e83fad4567fa0fda389073c633083
git diff --shortstat 65b8563ba5..HEAD    3 files changed, 164 insertions(+), 54 deletions(-)
git diff --check 65b8563ba5..HEAD        empty
git status --short                        empty before and after build and probes
pnpm install --frozen-lockfile --store-dir=<pnpm store>   Done in 1.9s using pnpm v12.15.0
pnpm run build                            exit 0 (Node 26)
```

Both **v26.13.0 and v22.19.0**, selected first on PATH and in `SQUEAL_NODE`, other Node in `SQUEAL_PEER_NODE`. Cargo 1.100.1 in `rust/`. Vitest lines below use `SQUEAL_BIN=$PWD/rust/target/debug/squeal squeal hold -- pnpm exec vitest run` with this checkout's own build. Results per Node:

```text
sh -n install.sh; cargo fmt --check                                      both 0
cargo build --locked -j 2 -p squeal-cli                                  exit 0
cargo clippy --locked -j 2 --features squeal-daemon/dev-harness --all-targets -- -D warnings   exit 0
cargo test --locked -j 2 -p squeal-cli --bin squeal -- update::           15 passed, 52 filtered
cargo test --locked -j 2 -p squeal-cli --test cli -- update:: remote::pools::help:: status_at::usage_and_clean_head
                                                                          38 passed, 226 filtered
test/cli/install-sh-rust.test.ts test/cli/update-cutover.test.ts test/cli/install-antigravity.test.ts
                                                                          46 passed, 3 files
test/contracts/cli/cli.parity.test.ts -t cli/help                         1 passed, 297 skipped
pnpm run lint                                                             5528 files, 3 warnings, 2 infos, exit 0
pnpm run typecheck                                                        exit 0
pnpm run check:private                                                    7172 added lines in 45 files, ok (local denylist empty, skipped)
pnpm run check:version origin/main                                        0.1.812 -> 0.1.812, adapter 1.0.4 -> 1.0.4, ok
```

`squeal status --wait 60000` at revision 15: no combined verdict for the three paths (`active.rs` unmatched). `install.sh test/cli/install-sh-rust.test.ts`: all 15 selected current, no known failures. Worktree: 1 unknown of 2905.

`gh run view <id> --json databaseId,name,attempt,headBranch,headSha,status,conclusion,jobs`: all on `cand/032w11c-r6`, exact SHA above.

| Workflow | Run | Result |
| --- | --- | --- |
| Private material | 50561645828 | Attempt 1 success |
| Rust release bundles | 50561645745 | Attempt 1 success, Linux and Darwin x64/arm64 |
| Rust parity | 50561645886 | Attempt 1 success, all six jobs |
| Rust | 50561645901 | Attempt 1 failure. Cargo (macos-26) and Cargo (ubuntu-24.04-arm) passed. Cargo (ubuntu-24.04) failed in an unchanged lifecycle test. |
| CI | 50561645719 | Attempt 1 success, all six Node 22 shards, Node 24, Node 26, CI result, export and publish. |

All three `cargo clippy --locked --features squeal-daemon/dev-harness --all-targets -- -D warnings` steps passed on attempt 1. Ubuntu x64 job `156013352294` failed `lifecycle::bounds::stopping_clone_greeting_waits_for_lifetime_and_real_registration` at `crates/squeal-cli/tests/lifecycle/mod.rs:58`: `stop` returned 1, `unsafe clone layout` on the socket (263 passed, 1 failed). Unchanged path, not attributed to this delta.

Step 6c unverified. No benchmark inputs or job owner on these rows. No new daemon or store implementation in R6.

## R6-B12. Proven blocker: shell switches with a live writer launched through PATH

`install.sh:853-854,862,876-882`. Row 032-347 requires detection and drain before publication. The new serve-flag regexp requires an absolute executable. A bare `argv[0]` does not match. Relaxing the regexp alone leaves the absolute `/proc/<pid>/exe` comparison against the same bare word. `test/cli/install-sh-rust.test.ts:263-286` exercises refusal after an absolute-path `start`, not a confirmed switch after direct launch.

Use a fresh isolated HOME, `XDG_RUNTIME_DIR=$HOME/run`, `SQUEAL_NATIVE_HOME=$HOME/native`, `SQUEAL_BIN_DIR=$HOME/bin`, `SQUEAL_RELEASE_SOURCE=$asset`. Create runtime and bin directories. Use a committed git fixture at `$HOME/work tree` with `node_modules/`, `nodeTest` for `*.test.mjs` and passing `a.test.mjs`. From the checkout:

```sh
installer=$PWD/install.sh
native=$PWD/rust/target/debug/squeal
strip -o "$tmp/squeal" "$native"
node --import tsx scripts/package-rust-bundle.ts --target x86_64-unknown-linux-musl \
  --binary "$tmp/squeal" --out "$asset" --version 0.1.812
mkdir "$HOME/My App"
tar xzf "$asset/squeal-linux-x64.tar.gz" -C "$HOME/My App"
mv "$HOME/My App/bin/squeal" "$HOME/My App/bin/squeal-beta"
export PATH="$HOME/My App/bin:$PATH"
cd "$HOME/work tree"
squeal-beta --serve-live "$PWD/.git"  # keep running in the first terminal
```

In a second terminal with the same environment and cwd, after the socket binds:

```sh
"$HOME/My App/bin/squeal-beta" start  # register this worktree with the waiting daemon
"$native" update --version 0.1.812 --check
sh "$installer" --native --version 0.1.812 --yes --pi
```

`ps -ww` showed `squeal-beta --serve-live <repo>/.git` and the runner host. `/proc/<pid>/exe` pointed to the unpacked beta and its fds included `daemon-lifetime.lock`. Rust reported `daemons (1)` with both common and worktree paths. Shell listed no PIDs, exited 0 and printed `Installed native Squeal 0.1.812`. Both processes survived (26: 1885528/1885601, 22: 1886082/1886104). Without the registration step the direct daemon alone also survived (1871464, 1877938). The reviewer stopped the fixtures. Rust `update --yes` on separate identical fixtures drained both processes.

Recognize bare and relative native launchers at the serve boundary. Verify the actual executable independently of the spelling of argv zero. Retain the namespace, exact arguments, lifetime lock and pre-signal identity checks. Test the PATH invocation through confirmed install and assert both PIDs gone.

## What fits

Independent Linux probes on both Nodes, fresh home per switch:

- **R5-B12 partial.** Both tools listed and drained absolute `My App/bin/squeal-beta start` (inherited child), absolute direct `--serve-live <repo>/.git`, and `My App/squeal daemon <repo>`. No surviving daemon or runner host, no nonempty WAL. For each tool, all 18 unrelated processes survived successful switches without being listed: `node`, copied `node22` or direct Node shebang at `My App/squeal`, three roles (`daemon`, both serve flags), git and non-git directories without a socket or lock. Rust reported `daemons (0)`.
- Five live TS daemon/store pairs per tool: `squeal.mjs`, `bin/squeal`, built `dist/cli/index.js`, copied `node22` with `squeal.mjs`, and copied `node22` with `dist/cli/index.js` then `dist` moved to `dist.old`. All ten PIDs listed and drained, no nonempty WAL.
- **R5-B10 closed.** `install.sh:1297-1340` limits the fallback to root plugin items and tuple heads. Independent `--native --version 0.1.812 --yes --opencode` runs with a version stub: 14/14 per Node kept JSONC byte-identical. Disabled list, tuple options, nested plugin, array root, tuple tail, comments only, comment plus malformed input and quoted example each wrote exactly one primary plugin. Single-quoted URL before direct and tuple entries, truncated escaped tuple after an apostrophe comment, escaped `pl\u0075gin`, commented JSONC tuple and tuple after another array wrote no duplicate.
- **R5-B13 lint defect closed.** `active.rs:212-227` uses immutable shadowing, no macOS `unused-mut`. See exact job results above.
- **D3 frozen.** No delta to SQLite v1 schemas, key inputs or `KEY_FORMAT_VERSION = 21`, protocol, shims, plugin bundles, package or 47-line `inventory.txt`. Package and stable `SQUEAL_VERSION` remain `0.1.812`.

## Next wave

Do not land this SHA. Apply the repair budget in `docs/process.md` step 6. Keep bundle verification before drain, worktree before store, Rust's 60 s stop budget and shell's 15 s per group. Require fresh exact-SHA review and CI.
