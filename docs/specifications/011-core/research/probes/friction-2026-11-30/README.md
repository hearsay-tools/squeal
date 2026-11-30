# Probe: Squeal's own records for friction issues #336, #337, #338

Throwaway evidence for [../../friction-2026-11-30.md](../../friction-2026-11-30.md). Nothing here is product code or a test.

All three reports came from worktrees of one other repository (the "reporting repository"), on Squeal 0.1.675, on
2026-11-30 between 11:41Z and 12:35Z. Its name, its home paths and its code are left out. Paths inside it are kept
relative, with its package directory written `<reporting-repo>`.

| Issue | Worktree label | Squeal worktree id | Daemon log |
|---|---|---|---|
| #336 | W336 | `cd60aaab3303c68c` | `daemon-cd60aaab3303c68c.log` |
| #337 | W337 | `b77d5757844eeed4` | `daemon-b77d5757844eeed4.log` |
| #338 | W338 | `57e3af6c3bb1b781` | `daemon-57e3af6c3bb1b781.log` |

## Where Squeal keeps the records (0.1.675)

- `<git-common-dir>/squeal/store.sqlite` (with `-wal`, `-shm`): the `worktrees`, `revisions`, `file_hashes`, `runs`,
  `results`, `known_states`, `transitions` and `request_covered_files` tables, shared by every worktree of the repository.
- `<git-common-dir>/squeal/logs/daemon-<worktree id>.log`: one log per worktree, appended to by every daemon that serves it.
- `<git-common-dir>/squeal/runs/<run id>/report.json` and `vitest.log` (or `node-test/`): one directory per run.

## How it was copied

At 2026-11-30T13:03Z the three store files were copied with `cp` into a scratch directory outside the repository, and
only the copy was opened (`node:sqlite`, read-write on the copy so its WAL replays). The three daemon logs and seven run
directories were copied the same way. No `squeal`, `git` or script ran inside the reporting worktrees, and no daemon was
stopped or started. The reporting agents' session records (`.ndjson`) were read for the times of their Squeal calls. The
W338 pre-PR job log had already been deleted with that task's scratch directory, so it could not be copied.

## Files

- `worktrees-rows.json`: the three `worktrees` rows (daemon start and heartbeat times are epoch ms).
- `issue-*/revisions.txt`: revision number, time it was recorded, head, dirty flag, trigger, changes (truncated).
- `issue-*/daemon-log-*.txt`: the log for the window, with home and runtime paths replaced.
- `issue-*/session-excerpt.txt`: the Squeal calls and their output from the agent session records, written out by hand
  with code and private paths left out.
- `issue-336/results-known-states-transitions.txt`, `issue-338/results-known-states.txt`: per-run outcomes of the named
  file's checks, their known states and transitions.
- `issue-*/runs-*.txt`: runs in the window: start, end, revision, end state, file count, the named file's index in the
  run (`named@-1` = not in it), run id, first files.
- `issue-338/tier-reports.txt`: per-file durations from the run reports of the tiers around the deadline.
- `issue-338/direct-readers-vs-first-tier.txt`: the test files that import `worker-cleanup.ts` (static grep of the
  worktree, read only) compared with the 29-file tier that started 7 s after the pre-PR run.
- `issue-337/spawn-timeout-output.json`: output of `scripts/spawn-timeout.mjs`, what a Node caller sees when its
  `spawn` `timeout` option kills a child that has printed nothing.
- `scripts/`: the read-only query helpers (`q.mjs` raw SQL, `rev.mjs` revisions, `res.mjs` results, `runs.mjs` runs,
  `tx.mjs` session-record filter). They expect the store copy at `copy/store.sqlite` beside them.
