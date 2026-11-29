# Issue 330: disk refusal retry and recovery

Recommend a bounded remote recovery and observability decision under Spec 026; preserve `whenLost: "not-run"`. The refusal itself follows D8/D11. The verified problem is that reconnect attempts can retain an old disk refusal indefinitely within an incarnation, while status offers neither its cached nature nor a usable recheck deadline. Changing the local fallback policy is a separate human decision.

Examined 2026-11-29: Squeal **0.1.670**, source commit `92e291424fd58fd6ce45152c741c15d7e29ae422`. `git diff squeal--v0.1.670 HEAD -- src/core/runner-host/remote` was empty. The issue calls its version current but says it was not recorded at the time; the incident's exact runtime is unverified. Read Spec 026 D8, D11, D12, D14–D17 and its amendment log, including the 2026-11-27 human decision that explicit runs and waits do not bypass `not-run` after remote drift.

**Reproduction verdict: partial, deterministic mechanism reproduction.** No real Agent37 instance, affected worktree, CLI wait/proof, 65-minute wall-clock delay, or actual disk load was reproduced. The cheap injected probe completed in 0.89 s. Initial host load supplied in the brief was 0.49/16 CPUs; measured before the probe was **2.35/16**, so the requested load skip did not apply. No heavy work, remote provisioning, product edit, policy override or full-suite run occurred.

| Question | Answer and evidence, all at 0.1.670 |
| --- | --- |
| Does `not-run` permit an idle-host fallback? | **Read in source code:** no. Remote planning rejects instead of opening the local runner (D8.3/D14.7, `lane-planning.ts:61`). **Verified by experiment:** zero local planning calls during refusal. |
| Does a refused lane retry? | **Read in source code:** a later planning/run demand calls `reach`; backoff is 30, 60, 120, 300, then 600 seconds repeatedly. There is no retry timer in the lane. **Verified by experiment:** a request at 29,999 ms made no second connection; one at 30,000 ms did. |
| Does that retry remeasure the disk or acquire another machine? | **Verified by experiment:** not in the same incarnation. Initial acquire plus one replacement made two disk probes. Ten connection attempts across 65 simulated minutes retained those two probes and the 24 ms refusal after the injected disk changed to 0.5 ms. |
| What permits a fresh measurement? | **Read in source code:** loss, sleep/wake or another acquired incarnation. Refusal does not invoke the loss callback. **Verified by experiment:** explicit sleep followed by reach produced probe three and accepted 0.5 ms. This does not guarantee a different machine. |
| Why was discovery missing until a named wait? | **Read in source code:** remote `testFiles()` throws while refused under `not-run`; snapshots do not wake dormant planning, while a relevant named wait does. **Inferred:** these rules fit the report, but the incident's discovery sequence was not reproduced. |
| Does status give a recheck time or force-new-machine command? | **Read in source code:** no retry timestamp in `LaneReport`/summary; CLI outage recovery says to check status and wait once ready. `remote` exposes list, sleep and prune, no force-new-machine command. |

## Mechanism and boundary

**Read in source code, 0.1.670.** `machine-share.ts:543–615` stores the disk verdict, including a refusal, against an incarnation. Each acquire/wake advances that incarnation (`reachOnce`, lines 461–485). A fresh sleep-capable machine can be replaced once: the first rejection releases it and `daemon-lane.ts:490` retries `start()` after `FreshMachine`. If the replacement is slow too, `replaced` remains true for the lifetime of the share. A failed removal also keeps and refuses the original machine. Existing tests deliberately assert this behavior (`machine-share.test.ts`, “holds until a loss or a sleep ends the incarnation”).

**Read in source code, 0.1.670.** `lane.ts:429–440` records `retryAt` for a refusal but only invokes `lost()` when the failure is *not* a refusal. A demand after the backoff reconnects (`lane.ts:567`); the shared machine is still awake and its cached refusal still applies. `reachOnce` updates its last-activity clock, and planning calls also mark activity. `idleCheck` sleeps only after the configured idle period with no busy lane. Repeated planning can therefore defer the sleep that would allow a new measurement. There is no fixed maximum wall-clock time until disk health is rechecked.

**Verified by experiment, 0.1.670.** The probe imports those production owners and supplies only command hooks, a clock and disk readings. It reproduces cached refusal through repeated demands, with zero loss callbacks and zero local planning. Its fake clock does not drive real timeout callbacks. It consequently does **not** prove how the 10-minute idle timer raced with demand in the incident; that remains inferred from source.

**Read in source code, 0.1.670.** Manual `squeal remote sleep` requests sleep through the daemon, refusing while busy. After success, a relevant `squeal status --wait 60000 <file>` or run can reach the remote again. This is a supported recheck path, not a guarantee of a fresh cloud instance: D15.3 prefers an eligible machine already associated with this worktree, and D15.5 explicitly allows reclaiming the same one. `remote prune` is a lifecycle cleanup command, not disk-health rotation. Default idle sleep is now 5 minutes; the reported 10-minute line might reflect an explicit setting or incident version, neither captured.

**Read in source code, 0.1.670.** `summary.ts:30–54` has no retry field. `remote-outage-text.ts:183–203` renders outage time and policy, then advises checking status until ready. A connection backoff deadline is not a disk remeasurement deadline, so printing only that deadline would be misleading. D17's idle-release message describes a released lease, not readiness or a test verdict. D14 distinguishes dormancy from a once-woken daemon; an unlisted refused daemon is not necessarily still dormant.

## Recommendation and open questions

**Inferred from the evidence, 0.1.670.** Keep #330 open for a human-approved scope that makes disk refusal recovery bounded and understandable. The decision is whether and when a cached unhealthy incarnation should be remeasured or replaced, what budget limits replacements, and how status should name the actual next action and supported manual recovery. Do not silently reinterpret `not-run` or enable local execution. An observability-only change must distinguish a demand-eligible reconnect from a scheduled health recheck.

The issue is related to released rows 026-30/026-31 (transient reconnect and outage messages), but a cached health rejection is different from a dropped channel. Coordinator duplicate search found no existing exact row; #329 shares the named test but concerns proof inventory, not this mechanism. Existing holds and proposed work remain unchanged.

Not determined: original machine IDs, actual remote configuration, runtime version, whether initial replacement or its deletion failed, request cadence, disk health after 03:07Z, and why the particular later named wait succeeded. None is established by the issue text. A live reproduction is unnecessary for the demonstrated cache behavior; full incident attribution would require those logs.

## Commands and sources

Exact investigation/probe commands (launcher home abbreviated as `~`):

```sh
gh issue view 330 --repo hearsay-tools/squeal --json title,body,comments
git rev-parse HEAD
git diff squeal--v0.1.670 HEAD -- src/core/runner-host/remote
cat /proc/loadavg
getconf _NPROCESSORS_ONLN
~/.codex/plugins/data/squeal-hearsay/bin/squeal checks
pnpm exec tsx docs/specifications/026-tiered-and-cloud-execution/research/probes/issue-330/probe.mjs
```

`squeal checks` exited 0: default edit-triggered tests, zero files listed in this dormant worktree; it excludes E2E, typecheck and build. No test suite was run or claimed passing. The direct throwaway research probe is a task-required seam experiment, not a replacement for affected-test verification of product edits.

- [Issue #330](https://github.com/hearsay-tools/squeal/issues/330): reported symptoms, not independent incident verification.
- [Spec 026](../spec.md), D8/D11/D12/D14–D17; [status amendments](../status.md).
- [Probe, command and limitations](probes/issue-330/README.md); [compact observed output](probes/issue-330/result.json).
- [Machine sharing](../../../../src/core/runner-host/remote/machine-share.ts), especially `reachOnce`, `idleCheck`, `checkDisk`, `replace`, `lost`.
- [Lane](../../../../src/core/runner-host/remote/lane.ts), `BACKOFF_MS`, `down`, `reach`, `report`, `sleep`; [planning](../../../../src/core/runner-host/remote/lane-planning.ts).
- [Daemon lane](../../../../src/core/runner-host/remote/daemon-lane.ts), `start`/`FreshMachine`, `summarize`; [summary shape](../../../../src/core/runner-host/remote/summary.ts).
- [Outage rendering](../../../../src/cli/remote-outage-text.ts), `outageText`/`recoveryText`; [remote CLI](../../../../src/cli/remote.ts).
- [Existing machine-share tests](../../../../test/runner-host/remote/machine-share.test.ts), disk refusal and incarnation cases. Read, not rerun.
