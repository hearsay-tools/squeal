/**
 * Bumped when the adapter changes what a result, closure or environment means,
 * so the environment hash re-keys every check of this runner (D3, D4). Alone
 * in its file, which the key-format guard exempts (task 001-203), so a bump
 * leaves `KEY_FORMAT_VERSION` and the other runners' keys alone.
 *
 * "4": a test that forgets to await a failing `open` or `mkdtemp` was stored as
 * a pass. `squeal ci record` did so without `observe.runtimeInputs` too, where
 * the key holds no `RECORDER_VERSION`, so this version drops those results
 * (row 032-590; the human, 2026-12-24: "Drop them once"). "5": for the same reason, the passes
 * of tests that copy or move a folder, whose names and files the recorder did not name (032-1424).
 */
export const VITEST_ADAPTER_VERSION = "5";
