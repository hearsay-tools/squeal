# Rows 1085 and 1087: independent review probe

Only run in a disposable GitHub runner. The branch overrides `rust-parity.yml`
for manual dispatch; do not integrate that override. `head_sha` is one dispatch
input. Both base `859935cb75` and head are built in the same way, once, then
their binaries and source hashes are handed to the other jobs as artifacts.

The pilot must establish the phenomenon before any counted round: the reader
listed 200 tests before the writer's run, and the head later takes its results
without a run while the base leaves them missing. It must also establish that
the import, untracked import, config, lockfile and runtime-read differences
produce different keys. A pilot that misses this is invalid, not a pass.

`probe.py` makes a new repository and scratch environment each round. It warms
the shared runtime-input observations at different test contents, then starts
two or three worktrees at the target contents with lookup-only baselines.
It checks the generated files with plain Vitest before using them. Cases cover
equal inputs, the five differences above, edits during the writer's run,
another branch, rest, an explicit forced run and an explicit checkpoint.
Status and hooks are sampled alongside the run; their raw packets are kept.
After settlement plain Vitest runs against each final worktree. Only snapshots
at that same input fingerprint, without an edit crossing their read, are
compared with that oracle. Unknown results remain unknown.

`count` schedules 40 shards of five A rounds for each version, 200 each.
`crash` schedules eight shards of five B rounds for each version, 40 each.
Each job has a ten-minute bound and at most 38 jobs run at once. B records the
writer's committed results and absence of receiver states, then SIGKILLs only
the daemon holding that scratch clone's lifetime lock, restarts both worktrees,
and checks correctness without another edit. A missed window is unverified.

`mutations.py` requires a named test to pass at control and fail by assertion
with one deliberate change to each of key filtering, the inherited-pass rule,
failure confirmation admission, ending rest and the pause. A compile error,
timeout, skip or empty test selection does not count as a killed mutation.

Send the probe commit to the parent and await its reply before counted rounds.
The counts, coverage and conclusions belong to actual artifact contents;
this README reports no results.
