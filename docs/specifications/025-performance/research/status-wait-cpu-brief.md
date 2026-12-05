# Research brief: why a waiting `squeal status --wait <path>...` burns 30 to 50% of a core

Approved by the human on 2026-12-06 (task db598f09: "OK, start 1 and 2"). Row 025-47. One `/researcher`. Read-only on the product: findings and throwaway probes, no product change.

Evidence: on 2026-12-06, Squeal 0.1.759, a named wait `timeout 300 squeal status --wait 240000 <9 paths>` used 41.4% CPU at 127 s, 41.1% at 179 s, 45.4% over a 3 s `/proc` sample. At brief time two more named waits on this host (9 paths each, `src/core/scheduler/*` and their tests) ran at 51% and 30% CPU after 38 s. The named wait reads the store every `STATUS_POLL_MS` = 1000 ms (`src/cli/wait/status-table.ts`) and asks the daemon's `sync-status` every `SYNC_POLL_MS` = 250 ms (`src/cli/status-sync.ts`), so 40% means about 400 ms of CPU per read, or a loop that does not pause.

Owns: `docs/specifications/025-performance/research/status-wait-cpu.md` and files under `research/probes/status-wait-cpu/`. Budget: about 2 hours.

## Questions

1. **Where the CPU goes.** Profile a named wait that stays pending (`node --cpu-prof` on the committed `plugins/claude-code/dist/cli/squeal.mjs`, or the installed one; never `pnpm run build` in your worktree) for 30 to 60 s. Per second: reads of the store (`pollStatus` in `src/cli/wait/wait.ts`), daemon socket requests, and CPU ms per read split by function (`namedPoll` in `src/cli/wait/named.ts`: `sourcePaths`, `selectNamedFiles`, `readSelected`, `judgeWait`, `unseenEdits`/`unseenReaders`, `namedLintReads`, `StoredClosures`, the promotion and asks). Check whether the loop ever runs without its pause (the `act` branch `continue`s with no pause; `pollPause` when `sync.answered` settled). Which SQL runs per read, how many rows it touches, and whether any file is hashed or read from disk per read.
2. **What makes it heavy.** How the cost grows with the named paths' count, test files selected, store size (`known_states`, `test_file_keys`, `file_hashes` rows) and the wait's state (sync pending, files pending, settled). Is it the same with one path? With the edit wait (`squeal status --wait` with no path) and the snapshot?
3. **The fix options.** At least two, each with the CPU per read it would leave (prototype by patching a copy of the bundle if cheap), and for each whether it changes anything a user can observe: wait latency, when a wake is noticed, or a verdict. Say which work can be computed once per wait, once per store change (for example keyed by a revision or a `data_version` read), or must stay per read.
4. **The answer in one paragraph**: the hot path, its share of the waiter's CPU, the option you would build, and the tests that pin today's behaviour it must keep.

## Limits

- Profiling one waiting CLI process at a time on this host is allowed: it is the work agents' waits already do. Do not start, stop or message any daemon; do not make CPU load on purpose; do not edit any file another worktree owns. A sustained timing comparison (before and after) runs on a boat.dev sandbox (`~/projects/notes/topics/boat-dev.md`), or is left to the worker row.
- No home paths, host names, session records or other projects' names in the findings (`pnpm run check:private`, and read your diff).
- Stop condition: a wrong verdict found on the way is a defect: report it to the coordinator at once with the case.

## Output

Findings tagged `verified by experiment`, `read in source code` or `inferred`, numbers first, then method. Commit on your branch. Final message: the hot path with its numbers, the option to build, and what it could change for a user.

Use /researcher.
