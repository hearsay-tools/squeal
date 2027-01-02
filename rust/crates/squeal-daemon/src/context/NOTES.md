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

The queue is in the engine's memory while the daemon runs; the store gets it at
the stop (032-575). A live proof puts its phases on the key rows. Any other read
beside a live daemon marks its lines `queueUnknown`, so no text says that a file
is not queued. With the daemon down the stored rows tell it.

A run writes its start beside the engine's own step, so for a moment a row and
the engine's copy can hold different phases (032-606). `proof::check` then says
that the read has `Moved`: the caller reads again and the store stays trusted.
If a phase still differs one second later, with no write to the rows of that
worktree since, it is damage. Then, as for any other difference, the read is
refused and the next publication writes every row.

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
  one v3 row per unpaid consumer, at most 1 MiB. It records generation,
  version, time, historical and recorded headers including original holds,
  annotated failures, origins, comparison digest and ignored-config facts. No display command, primer, skill,
  environment, wire packet or receipt.
- No number of failures refuses a start (032-665). Until beta.81 1,700 short
  ones, or 240 with long messages, did, and that session heard nothing for as
  long as they lasted. What bounds the row:
  - failures: the 200 that began last, and 256 KiB of JSON. A start has room for
    some 30. They stand in that order, so that one that began while a session was
    idle is named beside any number of known ones (032-679). A failure begins at
    the revision of its last step to `fail` from anything else. Those of one
    revision, such as a whole first run, stay in the order of files. The stable
    has the order of files alone.
    `more` counts the rest by validity and kind, so the text is the same as
    with all of them. What a session is told later depends on its views of the
    checks, which its opening writes for all of them, never on this row.
  - `changedPaths` and `ignoredPaths`, in both headers: 50 paths, and a count.
  - a group's `pendingOutside`: left out above 50 paths, its line counts them.
  - any other header field: left out above 32 KiB. Such a list never fits the
    10,000 characters of a start. `leftOut` counts these fields and one line of
    the text says so. `ignoredConfig` has the same bound and
    `ignoredConfigMore`.
  A row that is still over 1 MiB refuses the job, and the daemon's log says so
  with its size. A failed registration write is always in that log.
- The proof (`witness`) reads every check of the worktree again: 0.4 to 0.5 s
  for 46,000 of them, more on a cold disk or a busy computer. `Seed::by` ends
  that read when its hook needs the time (032-604). The row then has no witness
  and `short: true`, and its text says "Recorded at revision N; workspace not
  confirmed." with no count of matches. Never for a Stop, which needs the proof.
- After ensure, even with a new lifetime owner, use the **same pin** in
  `context::owed(tx, &pin)?`. `None` means no debt. Missing or incompatible
  evidence on a debt errors. Render `Owed { seed, primer, clear }` through
  the paid path below. The visible Code/Lint lines come from the retained
  generation in Main, never from a fresh read of either side store.
- Only on successful acceptance apply the exact held `clear` and call
  `context::forget(tx, &pin)?` in that **same** main writer job. Roll back on
  failure. A stale generation cannot delete a successor's seed. No clear on
  abandoned output. A later eligible repeat is a new registration, not a
  replay of the prepare or a reconstruction of missing evidence.

## Matching the original seed (032-163, join with 164 and 165)

- `External::read` uses one set of states and keys. Capture classifications
  before demotion. Seed `Facts.groups` and `Facts.slow_tier` from **those**
  lanes. Same rule on repeat and `open_at_stop`. In the latter job use
  `seed.capture_at_stop(tx, opened)?` for an ephemeral `Registration`, not
  `owed`. No debt to restore if rendering fails after that job commits.
- `saved.recorded()` is `None` for v1. Keep that legacy history conservative.
  A v2 `Recorded` has `header: Value`, `known: Vec<header::Failure>` and
  `origins: Vec<Option<squeal_states::model::Origin>>` in failure order.
  `Current` is a stored classification, **not** currency on disk. Check
  `recorded.witnessed()` before trusting any matches, even for recorded-only
  speech. False means at least one match lacked the local whole-file witness
  required by 143. Do not present it as verified. Corrupt witnesses error.
  The private scratch store and same-job open/save are trusted boundaries.
- `recorded::marks` uses 164's
  `header::RecordedHeader::decode(&recorded.header)` and its `slow_mark()`
  and `group_mark()`. Pass through `saved.at()`, `saved.worktree()`,
  `saved.ignored_config(display.command)` and original side inputs. Neither
  an ensure nor the absence of an engine proves a stored claim false.
- Only in the original consumer's `Cut::project` callback call
  `saved.confirm(tx, pin, &i)?`. Use 165's existing publication, not a
  reconciliation after seeding. `Some(Confirmed { header, known })` gives
  the **original** facts with fresh authority, never the later heartbeat,
  holds or results. `None` means no match or no witness. No promotion.
  Propagate errors, never fall back from a failed cut. Require projection's
  final guard, recheck after intervening work, fence server, engine, pin,
  turn and sides through offer, and vote only on the original patches.
- `test_news::Read::registration_digest` uses 143's existing verification,
  not a second result verifier or Stop policy. It binds the prior view,
  membership, keys, phases, origins, outcomes, local runs, markers, ledger
  and peer growth. Also compare settled policy, HEAD, install/refinement,
  closures and peer ownership, debt and tier slots, header and annotated
  failures. Reject live-only phase changes even if the totals still agree.
  Reconciliation, a new consumer's shared marker or a time-dependent header
  can prevent a match despite identical test outcomes. No filesystem lock.
  The 102 reader's caps apply (32,768 files, 262,144 checks, 128 MiB charged),
  plus 128 MiB for metadata and slots and 512 MiB for hashing borrowed
  closure JSON.

**D15 comparison.** 0.1.811 (`981fd1f5`) `slow-told.ts` on Node 22.19.0
and 26.13.0, using the actual registration and tell functions with a 5,000
`w` group: `current` to `not run` and `[1,1,0,0,7,null]` to
`[1,0,0,1,null,null]` both change once, then neither changes. Rust
`tests/context/recorded.rs` checks the same slot bytes and next two reports.
The old demotion seeded `not run` early and hid that change. TS can claim
currency even down (155). Identical SQL survives an unseen edit, so Rust
requires a guarded cut (`tests/context_confirm.rs`).

## Producer facts in a registration (032-254)

`Seed::record` and `Registration::confirm` both call `producer::annotate`
inside their existing Main transaction. `Status.known` alone has base checks
for names, validity counts and observations at Stop. Render failure blocks
only from the registration. The captured order, original validity and
observation survive demotion. Confirmation compares the enriched failures
before promotion. It never rewrites the seed or refreshes facts at vote.

- Pair failures with `test_news::Read::failures()` in check order. Use the
  verified whole-file run, epoch, historical key and optional file remote.
  Restore JS display units. Refuse ambiguous checks or fingerprints.
  `squeal_states::ScratchFailures` probes `(check_id,key)` once per candidate,
  not the history. Require the exact run, epoch, origin, commit, outcome,
  fingerprint (D14) and for own runs the selected revision. An inherited
  or imported failure requires both maps and its source, not a local hit.
- Missing or replaced evidence means `recordedUnknown`. Setup has neither
  field. A caller needs that same producing row, intact `failure_texts`,
  equal first throw in JS units and a matching stack. Never rederive a
  missing fingerprint from damaged text. Reject contradictory evidence.
- Only the failures that the row keeps are attributed; the rest are verified.
- Additional 8 MiB for metadata, exact rows and repeated remote/retry text.
  Above it `recordedUnknown`, never a refusal: the stored errors of 240
  failures can have 8 MiB, and so have the maps of about 36,000 (032-665).
  Index remotes by run then file, retries by file and historical key. The
  newest non-`noResult` request wins. Scratch records neither load nor flips itself. Preserve
  kept load if present, otherwise null. Never infer `noEarlierPass`.

**D15 comparison.** See `research/wave-7-producer.md` (253). TS 0.1.811
with the two maps recovers A's time before replacement, not after. It
can still show B's caller at A's throw. Rust previously lost even A's
time. It now restores A's time and caller only before replacement, since
B's stack proves nothing about A. A pass before a same-key failure left
no scratch flip note. `tests/context/producer.rs` and `producer/guards.rs`
cover replacement, missing evidence, placement, JS units and bounds.
`tests/context_confirm.rs` changes only the shared epoch: confirmation
fails and the owed registration retains its original facts.

## Paid presentation (032-175)

- `Step::collect` reserves the exact receipt turn for paired and renewed
  registrations. History skips the engine. Otherwise call `Owner::published`
  once, not refresh or discovery. `None` permits recorded speech; an error
  at any stage refuses the offer. A cut runs `Prepared::registration(tx,
  pin, harness, display, Some(&i), Budget::Shell(prepare))` in `Cut::project`. Only a successful
  `seed.confirm` match can use the live form. The OpenCode wait policy,
  when requested, comes from the same projection or a separately checked
  acquisition without a cut. Kept and Pi handed paths do not collect.
- `None` inputs or a mismatch render the **original** witnessed counts,
  failures and group actions with an explicit recorded scope. A legacy or
  unwitnessed seed keeps the conservative form. Empty unlisted startup
  without failures or tiers retains its advice and budget. `Prepared::registration`
  without live inputs is recorded-only. First Stop calls
  `seed.render_first_stop(&display, lines, confirmed, room)` with the
  remaining UTF-16 room. Preflight before committing a debtless registration.
- `Cut::project` rechecks after rendering. In one final Main snapshot require
  its durable guard and `Admission::revalidate` (turn stamp, debt value,
  bounded seed digest and both retained lines, including hidden progress).
  The lease checks server and consumer authority on offer. Vote on the
  original bundle, not newer results. A negative vote leaves debt. A later
  eligible repeat opens a new generation. No atomic filesystem snapshot.
- Paid registration uses `shell::registration_with_tail` (185) with the
  original event, skill and stored primer. The display and shell must use
  the same command. Only standalone rendering and explicit size tests
  use `Budget::Shared` including primer. Refuse incomplete
  output, never clip and clear. No long-group or debtless Stop waiver.

**D15 comparison.** See `research/wave-7-registration.md` (155). TS 0.1.811
prints one current failure and all one file from stored current inputs, even
without live proof. Prior Rust printed zero and one stale for a confirmed
failure and could invent a manual run command on demotion. Rust now agrees
on confirmed counts. Without proof it says inputs matched **at registration**,
not on disk now: an unseen edit can leave SQL unchanged. See `tests/service/
boundary/presentation.rs` for loss, changed and absent publications, engine-free
history and recovery then two quiet boundaries. `tests/delivery/registration.rs`
checks the saved group command and unchanged marks even after key removal.

## Header, context and warnings

`ext.status(tx, &pin, fresh)?` returns `Status` including H header and known
failures, raw status header, revision, commit told id, hold ids, grouped states,
keys and on-request files. `None` downgrades current evidence to historical
stale. Registration separately retains the original projection. No inference
from elapsed time.

`Some(&Evidence)` requires 101's complete, nonquiet, peer-checked observation.
The status reader borrows the sorted files and current checks. The edit warning
uses trusted paths from the same read (`None` for an unknown closure).
This reader compares the complete key set and SQL current checks, including
withdrawals and pending conflicts. It does not create the proof. Bind server,
engine registration and generation through the read, recheck after projection
and fence the vote even if the numbered revision has not changed.

- `ext.delivery(tx, &pin, &status, fresh, &display, (event, report))?`: `Event` is Tool,
  Prompt, Stop, Idle or Peek. `Report { transitions, failed, side, files }`
  describes admitted news, a delivered new failure, admitted side lines and
  the test entries' files. For side admission use the same snapshot. When
  `d.speaks`, pass `status.header.context(&display, d.news(), full,
  &d.changes, headline, d.notice.as_ref())` with `full` at Stop. Honor
  `d.changes.forget_rest` separately. No context-only report when quiet.
- On **edits only**, for uncovered coverage first call
  `ext.existing(&scratch, &pin, end)?` outside the decision transaction. It
  collects non-start changes outside registration gaps, releases SQL, then
  checks paths under this root. It leaves out each path that is odd, and gives
  no hint where that takes too long: the hint never ends a hook (032-1042).
  `ext.warning(tx, &pin, &status, existing.as_ref().zip(closures),
  display.command, showing)?` returns `(header::Warning, Option<Patch>)`.
  `showing` means this header is actually shown. Down needs neither proof nor
  path scan. Otherwise require a fresh, complete, refined listing and every
  closure. The files of each project's environment (`environment_walks.files`:
  the runner's configuration with its imports, setup files) count as read, as every
  test depends on them (032-1283). A project without that list gives no hint.
  They are never told, so `External::uncovered` leaves them out before it passes the
  closures: else each later hook would read all of them again.
  Use `warning.append(...)` for the remaining UTF-16 budget. Recheck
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
holders and 32,768 proof files. Changed paths and revisions have none: a session
reaches any number of them. Reject invalid or oversized evidence, not partial lists.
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

## A runner that cannot list (032-1276)

- `runners.rs`. Its files lose their keys, and that is news of no test: until
  this row a running session heard nothing of it, only a start or `status` did.
  Now the next hook says it, once, with the reason that the engine recorded in
  `failed-runners.<worktree>`. At a tool, a prompt and a Stop, and through the
  waiter of an ended turn while that turn still owes files. Not before an edit.
- The mark lies in the slot of the holds, with the cause `runner`. No hook reads
  one slot more, the quiet read has one more `meta` row. Stable 0.1.812 drops a
  cause that it does not know. A runner that lists again loses its mark without
  a word, so the next failure is told again.
- What is "the same reason": `cause`. Of a remote only whether it refuses. A
  second reason of a refusal is not told (`status` has it): times, counts and
  machines move in that text. Missing packages are one cause, whichever they are:
  one install lacks one after the other. Anything else is compared without words
  that look made up, such as the names of temporary files.
- Beside a remote each call goes through a lane, and its error named the call:
  `invalidate: runner host: X` of the live host, then `testFiles: runner host: X`
  of the retry. The session heard X twice. So the lane hands on the bare cause
  (`ClientError::why`) and the engine adds no call name (`discover.rs`). Never
  take such names out of the finished text: X is the user's own and may look so.
- A config that hangs is told twice, half a minute apart: `invalidate #7 timed
  out`, then `start #1 timed out` of the next host. Only a field from the client
  up to the stored row could say that both are one lost call.
- A start marks only what its text names (`Header::names_failed`).
- Beside a failed runner no publication proves anything, so a Stop comes to the
  recorded read at its cut, after about 1.5 s, as for a recorded failure
  (032-1059).
- An install that a look finds whole for a moment and then incomplete again is
  told twice. Measured with an in-place install of 20 s and five edits in it:
  once. Without an edit nobody lists meanwhile, and nothing is told.

## Import lists that are still open (032-1425)

Right after a start the engine has results by import lists that its runner has not
confirmed. Only a live proof knows their number (`Evidence::unconfirmed`). `project`
puts it into the live header as `unconfirmedImports`, the counts line then says that a
failure may still come, and `confirm` leaves it out of its comparison with the seed.
`Evidence::open` names the files: a test command is not denied for one of those. The
guards compare both fields (`Evidence::same`): a list that opens again, or gets
confirmed, makes the cut another one, and the proof is taken again.
