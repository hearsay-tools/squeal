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
- 58–60 first. Then 61–66 independently. 67 consumes 61–64. 68 consumes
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

## 032-63 Inventory and learned inputs

Own `inventory`. Follow engine `keying/NOTES.md`, assembly writer boundary,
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

Own `results`. Start with `outcomes/NOTES.md` and TS result, state and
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
owned token per registration. Atomically write inventory, exact, delisting
and learned inputs together; results with learned deltas. Retry only after
proven rollback, unchanged payload, never rerun. On ambiguity or failed
ack fence the retiring incarnation and restore one trusted `Seed` with
merges and original provenance. Publish only committed notifications.
Prove lost ack, before/after commit crashes including unnumbered updates,
ignored stopped re-add, partial snapshot, real engine readback, failure
repeat and recovery, and a peer with the same key. Document APIs for 68.

## 032-68 Independent engine owners

Own `registration`. Drive one engine thread per root with 59, 60 and 67.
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

Own daemon `tests/live*` and Rust parity workflow. Drive the development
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
settlement, two readings. Record build SHA, machine, clocks, workload,
process and child PSS/RSS, totals per root, single-writer queue delay vs
SQLite busy, commits, failures, shrink/purge and integrity. Verify actual
outcomes and cleanup. Compare to the historical TS wt-3 figures, naming
all differences. Not a paired benchmark or a cutover gate. No production
change or full benchmark. Report any correctness failure immediately.
