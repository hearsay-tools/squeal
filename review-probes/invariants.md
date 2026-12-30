Independent code invariants, e28ce78d16:
- A named verdict requires daemon refresh/readiness and matching inventory/state checkpoints. Unconfirmed comparisons must not label a named changed regular file's old result current.
- The disk/hash comparison and selected rows share one store transaction. Unseen edits clear focused proof. Aggregate counts remain explicitly stored revision evidence.
- Confirmed ready answers bypass additional disk comparisons.
- Stored file identities stay root-relative. Executable remedies convert to caller cwd, protect a leading dash, and quote one shell argument; retry preserves the argument the caller supplied.
- Listed paths take precedence over naming heuristics. For unlisted paths, node:test and pytest use project cwd/include, ignoring exclude to recognize names; Vitest uses its conventional filename or Squeal exclusion. Jest is omitted.
- An unlisted test's readers may expose failures, but their passes cannot establish that the unlisted test passed. Ordinary sources retain reader selection. A new test awaiting discovery selects no readers.
