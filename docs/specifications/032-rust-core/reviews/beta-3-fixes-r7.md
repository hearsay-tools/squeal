# Beta.3 integrated fixes, round 7

**PASS `36f9b4b766a7aa19b4984c2da9b733229bc1b6f4`** against `77bd64e5b67bab819935230a275f682a2a9d89f1`. Zero blockers, two carried should-fix notes, zero nits. R6 B5 closed. No new findings.

## Verification on the clean candidate

- `export GIT_NO_REPLACE_OBJECTS=1; git rev-parse HEAD origin/main origin/cand/032-beta3-fixes-r7`: candidate, base, candidate. `git merge-base HEAD origin/main`: base. `git diff --shortstat origin/main..HEAD`: 32 files, +2279/-132. Reviewed against `git show 300fa9bd5f1197c4c8cdd5d060f42ce85d2ae838:docs/specifications/032-rust-core/reviews/beta-3-fixes-r6.md`.
- `git rev-parse HEAD^`: `b6fcf2ec306b2772272453d1971255ee4d80be1b`. `git diff b6fcf2ec30..36f9b4b766`: only `rust/crates/squeal-ps/{src/model/process_hosts.rs,tests/native/hosts.rs}`, +59/-15, within the authorized repair (`askSeq: 15919`). `git diff --check` on both ranges: no output.
- `node -p 'require("./package.json").version'`: `0.1.812`. `sed -n 49p install.sh`: `SQUEAL_VERSION=0.1.812`. `sh -n install.sh` and `git diff --exit-code origin/main..HEAD -- package.json plugins`: exit 0. Only the prerelease defaults at `install.sh:1856` and `rust/crates/squeal-cli/src/update/release.rs:4` select `0.2.0-beta.3`.
- Node 26.13.0: `pnpm install --frozen-lockfile` reported `resolved 325, reused 325, downloaded 0, added 325` (pnpm 12.15.0). `pnpm run lint`: `Checked 5534 files`, 3 warnings, 2 infos, exit 0. `pnpm run typecheck` and `pnpm run build`: exit 0. `git status --short`: empty.
- `squeal checks`: default tests. `squeal status --wait 60000 $(git diff --name-only origin/main..HEAD)` twice: exit 3, `Revision: 0`, `no daemon is running`. Affected results **unverified**. Fallback `squeal hold -- pnpm exec vitest run test/cli/install-sh-rust.test.ts -t 'Codex|Antigravity'` on Node 26.13.0 and 22.19.0: each `1 passed (1)`, `6 passed | 82 skipped (88)`. No local full suite.
- `git archive --format=tar.gz HEAD rust package.json test/contracts/ps-model test/contracts/ps-source test/contracts/ps-snapshot test/contracts/store/schema.sql`, `boat run --no-env --timeout 720 --push <dir> -- bash run.sh`: Rust 1.100.1, exit 0, sandbox deleted. In `rust/`, `cargo fmt --check` and `cargo clippy --locked -p squeal-ps --all-targets -- -D warnings`: exit 0. `cargo test --locked -p squeal-ps --lib --test native --test golden --test model --test snapshot`: 20 library, 12 native, 5 golden, 2 model, 3 snapshot passed, 0 failed.
- On that boat, separate throwaway crates with `squeal-ps` and `squeal-json` path dependencies, copied lockfile and `tests/common` fixtures. Second tree used `git archive HEAD^ rust/crates/squeal-ps` over the same base archive. `cargo run -q -- r7` and `cargo run -q -- r6`: each `32 verified snapshots`. Injected Darwin `ps`, not live macOS.
- `gh run list -c 36f9b4b766a7aa19b4984c2da9b733229bc1b6f4` and `gh run view 50650184917 --json headSha,jobs`: exact SHA, attempt 1. Private material `50650184865` and Rust release bundles `50650184786` passed. CI `50650184812`, Rust parity `50650184851` and Rust `50650184917` (Linux x64, ARM64 and macOS 26) in progress at inspection. No CI wait.
- Process 6c **unverified**: no paired result or job owner seen for beta.2 `bfbd26bc64c7291da2e3dd1b5cb862b1e363c81e` vs this SHA, `@lists` and `@hooks` carried from R6. No new store, daemon or hook change since R6.

## Blockers: none. R6 B5 closed

`rust/crates/squeal-ps/src/model/process_hosts.rs:173-241` now checks the destination and `exec` or `if` before accepting the multiplexing block as a path delimiter. After `IdentitiesOnly=yes`, at most one `-J` with a non-option operand can precede that block or the destination. `darwin_ssh:138-168` still checks the full launch, including equality of the nice branches. This matches the producers in `squeal-remote/src/ssh/mod.rs:31-35,72-82`, `providers/proxmox/state.rs:109-137` and `connect/paths.rs:48-69`. A rejected SSH child contributes neither a host nor its memory (`snapshot/shape_daemons.rs:88-111,160-177`, 021 D17 and 032 D15).

Independent `native_with_children` and `take_snapshot` comparison: PID 42 (`squeal --serve-live /repo/.git`), two-second sample, no socket requests. Each middle follows `ssh -T -o BatchMode=yes`. PID 43 appends `exec N`; PID 44 appends `if command -v nice >/dev/null 2>&1; then exec nice -n 7 N --nice 7; else exec N --nice 7; fi`. `N` is `node --disable-warning=ExperimentalWarning cli.mjs runner-host /work/root --runner jest --tree`. `M` is `-o ControlMaster=auto -o ControlPath=/tmp/squeal-ssh-0123456789abcdef -o ControlPersist=600`.

| Middle | R6 hosts / total bytes | R7 hosts / total bytes |
| --- | --- | --- |
| `-i key other echo M -p 123 hello` | 2 at `hello` / 2097152 | none / 1048576 |
| `-F config other echo M -p 123 hello` | 2 at `hello` / 2097152 | none / 1048576 |
| `-i key other echo -o IdentitiesOnly=yes -p 123 hello` | 2 at `hello` / 2097152 | none / 1048576 |
| `-i key other echo -o IdentitiesOnly=yes -J -p hello` | 2 at `hello` / 2097152 | none / 1048576 |

## What fits

- All 14 positive controls kept PIDs 43 and 44, `jest`, `dev@box`, 524288 bytes each, total 2097152. They cover the Proxmox option sequence with a spaced known-hosts file, spaced key and jump, Agent37-style proxy options and identities with and without a jump, each with and without `M`. Static `-i`, `-F`, `-S` and `UserKnownHostsFile` before `M` also passed.
- All 14 other negatives kept no hosts and 1048576 bytes. Both `-i key` and `-F config` before `other echo` rejected plain text, `-n`, `-p`, master alone, missing persist, reversed pairs and uppercase hash. The committed six malformed path/persist controls also passed. Darwin `ps` still loses argv boundaries. This does not distinguish byte-identical text ending in a valid provider suffix. `KERN_PROCARGS2` stays deferred.
- Only native Darwin SSH enters this branch (`process_hosts.rs:53-60`). Linux still rejects a split remote command and accepts one remote argv element. B3/B2 stayed closed: the native tests passed the spaced executable/operand matrix, Linux role at argv index 1, inherited lock and staged listener evidence, wrong-clone, wrapper and unlocked-relative-root controls. No delta to discovery or frozen surfaces.

## Should-fix and next steps

Two proven non-blocking carryovers, unchanged from R6. S1: `model/discover_files.rs:80-84,104-115` accepts regular files as sockets. Check the nested entry's socket type. S2: `snapshot/flags_files.rs:57-69` calls a clone key a worktree. Use neutral socket-key wording. No nits.

No repair wave indicated. Keep the two-second sample and no socket requests. The coordinator still needs all five passing workflows on the exact candidate before landing and exact release-commit evidence before shipping.
