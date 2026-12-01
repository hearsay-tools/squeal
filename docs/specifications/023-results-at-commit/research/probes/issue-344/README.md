# Throwaway issue #344 probe

Run from the repository root with Node 26:

```sh
node --disable-warning=ExperimentalWarning docs/specifications/023-results-at-commit/research/probes/issue-344/probe.mjs
```

This dependency-free research probe strips TypeScript from the real source modules and replaces their imports with named boundary fakes. It exercises node:test adapter failure handling, commit listing wake selection, fact gathering, the pure decision and proof wording. It asserts the current behavior, including the diagnostic gaps; a future fix may invalidate its assertions.

Injected boundaries include project opening and filesystem facts, the global listing header and store rows, daemon wake, remote recognition and the remote text formatter. The node:test failure and complete header are separate injected conditions; their production causal relationship is not established. No real test, database, daemon, remote, original checkout or complete proof command runs. This is not an end-to-end reproduction of #344.

See [the findings](../../issue-344.md) for source version, commands, results and limits. Nothing is installed, and no generated dependency files belong in git.
