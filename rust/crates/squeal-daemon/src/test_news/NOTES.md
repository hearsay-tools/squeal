# Main test snapshot (032-102)

Private scratch seam. D reads and maps, H plans and renders. No connection,
receipt, side-store read or writes here. No consumer means no plan.

## Assembly

1. Pin the consumer, turn, server and engine. Outside SQL get 101's complete
   nonquiet `Evidence` through `owner.fresh(deadline)`. The reader borrows
   it directly, including the peer growth stamp and all files. Keep the
   known run's producer, revision and historical key distinct from the
   current worktree, revision and verified key. `hook_status` is not that
   proof. `None` is explicit history, never a fallback for a torn attempt.
2. In the **same short Main transaction** as the other main-store decision
   reads (e.g. `writer::snapshot`), return
   `test_news::read(tx, &pin, at_ms, Some(i.evidence))?`. It checks the inventory
   stamp in that transaction. An error is not an empty set. Do not retry with
   fewer files or keep a partial patch. Release SQL before external work.
3. Plan exactly once. Use explicit temporary roots, not paths from the client.

   ```rust
   let snap = read.snapshot(&roots);
   let plan = news::plan(&snap, None); // or Some(&keep) for peek / idle
   let installed = plan.dependencies_installed(read.installed);
   // Consume borrowed entries, build context and render while read is alive.
   let patch = plan.patch;
   let test_news::Prepared { view, updates, advance, guard } = read.prepare(patch)?;
   ```

4. Recheck engine evidence (`guard.recheck(&owner)`) and outer pins
   after projection. Discard changed attempts. For **immediate** writes only,
   call `guard.revalidate(tx)?` before any change in the writer transaction
   (`read.guard().clone()` if no patch). False or error refuses the write.
   The digest covers the durable decision read including growth, keys,
   witnesses and markers. Sibling changes in shared JSON can also invalidate
   it. This is not a turn, process lifetime or side-store guard.
5. For 103 set `bundle.tests = Some(Tests { view, updates, advance })`.
   `advance` is the prepared epoch ms, **not** the mark. On `Some(at)` call
   `view.commit_complete(tx, &updates, &patches, at)?`, otherwise
   `view.commit(tx, &updates, &patches)?`. The mark tells first
   passes, so `updates` names none, and the read may have left them out
   (`Snapshot::passes`, 032-685). It goes up to the captured high mark.
   **Never** rerun the state guard or replan at a held vote. Compare only the
   prior consumer evidence and required outer fences. A newer result must
   remain owed. Drop rejected, expired or unvoted patches.

## Evidence and bounds

- Exact D5 scratch schema with armed birth triggers. Ordered identities come
  from the union of known and explicitly told checks. A missing check, birth
  or ambiguous TEXT identity/fingerprint refuses the read. Display summaries and location paths can use the original JS units
  restored by `results::load`. This reads all admitted files, not a selection.
- A recorded witness that does not match its rows marks that file's states
  `unproved` (032-545). The stable release leaves one behind when it records a
  newer result. An unproved state is neither news nor an answer to earlier
  news: what was told stays told until a run writes a new witness. A file with
  no witness at all is the same, also without an engine. Its recorded failure
  does not hold a Stop and is told when a run confirms it.
- 32,768 inventory members, 262,144 current rows and as many stored view entries,
  1,048,576 charged rows and 128 MiB cumulative charged text including repeated
  lookups and key copies (`sql_budget.rs`, shared by every reader of a whole
  worktree; about five times the largest one measured, 032-545). Over a limit
  every hook of the worktree is refused. These are admission limits, not a bound on SQLite's
  own work or an exchange cap. The newest 50 results per failing check are
  the attribution window, not a limit on the check set. Use a separate
  bounded reservation and deadline in the caller.
- A current file or test requires a settled, keyed, complete match to the
  verified local result witness. A global setup (032-1177) is not a file
  result: only the worktree's own observation at the snapshot revision can
  prove it current. Never count that as a keyed match. Inherited/imported evidence
  without that witness can supply history, not currentness. A set of passes
  that this worktree took over has one, at its own key, as a run here has
  (032-1087): before that, one such file made a session start count none of all
  files as current, and a Stop fail. A set with a failure needs a run here. The shared
  `results` row can change independently. TS records `failure-keys` for stack
  lookup. The private Rust result writer records `dev.results` instead, so
  use its verified key and require the exact producer and run for the frame.
  A peer overwriting the same key cannot supply the local passed retry.
- `tests/test_news.rs` and `tests/test_news/` cover direct scratch decisions,
  including real results and two consumers, seeded registration, baseline,
  inherited frame and retry metadata, mark compression, torn proof, overflow
  and delayed votes. They do not prove the live service, receipt manager,
  producer coverage for seeded data, launcher performance or TS text parity.

## Unchanged Main snapshots (pre-Wave 11 WS3)

- Main keeps a query-only observer for its writer lifetime. Compare `PRAGMA
  main.data_version` only on that connection, sampling before a read-only
  `writer::snapshot` or `Job::guarded` transaction and again **after**
  schema validation pins it.
  An external commit, a changing Main writer commit, rollback, ambiguous
  completion or idle shrink retires the epoch. An old reader cannot publish
  into a newer epoch. A different connection forces SQL. The writer holds the
  observer over COMMIT and the new epoch, so no sample falls between the two.
  A commit between the sample and the snapshot opens another, at most twice.
- Inside a writer transaction only the explicit pre-mutation proof can reuse
  the epoch. SQLite `query_only` blocks writes. The authorizer also refuses
  to turn it off, change the transaction or prepare mutations. Both the
  restriction and pin end before `apply`. Even the first statement there
  must use SQL: `RETURNING` can expose a write before `total_changes` moves.
- Retain at most one successfully budgeted projection, keyed by consumer pin
  and exact engine evidence (or history). Obtain the consumer view again at
  the new time. Only a matching epoch can replace the test guard digest and
  durable inventory comparison. Context shares the unmodified SQL tallies
  and keys, and can reuse a successful current-set comparison for the same
  evidence. It still applies phases, policy, host facts and slots anew.
- A hook with nothing to tell writes that its session was there. That write
  would end the projection of each hook before the next one can use it. So an
  epoch hands its projection to the next one over `Effect::Settlement`, the
  effect of writes to consumer rows alone, and over nothing else (032-577). It
  serves the same pin and the same engine evidence, after the rows of
  `rows::prior` were read again and give the same digest: what this consumer
  was told, its mark and its registration. The read then belongs to the new
  epoch, so its guard compares like that of a new read. All of 47,000 checks
  is about 0.24 s of a hook, this comparison about 0.02 s. Only one projection
  is held: two agents that take turns in one daemon still build each time.
- Four rows of `rows::prior` hold a slot for each consumer of the worktree:
  the generation, the registration, the registered keys and the view mark. The
  digest takes the slot of its own pin, the keys by value (032-895). With the
  whole rows, any session that started or ended ended the read of all others,
  and a Stop beside it let its session go. A row that does not decode counts
  whole.
- `images.rs` keeps the decoded rows of a worktree over later commits. See
  "Kept images".
- No disk or engine check, side check, deadline, immediate action or held vote
  is cached. An edited Tool news step can confirm the launch of one Edit
  flight from its queued files only when the draft does not clear the last
  told hold. That line reports queued and running separately and requires an
  exact phase match. Both cuts must bind the same ledger nonce, keys,
  withdrawal count, policy, growth, results and inventory.

## Kept images (032-571)

A run commits about twice a second. One whole read of 46,000 checks takes
longer. So the rows a hook decoded stay, one image for each worktree, and the
next hook reads only the files that a commit touched since.

**Invariant.** An image equals what a whole read of its own snapshot decodes,
at commit M of the epoch chain. A reader pinned at commit N >= M takes the
image, reads each file touched after M again from its own snapshot, and gives
the rows the last inventory revision in M+1..N. The result equals a whole read
at N: same rows, same order, same guard digest. The list of touched files may
have too many entries, never too few. A file that a commit after N touched is
only read once more. So a missed touch is the one danger. Each case:

- *A write of this daemon.* The job declares its `Effect`. `Files` lists its
  files, `Worktree` and `Verified` end the images they concern, `Unknown` ends
  all. The default is `Unknown`. `Shared` is one of these with what the job took
  from other worktrees: their files are touched, or their images end. The touch is noted under the observer's lock
  together with the new epoch, so no reader has the commit without the touch.
- *A first part of a listing* (032-560) names the files that it lists, also those
  that only got its revision, and leaves every other row alone. After a
  withdrawal of all it looks at every file and names none: `Verified`. Before,
  it always said `Verified`. In a project whose listing takes long enough for a
  first part, each save then ended the image and the decode that ran, so each
  save read all checks again (032-1235). So a file's revision is the newer one of
  its own row and of the last whole list. That is safe because each revision is
  the one before plus one, and the end of a worktree ends its image.
- *A write of another process* moves `data_version`. The next sample starts a
  new chain with no image. A reader samples before and after it opens its
  snapshot, so it never pairs a snapshot with an epoch of another commit.
- *A rollback, a failed COMMIT, an unclear completion, an idle shrink* start a
  new chain. Nothing is decided about what they did.
  The idle shrink comes 30 s after the last commit, not 1 s, while there is an
  image or a decode that will be one.
- *A read that a commit overtakes* is kept for its own commit M. Touches are
  noted also while no image exists, so those after M are all there. It is not
  kept if its worktree was ended after M or a newer image exists. A reader
  older than the image does not use it.
- *A restart* has no image. Nothing is on disk.
- *A wrong image after all.* The projection compares each key with the engine's
  evidence. The first refusal can be a race. After the second in a row the
  image goes and the next hook reads all.

**The worktrees that the writer trusts (032-1031).** `Epoch::verified` names
those whose states are all what a look at every file would make of them. There a
save classifies only the files that it moved. A run that reads something new
grows the list that all worktrees share, and `shared::publish` then takes keys
from the others. They stay trusted: a row whose key was taken is NULL, and
`Inventory::membership` counts each such row as moved. The own keys of that save
name the new reads already, so a file they changed is in the same list. Only a
growth that this worktree had not yet applied makes its save look at every file
(`journal/batch.rs`, `known`). `tests/journal/growth.rs` compares both ways after
each save of two worktrees in random order.

An edit withdraws its own readers alone only in a worktree so trusted; without
the trust it withdraws every file. So the trust outlives each write that rests
on no key or state: `NoObservations` ends every read and keeps it (032-1219).
Before, each prompt or Stop in one worktree made the next edit in all others
broad. `writer/transaction/proof.rs` compares the store's own `states-marker.*`
rows around each job in test builds, and refuses a job that changed a worktree
which its `Effect` does not name.

In doubt a new `Effect` user declares `Unknown`. That costs one whole read, and
in each worktree the withdrawal of every file at the next edit.

The guard uses the same rows. `revalidate` replays the digest from the image
and the touched files. A guard found equal holds for that epoch, for the
results only: `unchanged` still means the epoch of the read, since the
inventory mark relies on it. The proof in the writer transaction is then a
comparison of epochs, unless another commit came between. Then it replays too:
one read of the touched files, not of all.
The stage after the guard still uses SQL only.

**Walks of failing files (032-571).** A failing check is told with the import
list of its file, which a peer may have listed. The digest holds that row, its
publisher and the publisher's key, except for the news of a tool hook
(`Guard::marked`). That guard also compares the engine's mark, which holds the
same rows for every file and passes a peer that lists the file under another
key (`hook_read/owner/NOTES.md`). A peer that lost its keys for 0.4 s would
else refuse each hook while one check fails. The text uses the list that was
read. A read without an engine has no mark and keeps the row in its digest. So
do a start and a Stop: a start compares its digest with that of its record.
The latest 50 results of a failing check, also those of peers, stay in all.

**Memory.** Images together hold at most 100,000 checks, two worktrees of
46,000. A larger worktree has its image alone. The oldest read goes first.
Before a whole read its checks are counted (`records::count`), and
`Images::room` lets go of what cannot stay beside its image, so a decode does
not come on top of all that may be kept. A decode in the background, ahead of
the next Stop, runs only where it takes no room from an image that a hook used
in the last 60 s (`Images::admit`, by the counted checks). When it ends,
another's Stop may have kept its image. Then the decode is thrown away
(`Images::keep_ahead`), and this worktree has no other ahead of its Stop for 60
s. Without these rules the tool calls of five agents that only read decoded all
checks each time, 0.5 s of work per call. A worktree without an image so pays at
its Stop: one whole read, and the image used least recently goes. A tool hook
that has nothing to tell counts as a use. Until 032-1245 the limit was the
262,144 checks that one worktree may have. Five agents at work in 46,000 checks
each then held 350 MB more than without images. The commit that ends a
turn lets go of its image, unless another session that used it is still in its
turn (`Images::turn_ended`, 032-706): with twelve worktrees whose agents wait
these were 68 MB, with three large ones 131. An agent that goes on after its
Stop decodes again. The end of a session does the same in its worktree. The stop of
a subagent leaves every image, and so does its record of each call. An image that no hook used for 60 s goes with the next commit
of any job, also of one that changed nothing. That is for a turn whose end nobody
tells.
With the last image goes all else that was read. The trust in the rows stays.
All go with the idle shrink too, 30 s after the last job. That alone is not
enough: the daemon's own small jobs can come more often. Before, the limit was
300 s, and only a commit that named files looked at it. More than 32,768 touched
files or 64 revisions end an image. One image of 46,000 checks takes 70 to 85
MB.

**What still costs a tool hook its news (032-571).** Measured beside another
worktree that edits each 0.7 s, 47,000 checks:

- The first hook after a result often finds this worktree's own engine busy. The
  next hook tells it. A publication during the read costs it only the news of
  the files that this publication moved (032-584).
- A hook with news reads the files of `concerned.rs` alone (032-577). The status
  that goes with the news counts every check once, then see "Kept counts".
- The reads for a message do not grow with the worktree: `parity/scale.rs` counts
  the steps of SQLite (032-871). The view of the agent answers for the checks of
  the read files alone (`Pin::view_of`), so the limit of 262,144 births is one of
  a whole read. A statement over failures names `known_states_non_pass` and
  `outcome!='pass'`: with `outcome='fail'` alone SQLite reads all states.
- A commit that checks a whole inventory ends the image of its own worktree.
  The next whole read is cold, 0.8 s. No tool hook does it: `decode_beside` does,
  for the Stop (`hook_read/NOTES.md`, 032-577).
- A hook that has news with less than 200 ms left says nothing, and the next
  hook tells it (032-569). A vote needs that time to reach the daemon.
- A vote that came in time counts, also when its write waits for the store
  after the hook's end. It waited up to 1.3 s.
- A hook that is killed between its output and its vote leaves the message
  untold, and the next hook tells it again. A failure after a pass is new also
  when that pass never counted as told (032-576). A fix is not: nothing tells
  that the check passes again when the printed failure has no vote.

`parity/images.rs` compares random commits and reads with whole reads.

**Kept counts (032-692).** The status that goes with news, and the counts of a
start, need the states of all checks of the worktree. Each saved result ended
that count, so a hook with news counted 47,000 checks for the one that moved.
`squeal_states::counted::Counts` holds the count of each test file. It stays in
the line of the image, as of its own commit N, and the same `touched` notes say
which files to count again for a later commit. The rules for its end are those
of an image: `Worktree`, `Verified`, `Unknown`, another process, a restart. More
than a quarter of the files touched is a whole count too, which is sooner then.
A read can end after a newer one, and the notes up to the older of image and
counts are dropped then. So what is older than those is not kept (`Line::since`).
`WorktreeStates` is built from the files by the same code after either read, in
the store's order, so nothing in it tells which one it was. A count is bounded
apart from the images by the same two limits, its rows in place of checks. In
test builds `Epoch::facts` compares every kept count with a whole one.

**The mark (032-871).** Triggers of the store give `states-marker.<worktree>` a
new random value with every write of a result or key of that worktree, whoever
writes: this daemon, another process, the stable release. `parity/mark.rs` holds
that over random writes. So where the mark stands, so do the rows. The guard of a
message about some files compares it in `rows::prior`. That covers what the
message counts of all other files. A test build compares those rows too, wherever
the mark stands (`cache::others`).

**A decode beside the hooks (032-577).** `Images::begin` notes the commit that a
thread decodes. `seed` waits for it where the reader's snapshot is not older.
`end` clears the note and wakes the reader, and so does a decode that failed.
