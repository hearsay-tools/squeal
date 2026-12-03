# Spec 026 Wave 37.6: close B1 of `reviews/0.1.742-r2.md` (row 026-101)

Coordinator 33aa2760. Shape: **repair**. The human chose this rule on 2026-12-03 ("A: stricter rule + small repair"). Use /worker.

**Outcome.** While dormant, an adopted (tentatively keyed, pinned) runtime-selected file keeps its stored result only while each of its applied runtime files exists as a regular file. A missing one is a conflict for a tentative key, so the delete-then-directory sequence of r2 B1 can never leave it `current`.

**Read.** `reviews/0.1.742-r2.md` (B1: the second batch makes no revision because a missing path and a directory both hash as absent); `reviews/0.1.742.md`; `tasks/wave-37-notes.md`; spec 026 D28.3 (amended again 2026-12-03, last sentence).

**Seam and first edit.** `WorktreeKeys.runtimeApplication` in `src/core/scheduler/keying.ts`: for a tentative file (`#tentative.has(id)`), its protection callback returns a reason such as `"missing"` when the selected path does not exist (stat through the same root `RuntimeFiles.classify` uses; a directory keeps its `directory` reason). Verified and plain saved classification stay exactly as they are. Deletion is a content change, so the existing `rejudgeTentative` in `rekeyContent` unkeys the reader in that pass; the file coming back re-keys it at the same pin.

**Rules.** Bytes-only edits keep the pin. No wake, no walk. A runtime file missing at listing time: not adopted (stays `unknown`, no key published). Status `--full` for a missing runtime file while dormant stays honest (unverified, conflict named).

**Files you own.** `src/core/scheduler/keying.ts` (and `src/core/keys/runtime-files.ts` only if the seam must move there; say why), `test/scheduler/dormant-listing-runtime.test.ts`, `test/scheduler/runtime-files-tentative.test.ts`, the validity harness/case only if `key-format.test.ts` asks, notes appended to `tasks/wave-37-notes.md`. Leave the board, `spec.md`, `status.md`, `package.json`, bundles alone.

**Done when** (red without the repair where new): r2's split-batch reproduction (delete in one watch batch: B not current, key null; mkdir in the next: still not current, key null, meta conflict); runtime file missing at listing: B unknown, no key; delete then restore as a file: B current again at the stored key; the earlier single-batch directory, bytes-only and directory-to-file tests still pass; `test/keys/key-format.test.ts` passes.

**Checks.** Lint, typecheck, `squeal status --wait 60000 <changed paths>`; touched tests with `timeout 600 pnpm exec vitest run <paths> --maxWorkers=2` on Node 26 and on `PATH=$HOME/.nvm/versions/node/v22.19.0/bin:$PATH`. Commit on your branch; the final message lists decisions you took.
