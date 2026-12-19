FAIL e01642abd416a34efbfae36b26ee70f030547afb

Three proven blockers (B12, B10, B8), three nonblocking notes, no nits. Rows 032-346 and 032-347. Both tools can report success with two TS writers still serving. All five workflows passed.

## Verification

Narrow re-review against `wave-11c-r2.md`. `export GIT_NO_REPLACE_OBJECTS=1`. `git rev-parse HEAD HEAD^{tree}`:

```text
e01642abd416a34efbfae36b26ee70f030547afb
be5d5c1831f81d322af4fd5c1afcf76f07b7bbfd
```

`git diff --stat fb0da8b3db..HEAD`: 8 files, +462/-98. `git diff --check fb0da8b3db..HEAD` and `git status --short` empty, including after build and probes, before this review. Linux x64. Own binary, Rust 1.100.1, dev/test debug 0, pnpm 12.15.0. Temporary HOME, XDG data/config/state/cache/runtime and temp directories. No live user installation, local full suite or benchmark.

```text
pnpm install --frozen-lockfile --store-dir=<pnpm store>                Done in 1.8s
cargo build --locked -j 2 -p squeal-cli (in rust/)                      Finished dev
pnpm run build (Node 26)                                               exit 0
```

Per Node, selected runtime first on PATH and in `SQUEAL_NODE`, other in `SQUEAL_PEER_NODE`. `node -v` and `pnpm exec node -v` agreed. `SQUEAL_BIN=$PWD/rust/target/debug/squeal` for Vitest. Task-required targeted runs, including tests conditional on the native binary and packer. Identical counts on v26.13.0 and v22.19.0:

```text
sh -n install.sh; cargo fmt --check                                    both 0
cargo clippy --locked -j 2 -p squeal-cli --all-targets -- -D warnings    exit 0
cargo test --locked -j 2 -p squeal-cli --bin squeal -- update::         4 passed, 52 filtered
cargo test --locked -j 2 -p squeal-cli --test cli -- update:: remote::pools::help:: status_at::usage_and_clean_head --test-threads=1
                                                                        30 passed, 226 filtered
pnpm exec vitest run test/cli/install-sh-rust.test.ts test/cli/update-cutover.test.ts test/cli/install-antigravity.test.ts --maxWorkers=2
                                                                        22 passed, 3 files
pnpm exec vitest run test/contracts/cli/cli.parity.test.ts -t cli/help  1 passed, 297 skipped
pnpm exec vitest run test/cli/install-sh.test.ts -t 'reads no stdin'     1 passed, 15 skipped
pnpm run lint                                                           5528 files, 3 warnings, 2 infos, exit 0
pnpm run typecheck                                                      exit 0
```

`squeal checks` listed 2905 files after install. `squeal status --wait 60000 install.sh test/cli/install-sh-rust.test.ts test/cli/update-cutover.test.ts rust/crates/squeal-cli/src/update/active.rs` at revision 7: no combined verdict (Rust path unmatched); other paths selected 15 files, all current, no known failures. Worktree: 1 unknown of 2905.

`gh run list -b cand/032w11c-r3 --commit <above SHA>` and `gh run view <id> --json databaseId,name,attempt,headBranch,headSha,status,conclusion,jobs`. Each completed successfully on that branch and SHA, attempt 1:

| Workflow | Run | Jobs verified |
| --- | --- | --- |
| Private material | 50553414614 | No private material added |
| Rust parity | 50553414609 | All 6, including CLI parity and engine |
| Rust | 50553414737 | Ubuntu x64/arm64 and macOS 26 |
| Rust release bundles | 50553414701 | Linux and Darwin, x64 and arm64 |
| CI | 50553414684 | Six Node 22 shards, Node 24, Node 26, CI result, export and publish |

Step 6c **unverified**. No paired scorecard or pending owner/job on these rows for release `ace84ed8f3eb094a23aca0bf28fb20aa36366dfe` vs `e01642abd4` (daemon/store and hook paths). Coordinator to record the applicable pair.

## Proven blockers

Fresh temporary HOME per case. `r` is the candidate root, `native` the built binary, `s=$HOME/.local/bin/squeal`. Export `XDG_DATA_HOME=$HOME/data`, `XDG_CONFIG_HOME=$HOME/config`, `XDG_RUNTIME_DIR=$HOME/run`, separate state/cache/tmp and `SQUEAL_RELEASE_SOURCE=$asset`. Create the runtime and bin directories. Use the candidate's packer from `r`:

```sh
strip -o "$tmp/squeal" "$native"
node --import tsx scripts/package-rust-bundle.ts --target x86_64-unknown-linux-musl \
  --binary "$tmp/squeal" --out "$asset" --version 0.1.812
```

### R3-B12. Supported TS script names disappear from the census

`rust/crates/squeal-cli/src/update/active.rs:44-59` replaced `is_script` with a `squeal.mjs`-only test. Compare `rust/crates/squeal-ps/src/model/store_processes.rs:16-20` and `test/contracts/ps-model/data-cases.ts:46-48`. This drops both `squeal` and `squeal/dist/cli/index.js` even on ordinary Node. `install.sh:853-855,869-875` has the same limitation for TS. The Rust regression alone breaks 032-346 and ADR 0006 decision 6. The shell omission also prevents safe cutover in 032-347.

Copy `plugins/claude-code/bin/squeal-launcher` to `s`. In `$HOME/repo` initialize git, create `node_modules/`, commit a passing `node:test` in `a.test.mjs` and `{"nodeTest":[{"name":"unit","include":["*.test.mjs"]}]}` in `squeal.config.json`. Use a separate script link, not the launcher being switched:

```sh
mkdir -p "$HOME/squeal/bin"
cli=$HOME/squeal/bin/squeal
ln -s "$r/plugins/claude-code/dist/cli/squeal.mjs" "$cli"
node "$cli" start
node "$cli" run tests --wait 10000 a.test.mjs
# Wait for $XDG_RUNTIME_DIR/squeal-code-<clone-id>.sock and snapshot both PIDs with ps -ww.
"$native" update --check --version 0.1.812
"$native" update --yes --version 0.1.812
# Separate identical fixture: sh "$r/install.sh" --native --version 0.1.812 --codex --yes
node "$cli" status --json
```

Both Nodes: `--check` counted 0. Rust counted 0 and printed `Activated 0.1.812`. Shell printed `Installed native Squeal 0.1.812` without either PID. Both original processes were still live, not zombies, and TS reported `"state": "alive"`. Node 22 daemon/store PIDs: Rust 1317595/1317991, shell 1318182/1318241. Node 26: Rust 1319013/1319117, shell 1319899/1319982. No native daemon was started on these stores. Clean up with the original TS CLI's `remove` in the fixture.

Also reproduced on both Nodes and paths with `$HOME/squeal/dist` linked to the checkout's built `dist` and `cli=$HOME/squeal/dist/cli/index.js`. The checkout runner lacked node:test runtime files, so that variant proves live writers, not a passing test. Node 22 Rust counted zero and left 1315768/1316092 alive.

Restore all supported script shapes in both shortlist and argv verification. Distinguish a script named `squeal` from the native executable. Retain namespace, live lock or pinned endpoint identity, PID recheck, exit and WAL checks. Test both launch forms through actual switches, not just the report.

### R3-B10. Comment-only JSONC silently prevents OpenCode registration

`install.sh:1290-1298,1310-1314,1320-1322`. On both Nodes put only this line plus newline in `$XDG_CONFIG_HOME/opencode/opencode.jsonc`, substituting the actual absolute data path:

```text
// {"plugin":["file:<XDG_DATA_HOME>/squeal/opencode/current"]}
```

`sh -s -- --native --version 0.1.812 --opencode --pi --yes < install.sh` exited 0. Only the original JSONC remained. No active registration. Also reproduced with `--opencode` alone. The stripped document is whitespace. Parsing fails and `raw.includes` counts the comment. A block comment alone or an incomplete unrelated setting after the commented spec also suppressed fallback.

Use the comment-stripped representation for the malformed-document guard. Keep the existing protection for an uncommented registration in incomplete JSON. Test comments alone, comments plus malformed content, and an actual active tuple. Assert both unchanged JSONC bytes and exactly one active registration.

### R3-B8. A working symlink to the shipped TS wrapper is refused

`rust/crates/squeal-cli/src/update/install/history.rs:12-47`, `install.rs:193-204`. R2's unrelated-file overwrite is closed, but the positive genuine-launcher case regressed. On both Nodes:

```sh
mkdir -p "$HOME/plugin/bin" "$HOME/.local/bin"
cp "$r/plugins/claude-code/bin/squeal" "$HOME/plugin/bin/squeal"
cp -R "$r/plugins/claude-code/dist" "$HOME/.local/dist"
ln -s ../../plugin/bin/squeal "$s"
"$s" --version
"$native" update --check --version 0.1.812
"$native" update --yes --version 0.1.812
```

The shipped wrapper looks up `../dist` relative to `$0`. It prints `0.1.812`. Rust reports `Current: unrecognized`, then exits 1 refusing overwrite. It cannot perform the requested switch and rollback. The wrapper sets `cli=squeal` and `set -- node ... /dist/cli/$cli.mjs`, then `exec "$@"`. It has neither a format marker nor a direct `exec node` line. Compare `install.sh:1325-1330`. A direct working link to the shipped executable `dist/cli/squeal.mjs` also regressed to unrecognized (6,437,717 bytes, above the 1 MiB link read cap).

Recognize the genuine shipped wrapper by content or verified ownership, not path suffix. Preserve fail-closed handling for arbitrary targets. Test the actual files and relative link round-trip. Support a direct CLI link only with independent provenance, not by executing the target to classify it.

## What fits

- **B12 original cases closed.** Copied the selected executable to `node22` or `node26`, copied `plugins/claude-code/dist`, started and ran a real test, waited for the store socket, independently recorded both writer PIDs and checked `/proc/<pid>/exe`. Repeated with `dist` renamed to `dist.old` after startup. Both tools listed the same two PIDs and stopped both, no nonempty SQLite WAL, no remaining PID in `--check`. Eight successful switches. Node 22 intact Rust/shell pairs 1288273/1288389 and 1288885/1288945; moved 1289104/1289165 and 1289367/1289497.
- **B8 negative closed.** With those intact Rust pairs still running, a symlink to `myapp/bin/squeal` printing `mine` reported unrecognized. `--yes` exited 1, both PIDs stayed alive, link unchanged, no `current` or `previous.json`. Both Nodes also classified and restored relative links to genuine format 8 and 10 launchers and a legacy `exec node --disable-warning=ExperimentalWarning ".../dist/cli/squeal.mjs"` launcher. These positive controls used a version-reporting fixture bundle.
- **B11 closed.** For each tool and Node copied the real Antigravity plugin, installed format 10 at `plugin_data/squeal/bin/squeal` and format 8 at `versions/0.1.812/bin/squeal-launcher`. Executed the installed `hooks.json` SessionStart command from the plugin root with the repo cwd in JSON, `PLUGIN_ROOT`, `PLUGIN_DATA` and conversation ID. `injectSteps` named the data command. It ran `--version` with empty PATH, returning `0.1.812`. Root and data wrappers were format 11. Rollback restored both launchers, kept version, hooks and main launcher byte- and mode-exactly. The data command ran TS again.
- **B10 original cases closed.** Active commented-document strings and tuples did not create a second registration. A commented spec beside a valid empty plugin array, or an incomplete file without the spec, produced a primary registration and preserved JSONC. The stdin guard passed.
- **R2 note 2 closed.** Both Nodes, all three tree records had matching file/hash/mode key sets. After `chmod 600` on the Pi `package.json`, `--uninstall` preserved bytes and mode and removed unchanged `entry.mjs`.
- **Linux exit handling.** Synthetic `ps` row plus injected `EACCES` on its `/proc/<pid>/environ` and controlled `stat` states through the installer, both Nodes: Z/X/x proceeded; S/R exited 1 before publishing. Not a real kernel exit race.
- **Frozen surfaces.** No delta to SQLite v1 schemas, keys (`KEY_FORMAT_VERSION = 21`), protocol, `rust/shims/`, package or plugin bundles. Stable package and shell pins both `0.1.812`. `inventory.txt` has 47 entries and the embedded inventory equality test passed.

## Should-fix notes

1. **Proven test gap, R2 note 1 partial.** `test/cli/update-cutover.test.ts:183-199` now waits up to 5 s for the pathname. This does not establish a held lock or record the store PID independently. `src/core/daemon/lock.ts:83-99,106-113` opens the file before `BEGIN EXCLUSIVE` and leaves it after release. Wait for store readiness and record the serving PID before comparing the installer census. No grouped flake observed here.
2. **Plausible, R2 note 3 unchanged.** `install.sh:957-969,1498-1499` still scans before checkpoint and commit. Hold exclusion through publication and test a coordinated restart. No restart race claimed.
3. **Proven, R2 note 4 unchanged.** `reference/commands.json:726` still has stable TS `update` with empty flags. Document the native flags, report versus verification, consent and rollback prerequisites before exposing them.

## Inputs for the next wave

Keep verification and ownership preflight before drain, worktree before store, Rust's 60 s stop budget and shell's 15 s per group. Retest the dropped script forms, comment-only registration and genuine link alongside the now-passing controls. Follow the repair budget in `docs/process.md` step 6 and require independent review and CI on the replacement SHA. Do not land this candidate.
