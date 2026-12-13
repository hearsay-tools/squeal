# 032-171: Slow loses the hold before the decision callback

**Recommendation [inferred]: give 032-122's `hook_read` owner the order of
Fresh acquisition.** Slow supplies presence from before a wait. Even when
publication finishes **before the Fresh request**, the projection still uses
that earlier `scanned=false`. No change to hold policy or receipt ownership
is indicated by this trace.

All findings at [6f359b4ca9](https://github.com/hearsay-tools/squeal/tree/6f359b4ca928aaaa37342c9aa63e7a16632fb159),
0.1.811. Paths below `rust/crates/squeal-daemon/src/` unless stated.
`V` = `service/hooks/drive/`. [Brief](../tasks/wave-7.md#032-171-trace-surviving-slow-loss).

## First loss [verified by experiment]

Linux, `../tests/hook_process/endings/slow.rs:91-147`. One edited required
`suite` file. Codex main. Fast and Slow share the live server and registration.
The JS producer cannot finish until the fixture observes the handoff.

| Question | Trace of barred `required_group`, Node 26/22 |
|---|---|
| Did Fast delegate? | One committed RecordWait. Two stable History polls on receipt turn 2, active, zero holds, parked for 250 ms each. Fast committed silent contact, saw the record and committed End with a handoff at entry +437 ms. The fixture read revision 1 idle, same durable turn stamp, no hold or told failure. |
| Did a consumer writer win (156)? | Post-End checkout succeeded. No Busy rotation or writing rejection. The pending write was the **engine result**, not Fast End. Inspect reported `ready=false`, file Running, `required=false`. Slow selected Fresh. |
| Did the clock or movement check lose (157)? | No post-End callback. Presence captured `ready=false, running=true, pending=true`. After publication, Fresh returned ready and `last()` was ready, not running or pending. The Fresh status guard rejected **only** `scanned=false`: worktree present, neither edit-down nor stopping. `InvalidQuery` became `Unavailable`. |
| Was the turn claimed? | Checkout drop cancelled the still-present token (`Ok(())`). No group dispatch, `TakeTurn`, poll win, `TakeHold` or report. Output empty. State identical to the handoff: idle, 0 holds, unpaid. |

## Why this order matters [read in source code]

- `rust/crates/squeal-engine/src/assembly/status.rs:118-146,249-263`:
  pending blocks readiness. `hook_files` supplies group ownership only when
  ready. Running without a group is **not** evidence that the file ceased to
  be required. `V/slow.rs:163-185` selects Pending only for a nonempty set
  of required files all queued/running. Here that set is empty.
- `service/hooks/lifecycle.rs:7-43` sets `scanned` from `handle.last().ready`.
  `V/slow.rs:49-52` evaluates `ctx.presence()?` **before** calling
  `Request::observe`. `hook_read/mod.rs:179-198` waits for `owner.fresh` and
  passes the old value into `Cut::project_with_external`. `hook_view/mod.rs:182-196`
  builds External and calls `status` in Main. `context/mod.rs:112-119` rejects
  unscanned Fresh. Neither the later presence read nor `Step::movement`
  (`hook_read/guard.rs:86`) can run. This is not a changed observation
  returned to `Slow::poll`.
- `V/step.rs` drops Checkout on error. Slow normally uses `step.finish`
  (win by removing the poll), **not** `Step::claim`, before `slow/report.rs:25-55`
  submits guarded TakeHold. Only then can it reserve news. Rejecting output
  should not undo the hold (`settlement/turn.rs:206-235,320-329`).
- 168 concerns `registration/drive.rs:261,70-75` sending success before
  publishing, visible to `V/before.rs:131-132` which samples presence **after**
  Fresh. Publishing before reply cannot replace a value already passed by
  Slow. The barrier below excludes even a stale last observation at dispatch.

## Smallest deterministic red and control [verified by experiment]

In a disposable copy, use `concurrent(Accept)` alone. Trace branch flags,
not payloads. Use bounded barriers outside locks and SQL:

1. Arm after Fast End commits. Release the existing JS gate as usual. Delay
   the fixture's `pair.produced` status traffic until step 3's ready publication.
2. Pause the owner after publishing revision 1 `pending && running && !executing`.
   Queue the first stamped Slow Inspect at this point. Let the owner answer it
   and pause before advancing the journal. Both runs see the same unready Inspect.
3. Red: let Slow capture presence, release the owner, wait for published
   `ready && !running`, then enter `Request::observe` with the captured value.
   Control: move that release and wait just **before** sampling presence.
   Keep the same inspection, deadlines and all assertions. No invented inputs.

| Single-test processes | Red | Control |
|---|---|---|
| 26/22 `required_group` | 0 holds, empty instead of block | Exact block, one hold, paid, next two Stops silent, prompt resets |
| 22/26 `rejected_group_takes_turn_but_leaves_news` | 0 instead of 1 | One hold before broken output, active, unpaid, later prompt pays once |

Both reds hit the same status guard. Both controls won the poll and committed
TakeHold. Without barriers 26/22 `required_group` failed unmodified; trace-only
it passed once then reproduced pre-callback `InvalidQuery`. Trace-only 26/22
`rejected_group_takes_turn_but_leaves_news` passed once. No frequency inference.

From the copy's `rust/`, Cargo/rustc 1.100.1, absolute `SQUEAL_NODE` and
`SQUEAL_PEER_NODE` in table order (22.19.0, 26.13.0), `case` the test name:

```sh
export GIT_NO_REPLACE_OBJECTS=1 CARGO_PROFILE_DEV_DEBUG=0
~/.cargo/bin/cargo build --locked -j 2 -p squeal-cli --bin squeal
export SQUEAL_BIN="$PWD/target/debug/squeal"
~/.cargo/bin/cargo test --locked -j 2 -p squeal-daemon --features daemon-allocator \
  --test hook_process -- "endings::slow::$case" --ignored --test-threads=1
```

**Integration and limits [inferred].** Let the shared Fresh path ask Slow
for pinned live presence once after `owner.fresh` and before projection.
Keep the original clock, authority, confirmation and writer guards. Do not
infer `scanned` from a file, retry `InvalidQuery` or replay an action. This
ordering still needs 168's publication guarantee. Other callers and independent
Fresh refusals remain untested. No product patch, API change or parity claim.
