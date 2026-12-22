# scratch-left-behind a test that leaves its scratch file in the repository gets no saved result

## Triage

| Task | Status | Scope | Done when |
|---|---|---|---|
| scratch-left-behind a test that leaves its scratch file in the repository gets no saved result | proposed (coordinator 7dfa75d0, 2026-12-22, from row 032-526's repair; the human decides) | Rust core, 011 C4, 032 D15. After 032-526 a test that writes and removes its own files in the repository is saved. One that leaves a file behind stays refused, and the user is told why. TypeScript stable saves it, but its key does not name the file: a test that expects `marker` to be absent and then writes it keeps a PASS that the next run by hand breaks (read in source code, not run on the stable). Accepted for the betas by coordinator 60735288, which needs the difference in the release notes. Not known: how many real projects have such tests. | Either the refusal is confirmed as the lasting rule, or a leftover file becomes an input of the test, so its result is saved and goes stale when that file changes; the `marker` case never keeps a wrong PASS. |
