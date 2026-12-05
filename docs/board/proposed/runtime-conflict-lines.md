# runtime-conflict-lines `squeal status --full` repeats one missing runtime file once per test file

## Triage

| Task | Status | Scope | Done when |
|---|---|---|---|
| runtime-conflict-lines `--full` prints one `Runtime file conflict` line per test file that reads a missing runtime file, 114 lines for one missing file in the Squawk repository | proposed (coordinator 3de607ac, 2026-12-05, on the human's ask in task 3de607ac: "Repeat lines: Yes, new row"; awaits the human) | Spec 026 D28 (runtime files), `src/core/status/runtime-files.ts` `runtimeFilesLines`. In a Squawk worktree without `.ai/qa/test-env.json` (19 of 28 worktrees on 2026-12-05), every browser spec gets its own line `Runtime file conflict: .ai/qa/test-env.json (missing) [web:<spec>]`, 114 in all; row 018-81 already names the path once in the import line. Decision for the human: the collapsed wording (for example one line per path and reason with a count of test files, the files in `--json`). | `--full` prints one line per missing or non-regular runtime file with the count of test files it blocks; `--json` keeps every test file; a status test with 114 readers of one missing file; the wording comes back to the human before it ships. |
