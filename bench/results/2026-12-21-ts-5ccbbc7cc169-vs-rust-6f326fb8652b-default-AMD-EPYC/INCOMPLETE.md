# Incomplete: the TS control failed its first stress leg

Beta.5 R4 verification run (`docs/specifications/032-rust-core/tasks/beta-5-r4-benchmark.md`).

## Inputs

- Command: `bench/boat-run.sh --ref 5ccbbc7cc1693f03f2c2b8980ee80a8a6ae0c5ef --rust 6f326fb8652b40d28c030305910078032ebabfff --profile default --cells @hooks --steps 24 --repeat 3`, from a worktree at `6f326fb8652b40d28c030305910078032ebabfff`, with `GIT_NO_REPLACE_OBJECTS=1`.
- TS control `5ccbbc7cc1693f03f2c2b8980ee80a8a6ae0c5ef` (0.1.812). Rust candidate `6f326fb8652b40d28c030305910078032ebabfff`, rustc 1.100.1, jemalloc; binary and archive digests in `meta.json`.
- Owner: Squawk job `beta5-r4-bench`, worker @1825.9 under @1825. Started 2026-12-20 22:47Z; benchmark started 22:54Z; it stopped at 01:38Z.
- Machine: one disposable Boat sandbox `bx_byaswzaj`, `default` type (4 vCPU, 7.7 GiB), AMD EPYC family 25 model 17, BogoMIPS 6499.99. Calibration SHA-256 1721/1696/1710 MiB/s. TTL 6 h, the script's default. The script deleted the sandbox after the fetch.

## What happened

- 12 of 18 legs ran: all `ref` and `wt-3` legs for both versions. Each exited 0 with no gate errors and 0 wrong verdicts.
- Leg 13, `stress@ts-5ccbbc7cc169-r1`, exited 1 after 24.9 min with `Error: lost daemon during idle`. In all six worktrees the step-23 broad edit timed out at 300 s (code 3, 4 to 81 of 500 test files current). Break steps wt1:8 and wt4:3 also timed out (code 3). These verdicts were late, not wrong. All six TS daemons then stopped on their own ("no session registered for 3 s after its last one ended", 01:33Z to 01:37Z), before the idle boundary.
- The supervisor stopped the schedule. No Rust `stress` leg ran, so the run has no stress comparison. `scorecard.md` reports `Correctness: FAILED` from that leg and the five legs that never ran.
- The same TS failure in `wt-6` is recorded for `ace84ed8f3` in `docs/specifications/032-rust-core/status.md`.
- `scorecard-pair1.md`: the unchanged `summarize.mjs` on a copy cut to the first pair, taken while the run was going. It reports **Correctness: PASS**.

## Matched repetitions (TS vs Rust, mean and range of 3)

| Cell | Metric | TS | Rust |
|---|---|---:|---:|
| ref | score | 80 (75–83) | 92 (90–93) |
| ref | PreToolUse p95 | 142 ms | 154 ms |
| ref | PostToolBatch p95 | 191 ms | 449 ms |
| ref | status p95 | 259 ms | 73 ms |
| ref | broad verdict | 59 s | 56 s |
| wt-3 | score | 64 (63–66) | 85 (80–88) |
| wt-3 | PreToolUse p95 | 212 ms | 413 ms |
| wt-3 | PostToolBatch p95 | 275 ms | 1053 ms |
| wt-3 | status p95 | 378 ms | 117 ms |
| wt-3 | broad verdict | 194 s | 182 s |

Rust's hooks stay outside the 80 ms healthy limit, and in `wt-3` they are slower than TS's.
