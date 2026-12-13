# Wave 6: one development daemon per clone

Use /worker for your numbered row (slice unless noted). Read spec D1–5,
D8, D11–14, ADR 0006, `021-remote-store-and-execution/tasks/021-34/design.md`
sections 4 and 6, `research/toolchain-and-platform.md` 3–4, Wave 5 review
handoffs (especially R3 and the R5 addendum), `squeal-engine/NOTES.md`
and `src/assembly/NOTES.md` there. No new TS feature, hook, live writes,
shipping command or migration. No remote dispatch or Wave 7. Respect #379.

## Boundaries

- One `rust/crates/squeal-daemon` crate. Modules own `src/<name>/`,
  `tests/<name>.rs`, `tests/<name>/` and integration notes in their module.
  Add just your export to `src/lib.rs` in a separate commit. No sibling,
  manifest or dependency edits without agreement. 58 owns dependencies.
  Use `squeal-json`, existing store/engine types, checked local u32 path ids
  and digests for large metadata equality. Drop temporary payloads. Bound
  queues, waits, retries and cleanup. No process-global engine state or
  ambient worktree values. Use stdin or explicit byte and count bounds for
  git path lists. Use real operations as well as deterministic fault tests.
- 58–60 first. Then 61, 62, 65, 66, 72 and 73.
  63 needs 73 and 64 needs 72. 74 needs 72 and 73. 67 consumes 61–64 and 74. 68 consumes
  59–60 and 67. 69 joins 65–66 and 68. 70 proves the daemon. 71 measures it.
  Give the next row exact calls, limits and failure behaviour. Nothing in
  the socket API accepts SQL, an arbitrary database location or stored secrets.
- Test first. Small focused checks only here: from `rust/`, pinned
  `~/.cargo/bin/cargo`, fmt, test and clippy `--all-targets -- -D warnings`,
  `--locked -j 2` for builds/tests. Follow Squeal for affected status and
  uncovered checks. Real bundled JS tests on 22.19.0 and 26.13.0 with
  `SQUEAL_NODE` and `SQUEAL_PEER_NODE` in both orders. No local full suite,
  plugin builds, pushes, delegation or board edits. Commit. Report exact
  commands, results, unknowns, type changes and limitations. Only boat.dev
  for heavy work. `@scheduler`, `@worktrees` and `@ff` launcher comparisons
  wait for Wave 10. Measure the actual development daemon in 71 instead.

### Integration after 58

Read `squeal-daemon/src/{scratch,allocator}/NOTES.md`. In fixtures use
0700 canonical roots, 077 umask in **git children** for init, commit and
worktree creation (`tests/scratch.rs::git`), not process-global changes.
Initialize once. Revalidate each path before every open, no-follow. 61
opens existing 0600 files only. 65 and 66 agree on startup: bind in the
private directory and immediately set socket mode 0600 before advertising.
A transient probe error is not permission to claim, unlink or start again.
69 installs `squeal_daemon::install_daemon_allocator!()` only in the daemon
binary, with `required-features = ["daemon-allocator"]`. Check runtime
controls. 70 owns both Rust workflows: enable the daemon feature in the
Cargo matrix for allocator and binary checks, and in live parity. 71 uses
the same feature. No default CLI dependency on jemalloc.

## 032-58 Scratch boundary and allocator

Start `squeal-daemon` at `squeal-store/src/layout.rs`. Own manifest, lock,
`scratch`, `allocator` and crate root. Require a canonical scratch git clone
explicitly initialized for development. One fixed, owner-private directory
under the common dir, **not** `squeal/`. Bind the marker to the clone.
Provide validated paths for only the three scratch DBs, launch and lifetime
locks, and a short owner-private `squeal-<clone>.sock` independent of worktree
temp. Refuse foreign roots, unsafe permissions, aliases (including hard
links and WAL sidecars) and ambiguous existing files. Never initialize on
register. Test linked roots, distinct clones, live sentinel untouched and
unsafe reopen. Document the trusted private-directory boundary.

Provide a daemon-binary-only jemalloc installation, Linux background threads,
short decay, explicit idle purge on both OSes. Verify actual controls in a
probe. No CLI allocator change. Include direct deps for engine, scheduler,
wire, worktree, store, keys, json, bundled rusqlite, rustix as needed,
sha2, miniz_oxide and tikv allocator/control. Match workspace versions.
Reuse the CLI build-time package version source. Explain dependencies and
isolate the lock update. No service loop or queue yet.

## 032-59 Estimate and quiet engine

Own `squeal-engine/src/assembly` and its tests. First commit Wave 5 S1:
`plan.rs` estimates use `max(file, sum(tests))` as `src/core/scheduler/files.ts`
does. Prove from acknowledged states, including absent durations.

Then expose a cheap loop observation without cloning `Status.files` each
turn and a safe idle JS host close. Keep the watcher, keyed state, queued
work and periodic reconciliation alive. Do not lose edits, suspend a flight,
release an unacknowledged tier or report new evidence without revalidation.
Avoid restarting hosts on every idle timer or unchanged periodic scan.
An edit, explicit refresh or newly due work must resume validation and
recheck environment and discovery before dispatch. Test quiet over multiple
periods, edit, scheduled and requested wake, held work, host loss, changed
inputs during quiet and repeated close using real bundled node:test. Explain
how 68 chooses quiet, wakes and reads a compact summary. No new daemon API.

## 032-60 Shared admission

Own `squeal-scheduler/src/capacity.rs` (or directory), its export and
capacity tests. Start from `Ask`, `Grant`, `Tier` and `Allocation`. Give
68 a clone-local bounded CPU budget across independent registration loops.
An offer is not an allocation. Prevent two simultaneous decisions spending
the same capacity, without a shared lock held across engine steps, I/O or
host waits. Reserve transiently if needed, reconcile with actual admission,
return unused offers promptly. Keep admitted allocation through result ack,
including cancellation. No remote or cross-clone pool port. Prefer edit
work over competing backlog and be fair among equals. Name the rule for
minimum width above the limit, `Unleased`, multiple asks, no admission,
retry wake and stale incarnation. Test contention, denied wakes, actual
allocation, panic/drop, shutdown and register again with no leak or excess.
Use a deterministic interleaving and real concurrent callers.

## 032-72 Terminal settlement and run identity

Own engine assembly `run.rs`, `drive.rs`, `learn.rs` and a dedicated
`tests/terminal.rs` with its helpers. Follow `quality/2026-12-3.md` Q2 and
Q12. First reproduce the blocked terminal report during a persistent merge
conflict. Settle that barred flight without clearing the hold. Preserve
validated observations. Prove one retryable stale batch, no result or
transition, no admission, and log and allocation release only after ack.
Keep no-report loss working on an unreadable root. Separately expose the
run id, selected files, epoch start and log directory through result ack
for 64, including cancellation and loss. Reuse the engine clock, not a
writer clock. Do not retain duplicate lists where ids suffice. Coordinate
before touching other assembly files (73 owns `mod.rs` and `writer.rs`).

## 032-73 Keyed closure and module glob evidence

Own engine `keying/`, assembly `mod.rs` and `writer.rs`, keying tests and
needed seed literal updates. Follow `quality/2026-12-3.md` Q4–5. Expose the
ordered, keyed closure at pending inventory for 63. Keep shared setup,
optional locks, declared data, listing markers and runtime-only paths
in their correct roles. Never reconstruct it from stability inputs or
retain full scans. Expose and seed the expanded module glob map separately
from runtime observations. Prove monotone replay, root and recursive
listings and a second importer after restart with observation off.
Use compact ids, resolve on this ledger and preserve D3 key bytes. Test
retry without walking again. No SQL or code in 72's files. Document the
API for 63 and 67.

## 032-74 Shared input growth

Own engine assembly, keying as needed and dedicated peer tests after 72–73.
Start at `assembly/learn.rs`, `src/core/scheduler/refinement.ts` and
`keying.ts` (`regrowObserved`, `regrowStartup`). Give 67/68 a safe way
between writes to feed the same merged observations and expanded globs
as a restart without replacing the engine. A peer can grow input sets after
seed. Invalidate readiness and force reconciliation before claiming current
or dispatching under old keys. Never change a pending token or payload,
bless an in-flight run under a changed key, lose local observations, or
force endless rediscovery for unchanged sets. No SQL or peer result healing.
Test a settled root, peer growth and explicit refresh without restart vs
fresh seed, runtime observation off for globs, held write and in-flight
report. Document legal call points and repeated input behaviour.

## 032-61 Three independent writers

Own `writer`. Use 58 paths and the exact `test/contracts/store/schema.sql`
sections (not a second schema). Configure WAL, validate schema/version
before mutation and observe `research/frozen-store-and-keys.md` §1. One
thread, bounded queue and connection per database. Accept owned internal
jobs against a transaction, never user SQL. FIFO per worktree, priority
among heads as in 021-34 §6. Atomic `BEGIN IMMEDIATE`, no waits inside.
Return completion asynchronously: committed, certainly rolled back, or
ambiguous. Bound busy, isolate panic and failed connections. Provide a FIFO
fence for retiring a registration before reseed, drain/close, idle checkpoint
and `PRAGMA shrink_memory`. Count submits/commits, wait vs busy, failures,
shrinks and depth without event history. Test each real database with
concurrent producers, cross-store independence, rollback, panic, busy,
saturation, idle and shutdown. Expose a short consistent snapshot route
for 67, no arbitrary path writes. No domain encoding.

## 032-62 Revisions and exact restart evidence

Own `ledger`. Start with engine `revision::Staged` and `inventory_inputs()`.
Copy resolved raw paths, not ids. Register worktree identity, atomically
apply hashes/removals and optional numbered revision with TS encodings,
including stat-only/HEAD-only and no-op passes. Never alias raw names to
replacement text. Keep non-TS evidence in isolated scratch metadata only.
On inventory commit replace exact membership, binding it to complete hash
rows and commit sequence. Invalidate incompatible evidence in the same
transaction as a change. Prove association, not just revision equality.
Expose transaction functions to 67 for registration, apply, exact replacement
and loading revision, rows and exact in one snapshot. Test same-revision
crash windows, partial/mismatched rows, ignored absence, raw names, stale
inventory, rollback, two roots, exact restoration and conservative `None`.
Do not change any frozen keys, schema or TS encoding.

## Persistence checks for 63, 64 and 67

- 63: `closure_paths(ledger)` on the indexed file is the keyed order.
  `engine.inventory_globs()` is a delta. Restore the full merged `Seed.globs`
  separately from observations. Capture two deltas from one view. Roll A
  back, commit B, retry A unchanged. Merge each against the latest rows
  inside the transaction. Prove neither learned paths nor listings are lost.
- 64: use `engine.pending_run()` on `Write::Results` before ack. Copy
  `started_at`, log data, `batch.run.run_id` and ordered `batch.files`.
  For Q3 let a peer also pass at B with the same check and timestamp.
  That pass must not make the local file current. Separately delete one
  failing sibling from a multi-check snapshot. Require a proven complete
  local state set or withhold trust, even if all surviving checks pass.
- 67: repeat the crash and retry cases across journal recovery. A cursor
  belongs to the captured payload. Adopt the returned cursor on commit only.
  Keep extra scratch evidence in distinct `dev.ledger.`, `dev.inventory.`
  and `dev.results.` metadata namespaces. Never change D5.

## 032-63 Inventory and learned inputs

Own `inventory`. Use 73 for Q4–5 (`quality/2026-12-3.md`), including
`globListings` persistence. Follow engine `keying/NOTES.md`, assembly writer boundary,
TS store repositories and D5. Capture pending inventory as owned data
outside a transaction. Replace per-root test keys including deletions,
record environments, membership and available closure/import evidence
with TS encodings. Respect clone-shared rows. Do not claim unsupported walk
proof. Provide separate idempotent monotone merge of `learned()` for both
inventory and result commits; restore the report shape from a snapshot.
Keep equality checks digest-based, not serialized trees in memory. Give 67
transaction APIs and delisted files for 64. Test two roots with overlapping
names, key changes, replacement, observation growth, rollback, restart,
malformed evidence and compatibility with frozen readers. No revision or
exact-input ownership, no trust in inventory as a result.

## 032-64 Results and trusted history

Own `results`. Use 72 for Q12. Prove Q3 in `quality/2026-12-3.md`: crash
after inventory B, before running B, cannot attach key B to known A. Start with `outcomes/NOTES.md` and TS result, state and
transition repositories. Capture owned `ResultBatch` data. Provide atomic
transaction operations for runs, checks, retired checks, known states,
transitions, failure texts and **accepted only** keyed results. Preserve
both revisions and original provenance. Handle delisting from 63 without
removing peer history. Restore trusted `Known` from one snapshot. Shared
key replacement by a peer must not lend it local provenance. Never infer
passes from unknown, partial, retired or unrelated rows. Use lossless
scratch evidence when TS rows alone cannot reconstruct trust. Prove
failure, repeat, recovery, stale, skip, loss, re-list, peer collision,
rollback, restart and reader compatibility including D14 fingerprints.
Expose post-commit notifications to 67. No delivery.

## 032-65 Socket and client

Own `socket`. Use 58 private address. One bounded Unix front desk and
client with deadlines, framing, version/clone validation, explicit worktree
routing and typed messages for 69. Include ping (incarnation and lifecycle),
register (root, explicit environment, git, Node and bundle), compact status,
refresh, request, unregister, stats and graceful shutdown. Registration
values are transient, never log secrets. Prove partial frames, slow or
oversize clients, malformed messages, version mismatch, simultaneous calls,
shutdown and stale socket replacement. Only the lifetime owner may bind or
remove its own socket. Keep ping and last observation responsive while a
registration waits. No worktree I/O in the accept loop. Provide 66 ping and
69 handler interfaces. No public CLI or runner-host protocol change.

## 032-66 Singleton and launch

Own `launch`. Use 58 locks for single flight across processes, not pid
heuristics. Supply 69 an ensure call, server guard and readiness handshake.
Inject ping until 65 joins. Linux `systemd-run --user --scope --collect`
in a new session, fallback to `setsid` when unavailable. macOS `setsid`.
Bound the handshake. No inherited stdio or launch-lock leak. Never fall
back into a second launch after ambiguous success. Report actual mode;
`setsid` is not cgroup isolation. Test concurrent starters, starting vs
stopping, dead owner, replaced socket, timeout, bus unavailable and literal
arguments. Join a starting successor despite stale or absent predecessor
record and live prior claim. No stop, second waiter or replacement claim.
Cover registration between probes. Follow shared 032-57 vectors when
available. Use scratch helper processes, verify session and scope when
available, reap and document any untested platform. No real service stop.

## 032-67 Journal and recovery

Own `journal`. Connect 61–64 to `pending()` outside transactions. One
owned token per registration. Route replies by incarnation and token (Q11). Atomically write inventory, exact, delisting
and learned inputs together; results with learned deltas. Retry only after
proven rollback, unchanged payload, never rerun. On ambiguity or failed
ack fence the retiring incarnation and restore one trusted `Seed` with
merges and original provenance. Publish only committed notifications.
Prove lost ack, before/after commit crashes including unnumbered updates,
ignored stopped re-add, partial snapshot, real engine readback, failure
repeat and recovery, and a peer with the same key. Document APIs for 68.

## 032-68 Independent engine owners

Own `registration`. Drive one engine thread per root with 59, 60 and 67.
Use 60 provisional reservation before any Local launch, confirm actual
allocation afterwards and count Unleased separately against subsequent
background offers. Race two real backlog runs for one slot (Q1). No hard
ceiling on unleased edits. Use 59 readiness, not a second predicate (Q6).
Bound same-time turns. Honor absolute wakes, poll while writer pending,
ack exactly once. Preserve Wave 5 barriers. Publish bounded last observation,
not optimistic currentness. Explicit refresh must await a new reconciled
ready observation or return unavailable. Apply idle/unused policy per engine,
release quiet hosts and account capacity through ack. Own fresh incarnation,
private temp and bounded no-follow cleanup after owner and writes stop.
Isolate panic, lost child, failed start, delayed writer and ambiguous ack.
Prove recovery, retirement and re-registration without stale replies or
writes and sibling progress. Supply 69 a bounded handle and snapshot API.

## 032-69 Clone service

Own `service`, development binary and final wiring. Join 58, 61, 65, 66
and 68. Expose scratch initialization, ensure, serve and client operations
for 70/71, not a shipping command. One lifetime lock through socket cleanup
and writer close. Validate real root, clone and version before registering.
Serialize transitions per root, idempotent identical registration, explicit
replacement for changed settings. No old replies on a new incarnation.
Bound threads, queues, inactivity and abandoned scratch cleanup. Serve ping
while engines start or fail. Wire actual allocator, purge after idle shrink,
capacity and telemetry. Test shutdown/drain, crash/restart, stale socket,
repeated registration, invalid roots and isolation. Document exact usage.

## 032-70 Process proof

Own daemon `tests/live*` and both Rust workflows. Include engine
`--test terminal --test peer -- --ignored` in both Node pairings. Drive the development
binary in a scratch clone and linked worktrees with the actual bundled
node:test host and both Node pairings. Assert one owner and socket, separate
temp, pins and cwd, durable edit/fail/repeat/recover, stale rejection,
independent progress, idle close/wake, re-registration after abrupt daemon
loss, lock release, no stray children and live-store sentinel unchanged.
Use real time bounds and cleanup on failure. Include concurrent ensure and
shared 032-57 handoff cases if landed. No synthetic engine as sole proof.

## 032-71 Initial memory and lock smoke

Use /researcher. Own `research/wave-6-smoke.md` and its small sanitized
reproducer and readings. On boat.dev only, fresh sandbox, no secrets,
delete afterwards. Measure the integrated release-mode development daemon,
not the shipped TS launcher. Follow `025-performance/research/idle-ram-baseline.md`:
three linked 500-file roots, real validation and concurrent edits, idle
settlement, two readings. Include one two-project root and measure before
registration and after retiring one root too (Q13). Record build SHA, machine, clocks, workload,
process and child PSS/RSS, totals per root, single-writer queue delay vs
SQLite busy, commits, failures, shrink/purge and integrity. Verify actual
outcomes and cleanup. Compare to the historical TS wt-3 figures, naming
all differences. Not a paired benchmark or a cutover gate. No production
change or full benchmark. Report any correctness failure immediately.

## Early challenge: durable evidence and ownership

Use /researcher. Independent plan challenge, not the candidate verdict.
Own only `research/wave-6-challenge.md`. Read the contract, this plan,
Wave 5 assembly notes, committed engine, scheduler and scratch code. For
rows 61–69 ask: (1) which crash or interleaving could turn old evidence
into a current pass across inventory and result commits or a peer write?
(2) How could a retiring owner still act after a replacement? (3) What
could defeat the single-owner or capacity bounds during startup and death?
Give the smallest credible counterexamples, parity class per D15, and one
check for each, naming the responsible row. Prefer explicit schedules and
source citations over broad speculation. Report actionable cases promptly.
No product edits, live runs, bench or board changes. The final reviewer
will be independent of this challenge.

### Retirement and launch checks from the early challenge

- 61 drains only already accepted jobs. 67 and 68 must stop all producers
  before the retiring root's fence. Pause A after Full or rollback, retire,
  then attempt retry after B seeds: no write, notification or cleanup for B.
  68 keep admission outside the panic boundary until owner teardown and
  fence. Block a commit, panic after Local submission and race a sibling.
- 68 and 69 give each registration a restart-unique incarnation. The first
  run sequence repeats. 64 reject a conflicting run id rather than stealing
  provenance. 70 prove both first runs survive a daemon death at one root.
- 65 and 66 treat invalid permissions between bind and chmod as unsafe, not
  vacancy. 69 ensure a safe initial mode at dedicated daemon startup before
  threads or document fail-closed recovery. Never change a worktree's umask.
  Delay an old shutdown or unregister across replacement. Pin the server
  incarnation; 69 also serialize the root operation against re-registration.

### Cross-worktree freshness and crash checks

- 63 expose a transactional growth stamp for shared inputs. Advance only on
  actual set growth, not every inventory commit. 67 and 68 check for peer
  growth after seed, at refinement and before a fresh reply. Apply 74 or
  return unavailable. Cover the race between reading and committing. No
  assumption that a local merge incorporated a concurrent peer delta.
- 64 supply 67 a transaction operation to reclassify known states at inventory
  replacement, not just delisting. At the inventory B crash cut prove ordinary
  readers cannot still call A current (`src/core/state/derive.ts`, `classOf`),
  without discarding history. Verify both frozen reader and engine restore.
- 69 refuse ambiguous wrong-mode sockets, including death before chmod.
  Document discarding an interrupted disposable fixture. No global umask
  workaround. 70 check old busy host PID exit independently of lock takeover.

### Integration calls for 67 and 68

- Capture `inventory::Delta` on both inventory and result writes. In the
  inventory transaction, `Inventory::replace` then `results::reclassify`
  with the returned delisted refs. Restore `results::load` from the same
  snapshot as ledger and `inventory::load`. Copy `results::apply` notifications
  out but do not publish on rollback or ambiguity.
- `delta.merge(tx)` returns `Growth { before, after }`. A mismatch between
  `before` and the applied stamp means peer growth. Never skip to `after`
  assuming the engine saw it. On a changed stamp load a full `Shared` in one
  snapshot. Feed `engine.merge_shared(observed.as_ref(), &globs)` when no
  write is pending, including during a flight. Retry `WouldBlock` after ack.
  Advance to the snapshot stamp only on success. A true return requests
  reconciliation and revokes readiness. Recheck after writes and before
  answering a refresh. Do not retain duplicate path sets in the journal.

### 032-63 follow-up: environment walk order

Use /worker. Repair the identified order difference in `environment_walks.files`.
First pin TypeScript's stored sequence, including unsorted runner inputs and
observed startup names. Carry that order through `squeal-engine/src/keying`
(`plan.rs`, `reads.rs`, `index.rs`) to inventory capture; preserve D3 key
bytes, sorted descriptor and current SQL and journal API. Keep path ids, not
another tree of strings. Own these files and inventory code, tests and notes.
Test stored JSON against TS and prove unchanged hashes. No shared growth,
assembly or journal edits. If the rows already match, document that proof.

### Integration for 69: two identities

Read `squeal-daemon/src/{launch,socket,allocator,registration}/NOTES.md`.
Use `server.incarnation()` for the endpoint, not the guard id. A second
identity is needed inside that lifetime. Delay an unregister from client A
until after B replaces the registration for the same root. Serialization
alone won't reject A. Return the registration incarnation and require it
on unregister. Pin any operation targeting a particular owner, including
explicit replacement, before mutation. Reject a mismatch and check again
before returning a waited-for snapshot. No automatic replay. 69 may edit
65's private socket request types, codec, tests and notes narrowly for this
contract. No change to the host wire or shipping commands.

69 owns a trusted canonical clone-private 0700 temp parent outside the
worktrees and scratch store. Bound cleanup to identified abandoned entries
under the lifetime guard, never following links. Keep the retiring handle
through timeout. Only a proven retirement permits replacement. Keep compact
status available without waiting behind a slow root or holding a clone lock
across a wait. Include the service binary's feature gate in its crate manifest.

### Integration for 70: actual driver and handoff

Read `squeal-daemon/src/service/NOTES.md`. Test `squeal-dev`, not a test
facsimile. Feed explicit non-secret environment records including PATH
and `GIT_NO_REPLACE_OBJECTS=1`. Keep all calls pinned. Check currentness
and outcomes, not `ready` alone. In both Node orders include ignored tests
in `--lib` (both `registration::` and `service::`), `--test registration`,
`--test service`, ledger, inventory, results, journal and your live target.
Keep the user-bus-only scope test out of hosted CI. Allow enough time for
feature compilation and serial interleavings. Do not lose earlier coverage.

Read all 12 shared 032-57 cases from `test/contracts/start-handoff/cases.json`
and the 011-304 replay. Exercise the applicable schedules against actual
Rust lifecycle code, including joining through replacement without a second
launch or stopping the successor. Account explicitly for each case. The
private daemon does not perform hook handoffs or decide whom `start` should
stop from a stored record. Leave those launcher assertions open on 032-57,
not a fabricated PASS or a test-only reimplementation. No edits to shared
vectors or public CLI. Report scope and any real mismatches.

### Smoke collection for 71

Follow `squeal-daemon/src/service/NOTES.md`. Use a minimal tracked source
archive, pinned toolchain, matching committed bundle and explicit synthetic
session inputs. Record settings, idle interval, live host counts and PIDs,
then take the settled readings without waking a host. Check `current` and
outcomes before quiet. Record writer counter deltas, not an estimate of
lock time from wall time. Check all three databases after confirmed shutdown.
Keep both zeroes and missing evidence explicit. Report the sandbox deletion.

## Independent candidate review

Use /reviewer. Own only `reviews/wave-6.md`. Review the whole assigned
range, not just 70. Trace a result through inventory, peer growth, write,
ack and restart. Try to make stale evidence current or a retired owner
act on its successor. Check admission during panic and cancellation,
inactivity, bounded cleanup, startup races, death, guard lifetime and
scratch isolation. Check D3, D5, D14, D15 and the live/CI evidence. Read
`research/wave-6-challenge.md` as questions, not a verdict. Reproduce
specific concerns with small isolated probes, never live state. Distinguish
proven breaks from risks, the exact #379 exception, and 032-57 assertions
that need the later public launcher. Record exact SHA, checks and verdict.

### 032-66 repair 1: a probe leaves before the answer

Use /worker. Rust run 49109456518 on `5655d1733d` failed at
`tests/launch/process.rs:211` on Ubuntu x64 (reset) and macOS (EOF).
Own only this launch fixture. Force a connection to close before the
fixture replies. Prove the old server fails, then tolerate only the
expected disconnect, as the real desk does. Keep the bounded timeout,
lifetime lock, same incarnation, one start and cleanup assertions. Check
the launch target with the allocator feature and deny Clippy warnings.
Do not change production code or hide a real startup error.

### 032-67 repair 1: the revision before inventory

Use /worker. In `journal/batch.rs`, a revision can commit while the old
pass is still current to a frozen reader. A broken config can then prevent
inventory indefinitely. Own the daemon journal, ledger and results validity
helper (`results/inventory.rs` and export only), journal tests and notes.
Reproduce with a passing file, a changed body and invalid config. Revoke
incompatible current claims in the same revision transaction, including
unnumbered changes. Keep history and witnesses. Do not lose true quiet
no-op hits. Check rollback, restart, repair, late results and peers. Prove
with the real engine and ordinary TS reader before any new inventory and
after recovery. No schema or key encoding change. Coordinate any need to
expose engine invalidation. Do not edit outcomes or results tests.

### 032-64 repair 1: colliding check identities

Use /worker. Two distinct JS test names can both become U+FFFD in SQLite
TEXT. In `squeal-engine/src/outcomes` make this unrepresentable set
uncertain before acceptance. Keep the owner available. No lost failure
masquerading as a pass, duplicate key, invented name or last-wins overwrite.
Preserve noncolliding UTF-16 evidence. Check projected states after file
error expansion too. Own engine outcomes and tests, daemon results tests
and their notes only. Reproduce through bundled node:test and real SQLite
with two different lone surrogates, one failing. Test recovery, no false
hit or notifications and one surrogate alongside an ordinary name as a
positive control. Keep D3, D5, D14 and the wire intact. Coordinate other
file needs. No journal or ledger edits.

### 032-63 repair 1: expanded runtime listings

Use /worker. A recursive runtime listing grows to `data/sub/`. Delete
that directory. Live rekey retains the marker, restart at the same revision
loses it. Reproduce the review case with peer evidence and bundled Node.
Compare `src/core/scheduler/observed.ts` and `keying/plan.rs`. Persist the
monotone expansion into `observed.<project>` via the inventory delta. Keep
recursive requests, ordinary directory observations and module globs
separate. Prove matching key and closure on restart, rollback, peer merge
and no repeated growth. Own engine keying, assembly `learn.rs` and `mod.rs`
if needed, daemon inventory, inventory and keying tests and notes. No
`assembly/writer.rs` (67 owns it), outcomes, journal, ledger or schema edits.

### 032-60 and 68: backlog fairness question

Use /researcher. Own `research/wave-6-fairness.md` only. In the smoke,
two one-project roots each settled 116 files while a two-project root
settled zero. Why? Can this violate FIFO for equal requests or starve an
active owner? Trace actual admission asks, readiness, no-ask withdrawal,
quiet, retry and timeouts. Distinguish workload from an implementation
break. Use a small focused disposable reproduction or deterministic
schedule, not a local load test. Give a minimal regression and responsible
owner if broken. No product edits or verdict on the whole candidate.

### 032-74 repair 1: unrelated project growth loses admission

Use /worker. In the 71 smoke, `app` growth coincided with no progress
on `left` and `right`. The 60/68 investigation reproduced lost admission
before expiry: C denied, peer `app` grows, C syncs at retry and no longer
asks, A and B retake both slots. Keep all validated observations, but do
not revoke a selection, readiness or admission over growth solely for an
unrelated project. Include growth before and during config changes, malformed
snapshots and mixed relevant and irrelevant growth. Prove a tiny real
engine schedule still asks on retry and takes the next slot, plus relevant
fencing and a later config using the stored growth. Keep FIFO and expiry.
Own engine `keying/observed.rs` only `Keying::merge_shared`, assembly
`learn.rs` only `WorktreeEngine::merge_shared`, peer tests and assembly notes.
63 owns the rest of observed and learn. No scheduler or daemon edits.

### 032-67 repair 2: peer catch-up (S1)

Use /worker. S1 reproduced on the B2 repair. Two linked roots load
different modules in the same project and test. At B's growth commit,
A's settled pass is still current to an ordinary reader. A delayed result
retry can also publish current before ack. In the merge transaction,
withdraw superseded claims for affected peers. Protect delayed inventories
and results. Retain history, same-key recovery and unrelated project
progress. Do not recapture pending writes or wait inside a transaction.
Test the frozen reader at both cuts, retry, equivalent observations and
recovery. Same ownership as the first 67 repair, plus `Delta::merge` and
growth reporting in `inventory/shared.rs`. 63 owns `Delta::capture`.

## Independent R2 review

Use /reviewer. Own only `reviews/wave-6-r2.md`. Review the assigned
candidate at its exact SHA. Follow Independent candidate review above,
focusing on `reviews/wave-6.md` and the delta from `5655d1733d`. Check
B1 disconnects in both fixture and service, B3 name collisions after
expansion, B4 restart after deletion, and B2 plus the now reproduced S1
at the ordinary reader's transaction boundary. Try delayed inventory and
result writes, rollback, restored keys, unrelated growth during a config
switch and equivalent additions. Can growth still displace an unrelated
waiter (`research/wave-6-fairness.md`)? Check the resulting service, not
just the repairs in isolation. Keep 032-57 and #379 limits explicit.
Separate the pending 71 readings from proof of correctness. Record the
base, head, evidence, unverified claims and verdict. No implementation.

## 032-71 repeat after the writer and scheduling repairs

Use /researcher. Repeat 032-71 and Smoke collection above on the exact
R2 candidate. Own `research/wave-6-smoke-r2.md` and small sanitized
`wave-6-smoke-r2.*` evidence only. Keep the superseded run separate.
Match its three-root fixture, including Node 26.13.0, both committed
node-test sidecars, one split root and distinct core inputs. Compare
first progress and final settlement of each root. Did C progress before
A and B drained? Record any unrequested wake, delay or missed reading.
Do not change the workload to mask a problem. Follow through shutdown,
all three integrity checks and sandbox disposal. Report a correctness
failure at once. No shipping launcher benchmark or live data.

### 032-66 repair 2: prove launch claim release

Use /worker. Rust 49113992824 on `cca4bcd06c` failed at
`tests/launch/process.rs:177` with `WouldBlock` immediately after ready
on macOS and Ubuntu ARM. Determine whether the lock is leaking or a
concurrent fork transiently retains a CLOEXEC descriptor. Try a controlled
pre-exec pause or isolate the proof in its own child. Keep the claim held
until ready, prove release **while the server is alive**, lifetime exclusion,
reaping and cleanup. Check sibling lock assertions for the same race. Do not
relax identity, timeout or ownership checks. No global serialization or blind
retry. Own only `tests/launch.rs`, `tests/launch/` and launch notes. Stop
and report a production defect before changing product code. Verify under
parallel libtest with the allocator, fmt and Clippy. Give evidence and limits.

## Independent R3 review

Use /reviewer. Own only `reviews/wave-6-r3.md`. Review the assigned
exact SHA against R2 (`cca4bcd06c`) and `reviews/wave-6-r2.md`. Verify
the scope of the delta and the earlier disposition, especially R2-B1.
Trace the launch claim through Starting, Ready and shutdown. Does the
new check really run? Can a competing fork inherit a lock, or a child
silently skip assertions? Keep the timeout-disconnect and concurrency
proofs. Distinguish the hosted failure from a controlled reproduction.
Check the candidate matrix and report pending jobs as pending. Do not
retry jobs or run broad tests. Account for 032-71 using the actual
measured SHA, the cold-discovery follow-up, #379 and the open launcher
assertions in 032-57. Record the base, head, evidence, limits and verdict.
