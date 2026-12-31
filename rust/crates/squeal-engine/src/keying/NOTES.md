# Content keys and impact (032-51)

## 54: one worktree, one live observation

Use one `Keying::default()` with one `Ledger` and `Listing` for the whole
registration. The keyer owns `set_extras`, which **replaces** the set. Do not
swap tables or roots, register another set behind its back or pass a different
worktree's ids. No store, process environment, parser or runner call lives
here, and the clock only says how old a file was when its bytes were read. `tests/keying/fixture.rs` is the synchronous driver.

1. Start watch and reconcile as in `listing/NOTES.md`. Read the settled
   `squeal_policy::LoadedPolicy` per worktree. A host failure or a partial
   discovery is not an empty project. At discovery bind each project name to
   a `Producer { identity, env }` (032-278). Use `Identity::host(session.started())?`
   for each local JS host; their machine identities must agree. Native pytest
   and process hosts use `Identity::native()`. For a container, pass the
   inspected or JS-handshake-verified machine fields to `Identity::container`.
   Supply an `Arc<WorktreeEnv>` for that producer's actual effective environment,
   including its own `PATH`. Keep the registered root. Do not copy the JS
   launch environment to a native host. Supply **all** listed closures (not
   just one tier) and their environments. When the host cannot prove discovery
   complete, withhold keys and surface why.
2. Call `keying.refresh(&mut ledger, &mut listing, &Observation {
   policy: &loaded.policy, producers: &producers, environments: &environments,
   closures: &closures })?`. `producers` is a slice of `(String, Producer)`,
   exactly one per project, independent of discovery order. Git scope and its
   timeout belong to `Listing`, not the first producer.
   `Ok(None)` means run a full listing
   pass, persist it, accept it and repeat. Reexpand recursive reads. The
   plan follows their roots on disk (`listing.follow`, 032-530) and keys what
   the pass reached. These names are neither kept nor stored nor shared, and
   a tree of tracked files only keeps the key it had. Process
   intervening changes even during registration. Re-fetch observations after
   host invalidation. Do not spin without a new ack. Errors retire selection:
   reconcile/restart, never substitute a stale key. `keying.invalidate()` also
   retires it immediately on host or observation loss. Every refresh or learn
   retires the previous index, including on failure.
3. `Ok(Some(index))` is one result. `index.projects[project]` includes the
   environment record for the writer, install fingerprint, patches, note,
   roots and verified ordered imports. `index.get(&ledger, &file)` returns
   snapshot evidence for comparisons, **not** a currentness check. Compare
   the full `.key`, including for an environment-only refresh or a periodic
   install check. `.view` is optional walk proof, not another key. `.inputs`
   has file ids for 53, including absent files and lock candidates, never
   directory markers. `.listings` has directory ids (`None` is root) and
   names hashes. `.unmade` bars accepting a missing created-by-run input.
   Use `index.selection(&ledger, &file)` for `Outcomes::start` just before
   submitting. It requires the exact acknowledged epoch.
4. **Before each accept**, compute `index.impact(&ledger, &pass)?` on the
   prior snapshot, even at `pass.revision().number() == None`. On successful
   ack, retain a barrier on each running file in `.affected` until that
   flight ends, even on a revert. This includes `.listing_readers`, touches
   and conservative membership/config/install hits. Also bar lost or
   superseded observations. Impact is not discovery. Send `.invalidations`
   to `Session::invalidate`, honor relists and recreated projects, refresh
   the host's discovery/environment/closures and diff full keys. A raw name
   that cannot be sent to JS requires conservative restart. Do not send old
   replies through as new observations. Host requests can race a pass: discard
   stale replies even if the resulting digest would be equal.
5. At completion reconcile **in full**, process impact and ack, and rekey,
   including policy, environment and install. When the pass found no change
   and the index is still the last one made, `Keying::stands` may take the
   place of that second rekey (032-559). It reads again what `build` reads
   beside the ledger, and says no when in doubt. A new disk read in `build`
   needs its comparison there. Pass `index.current(&ledger,
   file)` to `Outcomes::finish` only when no intervening barrier applies;
   otherwise `None`. Never project a lost or unsupported observation as a
   pass. `tests/keying/accept.rs` exercises the listing bridge. Use
   `keying.learn(&mut ledger, &report)?` on validated local reports to grow
   observed and startup inputs. Rekey again before scheduling the next run;
   newly named inputs do not retrospectively certify the old selection.
   Seed learned paths in the same report shape. Wave 6 owns durable merges.

## Patch impact (032-51, Wave 5 R3 B1)

`PatchDelta` combines changed and touched file ids with `Pass::moved()`
directory ids, even without a direct listing reader. Match exact components
and edits at or below a subtree from `../install/NOTES.md`. An ancestor
listing can hide which child moved, so it counts too, including `./` for
all projects with patch evidence. An unbounded walk bars only that project's
readers on any observed delta. Unchanged passes do not count. This trades
some extra retries for safety, not detection of changes entirely between
observations or within unobserved ignored paths.

## Bounds and limits

- One additional bounded `Tree::raw_paths()` per attempt only for nonempty
  declared input rules. Exact ignored observations do not leak into that
  scope. Changed membership or registration requires another full ack. Git
  membership and the filesystem are not one atomic snapshot. As with 52,
  process missed-event recovery and periodic reconciliation. Disk calls are
  synchronous, not deadlines on a stalled filesystem.
- Fresh `DiskInstall` per project and attempt, shared by that project's lazy
  scans. No output before `drop(keys); source.finish()?`. Registration mirrors
  the potential lock paths in `squeal_keys::packages`; only that crate picks
  and encodes the install. Remaining `node_modules` changes may not be git
  members: re-read installs periodically and at completion even without hints.
- Fresh local observations only. No alternate keys, tentative saved walks,
  remote core overrides, policy reload, native execution or shared-store lookup.
  Raw/nonrepresentable evidence, stale imports, unsupported inputs or runtime
  conflicts can reject the entire attempt. Observed direct/module paths and
  rewrites are retained, except the run's own scratch, which `learn` takes
  out of the row first (032-526, `src/listing/NOTES.md`).
  Recursive globs and observed listings expand. A **report** claiming any
  other rewritten read cannot certify a result (53). A newly
  created runtime file can require a second stable run. `.git` is keyed by
  kind, not its text.
- 032-546. The store never drops a name a run reported, and every worktree
  loads it, so no such name may fail a listing. A read whose name no closure
  can hold (`C:\x`, `/x`, `../x`) stays out of the closure, and the key names
  it in its runtime part as TypeScript does (`refused-observed.ts`). It is
  still an input under its literal name if the worktree can have that name.
  A read with no proof (a present file under a refused name, a file or
  directory behind a linked folder or in a `.git`) is no input, and its test
  keys as `partial`: no saved result matches and `covered` accepts no run. An
  absent one behind a link is looked at only when keys are made: nothing
  watches there. A walk's or a project's own input with no proof stays an
  error, for the next listing can name it.
- 032-880. A file or a named listing in a nested repository is an input by its
  content. Its part of the key starts with `nested:`, for stable does not see
  an edit there while it runs, and can have a pass beside old content.
  With a module there, the names that an import would find instead are inputs
  too, held as absent (`instead.rs`): each `package.json` above it, what the
  `main` in one can stand for, and the links that lead there. No runner
  names those. In a nested repository, only a link in a folder above the module
  is found.
- 032-1005. Outside a nested repository the links count too, and only they:
  each link of the project that leads to a loaded module, also by way of
  another link. The runner may not have come through it, so a new link to a
  folder runs the tests that load modules there once. A test keeps such a link
  for good, or a result from before could answer once it leads elsewhere
  (`led.rs`). The runners hear of a link that changes, or that a file replaces,
  as of an added path: only then they resolve the imports again. Not followed: a
  setup file behind a link that moves while Vitest runs. A link in `node_modules`
  is an install's, and one deeper in an ignored folder is not found.
- 032-880. In a project with a link that leads outside, a test that loads a
  file outside keeps no result (`src/listing/leads.rs`). A package is the
  exception: one that the root has installed as a link, or one whose folder is
  in this test's own key (`DependencyKeys::follows`). The second is for a
  package that only a workspace folder has, or that another package links to.
  A path below some `node_modules` proves nothing: an install further in is in
  no key of the project. Neither is a folder with Yarn or Bun.
- 032-1076. A file outside that no such rule names is in no key, so a run that
  finds a new one asks for no listing. Tests that write a module into the
  temporary folder and load it would ask at each run: the name is new each time.
  The name is kept, and once a link leads there, the test keeps no result.
- 032-613. A missing name adds nothing to a key, and neither does a file
  outside. So with the mark (`Observed::marked`) the key names what the walk
  did not find: the failure from a branch without the link would answer for one
  with it. What a run read earlier by a name that goes through a link now is
  looked up where the link leads (`linked.rs`). The run reports the old name, so
  that one stays an input beside the key (`File::aliases`).
- 032-767. Not one behind a linked folder
  (`install/boundary.rs`): git never lists it, so an error there listed again
  without end and no test of the project had a result. It stays an input, held
  as absent, and `FileKey::outside` says why the test keeps no result.
  `Index::beyond` holds these paths, or each look would find one that
  "appeared" and take every key back.
- Ordinary Cargo tests replay all 14 installed `corpusKey` vectors using
  physical install trees and the corpus's synthetic source hashes. From
  `rust/`, `SQUEAL_NODE=$(command -v node) ~/.cargo/bin/cargo test --locked
  -j 2 -p squeal-engine --test keying -- --include-ignored` adds a live
  bundled node:test discovery, import verification, edit and invalidation.

## What a pass keeps (032-548)

Every edit and every ended run keys all files again. In a repository of 2,500
test files that is 12,000 names in 1.6 million places, so a pass must not
clone, sort or match the text of each place.

- `Names` gives each input name one number for the life of the keyer. The
  number is not an order: `rank` once after the last name, then `sort`.
- `Selection` keeps the rules that select each git name. A changed `inputs`
  policy or a name that left git scope drops its part.
- `Memo` keeps a file's key while its facts are equal. The hashes of its inputs
  are one table for each project, not a list for each file (032-1247): each kept
  file was made or compared in the last whole pass, and a pass finds one hash for
  a name. A first part reads the table and leaves it as it is.
- `Graphs` keeps each test's import graph with its `Pack`: the graph is written
  as JSON and compressed once per graph. This holds also for a key that is made
  again in every pass (a glob, `.git`, a remote machine's selection), because
  the graph is compared itself, not taken from a kept key (032-559).
- `Modules` holds each row of these graphs once for all test files, so a graph
  is a list of pointers to rows (032-890). A row that no key holds is dropped.

- `Sums` keeps the SHA-1 of a module or runtime input (032-600). It stands in for
  the bytes only while the file has the same mtime, ctime, size and inode **in
  this key step**, these are those of the ledger's record, and both times were
  two seconds old when the bytes were read.
- `DependencyKeys` keeps the segment of each list of packages, for one project in
  one step. An answer about a manifest alone depends on the lookups before it
  and is never kept.

None but `Sums` is proof. Absence and installs are still read in each pass, and
so is each file whose times do not prove its bytes.

An edit during a listing ends that scan, not the runners. `invalidations`
collects every edit since the last complete scan and the next scan sends them
all again; `interrupt_scan` keeps the walks the ended scan already had,
answered or not yet needed, and what is left of its list. A kept walk is
dropped when it names one of the edited files, and all of them when an edit is
more than new bytes in a file (`incremental`). The first listing has no index
to name readers, so only such plain edits continue it; anything else starts the
runners again. Before, a second edit always did, and an agent that edits more
often than one listing takes never got a result.

The walks also outlive the scan itself (032-550). A walk holds as long as the
files it names do, and a full pass compares those before every scan. So a
request to look again, a run that ended (`relist_run`: only its own files are
walked again, also when it was cut or ran into its limit and its runner told
so, 032-777), a listing session started beside a run and a pause that closed
the hosts all go on from them. The files and the environment are still asked
for, and another environment drops the walks. So do an edit that is not
`incremental`, a lost host, other settings and, after a pause, other installed
packages. While every file has its walk, `Part::affected` answers for the
runner, which after a pause would have to read the whole repository first.
A walk with an `import.meta.glob` is kept too (032-559). It names the files the
glob found, so an edit is judged like any other. What comes or goes in a
listed folder without a file edit, such as an ignored file, moves only the
listing. The runner does not expand the glob again for that, so `observe` names
the modules that list the folder as edited: the runner reads them again and
their walks go. An added file needs no such help. The adapter then looks at
every glob, and every walk goes. These walks stay with the session that gave
them: a pause and a second listing session drop them. Known gap: a recursive
glob reaches a folder that no file of the worktree names, for example an
ignored one without a match. No listing covers it, so a live session misses
the first match there until it ends.
A file saved while it is keyed (`raced`) is taken as an edit by the next pass;
only a mismatch that this pass cannot explain restarts the hosts.

A remote lane is asked for 16 walks at a time, as in TypeScript (026-32). One
at a time, 2,500 test files took more than a minute of round trips.

A lane's `affected` answer also cuts the edit (032-553), as the local host's
does: the edited tests, namesakes and shortest importers run first, the rest is
catch-up. Without kept walks the lane is asked after its listing. As in
TypeScript, no answer leaves the edit uncut, and no answer for the sources
without a namesake keeps every direct importer.

## Env files (032-1096)

Vite reads `.env`, `.env.local` and the two forms of the mode once, as it
starts, and a configuration can load them into its own process. The adapter
names them in `optionalFiles`, there or not. `build` puts those that are there
into the environment with the hash of the ledger, not by what the runner saw. So
a project without any has the keys of before.

- A change or touch starts new host processes (`Index::starts_with`) once
  active runs have finished. Even before discovery indexes the file, the
  adapter signals `HostValues.restartHost` if its config stamps show a race.
  The engine discards the listing and retires that process. An in-place
  Vitest restart cannot reload a package like `dotenv/config`. The host never
  restores variables the package set. Only an embedded adapter shares its
  caller's environment and must undo assignments made by Vitest 4.
- When only these settings move, a local Vitest `RunReport.envLoaded` can
  vouch for a root file's Git blob or its absence (`null`). It must agree
  across the process's starts and with the ledger at the original key.
  A test that reads, imports or declares the file gets no such exception.
  Neither does a run without proof. After three refused runs for these
  writes, the next run waits for an edit or a request, not a timer.
- One that Git ignores is not sent to another machine. The project's hash of it
  is then `unsent:<hash>`, so no result from there answers for a worktree that
  runs its tests with the file, nor the other way round. The lane does not
  compare it (`squeal-remote/src/lane/env_files.rs`).
- Not followed: a link that leads outside the worktree. Its key names the link.

## A directory where a read found nothing (032-609)

The ledger holds files, so a directory at an input's path is `Absent` like
nothing at all. To a test that looked it is a difference: Vitest looks for
`__mocks__` before it makes a mock of a package itself, and a test can expect
that a folder does not exist. `Listing::stands` says which exact inputs have a
directory now, from the look every pass takes at them anyway. Their segment is
`squeal-directory`, they have no view, and coming or going is a touch of the
path: the readers rekey and a run meanwhile is not accepted. No other key
moves. The runner leaves out a path that is a directory at the end of the run
(`observe/inputs.ts`), so a folder that a test found and that goes away later is
still not seen.

An import that found no file is a read of every path that would resolve it. For
a specifier the test computes, the Vitest adapter says so
(`src/runners/vitest/runtime-imports.ts`): no transform names it, and Vite looks
for it where no recorder sees. A computed import that found its file is a load of
the file and of all that it imports (032-621, `computed-imports.ts`): Vite's
graph has no edge from the importer. A test file has it when it reaches the
importer in that graph. Coverage says the same more exactly, when it is on.
With `isolate: false` a file's computed import of a module that its worker
already holds asks Vite for nothing and is still not seen.

## Observed hard links (032-51, Wave 5 R4 B1)

`DiskInstall` records the inode from the open file that supplied patch bytes.
The first `patch_directory_id` call names the logical patch root for this
project. Record files below it regardless of link count. Retain at most
65,536 distinct inodes per observation. Beyond that or on inode zero, treat
that project's walk as unbounded. No extra ledger rows or key inputs.

`PatchDelta` matches both the ledger and staged records for changed and
touched paths before ack. A new link, replacement or removal can match on
only one side. Seeds and unchanged rereads are not movements. The ledger
has no device id: equal inode numbers across devices may cost a retry, as
can inode reuse. A zero in a moving record cannot exclude any patch file.
No alias history or handles survive rekey. An edit with no observed movement
can still escape detection.

## Inventory capture and restart (032-73 for 63 and 67)

While `engine.pending()` returns `(token, Write::Inventory(index))`, capture
owned data outside the transaction. Use **this** engine's ledger. Path ids
are checked u32 slots, not portable even to a restart of the same root.

* For each `file` in `engine.inventory_files()`, require
  `index.get(engine.ledger(), &file)` and call
  `key.closure_paths(engine.ledger())? -> Vec<String>`. This is the exact
  deduplicated UTF-16 order used for segments and `key.view`, including
  declared and effective observed inputs, missing paths, `./` and `dir/`
  listing markers and `.git` if keyed. Keep this order. A missing `view` or
  `imports` is not proof of a walk. Do not copy `inputs`, `listings` or
  `inventory_inputs()` as the closure. They also cover stability or exact
  membership, including shared setup, optional locks and runtime-only paths.
  A shared file independently named in the closure still belongs there.
* `engine.inventory_expansions()?` resolves newly named descendants of
  recursive runtime reads to `(TestFileRef, Vec<String>)` rows. Unlike
  `learned()`, growth can come from seed or peer requests without a flight.
  Keep these listing markers in `observed.<project>` for that test, **not**
  in the recursive roots or module globs. Never infer them from a closure.
* `engine.inventory_globs()? -> Vec<squeal_engine::keying::GlobListings>`
  returns only local growth since seed or last inventory ack. Each row has
  `project: String`, `module: String`, `listings: Vec<String>`. Union the
  expanded markers by module into `globListings.<project>` in the inventory
  transaction. Sort by JS UTF-16 order after merge. Never replace or prune
  on delisting. This is separate from `learned()` on inventories and results.
  A report for one module applies to all its importers in that project,
  even with `observe.runtimeInputs` off.
* Restore the **merged** rows in `assembly::Seed.globs`, alongside the
  report-shaped `Seed.observed`. Startup interns module and bare directory
  names in the new ledger. Repeated rows union. `./` means root. Bad relative
  names and missing listing suffixes fail startup. The stored markers do not
  assert recursion: only a runner glob report supplies recursive roots. The
  engine expands those against acknowledged membership, never in the writer.

No new size limit beyond the engine's existing path and listing bounds.
Resolve one file at a time and discard temporary strings after encoding.
Both captures use interned evidence, no filesystem read or retained `Scan`
for the writer. Retry the same token after proven rollback. Wrong tokens do
not consume data. Inventory ack releases the compact closure lists and clears
both pending listing deltas, not the named sets. Both delta accessors
reject calls outside inventory.
Treat capture or ack failure as a failed submission, never an empty map or
list. Restore from trusted committed data on ambiguity.

### Live shared inputs (032-74)

Use [the engine merge](../assembly/NOTES.md#shared-inputs-after-seed-032-74-for-67-and-68),
not `Keying::learn` or `seed_globs` directly: those retire selection even on
replay. A shared merge parses through both seed readers into temporary sets
of local ids before union. An invalid row can intern names but adds no input.
No second ledger, stored JSON copy, file reads or size limits beyond seed.

Growth counts startup paths, per-file paths, module roles, named directories,
recursive roots and per-module expanded markers separately. An already known
path can become a module, or a directory recursive. Reordering, duplicates,
empty sets and subsets don't count. Never remove local reads or rewrite the
flight's `learned()` report. Imported glob markers are already durable, not
new `inventory_globs()` deltas. Only actual growth retires the old selection.
Even growth for an unlisted file conservatively requests one reconciliation.

## Which keys a revision may leave in place (032-1151)

- `pending_withdrawal` first needs an ordinary edit with a bounded set of
  possible users. It asks `installs_match` outside SQL. No earlier lookup,
  stored row, partial index or surviving process supplies this answer.
- A module glob alone need not withdraw a key for a byte-only rewrite
  (032-1183). The walk must name the module, key each reported directory
  and have no loose segments. An empty report proves nothing. The index
  still takes every reader of the changed file. A missing dynamic target,
  unmade input or gap still takes the key. An addition, deletion, relink,
  moved listing or config change still prevents the subset.
- Read each distinct project search root afresh. The npm or pnpm graph starts
  with the same parsed lock and folder observations for that root, but each
  project gets **empty** scans and visited locations. Replay the environment,
  then runtime imports in keying order. Compare the whole fingerprint, the
  environment segment and every file segment at its own slot. A manifest
  import still vetoes replay: an edit could add a lookup before that reader.
  A stale install, failed read or incomplete lazy scan is not a match, even
  when a fallback segment compares equal.
- `module` means the whole install under 001 D3, not a hash of arbitrary
  bytes below `node_modules`. It can stand for a load with no named lookup.
  For such projects also compare the selected lock, pnpm layout, resolved
  package links observed by the install and the `node_modules` directories
  on the marker rows' search paths (including missing directories). A
  dangling target or uncertain observation refuses the shortcut. This is
  evidence for withdrawal only, never for attributing a moved linked folder.
- At journal capture, after the install replay, compare the pass's resolved
  HEAD and index identity. Do not compare the worktree's dirty names: a
  later source save belongs to the next pass. Check for new manifests,
  tsconfigs and locks once per ancestor of each reader and input outside
  `node_modules`. A manifest can redirect imports or exports even without
  changing its dirty status.
  Check shared runner inputs, locks and project manifests against the live
  ledger, including JSON bases of tsconfigs. Reuse only trusted, non-racy
  stats. Otherwise compare the blob between two matching stats. Neither
  saved exact-input pages nor a notes-only write stand for these checks.
  Any uncertainty vetoes the subset. Like the replay, this is a final
  observation outside SQL, not a filesystem lock across the transaction.
- Only the revision transaction may use the subset, and only with verified
  lineage and the same shared-input stamp. Otherwise it withdraws the whole
  worktree. No later inventory needs to repair an unsafe intermediate state.
  A crash leaves either the earlier revision or the withdrawal with the new
  revision. A fresh owner cannot inherit this in-memory proof. No persisted
  key, schema, stamp or result format changes.

## Whose Git settings (032-1263)

A test that reads `.git/config` has its hash in the key, and what it finds depends
on the side where it runs. Planning on a machine says nothing of that: a single file
can still run here. So the lane says it for each file (`squeal_remote::places`), next
to the settings that stand in the tree there, and `reads/place.rs` makes the segment:
ours, those there, or both. `FileKey::there` is what a run on the machine must have
found. A run here of a file that only runs there is told and not saved
(`Selection::runs_there_only`). What is not known is `None` in the segment, and no
run there matches it.
