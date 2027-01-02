# 032-63: inventory in the disposable main store

## Journal boundary (67, 68)

1. Capture `Inventory::capture(&engine, at_ms)?` at `Write::Inventory` and
   `Delta::capture(&engine)?` at **both** `Inventory` and `Results`. Keep
   them with that incarnation and token. These are `io::Result`s. Missing
   inventory, unusable evidence or an unresolved id is not an empty view.
   No filesystem, host, engine or clock calls inside the transaction.
2. All store calls take `&rusqlite::Transaction` and return `rusqlite::Result`.
   For inventory, `let delisted = inventory.replace(tx)?;` installs all this
   root's keys and environment pointers. Give `Vec<squeal_store::repos::TestFileRef>`
   to 64 and reclassify **all** known states against the installed rows in the
   same transaction. Include 62's exact inputs. The current project runner
   is `environments.descriptor.runnerName` via `worktree_environment_hashes`,
   not historical run provenance. No result or revision is written here.
   The journal runs it as a chain of short jobs (032-546), because a large
   repository has 80 MB of lists: `prepare` stores lists and walks ahead, for
   about 100 ms of files each. `replace_tracked` is the one transaction that
   makes the inventory current. It checks again each row that the mirror (see
   below) does not prove, so it repairs what a peer pruned in between. `sweep` then prunes in jobs of its own. Lists of
   an early part have no real producer (`updated_by`), so no reader trusts
   them. A stop between parts leaves the last inventory current.
3. `let growth = delta.merge(tx)?;` once in that transaction, or in the
   result transaction beside 64. On **any** error roll back the whole batch.
   Retry unchanged only after proven rollback. The payload has no cached
   store state: each attempt unions with the latest rows. On ambiguity or
   failed ack, fence and restore. Drop payloads after settlement.
4. `let shared = inventory::load(tx)?;` in the same snapshot as the rest of
   recovery. Move `shared.observed` and `shared.globs` into `Seed` or feed
   both to 74 between writes. Keep `shared.stamp` only once applied. This is
   the full union, not the projects in the current inventory. A scalar
   `inventory::stamp(tx)?` checks the same `dev.inventory.growth` counter.

The counter starts at zero and advances once per growing merge, not per
family, inventory or SQL update. Overflow fails. **Compare `growth.before`
with the applied stamp.** Only after commit and successful ack, and only if
those matched, can the owner advance to `growth.after` for its own additions.
A peer may have committed between capture and merge, even when the merge
itself changed nothing. On mismatch reload the union and reconcile via 74.
Check again after seed, at refinement and before claiming fresh in a new
snapshot. If unable to catch up, report unavailable. The stamp assumes all
shared writers use this protocol. It is not a general SQLite change marker.

## Names below folders that are nowhere (`old_names.rs`, 032-1418)

Once per store (`dev.upgrade.032-1418`), before the daemon is ready: in each
`observed.<project>` the topmost folder that no worktree has takes the place of the
names below it, as a run writes it since 032-957. The marks of loaded files
(`observedModules`, `observedDirect`) stay subsets, so a name that one of them has
stays too. No key moves, and the growth number stays: no engine has read the record
yet. If the record would get less than an eighth shorter, it stays as it is.

## Random names of before (`made_up.rs`, 032-1220)

Until 032-1220 a run on another machine taught the random names of its own
temporary folders. One store held 460,000 of them in 775,000 names, and each
listing of each worktree read them. When a journal starts, and before its engine
does, each test file with more than 256 names that hold a version 4 UUID loses
them all, in one transaction. The file gets a mark, as in `keying/forget.rs`, and
all worktrees lose their keys of it. So each such file runs again once.

- No result of before can count: none is at a key with the mark. The mark differs
  for each store, so a result from another clone is not at such a key either.
- What a later run needs of the names, it learns again, also a fixed name that
  only looks random. A file with the mark is never cleaned again.
- A folder that is also in `dev.inventory.recursive` stays: a store that has it
  there and not in `observed` cannot be read.
- Stable reads the mark as one more folder that is not there.

## Evidence and limits

- Use 73's keyed `closure_paths` in order, not stability inputs. Resolve
  checked local path ids on the issuing ledger, one file at a time. Pending
  data owns encoded lists, descriptors, compressed imports and additions, not
  scans. No persistent JSON equality cache. Merge decodes only the
  entries that a run names, and copies the rest of the text (`splice.rs`,
  032-546: one project had 41 MB, decoded under the main lock); full load costs the size of the shared evidence. No new
  waits, queues, retry loops or size policy beyond engine and SQLite limits.
- TS `keys/runtime-files.ts` tracks unmade `createdByRun` inputs separately
  from the content key. `scheduler/runtime-moved.ts` rejects a run ending
  unmade. The Rust engine also bars a hit at inventory (`keying/index.rs`,
  `assembly/plan.rs`). Keep the file with a NULL key **already then**, like
  an unkeyed file in `scheduler/ledger.ts`, rather than expose the digest of
  a prior usable result. Do not change D3 bytes. Pending is NULL: inventory
  does not prove a queue or running phase. The live reader test checks both
  initial uncertainty and withdrawal of an earlier key. 64 must not trust it.
- `test_files` is shared, incomplete. Its producer is the last actual writer. Delisting leaves it
  intact. For `store/import-edges.ts`, preserve map order, raw DEFLATE of
  JSON triples and the walk hash over uncompressed JSON. Compressor output
  need not match zlib bytes to decode. First keyed walk wins. Bind the new
  list only with a view, imports and matching environment and graph on
  reuse. New walks use level 3 (032-1117). If compressed bytes differ, the
  one complete stream must inflate to exactly the same bytes, bounded by
  the new graph. Do not rewrite an old encoding or trust a hash alone.
  Prune superseded walks only when unheld. No pre-walk view, package proof
  or Vitest cache-only static paths are available. Clear obsolete bindings,
  never infer those proofs from a keyed list.
- Environment roots and imports default to empty arrays as in TS. Capture
  `ProjectKey::walk_files(ledger)` before ack for `environment_walks.files`.
  The order is independent of the D3 descriptor (always sorted unique).
  Verified with TS `WorktreeKeys.setEnvironments` and `recordImportGraph`
  on D5 SQLite: runner `["z","m","z"]` remains exactly that without startup.
  With startup `["\uE000","😀","m","a"]`, the stored sequence is `z`, `m`,
  `a`, `😀`, `U+E000`. `#withStartup` applies an insertion-order set to the
  runner list followed by UTF-16 sorted startup names only when nonempty.
  First write at a project and environment hash still wins.
- `observed.`, `observedDirect.`, `observedModules.`, `observedStartup.`
  and `globListings.` use TS `keys/shared-paths.ts` shapes and UTF-16 set
  order. Keep engine-learned paths conservatively, including rewrites as
  reads, without TS scratch pruning. `dev.inventory.recursive.` preserves
  which runtime directory reads to expand again. At inventory, `Delta::capture`
  also takes `inventory_expansions()` from keying. Merge the descendants
  into `observed.` as ordinary markers even when there is no run report.
  Removing a directory changes its listing hash, not its membership in
  this set. Only the original recursive requests expand again at restart.
  Module globs are already expanded and independent of runtime observation.
  Never prune on delist.
  Unlike permissive TS parsing, reject malformed stored evidence rather
  than restore a smaller set or overwrite an unreadable peer row.

## Reclassification after tests-first withdrawal (WS3)

- A ledger write changes the Main epoch. Never reuse the previous inventory,
  classifications or a guard across it. Re-read the canonical witness and
  every ordered, typed state cell. Recompute the run hash once per run. Only
  when all hash inputs match a prior successful verification can the writer
  replay its observed check ids and saved result key instead of parsing the
  witness and hashing the same rows again. Reclassify against today's keys.
- Keep one writer-thread batch (at most 2,048 images, 64 KiB of state cells
  per file and 8 MiB of payload total). A miss or oversized file uses the
  original verifier. Clear on rollback or idle shrink. This is only for
  inventory reclassification, never a shortcut through a reader's budget.
- A whole listing writes a key row only if its key or its demand changed, or if
  it waits for a key or a result. So a row that waits always has the revision of
  the last list itself, and an `UPDATE` that settles it may compare that one
  (`results::apply_with_looks`, `dormant::adopt_inventory`). While that rule left
  out the demand, a queue that a save listed again never ended. Of the rest only
  the revision would be new. One row,
  `dev.ledger.<worktree>.listed`, says it for all of them, and each reader takes
  the newer one of the two (`squeal_store::repos::KEY_REVISION`, 032-1233).
  Before, a save in a project of 2,450 test files wrote all their rows, three
  each with the markers of the triggers. `refined` cannot say it: a stable
  daemon also raises it after a listing that failed. A reader that does not know
  the row, stable or an older beta, finds an older revision. It may wait for a
  listing, which its own daemon does at the start. It never takes a file for
  listed that is not.
- Keep changed walk and validity writes even for identical paths. They are
  observable. A list and its binding that the
  mirror proves are in place keep the time of their own write (032-554). The existing conditional updates
  skip identical rows. `tests/scale` checks whole-table replay and damage.

## Why a partly published listing never looks complete (032-546)

Readers, this daemon and stable's alike, take a worktree's listing from its
key rows (`test_file_keys`), its environment pointers and its publication
stamps. An early part writes none of them. It writes only shared rows:

- **Walks** are found by the key and walk hash that a key row names. A row
  that no key names is not reachable, and equal hashes mean equal content.
- **Lists** (`test_files`) are trusted only when the producer in `updated_by`
  has a key row equal to the reader's key. An early part writes a producer
  of dashes, which is no worktree id and has no key row. If the row had a
  real producer before, a peer with that older key loses proof for this file
  until a later publication. It never gains any.

So stable that reads or writes the store between two parts sees the previous
listing, or none for a new worktree. A daemon that dies there leaves the same
state: unreachable rows, that a next publication reuses or a sweep prunes.
The last transaction does not rely on the parts. It checks or writes every
row that the mirror does not prove, and installs keys, pointers and states together or not at all. The
whole chain publishes one captured inventory. An edit in between waits in the
engine and is published next, as one that came during a single transaction.

## Lists of keys that stand (`kept.rs`, 032-1220)

A key that stands after news still has a longer list: each new name, though no
file has it. By the lists a question about a file finds its tests, so
`Write::Kept` gives the names of each file, and each copy takes them:

- `Kept::write` puts the list and the binding of its walk in the store as a
  whole inventory does (`Rows::last`), also for a file without a key.
- `registration/analysis/walks.rs` has the lists for the live questions. They
  count from the acknowledgement on, like those of an inventory.

A further copy of the lists has to do the same. The tests compare them with
those of a start.

## What a publication leaves out (`mirror.rs`, `rows.rs`, 032-554)

The writer thread remembers, for each file, the digest of the stored list, its
producer, the stored walk and whether they are bound. This memory counts only
while the writer connection's `data_version` and the stored `closure-writes`
value are, inside the transaction, as after the last job here. Any commit of
another process, a new connection, a failed or ambiguous write or a restart
loses it, and the next publication looks at every row.

- Two graphs are compared by their bytes, and only other bytes are unpacked. The
  first graph at a key wins and worktrees of one commit can have different ones,
  and stable's zlib packs an equal graph differently. So each publication unpacked
  the same pairs again. `walks.rs` keeps each answer by the two contents
  (032-1307). It is no proof of what the store has: that row is still read.
- A file with everything in place is left as it is. After a foreign commit,
  `prepare` still compares the full list and stored walk. It can recover the
  producer only for the matching binding (writer, times, key and walk hash),
  method and completeness, without a package or own proof. `last` checks
  the peer key again, even if it lost that key between parts. The closure
  marker alone says nothing about changes to the walks and bindings.
- Another publisher leaves a list with its writer and time only for the same
  list digest, exact stored walk (key, environment and hash) and binding state,
  while that producer still holds the key in this transaction (032-1118).
  Otherwise claim and bind it again, without building its text. Even a claim
  makes SQLite read overflow pages of the list and update two markers.
- Stopping, resting, ending a session and retiring an engine do not withdraw
  keys. A removed worktree loses them when the cleaner deletes its rows.
  For that deletion, delisting, a tentative rekey, a failed runner, an upgrade
  or ledger and shared-input withdrawals, `handover.rs` remembers only the
  producer's non-null keys and transfers each list to a peer still at that
  key after the batch. It moves only an exact binding, keeping all times.
  A different binding or no survivor means no writes. A final rekey publishes
  its own list, just as before: a peer still at the old key cannot use it.
- A foreign writer, including stable, does not call `handover`. If it removes
  the producer's key, a peer can lose closure attribution and the uncovered
  edit hint until the next publication for that file. There is no time bound.
  A hook without an engine can hold a pass for proof. Neither the list nor its
  producer proves a result or carries a running claim.
- A worktree leaves a list to another one at another key too, when it says
  nothing new of the file (`own.rs`, 032-1221): the same key, environment, walk
  and list digest as when the stored list last counted for it. The stored list
  must be the exact bound write of a peer that holds the key in this
  transaction. A list that no binding tells of has to be the very write that
  this process remembers, of a writer that has the same key as then, or none as
  then. Where the first graph at a key is another worktree's, a quarter of the
  lists of a large project had no binding. A row without a writer and a row of
  its own are written as before. Without this, worktrees at different commits took all lists
  from each other at each listing.
- That costs proof, never a wrong one: no reader trusts a list whose writer has
  another key. `own_proof.rs`, `status --wait`, `why` and `impact` then have no
  list for this file and say less. A file with a new key, walk or list is taken
  at once, so an edit has its list as fast as before. A worktree in use (a
  revision, a hook of a session or a move of HEAD since) takes all of its lists
  back once in ten minutes at most, when it lists.
- A test file of several projects is never left. The engine names the readers of
  a source by path, and `status` tells by the lists which of the projects is
  meant. Without the list of one of them it names that one too.
- The hint that no test reads an edit, and the answer that a command is not
  needed, need the lists of all files. They read no more than `HOOKS_READ` of
  them. A worktree whose lists fit in that takes all at each listing, as before.
- `own.rs` keeps this in the memory of the writer thread, for each worktree. A
  restart and stable lose it, and each worktree takes all lists once more. What
  the last transaction said counts after the next one on the same connection.
- That proof reads no long row again (032-1268). The mirror remembers which
  graph the store has at each key, for the keys of every worktree (`Walks`), and
  who wrote each list. Then only the writer's key is looked up, in the rows as
  they are: a writer that waits for its next listing keeps its list. A walk never
  changes at its key, so this memory ends with the mirror (another connection
  committed, a rollback, a restart) and for one key where a sweep deletes the
  walk. `tests/mirror/held.rs` has a case for each. Without it, each listing of
  2,600 files beside worktrees at other commits read 1.1 GB inside the lock:
  `test_file_imports` is WITHOUT ROWID, and SQLite loads a whole row for each key
  that it compares there.
- Only another list writes its text. The engine thread keeps a digest for each
  ordered list of path ids (`made.rs`). A key is no proof of its list: an
  absent path is not in the key.

## Which walks a sweep looks at (`sweep.rs`, 032-554, 032-1150)

A re-key or removal leaves the old `(project, path, key)` as a candidate.
A withdrawal leaves NULL in membership. Try the mirror's last shared walk
instead, before `prepare` can replace it. A restored key needs no lookup.
If neither knows the old key, do not read the file's history to find it.
Only the transaction doing the deletion can prove that no worktree still
names that exact key, including a peer that published since scheduling.

The writer thread reserves at most one whole pass per project in ten
minutes. That clock proves nothing about rows. It survives lost mirrors,
connection changes and rollbacks. The journal queues whole passes at prune
priority, even at startup. Other jobs can run between slices. A failed or
interrupted pass, or an unknown candidate, can leave an unused walk until
a later pass. A tentative publication may name such a walk again. Only a
full publication schedules a sweep, and it leaves delisted files alone.
A foreign write lock can cost a sweep 63 ms of writer backoff per attempt
and hold off rest for 30 s without progress before the journal gives up.

## Which text a merge may copy (`splice.rs`, 032-546)

Only the three families with any path as a name (`observed.`,
`observedDirect.`, `observedModules.`), and only text as JSON.stringify and
`Family::encode` write it: one object, no white space, names in strictly
ascending UTF-16 order, each value an array of strings, no `\u` escape and no
raw control character. Strict order also proves that no name is there twice.
The whole text is scanned to its last byte before anything is copied. Every
other text gives `None`, and the merge decodes all of it as before, which
accepts it or refuses the whole merge. Nothing is guessed or dropped. The
values of the entries that a run names always go through `Family::decode`.
