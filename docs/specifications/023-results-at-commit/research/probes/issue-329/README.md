# Issue 329 probe

Throwaway source-seam probe. Run from the repository root:

```sh
node --disable-warning=ExperimentalWarning docs/specifications/023-results-at-commit/research/probes/issue-329/probe.mjs
```

It evaluates the current `proof-green.ts` function with fake daemon, store and keying boundaries. The daemon says ready, the initial listing is empty, and the listing becomes available during the callback. It checks that proof still reports `no runner lists it`, reads the listing once, runs nothing and returns with most of its budget unused. The script installs nothing, starts no daemon and writes no store or product file. This establishes the classification under those injected inputs, not that a real daemon enters that state after a commit.
