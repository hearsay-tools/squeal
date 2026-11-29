# Issue 330 probe (throwaway)

Run from the repository root:

```sh
cat /proc/loadavg
getconf _NPROCESSORS_ONLN
pnpm exec tsx docs/specifications/026-tiered-and-cloud-execution/research/probes/issue-330/probe.mjs
```

Skip when the one-minute load exceeds the CPU count. No dependency install is needed.
This calls production `shareMachine` and `withRemoteLane`, with a local command-provider
stub and injected disk measurements. It makes no SSH connection, provisions nothing,
starts no runner host and runs no test suite. The temporary hooks and registry stay
under this directory and are removed in `finally`. No `node_modules` belongs here.

The injected clock advances 65 minutes without waiting. Real idle timers do **not**
advance with it: this proves refusal caching and demand-triggered backoff, not the
real-time race between demand and idle release. A final explicit sleep and reach
checks that a new incarnation permits another disk measurement. It does not prove
that a different provider instance is selected, nor that test discovery succeeds.

Observed 2026-11-29 on 0.1.670, exit 0 in 0.89 s. One-minute load 2.35, CPUs 16.
See [result.json](result.json) for the compact observed result and
[../../issue-330.md](../../issue-330.md) for conclusions and source references.
