# Main-store consumer calls (032-87)

Private `squeal_daemon::consumers` only. `tx` below is the borrowed
`rusqlite::Transaction` in one `writer::Job::new(worktree_id, priority, ...)`
submitted to `writers.writer(StoreKind::Main)`. Reads may also use
`writer::snapshot(&scratch, StoreKind::Main, ...)`. Propagate SQL errors with
`?` to roll the whole job back. Publish only `Completion::Committed` results.
Never replay a mutation on ambiguous completion. No external probe, side
store, socket or host wait inside a transaction.

## Open and registration text

1. Validate the supplied root in the explicit scratch clone. Use the retained
   real root's `squeal_keys::files::worktree_id`, not the current cwd or clone
   id. `Key::new(worktree_id, session, agent)?` takes `&str` (main is `"main"`).
   Use H's bounded decoder, refuse a `JsString` without `as_str()`, never a
   lossy conversion. `key.identity()` borrows the store `Consumer`.
2. If no service, prove absence under exclusive lifetime. Before opening any
   writer check `has_store(&scratch)?`. False means empty, not a usable old
   store: no registration or end. True still requires normal writer validation.
   A temporary owner must not advertise Ready. Close its writers before
   releasing lifetime, release before ensure. Assembly owns this sequence,
   including ensure on a registration error and **no launch on end**.
3. Resolve process and Git facts before SQL. Build `Facts::new(at, harness)`
   (epoch ms), filling `process: Option<ProcessId>` (pid, start ticks, PID
   namespace), `head`, `scanned` (startedAt only for a proven live bootstrapped
   daemon), and the actual header's told facts in the registration snapshot:
   `liveness` (stored Value), `slow_tier` and `groups` (JSON *strings*),
   `commit` (told id including any `+`, absent means keep), `unlisted`
   (`testFilesListed === false`) and `holds` (stored `{id,ended}` values).
   These are trusted server inputs, not request parameters. No default proves
   the engine is ready. `open(tx, &key, &origin, &facts)?` reads revision and
   seeds the view in this transaction. Capture the header and failure facts to
   render in the **same job**. No second registration on the paired prepare.
4. `Opened { consumer: pin, kept, removed }`: main startup/resume sweep that
   session's other consumers across this clone. Clean the `removed` pins' side
   views after commit, not waiter locks. Main compact/reload keep a live pin
   and view (primer only if applicable). `Origin::InTurn` keeps any existing
   pin. A replacement has a fresh `pin.generation()` (`g` and 32 lowercase
   hex digits in `dev.consumer-generation:<worktree>` only). On entry use
   `key.resolve(tx)?` and require any supplied generation to match. Do not
   re-resolve to a successor across a wait. `pin.current(tx)?` also checks
   `registered_at`; that timestamp alone is not identity.
5. `let debt = pin.read(tx, Slot::RegistrationOwed)?;` `debt.primer()` is
   `Some(false)` for header only, `Some(true)` with primer, `None` for no debt.
   Hold `debt.clear()` until accepted. On a **later** eligible prompt/tool
   after lost output, `pin.repeat_owed(tx, &facts)?` returns a new in-turn pin
   with the original primer bit, or `None` if stale or paid. For a missing
   nonquiet main at Stop only, `open_at_stop(tx, &key, &facts)?` registers in
   turn with no text debt. It does not decide which failures to say.
6. A Stop that opens a registration first proves an `Absence`: this key had no
   row when it read, and has none now. A row that came and went between leaves
   a mark in `dev.consumer-replacement:<worktree>`, the latest replacement of
   any key. `dev.consumer-replacements:<worktree>` beside it (032-895) is a
   JSON array of the last 32, each `[id, id before it, sha256 of its slot]`.
   The absence stands if the marks from the latest back to the observed one
   form an unbroken chain without this key. A gap, more than 32, or a row that
   does not decode ends it. An older build writes the first row alone, which
   is such a gap. The limit bounds the row, not a rule: 32 openings within one
   Stop only cost it its answer.
7. The end that a session's own hook tells adds `[id, id before it, sha256 of
   its slot, "ended"]`, also when the session has no row (032-1232). So a start
   on its way cannot register it afterwards: its `Absence` falls, and
   `key.ended_since(tx, &look)` says why. A sweep adds nothing.

The durable debt is a primer choice, not rendered text or a receipt. A
lifecycle-only owner cannot transfer a prepared vote. Assembly must reconcile
header collection across owner change with the seed: do not present a newer
snapshot as the one seeded or clear the debt on missing evidence. These tests
prove persistence and retry at SQL boundaries, not that handoff or launch.

## Preparing and voting

- In **one** decision snapshot, `pin.view(tx)?` captures the prior mark, stored
  entries and implicit pass membership. Join `view.stored()` by SQLite check
  id for explicit rows and retirements. `view.told(id)` also returns a pass
  for an unlisted entry born through the trusted mark. Order by TS check
  identity in the planner, not numeric id. `pin.keys(tx)?` returns registration
  keys by `project\0path`, not live keys. `key.registration(tx)?` reads the
  stored revision or `{since,gaps,scanned?,head?}` even after 12-hour expiry.
- `pin.read(tx, slot)?.stored()` borrows the exact optional JSON. Build
  `pin.patch(tx, Change::...)?` in that snapshot, not at verdict. For a clear
  use `prior.clear()`, for comparison only `prior.guard()`. `apply(tx, &patches)?`
  checks one pin and distinct prior slots before patching the latest shared
  rows. `false` means refused with no writes by this call. Stale reads error.
  Commit immediate effects separately (e.g. `Change::Deny(revision)` only on
  an absent `TestCommandDenied` slot). An edit peek's view stays held.
- `pin.turn(tx)?` returns `Turn { idle: Option<Idle>, holds }`. Missing starts
  idle, `None` means in-turn. Idle files and ordered keys use test file ids.
  Preserve `None` key map vs recorded null keys. Supply revision, handoff and
  hold count explicitly to `Change::Turn`; preserve holds across wake and
  trim, reset on prompt. `Change::Leaving(at)` is cleared on resume.
  `Change::StopWait(harness)` records waiting entry; check with
  `pin.read(tx, Slot::StopWait)?.waits(harness)`. Use `pin.touch(tx, at,
  delivered)?` with the actual contact time, not an old preparation time.
- Hold that `View`, exact shown `[(i64, Option<Entry>)]` and patches in the
  server. `Entry { outcome, fingerprint, told_at }` uses engine `Outcome`.
  `None` retires a stored check. On acceptance call **one** of
  `view.commit(tx, &updates, &patches)?` (restricted) or
  `view.commit_complete(tx, &updates, &patches, prepared_at)?` (unrestricted,
  accounting for every state, including silent first passes). The latter
  compresses those passes with the captured high mark. Both compare prior
  entries, mark and pin, not current outcomes. Later results remain owed.
  A changed prior or duplicate update returns false, not a partial write.
- Drop held effects on rejection or expiry. EOF is not a verdict. The caller
  owns bounded retention, one-shot admission, turn identity (including idle
  ABA), server and engine fences through enqueue and across *all* stores.
  Neither stored views nor these comparisons establish currentness. Recheck
  live keys, withdrawals and engine evidence even at unchanged revision.

## End and cleanup

`pin.end(tx, at)?` ends one exact generation. `end_session(tx, &main,
expected_generation.as_ref(), at)?` returns `None` on mismatch or a list of
removed pins across this clone. Without a generation this is a fresh session
lookup, not permission to replay. Count processed targets, not pins, for H.
Remove side views and free locks outside SQL under the retirement gate.

`candidates(tx, worktree_id)?` returns pins, contact times, process and leaving
mark. Probe locks and process identity outside SQL. `candidate.pin.expire(tx,
now, &Cleanup { free_lock, gone })?` rechecks generation and predicates.
Only an existing free lock qualifies (>10 min idle). `gone` must be the exact
confirmed-gone `ProcessId`, not a missing or foreign probe. Leaving >10 s
also qualifies. These drops and explicit ends park registration, edits and
uncovered paths, keeping original keys. Idle >12 h takes precedence: no park,
forget keys, retain registration for Stop until the next registration write.

## Boundaries and differences

TS `slots.readAll` treats unreadable JSON as empty. This private writer errors
on a malformed shared object or missing live generation rather than replacing
sibling evidence or adopting unknown authority (`invalid_identity_or_unreadable_evidence...`).
TS session sweep attempts separate unregister transactions. Here the ordered
main writer sweeps atomically, so a failed job cannot publish half a sweep.
Valid rows keep the TS encodings and property order; the extra generation is
scratch-only. No schema change, migration or public output difference claimed.
The unarmed full-copy fallback is not exercised: D validates the exact D5
schema including both birth triggers. This is not a bounded projection:
`view` reads explicit entries and implied ids for that worktree, and snapshot
packing reads the registered key maps. No launcher or timing proof here.

## Child leave identity (032-144)

- Before ensure, use `let stamp = c.mark_leaving(tx, at)?` in the admitted
  Main job for the exact generation and turn. Return that `LeaveStamp` on
  commit only. A later `c.leave_stamp(tx)?` by itself cannot identify your
  write. Keep the original consumer and turn checks. Marking never rotates
  the turn. A stamp is a fixed-size compare condition, not authority.
- Include `stamp.current(tx, &c)?` in the decision guard in **that same**
  transaction: for immediate clear (`Action::Leaving(None)`), or inside
  `clear_marked_at_stop(tx, stamp, check)` when attaching a held clear. A
  `Slot::Leaving` prior automatically compares both halves at settlement.
  For a nonblocking held departure compare `prior.leave_stamp()` with
  `Some(stamp)` before attaching `prior.guard()` to the bundle. Retain the
  stamp with that report through acceptance. Do not recover it from `{at}`.
- Advance the fence to the accepted pin first. With no outstanding news,
  `owner.end_marked_child(root, (&c, &stamp), harness, at, fence, by)`
  checks before revocation and again inside the final removing job. A late
  conflict can leave the receipt revoked but the child registered. Do not
  rebind it or retry with `end_child`, which remains for unmarked cleanup.
  The driver and receipt result still need to carry the stamp (032-119).
- TypeScript keeps `{at}` in `leaving:`. Scratch adds a per-consumer
  `dev.consumer-leave:` slot with generation, fresh SQLite `randomblob(16)`
  nonce and epoch milliseconds (nonnegative safe integer). Even equal-ms
  marks get new identities. Resume, replacement and removal drop both halves.
  Missing halves (including pre-change marks) or malformed pairs fail reads,
  not migration. Use disposable fixtures. Assumes trusted scratch, as with
  generation IDs; no protection against intentional database rollback.

## Slow handoff identity (032-191)

- A waiting entry keeps its original consumer, 133 `TurnStamp` and confirmed
  RecordWait. **Do not require a handoff at entry.** `Action::End` does not
  advance 133 or the receipt turn. Every End with a handoff writes a fresh
  private `dev.consumer-handoff:<worktree>` slot in the same Main transaction
  as the TS `turn:` slot, even for identical idle bytes at the same time.
  The private value is `generation/nonce:at`, using the same codec as leave
  marks. Requires the coordinator's matching scratch marker and writers.
- At the **first accepted** idle handoff, capture `c.handoff_stamp(tx)?` in
  the decision snapshot. `None` means neither half present. Missing halves,
  malformed marks and generation or time mismatches are errors. Retain the
  original `HandoffStamp` (Copy, Eq). For trusted transfer compare `at()`
  (nonnegative safe i64 ms), `generation()` (`g` plus 32 lowercase hex) and
  `nonce()` (32 lowercase hex) with a locally read stamp. Never reconstruct
  from the timestamp, accept a client stamp as authority or replace a lost
  stamp with the latest one. This is not a secret or proof of elapsed time.
- Check `stamp.current(tx, &c)?` alongside the original pin, 133, wait record,
  policy and actual turn at admission, each later observation and in the
  Main effect guard (including `immediate` for `TakeHold`). A timestamp-only
  action or a comparison of `Prior::stored()` alone does **not** do this.
  Driver integration and observer authentication are separate. A `Slot::Turn`
  patch or retained guard compares both halves automatically at `apply`.
- Trim, count and retained guards keep the mark. No-handoff End, immediate
  or accepted held takeover, replacement and removal clear it. A negative
  vote or rolled-back job keeps the prior pair. No protection against
  deliberate scratch rollback. No schema, public turn or protocol change.
- `Change::Turn` is not End. It preserves a retained timestamp and pairs
  newly introduced or changed timestamps for fixture setup (`tests/consumers/
  boundaries.rs`, `tests/stop_facts/turn.rs`). `tests/settlement/loss/fast.rs`
  changes idle files directly to simulate movement. Never use these low-level
  patches to announce a new End. `tests/settlement/handoff.rs` bypasses slot
  writes with raw SQL only to inject corruption and restore the fixture.
