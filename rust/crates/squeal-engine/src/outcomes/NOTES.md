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
   Return `None` for a gone, superseded or unproved selection. A different
   or missing key gives `Stale`. Feed growth in `observed` and
   `environmentObserved` back to keying first: see "A run that read more".
   Another new read outside the selected inputs, a rewrite, a directory observation without a listing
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
   reported block, not a tight admission retry. No global setup synthesis.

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
  a decision. A module skip without known or fallback tests records a file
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

## A run that read more (032-566)

A first run in a fresh clone nearly always reads more than its key names,
mostly names that are absent. Keying learns them before the run is judged, so
`Current` can hold a key that names them all. The run is then judged at that
newer key and kept under it (`FileOutcome.key`), with no second run, if:

- everything the selected key names is unmoved, as for every run;
- the newer key names all of that and more, and says the same beside its files
  (`Frame`: environment, installed packages, runtime files). An input of the
  runner's own start is part of the environment, so it needs another run;
- all the run read more stood unchanged from before the launch until now;
- the last look at the disk covers these paths too.

Nobody looks at the disk while a run is on, and a file can come and go in that
time. So the ledger's word is not enough, also for a name it knew as absent:
`listing::Still` holds the times and inode of each directory at the launch,
which a name that comes or goes changes. An absent name needs that proof of the
directory it is missing in, and a folder the run listed needs it of itself. A
recursive read adds every folder below it, each judged on its own.

A file that is there must be one the ledger knew at the launch. The last look
compares its size, times and inode, so other bytes for a moment show. Another
folder in the place of one above it for a moment does not show there: that
folder, or the one it is in, must be as it was at the launch.

Times in whole seconds prove nothing. The clock of the disk ticks every few
milliseconds, so a directory can change in the tick it was stamped in and look
the same. What a test could read stood longer than that, and going back is a
change of its own.

Any doubt means `Stale` or `Unstable` and another run, as before. That is so
for a file git ignores, an edit during the run, also one that is taken back, a
file that appears after the look (001 wave 12d, B1), and all that a run on a
remote machine or of node:test read more, as nobody looks at the directories
when it is launched.

The scheduler has the file in its queue for the newer key; `settle_grown` takes
it out.

The same holds for a run of a first part (032-560): the next first part holds
the newer key, and the listing of the rest makes that key again. A look that
fails and is repeated (032-573) proves nothing. The directories at the launch
stay with the flight until a look succeeds, so they answer for that time too.

## Local directory evidence (032-51 integration)

Use `keying::Index::selection` and, on a fresh rekey after a full acknowledged
completion pass, `Index::current`. Each reported directory must have the same
interned id and names digest at both ends, including root. A recursive read
needs that of every directory it can reach (032-523), including the ones no
ledger file names. Its root is in `FileKey.trees` at both ends only if the
listing followed the whole tree, and the listings of the two keys must be
equal (032-530). A directory made later is then in one of them, or moved its
parent. A guest's reads follow the same rule, after the lane's tree proof
and the machine comparison. A completion pass that finds nothing to accept
does not advance the epoch: `verify_tier` then certifies the published index
with `Current::unmoved`. Without that, or a later epoch, there is no proof.
Ordinary constructors supply no listing proof. Rewritten reads remain
unstable, except the run's own scratch (below). For each running file remember **every** intervening
`Impact::listing_readers` hit, including an equal-names move and a revert.
On any such hit or a lost observation return `None` instead of `current`.
Same digests alone cannot prove stability. See `tests/keying/accept.rs`.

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

## The run's own scratch and giving up (032-526)

`own_scratch(seq, scratch)` hands a flight the paths `Listing::scratch`
proved absent at launch, per test file. Call it before `finish`, and `finish`
after the completion pass: it looks on disk again. A path of which nothing is
left counts as no input in every field of the report. One that the run left
behind refuses it. All other rules hold:
a rewrite, a new read or a moved listing outside that set is still refused.
Without the call nothing is scratch.

The scheduler gives a file up after three refused runs in a row at one key,
as in the stable, or four at one revision whatever the key (032-530). Only it
counts. `last_tries(seq, files)` names the files whose refusal ends their runs
(`Scheduler::last_try`). Call it before `finish`. Such a refusal then carries
an `Unknown` state for each known check of the file and one for the file
itself. Its summary names at most three paths and why: "inputs changed during
3 runs in a row (...)" or "3 runs in a row read paths no earlier run had read
(...)", both as in the stable, or "3 runs in a row left files behind that they
had made (...)". The decision stays `Unstable` or `Stale`. A run during which
the key moved gives no reason: its state would belong to the old key.
