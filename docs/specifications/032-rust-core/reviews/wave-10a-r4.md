# Wave 10a R4: routed terminal evidence and cancellation delivery

**FAIL a6bc971e0471dd93c68a5d730d3c9253dff1d2c5**. One proven blocker, zero should-fix, zero nits. [R3](wave-10a-r3.md)'s lost first leg is fixed. The same repair regresses confirmed cancellation on remote-only Vitest and routed native pytest. This is a lifecycle distinction under D15, not a stale pass or a wording difference.

## Verification

Clean candidate, `GIT_NO_REPLACE_OBJECTS=1`. Full slice `57f9610e95..a6bc971e04`; re-review `66266b6af3..a6bc971e04` (R3 review, brief and five Rust files). Abridged output:

```text
git rev-parse HEAD                         a6bc971e0471dd93c68a5d730d3c9253dff1d2c5
git rev-parse --verify origin/cand/032w10a-r4
                                           a6bc971e0471dd93c68a5d730d3c9253dff1d2c5
git diff --check 57f9610e95..a6bc971e04    empty, exit 0
pnpm install --frozen-lockfile             325 reused
pnpm run lint                              5495 checked, 3 warnings, 2 infos, exit 0
pnpm run typecheck; pnpm run build         both exit 0
git status --short                         empty before and after verification
```

Node 26.13.0 for pnpm. `squeal hold` for local gates after install. Cargo 1.100.1 in `rust/`, `C=~/.cargo/bin/cargo`, `RUST_TEST_THREADS=2` for the matrix. Each Node first on `PATH` with `SQUEAL_NODE` set. Counts are passes per invocation unless marked failed.

```text
$C fmt --check                                                        exit 0 on both
$C clippy --locked -j 2 -p squeal-remote -p squeal-engine --all-targets -- -D warnings
                                                                      exit 0 on both
T="$C test --locked -j 2 -p squeal-engine"                         26.13.0    22.19.0
$T --lib                                                              13         13
$T --test assembly                                                    50         50   (102 ignored)
A="$T --test assembly -- --ignored --test-threads=2"
$A cancel::                                                           16         16
$A kit::                                                               3          3
$A remote::routing::passes::                                           6          6
$A --exact remote::routing::vitest_slow_pass_closes_even_on_cancel   FAILED     FAILED
```

`squeal checks` excludes Cargo. `squeal status --wait 60000 test/kit/{driver,plan,node-test}.test.ts test/version-sensitive.test.ts test/runners/boundaries.test.ts`: all five current at revision 10. Unscoped wait returned quiet, zero known failures, zero running or queued, one of 2893 unknown (`test/checkout/left-under.test.ts`, lookup-only). No local full Vitest suite.

Exact SHA, attempt 1 (`gh run list --commit <sha>`, `gh run view <id> --json headSha,status,conclusion,jobs`, `gh run view 49739304782 --log-failed`):

- **Rust parity 49739304782 failed**, job 153223908913. First engine pairing, 101 passed, 1 failed. The failure below is a sibling of `passes::`, not included in that filter.
- Rust 49739304779: Ubuntu x64 and ARM passed, macOS 26 still running at inspection.
- Private material 49739304823 passed. No TypeScript CI run listed.

Process 6c benchmark unverified. Rows 032-319..322 still owe the boat.dev comparison of TS 0.1.812 (`ace84ed8f3eb`) with release-built Rust, `ref`, `wt-3`, `wt-6` three times with code, coverage and Oxlint, plus `size-l`.

## Blocker

### R4-B1 (proven, 032-305): a delivered Stop becomes an ordinary missing result

`rust/crates/squeal-engine/src/assembly/run/flight.rs:81-86,118-124` correctly stops crediting the outer routed flag. But `host/routed/local.rs:43,95-96,174-177` supplies a positive handoff only for local JS. Without it `Cut::interrupted` is false even for a clean, incomplete report (`flight.rs:31-39,180-190`). The engine emits `Completed/Missing` instead of `Cancelled`. The raw terminal survives. These runs did not exhaust grace or lose a host.

**Remote Vitest.** Reproduce with the last command above. `tests/assembly/remote/routing.rs:184-219` waits for the real `slow:vitest` run call before cancelling. The fixture peer holds the run until cancel, replies `true`, then sends a clean report with no completed file (`remote/peer.cjs:48-58,70-72`). Protocol 1's real host also returns whether it found the run (`src/core/runner-host/host.ts:349-354`). `squeal-remote/src/lane/submit.rs:27-34` maps `run.cancel` to Signal. `connect/run.rs:53-62` discards the reply value. No local adapter runs to populate `delivered`. Both local reproductions and CI fail before the test's close assertion:

```text
crates/squeal-engine/tests/assembly/remote/routing.rs:215:9
end: Completed, failure: None, ... decision: Missing, ... states: [], failures: {}, ... transitions: []
  left: Completed
 right: Cancelled
exit 101
```

**Native pytest fallback.** An external Rust probe linked against the clean assembly build used `tests/assembly/cancel.rs`'s `pytest_stop` and `held` through `next`, then inspected `take_kit_run()` and shut down. Control: direct engine. Routed arm: use `tests/assembly/remote.rs::offline(t, "local")` with `runners: ["pytest"]` instead of node-test, local planning, then `wake_remote(true)` before `enable_kit()`. Same Python 3.13 fixture. Wait for `holds.started` during the 600 s sleep and submit Stop. `host/routed/native.rs:152-170` forwards the cut to the actual job token but never records that delivery. All four raw ends were `completed`, file incomplete, no loss.

```text
Node      route     ms to result    end         decision    delivered
26.13.0   direct         154        Cancelled   Cancelled   Some(Stop)
26.13.0   fallback       127        Completed   Missing     None
22.19.0   direct         158        Cancelled   Cancelled   Some(Stop)
22.19.0   fallback       122        Completed   Missing     None
```

**Repair and proof.** One owner for routed delivery. Carry the peer's actual boolean acknowledgement for the active run through the lane to dispatch handoff, outside the report. Record native delivery at the inner job, not when setting the outer routing flag. Bind evidence to the leg that received the cut, including after an earlier local leg. Preserve protocol 1 and the Stop controller contract. Do not equate transport success, a cancellation request, a missing file or loss with delivery. Keep negative, missing and late receipts distinct, preserve the terminal independently, and clear the cut on loss. Keep the existing slow-pass assertion and reach its PID/close checks. Add the live routed pytest control and positive and negative remote-only and split cases on both Nodes. Check raw through ack, delivered cause, batch end, file decisions and recovery. Include the parent `remote::routing::` filter.

## Should-fix

None.

## Nits

None.

## What fits and prior closure

- **R3 multi-leg and [R2-B1](wave-10a-r2.md) single-leg evidence closed.** `host/routed.rs:180-243` resets one `DispatchEvidence` per dispatch. Separate Vitest clients and the native worker share it. Local submission registers the receiver under the same lock. Poll validates local provenance before appending. Retirement prefers the complete lane answer, otherwise drains the active receiver without erasing prior replies. Zero legs give no report, one stays exact, multiple use ordered `merge_reports`. Unit tests exercise a queued second reply, three legs including a crash, invalid provenance, native worker loss and clearing handoff.
- `after_run` saves success before pass close and `Inputs::filtered` for `slow:`, `group:` and `beside:`; the ordinary path saves before filtering too. This covers complete remote-only, split, multi-local and routed pytest answers. The close-barrier unit test checks remote-only and split precedence. `run.cancelled() || has_legs()` keeps a synthetic pass crash from replacing acquired evidence. `forced_pass_error` still passes for an isolated error.
- On both Nodes the real 3.5 s Vitest teardown tests passed. `alwaysLocal` runs failing `a`; offline `whenLost: "local"` runs passing `b`. Stop 25 ms after the second marker, during close, retained both outcomes across rejected and exact ack. Both files were stale, neither current, no states, failures or transitions published, `End::Lost`, no delivery. The no-Stop control accepted both. The single-file case retained the exact failure.
- **[R1-B1](wave-10a.md) direct evidence remains closed.** Run polling precedes receipt handling. `Flight::lost` prefers a queued worker answer, strips only `executedCore` and `fileCores` like `remote::provenance`, sets `bar_all`, clears the cut and excludes lost evidence via `valid_report`. Direct and routed receipt races, crash, true loss and six live K8 cuts with recovery passed. These do not prove positive routed delivery, as R4-B1 shows.
- **R1-B2 and N1 remain closed.** No matrix import in `node-test.test.ts`; the plan assertions and driver guard remain. The full diff check is clean. No root `src/`, `plugins/` or `rust/Cargo.lock` changes, no added `:(glob)**/tests/*.rs`, no added unsafe code or lint relaxation. `$C tree --locked -p squeal-engine -p squeal-remote -e normal` shows `rustls v0.23.49`; no `openssl-sys` or `native-tls` in the lockfile.

## Next inputs

Do not land this SHA. Take the reproductions and repair scope to the human under process step 6 before another repair on this mechanism. For 032-314 keep independent dispatch, receipt, terminal, writer and ack ownership per concurrent pass. Prove real `beside:` execution and cleanup, not just prefix matching. Retain the [other Slice 10b inputs](wave-10a.md#inputs-for-slice-10b).
