# Two passing browser runs that stored nothing (cezar, Squeal 0.1.759)

Researcher findings, 2026-12-06. Source at `origin/main` 0.1.760; the incident ran 0.1.759. The 0.1.760 diff (row 026-107) touches only `lane.ts`, `lane-proof.ts` and `daemon-lane.ts`, none of the branch below, and the probe in Q5 ran on the 0.1.760 source. The cause is in this spec: row 026-106 (D28.3, released in 0.1.759) set it off. The dead end it reaches belongs to the record step (spec 001 D5, task 003-43, gh-105 runtime identity).

The evidence is cezar's store and logs, opened read-only with node:sqlite.

## Verdict

At selection, the run's runtime identity listed the three `runtimeFiles` paths as missing. The browser test's own environment start-up (`.ai/scripts/test-env-up.sh`) created them during the run. At record, `storeDecision` saw a different runtime identity and returned `"environment"`. `recordCompleted` put the file in `grewEnvironment`. Only `settleEnvironment` drains that list, and it runs only when the run reported environment growth (`observed.environment`), which a Vitest browser run never does. The file therefore got no result, no queue entry and no `unknown` state. The group wait then counted it as a file with no states and nothing queued: class `unknown`, exit 3.

## Questions answered

| # | Question | Answer | Tag |
|---|---|---|---|
| 1 | Exact branch | `store-decision.ts:169-171` returns `environment`, then `record-tier.ts:192-194`, `:295` skips, `environment-growth.ts:47` gives `undefined` | read in source code, verified by experiment |
| 2 | Why only now | Commit 5b4d86fea1 (rows 018-82, 026-106, in 0.1.759) added `{missing}` to `runtimeIdentity`, so a file appearing during a run moves the identity. Before it, the identity was the applied paths only. | read in source code |
| 3 | Same cause for both runs | Yes: e360ab4c and 04a365b5 | read in logs/store |
| 4 | b3f598d5 | Same output, but no run of the file exists in the store; not this branch; cause not determined | read in logs/store, inferred |
| 5 | Reproducible | Yes, in `test/scheduler` with the Vitest harness | verified by experiment |
| 6 | Hypotheses (a) to (d) | (a) killed, (b) confirmed through another branch, (c) partly, (d) killed | see below |

## Causal chain, with evidence per link

1. **Selection.** `slow-tier.ts:807` (`#pick`) sets `TierFile.runtimePolicy = keys.runtimeIdentity(ref)`. The identity is `identityOf` (`keying.ts:1348`), which is `runtimeIdentity(paths, missing)` (`runtime-files.ts:145-152`). A verified walk lists a missing applied file in `missing` (`runtime-files.ts:97-109`).
   - The runtime files were born during each run, so they were missing at selection (read in logs/store: filesystem birth times). The incident times are worktree 060eb40f, run e360ab4c (23:02:33 to 23:03:40Z) and worktree c5a2fe3e, run 04a365b5 (22:59:39 to 23:00:49Z).
   - In 060eb40f, `.ai/qa/cez-home` was born at 23:02:37Z and `install.json` at 23:03:02Z.
   - In c5a2fe3e, `cez-home` was born at 22:59:45Z, `install.json` at 23:00:02Z and `test-env.json` at 23:00:03Z.
2. **Run.** The run is local, in lane `group:browser:vitest`, as the `yields` meta row at 1796511820763 (the run's end) shows. Its `vitest.log` reads 4 PASS (5 PASS for 04a365b5), `RUN END passed`. `report.json` ends `completed` and lists the file in `completedFiles` (read in logs/store).
3. **Record.** `tiers.ts:462-463` reads the runtime identity again at the end, and `tierEnd` keeps it as `runtimePolicies` (`store-decision.ts:66-72`). `storeDecision` checks the runtime identity before stability, first-seen paths and storage: `store-decision.ts:169-171` returns `{ kind: "environment" }`.
4. **No store.** `record-tier.ts:192-194` pushes the file to `record.grewEnvironment`. Nothing is stored and `storedKeys` stays `null` (`:133`).
   - Store: `results` has 0 rows with either run id, and 0 rows at key `8561a035…` (read in logs/store).
5. **No follow-up.**
   - `endRecord` calls `settleEnvironment` only `if (environment !== undefined)` (`record-tier.ts:295`). Only that function calls `rerunGrown` (`:346`), the one place that re-queues `grewEnvironment` files or marks them `unknown` at `MAX_DISCARDS`.
   - `rekeyEnvironments` returns `undefined` when no `environmentObserved` path goes beyond the tier's inputs (`environment-growth.ts:47`), and a Vitest run reports none.
   - `markUnknown` (`:367-391`) covers only `record.unknown` and `record.otherMachine`.
   - Store: `known_states` has no row for any check of either file in its worktree (read in logs/store).
6. **Wait ends.** `runs.finish` and `recordFile` run in one transaction (`tiers.ts:470-473`), so the wait sees the run ended and the file not pending. The outcome is `"ended"`, and `endedLine` returns `noVerdictText` (`run-group-wait.ts:129-130`).
   - `classOf` (`state/file-class.ts:207-210`) returns `unknown`: no states and `pending` null. `verdict.ts:73-87` prints "1 test file without a current result at revision 2 (1 unknown)", exit 3.
   - The group line counts the same file as `notRun` (`state/slow.ts:100-110`) and prints "1 not run at revision 2" (`state/group-text.ts:53`).
   - The `--wait` lasted about the run's length; its deadline text would differ ("the deadline passed with …").
7. **Afterwards.** Today `test_file_keys` holds the file at revision 2, key `8561a035…`, `pending: "queued"`.
   - The `runtimeFiles.1276c5f64ac9df38` meta row lists all 123 readers with `missing: [".ai/qa/cez-home/config/.migrating"]` only, so the key moved to the identity with the two files present (read in logs/store).
   - Inferred: the watcher's `rejudgeTentative` re-key (`keying.ts:643`) and the later promotion at 23:05:46Z ("promotion: 1 test file", daemon log) queued it after the wait had ended.
   - The other 122 files were queued for `squeal run browser` and read as pending.

## Hypotheses

- **(a) Results keyed to a local environment while status reads the remote key: killed.**
  - The other-machine branch (`record-tier.ts:196-200`, `storeOtherMachine`) stores under the machine's own key and marks the file `unknown` with a "ran on …" reason. The store has neither results nor states.
  - Both machines are `linux/x64, Node v26.13.0` in the daemon log, so `sameMachine` holds.
  - Other worktrees bound to the same pool stored local browser results under 0.1.759: b5d192cd run 86408202, 21 rows (read in logs/store).
  - The probe in Q5 reproduces with no remote at all (verified by experiment).
- **(b) store-decision skips storing without a trace: confirmed**, but through `environment` from the runtime identity. It is not the first-seen, unstable, other-machine or not-yet-compared branch.
- **(c) The key changed during the run: partly.** The runtime segment of the key moved (missing to present). The results were not discarded as a stale key, though: the decision reads the identity, not `file.key`.
- **(d) The wait gave up before the record: killed.** The exit text is the `ended` outcome's, not the deadline's, and the run row is finished in the same transaction as the record.

## The same cause elsewhere in the store (read in logs/store)

Browser runs on 2026-12-05 under 0.1.759 that passed with 0 stored results:

| Worktree | Run | Started (Z) | Runtime files born | Same cause |
|---|---|---|---|---|
| b5d192cd | ec263275 (smoke) | 22:58:27 | `install.json` 22:58:46 | yes; the next run, 86408202 at 23:00:54 with the files present, stored 21 rows at the same revision |
| 86cc43c5 | 04a365b5 | 22:59:39 | 22:59:45 to 23:00:03 | yes |
| 9d4e7ae4 | 734d740a | 23:01:30 | `install.json` 23:02:07 | yes |
| 1276c5f6 | e360ab4c | 23:02:33 | 23:02:37 to 23:03:02 | yes |
| a4a50e0b | fe86458f | 21:53:25 | `install.json` 21:53:44 | yes |
| a4a50e0b | 0bf13b6f, fdee82fc, 4995b1db, 668fc25f, 0fa56aa5 | 21:54 to 21:58 | after the files existed | not determined; the birth times do not show a missing-to-present change |
| 9d4e7ae4 | 227bd28f, 6be9f9df, 6229f8a5 | 23:08 to 23:12 | n/a | no: a revision under `packages/web/src/**`, a declared input, landed during each run (the D5 stability discard, which re-queues) |

The natural experiment in b5d192cd isolates the cause: the same worktree, file and revision stored nothing with the runtime files missing at selection, and stored when they existed.

## b3f598d5

The wait printed the same verdict and group line, at revision 5, for `phone-sheet-swipe.e2e.ts`, a new file. The store holds 63 run rows for that worktree (id 4b7450710ac28641), none of them a browser run. No run log names the file. The daemon log shows no browser run. The task's own notes conclude that the run request queued the file but never started it.

So it is **not the same branch**: here the file never ran. The worktree and its `test_file_keys` rows are gone, so the cause is **not determined**.

One candidate (inferred, not checked): a new file has no runner closure, so `classify` runs with `verified` false. In a fresh worktree a missing `test-env.json` is then a conflict, and the 0.1.759 rule (row 018-82) leaves the reader unkeyed. `classOf` treats an unkeyed file as `unknown`, and the group line as not run. Another candidate: the user-wide `maxParallel: 1` slot was held by worktree bbd041f8's browser runs at 19:34 to 19:36Z. A worktree that still exists, with a new browser file and no `.ai/qa`, would decide between them.

## Q5. Reproduction (verified by experiment, 0.1.760 source)

The probe was a throwaway test file, run and then deleted. It is not in the repo; a copy is in the task's scratch directory.

- **Setup.** `test/scheduler/runtime-files-fixture.ts` with `scoped` policy (runtime file `.runtime/descriptor.json` for A and B). Each test file writes the descriptor when it is missing, as `test-env-up.sh` does. The probe used `openHarness` (`vitest-harness.ts`) with `observe: true`, and `vi.mock` of `store-decision.js` to log each decision.
- **Descriptor present at start:** `store`, 4 results rows, states current.
- **Descriptor missing at start:** `DECISION test/a.test.ts environment picked: [..,{"missing":[".runtime/descriptor.json"]}] end: [..]`. The run had 0 results rows, `test_file_keys.pending` null, no `known_states` rows, and header counts all 0 (no unknown). Removing the descriptor and editing A repeats it.
- **The same, with the mock dropping `runtimePolicies` from the end:** `store`, 4 rows, current. The runtime check is the only blocker.
- **Command:** `pnpm exec vitest run <probe>`, twice (about 40 s each): 2 of 2 passed.

## A failing test for the fix

Add `test/scheduler/runtime-files-appears.test.ts`, on the Vitest harness and `runtime-files-fixture.ts`:

1. Use the reader that writes `DATA` when missing, and remove `DATA` before start.
2. After `h.quiet()`, assert that A is never "no states and `pending` null" after its run.
3. With the fix chosen, assert either a queued second run that stores once `h.batch(DATA)` delivers the watch event, or a stored pass at the run's key.

Add a narrow-request case through `SlowTier.narrow` (a `manual` group, as cezar's `browser`): the request should hold for the re-run, so `squeal run <group> <path> --wait` does not end at exit 3 after one run. A one-file unit case can sit beside `test/run-evidence/table.test.ts`, which already names the `runtime` cause.

## Candidate fixes

- **F1. Close the dead end (no policy change).**
  - **Change:** in `endRecord`, a file in `grewEnvironment` that no `EnvironmentGrowth` covers (the runtime identity moved) goes through `rerunGrown`'s rule. It re-queues at its current key, counted toward `MAX_DISCARDS`. At 3 runs in a row it becomes `unknown` with a reason naming the runtime files that appeared or went. A narrow or forced request keeps holding the file at its new key.
  - **For users:** the first browser run in a fresh worktree still runs twice. `--wait` waits for the second run, which stores, instead of exiting 3 with nothing recorded. A runtime file that flips every run ends `unknown` with a reason instead of silently `not run`.
  - **Scope:** this also covers the original gh-105 case, a policy change mid-run, wherever a reload did not already queue the file.
- **F2. Compare paths and conflicts only at record, not `missing` (a 026 D28.3 reading for the coordinator).**
  - **Change:** the run's pass is stored under the key it ran under, the one with the files missing. That fits row 026-106's contract (spec 018 `status.md`, 2026-12-05): "no stored pass made with the file is adopted while it is missing". This pass was made without the files.
  - **For users:** the next fresh worktree adopts it. The current worktree's key still moves to the files-present identity, so this alone still leaves the asking wait without a verdict. Pair it with F1.
- **F3. Treat a runtime file the run itself created as the run's output (changes semantics; the human decides).**
  - **Change:** store at the end identity's key, as current, like a `grown` store.
  - **For users:** one run gives a verdict.
  - **Cost:** a pass from a cold environment start-up then stands for worktrees whose environment already exists (`test-env-up.sh` takes its reuse path there). That reverses part of 026-106's intent. It needs an amendment to D28.3 (spec 018 `status.md` 2026-12-05 records the contract) and a human decision under the vision's rule against false passes.

Recommendation: F1 now, as a bug fix with no policy or spec change. Take F2 to the coordinator as a D28.3 reading. Bring F3 to the human only if two runs on first use prove too costly.

## Open questions

- The five later zero-result runs in a4a50e0b: whether `.migrating` or a rewritten `test-env.json` flips the identity there. A daemon note naming the identity moved at record would settle it.
- b3f598d5's cause, as above.
- Whether the watcher re-key of a running file's runtime path (`rejudgeTentative`) queues the file before or after the record (inferred: after, since the wait read it as not queued).

## Sources

- Squeal source at 0.1.760 (`fbb590a8fc`):
  - `src/core/scheduler/store-decision.ts`, `record-tier.ts`, `tiers.ts`, `environment-growth.ts`, `slow-tier.ts`, `keying.ts`
  - `src/core/keys/runtime-files.ts`
  - `src/core/state/file-class.ts`, `slow.ts`, `group-text.ts`
  - `src/cli/run-group-wait.ts`, `verdict.ts`
  - `src/core/run-evidence/reason.ts`
  - commit `5b4d86fea1`
- cezar store (`~/projects/cezar/.git/squeal/store.sqlite`): tables `runs`, `results`, `checks`, `known_states`, `test_file_keys`, `revisions`, `worktrees`, and meta rows `runtimeFiles.*`, `yields:*`, `promotions:*`.
- cezar logs and runs: `logs/daemon-1276c5f64ac9df38.log`, `daemon-86cc43c55d5eec3d.log`, `daemon-4b7450710ac28641.log`, and `runs/<id>/vitest.log` and `report.json`.
- Filesystem birth times of `.ai/qa/**` in the cezar task worktrees, and `squeal.config.json` (`browser` check `at: "manual"`, `runtimeFiles`, `remote.alwaysLocal`).
