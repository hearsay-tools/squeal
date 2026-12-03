# Spec 026 Wave 37.5: repair B1 of `reviews/0.1.742.md` (row 026-101)

Coordinator 33aa2760. Shape: **repair**. Use /worker.

**Outcome.** A test file that was adopted while dormant (keyed tentatively and pinned) never stays `current` once an edit to its runtime file changes how that file is classified, for example by turning it into a directory. It goes back to unkeyed (`unknown`) in the same content pass, in both the index and the ledger.

**Read.** `reviews/0.1.742.md` (B1, its reproduction and cause; N1, N2); `tasks/wave-37.md` and `tasks/wave-37-notes.md`; spec 026 D28.3 as amended 2026-12-03.

**Seam and first edit.** `rekeyContent` in `src/core/scheduler/revision.ts` collects `touched` from listings, policy, `index.rekey`, declared inputs and environment inputs, then calls `ledger.settle(touched, …)`. An excluded runtime path is none of these, so nothing reaches the pinned reader. Lead: a `WorktreeKeys` method (say `rejudgeTentative(changes)`) that takes each pinned tentative reader whose selected `runtimeFiles` paths include a changed path and re-assembles it through `#again`, so the existing zero-conflict guard and the pin give the same key or `null`. Its `KeyChange`s join `touched` before the settle. You may pick another seam if it is smaller; say why.

**Rules.**
- A bytes-only edit to a runtime file keeps the same pin and stays current (the coordinator settled this during review; no wake needed).
- A classification change gives `null`, never a new unverified key, and the ledger settles it in the same pass, so `test_file_keys` and the runtime-applications meta agree.
- Do not wake the remote for it and do not walk; the woken baseline is unchanged.
- No extra work for worktrees with no tentative reader (an early return when the pin map is empty).

**Files you own.** `src/core/scheduler/{revision,keying}.ts`, `test/scheduler/dormant-listing-runtime.test.ts`, `test/scheduler/runtime-files-tentative.test.ts`, the validity harness/case only if the key-format test asks for it, your notes appended to `tasks/wave-37-notes.md`. Leave the board, `spec.md`, `status.md`, `package.json` and bundles alone (no `pnpm run build`).

**Done when** (tests, red without the repair): the reviewer's reproduction (adopted hit, then `data.json` removed and made a directory, then a watch batch) leaves B not current, its key null, and the meta not claiming the old key with conflicts; a bytes-only edit keeps B current at the same key; N2: the woken-baseline and status tests first assert B was adopted at the stored key. `test/keys/key-format.test.ts` passes.

**Checks.** Lint, typecheck, `squeal status --wait 60000 <changed paths>`; touched tests with `timeout 600 pnpm exec vitest run <paths> --maxWorkers=2` on Node 26 and with `PATH=$HOME/.nvm/versions/node/v22.19.0/bin:$PATH`. Commit on your branch; the final message lists decisions you took.
