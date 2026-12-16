# Wave 10a R5: routed Stop delivery

**FAIL f6bfc90a2bab968e9908732eca000584f3c86373**. One proven blocker, zero should-fix, zero nits. Both [R4-B1](wave-10a-r4.md) reproductions pass, but the remote delivery claim is still wrong for a real stop-only adapter. R1 through R3 remain closed.

## Verification

`GIT_NO_REPLACE_OBJECTS=1`. Full slice `57f9610e95..f6bfc90a2b`. Narrow delta `a6bc971e04..f6bfc90a2b`: R4 review, repair brief, `73304892fa` and `f6bfc90a2b`. Abridged output on the clean candidate:

```text
git rev-parse HEAD origin/cand/032w10a-r5
f6bfc90a2bab968e9908732eca000584f3c86373
f6bfc90a2bab968e9908732eca000584f3c86373
git diff --check 57f9610e95..f6bfc90a2b   empty, exit 0
pnpm install --frozen-lockfile            Done, pnpm 12.15.0
pnpm run lint                             5495 files, 3 warnings, 2 infos, exit 0
pnpm run typecheck; pnpm run build        both exit 0
git status --short                        empty before and after verification
```

Node 26.13.0 for pnpm. `squeal hold` for local checks after install. In `rust/`, Cargo 1.100.1, `C=~/.cargo/bin/cargo`, `RUST_TEST_THREADS=2`, each Node first on `PATH` and set as `SQUEAL_NODE`. All commands exited 0 on both. Counts are passes per invocation.

```text
$C fmt --check
$C clippy --locked -j 2 -p squeal-remote -p squeal-engine --all-targets -- -D warnings
T="$C test --locked -j 2"                             26.13.0  22.19.0
$T -p squeal-remote --lib                                  0        0  (no tests)
$T -p squeal-remote --test remote                        368      368
$T -p squeal-engine --lib                                 14       14
$T -p squeal-engine --test assembly                       50       50  (105 ignored)
A="$T -p squeal-engine --test assembly -- --ignored --test-threads=2"
$A cancel::                                               17       17
$A kit::                                                   3        3
$A remote::routing::                                      20       20
```

`squeal checks` excludes Cargo. `squeal status --wait 60000 test/kit/{driver,plan,node-test}.test.ts test/version-sensitive.test.ts test/runners/boundaries.test.ts`: all five current at revision 7. Unscoped wait returned quiet, no known failures, zero running or queued. One of 2893 unknown, lookup-only `test/checkout/left-under.test.ts`. The review file itself selected no test at revision 8. No local full Vitest suite.

`gh run list --commit <sha>` and `gh run view <id> --json name,headSha,status,conclusion,attempt,jobs`, exact SHA, attempt 1: Rust `49744601513` passed (Ubuntu x64 and ARM, macOS 26), Private material `49744601360` passed, Rust parity `49744601307` still running at inspection. No TypeScript CI run listed.

No changes to root `src/`, `plugins/` or `rust/Cargo.lock`. No new `:(glob)**/tests/*.rs` binaries or added unsafe code. Workspace `unsafe_code = "deny"` intact. `$C tree --locked -p squeal-engine -p squeal-remote -e normal`: `rustls v0.23.49`, no `openssl-sys` or `native-tls` in the lockfile. Process 6c benchmark unverified, planned in 032-319..322: boat.dev, TS 0.1.812 (`ace84ed8f3eb`) paired with release-built Rust, `ref`, `wt-3`, `wt-6` three times with code, coverage and Oxlint, plus `size-l`.

## Blocker

### R5-B1 (proven, 032-305): a signal receipt is credited to a Stop never sent

The [board](../../../board/active/032-rust-core.md) requires Stop to send both `stop` and `signal("stop")`. This is the delivery distinction in R4-B1, not a request for a new controller. The routing of the flags predates R5. **The new error is using the reply to the wrong controller as proof of Stop.**

- `rust/crates/squeal-engine/src/assembly/host/routed.rs:191-204,233` gives the flight `run.cancel`; `run.stop` belongs to worker shutdown. `host/mod.rs:200-209` sets only the former for `cancel_with(Stop)`.
- `rust/crates/squeal-remote/src/lane/submit.rs:27-35` therefore sends only `[id,"signal"]` during an ordinary cut. Its new callback records the boolean without the controller. `run/flight.rs:118-124,58-62` and `assembly/run.rs:246-249` return the requested cause `Some(Stop)` on that positive acknowledgement.
- `src/core/runner-host/host.ts:278-285,349-354` creates two different controllers. `true` means it found the run and aborted the named one. `src/runners/node-test/adapter-project.ts:214` uses only `runOptions.stop`, as do Jest and pytest. `tests/assembly/remote/peer.cjs:48,57-71` ignores the arguments and finishes on either request. That is why the positive fixture cannot detect this error.

**Reproduction.** External `rustc --edition=2024` probe linked to the clean assembly build. Use `tests/assembly.rs`'s `Scratch::new`, `until` and `pump`, and `tests/assembly/remote.rs::loopback(&t, "node-test")` with the actual 0.1.812 bundle. Direct control: `WorktreeEngine::start(t.reg(), Seed::default(), 0)`. Replace `a.test.mjs` with a node:test case that writes a `seen` marker, awaits `setTimeout` for 700 or 3500 ms, then writes `done`. Use absolute marker paths under the scratch directory outside `repo`. Enable the kit. Pump with elapsed milliseconds until `seen`, assert `cancel_with(Stop)` returns true, pump to result, read `take_kit_run()` and shut down. For the wire trace tee only runner-host stdin in the loopback SSH shim. The short case also reproduced without tee.

```text
Node      route      hold ms  ms to result  end/decision       delivered   done at ack
26.13.0   direct        3500            60  Cancelled/Cancelled Some(Stop)  no
22.19.0   direct        3500            61  Cancelled/Cancelled Some(Stop)  no
26.13.0   loopback       700           826  Completed/Accepted  Some(Stop)  yes
22.19.0   loopback       700           945  Completed/Accepted  Some(Stop)  yes
26.13.0   loopback      3500          2005  Lost/Stale          None        no
22.19.0   loopback      3500          2007  Lost/Stale          None        no
```

Both short remote runs had exactly one cancel frame: `{"id":19,"m":"cancel","a":[18,"signal"]}`. A whole file can legitimately win a race. Its acceptance is not the bug. The trace proves no Stop was sent, yet the kit says it was delivered. Both longer holds exceeded cancellation grace. The Node 22 trace also included a shutdown `stop` at retirement, too late to avert loss. As a diagnostic control, change only `"signal"` to `"stop"` on the shim's cancel line. Both holds then returned `Cancelled/Cancelled` without `done` (111/122 ms on Node 26, 118/123 ms on Node 22). This substitution is not the fix: Vitest needs the signal too.

**Repair and proof.** One owner should carry the engine's per-run Stop to the peer independently of worker shutdown. Submit both protocol 1 controllers with the correct signal reason, as direct JS does. Record delivery for the requested cut, not an unrelated signal. Keep the monotone dispatch accumulator, separate terminal capture, existing grace and loss fence. Make the peer check the run id, controller and reason. Add the real loopback held node:test case and recovery beside the Vitest close assertion. Run the full parent filter on both Nodes.

## Should-fix

None.

## Nits

None.

## What fits and prior closure

- **R4-B1 partially closed.** `Flight::request` still uses `delivery.is_none() && !self.routed`. `connect/run.rs` decodes `Result<bool>` strictly; the transport tests cover true, false and rejection of null. The callback stays outside the report. `DispatchEvidence` accumulates `previous || delivered` only while active. Local JS uses `CancelDelivery`; a negative stays `Some(false)` without a positive. Missing or late evidence cannot certify a cut. Handoff takes the state; retirement clears it and loss clears the cut.
- The full `remote::routing::` run reached the slow Vitest distinct-PID and close checks on both Nodes. Remote-only and split fixture runs covered positive and negative receipts, rejected and exact ack, accepted local siblings and recovery. `abort_before_launch()` checks cancellation at placement, permit, connection and admission boundaries, including before a remaining remote leg, not after the last leg. `outcomes/report.rs` keeps a proven cancellation for synthetic `notRun.kind == "cancelled"` without `startupFailure`, indexes completed siblings and leaves raw unchanged. Both admission cases passed.
- Routed native pytest polls the registered inner job before forwarding once to its token. Direct and offline fallback Python 3.13 tests both proved `Some(Stop)`, `Cancelled/Cancelled`, incomplete raw through ack, no current result and a successful replacement run.
- **R3, R2-B1 and R1-B1 remain closed.** The one- and two-leg Vitest teardown tests retained terminal evidence on loss, including the first failure and second pass. No delivery or publication on loss. The no-Stop control, direct and routed receipt races, crash, genuine loss and live K8 controls passed. No change to the complete-answer precedence before close and filtering.
- **R1-B2 and N1 remain closed.** Runner kit isolation and its import guard remain in place. The full diff check is clean. No D15 exception requested.

## Next inputs

Do not land this SHA. Return the reproduction and options to the human under process step 6 before another repair. For 032-314 retain independent dispatch, receipt, terminal and writer ownership through exact ack per concurrent pass. Keep the [other Slice 10b inputs](wave-10a.md#inputs-for-slice-10b).
