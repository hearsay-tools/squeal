# Probes for `import-first-start-proof.md` (row 018-80)

Throwaway. Nothing here is product code or a test. Run on 2026-12-05, 10:59Z
to 11:10Z, on this host (load 5.4 to 12.5 on 16 CPUs). The scratch folder
(`$W` = `$TMPDIR/proof`) held the clone, worktrees `a` and `b`, the two
plugin copies and the isolated XDG folders; it was deleted at the end. No
daemon ran in Squawk's checkout or its worktrees, and nothing was written there.
A's `.ai/qa/test-env.json` was a one-line placeholder, never Squawk's file.

## Files

- `env.sh`, `store.mjs`, `count.mjs`: copied from `../import-shared-closure-proof/`
  (its README describes them).
- `cycle.sh`: one fresh-store cycle: B starts eager, stores its lists, never
  fetches, stops; A starts dormant and imports; status every 10 s until 3
  equal reads (current count, import `currentFiles` and `notCurrent`); A stops
  and starts again; the same reads. Saves status text and JSON, counts, the
  daemon log lines. `W=... sh cycle.sh <version> <label>`.
- `ran.mjs`: read-only: results per writer (import or a worktree), `runs`
  rows, and the runtime-file conflict reasons in each worktree's applied record.
- `results/`: `<setup>-<version>-first.json` and `-restart.json` (`count.mjs`
  output with the status counts), `poll-*.log` (each cycle's reads and loads),
  `*-daemon-lines.txt`, `ran.txt`, and setup 1's `squeal status` and
  `squeal status --full` text on 0.1.755. Home paths replaced by `~`, the
  scratch folder by `$TMPDIR`.

## Setup commands

The same as `../import-shared-closure-proof/README.md` for `clone`, `a`, `b`
and `xdg/cfg-dormant/squeal/remote.json`, without `c`, with plugins
`squeal--v0.1.754` and `squeal--v0.1.755`. Order: setup 2 on 0.1.754, setup 2
on 0.1.755, then the placeholder removed and setup 1 on 0.1.755; the store
(`clone/.git/squeal`) moved aside between cycles. Node 26.13.0 on `PATH`.
