# Incomplete: the Rust stress leg failed on late broad verdicts

Beta.5 R5 follow-up, the coordinator's decision after the main R5 run
(`../2026-12-21-ts-5ccbbc7cc169-vs-rust-ac1358675531-default-AMD-EPYC/INCOMPLETE.md`) stopped on
a Rust `wt-3` leg before any stress leg ran. Same harness, unmodified, unchanged gates. `--cells ref,stress`
makes `schedule()` run ref TS, ref Rust, stress Rust, stress TS, so Rust stress runs first.

## Inputs

- Command: `bench/boat-run.sh --ref 5ccbbc7cc1693f03f2c2b8980ee80a8a6ae0c5ef --rust ac1358675531409db6b34b2889a8a7c0e4ba419e --profile default --cells ref,stress --steps 24 --repeat 1`, from this worktree with only the main R5 run's results and TREND committed on top of `ac1358675531409db6b34b2889a8a7c0e4ba419e`, and `GIT_NO_REPLACE_OBJECTS=1`.
- TS control `5ccbbc7cc1693f03f2c2b8980ee80a8a6ae0c5ef` (0.1.812). Rust candidate `ac1358675531409db6b34b2889a8a7c0e4ba419e`; digests in `meta.json`. The source archive digest matches the main R5 run (`8f77100286aa…`); the binary was rebuilt on this sandbox and its digest differs (`c758e345bd73…` here, `5ab8d919c141…` there), as in R4.
- Owner: Squawk job `beta5-r5-followup`, worker @1825.19 under @1825. Started 2026-12-21 05:48Z; benchmark 05:53Z to 06:20Z.
- Machine: one disposable Boat sandbox `bx_pr2ze25c`, `default` type (4 vCPU, 7.7 GiB), AMD EPYC family 26 model 2, BogoMIPS 7099.99. Calibration SHA-256 2019/2021/2016 MiB/s. This is a different class from the main R5 run (family 26 model 68, BogoMIPS 8583.87) and from both R4 runs, so none of them compare. The script deleted the sandbox after the fetch.

## What happened

- `ref@ts` and `ref@rust` exited 0 in 6.1 min each with no gate errors. One repetition each: no speed or score claim.
- `stress@rust-ac1358675531` exited 1 after 14.3 min (steal 0.1%) with six gate errors, `wrong or late broad 23` in wt0 to wt5. **All six are late, not wrong.** In every worktree `status --wait` on the step-23 500-file broad edit timed out at 300 s (code 3, outcome `timeout`) at revision 19:

  | Worktree | current pass | pending | stale pass | fail |
  |---|---:|---:|---:|---:|
  | wt0 | 404 | 96 | 0 | 0 |
  | wt1 | 404 | 96 | 0 | 0 |
  | wt2 | 204 | 296 | 0 | 0 |
  | wt3 | 404 | 0 | 96 | 0 |
  | wt4 | 404 | 96 | 0 | 0 |
  | wt5 | 204 | 296 | 0 | 0 |

- Every break and fix step (4 pairs in each of six worktrees, 48 steps) settled with the right verdict and a delivered push, in 2 to 13 s. No hook exited non-zero or took over 2000 ms. No `lost daemon` error. Store, code and lint integrity ok.
- The supervisor stopped the schedule: `stress@ts-5ccbbc7cc169` did not run. `scorecard.md` reports `Correctness: FAILED`.
- The same failure class appeared in the R4 follow-up on `6f326fb8652b` (three of six broad edits late there, on another machine class).

## Ref, one repetition each

| Metric | TS | Rust |
|---|---:|---:|
| score | 85 | 92.5 |
| PreToolUse p95 | 93 ms | 105 ms |
| PostToolBatch p95 | 112 ms | 327 ms |
| status p95 | 169 ms | 48 ms |
| broad verdict | 46 s | 38 s |
| idle PSS | 371 MiB | 199 MiB |
| wrong verdicts | 0 | 0 |

## Limits

- n=1 per cell. No TS stress leg ran, so there is no stress comparison.
- The harness copies daemon logs only for TS legs (`paired-cell.mjs`), so the Rust stress diagnostics are `cell.json`, `samples.json` and the six `session-wt*.jsonl` files.
