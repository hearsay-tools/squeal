# Probes for `coverage-remote-cost.md` (throwaway)

Throwaway scripts, kept as the record of how the numbers in `../../coverage-remote-cost.md` were made. They ran only on boat.dev sandboxes (`/home/user` is the sandbox's home), never on a development host. Do not run them anywhere else: they start daemons, stop every daemon of the probe's worktrees and delete their stores.

The remote is the fake `ssh` of spec 029 D2.5 (`test/runner-host/remote/providers/fake-ssh.ts`), written as a script by `fake-ssh.sh`: a login directory on the same sandbox with its own HOME and `XDG_RUNTIME_DIR`. No credential is used.

## `repo/`: this repository (sandbox `bx_tb3e3eh5`)

- `setup.sh`: Node 26.13.0 through nvm, the repository from `git archive HEAD` as one commit on `main`, `pnpm install --frozen-lockfile`, a copy of `plugins/claude-code`.
- `env.sh`, `fake-ssh.sh`: the probe's XDG dirs, the fake `ssh` first on PATH, `remote.json` for `/home/user/repo` (`lanes` and `runners` `"all"`, `whenLost: "not-run"`).
- `q2.sh`: question 2. Branches `narrow-main`, `wide-main` (coverage off, the repository's config) and `main-on`, `narrow-main-on`, `wide-main-on` (a commit setting `coverage.enabled: true` in the sandbox copy); `squeal code --base` twice per branch under `/usr/bin/time -v`. Its single `status --wait` before the coverage-on gates also returned on news, with files still running; see `q2b.sh`.
- `q2b.sh`: the coverage-on half again, each gate only after `status --wait` returned on quiet.
- `q4-repo.sh`: question 4. Per arm, a fresh store, the daemon started and settled, then `sampler.mjs` and `prof.mjs` from the checkout of the narrow branch until quiet.

## `bench/`: the bench project (sandbox `bx_8699c3w6`)

- `setup.sh`: `bench/gen-project.mjs` 500 test files, `pnpm install`, worktrees `wt1` and `wt2` (the `wt-3` cell's shape).
- `q1.sh`, `all.sh`: question 1. One repetition: no store, `squeal run --all --wait` on the remote, stop, clean start of the three daemons, then 12 edits in `wt0`, each timed with `status --wait <path>` and then waited to quiet. `all.sh` alternates the arms, 3 repetitions each, then one profiled repetition per arm.
- `q1multi.sh`, `multi.sh`: question 4, busier: all three worktrees work through the edit list at once (modules shifted by 250 and 125 in `wt1`, `wt2`), `wt0`'s daemon profiled; on, off, on, off.
- `q3.sh`: questions 2 and 3 on the bench: gate runs after the daemon's remote runs, coverage on with the remote on Node 26.13.0 or 24.22.1 (with and without an `engines` pin), and coverage off.
- `sampler.mjs`: every 500 ms, each daemon's process and main-thread CPU, RSS, and its descendants' CPU split by HOME into local and remote (`ROOTS` selects the daemons).
- `prof.mjs`: `SIGUSR1`, then `Profiler.start`/`stop` over the inspector until a stop file appears.
- `analyze-prof.mjs <profile> <bundle squeal.mjs> [--json]`: splits the main thread's samples by step, through the bundle's `// src/...` module markers.
- `summarize-q1.mjs <run dir>...`: per-run windows and per-arm medians and ranges.

## `out/`

- `q1/summary.jsonl`: one line per run (`off-1` to `on-3`, the profiled `off-p`, `on-p`), then per-arm medians and ranges; `*.edits.jsonl` the time to result per edit; `3wt-*.edits.jsonl` the busier runs'.
- `profiles/*.json`: `analyze-prof.mjs --json` of every profile (`repo-off`, `repo-on`, `bench-1wt-*`, `bench-3wt-*`); `repo-samples.jsonl` the sampler's numbers for the repository's runs. The raw `.cpuprofile` and sample files (2 to 3 MB each) are not kept.
- `gates/`: each gate run's stderr and `/usr/bin/time -v` output (`q2-*` this repository, `q3-*` the bench; `q2b-*` the repeated coverage-on half), the logs, and the daemon status texts the findings quote.
