# Beta.3 integrated fixes, round 4

**FAIL `72b0e79ac3d9774d9905d24c1e85873301f9e712`** against `77bd64e5b67bab819935230a275f682a2a9d89f1`. Two proven blockers, both sent to @4533 on confirmation. Two carried non-blocking notes, no nits. R3's false stale socket and the hyphenated key examples are fixed. A role word in the bundle path now produces false stop advice with relative roots. One original R3 key still loses both hosts.

## Verification on the clean candidate

- `export GIT_NO_REPLACE_OBJECTS=1; git rev-parse HEAD origin/main origin/cand/032-beta3-fixes-r4` returned candidate, base, candidate. `git diff --shortstat origin/main..HEAD`: 32 files, +2070/-132. Bounded by `git show c5100ae50c:docs/specifications/032-rust-core/reviews/beta-3-fixes-r3.md` and `git diff ae556bae74..HEAD`: four `squeal-ps` files, +74/-35. `git diff --check` over both ranges: no output.
- `node -p 'require("./package.json").version'`: `0.1.812`. `sed -n 49p install.sh`: `SQUEAL_VERSION=0.1.812`. `sh -n install.sh` and `git diff --exit-code ae556bae74..HEAD -- package.json install.sh`: exit 0.
- Node 26.13.0, pnpm 12.15.0. `pnpm install --frozen-lockfile`: `resolved 325, reused 325, downloaded 0, added 325`. `pnpm run lint`: `Checked 5528 files`, 3 warnings, 2 infos, exit 0. `pnpm run typecheck` and `pnpm run build`: exit 0. `git status --short`: empty.
- `squeal status --wait 60000 $(git diff --name-only origin/main..HEAD)`: exit 3, `Revision: 0`, `no daemon is running`. Affected results **unverified**. `pnpm exec vitest run test/cli/install-sh-rust.test.ts -t Codex`, then with `PATH=$HOME/.nvm/versions/node/v22.19.0/bin:$PATH`: each `1 passed (1)`, `5 passed | 83 skipped (88)`. No local full suite.
- `git archive --format=tar.gz HEAD rust` on boat.dev via `boat run --no-env`. First sandbox stopped at rustup self-update before tests. Retried with `--no-self-update`, Rust 1.100.1. `cargo test --manifest-path rust/Cargo.toml --locked -p squeal-ps --test native -q`: `10 passed; 0 failed`. Separate temporary crate with archived path dependencies and a copy of `rust/Cargo.lock`, `cargo run -q`: exit 0. Observations below use the candidate's `discover` and `take_snapshot` via `tests/common/darwin.rs` with injected Darwin `ps` and `lsof`, not a live Mac. A direct `rustc --edition 2024` probe of `process_hosts.rs:115-193` agreed on the failing SSH cases.
- `gh run list -c 72b0e79ac3d9774d9905d24c1e85873301f9e712` and `gh run view 50643398014 --json headSha,status,conclusion,jobs`: attempt 1. Private material `50643398141` and Rust release bundles `50643398062` passed. CI `50643398042`, Rust parity `50643398001` and Rust `50643398014` in progress. Cargo macOS 26 `156268463265`, Linux x64 `156268463033` and ARM64 `156268463359` pending at inspection. No wait for CI.
- Process 6c **unverified**: no paired evidence or job owner seen for beta.2 `bfbd26bc64c7291da2e3dd1b5cb862b1e363c81e` vs this SHA, `@lists` and `@hooks` carried from R3. No new performance path outside `ps` in this repair.

## Blockers

### B3. Proven: a relative root reopens B2's role-word split and advises stopping a healthy daemon

`rust/crates/squeal-ps/src/model/discover_native.rs:55-66,115-125,139-166`. Darwin tries every verb left to right. In `<tmp>/My daemon bundle/versions/0.2.0-beta.3/bin/squeal daemon .`, the first `daemon` now accepts `bundle/versions/0.2.0-beta.3/bin/squeal daemon .` as a relative root. PID lock proof identifies the clone, not the executable boundary. `find_map` returns before the real verb. `snapshot/flags.rs:190-197` checks a nonexistent bundle and emits an actionable flag. This breaks 014 D2/D7 and 032 D15.

Reproduce with the staged-listener fixture in `tests/native/locks.rs:8-58`. Bind the 24-hex address, publish by rename, keep the matching lifetime lock held, and supply PID 42's two descriptors. Make the full executable above a symlink to the test executable. Leave `<tmp>/My` absent. Use the same executable and evidence for each snapshot:

| Foreground operand | Discovered script | Version | Daemon flags |
| --- | --- | --- | --- |
| `<tmp>/My Repo` | full executable | `0.2.0-beta.3` | `[]` |
| `.` or `. --await-lock 123` | `<tmp>/My` | `None` | `install-gone`, `squeal stop '<tmp>/My Repo'` |
| `my repo` with or without the wait | `<tmp>/My` | `None` | same false stop advice |

All rows correctly show PID 42 serving. Checking `snap.files` alone misses the daemon flag.

**Fix:** prefer a verified whole executable and role boundary over an earlier descriptor-only interpretation of the same line. Keep the positive relative-root proof and wrapper checks. Cross the role-word bundle in `tests/native.rs` with relative roots in `tests/native/locks.rs`. Assert the script, version and absence of `install-gone` as well as socket ownership.

### B5. Proven: the R3 `exec` key still loses hosts, and a remote `-p` can still invent them

`rust/crates/squeal-ps/src/model/process_hosts.rs:125-142,174-192`. The scan still breaks at a path word `exec` or `if`, before the provider's `-o IdentitiesOnly=yes`. Conversely `-p 123` inside remote `echo` is treated as an SSH delimiter. Proxmox accepts `sshKeyPath` and emits the complete key followed by that `-o` pair (`squeal-remote/src/providers/proxmox/config.rs:139`, `state.rs:109-137`). The resulting host list and memory totals violate 021 D17 and 032 D15 (`snapshot/shape_daemons.rs:88-111,160-177`).

Use a 1,024 KiB serving parent and two 512 KiB children. Each command is `ssh -T -o BatchMode=yes` plus the middle below, then `exec N` or `if command -v nice >/dev/null 2>&1; then exec nice -n 7 N --nice 7; else exec N --nice 7; fi`. `N` is `node --disable-warning=ExperimentalWarning cli.mjs runner-host /work/root --runner jest --tree`. A spaced key is one option value before flattening.

| Middle | Observed hosts | Observed total bytes | Expected bytes |
| --- | --- | ---: | ---: |
| `-i my key -o IdentitiesOnly=yes dev@box` | two `jest`, `dev@box` | 2097152 | 2097152 |
| `-i /tmp/Native - Home/id_rsa -o IdentitiesOnly=yes dev@box` | two `jest`, `dev@box` | 2097152 | 2097152 |
| `-i /tmp/my exec key -o IdentitiesOnly=yes dev@box` | none | 1048576 | 2097152 |
| `-i /tmp/my if key -o IdentitiesOnly=yes dev@box` | none | 1048576 | 2097152 |
| `-i key other echo` or `-i key other echo -n hello` | none | 1048576 | 1048576 |
| `-i key other echo -p 123 hello` | two `jest`, `hello` | 2097152 | 1048576 |

Every reported host carried 524288 bytes. The `exec` key also lost both hosts with the full Proxmox prefix (`StrictHostKeyChecking`, `UserKnownHostsFile`, `ServerAliveInterval`, `ServerAliveCountMax`, `LogLevel`) and destination `dev@10.0.0.2`. In the last row the destination is `other`, not `hello`.

**Fix:** parse the actual provider suffix after `-i` as a unit. Do not terminate the key at an isolated command word or search through remote text for an arbitrary port option. Keep a conservative one-word fallback. Add the entire table to `tests/native/hosts.rs` with target, runner, per-host and total RSS assertions.

## What fits and next review

- **R3 B3 socket failure closed.** With distinct `.git` directories in the observer cwd and its `my repo`, all 20 snapshots (five operand forms above times `squeal`, `./bin/squeal`, `bin/squeal-beta` and the absolute bundle) selected the descriptor's clone, held lock, PID 42 and `serving`. Only a deliberately dropped neighboring socket was stale. Missing descriptor or missing listener gave zero daemons for both relative roots. The native tests also reject unlocked roots, wrappers, the wrong unresolved absolute clone and relative child operands. The absolute consistency branch and Linux argv boundary remain intact.
- **R3 B5 partially closed.** Both requested hyphenated-key forms and the `echo -n` negative pass. No installer, store, schema or protocol changes since R3.
- **Should-fix:** carry the two proven R2 notes unchanged. S1: `model/discover_files.rs:80-84,104-115` accepts regular files as sockets. Check the nested entry's socket type. S2: `snapshot/flags_files.rs:57-69` calls a clone key a worktree. Use neutral socket-key wording there. No nits.
- Apply `docs/process.md` step 6's repair budget before another repair. Keep the two-second sample, no socket requests, Linux argv boundaries and stale-neighbor control. Recheck both tables through snapshots. Require independent PASS and all five exact-SHA workflows before landing.
