# Wave 10a R2: cancellation evidence and runner kit isolation

**FAIL dfda004c74aad73a714ddfb642ad2a5a8552b392**. One proven blocker, zero should-fix, zero nits. [R1](wave-10a.md) repair delta `cfa3951282..dfda004c74`. B1 closed for direct JS but still open for routed local JS. B2 and N1 closed.

## Verification

Clean candidate, `GIT_NO_REPLACE_OBJECTS=1`. Abridged output. `squeal` is the installed 0.1.812 launcher. Local gates under `squeal hold`; Cargo 1.100.1 from `rust/`, `C=~/.cargo/bin/cargo`. No local full Vitest suite.

```text
git rev-parse HEAD                         dfda004c74aad73a714ddfb642ad2a5a8552b392
pnpm install --frozen-lockfile             325 reused
pnpm run build (26.13.0)                   exit 0
git status --short                         empty before and after verification
git diff --check 57f9610e95..dfda004c74    empty, exit 0
$C fmt --check                             exit 0
$C clippy --locked -j 2 -p squeal-engine --all-targets -- -D warnings    exit 0
$C test --locked -j 2 -p squeal-engine --lib run::flight::               1 passed
```

Each of Node 26.13.0 and 22.19.0, runtime first on `PATH`, `SQUEAL_NODE` set for Cargo:

```text
pnpm run lint                              5495 checked, 3 warnings, 2 infos, exit 0
pnpm run typecheck                         exit 0
pnpm exec vitest run test/kit/{driver,plan,node-test}.test.ts test/version-sensitive.test.ts test/runners/boundaries.test.ts
Test Files  5 passed (5)                   Tests  55 passed (55)
$C test --locked -j 2 -p squeal-engine --test assembly -- --test-threads=2
50 passed; 0 failed; 99 ignored
$C test --locked -j 2 -p squeal-engine --test assembly -- cancel:: kit:: --ignored --test-threads=2
16 passed; 0 failed (7 terminal races, 6 live cuts with recovery, 3 kit)
```

`squeal status --wait 60000` on the same five test paths timed out during initial listing. Repeat at revision 7: all five current, no known failures. Worktree: 1 of 2893 unknown (`test/checkout/left-under.test.ts`, lookup-only), none running or queued.

Candidate CI (`gh run list --commit <sha>`, `gh run view <id> --json jobs`): Private material 49696705784 passed. Rust 49696705812 (Ubuntu x64 and ARM passed), CI 49696705891 (Node 24 and 26 passed) and Rust parity 49696705818 still in progress at review. No full CI verdict claimed. Process 6c benchmark unverified: 032-319..322 still owe the boat.dev comparison of TS 0.1.812 (`ace84ed8f3eb`) with release-built Rust, `ref`, `wt-3`, `wt-6` three times with code, coverage and Oxlint, plus `size-l`.

## Blocker

### B1 remains open (proven, 032-305): a late Stop during routed Vitest teardown erases a whole failure

`rust/crates/squeal-engine/src/assembly/host/routed/local.rs:131-139` retains evidence only if `run.cancelled()` is **already** true when the worker takes the reply. A local pass can complete before Stop. `host/routed.rs:210-219` holds that answer on the worker stack across `owned.close()`. If Stop arrives during close and grace expires first, `run/flight.rs:131-153` has neither a worker reply nor a fallback: `LocalRun::retire` returns `Returned.evidence`, now `None` (`local.rs:31-35`). The loss fence works, but the raw terminal is gone before ack. The new routed cases hold the terminal until a cancel reply (`tests/assembly/cancel/terminal.rs:19-35`), excluding this order.

**Reproduction.** External Rust probe linked to the clean assembly build. Use `tests/assembly.rs`'s `Scratch`, symlink the installed Vitest as in `cancel.rs`, set `package.json` type `module`. Use `terminal.rs`'s offline on-demand pool with `runners: ["vitest"]`, local planning and local fallback. Wake it, enable the kit. Use this policy and files:

```json
{"checks":[{"name":"suite","runner":"vitest","at":"edit"}],"coverage":{"enabled":false},"baseline":{"onStart":"lookup-then-run-missing"},"remote":{"alwaysLocal":["**/a.test.mjs"]}}
```

```js
// a.test.mjs
import {it} from 'vitest'; it('bad', () => { throw Error('wrong') });
// vitest.config.mjs
export default {test:{include:['a.test.mjs'],globalSetup:['./boot.mjs']}};
// boot.mjs
import {writeFileSync} from 'node:fs';
export default function setup() { return async () => {
  writeFileSync('../closing', 'yes');
  await new Promise(resolve => setTimeout(resolve, 3500));
}; }
```

Forward stdout unchanged and record the real `completedFiles` frame after writing it. No injected delay in this wrapper. Step and ack every 5 ms to the marker. Confirm a whole file and `outcome: fail`. At marker +25 ms with `closing` present, submit `cancel_with(Stop)` before the next owner poll. Continue every 5 ms. Check `pending_kit_report()` before and after a rejected token, then `take_kit_run()` after exact ack.

```text
Node      Stop to results   end    decision   pending / raw   delivered
26.13.0   1977 ms           Lost   Stale      None / None     None
22.19.0   1980 ms           Lost   Stale      None / None     None
loss: run or receipt exceeded cancellation grace
closing Vitest group:suite:vitest: runner host: close #3 timed out
```

Both Nodes also reproduced with R1's 3500 ms post-write stall instead of global teardown, no owner steps between launch and marker. Without either delay the group returned `Completed/Accepted`, raw equal to the sent failure. This is a real lifecycle race, not a JS quirk or a false pass.

**Repair and proof.** One engine worker. Keep the local terminal available independently of Stop until the owner takes the routed answer, including through pass close and filtering. Release the fallback on a normal handoff too. Do not retain it across dispatches, extend grace, infer delivery from the worker flag or publish a lost report. Add the above ordering to the existing assembly module. Assert exact raw failure through ack, `Lost/Stale`, no verified cut and no current result on both Nodes. Keep the receipt-first races as well.

## Should-fix

None.

## Nits

None. N1 closed by the full-range diff check above.

## What fits

- **B1 direct JS closed.** Repeated the R1 node:test probe externally with 5 ms polls, `n.mjs` exporting `2`, marker +25 ms and 3500 ms stall. Both Nodes: control `Completed/Accepted`, stalled `Lost/Stale`, both raw replies equal to the whole transmitted failure through ack, neither certified delivery. `Flight::poll` drains the run first; `drive` now calls `lost` before retirement. `bar_all`, `valid_report` and early loss settlement keep raw evidence out of publication and remote planning. The committed tests also preserve the crash report, leave true loss empty and distinguish positive delivery from negative or missing receipts on the exercised paths.
- **B2 closed.** `test/kit/node-test.test.ts` no longer imports the matrix. `plan.test.ts` retains K5 `--import`, `--require`, quoted `NODE_OPTIONS` and K10 `slow`. The single added Exempt comment in `test/version-sensitive.txt` covers policy inspection, not a runner invocation. The guard in `driver.test.ts` accepted current files and rejected both the R1 node-test source and a foreign `./packs/jest.js` import substituted in memory.
- `squeal impact src/runners/{pytest,jest,vitest,node-test}/adapter.ts --json` and separate `squeal status --wait 60000 --json src/runners/<runner>/adapter.ts` selections agree below. Impact: no omitted tests per path, zero stale closures or walks. Status: complete and passing at revision 7.

```text
adapter     current files    test/kit/ basenames
pytest      488              pytest.test.ts     plan.test.ts
jest        474              jest.test.ts       plan.test.ts
vitest      923              vitest.test.ts     plan.test.ts
node-test   729              node-test.test.ts  plan.test.ts
```

- Repair delta: no wire or contract changes. Full slice: no root `src/`, `plugins/` or `rust/Cargo.lock` changes, no added `rust/crates/*/tests/*.rs` binaries. Workspace `unsafe_code = "deny"` intact.

## Next inputs

Repair B1 before landing. Carry this late-Stop case into 032-314's independent pass ownership and cleanup proof. The remaining [Slice 10b inputs](wave-10a.md#inputs-for-slice-10b) stand.
