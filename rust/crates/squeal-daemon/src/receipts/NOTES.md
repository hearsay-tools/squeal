# Receipt authority (032-95)

Private scratch service primitive. No socket handling, consumer SQL, polling
thread, host policy or change to a stored or wire shape. Use one shared
`Arc<Authority<E, P>>` per engine registration, not per connection. `E` is an
owned bundle of the exact shown effects and their prior marks, not a way to
recompute them. `P` is owned continuation data (including original timing,
handoff and request facts). Both are trusted, size-bounded data with cheap,
nonblocking destructors. No tickets, transactions or external waits in them.

## Assembly order

1. `Authority::new(Route { server, root, registration }, &writers)`. Use the
   server incarnation and actual engine registration, plus the validated
   canonical UTF-8 root, not normalized request spelling. The FIFO key is
   `worktree_id_of_real_path(root)` as in the journal. Keep the clone guard
   through writer shutdown. A lifecycle-only owner issues no tokens.
2. The lifecycle owner alone calls `enroll(Hook { harness, session, agent,
   action: generation })` on verified current registration or restore. Never
   enroll from a packet or a stale read. One slot per session and agent, not
   one per harness. For each new operation use `resolve(&route, &identity)`
   with the request's exact harness/session/agent and the authoritative
   generation (check an explicit `Prepare.generation` too). Do not look up
   a token's owner and substitute that for the requester. Old tokens cannot
   cross slots. Keep the same `Pin` through external work. A pin identifies
   this in-memory turn, not a timestamp or a durable `registeredAt`.
3. `reserve(&pin, report_deadline)` **before** reading the view. Recheck
   registration and fresh evidence after projection. `prepare(lease, effects)`
   hands back H `ReportId` for `Reply::Answer`. On abort before preparation,
   `release(lease)`. Ordinary one-operation EOF calls nothing. A silent
   standalone effect can `submit` directly on the reservation. Nested silent
   effects belong to the outer bundle. Use `synchronize(&pin, end, apply)`
   for independent immediate main records such as waiting Stop evidence and
   once-only command denial, never to clear owed news. A held report excludes
   another preparation, not that synchronization.
4. On a timely `Verdict`, `vote(&pin, &id, accepted)` consumes the exact
   report once. `Ok(None)` means rejected. `Ok(Some((lease, effects)))`
   authorizes submission, **not** a commit. For each needed store in order
   (main, code, lint), `submit(&lease, kind, move |tx| ...)` returns a writer
   ticket. One batch per store. The callback must conditionally patch the
   exact prior slot, generation and marks per 87/89, never write back an old
   whole row. Poll **outside** the gate. Stop on failure or mismatched prior
   evidence. No cross-store atomicity. `release(lease)` after settlement.
   No replay on lost reply, dropped ticket or ambiguous completion. Quiesce
   that slot, drain and read durable evidence before deciding again. A crash
   after display can repeat news. Counters or a fence do not prove a commit.
5. For a registered wait, `wait(&pin, WaitKind::{Fast, Slow, Idle}, end, state)`
   returns H `WaitId`. One of each kind per consumer. No report reservation
   between polls. `poll(&pin, &id)` takes `Poll<P>` once, leaving the token
   cancellable. Project a single step outside the gate, using `poll.state`
   and `poll.deadline()`. `defer(poll)` returns a **new** token for Pending:
   clients must replace the old ID, even though H NOTES uses one example ID
   twice. Sleep only on the client. `finish(poll)` ends without a report;
   `claim(poll, report_deadline)` ends and tries to reserve in one decision
   (Busy ends it too). Re-read under the reservation before preparing news.
   `cancel(&pin, &id)` invalidates the current wait including a checked-out
   poll, not its peers or any report. No irreversible poll effects before
   winning finish or claim. An abandoned step can still be cancelled or expire.
6. `advance(&pin)` on a superseding prompt returns the new pin, invalidating
   old operations, reservations and waits. Do not advance merely for fast/slow
   synchronization. For replacement or end, `revoke(&pin)` first. Exclude
   new admissions for that identity in the lifecycle owner, then `drain()`
   outside map locks before reading or seeding its successor. Enrollment,
   lifecycle SQL and publication must be serialized by assembly, including
   same-ms replaces and cross-root sweeps. Never allow a late enrollment.
7. On engine retirement, `retire()` closes admission in the same critical
   section as every writer enqueue. Call it when marking the registry entry
   retiring, before unpublishing. Stop other producers, then `fence()` with
   **no map lock**. It refuses an open gate and uses `journal::fence` on all
   three writers (5 s budget each). No replacement on failure. This does not
   replace the engine's own retirement. Never give a hook a raw `Writer` or
   resubmit a job from a rollback outside this gate.

A parked wait can hold the client's open connection (`hold`, 032-1429). It is
dropped with the wait, by the next poll, by `begin_write` and by `moved`. See
`service/hooks/drive/idle/NOTES.md`.

## Limits and open integration

- 256 enrolled consumers per registration. One preparing, held or settling
  report each. Revoke ended/expired consumers. Deadlines are absolute
  `Instant`s, capped at H `MAX_WAIT_MS` (59 minutes) on entry. Supply a short
  report bound, not a long idle timeout. Claim keeps the earlier deadline.
  Expired work loses authority immediately. Storage is reclaimed lazily on
  reuse or invalidation. ID generation uses 128 random bits outside the gate.
- `Error::{Busy, Stale, Expired, Closed, Entropy}` carry no input. Busy on
  submit means no queue entry for that store, not rollback of earlier ones.
  No client retry of ambiguous calls. Bound bytes of E/P in assembly. Enforce
  socket deadlines separately, including before mutations and final reply.
  Registration grace **before** an engine or generation exists needs the
  lifecycle owner. No unpinned continuation here. Stop policy, fresh proof,
  host callback timing and 87/89 transactional preconditions are not proved
  by the gate. No D15 parity exception claimed.
- `tests/receipts*` exercise the primitive with barriers and disposable
  scratch `meta` probes. No live stores. Not proof of actual socket lanes,
  delivery SQL or launcher behavior. Process integration still required.

## One private terminal offer (032-142, `daemon-allocator`)

Experiment only. No listener, client, ensure, new command or service route.
Use one process, one trusted pair and one request. Keep the original absolute
operation deadline (native exchange at most 2 s) and report deadline. Never
wait for output, spawn, sleep or run Git while holding a `Private`.

1. `Private::<P>::open(&scratch, root, by)` requires a literal validated root,
   missing or refused endpoint, exclusive lifetime, repeated absence and an
   existing Main store before opening writers. `route()` is private, not an
   engine registration. `guard()` borrows the actual guard for presence;
   `owner()` uses `context::forget` and the same writers as `book()`
   (`&Authority<settlement::Held, P>`). Restore verified pins under lifecycle
   exclusion, reserve before projection and use `offer` as in 103. Do not
   issue a poll or hand a token to a successor. For immediate work alone,
   `close()` joins and checks the writers. Never continue after ambiguity.
2. Before returning a terminal report for output, call `suspend(pin, id)`.
   Consuming the private owner ends all borrows. Join all three FIFOs, check
   shutdown, refuse a closed owner, failed jobs, missing or additional slots,
   any wait, writing or a mismatched pin/report. Retain the same owned book
   with closed queues, prior effects, deadlines and [inode witness](../launch/NOTES.md).
   Only `Suspended<P>` crosses the output wait. Drop on EOF, cancellation or
   loss. No operation on it can submit while lifetime is released.
3. On the exact same pair only, validate the original requesting identity and
   vote, then `suspended.verdict(&id, accepted, at, by, depart)`. No retries.
   Both votes consume authority once under nonblocking lifetime reacquisition.
   Recheck absence and root. Only a positive vote reopens writers and attaches
   them to the original book. Check `Option<Settled>` and **both** side results.
   Only a committed `end_child` calls `depart(&owner, &book, &settled.pin, by)`
   before releasing lifetime. Return `Result<(), socket::Refusal>`; use the
   exact guarded child leave identity and lifecycle fence there, never a new
   lookup or another end after return. A callback error follows Main commit.
   `PrivateError` is terminal, not proof nothing committed. Same settlement
   ordering, prior checks and partial-commit limits as 103. No lock over SQL
   other than lifetime. No hard deadline for filesystem stalls or shutdown.

TS direct mode can keep its SQLite hold through output. Here even a short
**unrelated** private or launch acquisition invalidates a spoken report, so
successful output may repeat and nested effects may not commit. This trades
that loss for launch progress without letting an old decision write on a new
owner. Not a D15 waiver. `tests/suspension*` checks real scratch held debt,
not adapter parity: a linked root launches and shuts down `squeal-dev` while
a separate process is blocked on stderr; after release the in-time positive
vote fails and the debt remains. Killing the blocked process leaves no writer
or lifetime lock. The next inherited guard removes its orphan witness.
