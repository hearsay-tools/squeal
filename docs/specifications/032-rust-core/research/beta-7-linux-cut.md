# 032-511: four moving cuts, one pass at the limit

**Inferred, R9.** Hold the Linux gate. A strict expiry check alone can turn
this failure into a timeout, not the required early pass. A sixth repair
needs the human. [Decision 57743](../status.md#decisions-so-far) covered
[489](../tasks/beta-7.md#489-bounded-final-read) only.

Static only. R9 = `590d00a501afe8b07e31dfb26066639193de36ab`. Paths below
are under `rust/crates/squeal-cli/`: C = `src/status_wait/`, T =
`tests/status_wait/`. D = `rust/crates/squeal-daemon/src/socket/`.

## What failed? (read in official docs: [511](../tasks/beta-7.md#511-linux-moving-cut-at-the-deadline) and retained R9 job 157687858097:1495–1533)

Ubuntu x64, relay milliseconds. Stats at 5. No relay error.

| Pass arrival + duration | Readers | Before | Proof request |
|---|---:|---:|---:|
| Refresh 7 + 4 | 13 | 15 | 20 moved |
| Status 82 + 70 | 153 | 155 | 161 moved |
| Status 1162 + 70 | 1234 | 1237 | 1243 moved |
| Status 1304 + 70 | 1376 | 1380 | 1387 moved |
| Status 2393 + 72 | 2467 + 8 | 2484 + 1 | 2501 + 0 unchanged |

Line 1523: revision 1, current, both `wait` and `selection` say
`settled/pass`, code 0, `waitedMs: 2500`. Failure at `movement.rs:126`
requires `< 2500` (372 passed, one failed, three ignored, job exit 101).

**Read in source code, R9.** The file already passed. The relay adds 70 ms
only to plain Status and flips proof `pending` for **pass arrivals** before
1500. Five passes, not five publications. The fresh-pair and eight-pass
assertions follow the panic and did not run (T `movement.rs:16–37,48–88,115–133`,
`boundary.rs:24,123–142`). The relay starts before spawn. Its integer times
measure request receipt and duration through reply preparation, before
writing to the CLI (T `relay.rs:109–143,165,252–279`, `relay/transport.rs:104–128`).

## Can a late pass get through?

**Read in source code, R9.** CLI time starts in C `mod.rs:89–102`. Each
RPC uses at most the original deadline. Even after validating the reply,
the client rejects zero time left (C `live.rs:89–105`, D `client.rs:147–163`,
`mod.rs:289–296`). The matching checkpoints, revision, phases, counts,
selected rows and unchanged store marker must still agree. That last local
read has no wait deadline (C `mod.rs:137–175,209–235,353–360`,
`selection.rs:113–119`). Current files are neither asked nor held.
The expiry branch tests less than 1 ms remaining **and a non-current file**.
All-current can settle even after expiry (C `ask.rs:50–79`, `mod.rs:269–288`).

**Inferred, R9.** With CLI start δ ms after relay start, successful proof
requires `2501 ≤ request ≤ RPC check < δ + 2500`, and Stats gives `δ < 6`.
Thus `1 < δ < 6`, not a late RPC. The separate elapsed sample is in
`[2500,2501)` CLI ms, after outcome and zero rest, before rendering
(C `mod.rs:303–329`, `report.rs:71–80,106–120`). Formatting cannot cause
that value. Neither marker completion nor decision time is logged.

## Why so little room? (read in source code, R9)

C `pace.rs:81–134`, `mod.rs:293–315`: here base 60, period 1000. With a
plain sample, work W is the whole last plain pass, not just its call.
Reserve `R = min(1000, W + 30)` (before a sample use Refresh as fallback
and reserve at least half the remainder before capping). Movement earns
one 60 gap, then 1000 on repeated movement. For time left L and gap G,
sleep G if `L > G + R`, else `max(30, L − R)`. Planned remainder B must
be `≥ 30` or `≥ max(W,10)`; actual wake needs `≥ 10`. The one immediate
exception with a sample needs an eligible first move, `10 ≤ L ≤ 1000`
and (`B < 30` or `B ≤ W`). Pass four was itself the recheck. The observed
1006 gap includes delivery and setup, not necessarily 1006 of sleep.

**Inferred counterexample, R9, not measured.** Let δ = 4. A move at CLI
1240 with W = 82 leaves 1260, so sleep 60. Its moved recheck costs 84:
`1116 > 1000 + 114`. Sleep 1000, slip 5, start at 2389 with 111 left.
For strict success, slip plus next cost through decision must be `< 116`.
Validate the RPC at 2498. Finish the marker at 2500 and settle, or settle
at 2499.9 and sample at 2500. Both print 2500. A single tick across the
boundary suffices. Neither schedule proves the actual cause or stale data.

## Smallest option for a human decision (inferred, R9)

- In `Pace` alone, after a recheck also moves, consider advancing one
  deadline pass when two measured slots fit but a full pause loses one.
  Reserve `2 × (W + 30)` once, capped at a period, retaining the sleep
  floor. Here sleep 888, not 1000. Same slip and 111 cost finish at 2388,
  after movement stops and 112 early. If still pending, retain normal tail
  planning. No recurring faster poll or extra immediate retry. A cost jump
  can still exhaust the budget. Earlier reads can miss later publication
  or add work. Two estimates are not a guarantee.
- Separately, use one actual completion instant after all proof and
  decision work for eligibility and elapsed time. Require `< end` for a
  verdict. At equality or later preserve evidence but give timeout, none,
  exit 3. Changing outcome alone can still print `timeout/pass/0` because
  C `named.rs:116–144` derives result independently. Do not clamp time,
  backdate to RPC receipt, mislabel sync, or hide a known failure.

Keep [011 C6/C15](../../011-core/spec.md), [032 D15](../spec.md),
[348](../tasks/beta-5-r6.md#032-348-wait-repair-4) and [488](beta-7-status-deadline.md)
controls: ordinary cadence, snapshots, promotion, new proof each pass,
all-moving timeout, 8/2500 and 44/20000 caps, 70 delay, 600/900,
1950/2500, 1800/1500, crossing publication, rekey, short and long waits,
9/62 readers and manual work (C `pace{,_final}_tests.rs`, T `movement.rs`,
`boundary.rs`, `pace.rs`). Unverified: those bounds under changed costs
and the exact crossing in this job. TypeScript's final store read can
start at expiry (`src/cli/wait/wait.ts:267–302`); no matched control here.
