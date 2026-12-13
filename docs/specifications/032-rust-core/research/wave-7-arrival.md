# 032-153: Waiting across first arrival

**Recommendation [inferred]: keep Slow's unbound loop in one trusted event
owner.** A new owner can check current eligibility, not reconstruct earlier polls.
The ordinary caller can keep a deadline and observations for comparison.
It must not decide which requests to suppress or when to charge a hold.
A child solves local continuity, **not** transfer to an arriving service.

All tags refer to [46190b1fbc](https://github.com/hearsay-tools/squeal/tree/46190b1fbc32d24ea0aa4c7b1801c6ea6117757d)
(TS 0.1.811). D/H/C = `rust/crates/squeal-{daemon,hooks,cli}/src`,
V = D `service/hooks/drive`, T = `src/harness/shared`. Numbers refer to
[Wave 7 briefs](../tasks/wave-7.md), not assumed implementations. This
extends [134](wave-7-route.md) with the actual drivers.

| Before binding | What can cross as a comparison? [inferred] |
|---|---|
| Slow before accepting a handoff | Confirmed RecordWait, generation g and 133, original entry, unchanged policy. No second record. |
| Slow after handoff | Compare the accepted stamp too. Neither it nor a matching current open set authenticates prior Git, elapsed group/down time or asked names. |
| Claude idle | Original timeout and first g/133. Rebuild scope, including any **committed** trims. Never transport a wake decision. |
| Fast missing main | Pending hints only. Two absent reads cannot exclude registration and departure between them. |

## Same arrival, different obligations

**[verified by experiment] rustc 1.100.1.** Synthetic calls to H `stop::Slow`.
Codex, entry and turn 0, idle handoff 100, edited, one hold available,
tests `[a,b]`, wait 400 ms. First poll Down without endpoint, then Up with
both open and endpoint at 400 and 500. No requests executed.

| First offline poll (ms, open) | Request at 400, by | At 500 |
|---|---|---|
| 100, a | b, 500 | TakeTurn, waited 400 |
| 100, b | a, 500 | TakeTurn, waited 400 |
| 350, a | b, 750 | Pending to 750 |
| restart with original entry | a and b, 800 | Pending to 800 |

With wait 20,000, a open, Down at 100 and 10,100: TakeTurn, waited
10,000. Insert Starting at 9,850: Pending to 20,100. Change the accepted
handoff from 100 to 200 at 350: Silent. **[inferred]** settle passing at
600 in the first row. Restart sends the previously skipped a and can lose the only
hold. Backdating a late observer to handoff instead charges too early.

Probe recipe: from `rust/`, `~/.cargo/bin/rustc --edition=2024 -o "$tmp/arrival" -`
then run that binary. Temporary stdin harness loaded H `traits.rs` and
`stop/mod.rs` via `#[path]`, H `lib.rs` lines 14–15,32–33,75–130 for
constants/types. Aliased `JsString` to `String`, stubbed unused
`TempRoots::renormalize_fingerprint` with `unreachable!()`. For each table
row call `Slow::begin(Harness::Codex,0,0,400.,&required).unwrap()` then
`poll(ms,&view,&required)` at the listed times, other fields default.
No store, service, transport or TS execution.

**[read in source code]** T `stop-slow.ts` (`handedOver`, `waitForRequired`,
`decide`), `no-edit.ts`, `stop-required.ts`, `src/core/slow/stop-wait.ts`:
a name is spent **before** checking remaining time or finding a daemon
record. Request errors do not erase it. TS loops immediately after asking,
then samples downtime. H `stop/slow.rs` inserts before checking endpoint
but only inside the whole-ms request window, skips requested stop and
starts Down before requesting. Refinement alone asks nothing. Up or a
running start resets Down, not group time. A requested stop excuses open
work, not untold failures. TS reads required policy once and starts its 3 s
handoff wait after setup. H accepts stamps from entry −2 s to entry +3 s,
not after now. Group time starts after handoff and any Git probe, capped
at 59 min inside the hour. These timing differences can change actions.

V `slow.rs` `begin` records even at cap for eligible registered main,
including sequential Antigravity. `run` skips missing consumers; TS record is
a no-op there but `handedOver` can still see a later registration. V
`decide` refuses a missing record and defers a raced History handoff for
live evidence. Its H Pending branch returns **before** `s.recheck()` even
though `poll` can change asked and clocks. V `step.rs` keeps one monotonic
clock, cached HEAD including failed probe, and machine in `Parked`. Only
Poll restores it. Prepare starts again. `slow/report.rs` commits TakeHold
before same-revision news or decided fallback. Lint dispatch is a stub.

D `consumers/epoch.rs`, `settlement/turn.rs`, `receipts/mod.rs`: End,
Trim and CountHold can change the turn slot **without** changing 133.
ResetPrompt rotates even at zero. `TurnStamp::current(tx)` compares g and
epoch, not the handoff. Even identical End writes in one ms are not
separately identifiable. `Authority::current` checks pointer membership,
not `writing`. D `hook_read/guard.rs` compares current evidence, not the
history of reads. No field there proves a continuous Down interval.

## Smallest split to test [inferred]

```text
Expected = Registered(g, TurnStamp, optional LeaveStamp) | Missing(AbsenceFence)
Local = {identity, entryClock, hostEnd, expected, cancelled}
TrustedSlow = {recorded, entryPolicy, progress: SlowProgress}
SlowProgress = AwaitHandoff | Accepted(at, treeProbe, optional Groups)
Groups = {since, downSince?, asked}                  // trusted, event-local
observe(Local, progress) -> Sleep(ms) | ProbeGit | NeedOwner | Stop
admit(owner, expected, event, trustedProgress?) -> Bound(route, reply) | PrivateTerminal | Miss
```

1. **Local, no wire change.** Keep 116's waiter lock through output and
   vote. Sleep locally. Use short Main reads for registration, handoff,
   empty idle scope and hints. End grace on first registration, not engine
   readiness. Never retain SQL, writer, claim, lifetime or reservation over
   sleep or Git. Check cancellation before dispatch. No private WaitId.
   146 needs actual absent-root authority for presence. A hint cannot advance
   trusted history. For a trusted private observation require validated
   absence under lifetime, 143 recorded Stop facts, endpoint false, side,
   policy, presence and Main rechecks **before retaining progress**. Separate
   Git outside ownership; recompare on return. A dirty/failed probe followed
   by clean Git at arrival must not become a fresh no-edit exemption.
2. **At admission.** Split 120's record-only prelude from driving. Confirm
   g, harness/version and `Prior::waits`; this registration-wide slot is
   not event identity. Under lifecycle exclusion resolve the real pin,
   compare expected stamp, actual turn, accepted handoff if any and relevant
   priors together in Main, recheck the same pin and no writer in flight.
   133's durable counter is **not** `Pin::turn()` (new enrollment starts
   at zero). Use the local turn for H only after comparison. 144's exact
   leave stamp guards children, not handoff. Reobserve under the chosen
   owner. Never downgrade failed Fresh. Recheck outside SQL and use 122's
   guard plus exact conditions in immediate jobs. Use tentative polls:
   `TakeTurn` and `Wake` finish H machines. If a hint disappears before
   any effect, continue the original budget, not a finished machine.
   A private nonterminal Trim needs a distinct short guarded job and
   confirmed completion, not a held offer or a private poll token. If
   binding instead, keep one 127 route and rotate only its wait ID. Win
   cancellation before Trim, Seen, dispatch or takeover. Limit each group
   batch to 2 s and remaining whole ms. A failed submission is not proof
   of completion. No claims from inspection or recorded results.
3. **Boundary still needed.** 149 permits compare fields, not trusted
   progress. 151 is one operation plus optional terminal vote, not a
   persistent observer. For private-only work one bounded child could keep
   the machine until terminal admission, watching EOF and original expiry.
   For arrival after progress require a separately trusted, single-use
   owner-to-owner transfer bound to this event, settings, policy, identity,
   clocks and accepted stamp. Preserve tri-state Git and elapsed transit.
   Import only unbound progress, never a pin, result, decision or wait.
   A typed service-local constructor could resume H from that progress
   rather than `Step::take(Prepare)`; retain 127 unchanged thereafter.
   Reject replay, excess names (1,024 / 256 KiB retained, separate frame
   cap) or changed policy; never truncate. No such proof in these briefs.
   A child sending ordinary client fields is insufficient. Neither delaying
   the group clock until arrival nor refusing every arrival preserves holds.
   Keep this integration open. Bind once only: even 145 history Pending
   cannot follow a later engine. In particular, if a peer owns the clone,
   parking on its history book before Fast registers this root risks
   retirement after Fast has trusted the record. Test keeping pre-handoff
   observation separate from admission on that same server. Do not lose
   the server pin. Never replay ambiguous work.

## Barrier fixtures [inferred, not run]

Use initialized disposable scratch, absent clone and peer-only controls.
Check streams, exit, requests, slots and next two boundaries.

- **Slow.** Start idle. Record before Fast launch. V `fast/decide.rs`
  predicts End and uses `stay_idle_at_stop` on null news. Require unchanged
  133 through silent End, unlike prompt then identical idle in one ms.
  Repeat table across actual arrival. Feed forged empty/full asked sets
  and early/late clocks: reject, never act on them. Race trim (nonrotating),
  changed handoff, same-key retry, requested stop with untold failure and accepted
  wake. Only the surviving eligible turn spends one hold, even on lost news.
- **Idle.** C `hook/provider/wait.rs` currently waits for an engine within
  grace. Register at 9,999 ms, arrive at 10,001 with timeout 20,000. H
  `IdleWait` stayed Pending at both times [verified by experiment]. V `idle.rs` and
  `idle/wake.rs`: check out even on first call, claim and reread Both
  (129 for deliberate history, Fresh otherwise) before wake. Commit quiet Trim
  immediately under guard, not just locally: K→L→K can otherwise wake a
  later failure. Race prompt, slow takeover, cancellation and lost stderr.
  No stale takeover. Compare null vs missing key and unkeyed legacy.
  Positive wake only tells selected entries (Claude stderr, exit 2).
  Timeout touches Seen once, not during empty polls. The extra 2 s are
  for that touch only. Kill after trim and before output: no view advance.
- **Missing Fast.** H `enter` unregistered Codex, fast pending, wait 500:
  Pending at 200, PrepareNews(register) at 500 [verified by experiment]. V `fast.rs`
  registers **before** polling. T `stop.ts` waits after ensure before seed.
  Use 148's pinless pending check, not 122 (requires a consumer). Preserve
  the 2 s host deadline, capped 1,500 ms pending window and overlapping
  500 ms record deadline. No pending delay while held. Never synthesize a
  pin or adopt a competitor. Check no pending, timeout and quiet skip.
  Release failing producer during wait: first header, not next boundary.
  Cancel before seed: no registration. Race open then end: refuse. D
  `consumers/departure.rs` deletes 133; `service/hooks/fence.rs` changes
  counter is engine-local. Need continuous absence evidence across owners,
  e.g. a lifecycle counter surviving deletion, checked at `open_at_stop`.
  A `departed:` millisecond can repeat.
- **Blocked output.** Under 142's proposed sentinel, suspend A, let an
  unrelated private B acquire and release without writing, then accept A.
  Resume must fail even with unchanged priors: possible duplicate, not
  evidence of active replacement. Avoid acquiring for empty hints. Compare
  with no B: only the same unexpired suspended book can resume and settle
  exact priors once. Repeating unrelated private acquisitions every 250 ms
  can prevent settlement throughout a slow output. Measure duplicates. Separately
  replace an active root during a parked poll or offer: retire and drain,
  reject old tokens even after successor exits. Never redirect a vote.

Source anchors for these comparisons: D `consumers/{epoch,slots}.rs`,
`settlement/turn.rs`, `receipts/{mod,submission,waits}.rs`, `service/hooks.rs`,
`hook_read/guard.rs`; T `waiter.ts`, `src/core/delivery/turn.ts`; D
`../tests/service/{fast/live,fast/races,idle/cuts}.rs`. No D15 waiver.
