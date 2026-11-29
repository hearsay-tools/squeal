# Issue #331: rerunning a passing file after a routing change

Date: 2026-11-29. Issue: [#331](https://github.com/hearsay-tools/squeal/issues/331).
Examined source: `e3f3d6e3e0be6005d4f7dd0185096d7ad786da18`, package version
`0.1.670`. Installed CLI also reported `0.1.670`.

## Verdict

The named-force limitation is **verified by experiment** on 0.1.670. Reuse of
current results and historical provenance in `why` are **read in source code**
at the revision above and agree with the issue. The original browser run with
an imported CI PASS after an `alwaysLocal` edit is **not reproduced end to end**.
This is an enhancement to the existing contract, not evidence that a newly
executed test ignored `alwaysLocal`.

| Question | Answer and evidence |
| --- | --- |
| Can a named run force a current passing file to execute? | No named `--force` form is accepted in 0.1.670 (**verified by experiment**). The scheduler excludes current files (**read in source code**). |
| Does `why` explain the current policy's next route? | Its origin and remote fields describe stored results and their runs, not a prospective decision (**read in source code**, 0.1.670). |
| Does `alwaysLocal` affect routing? | The route splitter reads the policy and keeps matching files local, including when the remote has `.git` (**read in source code**, 0.1.670). This does not itself enqueue a current file. |
| Was the exact imported-CI incident reproduced? | Not determined by a live run: this checkout has no installed dependencies or discovered tests, and lacks the reporting project's browser group, imported result and remote environment. Provisioning an isolated reproduction would exceed this lightweight triage probe. |

## Commands and observed output

All commands below ran in the triage worktree. `~` denotes the home directory;
the launcher was invoked at that absolute location. No test suite or remote
machine was started. The session's Squeal skill was read before interpreting
results.

Initial host check (**verified by experiment**):

```text
$ cat /proc/loadavg
11.74 5.90 3.01 10/1181 2691709
$ getconf _NPROCESSORS_ONLN
16
$ git rev-parse HEAD
e3f3d6e3e0be6005d4f7dd0185096d7ad786da18
```

The one-minute load was below CPU count, so lightweight probes were allowed.
Immediately before the CLI probe it was `13.11 6.67 3.34 13/1204 2699972`.

Installed CLI probe (**verified by experiment**, 0.1.670):

```text
$ ~/.codex/plugins/data/squeal-hearsay/bin/squeal --version
0.1.670
$ ~/.codex/plugins/data/squeal-hearsay/bin/squeal run browser packages/web/e2e/smoke.e2e.ts --force
squeal run: unknown argument "--force" with a group
usage: squeal run --all|--fast [--force] [--wait [<ms>]]
       squeal run --slow [--wait <ms>]
       squeal run <group> --base <ref> [--wait [<ms>]] [--json]
       squeal run <group> [<path>...] [--wait [<ms>]]
```

Version command exited 0; named-force command exited 2. The parser rejects the
flag before checking group existence, so this proves usage rejection without
pretending this checkout contains the reporting project's browser group.
The usage also exposes `--fast --force`; that is broader than one named file.

Read-only check discovery (**verified by experiment**, 0.1.670; home path
abbreviated in its output):

```text
$ ~/.codex/plugins/data/squeal-hearsay/bin/squeal checks
squeal.config.json has no checks key; these are the default checks.

tests
  Selects: the test files no other check selects
  Test files now: 0
  Runs: after each edit
  Run it now: `~/.codex/plugins/data/squeal-hearsay/bin/squeal run tests --wait 60000`

Squeal does not cover typecheck, build, the Vitest test files matching "test/e2e/**", which squeal.config.json excludes, or any other test suite: run those yourself.
```

Exit 0. `test -d node_modules` exited 1. No install was performed for this
docs-only triage. Zero discovered files is not a passing suite.

## Source findings

1. **read in official docs**, repository contract at 0.1.670:
   [019 D6](../spec.md) explicitly says, “A selected file that is current does
   not run again; its result counts.” The amendment history in
   [019 status](../status.md), 2026-11-06, records the narrow-run decision.
   Therefore the reported reuse agrees with the approved narrow-run behavior.

2. **read in source code**, 0.1.670:
   `src/cli/run-group.ts:50-74` rejects flags remaining after `--base` and
   `--json` parsing. `src/core/scheduler/narrow-run.ts:218-242` filters selected
   files with `classify(file) !== "current"` before queuing. This applies
   regardless of whether a current result came from this checkout or an import.
   `src/cli/retry.ts:196-215` refuses a file whose known states are all current
   and contain no current failure, with “has no known failure in this worktree.”
   The issue's “retry only failures” is slightly broader than the implementation:
   retry can also request missing results, but cannot force a current PASS.

3. **read in source code**, 0.1.670:
   `src/core/status/format-why.ts:221-240` prints `Origin: Imported ...` from
   `KnownState.origin.importId`. `src/core/status/why.ts:200-208` attaches remote
   information using each result's recorded `provenance.runId`;
   `format-why.ts:282-295` renders that beside the historical run. Neither is
   a call to the live route splitter. The issue's origin line therefore cannot
   establish where a future run would go.

4. **read in source code**, 0.1.670:
   `src/core/runner-host/remote/lane-repository.ts:61-85` partitions files with
   `always(file.path)` among its local conditions. Its matcher at lines 104-114
   reads the current list and recompiles when the list changes.
   [021 D19.3](../../021-remote-store-and-execution/spec.md) owns `alwaysLocal`;
   [026 D8.4](../../026-tiered-and-cloud-execution/spec.md) extends repository-sensitive
   routing. 026 D12 promises machine/lane observability, not a per-file
   prediction with its reason. The local-routing condition is implemented;
   this research did not observe a new local browser execution.

Existing regression tests corroborate the intended boundaries but were **not
run**: `test/cli/run-group.test.ts:180-181` expects named-force rejection;
`test/cli/run-group-narrow.test.ts:203-218` expects “current; none runs again.”
Reading those assertions is source evidence only.

## Recommendation and remaining questions

**inferred**, from the 0.1.670 contract and probes: propose a human decision on
named-file force execution and/or read-only per-file routing explanation. The
first provides execution evidence; the second can explain policy without
test cost. Keep stored result provenance distinct from a future route.
No spec amendment or implementation is authorized by this research.

Before implementation, decide whether forcing is allowed for a whole named
group, explicit test paths only, or source-path selections too; and whether
the route report promises policy eligibility or an actual destination despite
remote availability and fallback. The exact imported-key behavior across the
reporter's configuration change remains unverified. No assertion here proves
that the CI PASS became invalid, or that the next run would use the wrong host.
