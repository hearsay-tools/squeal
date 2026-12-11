# start-writes probes (throwaway)

Scripts and raw tables for `../../start-writes.md` (spec 025 rows 025-60, 025-61). Throwaway: run them only on a boat.dev sandbox, never on a development host. `setup-fill.sh` runs the whole suite, and each restart starts a real daemon. Sandbox layout: `~/in/proj.tgz` (`git archive` of the probed commit), `~/ship` (these files), `~/proj` (the project and its store), `~/b`, `~/bp` (instrumented builds), `~/clean` (the store as a (b1) restart finds it), `~/rp` (results).

| File | What it is |
|---|---|
| `setup-fill.sh` | Node 26.13.0, the project as a one-commit repo, `pnpm install`, then one `squeal run --all --wait` with the project's own committed bundle. |
| `instrument.py`, `marks.mjs`, `verified-machine.ts`, `pools.json` | Copied unchanged from `../restart-profile-after/` (start marks, phase tables, the verified-machine row, the dormant stack). |
| `instrument-sw.py` | After `instrument.py`: `trace-mark` lines per scheduler lock turn (ask, take, free), feed watching and start pass delivered, loop batch in and out, and per statement shape calls and ms inside `deferredStart`'s commit (`stmt` lines). With `SW_SERVE_FIRST=1` the feed's start does not await its start pass (an estimate build, never product). |
| `setup-builds.sh` | Builds `~/b` (instrumented) and `~/bp` (instrumented, serve-first). |
| `restart-sw.sh` | `TOOL=b\|bp restart-sw.sh <label> <n> [clients]`: `n` no-change restarts as `ensureDaemonProcess` spawns the daemon. With `clients`: plain `squeal status` at 3, 5, 7, 9 s after the spawn, then at `serving` a plain status and a named `status --wait 20000 <path>`, each timed. |
| `sequence-sw.sh` | The run: 8 (b1) restarts of `b`, the clean store copy, the write variants, 6 (b1) restarts of `bp`, 3 + 3 client restarts. |
| `variants.ts` | `tsx sw/variants.ts <clean store> <variant> <work dir> [--stats]` in a build: deferredStart's clear (key rows, then `sink.refresh`) or a cheaper write of the same rows on a fresh copy of the store, in one transaction; prints times, change counts, a second connection's read time, and digests of what readers read. Variants: `sink`, `sink-upsert`, `set`, `set-marker-once`, `row-update`, and the cost splits `sink-nomarker`, `sink-noborn`, `sink-notrig`, `sink-noidx`. |
| `lock.mjs` | Per restart log: the start's timeline from the trace marks (listing's lock turn, feed start pass, `serving`). |
| `raw/restarts.txt` | Spawn to `serving` of every restart, in order. |
| `raw/marks.txt` | `marks.mjs --skip-first` phase tables of `b1-b` and `b1-bp`. |
| `raw/deferred-stmt.txt` | `deferredStart`'s commit per restart: the ledger laps and the statement lines. |
| `raw/lock-timeline.txt` | `lock.mjs` over all four series. |
| `raw/clients.txt`, `raw/status-samples.txt` | Client timings; the first lines of statuses during the start and of the named wait. |
| `raw/variants.jsonl`, `raw/variants-upsert.jsonl` | Every variant run (the second batch: `sink`, `sink-upsert`, `set`). |

Daemon logs are a task artifact (linked from the findings). Sandbox paths in the raw tables are written `~`.
