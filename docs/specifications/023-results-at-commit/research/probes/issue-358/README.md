# Issue 358 probe

Throwaway, dependency-free research probe, run from the repository root with Node 26.13.0. No provider, real remote lease, daemon, database, git worktree, install or test runner is started. The clock advances in memory, so the 600-second case takes milliseconds.

```sh
node --disable-warning=ExperimentalWarning docs/specifications/023-results-at-commit/research/probes/issue-358/probe.mjs squeal--v0.1.744
node --disable-warning=ExperimentalWarning docs/specifications/023-results-at-commit/research/probes/issue-358/probe.mjs HEAD
```

The recorded `HEAD` was `91aed0b8c24b7a21c75802ef12aa1c106202dafc` (0.1.749). Pass that SHA instead of `HEAD` to reproduce that source exactly. `reported.jsonl` and `current.jsonl` contain the outputs; both commands exited 0.

The probe reads real source with `git show`, strips TypeScript types and imports, and evaluates the production `wokenListing`, `wakeCommit`, `untilCommit` and decision/table functions. It stubs the store listing, daemon client, clock and pause. Three cases distinguish a completed wake that acquired no capacity, a successful wake that listed the file, and a wake still in progress at the deadline. The synthetic full-pool state is an incomplete empty listing after a completed wake; pool allocation itself is outside this probe.

This verifies the wait boundary, not the original CLI invocation, its 7.3-second wall time, rendered verdict or real remote recovery. The source and existing product test cited in [the findings](../../issue-358.md) connect that boundary to the early `not comparable` report. The product test was read, not run.
