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
only reads. It leaves out the observed worktree itself, by device and inode: a
linked folder can hold it. A file or directory without read permission counts
as "denied" and is no fault: the tests cannot read it either. Files are hashed
in a stream, as nothing limits their size. The remembered stats of `folder.rs`
serve here too. No watch covers such a folder: a change is found at the next
look at the install, at the latest after 30 seconds, or with the next edit.
