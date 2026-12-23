# beta.19 r2: FAIL

Candidate `28c9668b3048579c2b114d648854f9802febcb71`, base
`a8a73318ccc417cc7ff82c0506b65e03ab5ec7b2`. **One beta blocker.**
Classified against `origin/main:docs/process.md` 6d.

## Verification

HEAD matched; initial tree clean. Every Git command used
`GIT_NO_REPLACE_OBJECTS=1`. From `rust/`, prefix
`~/.cargo/bin/cargo test --locked -j 5`; all used `--test-threads=1`:

| Remaining arguments | Actual result |
| --- | --- |
| `-p squeal-cli --test cli daemon::restart::waiter::late_end` | 15 passed, 149.45 s |
| `-p squeal-daemon --test hook_protocol waiter_lock` | 9 passed, 0.27 s |
| `-p squeal-hooks --test hooks exchange` | 11 passed, 0.03 s |
| `-p squeal-daemon --features dev-harness --lib a_late_claude_end -- --include-ignored` | 2 passed, 1.32 s; paired Node 26.13.0 / 22.19.0 |
| `-p squeal-cli --test cli daemon::restart::waiter:: -- --skip late_end --skip resumed` | 5 passed, 12.45 s |

These 42 tests ran on the clean candidate. Two removed probes below assert the
broken outcome. The first added a production scheduling barrier; the second
changed tests only. One redundant run before restoration is excluded.
R1's six-of-eight red proof stands; no new baseline run.
Squeal's Rust path wait returned exit 3, no covering closure; 151 package test
files were unknown, zero known failures. No full suite, benchmark or manual
TypeScript checks. Exact-SHA CI and the isolated package/rollback check remain
coordinator-owned, unverified here.

## Blocker: an idle session can lose its only waiter

**Proven**, `rust/crates/squeal-cli/src/hook/provider/handoff.rs:142` and
`rust/crates/squeal-daemon/src/invocation/exchange.rs:163`.

After a late end, activity makes the old waiter leave quietly. A new Stop of
the same durable turn can lose its flock before that exit. Its contender needs
a notice, but `handoff.rs:48` publishes one only for an adjacent turn. Both
processes exit with the session idle and the lock free. A failure then has no
waiter to wake; the next batch tells it once.

Two controlled orders reproduced this:

- Pause after `resume_wait` decides activity requires exit. A cut-off tool hook
  left its mark without resuming the durable turn. Run a successful fast Stop
  and its contender, then release the old waiter. Both exit before the gated
  failure. Probe `reviewer_same_turn_stop_during_quiet_exit`: 3.88 s.
- Hold an offered Wake, run the tool hook, then hold the old waiter's negative
  vote. The held report itself refuses the tool's resume; no second freeze is
  needed. The next Stop cannot deliver through that report, and its contender
  exhausts its second while the old process retains the lock. Release the vote:
  both exit, no wake, news still owed. Test-only probe
  `reviewer_suppressed_wake_keeps_the_lock`: 5.02 s.

The Pending window normally contains only teardown after `handoff.rs:142`;
its duration was not measured. `exchange.rs:136` sends Cancel, bounded to
100 ms, then rechecks in `resume_wait`. The answer check at :163 retains the
Report through its negative vote. `invocation/native/controls.rs:76` allows
two seconds; the contender allows one. Taking the freed flock without a notice
still refuses admission (`waiter_lock/notice.rs:49`).
On first admission, `hook/provider.rs:386` can also join its recorder after
deciding silence while retaining the waiter lock; the usual 2.25 s sleep
can therefore outlast a contender.

**Blocking under 6d:** this is worse than beta.18 for the first order. Beta.18
misses the initial end, but retains its Pending waiter. The later successful
fast Stop records idle, so that waiter can report the subsequent failure.
R2 discards it and strands that successful Stop. Fixing more initial losses
does not remove this regression.

The proposed smaller repair closes the Pending order: retain the lock, skip
admission while activity is true, and use the existing pause. `stopped()` then
allows the same waiter to ask again; a changed turn still uses `displaced`.
Keeping the committing fence and the output check preserves the r1 repair.
It does **not** close the terminal-answer order, which never calls
`resume_wait`. Cover that negative-vote exit too, without rearming a waiter
whose output was actually printed or whose write was rejected.

Reproducers:
[quiet exit](/p/squeal/tasks/0ee4f82a-2d86-4e62-99f1-edf992919f2f/files?artifact=b5fa5245-8d19-413b-bbe2-bd94a506a3ef),
[negative vote](/p/squeal/tasks/0ee4f82a-2d86-4e62-99f1-edf992919f2f/files?artifact=c482a068-0d87-4f50-a8ff-56880e164e3e).

## Notes and settled checks

- **Source-proven edge**, `hook/provider/late_end.rs:94`: Linux BOOTTIME removes
  wall-clock, mtime and suspend errors. Proc's 10 ms floor can withhold a needed
  fallback. Startup/resume hooks rewrite old marks; marks carry no boot identity.
  Missing startup hooks, different time namespaces and macOS delayed entry are
  untested.
- **Plausible**, `waiter_lock/going.rs:82`: an older recorder paused after its
  activity check can overwrite a newer same-turn Stop's `.late`. No ordering
  or lock prevents that. Keep this mark from moving backwards. No stress run.
  Unreadable `.going` withholds late admission and suppresses a matching waiter;
  unreadable `.late` disables suppression instead (`going.rs:95`).
- **Source-proven lifetime**, `hook/provider.rs:389`, `late_end.rs:44`: one
  recorder per Stop inside that waiter process, including lock losers. A next
  main hook retires older ones at their next check: normally within the initial
  2.25 s sleep or a two-second attempt plus 500 ms pause. Working turns retain
  a recent burst. Without later hooks and with no daemon, losers can accumulate
  to their original hour deadlines. No extra flock or renewed deadline.
- R1 notes 3 and 5 remain, `late_end.rs:15`, `hook/provider.rs:375`: another
  plugin continuing without a Squeal hook is invisible; death between marking
  and printing can suppress recovery. Unknown sessions can leave marks.
  Disk failures stay silent and slow calls spend the existing watchdog budget;
  hook latency and read-only filesystems were not measured.

The admission/commit barriers close r1's race. The in-flight Wake test and
`settlement/mod.rs:101` confirm that refused news stays owed and reaches the next
batch once. Restart, session separation, expiry and ordinary handover passed.
Both marks remain outside strict inventories; the prior compatibility/rollback
audit stands. Registered departure removes both. No file damage found.

`Cargo.toml` adds rustix's time feature, no new dependency. Only main Claude
accepts integer `EndTurn`; beta.18 rejects that harness/event before mutation.
It grants no sender authority beyond that sender's existing guarded Stop.
Original and repair patch IDs match the supplied worker commits. All 43 stamp
paths contain version substitutions, pins/test vectors or built versions only.

The two r1 CI `Unavailable` failures do not traverse the new CLI provider,
recorder or exchange checks. `launch/entry.rs:207` and `launch/steps.rs:66`
dispatch private `RecordWait` directly through unchanged
`service/hooks/prelude.rs:70`; neither supplies Claude `EndTurn`. Their original
cause remains unverified. No retry or stress run used to erase them.
