# Beta.3 integrated fixes, round 1

**FAIL `01e38fdb70556128e98f1cf7109715eef921baa6`** against `77bd64e5b67bab819935230a275f682a2a9d89f1`. Six proven blockers, one non-blocking should-fix, no nits. All blockers sent to the coordinator on confirmation. No product edits.

## Verification on the clean candidate

- `export GIT_NO_REPLACE_OBJECTS=1; git rev-parse HEAD origin/main origin/cand/032-beta3-fixes` returned the candidate, base and candidate above. `git diff --shortstat origin/main..HEAD`: 27 files, 1,154 insertions, 120 deletions. `git diff --check origin/main..HEAD` and `git status --short`: empty.
- Node 26.13.0: `pnpm install --frozen-lockfile` reported `resolved 325, reused 325, downloaded 0, added 325`, pnpm 12.15.0. `sh -n install.sh` exited 0. `pnpm run lint` exited 0, `Checked 5528 files`, 3 warnings and 2 infos outside this diff. `pnpm run typecheck` and `pnpm run build` exited 0. `git status --short` stayed empty.
- `squeal status --wait 60000 $(git diff --name-only origin/main..HEAD)` exited 3: `Revision: 0`, `no daemon is running`. Affected verdicts **unverified**. Ran `pnpm exec vitest run test/cli/install-sh-rust.test.ts -t 'Codex|Antigravity.s PreToolUse|defaults --prerelease'` directly, then with `PATH=$HOME/.nvm/versions/node/v22.19.0/bin:$PATH`. Each: `1 passed (1)`, `6 passed | 80 skipped (86)`. No local full suite.
- `gh run list --commit 01e38fdb70556128e98f1cf7109715eef921baa6` and `gh run view 50637971449 --json jobs`: Private material `50637971439` and Rust release bundles `50637971497` passed. Rust parity `50637971565` passed. Rust `50637971449` attempt 1 failed on macOS (B6), Linux x64 and ARM64 passed. CI `50637971380` pending. `gh api repos/hearsay-tools/squeal/actions/jobs/156251410613/logs` showed `ok` for all three `writer::database::aged` cases, both `ps::native` CLI tests, the four native process fixtures, Darwin operand splitting and both prerelease fetch/pin tests. B2 and B5 follow from the source's exact input transformation, not a local Mac run.
- `gh run download 50637971497 -n squeal-linux-x64` supplied artifact `17370189252`. Its descriptor named this SHA. `sha256sum` matched the archive (`acd4dd6bad2bec64f880a18857b6840e63e28146d8094aa618994d50af913c83`) and binary (`04d97b8a804da89abcf9e0c5e1964632653ed8285961f0d9a9c48ab7352a0292`). `bin/squeal --version` printed `0.1.812`. This is the candidate build, not a published beta.3. All fixture probes used throwaway homes and private XDG runtime directories.
- Process 6c **unverified**: no paired job, owner or result recorded in the supplied notes for this SHA. Comparison inputs: beta.2 tag `bfbd26bc64c7291da2e3dd1b5cb862b1e363c81e` vs the candidate above, `@lists` (store-7g, store-7g-wt3, store-7g-upgrade) for aged stores and `@hooks` (ref, wt-3, stress) for adapters. Coordinator to track on boat.dev, not a timing gate.

## Blockers

### B1. Proven: a shell beta.2 Codex install cannot upgrade

`install.sh:1753-1758`. The new check allows an owned declaration only for Claude. The **previous shipping installer** replaced Codex declarations with commands pointing to `hooks/codex`, so even its verified, unmodified file cannot contain `/dist/session-start.mjs`.

Reproduced with the `test/cli/install-sh-rust.test.ts` fixture and local `pack(release, release)` bundles. Copy the TS launcher to the fixture bin and `plugins/codex/{hooks/hooks.json,dist/*}` to the `hearsay/squeal/1.0.4` cache. Extract `git show squeal--v0.2.0-beta.2:install.sh` and run it with `--prerelease --yes --codex` against beta.2. Use the same home and flags with the candidate against beta.3. First: `Installed native Squeal 0.2.0-beta.2`. Second: exit 1, `unrecognized Squeal plugin hooks: .../hooks/hooks.json`. `current` still points at `versions/0.2.0-beta.2`. The new upgrade test starts with beta.3, after the declaration format changed.

Fix: for the exact prior owned wrapper, verify the installed fingerprint and saved TS original before stopping writers. Restore those trusted bytes in the same transaction, retire the obsolete declaration ownership and manage the verified adapters. Never rewrite a normal TS declaration or adopt an edited file. Test beta.2 shell state to beta.3, re-install, then rollback including bytes and modes.

### B2. Proven: spaces in the Darwin executable path hide the daemon and expose its live socket to `rm`

`rust/crates/squeal-ps/src/model/discover_native.rs:16-28`. `darwin.rs:124-126` splits the entire command at spaces. A valid installation under `/tmp/Native Home` gives `[/tmp/Native, Home/versions/0.2.0-beta.3/bin/squeal, --serve-live-inherited, /repo/.git]`. Neither of the first two fields passes the guard. Joining only the operand never runs. With no holder, Darwin's `unix_listeners()` returns `None` (`darwin.rs:265`), so `snapshot/flags_files.rs:53-74` reports the live socket as `stale-socket` with a removal command. The new unit case splits only the repository path. This violates the live-socket requirement and 014 D7.

Fix: reconstruct and validate the **whole executable prefix** as well as the absolute operand around the exact Darwin role token. Keep Linux argv boundaries and reject wrapper lookalikes. Use an injected Darwin table with both paths spaced, both child roles, lifetime descriptor and socket. Assert one serving PID, correct version and no live file flag.

### B3. Proven: the expanded socket scan mistakes other real native owners for stale sockets

`rust/crates/squeal-ps/src/model/discover_files.rs:96-100`, `model/discover_native.rs:20-25`, `snapshot/shape_of.rs:198-203`. The new directory scan and repo filter include clone sockets whose actual owners the parser discards. `reference/commands.json:628` promises every daemon. `squeal-cli/src/daemon/mod.rs:69-75` serves in the foreground and `squeal-daemon/src/launch/mod.rs:206-207` launches the current executable, not necessarily a file named `squeal`.

Linux x64 artifact above, fresh `git init`, `squeal.config.json` with one node:test project, absolute `XDG_RUNTIME_DIR` mode 0700. From the repo, run each owner separately, wait for the nested socket, then `PATH=/nonexistent "$bin" ps --json --repo` to model a host without `ss`. Check the child is still alive after the sample.

| Owner | Exit | Daemons | Files |
| --- | ---: | ---: | --- |
| `bin/squeal daemon "$repo"` | 1 | 0 | `stale-socket`, `rm` the live socket |
| `bin/squeal --serve-live "$repo/.git"` | 0 | 1 serving | empty |
| `bin/squeal-beta --serve-live-inherited "$repo/.git"` | 1 | 0 | same false removal command |
| `bin/squeal --serve-live-inherited "$repo/.git"` | 0 | 1 serving | empty |

`bin/squeal-beta` was a byte copy. For both inherited rows pass an exclusive flock on `.git/squeal/daemon-lifetime.lock` as stdin, then close the parent's copy. With `ss`, the foreground case still lists zero daemons, exit 0. The false removal advice is new for the nested XDG socket.

Fix: handle the foreground grammar (including `--await-lock` and linked roots) and verify renamed native children via positive lifetime evidence plus exact role and operand. Do not blanket-accept other executable names. Test absent listener tools, a live holder and a genuinely stale neighbor. Uncertain ownership must not turn into destructive advice.

### B4. Proven: `worktreeId` is a clone hash that identifies no worktree

`rust/crates/squeal-ps/src/model/discover_native.rs:56-57` through `snapshot/shape_daemons.rs:128,156`. The socket id is copied straight to JSON `worktreeId`, the text `WORKTREE` column and remote machine attribution. The field is a `WorktreeId | null` (014 D2/D8, `src/core/ps/model.ts:69-70`, `shape.ts:59`), not an arbitrary identifier. Spec 032 D15 preserves that meaning. `model/work.rs:269` itself correctly refuses to read a worktree by the clone key.

With the artifact serving `--serve-live "$repo/.git"`, run `start` in the repo then `ps --repo --json`. The only `store.sqlite` worktrees row had id `3fcb9645da43e932` (root hash). The daemon with that `root` reported `worktreeId: 51e49b338d61dce2`, the hash of `root/.git`. `squeal-cli/tests/ps/native.rs:141` asserts the wrong identity.

Fix: separate the internal socket key from the public worktree field. If no single worktree is attributable, emit `null` and a clone-specific unknown reason, not a guessed worktree. Keep the clone key for socket association and `--repo`. Test single and multiple worktrees, text and JSON, without borrowing TS work or changing the legacy shape.

### B5. Proven: Darwin drops native SSH runner hosts

`rust/crates/squeal-ps/src/model/process_hosts.rs:48-55,84-104`. Spec 021 D17: “`squeal ps` lists runner hosts under their daemon, local or remote with the target.” The new native path runs on Darwin without marks, but its SSH branch assumes Linux argument boundaries.

`rust/crates/squeal-remote/src/connect/paths.rs:59-69` and `ssh/mod.rs:31-35` produce e.g. `ssh -T -o BatchMode=yes test-host exec node --disable-warning=ExperimentalWarning cli.mjs runner-host /work --runner jest --tree`. After `darwin.rs:126` the local branch excludes `ssh` and `args.last()` is `--tree`. No space-split token can contain `" runner-host "`. The entire host row and its memory are lost. The fixture in `squeal-ps/tests/native.rs` supplies one intact remote command on Linux.

Fix: recognize the actual flattened native SSH launch forms on Darwin, including the `nice` form. Recover target and runner only with evidence. Exercise the injected Darwin source with both forms and an unrelated SSH child. Leave Linux and legacy token semantics alone.

### B6. Proven: the real macOS clone-server test returned `unknown` for a serving owner

Rust run `50637971449` attempt 1, job `156251410924` (`gh api repos/hearsay-tools/squeal/actions/jobs/156251410924/logs`): `ps::native::native_clone_servers` failed in `rust/crates/squeal-cli/tests/ps/native.rs:102`: `left: String("unknown")`, `right: "serving"`. This fixture has no space in the executable prefix. This is separate from B2. The CLI test binary reported 267 passed, 2 failed. The other failure was outside the diff (`tests/daemon/sessions.rs:106`, `codex/a/post-tool-use`, `hook unavailable`); its cause is unverified.

`rust/crates/squeal-ps/src/model/work.rs:118-125` maps missing lifetime proof to `unknown`. `src/darwin.rs:240-255` requires an `lsof` name ending with `/squeal-<clone>.sock`. But `squeal-daemon/src/socket/owner.rs:48-62` binds a random 24-hex staging name and only then renames it. I confirmed the distinction on Linux: `/proc/net/unix` showed `.../run/squeal/54def9fdfb746934e44dc738` while the directory contained `squeal-51e49b338d61dce2.sock`. The failed job did not capture Darwin's `lsof` output. The precise failing probe is **unverified**, not the failed test.

Fix: inspect the Darwin descriptor evidence for both roles. Do not rely on the kernel reporting a renamed pathname. Require positive lifetime proof, or correlate the exact lifetime descriptor, bound endpoint (including staging form) and published socket in the same runtime directory. Preserve unknown for genuinely unreadable evidence. Require the real macOS case to pass without weakening its assertion.

## Should-fix

**S1, proven, non-blocking.** `rust/crates/squeal-ps/src/model/discover_files.rs:81-84,96-119` extends the existing filename-only scan to the nested native directory. An ordinary file named `squeal-<clone>.sock` there produced exit 1 and a `stale-socket` removal command in the Linux artifact. 014 D7 describes a filename rule, so this is not a blocker. Consider checking `symlink_metadata` and socket type before recommending removal in the new directory. Use a dropped Unix listener rather than a regular placeholder for a stale-socket fixture.

## What fits and repair inputs

- `git show 7fe7a4014d -- src` and `git show 63fea5a7c3 -- src` match the two retired SQL strings. The comparison includes kind, object type, name, table and exact SQL only on live stores. The artifact opened both objects together and preserved a sentinel `loaded_modules` row and the index SQL across start and shutdown. An extra index on `loaded_modules` and a whitespace change to `states_by_blob ON states ( blob )` separately exited 1 naming the right database and `incompatible scratch schema, version or pragmas`. No D3 schema or key change needed.
- Checked all ten trailers and shared body hashes at `4fa5c3c0c0`, `45c0b3744c` and HEAD. With the 1.0.0 bytes, two consecutive beta.3 shell installs each left the declaration equal and produced ten forwarders. `--rollback --yes` restored 11/11 byte strings. Current adapters, changed-body refusal, Antigravity matcher and pinned fallback passed the targeted cases. Both default pins are beta.3. `package.json:3` and `install.sh:49` remain `0.1.812`.
- Keep the 2 s sampling window, no socket requests, Linux descriptor proof, legacy mark handling, TS goldens and the stale neighbor control. Repair B1 separately from the native parser/identity/attribution work. Re-review these proofs plus the delta on the repaired SHA. Pending checks are not reasons for FAIL.
