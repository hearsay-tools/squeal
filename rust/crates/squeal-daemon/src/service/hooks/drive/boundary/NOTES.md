# Ordinary live hooks (032-118)

Private scratch service only. `drive` supplies `boundary::run(ctx, step)`
with the event, a live engine and the exact current consumer/turn or a
fenced absence. No ensure, offline decision, wait, Stop, host vote or
fallback to history here. Registration text itself is always historical.

## Paired opens and renewal

- Use `Step::paired(self, ctx, kept)` with the exact lifecycle outcome and
  `Prepare.generation = Some(g)`. Fresh start (including subagent), OpenCode
  Register and the native missing interactive prompt or first PreInvocation
  collect 110's retained seed and lines. They never renew. Keep is valid only
  for a main compact/reload. It preserves any older debt, returning just the
  shell primer or no Pi text. Never accept a raced InTurn keep.
- `Kept(g)` pairs with `PrepareKept` on that exact generation. A fresh
  `Opened(g)` uses plain `Prepare`, even on compact or reload. The source
  and outstanding debt cannot distinguish these cases.
- A known Pi Run/Boundary or OpenCode Prompt/After generation is **not** a
  paired collection. Repeat unpaid text via 114's `Open::Repeat` on the
  original pin and adopt only its own committed replacement. A known prior
  on these shims requires `Renewed` and a vote on the new pin. With no
  supplied generation the ordinary answer gives the first binding, not
  evidence of any prior. Never replay a lost mutation.
- A registration that commits after its hook has gone was never shown (032-545).
  The next hook of a shim that names no generation tells that saved record, as
  history, on the same pin. It does not open again: on a large store the
  second opening is late as well, and so is every one after it. This needs a slot
  that never offered a report (`Authority::offered`), a complete record and an
  age under 5 minutes. A prompt still resets first. After an offer the text may
  have been seen, so open again as above.
- A start that has less than twice the time its own registration took tells
  that record, as history, and does not read a second time (032-604). A hook
  that ends inside that read tells nothing.
- The registration reads every recorded check of the worktree and which source
  files are counted, one page after the other. On a cold disk that alone was
  longer than a hook. So eight threads read the same rows ahead of it, from the
  first question of a hook on (`lifecycle::beside`, 032-714). They fill only the
  memory of the operating system. Each daemon does it once for a worktree.
- Which files are counted is asked of the index `counts_keys`, by name. The
  planner prefers the primary key of `counts`, whose rows hold the counts.
- A tool hook with news reads the same states again, and after a pause the system
  has often dropped them from memory. So the hook has another thread look
  (`lifecycle::again`, 032-871). If a sample of 32 states takes 1 ms, that thread
  reads the store's file once from its start to its end, up to 256 MB, and then
  the eight threads read the states. A larger store has the states read only; the
  log says so once. There is one such read at a time in a daemon. The hook does
  not wait for it and does not use what it returns, so no answer depends on it. A
  stop ends it between two pieces and does not wait for it either. The file's
  handle is never closed: closing it would drop SQLite's locks on the store.
- The read beside a registration begins with the same look and the same read of
  the file.
- Known limit: a hook that comes while a registration runs waits behind it. On a
  disk so slow that even this takes over 1.8 s, the start is silent and a later
  hook tells the record.

## A read whose evidence moved (032-521)

Another worktree can publish while a registration reads. The recheck then
refuses, rightly. `present` discards that read whole and makes a new one: new
publication, presence, projection and both comparisons, none of them weaker.

The first read of a start or paired prompt compares once, after it (032-1018).
That comparison is the proof. One before it took as long again at each start,
55 of 400 ms with 2,000 test files. If the evidence moved, the reads below
follow at once and compare before the read too: an engine that is not ready
then has the record told.


- Only for `hook_read::moved` (inventory, results or engine changed, or the
  owner withdrew or was busy) and for a final snapshot whose turn, debt and
  seed still hold. Each read also requires the previous one's turn, debt and
  seed. A lost owner, pin, policy or deadline refuses at once.
- At most 5 reads, 10 to 80 ms apart, each only if the last one's time and
  300 ms for the offer, output and vote fit in the original deadline. Then the
  refusal stands and the next prompt or tool repeats the debt as before.
- Before the offer only, under one reservation. Never repeat an offer. The
  engine path only: a history call holds the lifetime.
- The first prompt and the first batch that repeats a debt use this too.
- Ordinary news too since 032-551: an engine lists and publishes while other
  runs are open, so a hook meets a publication more often. Only for such a
  publication (`hook_read::published`) the engine is asked again. It may have
  no answer then: an agent that edits every few seconds has the next edit
  unpublished. The hook tells what is recorded, as after a first read without
  an answer (032-998). Not after an answer that names a grown file: its old
  result no longer counts, and the record does not say so. For a workspace
  that differs from the read it is not asked again. The hook tells what is
  recorded: one that compared only after its read (032-691), one whose time for
  a comparison is over (032-702), and one after an edit whose engine has no
  answer to its last comparison (032-1044). That hook ended without a word
  before, with half of its time left. The refusal was of 032-551, when a result
  older than the edit was told as if it were current. An UNKNOWN and the report
  of a commit still need the engine.
- A file with a current result runs once more: somebody forced it or asked for a
  retry. Its row stays current up to the new result, and the engine calls no
  open file current. `context::proof::check` took that for damage, and every
  hook with news ended without a word until the run ended (032-1057). It takes
  the row now if it is the result that the engine knows, for all hooks at once.
  What they say of that file is "pending", never current, and its fix waits for
  the end of the run (`test_news::proof::hold_fixes`). The second run of a new
  failure is no such run: the engine keeps its result as current (032-904).
- An agent that edits one file again and again: each saved result is older than
  the file. Beside such an engine a failure is told as "stale", a fix is held
  back until the last text has run.
  An offer that finds a publication leaves its news for the next batch.

- A message about test files needs the proof of those files only (032-584, see
  [hook_read](../../../../hook_read/NOTES.md)). Runs that end one after another
  then cost no second read, which a large store has no time for. A hook with
  nothing to tell does not read again either: it ends silent and marks nothing.

- Fast Stop too since 032-556, first and registered: the rule is
  `drive/reread.rs`. It does not ask for the last read's time (032-996, the
  first Stop since 032-1055). An engine that just started makes a read wait and
  then moves, and such a Stop ended without a word with 0.9 s left. Its next
  read ends 300 ms before the deadline instead (`reread::until`). A first Stop's
  opening starts by then and may run into those 300 ms, or it is a failed job.

`tests/service/boundary/reread.rs` has a real peer publish while the target's
git is held; `squeal-cli/tests/daemon/peer_start.rs` does so with the
shipping hook. A quiet start stays at one read (two git calls).

## Live news and tests

Reset paid prompt holds and rotate the turn before claiming news, checking
registration debt again in that writer. A rejected prompt leaves that reset,
not the hearing. Use one fresh 122 projection and confirmation, with the
original guard for immediate silence only. Pi handed suppression, even
without text, still votes. `Cleared` means observed absence, not acceptance.
Independent missing sides have no patch. No report plus a missing side is a
miss, except in `Mode::Unanswered`: that read claims only what was recorded.
The engine goes on publishing beside it, so its answer does not compare the
evidence again. The marks hold the state that was shown, so a later change is
still news. A silent settlement that finds a publication marks nothing and
stays silent, also beside an engine that answered (032-551). The 110, 122 and 127 bounds and filesystem races still apply.
- A hook that owes only the report of a commit asks a ready engine, never one
  that settles a run. After one wait in vain (0.1 s or more) the hooks of this
  agent do not ask for it for 30 s. The report stays owed: other news, a prompt
  and a Stop do not look at this pause (032-716).
- `drive/trace.rs` writes one line to the daemon's log
  (`logs/daemon-<worktree>.log`) when such a hook was refused or held news back:
  its time, its reads, how long it asked the engine and whether that answered,
  the file and the reason. No line for a hook that told all of it, unless it
  asked for 0.1 s about its files without a yes (032-715) or waited as long
  for the engine to see a moved HEAD, which is before its own time. One with
  nothing to tell has a line only when the store alone could not end it, with
  what the full read was for (`context::Doubt`, 032-690). The agent never sees it. A thread of its own writes the line
  (`Scratch::log_later`), so no answer waits for the disk. With 64 lines
  waiting, further ones are dropped (032-577).
- `src/took.rs` writes a second kind of line for every request of a hook that
  took more than 0.15 s, from the start of the hook's process: "slow hook" with
  the time before the daemon, the wait for a moved HEAD, for the turn to look
  the session up, the reads, the engine, the store's writes and the rest. A vote
  is a request of its own, so it has its own line. Each moment counts for one
  part. A wait for the engine inside a read is the engine's, one inside the wait
  for HEAD is HEAD's (032-715). Reads of over 50 ms also say the CPU time of
  their thread and, on Linux, how much came from the disk: "reads 283 (CPU 270,
  0 KB from the disk)". Little of both is a wait (032-871).

`tests/service/boundary*` uses disposable writers and `Service::event`.
Run `--lib service::faults::hooks_test::driver::boundary -- --include-ignored
--test-threads=1` with `daemon-allocator` and paired Node executables. Live
fixtures use real Node test results and a seeded complexity notice. The JS
engine rejects lint-enabled registration. No Wave 9 producer, wire/host
acceptance or Wave 10 launcher comparison is established here.
