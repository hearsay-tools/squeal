# Wave 10a R6: remote Stop and worker shutdown

**PASS a48cc621e57fbc249d18e29b451b45393bd11f02**. Zero blockers, zero should-fix, zero nits. [R5-B1](wave-10a-r5.md) is closed. Both real loopback holds now cancel on both Node versions. No D15 exception needed.

## Verification

`GIT_NO_REPLACE_OBJECTS=1`. Full slice `57f9610e95..a48cc621e5`. Re-review limited to the R5 findings and `f6bfc90a2b..a48cc621e5`: R5 review `e9abcd6460`, [repair brief](../tasks/wave-10a.md) `2f6efe6a04`, repair `a48cc621e5`. Abridged output:

```text
git rev-parse HEAD origin/cand/032w10a-r6
a48cc621e57fbc249d18e29b451b45393bd11f02
a48cc621e57fbc249d18e29b451b45393bd11f02
git diff --check 57f9610e95..a48cc621e5      empty, exit 0
pnpm install --frozen-lockfile               Done, pnpm 12.15.0
pnpm run lint                                5495 files, 3 warnings, 2 infos, exit 0
pnpm run typecheck; pnpm run build           both exit 0
git status --short                           empty before and after checks
```

Node 26.13.0 for pnpm. `squeal hold` after install. In `rust/`, Cargo 1.100.1, `C=~/.cargo/bin/cargo`, `RUST_TEST_THREADS=2`, each Node first on `PATH` and set as `SQUEAL_NODE`. The first job exited 143 during Node 26 non-ignored assembly, with no failed assertion logged. Cause unknown. Restarted that command from the beginning on the same clean SHA and completed the remaining checks. Counts below are passes, not cumulative. Zero failed in every completed invocation.

```text
                                                      26.13.0  22.19.0
$C fmt --check                                         exit 0   exit 0
$C clippy --locked -j 2 -p squeal-remote -p squeal-engine --all-targets -- -D warnings
                                                       exit 0   exit 0
T="$C test --locked -j 2"
$T -p squeal-remote --lib                                   0        0  (no tests)
$T -p squeal-remote --test remote                         370      370
$T -p squeal-engine --lib                                  14       14
$T -p squeal-engine --test assembly                        50       50  (107 ignored)
A="$T -p squeal-engine --test assembly -- --ignored --test-threads=2"
$A cancel::                                                17       17
$A kit::                                                    3        3
$A remote::routing::                                       22       22
```

`squeal checks` does not cover Cargo. `squeal status --wait 60000 test/kit/{driver,plan,node-test}.test.ts test/version-sensitive.test.ts test/runners/boundaries.test.ts` returned five current at revision 7. Unscoped wait returned quiet, zero known failures, zero running or queued. One of 2893 unknown: lookup-only `test/checkout/left-under.test.ts`. The review file selected no tests at revision 8. No local full Vitest suite.

`gh run list --commit <sha>` and `gh run view <id> --json name,headSha,status,conclusion,attempt,jobs`, exact candidate, attempt 1: Rust `49751582277` passed on Ubuntu x64, Ubuntu ARM and macOS 26. Private material `49751582462` passed. Rust parity `49751582274` in progress at inspection, engine host tests and live worktrees passed. No TypeScript CI run listed. The three assembly `kit::` tests do not stand in for the 69-form daemon kit.

Full range: `git diff --name-only` empty for root `src/`, `plugins/` and `rust/Cargo.lock`. No additions matching `:(glob)**/tests/*.rs`, no new unsafe code or lint relaxation. Workspace `unsafe_code = "deny"` intact. `$C tree --locked -p squeal-remote -p squeal-engine -e normal` shows `rustls v0.23.49`. Neither `openssl-sys` nor `native-tls` in the lockfile.

Process 6c performance unverified. Rows 032-319 through 032-322 plan the boat.dev comparison of TS 0.1.812 and release-built Rust: `ref`, `wt-3`, `wt-6` three times with code, coverage and Oxlint, plus `size-l`. No paired result claimed for R6.

## Blockers

None.

## Should-fix

None.

## Nits

None.

## What fits and prior closure

**R5-B1 closed (032-305).** The two controllers in `src/core/runner-host/host.ts:278-285,349-354` are distinct. A signal receipt alone never proved that node:test received `runOptions.stop` (`src/runners/node-test/adapter-project.ts:214`). The repair now matches the direct protocol 1 Stop:

- `squeal-engine/src/assembly/host/routed.rs:191-205` returns `run.stop.clone()` to the flight and installs the worker flag as `run.shutdown`. The routed engine exposes a hard Stop only. No inference from setting the flag in `Flight::request`.
- `squeal-remote/src/connect/run.rs:56-79` submits `[id,"stop"]` then `[id,"signal","stop"]` before waiting. Each call has its own reply and deadline from submission. Both must decode as booleans. A false first value does not skip decoding the second. The transport test holds the first reply until the second request arrives, replies in reverse order, checks both mixed boolean pairs and rejects null in either position.
- `lane/submit.rs:28-42` credits only the combined `stop_found && signal_found` for the requested Stop. Standalone signal and shutdown cleanup cannot call the delivery callback. The concurrent lane test records the actual controller lists and fails on any callback for either control. `remote/peer.cjs:57-70` rejects a missing or mismatched run and requires the exact two argument lists in order before completing the held run.
- `lane/lifecycle.rs`, `placement.rs`, `outcome.rs`, `settle.rs` and `submit.rs` check worker shutdown directly or via `interrupted` and `abort_launch`. Permit return and admission remain interruptible. `admission.rs` includes shutdown in the exit poll and leaves late grant release with the sender. `abort_before_launch` still requires per-run cancellation. Routed `local.rs` and `native.rs` distinguish cleanup from a requested cut when sending the JS controllers or forwarding to a live native job. Shutdown alone earns no credit.

**Real peer proof.** `tests/assembly/remote/routing.rs:298-328` uses `loopback` with the actual 0.1.812 bundle, not `peer.cjs`. Both `node_test_stop_before_completion` (700 ms) and `node_test_stop_before_grace_expires` (3500 ms) passed on both Nodes. After `seen`, `cancel/routed.rs` and `cancel/terminal.rs::finish` assert `Some(Stop)`, `Cancelled/Cancelled`, no `done` at ack and no current result. The raw completed report with an incomplete file survives a rejected ack and the exact ack. The replacement is a current remote pass with no carried receipt.

- **R4-B1 closed.** Full `remote::routing::` includes the slow Vitest distinct-PID check: the pass closes, the fast host stays open. Remote-only and split runs cover positive and negative receipts, cancellation during admission, accepted local siblings and recovery. Direct and routed fallback pytest Stop controls passed. `DispatchEvidence` accumulates positive receipts only while active and clears on handoff or retirement.
- **R3 multi-leg, R2-B1 single-leg and R1-B1 direct evidence remain closed.** Complete answers are retained before close and filtering. The one- and two-leg teardown cases preserve failure and sibling evidence through ack. Loss clears delivery and bars publication. The no-Stop, negative receipt, crash, missing report and live K8 controls passed.
- **R1-B2 and N1 remain closed.** No changes to the isolated runner kit or import guard in this delta. The full diff check is clean.

## Next inputs

For 032-314 give each concurrent `beside:` pass its own flight, receipts, terminal capture and write token. Submit both controllers before waiting, preserve the existing two-second default engine grace, capture before close, then publish only on exact ack. Keep loss fenced. Retain the [other Slice 10b inputs](wave-10a.md#inputs-for-slice-10b). Check final exact-commit CI before landing.
