# Probes for `ci-record-child-hooks` (throwaway)

Throwaway. Kept so the row's worker can rerun the evidence in `../../ci-record-child-hooks.md`. Nothing here is product code; no test or CI step reads it.

- `cause-groups.tsv`: the 73 test files CI run 48793677443 failed when recorded, each with its cause group (G1 to G5 in the findings file).
- `sqlite-lock.mjs`: does an `open` and `close` of a SQLite file by other code in the same process drop that process's locks? `node sqlite-lock.mjs <scratch dir> <0|1>`, with `JM=DELETE` or `JM=WAL`. Needs Node 22.5 or later (`node:sqlite`).
- `user-project/`: a small project whose 7 tests start `node` and `sh` children and compare their `NODE_OPTIONS`, `execArgv`, env names and output. Copy it to a scratch directory, link a `node_modules` that holds Vitest, `git init` and commit, then run `node_modules/.bin/vitest run` plain and under `squeal ci record --out <dir> -- node_modules/.bin/vitest run`.
- `prototype-L.patch`, `prototype-A2.patch`, `prototype-A1.patch`: the scratch-only edits of `plugins/claude-code/dist` at `83d3dca9ea` for the three variants measured (lock-safe hashing; approach 2 with it; approach 1 with both). Apply in a scratch clone only, `git apply <patch>`. They are probes: a naive descriptor scan, a regex over `NODE_OPTIONS`, no tests.
