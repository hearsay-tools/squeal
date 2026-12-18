# Pre-Wave 11 WS3 R2: Main proofs, Edit confirmation and witness replay

**PASS `a85e29c5fb18b6e489fe035e964f43e2f7d4928b`**. 0 blockers, 0 should-fix, 0 nits. Both prior blockers closed. Reviewed `926eccefa7..a85e29c5fb`, including the guard split in `a24dd756a1..a85e29c5fb` and the preceding daemon feature change.

## Verification

- `export GIT_NO_REPLACE_OBJECTS=1; git rev-parse HEAD origin/cand/032-pre11-ws3-r2` returned the pinned SHA twice. `git status --short` and `git diff --check 926eccefa7..HEAD` empty. `git diff --stat 926eccefa7..HEAD`: 35 files, +1574/-125. Only `rust/crates/squeal-daemon` and two spec documents. No root `src/`, `plugins/`, lockfile, store contract or board change.
- `pnpm install --frozen-lockfile`, `pnpm run lint` (5,519 files, 3 warnings and 2 infos in unrelated tests), `pnpm run typecheck`: exit 0. `pnpm install --frozen-lockfile && pnpm run build` in an isolated `git archive HEAD`: exit 0, `diff -qr` against checked-in plugins empty. `pnpm run check:private`: OK, 3,018 lines in 58 files from `ca17ee71af`; empty local denylist skipped.
- `squeal checks` lists no Rust group. `squeal status --wait 60000 $(git diff --name-only 926eccefa7..HEAD -- rust)` at revision 0: `No verdict: Tests not listed: remote dormant`. **Unverified** by Squeal, not a pass. No corresponding Vitest selection. Used targeted Cargo tests, not a local full suite.
- In `rust/`: `cargo fmt --check`, `cargo clippy --locked --all-targets -- -D warnings` and `cargo clippy --locked --all-targets --features daemon-allocator -- -D warnings` exited 0 (Clippy 53.49 s and 38.88 s). `cargo tree --locked -p squeal-cli` and `cargo tree --locked -p <package> -e features` for CLI and daemon: existing rusqlite 0.44, daemon `hooks` enables `wal`, zero new crates. No `hooks` or daemon in the standalone CLI graph. No unsafe additions. Workspace `unsafe_code = "deny"` inherited.
- `gh run view <id> --json headSha,status,conclusion,attempt,workflowName,jobs`: all three at the full SHA above, attempt 1, `completed` / `success`. Rust `50271036562` (Ubuntu x64 and ARM, macOS 26), Rust parity `50271036786` (six jobs including both Node pairings), Private material `50271036649`.

`cargo test --locked -p squeal-daemon <target> -- --test-threads=2 <filters>` with `PATH` and `SQUEAL_NODE` on 26.13.0 and `SQUEAL_PEER_NODE` on 22.19.0, then reversed. **141 passed executions, 0 failed per order**. Counts are for the selected tests, not entire binaries.

| Target | Filters | Passed each |
| --- | --- | ---: |
| `--lib` | `test_news:: inventory::tests::scale:: writer::transaction::` | 11 |
| `--test hooks_and_settlement` | `test_news:: settlement:: receipts::` | 61 |
| `--test store_and_engine` | `inventory:: writer:: results::` | 24 (10 ignored) |
| same | `--ignored hook_read::live:: context_confirm:: registration::evidence::` | 9 |
| same | `--ignored hook_read::live_reads:: confirmation::` | 8 |
| same | `--include-ignored journal::peers:: journal::revision:: hook_read::first::fresh:: mixed_flight::races:: published::races:: inventory::linked_roots` | 28 |

`hook_read::live::` did not select the Edit cases. The corrected `live_reads` filter did. Supplemental probes below used test-only variations in a disposable archive, not changes to this candidate. No live user store or sandbox used.

## Blockers

None. [Prior B1 and B2](pre-wave11-ws3.md) are closed on this SHA.

## Should-fix

None.

## Nits

None.

## What fits

Paths below are relative to `rust/crates/squeal-daemon/src/` unless noted.

### B1 closed (proven): no Main epoch in apply

`writer/transaction.rs:64-99,146-209,252-375` binds an epoch only around a validated reader snapshot or the read-only guard. The scoped pin is gone **before** `job.apply`, including its first statement. `total_changes` serves post-job invalidation and accounting, not permission to reuse a proof. In `test_news/parity.rs::open_returning_cursor_cannot_reuse_a_pre_write_snapshot`, plain and guarded jobs both see one view after the first `RETURNING` row despite zero change-count delta. The read and independent scan agree on rows and digest. Both guards reject, before and after cursor exhaustion.

The writer installs its authorizer before BEGIN. In guard mode it allows reads, selects, functions, recursion and argument-free `schema_version` / `query_only` inspection only. `query_only=ON` also checks writes at execution. A denied preparation latches failure even if the callback catches the error. Normal exit restores mode and query-only state; unwind drops the pin and guard, then rolls back. The same-handle error/panic test checks a subsequent write before retirement can mask leakage. Failed cleanup after a commit retires the handle without replaying the job.

Supplemental `cargo test --locked -p squeal-daemon --test ws3_review -- --nocapture`: 1 passed. Through `Authority::immediate` with `CountHold`, swallowed errors from 11 batches: ATTACH, SAVEPOINT, RELEASE, ROLLBACK TO, `PRAGMA query_only=OFF; INSERT ... RETURNING ...; PRAGMA query_only=ON`, temp schema-version assignment, foreign-key assignment, CREATE TEMP TABLE, UPDATE, DELETE and INSERT RETURNING. Each reported `AuthorizationForStatementDenied` with query-only still on, rolled back and left holds at zero. A valid submission then advanced to one. This is a SQL boundary for the trusted callbacks in `writer/NOTES.md:36-40`, not permission to replace connection or transaction state from Rust.

`receipts/submission.rs:73-82`, `settlement/mod.rs:135-146` and `settlement/turn.rs:206-285` keep both stages in one immediate transaction. `Some` short-circuits on stale/moved inputs; `None` admits the effect. Consumer, revision, turn, slot and side checks remain in force. A held vote does not reproject.

### Main parity (proven for the exercised cases)

The same query-only Main observer samples `main.data_version` on either side of snapshot acquisition and validation. Reuse needs the same epoch identity, path, bound connection, active transaction and schema, without temp shadowing. Contention or a missing sample falls back to SQL. Changed writes, failed completion and shrink detach old epochs. A reader racing a peer commit can fill only its old epoch. The observer uses the existing scratch open and D5 validation path, not a live-store fallback.

`test_news/cache.rs:20-108` admits a successful bounded scan for the exact consumer pin and live evidence or history. It rereads the view and uses the new observation time. `context/external.rs:257` and `context/proof.rs` reuse inventory only for the admitted worktree and current proof only for matching evidence. Phase and external inputs are still projected. `test_news/parity.rs` and `tests/context_confirm/parity.rs` compare against uncached SQL, including consumer swaps, peer overwrite/healing, rekey, withdrawal, delisting, external commits, rollback, schema shadowing, old-reader races and identical refusals at 8,500,000 bytes or 2,049 files. No claim of exhaustive scheduling coverage.

### B2 closed (proven): phase-sensitive drafts require exact confirmation

`registration/evidence.rs:81-105,214-258` pins the idle ledger for queued files. Only a single Edit run ID may replace queued, keyed, non-current entries. After normalizing phase, tier and the running bit, equality still compares the ledger stamp, registration, policy, revision, withdrawals, growth, keys, closures and results. `hook_read/guard.rs:6-19`, `hook_read/mod.rs:311` and `hook_read/owner/projection.rs:34,67,109` opt in only for edited Tool news with a retained Holds proof that does not clear the last hold. Missing proof, opening and ordinary confirmation stay strict.

Both live `edited_post` tests passed in both orders. Silent dispatch confirms. The ended-merge draft saying `1 test file queued` gets `engine changed` while Running. A fresh projection says `0 test files queued, 1 running`. `service/hooks/drive/boundary/ordinary.rs:143-183` checks before offer or settlement, not at vote. Supplemental `cargo test --locked -p squeal-daemon --test store_and_engine -- --ignored --test-threads=2 edited_post` with prior liveness down: 2 passed per order, including a phase-independent spoken heartbeat recovery requiring a vote and the unchanged hold-end control.

Key/revision, withdrawal at unchanged revision, stamp, result, policy and disk movement remain refusals. The launch exception runs **after** real Confirm, not instead of it. `registration/drive/refresh.rs` still polls disk and forces shared refresh. The `2/2/3` paths are unchanged by inspection; no new timed probe counts were measured.

### Witness replay (proven): identical history inputs, no stored authority

`inventory/witness.rs:1-110` and `results/history.rs:75-130` retain only verified images. Replay compares the exact witness name and value (including body), freshly digests the run once per transaction, and consumes the same ordered `ROWS` projection through exact end. `sql_budget.rs:42-75` History framing matches: N/I/R/T, little-endian numeric bytes, u64 text length and raw bytes, no row marker. BLOB cannot replay and full verification rejects it. A mismatch falls back to full verification. IDs come from witnessed SQL rows. Retention caps are 64 KiB of cells per file, 8 MiB charged per batch and 2,048 images, not higher reader budgets.

`results/inventory.rs:81-153` removes delisted files first and reclassifies against today's key and pending state. `journal/batch.rs:31-69` still withdraws claims in the revision transaction before discovery. Replay skips a repeated hash, not the tests-first withdrawal, inventory publication or required restore. No D3/D5 schema, persistence or D15 surface change found.

## Inputs for the next wave

Keep validation and guard before uncached effects, and confirmation before offer. Preserve the existing reader limits and disk checks. **Unverified:** performance on this SHA. The coordinator's post-integration comparison is `size-l`, `ref`, `wt-3` with `--profile oxlint --steps 24 --repeat 3` against the WS1 baseline (Rust `96a60ba412`, TS `ace84ed8f3`). No speedup or new fixture refusal rate inferred from correctness tests.
