# CPU windows for the execution-host pool (032-364)

The `/proc` half of TS 0.1.812 `src/core/capacity/cores.ts`:
`createTreeCpu` (`ProcTreeCpu`) and `createHostCpu` (`ProcHostCpu`), read
together as `pool.ts` `#read` reads them (tree, then host). The policy that
uses the values is `squeal-scheduler`'s `capacity/host` (032-359); the
daemon's agent thread owns a `CloneCpu`, reads it once per look or refresh
and splits the one `CpuWindow` across its roots' injected readers. A reset
asked by one root must not clear the sample the others share; that split is
the consumer's, not this module's.

## Contract

- `CloneCpu::open(root, pid, clock)`: `None` when `/proc/<pid>/stat` under
  `root` cannot be read (TS `createTreeCpu` gives `null`). That is the
  no-tree state: no CPU gate, no `cores` in the mark. On macOS there is no
  `/proc`, so there is never a tree, as in TS. The host source is probed only
  with a tree (TS `createPermitPool` drops the host without one).
- `has_host()`: false when `/proc/stat` had no readable `cpu` line at open.
  That is the tree-without-host state; `host` stays `None` for good.
- `read()`: one paired read. `tree` and `host` are cores over each window
  since its own previous read; each takes the clock after its own files, as
  TS does. `None` at the first read, when the source cannot be read now or
  could not be at the previous read, and when the window is not positive.
  A failed read is the next window's start: recovery takes two good reads.
- `reset()`: the tree's next read starts a window. The host window goes on
  (TS `HostCpu` has no reset).
- `processes`: the pids this read listed, the daemon included, each one
  `stat` open; beside them one `task` listing and one `children` read per
  thread. A pid that left between the listing and its `stat` is counted but
  has no row. Cost visibility only.
- The clock is monotonic ms (`performance.now`); only differences count.
  Not the wall clock: the pool's marks and episodes use that, not this.
- `CloneCpu` is not `Send` (`ProcSource` holds boxed closures); build it on
  the agent thread.

## Reads

Per read: the daemon's tree from `/proc/<pid>/task/*/children`, depth first
as TS walks it, each pid once (a cycle or a repeated child is read once),
then `stat` (and the directory's owner, as `ProcSource` reads it) of those
pids only, `status` of the daemon (the existing `measure` reads its memory,
as TS does), and `/proc/stat`. No read lists `/proc` itself: neither a full
table nor a `since` table is taken, so a pid that exits causes no scan
(`no_read_lists_proc` runs the exit, birth, re-parent and reuse scenarios
with `/proc` execute-only). TS reads every host file of `PsSource.host()`
(`loadavg`, `pressure/*`, `meminfo`, `stat`) and keeps `cpuTime`; this reads
`stat` only, the same value.

The arithmetic is `model::measure` with the daemon as its only row, so a
child that ended between two reads counts through its parent's children's
times when the parent reaped it, a child gone unreaped counts nothing more,
a zombie counts through its own row, a reused pid (different start ticks) is
a new process, and a process re-parented out of the tree is not measured.
Host busy is all but idle and iowait, `%nice` included (`cpu_time`).

## Cost

`sample_cost` (release build, 200 reads each, one boat.dev `default`
sandbox, 4 vCPU, BogoMIPS 8583.8, load 0.3, 2026-12-21): a daemon alone
1 process listed, mean 66 us, median 62 us, max 198 us; a shell with 50
children 51 listed, mean 615 us, median 583 us, max 991 us. The cost grows
with the tree, about 11 us per process, not with the machine's processes.

## Tests

`tests/capacity.rs`:

- `contract.rs`: hand-checked windows over synthetic trees.
- `typescript.rs`: every scenario in `capacity/scenarios.json` step by step
  against `expected.json`, recorded from TS by `capacity/oracle.mjs` over
  the same fixture trees. Numbers compare exactly.
- `live.rs`: on Linux a real shell runs a CPU-bound subshell, reaps it and
  `exec`s `sleep`; the window equals the shell's own plus reaped ticks
  within a tick and 5 %. On macOS, no tree. An ignored `sample_cost`
  prints the cost of one read.

Regenerate or check the recording, from the repository root, after
`pnpm install --frozen-lockfile`:

```sh
node --import tsx rust/crates/squeal-ps/tests/capacity/oracle.mjs \
  > rust/crates/squeal-ps/tests/capacity/expected.json
pnpm exec biome format --write rust/crates/squeal-ps/tests/capacity/
cd rust && SQUEAL_NODE=$(command -v node) \
  cargo test -p squeal-ps --test capacity -- --ignored typescript
```

The ignored test needs an absolute `SQUEAL_NODE` and the installed
`node_modules` (for `tsx`); it runs the oracle with a cleared environment
and `PATH=/usr/bin:/bin`, and writes only a private temporary directory.

## Not here

No policy, timers, per-root split, scheduler dependency, settings, daemon
or reporting change. `squeal-cli` `hold/permit/marks.rs` `Tree` walks the
same tree for the exec permit; a later row could use `CloneCpu` there.
