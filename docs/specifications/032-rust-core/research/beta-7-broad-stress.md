# 032-491: six unfinished broad edits

**Keep all six timeouts. Investigate throughput before changing scheduling or wait policy.** Every root still had substantial runner activity after its own deadline. A better last read could improve the description of unfinished work. It could not plausibly settle all six here.

[435, candidate 6](../tasks/beta-7.md#491-six-unfinished-broad-edits), 2026-12-22. Both backends and harness at `14073f2a774674e88078ece649fa5de3106d4b91`. `GIT_NO_REPLACE_OBJECTS=1`. Read-only analysis of a retained experiment, not a new run. Evidence tags apply to candidate 6 unless noted.

| Question | Finding | Evidence |
|---|---|---|
| Startup or edit? | All roots settled at revision 0. Only step 23 failed, at revision 19. | verified by experiment (saved cell) |
| Already done, awaiting proof? | No complete current selection. Two confirmed pending, four unconfirmed. All six had later child work. | verified by experiment (saved sessions and process samples) |
| Lost work? | All 3,000 files eventually had current passing results. Exact publication times unknown. | verified by experiment (closed-store checks) |
| Starvation, regression or load? | Busy runners and long waits for a turn fit the observations. No specific scheduler defect or new regression proved. | inferred |
| Can 489 help? | Only with evidence available within the original budget. Not a capacity repair. | inferred |

## What the clients saw

**Verified by experiment (saved).** Default AMD EPYC, four vCPUs, 100% ambient load, Node 26.13.0, Vitest 5.0.3. All six starts showed 500 current, zero Stats Busy. Unlike [472](../tasks/beta-7.md#472-recurrence-on-candidate-5), all five peers inherited 500 each without runs. All six single-root `ref` legs exited 0; broad edit to verdict was 38.8–41.1 s Rust and 40.9–42.9 s TS. The first Rust stress leg failed; no TS stress mate or further stress repetitions ran. [D15](../spec.md#d15-which-differences-matter-2026-12-13) decision 45436 concerns only TS.

Each `src/core.ts` edit had a distinct hash. Each selection named exactly `test/m0.test.ts` through `test/m499.test.ts`. All returned `timeout`, exit 3, result `none`, no listed failures, `waitedMs` 300000–300100. Slow-call summaries: 262–265 reads each, zero busy retries. **976 of 3,000 were not current across six different exit observations**, not a simultaneous queue depth. Times below are seconds from cell start. The last column is relative to that row's exit.

| wt | Edit → exit | Current pass | Other selected files | Reason / complete | Last sampled child after exit |
|---|---:|---:|---|---|---:|
| 0 | 399.1 → 700.7 | 404 | 96 pending | unsynced / no | +101 s |
| 1 | 385.8 → 687.1 | 404 | 96 pending | pending / yes | +98 s |
| 2 | 402.5 → 704.4 | 404 | 96 pending | unsynced / no | +114 s |
| 3 | 372.6 → 673.9 | 404 | 96 stale, no reason kept | unsynced / no | +68 s |
| 4 | 443.3 → 744.7 | 204 | 200 running + 96 other pending | unsynced / no | +105 s |
| 5 | 409.7 → 711.3 | 204 | 200 running + 96 other pending | pending / yes | +123 s |

**Read in source code.** `squeal-cli/src/status_wait/{mod.rs:148–172,210–235,255–330,named.rs:24,116–154,selection.rs:47–81}` under `rust/crates/`: `complete` for this source means synchronized selection with inventory, not completion of execution. A live queue phase can overlay a stale stored row. Running counts within pending. `unsynced` takes precedence over pending. Neither wt3's stale class nor the other roots' phases establish the precise queue at exit. Missing live evidence, a changed checkpoint or a changed store can defeat proof. `unsynced` does not identify which or prove the `moved` branch.

**Inferred.** Unlike [488](beta-7-status-deadline.md), there is no evidence all selected results were already published. [489](../tasks/beta-7.md#489-bounded-final-read) concerns `pace.rs`'s 30 ms tail and admission of a final pass. It might salvage a synchronized pending answer or see a result published near expiry. It cannot grant slots, run missing tests or substitute an unconfirmed cut. Even the synchronized selections on wt1 and wt5 lacked current results.

## Work that outlasted the waits

**Verified by experiment (saved).** Align the latest JSONL `kind:stop` timestamp to `cell.lastStop` (745.088 s). Subtract `verdictMs` from each broad row's end for the edit. Cross-check against the six roughly 300 s foreground lifetimes. Match `final.id` to Stats `worktree`, then each host PID to its long-lived child record. Count Node children directly under that host first sampled after that root's edit. These are process observations, not file or tier identities. The clock alignment is approximate; sampling nominally every 100 ms misses short children and has gaps up to 1.25 s late in the cell.

- 2,953 such children observed in all. At least one present on 3,447/3,548 ticks from first edit to last exit; exactly three on 3,249. After four initial children per root, large bursts started in root order **3, 1, 0, 2, 5, 4**, then the same order again. For example wt4 had four at 444–445 s, then 200 at 579–610 and 200 at 742–768. Its final observed burst was at 836–849.
- At the last hook Stop +0.30 s, Stats showed wt4 executing, 3/3 local slots charged. After the last hook Stop itself, 609 more children were first seen, with **111.41 CPU-s** of sampled own time. Coverage commits rose by 1/1/1/0/2/1 by root before shutdown. The other five `running:false` observations were not proof of empty queues.
- `preStop` roughly 107 s later: 0/3 charged, all six ready, none running, executing, pending, held or reporting a problem. No owner, cleanup or writer failures or ambiguous writes. Main had eight write holds over 250 ms (max 369 ms), not evidence of a minutes-long lock. All six stop commands exited 0, `closed:true`, three integrity checks OK, zero foreign-key violations.
- `final`: each root revision 19, 500 current, 3,500 passing checks, zero inherited, 500 coverage manifests and 501 source counts. `impact.json` reports current coverage on wt0 only.

**Read in source code.** `bench/paired-{sessions.mjs:191–235,cell.mjs:32–107,129–164,192–215,start.mjs:94–102}`: hook Stop is not `squeal stop`. Under continued load the harness polls store evidence for up to another 120 s without requesting a fresh run, then samples `preStop`, shuts down and checks private copies again. `bench/evidence.mjs:69–165,188–212,245–287` requires ended runs, current matching states, keys, witnesses and coverage. `executed` counts run rows, not files. `statusRevision` is supplied from the session, not a later CLI read. The live check succeeded before shutdown but its intermediate failures and per-file publication times are not saved. Offline proof cannot backdate a verdict.

## CPU and attribution

**Verified by experiment (saved).** `samples.json` clone clock, nearest ticks: 394.94 → 983.20 CPU-s in 372.1 s (first edit to last exit), **1.58 cores**. Cell calibration 2,017 → 1,974 MiB/s, 0.085% steal. Last Stop to just before the first shutdown client: 983.84 → 1,146.12 in 107.7 s, **1.51 cores**. Six wait clients separately consumed 11.25–11.53 CPU-s each, 68.41 total, about 0.18 core across the first window. `bench/processes.mjs:153–175,190–236` includes reaped CPU in the clone clock but excludes foreground and load. Do not add child time again. `sessionCpuS` (859.8) includes earlier steps.

**Inferred, not paired.** For a rough role split, prorate each process's last sampled `ownCpuS` by overlap of its first-seen to exit interval with the 372.1 s window. Children ≈458 CPU-s (1.23 cores), daemon ≈73 (0.19), foreground ≈70 (0.19). This assumes uniform CPU for long-lived processes and misses tails; it does not reconstruct the clone clock. [351](beta-5-r6-load.md) reported **474 CPU-s / 1.25 child cores, 0.21 daemon, 0.18 foreground** for the *R5 benchmark* (`ac1358675531`, 378 s). [R5](beta-5-validation.md#r5-checks-on-ac1358675531409db6b34b2889a8a7c0e4ba419e) also had six timeouts with the same aggregate split. Its separate traced reproductions used 41.7/49.3 wait CPU-s in 359/375 s, not this script; their 1.76/1.77 cores by subtraction included system and clients. The EPYC label does not pin identical hardware. This does not establish a speed regression.

**Inferred.** First edit to last observed worker spans about 477 s. Fitting that span into 372 s would need roughly **28% more throughput** at the same work, even before individual deadlines. This is a scale estimate, not a CPU lower bound. Earlier steps overlap, some work is concurrent and `bench/gen-project.mjs` spins against elapsed time, not fixed CPU cycles. Activity is consistent with a busy shared pool and eventual progress, not proof of continuous utilization or fair grants.

**Read in source code.** `squeal-daemon/src/service/mod.rs:35–40,72–79` uses clone `Capacity::new`, not `with_host` ([355](../tasks/beta-5-r6-host.md) not activated). [353/354](../tasks/beta-5-r6.md#load-follow-ups-2026-12-21) preserve unplanned-turn interest and let an edit list beside a local Vitest backlog (`registration/drive.rs:229–234`, `squeal-scheduler/src/capacity/turn.rs:163–231`, `squeal-engine/src/assembly/drive.rs:164–230`). Step 23 has no later scripted edit in the same root. `status_wait/{ask.rs:117–150,promote.rs:1–16,65–99}` can release catch-up past 50 readers, not create capacity. No grant, expiry, cancellation, discovery, release or ack trace proves which paths ran.

## Other signals and smallest next check

**Verified by experiment (saved).** All 108 earlier edits had correct verdicts, including 24 breaks and 24 fixes with push signals. All 304 hooks exited 0, maximum 1,842.1 ms. Eight fix steps recorded pre-hook denial. Stop still delivered 6/102/102 recoveries on wt0/1/4, not a broad pass. Changed-check totals by root (336/648/240/144/648/72) match twice the failed-test counts. Every explicit `FAIL  test/…` path checked belonged to its break selection.

**Read in source code.** `bench/session.mjs:135–165` writes even after denial; `paired-sessions.mjs:36–90,153–165` permits this on fixes and matches push text. Counts and abbreviated summaries cannot establish exactly-once identity, real harness reissue or delivery to every intended consumer.

**Inferred recommendation.** This cell alone does not justify a scheduler repair. If separately authorized, capture one diagnostic stress leg with the same limits and stagger. Correlate per-root ask/deny/grant/expiry, actual width, run start/end, publication/ack and the last two proof cuts on one clock. Budget about 15 minutes of default guest runtime (observed shutdown at 855 s), plus setup, build and tracing overhead. Do not score the instrumented run. Look for an eligible head repeatedly bypassed or idle slots with runnable work before targeting admission; require a published full pass before targeting last-read loss. Otherwise measure per-file runner cost first. No deadline or proof relaxation.

Sources: sanitized `bench/results/2026-12-22-ts-14073f2a7746-vs-rust-14073f2a7746-default-AMD-EPYC/` (`meta.json`, `PARTIAL`, stress failure log, `cells/ref@*/session-wt0.jsonl`, `cells/stress@rust-14073f2a7746-r1/{cell.json,samples.json,session-wt*.jsonl,impact.json}`); [pinned source](https://github.com/hearsay-tools/squeal/tree/14073f2a774674e88078ece649fa5de3106d4b91) via `git show`, paths above.
