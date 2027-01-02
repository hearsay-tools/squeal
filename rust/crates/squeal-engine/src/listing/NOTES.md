# Listing reconciliation (032-52)

## 54: one registration

- Keep `Listing::new(&env, git_timeout)?`, one `Ledger` and one `Watch`
  together. Supply a canonical root. `Listing` owns its copy of git settings
  from `WorktreeEnv`. Register exact inputs and directory reads as below.
  Start `Watch::start(env.root(), listing.watch_spec(&ledger)?, now)?` before
  the first observation. Include `watch.next_wake()` in the engine's deadlines.
- Drain one `squeal_watch::Batch` at a time. Surface `batch.lost` even if
  recovery succeeds. Call `listing.stage(&mut ledger, &mut watch, &batch,
  now, created_at)?` with monotonic ms and epoch ms respectively. It rechecks
  HEAD, dirty state and conflicts. `Pass::revision()` borrows the `Staged`
  writer input. `Pass::moved()` gives affected registered listing paths in
  UTF-16 order. Process these even if `revision().number()` is `None`.
  A first look is in `moved()` too. In `State::Key` it does not discard the
  scan if no runner named those directories itself (`Keying::awaits_own_look`,
  032-525). If a glob lists one, only the walks with that glob are asked for
  again. On a first listing `assembly/first_look.rs` says when the runners must
  still start again (032-560). An ignored file that the store has with these
  bytes, but at another time or inode, is a first look too if nothing has
  written it since the runners began: packages installed again, or a store
  that was moved (032-676). Its ctime proves that, since no program can set it.
- Keep one outstanding pass. Do not register more inputs or advance the ledger
  under it. After atomic writer success, `listing.accept(&mut ledger, pass)?`
  publishes the ledger and views together. It rejects stale or foreign passes.
  Before that point new path ids can exist, but reads give only the previous
  accepted evidence. On rollback retry the same pass or discard it and call
  `watch.request_reconcile()`. On ambiguous writer outcome restore from a
  new snapshot. Staging errors already request reconciliation. Back off on
  repeated failure. Do not call old evidence current during recovery.
- **Completion fence:** use a fresh full `stage` even if no notification has
  arrived. Supply `Batch { reconcile: true, paths: vec![], lost: None }`
  (or upgrade a real drain to `reconcile: true`, preserving its loss).
  Compare both `revision()` changes/touches and `moved()` with the run's
  inputs. A directory can change without a file delta. Include moves from
  intervening accepted passes, not just the final digest, for reverted edits.
  Never accept a result on an observation error or unknown input.

## 51: keys and glob walks

- `listing.set_extras(&ids)` **replaces** the exact input set, including
  ignored or missing files. Intern their raw names with `ledger.intern`.
  `ledger.hash(id)` distinguishes `Present`, `Absent` and `Unknown`. A path
  outside membership is not proof of physical absence: declare inputs before
  reading them. The worktree `.git` entry is a separate key-by-kind input,
  never an extra file. Directory links are opaque.
- A nested repository or submodule is opaque to git, so its files are no
  members (032-880). An exact input or a named listing there is looked at as
  one that git ignores: `Walk::into_nested` goes to the named paths and to
  nothing else, whatever the size of the repository. What is below its own
  `.git` stays outside.
- A link in an ignored folder that `inputs` name, and that leads outside the
  project, leaves the folder `unread` if a glob takes it or goes through it:
  nothing tells of an edit there, so the test keeps no result (032-880).
- Register each listing with `listing.name(&mut ledger, "src/")?` or `"./"`
  for root. After initial reconciliation, `listing.below(&ledger, "src")?`
  expands a recursive glob to listing paths including self (use `""` for
  root). Name those paths too. Expand again on invalidation. After adding
  inputs request a full pass and await acknowledgement before using them.
- `listing.hash(&ledger, "src/")` returns the names digest for check keys.
  `Some(ABSENT_LISTING)` is a missing directory, `Some(EMPTY_LISTING)` an
  empty one. `None` means unknown, including an unobserved listing or a raw
  name JS cannot represent. `listing.view(&ledger, "src/")` supplies the
  separate `ViewRead` for `squeal_keys::walk::walk_view`. Even absence has a
  kind digest. A symlink in the entries declines walk proof, not a hash of
  the entry names. Never map invalid bytes to the literal U+FFFD name.

## Bounds and choices

- A look may use several threads (`split.rs`, `set_threads`, 032-1076) in three
  of its parts: the files, the listed folders and the comparison of all folders
  at the end. The parts still follow each other, so each read begins after the
  look began and the folders are compared last. Each thread has a walk of its
  own; what they found of the same folder must agree, or the look fails as it
  does for a folder that moved. Staging, git and what one entry decides about
  another stay on one thread. A part below 2,000 names is not split.
- One object-format probe at registration, one status for initial rules.
  Each stage: one porcelain v2 status. Reuse accepted git member ids
  only for the same registration and ledger, identical status bytes and
  a stable matching index. Otherwise one whole `ls-files` (no path argv).
  At most one extra `check-ignore --no-index -z --stdin` for names
  outside that list, including deleted ignored inputs. Each `Tree` invocation
  has the supplied deadline including pipe collection, 128 MiB stdout limit,
  and fails on diagnostics: git can skip unreadable folders and exit zero.
  Such a failure is a `NoAnswer` (032-1321). The look comes again after a pause
  (`assembly/look.rs`: 8 in a row, about 30 s), the runs stay, and none is judged
  before a look that succeeds. If only a folder moved under git (it was gone when
  git opened it, or a link came above a path of `check-ignore`) the failure counts
  as one of ours (032-573), and after three in a row git's list without the folder
  that is gone is taken: whatever comes back is news for the next look.
- A folder that this user may not open (`Entry::Closed`, 032-1321), as one that a
  container made as root, stops nothing. Git warns of it and names the tracked
  files in it, so it names only what it did not see (`tree::Answer::closed`). Those
  members, and what a test reads there, count as absent and stand in
  `Rules::closed`: the key plan refuses the results of their readers, as no key can
  tell "may not read" from "is not there". The same holds for names that no run has
  read: git's list is short of what is in `Rules::shut`, so a rule of `inputs` that
  opens such a folder has not all of its files (`RawPaths::shut`), a recursive glob
  gets the folder as a listing (`below`), and a file of the whole project in there
  refuses every test of it. An empty one that closes or opens moves no file, so
  `reopened` tells of it. The folder above has a watch, so a
  `chmod` is a hint. Status gets one note for each such folder. A folder that may be
  listed but not searched, or a file alone that may not be read, still fails the look.
  Avoid a `GIT_TRACE` destination of stderr. No CLI process collector.
- An edit asks git for the files twice: in its own look, and in the look before its
  result is saved, which always asks (032-1357). Between them the look that closes a
  listing takes the list of files from the last look (`known`, 032-1220) if all of
  this holds:
  - No event named a file and nothing was lost since that look (`doubts_files`),
    the watch tells of every change and nothing else is mounted (`told_all`).
  - HEAD, the index, `info/exclude`, `config`, all `core.*` settings and the
    ignore list outside the worktree that they name are the same. Git is asked
    for HEAD and the settings, about 1 ms each.
  - Git was asked in the last 30 s. The look that closes the listing of a run
    with no edit may be later, at most 4.5 min (`may_know_files`).

  It still stats every one of these files, the named inputs and the folders, and
  does not count as the last whole look (`seldom.rs`). Each comparison for a hook
  or a wait asks git, also while this look is due. It does not ask for the settings
  unless it finds something.
- The key step and the check before a result is saved match `inputs` with the
  names that `git ls-files` gave. They take those of the last look by the same rules
  (`known_paths`, `names_stand`), and read the watch's queue to its end first
  (`Watch::is_quiet`): a file that came a moment ago has its event there. An event
  that names no file (`.git`, an ignore list, an excluded folder itself, a watch that
  could not be set) is kept as `unnamed` and speaks against it too. Git is asked if
  the list is not complete: while a folder moves, with a repository inside the
  worktree that git does not track, or if `ls-files` and `git status` name different
  closed folders. That is so for an ignored folder with a tracked file in it: only
  `git status` opens it.
  A look asks for these names only to keep them if its `git status` is unchanged. If
  that call fails, the look stands without them, and no look tries again until
  `git status` says something else.
- Disk work on files is scoped to the hints and their old and new descendants.
  Startup, changed extras, loss, explicit reconciliation, changed HEAD and
  ignore-file hints cause full passes. Only a fresh empty ledger at revision
  zero seeds without edits. Git names stay bytes. A surviving temporary is
  admitted by the watch's expiry hint. Public stages always call `update`.
  The engine can skip it only on its own attached watch with identical
  synced exclusions, extras registration, ledger and link rules, no loss
  and no pending rearm. Sync occurs at successful update, not writer ack.
  No fallback backend.
- Group ancestor reads within a pass only. Verify each pinned edge and the
  root after staging. The live no-follow leaf stat replaces the first ledger
  stat for files and links only. Hash and re-stat unsettled, changed and
  unverified inputs; never publish an unstable read.
- Every named directory is checked on every pass, including ignored entries
  on disk. A read may reuse what the last acknowledged pass read only for a
  worktree-device folder (Linux ext, XFS or tmpfs) that this pass visited:
  as the parent of a file, or, if no file led there, on its own (`settled.rs`,
  032-1385). The look for one file comes to few parents, and read all the
  others again. Device, inode, mtime and ctime must match and
  both times must have settled before *both* looks. No shortcut on watch
  loss, rearm, moving reads, a link, a nested boundary or an unknown view.
  Where there was no folder, the visit must find the same. If a way moves
  during the visits, the folders on it are read and the others are not.
  A folder that somebody writes in all the time is hidden (`restless.rs`, 032-1394):
  its view is `unlisted`, and the checks at the end of a look want the same device
  and inode, not the same times. So its files and the folders below prove
  themselves, and its own names prove nothing. An event of an unknown name in it is
  kept for the next look, never dropped.
  The watch has a rule of its own before that (032-1385): a name in an ignored
  folder is news only if the folder is in `WatchSpec::listed`, the exact inputs that
  have a view. That one asks what the tests read, hiding asks what moves, so a name
  has to pass both. A hidden folder keeps its view (`unlisted`) and stays `listed`:
  the watch goes on telling of it. What is below it only as a part of a listed tree
  has no view meanwhile and leaves `listed`. At the release it comes back, which
  changes the rules of the watch, and the whole look that must follow such a change
  finds what came before the watch told of it again.
  What git ignores there can change with each look, and the live watch gets those
  rules (`Synced::follow`). A folder that is there and no longer ignored counts as one
  that came just now: git names nothing in it yet, so nobody else would tell of the
  first file. Never a whole new watch for it: ignored folders that come and go all the
  time would end the watch with each look.
  A hint never proves anything unchanged. A module glob's expansion (`below`) uses accepted membership: it
  can only match files. Per-directory
  limit: 2,000,000 entries. The view keeps only identity, digests and the names
  of the folders and links in it, where a recursive read goes on. Ordinary local filesystem calls do not have a
  wall-clock guarantee. There is no atomic git/filesystem snapshot: observe
  again on new hints, at completion and periodically. Directory links are
  not expanded. No durable listing reuse: Wave 6 must restore registrations
  and reconcile before reusing walk evidence.
- When a name may need `check-ignore`, decide temporary holds in path-id
  order and omit out-of-scope names before sending the batch. Keep the
  root pinned and ancestor stamps across Git to detect swaps. Collect all
  reusable leaf stats and hard-link rules after Git, never from that probe.
  The walk retains at most 15 parents plus one directory leaf. When it needs
  room it keeps the way to the next name open (032-1306), but not in a moving
  pass, which has no comparison at its end. Before Git
  and ledger staging, close all cached parents. Verify their stamps through
  fresh no-follow descent after staging. The parent of a file that the ledger
  knows is not opened before Git if the watch has it (`Told`, 032-1326): the
  watch tells at the end of the look whether a name came or went there, or in a
  folder above it, since before Git. Then the look fails as with another stamp.
  All other names are looked at before Git as ever. Listed reads need only the current
  and next parent; only ordinary link resolution needs a stack for `..`.

- `there` asks what is at each listed folder, for `seldom.rs`. It is no part of
  a look and proves nothing for one. It walks as the comparison at the end of a
  look does (`Way` in `again.rs`): path order, each folder opened once, and each
  name on the way asked once more on the way back. If one of these moved, it has
  no answer, and the look is not left out (032-1306).

## Recursive reads (032-530)

A runtime recursive read lists empty directories and ones with ignored files
only. No ledger file names them, so `below` is not a proof for it.
`listing.follow(dir)` registers its root. Each full pass follows it on disk
in the walk that reads the views (`trees.rs`), one read per directory however
many roots and names reach it. `reached` gives the directories the last pass
found, `whole` whether that is all of them.

- They belong to that pass only. A scratch directory that is gone leaves no
  name, extra or shared observation behind.
- A child made after its parent was read is not in the pass. The parent's
  identity then differs at the next read, so a run selected on it is barred.
- A tree is not whole, and its results are refused, with a link to a
  directory (Node lists through it), a nested checkout, a directory that
  cannot be read, a raw name, a `node_modules` or `.git` directory, or more
  than `LIMIT` directories. The test is then keyed as partial, which no saved
  result has: the same names can stand for a file or a nested checkout, and
  another version may have saved a pass for them. A link to a file or to
  nothing is a plain entry.
- `node_modules` and `.git` are not followed: the recorder does not report
  them, and they are large or change with every git command. The install keys
  neither a directory made in them by hand nor one in a fixture's own.
- Cost, 2,471 test files on 8 vCPUs, a recursive read of the root: none for
  2,500 directories with tracked files, 60 ms a pass for 2,500 ignored ones,
  0.35 s for 17,000. `full_pass_cost_with_a_recursive_read_of_the_root`.

## The run's own scratch (032-526)

A test may create, read and remove its own files in the worktree. They must
not count as its inputs. Another process's write must. The original fields
report calls, not success and not their order: `rewritten` is a path the run both
read and wrote, `written` a directory it wrote, created or removed,
`temporary` those of them that `mkdtemp` named.
`mkdir -p` on an old directory also reports it. So the report alone does not
prove that a file was new.

Except for a verified rewrite (032-1136), a path needs all three:

1. **Nothing had that name when the run was sent.**
2. One of the stable's rules. A: git ignores it and it lies below a `written`
   directory. This covers a file a child process wrote, which the runner does
   not see. B: the run reports it as `rewritten` and git does not track it. A
   deleted tracked file is still tracked.
3. **Nothing has that name when the run is judged**, after the completion
   pass. The topmost part that was missing at 1 must be gone too: `tmp/f`
   made in a new `tmp` needs `tmp` removed.

**A name by chance (032-1424).** `temporary` says more than that. `mkdtemp` makes a
folder that was not there, or it fails, and no later run gets the same name; nor does
one that holds the value of a `randomUUID` of this run, nor a new folder with the time of
this run in its name (below). So such a folder needs neither
1 nor 3 for itself: it may lie where no launch looked, and it may stay. Two things have
to be proven for that. Only of a local run that reports more than its loads.

*Each folder above it stood when the run was sent* (`Stood::proved`). Else the next run
finds one that this run made, and a plain `mkdir` fails there. The names that the launch
read say so, or the folder that it is in, if that one has not changed since. That the
row reports no `mkdir` says nothing.
The folder around the new one is then an input (`Own::input`), only as being there or not.
Without it `mkdtemp` fails, so the pass is none for a new worktree, or after
`git clean -fdX`. Another name in it is no change.

*The run did nothing that lets the next one meet the folder.* That run does the same as
this one until a call tells it of the folder. So each call of this run counts, and it
gives `unshown` only if all of them are in this table. Every other call leaves it out,
as does what the recorder does not know.

| The test | `unshown` stays |
| --- | --- |
| does anything in the folder itself or below, as long as no link there leads out of it | yes |
| `mkdir` of a folder that stands, `mkdtemp` anywhere | yes |
| reads or copies a file, asks with `exists`, `access` or `realpath`, loads a module | yes, anywhere |
| `stat`, `lstat`, `fstat`, `readdir`, `opendir`, `cp` of a folder that is not above it | yes |
| any of these of a folder above it, the worktree too, by any name or through a link, before or after | no: the names, the number of links or the times show it |
| makes, writes, moves, links or removes anything elsewhere in the worktree (`latest`, `latest.txt`) | no: that can hold the name |
| `glob`, `watch`, and a function of `fs` that the recorder does not know | no |
| starts a process or a thread, whatever that does | no |

What Node itself asks of `stat` for a `realpath` or a `cp` counts for nothing. With these
a test keeps its result: `fs.rm`, `fs.cp` into the folder, `mkdirp`, `make-dir`, `rimraf`,
`fs-jetpack`, and of `fs-extra` all but `copy` and `move` into the folder, which ask for
the `stat` of each folder above it. `del` asks for that of the worktree, and `tmp` makes
names that nobody here can tell from fixed ones.

*A copied or moved folder.* Node asks for what `fs.cp`, `cpSync` and `promises.cp` bring below
`fs`, so the recorder lists the source itself (`copies`): each folder in it is listed and each
file read, as if the test had done that, with a link's target only if the copy follows links.
With a `filter` Node asks by `fs` itself, so there is no walk, and what it leaves out is no input.
What the run made itself is left out. `openAsBlob` reads its file. What `rename` takes away is
read and written (`moves`), so a run that puts a folder or a file back that was there before it
has no result. With `RECORDER_VERSION` 11 the passes that an older version saved without these
inputs are gone. Not seen: what a program copies (`cp -r`, `tar`, `git clone`). If such a test
leaves its folder, it gets no result. If it cleans up, its pass stays after a change in the
source, in 0.1.812 as well.

*In `node_modules`* (032-1437). No row names a path there. But a run can keep the name of its
folder in `node_modules/.cache`, or meet the folder by a link there. So for `unshown` these
calls count as anywhere else.

No row tells these, as with every other input: what gets at the disk past `fs` (an addon,
`process.binding`, `node:sqlite`), a file outside the worktree that holds the name, and
what the runner's own process lists (`globalSetup`, `import.meta.glob`). For a made-up
name or one from the time (below) that is also one that the test itself keeps in
`node:sqlite` and takes again in the next run, or that a server hands it which `globalSetup`
started, or that a tool outside the test keeps and hands over while the file runs: a transform
whose text Jest has in its cache, or a Vitest plugin. By hand such a test fails from the second
run on. The TypeScript engine has the same limit.

*A name from the time.* `out/run-${process.pid}-${Date.now()}`, made with `mkdir`, is such a
name too: no run that begins later has that millisecond. The recorder takes the 13 digits
at the start or the end of any longer number in the name, and they have to lie between the
start of the test file and now. An older time can come from who ran before it in the process
and keeps it for a later run, and nothing that the file does tells of that: Jest's
`globalSetup`, a test environment, or another file. Jest's runtime tells the recorder when
each file starts (`squeal.testFileStarted`). For Vitest and `node:test` it is the last call
that the process made before its first one for the file. There a module can take a time for
all files of a worker (`isolate: false`) after any of them started, so once a process or a
thread has worked for another file, no name from the time counts.
A whole second is none either: a time rounded to a second, a minute or a day comes again. So
one name in a thousand costs a run more.
Another process can have such a name in the same second, so it counts only for a folder that
the test's own `mkdir` is proven to have made (`made`), for the topmost one that it made. The
rest of the rule is as above, one run for an edit. Refused as before, since the next run can
have the same name or nothing tells that the folder is new: a name with the process number
alone, a worker's number, seconds, a date, `Math.random` or `Date.now().toString(36)`, a
file with such a name, `mkdir` with a mode and without `recursive`, and a folder in one that
the run made as well. That last one costs the first run only.

*A limit from before this row: a test that only writes.* All of this is asked for a name
that the run reads or looks for. If a test makes and writes its folder, and asks for
nothing in it, its row has no such name, so nothing is refused, whatever it leaves and
whatever shows that to the next run. `.gitignore` has `/t-*/`, and `a.test.ts` is:

```js
const d = fs.mkdtempSync("t-");
fs.writeFileSync(d + "/f", "1");
// A: expect(fs.readFileSync(d + "/f", "utf8")).toBe("1");
expect(fs.readdirSync(".").filter((x) => x.startsWith("t-")).length).toBeLessThan(2);
```

One edit of a module that the test imports, then `squeal status --wait` for it. By hand
the second run fails.

| | the line before this row (`de8260917c`) | with this row | 0.1.812 |
| --- | --- | --- | --- |
| as it stands | pass saved after 1 run | the same | pass saved after 1 run |
| with line A | refused; the second run fails | the same | pass saved after 1 run |

The same holds of a folder below `tmp/`, with the `stat` of the folder above it or a
`mkdir` with a mode in place of the listing.
It holds of a missing folder around it too: such a test keeps its pass in a worktree
without `tmp/`, where it fails by hand, in all three.

*Limits that need no left folder.* No row tells what lies in `node_modules`. A test that
keeps the name in `node_modules/.cache`, or lists its folder through a link in
`node_modules`, can fail in the second run, and the pass of the first stays until the next
edit, which runs it again and tells the failure. With a left folder the line before this
row refused that first pass. A test that keeps or lists any other file there has the same
wrong pass in all three.

A name in `absent` needs only 1 and 3, whether or not git ignores it (032-886).
A load looked for it and it was not there: `require('./box')` asks for
`box/package.json` and `box.js`. No other read of the run asked for it, in any
process, so nothing it saw there can be hidden. It says nothing about who
writes: two tests can miss the same name, and an overlapping run gets no word of
it. It is learned as its topmost part that was missing: nothing below can be
there without it, and the names below can be new each time (032-957). The run may
have asked for that part in another way too, and found it: an import misses
`x.mjs/index.js`, somebody makes `x.mjs`, a second import loads it, and it goes
before the end. The part is then learned all the same, but is no name of the run
itself (`Own::asked`), so it needs the proof of any missing input (032-1073). In a
later run its key has the name, and a file that comes and goes is not seen: a
test's own child process looks the same. An import
by a computed name is such a load too: Vite reads `/tmp/x/m.mjs` as a path below
the project first. Only names that no pass has looked at yet: the key
has the others.

**Evidence for 1.** `Listing::launch` reads the directories on disk in
`send_prepared`, after the writer's claim and directly before the run is
sent. A name is absent when a directory that was read to its end does not
have the next part of it. Nothing else is proof. Git is silent about an empty
directory, a directory of empty directories, a pipe, a socket and a device.
The watcher's set has directories only, is rebuilt on a rearm, does not exist
on macOS, and a loss empties its meaning. So neither is asked.

The launch cannot prove absence in these cases:

- below a link, a submodule, a nested checkout or `node_modules`
- deeper than the entries of an ignored directory
- a directory that cannot be opened, or that git ignores and has more than 4,096 entries
- what is left after 200,000 entries or below 64 levels. One directory may have half of
  what is left (032-1423)

After a failed pass there is no evidence at all. Names compare without case.
On macOS a name outside ASCII is never proved absent. A name that two files
of one report claim, or that an overlapping run already reported, is nobody's
scratch.

**Evidence for 3.** `gone` looks at the disk. An error means present.

**Cost.** One read per run sent. It blocks the engine thread of that worktree,
as every pass does, so its steps and a refresh that waits for it are later by
that time. It holds no store transaction and no lock another worktree or a
hook's store read needs: the claim has committed before. A run that reports
no reads and writes skips it: node:test, a process project, or Vitest and
Jest with `observe.runtimeInputs` off.

Release build, warm cache, median of 21 reads on a shared 16 CPU host at load
10 to 15:

| Directories | Entries | Read | git status with the engine's flags |
|---|---|---|---|
| 2,721 | 22,500 | 21 ms (20 to 29) | 56 ms |
| 20,221 | 140,000 | 126 ms (119 to 179) | 340 ms |

A bound above ends the read of that directory, or of the rest of the tree.
Names below an unread directory get no proof of absence. Names in
directories that were read keep their proof.

**Not proved**, and accepted:

- Who wrote the bytes the run read. Another process can write into the
  run's new ignored directory, rewrite its scratch file, or create the same
  name after its directory was read and before the run's own write. The
  stable has the same limit.
- An overlapping run that finishes later and wrote the same name. Its report
  does not exist yet when the first one is judged.
- A file created later under a scratch name does not re-key the result, if the
  run itself both read and wrote that name (B). The stable has the same limit.
- A file the run left behind but only wrote, never read. The report does not
  name it, so nothing here sees it.

**A name that is missing is an input (032-784).** A `written` folder does not
say that the run made each ignored name below it: `mkdir -p tmp` reports `tmp`
too. A run that only did not find `tmp/bad` depends on it. So a name of rule A
is accepted, and something that must stay absent for it is learned as an input
(`Own::input`). When that appears, the key moves:

- The folder that the name would be in, if nothing has that folder either: the
  run made it and removed it. No name in it can appear without it, so one input
  stands for them all, also for those that the run did not ask for. Not the
  topmost missing folder: other tests that run at the same time can make that
  one for a while.
- Otherwise the name itself, also if the test looked for a folder there.

Nothing is learned for these:

- A name that was loaded (`modules`), or any name of node:test and pytest,
  which report only what they have loaded. It was there, so the run made it.
- A name that no later run asks for (`temporary` in the report): it is, or is
  below, what `mkdtemp` made, or a new folder with the time in its name (032-1424), or
  it holds a value that this very process got from `crypto.randomUUID`, or its first 8
  characters or more. The recorder sees the call. So a fixed name that only looks random is an input, and so is one from
  a mock, or one that a run kept in a file for the next. Nobody else can have
  such a name, so it is the run's own even in a folder that stood. The folder
  above it is an input if nothing has it now either: of `a/b/<uuid>/f` with no
  `a` that is `a/b`.

A name made unique in another way (the time of a file or of a name that is only asked for,
a pid, `Math.random`, a counter) is learned. It costs one input for each new folder and
run, never a refused run.
They do not pile up (`keying/forget.rs`): when a test file holds more than 256
names that nothing has, that runs of this worktree asked for and that its last
run did not, those go, here and in the store. A result of before may need one of
them, so the file's key gets a mark that no key had before, and the run that
found this runs once more. The mark is the listing of a folder below the test
file itself. It must be new each time: two worktrees can forget different names.
The marks stay.

All worktrees share the names and the marks, so a mark ends the result of each of
them. Two rules keep that from going on and on:

- A worktree leaves the names that only others asked for, or that came from
  before its start. They may still need them. So two worktrees whose names differ
  by a tracked file forget nothing of each other. A worktree that is the only one
  in the store when it starts takes all names there as its own.
- It forgets only in the first run after an edit: a file that the test reads has
  other content than at the last run there. A run that a mark started, or one
  without a reason, makes no new mark, whatever it asks for. So each edit costs
  every other worktree at most one run of that file, and only when more than 256
  names went.

Names of a worktree that is gone stay until one starts alone. A sweep earlier
would need a mark, which would start runs in worktrees that need nothing new.

**`.git` (032-787, 032-1021).** `.git` itself is in the key only by kind: file,
folder, missing. `gitKind: true` in the report says that the test asked for no
more: it only looked if `.git` is there and of which kind (stat, lstat, access,
exists), or listed the root.

A test that asked for `.git` and looked into it has `gitLook` in the report, and so
has one that asked only for a name below it (032-872). Three
things in there can be inputs, each only of a test that asked for them:

- `.git/HEAD` (`ClosurePath::Head`): what `HEAD` says, with the text of the
  `.git` file of a linked worktree. Every such test has it.
- `.git/config` (`Config`): its hash, and that `commondir`, `config.worktree` and
  `reftable/tables.list` are absent, which tools ask for beside it.
- `.git/HEAD^{commit}` (`Commit`, a name that no file has): the ref file of the
  branch in `HEAD`.

Any other look in the folder is one that no key holds: a list of it, another
name, a write, a copy, a command with a name in `.git` as an argument. Then the
run proves nothing, and the text names the look (`unheld`). A key by the branch
alone kept a pass after `git pack-refs` had made a new name in the folder. After
three such runs the file rests until its key moves or somebody asks: at the same
key another run is refused as well (`WorktreeEngine::waits_for_edit`). In a
linked worktree `.git` is a file, nothing is below it, and the key has its text.
So:

- A checkout runs all of them again, `git config` only who read the settings, a
  commit only who read the ref file. A new ref or `git status` runs none. With a
  detached `HEAD` the commit is its text.
- Two worktrees never share such a pass, also not when both are detached at one
  commit: the text of the `.git` file is different.
- The first run teaches the names, as with every new input. The second is saved.
- All of it must have stood still. Here the times and inodes of those files are
  the same from the launch to the judgement (`unmoved::Git`). On a machine the
  report says what they said there. Another branch or commit, no repository, or
  two texts in one run: refused, and the text says which.
- The settings on a machine are never ours: they can hold a password. They are
  what `git init` writes (`MACHINE_CONFIG`), or the run is refused, also when
  they are the same as ours: nothing here tells when they change there. So a test
  that reads `.git/config` gets that text there, and its pass is about that text:
  no remote, no branch. A test that asserts something about remotes has to run
  here. The text is that of Linux: on a Mac `git init` adds `ignorecase` and
  `precomposeunicode`, so there such a run is refused.
- The key says when the repository looks different on a machine (032-1252). For a
  project that runs there (`Environment::elsewhere`, as with an env file that git
  ignores) `Inputs::hash` marks the kind and `HEAD` in a linked worktree, the
  commit where the branch has no file, and always the settings. When the machine
  is switched off or on, who asked for one of these runs once more, and no other.

None of them is watched. The daemon compares them with the key when a hook asks
and at each reconciliation.

So the short way of news that move no key (`keying/nowhere.rs`, 032-1220) asks
for them itself, those that a key has: before it is taken, and once more in the
transaction that gives a key back. After a checkout the news go the long way. The
three names as news go that way too, and no pass is asked to look at one as a
file (`Keying::foresee`).

A `.git` that a test asked for below the root is an absent name like any other.
When it appears, also as a folder, the key moves (`Root::repository`). For the
folder a report with neither field is refused, also one of an older recorder.
Known limits:

- A command that has only `.git` itself as an argument is no look, if nothing else
  asked for `.git`: `rsync --exclude .git` never reads it. So a test that only
  starts `ls .git` is saved, and its key says nothing of what it read there.
- `.git/HEAD` of a repository with the reftable format always says the same. A test
  that finds its `tables.list` is refused.
- A process such as `git rev-parse` is not seen: only the names in its arguments
  are.
- `.git` is a file in a linked worktree and a folder on a machine. A test that
  asserts which of the two it is fails there, and is saved so while the project
  runs there. A run of such a project that takes place here has the key of there.
- A pass that was saved without `.git/HEAD` (by the stable, by a beta before,
  or by CI) is used until that test has run here once. Nothing in an old store says
  which tests looked below `.git`: the recorder left those names out. Who comes from
  stable 0.1.812 runs everything once anyway, so for a test that asks only for names
  below `.git` this concerns stores of earlier betas (032-872).
- Only the reads of Vitest and Jest are seen. Runs of node:test and pytest
  report the files they import, so there a look at `.git` is no input.
- `stat('.git').size` counts as a question for the kind.
- A nested `.git` that was there and later leaves moves no key, as with every
  folder that a test only looked at.

**No change at all (032-784, `scratch/unmoved.rs`).** These stay inputs, but
do not refuse the run that read them:

- A folder in `rewritten` that stood at launch and stands when the run is
  judged, and that git does not track by this name: `mkdir -p` on an old
  folder. The run did not list it (`unlisted`): the report names no listing of
  a folder that the run also wrote, so a run that looked at one and listed it is
  refused. Known limit, as in the stable: a run that only wrote and listed such
  a folder is accepted, and a new name in it does not move the key.
- A folder below an ignored one that the run asked for only by its being there
  (032-1324). The names at launch end at the ignored folder, so the launch looks at
  the folders that the key has as missing there, at most 1,024 (`Launch::stand`).
  One that came during the run refuses it. One that goes later ends the result.
- A name that nothing had at launch, that no pass has looked at yet and that
  git does not ignore, for example `--dir=/tmp/x` taken for a path. The folder
  that lacks its topmost part must have the same times and inode at both ends.
  That proves it for the whole run, whoever writes. A folder that changed less
  than 50 ms before the launch proves nothing, nor does one on a disk that
  counts whole seconds.

**A verified rewrite (032-1136).** A local runner may also report
`verifiedScratch`, a subset of `rewritten`. This is evidence for one run,
not a stored field. The recorded paths and key format are unchanged. Older
recorders, loads-only reports, routed runs and guests get no exception.

- The whole write by the test's own process was its first call of all on the file
  (032-1324), so what was there before said nothing to the test. The folder need not be
  new, and more than one file can have the proof. Followed are `readFileSync`,
  `writeFileSync`, `existsSync`, `accessSync` for no more than being there, `rmSync` and
  `unlinkSync`, and the promise forms. Of the callback forms only `rm` (032-1380).
- Only these keep it when they come before the write: `rm` with `force`, `mkdir`, and
  a look at the folder alone. Any other call can tell by its success or error what was
  there, also one on a folder above, and ends it for the whole run (`tells` in the
  recorder, which also gets each `fs` function that it does not know). What the test
  itself removed or made anew is its own, so later calls there end nothing.
- Each read and each look is compared with what the test wrote, so a change by somebody
  else ends the proof for good: a read by the text that these bytes have in its encoding,
  one of a few known ones. After its own removal the name must be gone.
- No proof: a listing of the folder by the test at any time, `stat`, `lstat` and any other
  call on the file (its mode and times can be somebody else's), a callback form, a stream,
  a worker or a child process, another spelling through a link.
- The write says that its folder is there. So the folder is an input, by its being there
  and not by its names, but for one that the run made new or `mkdtemp` named
  (`Kind::Rewritten`, `lies_in`). If somebody removes it, the test runs once more.
- What Node looks at for a removal is left out only if the test learns nothing by it
  (032-1380, `blind`). `fs.rm` is JavaScript that goes through the public `lstat` and
  `readdir` in the callback and the promise form, and before Node 24 in `rmSync` too. The
  recorder knows such a call by its caller, `node:internal/fs/rimraf`, so a look of the test
  beside the removal still counts. What Node deletes there is written.
  - Blind is a removal with its own `recursive: true` and `force: true`, of a folder that the
    test did not ask for: not for it, for a name in it or for the names beside it, by itself
    or in a process or thread that it started. Without `recursive` the removal fails on a
    folder, so the kind of the path is an input. The options must be a
    plain object of enumerable values (`isBare`): Node copies only those, and a getter or a
    proxy is a call of the test. What such a call does is recorded as the test's. A path
    through a link and a failed removal are not blind either.
  - Blind is also the removal of what the test itself made. Without `force` Node first asks
    whether the name is there, and this look stays.
  - Each other removal is recorded with all of Node's looks. If the test had listed
    something there, the folder is reported as looked at and listed (`shown`), also if
    Node has no look of its own (the native `rmSync`). The run is then refused: a listing of
    a folder that the run also wrote is not in `directories`, so nothing else tells of it.
- For `mkdtemp` the recorder reports only after a successful removal. The folder itself
  may be a rewrite, so it too needs a written parent. A random-looking name alone proves
  nothing. An incomplete recording or two streams for the same test file loses the proof.
- The engine requires git to ignore the name. The tracked, shared, nested
  checkout and link exclusions still apply. A verified regular file with one
  link can stay. A removed name must still be gone at settlement. A new
  ancestor the launch proved missing must still be gone too.
- Cost: the bytes in memory, at most 64 KiB for a file and 1 MiB for a test file,
  never logged. A realpath check after a candidate write and read, and for a look one
  read of the file. Paths in `v` and later revocations in `x` are deduplicated like
  other observations. The ignored check uses the existing git batch.
- Limits: this does not prove that no unobserved native call ran, or that a
  future write will succeed under different filesystem permissions. No
  exemption for a numbered folder the run looked for before creating it.
  Stable saves that. Repeated refusals on one key
  get the scheduler's backoff, not a current result.
- **A module that the test wrote and then imported (032-1196).** Vite reads it in
  the host, so the recorder sees no read of the worker. It tells the time and the
  hash of each whole write instead. The host reports the module in
  `verifiedScratch`, and no longer as a module, if each time that the test asked
  Vite for it the last write before was the test's own, and Vite transformed the
  bytes of that write (`vitest/own-modules.ts`). Not if the test file ran in two
  projects, if another test file of the run wrote, read or loaded it, if it
  imports any file or package, or lists files with `import.meta.glob`, or if it
  is no `.js`, `.mjs` or `.json`: a `tsconfig.json` decides about the others.
  The rules of this list apply as to any other name. A path that stands in the
  test, `import("./out/m.mjs")`, is in the walk, so it stays an input.

**Still refused, on purpose, without this proof** (a failure is told all the same,
at no key, see `outcomes/NOTES.md`, 032-1318)**:**

- **A run that leaves its scratch behind, but for a name by chance. The stable saves it.**
  The next run
  would find what this one left, so its result says nothing about the next
  one. Example: a test expects no `marker`, then writes it. A name from the
  process number or a counter is refused too: one run cannot tell it from a fixed one. The user is told
  "3 runs in a row left files behind that they had made (...)". With a fixed
  name the next run usually settles it: the file then stood before the run.
- A temporary file in a directory the test lists. The listing moves and
  moves back, which looks the same as another process doing it. The stable
  saves this case. The refusal of a reverted listing wins here. It is saved
  in the worktree itself under a name that git ignores (next section).
- A scratch file that already stood at launch, for example a fixed name that
  every run rewrites, unless the test's own process is seen to write it before it
  asks for it. The stable saves these. Whether the run read the old bytes first
  is unknown.
- A routed guest's scratch: nothing here says what stood there. Only names with
  a random part of the run, names in a folder that the run made new and names
  that a load missed count (next).
- An unignored file only a child process wrote. The stable refuses it too.

**A name that a run on a guest made up (032-1220).** A test that makes
`.tmp/case-<random>` in the project taught new missing names in each run on
another machine. They were stored for the test in all worktrees, no later run
asked for them again, and each new set took the keys and the results of the
file. So the queue never got empty, and each round read all names again.

The report says which names hold a value that this process got from `mkdtemp` or
`crypto.randomUUID` (`temporary`). Nobody but the run can have made a name with
that part there, so nothing has to say what stood there. The rest is as for a
run here: git must ignore the name, nothing has its topmost missing part here,
and no other file of the run wrote it. The part above the random one stays an
input, when nothing has it. A random-looking name that the report does not say
this of (of another process, of an earlier run, or of another test) stays an
input, and so does a name that git does not ignore.

**A folder that a run on a guest made new (032-1308).** Most scratch names hold a
time, a process id or a random text of another kind, or are fixed. The report
says in which folders the run's own `mkdir` made something that was not there
(`made`). What is below one is the run's own there as well as here. It is an input
only if the lane reports it. The lane leaves out each new name that git ignores
below a folder that the run wrote (`remote/proof.rs`), as the stable release does.
So a folder that comes here later at such a name leaves the pass. After a run here
it ends it, if the test looked for a name in there that it did not write. The
recorder says it only if

- the `mkdir` succeeded: without `recursive` it made the folder, with it Node
  gives the first one made. A failed call or an existing folder is no word. With
  an object as options and no name as the answer it can have stood there: no word,
  as a look at the object could run the test's code.
- it was `mkdirSync`, `mkdir` with a callback or (032-1329) a promise. A handler on
  the test's promise would hide a failure that it forgot to await. So the test gets
  the promise after it. That one comes a turn later, which shows only if Node refuses
  the call at once: with arguments that are not surely good the folder is no word.
- the test had not written, moved or removed anything at or below the name before
  (another `mkdir` takes nothing away, so of two at once the one that made it counts),
  nor looked there before it started a process: what stood there can have been
  seen and then taken away.
- no other process or thread of the test that was there already touched the name.
- no other test file of the run read or wrote there.
- the name has no link in it.

What a process of the test, a thread, a program such as `mkdir` or a copy makes is
as unknown as before. If another run on a machine wrote in the folder while this one
lasted (`Launch::share`), it counts for neither: it can be the same tree. What a
program such as `cat` read there before, no recorder sees, as anywhere else.

**A name that a load missed on a guest (032-1073).** A test that imports a module
from a new temporary folder names new missing files in each run (032-957), and on
a guest it never got a result. `Listing::launch_there` keeps git's names and the
time of the launch, and reads no disk. After the run `Stood::missing_there` finds
the topmost part that nothing has here. It is learned as for a run here, so both
make the same key.

Only names that a load looked for on its way to a path outside the project
count: the same row has that path in `outside` or in `sought`, at `/` and the name,
or with another ending (`on_the_way`). `outside` has the modules that loaded.
`sought` has each path that an import meant, loaded or not, as the import spelled it
(032-1337). The runner names one only if strictly more of it is there outside than
below the project's root, asked before the test can remove its folder. So `/gen/m.mjs`,
of which neither has a part, stays a name of the project. `sought` serves this
comparison alone: a load that failed gets nothing else that `outside` brings (032-880).
It takes no other read away. Where a link on the way leads back into the project, that
file is a read in `paths`, beside the missed name and not for it. In Vitest the name is relative to the project's
`resolvedConfig.root`, not the test directory or the worktree (032-1099).
Only the comparison drops that prefix. The proof and the learned missing part
keep it, so a later `app/tmp` invalidates the run in `app`.
Any other missed name of a guest, `./x.mjs` or one
in the project's own `tmp`, is refused once, as before: somebody can have made it
there for a moment, and only the names that a run has in its key speak for that.
`outside` has real paths, so where the temporary folder is a link (`/tmp` on a Mac)
only `sought` fits. If the run asked for the topmost part in another way too, or listed
the folder that it would be in (`Own::asked`), that part must be in the key first.
What else proves it:

- The report says that a load missed the name and that nothing else asked for it.
- The lane's proof of the guest has every name in `paths`, and one that is there
  after the run and not here refuses it.
- Here nothing has the topmost part when the run has ended, nor when it is judged.
- Each folder above that part was here at the launch: git named it or something
  in it, or the folder that it is in has not changed since. Another one, a file
  or a link there refuses the run, as does an ignored name that has gone.

The rest of a launch (own scratch, unmoved folders, `.git`, the watch) says
nothing of a guest and is not used for it. Known limits:

- The guest's proof is of files: a folder that the run left at a missed name there
  is not seen. As before, for a name that an earlier run had learned.
- An empty folder that git does not ignore, in one that changes all the time,
  refuses the run: git never names it.

## A file that a run did not find (032-566)

A look before and one after a run do not see a file that was there only while
the test asked for it. The folder it is missing in does: its inode and times
change with its names, also when a name comes and goes again, and nobody can set
the change time by hand. In a folder where other names come and go the watch can
say it of one name (032-1013, see the notes of the outcomes). For the others
`Folders::absent` is true only if all of this holds:

- Nothing has the name now. The nearest folder above it that is there vouches
  for it, reached without a link.
- That folder has the `Stamp` it had at the launch.
- No other folder stood in its place for a while: of it and the one above it, one
  is as it was at the launch, and so on up to the root.

What the launch did not read, or what had changed just before, has no stamp and
proves nothing: a folder of too many entries, one in an ignored folder,
times in whole seconds. Any other answer costs a second run, as before. If the
watcher lost events, the engine bars the whole run before it comes to this.

## The folders of a run (032-566)

The first run in a new worktree lists folders that its key does not name. Its
result is worth keeping if these had the same names all the time. The proof is
that of a missing file, and `Folders::stood` asks for more:

- The folder is there and can be read.
- Git lists each file in it, and a file below each folder in it. So an ignored
  entry, an empty folder and a nested repository refuse it.
- The stamp is compared after its names are read again.

A recursive read names every folder below it, each judged on its own.

## The worktree itself, listed by a test (032-910, `top.rs`)

A key has the names in the worktree itself as it has those of any folder, but
without `.git` and without the names that git ignores: tools and tests make and
remove such entries there all the time. Those that come or go start no run,
refuse none and do not move the key. For all other names the rules are those of
any folder. `Listing::top()` has the names of the last look and `moved`, which
counts the looks that found them, or the kind of one, changed. A run whose
`Selection` and `Current` have the same `Stamp` had them still throughout, also
if it is the first run that reported the listing.

- A name counts as ignored if `git status` says so and it is no tracked or
  untracked member, nor a folder above one. Of names that git has no word for
  (an empty folder, a pipe, a name that is gone) `git check-ignore` is asked, as
  a file or as a folder: a rule can be for folders alone.
- An entry that came and went between two looks, or that was moved away and is
  back, is in no listing. The watch tells each such entry with its kind
  (`Watch::entries`), ignored or not. If the times of the folder moved and it
  tells none, or it may have lost one, the names count as moved. So they do if
  the times moved while more events wait than the next batch has room for
  (`Entries::more`): with all of them read, a busy folder would cost a look at
  everything each time (032-762). On macOS it
  never tells one, since the system names a change later: there ignored entries
  refuse a run too.
- The watch tells an entry once. A look that fails because somebody wrote gives
  back what it was told (`Watch::return_entries`, 032-1385), for the next one. To
  call the names moved after each such look ended the runs and the listing of every
  test that lists the root.
- A glob of a module, the runner's settings and a walk list the root with all
  names, as before: a glob loads ignored files too. If a file has both, its key
  has the full list alone.
- `ci record` gives the names to the reader (`squeal-ci/src/withheld/evidence.rs`),
  which leaves the same ones out. `ci select` compares commits, so a tracked name
  that a rule ignores counts there, as it does here.

**Not noticed**, and accepted, as in the stable:

- An ignored name that comes or goes in the worktree itself, also if the test
  looks for it in the listing. Below it, folders are as before: 'out/' that a
  test lists is an input with every name in it.
- `readdirSync(root, { recursive: true })` names no input for the root's own
  entries: `.git` is below it, and a tree with that in it gets no result (032-530).
- node:test in CI (`ci record`) reports no listing at all.

After three runs refused only for such names the file rests, and another name
wakes it at most once per rest (the scheduler's notes, "032-910").
