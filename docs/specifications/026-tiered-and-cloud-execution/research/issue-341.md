# Issue #341: remote-loss recovery and daemon responsiveness

2026-11-30. Recommendation: investigate the recovery's scheduler lock and heartbeat separately, with a bounded remote-loss regression before choosing a fix. The reported three-minute stall is **not reproduced** here. Source inspection confirms that recovery can await runner planning under the scheduler lock, but does not establish why this incident also lost its heartbeat or needed a restart.

## Questions and verdicts

| Question | Answer and evidence |
| --- | --- |
| Can VM-loss recovery hold the scheduler for more than three minutes? | **Inferred**, 0.1.683 and 0.1.693: plausible. Recovery awaits planning under the scheduler mutex; planning has per-call bounds, not a short deadline for the entire recovery. No elapsed-time reproduction was run. |
| Does that prove the daemon's event loop or heartbeat is wedged? | **Read in source code**, 0.1.683 and 0.1.693: no. The heartbeat runs on its own interval and writes through the store retry path, outside the scheduler mutex. The diagnostic combines two observations; it does not identify their common cause. |
| Does restart reliably clear this failure? | **Inferred from the issue report**, 0.1.683 / plugin 0.1.675: the reporter says it did once. No independent recreation or restart was performed. |
| Is this already fixed in current source? | Not determined. The relevant intake locking, heartbeat and runner-call bound are unchanged between the examined release and current source. Current recovery uses typed not-run reasons and a runner-wake rule, neither of which proves this symptom gone. |

## Reported incident, not experimental evidence

[Issue #341](https://github.com/hearsay-tools/squeal/issues/341), created 2026-11-30 at 22:02:48 UTC, reports Squeal **0.1.683**, Antigravity plugin **0.1.675**, revisions **70–75** in `hearsay-tools/squawk`. A remote Agent37 VM ended during a run. The report quotes:

> no heartbeat for 31 s; waits for the scheduler, which has been taking a remote's recovery for 3 min 1 s

CLI calls reportedly stalled until `squeal stop && squeal start`. Afterward, status named one closure failure and thirteen environment failures caused by an unreachable remote whose host ended, under `whenLost "not-run"`. The issue contains no JSON snapshot during the stall and no attached daemon trace. These facts are the reporter's observations; they were not observed in this research.

## Source findings

Examined source: release tag `squeal--v0.1.683`, commit `5739511248a25de17e5007be75cb3ef08c397414`, and current **0.1.693**, commit `ec9446acaafd1e8536003f24fcd9b09f51ec6d30`.

1. **Read in source code**, both versions: `src/core/scheduler/outage-recovery.ts`, `outageRecoveryRequest`, supplies the operation name `taking a remote's recovery`. It retries planning for outage-blocked files and requeues matching unknown files. `src/core/daemon/daemon.ts`, `onRecovered`, submits that recovery when the remote lane reports recovery; the lane's `compareFirst` in `src/core/runner-host/remote/lane.ts` reports recovery after becoming ready. The label is recovery/replanning work, not evidence that VM teardown itself is stuck.

2. **Read in source code**, both versions: `src/core/scheduler/request-intake.ts`, `#perTry`, awaits the recovery's pending runner work and keying inside `afterRunnerWork`. `src/core/scheduler/runner-work.ts`, `afterTier`, executes that task with `host.lock.run`. `src/core/scheduler/mutex.ts`, `run`, releases its place only when the task settles. A waiting asynchronous planning call therefore holds up later tasks using that mutex without necessarily stopping the JavaScript event loop.

3. **Read in source code**, both versions: `src/core/scheduler/revision.ts`, `fetchRunnerRetry`, asks for environment, test listing and then closures in sequence. `src/core/scheduler/runner-work-bound.ts` supplies a fresh deadline per call: `runner.timeoutMs + 6,000 + 60,000` milliseconds, or **666,000 ms** when `runner.timeoutMs` is null, unless `runnerPartMs` overrides it. Once one call exceeds its bound, later calls of that runner part fail immediately; calls that each answer before their bound can accumulate. This is existing timeout protection, but it does not promise that the whole recovery ends within seconds. The issue's actual timeout policy is unknown.

4. **Read in source code**, both versions: `src/core/daemon/lifecycle.ts`, `heartbeat` and `beat`, records the heartbeat through the store retry mechanism; `setInterval` starts it independently. `src/cli/group-pending.ts`, `holderText`, joins heartbeat silence with the scheduler holder's operation and elapsed time. A scheduler lock wait alone does not explain the missing heartbeat. Synchronous work, delayed store writes, or another cause must be distinguished with evidence from a recreation; none is established here.

5. **Read in source code**, current version: `src/core/runner-host/remote/lane-planning.ts`, `plan`, waits for a host and forwards planning calls. An ended host transitions to the loss path, and `whenLost: "not-run"` throws a not-planned reason instead of starting local execution. This matches the class of post-restart output in the report, but does not locate the earlier stall.

## Reproduction feasibility and commands

**Not reproduced, because** this task has neither the original VM/worktree runtime state nor the trace/configuration that would identify the stalled step. Recreating the complete incident would require a separately provisioned remote, a representative project and policy, a mid-run loss trigger, and observations of both the scheduler and heartbeat. A synthetic mutex-only wait would prove ordinary serialization, not VM-loss recovery or heartbeat starvation, so it was not presented as an incident reproduction. No shared VM was terminated and no shared daemon was restarted. No probe, test suite or benchmark was run.

The host gate passed: the parent initially observed one-minute load **11.13 / 16 CPUs**; this researcher observed **9.57 / 16 CPUs**. Heavy or isolated experiments would use boat.dev, following the shared boat.dev note; none was started. Dependencies were absent at the initial feasibility check. The parent subsequently installed them while checking the board; their absence is not a remaining blocker or the reason for the final verdict.

Commands run, from the repository root:

```sh
gh issue view 341 --repo hearsay-tools/squeal --json title,body,comments,url,createdAt
git rev-parse HEAD
node -p 'require("./package.json").version'
git rev-parse squeal--v0.1.683^{}
cat /proc/loadavg
getconf _NPROCESSORS_ONLN
test -d node_modules && echo dependencies-present
git show squeal--v0.1.683:src/core/scheduler/outage-recovery.ts
git show squeal--v0.1.683:src/core/scheduler/runner-work-bound.ts
git diff squeal--v0.1.683 HEAD -- src/core/scheduler/request-intake.ts src/core/scheduler/runner-work-bound.ts src/core/scheduler/revision.ts src/core/daemon/lifecycle.ts
```

The version commands returned the versions and commits above. The load command returned `9.57 9.87 10.63`; CPU count was `16`. The dependency-directory check returned exit 1 at that point. The comparison showed typed not-run reason changes in `revision.ts` and no changes in the other three named files. Additional `rg`, `cat` and `sed` reads inspected the functions cited above. The session-pinned Squeal skill was read before considering tests; this documentation-only research makes no test-pass claim.

## Spec impact and remaining evidence

Owning sections: **026 D8.3** (remote planning and loss policy), **026 D12** (remote status and operations). Related: **021 D13** (every message has a deadline; loss stays unknown), **011 C4** (scheduler and runner-call bounds), **011 C6** (honest status), **011 C9** (heartbeat and lifecycle). **026 D10** describes environment key space; the report supplies no evidence of an environment-key defect.

Before implementation, a bounded isolated case should lose its remote during planning or a run, record the recovery's exact awaited step and policy, check heartbeat progress and CLI responsiveness throughout, and show that the files end unknown under `not-run` without a daemon restart. A short aggregate recovery deadline may be appropriate, but selecting that deadline or changing locking is a design decision beyond this triage. The unresolved distinction is a long but bounded scheduler operation versus an event-loop or store-write stall that also prevents heartbeat progress.
