# Results and trusted local history (032-64)

## Journal (67)

- On `Write::Results` call `results::capture(&engine)?` outside the
  transaction. It requires `pending_run()` and returns an owned, cloneable
  `Captured` or an I/O error. Keep it with the token and incarnation. The
  selected files are `batch.files` in order, even for cancelled or lost
  runs. The epoch start and log path come from 72. This records the path,
  not the contents: the engine removes its scratch on ack. No scheduler or
  path id crosses the boundary.
- `results::apply(tx, &captured)?` and the learned merge belong to one
  main-store job. Return its `Vec<Notification>` only on commit. Each has
  the transition id, worktree, completion revision, time, file and engine
  `Transition` (including both fingerprints). A notification is not a
  currentness claim. Ack once. Discard notifications on rollback or
  ambiguity. Retry unchanged only after certain rollback. A duplicate
  `runs.id` is a constraint error, not success or a retry signal. No reuse
  of registration prefixes across restarts. On ambiguity or failed ack,
  stop producers and fence before reseeding. No delivery or view writes.
- In **every** inventory transaction, after 63 installs the new keys and
  environment hashes, call `results::reclassify(tx, worktree, &delisted)?`
  with 63's `Vec<TestFileRef>`, even when empty. Replaces derived validity
  and pending phase per `state/derive.ts`. A NULL key cannot match. A
  delist removes local states and the file witness, not checks, transitions,
  runs, keyed results or peer history. Also merges the current descriptor's
  `runnerName` into the frozen `runners:<worktree>` project map. This is
  **not** evidence of what executable launched a historical run.
- `seed.known = results::load(tx, worktree)?` in the same snapshot as the
  ledger and learned sets. All SQL calls take `&rusqlite::Transaction` and
  return `rusqlite::Result`. Propagate errors, rolling back the whole job.
  No transaction waits on the engine. No writer thread, retries, or opens
  here. D5 schema only. No live-store writes.

## Why the extra evidence

A worktree's `known_states` has neither a result key nor a run id. Inventory
B can commit before B runs. A peer can replace shared results for A or B,
even with the same checks, verdict and recorded time. Neither table proves
which key produced the local observation. Only a nonempty accepted set
replaces the file's keyed results. Unknown states have no key. A terminal
batch with no state delta writes just the run for that file. Replacement
retires absent checks by diffing the whole local file, even after a restart
that could not trust the old set. State upserts preserve birth marks.

One scratch `meta` entry per observed file, `dev.results.` plus the JSON
triple `[worktree,project,path]`, records the accepted key or null, producer,
remote, report order by check id, and only the exceptional JS strings that
SQLite TEXT cannot carry losslessly. The SHA-256 binds that evidence to the
file, the original run row and the complete ordered projection of local
state rows and check identities, excluding only derived classification.
A changed run, missing failing sibling, extra check, or damaged witness
withholds the whole file, and so does a row that cannot be decoded. The other
files are not affected. `Journal::start` logs how many files that was. A
withheld file has no known result, so the engine runs it again. SQL errors
can fail the snapshot.
Reclassification verifies the same evidence without building a state tree.
The digest guards consistency, not a hostile writer. It is not a TS key.
A verified historical key stays historical until the engine independently
validates all inputs and matches it.

## A result of another worktree (032-318, 032-649)

A listing asks `dormant::lookup` for the files whose key it moved and that
have no own result at the new key. A hit needs the other worktree's whole
witness at that key, so it must still be that one's last result of the file:
once it has moved on, the test runs here. `dormant::adopt` checks again in the
inventory transaction. An own set at the present key stays. So does one
without a proof if it holds a failure, or if what is stored holds one: a run
here says which is right. Any other set without a proof gives way (032-1223).
The stable release rewrites all rows of `known_states` and not the witness,
so after a way back to it no file could take a result that was stored at its
exact key. An older one is replaced, and its failed checks that pass now
write `fail-to-pass` in that transaction, at this worktree's revision. The
adopted set then has the present key, so no later listing writes them again.
Only an adoption touches `last_used_at`, in the same inventory transaction,
by key and run, once the previous use is more than an hour old (032-1133).
It moves the result in the size queue, not its `recorded_at` age. The read,
a rejected adoption and reclassification of a retained key are not hits.
Another worktree's failure is run here before it counts, by the human's
ruling of 2026-10-09 (001-170). At a first
listing the engine owes that run, as it owes a predecessor's `queued` row, so
it is made where a start looks up only too (032-651).

This worktree's own earlier result (032-655), after an undo, a stash or a
branch switch, comes from the `results` rows at the key instead: the witness is
of its last run only. The rows name their key and run, and an accepted run
replaces a file's whole set, so `stored.rs` takes a set only if it is whole and
of one run of this worktree. The rows cannot show that they are whole: stable's
clean-up keeps the newest result of the main worktree for each check, not for
each set, so an old set can lose only its failure while the file's own row
stays. So the run's row records it: beside the file's name in `runs.test_files`,
`sets` has a digest of each set that the run stored for that file, over the key
and each row's kind, name and outcome. It is written with the rows, read with
them, and lives as long as any result names the run. No row has a new column or
table: TypeScript and older betas read only the name there. What they write names
a run without `sets`, and a copy to another key has another digest, so none of these counts and the test runs. A run that was
refused or cut stores none. An own failure stands too, as in the TypeScript
daemon, and each change is told once. A forced run (`--force`, a
retry) is not answered from the store. Local pytest and containers ask as well
(032-736).

A request that forces nothing (`run --all`, `--fast`, `run <group>`, also with
paths) looks here first (032-1024), as `Ledger.settle` does in TypeScript.
Another worktree can have passed since this one listed last, and nothing would
list it again. `Explicit::Stored` reads the store once for all files without a
result at their key that do not run now. Only with a hit that counts here are
those files listed once more, and that listing looks up and adopts as above:
what is gone by then runs here. Without a hit nothing is listed. One look for
each command, before it selects, so what it takes counts as already current.

An import (032-719), by `squeal import` or a stable daemon that fetched it from
CI, has no run: its rows name `import:<id>` as worktree and run. `imported.rs`
takes such a set as a pass if all rows are of that import and time, none is a
failure, `imports` has the import with our key format (written last, so it ended)
and `import_files` has this file at this key. The look-up starts at the file's own
row.
No digest is needed: an export leaves out each file with a failure, so a row that
is gone hides none, and an import never writes beside other results of a key. Each
run replaces the file's own row, so what a failed run left of an import lacks it.
In a witness the import's row stands for the run's. When `imports` changes, the
next forced snapshot has the files without a result listed and looked up once
more (`look_again`), also where a start looks up only.

Another worktree's pass comes from its rows too, once that worktree has run
another state (032-657): its witness is then of the later run. The set must be
whole and of one run, as above, and `runs` must have that run as completed. A
failure in the set needs the witness and a run here (001-170).

Tests that run on another machine ask in the same way (032-663). The install in
the key is always the one here. Where the Node in the key is the one here too,
the key says all that a pass here needs: its result stands before the machine is
connected, and also where it is lost, refuses, or has another environment
(032-1340). Always so with `match-local`. Where the key has the Node of a
machine, nothing is taken before the connected machine has shown an equal
environment and install (`Lane::install_matches`). A key with an input that the run makes, or with
imports that are not known whole, still needs its run; so does remote pytest.

Stable's clean-up can also take the run behind a result that the engine still
shows: another worktree ran the same failure since, so the shared rows name that
run. The witness then proves nothing. Each forced snapshot (`check_shared`)
asks which runs of the engine's results are gone. Those results stay known, so
the same failure is no news, but are current at no key, and a file that was
current is owed a run, also where a start looks up only (032-764).

The run and accepted results carry the **selected** revision. Transitions
and unknown observations use the **completion** revision. D5's run ends
are `completed` (including cancellation, as in `not-run.ts`), `timed-out`
and `crashed` (including loss, invalid and not started). Only per-file
acceptance is evidence. D14 fingerprints, original failure ids and ordered
errors come from the engine before any lossy SQLite TEXT conversion.

## A second look at a new failure (032-904)

Spec 001 D6 (001-171): a failure is told at once, and its file runs once more
by itself. A pass replaces it (`fail-to-pass`, flaky note), another failure
confirms it and is no news. `again.rs` judges before the rows are replaced:
new is a check that was no failure here, and had none at this key. So a
failure of another worktree that this one confirms is not new (001-170).

Not again: a run that somebody asked for, the second look itself, a key that
had one, a file of a named group (unless only the file failed, after all its
tests passed; `rerun-first-failures` keeps that error for `why`), and none of
more than 8 of one run, which leaves a note. As in TS the 8 count one run, and
an edit's runs hold `runner.tierSize` files, 4 by default. So a break of many
files by an edit is looked at again all over, there and here. Only a backlog
run is large enough for the limit.

`reruns:<worktree>` is TS's row: one entry a file, the key and whether the
look is still to come. It is written with the result, so no crash loses it,
and the next start owes the pending ones, also with a lookup-only baseline.
Any later result of the file ends it. TS also ends it when the key moves; here
the engine only drops it, so after a restart a file that is back at the key
gets its look after all.

## Proof

From `rust/`, with `SQUEAL_NODE` and `SQUEAL_PEER_NODE` set to absolute
22.19.0 and 26.13.0 executables, then reversed:

```sh
~/.cargo/bin/cargo test --locked -j 1 -p squeal-daemon --test store_and_engine -- results:: --include-ignored
```

Tests load the main section of `test/contracts/store/schema.sql` directly.
The live case uses the bundled node:test host, installs real inventory keys,
stops after B commits before ack, reopens via unmodified TS repositories
and `classOf`, and restarts the engine with `Seed.known`. This is a crash
cut, not process killing, full journal recovery or a shared-input race test.
Those belong to 67 and 70. No TypeScript change or D15 exception.

## First TypeScript cutover (032 D12)

Only `Journal::start` can bridge a TS store, before its engine exists. Its
registration transaction decides it (`owe_legacy`): the worktree must have
neither a `dev.ledger.<id>.stamp` nor **any** key in its
`dev.results.["<id>",` range, even a corrupt or orphan one. TS does not
clear either family on rollback. A second cutover with either marker uses
normal recovery, never a repair of missing witnesses.

The copy itself then runs in jobs of 8 files (`copy_legacy`, 032-714). In one
job it held the store for 6 to 12 s with a cold disk cache, and every hook
with it. The registration leaves the note `dev.ledger.<id>.copying`; the last
job removes it. With the note, and only with it, a start goes on although
there are witnesses: it was cut between two jobs.

* Each file is verified against the rows of its own job, as if the copy began
  there. After a rollback in the middle, that is what TS has now.
* A file that has a witness is left alone: this copy or a newer run wrote it.
* A stamp ends the note. This version starts no engine before the copy is
  complete, so another version ran one in between.
* The note's value counts the files looked at (032-1037). `squeal start` reads
  it with `legacy_copied`: it tells the takeover before it registers, and its
  30 s begin again as long as the count moves.
* No plan or run of the worktree sees a part of the copy. Hooks can: a file
  without a witness yet is `unproved`, as every file was before the first job.

`legacy` compares the union of current states and keyed results for each
file with the recorded run and its selection. A mismatch skips that file.
As in `stateFromResult`, failures use the first error location when present;
inherited observations use a local revision, not the producer's. TS already
maintains `failure-keys:` and `failure-producers:`. Check retained references
without changing their age or reviving evicted entries. `failed-run-remotes`
can name a machine by run and file. Imported results are not adopted.
TS stores no report order, so order the witness by kind and full name. The
engine must still compute a matching key before using it.
