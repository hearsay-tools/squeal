# Issue 346: repeated stop during remote-acquire shutdown

Recommend a decision on repeated-stop feedback and its wait bound; retain the Agent37 shutdown cause as unverified.

## Verdict and scope

**Synthetic symptom reproduced; original incident not reproduced.** The released 0.1.704 CLI waited silently for about 60 s when a second stop reached a socket already reporting `stopping`, then returned an actionable timeout with exit 1. It did not hang indefinitely. A later stop after that socket closed succeeded promptly. No real daemon or remote machine was started, stopped or allocated.

| Question | Answer and evidence |
| --- | --- |
| Does a second stop return promptly when the daemon already reports stopping? | **Verified by experiment, 0.1.704:** no, the synthetic stopping socket held it for 60,197 ms. |
| Is that wait unbounded or silent past its bound? | **Verified by experiment, 0.1.704:** no unbounded wait observed; no stdout until 60,188 ms, then exit 1 and `still serves after 60 s`. |
| Does a later stop succeed once the socket disappears? | **Verified by experiment, 0.1.704:** exit 0 in 187 ms, saying no daemon is running. |
| Did Agent37 acquire cancellation cause the original delay? | **Not determined:** no original daemon trace or live acquisition replay; the fixture deliberately holds the socket open. |

The issue report names CLI 0.1.704, plugin 0.1.697 and `Agent37 acquire stopped: the daemon's exit began`. That mixed installation and its original daemon state were not recreated. The session's `squeal checks` reported CLI/Claude Code/Codex 0.1.704 and Antigravity 0.1.697, but the probe invoked the pinned 0.1.704 bundle directly.

## Experiment

**Verified by experiment, 0.1.704, 2026-12-01.** Node v26.13.0; initial load check at 06:57:27 UTC: 1.31 / 0.90 / 0.81 on 16 available CPUs. At probe start, 06:59:29 UTC: 2.14 / 1.36 / 1.00. Both one-minute values were below the CPU count. This was a lightweight socket/CLI probe, with no dependency install, test runner or provider call performed by the researcher.

Source checkout: `9338c97e6b12649679b8083461372afe462fe13c`. Release tag `squeal--v0.1.704`: `199418dea2775b0ba32623ae6d07c24ac3442962`. The relevant source files listed below have no diff between them. The installed CLI SHA-256 equals the CLI stored at that release tag:

```text
6ac4d254fa0b57055dd8f356df61b77105b8c336ed31b3dcd7b3919fd594831f
```

Commands executed (home abbreviated with `$HOME`):

```sh
node -e 'console.log(JSON.stringify({date:new Date().toISOString(),node:process.version,load:require("os").loadavg(),cpus:require("os").availableParallelism()}))'
"$HOME/.codex/plugins/data/squeal-hearsay/bin/squeal" checks
node research/probes/issue-346/stop.mjs "$HOME/.codex/plugins/data/squeal-hearsay/versions/0.1.704/dist/cli/squeal.mjs"
git rev-parse squeal--v0.1.704
git show squeal--v0.1.704:plugins/claude-code/dist/cli/squeal.mjs | sha256sum
```

The probe was subsequently moved into [probes/issue-346/](probes/issue-346/README.md); its README gives the current command. It launches two actual CLI `stop <fixture>` processes. The second starts only after the synthetic server acknowledges the first and changes its phase to `stopping`. Both get the normal 60 s socket bound, with independent 70 s child safety timers that did not fire. The server closes only after both commands return, then the third stop runs.

| Invocation | Exit | Elapsed | First stdout | Output, temporary path and PID normalized |
| --- | --- | --- | --- | --- |
| First, initially ready | 1 | 60,245 ms | 60,235 ms | `Stop requested; the daemon for <fixture> (pid <probe>) still serves after 60 s` |
| Second, already stopping | 1 | 60,197 ms | 60,188 ms | Same timeout line |
| Later, socket closed | 0 | 187 ms | 180 ms | `No daemon running for <fixture>` followed by the normal `stop --until-start` hint |

All three stderr streams were empty. The fixture received 2 stop requests and 2,385 pings; remote calls: 0. This count includes both commands' liveness checks. No full suite or targeted Vitest suite was run or claimed. `squeal checks` listed the default tests check with 0 test files at that moment; the research probe was run directly as the task's isolated experiment.

## What the source establishes

1. **Read in source code, 0.1.704:** `src/cli/stop.ts:46` sets socket/lock/leftover waits to 60/30/10 seconds. `stopCommand` reads the initial ping, sends stop and waits for socket closure without using `ping.phase` to change the wait. `src/cli/stop-waits.ts:15` starts a fresh deadline for every call and polls every 50 ms; it treats any answering phase, including `stopping`, as a socket still present. These are sequential stage bounds, not a 60 s total-command guarantee. A ping in flight can also extend the socket stage beyond its nominal deadline by the request timeout.
2. **Read in source code, 0.1.704:** `src/cli/daemon-access.ts:10` gives each CLI socket request a 2 s timeout. `src/core/daemon/client.ts:87` implements it with a timer and destroys the socket when settled. The initial request is therefore not an evident unbounded wait.
3. **Read in source code, 0.1.704:** `src/core/daemon/socket-requests.ts:234` uses the signal builder for stop. `src/core/daemon/socket-request-builders.ts:226` acknowledges that signal without a stopping-phase refusal. `src/core/daemon/daemon.ts:1723` cancels tiers and schedules shutdown again; `#shutdown` at line 1945 shares its existing exit promise. Repeated acknowledgement is not proof that shutdown completed.
4. **Read in source code, 0.1.704:** shutdown first calls remote `beginExit`, aborts pruning/listing, sets `stopping`, then awaits startup and multiple cleanup steps. It closes the socket only after loop, runner, children, store and other cleanup. Therefore a pending cleanup step can leave a responsive stopping socket for the CLI to poll.
5. **Read in source code, 0.1.704:** `src/core/runner-host/remote/providers/agent37/index.ts:58` defines the reported `AcquireAborted` text. The acquire path deliberately does not abort an in-flight create because its answer supplies the only instance ID available for deletion; it deletes a fresh instance before rejecting when needed. The text establishes cancellation was observed, not which subsequent shutdown step delayed exit. **Inferred:** attributing the original delay to a particular provider or cleanup promise needs a timed shutdown trace.

Owning contracts: [011 C9](../spec.md#c9-daemon-lifecycle) specifies the shutdown order, 60 s socket wait, subsequent lock wait and nonzero timeout; [011 C6](../spec.md#c6-status) covers status. Related [026 D6, D7.3 and D15.6](../../026-tiered-and-cloud-execution/spec.md) cover remote lifecycle/provider ownership and bounded exit eviction. D15.6's 20 s eviction limit is not a bound for the whole daemon shutdown.

## Open evidence and recommendation

**Inferred, from the 0.1.704 experiment and source:** a silent second wait slightly over 60 s can be explained by the existing per-call socket wait. This evidence does not establish an indefinite CLI hang, an Agent37 defect, or a regression caused by the mixed plugin versions. Original daemon phase timestamps, the exact elapsed time and final output of the hanging invocation, daemon/CLI versions, and the cleanup step holding shutdown would decide those claims.

The human decision can cover earlier acknowledgement of an already-stopping daemon and the intended repeated-stop bound while preserving truthful completion and nonzero timeout. Diagnosis of a longer provider shutdown remains separate evidence to obtain within that approved scope. No product, specification, status, board or skill change is made by this research.

Source report: [hearsay-tools/squeal#346](https://github.com/hearsay-tools/squeal/issues/346). Probe: [stop.mjs](probes/issue-346/stop.mjs). No external documentation was needed.
