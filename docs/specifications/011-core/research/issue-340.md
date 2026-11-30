# Issue #340: manual groups, broad hints and setup failure lifetime

2026-11-30. Recommendation: clarify the scope of recovery advice, and establish
the failing gate's selection before treating an earlier setup failure as stale.
Changing `run --all` to exclude manual test groups requires a human policy
decision: current 019 D1 explicitly includes them. No product change is proposed
here. Existing holds are unchanged.

## Questions and verdict

| Question | Answer and evidence |
| --- | --- |
| Does `run --all` select a manual test group? | Yes by current policy and source. **read in official docs**, specs 019 D1/D3/D6 and 011 C4 at examined commit; **read in source code**, checkpoint selection and existing manual-group regression test. The component selection probe includes both queued projects, but does not execute moment gates. |
| Can status suggest that broad run beside manual-only wording? | Yes. **verified by experiment**, 0.1.693 source: 13 never-run unit paths produce a `run --all --wait` hint; the browser group line says “only on request” and names only its group command. |
| Does a setup failure survive unrelated successful work and restoration? | Yes at the component seams. **verified by experiment**, 0.1.693 source. This matches 011 C5, which clears it when its own project gets past setup. Actual persisted restart/revision history was not reproduced. |
| Does an unrelated project's named verdict count that setup failure? | No in the probe. **verified by experiment**, 0.1.693 source: unit project selection counts 0, e2e selection and whole-worktree selection count 1. Scope is runner project, not check group. |
| Is the reported rev59–72 `prepr` failure a proven stale-state bug? | **Not determined**. No exact JSON, gate command or configuration was supplied. The incident is reported in #340; age alone does not violate the documented setup lifetime. |

## Evidence and bounds

The issue reports Squeal 0.1.683 with Antigravity plugin 0.1.675. Examined source
is commit `6e687c08306484700caca91a30a9d249a6acd493` (package 0.1.693), compared
with `squeal--v0.1.683`, commit `8f67da12c8a7bf5afb045b9412978dae903e61e4`.
The source files `scheduler/setup.ts`, `state/sink.ts`, `cli/verdict.ts`,
`status/next-step-text.ts`, `state/group-text.ts` and
`test/scheduler/manual-groups.test.ts` are unchanged between those commits.
The changed lines in `next-step.ts`, `checkpoint-requests.ts` and
`record-tier.ts` concern remote outage handling/wake metadata, not the functions
or branches examined here. This supports historical applicability of those
branches; it is not an end-to-end run of 0.1.683.

Host load was 9.57/16 CPUs at the initial researcher check, 7.42 before the first
probe and 4.52 before the final probe. The load skip condition did not apply.
Two tiny direct-source probes ran on boat.dev, Node v24.22.1, with no account
environment forwarded. They exited 0 in 2 and 3 seconds, respectively; boat
deleted both sandboxes. No browser, test runner or full suite ran. No daemon
state was manipulated. The supplied Squeal skill was read first; `squeal checks`
listed 2,484 default test files, with 2,390 pass and 94 not current at revision 2.
Those counts are context, not verification of this probe or this issue.

Commands and retained output: [throwaway probe](probes/issue-340/README.md),
[script](probes/issue-340/probe.mjs),
[output](probes/issue-340/output.txt). The run commands were:

```sh
pnpm exec esbuild research/probes/issue-340/probe.mjs --bundle --platform=node --format=esm --outfile=/tmp/issue-340-probe/probe.mjs
boat run --no-env --type small --push /tmp/issue-340-probe --timeout 60 -- node probe.mjs
```

The probe was moved after execution from `research/probes/issue-340/` to
`docs/specifications/011-core/research/probes/issue-340/`; imports were adjusted
to the new depth. Use that new path for the esbuild input when rerunning.

Read-only provenance commands included `gh issue view 340 --json title,body,url`,
`git rev-parse HEAD`, `git rev-parse squeal--v0.1.683`, `cat /proc/loadavg`,
`getconf _NPROCESSORS_ONLN`, and `git diff squeal--v0.1.683 HEAD -- <source paths>`.
The session launcher was `~/.codex/plugins/data/squeal-hearsay/bin/squeal checks`.

## Findings

**F1. Expected selection, ambiguous advice.** **read in source code**, 0.1.683 compared with 0.1.693. 019 D1 says manual means “never on
its own: only on `squeal run <group>` or, for a test group, `run --all`”.
`queueFullSuite` considers every listed file unless an explicit lane filter is
supplied; no moment exclusion exists. The existing test “runs on `run --all`”
in `test/scheduler/manual-groups.test.ts` covers manual Vitest and node:test
groups. It was read, not run in this investigation. D3 also says explicit
requests bypass moment-triggered load deferral, while group limits remain.

**F2. The hint is broader than the paths that prompted it.** **verified by
experiment**, 0.1.693 source. `stepText` adds a full-suite alternative above
three paths. For 13 never-run paths and 116 total not-current files it printed:
“`squeal retry <test file>...` runs each once, `squeal run --all --wait` runs all
116 test files not current here”. `groupTierText` simultaneously reproduced
“browser: 103 test files; 103 pending, waiting for `squeal run browser`. Squeal
runs them only on request”. These messages do not explicitly connect the manual
group to `--all`. **inferred**, same version: that omission can explain the
reporter's expectation without establishing a scheduler policy violation.
The reporter's exact historical rendering was not captured by this probe.

**F3. Failure lifetime is project-based and deliberately durable.** **read in
source code**, 0.1.683 and 0.1.693: `SetupFailures.restore` takes failed setup
states left by a previous daemon. `pass` clears only projects in the started
set. `recordSetups` derives that set from started projects/completed files,
excluding startup-failed projects. `sink.setupOutcome` records a current known
state at its observed revision, without a result key. **verified by experiment**,
0.1.693: a unit-project start emitted no recovery; restoring the e2e failed
state and then starting e2e emitted one pass outcome. This tests the restore
seam, not disk persistence or thirteen actual revisions. C5 explicitly
requires a later run of that project to get past global setup. Unit passes and
new commits alone are not evidence that e2e setup recovered. A single browser
file clearing the incident is consistent with that contract.

**F4. Current verdict scoping supplies a useful counterexample.** **verified by
experiment**, 0.1.693 source: `readVerdict` given a synthetic e2e setup failure
observed at 59 and header revision 72 counts it for an e2e file or all files,
but not a unit-project file. **read in source code**, both versions: its filter
uses selected runner projects, not groups. Two groups within one runner project
therefore share setup-failure scope. The probe does not establish the reporter's
project/group mapping, and does not execute `prepr` or assert a gate exit code.
A whole-worktree failure check and a truly project-scoped unit check are
materially different here.

## Remaining questions and scope

Obtain the exact `prepr` script/command, Squeal checks configuration and runner
project mapping, plus a status JSON containing the setup check, its validity,
observed revision and selected files. Establish whether the failing gate asked
for all worktree failures, selected the e2e project, or selected only a distinct
unit project. Also establish whether any e2e run had already got past setup
before the named browser run. Only the last two cases could substantiate the
reported scoping/staleness defect beyond the current component evidence.

Owner: 011 C4/C5/C6/C15; related policy: 019 D1/D3/D6. Existing row 001-397 covers
retrying a failed global setup; it does not decide the meaning of `--all` or
prove this incident a duplicate. This research authorizes no change to that row
or any held policy.

Sources: [issue #340](https://github.com/hearsay-tools/squeal/issues/340);
[011 specification](../spec.md) and [status](../status.md);
[019 specification](../../019-run-triggers/spec.md) and
[status](../../019-run-triggers/status.md); source paths above, all relative to
`src/core/` except explicitly named `cli/` (`src/cli/`) and `test/` paths.
