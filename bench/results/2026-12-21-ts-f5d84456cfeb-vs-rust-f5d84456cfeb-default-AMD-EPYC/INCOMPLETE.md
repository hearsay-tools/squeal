# Incomplete: the TS control failed its first stress leg; Rust stress unmeasured

Beta.7 row 032-435 ([Paired measurements](../../../docs/specifications/032-rust-core/tasks/beta-7.md#435-paired-measurements)). This uses the union of `@hooks` and `@scheduler`, each common cell once.

## Inputs

- Command: `bench/boat-run.sh --ref f5d84456cfeb3b038b645abd26eb15f416251268 --rust f5d84456cfeb3b038b645abd26eb15f416251268 --cells ref,wt-3,stress,load-50,size-l --steps 24 --repeat 3`, default profile, run with `GIT_NO_REPLACE_OBJECTS=1` from a worktree at `063c060692`. `bench/` and `rust/shims/client/socket.mjs` are identical there and at the staged SHA.
- Both legs are at the staged release `f5d84456cfeb3b038b645abd26eb15f416251268` and both report version `0.2.0-beta.7`. TS bundle and launcher digests, and the Rust archive and binary digests (rustc 1.100.1, jemalloc, release), are in `meta.json`.
- Owner: Squawk job `bench-435`, worker @1825.113 under @1825. Started 17:31Z. The Rust build finished and the benchmark started at 17:37Z. It stopped at 21:57Z.
- Machine: one disposable Boat sandbox, `default` type (4 vCPU, 7.7 GiB), AMD EPYC (BogoMIPS 7100.0). Calibration SHA-256 was 1903/1919/1932 MiB/s, and steal was at most 2.9% per leg. TTL was 6 h, the script default. The script deleted the sandbox after the fetch.

## What happened

- 25 of 30 legs ran. Legs 1 to 24, which are every `ref`, `size-l`, `wt-3` and `load-50` leg for both backends with 3 repetitions each, exited 0. They had no gate errors and 0 wrong verdicts. Every break and fix push was delivered, and store and code integrity were ok.
- Leg 25, `stress@ts-f5d84456cfeb-r1` (6 worktrees, 100% load), exited 1 after 18.2 min with `Error: lost daemon during idle`:
  - In all six worktrees, steps 0 to 22 settled correctly, with every break and fix push delivered.
  - The step-23 broad edit (500 test files selected) timed out at 300 s in all six (code 3, outcome `timeout`, result `none`). 4 of 500 test files were current in five worktrees, and 105 of 500 in one. None were failing. The other files stayed pending, either "waiting for CPU (4 of 4 cores in use; Squeal's daemons hold 1 of 3 test slots)" or "queued behind the vitest tier of ~101 test files". Daemon logs show the pool granted a vitest tier only after 260 to 278 s.
  - These verdicts were late, not wrong. The sessions then ended at staggered times.
  - Five TS daemons stopped on their own ("no session registered for 3 s after its last one ended", 21:53:35Z to 21:56:44Z) before the harness's idle boundary. The sixth stopped at the harness's `squeal stop`.
  - Every hook in the leg was under 2000 ms (max 327 ms).
- The supervisor stopped the schedule at that leg. `stress@rust` r1 to r3 and `stress@ts` r2 and r3 never ran. **Rust stress is unmeasured, not failed.** `scorecard.md` reports `Correctness: FAILED` from leg 25 and the legs that never ran.
- Precedent: TS `5ccbbc7cc169` (0.1.812) failed its first stress leg the same way on another `default` sandbox: [2026-12-21-ts-5ccbbc7cc169-vs-rust-6f326fb8652b-default-AMD-EPYC](../2026-12-21-ts-5ccbbc7cc169-vs-rust-6f326fb8652b-default-AMD-EPYC/INCOMPLETE.md). There, all six broad edits timed out at 300 s and all six daemons stopped before the idle boundary. So this is not new in beta.7's TS backend.
- No rerun and no harness, timeout, budget or scoring change, per the row and the coordinator.

## Matched repetitions

Mean and range of 3, from `scorecard.md`. TS is `ts-f5d84456cfeb`, Rust is `rust-f5d84456cfeb`.

| Cell | Metric | TS | Rust | Δ% |
|---|---|---:|---:|---:|
| ref | score | 86 (83–93) | 93 | +8% noise |
| ref | PreToolUse p95 | 106 ms (90–115) | 125 ms (110–136) | +18% noise |
| ref | PostToolBatch p95 | 148 ms (134–172) | 321 ms (279–369) | +118% |
| ref | status p95 | 230 ms (174–290) | 50 ms (45–52) | -78% |
| ref | failure push p50 | 1218 ms | 1382 ms | +13% |
| ref | broad verdict | 46 s (45–49) | 44 s (41–45) | -6% |
| ref | idle PSS | 436 MiB | 195 MiB | -55% |
| size-l | score | 68 (63–75) | 82 (76–86) | +20% |
| size-l | PreToolUse p95 | 79 ms (72–91) | 336 ms (301–369) | +325% |
| size-l | PostToolBatch p95 | 202 ms (180–239) | 1277 ms (1199–1390) | +532% |
| size-l | status p95 | 198 ms | 175 ms | -12% noise |
| size-l | failure push p50 | 1261 ms | 2352 ms | +87% |
| size-l | broad verdict | 165 s (158–175) | 172 s (165–178) | +4% noise |
| size-l | idle PSS | 626 MiB | 336 MiB | -46% |
| wt-3 | score | 75 | 93 | +23% |
| wt-3 | PreToolUse p95 | 100 ms (93–105) | 171 ms (153–182) | +72% |
| wt-3 | PostToolBatch p95 | 111 ms (104–122) | 499 ms (461–526) | +348% |
| wt-3 | status p95 | 150 ms | 45 ms | -70% |
| wt-3 | broad verdict | 121 s (116–128) | 100 s (98–103) | -17% |
| wt-3 | idle PSS | 1168 MiB | 479 MiB | -59% |
| load-50 | score | 89 (83–93) | 90 | +1% noise |
| load-50 | PreToolUse p95 | 98 ms (91–106) | 105 ms (102–107) | +8% noise |
| load-50 | PostToolBatch p95 | 181 ms (172–193) | 344 ms (337–356) | +90% |
| load-50 | status p95 | 179 ms | 42 ms | -77% |
| load-50 | broad verdict | 115 s (111–118) | 50 s (49–51) | -56% |
| load-50 | idle PSS | 463 MiB | 200 MiB | -57% |
| all four | wrong verdicts | 0 | 0 | |

## Observed risk (timing, not correctness)

Rust's hook time grows with project size and TS's does not. In the session driver's per-hook times on `wt0`, PostToolBatch p50 and max were:

- 500 files (`ref` r1): 256 and 445 ms on Rust, 75 and 146 ms on TS.
- 2000 files (`size-l`): about 960 to 980 ms and 1341 to 1430 ms on Rust, 79 to 80 ms and 195 to 303 ms on TS.

The `size-l` Rust maximum uses about 70% of the 2000 ms hook gate. A larger project would likely cross it. In `size-l`, Rust's failure push p50 is 2352 ms against 1261 ms on TS. Rust's verdict p50 is 3741 to 4181 ms, above the 3000 ms healthy limit. Every hook in every completed leg was under 2000 ms.

Rust is ahead on `status` latency, idle memory, and the broad verdict under load (`load-50`, `wt-3`).
