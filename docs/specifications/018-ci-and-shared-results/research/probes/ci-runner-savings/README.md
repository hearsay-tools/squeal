# Probes for `research/ci-runner-savings.md` (throwaway)

Throwaway scripts for one research topic. Not product code, not maintained, not tested.
They read GitHub with `gh api` GET calls only and write to a directory you name (use `$TMPDIR`).
The raw run and job dumps (about 20,000 Squawk runs) are not committed; `results/` holds the
small summaries the findings file quotes.

| Script | What it does |
|---|---|
| `fetch-runs.mjs` | Lists every workflow run of a repository in a window, then fetches jobs (all attempts) for the named workflows |
| `categories.mjs` | Job and step categories; `dropCopies` removes the copies the jobs API lists for jobs not re-run in attempt n > 1 |
| `analyze.mjs` | Job-minutes by event and category, setup share, queue time, wall time per attempt |
| `totals.mjs` | CI job-minutes by category, runner labels, peak concurrent jobs |
| `shards.mjs` | Per sharded job: setup, test step, imbalance, in-job reruns |
| `dynamic-shards.mjs` | What a dynamic shard count saves on PR runs |
| `fail-fast.mjs` | E2E minutes spent in attempts where a cheaper job failed; the wait gating would add |
| `test-tree-ids.sh`, `same-tree-runs.mjs`, `main-vs-green.sh` | Squeal push runs on a tree (outside `docs/`, probes kept) that already passed |
| `blast-radius.mjs` | CI seconds each path re-keys, from one `refs/squeal/<sha>` export |
| `merge-blast.mjs` | Per merged commit, share of non-E2E seconds re-keyed and the hub path |
| `e2e-inputs.mjs` | Whether the browser E2E key moves per merge, today and with unit tests left out of its inputs |
| `e2e-spec-only.mjs` | Per-spec E2E selection for merges that change only E2E files (static import walk) |

Reproduce (window 2026-12-03T16:00Z to 2026-12-10T16:00Z):

```sh
D=$TMPDIR/crs; mkdir -p $D
node fetch-runs.mjs hearsay-tools/squeal 2026-12-03T16:00:00Z 2026-12-10T16:00:00Z $D
node fetch-runs.mjs hearsay-tools/squawk 2026-12-03T16:00:00Z 2026-12-10T16:00:00Z $D 346945062,415469668,415469671,415976312,438217884,432581107
node analyze.mjs $D squawk > results/squawk-summary.json
# export: git fetch origin refs/squeal/5915520729047e98aeb6ae416bc9fb3ba438b359 in a $TMPDIR clone of squawk,
# then git cat-file -p FETCH_HEAD:squeal-results.json.gz | gunzip > $D/sq-main.json
```
