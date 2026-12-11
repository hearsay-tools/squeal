# Probe for `../../session-start-hook.md` (throwaway)

Times the Claude Code plugin's SessionStart hook many times per version, paired in one boat.dev sandbox, so the question "did Wave 16 make the slowest session start slower?" (row 025-64) does not rest on the benchmark's one to three samples per cell. Throwaway: kept as the record of how the numbers were made. It runs only on boat.dev, never on a development host or the lab VM: it starts real daemons, full test runs and `pnpm install`.

## Run it

```sh
# From any worktree of this repository; about 1 h 50 min for the default shapes, 3 runs and 6 cycles.
docs/specifications/025-performance/research/probes/session-start-hook/boat-probe.sh \
  --ref squeal--v0.1.786 --ref squeal--v0.1.789 --repeat 3 --cycles 6
```

- `--ref` (once per version): the plugin bundle committed at that ref (`plugins/claude-code`). Versions alternate run by run (A B, B A, A B) in one sandbox.
- `--shapes size-l,wt-3` (the default): bench's 2000-file project in one worktree, and its 500-file project in three.
- `--node system` (the default) runs the sandbox's own Node, which `bench/` ran on (v24.22.1 on 2026-12-11).
- `--keep` keeps the sandbox; `--sandbox <id>` reuses one this task created (its templates stay); `--attach <id>` fetches a run already started. Without `--keep` the sandbox is deleted after the fetch.
- Results: `out/<date>-<labels>-bogomips-<n>/`: `summary.md` (`report.mjs`), `meta.json`, `probe.log`, and per run `runs/<shape>@<label>-r<n>/`: `samples.jsonl` (one line per hook call), `run.json`, `logs/` (daemon and store-process logs), `prof/` (CPU profiles of the P samples).
- `node prof.mjs <out dir>`: the P samples' heaviest functions per version. `node null-rate.mjs <out dir>`: standard deviation per sample, a bootstrap interval of the difference of means, and how often the bench's 3-against-3 range rule separates two equal versions at this spread.

## What it does (`probe.mjs`)

Per run: a fresh HOME and store, the project copied, `squeal start`, cold `run --all --wait`, the other worktrees started and settled (as `bench/run-cell.mjs` phases 1 to 5), one keeper session per worktree (`keeper.mjs`, from `../idle-daemon-ram/`) so the daemons stay up. Then each cycle:

1. one leaf module edited per worktree and `status --wait` on its test file: a tier runs, so every daemon's idle GC is due again 60 s later;
2. **C**: 25 s later, compile cache cleared, one session start in wt0 (idle, before the idle GC);
3. **A**: 2 s after every daemon logged its idle GC (and, on 0.1.789, its idle release), compile cache cleared, session starts in wt0, wt1, wt2, 3 s apart. This is the benchmark's SessionStart: a HOME whose compile cache never held `session-start.mjs`, 1 to 4 s after the idle GC;
4. **W**: two warm session starts; **K**: one more cold start, about 10 s after the GC;
5. **E**: the hook bundle in a directory without Squeal (Node start and bundle load only); **N**: `node -e 0` through `hooks/run`; **P**: a warm start under `--cpu-prof`.

Every session start is followed by its SessionEnd, so the keepers stay the only sessions. `out/2026-12-11-smoke-*` is the one-cycle smoke test of the probe, not evidence.
