# Issue #329: proof calls a missing commit inventory row unlisted

Date: 2026-11-29. Recommendation: keep a separate proposed Spec 023 diagnosis row; distinguish an unavailable commit inventory from a completed listing that excludes the file. The original incident is **not reproduced end to end**. One deterministic source-seam probe reproduces the final classification when setup reports ready but the named row is temporarily absent.

## Correction, 2026-11-30

The cause below is not the production cause. The root-cause session f9850cc2 read the source at `5f50f50d0d` (0.1.673) and found that the commit daemon's listing never starts. All of it is **read in source code**; none of it is reproduced end to end yet. Row 023-94's first test is that reproduction.

1. Since 0.1.670 (row 026-44, `c24a5b075b`) an `agent37` remote lane with no `start` field starts `on-demand` (`src/core/runner-host/remote/settings.ts`). With `runners: "all"` the remote is dormant, and a dormant remote shuts every runner's listing and keying calls (`src/core/scheduler/runner-gate.ts`).
2. The scheduler's start then takes `deferredStart` (`src/core/scheduler/scheduler.ts`, `#start`). A wake needs a test-relevant dirty path, a queued retry, a stored failure owed at start, or an explicit request. A commit worktree is a clean checkout with no watcher (`NO_WATCH`, `src/core/daemon/commit-mode.ts`), so none occurs.
3. `CommitStart` still sets setup `ready`: it checks only that a scheduler exists (`src/core/daemon/commit-start.ts`).
4. Proof reads the commit daemon's rows once, gets none, and classifies each named file `no runner lists it at <HEAD>`. It asks the daemon to run only files that already have a row, so nothing wakes the remote.

This fits the reports: the first is on 0.1.670, a day after the dormant start landed, and it repeats at every HEAD. Each workaround that worked skips the commit daemon: `--env NAME=value` (which the reporter's regression-proof wrapper passes) and `--repeat N` make proof use temporary checkouts. `squeal stop --at` restarts a daemon that starts dormant again.

The gap this file found, one inventory read after setup `ready`, exists in the code. It did not produce the reports: there was no listing for a second read to find. Evidence 5's inference, that the wrapper's success "could involve changed arguments", is now explained by the wrapper's `--env`.

Two more findings from the same path, read in source only: `status --at --run` selects from the same rows and queues nothing; a policy with no test group at `edit` or `pause` (spec 026 D1) takes the same deferred start with no remote at all.

## Questions and verdict

| Question | Answer and evidence |
| --- | --- |
| Can proof say “no runner lists it” while its inventory is temporarily unavailable? | **Verified by experiment**, source version 0.1.670: with an injected ready setup and empty initial inventory, the real `withGreenDaemon` function returns that reason after one inventory read. A row made available during its callback is not read again. |
| Does proof already wait for commit setup? | **Read in source code**, 0.1.670: yes. `readyTree` polls setup every 250 ms until ready, failed, changed or deadline. The demonstrated gap is after ready. |
| Does this prove the reporter's after-commit failure or explain the break-commit workaround? | **Not determined**: no real Squawk checkout, daemon, runner listing or wrapper was exercised. The report alone does not establish which prerequisite failed. |
| Is an unkeyed file automatically mistaken for unlisted? | **Read in source code**, 0.1.670: no. A present row with a null key gets a separate “could not key it” reason; a closure missing for its key also gets its own reason. |

## Evidence

1. **Read in official docs**, issue [#329](https://github.com/hearsay-tools/squeal/issues/329) and its [follow-up](https://github.com/hearsay-tools/squeal/issues/329#issuecomment-7250845694), reporting Squeal 0.1.670. The reporter's existing Vitest `web` test was known to the working-tree daemon, yet two proof calls at HEAD returned `not comparable (no runner lists it ...)`, zero runs, in 3.6 s and 0.2 s of a 600 s budget. A regression-proof wrapper using a fresh break commit then returned `proven 1/1`. The follow-up reports four consecutive HEADs over roughly 90 minutes, so this is not evidence for only a short post-commit delay. These are reported observations, not independently verified logs.

2. **Read in source code**, package 0.1.670 at `93054761e46bf8c7d9fdde559d9f05c33250bf57`. `src/cli/proof-green.ts:123` waits for setup, then line 136 reads `daemonKeyed` once. Its callback runs against that snapshot. Lines 175–180 later classify a requested path absent from that snapshot as `no runner lists it at <HEAD>`. No second inventory read or inventory-specific wait occurs. `src/cli/proof.ts:177` returns with no case/red side when no file has a key, explaining the report's “case not decided,” “Red: none,” and zero runs under this prerequisite. This source path can explain the output shape; it does not identify the production prerequisite's cause.

3. **Read in source code**, same revision. `src/cli/proof-green.ts:245` onward reads `commitRead(tree, [], by)` and accepts setup `ready`; it already waits while setup is `install` or `starting`. `src/core/daemon/commit-start.ts:198` onward sets ready after its run callback when a scheduler exists. A production diagnosis must check the actual setup, inventory and publication state before deciding that another generic setup wait fixes it. `src/cli/proof-green-rows.ts:25` reads the named rows from `testFileKeys`; lines 35–40 retain rows whose key or closure is unavailable and give a specific reason. The “102 unknown” and “8 not determined” figures from the issue therefore do not by themselves prove missing inventory.

4. **Verified by experiment**, same source revision, Node v26.13.0. The throwaway [probe](probes/issue-329/probe.mjs) evaluates the real `proof-green.ts` control flow after TypeScript stripping, with explicit fake daemon/store/keying boundaries. Setup reports ready; its first listing is empty; the row becomes available in the callback. Proof nevertheless returns the final absence classification without reading again. This is an injected boundary condition, not a real commit, daemon race or runner reproduction. No install, build, suite or background daemon was started by the probe.

5. **Read in source code**, same revision. `src/cli/proof.ts:64` chooses the green daemon based on conditions and repeat count, not on how old `--base` is. Both ordinary calls should enter this same green path absent other argument/environment differences. **Inferred:** the wrapper's success could involve changed state, arguments or environment; its fresh base alone has not been established as the cause. Do not advertise the wrapper as a proven fix from this research.

## Commands and actual results

Read-only inputs:

```sh
gh issue view 329 --repo hearsay-tools/squeal --json title,body,comments,url,createdAt
git rev-parse HEAD
node --version
cat /proc/loadavg
getconf _NPROCESSORS_ONLN
~/.codex/plugins/data/squeal-hearsay/bin/squeal checks
```

HEAD: `93054761e46bf8c7d9fdde559d9f05c33250bf57`; package and issue version: `0.1.670`; Node: `v26.13.0`; CPUs: `16`. Initial researcher load: `0.27 0.47 0.35`. `squeal checks` exited 0: default tests after edits, 0 files currently listed in this dormant research session; typecheck, build and excluded e2e are not covered. This is not a validation pass.

The sole probe command:

```sh
cat /proc/loadavg
node --disable-warning=ExperimentalWarning docs/specifications/023-results-at-commit/research/probes/issue-329/probe.mjs
```

Load immediately before the run: `0.47 0.50 0.38`, below 16 CPUs. Exit 0; output:

```json
{
  "source": "src/cli/proof-green.ts",
  "setupReads": 1,
  "listingReads": 1,
  "listingAvailableAtReturn": true,
  "reason": "no runner lists it at 123456789",
  "runs": 0,
  "moreThan59SecondsBudgetLeft": true,
  "scope": "Injected ready setup plus temporarily absent inventory; original incident not reproduced"
}
```

## Scope and next evidence

**Read in official docs:** Spec 023 D5.1 requires green from the committed clean environment; D7.6 puts it on the commit daemon. Spec 011 C4 says runner-call failure is unknown, not a skipped file; C6 says an incomplete listing must be reported as such. Reading the working-tree daemon's successful result cannot substitute for the committed side. `023/status.md`'s D7 amendment history retains this separation.

**Inferred recommendation:** diagnosis should capture the commit daemon's setup and named row at the first rejection, whether its runner completed listing, and the wrapper's exact arguments/environment. That decides between incomplete listing, failed discovery, stale inventory, or another read failure. A repair should reserve final “no runner lists it” for completed discovery evidence, preserving unknown/pending within the one deadline. The source-seam result supports that investigation but does not prove which repair the original failure needs.

Limitations: no real Vitest run; no original Squawk files or script inspected; no daemon restart trial; no broad tests or build; no timing measurement beyond the probe's unused-budget assertion. Heavy/isolated installs were avoided, following the boat.dev instruction. Product, spec, status and board files were not edited by this researcher.
