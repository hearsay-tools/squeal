# Wave 10c-2 performance repair R3 (032-321)

PASS a9be47bb40336ced6e227bb62db28a467fb106a8

0 blockers, 0 should-fix, 0 nits. [R2-B1](wave-10c-2-perf-r2.md) closed. The three native hook proofs now pass without refreshing the peer. The owner-loss proof still requires quiet and process exit together.

## Verification

`export GIT_NO_REPLACE_OBJECTS=1`. `git rev-parse HEAD` here and on boat.dev matched `origin/cand/032w10c2-perf-r3` at the SHA above. `git status --short` empty before and after verification. `git diff --stat 1d96874405..HEAD`: 4 files, +86/-4. Only `rust/crates/squeal-daemon/tests/live/{fixture,proof}.rs`, the R2 review and the task amendment changed. No production changes. B2, B3 and S1 stay closed.

Node 26.13.0, pnpm 12.15.0: `pnpm install --frozen-lockfile`, `pnpm run lint` (5,525 files, 3 warnings and 2 infos in unchanged tests, no fixes), `pnpm run typecheck` and `pnpm run build` exited 0. No bundle drift.

On Linux with each primary first on `PATH` and in `SQUEAL_NODE`, the other in `SQUEAL_PEER_NODE`, `SQUEAL_REAL_HOSTS=1` and `RUST_TEST_THREADS=1`:

- `pnpm run check:private` (1,052 added lines in 31 files over `149427085d`) and `pnpm run check:private 1d96874405` (86 in 4): ok, sandbox denylist skipped. `pnpm run check:board`: 161 files, 325 open and Triage rows, ok. `git diff --check` and `git diff --check 1d96874405..HEAD`: clean.
- From `rust/` with `~/.cargo/bin/cargo` 1.100.1: `cargo fmt --check` and `cargo clippy --locked -j 2 -p squeal-daemon --features daemon-allocator --test hook_protocol --test hook_process -- -D warnings` exited 0.

```sh
cargo test --locked -j 2 -p squeal-daemon --features daemon-allocator --test hook_protocol -- \
  live::proof::linked_worktrees_survive_owner_loss --ignored --test-threads=1
cargo test --locked -j 2 -p squeal-daemon --features daemon-allocator --test hook_process -- \
  history::arrival::lost_live_vote history::arrival::private_to_peer_to_engine \
  history::idle::peer_trim_then_live_timeout --ignored --test-threads=1
```

| Primary / peer | hook_protocol | hook_process | Failed / ignored |
| --- | --- | --- | --- |
| 26.13.0 / 22.19.0 | 1 passed in 11.37 s | 3 passed in 30.21 s | 0 / 0 |
| 22.19.0 / 26.13.0 | 1 passed in 11.57 s | 3 passed in 29.35 s | 0 / 0 |

`gh run list --commit <sha>` and `gh run view`: Private material 49962421883 and Rust 49962421889 (Ubuntu x64, Ubuntu ARM and macOS 26) passed. Rust parity 49962421863 still in progress at review. No TS CI run listed.

`squeal checks` listed 0 test files. Two `squeal status --wait 60000 <four changed paths>` calls returned exit 3, revision 0, remote dormant, selection unknown. No affected verdict. The Rust proofs above are outside that coverage. No full suite or benchmark run here. Scratch fixtures only. `boat deletion status` confirmed deletion of `bx_uww9yaj4` completed.

## What fits and next steps

Paths below start at `rust/crates/squeal-daemon/tests/`.

- `hook_process.rs:16-18` imports the shared fixture as `producer`. `hook_process/fixture.rs:76` calls `producer::linked`. `live/fixture.rs:15-19,124-127` passes the original `CONFIG` (byte-identical to `0eb2f89602`), with no `unusedExitMinutes`. `Pair::produced` still polls passive status for the current revision, checks the result and identifies a live host (`hook_process/fixture.rs:213-237`). No hook process code changed.
- Only `linked_worktrees_survive_owner_loss` calls `linked_short_exit` (`live/proof.rs:180`). It adds `daemon.unusedExitMinutes: 0.05` to a separate string. `live/fixture.rs:129-146` writes the selected config before add, commit, clone and worktree creation. Both roots therefore inherit the intended policy without a later edit.
- The import and call are the entire `live/proof.rs` diff. All assertions remain, including identical known result after refresh, current status, stale and interrupted result exclusion, restart and cleanup. `live/proof.rs:112-122` still checks quiet and PID disappearance in one `until` call with the unchanged 20 s polling bound (`live/fixture.rs:238-247`).

No further fixture repair requested. Require passing exact-SHA CI before landing. The coordinator retains the 032-321 paired benchmark from R2 (TS `ace84ed8f3` vs repaired Rust, `ref,wt-3,wt-6` and separate `size-l`, 24 steps, 3 repeats, code, coverage and oxlint). This test-only delta changes no performance path.
