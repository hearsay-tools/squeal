# Wave 10a R3: routed terminal evidence through pass teardown

**FAIL 66266b6af3248badd68ceb84aca80239d03f907f**. One proven blocker, zero should-fix, zero nits. [R2](wave-10a-r2.md) delta `dfda004c74..66266b6af3`. R2-B1 closes for one local invocation but remains open for two in the same dispatch.

## Verification

Clean candidate, `GIT_NO_REPLACE_OBJECTS=1`, installed Squeal 0.1.812. Abridged output. Local commands under `squeal hold` after install. Cargo 1.100.1 in `rust/`, `C=~/.cargo/bin/cargo`. No local full Vitest suite.

```text
git rev-parse HEAD                         66266b6af3248badd68ceb84aca80239d03f907f
git diff --check 57f9610e95..66266b6af3    empty, exit 0
pnpm install --frozen-lockfile             325 reused
pnpm run lint (Node 26.13.0)               5495 checked, 3 warnings, 2 infos, exit 0
pnpm run typecheck; pnpm run build         both exit 0
git status --short                         empty before and after verification
```

Each of Node 26.13.0 and 22.19.0 with its `bin` first on `PATH` and `SQUEAL_NODE` set:

```text
$C fmt --check                                                         exit 0
$C clippy --locked -j 2 -p squeal-engine --all-targets -- -D warnings    exit 0
$C test --locked -j 2 -p squeal-engine --lib -- normal_handoff_releases_the_local_fallback run::flight::
2 passed; 0 failed
$C test --locked -j 2 -p squeal-engine --test assembly -- --test-threads=2
50 passed; 0 failed; 100 ignored
$C test --locked -j 2 -p squeal-engine --test assembly -- cancel:: kit:: --ignored --test-threads=2 --nocapture
closing Vitest group:suite:vitest: runner host: close #3 timed out
test cancel::terminal::routed_vitest_stop_during_pass_teardown ... ok
17 passed; 0 failed (8 terminal races, 6 live cuts with recovery, 3 kit)
pnpm exec vitest run test/kit/{driver,plan,node-test}.test.ts test/version-sensitive.test.ts test/runners/boundaries.test.ts
Test Files  5 passed (5)                   Tests  55 passed (55)
```

`squeal checks` excludes Cargo. `squeal status --wait 60000` on the same five Vitest paths: revision 7, all five current, no known failures. Unscoped wait returned quiet, nothing running or queued. One of 2893 unknown (`test/checkout/left-under.test.ts`, lookup-only).

Exact candidate CI (`gh run list --commit <sha>`, `gh run view <id> --json jobs`, `gh api repos/hearsay-tools/squeal/actions/jobs/153205176751/logs`): Private material 49733570308 passed. Rust 49733570325: Ubuntu x64 passed, macOS pending at inspection, Ubuntu ARM failed `unsafe_socket_silent_listener_and_invalid_root_are_not_absence` at `squeal-daemon/src/bin/squeal_dev/hook/engine/tests.rs:266:52` (`unwrap()` on `None`). Same unchanged failure as [R1](wave-10a.md), not attributed to this delta. Rust parity 49733570380 still running. No TypeScript CI run listed. Process 6c benchmark unverified: 032-319..322 still owe TS 0.1.812 (`ace84ed8f3eb`) versus release-built Rust on boat.dev, `ref`, `wt-3`, `wt-6` three times with code, coverage and Oxlint, plus `size-l`.

## Blocker

### R2-B1 remains open (proven, 032-305): a second local call replaces the failure before owner handoff

One dispatch is not necessarily one `Local::wait`. `squeal-remote/src/lane/placement.rs:112-135` runs the `alwaysLocal` files first. An offline peer with `whenLost: "local"` sends the rest to the same adapter (`lane/outcome.rs:78-80`). `squeal-engine/src/assembly/host/routed/local.rs:114` assigns `Pending` over the previous `Returned` **before the owner has taken either answer**. Lines 125-133 retain only the last reply. The composite remains on the worker stack across `owned.close()` (`host/routed.rs:210-219`). When grace expires, `run/flight.rs:139-153` can recover only the last file. The first file's whole failure is gone. The loss fence works; this is missing terminal evidence, not a published pass.

**Reproduction.** External Rust probe linked against the clean assembly build. Start from `tests/assembly/cancel/terminal.rs:206` with its real 3500 ms `globalSetup` teardown, offline pool and `alwaysLocal` still matching **only** `a.test.mjs`. Add `b.test.mjs` and change Vitest's test options:

```js
// b.test.mjs
import {it} from 'vitest'; it('good', () => {});
// vitest.config.mjs
export default {test:{cache:false,include:['a.test.mjs','b.test.mjs'],globalSetup:['./boot.mjs']}};
```

Disable the Vitest cache to avoid incidental edits. In `WRAPPER`, after forwarding each frame unchanged, replace the `ready` write with `mark(frame.r.completedFiles[0]?.path ?? 'incomplete', JSON.stringify(frame.r))`. These markers are outside the repo. Step and ack every 5 ms until the `b.test.mjs` marker, wait 25 ms, require `closing`, then issue Stop before the next step. Use `finish` at lines 74-94 to compare pending, rejected-token and exact-ack evidence. Control: omit only Stop. Both arms sent two `completed` frames, `a` fail then `b` pass, in one result batch.

```text
Node      Stop   elapsed   end         decisions          raw through ack   delivered
26.13.0   no     2047 ms   Completed   Accepted/Accepted  a fail, b pass    None
26.13.0   yes    1977 ms   Lost        Stale/Stale        b pass only       None
22.19.0   no     2046 ms   Completed   Accepted/Accepted  a fail, b pass    None
22.19.0   yes    1975 ms   Lost        Stale/Stale        b pass only       None
loss: run or receipt exceeded cancellation grace
closing Vitest group:suite:vitest: runner host: close #4 timed out
```

On both Stops `run.raw == Some(second_frame)` exactly. `run.file(a)` reports `completed: false`, no results. Neither file is current. No fabricated receipt, crash or stall.

**Repair and proof.** Before repair three, record the single-owner decision per process step 6. One engine worker can keep the dispatch's accumulated terminal evidence separate from its current pending receiver under `LocalRun`. Starting another leg must not erase earlier replies. On loss drain the current receiver and preserve every received leg in order, keeping a single reply exact. Use existing lane merge semantics for multiple replies. Prefer a complete worker answer when available. Clear all fallback state at handoff or retirement. Do not extend grace, infer delivery from the worker flag or publish lost evidence. Add the above two-file case and control to the existing module on both Nodes. Check both raw outcomes through rejected and exact ack, no delivery, both stale and neither current on loss. Keep the one-file and receipt-first cases.

## Should-fix

None.

## Nits

None.

## What fits

- The original R2 reproduction now passes on both Nodes. `Local::wait` captures the report regardless of cancellation. With no subsequent local call, it survives close and filtering. The test checks the exact whole failure through ack, `Lost/Stale`, empty states, failures and transitions, no delivered cut and no current result.
- `Flight::poll` takes the successful worker answer before calling `local_handoff`, even without Stop. `mem::take` clears the slot, and `Routed::run` resets it at dispatch. A returned local JS answer supplies its actual receipt result. Loss clears the cut, sets `bar_all` and excludes the report from `valid_report`. No deadline change. R1 direct and routed receipt cases remain green.
- `git diff --name-status`: no wire or contract changes in the repair. The full slice uses existing protocol 1 methods in `squeal-wire`; no root `src/`, `plugins/` or `rust/Cargo.lock` changes. `git diff --name-only --diff-filter=A 57f9610e95..66266b6af3 -- ':(glob)**/tests/*.rs'` empty. No new D15 exception.

## Next inputs

Repair R2-B1 before landing. Carry both late-Stop cases into 032-314. Give each concurrent pass its own dispatch evidence and ack lifetime, including multiple local calls within that pass. Keep the [other Slice 10b inputs](wave-10a.md#inputs-for-slice-10b).
