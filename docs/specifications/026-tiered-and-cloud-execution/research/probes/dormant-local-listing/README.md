# dormant-local-listing probes (throwaway)

Throwaway scripts for row 026-63, `research/dormant-local-listing.md`. Not product code, not tests, not maintained. Kept so the numbers can be traced.

- `listing.mjs`: starts one Squeal runner host (`squeal runner-host <root> --runner vitest|node-test`, the installed 0.1.677 bundle) the way `channel.ts` does, speaks its protocol (`start`, `environment`, `testFiles`, optional `closure` on the first N files, `close`), and samples the host's process tree from `/proc/<pid>/smaps_rollup` every 50 ms (`Private_Clean + Private_Dirty`, and `Pss`). Deadline 120 s; the host is closed in `finally` and its tree killed when it does not exit within 10 s. With `LISTING_DUMP=<file>` it writes the listed files, with `ENV_DUMP` the `environment()` answer, and with `CLOSURE_REFS` and `CLOSURE_DUMP` it asks `closure()` of the named refs and writes the answers. It touches no store and no daemon.
- `series.sh`: rounds of `listing.mjs` per repository: each host alone, every host of the repository at once, Vitest with 20 `closure()` calls, and two worktrees' Vitest listings at once and one after the other. Skips a round while the one-minute load exceeds 24.
- `summarize.mjs`: median and worst per kind of run.
- `count.mjs`: Q3 from a store copy, using the worktree's own stored keys (an upper bound for a fresh worktree).
- `keys-product.mts` (follow-up): computes the keys with Squeal's own modules (`SQUEAL_SRC`, run with that checkout's tsx): which `dependencyKeys` branch each project takes, the stored-closure key and the walked-segment key per file, and the folder-listing hashes through `Listings`.
- `split.mjs` (follow-up): splits the misses by whether the stored list's writer holds the same key.
- `keycheck.mjs`: Q3, first pass (superseded: it used the wrong fingerprint and skipped folder-listing paths). Rebuilds each file's key from the stored closure alone (no `closure()`), as `check-key.ts` does, with the worktree's Git blob ids and its stored environment hash, and looks for results at that key in the store copy.

The stores were copied with `VACUUM INTO` from a read-only connection to `$TMPDIR` and opened read-only. The copies and the listing dumps are not committed.

`results/`: the raw output with home paths replaced (`series.jsonl`, `summary.md`, `count-*.json`, `key-*.json`; follow-up: `product-keys-*.json`, `split-squeal.json`, `squeal-5-list-diff.txt`).
