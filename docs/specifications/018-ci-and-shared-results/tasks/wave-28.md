# Wave 28: runtime files that are missing (rows 018-82, 026-105, 026-106)

The human, 2026-12-05 (task 3de607ac): "Missing path: Build it now", "Other rows: Build both here". Coordinator 3de607ac. The three rows follow the 018-80 proof on 0.1.755 (`research/import-first-start-proof.md`) and review `reviews/0.1.755-r2.md`. Two workers in parallel: W1 owns the daemon side, W2 the status text.

Every worker: read `docs/vision.md`, `docs/styleguide.md`, spec 026 D28 (runtime files, D28.3 as amended 2026-12-03, D28.4), spec 018 D5 (as amended 2026-12-05, row 018-81), `research/import-first-start-proof.md`. Test first: each new test fails at the branch base. Read `squeal status --wait 60000 <changed paths>` before finishing; any direct vitest run under `timeout 600`; no full suite; no `pnpm run build` in the worker tree; touched runtime tests also on Node 22.19. Leave `docs/`, `package.json`, `plugins/*/dist` and the key format files alone; no `KEY_FORMAT_VERSION` raise unless a key's meaning changes (say so before raising it). The Squawk repository (`~/projects/cezar`) is evidence only. Final message: commits, the test that proves each point, decisions the spec did not settle, type and schema changes.

## W1: rows 018-82 and 026-106, a missing runtime file is recorded as missing and never adopted

**018-82.** `runtimeApplication` (`src/core/scheduler/keying.ts`, `RuntimeFiles` in `src/core/keys/runtime-files.ts`) checks a runtime file with `regularFileReason` only for a file holding a tentative key; a runtime-selected test that never got one records `runner closure is unverified`, so 018-81's `no local key yet (<path> missing)` never names the path (the proof: all 121 `e2e` records in a fresh Squawk clone without `.ai/qa/test-env.json`). Record `missing` (or `not a regular file`) whenever the selected runtime file is absent or not a regular file, whatever the key state; a file that exists keeps today's reason.

**026-106.** With a required runtime file missing and its observation stored (CI's, or an earlier run's), deleting the file asks for a wake and the woken baseline walk keys the test again at the stored key, current (reproduced by worker 441a0c8a at `b858b9dfde` with no import; review `0.1.755-r2.md`). Contract (the coordinator, reading D28.3: a key needs each runtime file to be a regular file): while a required runtime file is missing, no walk, start or import adopts a stored pass for that test; it has no key, so a dormant worktree leaves it unknown and an awake one runs it like any unkeyed file. Whether the deletion should wake at all: keep today's wake rule unless the fix makes it moot; say which in the final message.

Starting seam: `RuntimeFiles.apply` (`regularOnly`) and the walk's keying path for runtime-selected files. First edit: a daemon-level test for 018-82 (dormant worktree, runtime file absent: the stored record reads `missing`, and after an import `squeal status --full` reads `no local key yet (<path> missing)` with `noKeyInputs` in `--json`).

Owns: `src/core/scheduler/` (keying, bootstrap, import-keying as needed), `src/core/keys/runtime-files.ts`, `runtime-applied.ts`, their tests. Leave `src/core/status/` to W2.

Done when:
- 018-82: the daemon-level test above (fails today); a file whose runtime file exists and whose closure is unverified keeps `runner closure is unverified`.
- 026-106: with the observation stored and the runtime file deleted, a woken walk leaves the test unkeyed and not current (fails today, the reviewer's reproduction); when the file returns, the test keys and adopts again; a test with no stored observation unchanged.
- `test/keys/key-format.test.ts` passes; if hook-path store calls change, `test/harness/work-per-call.test.ts` passes.
- Lint and typecheck pass.

Use /worker. Effort high.

## W2: row 026-105, one status line per missing runtime file

`squeal status --full` prints one `Runtime file conflict: <path> (<reason>) [<project>:<file>]` line per reading test file (`runtimeFilesLines`, `src/core/status/runtime-files.ts`; 114 to 121 lines for one missing file in Squawk). Print one line per path and reason with the count of test files and the projects, for example `Runtime file conflict: .ai/qa/test-env.json (missing) for 121 test files [e2e]`; `--json` keeps every reader as today. The `Runtime file:` lines (observed bytes excluded) collapse the same way only if they repeat one path; say what you chose.

Owns: `src/core/status/runtime-files.ts`, `src/core/status/format-why.ts` and `status-detail.ts` only where they call it, their tests. Leave `src/core/scheduler/` and `src/core/keys/` to W1.

Done when: a status test with 121 readers of one missing file prints one line with the count (fails today); two paths or two reasons print two lines; `--json` unchanged; the exact before and after text for a Squawk-like worktree in the final message. **No wording ships before the human approves it**; the coordinator brings it.

Use /worker. Effort medium.
