# Beta.5 R6: broad edits under load, 2026-12-21

Row 032-351, topic "R6 broad edits" (`README.md`). It compares Rust R5 `ac1358675531` with TypeScript `5ccbbc7cc169`, which is 0.1.812 plus a 13-line bench shim in `src/cli/runner-host-index.ts`. The tree's `rust/` equals `ac1358675531`. `GIT_NO_REPLACE_OBJECTS=1` was set throughout. No product, gate or benchmark edits.

## Verdict

The six broad timeouts are mainly a throughput limit: CPU capacity, not lost or stale work. In the reproduction, Rust's clone pool runs the 200-file backlog tiers one after another, three workers each, with no gap between tiers. Each root's wait is mostly time before its own tiers start, and the order of those starts is arbitrary. Rust has two policy gaps against TS:

- Rust omits the 021 D18 host ceiling and the 011 C10 fair share.
- A turn without an ask drops a root's place in the pool queue. This is the wave-6 defect: here the 30-second timer reconcile on every waiting root triggers it.

TS 0.1.812 keeps the ceiling, and on the same machine it is far slower than Rust: 4 to 204 of 500 files after 300 s. Delivery is a separate issue. Discovery played no part in the broad step. It does delay an edit that lands during a running Vitest backlog tier: 7.9 s in Rust against 1.4 s in TS.

## Questions answered

| Question | Answer | Tag |
|---|---|---|
| Why 204 or 404 of 500 | Results arrive per finished tier: a 4-file edit tier, then 200 + 200 + 96 backlog files. Every root got 1 or 2 of its 3 backlog tiers within 300 s. | verified by experiment |
| Work not started vs runner | In run 2, wt4 waited 229 s for its first tier, then took 84 s to settle, including another 24 s in the queue. Tiers took 23–27 s (200 files) and 11–13 s (96 files). | verified by experiment |
| Held queues | There was no catch-up hold: the named wait releases it. Roots lost their pool place, and that reordered the queue. Interest never expired after 250 ms. | verified by experiment |
| Discovery | 0.3–0.4 s per broad edit, done before any tier. No busy-adapter deferral during any broad wait. | verified by experiment |
| Publication | 0.1 s from tier end to ack. | verified by experiment |
| Wait cost | Rust 4.6–9.7 CPU-s per 300 s wait (0.12–0.13 core for six). TS 1.2–1.6 CPU-s per wait. Not the dominant cost. | verified by experiment |
| Delivery | Not involved in the broad step. An edit during a Backlog tier waits for that tier to end. | verified by experiment (Backlog); read in source (Edit, Turn) |
| Concurrent discovery | Would help delivery for edits during tiers. It would not help the broad timeouts. Its CPU and memory cost was not measured. | partly inferred |
| Dominant cost and fix | Runner CPU within Squeal's share, about 1.76 of 4 cores here. Fixing the pool order changes which roots miss, not the capacity. Fair order alone cannot close the estimated capacity gap on the R5 machine. | verified (cost), inferred (fix effect) |

## Method

One disposable Boat `default` sandbox (`bx_5rd3dh3x`): 4 vCPU, AMD EPYC family 26 model 2, BogoMIPS 6400, kernel autogroup on. Used 06:53–07:32Z, then deleted. Setup:

- Node 26.13.0.
- `bench/gen-project.mjs` with 500 files, Vitest 5.0.3. A `git worktree` for each extra root, with a copied `node_modules`, as `run-cell.mjs` does.
- An isolated HOME, runtime, cache and TMPDIR.
- Ambient load from `bench/load.mjs 100`: four busy loops at nice 0.

This was not a benchmark schedule. A throwaway driver ran the following, and was not committed (the brief commits this file only):

- **Broad:** `squeal start`, then `run --all --wait` in wt0, then `start` and `status --wait` in wt1 to wt5 (all inherited 500/500). Then the ambient load. Then, 15 s apart, a `CORE_VERSION` edit of `src/core.ts` in each root, each followed by `status --wait 300000 --json src/core.ts`.
- **Busy:** one root, no load. A broad edit and its wait. 8 s later a break in leaf `src/m24.ts`, then `status --wait 120000 test/m24.test.ts`.

Rust was built on the sandbox from the archived source plus a temporary trace patch: about 220 diff lines. The trace was written only when `/tmp/r6-trace.log` existed. It recorded tier launch and finish, writer ack, engine state changes, busy-adapter returns, and asks. A second build added pool events: grant with queue, release, withdraw with its cause flags, late renewal and expiry. The patch changes no behaviour. Runs: Rust broad twice, TS broad once, each busy probe once. n=1 per configuration, so there are no timing statistics.

## Findings

**1. Tiers run one at a time across the clone (verified by experiment).** Every non-edit tier in both broad traces was `Kind::Backlog`, with `ask want=200 least=1`, granted 3: the pool limit, CPUs − 1 (`squeal-daemon/src/service/mod.rs:34-39`). One grant fills the pool, so only one root runs a backlog tier at any time. Releases and the next grants fell within 0.1 s of each other. Run 2 per root (seconds from the first edit; ask is the first backlog ask):

| Root | Edit | Ask | Backlog tiers (files) | Wait |
|---|---:|---:|---|---|
| wt0 | 0 | 1 | 1–27 (200), 54–81 (200), 177–190 (96) | 191 s |
| wt1 | 15 | 17 | 27–54, 152–177, 279–291 | 276 s |
| wt2 | 30 | 32 | 81–104, 255–279, 316–327 | 298 s |
| wt3 | 45 | 46 | 104–129, 219–244, 327–339 | 294 s |
| wt4 | 60 | 62 | 291–315, 339–363, 364–375 | **timeout, 204/500** |
| wt5 | 75 | 77 | 129–152, 190–219, 244–255 | 181 s |

The pool was busy without a gap from 1 s to 375 s. Run 1 needed 358 s of the same serial work, and all six settled: the slowest, wt4, at 298.6 s. Run 2 reproduced the bench's pattern: wt4 timed out with 204 current, 200 running and 96 pending, and settled 15 s later. Which root misses depends on the order, and the order differed between runs.

**2. The pool loses order on turns without an ask (verified by experiment; cause read in source).** Run 2 traced 35 withdrawals of waiting roots. All showed `denied=false active=false`, and each rejoined the queue's tail at its next ask. The trace showed no 250 ms expiry and no renewal more than 100 ms late. Each root's withdrawals fell on its own 30-second phase from its edit: wt4 at 150, 180, 210, 240, 270 and 330 s.

The source path:
- `squeal-watch/src/lib.rs:9` (`RECONCILE = 30_000`) delivers a timer batch with no paths.
- For a Ready engine, `watch_check_pending` returns `true` (`squeal-engine/src/assembly/confirm.rs:54-71`), and `drive` returns before `schedule`. The turn makes no ask.
- `Turn::finish` keeps interest only after a denial (`squeal-scheduler/src/capacity/mod.rs`, `retry` in `finish`). Otherwise it withdraws the waiter.

That `watch_check_pending` was the branch taken is **inferred**: the trace had no line there. This is the defect that `research/wave-6-fairness.md` described: "Yes after even one no-ask turn, without waiting 250 ms". That fix addressed peer invalidation, not this timer turn. The wave-6 brief (`tasks/wave-6.md:98`) asked to "be fair among equals" and excluded a cross-clone pool port for that slice only.

**3. Rust has no D18 ceiling and no C10 fair share (read in source; verified against TS by experiment).** TS policy:
- 021 D18: a backlog tier or baseline takes a permit only while the host's busy CPUs stay below 75% of the CPUs (`capacity.backgroundShare`).
- When no background tier runs, the oldest waiter takes one permit.
- Edit tiers, named waits, checkpoints and agents' own runs stay outside the ceiling.
- 011 C10: one pool per user and host, through lock files. A daemon takes at most the host's slots divided by the daemons with backlog work. A named wait's batch asks as a checkpoint does, outside the ceiling.

In Rust:
- Edits run `Unleased` (`squeal-scheduler/src/width.rs:114-116`), as in TS.
- `Edit` and `Batch` asks are urgent.
- Backlog asks get whatever the clone pool has free, with no host reading and no share.
- The ceiling appears only in `squeal ps` (`squeal-ps/src/model/host.rs:215-216`).
- The 032 spec, status and tasks record no deferral of D18.

In TS's broad run, every daemon logged "the background ceiling refused a backlog tier: 3.8 busy CPUs, ceiling 3 (0.75 of 4 CPUs)". Tiers started only through the floor: "let a backlog tier start after 234 s / 350 s / 474 s". After 300 s, wt0 had 204/500 and wt1 to wt5 had 4/500. After another 240 s, wt0 and wt1 had 204 and wt2 to wt5 still had 4. wt2 had one 200-file tier running.

No broad trace in either backend had a `Batch` tier, so the named-wait exception did not apply to this step.

**4. CPU and memory.** The broad windows run from the start of the load to the last settled wait (by experiment):

| Run | Window | Host busy | Ambient load | Squeal and system (by difference) | Wait clients |
|---|---:|---:|---:|---:|---:|
| Rust broad 1 | 359 s | 4.00 cores | 2.24 | 1.76 | 41.7 CPU-s |
| Rust broad 2 | 375 s | 4.00 | 2.23 | 1.77 | 49.3 CPU-s |
| TS broad | 616 s | 4.00 | 3.73 | 0.27 (runners 89.3, daemons 18.7, store 0.3 CPU-s) | 16.4 CPU-s |

Peak PSS in TS broad: 1,249 MiB for six daemons, 797 MiB runners, 171 MiB store, 516 MiB clients.

My sampler missed the Rust daemon and runner classes, so Rust's split and memory are not measured here. The committed R5 stress cell gives, in its step-23 window (by experiment, `samples.json`): children 1.25 cores and 474 CPU-s, daemon 0.21 core, foreground 0.18. Peak PSS there was daemon 193 MiB, children 1,086 MiB, foreground 73 MiB.

Throughput:
- Rust busy: 500 files with no load in 35.8 s at 3.2 busy cores.
- TS busy: 56.8 s at 2.1 busy cores. TS's own runner used 110.6 CPU-s.
- Baseline `run --all`: 38–40 s for both.

**5. Why the bench missed by more (inferred).** In the R5 stress cell, children used 474 CPU-s for about 2,000 files, or 0.23 CPU-s a file, at 1.25 cores. The 2,976 backlog files would need about 560 s of serial pool time. The window from the first edit (383 s) to the last deadline (461 + 300 s) was 378 s. No order passes all six there. The 404/204 split matches 2 or 1 granted tiers per root. This sandbox gave Squeal about 1.76 cores, so the same work fit in 358–375 s.

**6. Delivery: busy-adapter deferral covers Vitest Backlog (verified by experiment) and, by source, Edit and Turn.** In the Rust busy probe:
- A Backlog tier of 200 files launched at 0.6 s.
- The leaf edit at 8.0 s set the engine Dirty and logged `busy-defer kind=Backlog`.
- Discovery started only when the flight ended at 14.7 s. The edit tier ran 14.9–15.3 s.
- The leaf failure arrived 7.9 s after the edit.

TS 0.1.812 delivered the same leaf failure in 1.4 s, because its Vitest gate lists on a second lane beside a running run (`src/runners/vitest/gate.ts:12-18`, `adapter.ts:588-590`, read in source). The Rust rule is `squeal-engine/src/assembly/drive.rs:177-179`: every flight that is neither owned nor a Vitest `Batch` returns before discovery. That covers `Edit`, `Turn`, `Backlog` and unowned `Slow`. The broad waits had no edits during flights and logged 0 deferrals.

Concurrent discovery would shorten an edit's delay by the rest of the running tier: up to 23–27 s per 200-file tier under this load. It does nothing for broad throughput. Its cost (a second Vitest instance as `Batch` uses, `config.vitest_instance`, or a second lane) was **not measured**. In a CPU-bound cell, any extra listing CPU comes out of the same share.

## Hypotheses not confirmed

- Status-wait cost as the cause. It took about 7% of Squeal's share. Not dominant.
- Publication or held catch-up as the cause. Disproved above.
- That fair share would pass this cell (inferred): with work CPU-bound at about 374 s total, sharing slots makes every root finish near the end. Roots edited more than about 75 s before the last one would then miss.

## Recommendation for Squeal

Keep the gate, the ceiling and fair order. The smallest steps:

1. **Fair order (Rust defect, D15).** Executable regression in `squeal-scheduler/tests/capacity`:
   - Owners A, B and C, limit 3, each with a backlog ask of `want=200, least=1`.
   - A is granted. B and C are denied, in that order.
   - B, the head waiter, has one turn with no offer, then `finish(None)`. B reoffers before expiry.
   - When A releases, B must be granted, then C, before A's new ask.
   - Today B goes to the tail. Using C here would not distinguish the defect: C is already last.

   A daemon-level twin: a waiting Ready root receives the timer-only reconcile batch and keeps its place.

   Smallest fix: a turn that made no ask keeps an existing waiter, neither renewing nor withdrawing it. The 250 ms expiry still bounds a stalled owner. Withdraw only on a grant, a launch, or a turn that reached the planner with no demand. Owner: 032 scheduler/daemon row. Effect: deterministic order. It does not add capacity.
2. **Host ceiling and fair share (D15 divergence; human decision on scope).** First add a parity check: with a synthetic host reading above 0.75 × CPUs, a Backlog offer is refused, while an Edit, a named-wait Batch and a checkpoint are not. With no background tier running, the oldest waiter gets one permit. Then port D18 and the C10 share into `Capacity::offer`. Per-clone vs per-host accounting (TS uses per-user lock files) is a separate, larger port. Effect: Rust's broad stress steps would slow toward TS's numbers. This is the policy working as intended (D18: "sold as protection for foreground work ... not as faster background results").
3. **The stress broad step.** At the measured rates, neither backend is expected to finish 6 × 500 files in the staggered 300 s windows under 100% ambient load on this machine with D18 enforced. TS 0.1.812 failed it in R4 and here, and 0.1.810 and 0.1.811 timed out all six in each repetition checked on the older harness (`2026-12-13-…-EPYC-3`, which did not gate lateness). Recording this as a capacity limit of the cell, rather than a correctness failure, needs the human. I propose no gate change.
4. **Delivery during a busy adapter (separate row).** Regression: Vitest root, a 200-file Backlog tier running, edit a leaf, and expect the leaf's failure before the tier ends, as TS 0.1.812 delivers it in 1.4 s. Fix candidate: give unowned Vitest flights the listing path that `Batch` has (`drive.rs:181-196`) when an edit arrives. Before landing, measure its CPU and RSS against delivery latency on Boat.

## Open questions

- Rust daemon CPU and RSS in this reproduction: not captured (sampler miss). The R5 cell numbers stand in.
- Whether `watch_check_pending` or another early return made each no-ask turn: inferred from the 30 s phase.
- The memory of a second Vitest listing instance per root: not measured.

## Sources

- Committed: `bench/results/2026-12-21-ts-5ccbbc7cc169-vs-rust-ac1358675531-default-AMD-EPYC-2/` (`INCOMPLETE.md`, `cells/stress@rust-*/{samples.json,session-wt*.jsonl}`, `cells/ref@*/samples.json`), the R4 folders `…6f326fb8652b-default-AMD-EPYC{,-2}/`, `2026-12-13-0.1.810-vs-0.1.811-default-AMD-EPYC-3/cells/stress@0.1.811-r*/`.
- Specs: 011 C10 ("Capacity"), C15; 021 D18; 032 D15; `research/{beta-5-r4-stress,beta-5-r5-post-edit,beta-5-validation,wave-6-fairness}.md`; `tasks/wave-6.md:98`, `tasks/wave-10c-2.md` (slots CPUs − 1).
- Rust at `ac1358675531`: paths cited above. TS at `5ccbbc7cc169`: `src/core/capacity/{background,cores,pool}.ts`, `src/core/scheduler/{capacity,backlog,quiet}.ts`, `src/runners/vitest/{gate,adapter}.ts`, read by one read-only subagent and spot-checked against the TS daemon log lines.
- Probe outputs (session-local, not committed): driver, trace patch, five event logs and three Rust traces.
