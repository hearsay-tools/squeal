# Row 032-1066 pilot probes

These probes are review-only. They run only on a disposable GitHub runner and
keep raw hook output, SQLite snapshots, and plain-run outcomes together.

The pilot is two rounds per version before the full matrix. `proof.py` and its
helpers exercise the real `start`, `SessionStart`, `UserPromptSubmit`, `Stop`,
`stop-slow`, `waiter`, and post-stop hook sequence. `stop_cost.py` measures the
ordinary and immediately-after-edit Stop on node:test and Vitest fixtures at
120 and 2,000 files, with linked and copied installs.

The judge must parse each FAIL/PASS block separately, use `runs.ended_at` for
run completion (never compare an observed revision with wall time), use
`PostToolUse` for Codex, snapshot ordinary Stop samples before any later loop,
and wait for every run and queue to drain before a rested sample. Linked
`node_modules` directories must be private per version.
