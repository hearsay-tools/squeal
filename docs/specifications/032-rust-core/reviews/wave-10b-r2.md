# Wave 10b R2: idle wake, command drain and fixture readiness

**PASS 33bdbe535e30c6480b06b4c2e17a3474006f1f42**. Zero blockers, zero should-fix, zero nits. Both [R1 blockers and S1](wave-10b.md) are closed. No D15 exception.

## Verification

`GIT_NO_REPLACE_OBJECTS=1`. Full slice from `dfe3a5ba70ddd099be6cc885c5a8ca3c6b5fb625`. Narrow [repair review](../tasks/wave-10b.md) of `1c4c923db09845910641b5476294c5071b3afa5e..33bdbe535e30c6480b06b4c2e17a3474006f1f42`. Two documentation commits, two product files and four test files. Before adding this review:

```text
git rev-parse HEAD origin/cand/032w10b-r2
33bdbe535e30c6480b06b4c2e17a3474006f1f42
33bdbe535e30c6480b06b4c2e17a3474006f1f42
git ls-remote origin refs/heads/cand/032w10b-r2   33bdbe535e30c6480b06b4c2e17a3474006f1f42
git diff --check dfe3a5ba70..33bdbe535e            empty, exit 0
pnpm install --frozen-lockfile                    done, pnpm 12.15.0
pnpm run check:board                              161 files, 336 open and Triage rows, ok
pnpm run check:private                            4501 added lines in 76 files, ok (local denylist empty)
pnpm run lint                                     5499 files, 3 warnings, 2 infos, exit 0
pnpm run typecheck; pnpm run build                both exit 0
git status --porcelain                            empty
```

Full range: `git diff --name-only` empty for `src/`, `plugins/`, `rust/Cargo.lock`; no additions matching `:(glob)**/tests/*.rs`. Workspace `unsafe_code = "deny"` intact, no added unsafe code. `cargo tree --locked -p squeal-cli` showed rustls 0.23.49, no daemon or engine. No openssl-sys, native-tls, aws-lc-rs, tokio, reqwest or hyper in the lock.

Clean shallow checkout of the exact SHA on disposable Linux x64 boat.dev. From `rust/`, Cargo 1.100.1, dev/test debug info off, debug assertions on. Each column puts that Node first on `PATH` and in `SQUEAL_NODE`, the other in `SQUEAL_PEER_NODE`. `SQUEAL_REAL_HOSTS=1`. Counts are passed cases, not totals including ignored tests.

```text
C=~/.cargo/bin/cargo; T="$C test --locked -j 2"; S=--test-threads=1
A="$T -p squeal-engine --test assembly"; D="$T -p squeal-daemon --features daemon-allocator"
$C build --locked -j 2 -p squeal-cli --bin squeal                 exit 0 (setup)
                                                                26.13.0   22.19.0
$C fmt --check                                                   exit 0    exit 0
$C clippy --locked -j 2 -p squeal-states -p squeal-hooks -p squeal-scheduler -p squeal-engine -p squeal-daemon --features squeal-daemon/daemon-allocator --all-targets -- -D warnings
                                                                 exit 0    exit 0
$A --lib (library + assembly)                                     14+50     14+50
$A -- --ignored groups:: cancel:: remote::routing:: kit:: $S      49/51     49/51
$A -- --ignored cancel::pytest_stop cancel::routed_pytest_stop $S   2/2       2/2
$D --bin squeal-dev --test hook_protocol -- $S                    14+62     14+62
$D --lib -- --ignored fast::live::envelope:: $S                      12        12
$D --test store_and_engine -- --ignored remote:: $S                   15        15
$D --test hook_process -- --ignored history::idle:: $S                9         9
```

Both initial assembly failures per order stopped at `tests/assembly/cancel.rs:233` before execution: `Python 3.13 is absent from uv's managed Pythons`. After `uv python install 3.13` (3.13.14), the two named cases passed per order on the same clean SHA. All 51 covered per order, not a single green invocation.

`squeal status --wait 60000` on the slice paths selected only `test/policy/board-layout.test.ts`, current. No Rust or shim verdict. Unscoped wait returned quiet at revision 8, zero known failures, one of 2893 unknown (lookup-only `test/checkout/left-under.test.ts`). The review file itself selected no test. No local full Vitest suite.

`gh run list --commit <sha>` and `gh run view <id> --json headSha,status,conclusion,attempt,jobs`: exact SHA, attempt 1. Rust `49793183030` passed Ubuntu x64, Ubuntu ARM and macOS 26. Private material `49793183068` passed. Rust parity `49793183288` still in progress at review, engine host step passed. No TypeScript CI listed.

## Blockers closed

**B1, 032-310, `6798f673ae`.** `squeal-daemon/src/bin/squeal_dev/hook/provider/wait.rs:63-150` checks the same turn, harness and idle scope in one read-only Main snapshot. A missing, moved or settled sibling cannot clear the accumulated need for a producer. A temporarily withdrawn key is not a witnessed rekey. With unresolved work, the hint reads full history and plans outside Main with `test_news::read`, empty temp roots, `news::plan` and the same delta fields as `consumers::idle::scoped`. `Idle::waited_for` checks eligibility, not the history-only trim. The hint never pays, trims or makes a current claim.

`after_launch` retains the original cutoff, cancellation, policy and Ready identity checks. The two seconds after the news deadline remain for Seen only. Pings do not repeat Stats. Selection takes Stats once and the caller sends one Admit with the original expected stamp and generation. Admission still replans.

`tests/hook_process/history/idle.rs` observes the read-only launch probe with inotify between busy claims. With tier size one, a current passing `a` before shutdown leaves `x` owed through peer Ready and separate root registration. The second start of `x` matches the saved key. In reverse order, `x` wakes the waiter with `a` still running behind its closed gate. Both orders assert exit 2, empty stdout, exact stderr and payment. Broken stderr in the pass-first and single-file cases leaves the original idle state and PASS view unchanged. The competitor stays silent.

**B2, 032-314, `33bdbe535e`.** `squeal-engine/src/assembly/run/flight.rs:48-56` iterates both slots. `Result::and` evaluates the next `Flight::cancel` even after an error and retains the first error. A terminal edit awaiting ack or an existing cut is a no-op for that flight only. `cancel_with` still selects the foreground and `cancel_tier` still selects by id. The first-error path was checked by inspection, not fault injection.

Each flight keeps its host, Stop receipt and two-second default grace. Protocol 1 still submits stop and signal before waiting. Routed `after_run` captures the report before close. Loss bars publication without discarding raw evidence. The writer still requires the exact token before `accept_results` retires the pass and advances its sibling.

Both new `tests/assembly/groups.rs` cases keep the gates closed, reject a second slow cut and wrong acks, then verify both files, two `Cancelled` batches and two `Some(Stop)` receipts. One starts with the edit already awaiting ack. The daemon's `tests/registration/remote.rs` uses a real held `exec-begin` and its status request. Distinct Vitest PIDs both record `squeal-cancel` without manual release. Placement returns local, the hold remains, execution stops, capacity returns, neither file is current and no loss or problem is reported.

## Should-fix closed

**S1, 032-313, `2c38b5448b`.** `squeal-daemon/tests/service/fast/envelope.rs:77-109` waits for fresh inventory containing `y`, then requests only `x` under one fixed deadline. Only `ErrorKind::Other` with exactly `not ready to request tests` permits another attempt. The local `request_local` guard in `squeal-engine/src/assembly/groups.rs:33-36` precedes enqueue and promotion. Lost responses and other errors fail the test. No Groups replay. Both widths (8000 and 210_000) still check the display, rejected and accepted votes, Main payment and hold counts. The separate writer checks remain intact.

## Nits and scope

None. R1's conclusions for 032-311, 032-312 and the 032-313 product and host evidence stand. No new host timing claim.

## Next inputs

Require green exact-candidate CI before landing. Retain the original Wait budget and one admission. For a command hold, stop all flights before waiting for `!executing`; commit each write before its exact ack.

Performance remains unverified on this SHA. The Wave 10 coordinator owns the pending 10c-2 comparison (032-319 through 032-322): TS 0.1.812 versus integrated release Rust on quiet boat.dev, `ref`, `wt-3`, `wt-6` three times with code, coverage and Oxlint, plus `size-l`. Repeat R1's release OpenCode timing and 155000 process case without relaxing 500 ms. No paired benchmark run in this review.
