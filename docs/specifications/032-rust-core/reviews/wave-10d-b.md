# Wave 10d-B independent review: 032-328 through 032-333

**Verdict: FAIL `73ea9d24322c59e26d3a49693a6dca21a181446b`.** 1 proven blocker, 1 should-fix, 0 nits. The new Git fixture cannot compile on macOS.

## Verification

Clean worker checkout at the requested `cand/032w10d-b` commit. Reviewed `d6211b1ca3..73ea9d2432` only. Wave 10d-A and its accepted completion rule were not re-reviewed. Commands below use `export GIT_NO_REPLACE_OBJECTS=1 PATH="$HOME/.cargo/bin:$PATH"` and `sq=$HOME/.codex/plugins/data/squeal-hearsay/bin/squeal`. Output excerpts:

```text
git rev-parse HEAD
73ea9d24322c59e26d3a49693a6dca21a181446b
git diff --shortstat d6211b1ca3..HEAD
41 files changed, 1224 insertions(+), 244 deletions(-)
git diff --check d6211b1ca3..HEAD
git diff --exit-code d6211b1ca3..HEAD -- rust/Cargo.lock rust/Cargo.toml rust/crates/squeal-daemon/src/writer/ test/contracts/hooks-before/vectors.jsonl src plugins
# both exit 0, no output
node -v
v26.13.0
pnpm install --frozen-lockfile
Done in 413ms using pnpm v12.15.0
pnpm run lint
Checked 5519 files in 2s. No fixes applied. Found 3 warnings. Found 2 infos.
GOMAXPROCS=2 pnpm run typecheck
$ tsrs --fast --noEmit
GOMAXPROCS=2 pnpm run build && git status --short
# exit 0, no tracked drift or untracked files
"$sq" checks
# default tests after edits; not Rust, typecheck or build
"$sq" status --wait 60000 $(git diff --name-only d6211b1ca3..HEAD -- test | grep -v README.md)
Named test files at revision 9: no known failures; 5 test files, each with a current result, after 2.4 s.
"$sq" status --wait 60000
Returned on quiet: the edits since revision 9 affect no test file, at revision 9 after 1.6 s
```

Lint messages are outside the diff. The first path wait including `ps-model/README.md` timed out during discovery. The second returned 3 for the unmatched README. The five current files were `hooks-before`, `ps-model`, `ps-snapshot`, `ci-shard` and `version-sensitive`. Two unrelated files remained unknown (`test/bench/paired-report.test.ts`, `test/checkout/left-under.test.ts`), zero running or queued. No local full suite.

```text
cd rust
rustc -V
rustc 1.100.1 (20ddd0171 2026-11-25)
cargo fmt --check
# exit 0
cargo tree --locked -p squeal-cli | grep -E 'squeal-(daemon|engine)|openssl-sys|native-tls|rustls v'
│   ├── rustls v0.23.49
"$sq" hold -- cargo test -j 2 --locked -p squeal-exec --test collect -- sigpipe_ output_after_sigterm
"$sq" hold -- sh -c 'trap "" PIPE; SQUEAL_NODE="$HOME/.nvm/versions/node/v22.19.0/bin/node" cargo test -j 2 --locked -p squeal-exec --test collect -- sigpipe_ output_after_sigterm'
# each: 3 passed; 0 failed; 0 ignored; 11 filtered out
```

Exact-commit CI: `gh run list --commit "$(git rev-parse HEAD)" --json databaseId,name,status,conclusion` and `gh run view 50267910386 --json jobs`:

- Rust `50267910386` **failure**. Ubuntu x64 `155042522045` and ARM `155042521416` succeeded. macOS 26 `155042522473` failed allocator Clippy before tests (B1).
- Private material `50267910757` succeeded. CI `50267910472` and Rust parity `50267910571` were in progress at review. No pass claimed for those runs.

## Blocker

### B1 (proven, 032-329): the FIFO constructor is unavailable on Apple targets

`rust/crates/squeal-daemon/tests/hook_presence/git_stub.rs:3,58` imports and calls `rustix::fs::mkfifoat` unconditionally. `rustix` 1.1.6 `build.rs:143-146` sets `apple` for macOS. Its `src/fs/at.rs:505-514` excludes the function on `apple`. The same file is compiled via `tests/launch/entry.rs:19` and `tests/hook_presence/mod.rs:87`. Both the daemon library tests and `hooks_and_settlement` fail. This breaks spec 032 D2 and the wave's required allocator Clippy check, not just a flaky assertion.

```text
gh api --allow-escape-sequences repos/hearsay-tools/squeal/actions/jobs/155042522473/logs
Run cargo clippy --locked --features squeal-daemon/daemon-allocator --all-targets -- -D warnings
error[E0432]: unresolved import `rustix::fs::mkfifoat`
 --> crates/squeal-daemon/tests/hook_presence/git_stub.rs:3:29
error: could not compile `squeal-daemon` (lib test) due to 1 previous error
error: could not compile `squeal-daemon` (test "hooks_and_settlement") due to 1 previous error
Process completed with exit code 101.
```

Independent Linux reproduction, compiling only the candidate import against Apple-target metadata from `rust/` (no macOS linker needed):

```sh
cargo check --locked --offline -j 2 -p rustix --target aarch64-apple-darwin
d=target/aarch64-apple-darwin/debug/build
sed -n '3p' crates/squeal-daemon/tests/hook_presence/git_stub.rs |
  rustc --edition 2024 --target aarch64-apple-darwin --crate-type lib --emit metadata -o /dev/null \
    $(printf -- '-Ldependency=%s ' "$d"/*/*/out) --extern rustix=$(echo "$d"/rustix/*/out/librustix-*.rmeta) -
```

`cargo check` succeeded. The first attempt to find metadata in `debug/deps` found no file. With the actual location above, `rustc` exited 1: `error[E0432]: unresolved import rustix::fs::mkfifoat`, `no mkfifoat in fs`.

**Repair:** replace the import and creation call with a checked `Command::new("mkfifo")` using `-m 600` and the scratch path (precedent: `squeal-lint/tests/lint/pass/sources.rs:98`). Keep the reader ready before the marker, the bounded driver, release only on contention and the never-released timeout control. Do not skip macOS, add unsafe code, or extend the one-second clock. Recheck both compilation paths and run `slow_record_cannot_invalidate_fast_during_git` and `git_timeout_retains_mark` on macOS as well as Linux.

## Should-fix

**S1 (plausible regression blind spot, 032-330):** `squeal-daemon/tests/service/fast/peer_git.rs:47-76` now waits for `after_git`, which is called **after** `progress.probe` returns (`src/service/hooks/peer_fast.rs:139-148`). The base script held `status` while the test attempted Prompt or RecordWait. Today those operations cannot overlap the probe. Reentry and single-probe assertions still hold, but a future change holding peer exclusion only around Git could escape them. Wave 7 row 032-224 requires Git outside Call. The current implementation does release Call and the old script could itself time out, so this is not evidence of a product failure. Keep the deterministic reentry gate and add an independent bounded assertion at probe entry that the peer is available, without charging real Git time for a scheduling wait.

## Nits

None.

## What fits

- **032-328:** `turn_epoch` isolates before setup, retains both immediate reopens and proves live contention with `WouldBlock`. Fixed-clock envelope checks cover 1, 120000, 120001 and 121000 ms. Real bad frames have fresh servers, zero handler calls and decoded unexpected replies. A separately occupied shutdown lane returns Busy. Only the test read loops on exact code 5, up to 250 ms, through validated read-only `snapshot`. Production `NOFOLLOW`, single-shot `snapshot` and pre-callback 261-only recovery remain intact.
- **032-329:** The real Delay, unlocked entry and Slow commit precede Fast reentry. At 499 ms the delay is 1 ms. At 500 ms no record gives Block/one hold, versus Silent/zero holds with the actual record and handoff. Deterministic Git logs, real unborn-HEAD smoke and timeout retention are distinct. B1 prevents exercising them on Darwin.
- **032-330:** Both test clocks are thread-local. Lookup records the matching lifetime before mapping, and the registry records the Active branch. Poll with 1900 ms left is not expiry. Cancel has 1800 ms left. Tests distinguish 1499/1500 ms pending, 1999/2000 ms IDs, a spent token and expired Prepare. No production deadline changed.
- **032-331:** The new `socket-name-order` input creates `fedc…` before `0123…`; both discovery outputs expect the opposite. Only the replay input order changes, not the output comparator. The other-user host inherits the busy fixture. BEFORE preserves the vector prefix, ordered control lines, line count and trailing newline. Filtered generation cannot silently replace the whole file with a sparse subset.
- **032-332:** The opt-in one-shot kit callback gates send until pending is observed. Successful enqueue is timestamped before the original 500 ms expiry. The inverse schedule tests immediate revocation. Healthy, image mismatch and revocation outcomes remain distinct. The mounted-install test and real Git timeout remain unchanged. The native PIPE child reports `-1/EPIPE` independently of exit, signal and stdout, with both Node policies and dispositions.
- **032-333:** The Darwin fixture supplies `ps` via the existing `env` lookup and checks two samples. The Docker pipe stays real, with the original upper bound and a new lower bound. The live smoke is unchanged. Diagnostics use the same collector limits and output conversion, distinguish signal from exit (the collector does not expose a signal number), and omit table data. The startup child checks the pending signal before unmasking; immediate forwarding still requires 37, no signal requires 43. The existing `pending_handoff` unit test forces pre-publication at the wrapper.

No new Rust unsafe allowance, manifest or lock change, global sleep, blanket retry, reduced parallelism, normalized output sorting, relaxed Vitest timeout or CI-specific product budget. The daemon seams are test-only. Engine tracing is opt-in. No D3 or D15 exception requested.

## Closeout

Coordinator-supplied Linux worker evidence, not independent reruns of the integrated commit: 328 reported 50 each for LOCK/WIRE and 50 per Node order for the private waiter. 329 reported 250/250 across five targets, 330 200/200 across four. 331 reported 50 each per Node with matching regenerated PS bytes and rejected order/byte tampering. 332 reported 550/550 across 50 rounds and no shared fixture lock found for mounted install. 333 reported 100 per target including live smoke and a blocked Docker negative control. Those runs do not establish Darwin compatibility. No paired step 6c job was dispatched: fixtures, test hooks, optional kit observation and Darwin failure diagnostics, not a shipping daemon policy change.

Do not land this SHA. Repair B1, retain the guardrails and re-review the new SHA against this report and the delta. Require passing exact-commit CI including macOS 26 before closing 032-333. No board, spec, product or test changes in this review.
