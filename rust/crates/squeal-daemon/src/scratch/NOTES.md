# Development scratch (032-58)

- **69:** call `Scratch::initialize(&canonical_root)` only on the explicit
  init command for a disposable clone. Creates `<common>/squeal-dev/` once,
  never adopts a directory, writes the marker last. An interrupted init can
  leave an unusable directory. Discard the fixture, don't repair it on open.
  `Scratch::open(&canonical_root)` requires the marker. It creates no Git
  data. `scratch.validate_root(&canonical_root)` checks another registration
  against this clone, including linked-worktree backlinks. `clone_id()` is
  the reader's clone id. `squeal_daemon::VERSION` uses the CLI build script.
- **61:** `scratch.database(squeal_store::StoreKind::Main)` (or `Code`, `Lint`)
  for every writer and snapshot. Open existing only, **not** create. Initial
  databases are zero bytes. You own schema and recovery validation. Use
  SQLite's no-follow flag too. WAL, SHM and rollback journals must stay 0600.
- **66:** `scratch.launch_lock()` and `scratch.lifetime_lock()` are separate,
  permanent files. Open existing, no truncate, `O_NOFOLLOW`; never unlink.
- **65:** `scratch.socket()` under root-owned sticky `/tmp` (canonicalized),
  in `squeal-dev-<effective uid>/` (0700, created on demand, independent of
  worktree and temp environment). After bind set 0600 before advertising.
  A socket of any other mode, wrong owner, alias or unexpected file is an
  error. A valid socket may still be stale. Only the lifetime owner may
  replace/remove it. Keep the shared per-user directory.

All four path methods return `io::Result<PathBuf>`. Request the path again
immediately before **every** open, including retries. No cached paths, generic
joins or fallback on error. Rechecks use metadata, not a second file handle
on a database that could release process-wide SQLite locks. No SQL or store
access on live files. The live directory and database names are inspected
with lstat only, to reject links *back* into scratch even before creation.
The marker binds the common path's clone id and the device/inode pairs of
common, scratch and the five permanent files. Sidecars can come and go.
Only the marker, five permanent files and nine possible sidecars are allowed.
Keep per-registration temp and other files outside this namespace.

## Trust boundary

Use `umask 077` when creating fixtures and running git, including `worktree
add` (see `tests/scratch.rs`). Owner-controlled canonical absolute UTF-8
roots only, no group/world-writable roots or git metadata used to resolve
identity. Supports normal `.git` directories and `worktrees/<id>` entries
with absolute gitdir and backlink, `../..` commondir. Rejects bare, separate
Git directories, relative links and nonstandard layouts. No ambient git
settings or per-request executable runs to establish ownership. These are
structural checks, not verification of Git's entire configuration or objects.

Trust the developer, clone and ancestors, mount namespace and filesystem.
The live `<runtime>/squeal` is shared with the stable release. When only its
mode is wrong it is made private again (032-711): a runner that outlived a
crashed daemon makes it with the mode of its umask after something removed it.
Below a runtime folder that is closed to everybody else, any mode is healed.
Below `/tmp` or an open runtime folder the rule is stable's
(`repairablePrivateDir`, 032-713): others could read it but not write in it, or
only the user's own group could. What others could write in stays refused, and
so do a link and another user's folder. A session start tells each refusal,
`launch::told`.

The directory is private, not a sandbox against malicious same-uid code,
privileged mounts, ACL overrides, inode recycling or concurrent replacement
between validation and a pathname-based SQLite/socket operation. Don't move,
remount, relink or externally mutate the layout while in use. A path check
cannot revoke an open descriptor. No guarantee against a stalled filesystem.

The `development-v1` marker now starts with `squeal-dev-v5` (032-204).
Version 1 binaries do not invalidate suspended private receipts on taking
lifetime (032-142). Neither v1 nor v2 writers fence consumer replacements
for absence checks (032-172). Writers through v3 can replace a handoff
without changing its timestamp or durable turn (032-191). Through v4, a
reader could admit a first Stop left unfinished between store commits:
it does not check `dev.unfinished-stop`. Older binaries must reject
these clones and vice versa.
Initialize a new disposable clone with matching binaries. No upgrade or
marker rewrite.

## Sidecars during private entry (032-237)

While Fast closes SQLite writers, Slow's directory check can still see an
unlinked WAL or SHM inode. On Linux x64/XFS a temporary probe removed only
the 5 ms contention sleep to sample the overlap more often. In 5 of 20
`launch::entry::slow_record_cannot_invalidate_fast_during_git` runs Fast
cleared the mark but Slow got `Unavailable`: a private regular sidecar had
zero links. An immediate second lstat saw absence twice and zero links
three times. This reproduces the failure, not the original run's schedule.
After the fix the same probe passed 20/20 per Node order. The probe and
instrumentation are not part of the change.

Only for an allowed sidecar name, recheck a private 0600 regular zero-link
sample once. Absence or the same detached inode counts as gone. A visible
replacement still needs the ordinary checks, including one link. This is
not a retry of entry or of any mutation. No change to permanent files,
live aliases or the trusted-filesystem assumptions above.

## The socket of a leaving owner (032-542)

The same one recheck applies to the published socket name. A private 0600
socket with zero links is an owner's just-removed endpoint and counts as gone.
A replacement needs the full check. Type, owner, mode and a second link stay
fatal.

## HEAD while Git replaces it (032-1440)

Git renames `HEAD.lock` over `HEAD`. A look at that moment can find the old inode
with no link. `text()` then looks at the name again: three quick looks, then one
after each 1 ms, 50 in all. Ten quick looks were not enough, once in three test
runs: the old inode keeps its name without a link until the rename goes on. Every
rule judges the one look that has a link. Two links, a symbolic link, another
owner or a wrong mode stay fatal, and so does a file that is gone.

## What took long (032-714)

`slow.rs` writes a line for each part of a daemon's start, each write and each
clean-up of a write-ahead log that took over 300 ms, as the stable release does
for long writes. A detached daemon says nothing else about its start. Times,
store names and counts only: no path, no test name and no text of a failure.
Nobody waits for the line.

## The folder of walks (032-1082)

`walks/` beside the stores has one file for each project state that walks were
made in (`src/walks.rs`). It is no database: stable reads the stores and does
not know this, and a reader needs a list and its print from one write. Each file
is replaced as a whole and ends with a digest. It is a cache, so anybody may
delete it. At most 16 files and 64 MB are kept.
