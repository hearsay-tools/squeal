# Beta.3 integrated fixes, round 3

**FAIL `ae556bae74d39259a0d61c1c32b8b1989680ce3a`** against `77bd64e5b67bab819935230a275f682a2a9d89f1`. Two proven blockers, both sent to @4533 on confirmation. B2 closed. The B3 executable examples pass, but R3 regresses relative foreground roots. B5 still loses real hosts and can invent hosts. Two carried non-blocking notes, no new nits.

## Verification on the clean candidate

- `export GIT_NO_REPLACE_OBJECTS=1; git rev-parse HEAD origin/main origin/cand/032-beta3-fixes-r3` returned candidate, base, candidate. `git diff --shortstat origin/main..HEAD`: 32 files, 2,031 insertions, 132 deletions. Re-review scope: `git show 5ea3adf3ad:docs/specifications/032-rust-core/reviews/beta-3-fixes-r2.md` and `git diff 73f4576ccb..HEAD` (`b2d026bac4`, `ae556bae74`, five files in `squeal-ps`, 149 insertions, 61 deletions). `git diff --check` over each range: no output.
- `node -p 'require("./package.json").version'`: `0.1.812`. `sed -n 49p install.sh`: `SQUEAL_VERSION=0.1.812`. `sh -n install.sh`: exit 0. Neither file changed since R2.
- Node 26.13.0, pnpm 12.15.0. `pnpm install --frozen-lockfile`: `Done in 193ms`. `pnpm run lint`: `Checked 5528 files`, 3 warnings, 2 infos, exit 0. `pnpm run typecheck` and `pnpm run build`: exit 0. `git status --short`: empty.
- `squeal status --wait 60000 $(git diff --name-only origin/main..HEAD)`: exit 3, `Revision: 0`, `no daemon is running`. Affected results **unverified**. `pnpm exec vitest run test/cli/install-sh-rust.test.ts -t 'Codex'` on Node 26 and with `PATH=$HOME/.nvm/versions/node/v22.19.0/bin:$PATH`: each `1 passed (1)`, `5 passed | 83 skipped (88)`. No local full suite.
- `git archive --format=tar.gz HEAD rust` on boat.dev, `boat run --no-env`, Rust 1.100.1, `cargo test --manifest-path rust/Cargo.toml --locked -p squeal-ps --test native -q`: `10 passed; 0 failed`. The subsequent standalone `rustc` invocation did not locate the `.rlib` files. Retried as an external crate with the archived path dependencies and a copy of `rust/Cargo.lock`, `cargo run -q`: exit 0. Results below come from the candidate's `discover` and `take_snapshot` via `tests/common/darwin.rs`, not a live macOS run. Also piped `process_hosts.rs:115-185` into `rustc --edition 2024` with the same flattened strings split on spaces. Both paths agreed.
- `gh run list -c ae556bae74d39259a0d61c1c32b8b1989680ce3a` and `gh run view 50642340596 --json headSha,status,conclusion,jobs`: exact SHA. Private material `50642340523` and Rust release bundles `50642340463` passed. Rust parity `50642340558`, CI `50642340552` and Rust `50642340596` in progress. **macOS 26 `156265126256` pending** on attempt 1, as were Linux x64 `156265126303` and ARM64 `156265125919`. No green verdict inferred.
- Process 6c **unverified**: no paired result or owner recorded here for beta.2 `bfbd26bc64c7291da2e3dd1b5cb862b1e363c81e` vs this SHA, `@lists` and `@hooks` per R2. The R3 delta changes only `ps` and its tests. Coordinator to track the earlier store and hook paths separately.

## Blockers

### B3. Proven regression: `squeal daemon .` is reported as a stale socket on Darwin

`rust/crates/squeal-ps/src/model/discover_native.rs:55-65,77-94`. The CLI accepts a relative foreground root and canonicalizes it in the server's cwd (`squeal-cli/src/daemon/mod.rs:44-75`). In R2 `squeal daemon .` reached `source.lifetime_lock_path(pid)`. Now `command` rejects `.` before consulting the descriptor. Removing just that rejection would still compare the absolute common directory to `./.git` at line 91.

Reproduction: use the real locked `My Repo/.git/squeal/daemon-lifetime.lock`, bound 24-hex staging listener and published clone socket from `tests/native/locks.rs:8-58`. Supply the staged `lsof` record and PID 42 via `native_with_children`, no children, no listener table. Assert `lifetime_lock_held(42, &path) == Some(true)` on every input. Keep all evidence fixed and vary only the command:

| Darwin command | Matched socket PID | Snapshot |
| --- | --- | --- |
| `squeal daemon <absolute My Repo>` | 42 | `serving`, `files=[]` |
| `squeal daemon .` | none | no daemon, `stale-socket`, `rm <live socket>` |
| `squeal daemon . --await-lock 123` | none | same false removal advice |
| `squeal daemon My Repo` (one relative operand) | none | same false removal advice |

All three relative forms also failed with both absolute bundle paths and both relative executable paths below. With no owner, `model/discover_files.rs:119-144` and `snapshot/flags_files.rs:53-74` turn the missed PID into an actionable false flag. This breaks 014 D7/D10 and 032 D15.

**Fix:** distinguish the foreground root from the two absolute-only child operands. For a relative foreground root, derive the clone only from the PID's descriptor and require positive lifetime evidence. Never resolve it against the observer's cwd. Keep absolute wrong-clone and wrapper rejection. Exercise the table above in the staged-listener snapshot, with a stale neighbor and a no-proof negative.

### B5. Proven: a path word can still lose a host, and a remote option can invent one

`rust/crates/squeal-ps/src/model/process_hosts.rs:125-142,171-185`. `after_path_option` stops at any word starting with `-` and gives up at `exec` or `if`. A legal key path can contain those words. Conversely, the scan can cross the destination into an unrelated remote command. This breaks 021 D17's runner and target attribution and changes the RSS total (`snapshot/shape_daemons.rs:88-111,160-177`). Proxmox accepts the key as a path and appends `-o IdentitiesOnly=yes` after it (`squeal-remote/src/providers/proxmox/config.rs:139`, `state.rs:126-132`).

Use a 1,024 KiB serving parent and two 512 KiB SSH children. Prefix each with `ssh -T -o BatchMode=yes`, then the row below, then one `host_command` form per child: `exec N` and `if command -v nice >/dev/null 2>&1; then exec nice -n 7 N --nice 7; else exec N --nice 7; fi`. `N` is `node --disable-warning=ExperimentalWarning cli.mjs runner-host /work/root --runner jest --tree`. The paths following `-i` are single option values before Darwin flattens them.

| Middle of command | Observed hosts | Observed total bytes | Expected bytes |
| --- | --- | ---: | ---: |
| `-i my key -o IdentitiesOnly=yes dev@box` | two `jest`, `dev@box` | 2097152 | 2097152 |
| `-i /tmp/Native - Home/id_rsa -o IdentitiesOnly=yes dev@box` | none | 1048576 | 2097152 |
| `-i /tmp/my exec key -o IdentitiesOnly=yes dev@box` | none | 1048576 | 2097152 |
| `-i key other echo` | none | 1048576 | 1048576 |
| `-i key other echo -n hello` | two `jest`, `hello` | 2097152 | 1048576 |

In the last row `other` is the destination. Even just the direct child runs `echo -n hello exec N`, not a runner. R2 consumed `key` and rejected the `echo`; R3 skips through `other echo` to `-n` and reports `hello` as the target.

**Fix:** recognize the provider's actual option sequences after a complete path, such as `-o IdentitiesOnly=yes` after `-i`, rather than treating an arbitrary hyphen as a delimiter. Do not search through unrelated remote text for an option. Keep the single-word fallback conservative. Add the above cases to `tests/native/hosts.rs` with host identities and per-host and total RSS assertions.

## What fits

- **B2 closed.** `/tmp/Native - Home/versions/0.2.0-beta.3/bin/squeal` and `/tmp/My daemon bundle/versions/0.2.0-beta.3/bin/squeal` each returned PID 42, `serving`, version `0.2.0-beta.3`, `files=[]` for `--serve-live`, `--serve-live-inherited` and `daemon` with the absolute spaced operands. Linux still considers only argv index 1. The native tests passed the exact-argv, malformed command, wrong clone and wrapper negatives, including wrappers supplied with the same PID's lock evidence.
- **B3 executable cases closed.** With absolute operands, `./bin/squeal` and `bin/squeal-beta` each returned the same PID, phase and empty files across all three roles. Version was unknown. `discover_native.rs:141-155,220-223` requires proof for renamed binaries and avoids reading a relative manifest in the observer's cwd. The regression above is in the root operand, not the executable.
- **B5 original examples closed.** Both `my key` hosts carried `jest`, `dev@box`, 524288 bytes each. `-i my key -o IdentitiesOnly=yes other echo` produced no hosts. The Linux negative with split remote command words still passes.
- Nothing in the two commits reopens R2's installer, clone/worktree identity, staged listener or legacy schema decisions.

## Should-fix, nits and next review

Carry R2's two proven non-blocking notes unchanged: S1, `model/discover_files.rs:80-84,104-115` accepts regular files as sockets; S2, `snapshot/flags_files.rs:57-69` labels a clone key as a worktree. No nits.

Keep the two-second sample, no socket requests, Linux argv boundaries, lock proof and stale-neighbor control. Recheck both tables through the snapshot. Account for the repair budget in `docs/process.md` step 6 before another change to either mechanism. Require independent re-review and all five exact-SHA workflows before landing.
