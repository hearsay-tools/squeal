# Lifecycle authority (032-104)

Private, trusted disposable scratch only. No public launcher or service
binding here. See `../{consumers,receipts,scratch,socket,surfaces}/NOTES.md`.
The clone has **one** lifecycle owner, not one per root or per request.

## Provider and transport

- Resolve the saved canonical root, not the current cwd. Native provider:
  `lifecycle::call(&scratch, &root, hook, deadline, context::forget, offline)`
  returns `io::Result<Result<LifecycleReply, socket::Refusal>>`. Supply a
  single absolute `Instant` budget (socket maximum 120 s). Only pre-send
  probes and acquisition of a busy lifetime may repeat. A ready server gets
  `Request::HookLifecycle` pinned to that greeting via `socket::call`. No
  readiness requirement on an engine. **Never retry the mutation** on I/O
  loss, a miss, refusal or late reply. A write can already have committed.
  On a later eligible boundary, use new durable evidence, not the prior vote.
- Only missing/refused connect, exclusive `ServerGuard`, and a second check
  in `socket::local_lifecycle` permit a direct call. No endpoint,
  Ready, launch, engine, receipt, detached work or fallback on unsafe paths.
  Zero-length main gives `Miss` before opening any writers. Otherwise the
  scoped pool validates all three schemas. The trusted service function
  `offline(&Owner, PathBuf, Hook<Lifecycle>, Instant)` dispatches **one**
  operation below, with `&mut Offline` if no other pins or waiter locks
  exist. Do not expose this callback to a client. `call` drains and joins
  writers inside the guard, releases it before returning, even on failure.
- For a start requiring ensure, save `let registration = call(...);` **then**
  attempt ensure, even if registration failed. Preserve the registration
  error. Never self-wait inside `offline`. A first start without a prior store
  ensures only and owes no start output. Register the missing consumer on a
  later boundary. For end do not ensure, register an engine, or unregister it.
  JS clients use only the live socket. There is no client-side SQLite write.

## Service binding

1. `Owner::new(&scratch, &writers, context::forget)` once with the same
   scratch and pool under the service lifetime. Keep it through socket drain,
   then close writers before releasing lifetime. In the actual handler accept
   the validated `Hook<Lifecycle>` and root only on the unpinned route. Bind
   identity and harness to the caller. A packet is not process, clock,
   policy, installation, liveness or registration evidence. Obtain external
   facts before SQL, bounded by the same deadline. For 105 implement `Seed`
   on a local owned wrapper for its `External` and the checked harness:
   `type Data = context::Seed`, `read(tx,key)` calls
   `external.read(tx,key,harness)` returning `(consumers::Facts, Data)`,
   `save(tx,opened,data)` calls `data.save(tx,opened)`. Both run on the main
   writer in the seed transaction. No external work there. `Forget` is a
   function pointer `(tx, &consumers::Pin) -> rusqlite::Result<()>`, deleting
   any saved header by generation. It must tolerate an already paid header.
2. `owner.open(&root, Open::Request(&hook), seed, Sides {code, not_measured,
   lint}, &mut fence, deadline)?`. `code: Option<surfaces::Complexity>` and
   `lint: bool` enable the sides. `not_measured: Vec<String>` is explicit
   runner display names. `Some(Registered {opened, data})` means committed.
   Reply `LifecycleReply::Opened(opened.consumer.generation().clone())`.
   `data` is `None` for kept compact/reload/in-turn, no new seed, no lost
   view or receipt invalidation. Main startup/resume also sweep that session
   across linked roots. Don't release waiter locks on this sweep. Side seeds
   run once for each real registration. A disabled side cleans the previous
   stamp. No part of this is a currentness claim.
3. On paired prepare, require the **same** durable pin, not a second open.
   Read 105's saved seed and `lifecycle::lines(tx, &pin, command)?` in the
   same short main snapshot. `Lines` has the original optional strings with
   only typed command holes filled and the progress bit for each side. Use the actual display
   command. No substitution inside user text. Apply H's visibility rules.
   `dev.lifecycle-lines:<generation>` stores both optional `[before, after, in_progress]` triples in one
   bounded scratch meta value (64 KiB encoded, not a peak memory bound).
   Keep producer data bounded before use. Missing or invalid record is not a
   disabled side. Do not show a reconstructed newer header or pay its debt.
   After a successful guarded debt clear in 103's transaction, call both
   `context::forget(tx, &pin)?` and `lifecycle::forget_lines(tx, &pin)?`.
   Retirement/replacement already does both. No schema or wire change.
4. **Later** owed prompt/tool after an offer: `owner.open` with
   `Open::Repeat(&pin)`.
   `None` means no debt. A stale input conflicts. Success gives a **new**
   generation, same primer bit and fresh seed. Never redirect the earlier
   token or silently substitute the new generation in a guarded reply.
   Assembly must convey the change explicitly to the shim. For a missing
   nonquiet main at Stop use `Owner::first_stop` with the original absence,
   [side plan](../surfaces/NOTES.md) and guarded admission. No text debt.
   `Open::AtStop` alone cannot admit the answer. These are service calls, not
   additional lifecycle wire actions. For an internal key use the validated
   real path's `worktree_id_of_real_path` and lossless bounded identities.
5. `owner.end(&root, &hook, at, &mut fence, deadline)?` returns removed pins.
   Reply `LifecycleReply::Ended(1)` per processed target, not per removal.
   A supplied generation must match. Null is a fresh lookup. Session end
   includes children in other roots, even if their engines retired. For
   expiry use `consumers::candidates` in a short snapshot, probe outside,
   then `owner.expire(&root, &candidate.pin, now, cleanup, &mut fence, end)?`
   **only for suspected departures**. Both times are epoch ms. Supply only
   proven `Cleanup` facts. The transaction rechecks the predicate. A raced
   contact can keep the generation but invalidate the old in-memory turn.

## Exclusion and failures

`Fence::revoke_and_drain` gets `Scope::One(&key)` or `Scope::Session(id)`
(all roots). Invalidate affected receipt pins and block late enrollment,
then drain every affected authority across the three stores outside map
locks. Return error before any write on failed drain. `bind` installs the
committed pin only where appropriate. Preserve an already enrolled identical
pin on keep. Do not resurrect a retiring engine or enroll from a packet.
`departed` releases free waiter locks for explicit end and expiry. For any
other enrollment/restore use `owner.exclusive(deadline, || ...)` around the
**read and bind**, not around these already exclusive calls. Recheck server,
engine, harness and turn identity in assembly. No external map lock or SQL
transaction spans a ticket wait. Concurrent lifecycle admission returns Busy.

For live engine hook entry only (032-263), use `owner.live_requester(end,
|| ...)` instead. Competing requester reads take turns before `exclusive`,
within the original deadline. Recheck the selected engine before resolving
and binding once. No registry lock, SQL or receipt reservation during the
wait. Release the turn before constructing the environment or running the
driver, so Cancel can still win against a checked-out Poll. A mutation that
runs is waited for too (032-593): the start of one session silenced every
hook of the clone that met it. A mutation with nobody behind the requester's
turn goes on at once. A closed owner or failed bind still refuses without
retry. No change to
history, private calls, driver checks or token deadlines. No FIFO guarantee.

This exclusion makes the main generation authoritative through side seeding.
Side cleanup also checks the exact stamp. No cross-store atomicity. A failed
cleanup still attempts the other side and other departures within budget.
An incomplete seed can leave a main generation and debt, but no complete side
record. Never infer success, retry an ambiguous submission, or admit a pin
on that basis. Restore under exclusion from durable state or leave unavailable.
A write still queued at the deadline is withdrawn. A lost writer ticket, or one
without an answer 30 s after its deadline, closes lifecycle admission
until owner restart. Accepted writes may finish. No bound on a stalled disk,
writer shutdown or uncooperative callback. Use the scratch trust assumptions,
including no concurrent path changes and no unrelated forks holding locks.

`tests/lifecycle*` use real scratch writers, guards, authority, direct dispatch,
clone desk and a stalled `launch::ensure` probe. Synthetic header and desk,
no actual launch, live validation, JS callbacks or production lock removal.
7d owns those bindings and process proof. No D15 exception claimed.
