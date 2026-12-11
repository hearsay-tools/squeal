# restart-profile-after probes (throwaway)

Scripts and raw timings for `../../restart-profile-after.md`. Throwaway: run them only on a boat.dev sandbox, never on a development host. Each restart starts a real daemon, and `fullrun.sh` runs the whole suite. Sandbox layout: `~/in/*.tgz` (the project and each build's instrumented source), `~/ship` (these files), `~/proj` (the project), `~/b784`, `~/b785`, `~/b785r`, `~/b785w` (builds), `~/rp` (results).

| File | What it is |
|---|---|
| `instrument.py` | Start marks into a Squeal checkout, and `src/core/start-marks.ts`. Copied from `../restart-profile/`; takes either ledger key-row write (0.1.784 or row 025-51) and counts rows written (`keyRowsWritten=`). |
| `instrument-walk.py` | Extra marks over `instrument.py` for `23c64bcb38`: per runner closure call in `resolveClosures`, `trackUntracked`, `storeClosures`; why `provenHere` and `ownWalksOf` do not prove or record a list; where a walk view is undefined. |
| `setup.sh` | Node 26.13.0, the project as a one-commit repo, `pnpm install`, each build's Claude Code bundle. |
| `fullrun.sh` | Fills the store with 0.1.784: `squeal start`, `squeal run --all --wait`. |
| `sequence.sh` | Full run, then 0.1.784 and `0106b5aa8a`: paths (a), (b0), (b1), 8 restarts and 1 snapshot restart each; store diffs; phase tables. |
| `sequence-repair.sh` | After it, `23c64bcb38`: (a) and (b1), the same way. |
| `sequence-walk.sh` | After it, `23c64bcb38` with `instrument-walk.py`: 4 (a) restarts and 1 with `--cpu-prof`. |
| `restart.sh` | `TOOL=<build> restart.sh <label> <n> [prof\|snap]`: `n` no-change restarts as `ensureDaemonProcess` spawns the daemon. |
| `diff-store.sh`, `marks.mjs`, `verified-machine.ts`, `pools.json` | As in `../restart-profile/`; `verified-machine.ts` also takes `remove`. |
| `slice.mjs` | Top self and total functions of a CPU profile inside one window of mark `hr=` times. |
| `raw/restarts.txt` | Start-to-`serving` of every restart, in order. |
| `raw/<path>-<build>-marks.txt` | Phase tables (`marks.mjs --skip-first`) and per-run lines; b784 = 0.1.784, b785 = `0106b5aa8a`, b785r = `23c64bcb38`. |
| `raw/*-storediff.txt` | Rows per table that differ across one restart. |
| `raw/a-walk-split.txt`, `raw/a-walk-prof.txt`, `raw/a-own-why.txt` | The (a) walk per call, its profile slices, and why each walked file is not proven. |
| `raw/fullrun.txt` | The full run's exit and length. |

Daemon logs and CPU profiles are task artifacts (linked from the findings).
