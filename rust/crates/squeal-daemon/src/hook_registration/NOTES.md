# Common registration (032-114)

Private, explicitly initialized disposable clones only. One `lifecycle::Owner`
per lifetime and its own scratch and writers. Supply `context::forget` both
in `Owner::new` and on the offline route. See `../lifecycle/NOTES.md` for
admission, writer closure, failure and receipt rules. No lifecycle operation
here is evidence that tests are current.

## Callers (108, 109)

- End: `handle(owner, fence, root, hook, at, None, deadline)` returns
  `Result<LifecycleReply, socket::Refusal>`. No engine, presence, settings,
  probe or launch. `Ended(1)` counts a target, not deleted rows. The caller
  supplies a trusted epoch ms `at` and the original absolute `Instant`
  deadline on all calls. Don't hold a registry lock over any call.
- Open: same call with `Some(Inputs { scratch, env, presence })`. `env` is
  `&WorktreeEnv`. Get it from `environment(scratch, settings, handle.temp())?`
  for a pinned existing registration. With **no engine**, use
  `before_engine(scratch, settings, |env| handle(...))` on either route.
  Missing settings and no engine: refuse. Never substitute temporary inputs
  for a retiring or conflicting registration. Keep the environment inside
  the callback. No Node or Git subprocess runs to register a consumer.
- Validate the original request, scratch authority, saved canonical root,
  session and harness. Check settings bounds, explicit PATH, executable
  and bundle access/version and synthetic inputs as for Register. Existing
  engine: compare exact `Settings` (including literal paths), use its own
  settings and temp and hold its lifetime through the call. Fence and
  recheck registration, turn and server across waits. The helper validates
  the scratch root and private directory, not executable identity or which
  engine owns it. Supply the live `Fence` for that clone, or the offline
  waiter fence under the exclusive lifetime guard. No client-side writes.
- Supply the actual worktree `context::Presence` at `at`. `Presence::down(d)`
  only for a proven common down view. Never deduce presence, scan completion
  or readiness from settings or the socket. `External::acquire` checks the
  optional harness process, HEAD, root policy and command holds before SQL.
  A PID alone only identifies what ran at lookup. D14 `Node24_21` for new
  fingerprints. The same policy supplies `sides(&LoadedPolicy)?` for code
  (including both limits), configured non-recording runners under coverage
  (pytest once) and lint. No second config read in the writer.
- On offline open, enter only through the scoped lifecycle callback. Close
  the lifetime before ensure. Preserve registration errors across ensure.
  On a live reply, compare the pinned server before use. Never retry a
  mutation on timeout, lost response, cleanup error or ambiguous outcome.

## Delivery (110 and later drivers)

- `handle` returns `Opened(g)` for a new registration, `Kept(g)` only for a
  committed main compact/reload keep, and `Conflict` for a raced in-turn
  keep. The lower-level `open` still returns the exact `Opened` struct.
  Never adopt a kept in-turn pin. Keep is not header acceptance or debt.
- Use the exact returned generation for the paired prepare. Read
  `context::owed(tx, pin)?` and `lifecycle::lines(tx, pin, command)?` in
  the same main snapshot. A missing record on debt is not silence. A
  compact/reload keep does not replace either. Clear by the guarded patch
  and call both `context::forget` and `lifecycle::forget_lines` in the same
  accepted transaction. Don't transfer receipts across owners.
- Later eligible prompt/tool only: `open(owner, fence, Open::Repeat(pin),
  harness, process, at, inputs, deadline)?` returns `Option<consumers::Opened>`.
  `process` is `Option<&squeal_hooks::Process>`. Paid returns None. Success
  replaces the generation with the original primer bit. Check eligibility
  and renewal CAS outside this adapter. Never re-resolve to a successor.
- For actual missing-main Stop dispatch use [the Fast driver](../service/hooks/drive/fast/NOTES.md)
  and `Owner::first_stop`. It admits the decision before opening commits.
  The lower-level `at_stop(owner, fence, key, harness, process, at,
  inputs, deadline)?` returns `Option<(consumers::Opened, context::Registration)>`.
  None for already registered or child. Use that returned historical header,
  not a later status read. The writer annotates the restored closure and
  checks the same 1 MiB bound before commit. No persistent main seed or
  registration debt. Read the original side lines by the committed pin.
  `open(..., Open::AtStop(key), ...)` alone discards the captured header.

## Limits

The temporary directory is an exclusive random 0700 sibling of the private
socket, outside scratch, main and selected worktree. No ambient temp input.
It must remain empty. Normal cleanup errors refuse the call, even after a
commit. Unwinding cleanup is best effort. A crash can strand an empty
private directory. Do not sweep other attempts. Stable, trusted ancestors
and no concurrent path changes as in `../scratch/NOTES.md`.

TypeScript accepts positive integer policy numbers such as `1e21`. The
private integer surface cannot express that threshold. Refuse `TooLarge`
for enabled limits beyond JS safe integers rather than silently change the
reported threshold or size decision. This is a private input limit, not a
D15 parity waiver. No schema or wire change. Main and side commits are
separate. `tests/hook_registration*` exercise real scratch owners and the
offline socketpair, not live service wiring, a launcher or Wave 9 producers.
