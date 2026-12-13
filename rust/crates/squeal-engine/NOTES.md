# Worktree engine

## Paths and revisions (032-46)

- **48, 51, 52:** one `revision::Ledger` per registration. `ledger.intern(name)`
  takes a nonempty relative git name as `&[u8]`. Keep `paths::PathId` in sets.
  `ledger.paths().lookup(name)` and `.resolve(id)` borrow the same table.
  Ids are checked u32 indices, local to that table. They can coincide across
  worktrees. Never transfer them between roots or persist them. Resolve before
  sending a batch to the writer. Non-UTF-8 names stay distinct, after JS names
  in raw byte order. Do not bind a lossy spelling to a JS or store path.
- **51:** `ledger.hash(id)` returns `Content::Present(&str)`, `Absent` or
  `Unknown`. Only `Absent` can supply a missing-file segment. `record(id)`
  can also see unverified restart rows, so do not key from it. Check merge
  holds separately. The ledger records disk facts even for conflicted paths.
- **52:** use `squeal_wire::tree::Tree` for membership, not this crate's disk
  reader. Supply `Batch { trigger, created_at, head, candidates }`. `Trigger`
  comes from `squeal_store::repos`. `HeadState` takes `head: Option<String>`
  (unborn is `None`), `dirty` and `unmerged: Option<Vec<PathId>>` (`None`
  is no observation, not a cleared hold). Abort on a failed git read. Use
  `Candidate::file(id)` even for removal hints, `.ignored(true)` for an extra
  ignored path and `Candidate::absent(id)` only for established absence.
  Last duplicate wins. A first `Candidate::seed(id)` records a baseline, not
  an edit. It still reports changes to known paths, including recreations.
- **53:** retain `ledger.epoch()` at selection and the input ids, not a copy
  of the ledger. A later `moved_at(id)` marks an edit or touch even if the
  hash reverted. `None` is not proof. At completion also re-observe inputs:
  the watcher can be late. A stage can be inspected without accepting it.
  `changes()` gives old/new hashes. `touched()` names stat changes at equal
  bytes, not a racy re-read alone. A failed read is not stability evidence.
- **54, Wave 6:** start with `Ledger::default()` or `Ledger::restore(number,
  rows)` from a single snapshot, each row `(name, Record { stat, hash })`.
  Pass `present()` and newly listed paths through startup reconciliation.
  Restored bytes are a comparison base only: the store lacks the racy bit,
  so the first pass hashes again. `file_hashes` has no absence rows.
  Assembly can restore prior absence only for exact members of a trusted
  matching inventory (`src/assembly/NOTES.md`). Prior absence is not current
  evidence either. The first accepted observation verifies it or records an
  addition, even when discovery uses `Candidate::seed`.

### Retry boundary

`ledger.stage(&mut source, batch)` borrows the ledger. Keep at most one
writer submission outstanding per ledger. Persist `Staged::updates()` and,
only for `Some(number)`, the revision (`head`, `trigger`, `created_at`,
`changes`) atomically. `Update::record == None` removes the row. The racy
bit is local. On acknowledgement call `ledger.accept(staged)`; the synchronous
alternative is `ledger.apply(&staged, write)`. This checks the base before
calling `write`. A rollback advances nothing. Retry the same stage or discard
and re-observe. An ambiguous acknowledgement needs a fresh durable snapshot,
not blind replay. An accepted stat-only or HEAD-only batch advances the local
epoch, not the revision, and invalidates competing stages. No store I/O here.

### Observations and limits

`Disk::new(absolute_root, ObjectFormat, clock)` implements `Source`; the clock
returns epoch ms. Bind it to one root and object format. It pins the root
for its lifetime. Parent links resolve within that root (40 hops); an absolute
link must use that root's spelling. Leaf symlinks hash their raw target bytes.
Regular files use `squeal_keys::files::BlobHasher` in 64 KiB chunks, reading
at most the opened size plus one byte. No git process, index shortcut, watcher,
background task or policy decision. Local I/O is synchronous, not a deadline
on a stalled filesystem.

Stat reuse needs equal mtime, ctime, size and inode and a hash taken at least
2,000 ms after mtime. Moving stats get at most three reads. Unlike the TS
negative-ctime fallback, exhaustion fails the stage with `WouldBlock` rather
than publishing unproved bytes. Short or growing reads also return `WouldBlock`.
Retain the candidates for retry and do not claim the previous ledger is current
until reconciliation succeeds. As with the TS stat cache, no observation proves
that an unobserved write and revert within one filesystem tick did not occur.

## Live proof and Wave 6 handoff (032-55)

From `rust/`, point the two variables at absolute executables for Node 22.19
and development Node 26. Rust parity runs this in both orders, plus the
ignored `assembly`, `keying` and `outcomes` host cases.

```sh
SQUEAL_NODE="$floor" SQUEAL_PEER_NODE="$dev" ~/.cargo/bin/cargo test \
  --locked -j 2 -p squeal-engine --test live -- --ignored
```

`tests/live.rs` drives two engines for the same scratch commit, one in a
linked worktree. The driver services both on each wake. It requires `Watch`
for every numbered change. No explicit reconciliation, injected hints or
requests. Revision 0 runs both files per root. The helper edits fail once,
repeat quietly and recover by rename at 1 to 3. At 4 the test holds a passing
value. Admission hold prevents preemption until the engine observes revision
5 and rejects the completed old run as stale. Only the new run can fail at
5. In the linked root a test appears, runs and disappears. An unrelated
edit advances its revision without changing the dependent result. The
unrelated test runs once per root. Reusing the registration temp as the run
log directory breaks this: node:test can read earlier tiers' graph files
with the same file index. Give every tier its own directory.

The driver acknowledges in memory, not through SQLite. Wave 6 owns clone
registration and the socket, independent per-root loops and capacity,
ordered writes through one prioritized writer per store, restart snapshots,
and lifecycle including scratch cleanup. Follow [the assembly contract](src/assembly/NOTES.md)
for borrowed data, token retry and publish-after-commit order. `ready` is
not a verdict. `executing` ends before the result write. `current` can
include failure. Test durable recovery and isolation under writer delay on
scratch stores. This proof covers neither daemon delivery nor persistence.
