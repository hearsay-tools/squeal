# Issue 323 assertion probe

Throwaway research fixture. From the repository root:

```sh
node docs/specifications/010-ci-cost/research/probes/issue-323/assertions.mjs ~/projects/squeal/node_modules/vitest/dist/index.js > docs/specifications/010-ci-cost/research/probes/issue-323/output.txt
```

The argument names an existing Vitest 5.0.3 installation, matching this
repository's lockfile. This worktree has no local `node_modules`; the probe
imports only the assertion API from the main checkout's installed package.
It executes the eight current source assertion statements against synthetic
offender collections. It checks thrown message/actual/expected payloads for
missing remediation tokens. It neither runs the guard test bodies nor changes
their inputs on disk. No suite, worker, daemon, or build is started.

The probe skips when the one-minute load exceeds the CPU count. Line numbers
are deliberately pinned to the investigated source; reassess if they change.
