# 032-206: Slow can interrupt Fast before launch

**Use read-only hints for empty waits, not for Slow progress [inferred].**
One real RecordWait already breaks a concurrent private Fast preflight.
Removing periodic opens reduces interference but cannot settle that race.

All tags: [ac918d0bbd, TS 0.1.811](https://github.com/hearsay-tools/squeal/tree/ac918d0bbdf0d298d78af25d0795cc384a1c8b6f).
D/H = `rust/crates/squeal-{daemon,hooks}`. Numbers refer to [Wave 7](../tasks/wave-7.md).

## Disposable cuts [verified by experiment]

Linux x64, rustc 1.100.1. Real `squeal-dev` pair children, synthetic Claude
main sessions, `requireSlowSuite:true`, no test runner. Each probe used D
`tests/service/native_pair.rs` helpers in a temporary `git archive HEAD`.
Initialize with `Daemon::init`, open resume registrations, shut down before
private calls. Separate fixtures unless stated.

| Question | Cut | Observation |
|---|---|---|
| Can an unrelated session lose payment? | `contention206`: one clone, five distinct `Prior::Paired` starts in sequence. Gate each after Context + report, before `verdict(true)`. Interpose another session's real StopSlow `RecordWait` once, then `Private::<()>::open`, Main snapshot and close at +250, +500, +750 ms, finally snapshot alone at +1000. | First four witnesses disappeared, four `Transport(UnexpectedEof)`, each original generation still owed. Snapshot alone retained witness, `Ok(true)`, debt cleared. |
| Can one overlap prevent launch eligibility? | `preflight206`: ordinary stop file `{"at":5,"tree":"old"}`. Gate Fast `Preflight` during Git as in D `tests/service/preflight.rs::wrapper` (500 ms entry limit, 65 × 10 ms maximum gate sleeps). Before release run same-session StopSlow `RecordWait`, or one empty private poll as above. | Both returned Fast `Refused(Unavailable)`, original mark intact. Main snapshot alone: eligible, mark removed. |
| Starvation? | Hold one idle private owner across Fast preflight and a separate 80 ms `launch::ensure` experiment. | Preflight unavailable. Ensure timed out after 16 probes. After close, separate control eligible, Ready within 2 s, shutdown and lifetime release verified. |
| Can hints miss an engine? | `between206`: after RecordWait, read absent socket and Main, start foreground daemon, register same root, check `stats`, shut down and reread. | Active registration between absent sockets in 84.66 ms. Same generation, TurnStamp, matching wait, no handoff both times. Not proof of validation or identical databases. |

From the copy's `rust/`, `GIT_NO_REPLACE_OBJECTS=1 CARGO_PROFILE_TEST_DEBUG=0`,
`~/.cargo/bin/cargo test --locked -j 2 -p squeal-daemon --features daemon-allocator
--test service FILTER -- --nocapture --test-threads=1`: one passed per named
probe. Same prefix with `--test suspension a_linked_peer_launches_and_retires_while_stderr_is_full`:
1 passed (blocked 1 MiB child write, peer launched, old vote failed);
`--test settlement handoff`: 4 passed, including Trim and identical-ms End.
`~/.cargo/bin/cargo test --locked -j 2 -p squeal-hooks --test slow_progress`:
11 passed. Synthetic Codex polls: offline `a` at 100, both open on arrival
at 400, request only `b` by 500. Starting at 9850 interrupts Down since
100: no takeover at 10100, unlike uninterrupted Down.

## Why [read in source code]

Paths below relative to D `src/` unless marked.

`launch/{guard,witness}.rs` removes the clone-wide witness on **grant**,
not on a busy attempt or SQL mutation. `receipts/private.rs` and
`service/preflight.rs::child` each need their original suspended inode,
the latter across Git. `launch/mod.rs::ensure` sleeps ≤10 ms between attempts;
private preflight does not. Code in `service/hooks/{prelude,native}.rs` uses
`record_wait_stamped`, not `record_wait_issue`, rejects unguarded Slow
admission and allows only paired collection on history. The repeated open
schedule and held gate above are injected, not an installed observer loop.
No evidence of starvation under ordinary 250 ms spacing, actual host receipt,
duplicate display or full parallel Stop outcome.

`writer/database.rs` permits zero-busy-timeout read-only snapshots, not
ownership. `hook_presence/history.rs` needs exclusive lifetime plus socket
absence or a pinned inactive peer. `service/hooks/lifecycle.rs` refuses active
observations older than 10 s. See `stop_facts/NOTES.md`, `hook_read/guard.rs`,
`service/hooks/drive/{slow,idle,fast}.rs`, `consumers/handoff.rs` for guards.

## Ownership split to test [inferred]

1. Keep [183](wave-7-observer.md)'s **one event owner**. If Ready already, pin
   that service and keep unbound state there, outside retiring history books.
   Otherwise one bounded trusted child, not one 151 pair per poll. Under
   verified absence issue `settlement/observer.rs::record_wait_issue` once with
   policy, settings, identity, generation, durable turn and clock binding,
   before checking holds. Drain and release. No second RecordWait. Test
   ordering admission **before** lifetime acquisition, not bypassing 142 on
   grant. No Fast priority today. Checking for a witness first races grant and
   cannot distinguish Git from orphaned output. Never wait for its removal.
   Deferring issue can miss Fast's 500 ms record window. A prior
   registration-wide record can already delegate; failed issue can lose a hold.
2. Before handoff, probe the socket and use `writer::snapshot` (zero busy
   timeout) for negative hints. Sleep locally ≤250 ms within original 3 s
   (accept stamps up to 2 s before start). No writes, claims or retained poll
   changes. Reobserve candidates and expiry under authority. After handoff,
   **terminal-only verification is insufficient**: H `src/stop/slow.rs` spends
   names without an endpoint. Check every progress transition, including Git,
   changed open names and Down resets. For unchanged waits skip acquisition
   only where no transition is possible. Main alone cannot prove this: it
   misses sides, presence and transient engines. Otherwise use short exclusive
   `History::private`, `RecordedStop` Facts, endpoint false. Discard tentative
   polls on `Step::movement`; recheck sides, policy, presence and authority.
   Cache Git once outside locks, including failure. No lifetime, SQL or map
   lock over Git or sleep. Preserve first `handoff_stamp` through Trim, compare
   on later polls, before dispatch and in Main. Equal-ms End changes its nonce.
3. Contact the first Ready directly, even a peer. Freeze only unfinished
   progress via `Slow::into_progress` (H `src/stop/slow/progress.rs`). Preserve
   Git, spent names, group and Down origins plus the separate handoff proof (59
   min group, 10 s Down, 1 h outer). Use one 2 s window for `consume_observer`
   and the `observer_proof.rs` challenge/echo. Challenge only after confirmed
   commit. `observer_time.rs` captures before input; `Evidence::resume` checks
   boot, Linux time namespace and monotonic transit. Reject uncertainty,
   expiry, loss or replacement. Use `SlowProgress::restore` on local turn after
   comparison, reobserve, bind once. No client progress or replay. Stale beat
   alone cannot prove absence; fresh stored beat cannot supply history. Never
   treat timeout as Down or downgrade failed Fresh. Down is sampled, not proof
   of uninterrupted absence. If continuous exclusion is required, the transient
   engine cut needs a service-lifetime fence not supplied by these stamps.
4. Watch cancellation and EOF throughout. Win before effects or transfer.
   Private terminal: reobserve, revalidate original guards in
   `finish_observer`, burn with optional TakeHold before news. Suspend only the
   exact report for bounded output, never hold lifetime. Idle: retain waiter
   lock, hint empty scope only; guarded Trim immediately (K→L→K), reserve and
   reread Wake, Seen only at timeout. Short Fast: hint pending/record only
   within original 1500/500 ms and 2 s total. Preserve absence or consumer
   fences. Neither needs Slow transfer.

**D15 gap [read in source code].** TS `src/harness/shared/{hand-off,stop-slow}.ts`
settles after stream callbacks and spends names before requesting. Direct
`src/core/delivery/held-connection.ts` holds SQL instead. Lost payments,
launch opportunities or holds are substantive. No TS race replay or waiver.

**Open [inferred].** Re-run these gates through joined Slow dispatch,
including cancellation before burn versus lost reply after commit. Require
unchanged guard, debt and no-replay assertions. No proof yet that private
post-handoff polling can avoid repeated opens without missing transitions.
