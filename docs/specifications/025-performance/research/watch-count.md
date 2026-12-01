# Can Linux watch directories only, and does the rescan go away

Researcher, 2026-12-01. Brief: `watch-count-brief.md` (commit `9f002f2a3c`). Measured against Squeal **0.1.733** (main at `9f002f2a3c`, tag `squeal--v0.1.733`, the committed `plugins/claude-code` bundle); 0.1.735 (rows 025-33 to 025-35, landing while this ran) changes the pass's re-stat and chokidar's `.git` check, not what is watched. chokidar 5.0.0, @parcel/watcher 2.6.0, Node 26.13.0 and 22.19.0. Every daemon and test ran on one boat.dev sandbox, `bx_ffcrvgz6` (large: 8 vCPU, 16 GB; AMD family 25 model 160, BogoMIPS 5099.91, a Zen 4c server part, about 2.55 GHz base, inferred), Linux 6.8, with `fs.inotify.max_user_watches` 65,536 and `max_user_instances` 128 as delivered (not changed). Three runs of everything: medians, ranges in brackets. Probes: `probes/watch-count/` (README there; `out/summary.md` holds every case). This file proposes; it does not decide.

## The numbers for the decision

**Yes: Linux can watch directories only.** A port of Node 26.13's own directory-only watcher (`fsdir`) holds **4,569 watches per daemon of this repository in place of 31,206**, starts on **0.68 s of main-thread CPU in place of 4.02 s**, and turns the rescan (**3.82 s** of main thread per new exclusion) into an in-place update of **5 ms**. **14 worktrees** of this repository fit under the common 65,536-watch limit, against 2 today. It needs no native binary and runs on Node 22.19. **It misses one kind of edit the released watcher catches:** an in-place write through a **hard link that lives outside the watched tree**. The full pass finds it, 28 to 31 s later here, up to 5 minutes on an idle daemon. No tracked file of this repository has a second hard link (26,649 of 26,649 have one, read on the development host). Every other case of the brief is noticed as today, in 0.2 to 0.5 s.

| Per daemon of this repository (main: 26,649 tracked files, 4,566 directories) | Watches | Main-thread CPU to start watching | Rescan: one new exclusion (`update`, main thread) | Misses an edit today's watcher catches | Native binary | Tag |
|---|---|---|---|---|---|---|
| **released**: chokidar 5, one watch per file and per directory | **31,206** | **4.02 s** (3.82–4.07) | **3.82 s** (3.52–4.54): the watcher is replaced | (today) | no | verified by experiment |
| **fsdir**: one `fs.watch` per directory, Node 26.13's algorithm ported | **4,569** | **0.68 s** (0.68–0.94); Node 22.19: 0.97 s (0.89–0.97) | **5 ms** (3–7); Node 22.19: 7 ms | **yes: a write through a hard link elsewhere** | no | verified by experiment |
| chokdir: chokidar patched to skip its file watches | 4,569 | 4.56 s (3.61–5.46) | 6.07 s (4.57–9.32): still replaced | yes: the same hard-link write | no | verified by experiment |
| parcel: `@parcel/watcher` 2.6.0 through Squeal's parcel backend | 4,569 | 0.017 s (0.014–0.021); 0.21 s wall on its own thread | 3 ms (2–7); 33 ms wall | **yes: the hard-link write, and a later write in a directory made inside a new directory (3 of 3)** | yes: 0.47–0.52 MB per Linux platform, absent from the plugin bundle | verified by experiment |
| Node's `fs.watch(root, { recursive: true })` | Node 22.19: **61,864** (every file and directory, `node_modules` and `.git` too; no `ignore`); Node 26.13: 4,673 with `ignore` | 22.19: 1.9–2.5 s; 26.13: 0.51–0.52 s | not supported: the `ignore` is fixed at start | Node 22.19: yes, **a write after an atomic save (3 of 3)** | no | verified by experiment, read in source code |

Every directory-only variant holds the same watches: the 4,566 directories plus 3 tracked fixture `node_modules` directories, one inotify instance per daemon, as today. All 26,637 file watches the released watcher holds sit in a directory it also watches (`watches.mjs`), so the kernel already reports those files' events through the directory: the file watches add only the hard-link case. Whole-daemon RSS 30 s after the watch started: released 400 MiB (399–628), fsdir 236 (197–237), parcel 243 (193–244), chokdir 370 (362–371), fsdir on Node 22.19 200 (verified by experiment, noisy: the store and keying share it).

When each edit was noticed (write to revision, three runs each; "pass" means no watch batch held the path and only the full pass found it):

| Case | released | fsdir (26.13 and 22.19) | chokdir | parcel |
|---|---|---|---|---|
| in-place write; atomic save; rename and delete of a file and of a directory; a write inside a renamed directory; a new directory with three levels written at once | watch, 0.2–0.3 s | watch, 0.2–0.4 s | watch, 0.2–0.4 s | watch, 0.3–0.5 s |
| a later write in a directory made inside a new directory (`mkdir -p a/b`, then write `a/b/f`) | watch, 0.3 s | watch, 0.2–0.3 s | watch, 0.3 s | **pass, 28–29 s** |
| checkout of 100 files | watch, all 100, 0.4 s | watch, all 100, 0.4–0.5 s | watch, 0.4–0.6 s | watch, 0.4–0.8 s |
| through a symlinked directory; behind a linked directory (edit, new file) | watch, 0.2–0.3 s | watch, 0.2–0.3 s | watch, 0.3 s | watch, 0.3–0.4 s |
| **write through a hard link outside the tree** | **watch, 0.2 s** | **pass, 28–31 s** | **pass, 29–30 s** | **pass, 30–31 s** |
| `mmap` write (inotify reports none) | pass, 28 s | pass, 28–30 s | pass, 29–31 s | pass, 29–31 s |
| `.gitignore` excludes a directory: the edit itself | watch, **4.1–4.7 s** (the rescan) | watch, 0.4–0.6 s | watch, 5.2–7.4 s | watch, 0.5–0.7 s |
| a write in the newly excluded directory | pass, 29.5 s | pass, 29–32 s (once a later batch, 1.1 s) | pass, 30–32 s | pass or a later batch, 0.6–30 s |
| `.gitignore` includes it again; then a write there | watch, 0.4 s; watch, 0.2 s | watch, 0.4–0.5 s; watch, 0.2–0.3 s | watch; watch, 0.3 s | watch, 0.5–0.7 s; watch, 0.2–0.3 s |
| a nested repository appears; files written in it | none (correct) | none | none | none |
| queue overflow: 2,000 appends at once, daemon started with a 64-event queue | 41–58% by watch batches, the rest by the pass at 33–35 s | all 2,000 by watch batches, 1.5–2.4 s | 17–36% by watch, the rest at 36 s | all 2,000 by watch, 3.1–3.3 s |

A write into a newly excluded directory reaches a revision through the pass in every variant: the path stays in the stat cache, and the pass re-stats every cached path. That is today's behaviour, unchanged by any candidate.

## Answers

| # | Question | Answer | Tag |
|---|---|---|---|
| 1 | Where the watches go | 26,637 file watches, 4,566 directory watches, 3 for tracked fixture `node_modules` directories, none in `.git`; one inotify instance. Every file watch is covered by its directory's watch. chokidar 5 watches each file because `_handleFile` arms `fs.watch` per file; no option of chokidar 5 avoids it (`usePolling` would poll each file instead). | verified by experiment, read in source code |
| 2 | Candidates | fsdir, chokdir and parcel all reach 4,569 watches. fsdir starts six times cheaper, parcel cheaper still but native and with a second missed edit; chokdir costs as much as today. Node's recursive `fs.watch` is per-file on Node 22.19 and loses a write after an atomic save there. | verified by experiment |
| 3 | Every kind of edit | Every candidate misses the hard-link write (pass, about 30 s). parcel also misses a later write in a directory made inside a new directory. Everything else as today; the full pass stays the net for `mmap`, overflow and hard links. | verified by experiment |
| 4 | The limit | **14 worktrees** of this repository fit under 65,536 watches with fsdir, against 2 today; the 15th is partly watched, later ones not at all. One inotify instance per daemon, so `max_user_instances` (128) binds only at 128 daemons. A daemon past the limit gives today's note once and finds edits by the 30 s pass (18–28 s here); the pass stays needed there and as the net for hard links, `mmap` and overflow. | verified by experiment |
| 5 | The rescan | fsdir and parcel change exclusions in place: 5 ms and 3 ms of main thread against 3.82 s; chokdir still replaces (6.07 s). The pass that follows any watch change (row 011-183) stays: 0.9–1.0 CPU-s on Node 26.13 here. | verified by experiment |
| 6 | The answer | Build fsdir, keep the pass (section 6). | inferred from the measurements |

## 1. Where the watches go

`watches.mjs` reads every `inotify wd:` line of the daemon's inotify descriptors in `/proc/<pid>/fdinfo` and matches each watched inode against an `lstat` walk of the tree. On a worktree of main (no probe files, no `node_modules`), three starts: 31,206 watches, one instance; 26,637 regular files, 4,566 directories, 3 directories under the tracked fixtures' `node_modules`; nothing in `.git` (the spec leaves it out; the idle tick reads `HEAD` instead); 26,637 of 26,637 file watches have their directory watched too. On the probe copy (28,875 tracked files) the released daemon held 33,467 to 33,479, two of them on the linked directory outside the tree and its file. Verified by experiment.

Why each file: chokidar 5.0.0 `handler.js`, `_addToNodeFs` calls `_handleFile` for every non-directory, which calls `_watchWithNodeFs(file, listener)`, one `fs.watch` per file. Its directory watcher already passes every named event on to the file's listener: `createFsWatchInstance`, "emit based on events occurring for files from a directory's watcher in case the file's watcher misses it". The options (`index.d.ts`: `persistent`, `ignoreInitial`, `followSymlinks`, `cwd`, `usePolling`, `interval`, `binaryInterval`, `alwaysStat`, `depth`, `ignorePermissionErrors`, `atomic`, `ignored`, `awaitWriteFinish`) have none that skips the file watch. Read in source code. A file watch differs from its directory's only for events on the inode that do not go through that directory: a write through another hard link (inotify(7): directory watches report events "for objects inside the directory", by the path used), which the experiment confirms.

## 2. Candidates

Each is a patched copy of the 0.1.733 bundle (`patch.mjs`), not product code.

- **fsdir** (`fsdir.js`, 160 lines). Node v26.13.0 `lib/internal/fs/recursive_watch.js` (commit `2ec0f9ac60`, PR nodejs/node#65486, "watch directories, not files": one `fs.watch` per directory, a set of known paths, each event resolved by one `lstat` of the named entry, the watch armed before the directory is listed) ported to user land, with Squeal's chokidar filter as the ignore predicate, links listed and never followed, refused watches reported to `onError` (the existing watch-limit note), and `update` that forgets newly excluded directories and scans no longer excluded ones. Pure JavaScript on libuv's inotify (one instance per process). The start is a synchronous scan: 0.68 s of event-loop block here. Verified by experiment.
- **chokdir**: chokidar with a no-op in place of `fs.watch` for files (five anchors). Its start costs as much as today, 4.56 s: the file watch is not the expensive part of chokidar's start; its `readdirp` walk and per-entry work are. Its rescan still replaces the watcher and costs more than today (6.07 s against 3.82 s; not investigated). Verified by experiment.
- **parcel**: the existing backend selected on Linux. Native: the scan and the reading run on its own thread, so the main thread pays 17 ms to start. 2.6.0's Linux backend watches a created directory but not the directories already inside it, and keeps the old paths of a renamed directory's subdirectories (`InotifyBackend.cc`, `handleSubscription`: a `IN_MOVED_FROM` erases only the subscription whose path equals the old one); the first is the missed later write above, 3 of 3 (verified by experiment); the second was not exercised here (my renamed directories had no subdirectories) and was verified in `001-core-loop/research/watcher-daemon-and-shared-store.md`. The fix for the first, PR parcel-bundler/watcher#270, is open. Install: `@parcel/watcher` 2.6.0 is 133 kB plus one prebuilt package per platform, 465 to 525 kB unpacked for each Linux one (x64, arm64, arm; glibc and musl), with a build-from-source install script (npm registry metadata). The plugin bundle marks it external and finds it in the project at run time (`src/harness/build.ts`); a Linux user's project rarely has it, so the plugin would carry five Linux binaries, about 2.5 MB, or fall back to chokidar. Read in official docs (registry), inferred (plugin size).
- **Node's recursive `fs.watch`**. Node 22.19.0 `recursive_watch.js`: `#watchFile` arms `fs.watch` on every file and directory and has no `ignore` option; it watched 61,864 inodes of the probe copy (all of `node_modules` and `.git`), 1.3–1.8 s, +147–154 MB RSS, and a write after an atomic save produced no event in 3 of 3 runs (its watch stays on the replaced inode). Node 26.13.0: directories only and `ignore`: 4,673 watches, 0.41–0.42 s, +33–34 MB, the atomic save and the write after it both reported. The directory-only version is in Node 24.22.3 and later 24, 26.9.0 and later; not in any 22.x up to 22.23.5, nor 26.8.1 (read in source code, `lib/internal/fs/recursive_watch.js` at each tag). Its `ignore` is fixed when the watch starts. Usable directly only with an engines floor of 24.22.3; porting it (fsdir) avoids that.
- Other libraries: not determined, because none was read or run within the budget; the three above cover the native, the chokidar and the Node-algorithm routes.

## 3. Every kind of edit

Method: `cases.sh` runs each case three times per variant against the probe copy (`docs/probe/`, committed), with the daemon warm. `waitrev.mjs` polls the store's `revisions` table until every path of the case is in a revision created after the write, and reads the daemon's WCPU `kept` lines: a watch batch held the path, so the watcher noticed it. The table above has the outcome; `out/summary.md` has every run.

- The race between a new directory's event and its watch: fsdir arms the watch before listing the directory and reports what the listing finds, and Squeal's batch walks a directory hint; three levels written at once and a later write three levels down were all noticed by the watch in every variant except parcel's later write. Verified by experiment.
- Overflow: no backend reports it. libuv 1.52 (Node 26.13, `deps/uv/src/unix/linux.c`, `uv__inotify_read`) drops an event whose watch descriptor matches no watcher, and the overflow event carries -1 ("Stale event, no watchers left"); parcel 2.6.0 `continue`s on `IN_Q_OVERFLOW` (read in source code). With a 64-event queue the released watcher, which gets two events per write (file and directory) and re-reads the directory on each, left 42–59% of 2,000 appends to the pass; fsdir and parcel recorded all of them from watch batches. Whether their queues overflowed at all cannot be observed. The pass stays the net for overflow. Verified by experiment, inferred (why).
- `mmap`: no variant gets an event; the pass finds it, as today. Verified by experiment.

## 4. The limit

`limit.sh`: the probe copy plus 16 worktrees (`git worktree add`, no dependencies), one fsdir daemon each, started one after another under the sandbox's 65,536 watches and 128 instances. Per daemon: the repository 4,649 watches (its probe area adds directories), each worktree 4,603, one inotify instance each (libuv opens one per process). The first 14 daemons were watched in full; the 15th got 984 watches, the 16th and 17th none; the user's total was 65,472. Each refused daemon logged today's note once ("the system refused a file watch (ENOSPC) [...] found by the 30 s pass only") and kept running. An in-place write in the 17th worktree reached a revision through the pass in 18.2, 27.7 and 27.6 s; the same write in the 2nd, fully watched, through the watch in 0.44 and 0.32 s (`out/limit-fsdir/`). Verified by experiment.

On main without the probe area a daemon needs 4,569 watches, so 65,536 holds 14 of them (inferred: 14 × 4,569 = 63,966). Today's watcher holds 31,206, so the third worktree already meets the limit (`watcher-cpu.md` measured it). The instance limit, 128 per user, binds only at 128 daemons, beyond the watch limit for any repository with more than about 500 directories (inferred). Starting 17 daemons one after another cost each fsdir watch 1.26 to 1.94 s of main thread, against 0.68 s alone, while earlier daemons ran their start passes (verified by experiment).

Is the 30 s fallback still needed: yes, for the daemon past the limit, and the full pass remains the only net for the hard-link write, `mmap` and a queue overflow. In practice a user with fsdir meets the limit at about 14 worktrees of a repository this size, or at 2 of one about seven times larger (inferred).

## 5. The rescan

Released: a new exclusion (a `.gitignore` edit, or a new ignored directory under a watched one) replaces chokidar's watcher: 3.82 s (3.52–4.54) of main thread in `update`, and the edit's revision waits for it (4.1–4.7 s). From the new ignored directory until the daemon was quiet: 4.90 CPU-s (4.56–5.64) against 2.66 on the faster CPU of `watcher-cpu.md`. fsdir: 5 ms (3–7) in `update`, 0.97 CPU-s (0.86–1.01) in the window, which is the full pass that follows every watch change (row 011-183, `change-feed.ts`, `rebuildSpec`). parcel: 3 ms of main thread, 33 ms wall, window 1.17 (0.79–2.59). chokdir: 6.07 s, window 7.67 (6.83–11.61). With fsdir the reason for replacing the watcher (row 001-299: chokidar's `unwatch` keeps the watches below a directory) is gone: `forget` closes every watch below the excluded directory. The same holds for `LinkedWatches`, which replaces its subscriptions for the same reason. Verified by experiment, read in source code.

On Node 22.19 the same fsdir window cost 3.82 CPU-s (3.79–4.10) while its `update` cost 7 ms: the pass's re-stat phase took 3.4–4.8 s there against 0.8–1.0 s on Node 26.13 (WCPU `candMs`). That is the pass, not the watcher; option A of `watcher-cpu.md` (synchronous re-stat, in 0.1.735) addresses it. Verified by experiment.

## 6. Recommendation

**Build fsdir as the Linux backend; keep the full pass as the net.** Watches per daemon fall from 31,206 to 4,569 (14 worktrees of this repository under 65,536 in place of 2), the start from 4.02 to 0.68 s of main thread, the rescan from 3.82 s to 5 ms, and a `.gitignore` exclusion reaches a revision in 0.4 s instead of 4.3 s. No native binary, no new dependency; chokidar can leave the Linux path.

What a user could notice: nothing for ordinary edits (0.2 to 0.5 s, as today). An in-place write through a hard link that lives outside the worktree waits for the full pass: 30 s after other activity, up to 5 minutes when idle, during which Squeal reports the earlier result as current. Install size unchanged. Fewer "the system refused a file watch" notes, and fewer daemons on the 30 s passes they bring: none until the 15th worktree of a repository this size.

The hard-link gap could be closed by keeping a file watch for files whose link count is above one (`nlink`, known from the pass's `lstat`); not prototyped, and it reintroduces a per-file watch for exactly those files. Saying nothing is the alternative: the case does not occur in this repository.

Cost to build (inferred): a `dir-backend.ts` of about 200 lines from `fsdir.js`, `backend.ts` selecting it on Linux, `chokidar-backend.ts` kept for other platforms or removed, `LinkedWatches` updated in place instead of replacing. Tests that pin today's behaviour: `test/watcher/backend.test.ts` (selection per platform; write after atomic save; files written in a renamed directory), `watch-count.test.ts` (nested worktree, a rebuild releasing a subtree), `rewatch.test.ts` (a watch update followed by a reconciliation), `storms.test.ts` (200 watch-limit errors, one note), `atomic-save.test.ts`, `change-feed.test.ts`, `linked-*.test.ts`, `foreign-links.test.ts`; new: a hard-link write found by the pass, a later write in a directory made inside a new directory, a renamed directory with subdirectories, an exclusion added without a replaced watcher.

Not parcel: native, absent from the plugin, and a second missed edit. Not chokdir: no saving but the watch count, and a costlier rescan. Not Node's recursive `fs.watch` directly while the floor is Node 22.

## Open questions

1. **Slow and network filesystems.** fsdir's start is a synchronous scan (0.68 s here); on NFS or FUSE it blocks the event loop longer. inotify on those filesystems does not report other clients' writes for any backend (not measured).
2. **The hard-link gap's size in other projects.** Counted only here (none). A count over users' worktrees would decide whether to add the `nlink` watch.
3. **parcel's renamed-directory loss** was not exercised here (no subdirectories in the probe's renamed directory); it rests on spec 001's research and the source.
4. **chokdir's costlier rescan** (6.07 s against 3.82 s) is measured, not explained.
5. **macOS** was not run; nothing here changes it.
6. **This host's CPU class** is Zen 3; every number is on one Zen 4c sandbox. Ratios should hold.

## Sandboxes and cost

| Id | Type | Used for | Created | Deleted | Cost |
|---|---|---|---|---|---|
| `bx_ffcrvgz6` | large (8 vCPU, 16 GB, 2x rate) | everything | 2026-12-01 20:45:15Z | 2026-12-01 23:53:36Z | 22,595 billed seconds, **$0.23** (`boat usage` at 23:53:33Z) |

About 3.1 sandbox-hours of the large type, inside the plan's included hours. Nothing else was created.

## Sources

- Code at `9f002f2a3c` (0.1.733): `src/core/watcher/` (`backend.ts`, `chokidar-backend.ts`, `parcel-backend.ts`, `change-feed.ts`, `candidates.ts`, `linked-watch.ts`, `watch-limit.ts`), `src/harness/build.ts`, `package.json`; tests under `test/watcher/`.
- chokidar 5.0.0 `handler.js`, `index.d.ts` (the installed package).
- Node v22.19.0 and v26.13.0 `lib/internal/fs/recursive_watch.js`, v26.13.0 `lib/internal/fs/watchers.js` and `deps/uv/src/unix/linux.c`: https://github.com/nodejs/node/tree/v26.13.0; commit 2ec0f9ac60 (PR nodejs/node#65486); the same file at v22.23.5, v24.22.3, v24.23.0, v26.8.1, v26.9.0, v26.10.0.
- @parcel/watcher 2.6.0 `src/linux/InotifyBackend.cc`: https://github.com/parcel-bundler/watcher/tree/v2.6.0; PR #270 (open); npm registry metadata for `@parcel/watcher` and its platform packages at 2.6.0.
- inotify(7) (directory watches report events for objects inside the directory).
- Prior work: `watcher-cpu.md` (this folder) and its probes; `../../001-core-loop/research/watcher-daemon-and-shared-store.md` section 1.
- Probes and outputs: `probes/watch-count/`.
