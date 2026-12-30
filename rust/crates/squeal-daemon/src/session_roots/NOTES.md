# Private shell routing (032-99)

For an explicitly initialized disposable fixture only. No CLI, launcher,
engine, socket, SQL, registration or consumer action. Use these calls in order:

1. `session_roots::fast_gate(harness, basename, entry_cwd, project, stdin)`
   returns `bool`. False: exit 0 silently **before** root or session lookup.
   Use H `Harness`, the `shell::run` basename (no `.mjs`), canonical absolute
   `&Path` PWD, `options.project_dir.as_ref()` (`Option<&JsString>`) and
   unmodified bounded `&[u8]`. Claude and Codex can pass `&[]` before stdin.
   Claude gates `pre-tool-use` and `post-tool-batch`, trying project then PWD.
   Codex gates `pre-tool-use` and `post-tool-use`, PWD only. Antigravity gates
   `pre-invocation`, `pre-tool-use`, `stop` and `stop-slow`. Its **first**
   literal `"cwd":"` must start at byte 0..4095. Absent, empty, escaped or
   late: pass through, never substitute plugin PWD for a missing cwd. This
   only tests the starting directory or nearest Git root for config, or the
   common dir for the scratch marker. No args: don't read stdin or invoke.
   The entry dispatcher, not this gate, filters unknown basenames.
2. `SessionRoots::new(dir: &Path, cwd: &Path, harness: Harness, registered:
   &[(&Path, &Scratch)]) -> io::Result<SessionRoots>`. Pre-create `dir`:
   canonical, owned, 0700, dedicated to this fixture, outside Git metadata,
   every store and TS runtime. Do not use a parent of a registered root.
   Missing or unsafe input is an error, never initialize, repair or fall back.
   `cwd` is the entry cwd, **not** payload cwd. H shell harnesses only. Pass
   every authorized canonical root with its anchor, including linked roots
   individually and any independent second Claude project. No duplicates,
   at most `MAX_ROOTS` (32). No need to keep the slice alive. Paths UTF-8,
   at most 4096 bytes. No cwd, environment or Git command lookup.
3. Delegate H `shell::Roots::{locate,get,set,forget}` to this instance.
   `locate` resolves against entry cwd, never ambient cwd. Nearest `.git`
   wins, including from a deleted subdirectory. A foreign or malformed
   inner repository does not select an outer one. A key is session or
   `session + NUL + agent`, per H and D `consumers::Key`: nonempty UTF-8,
   at most 1024 UTF-16 units each, no LF/NUL in either ID, no explicit
   `main` agent. `shell::run` owns start/compact/child/end decisions. The
   trait is best effort as in TS. A refused operation gives no location or
   makes no update. `take_error()` returns the first I/O or validation error
   since last taken. A missing key or no matching registration is a miss.
   Don't log raw inputs. A failure syncing the directory after publication
   is ambiguous. Do not automatically replay.
4. `roots.lookup(at: &Location) -> io::Result<&Scratch>` for the provider,
   immediately before use, for each location including SessionEnd. This
   checks **both literal fields**, the allowlist, scratch identity and Git
   backlinks again. Use `at.root` for worktree identity, not PWD. Obtain
   service and registration pins separately. A gate hit, retained route or
   successful lookup does not prove a running engine or a usable database.

## Persistence and bounds

One `roots-v1-<sha256>` file per harness and session. No raw keys or paths.
Session digest, up to 1024 fixed (key digest, binding digest) pairs, SHA-256
checksum. Maximum 65,600 bytes. Corrupt or oversized snapshots are not
partially read or rewritten. Binding covers root and common paths plus
filesystem identities of root, Git entry, Git dir, common dir and scratch
marker. Every get matches against the current invocation's allowlist and
revalidates before returning. A stale digest grants nothing.

Each operation reopens and checks the directory and its original identity.
A read takes no lock: a rename gives it the whole old snapshot or the whole
new one, and it reads again when the file it opened has been replaced. A
route that is already as it should be is neither locked for nor written.
A change locks the directory, not the file replaced by rename, and rereads
before modifying one slot, preserving even siblings absent from this
invocation's allowlist. Forgetting the parent removes the whole snapshot.
No-follow, descriptor-relative operations, exclusive 0600 temp.

The disk is not waited for under the lock (032-540). The order of a change:
write and sync the temp, lock, reread, rename (or unlink), unlock, sync the
directory. The rename publishes only a synced file, so no route is ever torn.
A power loss before the last sync can lose the newest route, as it could
before: another hook may read it a moment sooner now, and a session that
comes back stores its route again. When a sibling changed the snapshot since
the first read, the temp is written again under the lock, so that the change
ends. An interrupted writer can leave an unused random temp.

A change waits for its turn until the moment given with `until`; without one,
250 ms. The shipping hook gives its own deadline less the 150 ms it keeps for
its answer, and never more than the 2 s it looks for a daemon. The private
`squeal_dev` hook gives none. No daemon takes this lock. No service, stream,
Git process or transaction waits under it. Separate
operations are not one transaction. Follow the [scratch trust boundary](../scratch/NOTES.md):
trusted owner and ancestors, local filesystem with flock, no hostile
concurrent layout changes, mounts or inode recycling. Not a real-time
bound against filesystem stalls. Digests are not authentication.

## Parity scope

`tests/session_roots.rs` and its modules exercise the production trait,
real scratch anchors and independent invocations. As in 032-76 the gate is
not authority: even relative gitdir and absolute commondir can admit a
probe but only 032-58 layouts can route. The shipping gates check existence
of `common/squeal`; this private gate checks `common/squeal-dev/development-v1`
instead. TS can follow symlinks, trusts a saved existing root and writes
separate per-key files in `squeal-sessions`. The private fixture rejects
links, malformed Git pointers (one line, 8192 bytes), unsafe directories,
unknown identities and lossy keys. It isolates harnesses and atomically
forgets children. These are private isolation constraints, not D15 waivers
for shipping. Tests pin live-marker exclusion, stale scratch, nested and
linked selection, changed cwd, concurrent sibling edits, precise Antigravity
byte offsets and Claude versus Codex fallback. No process or launcher proof.

## Live linked worktrees (032-1179)

Unlike the private fixture, the shipping adapter starts with the entry root
and Claude project, not every linked root. A tool or Stop can name only the
parent after SubagentStart named a child. Only on a retained digest missing
from those bindings, try the main root and Git's linked worktrees of the
bound clones. Require the same canonical root, backlinks, live layout and
identity digest as at Start. No path is taken from a saved session. The
ordinary match and an absent key do not list worktrees. A deleted root
cannot match. Its child stop forgets the route, and SessionEnd sweeps the
clone's remaining consumers, including the removed tree's, as in 0.1.812.
