# restart-profile-wave18 probes (throwaway)

Scripts and raw tables for `../../restart-profile-wave18.md`. Throwaway: run them only on a boat.dev sandbox, never on a development host. Each restart starts a real daemon, and `fullrun.sh` runs the whole suite. Sandbox layout: `~/in/*.tgz` (the project and each release's instrumented source), `~/ship` (these files), `~/proj` (the project), `~/b790`, `~/b793` (builds), `~/rp` (results).

| File | What it is |
|---|---|
| `instrument.py` | Start marks, copied from `../restart-profile-after/`. Two changes: 0.1.793's daemon awaits `loop.watching()`, not `loop.start()`, so `run.loop-started` marks the watch there, and two more marks follow the start pass (`run.start-pass-in`) and the scan mark (`run.scan-mark-written`); `baseline.commit-first` also counts the files the recheck walks (`walk=`). |
| `instrument-sw.py` | Lock, feed and loop traces, copied from `../start-writes/`. On 0.1.793 the feed's watch and start pass are traced in `daemon-loop/index.ts`, where row 025-52 moved them; no serve-first estimate build. |
| `setup.sh` | Node 26.13.0, the project as a one-commit repo, `pnpm install`, each build's Claude Code bundle, the CPU and two `dd oflag=dsync` checks. |
| `fullrun.sh` | Fills the store with 0.1.790: `squeal start`, `squeal run --all --wait`. |
| `sequence.sh` | Full run, then 0.1.790 and 0.1.793: paths (a), (b0), (b1), 8 restarts and 1 snapshot restart each; store diffs; phase tables; `w18.mjs`; `lock.mjs`. |
| `restart.sh`, `diff-store.sh`, `marks.mjs`, `verified-machine.ts`, `pools.json`, `lock.mjs` | As in `../restart-profile-after/` and `../start-writes/`. |
| `w18.mjs` | Per restart, the moments and phases the findings use (serving, the walks, misses, recheck walks, the `deferredStart` write, the lookup's lock turn, the start pass, the scan mark), then medians of runs 2 to n. |
| `raw/restarts.txt` | Spawn to `serving` of every restart, in order (the headline numbers). |
| `raw/w18.txt` | `w18.mjs` over all six series. |
| `raw/<path>-<build>-marks.txt` | `marks.mjs --skip-first` phase tables. |
| `raw/<path>-<build>-storediff.txt` | Rows per table that differ across one restart. |
| `raw/lock-timeline.txt` | `lock.mjs` over the two (b1) series. |
| `raw/a-b793-rewritten.txt` | The 22 `test_files` rows a 0.1.793 (a) start rewrites, grouped. |
| `raw/fullrun.txt`, `raw/setup.txt` | The fill's exit and length; the machine checks. |

Daemon logs are a task artifact (linked from the findings). Sandbox paths in the raw tables are written `~`.
