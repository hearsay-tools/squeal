# Throwaway issue 396 probe

Run from the repository root with Node 26.13.0:

```sh
node docs/specifications/023-results-at-commit/research/probes/issue-396/probe.mjs
```

This invokes the repository's actual verdict classifier and text formatter with synthetic side records. A Node resolution hook maps their emitted `.js` import names to the checked-in `.ts` source. No source functions are copied or altered, no dependencies are installed, and no daemon, test runner, store or remote machine is used. `output.txt` records the successful run. The synthetic environment reason does **not** reproduce a remote-host incompatibility.
