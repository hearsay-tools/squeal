# beta.19: PASS

Candidate `0553e0c2917c022ed3b51529e6b9586ea027b1e9`, base
`a8a73318ccc417cc7ff82c0506b65e03ab5ec7b2`. **Zero beta blockers; five notes.**
Verdict uses the four blocking outcomes in `origin/main:docs/process.md` 6d.

## Verification

Every Git command used `GIT_NO_REPLACE_OBJECTS=1`. HEAD matched; initial tree clean.
`pnpm install --frozen-lockfile`, lint, typecheck and build: exit 0; no tracked
build drift. Lint had three warnings and two infos in unchanged tests.

From `rust/`, `~/.cargo/bin/cargo test --locked -j 5`:

| Additional arguments | Actual result |
| --- | --- |
| `-p squeal-cli --test cli daemon::restart::waiter::late_end -- --test-threads=1` | 8 passed, 99.45 s |
| Same tests over beta.18 production and bundles, candidate test helpers only | 6 failed, 2 passed, 333.53 s |
| `-p squeal-daemon --test hook_protocol waiter_lock -- --test-threads=1` | 9 passed |
| `-p squeal-hooks --test hooks exchange -- --test-threads=1` | 11 passed |

Further focused runs on the clean candidate:

- `-p squeal-cli --test cli daemon::restart::waiter:: -- --skip late_end --skip resumed --test-threads=1`:
  **5 passed**, 12.88 s.
- `-p squeal-daemon --features dev-harness --lib a_late_claude_end_leaves_the_fast_stops_end_alone -- --include-ignored --test-threads=1`:
  **1 passed**, paired Node 26.13.0 / 22.19.0, 0.90 s.

The red cases failed waiting for the missing end/wake, as claimed by the worker.
A throwaway probe reproduced note 1 in 3.72 s with production unchanged;
removed afterwards. Rust runs used pinned 1.100.1.
Lock/codec runs had the probe or draft present: supplemental, not clean-tree
gate evidence. Baseline setup needed matching bundles; reusing its Cargo target
also left beta.18 stamps in follow-ups. Those runs were stopped and excluded.
CLI, daemon and wire artifacts were cleared; final stamps are beta.19.
Squeal's Rust path wait returned exit 3: no covering test closure. Its automatic
package smoke failed against the reused artifacts. After restoring the candidate,
its binary-path wait timed out: five package test files still queued. Those
results remain unverified; no manual TypeScript tests were run.
No full suite or benchmark ran; 6d replaces the stable benchmark gate.

Exact-SHA CI: packages and private-material passed; Rust ARM passed. Rust x64
failed in unchanged Codex launch tests `slow_record_cannot_invalidate_fast_during_git`
and `slow_enters_during_fast_record_grace_before_end` (run `51269665144`);
cause unverified here. Rust parity passed; CI and macOS Rust were still running.

## Notes

1. **Proven race**, `rust/crates/squeal-cli/src/hook/provider/late_end.rs:59`.
   Hold the late `EndTurn` admission after the `.going` check. Complete main
   `PreToolUse(Bash)` while the turn is open, then release admission. The stamp
   has not changed: the working session becomes idle and its waiter emits the
   gated failure with exit 2; three batches give no replay. This violates CC3's
   turn state, but proves no lost/duplicate alert or interrupted work.
   `docs/specifications/012-claude-code-adapter/spec.md:86` records that Claude
   queues this output until the tool returns. My initial blocker classification
   was corrected. Fix: order activity renewal against the end
   commit; retain this barrier case with a long tool. Reproducer: task artifact
   `825923b1-ced8-4520-bb4f-c3c7d0691647`.
2. **Plausible**, `late_end.rs:44`, `waiter_lock/going.rs:39`. Wall-clock steps,
   rounded mtimes and Linux's 10 ms process-start uncertainty can misorder
   activity against estimated birth. Suspend and these clock/filesystem cases
   were source-reviewed, not exercised on the shared host.
3. **Plausible**, `late_end.rs:15`, `hook/provider.rs:393`. Another plugin can
   continue a Stop without a new Squeal hook during generation. Conversely,
   death between renewing `.going` and printing can suppress recovery of a
   lost Stop. Neither harness schedule was exercised.
4. **Proven from source**, `hook/provider.rs:389`. A lock loser joins the
   recorder: normally about 2.25 s; an absent daemon/unreadable store can retain
   lockless losers until their original deadline. Repeated Stops can accumulate
   them. They hold no waiter lock and gain no longer hour budget.
5. **Proven from source**, `hook/provider.rs:375`. Unknown sessions create a
   mark before registration; cleanup only visits departed consumers
   (`waiter_lock/cleanup.rs:13`). Never-registered sessions can leave empty files.
   File errors stay silent; slow calls spend the existing hook budget. Slow or
   read-only filesystem behavior and hook latency remain unmeasured.

## What fits

Turn/transaction guards preserve an existing end. Restart and session
separation passed. Subagents are excluded; prompt/resume/clear stamps and compact
activity fence old recorders. Busy/Starting retries never launch; absent consumers
are not recovered. Main Claude accepts only `EndTurn(false)`; guarded Stop
already gives the same sender an end operation.

The runtime `.going` file is outside strict store inventories; current,
beta.18/older, stable 0.1.812, installer and rollback validators tolerate it.
Registered departure/expiry removes it; no-follow, inode, owner, mode and link
checks protect writes. No damage or rollback break found by this source audit.
Worker/product patch IDs match. Stamp `0553e0c291` contains version substitutions,
corresponding pins/assertions and built plugin versions only.
