# Issue 353 probe

Throwaway, isolated boat.dev fixture for [the findings](../../issue-353.md).
Run `node probe.mjs` on the sandbox with the examined built runtime at
`~/squeal-dist/cli/squeal.mjs`. It creates `~/issue-353-fixture`, starts and
stops that fixture's daemon, and intentionally makes both tests fail in its
last case. No dependencies are required. Delete the sandbox after use.

`output.txt` records the one 0.1.741 run; home paths are shortened to `~`.
No product files or board/spec/status documents are edited by the probe.
