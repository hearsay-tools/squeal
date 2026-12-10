# Probes for `ci-incremental-pr-runs` (throwaway)

Throwaway scripts for `../../ci-incremental-pr-runs.md`, run on 2026-12-10. They are not product code, carry no tests and are not maintained. Nothing here ran a test, started a daemon or wrote to GitHub or `~/projects/cezar`.

## Setup (everything outside the repository, in `$TMPDIR/ipr`)

```sh
git clone --bare --filter=blob:none https://github.com/hearsay-tools/squawk.git squawk.git
git -C squawk.git fetch origin 'refs/squeal/*:refs/squeal/*'      # 215 refs on 2026-12-10
git -C squawk.git for-each-ref --format='%(refname:lstrip=2)' refs/squeal > ref-shas.txt
git -C squawk.git log --first-parent --format='%H %cI' HEAD > main-fp-all.txt
```

Read-only GitHub inputs (`gh api`): CI workflow 346945062 runs for `pull_request`, `push` to main and `merge_group`, created 2026-12-06 to 2026-12-10; the jobs of every attempt of each PR run; `pulls?head=` per branch; logs of the 33 failed test jobs in the selected pushes. Only the small derived files are kept in `data/`: `pushes.json` (per branch: each pushed head and its runs, from `scripts/pushes.mjs`), `selected.txt` (the 22 PRs), `failed-files.json` (failed test files per PR push, from the logs), `main-push-runs.jsonl` (when each main commit landed).

## Scripts

- `lib.mjs`: loads an export from `refs/squeal/<sha>`, diffs two trees, and the path model: a test file re-keys when a path of its exported closure changed, a listed directory gained or lost a name, or an environment path changed (`package.json`, `pnpm-lock.yaml`, `.node-version`, `squeal.config.json`, Vitest/Vite config).
- `validate-model.mjs`: the path model against real keys on 94 consecutive pairs of main exports (`results/validate-step1.json`, mismatch samples in `validate-step1-examples.json`).
- `scan.mjs`, `validate-scan.mjs`: a static import scanner (relative specifiers, workspace package names, the tsconfig aliases), checked against exported closures at main `59155207` (`results/validate-scan.txt`).
- `replay-prs.mjs`: per push, the tree GitHub's test merge holds (main at the run's creation, merged with the pushed head), the nearest main export at or before that main commit, and three estimates of the files to run: main export only; main export plus the previous completed push's export with closures from the main export ("opt"); the same with closures grown by the scanner at the previous push's tree ("scan"). A file that failed in the previous push always runs. `runBothCons` is an unused blunt bound (any code change re-runs every PR-touched file).
- `summarize.mjs`: tables in `results/summary.txt`.

Run from `$TMPDIR/ipr` with `node --max-old-space-size=3000 <path>/scripts/<script>.mjs`. Exports are cached as `exports/<sha>.json.gz` (about 9.6 MB each, 70 of them, not kept).
