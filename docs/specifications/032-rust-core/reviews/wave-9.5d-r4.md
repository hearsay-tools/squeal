# PASS b7c6869eb3418c30c07d2c7394627ae308f47bbc

`cand/032w9.5d`, narrow R4, row 032-302. **R3-B1 closed. Zero blockers, zero should-fix, zero nits.** No regression proven in the six-file repair. One intermittent daemon coverage assertion below. This verdict does not replace passing exact-commit CI.

## Verification

`GIT_NO_REPLACE_OBJECTS=1`. Independent worktree and isolated Linux x64 boat.dev checkout. Both clean at the candidate before and after checks. [R3](wave-9.5d-r3.md) `86a0a10010`, [repair brief](../tasks/wave-9.5d-repair-r3.md) `fa7a7a31b0`. Tests `cb07b7ee37` precede implementation `f03f4055b2`.

```text
git rev-parse HEAD origin/cand/032w9.5d    both b7c6869eb3418c30c07d2c7394627ae308f47bbc
git diff --shortstat 2479a1aeba..HEAD     9 files changed, 291 insertions(+), 30 deletions(-)
git diff --shortstat fa7a7a31b0..f03f4055b2   6 files changed, 184 insertions(+), 29 deletions(-)
git diff --check                          exit 0, also 2479a1aeba..HEAD and 743e1a9141..HEAD
git diff --name-only 743e1a9141..HEAD -- src plugins   (empty)
pnpm install --frozen-lockfile            exit 0, pnpm 12.15.0
pnpm run check:board                      161 files, 326 open and Triage rows, ok
pnpm run check:private 743e1a9141          15169 added lines in 168 files, ok (local denylist empty)
pnpm run lint                             exit 0, 5487 files, 3 warnings, 2 infos
pnpm run typecheck                        exit 0
pnpm run build                            exit 0
git status --short                        (empty)
cd rust                                   ~/.cargo/bin/cargo 1.100.1, dev/test debug info off
cargo fmt --check                         exit 0
cargo clippy --locked -j 2 -p squeal-wire -p squeal-remote -p squeal-scheduler -p squeal-engine -p squeal-daemon -p squeal-cli --all-targets -- -D warnings   exit 0
cargo clippy --locked -j 2 -p squeal-daemon --features daemon-allocator --all-targets -- -D warnings   exit 0
```

`cargo tree --locked -p squeal-<crate>` for `cli`, `daemon`, `engine`, `remote` on host and `--target` each of `{x86_64,aarch64}-unknown-linux-musl` and `{x86_64,aarch64}-apple-darwin`: 20/20 with `rustls 0.23.49`. No `openssl`/`openssl-sys`, `native-tls`, `aws-lc`, `tokio`, `reqwest` or `hyper`. No engine or daemon in CLI trees. Dependency checks, not cross-builds.

Linux matrix: scratch `HOME`, real or symlinked `TMPDIR`, `PATH` and `SQUEAL_NODE` at the named version, `SQUEAL_PEER_NODE` at the other. Python 3.12.3, pytest 9.2.0 available offline through uv. Counts are passes unless marked.

```text
cargo test --locked -j 2 -p squeal-remote --test remote
cargo test --locked -j 2 -p squeal-engine --test assembly
cargo test --locked -j 2 -p squeal-engine --test assembly -- remote --include-ignored --test-threads=1
cargo test --locked -j 2 -p squeal-daemon --features daemon-allocator --test store_and_engine --test daemon_service -- remote --include-ignored --test-threads=1

Node     TMPDIR   remote   assembly (ignored)   assembly remote   daemon_service   store_and_engine
26.13.0  real       367       42 (83)                 22               3            15, 1 failed; rerun 16
26.13.0  symlink    367       42 (83)                 22               3            16
22.19.0  real       367       42 (83)                 22               3            16
22.19.0  symlink    367       42 (83)                 22               3            16
```

- **Coverage observation (proven failure once, cause unverified).** `squeal-daemon/tests/registration/remote_results.rs:92`: `remote::results::proven_coverage` read 0 rows, expected 1. The identical daemon command passed 3 + 16 on repeat. With `--test store_and_engine -- remote::results::proven_coverage --include-ignored --exact --test-threads=1` alone: 5/5 on this SHA and 5/5 on clean R3 `2479a1aeba`. This Node test uses the shared `peer.cjs`, but not the pytest admission or outcome branch. Its coverage payload is unchanged. A plausible ordering gap: lines 55-81 retire after observing main rows, while `squeal-daemon/src/journal/mod.rs:134-151` submits coverage separately after main commit. If repeated, trace retirement against that submission and check the coverage commit before teardown. No R3-B1 link established.
- `squeal checks`; `squeal status --wait 60000 $(git diff --name-only 2479a1aeba..HEAD)` twice: revision 0, `test/policy/board-layout.test.ts` current, no known failures. Exit 3: no closure for Rust or the review/brief. Worktree 1 unknown of 2892 (`test/checkout/left-under.test.ts`, lookup-only). The R4 document selected no tests. No local full suite.
- CI at 00:29 Europe/Warsaw on 2026-12-16: `gh run view <id> --json headSha,status,conclusion,attempt,workflowName,jobs` matched the full SHA above. Private material `49670651484` passed attempt 1. Rust `49670651482` attempt 3 in progress, Ubuntu x64 and ARM passed, macOS 26 pending. `gh run view 49670651482 --attempt <n> --log-failed` showed macOS failures in `slow_enters_during_fast_record_grace_before_end` and `slow_record_cannot_invalidate_fast_during_git` on attempts 1 and 2, also `registered_fast_rotates_then_offers_only_on_the_original_epoch` on attempt 1. Rust parity `49670651509` attempt 1 in progress. No causal link to this repair shown.
- Step 6c: slice base `743e1a9141`, candidate `b7c6869eb3`, daemon/store/scheduler. No paired job or scorecard supplied. Unverified, not a blocker. D12's tuned TypeScript comparison remains Wave 10.

## R3-B1: why the live proof now holds

- **Same listed session.** `squeal-remote/src/lane/lifecycle.rs:173-208` publishes only a compared session and marks remote planning unlisted until `TestFiles`. `lane/planning.rs:191-230` takes planning activity and snapshots that session, not a reconnecting `plan` call. It flushes pending invalidations, calls `Recheck`, then calls `Environment` only for valid unchanged replies. Recreation, relist or malformed invalidation stops the proof. `Session::call` checks loss, `down` retires the lost session, and the final pointer check rejects removal or replacement. The lifecycle test exercises unlisted, unchanged, recreated, relist, malformed and exit 255 with local fallback enabled. Ordinary `plan` can still fall back. The proof cannot.
- **Producer and deadlines.** `squeal-engine/src/assembly/remote/discover.rs:42-79` distinguishes an actual local answer from peer admission. `host/routed/native.rs:187-233` checks the same lane after the RPC and compares a single project, runner and adapter versions, resolved config (including the install hash), platform and architecture. Transport Node is not the native identity (D14). `host/admission.rs:85-137` runs comparison in a worker and rejects late, failed or mismatched replies. `confirm.rs:43-82` withdraws rather than confirming at expiry. `squeal-daemon/src/registration/drive/refresh.rs:41-84` polls before the evidence snapshot, not inside a SQLite transaction.
- **Independent failure probe.** External `rustc --edition 2024 --test` driver linked to the candidate assembly build. Node 26, `whenLost: "local"`, forbidden local Python, acknowledged peer pass and unchanged confirmation first. On the next `Recheck`, delaying the reply 1 s against a 250 ms deadline withdrew at 253 ms. Exit 255 withdrew at 25 ms. Reporting no recreation but changing the next environment hash withdrew at 35 ms. In all three, first poll returned `None`, final answer was false, `current=false ready=false`, no local Python marker.
- **Actual regression.** `src/runners/pytest/adapter.ts:272-281,310-328` checks the fingerprint on recheck, not on a normal cached environment read. `squeal-engine/tests/assembly/remote.rs:116-154` runs the real 0.1.812 bundle via loopback SSH. Only the external venv's `demo` metadata changes from 1 to 2. After result ack and unchanged confirmation, the next live confirmation withdraws current and ready before quiet, then accepts a different key and remote `PASS -> FAIL`. `remote/peer.cjs:116-139` now caches until recheck. `remote/routing/pytest.rs:5-83` also proves live withdrawal after quiet and reconciliation, before the next quiet, then a different key and `FAIL`. Unchanged quiet preserves the key, drift in quiet rekeys, remote and not-run avoid local Python, and the explicit offline local fallback confirms unchanged then withdraws on local install drift. All four cells ran these tests, including the ignored bundle tests.

## Inputs for the next wave

Keep R2 and R3's settled items closed. Preserve the listed-session proof and the caller's original absolute deadline. No D15 waiver or frozen-surface change. Require successful exact-SHA CI before landing.
