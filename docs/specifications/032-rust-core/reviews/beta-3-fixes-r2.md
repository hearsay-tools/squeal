# Beta.3 integrated fixes, round 2

**FAIL `73f4576ccbaeee3da9866fc75bceb26d7afcccf9`** against `77bd64e5b67bab819935230a275f682a2a9d89f1`. Three proven blockers (B2, B3, B5), two non-blocking should-fixes (one carried), no nits. Each blocker went to the coordinator on confirmation. This re-review covers `git show 3d2bfaf06f:docs/specifications/032-rust-core/reviews/beta-3-fixes-r1.md` and the three changes since `01e38fdb70`: `743cd5b112`, `e708c999ab`, `73f4576ccb`.

## Verification on the clean candidate

- `export GIT_NO_REPLACE_OBJECTS=1; git rev-parse HEAD origin/main origin/cand/032-beta3-fixes-r2` returned candidate, base, candidate. `git diff --shortstat origin/main..HEAD`: 32 files, 1,943 insertions, 132 deletions. `git diff --check origin/main..HEAD`, `git diff --check 01e38fdb70..HEAD` and `git status --short`: empty.
- Node 26.13.0, pnpm 12.15.0. `pnpm install --frozen-lockfile`: `resolved 325, reused 325, downloaded 0, added 325`. `sh -n install.sh` exited 0. `pnpm run lint`: `Checked 5528 files`, 3 warnings, 2 infos, exit 0. `pnpm run typecheck` and `pnpm run build`: exit 0, tree still clean.
- `squeal status --wait 60000 $(git diff --name-only origin/main..HEAD)`: exit 3, `Revision: 0`, `no daemon is running`. Affected verdicts **unverified**. Ran `pnpm exec vitest run test/cli/install-sh-rust.test.ts -t 'Codex'` directly, then with `PATH=$HOME/.nvm/versions/node/v22.19.0/bin:$PATH`. Each: `1 passed (1)`, `5 passed | 83 skipped (88)`. No local full suite.
- `gh run list -c 73f4576ccbaeee3da9866fc75bceb26d7afcccf9`, `gh run view 50640315378 --json jobs` and `gh api --allow-escape-sequences repos/hearsay-tools/squeal/actions/jobs/<id>/logs`: Private material `50640315349`, Rust release bundles `50640315251` and Rust parity `50640315262` passed. Rust `50640315378` Linux x64 `156258809646` and ARM64 `156258809557` passed. Both logs show `ok` for all three native CLI tests, all four aged-store tests, the staged listener, spaced paths, SSH hosts and wrapper rejection. Attempt 1 passed on all three platforms. macOS `156258809311` also reports `test ps::native::native_clone_servers ... ok`, `test ps::native::foreground_clone_server_without_listener_table ... ok` and `ok` for the staged listener, spaced paths, SSH hosts, wrapper rejection and all four aged-store tests. Node CI `50640315252` still in progress at review.
- `gh run download 50640315251 -n squeal-linux-x64` supplied artifact `17372047159`. Descriptor commit matched HEAD. `sha256sum` matched archive `e463b40208ef21de444e36224e86b739178568ee06ef6643339a33304d92ebc9` and binary `14549aecb24c3ed99ccfb908ff8e4d9737c70cf60e6c4d8c76a03e0f86f0d62f`. `bin/squeal --version` printed `0.1.812`. The beta.3 paths below test discovery, not a published release.
- Standalone Rust probes: piped the candidate's `model/discover_native.rs:17-84` (with `use std::path::Path` and the two `PsPlatform` variants) and separately `model/process_hosts.rs:115-167` into `rustc --edition 2024` from `rust/`, each with the inputs below. Passed Linux argv unchanged and Darwin `argv.join(" ").split(' ')` as in `darwin.rs:127-129`. These are exact parser results, not claims of a local macOS run.
- Process 6c **unverified**: no paired job, owner or score found in the supplied notes for this SHA. Inputs: beta.2 `bfbd26bc64c7291da2e3dd1b5cb862b1e363c81e` vs this candidate, `@lists` (store-7g, store-7g-wt3, store-7g-upgrade) and `@hooks` (ref, wt-3, stress). Coordinator to track on boat.dev. Timing does not determine the verdict.

## Blockers

### B2. Proven: a spaced Darwin executable still disappears when a word looks like syntax

`rust/crates/squeal-ps/src/model/discover_native.rs:28-33,65-76`. Feed `command()` the flattened `<home>/versions/0.2.0-beta.3/bin/squeal --serve-live-inherited /tmp/My Repo/.git`. Results were the same for `--serve-live` and for `daemon /tmp/My Repo`:

| Home | Linux | Darwin |
| --- | --- | --- |
| `/tmp/Native Home` | accepted | correct executable and path |
| `/tmp/Native - Home` | accepted | `None` |
| `/tmp/My daemon bundle` | accepted | `None` |

These are valid installer paths. The first failing case treats `-` as a shell option. The second takes the first `daemon` as the role. Both return before the descriptor check. With no other owner, `model/discover_files.rs:119-144` cannot match the socket. Darwin has no listener table. `snapshot/flags_files.rs:53-74` then gives `stale-socket` and `rm` for a serving socket, contrary to 014 D7/D10.

Fix: validate complete candidate executable/role splits against the executable and lifetime evidence, not punctuation in a path component. Keep Linux argv boundaries and the absolute-script and shell wrapper negatives. Add both prefixes to `darwin_spaced_paths_keep_the_live_clone_socket` with both paths spaced and check version, serving PID and no file flag.

### B3. Proven: a relative executable bypasses positive lifetime evidence on Darwin

`rust/crates/squeal-ps/src/model/discover_native.rs:68,116-126`. A foreground launch from `./bin/squeal daemon /tmp/My Repo` is legal (`squeal-cli/src/daemon/mod.rs:44-75`). So is a renamed `bin/squeal-beta --serve-live-inherited /tmp/My Repo/.git` with the locked descriptor on stdin. The parser returned `None` for both Darwin rows, even before `holds_lifetime` could run. It accepted the absolute `/tmp/bin/squeal-beta` control and both Linux arrays. Only literal `squeal` is allowed as a non-absolute Darwin prefix. This is independent of spaces in the executable. Same false removal path as B2. A relative **operand** has a descriptor fallback, but this rejection is on the executable.

Fix in the same parser repair: let a single relative executable reach positive lifetime verification without resolving it against the observer's cwd. Keep rejecting unproved renamed owners, including `/bin/other-squeal`. Add both relative forms to the injected Darwin snapshot with lock proof and no listener table.

### B5. Proven: a supported SSH option containing spaces drops both host forms

`rust/crates/squeal-ps/src/model/process_hosts.rs:125-142`. Spec 021 D17: “`squeal ps` lists runner hosts under their daemon, local or remote with the target.” `squeal-remote/tests/remote/providers_core/machines.rs:58,65` uses `["-i", "my key"]`. `tests/remote/agent37/lifecycle.rs:44` also expects `-i my key -o IdentitiesOnly=yes`.

Use `ssh -T -o BatchMode=yes -i my key -o IdentitiesOnly=yes dev@box` followed by `exec N` or `if command -v nice >/dev/null 2>&1; then exec nice -n 7 N --nice 7; else exec N --nice 7; fi`, where `N` is `node --disable-warning=ExperimentalWarning cli.mjs runner-host /work/root --runner jest --tree`. `darwin_ssh()` returned `None` for both. With the single option `-i mykey` it returned `Some(("jest", "dev@box"))` for both. The parser consumes only `my`, assigns `key` as the target and rejects the remaining command. The host row and its memory are lost (`snapshot/shape_daemons.rs:88-110,161-176`).

Fix: preserve SSH argv boundaries where available or recognize the provider option values across flattened words with a validated destination and host command. Do not search arbitrary `echo exec` text. Add these option forms to `tests/native/hosts.rs` with the existing target, runner, memory and non-host assertions.

## What fits

- **B1 closed.** Used `git show squeal--v0.2.0-beta.2:install.sh`, not only the reconstructed fixture. In a disposable home with a TS launcher, the `1.0.4` cache and local `scripts/package-rust-bundle.ts` echo bundles, ran the tagged shell with `--prerelease --yes --codex`, then HEAD twice with the same flags. Both beta.3 runs restored exact manifest bytes and mode `0640`, removed the path from both `previous.json` and `installed`, and executed all 10 adapters with output `hook codex <event>`. `--rollback --yes`: 12/12 byte strings and modes restored including the launcher. In a second upgrade made `dist` read-only. The first adapter write failed with `EACCES` after the manifest replacement. All 15 snapshots (12 files, both ownership records and `current` target) matched beta.2. `install.sh:1753-1769` uses the normal `replace` undo list. The edited manifest and edited adapter tests checked the writer remained alive on refusal.
- **B3 Linux controls pass. B4 closed.** Used the exact Linux artifact in three disposable clones under `Native - Home`, private XDG runtime. Launched `daemon <absolute-root> --await-lock 456`, `daemon .`, and `squeal-beta --serve-live-inherited <common>` with exclusive lifetime flock handed over on stdin. With `PATH=/nonexistent`, `ps --json` returned three live PIDs, each `serving`, `worktreeId: null`, version `0.2.0-beta.3`. Only the deliberately dropped neighboring listener was `stale-socket` (exit 1). `ps --json --repo` from a linked worktree and the renamed owner's repo each exited 0, one daemon, no files, reason `a native clone daemon can serve multiple worktrees`. The first store held two distinct worktree IDs. `clone_id` now feeds socket matching, not the daemon’s JSON, text or remote worktree attribution. The CLI test keeps the text assertion and checks the clone prefix is absent.
- **B6 closed.** `darwin_lifetime.rs:25-74` matches canonical lock aliases, correlates a typed Unix descriptor including the 24-hex staging name with a published sibling socket and probes the lock nonblockingly. `squeal-cli/tests/ps/native.rs:99-103,125-168` still requires both state and phase `serving`, checks both PIDs and keeps the stale neighbor. The test now uses a spaced home and a renamed inherited owner.
- **Legacy columns closed.** `git show f40190253b^:src/core/store/columns.ts` names `checks.runner` and `f40190253b` names `results.runner`. Those successive v1 migrations can coexist. `writer/database.rs:42-87` normalizes exactly one occurrence per named live Main table, at the respective `first_seen_at` and `last_used_at` positions. No alteration to the disk schema or scratch fingerprint. Loaded D5 `store.sqlite` with WAL and both `ALTER TABLE ... ADD COLUMN runner TEXT` statements in the first disposable clone. The candidate's `run --fast` on one node:test file and `start` in its linked worktree exited 0. A read-only join on `checks.id = results.check_id` returned `('r2 case', 'pass', NULL, NULL)` and `('', 'pass', NULL, NULL)`. `tests/writer/aged.rs:33-59,132-168` exercises real inventory and result writes, readback and wrong-kind/type/scratch rejection.

## Should-fix and nits

**S1, proven, non-blocking, carried from R1.** `squeal-ps/src/model/discover_files.rs:80-84,104-115` still takes any matching filename without checking socket type. I ran `ps --repo --json` without `ss` in a fresh repo. A dropped Unix listener with the correct clone key and then a regular file in its place each gave exit 1, `stale-socket` and `rm`. An unrelated key was excluded both times. Consider `symlink_metadata` and a Unix socket check for the nested directory.

**S2, proven, non-blocking.** In that same probe, `snapshot/flags_files.rs:57-69` still describes a native socket key as `worktree <hash>` in the reason. This is not a leaked `worktreeId` field. Use neutral socket-key wording for clone files without changing the legacy reason.

No nits.

## Next review

Keep the two-second sample, no socket requests, Linux strict argv and lock evidence, legacy marks and stale-neighbor control. Re-run the failing Darwin cases above through the snapshot, not only the parsers. Require exact-SHA macOS CLI evidence on the repaired candidate. No installer or schema rewrite is indicated by these findings.
