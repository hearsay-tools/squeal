# Issue 351: idle named wait after remote recovery

Recommend bounded diagnosis of the successor daemon's retry/recovery acknowledgement before changing named-wait scheduling policy.

## Verdict and examined environment

**The live incident was not reproduced**, because reproducing the host restart, daemon handover and Agent37 acquisition would disturb the live remote or require a separate remote environment. The bounded investigation used an isolated in-memory source probe instead. It verifies a condition capable of holding a wait until its deadline; it does not prove that condition caused the incident.

Examined 2026-12-02: Squeal **0.1.741**, commit `c9e5cf6f90582d157cc5a92e453ccc60064656b6`. Issue [#351](https://github.com/hearsay-tools/squeal/issues/351) reports **0.1.739**, after a 0.1.738 handover. Host: 16 online CPUs, load1 **0.96** before investigation and **2.51** before the final probe; below the skip threshold. Shell Node was v26.13.0; the successful probe used v22.19.0. No install, daemon restart, remote operation, product edit or full suite was performed by this research task.

| Question | Answer and evidence |
| --- | --- |
| Does an unknown file alone force the timeout? | **No, read in source code, 0.1.741.** A ready named selection with no pending files and no unlisted work normally settles; a separate held request can override it. |
| Can an old outage request hold an otherwise settled selection? | **Yes, verified by experiment, 0.1.741.** With the fixture's pending request and no acknowledgement since this wait, the decision is `go on`, then `timeout` at the deadline. After acknowledgement it is `settled`. |
| Does the awake summary clear that hold? | **No, verified by experiment, 0.1.741.** The fixture writes an awake summary, but the hold still follows the file's stored outage and retry acknowledgement. |
| Why did the real successor daemon fail to recover? | **Not determined.** The issue includes neither its retry records nor its sync/readiness state or recovery trace. No live handover was attempted. |
| Is automatic requeue entirely new policy? | **No, read in source code/spec, 0.1.741.** C15 already permits a directly named test file's one no-result run and joining a pending outage request; source-path selections remain lookup-only. Broader requeue needs an explicit decision. |

## Findings

1. **Read in source code, 0.1.741:** `src/cli/wait/named.ts` (`decidedOutcome`, `namedPoll`) separates readiness from outcome. Once ready, zero pending selected files normally yields `settled`, even with unknown files. A sync that never becomes ready, a lapsed daemon, a pending listing, lint work or a held request can keep the wait open. Zero running and queued in the snapshot does not distinguish these conditions. The issue's paths are redacted, so their exact selection and whether each named a test file directly cannot be checked.

2. **Verified by experiment, 0.1.741:** [probe](probes/issue-351/probe.mjs), [output](probes/issue-351/result.json). Actual `WaitAsks.toAsk` selects the fixture's pending outage request; `holding` returns one while `outageTriedAt` predates the wait, `heldOutcome('settled', ...)` becomes null, and the actual status table returns `go on` then `timeout`. Giving the request a current `outageTriedAt` yields zero holds and `settled`, without inventing a passing result. This is a synthetic decision proof, not an elapsed-time or remote experiment.

3. **Read in source code, 0.1.741:** `src/cli/status-wait-ask.ts` joins a pending request only when its file has an outage reason. An ended request, or its retained asked-key fact, prevents asking the same key again. `src/core/scheduler/outage-recovery.ts` retries planning for blocked files on recovery or a matching retry request, requeues matching unknown files, takes pending requests, and marks attempts that remain blocked. `src/core/not-run.ts:healsOnRecovery` accepts the incident's `not-planned/unreachable` reason. The issue is therefore not explained merely by that reason being ineligible for recovery.

4. **Read in source code, 0.1.741:** `test/cli/remote-lost-asked.test.ts` already describes a fixture with no daemon acknowledgement timing out and an acknowledged retry settling. Its healthy-summary case expects the old outage to remain visible with a retry command. These tests were read, **not run**. Comparing `squeal--v0.1.739` to HEAD shows no changes in `status-wait-ask.ts`, `wait/named.ts`, `scheduler/outage-recovery.ts` or `not-run.ts`; this does not establish equivalence of the entire runtime.

5. **Inferred from the issue and sources, 0.1.739 report / 0.1.741 source:** capture the stored retry record, its `outageTriedAt`, the selected file keys, named-wait sync state and the scheduler's recovery path at handover. The discriminating question is whether recovery never reached the old request/blocked file, or readiness never allowed the wait to ask. Prompt blocker reporting is useful under either explanation; selecting a fix before this distinction risks bypassing C15's once-per-key limit or changing source-path demand.

## Owning contract and overlap

**Read in official repository specs, 0.1.741:** [011 C6](../spec.md#c6-status) owns honest status and wait outcomes; [011 C15](../spec.md#c15-named-demand) owns direct-file demand, source selection, one-run limits and commands that advance unknown files. [021 D13](../../021-remote-store-and-execution/spec.md#d13-when-the-remote-is-lost-or-hung) keeps unrun files unknown under `whenLost: "not-run"`. [026 D8.3/D14](../../026-tiered-and-cloud-execution/spec.md) cover remote planning and wake behavior; row 026-58/#333 implemented blocked-planning recovery and pending-outage request joining. Preserve these distinctions and avoid local fallback under not-run.

**Inferred, not a duplicate verdict based on reproduction:** proposed [026-76](../../../board/proposed/026-76.md) concerns `not connected`, which the probe confirms does not match `healsOnRecovery`; #351 reports `unreachable`, which does. [#343](https://github.com/hearsay-tools/squeal/issues/343) concerns an ended remote failing to reacquire, while #351 reports an awake remote. [#352](https://github.com/hearsay-tools/squeal/issues/352) overlaps persistent not-run files after wake alongside HTTP 502 and startup symptoms. A common cause remains unproven.

## Exact commands and result limits

```sh
gh issue view 351 --repo hearsay-tools/squeal --json title,body,comments,url
git rev-parse HEAD
node -p 'require("./package.json").version'
cat /proc/loadavg
getconf _NPROCESSORS_ONLN
node --version
git diff squeal--v0.1.739 HEAD -- src/cli/status-wait-ask.ts src/cli/wait/named.ts src/core/scheduler/outage-recovery.ts src/core/not-run.ts
~/.nvm/versions/node/v22.19.0/bin/node --experimental-transform-types docs/specifications/011-core/research/probes/issue-351/probe.mjs > docs/specifications/011-core/research/probes/issue-351/result.json
```

Probe exit **0**, about **0.17 seconds**; output preserved. Initial loader attempts on Node 26 failed: `node --experimental-transform-types` was rejected and `stripTypeScriptTypes(..., {mode: 'transform'})` accepted only `strip`. Node 22's transform ran the unmodified source successfully. No product tests or full suite were run; no claim is made about affected-check results.
