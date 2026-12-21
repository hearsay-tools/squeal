# Host admission policy (032-359)

The pure half of TS 0.1.812 `src/core/capacity/pool.ts` (`LockFilePool`),
`share.ts`, `cores.ts` (gate only) and `background.ts`. One `Pool` is one
TS pool: one worktree id, one mark. It does no file, lock, clock or `/proc`
access. 032-360 owns permit files and marks; the daemon agent (slice 3 of
`research/beta-5-r6-host.md`) owns the thread, config and CPU sources.

## Call sequence

1. The caller reads the fresh foreign marks (`fresh(mtime, now)`, 30 s,
   skipping `.tmp` files, unparseable files and its own id) and calls
   `look(ask, &marks, now)`.
2. It takes up to `plan.seek + plan.reserve` free permits, lowest index
   first, holding each as it goes. It stops early when `seek` is 0.
3. `plan.keep(taken)` is the only place the reserve is subtracted. It keeps
   the first `keep` permits taken and closes the rest at once. Below
   `plan.fewest` it keeps none.
4. `settle(plan, kept, write)` records the outcome and calls `write` with
   the mark. If `write` fails, the wait (since, slow, least, pending), the
   previous mark and the lease are restored, and the caller closes the kept
   permits. The refusal and the ceiling episode are not restored, as in TS.
   A plan settles only directly after its own look; otherwise it panics.
5. `shrink` returns how many of the lease's last-taken permits to close;
   `release` and `close` mean all of them. The returned `Update` is the
   mark file action. Write errors after that are the caller's to swallow,
   as TS swallows them; the next `refresh` writes the mark again.
6. While `ticking()`, call `refresh(now)` every `MARK_REFRESH_MS`.
7. `withdraw(now)` only when the caller's last waiting demand was
   explicitly cancelled (032-363). Not on a polling gap, a partial or full
   grant, an interrupted turn or an obsolete generation: those keep TS's
   30 s forget.

Every `now` is wall-clock epoch ms: `since`, the 30 s forget, the 5 s quiet
rewrite, the 1 s host window and the ceiling episodes, as TS uses
`Date.now`. CPU readings carry their own (monotonic) windows inside the
injected `TreeCpu`/`HostCpu`. The 250 ms staged-permit interest of the clone
belongs to `Capacity`, not here.

## CPU states

- No tree (macOS, or no `/proc/<pid>`): `Pool::new` drops the host source.
  No gate, no `cores` in the mark, `running` returns `None`, a refusal is
  never `Ceiling`. The ceiling still sizes backlog shares.
- Tree, no host: the gate counts the marks' cores; a ceiling refusal logs
  nothing.
- Tree and host: the backlog gate counts the host's busy cores beyond the
  tree when more; one log line per refusal episode, one at its end.

A clone with several roots gives each `Pool` a `TreeCpu` that returns that
root's share of the one tree measurement, and passes each sibling's current
mark among the others. Then the clone is charged its measured cores once
(`cpu_states.rs`, `split_tree_samples_charge_a_clone_once`).

`most()` is the permanent ceiling of one tier (slots under the project cap).
A tier whose `least` exceeds it runs at `most()`. A `Share` refusal below
`most()` is contention, not a cap.

## Differences from TS, none observable through a consumer

- `shrink` or `release` of an unknown or released lease does nothing. TS
  `shrinkTo` after `release` could rewrite the mark with a changed want.
  No caller shrinks a released lease.
- TS `running` and `expectBacklog` leave `#mark` unset when the directory
  check throws. Here the caller checks the directory and skips the write;
  the pool's mark state is still set, so a later `refresh` may try to write
  it again, which fails the same way.
- `Mark::since` is an integer. TS writes integers (`Date.now`); a foreign
  fractional `since` must be mapped by 360's reader (TS would keep it).
- TS sums marks' cores in `readdir` order. Order changes only the last bit
  of a float sum. The vectors use dyadic cores so the order cannot matter.
- Ids compare by bytes, JS strings by UTF-16 units: equal for hex ids.

## Additive seam: `withdraw` (032-363)

TS has no withdrawal: a cancelled waiter stops looking and its mark states
the wait until the 30 s forget, so peers reserve permits for it meanwhile.
`withdraw` drops the pending want at once. With no lease it also ends the
wait (`since`, slow lane, least). A held lease keeps `since`, because a
partly served lease waits too and the pool cannot tell whose wait it is.
Edit CPU and quiet demand stay. Nothing calls it in the TS vectors, so
`expected.json` and the oracle are unchanged
(`tests/capacity_host/withdraw.rs`).

## TypeScript oracle

`tests/capacity_host/oracle.mjs` runs `scenarios.json` against the real
`createPermitPool` (`src/core/capacity` is unchanged since
`squeal--v0.1.812`) in a private temporary directory, with fake tree and
host sources, an injected clock (mark mtimes follow it), foreign marks and
permit holders, captured refresh timers and several pools in one directory.
`expected.json` is its recording; the plain `cargo test` replays it.

Regenerate or check it, from the repository root, after
`pnpm install --frozen-lockfile` (Node with `node:sqlite`, 22.19 or later):

```sh
node --import tsx rust/crates/squeal-scheduler/tests/capacity_host/oracle.mjs \
  > rust/crates/squeal-scheduler/tests/capacity_host/expected.json
pnpm exec biome format --write rust/crates/squeal-scheduler/tests/capacity_host/
cd rust && SQUEAL_NODE=$(command -v node) \
  cargo test -p squeal-scheduler --test capacity_host -- --ignored
```

The ignored test needs an absolute `SQUEAL_NODE` and the installed
`node_modules` (for `tsx`). It compares the live output with the recording,
then the Rust replay with the live output.
