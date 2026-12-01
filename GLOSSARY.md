# Squeal

Squeal runs a repository's affected tests in the background after each edit and tells coding agents what changed. This glossary names the domain's concepts; specs under `docs/specifications/` hold the rules.

## Daemon

**Daemon presence**:
What is known about a worktree's daemon at one moment: whether it validates, starts, stops, rests, was stopped by request, or is gone, and since when. Every reader takes it from one place.
_Avoid_: liveness, daemon facts, daemon state (when you mean all of this)

**Presence view**:
The reading of daemon presence for one audience (status, a delivered header, news, a wait). Views differ only by rules written beside each other, such as "status says down while the daemon rests".
_Avoid_: reader layer, liveness stack

**Presence state**:
The one main state daemon presence is in, from a closed set, highest priority first: validating, stopping, starting, stopped by request, resting, heartbeat late, gone. Notes may come with it: last one died, handoff ended short, change feed late.
_Avoid_: alive, down (these are the older two-valued reading, kept only in the status payload)

**Resting**:
The daemon stopped because it was unused, and no hook has started its successor yet. It is not a warning.
_Avoid_: idle stop, quiet stop

**Stopped by request**:
`squeal stop` stopped the daemon, until the next edit or, with `--until-start`, until `squeal start`.
_Avoid_: held stop

**Gone**:
No daemon validates and nothing explains why: no stop, rest, start or late heartbeat applies.
_Avoid_: dead (a death is the note "last one died"), down

**Presence event**:
Something a daemon, a hook or the CLI reports about a daemon (registered, beat, exiting, rested, spawned, stopped by request). Presence is built only from these events.
_Avoid_: mark (when you mean the event, not its stored form)

## Progress

**Progress record**:
What the daemon keeps per worktree about how far it has got: the refined revision, an install it waits for, an open checkpoint, a HEAD that moved with no file change, and the end of its start scan. Each has one owner, which alone knows how it is stored and what a missing value means.
_Avoid_: progress facts, meta row (when you mean what the record says)

**Refined revision**:
The newest revision whose runner part the daemon has applied, or counted as applied after it failed. A revision after it is pending. With none recorded, no revision is pending.
_Avoid_: taken-in revision, listed revision (the listing is a record of its own)

## Results

**Run evidence**:
What is known about one finished run that decides whether its results may be saved: which test files completed, whether each file's inputs held still from before the run to its end, and what the run read or loaded beyond them.
_Avoid_: stability check, completion barrier (each is one part of it)

**Store decision**:
The answer for one test file of a finished run, from a closed set: save its results at the key it ran under, save them at a grown key, run it again, or discard them. Each comes with its reason.
_Avoid_: keepable, verdict

**Observed read**:
A file a test read during a run that is not among its known inputs. Once recorded, it is one of the test file's inputs.
_Avoid_: growth (the code's word for the observed reads one run adds)

**Touched input**:
An input written during a run whose bytes ended as they were. The run may have read other bytes, so its result is not saved.
_Avoid_: unchanged (it is not the same as never written)

**Keep**:
`squeal code` saves the results of a test file it ran at the key a daemon would give that file, so the next run and a daemon read them.
_Avoid_: cache

## Results at a commit

**Commit side**:
A test file's result at a code version other than the working tree as it is now: at a commit, or at a proof side's code version with its test version. It is read from a temporary checkout or from a commit daemon, and it is one state from a closed set.
_Avoid_: the at side, the base side (a proof's red side is one commit side, its green side another)

**Current side**:
A test file's result in the working tree as it is now: the results that exist for its code as it is, whichever worktree or import ran them. `squeal status --at` compares it with the commit side. It is not the file's class: a file with a run queued has a current side as soon as results for its code exist.
_Avoid_: the now side, HEAD's side (uncommitted changes are part of it)

**Temporary checkout**:
A checkout at one commit that a single command makes, keys or runs test files in, and removes when it ends. Nothing outlives the command but the results it stored.
_Avoid_: scratch worktree, commit worktree (that one is kept)

**Commit worktree**:
A worktree Squeal keeps at one commit for one environment, so that calls about that commit reuse its install and its results. A commit daemon serves it.
_Avoid_: checkout (when you mean the kept one), cache worktree

**Commit daemon**:
The daemon that serves a commit worktree. It installs, lists and keys the commit's test files and runs those a command asks for; its work goes on after the command that asked has ended.
_Avoid_: background checkout, at-daemon

**Commit ask**:
What a command asks a commit daemon to run: the change it compares, the paths it names, or every file with no result. The daemon keeps the ask with the files it chose, so a later call reads it or waits for it.
_Avoid_: request (a request is what a worktree's own daemon takes), job

**Not comparable**:
A commit side whose result, if it had one, would not be the commit's: the tree is not the commit's, the test reads a path git does not hold there, or a test that lists a folder has only another worktree's result. It differs from not determined, where it is not known whether the commit has a result.
_Avoid_: unknown (the comparison's word for both), invalid

## The gate

**Gate session**:
One run of the quality gate from its ask to its keep: it reads the base's policy and scope, the stored durations and results, opens the runners, selects, reads what the stores and parts already hold, runs the rest within the budget, and keeps what completed. Its steps run in one fixed order, and it tells its progress as gate events.
_Avoid_: gate run (when you mean the whole sequence, not the tests it ran), collector (one part of it)

**Gate event**:
One thing a gate session tells while it works, from a closed list: a policy problem, the selection, the estimate, a prepare's output, a file past its estimate, a run that ended, what the keep decided, a note. Events arrive in the session's order; the command words them.
_Avoid_: callback, hook (how they used to be passed), progress line (the words a command prints for one)

## Requests

**Request**:
An explicit ask a command or a named wait sends a daemon to run or reorder test files now: `squeal run --all`, `squeal run <group>`, `squeal run <group> <path>...`, `squeal retry`, a named wait's promotion or focused checks, an import's observed reads. Edits are not requests.
_Avoid_: job, command (when you mean what the daemon takes)

**Request intake**:
The one place a daemon's scheduler takes every request. It applies the rules all requests share, in one fixed order: the start or install-wait answer, the runner work the request waits for, the store write tried again while the store is busy, the record of the files the request asked for, waking the lanes, and starting work. A request states only what it queues and what it answers.
_Avoid_: request handler, entry path

**Request bridge**:
How a request travels from a client to the daemon's scheduler: over the daemon's socket, into the thread that runs the scheduler, and back with its answer. It answers a stopping daemon, a request the daemon cannot take, and a client that asks again for an answer it missed the same way for every request.
_Avoid_: desk, front desk (those are its parts), protocol (the messages alone)

**Covered files**:
The test files a request covers, as the scheduler decided them when it took the request: each queued, already current, or not queued with the reason. They are what the request's progress counts and what a wait on the request waits for.
_Avoid_: the request's files (when guessed from a lane or a group afterwards)

## Starting tiers

**Start facts**:
What decides whether tiers may start, as known at one moment: whether the daemon stops or its runtime went, whether a hold holds, whether it waits for an install or the install went, whether runner work is pending, the tiers in flight, and each lane's queued files and request. The facts that live on disk or in Git (the runtime folder, the index's unmerged paths, the install) are read again after every wait, before a tier starts.
_Avoid_: conditions, state (when you mean these facts)

**Admission**:
The answer, for every lane at one moment, whether a tier may start in it now, whether it may take one file or several, and if not, why, from a closed set of reasons. One place answers it from the start facts, and every path that starts a tier or reports work acts on it. An answer read before a wait is not acted on after it.
_Avoid_: may-start check, gate. Request intake answers whether a request is taken; admission answers whether a tier starts.

**Tier**:
The test files of one lane that one run starts together. Its kind says what may stop it: an edit's, the backlog's, the backlog's turn, a named wait's batch, a focused one, a slow one.
_Avoid_: batch (a batch is a named wait's files, which one tier may hold)

**Tier plan**:
The answer to "which tier starts next in the fast lanes, and if none, why": the candidate tiers in order, each with its files, its width, its estimated duration and its reason, or the reason nothing starts and when to look again. It writes nothing. The pump starts its first candidate that the pool grants; a refusal takes the next candidate.
_Avoid_: selection pass, select (when you mean the plan, not the act of starting)

**Queue view**:
The queue a tier plan is made from, given to it as a value: the daemon's queue as it is, or a queue that does not exist yet, such as the queue after a yield. The plan's questions about saved results, claims and the pool are answered beside it, by the daemon or by a table.
_Avoid_: snapshot (it is read as the plan goes, not copied first)

**Yield**:
A running tier stops so queued work starts sooner, and its unfinished files go back to the queue. A yield happens only when the waiting file would start sooner, by the tier plan over the queue after the yield.
_Avoid_: give way (the plain-language name in decision cards), cut (the files a yield puts back), cancel (also a stop, by `squeal stop` or a superseding revision)

## Deciding what runs next

**Scheduler step**:
The one synchronous decision of what the scheduler does next, from the scheduler events since the last step, one clock reading and the start facts. Its rules are written in one fixed order, and it returns scheduler decisions and the next wake.
_Avoid_: pump (the loop that carries the step out), tick, pass (a reconciliation pass is something else)

**Scheduler event**:
Something that happened that the scheduler step must see, from a closed list: a revision arrived, runner work was applied, a request was taken, a file or a tier ended, a wake came. An event reaches the step whole; which rules it touches is decided inside the step. A step outside the pump's loop sees the revision, the applied runner work and the request as they are; the pump's own step sees each of them only as "asked", because the step that saw it whole has already run.
_Avoid_: notify, signal

**Scheduler decision**:
What a scheduler step returns for the loop to carry out, from a closed list: start a tier, check the tiers in flight for yields (one decision: it stops the tiers that yield and writes the yield record), read the install stamp, close a lane's runner, and the like. Each kind is carried out either inside the step's lock turn or after it. A rule's own answer, such as a slow lane's, a yield rule's, a hold's or a slow release's, is not a scheduler decision: the step reads it and returns decisions from it.
_Avoid_: action, effect, command

**Wake**:
The time a part of the scheduler next needs to look, with its reason, stated as a value: a delay, kept on elapsed time. The scheduler keeps one timer, at the earliest wake.
_Avoid_: timer (the one mechanism behind every wake), recheck, poll

**Calendar time**:
The clock reading that answers "what time is it": milliseconds since the epoch, the host's wall clock. Every time that is stored, or compared with another daemon's or process's, is calendar time: claims, holds, notes, revisions, status "since". A person or the system can set it back or forward.
_Avoid_: wall time, now (the method that reads it), timestamp

**Elapsed time**:
The clock reading that answers "how long has it been": milliseconds from an origin of the daemon's own, which never goes back and which a change of calendar time does not move. Every wake is stated as a delay and kept on it, so a calendar change moves no wake. A wait that compares a calendar time counts on it too: when the calendar is set back or forward, the daemon moves the calendar times it keeps for its waits by the same amount, and counts a stored time from when it first saw it (row 011-377). Among the scheduler's waits, one still moves with a calendar change: a command hold's end, which `squeal hold` stores and status reads on the calendar.
_Avoid_: steady time, ticks, monotonic time, duration (a span, measured on either)

**Rest**:
The scheduler has nothing to do until a scheduler event or its next wake: no step runs, none of its own work is in flight, and the lock is free. A test run that is still running does not end a rest; only its end does.
_Avoid_: idle (the scheduler's queue is empty and nothing runs), quiet (the backlog's wait after an edit), settled

## Verdict

**Verdict**:
The answer to "do these test files pass now" for a set of test files at one read: pass, fail, or none with one reason from a closed list. It is pass only when every file of the set is current and none fails; a failed global setup of a file's project fails the set. One place decides it, and decides each file's class and word with it, so a file's line and the set's answer never disagree.
_Avoid_: result (a check's), wait outcome (why a wait ended), status

**File class**:
Where one test file stands at the worktree's current revision, from a closed set: current (every check it has ran on the files as they are now), pending (a run of it is queued or runs), stale (its last results are of older code), unknown (it has no result, or a check of it has none). It comes from the file's own tests and its file-level check; a global setup's result is never a test file's.
_Avoid_: state (a check's), validity (a check's)

**File word**:
The word of a test file's last results: fail when a check of it failed, else pass when one passed, else skip. A current file's word is its part of the verdict; a stale file keeps the word of its last results, which is no verdict.
_Avoid_: outcome (a check's, or a wait's)

**Standing**:
Where a test file without a verdict stands: the one thing that holds it (its own run, the tier in its lane, another worktree's run, a hold, the listing, its own request) or why nothing will run it, with what would move it.
_Avoid_: verdict, file class (a file has a class whether or not it waits)

## Waits

**Wait**:
A command's hold until the test files or lint checks it is for have results, or until something ends it first: its deadline, no daemon, or a hold on the worktree. A wait ends with one outcome and its reason.
_Avoid_: poll, loop (these are how a wait reads, not what it is)

**Status wait**:
A wait that `squeal status` runs: on the test files an edit re-keyed (`--wait`), or on the files that named paths select (`<path>`, with or without `--wait`).
_Avoid_: edit wait (when the named form is meant too)

**Run wait**:
A wait that a `squeal run` command runs once the daemon took its request: on a checkpoint, on a group's test files, or on a group's lint checks.
_Avoid_: checkpoint wait (that is one kind of run wait)

**Wait outcome**:
Why a wait ended, from a closed set for each kind of wait, with its reason: for a run wait, ended, deadline, on hold, stopped, moved or abandoned. Which outcome wins when several hold is a rule of the wait, written beside the other waits' rules.
_Avoid_: verdict (the pass or fail of the files), result (a check's)

## Runners

**Lane**:
The runner instances that run one tier of test files at a time between them. Each test file waits in one lane, and tiers of different lanes run at once: Vitest's fast instance is one lane, its slow instance another, and every node:test project together a third.
_Avoid_: queue, instance (one lane may hold several instances in turn)

**Runner kind**:
Which test runner runs a project: Vitest, node:test, pytest or Jest. Every project has exactly one. The kind names the lane its files wait in and the name Squeal's texts give it, and says whether it runs single tests of a file and whether a check group may name it. A project whose name no runner's list holds is Vitest's.
_Avoid_: runner (when you mean the kind, not a running instance), adapter (the code that drives it)

**Runner traits**:
What a runner kind states, once, about how its test files may be scheduled: the lane a file waits in, how many files one run starts at once, which part of a tier a file runs in, whether a file may start beside catch-up work, how many files one catch-up slot holds, whether it can run single tests of a file, and how many test files its listing left out. Every layer between the scheduler and the runner carries them whole. They are never part of a test file's key.
_Avoid_: scheduling hints, scheduling answers, optional members

**Not-run reason**:
Why a background run, or a runner call that plans one, did not happen, as one value from a closed set: the remote was not reached, was lost during the run or refused it, its pool is full, no pool is bound, a container target is not available, or the run was cancelled while it waited. The code that knows the reason records it; every sentence about it is written from it in one place, and no reader finds the reason again from a sentence.
_Avoid_: failure text, outage reason (an outage is some of the reasons), unknown cause (what advances an unknown file, as status names it)

**Run placement**:
Deciding where one background run goes and what happens when the first choice fails: this machine or the remote, again after a retryable failure, back to this machine, or left not run with a not-run reason. One module on the scheduler's side decides it and holds the run's grant from start to end.
_Avoid_: routing (the pool router's walk to a pool), dispatch, fallback (one outcome of placement)

**Run host**:
A place a tier runs, as run placement sees it: this machine or one remote. Each answers a run with an outcome (ran, ran part, refused, unavailable, lost, cancelled) and decides nothing about what comes next.
_Avoid_: runner host (the process that holds a runner), lane (the remote adapter behind the remote run host)

**Run grant**:
The permits one background run holds, on this machine's pool or on the remote's, never on both: what it holds in one place goes back before it waits in the other.
_Avoid_: lease (a machine's or a tier's), admission (the remote side's answer)

**Runner wake**:
Opening a runner that gets no keying call in the background, because its groups run only on request or because its remote is dormant, when an asker needs it, and running the work it was owed meanwhile. One place decides, for each asker and state, which runners open, what stays owed, and what is answered at once.
_Avoid_: wake (alone, that is the time a part of the scheduler next looks), catch-up (the owed work a runner wake runs), open (one runner host starting)

**Runner assembly**:
Everything one daemon builds at its start to run tests: the runner gate, Vitest's runner and its lane instances, the remote, the container route, the dormant listing, the runners of each listed runner kind, and the one runner over them all. It is built in one place, in one fixed order, and the daemon holds it as one value from its start to its exit.
_Avoid_: runner set (the live runners of one listed runner kind), runner host (the process that holds a runner)

**Report merge**:
How the reports of a run's parts become one run report, by one rule per report field. A part is the share of a tier that one runner, or one machine, ran.
_Avoid_: combined report (when you mean the rules), merge (when you mean only the function)

## Hooks

**Harness traits**:
What an agent harness's adapter states, once, about its hook moments: whether it has a waiting Stop entry and whether that entry leaves a record the first Stop must find, whether a registration's text carries the primer, whether it ships the squeal skill, its edit, read-only and shell tool names, and which tool calls open the store before they run. The shared hook code reads these and never a harness's name.
_Avoid_: harness flags, harness kind (a harness is not one of a closed set of kinds the core switches on), runner traits (the scheduling facts of a test runner)

## Sessions

**Session row**:
One value Squeal keeps for one session in one worktree: something it was told, or a piece of its state such as its turn. Every session row says what a registration, telling and the end of the session do to it.
_Avoid_: slot (the storage of one), consumer state, per-consumer meta

**Told fact**:
A **Session row** that holds what the session was last told of one thing (the daemon's presence, a revision, a tier, a commit report), so the next delivery says only what changed.
_Avoid_: told slot, told state, view (the per-check record of what a session was told)

**Parked registration**:
What Squeal keeps of a session for 12 hours after it ended, so the same session coming back goes on from where its changes started; every other **Session row** ends with the session.
_Avoid_: saved session, left registration

