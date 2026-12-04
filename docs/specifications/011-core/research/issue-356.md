# Issue #356: named status exceeds prepr's 10-second bound

2026-12-04. Recommendation: retain the low-load report as evidence related to #250 and seek a bounded phase profile before choosing a fix. **Not reproduced in this triage.** No implementation is authorized.

## Questions and verdict

| Question | Answer | Evidence |
| --- | --- | --- |
| Can 76 named paths exceed 10 seconds at low load in a roughly 2,264-test-file repository? | Reported twice, but not independently determined here. The exact paths, workspace commit, configuration and store snapshot are absent from #356. | `inferred` from the issue report, CLI 0.1.744 / daemon 0.1.742; timing unverified |
| Does source inspection prove repeated dependency traversal is the cause? | No. Selection retains per-path work, but already deduplicates selected tests and caches present stored walks and closures. Snapshot construction is another candidate. | `read in source code`, 0.1.744 |
| Is this a duplicate of #250? | The named-status timeout under a 10-second prepr bound overlaps directly. #356 adds low-load evidence and 76 paths; a shared root cause is unproven. | `inferred`, #250 and #356 as fetched 2026-12-04 |
| Can the existing benchmark settle this cheaply? | Its documented command samples are pathless status and single-path waits. Neither reproduces this many-path no-wait request. A default paired quick group is about one hour. | `read in official docs`, repository benchmark at `f85c7a7ea` |

## Report and reproduction limits

**`inferred` from reported evidence, not a local measurement.** [#356](https://github.com/hearsay-tools/squeal/issues/356) names CLI 0.1.744 with daemon 0.1.742, Squeal revisions 89 and 92, and host load 2.3 then 1.9 on 16 CPUs. Both `npm run prepr` attempts terminated `squeal status --json <76 paths>` with SIGTERM after 10 seconds. Pathless `squeal status` reportedly returned in about 5 seconds with 0 known failures and 856 of 2,264 test files not current. That is not evidence that all tests passed. The version mismatch's contribution is unknown; no restart was tried.

**`verified by experiment`, environment observation only, 2026-12-04.** The coordinator's initial load check was 8.44 on 16 CPUs; this researcher's later check returned `4.93 7.94 6.77` from `/proc/loadavg` and `16` from `getconf _NPROCESSORS_ONLN`. Thus the load skip threshold was not exceeded at that check. These are shared-host observations, not quiet-host timings. Source checkout: `f85c7a7eafdbfc552901319a0b9542631624c920`. Release tag `squeal--v0.1.744` resolves to `6d0e318d508845542b9617e06921a614be90aeeb`; the source files examined below have no diff between that tag and the checkout.

No live status timing, test run, installation, store copy or sandbox provisioning was performed by this researcher. The issue provides no exact 76-path argv or git commit from which to reconstruct it; Squeal revision 92 is not a git commit. The historical store and daemon state also matter. Building an unrelated small fixture would not disprove the report. Quiet-host measurements belong on boat.dev under the shared notes' current policy. The benchmark's documented paired quick group takes about one hour, beyond this roughly 20-minute triage bound, and does not directly cover the reported call. No throwaway probe was needed.

Commands used for the evidence above and below:

```sh
gh issue view 356 --repo hearsay-tools/squeal --json title,body,comments,url,createdAt,state
gh issue view 250 --repo hearsay-tools/squeal --json title,body,comments,url,state
cat /proc/loadavg
getconf _NPROCESSORS_ONLN
git rev-parse HEAD
git rev-parse squeal--v0.1.744^{}
git show squeal--v0.1.744:package.json
git diff squeal--v0.1.744 HEAD -- src/cli/named-selection.ts src/cli/wait/snapshot.ts src/cli/stored-closures.ts src/cli/stored-walks.ts src/core/status/imports.ts src/core/status/snapshot.ts
```

The last command produced no diff. File reads and `rg` searches supplied the source evidence; these commands did not execute the reported status request.

## Source findings

1. **`read in source code`, 0.1.744.** `src/cli/named-selection.ts:selectNamedFiles` lists test-file keys once, processes every argument, and stores selected test files in a `Map` keyed by test-file identity. `sourcePaths` deduplicates source paths before requesting daemon readers. When synced readers exist, selection uses those; otherwise it falls back to stored closures and walks. Therefore a claim that every path necessarily repeats a complete uncached graph expansion is not established.

2. **`read in source code`, 0.1.744.** `src/cli/stored-closures.ts:StoredClosures.read` reuses closures when the trusted write marker stays unchanged; retained closures build path sets lazily. `src/cli/stored-walks.ts:StoredWalks` caches successfully read walks by test-file identity and key, and caches stored closure-path sets. `readers` still filters test-file rows per source path; missing walks return without adding a cached entry. Cross-worktree closure validity checks also remain per selection. **`inferred`:** argument count, path kind, daemon sync, cache misses and dependency overlap can change cost. Their contribution to ten seconds is unmeasured.

3. **`read in source code`, 0.1.744.** `src/cli/wait/snapshot.ts:namedSnapshot` performs a bounded sync settle before `readOnce`; the latter calls `buildSnapshotWithReads` for the whole-worktree header and reuses its reads for named results. `src/core/status/snapshot.ts:importsOf` calls `readImportsOf`; `src/core/status/imports.ts` lists all imports, reads each import's files and compares relevant entries. The cheap-read changes from #250 are present, but the all-import comparison remains. **`inferred`:** selection, sync, snapshot/import work and rendering should be measured separately; the issue's proposed graph memoization is a hypothesis, not a diagnosis.

4. **`read in official docs`, historical findings, not rerun here.** [issue-250-profile.md](issue-250-profile.md) measured 0.1.566, 0.1.567 and then-main on a copied large store. It attributed 55–70% of sampled CPU to comparing 185 imports; selection, verdict classes, sync and store open together were under 40 ms in its two-test-file case. Spec 011 C6 and `status.md` record rows 011-411 (0.1.572) and 011-421 (0.1.578), retaining every import while reusing per-file hashes and snapshot rows. #250 remains open for residual cost. Its latest fetched comment also reports 106–192 paths taking about 26 seconds on 2026-12-03. None of those measurements proves #356's cause or a 0.1.744 regression.

5. **`read in official docs`, benchmark 0.1.737 versus 0.1.738.** The [2026-12-02 scorecard](../../../../bench/results/2026-12-02-0.1.737-vs-0.1.738-default-AMD-EPYC-2/scorecard.md) records pathless JSON p95 values of 246–278 ms across its six `wt-3` cells (500 test files, three worktrees). The retained `cells/wt-3@0.1.738-r3/session-wt0.jsonl` has a first status step of 313.63 ms text / 221.49 ms JSON. These are prior benchmark results, not this triage's experiment. `bench/README.md` defines `scale-real` as 2,000 files / 20,000 checks, but documents pathless command samples and one-path waits. Neither fast samples nor its 300 ms healthy target disprove #356.

## Recommendation and open questions

Keep the symptom linked to #250, with #356's low-load and many-path dimensions explicit. Before approving a fix, obtain the exact argv, workspace commit/configuration and a safe store snapshot or equivalent cardinalities. A bounded boat.dev profile should compare pathless JSON, one test path, one source path and the same 76 paths, recording wall/user time, load, selected counts, import counts and daemon sync state. Separate matching-version and reported mixed-version cases. Changing which imports JSON reports is a contract decision, not an incidental optimization.

Still unknown: whether the request exceeds 10 seconds with matching versions on a quiet machine; how much cost is per-path selection versus whole-worktree reads; whether daemon/store contention occurred despite low average CPU load; whether 0.1.744 changed latency. No tests were run or judged by this research.

Sources: [#356](https://github.com/hearsay-tools/squeal/issues/356), [#250 and comments](https://github.com/hearsay-tools/squeal/issues/250); [011 C6/C9/C15](../spec.md), [011 amendment log](../status.md); [025 performance spec](../../025-performance/spec.md) D2/D8/D11 and [status](../../025-performance/status.md); [benchmark README](../../../../bench/README.md); the source paths named above at release `squeal--v0.1.744`; `~/projects/notes/topics/boat-dev.md` for the execution constraint.
