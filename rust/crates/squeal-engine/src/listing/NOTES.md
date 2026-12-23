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
  never an extra file. Nested checkouts and directory links are opaque.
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

- One object-format probe at registration, one status for initial rules.
  Each stage: one porcelain v2 status. Reuse accepted git member ids
  only for the same registration and ledger, identical status bytes and
  a stable matching index. Otherwise one whole `ls-files` (no path argv).
  At most one extra `check-ignore --no-index -z --stdin` for names
  outside that list, including deleted ignored inputs. Each `Tree` invocation
  has the supplied deadline including pipe collection, 128 MiB stdout limit,
  and fails on diagnostics: git can skip unreadable folders and exit zero.
  Avoid a `GIT_TRACE` destination of stderr. No CLI process collector.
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
- Every named directory is re-read on every pass, including ignored entries
  on disk. A module glob's expansion (`below`) uses accepted membership: it
  can only match files. Per-directory
  limit: 2,000,000 entries. The view keeps only identity and digests, not
  names or serialized trees. Ordinary local filesystem calls do not have a
  wall-clock guarantee. There is no atomic git/filesystem snapshot: observe
  again on new hints, at completion and periodically. Directory links are
  not expanded. No durable listing reuse: Wave 6 must restore registrations
  and reconcile before reusing walk evidence.
- When a name may need `check-ignore`, decide temporary holds in path-id
  order and omit out-of-scope names before sending the batch. Keep the
  root pinned and ancestor stamps across Git to detect swaps. Collect all
  reusable leaf stats and hard-link rules after Git, never from that probe.
  The walk retains at most 15 parents plus one directory leaf. Before Git
  and ledger staging, close all cached parents. Verify their stamps through
  fresh no-follow descent after staging. Listed reads need only the current
  and next parent; only ordinary link resolution needs a stack for `..`.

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
