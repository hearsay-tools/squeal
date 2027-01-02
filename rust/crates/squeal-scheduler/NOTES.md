# Tier planning (032-47)

`Scheduler` is per worktree. No runtime dependencies, time source, slot files, store,
processes or background tasks. The caller serializes its operations. All times
are **absolute monotonic milliseconds** in one clock domain, not epoch times.
Map a deadline to wall time at the reporting boundary, not on every edit.
`Idle(Some(at))` can therefore name the actual quiet boundary rather than a
poll for jumps of the calendar. No sleep is needed in a test.

## 032-54: feeding and draining

1. `Scheduler::new(Policy::new(tier_size, backlog_size, timeout_ms))`. Supply
   validated, positive sizes. Map the engine's `TestFileRef` to `FileId` with
   the engine's checked `u32` project and path ids. Never truncate a hash to
   make an id. Keep the mapping stable until all flights using it finish.
   Intern distinct runner/group lane identities as `Lane(u32)`. Use the same
   slot trait for a whole lane (`Some(1)` for node:test, `None` for a runner
   with cancellable tiers). Lanes run at once; see "Lanes and slots" for what
   one lane may have open.
2. Install slow policies with `configure_group` before queueing, in increasing
   group-id order. `Group::slow` follows the fast queue. Supply the group's
   `max_defer_ms` and update `set_overloaded` from its load guard. Supply
   `set_idle` for pause/stop: is no agent in a turn? The scheduler does not
   infer a pause. With None (not known) `asks_idle()` turns true when a group
   has files to start; answer it and step again (032-903). While
   the last process of a local group still ends, `hold_groups(true)` starts no
   group here and cuts nothing for one (032-1407). Call
   `note_revision(at)` on every accepted revision, including unrelated changes.
3. `cached(work)` seeds a trusted hit, `forget(id)` removes a deleted or
   unkeyable file. Supply final misses via `enqueue(now, work, origin)`.
   `Work::new(id, key, revision, lane)` takes the **content key**, not a
   generation. Set the last duration, `Priority`, `forced`, runner widths,
   part, slot, placement and optional group as known. Do not feed stale
   observations after deletion. Equal keys can stay in flight. Feed each
   changed key even if a later edit reverts it. 032-53 must still check touches
   and other stability evidence not visible in the key.
4. `Origin::Edit` is the edit's own work. `EditCatchUp` starts the 120 s
   catch-up timer, `CatchUp` (e.g. a pull) only extends an active timer.
   `Backlog` is baseline/checkpoint work. Use the final classification, not a
   provisional edit followed by a demotion. `release_catch_up(Some(rev))` on
   a qualifying HEAD change covers later arrivals through `rev`. Use `None`
   for release without a watermark. Neither ends the separate 20 s wait after
   a backlog cancellation. `release_all()` ends both waits for `run --all`.
   `Edit` work stays `Edit` when a later key reaches it queued or running, so
   a run that an edit overtakes starts again without the timer (032-674).
   A key that moved without an edit is `Backlog` too (032-760): what its run
   read, or what another test wrote into a folder that it lists. It cancels no
   run in the background, also not the one it is in, and extends no wait.
   A file keeps the origin and the rank of its edit until its result is told
   (`Accepted` or `cached`), whatever moves its key: also when it is queued,
   runs, rests, or its run was lost. `number_after` takes it over for new
   settings, `unlist` for a file whose runner has failed (`kept.rs`).
   In the background that rank is good for one run (032-1076): a file whose
   run was cut waits among the transitive ones, shortest first, until an edit
   gives it a new rank. So does one that rests. A refusal in a run that no
   edit cut leaves the rank: the next run knows what the file reads by then.
   Else the slowest importers of an edited file led every run, each edit cut
   it, and the quick files never had a turn.
   `Work.older` says that it changed before the daemon started. It waits
   behind newer work of its origin. While newer edits keep coming it takes part
   in the fair turn, one tier of five, and shares that with newer catch-up
   (032-560).
5. `promote(now, ids, until)` orders named batches, not a slow trigger.
   `request(id,key)` explicitly releases a queued group file at this key.
   `defer(id,key,until)` blocks admission (e.g. another worktree's claim);
   refresh claims or take hits **before** stepping at that boundary. Use
   `hold_until(Some(at))` to prevent starts or edit preemption until `at`,
   `None` to release. Holds never suppress run deadlines.
   More queued files of slot runners than four edit runs take are a broad wait
   (`broad.rs`, 032-1034): they fill the slots, before everything else in the
   background, and are no first-group work. A later wait for few files takes
   its files out of it.
6. Drive `step(now, |ask| Some(Grant::local(ask.want)))` with the actual
   capacity provider instead of the example unlimited one. `Ask` is a pure
   query, not a lease; return `None` on refusal. One call emits one action:
   - `Start(tier)`: reserve only `tier.allocation` and submit `tier.files`
     in order. `selected(tier.id, file)` holds the immutable `Work` for a
     flight, even if `state(file)` has moved. Capture input evidence and the
     current workspace revision at start in the engine. A reservation or
     submission failure **before** execution calls `finish(id, End::NotStarted,
     [])` immediately, before the next step. Use `defer` or await a capacity
     change before trying a failed submission again.
   - `Cancel(id, cause)`: signal the host once. It still owns the lane.
     Bound host shutdown outside the scheduler. `file_ended(id,file)` is
     progress, not proof. Drain reports and call `finish` even on host loss.
   - `Idle(wake)`: next absolute wake, `None` for events only. Take the
     minimum with watcher, host and reconciliation bounds. Repeat after any
     input, progress, completion or action, with a work limit per engine turn.
7. `finish(run, end, [(file, Report::Accepted), ...])` consumes the **filtered**
   032-53 decisions, never raw runner events. Accepted includes failure and
   is not a claim of passing. Omit unfinished files. A run refused
   as `Report::Unstable`, or whose key moved meanwhile, is followed by the
   next at once up to three times in a row, then after a growing rest; see
   "032-585". Missing reports become unknown
   except for cancellation, failed submission or multi-file fast timeout
   (retry with half the incomplete count, at least one). A duplicate or
   replaced run cannot settle a new selection. Read `queued`, `running` and
   `state` for status. Run ids are local, not persisted globally unique ids.

`Work.second` marks a forced run that only looks again at a new failure
(032-904). A new key ends it, a listing at the same key and a cancelled run
leave it, and a run that somebody asks for replaces it. It starts behind the
fast tests of newer edits and before everything else, also the catch-up of
such an edit (032-985). Second looks run alone, as a `Backlog` tier that needs
a permit: an edit made meanwhile cuts it, older edits do not, and they start
where it is refused. Beside edits that never stop it has the fair turn. After
a cut it waits the 20 s of the backlog.

## 032-585: rests

Nothing tells a test's own change of its inputs from an edit made during the
same run. While the key moves, keep trying. After three in a row the next run waits 30 s,
then twice as long each time, at most 10 minutes (`rest.rs`). An edit that
cannot be told apart is run after that rest at the latest.

- At an unchanged key (032-1136), a completed run can name the cause of a
  timed rest: changed inputs, new reads or files left behind. If the run after
  that rest names the same cause, wait an hour, then twice as long each time,
  at most 24 hours. Never stop: a build writing to a path the watcher misses
  can finish after any of these runs. The names can be different
  each time, as with `mkdtemp`. Status keeps the unknown result and says what
  starts it again. A new key, changed settings or a request starts a new row.
  A loss, memory pressure or a linked folder settling is not such a cause.
- A key that only the run itself moves keeps that row (032-1324). `Work::itself` says
  so: all that moved is what the open run can have written below an ignored folder, or
  what it read there for the first time. Then the same cause twice is an hour too. For
  changed inputs the cause has the names that moved (`RestCause::OwnWrites`), so a build
  or an install beside the run has the short row. `refused_since` counts it once the run
  has ended, since the key moved before. Everything else starts the short row: an
  edit, a commit or an install that moves the key, a linked folder, a lost run, and
  any move with no run of the file open. The engine gives no cause for a test
  whose last word was a failure (`outcomes/pace.rs`): somebody waits for its repair.
- Like stable's refusal count, this lives in memory, per worktree and file.
  A restart hands over the owed run, not the count. One-second refusals start
  at 0, 1, 2, 33 and 3,634 seconds in each active worktree. A peer can share
  a saved result, not a refusal.
- A refused run that gave way to an edit (`Cancel::Backlog`) does not count: the
  edit moved the inputs (032-1079). It can be cut before or after the key moves.
  Six such runs at most, until the row starts again, for what a test writes looks
  like an edit too: one that cuts its own run each time rests after nine. A run
  whose last open file moved (`Cancel::Superseded`) counts, since a test that
  writes its own input ends each run so. Names (032-910) count as well.
- `Phase::Unknown` to the outside, so no wait, group or full run waits for it.
  While its last run is still open it is `Queued`: that run tells the reason.
- `rests_if_refused(run, id)` gives the engine the count and the time for that
  reason, before `finish`. `resting()` lists the files, for a handover.
- The row starts again, with a run at once: the key moves while no run of the
  file is open, `Work::edited` (its code or configuration changed, also during
  a run), an accepted run, a request or a forced one.
- `Work::outside` says that only files outside the worktree moved the key, with
  no run of the file open (032-613). That is no edit of the test: the count
  stays, and a rest starts again at the same length. `rest_briefly` makes the
  next rest the shortest one, when what refused the runs is known.
- A manual or commit group has no moment of its own, so there the file rests
  until somebody asks (three runs again) or, in a commit group, until the next
  commit (one run, also if the commit changed nothing that the test reads: the
  first count of the report of a new HEAD asks). `Resting::wait_ms` is None
  then. A key that moves during a run also ends the ask, as always, so a test
  that moves its own key gets one run per ask there.
- One absolute wake per file. No polling. A new scheduler starts new rows.
- What is code (`Keying::is_code`): the test file, its imports, the modules a
  run reports, configuration. node:test and pytest report nothing else, and
  for Jest the file name decides. A file that a test only reads is data: edits
  of it in the middle of three runs in a row delay the next run by the rest.
- Not covered: a test that writes its own code with every run, and two tests
  that each write what the other reads. Each looks like an edit.

## 032-1415: a global setup that failed

`setup.rs`. `note_setups` says what a run heard of the setups of its projects,
before `finish`. After a failed one the run's own files and all queued ones of
the project are `Unknown` with `Rest::Setup`. No time ends that.

- As in the stable (`failStartup`), a broken setup starts once for each
  revision, whatever the revision holds. Two checks run beside each other, so
  each of them can start it once. A new key and a request end the rest too.
- `rests` is false for such a file: no run of its own was refused, and the
  daemon leaves refused files out of a request. The reason can lie outside the
  worktree, where no edit tells that it is gone, so each request gets a start.
- `held_by_setup`: after a failed run the engine settles those of them that
  have a result at their present key (`settle_held`). Else a forced run that did
  not start would leave a pass in the store that no count agrees with.
- A setup can write files before it fails, and then starts itself, or another
  broken one, for ever. So only a revision while no setup may fail is sure, and
  gives each broken setup a start. Any other sets one mark (`marked`). After the
  last of those runs the mark gives each one more start (`second`), and what
  comes during that one gives none. Two starts at most for each sure revision.
- A run may fail if its setup has not worked the last time, or not yet
  (`works`). If one that worked breaks, no other one counts as working.
- `note_late_revision` is for a revision that the engine hears of after the
  run, all of it written before its end (`squeal-engine`, `run/setups.rs`).
  It is not sure.
- A setup that works brings the project's other files back. Only a process that
  this run started proves that for another check.
- The failed setup of a check does not hold up the tests outside the checks.

## 032-910: names that come and go in the worktree itself

A test that lists the worktree itself has the names there in its key. If other
tests make and remove entries there, its key moves and moves back during each
run. `note_names` tells the names, and `Work::bare` is the key without them. So a
run refused for them alone can be told from one refused for an edit.

- Three such runs in a row, then the file rests, without a time of its own
  (`Resting::names`). A key that moved for the names alone does not start the row
  again, also while no run of the file is open.
- Names that none of its refused runs began with end the rest: once no other run
  is open and the wait of 032-585 is over, one run. An edit, a request and a
  commit do so as in 032-585. So a test beside others that make and remove the
  same names gets no more runs, and an entry that stays gets one.

## 032-551: lanes and slots

The rules are the stable's (001 "Order", `slots.ts`, `beside.ts`,
`overrun.ts`). One `step` still starts at most one tier; call it again until
`Idle`. Any number of tiers can be open, each with its own run id, deadline
and `finish`, in any order of ending.

- A lane holds up only its own files. A group's tier has a lane of its own,
  so a group's waiting files never cancel or cut a fast tier. A group that
  somebody asked for is the exception, see "Room for an asked group".
- A runner that can cancel (`slot: None`, Vitest) has one fast tier per lane.
  `start_beside` opens a second one, on an instance the engine must supply,
  beside a named batch, or beside a tier that is **hung**: no file ended for
  far longer than its files take, at least 60 s (`hung_at`). `Idle` names
  that moment. Never beside a slot runner, a group, a cut run or a second one.
- Difference (032-777): beside a hung tier the stable starts four files at a
  time without a permit, also of the background, so one file that hangs in a
  first pass slows its whole lane until the deadline. Here work nobody waits
  for goes there as an ordinary background tier with a grant, and as the
  stable's four when the pool refuses. An edit cuts both, as it cuts any
  background tier. What hung goes last from then on (`cut`): of an unknown
  time, it counted as quick and would hang in the edit's run too.
- A slot runner (node:test one file, Jest and pytest a few) has up to
  `tier_size` backlog slots open, here and on a remote machine counted
  together (032-602; before, one here). Each slot here has a grant of its own,
  so the host's pool decides how many of them start. No slot opens while
  edit work of that lane is due; an edit tier starts beside the open slots and
  does not wait for one. The files that an edit reaches after its first
  ones (`Work::many`) open slots too, as the background does and with a grant
  each (032-982): four at a time one after another, a broken setup file took
  1.7 to 2.4 times as long as with the stable. They wait for the first ones to
  start. When the pool refuses, one run at a time goes on without a grant. A file that still runs waits for its run.
  `answered` says that the run of a slot has ended: its place is free, though
  its file stays taken up to `finish`. With sixteen of those for each slot no
  slot opens (`unsaved_limit`; `tier_size` of them before 032-1034), so where
  saving is slower than running, the runs wait for it.
- An asked group (`run --all`) has no permit (`Unleased`), so nothing else
  would bound two such groups. One starts here only when nothing else runs
  here, and no other group starts here beside it; the stable starts it beside
  the backlog. A fast tier still starts beside a group that runs already,
  unless more files of that request wait for this machine.
- **A group and the host's pool** (032-1361). `Group::low` asks the pool's slow
  lane. `Group::ungated` (TS `ungated`) needs no place for the files of an edit:
  the tier is `Unleased`, and takes only those files. The group's other files
  ask, unlike in the stable. `Unleased` alone does not mean asked for:
  `t.pool.explicit` does. The engine sets both in `assembly/config.rs`.
- **Room for an asked group** (`asked.rs`, 032-574). Because it needs this
  machine for itself, background work must make room, or the group waits for
  the whole queue. While its files wait only for runs in flight, no background
  file starts that would be in its way, in any lane, and an open backlog tier
  is cancelled if the group can start right after. A group that waits for
  anything else (its claim, a group in `after`, edits, the width of the remote
  machine) holds and cancels nothing, nor does a file that three starts left
  queued since it was asked for. One function (`next_asked`) picks the group's
  next run, and the room is made for that run only: a file that cannot start
  is passed over, a lost one goes last, and an asked group that background
  work waits for goes before every other group. Edits, named waits and
  files that were asked for too (`run --all`) keep their place before it. A
  slot tier, a fair turn and an edit's tier are not cut; it waits for that one.
  Remote work and work here are not in each other's way, except on a host that
  takes one run at a time.
- **An edit cuts the run of a named check** (`Group::cuts`, 032-1353) as it cuts
  an edit's tier: at once if every file that still runs has a new key, and for
  another file of the check if more than 30 s are left. Not one of low priority,
  the slow tests, or a runner that cannot cancel. A check that waits for a pause
  has nothing to start, so only the first rule holds there.
- **Back from the remote machine.** A tier that the planner counts as remote
  (`Allocation::Remote`) never runs here in the same dispatch, whatever its
  kind (`Entitlement::queues`). It ends with `End::Returned`: proven files
  settle, the others are queued again with their request and batch, and with
  local placement until their key changes (`Work::here`). So the rules above
  cover them as files that never left, and the lane does not send a refused
  file twice. An edit's tier is `Unleased`, counted here from the start, so
  it falls back at once. A tier with local allocation that the lane sends
  anyway (a machine that came back) is also counted here all along.
- Difference: the stable cuts any cancellable tier an edit supersedes. Here a
  named batch goes on when one of its members is edited, and the edit runs
  beside it. The batch's report of that member is not accepted (its key
  moved), so this costs time on the second instance, never a wrong result.

## 032-43: placement and sizing

Set both `Work.placement` (background) and `Work.promoted_placement` (edit
routing for `Kind::Batch`), independently. Both default to `Local`. Supply
`Remote(Some(n))` with the last positive grant of the lane, `Remote(None)`
before the first sample. Refresh queued work on route or grant changes with
`enqueue` at its existing key, revision and origin. `Some(0)` blocks admission
rather than implying a local fallback. Slot promotions remain edit tiers.

A batch uses half the timeout, without the backlog's 120 s cap or local share
scaling. The first file sets the remote width, one when cold. `estimated_end`
uses the same grant and the actual start. A local file must fit both the remote
prefix and its replay at the local offer to switch the batch to local sizing.
Otherwise the remote prefix starts alone. A refused or narrow local grant
still falls back to `Unleased` at edit size.

`Allocation::Remote` records a sizing observation, **not** a worker limit
or lease. Do not reserve local capacity for it. If routing changes before
submission, use `End::NotStarted` and refresh the route before stepping
again. The caller owns validation at submission and permit acquisition for
any subsequent return to local execution, not this planner.

## Limits

This is engine scheduling, not CLI or daemon parity. The engine resolves
policies, key stability, claim/load observations, checkpoint membership,
remote availability, clock conversion and host cancellation grace. The crate
models whole-file named waits, not focused checks, ordered/leading `--at`
requests or persisted wait handover. Token ranking and cross-worktree slot arbitration are not
modeled. Width inputs are min/max clamps. Policy intervals and stored duration
inputs are integral milliseconds. A new scheduler starts with no elapsed
waits. There is no live launcher to benchmark in Wave 5.

## Background runs and edits

`edit_comes` cuts a background run when the engine has seen an edit, before
the edit's work is queued (032-1076). A test that writes a file which others
read looks like an edit in each run, so its group could be cut for good. After
three cuts in a row without a result of any file, the next background run of
the lane goes on until one of its files has ended or it hangs, also when an
edit's work waits. A change while no background run is open is somebody's own
edit and starts the count again.
