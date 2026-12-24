# `squeal run`: a revision newer than the request's (011-500)

005 D1, amended 2026-12-22: a later revision ends a request without a verdict
only when it moved the covered set, a covered file's key or the settings. The
daemon's checkpoint (`squeal-daemon/src/registration/drive/checkpoint.rs`,
`check`) and the CLI's last read (`selection.rs`, `holds`) both apply it.

- **Published only.** While a listing, a keying or a write is pending, neither
  side completes or refuses. A listing can wait for the running tier, so exit 3
  after a real edit can come at the end of that tier, not at the edit. It does
  not wait for the work after it.
- **At once, not at the end.** The first published revision with a moved key
  ends the checkpoint, also when a later one moves it back. A change and its
  revert that no published inventory showed do not end it: the run they
  overlapped is discarded and runs again first.
- **Equal keys are not the proof.** The engine discards a run when any input
  moved since the run's ledger epoch, also on a revert or a same-byte rewrite
  (`Ledger::moved_at`), and stats its inputs again when it ends (`reobserve`).
  Only an accepted result is current. `--force` also needs the run to be the
  checkpoint's own: started no earlier than its selection, at the selected key,
  accepted.
- **Limit.** A directory that a covered test lists is in its key. A scratch file
  there moves the key, so it ends the checkpoint once a published revision
  shows it. Node's test runner reports no listing; Vitest does.
- **Narrow runs** compare the files the paths reach, not the tier cut from
  them: the cut follows durations, which a run changes.

## Which revision the row names

`checkpoints.revision` is the requested revision while the row is open, owed or
abandoned. The transaction that completes it writes the confirmed revision, and
only if that is still the worktree's newest; else the row stays open and the
selection is checked again. Readers:

| Reader | What it reads | Why it stays right |
| --- | --- | --- |
| `fullSuite` and `lane`, `squeal-states/src/header.rs` | completed rows only | the revision at which every covered file was current |
| `wait_checkpoint`, `live/checkpoint.rs` | the open row, then its end | accepts a revision at or after the request's; `Selection::wait` then reads the inventory itself |
| TypeScript `src/core/state/header.ts` and `listing-facts.ts` | completed rows only | same column, same meaning; it needs no change |
| the owed record, `checkpoint/owed.rs` | the open row, at a stop | still the requested revision; an unproven resume leaves it there |

The CLI reads after the daemon completed. A harmless revision between the two
makes the verdict line name a later revision than `fullSuite`, which then says
`atCurrentRevision: false`, as after any later revision.

## Nothing replaces the selection of an open checkpoint

`selected` and `policy` are set once, at admission. `check` and `holds` compare
the published inventory with them and never write them. Each place that could
swap them, and why it cannot certify a moved selection:

| Place | Why |
| --- | --- |
| admission | a new row, taken from the inventory at exactly the request's revision |
| join, same request | needs the same revision, lane and force kind, and under `--force` no credited run; it returns the receipt and leaves the selection alone |
| join, covered fast lane | has its own selection, each file at the parent's key; its own `check` ends it |
| relisting, new keys, wake from idle | only compared; `capture` adds a run, at the selected key, and never a key |
| settings reload | only compared with the stored policy |
| refused completion | the same selection goes back to running and is checked again |
| handoff between daemons | the only rebuild, `resume`; see below |
| the CLI's `Selection` | one registration only: a restart while it waits is exit 3 |

**Handoff.** The stopping daemon stores a digest of the lane, the settings and
every covered file at its key, current files included, and the runs a `--force`
request already has (`owed.selection` in the `checkpoint.<worktree>` value). The
next daemon rebuilds the selection from its published inventory and continues
only when the digest is equal and, under `--force`, each file has its run or is
still owed one. Else the row ends abandoned at its requested revision, and the
stored value is consumed. Joined lanes end as their owner does.

- A value without `owed.selection` (written by TypeScript or by a daemon before
  this) proves nothing: abandoned. So does an upgrade that changes the key
  format or a policy default. The request has to be made again.
- An older daemon ignores the field, resumes as it always did, and drops the
  field when it stops.
- A killed daemon stores nothing; its row stays open and never completes.

## A file that rests after refused runs (032-585)

`squeal run --all` and `--fast` take a resting file (`Scheduler::rests`
at admission; the receipt names them in `unknown`) as unknown: it gets no run,
and its key may move, since no run of it is waited for. When all others are done, the row ends
`abandoned`, because `completed` tells every reader that each covered file was
current. The CLI knows from the receipt that a file rests, reads the inventory
itself and exits 3 with the file and the reason from the store. `--force` runs
it like all others. A file that starts to rest while the checkpoint is open
ends it in the same way, if its key stands.
