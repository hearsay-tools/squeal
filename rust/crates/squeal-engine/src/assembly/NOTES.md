# Driving a registration (032-54)

`assembly::WorktreeEngine` has one owner. Use an isolated loop per root, not
one thread doing all starts, git observations or file reads for a clone.
There is no store connection, socket, shared capacity manager or runtime here.

## Start and drive

* `Registration::new(env, cli, incarnation)` takes `squeal_worktree::WorktreeEnv`,
  the absolute bundled CLI file and a **fresh** run-id prefix (also on restart).
  Use a canonical root and a separate existing scratch directory per registration.
  Supply the worktree's entire environment, including PATH. A resolved pin
  changes the host executable and PATH; otherwise the explicit session Node
  starts the host. A `nodeTest` entry's own `node` (default `node` on that
  PATH) runs tests. It need not equal the host. The handshake supplies host
  identity. The project probe belongs to the host session. A change to the
  node:test command search invalidates the session and bars an in-flight
  result. Preparation records every PATH candidate (including misses), its
  executable link and target metadata, and direct `#!` interpreter chains.
  Execute permission is not evidence that exec stopped there. A missing
  interpreter can send it to a later candidate. Recheck all observations
  at polls, launch, completion and writer ack, without changing submitted
  batches. No child or file read per poll beyond metadata/access checks.
  Only the host's probe supplies the project version and build. A change to
  even an unused candidate can conservatively cost a new session.

  Fail closed on more than 256 PATH components, unreadable executable
  headers, a truncated 512-byte shebang line or over five interpreters.
  This is not a loader emulator: it assumes stable system loaders and
  credentials. It cannot detect an unchanged wrapper (including `env`)
  choosing a different backend, or swaps entirely between observations.
  No `chdir`, process environment mutation or inherited engine config.
* `WorktreeEngine::start(reg, Seed::default(), now)?` reads ordinary policy
  and registers the native feed. Startup can fail. The first step requests a
  full pass. `now` and returned wakes are absolute monotonic ms. Call
  `step(now, epoch_ms)?` again at the wake, after an acknowledgement or
  when new external input arrives. A wake equal to now means more work;
  bound turns before serving other control messages. Never wait for an edit
  alone. Runner polls are at most 5 ms apart in the absence of other work. A
  run on another machine asks for none: `reg.ring` is called when it answers,
  so wait for that, and step after 25 ms at the latest for its events. A step
  takes 64 events of a session and asks for the next one at once if there
  are more.
* `step_with(now, epoch_ms, offer, event)` uses the scheduler's `Ask` and
  `Option<Grant>` instead of unlimited local offers. These are synchronous
  capacity observations, **not leases**. `active_tiers()` gives every admitted
  tier including allocation through its own result ack. There is no cross-worktree
  reservation protocol. `event` consumes `squeal_wire::Event` immediately,
  including the hook before sending `forced`. Do not block or retain a growing
  event history. Only a terminal report can prove results. `step` discards
  notifications after internal handling. `cancel()` sends stop, not a result.
* `request(files, until)` releases and promotes named misses from a ready
  inventory, including lookup-only baseline misses. `hold_until(Some(t))`
  pauses admission and ordinary preemption, not deadlines or observation;
  `None` releases. Pass `set_load_per_cpu` the latest measurement (default
  no pressure). Supply idle and unused facts via `set_idle` and
  `set_unused` at the engine's last step time: only the exit counts from
  them. Whether an agent is in a turn is another fact (032-903): when
  `asks_paused()`, answer with `set_paused(Some(_))` and step again. A start
  spends the answer, `set_paused(None)` takes it back. A policy reload resets planner
  clocks but keeps those facts, admission hold and queued misses. `idle_due`
  signals the effective worktree exit bound, not a clone shutdown command.
* `status()` is a snapshot, **not** a synchronous disk read. `ready` means
  a usable inventory, not all tests settled. `files[].known` is historical;
  `current` also requires a live complete key, settled phase and trusted states.
  Inspect the states: accepted includes failures and skips. `phase == None`
  includes not-yet-requested misses. `running` includes verification and
  pending result ack; `executing` is a still outstanding runner call.
  `problem` means uncertain recovery (retry after 1 s, from
  the third failure in a row after 2 s, doubled up to 30 s; an edit or
  `retry_failed` ends the pause); `last_loss` survives
  recovery. `conflict` holds dispatch. Native hints may not have arrived or
  finished debouncing. For a fresh observation call `reconcile()` then drive
  through writes to ready. There is no atomic git/filesystem snapshot.
* `logDir` is an exclusively created private directory per dispatch, not the
  shared temp root. Node reads graphs by file index, which starts over in
  each tier. Keep this scratch through result retries. After ack remove only
  that directory's contents without following links (8,192 entries, 16
  levels); cleanup errors appear in `last_loss` and never undo a commit.
  Shutdown without a pending result also cleans up. An abandoned registration,
  unacknowledged shutdown or failed cleanup can leave scratch in the caller's
  temp. Retire that temp only after its owner and writer are both finished.
  The live journal reserves a `RunArchive` before writing the result (032-1131).
  Only after the main store commits, before ack, does `finish` move the files
  by rename, copying only between mounts or without rename support. Failure
  drops the partial directory, not the result. A reader between commit and
  `finish` can still see no log. Only output, events and reports go to the store's
  `runs/<id>` (0700 directories, 0600 files); the graphs stay in scratch.
  A container stages its JS output before releasing the mount. A remote
  contributes only the files and bytes its wire returned. A missing log
  does not change the test verdict.
* `shutdown(self)` stops an active call, closes hosts and drops the feed.
  Resolve pending writes first. For a final report use `cancel` and keep
  stepping to its ack before shutdown. Shutdown itself discards uncommitted
  work. Wire owns the direct child, not detached test process groups.

## Native and container hosts (032-279, integration for 032-280)

* `Registration::new` needs an absolute `cli` path. Only JS hosts open it.
  Supply the worktree's own git executable, HOME, PATH and scratch even
  when `session_node` is `None`. Resolve a local Node only for local JS.
  The engine reads `pytest` and the project `container` field directly from
  settled policy. No synthetic JS host or global environment is needed.
* `Registration.processes` defaults to empty. Populate it only with trusted
  `ProcessProject { project, file, argv }` values. One project checks one
  worktree-relative file with the exact argv, from the root, without adding
  arguments or an implicit shell. List additional inputs in policy `inputs`.
  `requires.commands` is prerequisite metadata, never execution permission.
* A native worker owns its admission snapshot across asynchronous calls.
  Each run has its own cancellation flag. `step` polls, including while a
  retired worker closes, and does not start a replacement until it exits.
  Native host PIDs in details are the owning process, not transient child
  PIDs. Use `cancel()` and then `shutdown()`, not signals to these IDs.
* Local pytest uses the admitted venv hash and activated environment. The
  initial file closure grows via observed imports and session inputs. New
  reads cannot certify the earlier selection. Unknown or unassigned failure
  evidence is not a test verdict. Observe `problem` and `last_loss` too.
* `ContainerRunner` owns live consent, launch and cleanup. All configured
  targets require Docker on the supplied PATH. Pytest uses Python inside
  the image, the bundled reporter and private event files. A JS container
  needs Node inside the image and the checked-in CLI bundle on the host.
  One runner host stays open in the container over `docker exec` between
  listings and runs (`container/js/warm.rs`, 032-888). The engine tells it the
  edits as it tells a local session. Container, target, image and install are
  compared before each question, and the container and image again after each
  run; a result of a container that moved is dropped. A host for another
  container or install is closed. A lost host takes its container with it, and
  the question goes to a batch with a host of its own, which sequences the same
  protocol. Three losses without a finished run between them, and the project
  has only such batches until its worker ends; a note in status says so. Both
  ways check the exact handshake and root stat. Docker success alone proves no
  results.
  A container is removed by its engine, also when the worktree is gone: Docker
  then starts in Squeal's temp folder. What a killed daemon left goes at the next
  launch in this clone, if git no longer has the worktree's folder that the
  container's label names and no living process owns it (032-980).
  Re-admit after a slow completion inventory write, then compare fresh keys.
  A container that passed all five checks is asked one question before each
  further command: the same start of the same container (`StartedAt`, as a
  restart keeps the ID), the same image behind the target's name, and the same
  worktree on the host. Anything else is checked in full again (032-888).
  One `sh` stays open in it over `docker exec` for what is asked inside: the
  packages, the file of Node, the probe and the import graph of pytest
  (`container/shell.rs`). An answer ends with the random name of its question.
  A shell that gives no whole answer in time, or whose question was cancelled,
  is dropped with all that it may still say, and a `docker exec` asks instead.
  After three such shells in a row, containers of that image get no other. A
  shell counts only after a look at the container that began after its first
  answer and found the start that was checked. No process outlives its
  container's end, so each later answer comes from that start. Directly before
  and after a run of a JS host only the shell is asked; the full look follows
  before the result counts (`producer_ready`). The graph and the probe of pytest
  are asked while the full look goes on, and an answer counts only if that look
  found nothing moved. A run of pytest starts after its look, over a second
  shell that stays open for the next run (`Beside::run_open`): that saves the
  start and the end of a `docker exec`. Its output and its exit code are files
  on the shared mount. A run that was cut, or whose shell died, takes its shell
  along. The shell ends with its input: with the worker,
  the daemon, or a kill of either.
  A question without a change since the last listing gets that listing again
  (`container/kept.rs`), if the image, the target and the packages are the
  same. For pytest the probe in the image says so each time, as the host cannot
  see all that it reads. For JS the install on the mount is compared here, and
  read once more when a listing ended, beside what comes next (`Install`), and
  the file of the container's Node. `docker exec` can install packages of the
  system in a container that runs, so each key reads their list again.
  Pytest keeps bytecode only of the image's packages, per container. A folder
  that holds, or leads to, anything of the mount is never kept (`start.py`).
  Python trusts a source's size and time, which `pip` can leave as they were,
  so all of it goes once the kernel's change time says that a source, a link or
  a folder on the way to it is newer than the kept bytecode.
  The next run then keeps in a new folder, as one beside it may use the old.
  A changed image or Python install requires selection under the new key.
  A comparison of published Python inputs with the disk starts Python only
  if the environment's link or the program behind it changed, or if nothing
  proves that this very program answered: a script or a shim started another
  one, the answer is of a shared libpython, or there is no `/proc` (macOS).
  So does a listing after the first one of its worker (032-745, 032-981).
  Explicit shutdown reports cleanup errors. Drop is a fallback.

## Quiet and owner-loop observations (032-59 for 68)

* Poll `engine.control() -> Control<'_>`, not `status()`. It checks host
  loss, reads counts (`files`, `hosts`, `events`), revision, `ready`,
  `quiet`, `pending`, `running`, `executing`, `conflict`, `hold_until`,
  `idle_due` and borrows `problem` and `last_loss`. No walk of file states
  or cloning `Known`. Copy only bounded diagnostics into a shared snapshot.
  `ready` is also the gate for `request` and full status. It excludes any
  pending write, deferred batch, reconciliation, loss, conflict or recovery.
  In quiet it means **requestable last inventory**. No file claims `current`.
* After an idle/unused bound (`idle_due`) or a shorter owner-selected idle
  period, call `engine.quiet()?` when ready, not running and not already
  quiet. Service explicit refresh replies first. `Ok(true)` means closed
  or already quiet. `Ok(false)` means not ready, still running (including
  result ack), or work is runnable now. Drive normally, not a close loop.
  Close is synchronous per host, with `close_timeout` for the reply and
  again for exit. On error surface the loss and step for reconciliation.
  Quiet does not reset idle clocks, release a tier, or retire the owner.
* Every 30 s the watch asks for a full pass. One that finds nothing, while the
  keys stand and nothing waits, doubles the pause to the next one, at most to
  5 min (032-1220, `seldom.rs`, the rule of 024 D4.2). A tick that comes earlier
  asks only for what no event tells: the runners, settings, packages, linked
  folders and files outside, HEAD and its settings, the index, git's own lists
  of ignored files, and the times of each folder that a test lists, since git
  can ignore it. If one of them moved, or cannot be read, the full pass
  comes at once. Any other pass brings the 30 s back: after an event, a loss or
  a failure, for a hook or a request. The passes for a run that ended (its
  listing, the look that judges it) leave the pause as it is while they find
  nothing, and it begins anew with them (032-1284). A name that a run has read
  since and that is not there, now or before, is nothing (`found_nothing`,
  032-1325). A folder or a pipe there is something, though it has no record
  (`Pass::occupied`). The name needs new keys, which `withdraws` still says. They can come between two
  ticks, so the last tick of a pause comes early enough to end it in time. The
  listing for a run that ended needs one pass, the one that closes it: the one
  before it is left out (`Watch::may_skip`) while no event came, the rules are
  those of the last pass and nothing moved that a tick asks for. That holds too
  when the listing has begun in the step in which the run ended (`relist_ended`,
  032-1325), as for a run on a lane that takes no slot. The look that
  judges a run is always made. With no commit yet, during a merge,
  without a complete inventory, and where `Watch::may_wait` is false (always on macOS), each pass
  is made. A mount over a folder of the tree is a loss at the next tick. An hour
  that the computer slept counts by the wall clock. Three
  changes no watch tells and no tick asks for, so they are found at the next full
  pass, after up to 5 min instead of 30 s, as in the stable: a write through a
  shared memory map, new content of the global list of ignored files, and a
  link to nowhere in a folder that a test lists with all below it, once a folder
  comes to stand at its target outside.
* Keep calling `step_with` on input, writer ack and returned absolute wake.
  Keep polling during writer waits. Native polls (25 ms) and full passes
  (30 s and longer) continue. With nothing under way `rest()` names what to wait for
  instead of the native poll (032-591). Ack even unchanged
  `Write::Revision` passes. These can
  advance the ledger epoch without publishing inventory. The engine retains
  the old index for impact and key comparisons only. Named hints, changes,
  touches, moved listings, HEAD state changes, watch loss and project command
  changes wake discovery. On unchanged periodic passes also check policy,
  pin and per-project install fingerprints, including ignored patches.
  This is not a JS scan. Host-only changes outside those observations need a
  wake. Neither silence nor the periodic comparison proves fresh results.
* `request(files, until)?` on quiet promotes from that inventory and wakes
  immediately. For new names or an explicit refresh call `reconcile()` and
  drive until `control().ready && !control().quiet` or report unavailable.
  `reconcile()` immediately fences requests, even before the next step.
  It drops a listing under way. For a question about pytest or a container,
  while `answers_in_turn()`, wait for `listed_since(asked)`, and call it only
  once `offered()`: else questions that keep coming hold every run back.
  On wake, normal preparation, handshake, full discovery, observation and
  inventory ack precede dispatch. Re-key or delisting can supersede a request.
* Held, delayed and manual work can stay queued without hosts. A real
  scheduler sleep is remembered until its deadline or an eligibility change
  (request, inventory, hold, idle or load threshold). Capacity denials are
  not cached. A quiet eligibility probe supplies a synthetic local offer and
  immediately rolls back a start with `NotStarted`. Scheduler ids may skip.
  No external offer, host run or reservation for this probe. Only account
  `active_tiers()` after a step, through each one's result acknowledgement.
* A tier with an entry whose key is not the published one is taken back too.
  Its stale files are queued at that key, the others as they were, and
  `last_loss` says so. The runners go on, since they know no keys (032-673).

Tier estimates use the greater of whole-file time and summed case times,
rounded up once. No measured duration means unknown, not a measured zero.

## Wave 6 writer boundary

Read `pending() -> Option<(u64, Write<'_>)>` after each step. Serialize an
owned batch with the engine's `worktree()` and resolve ids **on this engine**
using `ledger().paths().require(id)`. Preserve raw git bytes. No local ids,
scheduler numbers, borrowed views or live indexes cross the writer boundary.
One token per registration at a time. Enqueue outside any database transaction;
keep stepping during writer latency. The engine can drain events, poll or stop
a run and take one deferred native batch, but cannot apply a later observation.
The writer never waits on the engine within a transaction.

1. `Write::Revision(stage)` includes stat-only and no-revision passes. Persist
   `updates` (including removals) and the numbered revision, if any, in one
   transaction as in the crate notes. Acknowledge even a no-op. Impact is
   computed against the old index **before** accepting each pass. Affected
   files stay barred through reverts, including changes to directory views,
   declared membership and install patches. First discovery of an ignored
   input seeds it without an edit. Restored ignored rows may be unverified
   until discovery resolves the exact inputs. Raw changes that cannot be sent to JS
   force a whole-host restart, not lossy path substitution.
2. `Write::Inventory(index)` is a **full replacement**. Diff prior persisted
   membership including deleted files. Iterate `inventory_files()` and
   `index.get(engine.ledger(), &file)` for keys, inputs and walk evidence.
   `index.projects` supplies environment records, install and import proof.
   Preserve unknown/unmade inputs as such. `learned()` when present contains
   the local report's observed and startup rows: merge sets monotonically by
   file and project, including growth from a run whose result cannot stand.
   Merge idempotently also on `Results`. Do not replace accumulated observations
   with the last delta. Inventory is not evidence that any tests passed.
3. `Write::Results(batch)` follows verification (or explicit loss). Follow
   `../outcomes/NOTES.md` for provenance, latest states, retired checks,
   failures and transitions. Only `Decision::Accepted` can write keyed results.
   A stale run may have no state delta. A lost run without results can
   submit its terminal batch even if the root is no longer readable. Copy notifications out, but publish
   them **only after commit**, tagged with their revision. A later edit may
   already be pending. Do not equate committed with current.

On rollback retry the same token/data via `pending()` without ack or rerun.
On success `ack(token)?` exactly once. On ambiguity or failed application
restart from a single trusted snapshot: `Seed { revision, rows, exact, known,
observed, globs }` holds raw path/`Record` pairs, `TestFileRef`/`Known` pairs with
original provenance and fingerprints, and merged `observed`/`environmentObserved`
in report shape, plus expanded module glob markers. Local stat and listing
trust is rebuilt. Never reuse a foreign seed. A result run id includes a
registration-local increasing sequence independent of planner replacement.

### Shared inputs after seed (032-74 for 67 and 68)

Call `engine.merge_shared(observed.as_ref(), &globs)? -> bool` on the owner
thread. Supply the same committed inputs as `Seed.observed` and `Seed.globs`
from one snapshot. `WorktreeEngine::start_shared` can borrow the shared fields
of that snapshot instead of taking them in the seed. After seed, a complete
chain of self-contained, strictly additive peer reports can be merged in order
instead of the full snapshot (032-1113). No result or revision import.
See [keying](../keying/NOTES.md)
for the union rules.

* Check the shared growth stamp after seed, at refinement and before giving
  a fresh answer. Read evidence and stamp together. Release the read before
  calling the engine. Advance the seen stamp only on `Ok`, to **that read's**
  stamp. A local write can race a peer and commit a union the engine hasn't
  seen. Don't take the writer's stamp as proof. Recheck after writes before
  dispatch, completing a flight or answering. If growth keeps racing refresh,
  bound the wait and return unavailable.
* Call between writes, including while quiet, discovering or running. If
  `pending().is_some()`, the merge returns `WouldBlock` without reading
  inputs or changing the token or evidence. Keep polling. Resolve the write,
  then retry before using readiness or stepping again. On other errors do not
  advance the stamp, dispatch or claim freshness. Recover from trusted data.
* Validate and retain the whole snapshot. Once published, only growth for
  a project in the last acknowledged `Index.projects` fences that selection.
  Reads of named test files withhold those files only (`grown`): hooks still
  compare the others with that publication, and the next scan keeps their
  walks (032-525). An unlisted file fences nothing. Before the first
  inventory, see [cold discovery](#cold-discovery-032-81).
  A replacement config must key from the full union before publishing. Until
  then its new projects need no extra pass. Historical scheduler slots and
  the config on disk do not identify the selected projects.
* `true` immediately revokes readiness and calls `reconcile()` even without a
  local edit. Drive through new inventory ack. No need to ask again on every
  turn. A flight keeps its original selection. Normal completion rekeys with
  both local and shared observations, or shows that this would make the keys
  just saved (`stands_keyed`). A changed key means stale, not a pass
  at the larger key. An already submitted result stays history at its own key.
* `false` leaves readiness and discovery alone, including a capacity retry.
  Losing a turn to reconciliation would withdraw the owner's FIFO request
  even before expiry. `false` does not itself satisfy
  an explicit refresh: call `reconcile()` once for that request if growth
  hasn't already done so, and wait for `control().ready && !control().quiet`
  with the stamp still current. That says nothing about unsettled tests.

From `rust/`, run `--test peer` with both Node orders as below. The linked
roots use the bundled node:test host and in-memory acks. W and P load
different modules at runtime. W's reconciled key after P's report matches
W restarted with both reports, without treating W's prior result as current.
No database race or stamp implementation is exercised here.

### Cold discovery (032-81)

Before first publication, fence all growth unless the prepared scan proves
membership. Count **every** accepted environment, including projects with no
files. For each host still awaiting environments, use only a project name
that `Scan::poll` enforces on every returned environment. A host without such
a name (Vitest) keeps the whole scan conservative until its reply. Never use
a partial file list. `WorktreeEngine::discovered_closures()` counts retained
closure replies, not projects, freshness or total work across retries.

`tests/peer/admission.rs` measures logical steps, not elapsed time or idle
polls. One file each in `left` and `right`. Inject a growing `app` startup
snapshot after each closure, after ack and after the first denied turn, up
to four distinct additions. Before the fix, the probe exhausted all four
after `left`: four discarded scans, five `left` completions, no inventory
or offer until growth paused. The no-growth control discarded zero scans.
Both eventually submitted and acknowledged once, with three asks and one
grant. With the fix, the control and growth traces match:

| Step | Event |
| --- | --- |
| 1, 2 | `left`, then `right` closure. Zero discards. |
| 3 | First inventory submitted (not ready). |
| 4 | Exact token acknowledged in memory (ready). |
| 5, 6 | Lanes 0 and 1 offered, both denied by the test callback. |
| 7, 8 | Lane 0 offered again, then granted. One local tier starts. |

This does not identify a cause of the Wave 6 smoke timings, measure the
writer or guarantee service under relevant growth. The separate 032-74
case uses real capacity and still checks the published waiter's FIFO place.

### Exact inputs at restart (032-52, 54, Wave 5 R2 B3)

While `Write::Inventory` is pending, copy `engine.inventory_inputs()?`.
It returns `ExactInputs { worktree, revision, names }` from the exact file
set just registered and verified by keying, including optional lock candidates.
Names are raw relative bytes, **not** ledger ids, directory markers, patch
prefixes or guesses from project names. Replace membership on commit, never
union it across scans. On rollback discard the tentative copy or retry the
same token. Do not query the next registration to reconstruct the old set.

Wave 6 must supply `Seed::exact = Some(inputs)` only with the complete
`file_hashes` rows from the same trusted worktree snapshot. The engine rejects
a different worktree or revision. Matching those fields alone is insufficient:
stat-only updates, new inputs and inventory replacements need not advance the
revision. The writer must prove commit ordering and association too, including
a crash between a revision write and inventory replacement. An existing row
supplies the comparison bytes. A prior exact member **without** a row supplies
prior absence. Both are `Unknown` until observed and acknowledged again.
Neither a missing row alone nor a historical result proves prior absence.

No new persistence format ships here. If the writer cannot reconstruct trusted
membership (legacy, partial or mismatched evidence), pass `None` and retain
ordinary first-discovery semantics. An ignored re-add while stopped can then
remain lookup-only. Do not rely on stopped edit admission until that association
is available. `tests/assembly/ignored_seed.rs` exercises the in-memory writer
boundary, not durable recovery. It compares a stopped recreation to a live one
at the same key and revision, and replays unchanged absence without dispatch.

## An edit's own tests before a long listing (032-560)

While this start has no whole inventory, an edit gives a first part
(`first.rs`): the edited test files and the tests named after an edited source
are walked, keyed, published and run. Then everything is listed. No first part:
without an edit, when more than `tierSize` tests are named, for a runner with at
most `whole_listing` test files, and with a kit or an analysis of a commit.

Often several tests have the source's name and none is near it, so by its name
none is surely its own (in Squeal's repository 259 of 1,644 sources). All of
them are walked, if no more than `tierSize`, and `covers` keeps those that load
the source (032-761).

## Which tests of an edit run first (032-761)

`cut` chooses an edit's work as TypeScript does (`edit-cut.ts`), also in the
first list after a start and in one that a runner made anew (`ask_late`): the
edited tests, the sources' namesakes, for a source without one every direct
importer, and the `tierSize` shortest others. The rest runs in the background.
The order in it is our own: TypeScript puts a source's own tests among all its
direct importers, by duration alone. Here every test that has the source's name
and loads it (`Cut::named`) goes first, with the edited tests. That adds no
file to an edit's work: a test that loads its source through others takes one
of the `tierSize` places.

The walks of a part say what the edits reach (`scan::reach`), those kept from
before if there is one of every file, else those of the listing when it is done.
The runner is asked only if its walks do not name their imports. Vitest can read
every file for the answer, in one call that nothing ends. The next edit waits
behind that call, and after `call_timeout` the runner is lost and the listing
starts again (032-959). The same holds for the second question about the sources
without a namesake. On a lane the limit is the message's own, 120 s.

**A lane's limits (032-1363).** Each message to a machine has its own, which the
connection keeps: 120 s, 30 minutes for an install. `call_timeout` counts only
while none is open (`OpenCalls::idle`): a git look, reading what is to be sent, a
wait for a machine that wakes. It once covered all of it together, and one
install after a lockfile change cost the connection and the list. A machine that
is gone is noticed by ssh (`ALIVE`), not by these limits.

The answer is about every path in `changed`. A scan may have been told of
others (`invalidations`): an earlier listing that ended before it counted took
its edits off that list, and after a start the first look at a folder names the
modules whose globs list it, though nobody edited them. `ask_late` then asks the
walks again, about `changed` alone. Without that a repository with one such
module listed twice after each start, and the direct test of an edit made
meanwhile waited with all its other readers for a quiet moment (032-1000).

What changed before the start, for example by a pull, is in `changed` too.
Those files can reach hundreds of tests directly. So `Cut::fresh` holds the
answer about the edits since the start alone. A test that such an edit reaches
gets its place among the edit's tests from that answer. If it gets none there,
it runs as a test of the older changes would (`Rest`): none is left out, and
all are behind the edit's own. The older tests have `tierSize` places of their
own. A pull while the daemon runs is not told apart in this way.

A test that lists a folder is a reader of each file that comes into the folder
or leaves it, though no input names the file. So is a test whose last run found
out that it reads the changed path. A file whose key moved beside the
edit, or that a setting brings back, is `Backlog`: no edit reaches it, and it
must not wait for the quiet moment that an edit's rest waits for.

Another squeal.config.json makes a new scheduler. What waited or ran keeps its
origin there (`reschedule`), so the background stays the background. A file
that somebody waits for by name comes back as an edit, since the new scheduler
does not know that wait.

- `Inventory::partial` marks its publication. `published()` is true for it, so
  the engine runs and judges its tests. `control().ready` is false and the
  view refines: a reader sees a listing that still goes on.
- The files it leaves out keep their stored rows, history and owed work. The
  store's `refined.<worktree>` stays below the revision, so no reader takes
  the stored keys for all.
- The changes, the hosts' invalidations and what `affected` still owes go back
  to the engine before the next listing. That one is the baseline.
- Its walks and lists hold only what it named. Only the first scan that leaves
  tests out has a list from before to put aside; a later scan of the same first
  part would put aside the short one, and the listing of the rest would take it
  for the whole. A commit or a refresh meanwhile asks for such a scan (032-677).
- Its keys name the inputs of its own tests. The exact inputs known from
  before stay registered beside them until the whole listing replaces the set.
  Else each ignored file that another test reads leaves the ledger and comes
  back with the next look, both count as an edit, and each gives a new first
  part without end (032-775).
- It ends when its tests have run or cannot, at a lost runner and at a new
  configuration. An edit meanwhile gets a first part of its own.
- When the engine starts the runners anew meanwhile, the edit gets a new first
  part (032-952). The first edit after an install meets this: Vite makes
  `node_modules/.vite-temp`, so that folder is newer than the runners, and
  `older` rightly trusts no lock file in it. The restart stays.
- A hook that names its files may ask about them (`poll_confirm_named`,
  `first_standing`, 032-715): after the comparison of any hook the engine says
  whether their results are current. It has listed them, and an edit, a hold, a
  restart or a problem ends that answer as it ends any. So does a lane that
  now lists the rest and names another environment, or no longer has such a
  file (`first::Lanes`). `standing()` stays `No`: a caller that asks about the
  worktree gets no part for the whole.
- The next publication enqueues a file of the first part only if its key moved,
  and the edits of the first part are no new edits to it. So a file that rests
  (032-585) keeps its rest and its count of refused runs.
- A run of the first part can move its file's key. The publication then queues
  the file at the new key, though its edit is told by now: an entry left at the
  old key is a stale selection (032-671).

**After a whole inventory (032-696).** A file that came, went or was renamed
and a new configuration make every kept walk doubtful, and a pause ends the
runner that could tell. An edit beside it gets a first part too, when a runner
has more than `whole_listing` tests to walk again. The walks that an edit ends
count among them (`Part::holds`): new bytes in a file that most tests load are a
long listing too (032-1076). A folder whose names moved ends none, though every
test that lists it is reached: tests that write into a shared folder all the
time made each small edit a wide one, with a second listing. Differences to the above:

- A long list gets one also with every walk kept, when that leaves more than
  `long_listing` tests out: each of them gets a new key and a new row before the
  edit's first run, and that grows with the list. So an edit of nearly all tests
  is listed once. Which list comes first is all that changes: a first part makes
  the same keys, and the whole listing after it makes every key anew.
- It also takes tests that named an edited file in the last whole inventory, up
  to `tierSize`: first those that import it directly, then the shortest. This is
  an order only. Every walk is asked for again, there and in the rest, so no
  result is accepted on an old one.
- While edits keep coming, one first part follows the other and no whole list is
  made (032-1356). What is published then names a few tests only. So the tests
  of these parts are remembered with what they read there (`First::had`), and the
  ones that read an edited file go into the next part (`First::readers`). They are
  not in `affected`: that ends runs, also the one of a test that writes a file which
  it declares as its own. One that waits or runs since an earlier part stays in
  the next one: else the end of any run, which can list again, gives its place to
  the tests that no part had yet. They count as nobody's edit and wait for a pause.
  A test of which edits ended two runs in a row goes last, or it begins and ends
  with each edit. All of this is an order too, and ends with the next whole list.
- What a checkout or a pull moved (`Moves`, 032-734) is no edit, here neither:
  it opens no first part, and an edit after it brings only its own tests.
- Not when the last inventory names no test for the edit and no source file is
  new: a new document alone would cost a listing for nothing. Not beside an open
  run either: that one is judged by the whole inventory, and the rest would wait
  for its end.
- Except runs that the edit ended (`first/aside.rs`): those in the background
  (032-1076), and one of an earlier edit if this one reaches all its files
  (032-1438). Once they have ended, the first part begins and they wait aside. The first whole
  listing that begins after their end judges them, file by file, as if there had
  been no first part. A first part cannot: it has no key of their files.
  - They stay in `flights`, behind the others, so what bars an open run bars them
    too. In the scheduler they hold no lane (`Scheduler::wait_aside`).
  - The first part has told of the edit by then (`First::told`). A file whose run of
    an earlier edit was ended still counts as edited (`ended_by_edit`): else it rests
    after three such edits, as if it was refused each time (032-1438).
  - What a change reaches is asked of `First::before` as well, since the
    published first part knows only its own files.
  - A file that the first part takes, or that somebody asks to run anew, is
    barred there: an older result must not follow a newer one.
  - After six more listings, about three edits, the run is given up and all its
    files are queued again.
- A test that a command waits for by name starts first after each list, and is the next
  one if it is queued already (`raised.rs`, 032-1377). That lasts as long as the
  wait, and changes the order only: no file runs for it that would not run. A first
  part is left as it is: its one run starts at once, and a raised one asks the pool.
- `First::before` keeps the whole inventory until the next one. Keys, Python
  selections and settled evidence are compared with it, so the rest runs only
  what moved. `First::queue` keeps the others' queue, rests and waits
  (`Scheduler::set_aside`), also for a hand-over at a stop.
- The rest asks the store again for each file without a result at its key, also
  where the key did not move: an import or another worktree's pass that came
  during the first part counts. Not for a forced run (`--force`, a retry).

## An edited tsconfig (032-614)

Vite reads a `tsconfig.json` once and keeps it, and each import that its `paths` led.
Its own watcher would drop them, and Squeal never starts that one. So the Vitest
adapter begins a new instance when a file of that name moves (`isTsconfig`).

The aliases can stand in a file of any name that the tsconfig extends. To the runner
the edit of such a file is an edit of the tsconfig: `led_configs` names each one that
the file leads, next to the file itself. That name also makes the engine withdraw the
whole listing and ask for all walks again. It is looked up only when a `.json` moved
that no tool finds by its name. A tsconfig that is not understood counts as led.
Those below a `node_modules` that git does not ignore are not the project's (032-701).

A tsconfig that Vite is told by path (`tsconfig` in its configuration) is a file of the
environment with its bases, like the configuration itself: an edit re-keys all tests.

Not covered: options that change the code but no import (`jsx`, `experimentalDecorators`).
No key holds them, so the results before the edit still count.

## Walks that worktrees share (032-1082)

A new worktree had to walk every test file before it could look up one result.
Now it takes over the walks that another worktree of the clone made, where
`shared_walks/print.rs` finds everything that led the imports the same here.
Only Vitest from version 4 on gives what is needed (`Environment::walks`,
`src/runners/vitest/shared-walk.ts`). Any other runner walks as before.

- **What is compared.** A `WalkScope` is all that is the same for each test of a
  project: versions, settings, plugins, installed packages, environment files,
  links, tsconfigs and the public folder. A `WalkPrint` is made for one test
  file from the paths of its walk: bytes, names beside them, folders up to the
  root with their manifests and packages, and what aliases name. Both are read
  from this worktree's own files, never from another one's.
- **What is not decided is walked.** For example a plugin that resolves and that
  nobody looked at, a glob, a file outside the
  worktree, a linked `node_modules`, or another checkout inside this one.
- **An import that leads nowhere** is compared too. The walk names each path that
  could answer it, and each package by its name. A walk is taken where none of
  them is there either, also in no folder above the worktree. Text that only
  looks like an import gives such names: 835 of Squeal's 2,956 test files.
- **When a walk is stored.** After a whole listing and before a rest, on another
  thread. Only if nothing that the print was made from has changed since the
  runner was asked for the walk, by the change time (`ctime`), which a restored
  file cannot keep.
- **When the store is asked.** Before the runner, for a whole listing or for 32
  files and more. An edit of a few files does not wait for it.
- **A taken walk is confirmed** (`shared_walks/confirm.rs`). It gives the first
  keys and results at once. Then this worktree makes its own walk, eight at a
  time, and gives way to an edit's tests, to a question and to a run that
  somebody asked for. The files that such a run names are walked first. If the
  walks are the same, nothing happens. If not, the file gets a new key as after
  an edit. So the comparison before only has to make a difference rare.
  Until the walk of a file is confirmed:
  - no result of a run here is saved for it (`awaits_walks`): others would take
    it over at a key that may be wrong. If the walk differs, the run is barred.
  - `squeal run` does not count its result. `status`, hooks and Stop do not wait.
  - the walk is not stored for others. The next daemon takes it over again and
    confirms it again.
  - the worktree does not rest.
- **Switched off** (`BELIEVED` in `shared_walks/marks.rs`): a mark cannot tell each
  file that could lead an import elsewhere. So no mark is made or believed, and
  each start confirms its walks. With marks, a confirmation is remembered
  (032-1413). The next
  daemon takes the walk over and asks nobody. A mark is one digest of all that
  the confirmation rests on. So a change of any of it, also while no daemon ran,
  gives another mark, and the walk is confirmed again:
  - the worktree: its path, its folder and its `.git`. One that was removed and
    made again at the same path is another one. A mark of one worktree says
    nothing in another;
  - Node, and the manifest of Vitest, Vite and each package that a manifest of
    the project names;
  - the `WalkScope` and the `WalkPrint` as read here now: the version of Squeal,
    of Vitest and of the adapter, the settings, the lockfile, linked packages and
    the bytes of each file;
  - the list itself, as it is in the store now.
  A mark only proves what is compared. So a project whose own plugin runs after
  the settings were read (`Project::doubted`) has none and uses none, and once a
  walk differs, the marks of all others fall too.
  A running Vitest keeps where an import led it, and nothing tells it of a file
  that Git ignores. So its walk can be older than the print that is made of it.
  A mark needs a print with nothing newer than the start of that session
  (`Client::began`), and the scope that the first reading after it had
  (`Walks::first`). A session without such a reading gives no marks.
  What cannot be read gives no mark. A mark is written only if nothing of this
  changed between the question to the runner and the write. The files of the
  marks are in the folder of the walks, one for each worktree. Without them every
  walk is confirmed again.
- **Nothing waits where nothing is confirmed.** The first part of a listing
  makes all its walks here, as its runs are saved before the whole list exists.
  After a stop, a run whose walk is not confirmed is dropped at once. If the
  test runner ends while a run waits for it, the runner starts again.
- **What a source may hold.** Vite writes the imports of a glob from the files
  that are there, and no path of the walk names one that only another worktree
  has. So the runner reads the syntax tree of each module, not its text. The
  walk stays its own with a use of `import.meta.glob`, with an `import()` that
  starts with a template, or with a module that cannot be read.
- One line of the log for each listing: how many were taken over, refused, and
  always made here.

## Several tiers at once (032-551)

`flights` holds every open run in order of start; there is no special first
one. What may be open is the scheduler's rule (its NOTES, "Lanes and slots").
All parts of one runner are one lane (`Spec::lane`), as in the stable.

- **Ending.** Each run ends, is verified against the inventory it ran on and
  is written on its own, one result token at a time. The others go on.
  `Control.settling` says that a run has ended and waits for its proof or its
  write; `running && !executing` no longer does, since another may execute.
  A new growth of the inputs re-checks the ended ones only.
  Several slots can end during one listing. An edit that the listing found
  starts before their results are saved (`start_before_saving`, 032-602): it
  needs no grant, and a look at the files and the saves take time. The next waiting
  files start before that too: the processes of an ended slot are gone, so its
  place is free (`Scheduler::answered`, `Flight::left_place`, `charged_tiers`). At most
  `unsaved_limit` ended slots wait for their save; then the next file waits too.
  A clean run is proved without a new listing (`verify_tier`): what it read is
  in the walk that its key was made of (`walked`), nothing was withdrawn since
  it started (`stood`), and one full pass of the disk, after the environment
  and executable probes, finds no edit. The epoch is no part of that: a pass
  that found nothing moves it too, and then each listing asked for the next
  one for every other open run (032-602).
  A run that an edit cut ends within a second or two, and its end begins a
  listing anew. So a long listing waits for that also when the run has a session
  of its own, for 2 s at most (`cut_ends_soon`, 032-1076). One that began just
  before the end asked for walks, and the next listing had to wait for them.
- **One look for several runs** (`gather.rs`, 032-1034). A look at all files, and
  a listing if the run read something new, costs the same for one run and for
  twenty. So runs of slots that ended well wait for each other: 25 ms, or three
  times what the last common look and its saves took, as in the stable (its
  011 C4). What begins after the end of a run proves it (`prove_others`,
  `Flight.proven`, `Proving.ended`), and each result is still a write of its own:
  a daemon that dies before it has lost the run, and nothing says otherwise.
  An edit that comes after the look and before the write moves the epoch or the
  withdrawals, and the runs that are left are looked at again.
  So do the runs of an edit that reached very many tests (`Work::many`, 032-1397):
  twenty tests took ten to twelve looks. The first ones, which run as one tier of
  the edit, wait for none, and neither does the last run of the edit
  (`ends_the_edit`), which has the answer. Their results still hurry behind it as
  before (`Haste::Soon`).
  None of this delays a failure, an edit's own tests, a named wait, somebody who asks
  (`set_asked`) or the last runs of the queue (`slots_go_on`); sixteen runs for
  each slot, or 32 MB of reports and logs, end the wait too, and with so much no
  background file starts before it is saved (`is_full`).
  To everybody else a run that waits is one that goes on: its file is `Running`,
  and what is published stands beside it. `Control.judging` leaves such runs out,
  `Control.settling` does not. The count that proves a named wait's verdict
  (`checkpoint` of the daemon) needs a moment without `judging`; without `settling`
  such a moment came only when the whole pass was over. A wait names its files
  each 200 ms (`holding`), and the last of them to end waits for no other
  (`await_files`, `all_wait`), as with the files that a named wait moved up. A wait
  has no answer before that, so one for many files does not end each hold. While somebody asks, no more ended runs are kept than there are
  slots (`saves_first`): a hook still needs a moment without any.
- **One plan for the keys of a run that read something new** (`foresee`,
  032-1220). It took a second one, with one more look, for the names that the
  first plan found. The names and folders that the run read are registered
  before the look that closes the listing, so one plan does. Not the folders if a
  walk or a glob names one that nobody looked at yet (`walks_name_new`): the
  runner can have listed it earlier and seen others there. Only the plan finds
  that, and asks it to list again. The look before the listing is left out for
  news from another worktree too, by the same rule (`look_for`).
- **Jest's second look is not cut at once** (`looks_and_ends_soon`, 032-981). A
  cut ends the warm worker, and the edit's run then starts a cold one, about
  600 ms more. So a second look that should end within a second may end. Its
  files are barred as before, so it answers for no edit. One that takes longer,
  or goes on for a second past its last time, is cut. The stable cuts none.
- **A refused plan** stands for 25 ms while the open runs are polled more
  often. `kept_ask` tells the caller of such a step that the request holds,
  so that the pool's answer finds it (032-602).
- **A checkout or a pull is no edit** (`earlier::Moves`, 032-734; 011-22 in the
  stable). One revision that changes ten or more paths of keys queues its files
  as catch-up, so they use the background slots. A path that a smaller revision
  changed after it is an edit again. Ten small edits do not add up to one.
- **An edit that the last daemon left** (`unanswered`, 032-783). It can end
  after it recorded a revision and before the tests ran. The next one finds the
  files as they were recorded, so its pass sees no change. The journal hands
  over the last revisions, and they count as changes that the start found:
  cut, first part and catch-up as there. One that no inventory followed, or
  that a kill left unfinished (032-885), is a reason for every file that reads
  its paths and has not run since. Any other is one only for a file that was
  left waiting.
  What was left waiting and is no edit's work has no place in an edit's run
  (`Scheduler::left_waiting`): it can be what hung when the daemon stopped, and
  the results of a run are saved when it ends.
- **One import graph for pytest runs in a row** (`Request::Discover`, 032-734).
  The worker answers a discovery from the graph it has while `withdrawals`
  is the number that the graph was built at and its environment is current.
  Every change that a look finds raises that number. An ignored Python file
  that is new and would win an import is seen with the next change, as with
  the walks of the JS runners.
- **A pytest listing that stands is not made again** (`can_ask_producers`,
  032-981). After a run, and for a hook that reads, the published admission reads
  the environment again on a thread of its own, and one pass of the disk follows.
  No withdrawal since the listing, the same environment and no edit: its import
  graph is what the worker would answer from its kept one. Anything else, also no
  answer in time, is a new listing. An install after the answer does not refuse
  the run, which had the packages from before. The next hook finds it, as before.
  For a run in a container its worker is asked whether its last listing stands:
  one look at the container, its image and its packages, where there were two
  listings (032-982). One answer is for every run that had ended when it was
  asked. A hook has a container listed again.
  A run on a machine asks its own lane: a JS runner for its files and environment
  once more, pytest for its install (032-1032). The other lanes are not asked: a
  change of their packages there during the run is found by their own next run.
- **Questions to a machine go together** (032-1032). Each turn costs a round trip.
  Before a run the walks go with the environment, then the machine with the
  environment and its files. After an edit every connected lane is asked at once
  (`Scan::ask_ahead`), and accepted in the order of the parts. An edit during that
  keeps the walks of each. No answer is compared with one that another call
  waits for, and the worktree is read after the last of them.
- **Listing beside a run.** A JS session answers planning calls while it runs
  tests, as the stable's gate does; only exclusive calls wait. A planning call
  then gets the longer `call_budget`. It waits when the session must be
  replaced (`restart`), while a local Vitest run is being cut, and when that
  run is the only one of a single-host worktree and nothing was edited.
- **Second instance.** One live JS session per part, except for local
  Vitest: a tier beside a batch or a hung tier runs on a session of its own,
  and a listing beside a batch or backlog tier gets a new one while the tier
  keeps its old one (`owned`, `detached`).
  On a machine only the tier beside a batch, and the group and slow passes, open
  a session of their own: each one is a new connection (032-1032).
- **The process of a named check** (`run/kept.rs`, 032-1407). The batches of a
  check with normal priority share one local Vitest process, as in the stable.
  Between two of them it waits in `kept_pass`: one in a worktree at most, for
  10 s at most, and only while another batch may follow now (`goes_on`), since
  it keeps what its global setup took. It is not told of edits. `news` counts
  every accepted change, and a process that started before the last one ends
  instead of taking the next batch. So does one whose batch was cut, was not
  accepted, or met a hold or `retire_hosts`. The checks with low priority, the
  `slow` group and a machine keep one process per batch.
  A new process of any local Vitest check starts only after the last one has
  gone: two global setups may need the same port. `retire_group` marks the
  retiring `Worker`, and `fence_groups` holds the groups in the scheduler for
  10 s at most. Nothing else waits. Do not retire such a process another way.
- **Containers.** Runs go on beside each other in the one container of a
  project, and beside its listings (`container/place.rs`, 032-982). One thread
  checks, starts and closes the container, and it alone asks the open JS host.
  Commands of pytest and of a JS host of its own wait on threads of theirs. A
  pytest run splits into batches of `batchSize` with the workers of its tier,
  in the slots of the project. A project whose Python or pytest environment
  names the slot has only slot 1: that is the one that was listed.
  A cut command of pytest is ended by the mark of its run, and the container
  stays if the shell around the command then records its end within a second
  (`ContainerRunner::end`). What ends a container (that proof missing, a changed
  image, a lost host) ends it for all runs in it. Those are re-keyed and run
  again; nothing that they said counts. No run in a container takes coverage,
  as spec 027 D4.4 says; what a test loaded is told without it. A run that was lost with the host of another starts again
  in a host of its own.
- **A disturbed look.** A file that is written while the engine reads it fails
  the look with `WouldBlock`, before anything changed. That is no loss
  (`look.rs`, 032-573): `ready` is false, runs and hosts stay, no run starts,
  and the look is repeated with its hints after 50 ms to 1 s. The ninth in a
  row takes the way of every other error, as a path can be unreadable for ever.
  A look for a few files is repeated for those and for what the watch told
  meanwhile (`listing::repeats`, 032-1385): it changed neither the ledger nor the
  rules of the watch. One that was whole, or that lost an event, is repeated whole,
  and so is a look that failed for any other reason.
  The look that judges a run has the same rule and a count of its own (032-579).
  A folder that moves while it is read ends that count earlier (032-762): the
  fourth look does without the proof that no folder moved. One that nobody can
  read whole in it is `unlisted`, so only the tests that list it have no usable
  key and no result. For the next second no hint is taken, or somebody who
  writes all the time would hold up the listing and the edits of others.
- **A folder that moves between the looks** (032-1394). These looks succeed, but
  each ends the listing under way, and a run is judged by a look that finds
  nothing moved. Once such moves in a row have held somebody up for ten seconds (a
  listing, the end of a run, an edit) and no result was saved meanwhile, the folder is
  hidden (`restless.rs` here and in `listing/`): `unlisted` in each look, until it was
  still for a moment, 0.2 to 1 s by the gaps in this writing. A build that ends sooner
  hides nothing. What a test writes where it lists does not hide it, so note each run
  that was open since the last look, also one that began and ended between two.
  A folder is listed again only when no listing and no judgement is under way.
  A look that took half a second is no time in which the folder stood still: its
  moment is the end of the look.
  `look_for_still_folders` reads each watched folder by itself, every 50 ms for a minute
  after it began or somebody asked, then every 500 ms, and no more often than 50 times
  the time that it takes. Without such a folder there is no wake for it.
- **A test that rests because of somebody else** (032-1394). A move during its own run
  counts as its own, and no event tells of a name that git ignores. So while it rests
  its folders are looked at (`listing/restless/rests.rs`). If one moves, the test waits
  for its end and then starts anew (`try_now`), however many refused runs it had. The
  folder is listed as before, so an edit or a request meanwhile has its runs as ever.
  If none moved in the first two looks, one run tells whether the test did it itself:
  the last write can have come with the third run. That is instead of the first rest.
  One wait is one round, however many tests list the folder. What a run left behind can
  write after each, so the rounds in a row are counted, up to ten, and each after the
  first takes a longer pause. A saved result of such a test, a move between the runs
  and a request (`somebody_asks`, from the daemon's `control`) end that.
  A request waits for the end as it does for a listing, to its own limit
  (`FileView::awaits_folder`), also for the first two looks, when nobody knows yet.
- **Loss.** A lost host (`lose_part`) settles the runs of its own part. The
  engine starts again only when it cannot tell whose fault it was. A lane
  that is away (`NotPlanned`) loses the runs that had ended there; open runs
  on other lanes go on, and a listing is asked for again after the backoff.
  That pause grows to 30 s. In it, only the lanes are asked once a second if
  a try has a prospect; the tree is not looked at (032-1282).
- **Routed lanes.** Planning calls queue on the lane's worker thread and each
  run has a thread of its own, so a listing, an edit and several slots overlap
  on one connection. Evidence and staged entitlements are kept by run id.
- **Back from the remote machine.** What the lane would run here of a tier
  that the planner counts as remote is `returned` in its report instead (lost
  machine, refused or ignored input, not a Git repository). The run ends as
  `Cancelled`: results it has count, the returned files are queued again
  (`End::Returned`) and start here by the planner's local rules. Without a
  capacity pool (tests only) they run at once.
- **Cancel, withdrawal, stop.** Each run has its own cancel and its own
  reason. `cancel()` cuts all of them. An edit cuts only the runs whose tier
  the planner supersedes. New bytes in a file that a test reads by the last
  publication cut a background run at once (`early.rs`, 032-1076), and so
  does a new test when a runner lists it. A file that comes or goes waits for
  the next publication: the tests of the run make and remove such files. So do
  a runner's settings: no test of theirs is an edit's, and after a cut the
  background waits 20 s.
  A run cut for other work, or at its time limit, has 10 s to end: the
  Vitest host needs up to 6.5 s to kill workers. A stop has 2 s, also when
  the run was cut before. A run that takes longer costs its host and a
  listing of every test file (032-776).
  A lane's run here has the same, less 2 s, so that it gives up before the
  engine does, and hears the same reason (`Routed::limit`, 032-1322). If the
  host answers that the run goes on, as a global setup does that nothing
  interrupts, the results count and the host is ended (`end_outlived`, in a
  lane `Opened::outlived`). No run starts until it is gone: two runs of a file
  are never at work at once.
- **Times.** A file that has no time of its own in this worktree gets that of
  its newest result in any worktree of the clone (`times.rs`, 032-777), looked
  up once. It orders files that wait for the same reason and limits a batch by
  its budget. It moves no file between an edit and the background, and is no
  result. A file that nobody ever ran counts 0 in the budget and comes last.
- **Capacity.** Every tier has its own charge from start to ack, a clean
  backlog slot only to the end of its run
  (`squeal-scheduler/src/capacity/NOTES.md`). An edit tier is unleased.

## A second look (032-904)

`second.rs` queues a file again whose new failure the store has just saved, or
saved before a restart (`results/NOTES.md`). It waits for a whole listing with
the key it failed at, and runs before all that no newer edit waits for
(`squeal-scheduler/NOTES.md`). While its runner cannot list the file it stays
owed, also when its run was open at that moment (032-985). Its
failure stands meanwhile: the file is settled and current in every view, no
claim marks it `running`, no wait or group moment holds for it, and
`handover` leaves it out, as the store remembers it. It also ends the debt of
an engine before (`owed.rs`) at that key: with no claim, nothing would take
back a row that a publication wrote `queued` for it (032-1041). `FileView.looks_again`
tells the two places that must know: a forced checkpoint and a retry that ask
for a run of their own at that moment.

## Scope and evidence

Discovery asks each host for inventory, environments and closures. A local JS
session or a routed lane keeps the walks an edit did not touch, also over a
pause or a second question, and when the edit comes after a lane's answer that
nobody took yet (032-1227). When a run ends, the lane is asked for its files
and environment, and only for the walks of the files that ran (032-525,
032-550). A live walk points to names and modules that the walks of a session
share (`squeal-wire`, `runner/shared.rs`, 032-890): with text of its own for each
name, 2,920 walks took 560 MB. During a pause the walks are packed: a walk as
numbers (`scan/packed.rs`), without the ones that have a glob (032-559). The
engine rechecks discovery with a full pass, registers extra inputs and waits
for their
observation. At completion it also learns new reads, rekeys, compares again
after any inventory writer wait and lets outcomes check disk stability.
Several tiers can be open ("Several tiers at once"). No
shared lookup, persisted waits, normal-priority group special cases, width
negotiation from Vitest, focused suites, global setup synthesis or delivery.
Background and promoted placements are distinct. Remote dispatch is refused,
not provisioned or silently run locally. Container targets use local capacity,
not a remote pool. Lint execution remains unsupported. Vitest and Jest use existing JS host options; supply the Vitest
coverage provider path when needed. The real proof here is node:test, not an
installed Vitest or Jest fixture. Missing host evidence blocks readiness.
Config must be a regular file up to 1 MiB if present. Host startup, pin probes,
git and close have finite budgets. Null runner timeout still has a one-hour
transport limit plus cancellation grace. Synchronous local filesystem work
has no wall-clock guarantee against a stalled filesystem.

From `rust/` with the checked-in bundle and absolute paths `N22` (22.19.0)
and `N26` (26.13.0), then again with the paths swapped:

```sh
SQUEAL_NODE="$N22" SQUEAL_PEER_NODE="$N26" ~/.cargo/bin/cargo test --locked -j 2 \
  -p squeal-engine --test assembly -- --include-ignored --test-threads=2
```

## File details and scheduling (032-101)

Use D `registration/NOTES.md` for freshness, limits and store comparison.
`engine.status_view()` samples control once. Check file/host caps before
`view.file_details()`. Rows borrow the same currentness calculation as status,
plus the verified key flag, closure digests, unmade count and the tier of
the file's own run.
Discovery records a u32 policy owner slot in the inventory. Both the planner
and daemon use it. Ownership is unavailable while not ready, including reload.
`view.policy()` shares the immutable settled `LoadedPolicy`. `view.omitted()`
is unknown without a ready live listing. It counts what the listing leaves out
on purpose: `vitest.exclude` and typecheck files (032-583). A host that omits a
file and gives no reason has no whole listing and blocks publication. On a
remote lane the count is that of the host that answered `testFiles`, the guest
or the local one, and no other call changes it (032-587). `view.withdrawals()` is registration-local, not a revision:
accepted invalidations (including listing movement, stat and head changes)
and relevant peer merges can invalidate an older view even after a revert.

`engine.request_groups(&[String])?` validates the complete set of named
non-lint groups. The daemon checks which groups Stop requires against
`view.groups()` before dispatch. For each member it
skips unmade or settled work, joins a running tier, and enqueues unseen or
unknown misses before `Scheduler::request(id, key)`. No file promotion. The
existing JS group planner uses `Kind::Slow` with explicit requests charged
as unleased. Requests may be superseded by a rekey. `engine.nudge_pending()`
invalidates only the cached planner sleep. The next step still observes idle,
hold, load, ordering and policy moments. No change to
normal-priority special cases, unsupported runners or the service idle policy.

## Results that other worktrees store later (032-1085)

A listing reads the store once. What another worktree of the clone stores
after that came in only with the next listing, so a worktree that joined
during the first one's first pass kept the results of that moment. Now the
writer posts the files and keys of each committed result in memory
(`writer/stored.rs`), its bell wakes the owners as before, and each compares
the new posts with its own keys (`later.rs`). No clock, no read of the store
and no write for that.

A post is only a reason to list once more, never a proof. That listing keeps
all walks, makes the keys from the disk and takes results by `peer_results`,
so an edit in between, another environment or a set that is not whole keeps
the result out as ever. A failure is owed a run here, as at a first listing
(001-170, 032-651), but as backlog work, which waits for the clone's slot. A
file that waits for its turn is not owed another, and one that runs here takes
nothing: its own run answers, and another's result would throw it away.

Looks are rare on purpose: 29 worktrees beside a first pass that looked every
ten seconds made it 14% slower. A post says whether its worktree
has more to run. If not, a look comes two seconds later. If so, it comes when
nothing was posted for 15 seconds, as a run saves every few seconds, or two
minutes after the first post. Then none comes for 20 times as long as it took,
at least ten seconds. That time grows with files, worktrees and load, so
the looks of all worktrees together stay a small share of any machine.

A post is dropped when its key is not the file's: a listing that moves a key
looks in the store itself. One told while a listing goes on is kept, as that
one can have read the store before it. At rest a post only sets a mark, if its
file lacks a result here at that key. `quiet` asks for all files without a
result, which the listing that ends the rest looks for. A hook does not end the
rest (032-1018), so with the mark set one listing begins half a second after
it: one hook looks twice and compares, and a listing in between would withdraw
its first look. A command that prints stored results asks the daemon first: with
the mark set (`missed` in the observation) it refreshes and then reads the store
(`status_wait/look.rs`). pytest and a container cannot keep their walks, so they get such
results with their next listing, whatever its reason.

## Which Node is here, beside a remote (032-1275)

- `remote/node.rs`. The lanes compare a machine with one shared record,
  `Remote::machine`, which is also `DaemonOptions::machine`. A lane copies it as
  it is bound, so whoever changes the record has to start the hosts again.
- A program that moved is asked before a host starts (`node_is_known`), off the
  owner's loop. Without that the lane compares first: with planning on the
  machine no host starts here at all, and a machine on the Node from before
  would pass for this one.
- The entry of a version manager is the same program with another Node. Only a
  host that starts sees it (`Local::open`), and leaves it in `Said`. That host
  starts no more. A second one before an inventory is an error, for the backoff.
