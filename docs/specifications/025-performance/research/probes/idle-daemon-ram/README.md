# Probe for `../../idle-ram-baseline.md` (throwaway)

Settled idle memory of Squeal daemons, measured the same way for two refs in one boat.dev sandbox, so spec 025 Wave 16's candidate compares with its base (`0.1.785`) on one machine. Throwaway: kept as the record of how the numbers were made and to rerun on the candidate. It runs only on boat.dev, never on a development host or the lab VM: it starts real daemons, full test runs and `pnpm install`.

## Run it

```sh
# From any worktree of this repository; about 1 h per ref and scenario set, results in out/.
docs/specifications/025-performance/research/probes/idle-daemon-ram/boat-probe.sh \
  --ref squeal--v0.1.785 --ref <candidate sha or tag>
```

- `--ref` (once per version): the plugin bundle committed at that ref (`plugins/claude-code`, as `bench/boat-run.sh` takes it) and, for the `squeal` scenario, the repository's whole tree at that ref (`git archive`, about 87 MB as zstd). Both refs share the sandbox; each scenario runs once per ref, alternating which goes first (as `bench/run-all.mjs`).
- `--scenarios size-l,wt-3,squeal` (the default), `--repeat N` (runs per scenario and ref), `--steps 24` (the scripted session's steps).
- `--node 26.13.0`: the Node the probe and every daemon run on, installed with nvm in the sandbox. Default: this repository's `.node-version`. `--node system` keeps the sandbox's own (Node 24 on 2026-12-11, which `bench/` runs on).
- `--sandbox <id>` runs on a sandbox you created for the task (move its `results/` and `probe.log` aside first; the push replaces `up/`, and the Squeal clone's template is keyed by its source's hash, the bench projects' by size); `--keep` keeps the sandbox; `--attach <id>` fetches a run already started. `--extra "<probe.mjs flags>"` passes flags through, for a smoke test: `--steps 2 --extra "--after-gc 5000 --later 10000"`.
- Results: `out/<date>-<labels>-bogomips-<n>/`: `summary.md` (the tables), `summary.json`, `meta.json` (machine, Node, glibc, calibration), `probe.log`, and per run `runs/<scenario>@<label>/`: `run.json` (every reading in full), `run.md`, `series.json` (PSS and RSS every 5 s), `logs/` (the daemon and store-process logs), `session-wt*.jsonl`.

## What it does (`probe.mjs`)

Each scenario runs on a fresh HOME, store and copy of its project, one at a time:

- `size-l`: `bench/gen-project.mjs` with 2000 test files (the `size-l` cell's project, pinned `BENCH_DEPS`); `squeal start`, `squeal run --all --wait`, then one `bench/session.mjs` session of `--steps` steps (seed 100), as the cell's session phase.
- `wt-3`: the 500-file project in three worktrees (`git worktree add`, `node_modules` copied); start and full run in the first; start in the others and `waitForBaselines` (`bench/lib.mjs`); three sessions at once, 3 s apart (seeds 100 to 102), as the `wt-3` cell.
- `squeal`: Squeal's repository at that ref, as one commit, dependencies installed with its own pnpm (`corepack pnpm install --frozen-lockfile`); `squeal start` and `waitForBaselines` (tests listed, files counted, up to 15 min); no edits and no runs. Its own `squeal.config.json` applies (`baseline.onStart: lookup-only`, coverage off, complexity on), so on an empty store the daemon lists and counts but runs no test: a dormant worktree.

Then, for every daemon: the probe waits for the daemon's idle GC line after its own worktree's work (its session's end; in `wt-3` a worktree whose session ended first goes idle while the others still work) (`no tier for 60 s: a last-resort GC took ...`, matched by the `[pid]` prefix in `.git/squeal/logs/daemon-*.log`; at most `--gc-wait`, 15 min), then `--after-gc` (120 s) after the last daemon's line takes reading 1, and `--later` (300 s) after that reading 2. A reading covers every daemon, each of its child processes and every store process (`store-process`): `smaps_rollup` (PSS, RSS, Pss_Anon, Pss_File), `status` (RssAnon, RssFile, VmHWM, Threads), the smaps split below, and the anonymous mappings over 1 MiB by size. PSS and RSS of the same processes every 5 s from the work's end to reading 2 (`series.json`) give each daemon's PSS just before and just after its idle GC. The log lines each daemon wrote within 10 s after its idle GC are kept, so a candidate's own release line shows.

`report.mjs` then writes `summary.md`: per scenario and reading, the median and range (min to max) per version, daemon numbers pooled over every daemon of that version's runs, totals per run; with two versions, the change of the median.

## The smaps split (`mem.mjs`, checked by `classify-check.mjs`)

Linux names no anonymous mapping by owner, so `mem.mjs` splits a process's anonymous memory by address and shape:

| Class | Rule | What lands there |
|---|---|---|
| `v8` | anonymous below `0x400000000000`, or executable | V8's heap pages of every isolate (main thread, worker threads), large objects, the code range |
| `wasm` | anonymous, writable, followed by 1 GiB or more of inaccessible reservation | WebAssembly memory (web-tree-sitter) |
| `glibcMain` | `[heap]` | glibc's main malloc arena: the main thread's `malloc`, SQLite on the main thread, small Buffers |
| `glibcArena` | other anonymous, start aligned to 64 MiB | per-thread malloc arenas: SQLite and Buffers of worker threads and libuv's pool |
| `nativeMmap` | other anonymous | malloc chunks large enough for their own mmap (large Buffers), thread stacks |

`classify-check.mjs` allocates about 64 MiB of one kind per fresh child process and prints which class grew. On the sandbox's Node 26.13.0 (2026-12-11, BogoMIPS 8583.8), every kind landed in its class: JS objects on the main thread and in a worker thread in `v8` (120 and 133 MiB with V8's overhead), a two-byte string in `v8`, one 64 MiB Buffer in `nativeMmap` (63.9), 32 KiB Buffers in `glibcMain` (64.4), SQLite's cache on the main thread in `glibcMain` (70.7) and in a worker thread in `glibcArena` (73.0), a WebAssembly memory in `wasm` (64.0). Limits: V8's own `malloc`ed side tables count as glibc (5 to 6 MiB per 120 MiB of JS objects in the check); an anonymous executable mapping is counted as V8 wherever it lies; a large native mmap that happens to start on a 64 MiB boundary counts as an arena.

## Files

- `boat-probe.sh`: the host side: archives each ref, creates or reuses a sandbox (`--no-env`), pushes `probe/`, `bench/*.mjs`, the plugins and sources, installs the Node, starts `probe.mjs` detached, polls, fetches to `out/`.
- `probe.mjs`: the sandbox side, above. Imports `bench/lib.mjs` (`timed`, `daemonPids`, `storeProcessPids`, `procStat`, `squealCommand`, `waitForBaselines`) and `bench/machine.mjs` (`calibrate`), runs `bench/gen-project.mjs` and `bench/session.mjs`.
- `mem.mjs`: `/proc` readings and the split.
- `classify-check.mjs`: the split's check; run it on the Node the probe uses.
- `report.mjs <out> [<out>...]`: the tables. With several result folders (separate invocations in one sandbox, such as a base and a candidate) it reports their runs together, grouped by version, with the change of each median, to stdout only.
- `out/`: the committed runs (no work trees, no stores).
