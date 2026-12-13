# Before-tool command evidence (032-106)

Private scratch only. `commands` neither decides adapter eligibility nor mutates
consumer state. The live owner, reservation, submission and output are the
caller's. No command, script, Jest configuration or Python interpreter is run.

## Assembly (101, 103, 111)

1. Apply H's adapter guards and pin the registered root, session, server and
   owner. Use `scratch.validate_root(env.root())?`. With the registration's
   `WorktreeEnv`, call `commands::Source::read(&env, session_cwd, harness, &event)`.
   `session_cwd: &Path` is absolute. The event cwd is resolved relative to it
   and realpathed. The canonical root never follows a tool into another repo.
   `source.plan(|plan| Some(...))` exposes `squeal_hooks::before::Plan` by
   value inside the callback. Only `Plan::Test` with an available consumer
   needs this proof. Keep its `resume` bit for the fallback. Follow H's
   `before/NOTES.md` for ordinary calls, edit peeks, spent and absent consumers.
   Missing command evidence never authorizes denial. In particular, keep the
   harness's normal resume/skip behavior on a miss.
2. Under a bounded reservation get `handle.evidence(deadline)` (101), not
   `hook_status`. Supply the whole `squeal_text::views::TestFileRef` listing,
   sorted by `(project, path)` as UTF-8 bytes (SQLite TEXT order, not engine
   ids). Call `source.select(&files, omitted, deadline)` **before** the SQL
   snapshot. `selection.indices()` indexes this exact listing. Use the recorded
   `Option<usize>` omission count. Only Vitest requires `Some(0)` and empty
   exclusions. Never infer zero or invent files from command arguments.
3. Project `commands::View` from that proof, not from disk or a hook packet:
   canonical `root`, original nonempty `registration` identity, `revision`,
   `policy: proof.policy()`, `growth: proof.growth`, `omitted`, and `rows` in
   the same order as `files`. Require positive `fresh` (live nonquiet refresh
   and peer check), `listed`, `complete` (no truncation, same generation and
   policy), `refined` and `installed` facts. Do not set missing facts to true.
   `growth: None` cannot pass. For each `Row` supply `file`, inventory `key`,
   `phase`, `current`, `run_id` and `checks`. Selected rows require a settled
   phase, verified key and closure for this runner and agreement with the
   known key. `current` must include those checks. Use `file.known.run.run_id`
   and every `file.known.checks` entry, converting `outcomes::Check::{File,Test}`
   to `squeal_text::check::CheckId` with project and path, and outcomes to
   H `before::Outcome` without folding unknown or skipped results into passes.
   Unselected rows still need inventory keys, but can omit run and checks.
4. `writer::snapshot(&scratch, StoreKind::Main, |tx| selection.prepare(tx,
   &consumers_pin, &view))` returns a `rusqlite::Result<Option<Proposal>>`.
   Release the transaction. Recheck the live owner with
   `handle.recheck(&proof, deadline)` and require the original pins. Call
   `proposal.confirm(&rechecked_view)` outside locks. This compares the live
   projection again, rereads recognition facts, revalidates the matcher binary
   and runs H's full decision with independent checks and states. Only
   `Some(Denial { revision, resume, reason, guard })` can request a spend.
5. Check reply size with the exact UTF-16 reason before writing. Recheck the
   outer pins at submission. The 103 call is `book.immediate(&receipts_pin,
   &consumers_pin, settlement::Action::Deny { revision, resume }, deadline,
   move |tx| guard.check(tx))`. Require `true` inside the same main writer
   transaction before patching. Propagate SQL errors. Only the committed
   winner emits the reason. No receipt vote, replay on ambiguous completion,
   or refund for a lost output.

The snapshot and guard check the original consumer generation, absence of any
`testCommandDenied` value, root, revision, shared inventory growth, complete
local membership and keys, selected pending flags and current states. The guard
also compares the ledger stamp, run ids and exact selected state projection.
`results::load_selected` verifies the same scratch witness as restart, not a
shared result for that key. The state join uses SQL kind/name order and restores
JS strings from that witness. Neither file counts nor a matching revision can
prove currency. The SQL guard cannot see later filesystem edits or replace the
owner recheck. Filesystem reads, live calls and the matcher never run inside it.

## Matching and limits

H collects exact lookup inputs in a dry resolution. Only a second resolution
with actual answers counts. Filtered Vitest and explicit Jest requests use
`WorktreeEnv::session_node()` only when needed. A fixed CommonJS program reads
JSON arrays on stdin and returns locale lowercases or JS regexp booleans. The
session locale, home and temp variables are explicit. No PATH search, project
pin fallback, `NODE_OPTIONS`, shell or client-supplied matcher. Require Node
22.19 or later, Node identity and canonical exec path in the response, and an
unchanged device/inode/size/ctime stamp. As with scratch, trust the registered
executable and host. This detects mismatch, not malicious same-user replacement.

- Event cwd and command: 4,096 and 131,072 UTF-16 units. Regular UTF-8 config,
  manifest and PDM reads: at most 1 MiB each. Invalid policy cannot prove a spend.
- At most 2,048 configured projects and 2,048 listed files. At most 65,536
  JS filter/file pairs, 16,384 matcher lookups and 1 MiB per pipe direction.
  Child budget is the earlier of two seconds and the original deadline. Kill
  on exchange failure and reap off the caller. No stalled filesystem guarantee.
- Separate 1 MiB budgets for listing text, live keys, SQL membership text,
  selected history cells (plus 64 bytes charged per row) and repeated state
  project/path/origin-root text. Over budget is unavailable, never truncation.

`tests/commands.rs` replays 94 TS grammar and selection vectors with real Node
and distinguishes Turkish and English casing. `tests/commands/evidence.rs`
uses an explicit live projection and real scratch publication, not a running
101 service. It interposes committed writer jobs before the guard, including a
withdrawal without revision movement. Explicit pytest selection works without
Node; an actual pytest evidence producer is later work. The assembled service,
two competing settlement calls and host output are not tested here. No D15
wording exception. Launcher comparisons wait for Wave 10.
