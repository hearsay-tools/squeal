# Beta.5 follow-up: R4 stress (2026-12-21)

Read 032 D15, 011 C6 and C15, and the two `2026-12-21-*6f326fb8652b-default-*` benchmark folders. Both schedules failed. In `-2`, see Rust stress, `session-wt4.jsonl` around steps 18–20 and Stop. Six busy waiters cost about one CPU core. Keep the two-second hook cap, the wait deadline, the complete freshness proof, the TypeScript contract and the benchmark unchanged. Heavy checks only on disposable Boat, after reading the notes. No live changes. Commit locally only. Parent owns `@hooks`, provider runs and CI.

## Broad wait (repair 3, counting even the earlier queue fixes)

Use /worker. Own `rust/crates/squeal-cli/src/status_wait/` and its CLI tests. One owner can bound every repeated expensive poll in `execute` without changing the engine. Replacing the earlier fixes would lose the live phase and manual-work safeguards: they establish what to wait for, not how often to look. Bound work for the whole pending wait, not just for `core.ts`. Keep fast initial reads, short waits, startup, promotion, pagination, rekey and final reads correct. Avoid a longer blind interval at the deadline, caching a verdict or busy retries on moving cuts. Prove excessive repeated work before fixing; show a meaningful reduction for a long pending selection and no early exit. Test deadline edges, 9/62 and mixed manual cases, fmt and Clippy. Report constraints before widening. No scheduler or daemon edits.

## Post-edit delivery (repair 1 for busy reads)

Use /worker. Own the native daemon hook read/drive path and its tests only. Prove why an immediately following edit repeatedly leaves already owed recovery news undisclosed until Stop (0/133 productive immediate post-edit hooks does not prove which branch). Reproduce with a real edit and prior owed news, identify the refusal and report before patching. If a bounded readiness repair is proven, use only a fresh confirmed cut, within the original deadline, no sleeping with a lease or writer, no duplicate votes. Test fail then recover with next edit, movement, timeout and no stale or lost notice; fmt and Clippy. No expansion into scheduling, text, policy, protocol or a new wait contract. If the delay is required, report evidence instead of editing.

## Early challenge (analysis)

Use /reviewer for a non-verdict early challenge. No product edits. Trace the two proposed repairs against 032 D15, delivery receipts, time budgets and concurrent edits. Identify the smallest counterexample/test for each, and flag anything that needs human approval. Send actionable cases to the parent promptly. Commit only `reviews/beta-5-r5-early.md`. This is not the final candidate review.

## PostToolBatch outer deadline (repair 2, counting Stop)

Use /worker. Check the seven PostToolBatch overruns in the R4 `large`
run. Trace `rust/crates/squeal-cli/src/hook/mod.rs` through the native
watchdog. Own only this CLI hook entry and CLI daemon hook tests. Prove
the outer budget problem with a blocked real hook, and reserve launcher
and teardown time as Stop does if supported. Keep the 2 s host contract,
normal delivery, deadline propagation, lost-vote safety and every other
budget. No daemon or status-wait changes, no early-success workaround.
Check a real successful registration and owed transition as well as a
blocked endpoint, the affected tests, fmt and Clippy. If the missing
SessionStart (wt5 registered at the first PostToolBatch instead) is a
separate issue, record that limit; no speculation or wider work. No push.
