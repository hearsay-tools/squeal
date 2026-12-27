# Beta.7: a pending idle waiter through an explicit stop (032-451)

2026-12-21. Researcher for row 451. Target: staged `f5d84456cf`
(`0.2.0-beta.7`, Linux x64 package sha256 `5c7d131c…4828c`, staged
`install.sh` sha256 `c37154c3…`) against stable 0.1.812
(`squeal--v0.1.812`). One disposable Boat, local runners only: no pools,
guests, provider, account or live installation. No product code changed.

## Answers

| # | Question | Answer | Tag |
|---|---|---|---|
| 1 | Is r12 specific to an explicit worktree stop? | No. Any end of the daemon incarnation ends the native waiter: `squeal stop`, SIGKILL, or a stop with no restart. | verified by experiment (stop, kill, stop-only); other exits (step-down, idle exit) inferred from code |
| 2 | Regression in normal operation? | No. Without a daemon change, native woke the idle consumer once, 2 of 2, as stable did. | verified by experiment |
| 3 | Regression in recovery? | Yes, against stable 0.1.812. Stable's waiter survives the stop or crash and wakes once after restart. Native's exits silently. After an orderly restart, the failure waits for the next prompt or tool boundary. After a crash, see question 6. | verified by experiment |
| 4 | Did beta.6 behave the same? | Yes by code. The native waiter path did not change between beta.6 (`6378196b52`) and staged. | read in source code; not run |
| 5 | Can a fresh poll against a ready replacement serving the same consumer keep every fence? | Viable in principle with the existing pieces, under the conditions below. | read in source code, inferred |
| 6 | (found on the way) Does native redo a run that a crash interrupted? | No. After SIGKILL and `squeal start`, the in-flight test stayed unrun 45 s later, 2 of 2. Stable reran it, 2 of 2. A separate defect from the waiter, under 397 (held). | verified by experiment |

## Probe

A throwaway driver, kept outside the repository, reused the 433 driver's
`host.py`, `stable-home.sh` and `make-fixture.sh` with `GATE=1`. Each case used
a fresh HOME/XDG and fixture. Native cases ran the staged installer over
the stable home with a stub `claude` on PATH. Without the stub the installer
leaves the stable hooks in place, and a first run that way was discarded.
Each case had one attended session
(`CLAUDE_CODE_SESSION_ATTENDED=1`, entrypoint `cli`) and followed these steps:

1. SessionStart, then wait until the daemon lists `test/title.test.ts`.
   Stable runs that skipped this wait put the edit into the lookup-only
   baseline and were discarded.
2. Close the gate, break `src/title.ts`, send PostToolBatch, and poll
   `status --full` until title is running.
3. Send a silent Stop, which arms the waiter. Read the store's `turn:` row
   and consumers read-only.
4. Do the case's action. Release the gate. Wait 45 s for the waiter.
5. Run `status --wait`, then PostToolBatch, SessionEnd and `squeal stop`.

| Case | Stable 0.1.812 | Native beta.7 |
|---|---|---|
| No stop (control) | exit 2 naming title, 2/2 | exit 2 naming title, 2/2 |
| `squeal stop`, then `squeal start` | exit 2 naming title 0.2 s after release, 2/2 | exit 0 0.1 s after the stop, 3/3. Title ran and failed. The failure arrived at the next PostToolBatch. |
| SIGKILL daemon, then `squeal start` | exit 2 naming title 0.2 s after release, 2/2 | exit 0 0.2 s after the kill, 2/2. Title had no result 45 s later. |
| `squeal stop` only | waiter stayed armed until SessionEnd | exit 0 0.1 s after the stop |

In every native restart case the consumer row survived. So did the idle
turn, with `testFiles` `test/title.test.ts` at the same key. Nothing
departed. Only the orderly restart preserved the pending work. The r12
Boat timeline matches that orderly restart:
the waiter exited 0 30 ms after its stop, and the failure arrived at the
next batch about 60 s later.

## Why: read in source code at `f5d84456cf`

- **Stable** (`src/harness/shared/waiter.ts`, `src/core/delivery/delivery.ts`
  `waitForDelta`): the waiter re-reads the store every poll interval. It
  never needs the socket. It ends only on timeout, abort, a lost lock race,
  or an unregistered consumer. `squeal stop` unregisters no consumer. The
  only unregister call is at-end and expiry (`session-rows/at-end.ts`,
  `expiry.ts`). The TS waiter files are identical at the staged SHA.
- **Native**: `squeal-cli/src/hook/provider.rs` `Event::Wait` admits one wait
  on the owner it connected to. The poll loop in `invocation/` keeps that pin:
  "Keep the original server pin across operations"
  (`invocation/native/NOTES.md`), and "Treat Miss as unavailable, not
  silence". The waiter lock notes say "Pin the first generation, server and
  engine registration. Do not follow a replacement or restart grace on the
  service side" (`waiter_lock/NOTES.md`). A lost connection fails the poll.
  The hook exits 0 with nothing printed and keeps the lock file, correctly
  not treating this as departure.
- **beta.6**: `git diff 6378196b52 f5d84456cf` shows no change to the
  `Event::Wait` branch of `provider.rs`, `invocation/` or `waiter_lock/`.
  The `provider.rs` diff adds only bind and SessionStart handoff (032-356,
  032-384). `drive/idle.rs` adds only the JS History wait. So beta.6 already
  ended the waiter with its daemon.

The specs: 012 CC3 has the waiter block "on the daemon" until the consumer is
idle with news. It names expiry, the next prompt and Stop as the re-arm
points. It says nothing about a daemon restart. 011 C9 makes stop and
step-down the daemon's affair and leaves consumers registered. 032 D15
requires parity of lifecycle and side effects, and exact parity when a
consumer's needs are in doubt. Neither the 032 spec nor its status records an
approved difference for this. So the native behaviour is a parity
regression, in recovery only.

## A fresh poll on a ready replacement (read in source code, inferred)

Two cases must not be confused:

- **A replacement consumer.** A new SessionStart, or re-registration after
  end or expiry, gives a new generation in the store. The waiter must not
  follow it and must not get a new registration grace.
- **A new daemon incarnation serving the same durable consumer.** The
  consumer row, its generation and the `turn:` record survive (the probe
  above). Only the in-memory continuation is lost.

The pieces for the second case exist:

1. **No spawn.** `socket::ping` (`socket/client.rs:46`) returns a validated
   `Pong` with an `incarnation` and starts nothing. `launch::ensure_live`
   (`launch/mod.rs:262`) does start a daemon, so it must not be used here.
   Re-poll only when the pinned owner's poll failed while the last reply was
   `Pending`, and only after `ping` returns a Ready owner with a different
   incarnation. Retry the same incarnation or an unreadable ping as today,
   meaning a silent exit. Never retry after an `Answer`.
2. **Original budget.** The daemon builds the wait's clock from the hook's
   `started_ms` (`service/hooks/drive/clock.rs:14`). `Authority::wait` takes
   "the original entry budget" (`receipts/waits.rs:37`). Resend the original
   `started_ms` and `timeout_ms` and the deadline does not move. Skip the
   10 s registration-grace loop in `provider.rs`.
3. **Same consumer and turn.** Re-read `plan::observed` (a store snapshot)
   and require the stamp to equal the pinned one, both generation and turn.
   Admit with `Prior::Expected(original)`. A different generation is a
   replacement consumer. A different turn means a prompt or a committed wake
   intervened. Either way, exit silently.
4. **Same worktree and idle selection.** Use the retained admission location
   and scratch. The idle files and keys come from the durable `turn:` row,
   and D15 032-415 already requires that exact-key obligation to survive a
   restart.
5. **Receipt fences.** The old `Authority` is gone with its process. The new
   owner's `Authority::wait` enforces one idle continuation per consumer, so a
   live old owner, or a second waiter, is refused. Only `Pending` re-polls, so
   no unvoted answer is outstanding and a lost vote cannot duplicate a wake.
   Keep the `WaiterLock` held across the gap: absence is not proven.
6. **Engine.** A Ready owner without an engine is History. A Claude `Wait`
   there is refused (`drive/idle.rs` `run`), so the waiter exits silently as
   today. That is acceptable, not a wake.

Open points: what the timeout touch does when no daemon serves at the
deadline (stable writes the store directly; native's touch is a guarded
service write), and whether admission accepts a resent Prepare carrying the
original `started_ms`.

## Recommendation

Treat the waiter as a **beta.7 opt-in parity gap, not a data-loss bug**,
after an orderly stop. The failure is kept and reaches the agent at its next
prompt or tool boundary. But an attended idle agent is not woken, which
stable does. Hardening is the bounded re-poll above, in `provider.rs` and the
invocation poll, with no daemon or store change. If it is deferred, record
it as a named D15 difference.

Treat the **crash case as a separate blocker candidate for triage**. After
SIGKILL, native neither wakes the agent nor reruns the interrupted test.
Under lookup-only, status says "never run at this key … nothing queued it",
so no later boundary delivers it either. Stable reran it. The coordinator
places this under 397: a running claim at crash, before retirement. It is
not 416, an edit recorded but never scheduled, because here the edit was
scheduled and running. 397 is held and not integrated in `f5d84456cf`. This
is not the waiter.

Each kill case sent SIGKILL to exactly one PID: the daemon process holding
`store.sqlite`. Native: `squeal --serve-live-inherited`. Stable:
`squeal main daemon`. The probe never signalled runner children or hooks,
and it did not record whether runners died with the daemon. The title row of
`test_file_keys` (key `b0da25fd…`, revision 1) gives the claim at each step:

| Step | Native stop (n-stop-4) | Native kill (n-kill-3) | Stable kill (s-kill-4) |
|---|---|---|---|
| After the Stop hook | `pending=running` | `running` | `running`, one open `runs` row |
| After the daemon ends | `queued` | `running` | `running`, the row still open |
| After `squeal start` | `running` | NULL, no run | `running`, a second open run |
| 45 s after release | NULL, FAIL current | NULL, no result | NULL, FAIL current, waiter exit 2 |

An orderly stop hands `running` to `queued`. After a crash both builds hold
the same `running` mark. Stable's start reruns it. Native's start clears it
without queueing. Stable also leaves the killed daemon's `runs` row open
(`end_state` NULL) to the end of the case.

Smallest check for each correction, on the installed package:

- **Waiter.** An attended waiter armed over one gated pending test. Do
  `squeal stop` plus `squeal start`, and SIGKILL plus `squeal start`. Expect
  exactly one exit 2 naming the test and no repeat at the next PostToolBatch.
  Negatives:
  - SessionEnd and a new SessionStart before the restart: silent.
  - `stop --until-start` with no start: no spawn, no wake, lock kept until
    the deadline.
  - An old owner still alive: no second continuation.
- **Crash.** The same fixture with SIGKILL during the run and no waiter.
  `status --wait` must show a current FAIL without `squeal retry`.

## Sources

- `git show 7746c072a4:docs/specifications/032-rust-core/tasks/beta-7.md`,
  section 451. 012 CC3, 011 C9 and 032 D15 at `f5d84456cf`.
- Stable: `squeal--v0.1.812` `src/harness/shared/waiter.ts`,
  `src/harness/shared/hook.ts` `isRegistered`, `src/core/delivery/delivery.ts`.
- Native at `f5d84456cf`: `rust/crates/squeal-cli/src/hook/provider.rs`;
  `rust/crates/squeal-daemon/src/` `invocation/native/NOTES.md`,
  `waiter_lock/NOTES.md`, `invocation/plan.rs`, `socket/client.rs`,
  `launch/mod.rs`, `service/hooks/drive/{idle.rs,clock.rs}`,
  `receipts/waits.rs`. beta.6 is `6378196b52`.
- 433 inputs (read-only, not committed): the r11 and r12 gated evidence
  `events.jsonl`. The probe's raw logs stayed on the disposable Boat, which
  was deleted.
