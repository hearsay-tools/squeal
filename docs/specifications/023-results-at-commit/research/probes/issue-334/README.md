# Issue 334 cleanup warning probe

Throwaway source-seam probe. Run from the repository root with Node 26:

```sh
node docs/specifications/023-results-at-commit/research/probes/issue-334/reproduce.mjs
```

It imports the real sweep, identity, marker and owner-checking source. A loader
maps relative `.js` imports to `.ts`. The checkout lock is replaced with an
immediate callback; cleanup and process-stopping entry points throw if reached.
Three sweeps share one callback in one process. This models repeated sweeps,
not an end-to-end `squeal proof` invocation. No tests, installs or daemons run.

The fixture lives in a fresh OS temporary directory and is removed at exit.
Its retained tree has no `.git`, representing the half-removed-tree case already
covered by the repository's identity-failure tests. Another invalid folder has
a different repository marker and must produce no warning. The real cache is
never read or changed.
