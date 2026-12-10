# restart-profile probes (throwaway)

Scripts and raw timings for `../../restart-profile.md`. Throwaway: run them only on a boat.dev sandbox, never on a development host. Each restart starts a real daemon, and `fullrun.sh` runs the whole suite. Paths assume the sandbox layout `~/proj` (the project), `~/tool` and `~/tool2` (Squeal checkouts with the marks), `~/ship` (these files).

| File | What it is |
|---|---|
| `instrument.py` | Inserts the temporary start marks into a Squeal checkout (run from its root). |
| `marks.patch` | The marks as a patch over `6dcc3038ae`, as built on the sandbox. Not product code. |
| `fullrun.sh` | Fills the store: `squeal start`, then `squeal run --all --wait`. |
| `restart.sh <label> <n> [prof\|snap]` | `n` no-change restarts, as `ensureDaemonProcess` spawns the daemon; start-to-`serving` per restart; `prof` adds `--cpu-prof`, `snap` copies the store before and after. |
| `diff-store.sh <before> <after>` | Rows per table that differ between two store copies. |
| `marks.mjs <dir>` | Phase table (median, range, CPU, ELU) from the restart logs. |
| `prof.mjs <profile> <log>` | Top self and total functions per phase of a CPU profile. |
| `absent.mjs <store> <root>` | Stored lists with paths absent from the worktree (approximation of `listTrust`). |
| `pools.json` | The fake dormant stack (two `ssh` pools at `.invalid` hosts) for path (b). |
| `verified-machine.ts` | Writes the `remote-key` verified-machine `meta` row, so the dormant listing runs; contacts nothing. |
| `raw/restarts.txt` | Start-to-`serving` of every restart, in order. |
| `raw/*-marks.txt` | Phase tables: `a-local` (path a), `b-dormant` (b0), `b-listing` (b1). |
| `raw/*-storediff.txt`, `raw/a-local-testfiles-diff.txt` | Store diffs across one restart. |
| `raw/a-why-unproven.txt` | Why each of the 53 files was walked, and sample absent paths. |
| `raw/a-local-prof1.txt`, `raw/b-listing-prof2.txt` | Profile slices per phase. |

Daemon logs and CPU profiles are task artifacts (linked from the findings).
