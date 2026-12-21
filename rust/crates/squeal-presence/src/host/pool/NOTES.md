# Pool file layer: notes (row 032-360)

The oracle is TypeScript `squeal--v0.1.812`: `src/core/slow/slot.ts` (`takePermit`),
`src/core/capacity/marks.ts`, `src/core/daemon/paths.ts` (`preparePrivateDir`). Those files and
their imports are byte-identical on `main` at this row's base, which is why
`tests/host_pool/ts.mjs` imports the repository's `src/core` instead of a build.

## Seam for the host agent (design `research/beta-5-r6-host.md` D, slice 3)

- Before each look that takes permits: `PoolDir::prepare(&slow_slot_dir(env, uid), uid)`, from the
  clone's own launch environment, never a registration's (D16). TypeScript re-prepares on every
  acquire and so re-creates a removed runtime directory.
- Take: `pool.take_up_to(slots, seek + reserve, &owner, &wall_ms)`. The 032-359 policy decides
  what to keep (`seek`, subtracting the reserve for older waiters, the fewest workers); the caller
  drops the rest at once. An `Err` has already closed what that call took.
- Owner: `pid` the clone's pid, `worktree_id` the registration's stored worktree id
  (`worktree_id_of_real_path`), so `squeal ps` and the exec CLI's blocker lines attribute permits.
- Marks: one per worktree id. `write_mark` at each boundary and every 10 s while active;
  `clear_mark` when the last incarnation of the root retires. `read_marks(dir, own_ids, wall_ms)`
  with every root the clone serves as own, then add siblings' demand from memory.
- Clock: wall-clock epoch ms everywhere here. Never the monotonic turn clock.

## Lock-safety rules (tested in `tests/host_pool/locks.rs`)

- A permit's lock is a POSIX `fcntl` lock: any raw `open` and `close` of its inode by this process
  drops it (`a_raw_open_and_close_of_a_held_permit_drops_the_lock`, Linux). SQLite connections
  share one lock table per inode and defer such closes, so `read_record`, `held_permits` and
  another `take_permit` are safe.
- Raw opens here are only of files that cannot be a live permit: the mark `.tmp` is unlinked and
  created again `O_EXCL | O_NOFOLLOW`; a mark is read only when `lstat` shows one link and the
  opened descriptor is the same inode.
- Residual: an actor of the same uid can swap a mark name for a hard link to a live permit between
  `lstat` and `open` in `read_marks`. The directory is 0700 and that actor could kill the holder.

## Deliberate differences from TypeScript

- `SQLITE_OPEN_NOFOLLOW` on permits (as the exec CLI already did), so the directory's parent is
  canonicalized; a link in a permit's place is an error, not a permit.
- `read_marks` skips links, FIFOs and multi-link files (TypeScript follows links and blocks on a
  FIFO) and returns an error for an unreadable directory (TypeScript reads none).
- `write_mark` never writes through an existing `.tmp`; two writers of one id race to an error.
- Counts above `u64::MAX` saturate; TypeScript accepts any integral number.

## Not here

Group and slow slot files (`slow.lock`, `group.*`), `recordHolding`, CPU, quiet demand, the
exec gate (`pool.exec-gate.lock`, the CLI's), refresh timers and policy.
