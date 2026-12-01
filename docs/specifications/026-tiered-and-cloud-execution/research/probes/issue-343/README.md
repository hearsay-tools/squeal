# Issue 343 probe

Throwaway, dependency-free source-level probe, not an application test or live reproduction.

Run from the repository root with Node 26:

```sh
node --disable-warning=ExperimentalWarning docs/specifications/026-tiered-and-cloud-execution/research/probes/issue-343/reach.mjs
```

It extracts the current `reachOnce` function from `machine-share.ts`, strips types, and executes it with in-memory collaborators. Three reaches begin with a retained machine whose wake always rejects as gone; a control clears the in-memory machine before another reach. No registry, SSH, provider API, daemon, timers or credentials are used.

The probe assumes that the lease claim preserves the same machine id. It does not execute the lease implementation, scheduler, Agent37 API client or CLI wait. Its error is synthetic. It cannot establish that the VM in #343 ended, or reproduce that incident's missing lease or UNKNOWN output.
