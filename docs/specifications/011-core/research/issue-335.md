# Issue 335: failures inside a running browser file

Date: 2026-11-30. Recommendation: take a human decision on exposing in-progress
failure evidence while preserving the existing final-result validity rules.

**Verdict:** the source explains the reported delay. A live reproduction was
**not completed**: the bounded source-seam probe skipped at load 17.89 on 16
available CPUs. No browser end-to-end run, daemon/store exercise or CLI-output
reproduction was performed. The proposed probe is not experimental proof.

## Questions and answers

| Question | Answer and evidence |
| --- | --- |
| Does the runner receive individual failures before the file ends? | `read in source code`, Squeal 0.1.675: `onTestCaseResult` forwards to `RunCollector.testCase`, which appends the check result and log text immediately. The probe supplies synthetic callbacks but did not execute them because its load guard skipped. |
| Where does publication wait? | `read in source code`, 0.1.675: the collector holds results in memory; `buildReport` includes only completed modules, the adapter builds its report after execution, and the scheduler records only after `executeTier` resolves. The boundary can therefore be later than file end in a several-file tier. |
| Does `fileEnded` already publish results? | `read in source code`, 0.1.675: no. Its explicit contract says it stores nothing. The callback updates ended-file scheduling/progress, not check-result storage. |
| Is the issue's exact browser behavior reproduced? | Not determined by experiment. The issue reports 28 failures withheld over roughly 13 minutes on 0.1.673, twice; no JSON snapshot was recorded. This research traced 0.1.675 and attempted only a synthetic source-seam probe. |
| Can final check results simply be stored earlier? | `inferred`, 0.1.675: that would cross existing validity safeguards. A run crash removes all completed files from `buildReport`; completion/stability checks and later hooks also matter. Early observed failure evidence needs an explicit meaning distinct from a completed current result. |

## Source findings

1. **`read in source code`, Squeal 0.1.675.** In
   `src/runners/vitest/reporter.ts:95`, `testCase` converts each observed result
   and pushes it to `results` and `log`. It makes no call into the store or
   scheduler. `createSquealReporter` wires `onTestCaseResult` to it at line 284.
   Individual failures can therefore be known to the runner collector while
   remaining absent from stored-result readers.

2. **`read in source code`, Squeal 0.1.675.**
   `src/runners/vitest/run.ts:201`, `buildReport`, computes completed files from
   module-end records and filters results to those files. A crashed run has no
   completed files. `src/runners/vitest/adapter.ts:699` awaits `execute` before
   building the report at line 754 and writing its run log at line 791.
   `src/core/scheduler/scheduler.ts:1794` awaits `executeTier`, then records the
   returned report. Thus the source supports the issue's symptom even though
   no browser was run here.

3. **`read in source code`, Squeal 0.1.675.**
   `src/core/types/runner.ts:367` says of `RunOptions.fileEnded`:
   “It stores nothing: results wait for the report, the completion barrier and
   the stability check”. `src/core/scheduler/tiers.ts:311` updates the tier's
   ended set, progress and permits. This is not a per-test publication path.
   The owning contracts are 011 C4 (validity), C5 (transitions), C6 (status),
   C14 (adapter interface), and 013 V4 (reporter results). Changing only the
   displayed zero would not make the collected failure evidence available.

4. **`read in source code`, versions 0.1.673 and 0.1.675.** A tag comparison
   found no change in `reporter.ts`, `run.ts`, `core/types/runner.ts`, or
   `scheduler/tiers.ts`. `scheduler.ts` changed outage-recovery logic, but its
   await-then-record block did not change. This supports relevance to the
   reported version; it does not substitute for running that version.

## Commands and actual outcomes

Repository commit: `57f1850bb8e3f66cc06d2cb85eed532a50b83d9e`.
Reported runtime: Claude Code plugin 0.1.673. Local package and Squeal CLI:
0.1.675. Node: v26.13.0.

```sh
gh issue view 335 --repo hearsay-tools/squeal --json body
node -e 'console.log(JSON.stringify({version:require("./package.json").version,node:process.version,load:require("node:os").loadavg(),cpus:require("node:os").availableParallelism()}))'
git rev-parse HEAD
~/.codex/plugins/data/squeal-hearsay/bin/squeal checks
git diff squeal--v0.1.673 HEAD -- src/runners/vitest/reporter.ts src/runners/vitest/run.ts src/core/types/runner.ts src/core/scheduler/tiers.ts src/core/scheduler/scheduler.ts
node --import tsx research/probes/issue-335/probe.mjs
```

The initial environment reading was version 0.1.675, Node v26.13.0, load
`[6.59, 4.19, 3.87]`, 16 CPUs. The `checks` command reported the default `tests`
check, zero listed files before dependencies were installed, and no coverage
for typecheck, build or excluded e2e tests. The parent subsequently installed
dependencies while checking the board; this research installed none.

The probe printed:

```text
{"node":"v26.13.0","load":17.89,"cpus":16}
SKIPPED: one-minute load exceeds available CPUs
```

It exited 2 without exercising the collector/report assertions. No suite was
run or claimed passing. No heavy work ran on the host and no boat sandbox was
needed for this source-only verdict.

After the attempt, the probe moved into this spec's
`research/probes/issue-335/`; its README gives the new command. Its imports were
adjusted for the move; it was not rerun.

## Recommendation and limits

**`inferred`, Squeal 0.1.675:** this is an observability gap during execution,
not evidence that the completion/key checks are wrong. Decide whether a running
file should expose observed failing tests in status, failure inspection and
notifications, with their run identity and incomplete status preserved. The
tradeoff is earlier actionable evidence versus treating an unfinished or later
invalidated run as authoritative. Keep that decision separate from fail-fast
execution or queue-priority changes.

Open: actual browser callback timing and version; behavior after retries,
`afterAll`, cancellation, edits, stale keys, daemon restart or a later run
crash; final deduplication and recovery of any early notification. The issue
does not include its browser configuration or a JSON snapshot. The retained
throwaway probe can verify only collector/report filtering, not these paths.

Sources: [issue 335](https://github.com/hearsay-tools/squeal/issues/335);
source paths above at the named commit; `docs/specifications/011-core/spec.md`
C4/C5/C6/C14 and `docs/specifications/013-vitest-runner/spec.md` V4;
[`probe.mjs`](probes/issue-335/probe.mjs) and its README.
