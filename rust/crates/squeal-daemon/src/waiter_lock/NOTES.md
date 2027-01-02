# Claude waiter exclusion (032-116)

Private scratch only. `waiter_lock` owns no clocks, database, socket calls,
engine admission or delivery. Exclusion is by clone, worktree, session and
agent, **not** by consumer generation. A replacement must not open another
lock while the waiter is in registration grace or winding down.

## Native caller (108)

- In `invocation::Provider::prepare` for the admitted Claude `Event::Wait`,
  validate the retained canonical root against the authorized `Scratch`.
  Build `consumers::Key::new(&worktree_id_of_real_path(root), session,
  "main")` from the lossless bounded session and the store layout helper.
  Not the current cwd. In the development harness call
  `waiter_lock::acquire(&scratch, &key)` **once**
  before registration grace. `Ok(None)` loses silently, `Err` is a fault,
  never permission to proceed. Keep `Some(WaiterLock)` on the provider,
  not in a local dropped on return from `prepare`.
- The **caller**, not `invocation` or the lock, owns pre-binding grace.
  Charge setup to the entry clock. Check cancellation and the original
  deadline. Poll proven registration absence at most every 100 ms for at
  most 10 s, bounded by `timeout_ms` and the host deadline. No busy loop,
  no writes or launch to create a consumer. The lock works even on a
  zero-byte initialized fixture. That is not a prior store: TS `withContext`
  returns silently without a store. Preserve that gate. Never turn a failed
  read into absence. Pin the first generation, server and engine registration.
  Do not follow a replacement or restart grace on the service side. Pass
  the original entry time into the registered wait (`stop::IdleWait` with
  the pinned turn). The driver polls rotating tokens, not registrations.
- Hold through polls, output and vote. `drop(lock)` or `lock.release(false)?`
  leaves a free file on timeout, wake or uncertainty. `lock.release(true)?`
  only on **proven** absence/departure, including exhausted unregistered
  grace. No removal on an ambiguous miss, lost connection or cancellation.
  The driver exit code does not prove departure. Timeout touch is a separate
  guarded service write. A kill releases the OS lock without running Drop.
- `receipts::Authority::wait(&pin, WaitKind::Idle, end, state)` enforces one
  registered idle continuation per consumer, not the file. Keep its original
  deadline, generation and turn through poll, claim and verdict. A dead
  caller's outstanding continuation can still block another until cancelled,
  revoked or expired. Acquiring a file grants no authority over a turn.

## Shipping Stop overlap (032-466)

`attempt` uses the same initial flock. Only a new attended Stop which lost
it can retain that descriptor for up to one second inside its original
budget. Pin the stamp and Ready owner/engine without launch. Unlock alone
never admits: even a probe, death or failed vote can release the lock.

Only a waiter that lost its admission or Poll before any Answer and reads a
confirmed adjacent turn in its own generation publishes a one-use `.notice`
before unlock, bound to the owner serving the root now (032-398).
The private, exclusive 0600 file holds only a digest binding the slot, marker
inode, daemon incarnation, engine, generation and next turn. No writes to
existing files. Another Stop must win the same inode, match and consume the
fresh notice under flock, and retain its exact stamp for its only Admit.
Mismatched contenders and state probes do not consume a later turn's notice.
Ordinary winners invalidate any notice before admission. Otherwise it can
remain beside the free marker until the next entry or proven departure.
Neither file is receipt authority. No change to Poll, Cancel or verdict.

## A lost owner (032-398)

Until an Answer arrives a waiter has printed and voted nothing, so a stop, a
crash, a refused Poll and a lost reply are one case. `resume_wait` keeps the
descriptor, original deadline, entry clock and pinned stamp. It reads the
durable stamp and pings, never launches or starts anything, every 250 ms for
10 s, then every 750 ms, which stays below the contender's one second. An
unchanged turn with an active engine for this root gets one fresh Admit. A
moved turn, ended session or replaced consumer ends the wait without output;
an unreadable store does not. After an Answer nothing is repeated.

What an owner can commit unseen by the waiter, and why a second Admit is safe:

- Seen: only at the original deadline, when no second Admit follows.
- An offer: a report reservation in memory, at most 5 s. Busy meanwhile.
- A trim: a live engine withdraws every key (NULL) before Inventory proves
  it again. `drive/idle.rs` keeps a file owed at K through that NULL. It
  neither matches nor wakes there, and a published K2 drops it.
- A parked token whose ID was in the lost reply: `Authority::replace_idle`
  drops it for the same entry clock and window. Two processes with equal
  values are told apart by the flock: only its holder ever admits.

## A lost end of turn (032-510)

A waiter can only wake an idle turn, and only the fast Stop records one,
inside 1.8 s. Cut off, refused or with its request lost it leaves the turn
open, and every waiter polls Pending until its deadline. Stable has the same
gap (`src/harness/shared/stop.ts`, `endTurn`); it is rarer there, as that hook
writes the store itself.

`hook/provider/late_end.rs` closes it from the waiter Claude starts at the
same Stop, in a thread beside the wait, also when this waiter loses the lock.
It pins the open turn it first reads and sleeps until 2.25 s after its own
process was started, past the host's 2 s for the fast Stop. If that exact turn
is still open and the session did not go on, it admits a plain
`EndTurn(false)`. It retries every failure until the waiter's own deadline:
the daemon refuses a turn that moved or already ended, and the thread reads
the store to see what was recorded. It never launches a daemon.

A tool call does not advance an open turn, so "did not go on" needs its own
proof: the private 0600 file `.going` beside the marker. Every main Claude
hook, headless too, renews it as its first step, before any daemon call,
except those that run at a stop. Those renew it right before they print, since
any Stop output or wake means Claude goes on. So a hook the daemon never saw
still counts, and a "keep going" lost on the way does not.

It is compared with the moment of the Stop three times:

- by the thread before it asks, to give up early;
- by the daemon in the transaction that writes the end. The request carries
  the moment (`[endTurn,stopMs]`). Newer or unreadable refuses. An older
  daemon refuses the request itself;
- by whichever waiter holds the lock, before each admission and Poll and
  again on the answer before it prints. The thread writes `.late` (that
  moment and the turn) before it asks, so the check applies only to that very
  turn. A session that went on gets no wake: a wake already on its way is
  voted down, and the news stays owed to the next batch, prompt or Stop.
  That vote waits at most 100 ms for its reply, since the waiter still holds
  the lock and the next turn's waiter has only a second to take it over.

A waiter that printed nothing only because the session went on keeps its lock
and its place. It asks for nothing, looks again at the usual pause, and still
leaves for a changed turn. The waiter of a later Stop in the same turn first
moves `.late` to its own moment, then loses the lock and leaves. That move lets
the first one ask again, until its own deadline. If it left instead, the later
waiter could give up on the lock just before, and nobody would wait.

`.late` moves under a file lock and never back to an older Stop, whose recorder
may be slow. A waiter that leaves for another reason frees the waiter lock
before it waits for its recorder.

Both files hold milliseconds since boot in their content, and the Stop's
moment is the waiter's own process start on that same clock. Wall clock steps
and file times play no part, and a waiter that starts after the next hook
still sees it as later. A counter would not: that waiter has no value from
before. Process starts count in 10 ms, rounded down, so a hook in the last
10 ms before a Stop can only withhold a late end, never fake one. Without
procfs (macOS) the moment is the waiter's entry.

The files go with the marker. Not covered: a hook killed before its first
step, a hook that starts after a wake's last check, a daemon that stays away
past the waiter's deadline, a session unknown to Squeal at its Stop, and a
Stop hook killed between the renewal and its output.

## A daemon that hangs (032-902)

`.hung`, one per consumer, holds the start and pid of the daemon that this
consumer was told of. A file lock lets only one of the calls that run at once
tell it. The next answered tool call of that consumer removes the file and
says that a daemon answers again, so a later hang is told anew. It goes with
the other marks. `.unheard` is described in `launch/NOTES.md`.

`.other`, `.full` and `.differs` are marks of the same kind for what else a
consumer hears once. Each is made before the line is printed, for the calls that
run at once. If the write fails, the call takes its mark back
(`Told::take_back`), so the next call says it. An install registers its session
with such an output. A hook killed between the mark and the write has used it
up.
A call takes back only what it wrote (032-1441). It can stand at its output for
seconds, and another call of the session can mark a newer daemon meanwhile. So
it compares the value under the file's lock and empties the file it wrote,
never the one that has the name now. An empty mark is none.

## Lifecycle (109 and offline end)

- Probe outside SQL with `waiter_lock::state(&scratch, pin.key())?`.
  Only `State::Free` sets `consumers::Cleanup.free_lock`. `Absent` and `Held`
  do not. Error is not evidence. Like TS, this is a point observation, not
  a reservation. `Owner::expire` rechecks generation and stale contact
  (>600,000 ms for waiterless expiry). A newly armed waiter can race expiry;
  its lock survives, but it must stop on loss of the pin.
- In the live `lifecycle::Fence::departed`, call
  `waiter_lock::departed(&scratch, pins)` on **all** committed end/expiry
  pins, including linked roots. Attempts every key, returns `Refusal::Failed`
  on any error. Never replay a mutation on cleanup failure. No lock cleanup
  on startup/resume sweep. In `lifecycle::call`'s offline callback use
  `owner.end(&root, &hook, at, &mut waiter_lock::Offline(&scratch), by)?`
  under the lifetime guard. This fence does no drain or enrollment. Never
  substitute it for the live fence. `lifecycle::Offline` alone skips cleanup.

## Storage and proof

TS uses an exclusive SQLite file in live `locks/`, closes and re-locks to
remove. Here the private equivalent is an empty 0600 single-link regular
file named by SHA-256 beside `Scratch::socket()` in its validated 0700
directory. Neither the live nor the `squeal-dev` store directory takes lock
entries. Nonblocking exclusive flock on a no-follow descriptor. `remove`
tries a fresh lock; releasing a departing holder removes as its last locked
operation. Both check the named inode before unlink. Every opener rechecks
device and inode **after** flock so a delayed open of an unlinked file cannot
win. Four attempts on inode churn, then error. A concurrent probe can briefly
contend. No PID guessing, scanning or cleanup of unknown files. As in TS, a
kill after unregister can leave an orphan. Keep the private directory stable
and avoid unrelated forks retaining descriptors before exec. The scratch
trust boundary applies, not protection against same-user external replacement.

`cargo test --locked -p squeal-daemon --features dev-harness --test hook_protocol -- waiter_lock::` exercises
independent processes at barriers, linked roots, actual lifecycle writers,
SIGKILL, expiry, offline end and hostile paths. `--lib waiter_lock::` instead
checks the delayed descriptor directly. On Linux, `cargo test --locked -p
squeal-cli --test cli -- daemon::restart::waiter` exercises shipping hooks,
including a gated failure, a rejected stderr vote and daemon restarts.
