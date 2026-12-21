# Named status, waits and warmup (032-338)

`status.rs` still owns pathless snapshots and timing. `status_wait::live` pins
one clone incarnation and registration. A read never launches or registers one.
A `starting` greeting extends discovery beyond the 750 ms snapshot window
only within the requested wait. Missing and stopped daemons do not.
A test-relevant named wait checks for dormancy and sends tag 15 `Wake`
before `Refresh`, using the same registration and deadline. It also checks
the first snapshot for a remote summary still being published at startup.
Only that startup probe can shorten a named wait's refresh. An awake remote
gets the remaining wait budget (within the socket limit): another refresh
can otherwise restart discovery. A compact refresh on a live routed JS
inventory waits for publication and confirms inputs against disk rather than
relisting unchanged tests. Changed inputs still require reconciliation.
A wake hint is not a selection. `Refresh` reconciles edits; `Status` observes subsequent work. The
checkpoint before and after the status read, the revision and the store's state
marker guard against a verdict across publications. `selection` uses exact
project/path pairs, and `walks` reads the frozen closures and compressed walks
when the daemon cannot name a source's readers unambiguously. A stopped store
can show old results, not give a passing verdict. JSON selection aliases are
kept: `named` for a snapshot, `wait` for a wait.

## D15 differences and bounds

- The clone protocol has no per-check request. As agreed with the wave
  coordinator, `--check` on a named file uses `Run` for a missing whole-file
  result on a wait. A snapshot never queues it. `focus` projects literal text
  matches and file-load failures from stored checks at the current key. This
  is `source: "stored"` (or null), **not** a focused run. It gives exit 1 for
  a matching failure and 3 otherwise. In particular TypeScript's node:test
  fallback can instead return a whole-file verdict for an unrelated failure.
- The clone does not publish the TypeScript daemon's rekey-move window. The
  edit wait uses the all-work fallback (news from changes in current failures,
  quiet when nothing is pending), not a guessed `wait.edit`. The legacy daemon
  row is also absent. A pinned checkpoint supplies the heartbeat before
  snapshot assembly. Plain pathless status probes once without refreshing,
  waking or registering; absent a checkpoint it uses the legacy presence
  view. Checkpoint history and revision provenance can
  differ from the TypeScript daemon's even on identical files.
- The clone queues edit work in memory. Its stored rows show `running`
  only while claimed, never `queued`, so a reader the edit cut sent to
  catch-up reads as stale. A named wait therefore pages the live phases
  (`Explicit::Page`, at most 1024 rows a page, so any inventory size) at the
  observed revision when a selected file is neither current nor stored as
  pending. A queued or running phase at the row's own key and revision
  holds the file as pending (`phases.rs`). It never makes a file current.
  A cut that moves between pages is no proof. All-current waits never page.
  As TS `promotedWaitFiles`, the first decision also moves up the readers
  a source path selects: all of them up to 50 selected files, else at most
  50 direct importers (stored walk's own entry) and the release of
  catch-up's 120 s quiet wait for the rest (`promote.rs`). Both go through
  one queue-only `Explicit::MoveUp` at the observed revision and the keys
  the wait read. The daemon moves only fast work still queued at that
  revision and key: it never enqueues, records a request or retry, or opens
  a group's moment, so a reader asks no run a plain edit would not make.
  A page row marks a file queued for a manual, commit, pause or stop
  group's moment that no request opened (`awaitsMoment`, phase `Awaits`):
  such a file is never held, never current, and so never a pass (TS
  `pauseOnlyIds`, 019 D6). The TS wait names it with its group's run; this
  one only reports it not current. A folder promotes nothing. Plain
  snapshots (no `--wait`) do not page.
- Pacing (beta.5 R5 W1/W2): a wait the agent asked for polls once a
  second (011 C6, row 011-42), or 60 ms a phase page when that is longer.
  Every pass that does not end the wait goes through `pace.rs`, whether
  its cut was confirmed, refused or moved. Startup retries, the dormant
  wake and the one-shot reread after `decide` stay immediate. When the next
  pass would not finish before the deadline, one last pass starts at the
  deadline minus the last pass's own work plus one base interval (at most
  one period), so its RPCs have budget and the blind tail is no longer
  than the base interval. No RPC starts with zero budget: inside one base
  interval of the deadline the wait keeps its cut to the deadline. A
  blocking refresh does not size the last pass. Plain snapshots keep the
  60 ms cadence. On a 200-file pending wait this cut a 20 s wait from
  2.55 to 0.21 CPU-s and from 281 to 22 store reads. Each pass still reads
  a full status snapshot (C6 says a poll reads only what decides): that
  part is unchanged here.
- The named wait handles core file verdicts. The specialized TypeScript
  promotion, paused group, per-path lint, remote outage and pending discovery
  explanations are not reproduced here. `Run` promotes queued own files (and asks
  one awaiting its group's moment, as before) or requests the focused
  fallback. Ordinary named misses use the v1 one-shot guard in
  `ask.rs`. The private retry writer's retention rules are mirrored in
  `records.rs`; change both together. Only committed IDs appear in `asked`.
  The daemon can publish a result before closing its retry record. The wait
  deadline bounds RPCs and the ask transaction (also capped at 10 s), not
  the cost of the final read and formatting.
- `warmup::dispatch_warmup_files` requests a waiting checkpoint of the full
  inventory, including slow files. At this baseline that queues missing results,
  not a forced rerun of current files, even for setup. This is the single
  integration point for 032-339's forced-files request. No observing checkpoint
  ID is available, so slow files and candidates are explicitly unobserved, never
  reported clean from an earlier ignored-read record. The summary uses current
  keys and does not update cache usage. Setup without installed Vitest/Jest
  dependencies reports a skip, not a validation verdict. `--no-warmup` never
  enters this code.
