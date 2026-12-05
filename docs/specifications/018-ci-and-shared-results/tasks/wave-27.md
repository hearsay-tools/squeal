# Wave 27: an import's first start and its missing keys (rows 018-80, 018-81)

The human, 2026-12-05 (task 8803279f): "Start a coordinator (or multiple) for those". Coordinator 3de607ac. Both rows follow row 018-79 (released in 0.1.754); the evidence is `research/import-shared-closure-proof.md`, limits 1 and 2. The two rows run in parallel on disjoint files.

Every worker: read `docs/vision.md`, `docs/styleguide.md`, spec 018 D3, D5, D11, D14 (as amended 2026-12-05) and `status.md`'s 2026-12-05 lines. Test first: each new test fails at the branch base. Read `squeal status --wait 60000 <changed paths>` before finishing; any direct vitest run under `timeout 600`; no full suite; no `pnpm run build` in the worker tree; touched runtime or filesystem tests also on Node 22.19 (`CLAUDE.md`). Leave `docs/`, `package.json`, `plugins/*/dist` and the key format files alone; no `KEY_FORMAT_VERSION` raise. The Squawk repository (`~/projects/cezar`) is evidence only: read-only, no daemon stopped or started there, no test run there. Final message: commits, the test that proves each point, decisions the spec did not settle, type and schema changes.

## 018-80 slice: an import's observed entries re-key a dormant worktree that has already started

Outcome: in a fresh store, a worktree whose first start keyed its files before the import wrote the export's observed entries reads those files current from the import without a restart.

Read also: `research/import-shared-closure-proof.md` (limit 2, open question 1), spec 026 D1.2 (deferred runner keying) and D28.

Starting seam: `src/core/scheduler/imports-waiting.ts` (`importRequest`: with `waits` false the regrow is "owed to the next explicit request", so a dormant worktree's keys never take the import's observed entries until a start). Lead, not a rule: when the import added observed entries for files this worktree lists, reassemble those files' keys from the lists the worktree already keys by plus the new entries, as a start does, with no runner work; the 0.1.754 list-change trigger (`keying.ts`, the reader's re-key from the kept export) then follows. First find why it does not today (the proof did not read this path) and say it in the final message.

Owns: `src/core/scheduler/` (imports-waiting, keying, bootstrap, refine-apply as needed), `src/core/shared/reader.ts`, `rekey-here.ts`, `look-again.ts`, their tests. Leave `src/core/status/` and `src/core/store/transfer-*.ts` to 018-81 unless a one-line change is unavoidable; name it. Do not change which stored closure list a start or `dormantLookup` takes for a file: that is row 011-487's question (coordinator ac734b45), which lands after this one.

Done when:
- A fresh store: a dormant worktree starts and keys its files; then it imports an export whose observed entries the store lacked; without a restart, every file whose key the entries complete reads current from the import (`readImports` `currentFiles`), and nothing ran (fails today).
- The same for a running non-dormant daemon under `lookup-only` stays as it is (existing tests keep passing).
- A file whose list still lacks an exported input stays refused (review wave-5 B1 kept).
- The cost named: wall time and store writes of the re-key for a fresh store with about 2,000 files (a test or a probe under `research/probes/`), and whether it runs on a hook path (if it does, `test/harness/work-per-call.test.ts` passes).
- Lint and typecheck pass; `test/keys/key-format.test.ts` passes.
- Coordinator, after integration: bench cells `ff` and `ff-ci`, 0.1.754 paired with the candidate; after release, the proof's fresh-clone setup re-run: the first start's count against the restart count.

Use /worker.

## 018-81 slice: status names a missing local key before the closure list

Outcome: an imported file this worktree has no key for reads "no local key yet" in `squeal status --full`, with the missing runtime or declared input named where the store knows it, never "closure list differs".

Read also: `research/import-shared-closure-proof.md` limit 1 and its `results/`, spec 026 D28.3 (`regularFileReason`, `src/core/keys/runtime-files.ts`), `src/core/status/runtime-files.ts` (the applied runtime-file conflicts).

Starting seam: `src/core/status/imports.ts` `reasonOf`: a refused re-key and the list comparison return "closure" before the missing key is tested. First edit: a status test where an imported file's local key row has no key and its runtime file is missing; it reads "closure list differs" today.

Owns: `src/core/status/imports.ts`, `import-lines.ts`, `src/core/types/status.ts` (additive fields only), their tests. Leave `src/core/scheduler/`, `src/core/shared/` and `src/core/store/` to 018-80.

Done when:
- An imported file with no local key reads "no local key yet" (fails today), whatever its re-key record or list says; with a missing runtime file the store records, the path is named (for example `no local key yet (.ai/qa/test-env.json missing)`, one path list per import, not one per file).
- A file with a key and a refused list still reads "closure list differs"; the other reasons keep their order.
- `--json` carries the missing paths as data (an additive, versioned field).
- In the final message: the exact `squeal status` and `squeal status --full` text before and after for a worktree like Squawk's (114 browser specs, runtime file missing), including the `Runtime file conflict` lines status already prints. **No wording ships before the human approves it**; the coordinator brings it, with the question whether the default status says once that the file is missing.
- Lint and typecheck pass.

Use /worker.

## 018-80 repair R1 (review `reviews/0.1.755.md`: FAIL, B1), worker 441a0c8a resumed

Contract: tentative finalization follows every attempted tentative keying, not only emitted key changes; every pin is kept or finished even when the key stays equal, and unresolved misses are dropped before any early return; no wake, no queued miss, the deferred-state check stays under the lock; no change to runtime scope, stored-closure selection or the regular-file rule. Owns `import-keying.ts`, `keying.ts`, `test/scheduler/dormant-listing-runtime.test.ts`. Done when, failing at 31b8b041ed first: a pinned hit, an import adding only the excluded runtime observation, then the runtime file deleted unkeys the file with no wake; the no-import control, a no-hit case, and the file returning or a second import leave no unfinished tentative entry; on Node 26 and 22.19; the earlier 018-80 tests and `test/keys/key-format.test.ts` pass. Then a narrow re-review of B1 and the repair delta.

