# Row 032-560 change 3 — edit first, round one

FAIL `d610019a353d6e683c2083381e543e262683982e` — **1 proven blocker**, B1. Reviewed only `d7d4cdd2802e525ffa2dbc345b18a1a8d0543433..d610019a353d6e683c2083381e543e262683982e` (`08e3ea290b` scheduler, `d610019a35` engine). The list-once base is outside this review. Local HEAD matched the candidate with replacement objects disabled. This candidate is unstamped and unpushed; no exact-commit CI is available.

## Verification

Heavy work ran in owned boat.dev sandbox `bx_cqm5khku`, at most four Cargo jobs and one Rust test thread, with real Vitest limited to two workers. The candidate upload was verified against **37,965 Git blobs and modes**. No full suite, artificial load, live installation or private store was used. No validating project daemon was attached to the sandbox, so the focused tests were run directly; no Squeal affected-test result is claimed.

| Check | Actual result |
| --- | --- |
| `pnpm install --frozen-lockfile` | PASS |
| `pnpm run lint` | PASS; 3 warnings, 2 infos, no fixes |
| `pnpm run typecheck` | PASS |
| `pnpm run build`; `git diff --exit-code` | PASS; committed plugin builds match |
| `cargo test --locked -j 4 -p squeal-scheduler --test plan -- --test-threads=1` | 13 passed |
| `cargo test --locked -j 4 -p squeal-engine --test assembly edit_first:: -- --include-ignored --test-threads=1` | 4 passed with Node 26.13.0; 4 passed with Node 22.19.0 |
| Independent steady-edit and named-wait scheduler probes | Candidate: 1 failed, 1 passed; base control: 2 passed; B1 |
| Independent real-Vitest restart probe, 9 and 10 older source changes | Candidate and base completed with all expected results Accepted; candidate also passed with Node 22 |
| Independent zero-old-path / revert probe | Passed |
| Independent named request, pause and restart-debt probe | Passed after correcting the probe's noncancelling-route expectation |
| Independent indirect catch-up ordering and dormant remote queue probes | 2 passed; ordering limit below |

[Probe source, reproduction instructions, manifest, scripts and decoded outputs](/p/squeal/tasks/0ee4f82a-2d86-4e62-99f1-edf992919f2f/files?artifact=378348ca-346f-4c20-a057-78d89e643903).

The initial job completed the individual checks and restored the candidate but exited 1 on a review-script reporting-variable typo. Follow-through first stopped on a private-type import in a probe, then on its incorrect expectation that node:test promotion must use `Kind::Batch`; the existing noncancelling runner uses the Edit route. The corrected probe still requires the requested older file in the first tier. Its final job exited 0, including the Node 22 checks and clean restoration. These setup issues are not candidate findings. All jobs finished; no product edit remains.

No paired benchmark or large-repository elapsed-time/RSS measurement was run. Benchmark inputs would be the full base and candidate SHAs above. The author's nightly 426 s observation and the stable's elapsed times were not reproduced by this review. This round establishes scheduling order, not the entire row's stable-latency target.

## B1 — Proven blocker: a steady stream of edits can starve older edit work

`rust/crates/squeal-scheduler/src/plan.rs:27` puts every fresh edit ahead of an entry with `work.older`. For 1–9 startup paths the engine sets that flag but keeps `Origin::Edit` (`squeal-engine/src/assembly/earlier.rs:47`). Such an entry is still `first()` (`squeal-scheduler/src/plan.rs:7`). The existing fair-turn selection at `plan.rs:311` includes only `!first()` entries, so it never admits these older edits.

The deterministic probe uses tier size one, one older failing file and one new edited file arriving before each dispatch. On the candidate, tiers 1 through 12 run files 1 through 12; the older file 0 remains queued throughout and runs immediately when the stream stops. The same control on the base, omitting only the assignment to the new `older` field, runs file 0 in tier 1. Named promotion still moves it first on the candidate.

This is not loss of the queue entry or an inference from elapsed time. The ordering has no age term, and the fair-turn predicate excludes the old entry indefinitely under the same arrival pattern. It violates the brief's requirement that every changed file eventually run with a steady stream of edits. It can also indefinitely delay the older file's break/fix notification. A user need not explicitly name an older file to get eventual validation.

**Bounded fix:** include older Edit work in a bounded fair turn while preserving its edit routing, normal capacity limits and the new edit's lead on the other turns. Keep named requests ahead as before. The parent assigned this repair during review; it is not part of this verdict. The attached scheduler red test must pass on the repair.

## Real Vitest before and after

The independent fixture first runs 14 actual Vitest files and captures their real outcomes and ledger as a used-store restart seed. Thirteen initially fail, while `t13.test.mjs` passes. Nine or ten distinct sources are changed while stopped, fixing their older tests. After the restart's first worktree pass, before inventory publication, `t13.test.mjs` is edited. Tier size is two, Vitest has two workers. Every required older/new result is checked for Accepted and final currentness.

Times below are milliseconds from submitting that new edit; they are diagnostic observations, not a paired benchmark. The base control restores exactly the two reviewed commits. There is no separate stable binary timing control.

| Source / Node | Older paths | Edited file's round | Round start | Accepted result |
| --- | ---: | ---: | ---: | ---: |
| Base / Node 26 | 9 | 5 | 1,415 | 1,622 |
| Candidate / Node 26 | 9 | **1** | 1,273 | 1,775 |
| Base / Node 26 | 10 | 6 | 1,560 | 1,755 |
| Candidate / Node 26 | 10 | **1** | 1,088 | 1,511 |
| Candidate / Node 22 | 9 | **1** | 558 | 793 |
| Candidate / Node 22 | 10 | **1** | 644 | 878 |

With nine older changes the candidate completes five two-file Edit rounds. With ten it starts the edited file plus one older filler in the first Edit round, then runs the remaining nine older files in a Backlog round. Filling a spare first-round place with older work is permitted by the brief. The Node 26 nine-path sample does not show lower total elapsed latency despite the correct first-round ordering; no broader speed claim follows from these small runs.

## New indirect work versus startup catch-up

**There is no general guarantee that a new edit's indirect catch-up precedes ten or more startup changes.** `earlier.rs:47` leaves `older=false` for startup `Origin::CatchUp`. Excess new readers are still enqueued as `EditCatchUp` by `assembly/edit.rs:183`, then stored as CatchUp by `scheduler/queue.rs:263`. Both groups therefore have the same origin and older rank. Failure class, duration and sequence can put startup files first.

The independent trace enqueues ten failing startup CatchUp files and one new Transitive EditCatchUp file. The existing lane quiet clock holds them until 120,001 ms. Two-file rounds then run `[0,1]`, `[2,3]`, `[4,5]`, `[6,7]`, `[8,9]`, finally `[100]`, the new indirect file. This is a deterministic scheduler trace, not a reproduction of the nightly's 426 s duration. A later large edit can extend the usual 120 s quiet wait for both groups.

The range does not fix that ordering limit. It is not a second introduced correctness blocker: the base classified startup work as the still-higher Edit group, and the edit-cut/quiet policy is unchanged. The parent asked for it explicitly, and the next repair should distinguish it from the direct edited-file result above. A finite elapsed-time claim for an indirectly reached test needs its own trace.

## Other checked boundaries

- **Zero, thresholds and repeated paths:** committed tests cover 1, 3, 9, 10 and 12 old keyed paths, edits before and after first publication, and a path changed on both sides of startup. The independent zero-path test runs only the newly edited file. The revert probe restores one of ten startup sources after the first pass; its test leads the first Edit round and all ten affected files eventually run. This latter probe uses the committed helper's synthetic prior-Fail seed, not a historical cache-hit proof. By source, the threshold counts distinct paths named by keys, not arbitrary changed documents; after a newer edit, that path leaves the older set, so a ten-path start can become nine older paths. A thousand-path branch switch was inspected through this same threshold path, not separately executed.
- **Pause, restart and named waits:** the independent node:test probe holds the nine old misses, closes their idle hosts, promotes an older file and confirms it in the first tier after release. A separate restart passes the queued handover debt and current ledger to a new engine; all nine owed files run. No new queue persistence or result-store format is introduced. Named status waits/manual runs reach the existing promotion/move-up paths in `assembly/groups.rs`; actual CLI invocations were not added here.
- **Remote and second worktree:** a dormant scheduler retains three older entries and drains them after route recovery. The existing focused plan tests also cover refusal, remote width and dormant rebinding. The new flag survives queued Work cloning and route refresh; the range changes neither lease ownership nor pool recovery. Each worktree owns its Earlier set and scheduler, so another worktree cannot clear its startup set. No live remote outage, full pool or simultaneous-clone run was performed; those end-to-end cases remain unverified.
- **Storage and memory:** the new Earlier set holds startup PathIds until the first complete, non-tentative publication, then clears. Later changes remove paths rather than append history. The Work flag is in-memory queue metadata. No schema, key format, protocol, input hash, installer or machine-control change is present; no rollback-breaking or destructive path was found.

## Alerts and Stop: source findings

No separate wrong-attribution or Stop bypass was found in the diff. This is source tracing, not a new end-to-end session/hook experiment.

`squeal-daemon/src/test_news/changes.rs:59` and `:74` retain startup-revision paths as attribution-unknown. `squeal-hooks/src/news/attribution.rs:220` refuses touched/own-edit attribution when a closure reaches an unknown path. Delaying an old result until after the new edit therefore does not turn its startup change into that session's new edit. The stable does the same in `src/core/delivery/registered.ts:364` and its attribution consumer.

The session-scoped told view in `squeal-hooks/src/news/delta.rs:91` and transition rules at `:15` are unchanged: a previously told same-fingerprint Fail stays quiet; an older newly broken test produces its ordinary failure transition, and an older fix produces Fail→Pass, when accepted. A changed failure can properly be reported. B1 can postpone those transitions indefinitely, which is already included in the blocker.

The Stop fast wait uses pending status counts, not `Origin` or `older` (`squeal-daemon/src/stop_facts/mod.rs:188`; `squeal-hooks/src/stop/fast.rs:181`). Required noncurrent files remain open (`stop_facts/files.rs:188`), and the required Stop decision checks open work before failures (`squeal-hooks/src/stop/required.rs:116`). The stable's `src/core/state/required.ts:93` likewise uses noncurrent required files. Thus the delta does not newly permit a turn to end merely because the remaining 1–9 changes are older. Existing grace periods, configured requirements, max holds, deadlines and unchanged-turn exceptions still apply.

The author's stable differences were checked as follows: (1) splitting older small startup edits behind new edits is the requested scheduling change, with B1 as its defect; it does not change delivery attribution. (2) Stable's ten-path threshold applies to every revision, whereas Rust's new threshold applies to startup only; running-pull behavior is inherited and outside this delta. (3) Rust running proven startup misses under `lookup-only` remains the explicitly approved restart difference in Spec 032 decision 16784; it is not re-judged here. An edit before the first worktree pass remains indistinguishable from offline changes and conservatively unattributed.

## Next round

Verify the assigned fairness repair with the attached steady-edit red test and real Vitest comparison. Check new indirect catch-up ordering separately. In particular, preserving unleased edit admission in a fair turn must still respect the host limit; this round did not test a new admission rule because this candidate has none for older fair turns.
