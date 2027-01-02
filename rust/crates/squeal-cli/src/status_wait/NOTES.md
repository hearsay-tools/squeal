# Named status, waits and warmup (032-338)

`status.rs` still owns pathless snapshots and timing. `status_wait::live` pins
one clone incarnation and registration. A read never launches or registers one.
Discovery goes on beyond the 750 ms snapshot window, within the requested wait,
while a daemon is there: starting, busy or slow. Missing and stopped daemons end
it. "Down" needs a proof (032-1022, `live::lives`): nothing listens on the
socket, or the one that does says that it stops, that it has no work in this
worktree or is ending it, or that it is another version, which cannot serve this
command. A question that failed in any other way proves nothing. A daemon under
load closes a connection at the limit just as one that ends, so the kind of the
error is not enough: the command looks once more, for 100 ms. Without a proof the
daemon is alive, the selection stays `unsynced` and the exit code 3.
A test-relevant named wait checks for dormancy and sends tag 15 `Wake`
before `Refresh`, using the same registration and deadline. It sends it too
when the summary names a machine that was not reached: a lane that listed
nothing for that reason then tries at once (032-1282). One that refused has
answered, and no wait asks it again. It also checks
the first snapshot for a remote summary still being published at startup.
Only that startup probe can shorten a named wait's refresh, to 750 ms. It
runs in every worktree without a remote too: no summary is no answer.
Once the refresh has answered, the rest of that pass has the whole wait
again. A refresh that has not is asked again at once, outside pacing: a local
JS listing under way is joined, not begun again. Before 032-632 both slept
a period first and moved the readers up a second late. An awake remote
gets the remaining wait budget (within the socket limit): another refresh
can otherwise restart discovery. A compact refresh on a live routed JS
inventory waits for publication and confirms inputs against disk rather than
relisting unchanged tests. Changed inputs still require reconciliation.
A wake hint is not a selection. `Refresh` reconciles edits; `Status` observes subsequent work. The
checkpoint before and after the status read, the revision and the store's state
marker guard against a verdict across publications. These counts and the marker
are of the whole worktree, so beside many tests each result of another file moves
them. `own_proof.rs` (032-1395) then proves the named test files alone: the daemon
compares the tree with the disk and says key and verdict of each, and the store's
rows, holds and revision are read once more. It asks only if nothing else is in
the way, not twice about the same rows, and in rounds of 500 ms with a pause of three
rounds after each. A round that one comparison fills is twice as long the next time.
Many waits share a comparison (the daemon's `drive/shared_look.rs`): it answers those
that asked before it began. So a wait can stand behind one of others, and an answer
may take two rounds.
`selection` uses exact
project/path pairs, and `walks` reads the frozen closures and compressed walks
when the daemon cannot name a source's readers unambiguously. The daemon names
paths. A file of several projects is left out for one of them only if that one's
own list is there and lacks the source: another worktree with other content can
have written it (032-1221). A stopped store
can show old results, not give a passing verdict. JSON selection aliases are
kept: `named` for a snapshot, `wait` for a wait.

When the daemon has not answered `Refresh` with a ready listing (032-1174),
compare the named files with `file_hashes` in the same read as their results.
This includes a snapshot without `--wait`. Stable 0.1.812 does this for waits
but can show the old pass in a snapshot. As in stable, `selection.unseen`
and `testFiles[].state: "unseen-edit"` identify the files and their readers;
`verdict.byClass`, worktree counts and failures still describe the stored
revision. Revision zero is stable's `starting` case (no revision yet).
An unchanged file can still show its stored verdict alongside `unsynced`.
A ready comparison costs no extra read. A proved but late decision remains
`deadline`, not `unsynced`.

A reader query without an answer is not an empty selection (032-1163).
At a missing answer, add the current configuration's `inputs` matches for
that path to the keyed walks and trusted closures. A shared closure can
belong to another checkout and a walk need not include declared inputs.
These are partial results only: without the live answer the other two
checkpoints cannot prove a verdict. With no known reader, report
`pending-discovery` and leave the path out of `unmatched`. Stable 0.1.812
also reports stored readers and `unsynced`, but can call a path without
stored readers unmatched when its sync times out. The Rust engine alone
can know some readers, such as those of an env file (032-1096).

`selection.waitsFor` says what an `unsynced` answer lacks when it names no edit
(032-1264). `what` is `listing` when the daemon did not confirm its list of the
tests, `readers` with `paths` for sources whose readers it did not tell in time,
`results` when they moved during the look, and `comparison` when there can be an
edit that no look has seen: one came after it, or the daemon is new or gets no
events. `listing` has `remote`, the line of the remote and its state, as a
machine can take longer to wake than the wait lasts: ask again then. After a
start of the daemon it always has to wake, since no runner has checked the list
before that; a worktree at rest needs no machine for results that stand. `complete` is no proof: it only says that no test is missing from
the answer. `running` counts the files that run. A snapshot asks for a source again
while it has time. One such source makes the whole answer `complete: false`,
though each named test can have its result. So that question must stay cheap:
while it compared names as text, 40 sources never fitted into the 750 ms in a
project with 1,948 tests and 2.2 million imports.

The snapshot's 750 ms covers discovery, `Refresh`, each source checkpoint
in turn, and the two checkpoints around the status read. The engine can
spend that budget before `Refresh` answers. The published rows cannot
confirm the latest edit. They can avoid a reader checkpoint for a listed
test: `listed_hint` probes the worktree's projects and the key index once
per name, with no lock wait. It closes the read before the first RPC and
`select` checks the listing anew. A wait does not pay for this extra read
at each poll.

While the note `watch-limit` is there (032-916), every command that prints
stored results and has no `Refresh` of its own asks for one first, for at most
2 s (`look::first`): `status` without a file, `start`, `why`, `failures`,
`checks`, `code`, `lint` and `setup`. A new command of this kind calls it too.
`status --at` asks for one where it asks the daemon for its queue. The daemon
may not have seen the last edit, and the store alone would call an outdated
result current. Without the note it costs one read of the store.

A look that fails or does not end in time confirms nothing, whatever the reason.
Then the command's reads of the store see every `current` as `unknown`
(`squeal_store::unsynced`, a temporary view on the read-only connection), its
text begins with `No verdict: ...`, its JSON has `result: "none"` and
`reason: "unsynced"`, the names that `selection` has, and it exits 3. `start` and
`setup` keep their exit codes, which tell whether they did their own work.
`status --at` reads the files itself then. A `status --wait` looks at its start
only: an edit that no hook named during a long wait shows with the next pass
over all files, within 30 s.

At its end a `status --wait` that proved nothing asks once more what the daemon
knows. After a comparison that failed it says `No verdict` and exits 3, without
paths too. While the engine is in one step for a second and longer and no look
has answered, the wait claims nothing as current either, but without paths it
stays a timeout with exit 0: git may hang, or a large project may only be slow,
and nobody can tell before the 5 s that git has (032-1267). The commands that
only read (`status`, `why`, `failures`, `lint`, `code`, `checks`) say the same then
and keep their exit code (032-1273). Within the first second they cannot know it.
The daemon answers four `Status` calls at a time and refuses the next one as Busy,
unread. So a refusal is no word of the edits: a command that only reads asks again
within 750 ms. It says the same if there is no answer by then, or none at all, from a
daemon that listens.

## D15 differences and bounds

- The clone protocol has no per-check request. As agreed with the wave
  coordinator, `--check` on a named file uses `Run` for a missing whole-file
  result on a wait. A snapshot never queues it. `focus` projects literal text
  matches and file-load failures from stored checks at the current key. This
  is `source: "stored"` (or null), **not** a focused run. It gives exit 1 for
  a matching failure and 3 otherwise. In particular TypeScript's node:test
  fallback can instead return a whole-file verdict for an unrelated failure.
- The pathless wait (032-1132) takes `editSeq` on the pinned registration
  before its first states and `revision-told:` read. Refresh fixes the last
  revision. The engine names a file at the key change, before it assigns a
  lane or priority. Its phase page carries `[first, last, closed, lane, request]` for the
  latest stretch without a result: two revisions and the sequence number of
  resolution, null while open. The last two fields mark a group lane and
  name a request-only group, from that same inventory. A move closed since the first read counts
  for news but a new run at that key does not hold the wait. Only the
  `tests` lane holds it. An unresolved fast edit still counts when a hook
  already told its revision. Named requests and background runs do not
  themselves open moves. A replacement registration cannot answer for
  this one. On reopening, append to `edit` the last evicted sequence (0
  before eviction) and up to eight `[first, last, closed]` stretches. This
  bounds the page even when a file changes repeatedly. A wait keeps the
  files it saw. If an unseen stretch closed since the wait began and was
  evicted before a complete page, refuse quiet. A missing page, an unlisted
  revision or an unknown queue cannot prove quiet. The CLI compares actual
  check outcomes from the first read using the hook transition rules. It
  counts other files' changes separately, never as the wait's news.
- A pathless wait does not end on quiet while `observation.taking` is set and a
  file is unknown (032-1344): the first look of this daemon for CI's results is
  still open, or the engine has not taken over what it brought. A known failure at
  the present content ends the wait all the same, whether it was there before or
  came during it. Otherwise it ends with its own limit, as a timeout with exit 0
  (stable's code for unknown files),
  `wait.takingResults: true` and a line that says so. Only the first look of a
  registration counts. No later one and no retry holds a wait, and no other
  command reads the field. Stable has no such rule: its first listing takes
  longer than a fetch from a local remote, and with a slower one it answers
  "unknown" too.
- 032-1425: a daemon that starts takes each test file's import list from the store
  and looks up its results at once. Its own runner confirms the lists afterwards.
  Until then such a result can be one of other imports. The observation has
  `unconfirmed`, their number, and a phase row has the flag of its file. Only
  while the number is above 0 a named wait, or a named status, reads the phase
  pages for this. A selected file that is current and not confirmed is pending
  (`Phase::Confirms`), without a verdict. A failure that a hook has told stays.
  Nothing asks for a run of such a file: it has its result. The question
  between two full looks holds for it, and the daemon confirms the lists of
  those files first. So the wait ends with the next look after its own list.
  `own_proof` refuses such a file too, or a busy worktree would bring the early
  pass back. A source that no list holds stays `pending-discovery` until all
  lists are confirmed. With readers it waits for theirs only, and the answer is
  `complete: false` while others are open: one of those can read it as well.
  A wait without a name does not hold: confirming is no edit, and it would
  last as long as the runner needs for the whole project. So its answer is no
  pass while lists are open: right after `known failures 0` it says how many
  files are not confirmed, that a failure may still come, and which command
  waits for one file. Its JSON has `wait.complete: false` and
  `unconfirmedImports`. Plain status and the hooks use the same words
  (`unconfirmed_text` in squeal-text), and none of them says "current" then.
  Before its first listing since the start the daemon knows of no file at all
  (`total` is 0). Then that is the number of all current results but those of
  node:test: Squeal makes their lists itself, and the start compared them (032-1051).
  If the daemon did not say the number before the limit, or is too busy to say it,
  that is not "none" (`Daemon.unconfirmed` is None): the answer has the same shape,
  with the number of results that can be open, `unconfirmedUntold: true`, and a
  sentence that says so. `--wait=0` never gets a report, so it always ends like that.
  A list that never comes ends at the limit, without a verdict and with exit 3.
  Everything reads `WorktreeEngine::has_unconfirmed` or `unconfirmed()`.
  A confirmed list can turn back (032-1413): one that is another here puts all
  that an earlier daemon had confirmed in doubt. So beside the number each answer
  has `walksTaken`, which moves with each file that gets unconfirmed. If it moved
  between the first answer and the proof, that look proved nothing (`same_lists`).
- The legacy daemon row is absent. A pinned checkpoint supplies the heartbeat before
  snapshot assembly. Plain pathless status probes once without refreshing,
  waking or registering; absent a checkpoint it uses the legacy presence
  view. Checkpoint history and revision provenance can
  differ from the TypeScript daemon's even on identical files.
- The clone queues edit work in memory. Its stored rows show `running`
  only while claimed, never `queued`, so a reader the edit cut sent to
  catch-up reads as stale. A named wait therefore pages the live phases
  (`Explicit::Page`, at most 1024 rows a page, so any inventory size) at the
  observed revision when a selected file is neither current nor stored as
  pending. A queued or running phase at the row's own key and revision
  holds the file as pending (`phases.rs`). It never makes a file current.
  A cut that moves between pages is no proof. All-current waits never page.
  As TS `promotedWaitFiles`, the first decision also moves up the readers
  a source path selects: all of them up to 50 selected files, else at most
  50 direct importers (stored walk's own entry) and the release of
  catch-up's 120 s quiet wait for the rest (`promote.rs`). Both go through
  one queue-only `Explicit::MoveUp` at the observed revision and the keys
  the wait read. The daemon moves only fast work still queued at that
  revision and key: it never enqueues, records a request or retry, or opens
  a group's moment, so a reader asks no run a plain edit would not make.
  A daemon that is busy for that moment did nothing, so the wait asks again
  at its next look, at the look rate it has (`move_up.rs`, 032-635). Before,
  it asked once, and the readers stayed in the quiet wait to the deadline.
  Taken once, the question is not repeated at that revision. A new edit
  during the wait queues its readers again: the next synced look asks for
  the readers selected then, at the new revision. The daemon also takes a
  question at a revision it has just left and moves nothing; that look asks
  for the new one in the same way.
  A look whose proof failed asks for the readers as well, once for a
  revision, when no named test file still waits for the decision
  (032-632): results that land disturb look after look, and the engine had
  nothing to start until one held still. The daemon's own check of revision
  and key makes that safe. Its list can have gaps, so the next synced look
  asks again unless all it finds was in it. The verdict still needs the proof.
  The request for the queued own files (`Run`) repeats on busy too, for the
  files of the first decision that still wait. It names no revision and the
  daemon keeps a taken file's place through an edit, so taken is for the
  whole wait. While it is refused as busy the wait holds those files.
  The two questions are apart. One look asks each that is open, own files
  first, and what one answer says changes nothing for the other. Any refusal
  but busy is told at once and ends that question only. One still busy at the
  last look is told at the end, a line each. Stored requests are made once.
  A phase page marks a file waiting for a manual, commit, pause or stop
  group's moment that no request opened (`awaitsMoment`, phase `Awaits`),
  including a first miss off the queue (032-1140). A named wait never
  requests, retries or holds it, even with `--check`. It stays pending in
  `testFiles` and appears in `leftForPause`, outside the verdict counts
  (019 D6, `pauseOnlyIds`). With only such files the wait exits 3 (`slow`,
  `paused`). The group's run names up to ten files, then the whole group.
  The confirming `Refresh` gives a lower bound for the phase page's
  `withdrawals`: even a HEAD change without a new revision advances it.
  While the commit reader is selecting work for that HEAD, and for queued
  pause or stop work after the turn ends, the page adds `momentPending`
  (phase `Due`). The wait holds these files without requesting them. A
  commit decision with no matching work or a Git error closes the moment
  again. Only the scheduler and the commit reader start group work.
  A folder promotes nothing. Plain snapshots do not leave files out.
- Between two full looks (032-642, `still.rs`): a full look reads every test
  file's row and results and builds the whole report, so its price grows
  with the repository, and most came while nothing could end the wait. When
  every selected file is current, queued or running, the wait asks the
  daemon each 200 ms whether one of up to 32 of the held files is still
  queued or running at its key (`Explicit::Holding`), and reads the two
  stored hold rows. While that is so, no verdict is possible and there is no
  full look, once the wait has asked all it will ask at this revision and
  knows the tests of each source it names. While tests run the daemon saves
  now and then, and refuses such a question for some milliseconds. The next
  look asks it again, a second later (032-1405). After
  a run the daemon looks at the tree and is not ready to prove a verdict: the
  wait asks again each 50 ms, for one ordinary pause at most. Any other
  answer leads to a full look: this question decides nothing. When such an
  early look does not end the wait, the next one comes when it did without
  the question, so no verdict waits for a pause that the early look began.
  The last two seconds before the deadline stay with `pace.rs`.
- A pathless wait ends with the first news of an edit (032-1406). While a
  test of an edit waits or runs, it asks the store each 50 ms whether a
  newer run is stored, later in proportion to what it has waited, and each
  200 ms at most. Only then it asks the daemon, as above but with no file,
  and looks in full. A file that a question names counts as asked for, and
  then it runs here although another worktree runs it at the same key. A
  look that proved nothing, as beside the save of a run or the checks of a
  container after it, is followed by the same question at once, without a
  new run. The wait leaves no look out. Early ones take at most a fifth of
  its time, the first one apart. That is counted over the whole wait, so the
  ordinary looks between them buy no other. A new failure's second run is
  told soon too. A daemon that says ready while no look can prove anything,
  as while a failed runner starts again, costs no more than that.
- The dormant wake (032-1439): the daemon can note that its remote sleeps
  after the wait has looked for that, also after the short first probe. The
  next refresh has the whole wait, and the daemon lists nothing until it is
  woken. So `Live::waking` reads the stored note beside that one call and
  wakes the remote once. Not by more refreshes: each starts the listing over.
  The wake keeps its whole deadline, or a slow daemon could drop it. The answer
  does not wait for the daemon's word for it. Without that word, and with a
  remote that the store still calls dormant, one more refresh proves the answer.
- Pacing (beta.5 R5 W1/W2, R6 032-348, beta.7 032-489): `pace.rs` is the one pacing
  owner. A wait the agent asked for polls once a second (011 C6, row
  011-42), or 60 ms a phase page (the base interval) when that is longer.
  It counts passes that reach the pacing decision. Discovery, startup
  retries, the dormant wake and the one-shot reread after an ask or
  promotion stay outside it. They still spend the same deadline.
  Plain snapshots keep the base cadence. A pass whose own cut moved (its
  before and proof checkpoints disagree, the proof's revision differs from
  its status call's, or the store marker changed under it) earns one fresh
  recheck at the base interval; a recheck that moves again goes back to the
  period, so a cut that keeps moving costs at most two passes a period. A
  recheck takes a whole new cut: nothing from the moved pass is kept as
  proof. When the next ordinary pass would not finish before the deadline,
  the next pass is planned to start with a whole plain pass plus 30 ms
  (`TAIL`) left, at most one period. A pass after a refresh makes a plain
  `Status` call in its place: that call is costed as the last plain call
  measured. Before one is measured, the refresh call is the fallback
  estimate (it can be faster or slower than a plain call), and the first
  tail pass also starts no later than halfway through what is left, so it
  measures the plain call and the last pass is planned on that. An
  overestimate is followed by another pass on the same rule.
- 032-512: after a plain recheck also moves, a named wait with a period
  left may fit one earlier read. If the usual pause leaves less than a
  whole pass plus two 30 ms cushions, advance by the measured work plus
  three cushions (variation, wake slip and minimum gap). Require both
  starts in the last second, the minimum gap and three slots left. If
  inconclusive, aim for the original time left, not a new estimate. The
  actual work or an immediate reread outside pacing can still consume
  that time. Keep the 30 ms gap and wake guard even then. No new skip.
  Once a cut moves, limit paced reads from the first to two per full
  second requested plus four deadline slots, with at least eight slots
  even for a short wait. This is a ceiling, not a quota. Reserve the last
  slot for the measured tail or an urgent recheck. If costs keep dropping,
  that read can finish early: at the cap hold the cut to expiry instead of
  starting another. This bounds paced reads in all-moving waits, not all
  CLI attempts. No new cap on a steady wait or a snapshot.
- In a wait's last period, one eligible moved-cut recheck can start
  immediately. With a plain sample, skip the pause only if it would have
  ended polling under the old 30 ms remainder rule or left no more than
  one measured pass. A change can be to another file: with 110 ms left
  and a 60 ms pass, keep the 30 ms pause so the selected result can still
  arrive. Without a sample, compare time left with the base gap plus
  measured non-call work, one 60 ms call estimate (not one per page)
  and `TAIL`. This heuristic avoids spending the only immediate read
  early just because `Refresh` was blocked.
  It cannot predict the next cost or publication. After a 130 ms refresh
  (72 ms call) with 110 ms left, starting at once can fit a 105 ms pass
  but a 60 ms pass could miss a second publication 15 ms later. A missing
  proof alone never earns a recheck. No later movement rearms the skip.
- Every other pause is at least 30 ms. Even if it leaves less than 30 ms,
  a wait still polls if the estimated whole pass and the 10 ms start
  floor both fit. Thus below 60 ms there can be one more spaced pass and
  at most one immediate recheck. Below 40 ms only the latter can start.
  Snapshots keep the old 30 ms minimum planned remainder. After every
  sleep (including zero), check the actual budget again: below 10 ms
  (`MIN_BUDGET`) keep the last cut to the deadline. The usual 30 ms
  remainder allows 20 ms of wake slip; a plan at the floor allows none.
  Every RPC still ends by the original deadline.
- 032-1207: a named wait does not start a look that cannot finish. The
  measure is the fastest whole look of this call with a plain `Status`: the
  daemon answered its readers, its phase pages and its proof. A look without
  one of them is cheap and does not lower it. The first look, with its refresh,
  can lower it but never sets it alone. The last look is planned with that time plus `TAIL`, and
  checked again at the wake. The recheck of a moved cut keeps its own rules,
  and so does a wait without paths. A look with no phase page to read can cost
  less than the measure; then a result of the last moments is left out. The
  text of an answer held for 60 ms or more says when it was proved.
- 032-1207: if the last look still proves nothing, the wait answers with the
  last cut it proved in this call (`kept.rs`), as any incomplete wait: exit 3,
  `timeout`, the real reason, the pending files named. The text adds `results
  are as of N s, the last look that finished`. The JSON has no field of its
  own for it: the whole report is of that cut, so `revision` and
  `daemon.lastHeartbeatAt` say when. It is never a cut that had a verdict. A
  later look can know more without a proof: another revision, a hold, a
  problem, a daemon that ended, a result withdrawn, a run that ended without
  one, a list that is open again, an edit that only the disk tells, or a
  failure or test file that the cut does not have. That drops the cut for the rest of the wait, or until the
  next proof, and the answer is `unsynced` beside the rows of the last look,
  as it is when nothing was ever proved. Stable 0.1.812 instead reads the
  store again at the deadline and keeps only the state of its sync.
- 032-1207: a verdict is printed only from a look that no pause follows. A
  pause for lint is one, and so is a lint read of `TAIL` or more, as behind a
  locked store. After it the wait looks again. The new look takes over the
  slow lint report of its revision, or a slow lint store would never let a
  verdict through. Without time for the look the wait ends at the deadline
  without a verdict: `unsynced`, beside the store and disk as they are then.
  The marker read behind a proof does not wait for a locked store either: then
  the look proved nothing.
- 032-1207: before an incomplete answer that rests on a proved cut, the wait
  compares it once more with the disk and the store (`moved_on`): the revision,
  the holds, and the named files with their stamps from before that look
  (`disk.rs`). If one differs, the answer is `unsynced` beside the store as it
  is then. A folder, a link or a pattern cannot be compared: from a look that
  ended 60 ms or more before, that is `unsynced` too. A result or a failure
  that lands after the last look is not looked for: the answer says when it
  was proved.
- 032-1333: a named status without `--wait` whose refresh got no answer reads the
  live queue once more (`Live::beside_a_run`), at most 250 ms and only while a run
  goes on. The list beside that run is not confirmed, so this only makes a file
  pending, as `Selection::overlay` does; it never certifies a result. `squeal run`
  and the other readers of the pages still wait for a confirmed list.
- 032-1207: the reads after the deadline together wait at most 250 ms for a
  locked store (`squeal_store::until`). They give a whole answer or none
  (`reread`). Without one the wait answers `unsynced` with the cut that it had
  proved, its revision and failures included, and the text says when that was.
  If it had proved none, it only says that the store could not be read. A look
  that began before the deadline still has the ordinary store timeout.
- For a named wait, `decision.rs` classifies the final selection after
  the proof and local marker check. This includes matching current
  failures and stored focus results. Sample `waitedMs` once at that
  decision, before resolving the command and formatting either output.
  Compare the same elapsed duration before rounding. At or beyond the
  limit an otherwise decisive wait (including a focused failure) gives
  `timeout`, `none`, exit 3 and reason `deadline` (68546). Real reasons,
  file evidence, known failures and completeness do not change. A timely
  decision survives slow printing. This is not an RPC receipt time or a
  lock through printing. A change after the last marker sample is not
  observed by that sample. Snapshots and pathless waits keep their
  original elapsed-time boundary.
- The last read against TypeScript (`squeal--v0.1.812`,
  `src/cli/wait/wait.ts` `pollStatus`, `presence.ts` `readBound`). TS
  polls once a second, ends a pause early when its sync answers, rereads
  at once after an act, and makes its final read at or after the deadline:
  one store read transaction with the full busy timeout, which decides on
  whatever is durable when it begins. Its `deadline` is no result
  timestamp filter. Here a verdict needs the daemon's before and proof
  checkpoints, and the deadline bounds every RPC, so the last read must
  finish by the deadline. A result durably published at least one whole
  pass (plus `TAIL`) before the deadline settles; one published during the
  last pass may or may not; one after it never does. A slow return
  (formatting after the deadline) is not late publication. R5's F4 miss
  (`research/beta-5-r5-confirmation.md`) was a result published about
  450 ms early whose refresh pass's cut moved, followed by one tail pass
  sized without its plain `Status` call; `tests/status_wait/boundary.rs`
  and `movement.rs` reproduce it through a test-side socket relay that
  adds 70 ms to plain `Status` only, with no product switch.
- Pacing measurements (beta.5 R5). Each is one 20 s named wait on `.`
  over 200 pending node:test files (4 running, the rest queued in memory,
  so every pass pages the live phases); old loop at 150d0d479c, new at
  e4d2feb992, release builds.
  - Boat, quiet and isolated (one fresh `default` sandbox, 4 vCPU,
    BogoMIPS 7099.99, Node 24.22, load1 0.1 to 0.4; base and new
    alternated, n=3): client CPU 2.21 to 2.33 s before, 0.17 to 0.18 s
    after; store reads 287 to 289 before, 21 after; the daemon's own CPU
    over the wait 0.55 to 0.62 s before, 0.23 to 0.32 s after (that also
    includes running the tests). All six timed out at 20.00 s, as the
    files were held: no early exit.
  - Shared host (this VM, 16 vCPUs, load 1 to 3 from other work, isolated
    HOME and daemon; a lib.mjs edit, not a new-files wait): 2.55 to
    0.21 client CPU-s, 281 to 22 store reads, daemon 0.83 to 0.30 s. Not a
    quiet-host number.
  - On that Boat machine, a wait after a `lib.mjs` edit, or after
    rewriting all 200 files, stayed in its first refresh for the whole
    wait in both builds ("the daemon has not stored its pass over the
    latest edits", 4 running, 2 store reads): the daemon did not answer
    while the 4 running files were held. Not investigated (daemon side,
    outside this row); the same probe on the shared host did sync.
  Each pass still reads a full status snapshot (C6 says a poll reads only
  what decides): unchanged here.
- 032-1129: like stable 0.1.812 only named `--wait` reads per-path lint.
  The check states, tool cursors and findings come from one lint snapshot;
  the file comparison follows outside that transaction. Test decisions
  precede the read. A pending check can ask for another full pass while
  there is time, never settle a test. JSON carries the same lint object
  under `selection` and `wait`; the extra lines are for plain output.
- The named wait handles core file verdicts. The specialized TypeScript
  promotion, paused group, remote outage and pending discovery
  explanations are not reproduced here. `Run` promotes queued own files (and asks
  one awaiting its group's moment, as before) or requests the focused
  fallback. Ordinary named misses ask one run a file and key in the clone
  (`one_run.rs`). While that request is open, or another worktree runs the
  file at that key, the wait holds for it and asks nothing (032-1223; v1
  settled at once, without a verdict). Then the daemon looks in the store
  for these files (`Explicit::Stored`), and only what it cannot take is
  asked here. A request that ended bars the next one only if no result was
  saved at the key since: a file that never gets one is run once, not by
  each wait. While a global setup of the project is broken here none bars
  (032-1415): the file did not run, and the reason can end without an edit.
  One that ended as `lost` bars none (032-1278): the run here told
  what it saw, and only a machine that was not reached can give a result. For
  the next wait (`"wait"` in its row) the daemon asks that machine and runs
  nothing here again while it stays lost. A machine that answers and does not
  take the file, with another Node for example, is not lost (`lost` false, and
  `away` says why). Such a request bars the next ones as before, or each wait
  would start a host there, unless the machine is lost by now. Waits that start
  together all look before one of them writes.
  The transaction returns the files that another wait was faster at, and
  this one holds for them as above. It returns those whose row moved since the
  look too: a daemon that lists again takes the key away for a moment, and a
  wait that dropped such a file ended without a verdict (032-1255). The first
  such movement gets its other look at once. From the second one on, until a run
  is asked, the wait polls as for a pending file: a row that moved at each look
  cost 50 looks a second. A run queued
  elsewhere without a request does not hold the wait. The private retry writer's
  retention rules are mirrored in `records.rs`; change both together. Only
  committed IDs appear in `asked`.
  The daemon can publish a result before closing its retry record. The wait
  deadline bounds RPCs and the ask transaction (also capped at 10 s).
  The final read can overrun it, but cannot then give a verdict.
- `warmup::dispatch_warmup_files` requests a waiting checkpoint of the full
  inventory, including slow files. At this baseline that queues missing results,
  not a forced rerun of current files, even for setup. This is the single
  integration point for 032-339's forced-files request. No observing checkpoint
  ID is available, so slow files and candidates are explicitly unobserved, never
  reported clean from an earlier ignored-read record. The summary uses current
  keys and does not update cache usage. Setup without installed Vitest/Jest
  dependencies reports a skip, not a validation verdict. `--no-warmup` never
  enters this code.

**A folder in which somebody writes** (032-1394). A test that lists it rests or has no
key until it stands still, so it is neither queued nor running. Its row then names the
folder, `awaitsFolder`. It is `Phase::Folder`, and the wait goes on to its deadline. The
files that do so when the wait begins are asked about too (`behind_folders`), or nobody
would move them up later. While the folder is not hidden such a file has a key, so the wait
asks for one run of it, as for any other that rests. `run` has the same rule in `selection/follow.rs`, `run --all` in
the daemon's checkpoint. Only `run --wait` without a number gives up, after half a minute in which
nothing else was left to wait for.
