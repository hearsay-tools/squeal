# Beta.3 integrated fixes, round 5

**FAIL `d059610038aef17560521a6b0939c76d6387b058`** against `77bd64e5b67bab819935230a275f682a2a9d89f1`. One proven blocker (B5), sent to @4533 on confirmation. Two carried should-fix notes, no nits. R4's daemon split and all its SSH examples pass. The new key delimiter loses real hosts that R4 counted.

## Verification on the clean candidate

- `export GIT_NO_REPLACE_OBJECTS=1; git rev-parse HEAD origin/main origin/cand/032-beta3-fixes-r5` returned candidate, base, candidate. `git merge-base HEAD origin/main` returned the base. `git diff --shortstat origin/main..HEAD`: 32 files, +2151/-132. Bounded by `git show 3e1a227ba0013cc8dad88d83a63862832d0a9f0b:docs/specifications/032-rust-core/reviews/beta-3-fixes-r4.md` and `git diff 72b0e79ac3..HEAD`: `921f2f0588` and `d059610038`, four `squeal-ps` files, +129/-48. `git diff --check` over both ranges: no output.
- `node -p 'require("./package.json").version'`: `0.1.812`. `sed -n 49p install.sh`: `SQUEAL_VERSION=0.1.812`. `sh -n install.sh` and `git diff --exit-code 72b0e79ac3..HEAD -- package.json install.sh`: exit 0. Only the native prerelease defaults in `install.sh` and `squeal-cli/src/update/release.rs` target beta.3, not the stable pins.
- Node 26.13.0, pnpm 12.15.0. `pnpm install --frozen-lockfile`: `resolved 325, reused 325, downloaded 0, added 325`. `pnpm run lint`: `Checked 5534 files`, 3 warnings, 2 infos, exit 0. `pnpm run typecheck` and `pnpm run build`: exit 0. `git status --short`: empty.
- `squeal status --wait 60000 $(git diff --name-only origin/main..HEAD)`: exit 3, `Revision: 0`, `no daemon is running`. Affected results **unverified**. `pnpm exec vitest run test/cli/install-sh-rust.test.ts -t 'Codex|Antigravity'`, then with `PATH=$HOME/.nvm/versions/node/v22.19.0/bin:$PATH`: each `1 passed (1)`, `6 passed | 82 skipped (88)`. No local full suite.
- `git archive --format=tar.gz HEAD rust test/contracts/ps-model test/contracts/ps-snapshot test/contracts/ps-source test/contracts/store/schema.sql package.json`, `boat run --no-env --push` with Rust 1.100.1. In `rust/`, `cargo fmt --check` and `cargo clippy --locked -p squeal-ps --all-targets -- -D warnings`: exit 0. `cargo test --locked -p squeal-ps --test native --test model --test snapshot --test golden`: native 10, model 2, snapshot 3, golden 5 passed, 0 failed.
- Separate throwaway crate on the same boat, archived path dependencies, copied lockfile and `tests/common` fixtures: `cargo run -q` exited 0. Used `discover` and `take_snapshot` with injected Darwin `ps` and `lsof`, not a live Mac. Compared both commits' `darwin_ssh` and `after_path_option` directly with `rustc +1.100.1 --edition 2024` on the same flattened strings. Results below.
- `gh run list -c d059610038aef17560521a6b0939c76d6387b058` and `gh run view 50645042759 --json jobs,headSha`: attempt 1, exact SHA. Private material `50645042711` and Rust release bundles `50645042746` passed. CI `50645042751`, Rust parity `50645042736` and Rust `50645042759` in progress. Cargo macOS 26 `156273622641`, Linux ARM64 `156273622960` and x64 `156273623076` pending at inspection. No wait for CI.
- Process 6c **unverified**: no paired result or owner recorded here for beta.2 `bfbd26bc64c7291da2e3dd1b5cb862b1e363c81e` vs this SHA, `@lists` and `@hooks` carried from R4. No store or hook change since R4.

## Blocker

### B5. Proven regression: a multiplexed static SSH host disappears with a spaced identity path

`rust/crates/squeal-ps/src/model/process_hosts.rs:125-148,173-194`. For `-i`, the only accepted delimiter is now `-o IdentitiesOnly=yes`. The static SSH provider does not add that option. With `providerConfig.args` set to `["-i", "/tmp/my key"]`, the fallback consumes `/tmp/my`, treats `key` as the destination and rejects the remaining command. Both runner hosts disappear and so does their memory. This breaks 021 D17 (runner hosts under their daemon with the target) and 032 D15 (machine output and correctness).

This is a supported launch. `reference/pools.json:133-135` documents the array. Under `rust/crates/squeal-remote/src/`, `settings/providers/mod.rs:72-76,90-104` accepts it and `providers/ssh.rs:21-27` preserves the key as one argument. With a short temp directory, `machine_share/owner.rs:153-163` appends the three pairs from `ssh/mod.rs:72-82`. `daemon_lane/host.rs:78` passes that target into the launch. `connect/mod.rs:174-183` and `ssh/mod.rs:31-35,104-111` put the destination and one remote command last.

Reproduce in `tests/native/hosts.rs` with a serving 1,024 KiB parent and two 512 KiB children. Use `ssh -T -o BatchMode=yes` then the middle below, then one each of `exec N` and `if command -v nice >/dev/null 2>&1; then exec nice -n 7 N --nice 7; else exec N --nice 7; fi`. Flatten as Darwin does. `N` is `node --disable-warning=ExperimentalWarning cli.mjs runner-host /work/root --runner jest --tree`. `M` is `-o ControlMaster=auto -o ControlPath=/tmp/squeal-ssh-0123456789abcdef -o ControlPersist=600`.

| Middle | R5 snapshot hosts | Total bytes |
| --- | --- | ---: |
| `-i /tmp/my_key M dev@box` | two `jest`, `dev@box` | 2097152 |
| `-i /tmp/my key M dev@box` | none | 1048576 |
| `-i /tmp/my key -o IdentitiesOnly=yes M dev@box` | two `jest`, `dev@box` | 2097152 |

Each visible host carried 524288 bytes. The middle row should match the other two. The direct parser comparison on that row returned `Some(("jest", "dev@box"))` twice on `72b0e79ac3`, `None` twice on `d059610038`.

**Bounded fix:** recognize the complete generated multiplexing suffix after a spaced `-i` value as well as `-o IdentitiesOnly=yes`. Do not accept an isolated `-o ControlMaster=auto` or `-p 123` inside remote text. Add the three rows above with both host commands, PID, runner, destination and per-host and total RSS assertions. Keep the existing echo negatives.

## What fits

- **B3/B2 closed.** `discover_native.rs:115-145` gives a real absolute executable priority over a descriptor-only prefix and keeps the first tie. The native test crosses 12 executable spellings with four foreground operands with and without a wait, both child roles and wrapper negatives. Linux still considers only argv index 1. Split Linux SSH commands, wrong clones, missing proof and unlocked relative roots remain rejected.
- Independent result: `64 verified role/operand/lock snapshots, stale neighbor only`. Held the clone lifetime lock, bound the 24-hex staging listener, published it by rename and dropped a neighboring listener. Crossed `My daemon bundle`, `My --serve-live bundle`, `My --serve-live-inherited bundle` and `Native - Home` with `.`, `my repo`, `my daemon repo` and an absolute spaced root, with and without `--await-lock 123`, before and after unlink. All kept the full script, PID 42, `serving` and `0.2.0-beta.3`. No daemon flags before unlink, only `install-gone` after. Only the dropped neighbor was `stale-socket`.
- **R4 B5 examples closed.** With `-o IdentitiesOnly=yes`, `my key`, `/tmp/Native - Home/id_rsa`, `/tmp/my exec key` and `/tmp/my if key` each gave both `jest` hosts at `dev@box`, 524288 bytes each, total 2097152. Full Proxmox prefix with `UserKnownHostsFile=my exec hosts` and the `exec` key gave both at `dev@10.0.0.2`. The plain `echo`, `echo -n hello`, `echo -p 123 hello`, `echo -o ControlMaster=auto hello` and `-F config` port negatives each gave no hosts and 1048576 bytes.

## Should-fix, nits and next review

Carry two proven non-blocking notes from R4: S1, `model/discover_files.rs:80-84,104-115` accepts regular files as sockets. Check the nested entry's socket type. S2, `snapshot/flags_files.rs:57-69` calls a clone key a worktree. Use neutral socket-key wording. No nits.

Apply `docs/process.md` step 6's repair budget across rounds before another change to this mechanism. Keep the two-second sample, no socket requests, Linux argv boundaries and stale-neighbor control. Recheck the static and provider SSH cases through snapshots, not the parser alone. Require independent PASS and all five exact-SHA workflows before landing.
