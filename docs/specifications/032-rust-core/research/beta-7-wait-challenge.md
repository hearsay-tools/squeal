# 032-513: keep the later read, separate expiry from sync

**Inferred, R9.** Protect the old publication opportunity as well as the
read count. Stop for a public reason decision. This is a static challenge
of [512](../tasks/beta-7.md#512-bound-the-last-moving-read-and-verdict), not a review
of a repair. No experiments. Times below are CLI milliseconds.

Sources: [brief](../tasks/beta-7.md#decision-67676-linux-repair-and-stop-measurement),
[489](../tasks/beta-7.md#489-bounded-final-read), [511](beta-7-linux-cut.md)
and [032 D15](../spec.md#d15-which-differences-matter-2026-12-13) at
`38befc32699648368f483626e627c82cbad97e9e`. R9 =
`590d00a501afe8b07e31dfb26066639193de36ab`. R9 paths C and T are
`rust/crates/squeal-cli/src/status_wait/` and `rust/crates/squeal-cli/tests/status_wait/`.

| Question | Answer | Evidence |
|---|---|---|
| Do two slots preserve a later publication? | No, even at constant cost and zero slip. | inferred, R9 below |
| Does one advance imply at most eight reads? | No, even if the old start is restored. | inferred, R9 below |
| Does changing `settled` to `timeout` withhold a verdict? | No. `named` can still choose pass or fail. | read in source code, R9 C `named.rs:116–144` |
| Is expiry a public reason? | No. `timeout` is an outcome. | read in official docs, R9 [Status JSON](../../../../plugins/claude-code/skills/squeal/references/commands.md#status-json), lines 76–96 |

## One publication between two reads (inferred, R9)

Keep 511's moved pass ending at 1240. Base 60, moved recheck costs 84,
ends at 1384. With 1116 left, R9 sleeps 1000 since `1116 > 1000 + 114`.
The proposed `2 × (84 + 30)` reserve sleeps 888. One named running file,
no queue mutation. Every next pass costs 84, including 70 for Status.
Read the selected row and marker at +74, before at +78, proof at +81,
check the marker at +83. Publish the result and change the marker at
**2457**, same revision. The first four moves can be unrelated.

| Plan | Starts | What happens |
|---|---|---|
| R9 | 2384 | Selection at 2458 sees the result. Fresh proof, decision 2468. |
| Two slots, ordinary pending tail | 2272, 2382 | First ends pending at 2356. With 144 left sleep 30. Selection at 2456 still sees running. Both checkpoints see the result but the marker changed. At 2466 even an immediate retry cannot fit the 70 ms call. |

Check this with pass **and fail**. Moving publication by a tick across
the selection read should distinguish the cases. Status arrival alone
is not the selection. See C `pace.rs:81–134`, `mod.rs:137–175,209–235`,
`selection.rs:69–81,113–119,142–159,244–251`, `ask.rs:50–93`.

**Mitigation (inferred, R9).** In `Pace` save the old target as time left
(116 here). After an inconclusive early read, aim for that target when
feasible: sleep **32**, not 30. A minimum remaining budget alone still
allows an earlier start. Allow headroom before the extra read for slip.
Check a 5 ms slip plus 111 work: early success at 2388 versus equality
at 2500 without the advance. If still pending, that cost leaves only 112
before any gap. Never borrow time, reuse proof or skip a required gap.
No fixed estimate protects every cost jump.

## Nine starts despite a single advance (inferred, R9)

Use C `pace_tests.rs:175–208` by hand. Base 60, deadline 2500, every cut
moves. Costs `1,1,1,120` give starts `0,61,1062,1123`. At 1243, 1257
remain. One slot is 150, two are 300. Insert a cheap 1 ms read at 2200.
Even if the next start is **exactly** the old 2243, give it and successors
costs `60,45,1,1`:

- Treat 2243 as a first move: `2243,2363,2438,2469`. Gaps 60,30,30.
  R9 takes eight total; insertion makes nine without a zero pause.
- Treat it as a recheck: `2243,2410,2455,2486`. At 2455, 45 remain,
  so the ordinary 489 immediate rule can fire, then a 30 gap. Also nine.

**Check and mitigation (inferred, R9).** Count actual starts including
Refresh, not advances. Budget the extra read against the remaining cap,
including subsequent tail and immediate opportunities. If necessary use
the last available start for the protected tail, then keep an inconclusive
cut to expiry. Never rearm the advance or immediate skip. Exercise changing
costs beside the fixed-cost 8/2500 and 44/20000 controls (C
`pace_final_tests.rs:180–188`). This is not the fixed-delay relay. Keep
its permanent-movement timeout and early fresh success, the 600/900,
1950/2500 and 1800/1500 cases, ordinary one-second/page cadence, 30 ms
gap and 10 ms actual wake guard (T `movement.rs:91–149`, `boundary.rs:123–142,168–212`,
`pace.rs:102–126`; [011 C6](../../011-core/spec.md#c6-status), row 011-42).

## What can expire? (R9)

**Read in source code.** C `mod.rs:209–235,269–329` checks the store after
the RPC, tests whole milliseconds left only for non-current selections,
then samples elapsed separately. `named.rs:73–147` still determines focus,
selected failures including setups, reason and code during reporting.
`report.rs:71–130` copies that payload to both aliases and exits by its code.

**Read in official docs, R9.** [011 C15](../../011-core/spec.md#c15-named-demand)
(lines 470, 500–512) requires the deadline standing and known outcomes.
C6 line 257 makes Status JSON authoritative. `unsynced` means the sync
did not reach the results revision. `pending` requires pending work.

**Read in source code, R9.** `src/core/types/verdict.ts:42–72,147–157`
requires a closed reason with `none`. TypeScript's
`src/core/verdict/decide.ts:149–167` assumes a focused
run remains in its all-current timeout fallback. Its final read can start
at expiry and `decided settled` precedes `late` (`src/cli/wait/wait.ts:257–302`,
`src/cli/wait/status-table.ts:204–215`). This is not a measured control.

**Checks and recommendation (inferred, R9).**

- Use a **first** read, one listed current file, sync stored, matching
  proof, no focus or other impediment. There is no prior timely pending
  cut to retain and no truthful existing reason if only the clock runs out.
- Finish local proof and the selection decision, including failure and
  focus classification, then sample one instant for eligibility and elapsed.
  At `end − 1 ns` keep pass/0 or fail/1 and `waitedMs: 2499` for a 2500
  wait even if rendering crosses expiry. Compare instants before rounding.
  A timely known failure wins over an unmatched companion. A failure beside
  a still-pending file remains visible evidence, not a settled selection.
- Change the marker **after** matching proof but before `unchanged`, or
  rekey at that boundary. Reject the cut. Only fresh proof can settle the
  new key. Never carry an old failure or pass into it. A write after the
  final marker sample is not observed by that sample. Do not claim a lock
  through printing. Separately let an unchanged marker or decision finish
  at `end` and `end + 1 ns`: no new verdict, no clamped time.
- **Approval needed:** recommend `timeout/none/3` with a new `deadline`
  reason only for an otherwise decisive late answer, including a first late
  failure. Broadening `unsynced` also needs approval and would conflate two
  causes. Neither follows from 67676. Keep genuine reasons, file states,
  `complete`, failure details, counts, asks and paths. Check `wait == selection`,
  process exit, stdout text and JSON-mode stderr: no verdict, why, revision
  and how to wait again. Do not fall through to “0 without a current result”
  (C `named.rs:194–275`).
- Check timely stored focus match fail/1, nonfailure `none/focused/3`,
  late matching failure as evidence only, never a file pass. Preserve the
  R9 stored projection, not a new focused run (C `NOTES.md:25–31`, T
  `mod.rs:145–182`). Keep `--check` in any repeat advice. No new expiry
  rule for pathless edit waits or 750 ms snapshots (`named == selection`, no
  promotion or ask). Changing focus semantics, limits or real gates, or a
  seventh repair requires separate authority.

The [R9 Linux gate](beta-7-linux-cut.md) remains failed. The relay did not time the
local decision. Which boundary crossed in that job is not determined.
