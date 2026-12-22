# Incomplete: the TS stress leg's startup checkpoint missed the harness bound

Beta.7 row 435, candidate 2. Both legs at the same commit and version, as the
[Candidate 2 checks](../../../docs/specifications/032-rust-core/tasks/beta-7.md#candidate-2-checks)
require. Same harness, unmodified, unchanged gates and deadlines. One paired run.

## Inputs

- Command: `bench/boat-run.sh --ref 112085c2a870a22ad3c0cdd3cd7d6e85aae6c92b --rust 112085c2a870a22ad3c0cdd3cd7d6e85aae6c92b --cells ref,wt-3,stress,load-50,size-l --steps 24 --repeat 3`, default profile, with `GIT_NO_REPLACE_OBJECTS=1`. `bench/` in the worktree that ran it is identical to `bench/` at `112085c2a870`.
- Both legs report `0.2.0-beta.7` at `112085c2a870a22ad3c0cdd3cd7d6e85aae6c92b`. The TS leg ran the committed `plugins/claude-code` at that commit: `dist/cli/squeal.mjs` SHA-256 `1c8887b1f12f…` and `bin/squeal` `629b746b9cf1…`, matching `meta.json` and `git show` locally. The stable 0.1.812 bundle at `5ccbbc7cc169` is `a5922d525ecf…` with the same launcher. Rust source archive and binary digests are in `meta.json`; jemalloc, rustc 1.100.1, built on the sandbox.
- Owner: Squawk job `bench-435-cand2`, worker @1825.126 under @1825. Started 2026-12-21 20:12Z; benchmark 20:17Z to 00:34Z (2026-12-22). Remote deadline 02:02:06Z, not reached.
- Machine: one disposable Boat sandbox `bx_qhchrrv4`, `default` type (4 vCPU, 7.8 GiB), "AMD EPYC". BogoMIPS not recorded. Calibration SHA-256 2327/2332/2346 MiB/s (`meta.json`); steal 0.0 to 5.0% per cell. The script deleted the sandbox after the fetch; no command ran on it afterwards.
- The schedule runs cells in the order `ref`, `size-l`, `wt-3`, `load-50`, `stress`, alternating which leg goes first.

## What happened

- All 24 cells of `ref`, `size-l`, `wt-3` and `load-50` (three repetitions per leg) exited 0 with no cell errors. Store and code integrity ok in every cell.
- `stress@ts-112085c2a870-r1`, the first stress cell, exited 1 after 10.3 min (steal 1.4%). Its startup `squeal run --all` on wt0 reached the harness's 600 s bound with no verdict (code 3, 600.5 s): 200 of 500 test files done, 200 running, 100 queued, 0 known failures. Inventory publication was seen at 137 s and the first result at 404 s. The daemon log shows no error, no lost or refused writes and one 349 ms store write. Store and code integrity ok. This is a missed time bound, not a wrong result.
- The supervisor stops the schedule at the first failed cell. No Rust stress leg and no stress r2 or r3 ran. `scorecard.md` reports `Correctness: FAILED` for that reason.
- For comparison only: the stable TS stress leg in the beta.5 R4 pair (`../2026-12-21-ts-5ccbbc7cc169-vs-rust-6f326fb8652b-default-AMD-EPYC/`, 0.1.812 at `5ccbbc7cc169`) finished the same checkpoint in 499 s (publication 60 s, first result 247 s), then failed later with `lost daemon during idle`. One sample each, on different sandboxes (calibration 1721/1696/1710 there, 2327/2332/2346 here); the idle calibration says nothing about speed under load.

## The stress startup, from the retained evidence

Sources: `cell.json` `startup` (harness polls, each event bracketed by two polls), `phases.runAll.ms` (the harness's `squeal run --all` call with its 600 s bound), `samples.json` (100 ms process sampler: cumulative clone CPU seconds and per-process CPU) and the daemon log. Times are seconds after the cell's clock start.

- Only wt0 started. `startup` has one entry; wt1 to wt5 start after the baseline settles, and their shutdown calls answer `No daemon running`. The leg ran no Rust or native process and used one clone, so no lease, registry or stable-startup interaction (436) was involved.
- No unaccounted sampler interval: 5,969 samples over 5 to 606 s, no gap over 1 s. The publication and first-result poll brackets are 213 ms and 207 ms. The daemon log has no line between its spawn (5 s) and `serving` (about 137 s); its first line coincides with inventory publication, as in the `ref` cells.

| Phase | This leg (beta.7) | Stable leg (R4) |
|---|---|---|
| ready to publication | 131 s, 19.5 clone CPU-s (0.15 cores) | 53 s, 8.0 CPU-s (0.15 cores) |
| publication to first result | 267 s, 201 node children, 0.43 CPU-s and 3.95 s each | 187 s, 201 children, 0.28 CPU-s and 2.77 s each |
| next 196 s | 159 children, 63 CPU-s | 226 children, 64 CPU-s |
| at 600 s | 200 of 500 files done | settled at 507 s |

- The clone got the same CPU rate in both legs (0.15 cores before publication, about 0.33 after), at most five concurrent test children, and steal 1.4% against 1.5%. The difference is CPU-seconds spent for the same work under the 100% load: 2.4 times before publication and 1.5 times per test child.
- The extra cost appears only under load. Unloaded, this beta.7 leg spends less than the stable leg: `ref` r1 before publication 2.3 against 3.4 CPU-s, test children 0.16 against 0.21 CPU-s; `wt-3` before publication 2.4 to 2.7 CPU-s against 3.5 to 9.6 on earlier stable runs. Under 50% load the same build varied from 2.9 to 13.5 CPU-s before publication across its three `load-50` repetitions.
- So the time went to CPU demand under contention, not to waiting or a lost interval. One stress sample on each side, on different machines, cannot separate a code change from a load-sensitive cost.

## Correctness of the completed cells

In `ref`, `size-l`, `wt-3` and `load-50`, both legs: `session.verdict.wrong`, `session.pushFail.missed`, `session.pushRecovery.missed`, `notice.falseAlarm`, `notice.unnamed`, `notice.wrongTest`, `notice.wrongSession` and `hook.overTimeout` are all 0.

## Matched repetitions, medians of three (range in `scorecard.md`)

| Cell | Metric | TS | Rust |
|---|---|---:|---:|
| ref | score | 92 | 90 |
| ref | PostToolBatch p95 | 101 ms | 294 ms |
| ref | status p95 | 141 ms | 44 ms |
| ref | idle PSS | 516 MiB | 193 MiB |
| size-l | score | 63 | 86 |
| size-l | PreToolUse p95 | 79 ms | 235 ms |
| size-l | PostToolBatch p95 | 240 ms | 872 ms |
| size-l | verdict p50 | 1839 ms | 3348 ms |
| wt-3 | score | 86 | 92 |
| wt-3 | PostToolBatch p95 | 133 ms | 493 ms |
| wt-3 | verdict p50 | 1479 ms | 1085 ms |
| load-50 | score | 78 | 90 |
| load-50 | PostToolBatch p95 | 216 ms | 583 ms |
| load-50 | broad verdict | 144 s | 79 s |

## Limits

- No stress comparison: one failed TS stress leg, no Rust stress leg.
- Healthy-limit overruns (hook p95 above 80 ms, `cmd.runAll.overhead`, `store.longWrites`, tree RSS) are listed per cell in `scorecard.md`; they are not correctness failures.
- The harness copies daemon logs only for TS legs, so Rust diagnostics are `cell.json`, `samples.json` and the session files.
