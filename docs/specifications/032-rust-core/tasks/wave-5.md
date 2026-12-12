# Wave 5: worktree engine

Use /worker for the numbered row. Shape: slice unless noted. Read spec D1,
D3–5, D7–12 and D14, both Wave 4 reviews' Wave 5 inputs, your board row and
`021-remote-store-and-execution/tasks/021-34/design.md` (under specifications).
One crate for the engine, not one crate per step. No shipped entrypoint,
clone server, store writes, hook, native runner or new JS graph. The existing
Node host supplies JS closures. Wave 6 consumes engine events and persists
accepted batches; provide seed and output APIs now. No mocks as the only
proof. Carry the trust boundary through every stage: missing evidence is
not a pass. Report unsupported cases, don't silently substitute defaults.

## Shared constraints and seams

- Root/session executable, supplied environment, temp root and time are
  explicit. No process-global reads in engines or mutation in tests. No
  unbounded calls, retained event histories or path lists on git argv.
  Reuse `squeal_wire::tree::Tree` for membership, git names as bytes.
  Scratch stores and scratch git only. Give all retained path sets checked
  u32 ids per worktree; content, not a generation alone, identifies keys.
- 44–47 start independently, as does 50. 44 owns `squeal-worktree`
  (shared by status and engine); 45 `squeal-watch`; 46 `squeal-engine`;
  47 `squeal-scheduler` (pure state machine); 50 `squeal-wire` only.
  No cross-dependencies in this batch beyond the landed crates. For later
  engine rows use `src/<name>/mod.rs` and `tests/<name>.rs`; append only
  your module export to `lib.rs` as a separate commit. 46 adds dependencies
  on keys, store, policy, json, wire as needed for this wave; 54 owns other
  engine manifest edits. Prefer existing types, especially `TestFileRef`.
  Record public API and limitations in crate notes. No sibling edits.
- Test first. From `rust/` use `~/.cargo/bin/cargo`, fmt, focused tests and
  clippy `--all-targets -- -D warnings`, `--locked`, `-j 2` for builds/tests.
  One rationale per dependency; isolate lockfile update as last commit.
  If needed for TS tests: frozen pnpm, lint, typecheck, targeted checks on
  development Node and 22.19. Read affected Squeal status. No local full
  suite, JS bundle build, push, board edits, delegation or heavy work.
  Commit and give exact evidence and unknowns. Wave 5 is not a shipped
  launcher. `@scheduler`, `@ff`, `@worktrees` comparisons need the Wave 10
  launcher on boat.dev, not two copies of TS. Prove behaviour now with
  bounded real operations, deterministic clocks and call counts.

## 032-44 Worktree environment and pinned Node

Start `squeal-worktree` with the resolution tests of `src/core/node-pin.ts`,
policy-node and spec 018 D18. Own the crate. `WorktreeEnv` carries absolute
root, temp, home fallback, session node if present, git and replacement env
(including non-Unicode OS values), and builds isolated child settings. Return
pinned version and absolute binary or the precise reason/wanted. No install,
no session Node required for native work. Cover both pin files, comments,
floor, policy, manager order, executable check, PATH shims in root, pathFirst,
missing install, replaced binary and bounded probe including retained pipes.
Two simultaneous roots must not share a PATH, answers, temp or env. Provide
an API for 49 and 54; don't change status or wire.

## 032-45 Native events and bounded change feed

Start `squeal-watch` from `src/core/types/watcher.ts`, `watcher/{change-feed,
atomic-save,debounce,watch-spec,exclusions}.ts`. Own the crate. Use native
inotify and FSEvents, not polling as the normal backend. Keep callbacks
bounded and nonblocking. Provide a drainable root-relative hint batch,
explicit loss/reconcile signal, monotonic injected debounce clock and next
wake. Test native create/edit/atomic rename/delete and new subdirectories on
both platforms in ordinary Cargo CI. Exercise temp holds, quiet and max
bounds, hard links, event storms, dropped hints/watch failure, exclusion
updates, nested worktree and teardown. No follows outside root. Include
periodic reconciliation request for missed changes. Engine 52/54 resolves
membership and extra inputs, not this crate.

## 032-46 Revision ledger and path table

Start `squeal-engine` at `revision` from `src/core/revision/reconcile.ts`
and `hash/stat-cache.ts`. Own crate scaffold, `revision`, `paths` and their
tests. Provide checked `PathId`/`PathTable`, seedable monotonic revisions,
HEAD/dirty metadata, sorted deltas, before/after settled git blob reads,
stat updates and an explicit accept boundary (don't advance on failed
commit). Expose current hash versus unknown/absent and path ids for later
modules. One copy of a path, no full snapshot per run. Test same-size/racy
edits, changed-during-read, disappearance, delete/recreate, symlinks, no-op,
conflicts, failed apply/retry and restart. Inject git state; no git process
or watcher here. Make inputs easy for 52 and 54 to supply.

## 032-47 Tier scheduler and quiet clocks

Start `squeal-scheduler` at `src/core/scheduler/{tier-plan,queue,quiet,
tiers,tier-width,promotions}.ts`. Own crate and tests. Implement deterministic
queued/running/settled work per lane and file/key/revision, priorities,
promotions, slow/deferred policy, grant fit and estimates, quiet waits and
next wake, cancellation/supersession, timeout split/retry, holds and stale
completion handling. Use caller-supplied grants and clocks; no background
thread. Preserve pending work when an admission fails. Keep remote/local
placement explicit for 43. Test fake-clock boundaries, busy lanes, failure
first, partial completion, superseding edits, forced and backlog work and
released catch-up. Name how the engine feeds and drains this API. Do not
start a new feature for issue 376.

## 032-50 Host lifecycle and calls

Own `squeal-wire` client, new `runner` module and its tests only. Start
with review S1 at `client/pump.rs`: reap a delayed exit off the caller path
and test the handoff. Check reply settlement at the submission deadline,
including loss during frame decode (`quality/2026-12-2.md` Q1).
Provide the engine a production session over `Client`
for the methods needed by 51/54: start and identity, discovery, environment,
closures/packages, invalidation, runs, events and cancellation. Follow
`src/core/runner-host/proxy.ts` and `types/runner.ts`. Preserve ordered payloads
and UTF-16. Nonblocking calls let edits and timeouts through while running.
Test real bundled node:test method shapes, event draining, forced notice,
host loss and clean stop. Don't duplicate the codec or scheduler. Document
the exact round trip for 51/54; leave the parity workflow to 55.

## 032-48 Disk install observations (after 46)

Own `squeal-engine/src/install/` and its tests. Implement the real per-root
`squeal_keys::packages::InstallSource` starting from the 032-09 repair tests.
Keep dirent kinds without following npm workspace links. `patch_directory_id`
follows only within the worktree and preserves logical paths. Reject cycles
and escapes even for missing targets. No stale memo between observations.
Check equal and edited npm and pnpm installs, aliasing, opaque packages,
mtime trust, permission/I/O failure and both states of the review escape.
See `quality/2026-12-2.md` Q2. Retain hard listing errors on the observation
before a compatibility reader can swallow them. Test scope denial and a
virtual-store fault separately from optional absent directories. Give 51
one completeness decision for the observation. No new digest code.

## 032-49 Pinned Node in status (after 44)

Start at `src/core/status/node-mismatch.ts` and the D10 gaps in
`test/contracts/binary-gaps.ts`. Own the pin integration in status,
sections, text and CLI including manifests and focused tests. Reuse 44.
Only probe when needed, after ending the read transaction; don't make
unrelated status calls depend on Node. Match JSON/text mismatch and pin
reasons; remove only now-passing D10 gap entries. Prove both Node versions
against the CLI contract, including absence, and no open reader during a
blocked probe. No changes to the TS implementation or wire.

## 032-43 Promoted remote tier (after 47; verify again after 011-499)

Own scheduler placement, budget and tests. While 011-499 awaits its benchmark,
use its published candidate `a6e6ef067c` for development only. Do not commit
the fixture. Isolate the fixture-dependent test in the last commit and hold
that commit for a recheck against main before Wave 5 review. Start from
`test/contracts/promoted-tier/` and TS `tier-pick.ts`, `tier-start.ts`.
Use the actual scheduler to reproduce all shared cases, remote grant and
half-timeout sizing, estimated end and no local lease for wholly remote
work. Prove fallback/local cases too. A fixture replay helper that the
engine does not use is not enough. No remote provisioning or TS edits.

## 032-52 Listing reconciliation (after 45, 46)

Own engine `listing` and tests. Start at `watcher/{candidates,git}.ts`,
`scheduler/listing-view.ts`, `keys/glob-listings.ts` and `squeal_keys::walk`.
Build a worktree-scoped delta from either hints or full passes, feeding 46.
Use bounded git calls (extend `wire/src/tree` narrowly if needed). Include
HEAD moves, ignored-but-declared inputs, new/deleted subdirectories, changed
ignore rules, clean startup and untracked paths. Keep compact listing
view digests to invalidate affected walks even on additions, not serialized
trees. Test missed events/overflow, both raw name spellings, nested roots,
ignored outputs, directory rename/removal and stale snapshot recovery in
scratch git. Abort on failed observation, never publish an empty tree.

## 032-51 Content keys and impact (after 46, 48, 50)

Own engine `keying` and tests. Start at `keys/{key-index,closure,environment}.ts`,
`scheduler/{keying,revision}.ts` and 032-09 vectors. Consume verified JS
identity, runner observations, policy inputs and 48's installs. Use D14 for
native identity (`native` version slot, Node names). Reuse `squeal-keys`
for every byte. Keep unknown versus absent, packages unknown versus empty,
ordered imports, setup/config, declared inputs, glob/listing dependencies,
runtime evidence and opaque fallback. Provide per-file keys, invalidation
and compact reverse index; never call incomplete observations current. Check
real npm/pnpm and TS-derived bytes, unchanged and transitive edits,
missing-to-present, conservative uncertain inputs and changed environment.
Check 48's observation completeness after all reads (Q2); a digest alone
does not certify a complete observation. Supply the API to 54. No new parser.

## 032-53 Result acceptance (after 46, 50)

Own engine `outcomes` and tests. Start with `scheduler/{stability,accept,
store-results}.ts`, `types/runner.ts` and `state/`. Take run identity,
selection evidence and current observations explicitly. Reject stale or
unstable results (including edits reverted mid-run); distinguish incomplete,
partial, timed-out, skipped, cancellation and loss from pass. Project
ordered errors with worktree temp roots and D14. Produce compact current
state and transition output for the writer, preserving provenance. Test
first failure, changed failure, quiet repeats, recovery, unrelated edit,
changed key, late duplicate, missing results and unproved remote input.
No database or delivery adapter.

## 032-54 WorktreeEngine (after all above)

Shape: finish. Own engine assembly, manifest and integration tests. Start at
`src/core/scheduler/{scheduler,step,revision}.ts` and `watcher/change-feed.ts`.
Connect the landed modules, don't reimplement them. One engine per registration,
explicit environment/temp, policy and verified Node client, native feed and
full reconciliation, revisions, impact, planning, real runs and acceptance.
Drive by bounded steps with a next wake even without edits. Expose status,
transition deltas and revision/results batches with acknowledgement and
restart seed for Wave 6; no database or process-global state. Exercise stale
runs, timers, host death, two roots, idle stop and orderly shutdown. Include
an ordinary config-to-host path, not just tests constructing raw protocol
frames. Report any missing seam before narrowing scope.

## 032-55 End-to-end proof (after 54)

Shape: finish. Own `squeal-engine/tests/live*`, crate handoff notes and the
Rust parity workflow. Drive the public engine against the committed Node
host in real scratch git worktrees without injected hints. From a clean
baseline, edit a helper, see the dependent test fail once, repeat silently,
recover, then change during a run. Show changed keys and revisions, unchanged
unrelated file, atomic save, added/removed tests, explicit distinct env and
temp, no cross-talk or stale pass, and bounded teardown. Require the proof
in Rust parity CI; run on Node 22.19 and 26 locally. Report failures to the
coordinator rather than changing the code under test. Document what Wave 6
must own. Do not ship a CLI entrypoint.

## Parallel scan

Use /quality. Shape: survey. Scan only `57d840b332..c06b3f54b6` (Wave 4,
13 rows). Start with `squeal-wire` and package readers and follow touched
seams. Cite file and line, distinguish optional reductions from prerequisites.
Commit only `quality/2026-12-2.md` in this spec; label proposals with `Q`
ids rather than reserving board numbers. No builds, evals or other edits.
