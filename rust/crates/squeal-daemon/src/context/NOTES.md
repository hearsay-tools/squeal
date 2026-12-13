# Registration and header facts (032-105)

Private scratch seam, not a command, transport or engine. `tx` is the borrowed
main `writer::Job` transaction or `writer::snapshot` after store validation.
`Snapshot::borrowed(tx, StoreKind::Main)` neither opens nor commits. Propagate
errors and do not retry an ambiguous mutation. The only writes in this module
are registration seed retention and cleanup. See also `consumers/NOTES.md`
and `squeal-hooks/src/header/NOTES.md`.

## Acquire before SQL decisions

After the lifecycle owner's `has_store` check and schema validation, call
`External::acquire(&scratch, &env, at, harness_process.as_ref(), live, vt, end)?`.
`env` is the selected `WorktreeEnv` (retained real root, explicit variables
and temp directory), `at` the observed epoch ms, `end` the original `Instant`
deadline and `vt` the producer's `squeal_keys::volatile::VtPattern`. No cwd,
ambient locale, Node discovery, Git process or fallback store. `ext.worktree()`,
`ext.head()` and `ext.policy()` give the id, checked HEAD and loaded policy.
A supplied H `Process` is looked up on the host. A missing namespace, dead
process or mismatch proves no identity. A bare pid only identifies what ran
at lookup. Command-hold process probes follow a short read-only snapshot;
any change to that row at projection refuses the decision.

`Presence { header, news, edit_down, rest, started, version, scanned }` is the
**owner's** worktree-specific decision at `at`. Supply the two
`squeal_presence::DaemonView`s (header and news, respectively), `Option<Down>`
from the edit-line view, H `Rest`, actual live start ms and live runtime
version (both `None` when down), and whether this live engine completed its
start scan. `Presence::down(d)` is only for a proven down view common to all
three, without rest. A socket, start request, SQL heartbeat or launcher exit
alone does not prove any of these. Never trust a hook packet for them.
Reacquire after external waits. Supply H `Display` with the installed command
and explicit zone for rendering.

## Lifecycle (104), then delivery (103)

- Adapter for `lifecycle::Seed`: `type Data = context::Seed`. In `read` return
  `ext.read(tx, key, harness)` for `(consumers::Facts, Data)`. In `save` call
  `data.save(tx, opened)?` on fresh open, repeat or at-stop in **that same job**.
  Supply `context::forget` for `lifecycle::Forget`: call with old pin before
  saving a replacement and with departing pins at end, sweep and expiry.
  Keep on compact/reload does not save. No debt at Stop means no seed.
- `Seed` itself cannot render. Save reads the actual registration including
  restored gaps, and attaches changed imports only for trustworthy closures
  (same owner or equal non-null keys, no unknown start-scan intersection).
  The scratch-only `dev.hook-seed:<sha256 of worktree + NUL + slot>` value is
  one v1 row per unpaid consumer, bounded to 1 MiB. It records generation,
  version, time, historical header including recorded hold descriptions,
  failures and ignored-config facts. No display command, primer, skill,
  environment, wire packet or receipt. Oversize refuses the registration job.
- After ensure, even with a new lifetime owner, use the **same pin** in
  `context::owed(tx, &pin)?`. `None` means no debt. Missing or incompatible
  evidence on a debt errors. For `Some(Owed { seed, primer, clear })` use
  `header::with_tail(harness, display.command, primer, |max| seed.render(&display, code, lint, max))`.
  This `Registration` never re-reads latest results or promotes them to current.
  Its `header` and `known` describe the seeded revision. The side owners supply
  the visible generation-matched code/lint lines, independently of main SQL.
- Only on successful acceptance apply the exact held `clear` and call
  `context::forget(tx, &pin)?` in that **same** main writer job. Roll back on
  failure. A stale generation cannot delete a successor's seed. No clear on
  abandoned output. A later eligible repeat is a new registration, not a
  replay of the prepare or a reconstruction of missing evidence.

## Header, context and warnings

`ext.status(tx, &pin, fresh)?` returns `Status` including H header and known
failures, raw status header, revision, commit told id, hold ids, grouped states,
keys and on-request files. `None` downgrades current evidence to historical
stale. Registration always uses this path. No inference from elapsed time.

`Some(&Fresh { worktree, revision, refined, files })` requires 101's complete,
nonquiet, peer-checked observation. Each `FileProof` carries the listed file,
key, pending phase, current `CheckProof`s (identity, outcome, fingerprint,
result key), optional trusted closure paths and observed live overrun bit.
Use `None` for an unknown closure. Resolve path ids at the projection boundary.
This reader compares the complete key set and SQL current checks, including
withdrawals and pending conflicts. It does not create the proof. Bind server,
engine registration and generation through the read, recheck after projection
and fence the vote even if the numbered revision has not changed.

- `ext.delivery(tx, &pin, fresh, &display, event, report)?`: `Event` is Tool,
  Prompt, Stop, Idle or Peek. `Report { transitions, failed, side, files }`
  describes admitted news, a delivered new failure, admitted side lines and
  the test entries' files. For side admission use the same snapshot. When
  `d.speaks`, pass `d.status.header.context(&display, d.news(), full,
  &d.changes, headline, d.notice.as_ref())` with `full` at Stop. Honor
  `d.changes.forget_rest` separately. No context-only report when quiet.
- On **edits only**, for uncovered coverage first call
  `ext.existing(&scratch, &pin, end)?` outside the decision transaction. It
  collects non-start changes outside registration gaps, releases SQL, then
  checks paths under this root. `ext.warning(tx, &pin, fresh, existing.as_ref(),
  display.command, showing)?` returns `(header::Warning, Option<Patch>)`.
  `showing` means this header is actually shown. Down needs neither proof nor
  path scan. Otherwise require a fresh, complete, refined listing and every
  closure. Use `warning.append(...)` for the remaining UTF-16 budget. Recheck
  existence and coverage before voting on the held uncovered patch.
- `Delivery.held` and any shown warning patch are proposals, never writes.
  Combine with the other owners' distinct slot patches. `Delivery.silent`
  is for a quiet accepted decision only (hidden commit or empty late clear).
  `consumers::apply(tx, &patches)?` must succeed. `d.contact` requests only a
  seen timestamp, not a tell. Use `pin.touch(tx, at, delivered)?` on contact
  or delivery. Empty idle polls do neither; the timeout owner handles seen.
  Only actual delivery advances delivered. A refused vote spends no held news.

## Limits and checks

The deadline is cooperative around filesystem and process operations, not a
syscall interrupt. Scratch requires a private stable clone. Limits include
8 KiB refs, 4 MiB packed refs, 1 MiB config and command row, 256 command
holders, 2,048 proof files or existence probes, 4,096 revisions and 4 MiB of
change JSON per range. Reject invalid or oversized evidence, not partial lists.
Slot permits are not probed in SQL; the shared reader retains published facts.

The baseline engine does not publish equivalent heartbeat/rest, running and
pending lanes, full checkpoint, refinement/rekey, edit timing, overrun and
commit report evidence on all paths. Inventory alone proves none of them.
No rekey row does not prove catch-up. Header estimates can only use recorded
samples. No dependency hint without a recorded Node failure and hashed
inventory. No fresh proof means no own count, late claim or uncovered notice.
This row does not publish producers, prune rekeys on behalf of settlement,
start an engine, bind the service or vote. `cargo test --locked -j 2 -p
squeal-daemon --test context` exercises real scratch stores, synthetic inputs
and actual H decisions. Process and launcher comparisons are later work.
