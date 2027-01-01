# Native hints (032-45)

## Engine handoff, 032-52 and 032-54

1. Start `Watch::start(&absolute_root, WatchSpec::default(), now_ms)?` before
   observing membership. Prefer supplying known exclusions up front. The root
   is canonicalized once. One `Watch` per worktree. Drop it to stop. No Node,
   git process, environment lookup, working directory or store is involved.
2. Drive `watch.drain(now_ms) -> Option<Batch>` and include `watch.next_wake()`
   in the minimum of the engine's deadlines. Both times are absolute `u64`
   milliseconds from the same caller-supplied monotonic clock. At most 25 ms
   to the next native queue check. This does not poll the filesystem for edits.
   A caller that can wait on descriptors sleeps on `input()` until `due()`
   instead (032-591). `input()` is None on macOS and in a commit checkout.
3. `Batch.paths` are sorted, unique, **root-relative** `PathBuf` hints. Use
   `OsStrExt::as_bytes`, not lossy strings. Resolve current membership, expand
   directory hints including prior descendants on removal, and re-stat. A file
   written before a new inotify watch attaches may have just its directory's
   hint. No event kind, rename pairing, existence or hash is promised.
4. `Batch.reconcile` requires a full pass even with no paths. It is set at
   startup, every 30 s since the last full request delivered, after a rule
   change, on `.gitignore` or `.git` hints, and on loss. After a drain that only
   the time brought, `may_wait()` says whether events tell of every change here.
   Then the caller may leave the pass out (032-1220). It is false at a limit,
   after a loss, on a disk that is not known to be local, for a folder that
   appeared behind a link to packages, where one file is mounted in the tree, on
   macOS and in a commit checkout. No event tells of a mount, and the watches
   stay on what it hides. So before each full pass the Linux watch compares the
   mounts that this process sees (`/proc/self/mountinfo`). One that came or went
   in the tree, above it or at a watched folder outside is a loss, as an
   unmounted disk is. Others, such as those of containers, are no news.
   `Batch.lost` is the first reason since the last drain. Surface it, invalidate
   uncertain evidence and reconcile. Use `watch.request_reconcile()` after an
   observation fails. Drain is a handoff, not proof the pass was committed.
5. For **both** hinted and full observations call
   `watch.hold_temp(now_ms, &relative_path, exists, tracked)` for candidates
   before advancing the ledger. Skip when true. A new `*.tmp.<pid>.<alnum>`
   gets a single 5 s hold from its first observation; disappearance cancels
   it. The next batch at expiry names it for one recheck. Process a batch
   before taking another. Ordinary hints debounce for 100 ms quiet or 500 ms
   from the first hint. An urgent full pass need not wait for quiet.
6. After full passes and membership changes call `watch.update(spec)?` with
   the complete current rules, **even after loss with unchanged rules**. A
   backend drop or error requests re-registration on that update. Registration
   precedes replacement; failure leaves the old watch in place, returns an
   error and requests reconciliation. Back off on persistent failures.
   On Linux more exact inputs alone need no replacement (032-1312): the live
   watch gets the folders on the way to them, and the full pass that follows
   compares what is in them. No event tells that another folder is behind a link
   to packages, so each new input also opens all of those again. Fewer inputs, other exclusions or hard links, a
   loss, a limit, a mount, a root that stands elsewhere and any error replace it
   as before. So do more new names than there are folders. FSEvents has one
   stream for the tree, so macOS always replaces it.
   `standing()` and `stood(folders)` (032-1326) say of folders that nobody opened
   whether a name came or went in one of them in between. `standing()` is None
   without a watch that tells each change (`may_wait`), at a limit, after a loss
   until the new watch, after a mount and for a root that stands elsewhere. An
   overflow or a mount in between makes `stood` false. macOS always says None.
7. At a limit of the system (032-916) `start` and `update` are no error.
   `limit()` says which: `Watchers` (EMFILE, ENFILE) watches nothing,
   `Folders` (ENOSPC) a part of the tree. The full passes find the rest, and
   `lost` stays None, so no runner starts again. The first full pass at least
   30 s after the refusal tries again, then after 60, 120 and 240 s: a try for
   a large tree walks all its folders. A try gives the old part back first, as
   does an `update` whose second subscription does not fit beside the old one.
   Whoever knows of a possible edit calls `look_soon()`: a full pass now, but
   at most one a second. Without a limit it does nothing. `blind()` has no
   `input()`, and a caller sleeps until `due()`.

8. `never` says which names did not come since a `mark`, not even for a moment
   (032-1013, Linux only). Before the names of an ignored folder are read, `note`
   it: it then has a watch of one level that gives no hints. One subscription
   serves all, with at most 256 such folders. `forget` what no run needs. Some
   disks find a file by another spelling of its name, so a path that is not plain
   ASCII never gets this word, and one that comes counts as a lost event.

9. A folder in the tree that this user may not open is no error (032-1321, Linux:
   `Native::shut`). It has no watch. The folder above tells of its `chmod`, and the
   next refresh of that path opens it. The root itself must be readable.

`WatchSpec` takes relative `excluded` and `extra_files` sets and a `hard_links`
map from **each** in-scope alias of a multiply-linked regular file to its
observed inode. Supply updated inodes on replacement. Exact extra names bypass
ordinary exclusions, not `.git` or symlink checks. In a nested repository
Linux watches the folders of such names and no others (032-880). An extra name
that is a folder tells of its own coming and going. Of each name that comes or goes
in it, it tells only if it is in `listed` too (032-1385).
The engine owns git scope, stat evidence, input discovery and durable path ids.
Policy names have checked subscription-local u32 ids. The public `Feed` drives
the same timing state with synthetic `hint` and `report_loss` inputs, without
OS registration. It is not a fallback backend.

## Bounds and limitations

- 4,096 distinct pending paths and separately 4,096 holds, each at most 4,096
  bytes. A batch can include both sets. Capacity loss requires a full pass;
  excess temps are admitted normally, with one note per saturation episode.
- Linux registers inotify through `/proc/self/fd` on no-follow descriptors.
  One nonblocking read of up to 16 KiB per drain. Directory scans are on the
  owner, not a callback. Registration permits 2,000,000 dirents and refresh
  65,536 per drain. Unsupported dirent types, missing procfs and I/O errors
  surface rather than switching to polling. Local filesystem calls
  have work bounds, not a wall-clock guarantee against a stalled filesystem.
- macOS uses a file-level FSEvents stream on a serial dispatch queue. It needs
  a UTF-8 root. The callback copies at most 4,096 names to a bounded 4,096-slot
  channel with `try_send`; loss has a separate atomic flag. Kqueue supplements
  FSEvents for external hard-link writes (one fd per supplied alias, up to 64
  ready notifications per drain). Neither backend follows directory symlinks,
  but for one case (032-603): on Linux, when a link at or below `node_modules`
  leads to an exact input, the input's folder there is watched, and only the
  exact inputs in it give a hint. macOS finds such a change in the full pass.
- Start and update can fail, including while holding two subscriptions during
  replacement. Do not treat a failed watch as a healthy empty tree. Ordinary
  Cargo tests exercise real OS notifications; macOS execution requires the
  macOS CI job, not just cross-compilation.
