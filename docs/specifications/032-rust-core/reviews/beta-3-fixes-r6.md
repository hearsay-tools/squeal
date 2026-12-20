# Beta.3 integrated fixes, round 6

**FAIL `b6fcf2ec306b2772272453d1971255ee4d80be1b`** against `77bd64e5b67bab819935230a275f682a2a9d89f1`. One proven blocker (B5), two carried should-fix notes, no nits. R5's missing hosts are back. The new delimiter also accepts a non-final sequence in remote `echo` text. Reported to @4533 on confirmation.

## Verification on the clean candidate

- `export GIT_NO_REPLACE_OBJECTS=1; git rev-parse HEAD origin/main origin/cand/032-beta3-fixes-r6` returned candidate, base, candidate. `git merge-base HEAD origin/main` returned the base. `git diff --shortstat origin/main..HEAD`: 32 files, +2235/-132. Reviewed against `git show 2eee69bc753d21b22a97e4d026f7158f5c841cee:docs/specifications/032-rust-core/reviews/beta-3-fixes-r5.md`. `git rev-parse HEAD^`: `d059610038aef17560521a6b0939c76d6387b058`. `git diff d059610038..HEAD`: only `squeal-ps/src/model/process_hosts.rs` and `squeal-ps/tests/native/hosts.rs`, +89/-5. Both ranges clean under `git diff --check`.
- `node -p 'require("./package.json").version'`: `0.1.812`. `sed -n 49p install.sh`: `SQUEAL_VERSION=0.1.812`. `sh -n install.sh` and `git diff --exit-code d059610038..HEAD -- package.json install.sh`: exit 0. Native prerelease defaults at `install.sh:1856` and `squeal-cli/src/update/release.rs:4` are `0.2.0-beta.3`.
- Node 26.13.0: `pnpm install --frozen-lockfile`: `Done in 154ms using pnpm v12.15.0`. `pnpm run lint`: `Checked 5528 files`, 3 warnings, 2 infos, exit 0. `pnpm run typecheck` and `pnpm run build`: exit 0. `git status --short`: empty.
- `squeal checks` lists default tests. `squeal status --wait 60000 $(git diff --name-only origin/main..HEAD)` twice: exit 3, `Revision: 0`, `no daemon is running`. Affected verdict **unverified**. Fallback `squeal hold -- pnpm exec vitest run test/cli/install-sh-rust.test.ts -t 'Codex|Antigravity'` on Node 26.13.0 and 22.19.0: each `1 passed (1)`, `6 passed | 82 skipped (88)`. No local full suite.
- `git archive --format=tar.gz HEAD rust package.json test/contracts/ps-model test/contracts/ps-snapshot test/contracts/ps-source test/contracts/store/schema.sql` on boat.dev via `boat run --no-env --push`, Rust 1.100.1. In `rust/`, `cargo fmt --check` and `cargo clippy --locked -p squeal-ps --all-targets -- -D warnings`: exit 0. `cargo test --locked -p squeal-ps --test native --test golden --test model --test snapshot`: 12 native, 5 golden, 2 model, 3 snapshot passed, 0 failed.
- After those checks, a separate `rustc` probe could not locate the rlibs. Re-ran the probe on a fresh boat as a temporary Cargo crate with `squeal-ps` and `squeal-json` path dependencies and copied lockfile. `cargo run -q` on R6, then `cargo run -q --locked` with the R5 `squeal-ps` archive in a separate tree: exit 0, 21 snapshots per commit. Injected Darwin `ps` via `tests/common/darwin.rs` `native_with_children` and `snapshot` (`take_snapshot`, 2 s sample), not live macOS.
- `gh run list -c b6fcf2ec306b2772272453d1971255ee4d80be1b` and `gh run view 50648154723 --json headSha,jobs`: attempt 1, exact SHA. Private material `50648154694` and Rust release bundles `50648154716` passed. Rust parity `50648154676`, CI `50648154725` and Rust `50648154723` in progress at inspection (Cargo Linux ARM64 passed, x64 and macOS pending). No CI wait.
- Process 6c **unverified**: no paired result or job owner seen for beta.2 `bfbd26bc64c7291da2e3dd1b5cb862b1e363c81e` vs this SHA, `@lists` and `@hooks` carried from R5. No new store or hook change in R6.

## Blocker

### B5. Proven regression: `echo` followed by a copied multiplexing block and `-p 123` invents hosts

`rust/crates/squeal-ps/src/model/process_hosts.rs:125-142,173-201`. `after_path_option` scans past the real destination `other` and `echo`. `is_multiplexed_suffix` matches six words anywhere. The option loop then consumes `-p 123` and calls `hello` the destination. This reopens the R5 remote-text negative. It changes the machine-visible hosts and memory total (`snapshot/shape_daemons.rs:88-111,160-177`), violating 021 D17 and 032 D15.

This boundary is knowable even after flattening. `squeal-remote/src/ssh/mod.rs:72-82,31-35` appends the three pairs **last**, then the destination and a single command. `settings/providers/mod.rs:68-70` forbids a destination starting with `-`. A direct SSH child need not launch a runner: for example a command provider hook runs its own argv (`providers/command/mod.rs:77-96`, `providers/hook/mod.rs:29-33`).

Reproduce in `tests/native/hosts.rs` with the same parent and two children as `darwin_multiplexed_ssh_hosts_keep_spaced_paths_and_memory`. Use `ssh -T -o BatchMode=yes`, then the middle below, then one each of `exec N` and `if command -v nice >/dev/null 2>&1; then exec nice -n 7 N --nice 7; else exec N --nice 7; fi`. `N` is `node --disable-warning=ExperimentalWarning cli.mjs runner-host /work/root --runner jest --tree`. `M` is `-o ControlMaster=auto -o ControlPath=/tmp/squeal-ssh-0123456789abcdef -o ControlPersist=600`.

| Middle | R5 hosts / total bytes | R6 hosts / total bytes |
| --- | --- | --- |
| `-i /tmp/my_key M dev@box` | 2 at `dev@box` / 2097152 | 2 at `dev@box` / 2097152 |
| `-i /tmp/my key M dev@box` | none / 1048576 | 2 at `dev@box` / 2097152 |
| `-i /tmp/my key -o IdentitiesOnly=yes M dev@box` | 2 at `dev@box` / 2097152 | 2 at `dev@box` / 2097152 |
| `-i key other echo -p 123 hello` | none / 1048576 | none / 1048576 |
| `-i key other echo M -p 123 hello` | none / 1048576 | **2 at `hello` / 2097152** |

Every pair was PIDs 43 and 44, `jest`, 524288 bytes each. In the last row the remote text starts at `echo`. Neither PID is a runner host. Expected no hosts and only PID 42's 1048576 bytes.

**Bounded fix:** before using the six tokens as a path delimiter, require the next word to be a nonempty, non-option destination. Leave command validation to `darwin_ssh`. Add the last row to the negative snapshots for both forms, including the total. Keep the existing positives and Linux split-argv control. This distinguishes a non-final block, not two argv layouts with identical flattened text and a valid final suffix.

## What fits

- **R5 positive cases closed.** The independent snapshots also returned both correct hosts and 2097152 bytes for spaced `-i /tmp/my exec key`, `-F`, `-S`, `UserKnownHostsFile` and the Proxmox sequence with spaced paths, `IdentitiesOnly=yes` and `-J jump` before `M`.
- All six committed lookalike negatives passed. With either `-i key` or `-F config`, the probe rejected plain `echo`, `-n hi`, `-p 123 hello`, a lone master pair, a missing persist pair and reversed path/persist pairs, each with 1048576 bytes.
- **B3/B2 remain closed.** Only native Darwin SSH enters this parser. Linux still rejects a split remote command and considers only argv index 1 for daemon roles. Native tests passed the spaced executable and operand matrix, lock and staged listener checks, wrong-clone, wrapper and unlocked-root controls. No discovery, protocol or frozen-surface delta since R5.

## Should-fix, nits and next review

Carry R5's two proven non-blocking notes: S1, `model/discover_files.rs:80-84,104-115`, check the nested entry's socket type before listing regular files as sockets. S2, `snapshot/flags_files.rs:57-69`, use neutral socket-key wording rather than calling a clone key a worktree. No nits.

The human's step 6 exception covered this two-file repair. Return the reproduction and options to the human before another repair on this mechanism. Recheck the table through snapshots with the same two-second sample and no socket requests. Require independent PASS and all five exact-SHA workflows before landing.
