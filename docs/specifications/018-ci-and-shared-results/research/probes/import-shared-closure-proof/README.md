# Probes for `import-shared-closure-proof.md` (row 018-79)

Throwaway. Nothing here is product code or a test. Run on 2026-12-05, 07:30Z
to 08:10Z, on this host (load 2.6 to 10.3 on 16 CPUs). The scratch folder
(`$W`, under the task's `$TMPDIR`) held the clone, its worktrees, the two
plugin copies and the isolated XDG folders; it was deleted at the end. No
daemon ran in Squawk's checkout or its worktrees, and nothing was written there.

## Files

- `env.sh`: `sq <version> <a|b|c> <args>` runs the released plugin's
  `bin/squeal` of that version in that worktree. `a` reads
  `$W/xdg/cfg-dormant/squeal/remote.json`; `b` and `c` read an empty config
  folder and rewrite `https://github.com/` to a missing path, so they never
  list `refs/squeal`. `load_ok` fails above a one-minute load of `nproc`.
- `cycle.sh`: one cycle on a fresh store (writer start and stop, A start,
  A stop and start, status until 3 equal reads, counts). Setup 3 ran through
  it; setups 1 and 2 ran the same steps by hand.
- `store.mjs`: read-only summary of a store: `test_files` rows per project,
  `e2e` rows lacking either deleted fixture, their writer, keys per worktree.
- `count.mjs`: read-only per-project counts for one worktree: `exported`
  (files in `import_files`), `listed`, `keyed`, `sameKey` (the worktree's key
  equals a key an import row holds) and `current` (every known state of the
  file current; no test ran, so each is the import's). With a status file it
  copies `testFileCounts` and each import's `currentFiles` and `notCurrent`.
- `results/`: `count.mjs` output per run. `fixtures-*` are setups 1 and 2
  (`envfile` = with `.ai/qa/test-env.json`), `olderbase-*` setup 3; `first`
  is A's first start, `restart` its second. The 0.1.753 first start of setup 1
  was read from status only: 174 current, `{"environment":117,"content":1968}`.

## Setup commands (scratch folder `W`)

```sh
git clone -q --no-hardlinks --no-checkout ~/projects/cezar "$W/clone"
git -C "$W/clone" remote set-url origin https://github.com/hearsay-tools/squawk.git
git -C "$W/clone" fetch -q origin main && git -C "$W/clone" remote set-head origin main
git -C "$W/clone" worktree add --detach "$W/a" cbeda929d7d4138c12a8f7408503abcbcc47d866
git -C "$W/clone" worktree add -b proof-b "$W/b" cbeda929d7d4138c12a8f7408503abcbcc47d866
git -C "$W/b" rm packages/web/e2e/fixtures/appearance-action-proof.md packages/web/e2e/fixtures/settings-mounted-proof.md
git -C "$W/b" commit -m "proof: delete two declared e2e inputs"
git -C "$W/clone" worktree add -b proof-c "$W/c" 41e867837
(cd "$W/a" && pnpm install --frozen-lockfile)   # and in b, c
for v in 0.1.753 0.1.754; do mkdir -p "$W/sq-$v"; git archive "squeal--v$v" plugins/claude-code | tar -x -C "$W/sq-$v"; done
```

`$W/xdg/cfg-dormant/squeal/remote.json`:

```json
{ "pools": { "local": { "provider": "local", "maxLeases": 1 } },
  "repositories": { "https://github.com/hearsay-tools/squawk.git":
    { "stack": ["local"], "start": "on-demand", "whenFull": "wait" } } }
```

Between versions the clone's `.git/squeal` was moved aside, so each version
started from an empty store.

## The 581 of setup 3

Over the export's 1,489 `server` files, those whose exported closure holds a
path that `git ls-tree -r cbeda929` lists and `git ls-tree -r 41e867837` does
not: 581 (2 more `server` test files do not exist at `41e867837`). For 5, 20
and 40 commits back: 1, 754 and 828. Paths absent at both commits (observed
probes) were not counted. 0.1.754 refused 559 `server` files for `list`.
