# beta.20: FAIL

Candidate `600560186c945a3aec08cb52989f12445911db4d`, base
`28c9668b3048579c2b114d648854f9802febcb71`. **One proven beta blocker.**
Verdict follows `origin/main:docs/process.md` 6d. Row 510 as a whole
must not land yet.

## Verification

HEAD matched. Every Git command used `GIT_NO_REPLACE_OBJECTS=1`.
From `rust/`, prefix `~/.cargo/bin/cargo test --locked -j 5`;
all runs used `--test-threads=1`:

| Remaining arguments | Actual result |
| --- | --- |
| `-p squeal-cli --test cli daemon::restart::waiter::late_end` | 18 passed, 187.15 s |
| `-p squeal-daemon --test hook_protocol waiter_lock` | 9 passed, 0.28 s |
| `-p squeal-daemon --test daemon_service invocation::` | 31 passed, 3.36 s |
| `-p squeal-cli --test cli daemon::restart::waiter:: -- --skip late_end --skip resumed` | 5 passed, 12.34 s |

These 63 tests ran on the clean candidate. Two temporary test-only probes
passed in 14.97 s: a negative vote held beyond offer expiry still delivered
once; rejected output after resume left news owed and never rearmed.
The blocker probe below passed asserting the broken outcome, 4.87 s.
A preliminary prompt variant stopped on my wrong one-turn expectation:
delivering news at a prompt advances twice. All probes were removed.

Squeal's Rust path wait returned exit 3, no covering closure. Its background
status reported two unrelated TypeScript hook-latency assertions at exactly
80 ms, and 34/2913 files not current. No retries, full suite, benchmark or
manual TypeScript checks. Exact-SHA CI and the isolated package/rollback
check remain coordinator-owned, unverified here.

## Blocker: a slow refusal reply strands the next turn

**Proven**, `rust/crates/squeal-daemon/src/invocation/exchange.rs:143`,
`invocation/native/controls.rs:90`, and
`rust/crates/squeal-cli/src/hook/provider/handoff.rs:135`.

After a late end, a tool hook silences an offered Wake. The daemon accepts
its negative vote, but the reply is delayed. While the old waiter retains
the lock waiting for that reply, a batch delivers the owed failure and
advances one turn. A successful fast Stop records idle. Its waiter exhausts
the one-second contender window. Release the old reply: `resume_wait`
publishes the displacement notice too late, then leaves. Both waiters
exit, with the session idle and the lock free. Later news has no waiter.

Only the old waiter's acknowledgement must be slow, longer than the
contender's second. The daemon answers the batch, fast Stop and contender
normally. No frozen daemon is needed at this point. The initial end must
have been lost; refusal or request loss suffices. The held Wake merely
orders the concurrent tool before the output check.

This blocks under 6d: a completed Stop loses future idle alerts. Beta.18
has no late end here, so its original waiter stays Pending; that batch
does not advance the open turn, and the later successful Stop can still
use the original waiter. This comparison is from source.

The test-only relay reproducer asserts the successful batch, adjacent turn,
successful Stop, both quiet exits, idle state and free lock:
[probe patch](/p/squeal/tasks/0ee4f82a-2d86-4e62-99f1-edf992919f2f/files?artifact=82044313-0f48-4ab9-85af-c90bb61b2ad7).

**Proposed repair, source judgment:** bound this unprinted-Wake refusal to
100 ms, then resume regardless of its acknowledgement. With responsive
owner lookup, 100 ms plus an initial 250 ms LOOK leaves about 650 ms of
the contender's second. It closes this order and keeps both r2 same-turn
repairs. It is not a bound on all other work in `resume_wait`.
A lost vote leaves the offer owed until expiry, at most five seconds.
A late vote cannot reject a newer offer: `receipts/reports.rs:140` checks
the exact report ID and deadline before `vote` can remove it. Preserve
the existing handling once output was attempted. The repaired SHA still
needs its own review.

## Notes and settled checks

- **Source-proven inherited bounds**, `hook/provider/handoff.rs:128`,
  `hook/provider.rs:138`, `invocation/native/mod.rs:194`, and
  `invocation/native/controls.rs:45`: owner Ping/Stats, admission or Poll
  can each hold the waiter past a contender's second. A selectively slow
  request/reply can coexist with successful hooks; a wholly frozen daemon
  also prevents those hooks succeeding. These paths exist in beta.18.
  Their analogous handover risk is a note, not another blocker here.
- **Source-proven lifetime**, `handoff.rs:124`: a silent waiter checks the
  durable stamp before suppression. A changed turn uses displacement;
  departure or committed expiry removes its pin. Unreadable state waits.
  It reads every 250 ms, then 750 ms after ten seconds, even with a healthy
  daemon. It retains its own original deadline. A later same-turn Stop
  does not buy another hour; beta.18 has that deadline too. No long-run
  cost measurement. `hook/provider.rs:389` frees the lock before joining
  the recorder; losing recorders can still live to their own deadlines.
- **Source-proven blocking lock**, `waiter_lock/going.rs:60`: only Stop
  waiters and recorder threads lock `.late`, across its read/write only.
  No daemon call or sleep holds it. A suspended holder or stalled disk can
  delay another waiter before it takes its waiter lock. Fast hooks write
  `.going` without that lock. The older-mark overwrite note is repaired.

Both r2 same-turn orders and first-admission case pass. Every Wake, first,
polled or resumed, crosses `exchange.rs:133` before output. Refused news
stays owed; actual output never enters this retry. The r1 committing fence
remains. Earlier clock, mark-read, invisible continuation and recorder
lifetime notes remain as recorded in `beta-19-r2.md`; none is reopened as
a new blocker. No file damage or rollback regression found.

The repair matches worker `810526e619`. All 43 stamp paths contain version
substitutions, version test vectors or built versions only.

## Round 2: PASS

Candidate `844e6ef79df9f19ce8bfad1ac65bb4e92081b37b`. **Zero blockers.**
This supersedes Round 1's FAIL. **Row 510 as a whole, beta.19 plus beta.20,
may land.** The inherited slow-RPC notes are not conditions for main.

Reviewed only `810526e619..1360286a36`, its identical shipping patch
`b79ae49f2f`, and the stamp. HEAD matched; initial tree clean. Every Git
command used `GIT_NO_REPLACE_OBJECTS=1`.

From `rust/`, prefix `~/.cargo/bin/cargo test --locked -j 5` and suffix
`-- --test-threads=1`:

- `-p squeal-cli --test cli daemon::restart::waiter::late_end::barrier::keeper`:
  5 passed, 25.33 s. Both earlier same-turn orders, first admission,
  recorder release and the delayed-refusal handover passed.
- `-p squeal-daemon --test daemon_service invocation::`:
  31 passed, 3.44 s, including output failures and ambiguous vote replies.

A removed test-only probe forced contention: pause the old holder after the
negative vote committed, park the contender while that holder still owns
the lock, then resume it without releasing the refusal reply. The old waiter
left, the contender held the lock, and the second failure woke it once.
Passed in 4.25 s; pause began 1.06 ms after the committed refusal.
[Probe patch](/p/squeal/tasks/0ee4f82a-2d86-4e62-99f1-edf992919f2f/files?artifact=edf31a28-82a0-42e8-9c6b-2638516f4675).

`exchange.rs:143` now uses `refuse()`, whose Ready-daemon call allows
100 ms. That closes the blocker without waiting for the two-second vote
timeout. Lost refusal still leaves news owed; its original report ID cannot
reject a successor. `native/controls.rs:76` still downgrades a positive
vote on cancellation and uses STEP, two seconds. The shared `vote` keeps
the same missing-report error, route checks and acknowledgement errors.
The short refusal has one caller, before output; real output never retries.

The new committed test proves delivery, not the precise overlap. Together
with this forced-overlap probe and the source bound, that is enough for
this review. A stronger committed timing test is not required for PASS.

Ping/Stats, Admit and Poll can still outlast a contender while other hooks
succeed. Those paths also exist in beta.18. They remain notes, with no
repair required before landing this row. All 43 stamp paths remain version
substitutions, version test vectors or built versions only.

Squeal's Rust path wait returned exit 3, no covering closure; background
status had zero known failures and 14/2913 files not current. No full suite
or benchmark run. Exact-SHA CI and package/rollback evidence remain the
coordinator's checks. No other blocker found in this delta.
