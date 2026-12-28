# `squeal run`: a revision newer than the request's (011-500)

A request follows the worktree until each listed file of its lane, group or
paths has a result at the key it has now, or the wait is over. An edit is not
the common cause: the first run of a test learns what it reads, which moves its
key without any change on disk. Before, a `run --all` or `run <group>` right
after `squeal start` had no verdict because of that.

- **A checkpoint** (`run --all`, `--fast`; 032-735): the daemon follows in
  `check` (`squeal-daemon/src/registration/drive/checkpoint.rs`), and the CLI's
  last read in `follow` (`selection/follow.rs`).
- **A group's request** (`run <group>`, `run <group> <paths>`, `--slow`;
  032-697): the daemon has no record of it. The CLI follows, and `ask` sends
  what is owed, only while it waits.
- **Paths** select again by what the tests read now. When the tier cut left
  files out, no new file joins: durations move that cut, and runs move those.
- **Other settings** end every request but `--all`: they can mean another group.

- **A walk of another worktree** (032-1082). A file whose walk was taken over
  has no result for a request until this worktree has confirmed the walk. The
  request asks for those walks first.
- **Published only.** While a listing, a keying or a write is pending, neither
  side completes or refuses.
- **What a moved key does.** The new key counts. A result that
  is current there is enough, else the file is asked for once more at that key.
  A new file joins, a deleted one leaves.
- **What still ends it without a verdict.** A file that was asked for at its present key
  and has neither a result nor a run open. A file that rests, below. A moved
  key in the time between two daemons, see Handoff.
- **Why a file has none** (032-737). After a checkpoint that ended
  `abandoned` the CLI reads the files itself, waits for those that still run,
  and names each one without a result. If all have one by then, it is still no
  verdict: another request gave them. The reason
  is that of `unknown-files:<worktree>`, else of the file's stored state.
- **No run without end.** The second ask is `request_again`: the refused runs
  of a file still count, so a test that moves its own key with every run rests
  after three, also under `--force`. The CLI asks with `Explicit::Again`.
- **Equal keys are not the proof.** The engine discards a run when any input
  moved since the run's ledger epoch, also on a revert or a same-byte rewrite
  (`Ledger::moved_at`), and stats its inputs again when it ends (`reobserve`).
  Only an accepted result is current. `--force` also needs the run to be the
  checkpoint's own: started no earlier than its selection, at the selected key,
  accepted. A credited run stays credited over a moved key only while it is the
  run of the file's current result, which is so when the run itself moved it.
- **Limit.** A directory that a covered test lists is in its key. A scratch file
  there moves the key, so the test runs again once a published revision shows
  it. Node's test runner reports no listing; Vitest does.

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

## Who writes the selection of an open checkpoint

Admission, `resume` and `check` alone. `check` holds it against a published
inventory, and in that same look decides whether every file of it is current.
So no completion can speak for another selection than the one it looked at:

| Place | Why |
| --- | --- |
| admission | a new row, taken from the inventory at exactly the request's revision |
| join, same request | needs the same revision, lane and force kind, and under `--force` no credited run; it returns the receipt and leaves the selection alone |
| join, covered fast lane | has its own selection; its own `check` follows and ends it |
| relisting, new keys, wake from idle | `check` takes the new keys and asks for what is not current at them; `capture` adds a run and never a key |
| settings reload | taken like a new listing. The CLI still refuses `--fast` then, since other settings can choose another lane |
| refused completion | the same selection goes back to running and is checked again |
| handoff between daemons | the only other rebuild, `resume`; see below |
| the CLI's `Selection` | read again from the inventory after the daemon's end; one registration only: a restart while it waits is exit 3 |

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
at admission; the receipt names them in `unknown`) as unknown: it gets no run
unless its key moves. When all others are done, the row ends
`abandoned`, because `completed` tells every reader that each covered file was
current. The CLI knows from the receipt that a file rests, reads the inventory
itself and exits 3 with the file and the reason from the store. `--force` runs
it like all others. A file that starts to rest while the checkpoint is open
ends it in the same way, if its key stands.
