# Driving a registration (032-54)

`assembly::WorktreeEngine` has one owner. Use an isolated loop per root, not
one thread doing all starts, git observations or file reads for a clone.
There is no store connection, socket, shared capacity manager or runtime here.

## Start and drive

* `Registration::new(env, cli, incarnation)` takes `squeal_worktree::WorktreeEnv`,
  the absolute bundled CLI file and a **fresh** run-id prefix (also on restart).
  Use a canonical root and a separate existing scratch directory per registration.
  Supply the worktree's entire environment, including PATH. A resolved pin
  changes the host executable and PATH; otherwise the explicit session Node
  starts the host. A `nodeTest` entry's own `node` (default `node` on that
  PATH) runs tests. It need not equal the host. The handshake supplies host
  identity. The project probe belongs to the host session. A change to the
  node:test command search invalidates the session and bars an in-flight
  result. Preparation records every PATH candidate (including misses), its
  executable link and target metadata, and direct `#!` interpreter chains.
  Execute permission is not evidence that exec stopped there. A missing
  interpreter can send it to a later candidate. Recheck all observations
  at polls, launch, completion and writer ack, without changing submitted
  batches. No child or file read per poll beyond metadata/access checks.
  Only the host's probe supplies the project version and build. A change to
  even an unused candidate can conservatively cost a new session.

  Fail closed on more than 256 PATH components, unreadable executable
  headers, a truncated 512-byte shebang line or over five interpreters.
  This is not a loader emulator: it assumes stable system loaders and
  credentials. It cannot detect an unchanged wrapper (including `env`)
  choosing a different backend, or swaps entirely between observations.
  No `chdir`, process environment mutation or inherited engine config.
* `WorktreeEngine::start(reg, Seed::default(), now)?` reads ordinary policy
  and registers the native feed. Startup can fail. The first step requests a
  full pass. `now` and returned wakes are absolute monotonic ms. Call
  `step(now, epoch_ms)?` again at the wake, after an acknowledgement or
  when new external input arrives. A wake equal to now means more work;
  bound turns before serving other control messages. Never wait for an edit
  alone. Runner polls are at most 5 ms apart in the absence of other work.
* `step_with(now, epoch_ms, offer, event)` uses the scheduler's `Ask` and
  `Option<Grant>` instead of unlimited local offers. These are synchronous
  capacity observations, **not leases**. `active_tier()` gives the admitted
  tier including allocation through result ack. There is no cross-worktree
  reservation protocol. `event` consumes `squeal_wire::Event` immediately,
  including the hook before sending `forced`. Do not block or retain a growing
  event history. Only a terminal report can prove results. `step` discards
  notifications after internal handling. `cancel()` sends stop, not a result.
* `request(files, until)` releases and promotes named misses from a ready
  inventory, including lookup-only baseline misses. `hold_until(Some(t))`
  pauses admission and ordinary preemption, not deadlines or observation;
  `None` releases. Pass `set_load_per_cpu` the latest measurement (default
  no pressure). Supply pause/idle and unused facts via `set_idle` and
  `set_unused` at the engine's last step time. A policy reload resets planner
  clocks but keeps those facts, admission hold and queued misses. `idle_due`
  signals the effective worktree exit bound, not a clone shutdown command.
* `status()` is a snapshot, **not** a synchronous disk read. `ready` means
  a usable inventory, not all tests settled. `files[].known` is historical;
  `current` also requires a live complete key, settled phase and trusted states.
  Inspect the states: accepted includes failures and skips. `phase == None`
  includes not-yet-requested misses. `running` includes verification and
  pending result ack; `executing` is a still outstanding runner call.
  `problem` means uncertain recovery (retry after 1 s); `last_loss` survives
  recovery. `conflict` holds dispatch. Native hints may not have arrived or
  finished debouncing. For a fresh observation call `reconcile()` then drive
  through writes to ready. There is no atomic git/filesystem snapshot.
* `logDir` is an exclusively created private directory per dispatch, not the
  shared temp root. Node reads graphs by file index, which starts over in
  each tier. Keep this scratch through result retries. After ack remove only
  that directory's contents without following links (8,192 entries, 16
  levels); cleanup errors appear in `last_loss` and never undo a commit.
  Shutdown without a pending result also cleans up. An abandoned registration,
  unacknowledged shutdown or failed cleanup can leave scratch in the caller's
  temp. Retire that temp only after its owner and writer are both finished.
* `shutdown(self)` stops an active call, closes hosts and drops the feed.
  Resolve pending writes first. For a final report use `cancel` and keep
  stepping to its ack before shutdown. Shutdown itself discards uncommitted
  work. Wire owns the direct child, not detached test process groups.

## Wave 6 writer boundary

Read `pending() -> Option<(u64, Write<'_>)>` after each step. Serialize an
owned batch with the engine's `worktree()` and resolve ids **on this engine**
using `ledger().paths().require(id)`. Preserve raw git bytes. No local ids,
scheduler numbers, borrowed views or live indexes cross the writer boundary.
One token per registration at a time. Enqueue outside any database transaction;
keep stepping during writer latency. The engine can drain events, poll or stop
a run and take one deferred native batch, but cannot apply a later observation.
The writer never waits on the engine within a transaction.

1. `Write::Revision(stage)` includes stat-only and no-revision passes. Persist
   `updates` (including removals) and the numbered revision, if any, in one
   transaction as in the crate notes. Acknowledge even a no-op. Impact is
   computed against the old index **before** accepting each pass. Affected
   files stay barred through reverts, including changes to directory views,
   declared membership and install patches. First discovery of an ignored
   input seeds it without an edit. Restored ignored rows may be unverified
   until discovery resolves the exact inputs. Raw changes that cannot be sent to JS
   force a whole-host restart, not lossy path substitution.
2. `Write::Inventory(index)` is a **full replacement**. Diff prior persisted
   membership including deleted files. Iterate `inventory_files()` and
   `index.get(engine.ledger(), &file)` for keys, inputs and walk evidence.
   `index.projects` supplies environment records, install and import proof.
   Preserve unknown/unmade inputs as such. `learned()` when present contains
   the local report's observed and startup rows: merge sets monotonically by
   file and project, including growth from a run whose result cannot stand.
   Merge idempotently also on `Results`. Do not replace accumulated observations
   with the last delta. Inventory is not evidence that any tests passed.
3. `Write::Results(batch)` follows verification (or explicit loss). Follow
   `../outcomes/NOTES.md` for provenance, latest states, retired checks,
   failures and transitions. Only `Decision::Accepted` can write keyed results.
   A stale run may have no state delta. A lost run without results can
   submit its terminal batch even if the root is no longer readable. Copy notifications out, but publish
   them **only after commit**, tagged with their revision. A later edit may
   already be pending. Do not equate committed with current.

On rollback retry the same token/data via `pending()` without ack or rerun.
On success `ack(token)?` exactly once. On ambiguity or failed application
restart from a single trusted snapshot: `Seed { revision, rows, exact, known,
observed }` holds raw path/`Record` pairs, `TestFileRef`/`Known` pairs with
original provenance and fingerprints, and merged `observed`/`environmentObserved`
in report shape. Local stat and listing trust is rebuilt. Never reuse a
foreign seed. A result run id includes a registration-local increasing sequence
independent of planner replacement.

### Exact inputs at restart (032-52, 54, Wave 5 R2 B3)

While `Write::Inventory` is pending, copy `engine.inventory_inputs()?`.
It returns `ExactInputs { worktree, revision, names }` from the exact file
set just registered and verified by keying, including optional lock candidates.
Names are raw relative bytes, **not** ledger ids, directory markers, patch
prefixes or guesses from project names. Replace membership on commit, never
union it across scans. On rollback discard the tentative copy or retry the
same token. Do not query the next registration to reconstruct the old set.

Wave 6 must supply `Seed::exact = Some(inputs)` only with the complete
`file_hashes` rows from the same trusted worktree snapshot. The engine rejects
a different worktree or revision. Matching those fields alone is insufficient:
stat-only updates, new inputs and inventory replacements need not advance the
revision. The writer must prove commit ordering and association too, including
a crash between a revision write and inventory replacement. An existing row
supplies the comparison bytes. A prior exact member **without** a row supplies
prior absence. Both are `Unknown` until observed and acknowledged again.
Neither a missing row alone nor a historical result proves prior absence.

No new persistence format ships here. If the writer cannot reconstruct trusted
membership (legacy, partial or mismatched evidence), pass `None` and retain
ordinary first-discovery semantics. An ignored re-add while stopped can then
remain lookup-only. Do not rely on stopped edit admission until that association
is available. `tests/assembly/ignored_seed.rs` exercises the in-memory writer
boundary, not durable recovery. It compares a stopped recreation to a live one
at the same key and revision, and replays unchanged absence without dispatch.

## Scope and evidence

Discovery asks each host for inventory, environments and **all** closures,
including after invalidation. The engine rechecks discovery with a full pass,
registers extra inputs and waits for their observation. At completion it also
learns new reads, rekeys, compares again after any inventory writer wait and
lets outcomes check disk stability. This is conservative, not incremental
closure reuse. One active tier per registration. No parallel planner lanes,
shared lookup, persisted waits, normal-priority group special cases, width
negotiation from Vitest, focused suites, global setup synthesis or delivery.
Background and promoted placements are distinct. Remote dispatch is refused,
not provisioned or silently run locally. No native runner, pytest, container or
lint execution. Vitest and Jest use existing JS host options; supply the Vitest
coverage provider path when needed. The real proof here is node:test, not an
installed Vitest or Jest fixture. Missing host evidence blocks readiness.
Config must be a regular file up to 1 MiB if present. Host startup, pin probes,
git and close have finite budgets. Null runner timeout still has a one-hour
transport limit plus cancellation grace. Synchronous local filesystem work
has no wall-clock guarantee against a stalled filesystem.

From `rust/` with the checked-in bundle and absolute paths `N22` (22.19.0)
and `N26` (26.13.0), then again with the paths swapped:

```sh
SQUEAL_NODE="$N22" SQUEAL_PEER_NODE="$N26" ~/.cargo/bin/cargo test --locked -j 2 \
  -p squeal-engine --test assembly -- --include-ignored --test-threads=2
```
