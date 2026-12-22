# 032-488: a published pass still needs a fresh read

**Hold beta.7. Ask before a fifth production wait repair.** The planner can
spend a usable last read sleeping. The three macOS failures do not prove
that removing that sleep would have settled all three. None permits using
an unconfirmed pass.

[Candidate 6](../tasks/beta-7.md#candidate-6-checks), 2026-12-22.
All Rust findings below are for `14073f2a774674e88078ece649fa5de3106d4b91`.
Under `rust/crates/`, C = `squeal-cli/src/status_wait`, T =
`squeal-cli/tests/status_wait`, D = `squeal-daemon/src`, E =
`squeal-engine/src/assembly`. Times in ms.

| Question | Answer | Evidence |
|---|---|---|
| Was the direct result late? | No. The last reported selection and worktree snapshot differ. | verified by experiment (supplied macOS run) |
| Was the same proof failure observed directly? | No. Only the boundary relay shows the natural checkpoint change. | inferred |
| Does pacing forfeit useful time? | Yes, even with repeated constant-cost plain reads and no wake slip. | verified by experiment (staged planner below) |
| Would one immediate recheck suffice? | For some budgets, not for missing proof, continued movement or insufficient time. | inferred |

## What the three waits saw

**Verified by experiment, [macOS job 157478533203](https://github.com/hearsay-tools/squeal/actions/runs/51008485952/job/157478533203)**,
lines 1489–1515, 1603–1669. All three returned 3, `timeout/unsynced`,
`result: none`. The late, crossing, continuously moving, rekey and long
pending controls passed. Unlike [477](beta-7-macos-status.md), both relays
had traffic and neither reported a transport error.

- **Direct, 2500.** From observed body entry: before spawn 0.506, release
  completed 2000.710, consumed by 2045.028, exact new file-key pass absent
  at 2359.510, present by 2372.560. Reaped 2542.940, parent duration
  2540.664, `waitedMs` 2525. **Selected running, but worktree already
  current: one passing file, two passing checks, same revision 1.**
- **Boundary, 2500.** Stats 17. First Refresh at 25 expired. Second at
  1738 took 639, spanning release at 2086.23. It returned ready, running,
  not executing. Readers 2380–2412. Before 2418 pending, pass count rose
  by 2419.48, proof 2427 pass. Same split as direct in the JSON. No plain
  Status request logged. Waited 2510.
- **Movement, 900.** Already passing. Stats 27, Refresh 36–742 (includes
  600 injected), readers 748, before 757, deliberately flipped proof 766.
  Plain Status arrived 833, expired without reply. Waited 916. The stored
  file stayed current. No fresh agreeing pair.

**Read in source code.** `T/pace.rs:46–94,130–178`, `pace/publication.rs`
use an entered body, new running key and read-only autocommit samples
through reap. The 100 ms primer alone proves none of that. The final key
assertion follows the failed exit assertion. `T/boundary.rs:28–91,168–189`
counts passes, not keys. `T/movement.rs:16–38,135–149` first settles the
file directly. `T/relay.rs:57–65,109–144,249–280` and `relay/transport.rs:76–129`
date request receipt **before** the rule and reply arrival **before** the
client write. `EXPIRED` checks the forwarded envelope at reporting time,
not the instant the client gave up.

**Inferred.** Direct deadline bounds are `0.506 + 2500` to
`2542.940 − 2525 + 2500`. Publication led by at least 127.94. Release completed about
48.43 after the parent target, including the write. Neither this nor the
25 ms overrun measures CLI wake slip. The 328 ms between consumption and
publication observations is not a measurement of CPU or a pacing sleep.

## Why a current worktree is not proof

**Read in source code.** `C/mod.rs:89–235,293–330`, `live.rs:89–122`,
`selection.rs:47–81,113–159`, `snapshot.rs:11–30`, `named.rs:116–136`:
within one pass, the pinned call and reader query precede selection, then
before, a separate status read, proof, and a store-marker check if eligible.
A selection can predate publication while the snapshot includes it.
`moved` requires differing checkpoints/revisions or a checked pass failing
marker validation. Missing proof alone is **not** movement. `unsynced`
precedes `pending`. The time is sampled after any final sleep, before
printing. Unlike 477, direct did not retain a synced pending pass. It
does not date proof or establish `moved`. Boundary must reject its split.

**Read in source code.** With no remote summary (`C/wake.rs:10–17`),
the first probe has a 750 ms cap. Failure leaves `refreshed=false`: the next
call is **another Refresh**, not Status. It gets the remaining wait. A failed
probe also pays for selection, snapshot and pacing. For example, 760 spent
including 750 in Refresh with 1720 left schedules 860 asleep. Do not count
all 1713 between requests as service.

**Read in source code.** `D/service/mod.rs:243–270`, `registration/handle.rs:201–217`,
`registration/drive.rs:262–325`, `registration/drive/refresh.rs:18–56,127–164`:
plain `Status(false)` reads the last observation. A running local node:test
without a checkpoint join instead forces reconciliation on Refresh. The
active adapter can hold up discovery until release (`E/drive.rs:155–213`,
`E/mod.rs:304–313`, `E/status.rs:95–119`). Ready inventory can precede result
acknowledgement. The hook's `Fresh` settlement fence is **not** this RPC.
The relay's 639 includes time while gated, not 639 of plain-call cost.

## Replaying the planner, not guessing Darwin scheduling

**Verified by experiment.** Export `GIT_NO_REPLACE_OBJECTS=1`. In scratch
use `git show 14073f2a774674e88078ece649fa5de3106d4b91:rust/crates/squeal-cli/src/status_wait/pace.rs`
for `pace.rs`, below for `replay.rs`. `rustc --edition=2024 replay.rs -o replay && ./replay`
(Rust 1.100.1): exit 0, 13 assertions. No modified product, clock sleeps,
provider, daemon or performance measurement. These are input budgets, not
observed pass costs. Start with 10 discovery, 2500 deadline, identical
plain calls and other work across the two plain passes.

```rust
mod pace;
use pace::{Next::*, Pace, Spent, may_start};
use std::time::Duration as D;
fn main() {
    let ms = D::from_millis;
    for (first, plain, moved, left, expected) in [
        (400, 20, true, 50, End(ms(50))),
        (290, 60, true, 80, Pass(ms(30))),
        (411, 10, false, 59, End(ms(59))),
    ] {
        let mut p = Pace::new(true);
        let mut step = |l, cost, call, refresh, moved| p.next(ms(l), ms(60),
            Spent { pass: ms(cost), call: ms(call), refresh, moved });
        let a = 2490 - first;
        let b = a - 1000 - plain;
        assert_eq!(step(a, first, first - plain + 2, true, false), Pass(ms(1000)));
        assert_eq!(step(b, plain, 2, false, false), Pass(ms(1000)));
        assert_eq!(b - 1000 - plain, left);
        assert_eq!(step(left, plain, 2, false, moved), expected);
    }
    assert!(may_start(ms(10)) && !may_start(ms(9)));
}
```

**Inferred from replay.** (1) Publication during 2430–2450 moves the cut.
The planner ends with a complete 20 ms pass **plus 30** available. (2)
Publication at 2372 between selection and proof in 2360–2420 leaves 80.
Sleeping 30 leaves 50, too little for a 60 ms pass with proof near its
end. Immediate would leave 20 spare. (3) Even with **all cuts valid**, a
pending pass ends at 2441. Publish at 2442. A 10 ms pass after a 30 ms
pause would fit, but the planner sleeps all 59. A movement-only change
cannot catch this. No injected delay on a lone read is needed. This proves
the scheduling choice, not a second CLI execution or a Darwin cause.

## Can an immediate recheck help?

**Read in source code.** `C/pace.rs:76–108` reserves non-call work plus the
last plain call (Refresh fallback), plus 30, at least half the remainder
before a plain sample, capped at the period. First movement normally gets
60 per page rather than 1000. In both relay tails the fallback exceeds
time left. The planner still requires **30 sleep and 30 remaining**, else
sleeps to expiry. After waking it requires only 10. `pace_tests.rs:258–275` checks
last-pass sizing only with at least `4 × (plain + 30)` left after Refresh.

**Inferred.** Bound the CLI start between relay start and Stats receipt
(whole ms truncated). Deduct reply delivery, client processing, any slip
and the **whole** fresh pass, not just its first call.

- Boundary: deadline before 2518. At proof **under 91** remain. With 30
  sleep the injected 70 alone is impossible. Even immediately, less than
  21 remains for everything else, not 30 cushion. Repeating the previous
  32 ms readers cost would rule it out. No proof it would repeat. The
  log cannot distinguish ending below 60, a late wake below 10, or losing
  time before another request reached the relay.
- Movement: deadline before 928. Under 162 at proof, under 95 at Status.
  Of the 67 gap, 30 is planned, about 37 is delivery, scheduling and setup
  combined. The 706 includes the 600 rule, not 706 of daemon work. Saving
  30 could help, but 70 plus all remaining work still has to fit. The
  first proof also runs close to the separate 750 ms probe cap.
- Direct: no 70 penalty. One immediate pass could help **if** movement
  was detected and enough time remained then. No such timing is logged.
  No trace here proves a whole usable pass remained at the decision.

## Decision and smallest checks

**Read in source code.** [011 C6 and C15](../../011-core/spec.md) require
one-second ordinary polling and a coherent final read. Stable 0.1.812
`ace84ed8f3`, `src/cli/wait/{wait.ts:267–302,presence.ts:25–34,named.ts:118–149,247–295,status-table.ts:203–216}`,
`src/cli/status-sync.ts:108–122`, `src/core/status/open.ts:15,149`: sync can
end a pause early. The deadline read starts at or after expiry with a full
1000 ms busy timeout. One transaction supplies snapshot and verdict. A
ready settled answer precedes timeout. `deadline - 1` dates promotion
standing, not result eligibility. Native proof RPCs must still finish in
budget (`D/socket/client.rs:147–163`, `C/NOTES.md:88–104`). Do not copy a
post-deadline read or use a stored pass alone.

**Inferred recommendation.** [R5 repair 3](../tasks/beta-5-r5.md) bounded
polling. [F4](beta-5-r5-confirmation.md) exposed its missing plain-call cost.
[Repair 4](../tasks/beta-5-r6.md), decision 11468, `c77d15af04`, priced it
and bounded movement. [484](../tasks/beta-7.md#484-status-relay-and-last-second-publication)
was test portability, not a reset. Under [032 D2/D15](../spec.md) and
[process step 6](../../../process.md) seek human approval for **production
repair 5** in `C/pace.rs` alone as scheduling owner. Separate the sleep
floor from the start budget. Consider spending the existing first moved
recheck immediately in a tight tail, once, and budgeting the last stable
poll by measured work. Keep the actual wake guard, full new proof, original
RPC deadline, ordinary cadence and bounded read counts. No daemon change
established. Cost: potentially one more full read; earlier observation can
also precede settlement.

**Inferred test proposal, not run.** Pair deterministic planner assertions
above with real reads. Keep all gates, 1950/2500,
1800/1500, 600/900 movement, every 70 ms plain delay and the 3 s cap.
In an additional 2500 relay control, hold the full-deadline pass's pending
before reply until the exact new key publishes. Forward it unchanged,
then require a real passing proof. Record the request deadline, client
receipt, selection, proof, marker, planned and actual wake and complete
replacement cost in a test-only trace. Missing either side fails setup.
Require a new matching pair and unchanged key for success, never the
mixed pair. Keep the unmodified direct case to detect relay effects.

For a deterministic check replay those observations at fixed time
left **after proof processing**: at 95 a 30 gap plus 70 call cannot fit,
but an immediate 85 ms complete pass can. At 65 even 70 alone cannot fit.
At 115 the 85 ms pass fits with the full cushion. Assert both admission
and deadline rejection. Do not make CI race for a 25 ms margin. Retain
all-moving, late, rekey, long-wait, 9/62 and manual-work checks and real
macOS CI.
