# Issue 315 throwaway probe

This is research, not a product regression test. Keep `node_modules` out of git.
Run from the repository root at Squeal 0.1.668 (`48d5b49eba`).

```sh
git rev-parse HEAD
node -p 'require("./package.json").version'
uptime
getconf _NPROCESSORS_ONLN
pnpm exec vitest run --config docs/specifications/011-core/research/probes/issue-315/vitest.config.ts docs/specifications/011-core/research/probes/issue-315/refinement.probe.ts
```

The session first read the Squeal skill and ran the installed CLI's `checks` command (`~/.codex/plugins/data/squeal-hearsay/bin/squeal checks`). The probe uses `.probe.ts` under a private Vitest config, outside the repository's normal test listing, so it was run explicitly for the authorized research experiment. No full suite, daemon restart or build was run. Host load immediately before it was 0.42 on 16 CPUs.

It creates and cleans up a small temporary Git repository with two worktrees, a real scheduler/store and a fake runner. The second worktree runs `git add test` and `git commit -qm 'add three files'`; the first runs `git merge --ff-only other0` while its one original test tier is held. The three added paths go through `statCandidates` and directly into `scheduler.handleBatch`; the watcher is not exercised. A controlled gate holds `invalidate`. One arm releases it after the tier ends; another advances virtual time through four minutes and the default call bound. The latter is an injected stall, not a discovery of the original bug. There is no real Vitest or node:test adapter inside the fixture.

`output.txt` is the final run output (checkout root replaced with `<worktree>`). The five JSON files preserve headers, active fake runs and refinement progress. Both assertions passed; the normal arm discovers all three new files, and the stalled arm clears pending at 666 seconds with UNKNOWN checks. This does not test subsequent recovery after abandonment.

An earlier scratch run failed because the probe initially expected phase counts from `Scheduler.status()`, which returns the revision only. That assertion was corrected to use `readHeader`; a 2/2 pass followed. The final 2/2 run adds saved snapshots and direct header phase assertions. These are probe development results, not product failures.
