# Accepting a run (032-53)

## 032-54: engine calls

Use one `outcomes::Outcomes::new(worktree_id, TempRoots::new(&roots))` per
registration. Supply that worktree's temp path, real spelling and `/tmp`.
Keep it with one `revision::Ledger`, path table and disk source. Path ids
and scheduler run numbers are local. Never replace just the ledger.

1. Intern test paths. Before starting any runs, `seed(&ledger, &file, known)`
   restores the last acknowledged `Known` for that file. Keep its original
   `Provenance` and fingerprints. This is a trusted **worktree snapshot**,
   not a route to import arbitrary hits from another worktree. `known` reads
   the last acknowledged observation. It is not necessarily current: require
   a nonempty `Some(key)` matching today's complete key and respect pending
   work and holds. `forget(&ledger, &file)` invalidates a delisted file,
   including any in-flight result.
2. Before submitting a tier, call `start(tier.id.0, run_id, &ledger, files)`.
   Use the same `run_id` string as `Session::run`. The scheduler number must
   increase on **start**, not completion. Never use a host call id as the
   sequence. Each `Selection::new(TestFileRef, key, inputs)` takes the full
   content key and `Vec<PathId>` of all its file inputs, including the test,
   setup, declared, runtime and known absent paths. Not directory markers.
   Start rejects missing test bytes, unknown ids and duplicate selections.
   Do not submit incomplete keys or focused selections.
3. Correlate each wire handle with that sequence. Drain events. Supply the
   terminal report unmodified, not a file-ended event or cancellation ack:

   ```rust
   let batch = outcomes.finish(
       tier.id.0, Completion::Report(&report), &ledger, &mut disk, now_ms,
       |file| current_key(file).map(Current::local),
   )?;
   ```

   `current_key` must revalidate the whole key including non-file facts
   (environment, install, policy, listings) and ownership of the selection.
   Return `None` for a gone, superseded or unproved selection. A missing key
   gives `Stale`, and so does a different one unless the run grew it ("A key
   that grew"). Feed growth in `observed` and `environmentObserved` back to
   keying before this call. A new read outside
   the selected inputs, a rewrite, a directory observation without a listing
   barrier or runner withholding gives `Unstable`, never a current result.
   The engine here checks every selected input's `moved_at` against the
   selection epoch and stages one additional disk pass over the union of
   inputs. It does **not** apply this stage. Reconcile before retry. A disk
   error leaves the flight intact. Retry boundedly or finish it as `Lost`.
4. `Completion::Cancelled(Option<&Value>)` and `TimedOut(Option<&Value>)`
   still take the final partial report when available. `completedFiles`
   certifies whole files, even in a composite crash. A listed file also
   needs actual results, a file error or an explicit module skip. No partial
   check list from `focused` counts. Use `Lost` for a lost host without a
   report, `TimedOut(None)` for its timeout and `NotStarted` for admission
   failure. Finish every flight once, including failed submissions.
5. Only `Decision::Accepted` maps to scheduler `Report::Accepted`. It
   includes failures and skips. `Unstable` maps to `Report::Unstable`.
   Omit `Cancelled` and `TimedOut` files so the scheduler can requeue or
   split. Use `Report::Unknown` for other terminal misses. A superseded
   file is no longer running this sequence and scheduler `finish` ignores
   it. Map `End::TimedOut`, `Cancelled`, `Lost`, `Completed` directly,
   `Crashed` and `Invalid` to scheduler loss. Only a **pre-submit** failure
   uses scheduler `End::NotStarted` for immediate rollback. A runner's
   `notRun` or `startupFailure` also gives outcomes `NotStarted`: handle the
   reported block, not a tight admission retry. Never synthesize file results
   from a global setup. For Vitest (032-1177), `ResultBatch.setups` records
   the selected projects' separate worktree checks. A failed owner stays
   unknown. Only siblings interrupted by that owner are a cancelled tail.
   Starting that project again clears its failing setups even when the tests
   then time out. The writer compares against this worktree's previous rows
   in the run transaction, including across restart. No setup has a file key.
   When the files run again: scheduler notes, 032-1415.

## Wave 6: one atomic batch

`finish` returns `io::Result<&ResultBatch>`. Until `ack(seq)`, `pending()`
retains the batch for retry, `known` is unchanged and no other start, finish
or forget can commit past it. On rollback resubmit that batch, not the run.
On ambiguous commit restore a fresh snapshot. Serialize ledger and result
writes in engine order and expose transitions only after success.

- `run` names the worktree, actual run id and selected revision, commit and
  dirty bit. `at` is the recorded-at epoch ms. `revision` is the revision at
  completion, used for transitions. They differ on unrelated edits.
- `files` are in selection order. For `Accepted` only, replace the file's
  results at `key` with `states`, using `result_location(state)` for the
  result and `state.location` for known state. Failure text by check is
  `failures[&state.check].text`, including id and ordered errors JSON. Do
  not convert UTF-16 to TEXT before computing these. File errors add the
  load or after-tests phase before projection, as `scheduler/records.ts` does.
- Write nonempty `states`, `retired` checks and `transitions` together.
  Unknown states have **no result key**. An empty states vector means no
  replacement, not a deletion. A missing file with no known checks has only
  a decision. A completed, unfiltered node:test file or a confirmed empty
  pytest collection earns a file pass (032-915). A module skip without
  known or fallback tests records a file
  skip, never a lone pass. No delivery, peer healing, shared-store lookup,
  timeout splitting or retry counters live here.
- Remote execution is not provided here. Require independent input proof
  before using `Selection::on_remote(machine)` with matching report identity
  and `Current::verified_remote(key, machine)`. `fileRemotes` takes precedence
  over `remote`. A machine name alone, a core override or an unmade runtime
  input cannot certify this key. No alternate-key storage.

From `rust/`: `SQUEAL_NODE=$(command -v node) cargo test --locked -j 2
-p squeal-engine --test outcomes -- --include-ignored` includes a real
node:test failure from the checked-in host. The ordinary tests use scratch
files, the real ledger and ordered reports with deterministic times.

## Local directory evidence (032-51 integration)

Use `keying::Index::selection` and, on a fresh rekey after a full acknowledged
completion pass, `Index::current`. Each reported directory must have the same
interned id and names digest at both ends, including root. A recursive read
needs that of every directory it can reach (032-523), including the ones no
ledger file names. Its root is in `FileKey.trees` at both ends only if the
listing followed the whole tree, and the listings of the two keys must be
equal (032-530). A directory made later is then in one of them, or moved its
parent. If the key of the start had each of these folders, but not the root in
`FileKey.trees`, the same holds (032-1309): the store does not say that a read was
recursive, so each such test ran twice after an import, an update from the stable
release and each start. Neither way sees a mount over a folder that is gone
before the end, or names only on a test machine (032-1107). A key that grew has
the root from the key at the end (032-566), but not if the tree has a link: that
can have led to another directory at launch, whose names Node lists too, and no
listing says so (032-1220).
A guest's reads follow the same rule, after the lane's tree proof
and the machine comparison. A completion pass that finds nothing to accept
does not advance the epoch: `verify_tier` then certifies the published index
with `Current::unmoved`. Without that, or a later epoch, there is no proof.
Ordinary constructors supply no listing proof. Rewritten reads remain
unstable, except the run's own scratch (below). For each running file remember **every** intervening
`Impact::listing_readers` hit, including an equal-names move and a revert.
On any such hit or a lost observation return `None` instead of `current`.
Same digests alone cannot prove stability. See `tests/keying/accept.rs`.

## A key that grew (032-671)

A run often reads files that its key did not hold, so the file has a new key
when the run is judged. The result is stored under the **new** key, as the
stable does, when all of this holds:

- The two keys differ only in the files and folders they name:
  `Selection::grown` compares the environment, the dependencies, the runtime and
  every other segment (`FileKey::loose`). Each input of the old key is one of
  the new, and the new one has each listing of the old one as it was.
- Each folder that only the new key lists had the same names from before the run
  until now (`listing::Folders::stood` here, 032-566, or the launch view for a
  guest, 032-1106).
- Each file that only the new key has as absent was absent from before the run
  until now (`listing::Folders::absent`): the folder it is missing in vouches for
  it. A look before and one after the run do not see a file that was there only
  while the test read it. The folder is not asked about a name of which the watch
  says that it never came (next section).
- No input of the new key moved since before the run: `moved_at` is not after
  the run's epoch, and the last look at the disk covers these inputs too.
- On a guest, the run itself named each new file, so the lane's proof held it.
- The run would be accepted if the new key had been selected.

It cannot give a wrong pass. The new key claims the contents of its files, and
all of them stood from before the run to its end. A first look at a path counts
as a move, also when nothing is there: nobody can say what the run saw. So a
file that no key and no listing held before the run, an ignored one for
example, still costs a second run. So does a folder that nothing vouches for,
including a first observation. With anything unproven the outcome is `Stale`
as before, and the file runs again.

For a guest, `Listing::launch_there` keeps only flat, named, non-ignored
folder digests from the selected epoch. `accept_pass` strikes out each moved
view until judgement, even if its names later come back. Only a file reporting
that directory may gain its matching digest. A new recursive walk, a newly
absent file needing proof or a lost watch still costs a retry. As for an
already keyed listing, the guest proves file blobs only: neither path sees a
transient change to the directory on the guest itself.

An absent file is an input, but no part of the key. A run that asked for one that
the engine knew to be absent, because another test asked before, has the **same**
key and more inputs. The same proof stands for it. Without the launch look
(guests, node:test) it is refused as before; if the key grew by other files too,
such a run is accepted without this proof, which is a gap from before. Adding a
guest listing alone does not count as growth for that exception. On a guest
the names that a load missed on its way to a module outside the project need no
such proof (032-1073, the listing's notes), unless the run asked for or listed
their topmost missing part too.

`FileOutcome.key` then differs from the key the scheduler sent: the engine
settles the scheduler's entry at the new one. Constructors without a key index
compare nothing, and need equal keys.

## Names that never came while the run lasted (032-1013)

Many tests make a project in one shared folder, `test/fixtures/x/.tmp`, and Vite
looks there for `.postcssrc`, `package.json` and so on. The names in that folder
change all the time, so its times vouch for nothing, and each such file ran twice.

On Linux the watch tells of each name that comes, while the call that makes it
still runs, and says when it lost one. `Launch::watched` asks it when the run has
ended and nothing of it is saved. `Report::never` keeps the names that the ledger
has as absent and that nothing has now, reached without a link.

**Invariant:** a name that nothing had at launch, that never came since, and that
nothing has now was missing at each moment of the run. So it does not matter who
looked for it, or whether the report names the look: a shell, git, native code, a
process that was killed. A name that came for a moment gets no such word, also if
no reader saw it.

The watch says nothing, and the folder is asked as before, when:

- it lost an event, there was a time without a watch, or more events wait than one
  look reads;
- the folder, or one above it, was not watched since before its names were read at
  launch, or moved, or another one stood there. New rules are no gap: the new
  subscription stands before the old one is read to its end;
- the system refuses a watch (`Watch::limit`), or this is one more ignored folder
  than the 256 that are watched for this;
- the disk is none that only this kernel writes to (`came.rs` has the list): on a
  network or shared one another machine makes files without an event;
- the name, or a folder of it below the worktree, is not plain ASCII, or such a
  name came anywhere in the worktree while the run lasted, or stood in the same
  folder at launch. ext4 with `casefold` and ZFS with a normal form take two
  spellings for one name, and an event has only one of them;
- it is macOS, which tells of a name later. A guest has no launch.

A run that finds the shared folder itself missing at launch, as the first one in a
new worktree can, runs once more: the folder came.

**Not done:** believing what the run says of its own looks. The review
found readers that no report names (`realpathSync.native`, `fs.watch`, a killed
child, git, a shell), each with a saved wrong pass.

## Check identity at acceptance (032-64 repair 1)

Within one file, D5 identifies tests by the UTF-8 TEXT spelling of the
name. Two different lone surrogates, or one and a literal U+FFFD, can
have the same spelling. Check the final set **after** expanding file errors:
a known test that did not run can alias one that did. Seeds must satisfy
the same constraint. Keep exact JS names for comparison and persistence.

`Decision::NameCollision` settles just that file as scheduler `Unknown`.
No keyed result, failure text, retirement or transition. As with other
unknowns, previous checks become keyless even on a same-key rerun; without
previous checks only the run is recorded. Do not retry this as input churn.
The paired `squeal-daemon --test results` live case uses the registration
owner, bundled node:test and scratch writer through collision and recovery.

## Seen, and kept as no result (032-875)

A test file that imports a path behind a linked folder has a key with
`outside` set, and
no result of it is saved. Its run still ends `Decision::Seen` where another
file's ends `Accepted`: the states and transitions are recorded, with no key.
So the store has no result row, `known` stays keyless for this daemon and
every later one, and the scheduler hears `Unknown`. A run whose own inputs
moved is refused as before. Reads that no key covers are not looked at: there
is no key for them to make false.

## A failure with the run's own writes in doubt (032-1318)

A test that fails writes a picture or a log into a folder that Git ignores and
that stood there before. If it also looks at that folder, nothing here can say
what of it was there at launch, so the run gives no result. The stable release
takes such names for no inputs at all. Here only the failure is told: `Seen`, at
no key, with the names of `doubt.rs` left out of both keys and of the report:

- a file that Git ignores, below a folder that the run wrote;
- a folder that Git ignores and that the run listed or made again, whoever wrote
  in it. A shell, or a server that the setup started, reports no writes;
- a file in any folder that Git does not track, if the report says that the test's
  own process wrote it (`rewritten`, 032-1196). A test that writes a module and
  imports it is the usual case. Before, nobody heard of its failure if the folder
  is not ignored: the file is an input that moves with each run.

What else the run loaded as code is never in doubt, also if no key had it before:
`modules`, `direct`, and for a runner that reports its modules as plain paths
(`keying::loads`) each path. A child process that only says it read a module, and
not that it loaded it, looks like one that read a picture. Then the failure can be
of the old file, and the next run tells the repair. Stable does the same.

Only the failures of such a file are told (`FileOutcome::only_failures`). A test
that passes, is skipped or is not there can be so because of a file that somebody
else has changed since. It is `Unknown`, and no earlier failure of it is called
fixed or gone. So this is the one batch file whose states are part known and part
`Unknown`.

All else must be as sure as for a result that is saved. So an edit of a source, a
file that Git does not ignore and that the test did not write, or an ignored file
elsewhere still refuses it, and a PASS is refused as before. A file that Git
tracks is a person's, whoever wrote it last. A name is ignored if the last pass of Git said so
(`Listing::git_ignores`): one below no ignored folder that is gone by then is not.

Such names also move the key while the run goes on. `assembly/by_run.rs` marks
the file (`Flight::by_run`) instead of barring it, and the scheduler does not cut
the run (`Work::by_run`). Any other move bars it as before. While the run goes on
only an earlier report can say that the test writes a file that Git does not ignore
(`Keying::rewrites`). The run's own report must say it again, or `doubt.rs` leaves
the name in the key and the run is refused.

Somebody can change such a file after the test wrote it. Then the failure can be
one of their text. It is told at no key, and the next run writes the file again.

Two cases stay silent, in stable too. Vitest itself drops a run in which it heard
that a module was written again with the same bytes, or that it was removed. And for
`import('./gen/m.mjs')`, with the name in the source, no report says who wrote it.

The key moves with each run that leaves a new name, so such a file runs three
times and then rests, as one that is refused does. A pass goes on to hours
(032-1324, the scheduler's notes), a failure never does.

**When such a failure is a known one (032-1333).** `seen_at` is the key that the file
had when the run ended, and the failure is known while the file has it. But that key
has what came during the run too. So it is given only if all that the run read was the
same at both ends: the same test as above, with the names left out that the test's own
process wrote (`rewritten`, `made`, `unlisted`) and nothing else. A folder that the
test listed, and a file that it read and nobody saw it write, stay in.

A file that the key already had, and that the test both wrote and asked for, stays in
too unless the recorder saw the write come first (`verifiedScratch`, 032-1324): the test
can have read what somebody else wrote there. In the very first run of a test file no
key has it yet, so there its failure is known all the same.

A program that the test starts writes such a file in each run. Nothing tells it from
somebody else who repairs the file meanwhile. So that run gives no `seen_at`, and the
next ones decide: if the same names moved during two runs in a row and both failed
alike, the runs move them (`doubt::Moving`, only in memory). A name that is new to the
key has no first state, so it counts from the run after.

Limits: two changes by somebody else, in two runs in a row, to the same file that the
test reads, look like a program of the test. And a program that writes under a new name
each time never gives a known failure: `squeal run` answers with it after its three
runs, and `squeal status` has it under "Earlier failures".

A file behind `outside` gets no `seen_at`: no key tells of an edit there.

## The run's own scratch and rests (032-526)

`own_scratch(seq, scratch)` hands a flight the paths `Listing::scratch`
proved absent at launch, per test file. Call it before `finish`, and `finish`
after the completion pass: it looks on disk again. A path of which nothing is
left counts as no input in every field of the report. One that the run left
behind refuses it. All other rules hold:
a rewrite, a new read or a moved listing outside that set is still refused.
Without the call nothing is scratch.

After three refused runs in a row the next run of a file waits (032-585, see
the scheduler's notes, which alone counts). `rests(seq, files)` names the files
that rest if this run is refused, with the count and the time of the next run.
Call it before `finish`. Such a refusal then carries an `Unknown` state for
each known check of the file and one for the file itself, also when the key
moved during the run: no old result stands for the new key. Its summary names
at most three paths, why, and when: "inputs changed during 3 runs in a row
(...)" or "3 runs in a row read paths no earlier run had read (...)", both as
in the stable, or "3 runs in a row left files behind that they had made (...)",
each with "; next run not before 12:34:56 UTC" or, in a manual or commit group,
"; it runs again only [at the next commit or ]when you ask (`squeal run
<group>`)". The decision stays `Unstable`
or `Stale`.

## When the memory runs out (032-891)

`squeal_wire::memory` makes each runner host, run and lint process count as half
of the memory larger, so that the kernel ends it before the daemon. The kernel
counts such ends in `/proc/vmstat` (`oom_kill`), for the whole machine and all
its containers. `Words::starved` says that the count moved during a run here.
Nobody can tell if it was a process of the run:

- A file without a result is `Unstable`, so it runs again and rests like any
  refused one. Its reason names the memory.
- A failed file runs once more at once. The second result counts, whatever the
  counter does then. A real failure on a machine with regular ends costs one run.
- `node --test` reports a file whose own process was ended as failed, and names
  the signal. With SIGKILL such a file is one without a result. If the counter
  did not move, the file has failed: it may have ended itself.
- A pass stays.

Known limits: a program such as earlyoom, and a run on another machine, are not
in this count. A daemon at 1000 already has no room above it for its children.
The processes in a Docker container are not children of the daemon.
