# Throwaway probes for `wire-and-cli-contracts`

Throwaway. Nothing here ships or is imported by product code or tests.

- `json-numbers/`: does `serde_json` print the same number text as `JSON.stringify` for
  the values Squeal's JSON payloads carry? `node json-numbers/numbers.mjs` prints the JS side;
  `cargo run --offline --release` in `json-numbers/` (with `CARGO_TARGET_DIR` outside the repo)
  prints the Rust side; `diff` the two.
- `mtime-ms.mjs`: does Node's `stat().mtimeMs` equal `sec * 1000 + nsec / 1e6` in doubles,
  the formula a Rust reader must use to compare with the stored `mtime_ms REAL` stat cache?
- `shapes/<command>-json-paths.txt`: every key path (arrays as `[]`) of `squeal status --json`,
  `ps --json`, `impact --json` and `code --json` from the installed 0.1.796 CLI in this worktree,
  2026-12-11. Paths only, no values, so no host or project names are kept.
