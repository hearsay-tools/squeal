# Probe: remote mixed-tree failures (throwaway)

Throwaway evidence and probes for `../../remote-mixed-tree-failures.md`. Nothing here is product code, and nothing is part of the suite: the repository's Vitest config includes only `test/` and `src/`.

## Evidence (copied 2026-12-01 about 13:00Z, before the logs rotate)

Home directories are written `~` (the remote's `~remote`), provider host names and tunnel addresses are replaced, and another project's path is cut (`queries/san.py`).

- `store.md`: the runs, results, transitions and closures read from the repository's store.
- `daemon-0b48821d.excerpt.log`: the daemon of the worktree that was told `PASS -> FAIL`, 11:10Z to 12:22Z, remote and lease lines.
- `machine-exm3lumgsj.excerpt.log`: every line of the four daemons that used machine `exm3lumgsj`, by time.
- `lease-takeover.excerpt.log`: the store waits around 11:37Z on both sides of the lease takeover.
- `daemon-8690bf64.excerpt.log`: lane T's coordinator, its machines and its 502.
- `run-da74bd72-vitest.excerpt.log`: the start of run `da74bd72`'s Vitest log; every path is under one tree, `~remote/.squeal-remote/squeal/trees/repo-fffa2a1d0fe6268c/root`.
- `queries/`: the SQL and the reader.

## Probes

Run from the worktree root, never with a full suite:

```sh
timeout 180 node_modules/.bin/vitest run \
  --config docs/specifications/026-tiered-and-cloud-execution/research/probes/remote-mixed-tree/vitest.config.ts \
  --reporter=verbose --silent=false
```

- `proof.probe.test.ts` (E3a to E3c): the tests' lane fixture (`test/runner-host/remote/lane-fixture.ts`): a real proxy and tree host in this process. Inside each remote run, "another worktree" writes the tree. Three failures caused by foreign bytes are kept as proven.
- `planning.probe.test.ts` (E3d): under `planning: "remote"` the proof's closure comes from the remote tree and leaves out a file the foreign tree lacks; under `"local"` the same run is repaired.
- `lease.probe.test.ts` (E1, E2): E1 checks that a live daemon whose heartbeat is 14.5 s late loses its machine lease to another claim. E2 runs a real `shareMachine` over the tests' fake cloud (`share-fixture.ts`). Told its lease was taken while a lane is busy, the share closes nothing and never tries again.

Result on 2026-12-01 about 13:30Z, Node v26.13.0, Vitest 5.0.3: 7 of 7 passed (each asserts the faulty behaviour).
