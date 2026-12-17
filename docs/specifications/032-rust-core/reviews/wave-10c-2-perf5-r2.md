# 032-321: Wave 10c-2 Perf Repair v5, R2

**FAIL `730dae8b4684fc2c8ef0e1d211fd1325c47de242`: 1 proven blocker, 0 should-fix, 0 nits.** B2 is closed. B1 fixes stale leaf reuse, but the new preflight can record an ignored exact input as an ordinary edit when a nested checkout boundary disappears during Git.

## Verification

- `export GIT_NO_REPLACE_OBJECTS=1`. `git rev-parse HEAD HEAD^{tree}` locally and on disposable Linux boat `bx_c5nts4cv`: candidate above, tree `73b2454ed14b81dc9f523b982897157058d7ebe4`. Matches `origin/cand/032w10c2-perf5-r2`. `git status --porcelain` empty before and after the gates. `git diff --check` clean from `a38dd8ebf0`, `78ffc6f7a3` and `f59deefa28` to HEAD.
- `git diff --stat f59deefa28..HEAD`: 7 files, 386 insertions, 100 deletions. Only engine `listing/{NOTES.md,git.rs,inspect.rs,mod.rs}`, `revision/disk.rs`, `tests/assembly/discovery/edit.rs` and `tests/listing/comparison.rs`. From `78ffc6f7a3` add only the prior review and task brief. No repair edits to watch, TS `src/`, `plugins/*/dist/`, Cargo manifests or lock, `squeal-keys` or daemon source. No new top-level test binary. Workspace `unsafe_code = "deny"` intact.
- `pnpm install --frozen-lockfile` (12.15.0) passed. On both Nodes: `pnpm run lint` checked 5,519 files, 3 warnings, 2 infos, no fixes. `pnpm run typecheck`, `pnpm run build`: exit 0, no drift. `pnpm run check:board`: `161 files, 326 open and Triage rows, ok`. `pnpm run check:private` over `f59deefa28` and `a38dd8ebf0`: 386 lines in 7 files and 1,190 in 16, both ok, empty denylist skipped.
- Rustup reported a missing self-install location after installing the pinned toolchain. Verified `rustc` and `cargo` 1.100.1, then ran the gates. `cargo build --locked -p squeal-cli` supplied debug `SQUEAL_BIN`. Each pairing: `cargo fmt --check` clean; `cargo tree --locked -p squeal-cli` 519 lines, zero daemon, engine, code-pass, lint, OpenSSL, native-tls, aws-lc-rs, tokio, reqwest or hyper matches. `cargo clippy --locked --workspace --all-targets --features squeal-daemon/daemon-allocator -- -D warnings` exit 0 in debug and with `--release`.

`cargo test --locked -p <crate> <selection> -- --include-ignored`, `RUST_TEST_THREADS=1`, `SQUEAL_REAL_HOSTS=1`, first Node on PATH and `SQUEAL_NODE`, second `SQUEAL_PEER_NODE`. Pass counts, no failures or ignored tests in the selections:

| Selection | 26.13.0 / 22.19.0 | 22.19.0 / 26.13.0 |
| --- | ---: | ---: |
| `squeal-engine --lib --test assembly --test listing` | 16 / 186 / 26 | 16 / 186 / 26 |
| `squeal-engine --test outcomes --test paths --test revision --test revision_disk` | 20 / 2 / 7 / 4 | 20 / 2 / 7 / 4 |
| `squeal-watch` feed / native | 8 / 8 | 8 / 8 |
| `squeal-daemon --features daemon-allocator --lib` filtered to `::fast::` | 74 | 74 |

- `gh run list --commit <candidate>` and `gh run view`: Private material `50180363619` passed. Rust `50180363709` passed on Ubuntu x64, Ubuntu ARM and macOS 26, including the default `store_and_engine` and `daemon_service` targets. Attempt 1 failed on macOS in unchanged CLI `tests/remote/pools.rs:59` (socket error 22); attempt 2 passed. Cause unknown. Rust parity `50180363768` passed Engine, Clone daemon (ignored cases on both pairings) and Kit; the native hook step failed on attempt 1 (90 passed, 1 failed). `history::waiting::private_during_record`, `tests/hook_process/history/waiting.rs:215`: `(epoch, holds)` was `(2, 0)`, expected `(3, 1)`. Cause and connection to this delta unverified.
- `squeal checks` and `squeal status --wait 60000` on the seven paths, then again with the review draft: both waits exited 3, `Selection: unknown, not empty`, remote dormant. Unscoped wait returned quiet with known failures 0. No affected-test verdict claimed. Rust is outside this Vitest group.
- Differential tests below used separate throwaway worktrees after the clean gates. No live `~/.squeal` created. `boat deletion status bdop_a95471ee90c4496eafc95943848b8034`: completed. `boat info bx_c5nts4cv`: 404.

## R2-B1 (proven, D15): an omitted ignore query is not a negative answer

`rust/crates/squeal-engine/src/listing/inspect.rs:121-124,179-205,253-261` and `listing/mod.rs:162-175,193-215`. Preflight omits `Entry::Outside` from Git's stdin. A directory with a `.git` marker returns that boundary **without** entering the stamp table. Removing the marker changes that directory, not its parent. Post-Git inspection can now enter it. There is no record that the query was omitted, so `ignored.contains(&id)` is false even though Git would ignore the file. The final stamp is from after the change.

Reproduced with `cargo test --locked -p squeal-engine --test listing probe_ignored_boundary -- --nocapture` using the existing `comparison.rs` helpers:

1. Write `.gitignore` containing `inner/file` and `inner/foo` containing `ordinary`. Run `git add .`. Use `with_ignore`, set exact extras `inner/file` and `missing`, and `e.start()`. Assert `inner/file` is `Content::Absent`.
2. Run `git init -q inner`. The tracked sibling matters: porcelain v2 does not report `? inner/` or `! inner/file`. Arm with `.git/edit`. On the next `check-ignore` for `missing`, before delegating to Git, run `mv .git/edit .git/done; mv inner/.git .git/prev; printf xyz >inner/file` once. The ignore rule never changes.
3. Stage `full()`, inspect changes, accept, then stage another full pass. `git check-ignore --no-index ./inner/file` exits 0 and status reports `! inner/file`.

| Implementation | First pass for `inner/file` | Next full pass |
| --- | --- | --- |
| `78ffc6f7a3` | Remains absent | Addition, `ignored: true` |
| `730dae8b46` | Addition, `ignored: false`, accepted `d66d9d758f74e0849d7e0b9a39dcf29b07179124` | `changes []` |

This is persisted provenance, not a stale-content claim. `squeal-daemon/src/ledger/revision.rs:89-91` stores `ignored` only when true. `context/paths.rs:66-82` omits this edit from `ignoredPaths`, and `context/edits.rs:73` can count it as a nonignored edit. A later unchanged pass cannot correct the revision.

**Repair:** retain the IDs omitted for `Outside` in preflight, not their leaf stats. If a non-held `CheckIgnore` path crosses from outside to inside, return `WouldBlock` before staging. Retry the full observation so Git classifies the exact input. Add the above regression: no wrong revision, then one ignored addition on retry. Do not query through symlinks, call `hold_temp` twice or introduce a second Git wait after collecting leaf evidence.

## What fits

- **B1 original cases closed.** `ignore_input` decides holds in sorted path-ID order. Tracked nonqueries cannot be held; untracked paths get an existence probe. Empty input launches no Git process. Only the subsequent inspection populates reusable stats and selected hard-link rules. Without preflight the single inspection remains. Both pairings passed temporary expiry, ignored deletion, opaque symlink and nested checkout, raw leaf link and hard-link cases.
- **B2 closed.** `listing/inspect.rs:154-160,245-287` spills before each parent open at 15 cached parents, retaining only the immediate source if needed. A directory leaf has its own slot. Both `ignore_input` and the candidate loop spill before Git and Disk respectively. The separate root remains pinned. Revisited stamps are compared on reopen; after staging and views, every remaining stamp is re-resolved without following links, including marker checks, then the root is verified before watch update. Rename, symlink and late `.git` insertion all returned `WouldBlock`, including the wide eviction case.
- `revision/disk.rs:74-130` streams current and next parent beyond the fixed root descriptor. It preserves no-follow opens, nested checks and `NOTDIR`/`LOOP` classification. `Disk::new` still resolves relative and absolute in-root links with the stack, bounded link count and pinned `..` handling. No Linux-only API added.
- **Red controls.** On `78ffc6f7a3` with only the two candidate test files overlaid, `cargo test --locked --no-fail-fast -p squeal-engine --test listing --test assembly -- --include-ignored check_ignore_edit low_fd_` exited 101 on 22/26. Real `node:test` confirmation without a drain returned `(true, true, false)` instead of `(false, false, true)`. Listing saw 0 changes instead of 1. Both `ulimit -n 256` children failed with OS error 24: revision 0 hashing at depth 70 after 125 siblings, and `inspect "a93/f"` during the overlapping 126-directory passes. All four passed on both candidate pairings, including one update, the accepted `xyz` hash and the new hard-link rule.
- `unchanged_hook_passes` passed twice: Before / PostToolBatch / Stop still assert 2 / 2 / 3 full passes and zero `ls-files` each.

## Next inputs

Repair R2-B1 and recheck the transition, the four controls and the hook budget. Resolve the native hook CI failure separately before landing. No `bench/` or full Vitest suite run here. Paired performance remains unverified for this SHA. The coordinator owns Run 6 against TS `ace84ed8f3` after Run 5 and a passing, landed repair.
