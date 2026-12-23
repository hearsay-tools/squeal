# Incomplete: a Rust wt-3 leg failed the hook-timeout gate

Beta.5 R5 verification run (`docs/specifications/032-rust-core/tasks/beta-5-r5-verify.md`, "Paired benchmark").

## Inputs

- Command: `bench/boat-run.sh --ref 5ccbbc7cc1693f03f2c2b8980ee80a8a6ae0c5ef --rust ac1358675531409db6b34b2889a8a7c0e4ba419e --profile default --cells @hooks --steps 24 --repeat 3`, from a worktree at `ac1358675531409db6b34b2889a8a7c0e4ba419e` (`cand/032-beta5-fixes-r5`), with `GIT_NO_REPLACE_OBJECTS=1`.
- TS control `5ccbbc7cc1693f03f2c2b8980ee80a8a6ae0c5ef` (0.1.812). Rust candidate `ac1358675531409db6b34b2889a8a7c0e4ba419e`, rustc 1.100.1, jemalloc; binary and archive digests in `meta.json`.
- Owner: Squawk job `beta5-r5-bench`, worker @1825.19 under @1825. Started 2026-12-21 03:39Z; Rust build finished and the benchmark started 03:50Z; it stopped at 05:44Z.
- Machine: one disposable Boat sandbox `bx_sd72qekk`, `default` type (4 vCPU, 7.8 GiB), AMD EPYC family 26 model 68, BogoMIPS 8583.87. Calibration SHA-256 2093/2214/2071 MiB/s. TTL 6 h, the script's default. The script deleted the sandbox after the fetch.

## What happened

- 10 of 18 legs ran. Legs 1 to 9 (all six `ref` legs; `wt-3` Rust r1, TS r1, TS r2) exited 0 with no gate errors and 0 wrong verdicts.
- Leg 10, `wt-3@rust-ac1358675531-r2`, exited 1 after 17.5 min with `wt0: hook failure, omission or timeout`. That gate (`bench/paired-sessions.mjs`, `checkHooks`) requires every hook to exit 0 within 2000 ms. In `wt0` the first PreToolUse (step 0, 05:30:38.8Z, 6 s after that worktree's SessionStart, while `wt2`'s session was still starting) took **2010 ms**, exit 0, no text. The PostToolBatch for the same edit took 1805 ms. Every other hook in the leg was under 2000 ms. Hook counts were complete in all three worktrees (SessionStart 1, Stop 1, PreToolUse 19 of 19). Every break step in all three worktrees settled with a failing verdict on current files and a delivered push. So this was a late hook, not a wrong verdict.
- The supervisor stopped the schedule. No `stress` leg ran for either backend, and `wt-3` r3 did not run. `scorecard.md` reports `Correctness: FAILED` from leg 10 and the eight legs that never ran. Its `wt-3` rows are missing because no `wt-3` repetition is matched (TS r2 has no Rust partner).
- For scale: the largest hook in Rust `wt-3` r1 was 1571 ms (PostToolBatch); in TS `wt-3` r1 and r2, 437 ms and 355 ms.
- `scorecard-pair1.md`: the unchanged `summarize.mjs` run on a copy cut to the first `ref` pair while the run was going. It reports **Correctness: PASS**.

## Matched repetitions

`ref`, TS vs Rust, mean and range of 3 (from `scorecard.md`):

| Metric | TS | Rust |
|---|---:|---:|
| score | 84 (75–93) | 89 (86–90) |
| PreToolUse p95 | 146 ms (99–215) | 258 ms (187–327) |
| PostToolBatch p95 | 202 ms (162–268) | 613 ms (483–690) |
| status p95 | 245 ms (207–320) | 98 ms (65–120) |
| broad verdict | 61 s (47–68) | 79 s (64–109) |
| idle PSS | 423 MiB (373–510) | 201 MiB (173–215) |
| wrong verdicts | 0 | 0 |

`wt-3`, the one completed pair, r1 each (from `scores.json`, not a matched comparison):

| Metric | TS r1 | Rust r1 |
|---|---:|---:|
| score | 65.5 | 78 |
| PreToolUse p95 / max | 186 / 403 ms | 553 / 717 ms |
| PostToolBatch p95 / max | 308 / 437 ms | 1203 / 1571 ms |
| status p95 | 410 ms | 194 ms |
| broad verdict | 224 s | 181 s |
| idle PSS | 1145 MiB | 436 MiB |
| wrong verdicts | 0 | 0 |

Rust's hooks stay outside the 80 ms healthy limit. They are slower than TS's in both cells, and in `wt-3` close to the 2000 ms gate. Numbers from this sandbox are not comparable with the R4 runs, which ran on another machine.
