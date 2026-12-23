# 032-520: wt5 registered one boundary late

**Hold R9. Isolate the first failed Start collection step before changing startup.**
The batch recovered registration, not the missed opportunity to inform the
agent before its first edit. Do not trade a checked view for a timely one.

[Decision 71425 and brief](../tasks/beta-7.md#520-locate-the-missing-startup-header),
docs at `4283c8f12556`. Saved evidence only. Production is R9
`590d00a501afe8b07e31dfb26066639193de36ab`. [517](beta-7-delivery-counts.md)
is a diagnostic child `1efeab21604714beb31d79eabeea3a43fc509785`, not R9.

| Question | Answer | Basis |
|---|---|---|
| Same symptom? | Yes. No recognized Start text, then registration on the first PostToolBatch in both. | verified by experiment, saved [435][a] and [517][b] |
| Where did 517 stop? | After successful Open, inside collection through offer inclusive. Probably `Unavailable`. No event-level refusal recorded. | inferred, 517 counters and R9 |
| Same as a blocked receipt? | No writing refusals on 517 wt5. The blocked wt3 got its Start. [435](beta-7-stress-recovery.md) lacks those counters. | verified by experiment, saved 517 and 435 |
| Could another root invalidate the read? | Yes, if shared evidence changes. Concurrent hooks alone do not invalidate it. | read in source code, R9 |
| Does a later header suffice? | No. Existing store, ordinary startup, not compaction or a cold handoff. | read in official docs, 032 D15–16, 011 C9, 012 CC2 |

## What the agent saw (verified by experiment, saved 435 and 517)

Both default stress cells had six ready roots before the sessions. Each
`cell.json` baseline had 500 current files at revision 0. wt1–5 inherited
500 and executed none. See `bench/paired-start.mjs:146–176` and
`bench/paired-cell.mjs:123–130`. In each `session-wt5.jsonl`:

- L1 Claude `startup` exited 0, empty stderr, null text (435/517: 942/680 ms).
  L2 summarizes the same call. L3 Edit PreToolUse was silent (354/275 ms).
- L4 first batch (295/199 ms) recorded registration **4,323/4,134 ms after
  L1**, same session. L5 benign m470, hash prefix `dd27202e0f3b`, passed at
  revision 1. L4 was not that verdict. It showed revision 0, primer, zero
  known failures and **0 of 500 current**, identical to wt1–4's L1 in each
  cell. wt0 showed 500 current. All five peers had silent first batches.
- 435 wt5 pushed the first break only (1/8). 517 wt5 pushed 8/8. In 517
  wt3 pushed 0/8 with one ambiguous silent Main result and 500 writing
  refusals. Neither this nor the broad wait failures explain the Start miss.

Archived TS stress wt5 controls `5ccbbc7cc169` and `f5d84456cfeb` registered
at Start (316/191 ms), showed 500 current, had silent first batches
(169/142 ms) and pushed 8/8. Neither failed Rust leg has a paired TS stress
result. Both 517 load-50 legs registered. **Inference, R9:** the count
difference also needs explanation, not a wording exemption. Inherited
passes need not have the complete local run witness used for recorded
current claims (`test_news/proof.rs:129–142`, `context/mod.rs:210–219`,
`delivery/registration.rs:86–145`). The conservative text alone identifies
neither a lost result nor which presentation branch ran.

## A scheduling clue, not a cause (inferred from saved cells)

Under `bench/results/*/cells/stress@rust-<commit>[-r1]/`, compare wt5 L1
with wt3 L4 (first batch after editing m66). Times below in ms relative to
wt5 L1 end, rounded after subtraction. Reg = registration text, dash = none.

| Rust cell | wt5 Start span | wt3 batch span | Intersection or gap | Start | wt5 first batch, ms |
|---|---:|---:|---:|---|---|
| [435][a] `590d00a501af` | −942…0 | −1199…+87 | overlap 942 | - | reg 295 |
| [517][b] `1efeab216047` | −680…0 | −1621…−339 | overlap 341 | - | reg 199 |
| R4 large `6f326fb8652b` | −666…0 | −784…+109 | overlap 666 | - | reg 318 |
| R4 default `6f326fb8652b` | −657…0 | −1672…−875 | gap 218 | reg | - 762 |
| R6 `14073f2a7746` | −454…0 | −1548…−780 | gap 326 | reg | - 619 |
| R7 `a9ea7ce8727c` | −447…0 | −1440…−467 | gap 20 | reg | - 600 |
| R8 `b20115f15dd4` | −441…0 | −1491…−599 | gap 158 | reg | - 599 |

R9 `bench/lib.mjs:7–25` times `execFile` through its callback with
`performance.now()`. `bench/session.mjs:66–109` records integer wall ms `t`
after parsing. Estimate each interval as `[t − ms, t]`. Subtract the later
start from the earlier end. Negative means a gap. R7's gap is
`467 − 446.557 ≈ 20 ms`. Wall resolution is 1 ms, not fractional. Scheduling,
callback and recording delays are unbounded here. Especially for R7, do not
claim separation of actual operations. These are not daemon or SQL times.

Checking every Start against every other root's `kind: hook` rows in these
seven Rust cells gives no contrary case: just those three overlaps and
misses. All 35 wt0–4 Starts succeeded. But wt3's step 0 verdict came **after**
wt5 Start in every cell, including R8 (+1,334 ms) and 517 (+1,842 ms).
Outstanding peer work does not separate them. Nor does duration: 517 wt2
succeeded in 694 ms. Fixed 3 s staggering (`bench/paired-sessions.mjs:195–199`),
load, different builds and selection after the fact limit this correlation.
A slow Start itself widens the overlap window.

## What 517 narrows (read in source code, R9 and diagnostic mapping)

Paths below relative to `rust/crates/squeal-daemon/src/` unless noted.
Join [517 cell][stats] `baseline[5].id` to `preStop.roots[].worktree`.
`counts517[0..8]` inclusive was `1 0 2 0 1 1 0 1 1`, versus
`1 0 1 0 0 1 1 0 0` on each peer. In `diagnostic.patch` (`receipts/counts.rs`,
`service/hooks/lifecycle.rs`, `service/hooks/drive/boundary.rs` and
`boundary/ordinary.rs`), Start Open counts a successful request, collect
counts entry **before** reservation, offer counts **only success**. Thus
one Start collect, no successful Start offer, two enrollments, no absent
in-turn Open, one Repeat and one batch collect and offer. Registration paid
once. Before counts zero, postStop agrees with preStop. Relaxed cumulative
book counts, not an atomic trace or per-session attribution.

**Inference, 517:** driver Busy/Conflict/Unavailable/other = 0/2/25/0.
All nine positive votes settled. Of 17 silent writes, 15 settled. Main had
24 applied, two guard misses, no ambiguity, rollback or missing ticket.
With one applied turn there were 27 finishes. Each silent Main `Ok(false)`
finishes false and returns Stale, hence Conflict (`settlement/mod.rs:127–153`,
`service/hooks/drive/effects.rs:13–24,192–205`). No ordinary news silence
submission or Slow hook. Edit peek and possible Fast Stop propagate errors
(`drive/before/peek.rs:81–87`, `drive/fast/decide.rs:50–67`, `fast.rs:253–254`,
`service/hooks/native.rs:225–269`). Assuming normal propagation and complete
same-book counts, those misses consume **both** conflicts. That leaves
`Unavailable` for Start. The driver counter in `service/hooks.rs` excludes
outer fencing. This is accounting, not an observed Start error or stage.

## From Open to output (read in source code, R9)

1. `squeal-cli/src/hook/provider.rs:107–155,201–290` distinguishes engine
   startup from consumer Open. Live Open pins registration with saved seed
   and debt (`service/hooks/lifecycle.rs:204–240`, `hook_registration/mod.rs:54–85`).
   Paired Start reached `service/hooks/drive/boundary.rs:44–85`, past the
   generation and kept/primer branches. Native did not hand off a report.
2. `collect` must reserve a current receipt, construct `Presentation`, bind
   the live owner and read `published`. Authority, expiry, entropy, filesystem,
   owner or deadline errors can stop it. Initial publication `WouldBlock`
   with a live handle means **None**, allowing saved-only Main presentation.
   Not a refusal. A lost owner cannot switch to history (`boundary.rs:87–145`,
   `hook_read/owner/mod.rs:151–166`).
3. With a cut, `project` acquires presence and external inputs, checks root,
   policy, pin, inventory, test proof and status, reads debt and saved lines,
   confirms the seed and renders within budget. A seed mismatch can yield
   conservative text. A failed projection cannot fall back. Inner engine or
   durable recheck mismatch yields an I/O error mapped to `Unavailable`.
   The **later** Main snapshot checks saved turn, debt, seed, side facts and
   optional guard together. False here is **Conflict**, not the same error.
   Snapshot errors can still be `Unavailable` (`boundary.rs:146–157`,
   `delivery/registration.rs:155–195,212–251`, `hook_read/owner/mod.rs:206–290`,
   `service/mod.rs:307–313`).
4. Even an attempted `Lease::offer` can fail checking encoded reply, report,
   generation, fence, bundle or preparing slot before transfer to Held.
   Expiry fits, stale or oversized replies do not fit the inferred class.
   Drop abandons preparation (`drive/effects.rs:129–151,209–244`,
   `settlement/mod.rs:79–87`, `receipts/reports.rs:39–55,109–123`).
5. Only then come transport, Claude `additionalContext` output and positive
   settlement paying debt (`invocation/exchange.rs:71–77,143–179`,
   `squeal-hooks/src/shell/{output.rs:180–209,mod.rs:179–221}`,
   `settlement/bundle.rs:259–284`). Failure there alone cannot erase a 517
   offer. Quiet exit 0 does not prove delivery. Before does not register.
   L4 fits Repeat: recheck the owed generation, supersede it and collect
   anew, not replay (`boundary/ordinary.rs:51–91`, `lifecycle/open.rs:277–312`).
   **435 remains unlocalized**, including absent versus unpaid at L4.

### Can wt3 change wt5's read? (read in source code, R9)

Yes, even without a wt5 edit. Actual shared set additions advance global
`dev.inventory.growth`, not every edit (`inventory/shared.rs:150–185`).
A changed stamp between cut and SQL fails `test_news/proof.rs:54–61`.
Changed engine evidence also fails comparison (`registration/evidence.rs:218–257`,
`hook_read/owner/projection.rs:20–38`). Even without growth, a peer can
replace shared `test_files` walks and `updated_by` (`inventory/mod.rs:169–201`).
On revalidation, a different-key publisher can turn a trusted walk into
an empty contribution to the durable hash. Changed trusted bytes also count.
Same key and identical bytes need not change it. A changed store epoch
prompts checking, not automatic refusal (`hook_read/owner/durable.rs:57–89`,
`owner/mod.rs:256–290`, `test_news/mod.rs:86–108`). No saved row dates such a
publication or proves wt5 even took the live cut.

## Contract and smallest discriminator (inferred, R9)

[011 C9](../../011-core/spec.md#c9-daemon-lifecycle) and [032 D15–16](../spec.md)
separate validation startup and grace from delivery. The 750 ms heartbeat
wait after spawn is not a warm header cutoff. [012 CC2](../../012-claude-code-adapter/spec.md#cc2-hook-events)
requires header and primer here, with payment after successful output.
`bench/paired-sessions.mjs:77–90` checks Start itself. Safe refusal preserves
uncertainty but still misses that gate. No stress exception covers it.

**Open:** which first failure, and was any shared evidence changed? The
smallest discriminator is a Start-only first-error label and refusal with
remaining deadline: reserve, presentation/bind, publication (none/some/error),
projection, inner engine vs durable recheck, final false vs error, or offer.
To distinguish the peer hypothesis in a future focused fixture, move one
different-key peer publication from before the cut to between read and inner
recheck, target unchanged. Compare growth and durable mark. Check that refusal
neither claims current nor pays debt, and one later Repeat can pay once.
No replay, weaker guard, extra wait or new run here.

[a]: ../../../../bench/results/2026-12-22-ts-590d00a501af-vs-rust-590d00a501af-default-AMD-EPYC/cells/stress@rust-590d00a501af-r1/session-wt5.jsonl
[b]: ../../../../bench/results/2026-12-22-ts-590d00a501af-vs-rust-1efeab216047-default-AMD-EPYC/cells/stress@rust-1efeab216047/session-wt5.jsonl
[stats]: ../../../../bench/results/2026-12-22-ts-590d00a501af-vs-rust-1efeab216047-default-AMD-EPYC/cells/stress@rust-1efeab216047/cell.json
