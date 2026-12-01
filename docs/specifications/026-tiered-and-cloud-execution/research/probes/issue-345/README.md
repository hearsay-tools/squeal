# Issue 345 probe

Throwaway research fixture, adapted from the issue-330 probe. Run from the repository root:

```sh
pnpm exec tsx docs/specifications/026-tiered-and-cloud-execution/research/probes/issue-345/probe.mjs
```

Imports the production machine-share and remote-lane owners. A temporary command provider and isolated registry replace real machines; injected disk readings and clock replace disk I/O and elapsed minutes. Temporary state is removed in `finally`. There is no SSH, shared remote mutation or test runner. No `node_modules` belongs in this fixture.

At 0, 5 and 10 simulated minutes, a repeated 21 ms result remains refused while disk probe counts and next deadlines advance. At 15 minutes a 0.5 ms result is accepted. The deliberate error immediately after acceptance prevents starting a runner, so the final `unreachable` report is a fixture stop, not a product failure. The probe demonstrates lane/share recovery, not CLI run/wait/proof behavior or the original incident.

`result.json` records the successful run on 0.1.704. Full evidence and limits are in [issue-345.md](../../issue-345.md).
