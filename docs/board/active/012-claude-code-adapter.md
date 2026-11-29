# Open rows: Feature 012: Claude Code adapter

The coordinator keeps this file (`docs/board.md`, Layout); workers do not edit it. A finished row moves to `docs/board/archived/012-claude-code-adapter.md`.

## Feature 012: Claude Code adapter

Spec: `specifications/012-claude-code-adapter/spec.md`. Sections referenced as CC1 to CC4; the hook contract is 011 C8. No row was open at the split; new rows take `012-NN`. Candidates, none authorized: the Later items prefixed 012 and the spec's Known seams.

| Task | Status | Scope | Done when |
|---|---|---|---|
| 012-02 the bundle drift tests compare the bundled Python runtime too | planned (coordinator 2026-10-22; found by 007-55's B2 repair) | `test/harness/*` bundle tests call `expectSameFiles(..., '.mjs')`, so a committed `plugins/*/dist/pytest/*.py` that differs from `src/runners/pytest/runtime/` passes CI; 0.1.268's re-review diffed them by hand. `pytest-bundle.test.ts` checks the file list only. | Each plugin's bundle test fails when a `dist/pytest/*.py` differs from its source, and passes on a fresh build. |
