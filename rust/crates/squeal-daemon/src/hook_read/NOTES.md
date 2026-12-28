# Driver observation (032-122)

Private scratch only. One step, not a poll loop, authority or registration.
Do not hold SQL or a registry lock across the call. Keep server, original
registration (when present), generation, receipt turn, harness, session and
absolute deadline pinned. Never adopt a replacement or retry a mutation.

## Call from 117–121

```rust
let req = hook_read::Request {
    pin: &consumer, turn: receipt_pin.turn(), harness, process: prepare.process.as_ref(),
    endpoint, command: &prepare.command, at, end,
};
req.observe_with(&scratch, Mode::Fresh(&owner), || ctx.presence().map(|p| (p, ())), Plan::Facts, |step, ()| {
    let facts = step.facts.as_ref().unwrap(); // guaranteed for Facts and Both
    // Decide from facts.view(...), facts.fast, facts.required(), step.status, etc.
    step.recheck()?;
    Ok(step.guard) // immediate action only, submit without an intervening wait
}).map_err(unavailable)??
```

- **032-173:** For live drivers pass a one-shot provider, not an already
  sampled `Presence`. Fresh first obtains 111's cut, then calls the provider
  outside SQL, before external probes. The provider rechecks the same pins.
  Its result pairs presence with any context the decision needs back (e.g.
  Fast's mutable driver borrow and start stamp). Map the outer I/O error
  as before and propagate the inner refusal unchanged. Preserve `at`, `end`
  and the post-projection checks. No fallback on a lost pin or unready view.
  `observe` with an explicit value remains for history and fixed fixtures.
- Use 111 `hook_read::Owner::bind` on the retained handle/settings. Supply
  the actual worktree `context::Presence`, `endpoint` (request route), epoch
  ms `at` for this observation, not entry time, and the trusted display command
  (never executed). Service owns those facts and rechecks them. No consumer:
  use lifecycle, not this adapter. For recognized test denial use 111's
  `Cut::command` and its own guards, not an inference from this status.
- `Mode::Fresh(&owner)` takes one fresh cut. A failed refresh, torn observation,
  missing proof, expired deadline or oversized projection is an error. **Do not
  retry it as inspection or history.** One exception (032-545): when
  `Owner::answers` got no reply 1.2 s before the deadline of a tool or prompt
  hook, or of one before an edit (1.5 s while a run settles), that hook reads
  `Mode::Unanswered(env)`. It tells recorded failures, labelled as not
  confirmed. A pass may be older than the last edit: the hook tells it only
  with its own proof (032-607, below). A reply that refuses (`WouldBlock`)
  there is no answer either (032-669): beside a run with an edit that is not
  published the engine says at once that it cannot say, and the hook then said
  nothing. Any other refusal after the projection refuses the hook, and Stop
  never comes here: it waits. An engine that is not ready is not asked: while
  it lists the answer comes at the end, and the wait was lost. One exception:
  while a finished run settles (`Observation::stands`) the last publication
  still answers. Without that question a hook told the old failure of a file
  that this run had fixed (`settling.rs`, `growth.rs`).
  A hook that has only a file without tests to name does not ask such an
  engine. That stays owed to the edit, and the next hook asks again (032-716,
  `short::owe`).
  032-549, 032-691: a tool or prompt hook without an edit takes the
  publication uncompared for its first read, and only the guard's comparison
  after that read proves it. If that one finds a change, or has not ended when
  a comparison before the read would have given up, the hook reads
  `Mode::Unanswered` once (`Owner::unproven`). After a slow read it may take at
  least as long as that read did. If the read left no time for
  another one, the comparison has all but the last 0.6 s of the hook, as that of
  any other hook. If it has not ended then, the hook drops that read whole and
  makes one in `Mode::Unanswered` (032-702, `ordinary::reads`), and the next
  such hook reads so at once. If the store contradicts that first read, the
  next one compares before it, as any hook did. A hook after an edit always
  does: that makes the engine take in the edit. So does one whose last
  comparison took over 0.8 s, or that knows of none. No watch replaces that
  comparison: it does not hear every input. A comparison that a hook's end
  cut off after a quick one, or before any ended, is no slow one but a wait
  for a busy git: it does not count (032-699, `mailbox::counted`).
  `Mode::Pending(&owner)` accepts only
  `Plan::Facts`; it pairs pending lanes with historical test and status reads.
  `Mode::History(env)` explicitly uses history without engine evidence. Pass
  `owner.environment()` or stay inside 114 `before_engine` with its trusted
  environment. Neither of these modes proves a current failure, required
  completion or full checkpoint.
  For deliberate historical idle selection only, see [129](../delivery/HISTORY_WAKE.md).
- For an authorized historical **Stop decision only**, choose
  `Mode::RecordedStop(env)` with `Plan::Facts` or `Plan::Both(News { event:
  Event::Stop, .. })`. No engine proof. Use the same trusted environment and
  outer presence/authority checks as above. Never downgrade a failed Fresh
  or promote a Pending read. See [143](../stop_facts/NOTES.md) for what
  `facts.recorded` proves and what the reporting layer must distinguish.
  Neither the status nor delivery projection gains fresh claims.
- `Plan::Facts` gives bare Stop/idle facts, **no delivery draft, report or
  receipt**. It still probes decision sides. `Plan::News(News { event, edited,
  at_revision, handed })` gives only `step.delta` plus common status and guard.
  `Plan::Both(news)` gives both for the same decision. Use 110's event,
  Pi handed generation and revision rules. Reserve before preparing news.
  No reservation from this adapter. `step.policy` is `Some(&stop_facts::Policy)`
  with facts. `step.guard.external()` borrows the original 105 acquisition
  including loaded policy. `step.untold` holds the exact ordered check IDs
  selected by `facts.untold_indices()` before the read moves into delivery.
  Facts borrow the original status before report planning. `step.status` and
  `delta.status` share the final snapshot. Only the displayed dependency hint
  is narrowed to planned failures. Neither delivery alternative reopens SQL.
  The driver sets `facts.fast.news` only when it actually admits news.
- For a registration or fallback outside this callback, build
  `let p = hook_read::Presentation::new(env)?;` **outside SQL**. Use
  `p.display(&prepare.command)` and `&p.roots`. These use worktree `TZ`
  and the actual private temp, not process settings. The existing
  [zone limits](../../../squeal-zone/NOTES.md) apply. The private adapter
  refuses traversal and absolute TZ file paths outside host zoneinfo rather
  than letting a setting read arbitrary files. No parity claim for those
  paths. A missing TZ uses the system zone. No new external dependency.

## Evidence and effects

105's external probes, policy resolution and optional existing-edit probe
precede the main decision transaction. They can take separate short input
snapshots. The original `External`, 102 read, status, evidence, adjusted
`code_seen_up_to` (including gaps) and draft belong to **one** decision
snapshot. 110 can project alternative headers there for side-only news.
No second test acquisition for delivery. After SQL release, 115 probes Stop
sides and 110 finishes the draft. Inspect `delta.missing` and side errors;
missing is not silence or a pass. No cross-store atomicity.

1. In the callback, require `step.recheck()?` before an effect or offer. It
   compares independent Stop decision sides, edited path existence, policy,
   original owner evidence (or pending inspection) and durable guards. A
   changed or failed probe discards the attempt. It does not prepare delivery
   again. Recheck outer authority and external presence separately. Never
   carry a step over a wait. Deadlines are cooperative, not syscall interrupts.
2. For `immediate`, `immediate_reserved` or standalone `silent`, transfer
   `let guard = step.guard;` then `move |tx| guard.revalidate(tx)` alongside
   any action-specific conditions. False or error refuses. This checks the
   main pin, deadline, test evidence, adjusted bound, 111's durable marks
   when fresh and 115's Stop marks with facts. It cannot verify filesystem,
   presence, independent stores, pending owner progress or the receipt turn
   inside SQL. Keep 103's turn, generation and bundle comparisons. The final
   filesystem-to-submission race remains. Confirmation uses the installed
   111/101 implementation, not a second refresh (032-125 owns reconciliation).
3. For a held report transfer **only** the exact prepared bundle to 103.
   Never replan, run the current-state guard, or recheck today's results at
   the vote. The held prior marks and independent side CAS protect later
   changes. A newer recovery must remain owed. Follow 110 for suppression,
   missing sides, forget-rest and wire/host limits.

`tests/hook_read*` uses real scratch, paired Node hosts and seeded evidence.
The 101, 102, 105, 110, 111 and 115 bounds still apply. No live stores,
production side writers, service routing, callback acceptance or launch proof.

## A message that names test files (032-584)

The proof covers what the message says. `Plan::Told(news)` is `Plan::News` for
a caller that ends with `step.settle()?`, not `step.recheck()?`. It has no
`step.delta`: `settle` reads the sides, looks at the disk, finishes the message
and returns it with the guard. Only the tool and prompt news use it.

- **Tests are news:** the look is the same whole comparison with the disk, but
  only the files of the message have to match: same key, still current, same
  result of each check, no new input found by another worktree. The policy,
  the revision and the engine have to match too, so any edit refuses. Then one
  last snapshot is asked for just those files and checks. Nothing is read after
  it. Other results, keys and listings, a walk that is written again under
  its key, another run that has the same results: none of these refuses.
- **A file that moved** is left out, and the same read is planned again
  without it (`delivery/told.rs`). Nothing marks it as told, so the next hook
  has its news. When no file is left the read is refused as before. A file
  whose old result waits for a new key (032-525) is left out from the start.
- **What is said of other files** needs the proof of all of them, in that same
  snapshot: how many are current, queued, late or done, a commit, a group, the
  tests that load a line of code or that no test does. `Delivery::tells_others`
  names them. The look compares the whole publication anyway; the store is asked
  for the whole read only when such a claim is there. If anything moved, the
  news goes out at once without all of that (`Report::alone`): no slot of it is
  marked, so it stays owed for a later hook.
- **Beside a busy engine** (`Mode::Unanswered`) the read has no evidence, and
  tells the failures. A saved pass can be older than the last edit, so
  `own_proof.rs` compares it with the disk (032-607). The transaction that
  stores an edit withdraws the keys of its test files, and the one that writes
  new keys writes the rows of all their inputs. So a pass that counts at the
  file's key holds while each path of its list (`test_files.closure_paths`, and
  the environment's `environment_walks.files`) is on the disk as in
  `file_hashes`: the same times, size and inode, or absent without a row. The
  list also names the folders that a glob or the test itself lists (`dir/`).
  One that changed after the engine's look cannot be judged. Neither can a list
  that is not of this key, or a path that the store lacks.
- After that look the store must still have the passes at that key and
  revision, so an edit that the engine stores meanwhile withholds them. What
  is proven is told at once. A pass that the hook does not prove stays news.
- **The hook of an edit tries this proof first** when passes are the only news
  (032-640), for the engine would take the edit in before it answers. It is all
  or nothing: a failure, a pass without proof or more files than 0.1 s allows
  leave the whole message to the engine. It looks at the disk a second time when
  the message is ready. The message does not speak of the edit, so what a later
  hook has to say of that (no test reads it) stays owed.
- **Beside a first part** (032-560) a tool hook asks the engine about the files
  of its message, once and before its own proof (`named.rs`, 032-715). A yes for
  every one, with the key and the results of the read, and a last snapshot that
  still has them make it a confirmed message: no "workspace not confirmed", no
  "stale". Everything else is the message as it was without the question. A
  question that got no answer in time (all but the last 0.6 s of the hook) is
  not repeated by this agent for 30 s, and an engine whose comparison takes over
  0.8 s is not asked. The answer also has the number of tests that edits reach
  and that are not listed since (`StatusView::reached`, 032-1076). The message
  says it, a pass above all: it names one test of maybe thousands. The engine
  has that set in memory. Without an answer the number is not said, and after a
  start, before any whole listing, nobody knows it.
- **The same question goes to an engine that has listed all** (032-926). Its
  comparison covers the whole tree and starts after the read, so a yes proves
  as much as beside a first part. It is asked in three cases:
  - News after an earlier edit that is still open (`short::recorded`). The
    ordinary read compares before and after it then, which often took longer
    than the hook has. The hook reads what is recorded and asks once.
  - The hook before got no answer in time, so this one waits for none before it
    reads.
  - Passes after a call that may have edited. The hook cannot tell a shell
    command from an edit, and Codex names every call the same. The question
    comes after the hook's own proof: beside an edit the engine finds that edit
    and withdraws the keys that the proof compares. It waits for twice the last
    comparison and 0.1 s, at most 0.6 s. After a no the pass is told as recorded.
- Such a message is always alone: no look proves the other files, so it says
  nothing of them.
- The hook does not see what the list does not name: a new file that an import
  would now find first, an install, another Node or environment. The stable
  release tells such a fix too. Nor does it see a second write of a file in the
  same tick of the file system's clock (4 ms on Linux) with the same size, when
  the engine read the file in between. A later withdrawal is told like any
  change.
- **Silence, a commit, a side line alone, a start and a Stop** keep the proof
  of the whole worktree.
- **A silent hook whose evidence moved** is not read again. `settle` returns a
  guard that refuses, so the settlement marks nothing and the hook ends silent
  (032-551). What came in between is news of the next hook or of the Stop.

## Slow result handoff (032-173)

`tests/service/slow/movement.rs::pending_result_published_before_fresh_keeps_the_same_poll`
stalls Main until the required JS result is pending. Slow inspects an unready
owner. Release the writer and wait for ready publication just before Fresh.
With eager sampling the poll returned `Unavailable` even after that publication
(26/22). With deferred sampling the same poll takes one hold and offers the
failure. Both Node orders pass. This requires 168's publication before reply.

**Separate cut still open:** matching CLI, `--test hook_process -- endings::slow::
--ignored --test-threads=1` passed 4/4 on 22/26. On 26/22 rejected output saw
zero holds, poisoning the following required case. In separate processes both
overlaps saw zero holds. Temporary stage-only tracing of `required_group` saw
stamped Inspect `ready=false`, `required=false`, then `owner.fresh` returned
`WouldBlock` **before** presence sampling. Traced rejected output instead got
Fresh, sampled scanned, decided and took the hold. These are not frequency data.

To isolate that earlier refusal, keep the same test's writer stalled through
`c.send(Action::Poll(token))` instead of releasing at `BEFORE_FRESH`. Release
immediately after the call. A temporary 26/22 probe got `Busy`, still idle,
zero holds. `registration/drive.rs` converts Fresh during running to Confirm,
including during result acknowledgement. `finish_refresh` refuses confirmation
if still unready. The probe demonstrates this cut, not the precise writer timing
of the process run. No retry, history fallback or change to owner policy here.

## First Stop on a missing main (032-203)

Private scratch seam, not a second decision after registration. Use only under
204's original absence, owner and submission fences. Keep the same `key`,
harness, command, process, epoch `at` and absolute `end` through side planning,
open and rendering. `FirstRequest { key, harness, process, command, at, end }`:

1. `fresh(&owner, sample)` takes Fresh **before** `sample: FnOnce() ->
   io::Result<Presence>`. Use the original registration. Alternatively, only
   when already authorized for history, `recorded_stop(&scratch, env, &history,
   ensured)` uses `History::after` without an edit. Pair History with the same
   scratch, literal root, time and owner. No Pending or fallback after error.
2. Both return `io::Result<FirstPlan>`. Use `external()` and `policy()` for
   preparation. After 202's side comparison, `plan.recheck(now, sample)`
   consumes the plan. Only live calls the provider again, after disk, policy
   and engine comparison. Require the same start. The caller still checks
   server and admission. Submit the owned `FirstStop` immediately.
3. `FirstStop: lifecycle::Seed<Data = FirstSeed>`. In **one Main job**,
   `read` guards history and reads the original External before open. Open
   at Stop. `save` binds its `capture_at_stop` to this plan, pin, harness
   and time. No ordinary debt. In 204's callback with `s: &FirstStop`:

   ```rust
   s.decide(tx, opened, data, |mut d| {
       d.facts.attach_sides(&evidence)?; // 202, no probes here
       // Decide once and admit the complete reply with these lines.
       // Return rusqlite::Result<T>; error rolls back the open.
   })
   ```

   `FirstDecision` provides `facts`, `policy`, `status`, `external`, `display`,
   `registration` and `confirmed`. Receipt enrollment starts at turn zero.
   Fresh compares the uncommitted generation against the same evidence
   as `Cut::project`, plus the pre-open closure and ledger mark. **Only**
   `registration.confirm(tx, pin, &input)` inside that projection can give
   `Some(confirmed)`. `None` permits the original recorded wording only
   (e.g. live phase override), not another seed. Use `registration.at()` for
   its clock and `registration.recorded()` for original origins. Explicit
   RecordedStop has no endpoint or live claims, even on a witnessed match.

No SQL around side reads, Git, environment acquisition or presence checks.
No external waits inside `decide`. Supply any tree evidence independently
and check the actual resumed view. The final disk-to-submit race remains.
No side CAS, lifecycle publication, Fast envelope, binding or output here.
Only publish the returned value after guarded registration succeeds.

## A hook with nothing to tell (032-577)

Most tool hooks say nothing. `Request::quiet` answers those from the stores
alone: no wait for the engine, no look at the disk, no count of every result.
It runs before the ordinary read, and any doubt or error goes on to that read.

- *Tests.* `test_news/concerned.rs` lists the files that can have news: a
  result that is not a pass and is not told as it is, a told result that
  changed or is gone. The planner then
  decides over these files only. Every check elsewhere is told as recorded, and
  the planner says and marks nothing of such a check. Without a mark there is
  no such list, so the ordinary read decides.
- *All else.* `context/quiet.rs` stands for each other source of a message:
  the daemon's state, holds, the commit, the consumer's own edits, code that no
  test reads. `delivery::sides` is the ordinary read of lint and code.
- *What it claims.* Of the tests only what counts as told without a message:
  first passes, which the mark alone tells (032-623), a first skip or UNKNOWN,
  and the end of a told check that did not fail (032-625). One that no hook had
  marked left the hook to the ordinary read. There a slow comparison with the
  disk was cut, nothing was marked, and each next hook lost the same time again.
  The mark needs no such comparison: it says that this consumer was told of a
  recorded result, not that the result is of today's files. A failure of newer
  content is news after it, as after any told pass. `Bundle::marks` holds it.
  No hook reads the first passes: a worktree that takes over 47,000 results makes
  as many, and a hook that read them was cut before it could mark them
  (032-685). The store says whether there are some, and the guard holds their
  births, up to the newest that the hook saw. The writer sets the mark where each
  of them is still a pass, or has its own row or gets it now, and where the rows
  of the files that the hook read are the same. Else it stores the rest, and the
  next hook looks again. A result that is born meanwhile is above the mark. A
  pass whose witness does not match is told in the same way. Only a read of its
  file can see that, and a failure after it is news in any case.
- *What stays a doubt.* Every entry of the plan, also a pass after a told failure
  and a told failure whose check is gone.
- *A test that became UNKNOWN* is news as well, but only the proof of the engine
  and the disk may tell it (032-625). Beside a slow comparison every hook asked
  for that proof, was cut after 0.6 s and told nothing. Now, where that is all
  the news, one hook takes the publication as it is, reads, and compares once
  with all its time: until 0.3 s before its deadline, which is 1.5 s of the 1.8 s.
  The rest is for the message and its vote. If that ends in time the UNKNOWN is
  told, once. If not, the hook says nothing and ends as a quiet one, and
  `Handle::pause` keeps the next hooks of this agent in this worktree from
  asking for 30 s. The UNKNOWN stays news. No pause where the refusal cost under
  0.2 s: an engine that lists again after the crash is asked for 50 ms by each
  hook, so the first hook that can have the proof tells it.
  Any other news in that time leaves the quiet path as ever: a failure or a fix
  does not wait for the pause. When the check passes again before it was told,
  nothing is said.
- *Other news beside a slow comparison* (032-625). Where the last one took over
  0.8 s, a hook that asks the engine is cut after 0.6 s and then tells what is
  recorded. So an agent asks in vain once, and for 30 s its next hooks read the
  record first (`Compare::Never`). They tell exactly what they would have told
  after the wait: a failure with "workspace not confirmed.", a pass only with
  `own_proof`. If that read has nothing to tell or holds a pass back, the hook
  asks as before, so nothing is told later than without the pause. The hook of
  an edit always asks, since the engine takes the edit in before it answers.
- *The report of a commit.* Only an engine that answers tells it, and nothing
  else here needs one. While the engine lists or its thread was busy, each hook
  waited, read everything, could not say it and marked nothing, and the next one
  did the same: 12 hooks of 0.5 to 1.3 s in a row on a used store. So
  `Quiet::commit` asks the engine first, no longer than its last comparisons
  took twice (`boundary/short.rs`). Without an answer the hook ends as any other
  quiet one, and the report stays owed. With one the ordinary read tells it, or
  marks it where no message names commits (032-690).
- *When it is stored.* A hook that has only its contact to store answers at once
  (032-624). An edit, or another process, holds the store's writer for up to
  some seconds, and each quiet hook waited for that. Three places read the time
  of the contact: the expiry of a session (12 h, or 10 min when its waiter lock is
  free), the same rule in the writer, and the trigger of a slow lint (12 h). A
  late contact is seconds old there. One that is lost, by the end of the daemon
  or a full queue, leaves the time of the hook before it. The write compares the
  consumer and its slots as any other, so it brings no ended session back.
- *What it still waits for.* Its part in what a later call reads or compares: that
  a turn begins (else the waiter of the ended turn would speak beside the working
  agent), that a child is not leaving, a mark of tests, code or lint. The vote of
  the next message compares the marks. One that lands between its read and its
  vote would refuse that vote, and the same failure would be told again.
- *An edit that the engine has not read.* The hook of that edit cannot know it.
  "Squeal saw your edit" comes with a later hook in any case. That no test reads
  a file is said only by a hook after an edit, so `Handle::edit` keeps the
  revision before the edit, and the hooks after it count as edited until a later
  revision is listed. In memory only: a restart forgets it.
- *An engine that lists an edit now.* The recorded results stand meanwhile, so
  the hook does not wait. The answer still counts as one before the listing:
  what depends on the edit is left to a later hook.
- *Files that the watch missed.* The engine compares every file with the disk at
  the latest 30 s after its last comparison ended. No hook has to.

`tests/hook_read/quiet.rs` and `test_news/parity/images/concerned.rs` compare
it with the ordinary read over random stores, and so the question before an edit.
A new source of a message needs its part here and in the first of them.

## An edit with no regression to tell (032-634)

The hook before an edit tells one thing, a test that passed and now fails, and
denies the edit with it. `Request::no_regression` asks the store for that alone,
with the plan of `Event::Peek` over the files of `concerned.rs`. A fix, a first
failure or UNKNOWN that is not told is no doubt here: it stays news for the hook
after the tool. The hook then asks nothing of the engine. It does not wait for a
listing, and it compares no file with the disk.

- *What it writes*, as the ordinary read in its silence: contact, the resumed
  turn of an idle session, the end of a leaving child. The registration that is
  still owed is guarded, and one that is owed leaves the hook to the ordinary
  read. It marks no result as told, also no first pass (032-623): the hook after
  the tool does. The contact alone does not wait for the store (032-624).
- *A failure that lands after the question* is told by the next hook, before an
  edit or after a tool.
- *Without an engine* the ordinary read of the history decides, as before.

## A hook with news reads its files alone (032-577)

The plan of a tool hook speaks and marks only of files that
`concerned.rs` lists. `test_news::cache::told` then reads these files and not
the whole worktree. Its `Read` is a part (`Read::whole` is false). Its guard
replays the rows of these files and, of every other check, the outcome, the
validity and the pending phase: a message counts them. `Epoch.told` holds the
evidence that admitted it, since no whole projection does. A start, a Stop, an
answer to a status and every consumer without a mark read the whole worktree.

## More news than a hook has time for (032-662)

To read, prove and mark a file costs a hook time, so beside some thousand
failures it said nothing in its 1.8 s, and neither did any hook after it.
`concerned::part` gives a hook the first files with news, up to 250 files or
1,500 checks: failures before fixes, then by project and path. The rest (`Rest`) is counted from the store in
one sentence, and what it counts is told, as are the failures of a read file
that have no room in a message. So the next hooks are silent instead of naming
250 files each, and `status` has the names. A fix of a counted check, or
another failure of it, is news. An entry of the rest holds the outcome and the
fingerprint that were counted: a result that lands meanwhile differs from it.

- *Two sources.* The rest is recorded, not proven: the sentence says "recorded
  changes". Without an engine answer it counts failures only, since a later
  hook proves a fix.
- *Other news.* A told failure whose test is gone or unknown now is neither read
  nor counted. It stays untold, so a hook after this one names it.
- *Still failing.* A message of recovered tests ends with the failures that are
  left. `Rest::failing` counts those of the files that were not read.
- *The mark stays.* A message of a part never moves the mark of the told
  passes.
- A start, a Stop and the hook before an edit read the whole worktree.

## Many known failures (032-668)

A told failure is no news. A message reads its file only for the names of what
still fails, and it prints those only where they are fewer lines than what
recovered. Each costs a hook up to six questions to the store, 0.1 ms. So
`cache::told` reads the files with news alone where more than 250 files or
1,500 failures are known, and `concerned::unread` counts the others.
`news::Unread` weighs them as the lines that their names would take: beside more
files than recovered the message is the same as with all of them read. With
fewer files it counts them in the sentence of a part. `asks.rs` compiles each
question once for a read, at every size.

## The results for the next Stop (032-577)

A Stop reads every result and counts them for its status. The commits of an
edit and of a result end what is kept of that, and no quiet hook builds it
again. So a quiet hook that finds one of them gone starts `cache::decode_beside`
after its own answer. There is at most one for a worktree, and none without a
hook. It holds no lock of a hook or the engine. A Stop that comes meanwhile
waits for it, since a second decode would end later. It waits no longer than a
hook lives: then it is cut as any slow Stop, and the next hook tells its news.
A commit of the same files makes the decode worthless, and one that fails has no
result: the Stop then stops waiting and reads for itself.
