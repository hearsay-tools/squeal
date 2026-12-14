# Wave 7q-a R2: 032-267 to 032-269

PASS 6bc604c9dc0b6dab0002f4606cefe1aed7fecdf8

Zero blockers, should-fixes or nits. Both [R1](wave-7q-a.md) blockers closed. Scope: the [repair brief](../tasks/wave-7q-a-repair.md) and `git diff ac61dff481..6bc604c9dc` only.

## Verification

`export GIT_NO_REPLACE_OBJECTS=1`. `git rev-parse HEAD origin/cand/032w7qa-r2` printed the verdict SHA twice. `git diff --shortstat ac61dff481..HEAD`: 7 files changed, 195 insertions, 17 deletions. `git diff --check ac61dff481..HEAD` and `git status --short` empty before filing.

- `gh run list --commit $(git rev-parse HEAD)` and `gh run view <id> --json headSha,headBranch,attempt,status,conclusion,jobs`: all three runs on this SHA, attempt 1. Rust 49275964569 and Private material 49275964573 successful, including board layout. Rust parity 49275964577 in progress: CLI, probes, host, shims, engine and clone daemon passed. Native hook processes still running. No ordinary TypeScript CI run listed.
- Linux x64, Node 26.13.0, pnpm 12.15.0. `pnpm install --frozen-lockfile` succeeded. `pnpm run lint`: 5483 files, 3 warnings, 2 infos, no fixes. `pnpm run typecheck`: exit 0. `pnpm run check:board`: 161 files, 333 open and Triage rows, ok. In a temporary `git clone --shared --no-checkout . <temp>` at `git checkout --detach <verdict SHA>`, verified HEAD, repeated frozen install and ran `pnpm run build`: exit 0, `git status --short` empty before and after.
- `~/.codex/plugins/data/squeal-hearsay/bin/squeal checks`: 0 test files listed. `status --wait 60000` twice on both changed CLI Rust files and daemon `tests/invocation/slow.rs`: revision 0, remote dormant, selection unknown, no verdict. Ran the focused tests under `squeal hold --`. After drafting, path-specific status still had no verdict. Unfiltered `status --wait 60000` returned on quiet: no test affected at revision 1. No local full suite.
- From the root with Node 22.19.0 first on PATH: `SQUEAL_BIN=$PWD/rust/target/debug/squeal pnpm exec vitest run test/contracts/cli/cli.parity.test.ts`: 277 passed under the unchanged D7 gap list. Not a claim that known gaps match.
- No launcher benchmark job or result. The public launcher still runs TypeScript. The paired comparison remains [Wave 10](../status.md). No performance claim.

In `rust/`, `SQUEAL_BIN` unset, `SQUEAL_NODE` 26.13.0 and `SQUEAL_PEER_NODE` 22.19.0 for tests and Clippy:

```sh
c=~/.cargo/bin/cargo
"$c" fmt --check                                      # exit 0
"$c" tree --locked -p squeal-cli --depth 1            # worktree, no daemon or hooks
"$c" test --locked -j 2 -p squeal-cli                  # 8 unit + 7 ps + 3 version passed
"$c" test --locked -j 2 -p squeal-daemon --features daemon-allocator \
  --test invocation --test pair -- --test-threads=2   # 29 + 11 passed
"$c" clippy --locked -j 2 -p squeal-cli -p squeal-daemon \
  --features squeal-daemon/daemon-allocator --all-targets -- -D warnings  # exit 0
"$c" clippy --locked -j 2 -p squeal-daemon --all-targets -- -D warnings  # exit 0
```

## Blockers closed

**B1 [verified].** `squeal-cli/src/main.rs:32-40,85-96` converts OS arguments without loss. A failed conversion and an unsupported command use the same refusal. Valid UTF-8 reaches the same `run` arms with identical strings. `tests/version.rs:32-64` compares both processes. Independently probed `rust/target/debug/squeal hook --scratch $'/tmp/\xff' codex session-start` via Python `subprocess.run` with raw bytes, then `/missing` and `/tmp/猫`. All three returned `(2, b'', stderr)` with exactly:

```text
b'squeal: this build answers only --version, pathless code and pathless status (spec 032 D10)\n'
```

`--version` returned `(0, b'0.1.812\n', b'')`. No hook dispatch restored.

**B2 [verified gate, R1 cause unknown].** Rust passed fmt, Clippy and tests on `ubuntu-24.04` (151606114948), `ubuntu-24.04-arm` (151606114384) and `macos-26` (151606114846). `gh run view 49275964569 --job 151606114846 --log`: daemon library `260 passed; 0 failed; 125 ignored`. `slow_record_cannot_invalidate_fast_during_git`, `registered_fast_rotates_then_offers_only_on_the_original_epoch` and `retired_epoch_and_arriving_engine_cannot_resume_fast` each printed `ok`, as did both new regressions. No matrix, deadline or Fast fixture changes. This closes the failed gate, not the cause of the earlier failures.

## Should-fix closed

**S1 [verified].** `squeal-daemon/tests/invocation/slow.rs:27-78,171-199` decodes the unguarded Slow Admit and checks the stamp and Prepare before signalling its PID over a separate datagram socket. The child sends no reply byte. This selects `private_slow` and the cancellable poll in `src/socket/pair.rs:68-91`. The test requires return within one second of cancellation against a five-second entry budget, `Miss`, no output or verdict and exactly `start` in the append-only trace.

`strace -f -tt -e trace=execve,poll,ppoll,wait4,waitid,shutdown,sendto,recvfrom,write,read,kill <invocation-test-binary> --exact join::private::slow::cancellation_stops_the_first_byte_wait_and_reaps_the_direct_child`: one pair request. The PID datagram arrived during the parent's 25 ms `POLLIN` wait. The child read EOF, not another frame. No second admission or vote. The parent reaped that direct PID, then `wait4(..., WNOHANG)` returned `-1 ECHILD`. The test passed.

## Nits closed and inputs for 7q-b

**N1 and N2 [verified].** `src/socket/native/NOTES.md:11-13` links to the existing native admission heading. `src/invocation/native/mod.rs:203-227` checks the redirect, finishes the pair and sends one `ResumeSlow` to the named Ready owner. The active board at lines 14 and 21 retains `squeal-worktree` for `squeal-cli/src/status.rs:9` and points to the existing `squeal-daemon/src/bin/squeal_dev/hook/NOTES.md`.

Keep this cancellation case when merging targets. Preserve the checked redirect, clean exit, original Prepare and deadline, and no retry on ambiguous loss. R1's other slice inputs stand. Check the unfinished parity run before landing.
