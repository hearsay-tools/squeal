# Disk installs (032-48)

## For keying (032-51)

1. `let source = squeal_engine::install::DiskInstall::new(root)?;` takes an
   absolute worktree `&Path`. Create one per project per observation.
2. `let deps = squeal_keys::packages::installed_dependencies(&source, project)?;`
   takes the normalized project directory relative to that root (`""` at
   the root). Keep `deps.note` and `deps.patches` before consuming `deps`.
3. `let mut keys = deps.dependency_keys(environment);` Use `keys.installed`
   for the whole install, `keys.environment` for the environment and
   `keys.of(packages)` for each file. Unknown packages are `None`, not an
   empty `RunnerPackages`. These calls can still read disk.
4. `drop(keys); source.finish()?;` **before publishing any of those keys.**
   Propagate both errors: an explicit `installed_dependencies` error (such
   as a patch ancestor cycle) already ends the attempt. On apparent success,
   `finish(self) -> io::Result<()>` reports the first hard source error with
   its operation, logical path and cause, even when the compatibility reader
   suppressed it. Do not recover with a stale or opaque digest. Retry with
   a fresh source and graph. No second scan and no cache across attempts.

## Boundary

Missing optional directories are not faults. `entries` returns an error on
absence, not an empty list: the package scan can distinguish them. A complete
stale fallback or opaque segment is valid. `faults.rs` covers the pnpm scope
and virtual-store holes (Q2), and a fault first seen by `of`.

Paths resolve one component at a time from the pinned root fd. Absolute link
targets must use that root's spelling. Links may pop pinned directories and
have a 40-hop bound. They may leave the root only at or below a `node_modules`
(032-603): people link a worktree's packages from elsewhere. The walk then goes
on from `/`, still without a followed open, and only reads. A patch directory or
any other link that leaves is an error. The target's content makes the
fingerprint, so its place is in no key. A link to nothing is no install.
`modified`, `read_link` and dirent
kinds do not follow the leaf. Patch ids are device/inode pairs, never digest
inputs. `squeal-keys` owns traversal, logical names and every digest. A name
or raw link spelling that the string interface cannot represent fails the
observation rather than aliasing another name.

On Linux one `openat2` with `RESOLVE_NO_SYMLINKS` opens the folder of a path
from the root, and again from where a link leads to (032-1066). It keeps nothing
between two paths, so a folder that is replaced during the reads is found as by
the steps. At a link, an absent name or a refused call the steps take over: only
they know links, escapes and patches. Without the call all of it is steps.

Local filesystem calls are synchronous, not deadlines on a stalled disk.
Only regular files are read, at most their opened size plus one byte. A size
mismatch requires retry. Completeness is not an atomic snapshot or proof of
stability across a run. Reobserve after changes and at acceptance.

The listing never looks behind a link, so the ledger holds a lockfile there as
absent. `lockfile` exempts exactly those names from the proofs of absence: the
fingerprint is compared before each acceptance. `unreadable` and `dangling`
word a fault for a person. The runner's gap carries them to every status.

A Python environment behind a link needs no way out of the root (032-925). Its
`pyvenv.cfg` is then no file of the worktree: no ledger holds it and no proof
asks for it. `Environment::linked` has its text, and `build` puts its hash where
the key of a real folder has it, so both key alike and take each other's
results. The packages and the interpreter are in the hash and the fingerprint of
the environment, which `is_current` reads again before each acceptance.

## Patch invalidation (032-51, Wave 5 R3 B1)

`finish_patches` checks `finish` and returns physical evidence from the same
rooted `patch_directory_id` walks. Intermediate directories are exact
components, not subscriptions to every sibling. Endpoints (including empty
and absent ones) and links are subtrees: a directory can replace a link or
file. Keep every traversed component, including before `..` or another link.

If a missing or non-directory component stops the walk with more to traverse,
the project's evidence is unbounded. Empty directories can appear without a
git row. The remaining suffix may leave the prefix through `..` or another
link, including a suffix pending from a previous hop. Never resolve past the
obstruction. The depth check only rejects escapes. These facts feed
`Index::impact`, not logical names, digest bytes or additional file rows.

## Package folders (032-611)

`folder.rs` answers `InstallSource::folder`. No cheaper sign than each file's
own stat exists: pnpm hard-links the files of a `file:` folder, so an edit there
changes the installed file with no install, and neither the folder's time nor
the lockfile moves. Every look stats every file. The files are read again
only when a stat moved (device, inode, size, mtime, ctime). Stats younger than
two seconds are not remembered: the next look reads again. Measured on a
sandbox, release build, files of 8 kB: 1,000 files 19 ms once, then 1 ms a look;
50,000 files 0.9 s once, then 0.1 s a look.

## Linked folders (032-613)

`linked` follows a package's path and, if it ends outside the worktree, hands
over a source rooted at `/`. That source takes paths without a leading slash and
only reads. A file or directory without read permission counts
as "denied" and is no fault: the tests cannot read it either. Files are hashed
in a stream, as nothing limits their size. The remembered stats of `folder.rs`
serve here too. No watch covers such a folder: a change is found at the next
look at the install, at the latest after 30 seconds, or with the next edit.

With a `node_modules` that is a link itself, each package is outside the
worktree. Such a package is no linked folder, and its files are not read: it is
in the install's own `node_modules`, or in some store of pnpm's, where the path
names the content. A store folder with `@file+` in its name came from a folder
and is read, except in this install's own store (`packages/linked.rs`).

One read of an install reads each outside folder, and each install that these
folders use, once. A workspace with 1,000 packages outside needs about 2 s more
for its first result. `MAX_KNOWN` in `folder.rs` must stay above that number of
folders: with less, each look reads all their files again.

A link to a folder that holds the worktree, or to the user's home folder, is not
read at all. The keys are as if it were no link, and status names it.

Files named `*.log` in a linked folder are in no key, by their name: a program
writes them and no test is about them. A test that does read such a file does not
see it change. `squeal-ci` leaves them out as well.

A folder can also change in every run, by a package that writes a cache or `dist`
into itself. It stays followed. `written.rs` finds the files that the runs write
themselves and leaves only those out of the key; its head has the states and the
times. `assembly/folders.rs` tells it when a run of a test that uses the folder
begins and ends:

- Only the tests that use the folder are refused, by a replay of their
  dependency segments. The others of the group keep their results.
- After three refused runs in a row the test rests, 30 s and then longer
  (032-585). If the folder moves in that time, the rest starts again. Meanwhile
  the state is unknown and names the folder and the file that changed last.
- The digest names each file that it leaves out so. A folder without that file,
  or a daemon that has not learned it, has another key.

What that means for a person who works in the package while tests run: the result
for the last save comes after the rest and one run. A package that writes the
same files in each run has its first result after about 6 runs, then one run for
each edit, and again so after each start of the daemon. With a new name in each
run no file is ever known: about 6 runs an hour, and unknown. A program beside
that writes anything but a log all the time means no run and unknown, until it
stops.

Vitest's process lives on from run to run and keeps what it loaded. Its adapter
sees to that before each run (`src/runners/vitest/sources.ts`), for the modules
from outside the worktree:

- It compares them with the disk and loads a changed one anew. That is for a save
  between the listing and the look of the key. A save after that comparison falls
  into the run, and refuses it like any other.
- It drops those that changed since the last run began, and all before the first
  run. A run can build such a file before it loads it, and if the file is known as
  the runs' own, no comparison refuses the run.

A folder can hold the same before and after a run and still have been another one
in it: somebody saved a file and took that back, or the run wrote the text that
was there. `Before` compares the file times around each run, and nobody can tell
which of the two it was. So the run is refused once, and the runners start again.
If the next run of that test finds the same files changed, the test does it, and
such files refuse it no more. They stay in the key. The list is per test file and
not saved, so a test of a package that rewrites its files with the same text runs
twice, once in each daemon. A run that changes nothing there empties the list.

The refusal itself starts that next run, so a person who tries something twice
could fall into both. So each open run looks at its folders once a second. If one
holds something else than before the run, the run is refused as for a save that
stays, and nothing is learned of the test. The price: a build that takes a second
or more, with the same text in the end, looks like that too. Its first result
comes as for a package that writes a new text, after about 6 runs.

Runners keep more than modules, as Vitest does with its configuration. So
`runners_are_behind` compares each folder in the new keys with what it held when
the runners started, before anything is published. If one moved, they start again
and list once more, at most three times in a row.

What remains wrong:

- The same file saved and taken back within a second, between two looks, in two
  runs of a test in a row, or in any run if the test rewrites that file itself.
- A file that is known as the runs' own and that somebody saves only while such a
  run is open. The next save outside a run ends that.
- With Vitest, a listing beside a run that loads a module after that drop and
  before the run has built it.
