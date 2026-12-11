# start-recheck-misses probes (throwaway)

Scripts and raw data for `../../start-recheck-misses.md`. Throwaway: run them only on a boat.dev sandbox, never on a development host. Each restart starts a real daemon, and `fullrun.sh` runs the whole suite. Sandbox layout: `~/src` (the pushed checkout), `~/proj` (the project), `~/tool` (Squeal with the dump), `~/rm/<label>/` (results).

| File | What it is |
|---|---|
| `setup.sh` | Builds `~/proj` and `~/tool` from `~/src`, applies the dump, typechecks and builds the bundle. |
| `instrument.py`, `miss-dump.ts` | The dump, not product code. With `SQUEAL_MISS_DUMP=<file>`: each first-lookup miss's key parts, the recheck's diff, the dormant lookup's misses. With `SQUEAL_PKG_FILE` (and `SQUEAL_PKG_USE=1`): the emulation of row 026-69, stored closures keyed with their last walk's packages. |
| `fullrun.sh` | Fills the store: `squeal start`, then `squeal run --all --wait`. |
| `restart.sh <label> <n>` | `n` no-change restarts as `ensureDaemonProcess` spawns the daemon, each with its own dump. |
| `fix-runs.sh` | Rebuilds with the emulation, then series d (as shipped), e (emulated) and f (dormant, emulated). The dormant stack is `../restart-profile/pools.json` with `../restart-profile/verified-machine.ts`. |
| `provenance.sh`, `provenance-fix.sh` | Q3: one file of the 211 edited, one restart, reverted, one restart; as shipped and emulated. |
| `raw/the-211.txt` | The 211 paths, identical in restarts a-2, a-3, b-1 to b-3. |
| `raw/groups.txt` | First-lookup misses and recheck diffs grouped, per local restart, with one verbatim line of each. |
| `raw/runs.txt` | Start-to-`serving` per restart and every summary line (`t` is ms since process start). |
| `raw/provenance.txt` | The Q3 recheck lines and `squeal status` of the edited file. |

Series: a (local, 3), b (dormant stack with the listing, 3), d (local, 3, saves packages), e (local, emulated, 3), f (dormant, emulated, 2), c and g (provenance). The full per-file dumps stayed on the deleted sandbox's copy; the summaries above are taken from them.
