# Host probes: TypeScript and Rust on live states (spec 032 Wave 2c, row 032-16)

`status` reads four things outside the store: the host load, the pid namespace, process liveness and the slot permits. They are live, so there is no golden file: `host-probes.test.ts` makes the states, asks TypeScript's functions in process and `squeal-presence`'s `host-probes` example (one JSON array of queries on stdin, one array of answers on stdout) on the same states, and compares the answers as JSON text, so the properties' order counts too.

```sh
(cd rust && cargo build --locked -p squeal-presence --example host-probes)
SQUEAL_HOST_PROBES_BIN=$PWD/rust/target/debug/examples/host-probes \
  pnpm exec vitest run test/contracts/host-probes/
```

Without `SQUEAL_HOST_PROBES_BIN` the test is skipped, as `test/contracts/cli/` is without `SQUEAL_BIN`, so no stale binary is compared.

## What is compared, and where it comes from

| Probe | TypeScript | Rust (`squeal_presence::host`) | States |
|---|---|---|---|
| load | `hostLoad` (`src/core/retry/load.ts`) | `host_load` | the CPUs exactly; the one-minute load equal to TypeScript's read just before or just after, since it moves |
| pid namespace | `pidNamespace` (`src/core/delivery/harness-process.ts`) | `pid_namespace` | this host's |
| harness gone | `harnessGone(process, pidNamespace())` | `HostProbes::harness_gone` | alive, stopped, a zombie, reaped (`../presence/processes.ts`); alive with another start time, another namespace, a fractional pid |
| pid runs | `pidRuns` (`src/core/status/slot-holders.ts`) | `HostProbes::pid_runs` | the four processes, `0`, `-1`, `1` (another user's: refused, so running), `2 ** 31` (Node throws) |
| held permits | `heldPermits` (`src/core/slow/slot.ts`), `null` where it throws | `HostProbes::held_permits` | held by another process with its files, free, held with an earlier holder's files, not a database, held with no holder table, held with a text pid, mode 000, another group's, a bad group name, a directory others may read, a missing one, a path with `..`; again after every holder stopped |
| slow slot permits | `slowSlotDirOf` (exported for this test) then `heldPermits`, as `slowSlotOf` calls them | `HostProbes::slow_slot_permits` | scope `user`, `repository`, and values that keep the default; a repository with an id, one without, a worktree with no row |

Each permit is held by a `node` process of its own running `takePermit`'s SQL under `locking_mode = EXCLUSIVE` (`live.ts`), never by the test or the binary. The test also pins the states themselves (which processes are gone, which permits are held and how), so a broken fixture cannot pass both sides.

TypeScript's `HeldPermit` carries the permit's file name; `squeal_states::HeldPermit` does not, so the test compares `{ record, unknown }`.

## What the probe does to a permit file

Exactly what TypeScript's `permitFree` does: it opens the file read-write (SQLite creates it if it vanished after the `existsSync`), sets no busy timeout, runs `BEGIN EXCLUSIVE` and at once `ROLLBACK`, and closes. For that instant the permit's lock is held, so a daemon taking the permit then finds it busy and retries on its next pass, as beside TypeScript's probe. It writes nothing and makes no journal (the cargo test `held_permits_reads_live_locks_and_their_records` compares the directory before and after); a hot journal a dead holder left is rolled back, as any SQLite opener does. A held permit's record is read through the `immutable` URI, read-only, which takes no lock.

## The platforms

The processes case needs `/proc` and runs on Linux only. No CI job runs Vitest on macOS. CI's macOS job (`rust.yml`, `macos-26`) runs `cargo test`, which runs `rust/crates/squeal-presence/tests/host.rs` there: `kill(pid, 0)` on a live child, a zombie and a reaped one, the permits held by another process, unreadable, released, the private-directory checks, the records, the slot directory, and the load from `getloadavg`. Without `/proc`, `pid_namespace` is `None` and nothing is known to be gone, which that test asserts.

## Left to 032-08

- CI runs this test only when a job builds the example and sets `SQUEAL_HOST_PROBES_BIN` (`rust-parity.yml`, which this row does not own).
- `HostProbes::new(common_dir)` takes the worktree row's `commonDir` (`None` without a row), read in the status read.
- Rust never writes the repository id that TypeScript's `repositoryId` draws when it is missing: the directory of a new id holds no permit, so both give none, but a common dir where TypeScript's write would throw gives `null` there and none here.
