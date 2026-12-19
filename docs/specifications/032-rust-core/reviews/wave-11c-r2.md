FAIL 7a7284e3eb8166f5ac16531d2ad1429b807b8f26

Four proven blockers by R1 ID: B12 (both paths), B8, B11 and B10. Eight other blocker IDs closed, four nonblocking notes, brief nit closed. Rows 032-346 and 032-347. All five workflows passed. Neither cutover is safe yet.

## Verification

`export GIT_NO_REPLACE_OBJECTS=1`. Base `7f8905587d2d6295d3c448012820dc1b7a01973c`. Re-review against `wave-11c.md`; `1795369ce6..6318519704` adds just that review. Inspected `6318519704..7a7284e3eb` (22 files). `git diff --check 7f8905587d..HEAD` clean. `git rev-parse HEAD HEAD^{tree}` here and in the isolated Linux x64 boat.dev checkout:

```text
7a7284e3eb8166f5ac16531d2ad1429b807b8f26
c9a10f55b29d93ba6264a20ad889fe15f4b161d7
```

Shallow checkout with `origin/main` at base and tag `squeal--v0.1.812`. pnpm 12.15.0, Rust 1.100.1, dev/test debug 0. Cargo in `rust/`. No host install or live user fixtures. No local full suite.

```text
pnpm install --frozen-lockfile                                      exit 0 here and on boat
sh -n install.sh; cargo fmt --check                                 both exit 0
cargo clippy --locked -j 2 -p squeal-cli --all-targets -- -D warnings exit 0
cargo build --locked -j 2 -p squeal-cli                              exit 0
pnpm run build (Node 26); git status --short                         exit 0; empty after build and probes
```

Per Node: temporary HOME, TMPDIR, XDG data/config/state/cache/runtime, selected Node first on PATH and in `SQUEAL_NODE`, other in `SQUEAL_PEER_NODE`. `node -v` and `pnpm exec node -v` agreed. Results in order v26.13.0 / v22.19.0:

```text
cargo test --locked -j 2 -p squeal-cli --bin squeal -- update::       4/4, 4/4
cargo test --locked -j 2 -p squeal-cli --test cli -- update:: remote::pools::help:: status_at::usage_and_clean_head --test-threads=1
                                                                    25/25, 25/25
pnpm exec vitest run test/cli/install*.test.ts test/cli/update-cutover.test.ts test/version-sensitive.test.ts --maxWorkers=2
                                                                    98/99, 99/99 (12 files)
SQUEAL_BIN=$PWD/rust/target/debug/squeal pnpm exec vitest run test/contracts/cli/cli.parity.test.ts -t cli/help
                                                                    1 passed, 297 skipped each
pnpm run lint                                                       both 0, 5530 files, 3 warnings, 2 infos
pnpm run typecheck; pnpm run check:board                             all 0, 161 files, 324 rows
pnpm run check:private; pnpm run check:version origin/main           all 0, local private denylist unset
```

`squeal checks` initially listed 0 test files. `squeal status --wait 60000 install.sh test/cli/install-sh-rust.test.ts test/cli/update-cutover.test.ts rust/crates/squeal-cli/src/update/mod.rs test/contracts/cli/cli.parity.test.ts` timed out during startup, then returned no combined verdict (Rust path unmatched). Without that Rust path: “16 test files, each with a current result”, no known failures at revision 0. Worktree: 2 of 2905 unknown. These results do not replace the live dual-Node gate.

`gh run list -b cand/032w11c-r2 --commit 7a7284e3eb8166f5ac16531d2ad1429b807b8f26`, `gh run view` and job logs. Attempt 1, all success:

| Workflow | Run | Evidence |
| --- | --- | --- |
| Private material | 50550490233 | success |
| Rust release bundles | 50550490206 | Linux and Darwin, x64 and arm64 |
| Rust | 50550490288 | Both Ubuntu runners and macOS 26. Job 155978298008: both checkpoint tests and `status_at::usage_and_clean_head` ok |
| Rust parity | 50550490374 | Six jobs. CLI parity and engine 155978298267: `315 passed (315)` |
| CI | 50550490282 | All six Node 22 shards, Node 24, Node 26, CI result, export and publish green |

Step 6c **unverified**. Release 0.1.812 `ace84ed8f3eb094a23aca0bf28fb20aa36366dfe` vs `7a7284e3eb`, hook and daemon/store paths. No paired scorecard or pending owner/job on these rows. Coordinator to record the corrected pair.

## Proven blockers

Independent fixtures: fresh HOME per case, `XDG_RUNTIME_DIR=$HOME/run`, `XDG_DATA_HOME=$HOME/data`, `XDG_CONFIG_HOME=$HOME/config`, own cache, state and tmp. Let `s=$HOME/.local/bin/squeal`, `native` be the built binary, `r` the checkout. Seed `s` from `plugins/claude-code/bin/squeal-launcher` unless noted. Pack a stripped copy and export `SQUEAL_RELEASE_SOURCE=$asset`:

```sh
strip -o "$tmp/squeal" "$native"
node --import tsx scripts/package-rust-bundle.ts --target x86_64-unknown-linux-musl \
  --binary "$tmp/squeal" --out "$asset" --version 0.1.812
```

For live cases commit `a.test.mjs` (one passing `node:test`) and `{"nodeTest":[{"name":"unit","include":["*.test.mjs"]}]}` as `squeal.config.json` in `$HOME/repo`, with `node_modules/` present. Run from that repo. Rust paths below are relative to `rust/crates/`.

### R2-B12. Successful cutover still leaves two live TS writers

Two independent omissions of the same writer pair. ADR 0006 decision 6 and both rows require draining it. Copy, do not symlink, the Node executable to `$HOME/node26` or `$HOME/node22`. Copy `plugins/claude-code/dist` to `$HOME/dist` for the shell case. Run the chosen executable with `<dist>/cli/squeal.mjs start`, then `... run tests --wait 10000 a.test.mjs`. Check `ps -ww -o pid=,comm=,args=` and legacy `status --json`. Do not start a native writer on these stores.

- **032-347**, `install.sh:869-885,904-909,949-950`. With node26, native `update --check --version 0.1.812` listed daemon 59518 and store 59583. Rename the copied `dist` to `dist.old` as when an installed version is replaced. `sh "$r/install.sh" --native --version 0.1.812 --codex --yes` listed neither and printed `Installed native Squeal 0.1.812`. Both PIDs survived. Move the directory back to query TS: `daemon.state=alive`. The new `statSync(argv[start])` throws before checking the open lock. Discovery treats missing script as vanished PID. The last scan omits it too. With script intact, shell stopped both writers under both versioned Nodes and left no store/code WAL.
- **032-346**, `squeal-cli/src/update/active.rs:47-64,123-129`, `squeal-ps/src/model/reads.rs:12`, `squeal-cli/src/update/stop.rs:28-63`. With Node 22.19.0 copied to `node22` and **no rename**, both processes have `comm=node22`, outside `NODE_COMMS`. Both `update --check --version 0.1.812` and `update --yes` counted zero. `Activated 0.1.812`, then the same TS daemon 58397 and store 58458 in `ps`, legacy state `alive`. The empty list also skips their checkpoints. Shell saw both in a separate identical fixture.

Fix both censuses. Identify candidates by script/role/root and live lock or pinned endpoint identity, not just interpreter names or continued presence of the code on disk. Distinguish missing script from exited process. Fail before publication if identity cannot be resolved. Retain the namespace and pre-signal checks. Pin both PIDs independently and require actual exit and WAL truncation or a refused switch.

### R2-B8. A path suffix still authorizes overwriting a user command

`squeal-cli/src/update/install/history.rs:15-43`, `install.rs:193-204`, `mod.rs:108-115`. Both Nodes. With no Squeal install, point `s` at `$HOME/myapp/bin/squeal`, an executable containing only `#!/bin/sh` and `echo mine`. Observed `mine`, `update --check --version 0.1.812` reported `Current: TypeScript`, `update --yes` replaced the symlink with a regular format-11 launcher. `s update --rollback --yes` printed `Activated TypeScript`; the command printed `mine` again. The plain unrelated-file test passes, but the link target suffix alone is accepted without reading the file. Require recognized TS launcher content or verified ownership for both report and switch. Test unrelated links as well as regular files.

### R2-B11. The Antigravity header still tells the agent to invoke TS

`install.sh:689,1335-1343,1484-1487`, `squeal-cli/src/update/harness.rs:80-84`, `squeal-status/src/harness.rs:60-75`. Put `plugins/antigravity/bin/squeal` under `PLUGIN_ROOT=$HOME/.gemini/config/plugins/squeal` at `bin/squeal`. Copy the shipped Antigravity `bin/squeal-launcher` to `PLUGIN_DATA=$HOME/.gemini/antigravity-cli/plugin_data/squeal/bin/squeal`. Install `--native --version 0.1.812 --antigravity --pi --opencode --yes`. Both Nodes: root format 11, data still format 10. Only the plugin root is visited.

On Node 22 export both variables and `ANTIGRAVITY_CONVERSATION_ID=test`. Give the installed `native/hooks/antigravity session-start` the JSON `{"cwd":"<repo>","conversationId":"test","hookEventName":"SessionStart"}`. `injectSteps` named the unchanged **data** command for `status`, `code` and `checks`. Switch recognized data launchers alongside root launchers in both plans, including kept versions, and assert the emitted path runs native before byte-exact rollback. The tested Codex and Claude paths now switch and restore.

### R2-B10. A commented file with an active tuple gets a second registration

`install.sh:1274-1290`. Both Nodes. Start with only `$XDG_CONFIG_HOME/opencode/opencode.jsonc`: `// settings` on line one, then `{"plugin":[["file:<XDG_DATA_HOME>/squeal/opencode/current",{}]]}` using the absolute data path. The same shell install as above preserved this file **and** wrote `opencode.json` with the same spec as a string. `JSON.parse` throws on the comment; the scan skips the whole document. The test separates comments from tuples. Check active strings and tuples across all three configs before writing, including commented JSONC. Preserve comments, do not count commented-out entries, and keep the new fallback for genuinely absent registrations.

## What fits

- **B1.** The embedded inventory diffed equal to all 47 lines of `inventory.txt`. `install.sh:791-794,833-839` checks exact ordered equality before extraction. `omitDelivery` removes `shims/pi/delivery.mjs` and its manifest row and refreshes the descriptor. Both Nodes rejected it.
- **B2.** `install.sh:1134-1148,1180-1228,1434-1439` records SHA-256, preflights before applying changes and rechecks before quarantine. Both Nodes preserved replaced Pi `package.json` and an added sibling, removed unchanged entries and refused an indirect tree before pruning. Mode-only caveat below.
- **B3.** Both Nodes, real `0.1.812` shell install to installed `s update --rollback --yes`, Rust install to `sh install.sh --rollback --yes`, and shell beta.1 to Rust `0.1.812` switch then rollback by either tool. Checked original launcher, Pi settings and OpenCode config hashes, launcher mode 0751, old OpenCode link, absence of native `current` and `previous.json` in the seeded upgrade fixtures. Also switched shell `0.1.812` to beta.1 via installed `s update --prerelease --yes` then shell rollback on Node 26. Beta fixtures here used a matching version-reporting script, not a released beta. Rust rollback tests verify `installed` sync and native-only refusal. Shell refused null backups too.
- **B4, B9.** `release.rs:29-39,70-74` defaults prerelease to beta.1 on either mirror mechanism. Both `--source` and `SQUEAL_RELEASE_SOURCE` rejected beta.2. With two live node26 writers the census stayed identical. In another live pair both installers rejected a genuine 0.1.812 binary packed as beta.1 (`binary version mismatch`), before stopping PID 61587 or 61650 or changing the launcher. `bundle.rs:123-180`, `install.rs:183-184` and `install.sh:838-843` probe only after verification.
- **B5.** Both Nodes and both installers. Ran `tests/update/harness.rs` live callback assertions, also separately loading Pi from the path in `.pi/agent/settings.json` and OpenCode via `opencode/current`. Resolved the declared `./entry.mjs` from each package. Pi `session_start` delivered custom type `squeal`; OpenCode `chat.message` appended synthetic text. Both began `SQUEAL · registered at revision 0`. Shutdown and dispose completed. `hook bind` returned the same live server and socket under `$XDG_RUNTIME_DIR/squeal` for both harnesses, `null` outside; OpenCode server returned `{}` outside.
- **B6, B7.** Both help consumers independently pin the native stanza. The current TS text between `update` and `codex-runtime ensure` contains only the three replaced lines (`src/cli/main.ts:431-434`). Other bytes still compare. WAL checkpoint canonicalizes the directory but retains no-follow and rejects a linked leaf. Exact macOS and parity evidence above.
- **Nit.** `tasks/wave-11c.md:15` now names `failure-keys:<wt>` and `failure-producers:<wt>`. No R2 daemon/adoption diff. R1 adoption findings stand.

## Should-fix notes

1. **Proven test failure, cause unverified.** Node 26 grouped run `test/cli/update-cutover.test.ts:192`: decline listed both worktrees (27186 and 27490), no `TS store-process PID`. No independent PID snapshot there. `SQUEAL_BIN=$PWD/rust/target/debug/squeal pnpm exec vitest run test/cli/update-cutover.test.ts -t 'keeps a real node:test pass' --maxWorkers=1` passed 1, skipped 1 on Node 26. Establish and record the live store PID before testing the census. This failure alone does not prove a surviving writer.
2. **Proven mode-only gap.** `install.sh:1136-1137,1180-1185,1435`: `chmod 600` on the Pi package manifest alone did not prevent uninstall deleting it. R1 requested mode as well as bytes. Include expected mode in the tree ownership check. No byte replacement was lost in this probe.
3. **Plausible, carried.** `install.sh:949-959,1463-1464`: final scan still precedes checkpoints and publication. Hold exclusion through publication and test a coordinated restart.
4. **Proven, carried.** `reference/commands.json:726` still describes stable TS only. Document native-only flags, report versus verification, confirmation and rollback prerequisites before exposing them.

## Inputs for the next wave

Keep verification, ownership preflight and confirmation before stopping writers. Keep the 60 s Rust stop budget and 15 s per shell group, worktree before store, then WAL truncation before publishing. Exercise the missing-script and renamed-interpreter cases with both entrypoints, plus the unrelated link, real Antigravity data command and combined JSONC tuple. Require independent re-review and exact replacement-SHA CI. Do not land this SHA.
