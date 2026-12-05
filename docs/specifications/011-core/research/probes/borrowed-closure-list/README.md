# Probes for `borrowed-closure-list.md` (row 011-487, wave 149 R1)

Throwaway research probes, not product tests. The fix row may move `borrowed-list.test.ts` under `test/scheduler/` (its imports then lose the `../../../../../../` prefix).

- `borrowed-list.test.ts`: two git worktrees on one store, the real scheduler, the real Vitest adapter and real keying (`test/scheduler/vitest-harness.ts`). Cases 1, 2 (B deletes or moves an import), 3, 3b, 3c, 3d (B's list names a path absent in A). Fixtures are copies of `test/fixtures/scheduler/basic` under its git-ignored `.tmp/`, inside the repository so Vitest resolves from its `node_modules`; the harness deletes them after each case.
- `dormant-list.test.ts`: the dormant start (`dormantLookup`) with the scheduler tests' fake runner (`CatchUpRunner`, closures declared per side), a fake dormant remote, the real store and keying. Fixtures under `$TMPDIR` (`claimRepo`).
- `vitest.config.ts`: runs both with a scratch `HOME` and `XDG_RUNTIME_DIR`, at most 2 workers.
- `squawk-keys.mjs`, `squawk-absent.mjs`: read the Squawk store with `node:sqlite` `readOnly: true`, and git objects through `git -C <main checkout> ls-tree` and `git worktree list`. They write nothing and run nothing in a linked worktree. Their outputs: `squawk-*-2026-12-05T*.json`.

Run, from the repository root, after `cat /proc/loadavg` (each case also refuses to start above one load unit per CPU):

```sh
timeout 400 pnpm exec vitest run --config docs/specifications/011-core/research/probes/borrowed-closure-list/vitest.config.ts --maxWorkers=2 --reporter=verbose
STORE=~/projects/cezar/.git/squeal/store.sqlite node docs/specifications/011-core/research/probes/borrowed-closure-list/squawk-keys.mjs
STORE=~/projects/cezar/.git/squeal/store.sqlite REPO=~/projects/cezar node docs/specifications/011-core/research/probes/borrowed-closure-list/squawk-absent.mjs
```

`result.txt` is the committed run's output (8 of 8 passed, 9.5 s, load 1.2 on 16 CPUs). `evidence.jsonl` and `evidence-dormant.jsonl` hold what each case recorded in that run; a later run appends.

Since row 011-487 landed (0.1.757), these probes hold the expectations of the code before the fix; the cases live on as `test/scheduler/borrowed-list*.test.ts`, which assert the fixed behaviour.
