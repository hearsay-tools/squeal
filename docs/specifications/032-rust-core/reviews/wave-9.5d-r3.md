# FAIL 2479a1aeba1829c9f27c56dc3ae2028f39aec42b

`cand/032w9.5d`, narrow R3. **One proven blocker (032-302), zero should-fix, zero nits.** R2-B1 is only partly fixed. A live pytest peer can confirm an old pass after a dependency change that makes the test fail. R2-B2 through B5, G1 and the requested forced-error path of N1 hold. Rust parity also failed twice at a previously reported assertion.

## Verification

`GIT_NO_REPLACE_OBJECTS=1`. Independent worktree and isolated Linux x64 boat.dev checkout. Both clean at the candidate before and after verification. [R2](wave-9.5d-r2.md) `cffe733a55`, [repair brief](../tasks/wave-9.5d-repair-r2.md) `61aca6b45b`.

```text
git rev-parse HEAD origin/cand/032w9.5d    both 2479a1aeba1829c9f27c56dc3ae2028f39aec42b
git diff --shortstat 743e1a9141..HEAD     166 files changed, 14908 insertions(+), 599 deletions(-)
git diff --shortstat 4e8978c7db..HEAD     21 files changed, 1020 insertions(+), 168 deletions(-)
git diff --shortstat 61aca6b45b..699ff58553   18 files changed, 831 insertions(+), 167 deletions(-)
git diff --check 743e1a9141..HEAD         exit 0
git diff --name-only 743e1a9141..HEAD -- src plugins   (empty)
pnpm install --frozen-lockfile            exit 0, pnpm 12.15.0
pnpm run check:board                      161 files, 326 open and Triage rows, ok
pnpm run check:private 743e1a9141          14908 added lines in 166 files, ok (local denylist empty)
pnpm run lint                             exit 0, 5491 files, 3 warnings, 2 infos
pnpm run typecheck                        exit 0
pnpm run build                            exit 0
git status --short                        (empty)
cd rust                                   ~/.cargo/bin/cargo 1.100.1, dev/test debug info off
cargo fmt --check                         exit 0
cargo clippy --locked -j 2 -p squeal-wire -p squeal-remote -p squeal-scheduler -p squeal-engine -p squeal-daemon -p squeal-cli --all-targets -- -D warnings   exit 0
cargo clippy --locked -j 2 -p squeal-daemon --features daemon-allocator --all-targets -- -D warnings   exit 0
cargo build --locked -j 2 -p squeal-cli    exit 0
```

`cargo tree --locked -p squeal-<crate>` for `cli`, `daemon`, `engine`, `remote`, host and `--target` each of `{x86_64,aarch64}-unknown-linux-musl` and `{x86_64,aarch64}-apple-darwin`: 20 successes. No daemon or engine in the CLI trees. No `openssl`/`openssl-sys`, `native-tls`, `aws-lc`, `tokio`, `reqwest` or `hyper`. Dependency checks, not cross-builds.

Each of Node 26.13.0 and 22.19.0 with real and symlinked `TMPDIR`, distinct scratch `HOME`, `SQUEAL_NODE` at that version and `SQUEAL_PEER_NODE` at the other. **All four cells** returned these counts with no failures:

```text
cargo test --locked -j 2 -p squeal-wire   17 + 3 + 5 + 1 + 4 passed, 3 ignored
cargo test --locked -j 2 -p squeal-wire --lib client::bundle -- --ignored   3 passed
cargo test --locked -j 2 -p squeal-remote --test remote   366 passed
cargo test --locked -j 2 -p squeal-engine --test assembly   42 passed, 82 ignored
cargo test --locked -j 2 -p squeal-engine --test assembly -- remote --include-ignored --test-threads=1   21 passed, 103 filtered out
cargo test --locked -j 2 -p squeal-daemon --features daemon-allocator --test store_and_engine --test daemon_service -- remote --include-ignored --test-threads=1
  daemon_service 3 passed, 152 filtered out; store_and_engine 16 passed, 145 filtered out
cd ..
SQUEAL_BIN=$PWD/rust/target/debug/squeal pnpm exec vitest run test/contracts/cli/   5 files, 293 passed
```

- `squeal checks`; `squeal status --wait 60000 $(git diff --name-only 743e1a9141..HEAD)`: first wait timed out during listing. Second wait at revision 0 selected `test/policy/board-layout.test.ts`, current. Exit 3, no Rust closure. Worktree: 0 known failures, 1 unknown of 2892. No local full suite.
- `gh run view <id> --json headSha,status,conclusion,attempt,workflowName,jobs` on the exact SHA: Rust `49656940346` attempt 1 passed Ubuntu x64, Ubuntu ARM and macOS 26. Private material `49656940329` attempt 1 passed. **Rust parity `49656940237` attempts 1 and 2 failed.** `gh run view 49656940237 --attempt <n> --log-failed`: both failed `live::proof::linked_worktrees_survive_owner_loss` at `rust/crates/squeal-daemon/tests/live/proof.rs:104`, `!children::process(host).try_exists().unwrap()` immediately after quiet. Also recorded in [9c R4](wave-9c-r4.md) and [9.5c R1](wave-9.5c.md). This is ordinary JS retirement, not the dormant listing handshake. No new cause proven here. Exact passing CI is still required.
- Step 6c: daemon/store/scheduler, slice base `743e1a9141`, candidate `2479a1aeba`. No paired benchmark job or scorecard supplied. Unverified, not a blocker. D12's tuned TypeScript comparison is Wave 10.

## R3-B1. The live peer confirms a stale pytest pass (R2-B1, proven)

`rust/crates/squeal-engine/src/assembly/host/routed/native.rs:63-71,189-226`. The live branch calls `Environment` again on the same host. The real adapter returns its **cached** hash. `src/runners/pytest/adapter.ts:272-281,310-328` checks the install on `recheck`, not on an ordinary environment request. `src/core/runner-host/host.ts:478-491` dispatches those separately. `rust/crates/squeal-remote/src/lane/planning.rs:198` explicitly excludes `Recheck` from remote planning. In contrast, `squeal-engine/tests/assembly/remote/peer.cjs:41-48,125-126` rereads `py-hash` on every environment request. Its passing regression does not prove live withdrawal.

Independent `rustc --edition 2024 --test` driver outside the checkout, linked against the candidate test build. Use `Scratch`, `result` (including ack) and the loopback SSH script from `squeal-engine/tests/assembly{.rs,/remote.rs}` (`routed_remote_planning_runs_the_bundle_in_an_isolated_tree`). Only the transport is simulated. The remote tree runs the actual 0.1.812 bundle. Set `runners: ["pytest"]`, `lanes: "all"`, `planning: "remote"`, `environmentMode: "remote-key"`, `whenLost: "not-run"`, disk check off. Project `py` points at a scratch virtualenv outside the repository, Python 3.12.3, pytest 9.2.0, `six==1.17.0`. `test_sample.py` contains `def test_sample(): import six; assert six.__version__ == '1.17.0'`. No worktree edits after startup.

```text
Node 22.19.0: revision 0, Accepted, remote Some("fake"), Pass
confirm_inputs(1001)                         Ok(true)
uv pip install six==1.16.0 in the peer venv   - six==1.17.0, + six==1.16.0
confirm_inputs(1002)                         Ok(true), current=true ready=true
quiet()                                      Ok(true)
result at 30000                              new key? true, new outcome Fail
```

Node 26.13.0 also confirmed the previous key after adding `six` and changed the key in quiet. A separate direct wire control on Node 26 added `attrs` to the environment: `Environment` returned hash prefix `a6d73e48` before and after installation, `Recheck` returned `recreatedProjects: ["py"]`, then `Environment` returned `1fdce07c`. This is a D15 provenance failure, not a JS formatting difference.

**One-owner fix:** obtain a fresh peer proof before confirming a live result. For example, recheck and read the environment on the same verified remote session, failing closed on changed project, loss, local substitution or deadline. Merely calling `Runner::plan(Recheck)` would not reach that peer. Keep comparison off the owner and outside SQLite transactions. Regress the cached reply through results ack and live confirmation, preferably with the real bundle. Require withdrawal before quiet, then a different key and the failing result. Preserve the unchanged, quiet and native fallback controls.

## What fits and inputs for the next review

- **R2-B1 controls:** `plan.rs` excludes non-JS hosts from JS install roots. The forbidden-Python fixture confirmed unchanged inputs after ack, kept the key through quiet, reconciled current, and never started local Python. Quiet uses a fresh peer. In a separate Node 26 offline `whenLost: "local"` driver, native fallback passed with `remote: None`, confirmed unchanged, then changing `six` from 1.16.0 to 1.17.0 returned `Ok(false), current=false ready=false`.
- **R2-B2:** `Dormant::configure` treats absent lanes as neutral, not a mismatch. A remote-key lane still needs verified machine evidence. The mixed and local-only daemon tests each checked a stored hit with no host or extra run and a miss with one new result, without entering SSH. Verified-machine, disabled listing and wake/install fences passed.
- **R2-B3:** `Client::start_interruptible` checks stop while waiting in 5 ms intervals and retains the normal protocol/version validation. Dropping its channel wakes the pump. The owner polls listing, wake signals it, and shutdown drains against the remaining shared budget. Both `exec /bin/sleep 8` cases proved the PID live and lock held first, then PID gone and lock reacquired within 2 s. The separate writer-during-SSH test passed.
- **R2-B4:** the registered Vitest planning adapter now intersects group and slow as well as fast tiers. `Pool::bind` still filters by runner and configured lanes. `first_connect` sees the counted adapter, not per-pass instances. No change to exec-only reach. Both tier-only walks, eager and on-demand wait, reached `b` after `down`, stayed on refusal without spill, held one slot and left zero after shutdown.
- **R2-B5 and N1:** `refresh_routes` checks tier and file before grants, without borrowing the fast grant as a fresh pass width. Automatic edit-group and continuous slow passed on `box` with no local offers and zero `Slow` asks. Local placement and fallback each held one local seat through the pending result and released it after ack. The forced group error produced `Crashed` with the supplied failure, closed the distinct pass PID and left the fast PID open. Slow cancellation passed. No claim of an end-to-end `beside:` producer, as noted in R2.
- **G1:** repository lint now exits 0 including `peer.cjs`. No additional regression found in the repair delta. Keep R2's settled findings closed. Re-review live peer confirmation and the fix delta on the next SHA, and obtain green exact-commit CI before landing.
