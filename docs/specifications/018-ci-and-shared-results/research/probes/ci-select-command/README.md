# Probes for research topic ci-select-command (throwaway)

Throwaway research probes for `../../ci-select-command.md`. They are not product code, are not tested, and may be deleted once spec 018 settles the topic. Everything they read or write lives under `$TMPDIR` (default `$TMPDIR/sel`); nothing here installs dependencies, starts a daemon or writes to another checkout.

| File | What it does |
|---|---|
| `select.mjs` | Export-backed, stateless selection: from a decoded `squeal-results/1` export of commit A and a target commit or tree B, prints which test files must run at B and why. Git and Node only. `--static-only` models the export-free mode (static closures plus declared inputs, fail closed on unmapped paths). |
| `squawk-globs.json` | Squawk's test-file globs per project, written by hand from its `vitest.config.ts` files and `squeal.config.json` (the export does not carry them). |
| `replay.sh` | Runs `select.mjs` for each PR in `results/pr-bases.txt`: target = `git merge-tree` of the PR head into the CI log's `PR_BASE`; export = nearest first-parent ancestor of `PR_BASE` with a `refs/squeal/<sha>`. |
| `summarize.js`, `classify-paths.js` | Summaries of a replay; classes of each changed path (static closure, listing, test file, declared glob, read by nothing). |
| `shard-model.mjs` | Job-minutes and wall time of three shard plans from export durations (fitted ratio 0.245, 34 s job boot). |
| `cold.sh` | A cold plan job: empty directory, blobless depth-1 fetch of two commits and one export ref from GitHub, then `select.mjs`. |
| `runner-args/` | Scripts from the runner-argument experiments (2,400 fake paths; Vitest Node API exact selection). |
| `results/` | Small outputs: per-PR summaries, test-changed decisions read from CI logs, failure checks, shard model, cold timings. Raw exports (111 MB JSON each) and CI logs stay in `$TMPDIR`. |

Reproduce: clone Squawk into `$TMPDIR/sel/squawk`, `git fetch origin 'refs/squeal/*:refs/squeal/*'` and the PR heads (`refs/pull/<n>/head`), write `export-commits.txt` from `git ls-remote origin 'refs/squeal/*'`, copy `results/pr-bases.txt` to `$TMPDIR/sel/`, then `bash replay.sh > replay-11.jsonl` and `node summarize.js replay-11.jsonl`.
