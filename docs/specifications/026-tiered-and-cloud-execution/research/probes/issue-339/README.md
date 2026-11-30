# Issue 339 throwaway probe

This is research, not a permanent regression test. It asserts the observed defect,
so a passing run means the defect was reproduced. After a repair, the busy case
should fail its present assertions and be replaced by a product regression test.

Run from the repository root:

```sh
pnpm exec vitest run --config docs/specifications/026-tiered-and-cloud-execution/research/probes/issue-339/vitest.config.ts
```

The probe uses the real daemon remote wrapper, machine share, lease renewal,
runner lane, proxy and tree host. It substitutes the existing fake cloud provider
and runner. All registry, configuration and tree files are in a new temporary
directory; cleanup closes the lane, releases the fake machine, and removes that
directory. No VM, network endpoint, live registry or other worktree is used.
The heartbeat is reduced from 60 seconds to 40 milliseconds. The fake machine
has no Git refresh, disk check or external runner process.

Both cases inject a different owner into that temporary registry after A connects.
They do not prove that an ordinary claim or plugin handover creates this state.
In the control A is idle. In the defect case A has a run blocked on a promise
when renewal discovers the owner change. After releasing the promise the probe
waits three heartbeat periods and dispatches two more runs, recording the machine
and its registry owner at the fake runner's entry.

`output.txt` records the final run. The worktree ID hashes vary with temporary
paths. No dependencies or generated artifacts belong in this directory.
