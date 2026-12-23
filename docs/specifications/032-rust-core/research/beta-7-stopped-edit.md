# 032-465: the stopped edit and the first remote inventory

Keep the proven edit until the first authoritative plan. The installed
R3 failure violates [011 C4](../../011-core/spec.md#c4-scheduler-and-result-validity).
A tentative list can consume the edit without scheduling it. The installed
samples prove the loss, not which list won the race.

Target: [529546820ab91b362ce43aed4ea965ea0bfafab0](https://github.com/hearsay-tools/squeal/tree/529546820ab91b362ce43aed4ea965ea0bfafab0/rust/crates),
including 457. Paths below are under `rust/crates`; `assembly/` means
`squeal-engine/src/assembly/`. Tags apply to this target unless noted.

| Question | Finding | Evidence |
| --- | --- | --- |
| Did A owe work? | Yes. A saved the repaired source, then recorded its replacement on restart. The reader got neither a current result nor a new run. | verified by experiment (433 R3, Node 26.13.0) |
| Can the first routed adapter consume the edit? | No separate publication per adapter. A failed discovery under 457 does not publish either. | read in source code |
| What can consume it? | A tentative Inventory acknowledgement before the first bound plan, even with both adapters present. | read in source code |
| Was that the installed order? | Not determined. No sample between the revision and the completed listing identifies the first Inventory. | inferred |

## What the store proves

**Verified by experiment, 433 R3.** Healthy guest, linked A and B, no
forced loss. B stayed live. A's read-only samples surround an ordinary
stop, edit and PostToolBatch. Hashes and keys abbreviated:

| A | Stored source / disk | Title key / pending | Known state |
| --- | --- | --- | --- |
| Stopped, revision 2 | `8fb5c761` / `8fb5c761` | `5a6a7539` / NULL | own current pass |
| Edit before hook | `8fb5c761` / `af98fc50` | `5a6a7539` / NULL | own current pass |
| New registration, revision 3 `start` | `af98fc50` / `af98fc50` | NULL / NULL | stale pass |
| Before and after named wait | `af98fc50` / `af98fc50` | `80f55de4` / NULL | stale pass |

Revision 3 explicitly names `src/title.ts`, old and new hashes above.
The wait selected `test/title.test.ts`, reported stale and exited 3.
The stored closure includes that source. Both guest hosts started. Only
runs 1 and 2 completed. A NULL pending column alone cannot rule out an
in-memory queue (`squeal-daemon/src/inventory/capture.rs:91-128` records
inherited debt and live claims, not every new miss). A minute later the
pass was still stale, with no new run and a
lookup-only status.

A second R3 run changed `8fb5c761` to `87bf423c` while stopped. The new
revision 3 key `254fcef6` had **no prior result**: only the revision 1
failure and revision 2 pass existed before and after the wait. Again the
pass stayed stale. Reusing the earlier failure cannot explain both misses.

**Read in source code.** `squeal-daemon/src/journal/mod.rs:95-120` restores
A's rows, exact inputs, history and pending work separately. Prior presence
needs a row, not proof of absence (`squeal-engine/src/revision/mod.rs:83-99,237-265`).
The row rules out [362's cold seed](beta-5-r6-stop.md#the-four-steps-kept-separate).
The edit followed stop. It did not need [416](../tasks/beta-5-r6.md#032-416-recover-only-recorded-unfinished-edits-after-397)
to replay an edit recorded by a dead predecessor. [032 D15](../spec.md#d15-which-differences-matter-2026-12-13)
(decisions 16784, 26902) requires affected misses, not every baseline miss.

In the first run, revision 1 has a stored failure with the same key prefix as
revision 3. That is not adoption. `results/history.rs:305-334` in the daemon
loads witnessed states, not every old result. A's revision 2 pass cannot hit
this key (`assembly/owed.rs:63-76`, `plan/evidence.rs:11-19`). `complete.rs:25-73`
skips files already known, excludes routed hosts from ordinary peer lookup
and requires a different worktree for a peer hit. No current failure was shown.

## The distinguishing order

**Read in source code.** `assembly/writer.rs:335-363` adds the numbered
revision's path to `changed`. No prior index exists to populate `affected`.
The named `command` stack defaults to eager, `whenFull: wait`, remote-key
and `listWhenDormant: true` (`squeal-remote/src/{pools.rs:194-209,settings/providers/mod.rs:18-20,settings/lane.rs}`).
A previous verified machine record for the pool enables dormant lookup
(`assembly/remote/dormant/mod.rs:77-94`). While the first connection is
pending even an eager wait stack reports dormant (`pool_router/mod.rs:176-182`
in `squeal-remote`). Starting the walk does not establish a bind.

1. `assembly/drive.rs:236-245` can poll the local list while the walk runs.
   `remote/dormant/list.rs:87-193` gathers both JS lists and uses saved
   walks, not a local test execution. On a lookup-only miss, if still
   dormant at `remote/dormant/mod.rs:257-274`, it submits tentative Inventory.
2. Its ack calls `publish` (`writer.rs:180-191`). `plan.rs:254` bars
   tentative enqueue, but lines 283-290 clear `changed` anyway. Even a
   bind **between submission and ack** need not save it: `drive.rs:125-127` returns
   on a pending write before it can call `leave_dormant`.
3. On bind `leave_dormant` sets `baseline` and discards the tentative scan.
   The real walk puts the source in the reader's inputs (`keying/reads.rs:103-136`
   in `squeal-engine`). With no retained change or inherited debt,
   `plan.rs:229-266` skips the miss. If binding wins before tentative
   submission, the path survives and the same miss queues as `Origin::Edit`.

Normal routing returns `Progressed` after each part, `Done` only after
all hosts (`scan.rs:77-123`, `drive.rs:252-312`). [457](../tasks/beta-7.md#457-focused-evidence)
resets a failed scan on structured `not-planned`, not `changed`
(`drive.rs:63-70,277-305`). Its control starts already bound. Neither a
partial routed publication nor guest loss is necessary here.

## Challenge and deterministic check

**Verified by experiment, Git 2.43.0.** In a disposable linked pair I used
`make-fixture.sh:46-49` as the tracked source and replaced the conditional
return with `return t;` as in `scenario-433.py:725`. `git hash-object` gave
`8fb5c761` then `af98fc50`. `git status` with `squeal-wire/src/tree/mod.rs:113-127`'s
flags returned `src/title.ts` in field 9 of the type-1 record. Reversing
the edit restored `8fb5c761` and no changed record.

**Inferred from source and that control.** Keeping `changed` across tentative
ack suffices for this dirty `.ts` miss. `remote/mod.rs:215-242` sees a dirty
code path initially and `remote/wake.rs` recognizes `.ts` on later epochs.
`affected` alone cannot satisfy the baseline input test. But the reverse
edit against a saved dirty ledger can leave Git clean. If still dormant at
the initial gate, line 234 clears the proven change **before** any list.
Also, a later non-code reader may rely on tentative `affected` to wake;
clearing it can leave no wake match on another epoch. Separate evidence
for planning from permission to retry a walk. Preserve [026 D21.4, D25.2 and D28](../../026-tiered-and-cloud-execution/spec.md):
waiting is not binding, and an eager or already owed start should not need
a dormant lookup. No new pool policy or broad recovery is indicated.

**Proposed check, not run here.** Combine `tests/assembly/ignored_seed.rs`'s
acknowledged seed with a gate on `start_host` in `tests/assembly/remote/routing.rs`
in `squeal-engine`. Supply verified machine metadata. Hold bind through a
tentative Inventory ack on the old build, then release. Compare bind first.
Check the start delta, no tentative dispatch, then one affected remote result
without another edit or request, unrelated miss idle. Contrast a clean
revert with listing disabled. 467 owns that regression. To identify the
installed order, sample A's key revision and exact marker before bind:
`journal/batch.rs:98-134` stamps both kinds, but `inventory/mod.rs:62-64`
skips closure writes for tentative lists. Check `test_files.updated_by`
too because closures are shared.

Sources: [433 R2](beta-7-package-r2.md#edit-while-the-native-daemon-is-stopped)
(four misses in six, not proof of the schedule), supplied `driver-433-r2.tgz`
(SHA-256 `d54058d55b5f75999d499f71b58d150b399e61435efd09f4ad9cd94d40494aee`)
and 433's sanitized R3 `stopped-summary.txt`
(`f2dceffbc8dc479a005369bb96940d104461816a324785b91d6edd30d0b18af7`)
and `fresh-summary.txt`
(`4bccc944c5bd30fc35ee31ab188a2e254272e6f3ea3b525e496f56493d1eb25b`).
