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
targets must use that root's spelling. Links may pop pinned directories, never
leave the root, and have a 40-hop bound. `modified`, `read_link` and dirent
kinds do not follow the leaf. Patch ids are device/inode pairs, never digest
inputs. `squeal-keys` owns traversal, logical names and every digest. A name
or raw link spelling that the string interface cannot represent fails the
observation rather than aliasing another name.

Local filesystem calls are synchronous, not deadlines on a stalled disk.
Only regular files are read, at most their opened size plus one byte. A size
mismatch requires retry. Completeness is not an atomic snapshot or proof of
stability across a run. Reobserve after changes and at acceptance.

## Patch invalidation (032-51, Wave 5 R2 B1)

`finish_patches` checks `finish` and returns the physical paths encountered
by `patch_directory_id` on this attempt. That walk visits the patch root,
directories (even empty), links, intermediate links and their targets. A
missing component contributes a conservative prefix. Changes under a walked
directory or to the exact components used to reach it affect the project's
readers. This includes a parent replaced by a symlink, not its other children.
The writer latches those impacts at revision ack. The paths are neither logical digest
inputs nor additional file rows. This covers acknowledged changes, not a
transient change unseen by listing (for example inside an ignored subtree).
