# Wave 12: the daemon stops repeating work whose result it already has (rows 025-43, 025-44, 025-45)

Approved 2026-12-02 (the human, task 8e9f68fe: "Q38 Waste: Remove the safe ones now"). Coordinator `05f096d2`. Three workers in parallel on disjoint files, one candidate. Read `research/daemon-alloc.md` section 5 (the table, your rows) and, for 025-43, the `wastefix` layer in `research/probes/daemon-alloc/options.mjs` (a guide against the 0.1.735 bundle, not product code). Nothing a user or agent can observe may change: if a skip would change a stored row, a returned value or a time some reader uses, stop and tell the coordinator with the case. The findings say the saving is below run-to-run drift: report statement and call counts before and after, never a speed-up.

Shared rules for all three: every memo names in a comment what invalidates it, and a test changes that input and sees the work done again. State the memory each memo holds and how it is bounded. No new `await` before a state read; any read moved or added gets a pin. `test/harness/work-per-call.test.ts`: do NOT edit it (the coordinator lowers its limits once, after integration); run it and report its counts, before and after your change. Read-moment pins (`test/verdict/read-moments*.test.ts`, `test/cli/commit-side-pins-proof-moments.test.ts`) pass unchanged or name the new read.

## 025-43: the store's repeated writes (rows 4, 9, 13, 14)

Owns `src/core/store/codec.ts`, `src/core/store/repos/results.ts`, `src/core/store/repos/test-files.ts`, the one file that sets `PRAGMA busy_timeout` again to the same value (find it: `idle-checkpoint.ts`, `held-connection.ts` or another; say which and why), new `test/store/repeated-writes.test.ts`. First edit: `ensureCheckId` keeps ids in a `WeakMap<Connection, Map<string, number>>`, no `INSERT` or `SELECT` on a hit. Row 9: skip the touch when this connection touched the key within the hour (`last_used_at` rule in `results.ts`). Row 14: before rewriting, list every reader of `test_files.updated_at` and `updated_by`; if any reads them, keep the write and report. Named tests: "a new connection inserts again", "the hour passing touches again", "two daemons on one store at once" for 4, 9 and 14 (two connections to one store file, interleaved).

## 025-44: import walks (rows 1, 12)

Owns `src/core/store/import-edges.ts` (`writeImportGraph`, `encodeImports`) and new `test/store/import-graph-repeats.test.ts`. Row 1 lead, to keep memory near zero: per test file keep a hash of the last serialized walk and the key it was stored at, and on an equal hash copy the bytes with `INSERT ... SELECT imports FROM test_file_imports WHERE` that key, falling back to `encodeImports` when the row is gone; measure the memo on Squeal's own suite (about 2,600 test files). Row 12: first show with a test whether today's `DELETE` ever removes a row when the key did not change (another worktree's row, a removed worktree); skip it only if never. Named tests: a changed walk is compressed again; two daemons on one store leave today's rows.

## 025-45: `observed.ts` hashes (row 7)

Owns `src/core/keys/observed.ts` and new `test/keys/observed-hash-memo.test.ts`. Find the hash site with 99.4% equal inputs; memo by the full input (or a bounded last-input memo per site), with a stated bound. Named tests: equal input hashed once, a changed input hashed again, outputs byte-equal.

Done when, each row: its named tests, on Node 26 and 22.19, `squeal status --wait 60000 <changed paths>` read. Direct runs `timeout 300 pnpm exec vitest run <paths> --maxWorkers=2`, then `PATH=$HOME/.nvm/versions/node/v22.19.0/bin:$PATH`. No `pnpm run build`, no edit to `docs/board*` or `squeal.config.json`, no start, stop or signal to a daemon outside your worktree. Final message: decisions not settled here, counts before and after, memory per memo, every state read added with its pin.

Use /worker.
