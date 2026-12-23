# 032-490: when is the last read worth starting?

**Keep one immediate recheck per wait, not one per change. Preserve a
useful pause when the measured replacement still fits.** A change can be
another file's. Reading sooner can miss the selected file's publication.

Static challenge, 2026-12-22. No runs or candidate verdict. Source:
`14073f2a774674e88078ece649fa5de3106d4b91` (R6). Instructions and evidence:
`315ce0d68a8e344e7bbfd7b6111812d0b8ff48a4`, [489 and 490](../tasks/beta-7.md#candidate-7-checks),
[decision 57743](../status.md), [032 D2/D15](../spec.md),
[011 C6/C15](../../011-core/spec.md), [348](../tasks/beta-5-r6.md#032-348-wait-repair-4),
[488](beta-7-status-deadline.md) and [review 6 B1](../reviews/beta-7-r6.md#b1-proven-gate-failure-not-a-diagnosis-by-timing).
Under `rust/crates/`, C = `squeal-cli/src/status_wait`, T =
`squeal-cli/tests/status_wait`, D = `squeal-daemon/src`. Times in ms,
**left after the pass**, base 60 unless noted.

| Question | Finding on R6 and the proposed 489 change | Evidence |
|---|---|---|
| Repeated admission? | `rechecking` alternates. By itself it prevents consecutive immediate reads, not a second one later. | read in source code, C/pace.rs:76–101 |
| First plain cost? | A Refresh is not a plain Status sample. Neither an expensive nor a cheap Refresh bounds the next call. | inferred, C/mod.rs:125–146, C/live.rs:106–122 |
| Stable pending? | At 59 left a 30 pause leaves 29 for the **whole** pass, not just its call. R6 ends instead. | inferred, C/pace.rs:81–101 |
| Late wake? | The actual 10 floor applies even after zero planned sleep. Falling short retains this cut until expiry. | read in source code, C/mod.rs:303–333 |
| Invalid or different proof? | Neither is usable. Not every refusal counts as movement. | read in source code, C/mod.rs:209–235 |
| Long wait or snapshot? | Keep ordinary `max(1000, base)` and the existing base recheck outside the tail. No new snapshot admission. | inferred, C/pace_tests.rs:14–41,147–172 |

## Two publications instead of one

**Inferred, R6 and 489 plan.** Use 488's 2500 replay: discovery 10,
Refresh 260 (call 202), then two plain passes of 60 (call 2) after 1000
each. Only the last cut moves, at 2390. **110 remain**. The first proposed
trigger, not fitting base plus reserve (60 + 90), would read immediately.
Suppose an unrelated result caused that movement. Select the pending file
at +5, read its before checkpoint at +10. Its pass publishes at +15.
Proof near +60 moves again. Only 50 remain. The recheck cannot recheck
itself. Yet publication led the deadline by 95. R6's 30 pause selects at
+35 and can finish a coherent pass by +90. No slip or change in cost.

Keep this pause in the measured case. In contrast, [488](beta-7-status-deadline.md)'s
50/20 and 80/60 (left/work) leave zero margin or too little time after
30. Check both immediate starts, not just an earlier wake than R6.

**Inferred, first plain unknown.** With 110 left after a moved Refresh of
130 (call 72), the same 60 replacement can lose as above. But with identical
history a 105 replacement (70 call) and an already published result can
only spare 5. No first-call estimate guarantees both. With a cheap Refresh
10 (call 2) and 95 left, R6 sleeps 47.5, losing a possible 85 replacement.
With 65 left even a 70 call alone cannot finish. Admission is not proof.

## Limits to exercise

**Inferred, R6 and 489 plan.** Each sequence uses one `Pace`:

- Moved 60 with 80 left, immediate, moved 1 leaves 79, ordinary tail
  sleep 48, moved 1 leaves 30. End, not another immediate read.
- Failed Refresh 760 with 1730 left, sleep 865. Successful moved Refresh
  440 with 425 left. Spending the immediate read now can waste it. After
  the old 30 pause, stable 40 leaves 355, sleep 285, moved 25 leaves 45.
  This is where the immediate read can buy a whole replacement.
- Stable 59/29 fits exactly after 30, 59/30 does not. At 40/1 even 1 ns
  of slip loses the 10 wake floor. At 39/1 do not schedule it. A stable
  59/1 can still lead to **two** starts: pause 30, moved 1 leaves 28,
  immediate once. With `L >= 10` remaining, at most `floor((L-10)/30)+1`
  further paced starts if all other gaps are at least 30. This no-spin
  bound does not replace the 8 Status or Refresh calls in T/movement.rs or 44 starts over
  20 s in C/pace_tests.rs. Startup, wake and first promotion can bypass
  pacing (C/mod.rs:176–206,270–284). C/ask.rs:70–73 decides once.
- 19,457 files and successful phase paging give base 1200. At 2400 left
  after moved Refresh 90 (call 66), R6 sleeps 1200. Pricing one Status
  as another 20 pages can spend the immediate read seconds early. A named
  snapshot still ends at 59/1 and sleeps 30 at moved 80/60. `--wait`
  without paths shares the wait planner (C/mod.rs:105–108,155–169,295).

## Check of the proposal

**Read in source code, 489 draft on R6.** C/pace_final_tests.rs (blob
`80627332a3`) now distinguishes 110 from 80, checks the early 425 and
later 45 in one wait, and expects starts at 60, 29 and 28 for the short
stable-then-moving case. It pairs an immediate first recheck at 162 left
(730 Refresh including 706 call) with the unchanged 1200 pause above.
C/pace.rs was still R6 at this reading. These are expectations, not runs.

**Inferred, revised plan.** Charging one call separately from the other
24 avoids using the whole 706 or counting the call once per page. Keep
the period cap too: even after 5000 of work, a moved cut with 4000 left
still gets the ordinary 60 pause on R6. Compare against a bounded
estimate, not just whether the raw last cost fits. The first plain price
and future changes remain unknown.

## What the planner cannot establish

**Read in source code, R6.** Missing before or proof gives `still=None`.
A differing checkpoint or revision gives `Some(false)`. An agreeing pair
can still fail the phase, inventory, selection or row checks. Only after
those checks does a failed store-marker comparison also count as movement
(C/selection.rs:69–81,113–119). An unconfirmed pass can look like stable
pending to `Pace`. Neither permission to poll nor a stored pass replaces
the next pass's own evidence. `unsynced` precedes `pending` (C/named.rs:116–136).
D/socket/client.rs:127–163 checks identity and deadline through reply decode.
D/socket/message/response.rs:28–41,132,160 validates the service envelope,
not every inner field. D/registration/analysis/checkpoint.rs:290–295 emits
the full cut. Keep T/boundary.rs's written, complete, same-pass pair check.

**Open, inferred.** [macOS B1](https://github.com/hearsay-tools/squeal/actions/runs/51008485952/job/157478533203)
as recorded in 488 does not date the direct client's final decision or
price either relay's complete replacement. The 600/900 movement case and
1950/2500 publication gates still need fresh evidence, alongside late
1800/1500, all-moving, rekey, promotion and manual controls. No deadline,
proof or real gate changes follow from these budgets.
