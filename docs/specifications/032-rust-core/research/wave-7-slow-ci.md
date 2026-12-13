# 032-261: Two ways to lose the required Slow Stop

**Recommendation [inferred]:** Preserve the one Groups call through terminal
settlement (262) and separately protect Slow poll admission against Fast
preflight contention (263). The same empty Stop does not identify the fault.
Neither case justifies replaying a mutation or accepting stale evidence.

All findings at [043a66938d](https://github.com/hearsay-tools/squeal/tree/043a66938d15530253435ae6c74ee01ebbd2395a),
0.1.812. Paths relative to `rust/crates/squeal-daemon`, V = `src/service/hooks/drive`.
CI evidence [verified by experiment]: [run 49174388493](https://github.com/hearsay-tools/squeal/actions/runs/49174388493)
(`gh run view 49174388493 --json headSha,status,conclusion` and `--log-failed`):
22/26 passed 78/78. On 26/22, `rejected_group_takes_turn_but_leaves_news`
passed before `required_group` failed at `tests/hook_process/endings/slow.rs:41`.
13 passed, 65 failed, 64 `PoisonError` lines. No hosted step trace. The two
fixture fixes at `050cff1671` change neither this test nor its runtime.

## What failed first? [verified by experiment]

Real Codex scratch processes, `concurrent(Accept)`. Each `required_group` red gave
empty stdout, exit 0, `holds=0, idle=true, unchanged=true, paid=false`.
The fixture verified RecordWait, Fast's stamped idle End at revision 1,
one JS start and a current failed result on the original registration before
checking output. It does **not** check that Slow survives until End.

| Question | 26/22 | 22/26 |
|---|---|---|
| Dispatch during first terminal pending write? | Busy, red 2.39 s | Busy, red 2.29 s |
| Dispatch after result acknowledgement? | `Ok(0)`, pass 3.99 s | `Ok(0)`, pass 3.87 s |
| First Poll collides with Fast admission? | Busy, red 2.56 s | Busy, red 2.48 s |
| Which happened on CI? | Not determined. Neither timing nor consumer state distinguishes them. | No failure reported. |

### 1. Groups after winning the poll [verified by experiment]

1. Keep the existing JS gate closed after handoff. Slow routes by Inspect,
   observes again and validates by Inspect. All three see ready and executing.
   Pause after `step.win` and the handoff comparison, just before `request`
   in `V/slow.rs`. Release JS. No writer or SQL read held by the barrier.
2. After the chosen engine publication in `src/registration/drive.rs`, let
   Slow send Groups. Resume the owner as soon as `Handle::send` has queued it,
   before the next step. Delay fixture `pair.produced` traffic until settlement.
   Use bounded signals outside scratch. No fake replies or clock changes.
3. First pending was **Revision**, not Results. In a stage-specific 26/22
   repeat: Groups arrived with `running && !executing && pending && !ready`,
   no refresh, conflict or problem. `request_groups` returned `WouldBlock`.
   Slow returned `Busy` with `ctx.recheck()` still OK and the same handoff
   nonce. Checkout drop found the spent token stale. Client Cancel got Conflict.
   No next poll, `TakeHold` or report. Withdrawals stayed at 3 through Results.

| Move just the dispatch cut, 26/22 | Outcome |
|---|---|
| Before releasing JS | `Ok(1)`, pass |
| Revision pending / discovery with **no** pending write | Both Busy, red |
| Ready between inventory ack and Results, still Running | `Ok(1)`, pass. Next Inspect unready, Fresh waited. |
| Results pending | Busy, red. Also 22/26 broken output: 0 holds instead of 1. |

**Observation controls [verified by experiment].** At Revision pending, move
**routing** there instead: no required flag, Fresh during discovery, no reply
at intermediate ready, publication then `scanned=true`, both Confirms settled,
`TakeHold`. Pass on 26/22 and on 22/26 broken output (hold charged, unpaid,
later prompt pays once). On 26/22 route at intermediate ready, or move either
Pending's second Inspect or its movement check to Results pending: all three
rotated for 1 ms and passed. Even `scanned=false` at the second Inspect was
not a Fresh projection. Holding Fast's first Fresh open through Slow's poll
also passed: Slow used History, not a competing refresh. Fast confirmed while
JS was still gated. No observed Slow Confirm crossed execution into settlement.

### 2. Before checkout [verified by experiment]

After Slow parks, align Fast `EnginePreflight` and the first tag 9 Poll just
before `self.lifecycle.exclusive` in `src/service/hooks.rs:244`. Let Fast
enter first and signal at closure entry. No wait inside exclusion. Poll and
best-effort Cancel both got Busy **before requester resolution**. The measured
interval from signal to return was 7.8/6.4 ms. Fast then admitted, confirmed
and handed off. JS released normally. Slow never reached Groups. Separately,
pausing Fast after binding until Poll refusal also reproduced the loss. In
contrast `cancelled_by_prompt` (26/22) changed the turn, rejected Poll and
Cancel with Conflict, and paid later as expected.

## Smallest owners and regressions

- **[read in source code]** `V/step.rs:355`, `src/receipts/waits.rs:166`
  spend the wait before dispatch. `src/registration/drive.rs:167` immediately
  calls `../squeal-engine/src/assembly/groups.rs:8`, which refuses before
  mutation if unready. `src/service/mod.rs:206` maps this to Busy. Unlike
  Groups, Fresh already spans terminal publication (`drive.rs:237-248`, 188).
  `src/hook_read/mod.rs:205-217` samples presence afterwards (173). This is
  not [171](wave-7-overlap.md). `V/slow/observation.rs:45` routes a sole
  required Running file to Pending, whose guard compares Inspects, not Confirm.
- **[inferred]** Test 262 in `tests/service/slow/movement.rs`: gate JS, use
  `Step::before_slow_effect` on the requesting Poll to release it, stall Main
  until Groups reaches the owner, then release after dispatch. Keep one
  `Handle::request_groups(&names, end)` under its original deadline across
  discovery and intermediate ready until result ack. Check withdrawals,
  refusal on loss and expiry, one request, one start, one hold and both votes.
  Neither the queue count nor inventory readiness proves completion.
- **[read in source code]** `src/lifecycle/mod.rs:67` is fail-fast. The
  parked Slow rotation in `src/service/hooks/drive.rs:54` (156) runs only
  **after** admission. `src/invocation/native/controls.rs:30-60` attempts
  cancellation on error, not another Poll.
- **[inferred]** Test 263 at service admission with a real parked token
  and concurrent preflight. Preserve the original deadline, caller, engine,
  generation, turn and cancellation checks. Contrast genuine prompt advance.
  A generic Busy retry cannot tell pre-entry contention from a spent poll.

## Scope and checks [verified by experiment]

Linux x86_64, Cargo 1.100.1, disposable `git archive` of the CI commit,
matching CLI, development daemon and committed runner bundle. Temporary
branch markers and barriers only in that copy. From its `rust/`, absolute
`SQUEAL_NODE` and `SQUEAL_PEER_NODE` paths (26.13.0/22.19.0, then reversed
for paired cuts), `case` one of the three names above:

```sh
export GIT_NO_REPLACE_OBJECTS=1 CARGO_PROFILE_DEV_DEBUG=0
~/.cargo/bin/cargo build --locked -j 2 -p squeal-cli --bin squeal
export SQUEAL_BIN="$PWD/target/debug/squeal"
~/.cargo/bin/cargo test --locked -j 2 -p squeal-daemon --features daemon-allocator \
  --test hook_process -- "endings::slow::$case" --exact --ignored --test-threads=1
```

Unmodified 26/22 `required_group` passed (3.92 s), trace only passed (3.82 s).
Including those, 22 single-case processes, 13 passes and 9 induced failures.
These are selected schedules, not rates. No CI retry, mixed-group proof,
repair verification, shipping comparison or API change.
