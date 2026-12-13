# 032-221: The first engine Poll after a peer wait

**Keep unfinished Slow on the pinned service, not its retiring history book
[inferred].** A second authenticated transfer inside that service is unnecessary.
A second Prepare changes which groups run and when Stop can hold.

All tags: [81b3aad3bc](https://github.com/hearsay-tools/squeal/tree/81b3aad3bc4d54bd98fa95dacc3ba922d461815e),
TS 0.1.811. D/H = `rust/crates/squeal-{daemon,hooks}/src`. Paths below are in D
unless marked. [212–220](../tasks/wave-7.md) are briefs, not joined code.

## Smallest failing gate [verified by experiment]

With the helpers of D `../tests/socket/native.rs`, reproduce the response cut:

```rust
let op = Op::Control { epoch: history() };
let mut poll = slow();
poll.harness = Harness::Codex;
poll.action = Action::Poll(WaitId(format!("w{}", "ab".repeat(16))));
let encode = |r| success(r, pending("cd")).encode(&op, &poll).map(|_| ());
assert_eq!(encode(Route::History(history())), Ok(()));
assert_eq!(encode(Route::Engine("ef".repeat(16))), Err(Refusal::Invalid));
```

This refusal is **correct for a bound token**. `service/registry/history.rs:17–69`
retires that book on registration. `service/hooks/native.rs:40–49` routes
Control through `Bound(epoch)` before dispatch. Even bypassing that lookup,
`socket/native/response.rs:203–225` pins the response and
`invocation/native/controls.rs:30–75,126–174` keeps the old route and operation
[read in source code]. A checkout table alone cannot carry the next Poll or vote.

**Coordinator integration gate [inferred].** Exercise the proposed
`Route::Unbound` (Pending only) and `Operation::Observe` (Poll/Cancel) **before**
that lookup. Rotate once on a peer, register this root, then observe the new ID.
Require one engine binding, next Poll and any vote on tag 9 at that exact ID
and server. Alternatively terminal history answers keep their own vote route.
Reject the spent ID and any later switch. Keep the negative control above.
Neither 213's table nor 219's two transfer frames own this client/dispatch join.

## One schedule [verified by experiment, policy only]

Linux x64, `~/.cargo/bin/rustc --edition=2024` 1.100.1, temporary stdin harness:
compiled `squeal-json`, H `lib.rs` types, `traits`, `codec`, `stop` (unused
fingerprint normalizer stubbed unreachable), D `socket/native` operations and
response without framing. Synthetic ms from entry 0. Codex main, registered,
turn 0, edited, one hold left, required tests `[a,b]`, only `a` open, Down,
no endpoint. Use `FastRead.recorded=true`, active unguarded Stop, Fast wait 0,
`Slow::begin` wait 1000. All other facts default.

| ms | Call | Observed |
|---|---|---|
| 50 | Fast poll | End with handoff |
| 100 | Slow poll idle with stamp 50 | Pending by 1100, `a` spent offline |
| 350, 600 | `into_progress` then `restore` once at 350, poll twice as peer | Both Pending by 1100. Second export on clone returned None. |
| 850, 851 | Same machine, Up, endpoint, both open | Request only `b` by 1100, then Pending 249 ms |
| 1100 | Both still open | TakeTurn, waited 1000 ms |
| 850 control | Restart Slow with original start | Request **both** by **1850** |

H `stop/slow/progress.rs:99–120` disables export on restore. Carry the machine,
Git result (including failure), clocks and first nonce locally. Compare durable
turn before using the new receipt turn (`receipts/mod.rs:70–77` starts at zero).
TS `src/harness/shared/stop-slow.ts::waitForRequired` spends names before
`src/core/slow/stop-wait.ts::requestGroups` checks for an endpoint [read in source code].

**200 [read in source code].** `service/hooks/drive/slow.rs::decide` installs
only a checked tentative poll. It keeps the first accepted stamp, not the last
read. `run` checks it before request. `stop_facts/guard.rs::revalidate` checks
it inside TakeHold. A matching timestamp and durable turn alone are insufficient.

## Joined barriers to add [inferred, not run]

1. **212/215 + coordinator.** Issue before Fast End. Let a different session
   finish a private vote between observations, then launch a linked root.
   No receipt should cross owners. Conversely launch *during*
   suspended output: 142 invalidates that vote, not the observer slot
   (`launch/witness.rs`, `receipts/private.rs`). 192 `settlement/observer.rs`
   issues RecordWait and both commitments together. It permits several issues
   per turn (`settlement/observer/slots.rs::vacancy`): one burn per issue, not proof of one
   caller. Never also run the ordinary record path. Private terminal uses
   `finish_observer` with the guarded hold instead of transfer.
2. **219/220 + coordinator.** On Ready reserve capacity before burn. Gate root
   registration **between confirmed peer burn and Finish**, not just after
   peer Poll. Same server, settings, policy, g, durable turn and handoff.
   Requiring the retired peer here strands Fast's delegation without any I/O
   loss. Test first engine admission while still unbound, never replacement of
   a selected engine. 193 `observer_proof.rs` needs confirmed burn before Echo,
   one two-second window and pop before validation. 207 `observer_data{,/progress}.rs`
   requires a local Original and checks the accepted nonce at restore. Do not
   extend admission or cap the later wait at the challenge deadline.
3. **213/214 + coordinator.** Race a separate Observe Cancel against checkout
   before binding: acknowledged cancellation means no dispatch, successor or
   charge. After binding reject that Cancel. Race tag 9 Cancel on the first
   engine Poll before defer or `Step::win` too. A local flag during blocking I/O is not
   an acknowledged cancellation. Without cancellation require one issue, one
   burn, only `b` submitted and one guarded TakeHold before output. Vetoed news
   stays owed, not another charge (`service/hooks/drive/slow{,/report}.rs`,
   `../tests/service/slow/{movement,handoff}.rs`). Equal-ms replacement End
   must invalidate the accepted nonce; Trim alone must not.

**Limit [inferred].** A transient engine between polls is an observation gap ([206](wave-7-contention.md)). A lost
Finish reply may hide a committed effect. Neither permits retry. No joined
service, TS race or output was run. The codec incompatibility and restart delta
are demonstrated, not a proven D15 loss or duplicate in the future join.
