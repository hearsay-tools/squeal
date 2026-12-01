# Issue 345: remote refusal after the advertised disk recheck

Recommend investigating the narrow-run and status path before calling this a regression of #330; keep `whenLost: "not-run"` unchanged. The production lane and machine-share owners remeasure correctly in an isolated probe. The reported old deadline after a later run remains unexplained.

Examined 2026-12-01: source **0.1.704**, commit `2b34b763bc3607d6cc3cc9f0c36aa033169a445a`, Node `v26.13.0`. The issue reports Claude Code 0.1.704, alongside Codex 0.1.701 and Antigravity 0.1.697; the incident daemon's actual executable was not independently inspected. Read Spec 026 D8/D11/D12/D14/D17, the amendment log, row 026-59, proposed 026-60, issue-330 research and the 0.1.676 re-review.

**Reproduction verdict: original incident not reproduced; isolated recovery mechanism verified.** The original worktree, remote disk and daemon logs were unavailable to this probe. No live Agent37 connection, shared machine reset, browser run, proof run or wall-clock 20-minute wait was attempted. Host one-minute load was **1.66/16 CPUs** initially and **4.99/16** immediately before the probe, below the skip threshold. The probe completed in **1.22 seconds**, with an injected clock and disk readings. No heavy work or actual disk benchmark ran.

## Questions and findings

All evidence below examines 0.1.704 unless another version is explicit.

| Question | Answer and evidence |
| --- | --- |
| Is #330's indefinite disk cache still present? | **Verified by experiment:** not on the exercised lane/share path. Before five minutes no new measurement occurs; at five and ten minutes new measurements occur and the deadline advances. **Read in source code:** `checkDisk` expires refusals after `DISK_RECHECK_MS`; `reach` connects once the lane's same deadline is due. |
| Does unchanged `21 ms/sync` prove no remeasurement? | **Verified by experiment:** no. The same injected 21 ms produces the same refusal text across three measurement rounds, while disk calls rise from 2 to 4 to 5 and deadlines advance from five to ten to fifteen minutes. The first two rounds include one replacement each. |
| Does the old deadline prove the advertised run did nothing? | **Inferred:** it is stronger evidence of a request/status problem than the unchanged rounded reading, but it does not identify which layer failed. A completed new slow measurement on this path produces a later deadline. The report could reflect demand never reaching that lane, another lane's state, or stale rendering. Those alternatives were not reproduced. |
| Does a healthy measurement recover? | **Verified by experiment:** at fifteen simulated minutes a 0.5 ms reading passes `checkDisk`. The probe deliberately stops before creating a remote runner, so it proves disk acceptance, not a test verdict or full recovery. |
| Should a quiet local host override `not-run`? | **Read in source code:** D8.3/D14.7 and the 2026-11-30 #330 amendment preserve unknown results without a local runner. **Verified by experiment:** zero local planning/run calls. **Inferred:** changing this policy is separate from repairing an advertised recheck. |
| Is proposed 026-60 an exact duplicate? | **Read in source code/docs:** it covers narrow selections incorrectly reading empty under an outage and demand postponing idle sleep. The supplied #345 output instead identifies selected files and a failed closure, with an old next-check timestamp. **Inferred:** related request boundary, not a demonstrated exact duplicate. |

## Mechanism and limits

**Read in source code, 0.1.704.** `src/core/runner-host/remote/disk-recheck.ts` sets a five-minute refusal interval and two replacements per rolling hour, at most one per check. `machine-share.ts`, `checkDisk`, reuses a refusal only before its deadline; after a new slow measurement it writes another deadline. `lane.ts`, `down` and `reach`, keep this deadline independent of genuine connection-failure backoff. No independent timer guarantees a probe: demand must reach the lane. The isolated probe uses the production owners, a temporary command provider and private temporary registry, without SSH or remote allocation.

**Read in source code, 0.1.704.** `src/cli/remote-outage-text.ts`, `checkText`, says the disk is measured again at the first run or wait from the deadline. The rendering consumes the reported deadline; it does not itself request a measurement. `src/core/scheduler/narrow-run.ts`, `selectNarrow`, can select a known test directly from the ledger without making an `affected` call for that path. This observation does not establish that the overall request omits remote work; its surrounding request/reconciliation path was not reproduced.

**Read in source code/docs, 0.1.676 history.** [The re-review](../reviews/0.1.676-r2.md) records six consecutive five-minute disk boundaries, independent connection backoff, recovery and no local fallback. It explicitly leaves repeated-demand idle behavior out of scope. [The amendment log](../status.md) records that narrow-run empty selections are also outside row 026-59. These are historical verification records, not tests rerun for this research.

**Inferred, 0.1.704.** The next discriminating evidence is a timestamped connection/disk-probe log and the lane's new `nextCheckAt`, correlated with one narrow run after the displayed deadline. Record the daemon version and identity, selected paths in sanitized form, request acceptance, measurement time, lane and machine identity, and resulting deadline. If no demand reaches the lane, investigate request intake/reconciliation; if it measures but the old deadline remains visible, investigate summary selection/persistence/rendering. A genuine fresh slow measurement is a continued health refusal, not failed recovery. Proposed 026-93's summary-fact work is related observability work, not an established cause here.

Not determined: whether the original disk recovered, whether another measurement also rounded to 21 ms, which daemon/lane supplied the displayed old deadline, whether a replacement was attempted, whether a narrow request reached the refused lane, or whether the incident runs used one runtime throughout. The issue's machine was not claimed, slept or reset to answer these questions.

## Commands and actual results

Home paths are abbreviated as `~`. Investigation commands:

```sh
gh issue view 345 --repo hearsay-tools/squeal --json title,body
git rev-parse HEAD
rg -n '"version"' package.json
cat /proc/loadavg
getconf _NPROCESSORS_ONLN
node --version
~/.codex/plugins/data/squeal-hearsay/bin/squeal checks
pnpm exec tsx docs/specifications/026-tiered-and-cloud-execution/research/probes/issue-345/probe.mjs > docs/specifications/026-tiered-and-cloud-execution/research/probes/issue-345/result.json
```

All exited 0. The issue command returned the reported incident, not independent verification. `git`, package and Node outputs are recorded above. Load/CPU outputs were `1.66 1.10 1.05` and `16`, then `4.99 2.11 1.40` and `16`. `squeal checks` reported default edit-triggered tests, **0 files listed**, and excluded E2E/typecheck/build. The probe's assertions passed; [result.json](probes/issue-345/result.json) preserves its compact output. No test suite was run or claimed passing. Dependencies were already available when the coordinator's concurrent check completed; this researcher installed none.

## Sources

- [Issue #345](https://github.com/hearsay-tools/squeal/issues/345): reported timestamps and output; exact incident unverified.
- [Spec 026](../spec.md), D8/D11/D12/D14/D17; [status amendments](../status.md).
- [Issue 330 findings](issue-330.md); [0.1.676 re-review](../reviews/0.1.676-r2.md).
- [Proposed 026-60](../../../board/proposed/026-60.md).
- Production modules: `src/core/runner-host/remote/{disk-recheck,machine-share,lane}.ts`, `src/core/scheduler/narrow-run.ts`, `src/cli/remote-outage-text.ts` at the examined commit.
- [Throwaway probe and boundaries](probes/issue-345/README.md).
