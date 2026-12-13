# Private hook presence (032-130)

## Before ensure

Call `hook_presence::preflight(&scratch, &env, at, deadline, write)` for the
retained canonical root. Supply trusted registration inputs (`WorktreeEnv`,
including private temp outside the repository and an absolute Git), epoch ms
at entry and the original `Instant` deadline. No lifetime guard, registry,
SQL transaction or file lock across Git. Not inside 114 `before_engine`:
that callback is not for children. No ensure, launch, registration, command
or engine lookup here. This checks the initialized scratch clone only.

- `Decision::Stopped { until_start }`: skip ensure and join. Still do the
  applicable consumer work. Neither edits nor a later heartbeat erase an
  until-start request. As in `heldStop`, a **fresh** registered heartbeat
  returns `Fresh` without clearing any mark. A retained or stale heartbeat
  strictly newer than an ordinary mark voids it. Never treat a stored beat
  as proof that an engine is current or even that this service is answering.
- `Open` permits the caller's separate launch check. `Fresh` does not ask
  for launch. An error is neither. This is a point decision, not a reservation
  against a new request after the check. Preserve registration-first order,
  validate the actual owner and recheck admission after waits. Neither a
  missing endpoint, an unrelated Ready peer nor a timeout proves death.
- `write: FnOnce(LegacyChange) -> io::Result<bool>` runs only for a necessary
  legacy change after Git. Submit `change.job()` to the authorized scratch
  Main writer or call `change.apply(tx)` inside its immediate job. Return
  **only** `Completion::Committed(changed)` as `Ok(changed)`. False means
  a lost compare. Propagate rejection, rollback, timeout and ambiguity, never
  replay. Release any offline ownership before returning. The job checks the
  database path, root, heartbeat, deadline and SHA-256 of the exact prior row.
  No arbitrary SQL from a client. No socket route for this job yet.

## Marks and tree print

File first, then `daemon-stopped:<worktree id>` in scratch Main. Both are
`{at,tree,untilStart?}` JSON, at most 4096 bytes, valid even before a worktree
row. An initialized zero-byte Main has no legacy row. Use the validated
`Scratch::socket()` sibling `stop-<digest>.json`, digest lowercase SHA-256
of clone id, NUL, worktree id (UTF-8). No live lock or store path. Require
0600, regular, effective uid, single link, no-follow. A producer replacing or
removing a mark must exclusively flock the **current** file, check its named
inode after acquisition, and publish by atomic rename or unlink as its last
operation. Never edit in place. Use exclusive creation for a missing slot.
The checked descriptor survives Git but no lock does. Recheck under lock
including inode, bytes, shadow row and heartbeat. Even an identical file
replacement wins. A legacy-only rewrite with identical bytes and heartbeat
is indistinguishable. A file clear with shadow clears the compared legacy
row first. No atomicity across stores: a crash can leave the file holding
or an orphan private temp. Keep the scratch trust assumptions, including
stable layout. No producer or cleanup command is introduced here.

`tree_print(&scratch, &env, deadline)` hashes HEAD, NUL, UTF-8 porcelain v1
`-z` status, then listed paths' lstat size, Node mtimeMs and inode with NUL
terminators, or `-` and NUL for missing. Skip rename/copy sources. A failed
or equal print holds. A first successful print replaces null and holds. As
in TS, edits before that first successful print can be missed. Never use
115's clean-HEAD test for this. The two share bounded Git capture only.

Bounds and D15 limits: TS reads loose/packed HEAD then falls back to Git and
runs status concurrently with a 1 s Git timeout. Here use bounded Git for
both, sequentially within one second and the hook deadline. Exit 1 for quiet
HEAD verification needs an empty result and a verified absent symbolic
branch. Status limit 4 MiB. No atomic filesystem snapshot or hard bound on
stalled filesystem calls. Over-limit or failed prints never clear a mark.
Malformed scratch inputs, contention and unsafe files can refuse instead of
TS treating an unreadable mark as absent. These are private safety limits,
not shipping parity waivers. Test `hook_presence` compares the digest against
an independent Node implementation on actual Git names and lstat values.

## Header, news and edit line

Supply **independently proven** `squeal_presence::Down` for this root, never
from a packet, socket error or `Unavailable` alone. For a live engine use
its own pinned presence. Do not call either down mapper on `Fresh`.

- `decision.seed(at, down)?` for 114 registration before ensure. With no
  stop or heartbeat, 105 reads `StartMark::Spawn` in the header to persist
  `startingSince`, even if ensure later fails. This is grace, **not** a
  launch fact. Do not reuse the seed for delivery or a running-start proof.
- `decision.after(at, ensured, down, paid_edit)?` for post-ensure registration
  or tool/Stop display. Only `Ensure::Spawned` adds grace. Preserve a proven
  running start's own mark and time. `Skipped` for no ensure, including a
  requested stop. `Unavailable` must be a confirmed outcome. An ambiguous
  exchange is not an outcome. No rest, start-process, death or late heartbeat
  detection here. The owner supplies those findings, not the hook client.
- Pass `Some(edit_down)` only on a paid, possibly edited tool boundary with
  an independent later edit-line read still down. Otherwise `None`, including
  read-only, recovery, Stop and owed registration. `External::warning` uses
  this only after unavailable and with no stop or start. Pass `showing` for
  an actual accompanying header so restart advice appears once. No warning
  delivery, evidence producer, live binding or durable receipt in this row.
