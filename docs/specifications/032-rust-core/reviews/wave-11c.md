FAIL 1795369ce64a0f0cf8d6cca3a581a0e55d1e6a0c

12 proven blockers, 2 should-fix notes, 1 nit. Rows 032-346 and 032-347. The legacy adoption proof passes on both Nodes. Do not land the cutover. In particular, the shell installer can report success with live TS writers, and the installed native command cannot use the shell installer's TS backup.

## Verification

`export GIT_NO_REPLACE_OBJECTS=1`. Base `7f8905587d2d6295d3c448012820dc1b7a01973c`. `git rev-parse HEAD HEAD^{tree}` here and on isolated Linux x64 (boat.dev):

```text
1795369ce64a0f0cf8d6cca3a581a0e55d1e6a0c
c3eab52c0c7c4905b862e80ec96526bec9cf6f70
```

`git diff --check 7f8905587d..1795369ce6` clean. Exact checkout with release tag, pnpm 12.15.0. Cargo commands under `rust/`, dev/test profile debug 0, four build jobs. No host install or live store fixtures. Results below exclude an earlier tree-only run without the release tag and with incorrect Cargo selectors.

```text
pnpm install --frozen-lockfile                                      exit 0, lockfile up to date
pnpm run lint                                                       exit 0, 5531 files, 3 warnings, 2 infos
pnpm run typecheck; pnpm run build                                  both exit 0
git status --short; git diff --exit-code                            empty, exit 0 after build and tests
sh -n install.sh; cargo fmt --check                                 both exit 0
cargo build --locked -p squeal-cli                                   exit 0
cargo tree --locked -p squeal-cli                                    exit 0, no banned deps
cargo clippy --locked -p squeal-cli -p squeal-daemon --all-targets -- -D warnings
                                                                    exit 0, manifest warning: unused squeal-status
```

`node -v`: v26.13.0 then v22.19.0. Put each first on PATH, set `SQUEAL_NODE` to it and `SQUEAL_PEER_NODE` to the other. Results **per Node**, no local full suite:

```text
cargo test --locked -p squeal-daemon --test store_and_engine -- results:: registration::warm:: --include-ignored
  28 passed; 0 failed; 0 ignored
cargo test --locked -p squeal-cli --bin squeal update::
  3 passed; 0 failed
cargo test --locked -p squeal-cli --test cli -- update:: remote::pools::help:: --test-threads=1
  13 passed; 0 failed
pnpm exec vitest run test/cli/install*.test.ts test/cli/update-cutover.test.ts test/version-sensitive.test.ts test/keys/key-format.test.ts --maxWorkers=2
  Test Files 13 passed (13); Tests 105 passed (105)
```

Local affected results **unverified**. `squeal checks` listed no checks here. `squeal status --wait 60000 install.sh test/cli/install-sh-rust.test.ts test/cli/update-cutover.test.ts rust/crates/squeal-daemon/src/results/legacy.rs rust/crates/squeal-cli/src/update/mod.rs` twice timed out, exit 3. Second: “revision 0 is not listed yet; Squeal is still starting here (1015 s)”. Hence the isolated targeted runs above.

`gh run list -b cand/032w11c --commit 1795369ce64a0f0cf8d6cca3a581a0e55d1e6a0c` and `gh run view` / job logs, attempt 1:

| Workflow | Run | Result |
| --- | --- | --- |
| Private material | 50547691962 | success |
| Rust release bundles | 50547691954 | success, four platforms |
| Rust | 50547691955 | failure, Linux x64 and arm64 B6, macOS B7 |
| Rust parity | 50547692018 | failure, CLI B6, other five jobs green |
| CI | 50547691995 | success, Node 22 all six shards, Node 24, Node 26, export and publish |

Step 6c benchmark **unverified**. Daemon/store registration changed. Inputs: base `7f8905587d`, candidate `1795369ce6`, release 0.1.812 `ace84ed8f3eb094a23aca0bf28fb20aa36366dfe`. No paired result or pending job identified on these rows. Coordinator to record owner/job for the corrected pair.

## Proven blockers

IDs match the immediate reports to the coordinator. Rust update paths below are relative to `rust/crates/squeal-cli/src/update/`. Use a fresh temporary HOME and XDG_RUNTIME_DIR per case, default XDG data/config paths, Node 26, no live installations. `s` denotes `$HOME/.local/bin/squeal`, `native` the built `rust/target/debug/squeal`. Prepare local fixtures with the candidate's packer and set `SQUEAL_RELEASE_SOURCE` to the output directory:

```sh
node --import tsx scripts/package-rust-bundle.ts --target x86_64-unknown-linux-musl \
  --binary rust/target/debug/squeal --out "$tmp/asset-$ver" --version "$ver"
```

Use 0.1.812 unless noted. As in the new shell test, the beta fixtures label this build with the requested version. B9 tests that distinction explicitly.

### B12. A TS daemon and its store survive a successful shell cutover (032-347)

`install.sh:824-825,847-860,898-906`. Linux drops a TS process if its real executable basename is not exactly `node` or `nodejs`. Both the original census and final scan omit the same writers. Their common directory is then absent from the checkpoint loop. This breaks ADR 0006 decision 6, not just the printed list.

Observed: copy the Node 26 executable to `$HOME/node26`. In a committed `nodeTest` repo with `a.test.mjs`, use that executable with `plugins/claude-code/dist/cli/squeal.mjs` for `start`, then `run tests --wait 5000 a.test.mjs`. `native update --check --version 0.1.812` listed TS daemon 87685 and TS store 87749. `sh install.sh --version 0.1.812 --yes` listed neither and succeeded. TS `status --json` still returned daemon state `alive`. Use the same endpoint/lock identity rules in both paths. Abort before switching if a writer cannot be accounted for. Test with a versioned Node executable and check actual exit plus WAL state.

### B3. The two tools do not share rollback history (032-346/347)

`install.rs:190-196,243-245` versus `install.sh:915-919,1167-1179,1192`. Copy `plugins/claude-code/bin/squeal-launcher` to `s`, then `sh install.sh --prerelease --pi --opencode -y` with beta.1. The installed `s update --rollback --yes` returned `no TypeScript launcher backup to restore`. Shell saved the launcher in its installed records. Rust reads only `previous.json` and treats absent history with an active native link as `Missing`. A Rust upgrade to another version also changes `current` out from under the shell's recorded value.

Use one ownership and rollback record or migrate it before switching. Test shell install, native upgrade, rollback from either interface, exact TS launcher and harness bytes restored. Keep refusing genuine native-only rollbacks.

### B8. Rust claims an unrelated launcher as TypeScript (032-346)

`mod.rs:110-114`, `install.rs:214-244`. With no TS install, put only `# my own command` at `s`. `native update --yes` called it TypeScript and replaced it. `native update --rollback --yes` reported TypeScript activation and restored that plain file. Existence is neither ownership nor a TS backup. Require recognized launcher/record evidence in the shared preflight. Unknown files must be left alone, including on `--yes`; `--check` must not label them TS.

### B2. Uninstall deletes a user replacement (032-347)

`install.sh:984,1003-1016,1203-1206`. After the beta.1 Pi/OpenCode install above, replace `~/.local/share/squeal/pi/0.2.0-beta.1/package.json` with `{"user":true}`. `sh install.sh --uninstall` removed that replacement. The tree record stores names only. `removeTree` unlinks any regular file at each name, unlike the snapshot comparison for standalone files. Record installed content and mode per file. Preflight the complete removal set, preserve modified files and make partial cleanup reversible. Test replacements as well as added siblings.

### B1. Shell schema 1 is not closed (032-347, static proof)

`install.sh:724-762,789-795,1213-1223`. Tar framing, type, sorted names, size, mode, digests and manifest self-consistency are checked. Only six names are required, counting the binary. Nothing compares the path set with the 47 paths in `inventory.txt`. For example, a pack missing `shims/pi/delivery.mjs` (imported by the retained Pi entry), with its manifest and descriptor recomputed, satisfies every name and equality predicate and reaches `stop`. This is a control-flow proof, not a claim that I ran that modified archive. Compare the exact schema-1 path set before drain. Test consistent omission and extra entries with an active writer and unchanged launcher.

### B4. A mirror disables the beta pin (032-346)

`release.rs:29-39,70-73`. `native update --prerelease --source "$tmp/asset-0.2.0-beta.2" --yes` printed activation of 0.2.0-beta.2. The default beta version is set only when `source.is_none()`; a mirror or `SQUEAL_RELEASE_SOURCE` reduces the check to presence of a hyphen. Resolve the requested version independently of transport. Without an explicit version, require `squeal--v0.2.0-beta.1` on every prerelease source, with rejection before stop.

### B9. Declared version and running version can differ (032-346/347, D14)

`install.sh:758-762,1213-1224`, `bundle.rs:76-100`. The descriptor authenticates the binary bytes but neither installer checks the executable's own version against the bundled host. Use the stock packer above with `ver=0.2.0-beta.1`. `sh install.sh --prerelease --yes` printed `Installed native Squeal 0.2.0-beta.1`; `s --version` printed `0.1.812`. In the small `nodeTest` repo `start` then `status --wait 5000 a.test.mjs` gave no verdict. The contradictory versions prove the mismatch independently of that timeout. This is a local packaging case, not a claim about a published asset.

Check the verified staged build's identity against the host/descriptor before drain, as in `scripts/smoke-rust-bundle.sh:60`. Use a genuinely matching beta build for positive beta tests and retain the relabelled case as a rejection test.

### B5. Pi and OpenCode point at factories, not shipping entries (032-346/347)

`install.sh:962-965`, `harness.rs:96-108`. Importing the actual registered `shims/<name>/index.mjs` after the shell install gave the following exports and `typeof module.default`:

```text
pi [ 'squealExtension' ] undefined
opencode [ 'squealPlugin' ] undefined
```

Both updaters wire the same modules. `rust/shims/pi/index.mjs:60` needs a resolver before it can register Pi events. `rust/shims/opencode/index.mjs:19-30` is explicitly a private factory and returns an empty hook set without a binding. Compare the default extension and `{id,server}` in `src/harness/{pi/entries/extension.ts:10,opencode/entries/plugin.ts:12}`. Ship bound entries using the verified runtime. Load the installed packages via their declared entries and exercise a real registration and delivery callback, not just file presence.

### B10. OpenCode JSONC-only setup fails (032-347)

`install.sh:1071-1081`. Put `// settings` then `{"theme":"other"}` in `~/.config/opencode/opencode.jsonc`, no other config. `sh install.sh --version 0.1.812 --opencode -y` exited 1, `no parseable OpenCode config`. With parseable `config.json` present the edit works. The requested PR #367 pattern checks for an existing registration across files and can create `opencode.json` if absent without rewriting commented JSONC. This path requires strict JSON in at least one existing file and considers only the first parseable one. Restore safe fallback and cross-file deduplication; assert comments survive install and removal.

### B11. Codex still directs agents to the TS command (032-347)

`install.sh:1083-1085,1116-1131`, `rust/crates/squeal-status/src/harness.rs:60-75`. Seed `PLUGIN_ROOT=~/.codex/plugins/cache/hearsay/squeal/1.0.4` with `plugins/codex/hooks/hooks.json` under `hooks/`, and `PLUGIN_DATA=~/.codex/plugins/data/squeal-hearsay` with the format 8 Codex launcher at `bin/squeal`. Also seed `s` with that launcher. Run `sh install.sh --native --version 0.1.812 --codex -y`. In a configured repo with those variables exported and `CODEX_SESSION_ID=test`, invoke the resulting `hooks.SessionStart[0].hooks[0].command` with a startup event, cwd and session id `test`.

The native header instructed the agent to use `<PLUGIN_DATA>/bin/squeal status --wait ...` and `checks`. That launcher was still TS format 8. Switching the hook wrapper alone leaves a path back to the old writer. Switch and restore the managed plugin command too, or render the verified native path. Test the emitted command through rollback, including the analogous Antigravity lookup. Live observation here was Codex.

### B6. Native update help breaks two exact-SHA gates (032-346, D15)

`rust/crates/squeal-cli/src/help/runtime.txt:4` changes shared usage. `rust/crates/squeal-cli/tests/status_at/mod.rs:129` (`status_at::usage_and_clean_head`, `status --at` without value) compares full TS stderr. Linux jobs 155969496014 and 155969495759 each reported 239 passed, 1 failed. `test/contracts/cli/cli.parity.test.ts:70` failed `cli/help` in job 155969495659, 314 passed, 1 failed. Pin the approved native stanza independently in both consumers, as in `tests/remote/pools/help.rs`. Keep exit, streams and all other bytes checked. Do not mask arbitrary help drift.

### B7. New WAL test fails on macOS (032-346)

`stop.rs:194-200`, job 155969496105: 54 passed, 1 failed. `update::stop::tests::refuses_busy_wal_then_truncates_without_losing_committed_rows` fails on the post-rollback `checkpoint(...).unwrap()`: `CannotOpen`, extended 1550 (`SQLITE_CANTOPEN_SYMLINK`), `/var/folders/.../store.sqlite`. The fixture passes a noncanonical temp path to the no-follow open. The first generic error assertion need not even test busy WAL there. Canonicalize the fixture directory before both opens, assert the busy reason and keep production no-follow checks.

## Should-fix

- **Plausible, not reproduced.** `install.sh:898-908,1222-1223` scans before the checkpoints and closes each handle before publication. A restart during that interval could escape the scan. Carry exclusion through commit, as with Rust `stop.rs:56-63`, and test a coordinated restart. Separate from the observed B12 omission.
- **Proven documentation gap, not a frozen TS change request.** `reference/commands.json:726` describes the TS `update` with no flags. Before exposing the native command, document native scope, `--check` versus verification, confirmation, source selection and TS backup prerequisite separately. Do not imply those flags exist in stable TS.

## Nit

- **Proven terminology mismatch.** `tasks/wave-11c.md` calls the failure metadata `failures:<wt>`. `rust/crates/squeal-daemon/src/results/metadata.rs:81-103` reads `failure-keys:<wt>` and `failure-producers:<wt>` (1,024 retained), plus `failed-run-remotes` in the bridge. Correct the brief, not the frozen store. Retained entries must agree; missing evicted entries are not refreshed.

## What fits

- `journal/mod.rs:83-100` registers and adopts in the same main-writer transaction before the engine seed. `results/legacy.rs` skips adoption on **either** an existing stamp (even damaged) **or** any local canonical witness (even orphaned). A peer's witness is not local. This does not distinguish simultaneous removal of every marker from a TS-only store. No broader guarantee inferred.
- The union of states and keyed results requires a file check, current nonpending known outcomes, one consistent producer/run/revision/commit/dirty/time, run selection and time window. Own and inherited provenance are checked differently. The mutation matrix rejected missing rows, split runs, unknown/stale/pending states, mismatched origin, location, summary, errors, failure references and missing run. Valid inheritance kept the producer revision. Existing warm tests passed. Corrupt file text can skip that file; SQLite job errors propagate.
- Live pass/fail counters stayed `x/x` across first registration with the failure summary intact. Editing just the pass gave `xx/x`. The matched-version live TS to native to TS path kept `x` at both waits. The linked worktree, non-TTY, piped yes, TTY decline/accept, explicit confirmation, read-only census, busy WAL on Linux, ordinary descriptor/archive mismatch and native-only rollback tests passed. These do not cover the seams above.
- Rust checks the closed inventory. Both paths check archive size/digests and restrict tar types and paths before drain. Default prerelease GitHub selection uses the explicit beta tag, not latest or marketplace. Stable `install.sh:49` and `package.json` remain 0.1.812. No changes to existing install tests, `plugins/*/dist`, `rust/Cargo.lock`, SQLite v1, key format or runner-host protocol. `rust/Cargo.toml:15` denies unsafe code. No `openssl-sys`, `native-tls`, `aws-lc-rs`, `tokio`, `reqwest` or `hyper` in the CLI tree.

## Inputs for the fix wave

Keep registration ordered as above. The five-second writer wait and two retries are not a hard in-job SQL budget. Large-tier time and memory are **unverified**; measure before claiming a bound. For cutover, resolve the pinned target and ownership, confirm the census, finish bundle and runtime verification and stage changes before any stop. Revalidate identities, drain worktrees before their store, checkpoint with `TRUNCATE`, then publish with exclusion and shared undo records. Rust uses a 60-second stop deadline; shell uses 15 seconds per group. Preserve bounded failure without publication. Repeat both Node paths with real installed harness entries, cross-tool rollback and active-writer negative cases. Require green exact-SHA Rust, parity, bundles, private material and CI on the replacement candidate.
