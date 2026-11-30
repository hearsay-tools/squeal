# Open rows: Feature 023: results at a commit

The coordinator keeps this file (`docs/board.md`, Layout); workers do not edit it. A finished row moves to `docs/board/archived/023-results-at-commit.md`.

## Feature 023: results at a commit

Spec folder `specifications/023-results-at-commit/` (stage: shipped 2026-11-25, the human after round 12: "Ship it"; last code in 0.1.624; open rows proposed; approved 2026-11-16; the human, 2026-11-16: an agent asks Squeal for the results at a commit, the checks with no result there, and has Squeal run those; chose one slice with auto-run, retention stays 7 days). First finding `specifications/018-ci-and-shared-results/research/results-at-commit.md`. Coordinator d36c4d53.

### Later waves (approved 2026-11-16)

| Task | Status | Scope | Done when |
|---|---|---|---|
| 023-27 keep a commit's keys once computed (Q3); directory paths for `squeal run` (Q8) | proposed (later, the human 2026-11-19) | D2 | after 023-24 |
| 023-43 `proof` red sides on per-overlay worktrees, only if 023-40's measurements justify the start cost (D7.6) | proposed | D7 | after 023-42 |

### Wave 43: a commit daemon wakes a dormant remote (gh-329; brief `specifications/023-results-at-commit/tasks/wave-43.md`; coordinator 7572e314)

| Task | Status | Scope | Done when |
|---|---|---|---|
| 023-94 a commit daemon's start opens every runner, and proof and `status --at --run` name a remote that lists nothing | review (candidate `cand/0.1.675` `c72e681b2e`, stacked on `cand/0.1.674`; reviewer 07bf6059; worker 174b1abf done; approved (the human, 2026-11-30, the three-part fix of the root-cause session f9850cc2)) | [#329](https://github.com/hearsay-tools/squeal/issues/329), [research/issue-329.md](../../specifications/023-results-at-commit/research/issue-329.md) with its correction of 2026-11-30; D5, D7.3, D7.6; 026 D1.2, D14.3, D14.5, D21.3. Since 0.1.670 (row 026-44) an `agent37` remote with no `start` field starts on demand and stays dormant on a clean checkout. A commit worktree is clean and has no watcher, so its daemon never lists a test file, still reports setup `ready`, and `squeal proof` reads no rows and answers `no runner lists it at <HEAD>`; `status --at --run` queues nothing for the same reason; a policy with no test group at `edit` or `pause` takes the same path with no remote. Fix, three parts: a failing test first; the commit daemon's start is an explicit request (wake the remote, open every runner, run the owed baseline, `ready` after that); a remote still dormant, waiting for a lease, refused or lost reads as that with the retry command. Accepted cost: each proof or `status --at --run` at a new HEAD wakes or leases a remote machine for the commit worktree, as before 0.1.670. Only `squeal proof`, `status --at --run` and `status --at --wait` wake; a plain `status --at` read does not. | Tests, written first and failing on the unfixed code: a commit daemon under an on-demand remote lists, keys and runs a named listed file through `squeal proof` and through `status --at --run`; the same under a policy with no test group at `edit` or `pause`. Then: a wake that lists nothing reads dormant, lease wait, refused or lost, with the retry command, the same in text and JSON, and the retry wakes a reused daemon again; `no runner lists it` stays for a completed listing that excludes the file; cold and reused commit daemons; proof waits within `--timeout` while the first wake connects and reads `not run (budget)` past it; clean-checkout provenance and the exit code with no verdict unchanged; a working-tree daemon's clean start stays dormant (`test/scheduler/dormant-remote.test.ts`). |
