# Incomplete: the Rust stress leg failed on late verdicts

Beta.5 R4 follow-up, the coordinator's decision after the first R4 run
(`../2026-12-21-ts-5ccbbc7cc169-vs-rust-6f326fb8652b-default-AMD-EPYC/INCOMPLETE.md`) stopped on
the TS control's first stress leg. Same harness, unmodified. `--cells ref,stress` puts `stress`
second, so `schedule()` runs ref TS, ref Rust, stress Rust, stress TS. The point was to run Rust
stress before TS.

## Inputs

- Command: `bench/boat-run.sh --ref 5ccbbc7cc1693f03f2c2b8980ee80a8a6ae0c5ef --rust 6f326fb8652b40d28c030305910078032ebabfff --profile default --cells ref,stress --steps 24 --repeat 1`, from this worktree with only the first R4 run's results committed on top of `6f326fb8652b40d28c030305910078032ebabfff`, and `GIT_NO_REPLACE_OBJECTS=1`.
- TS control `5ccbbc7cc1693f03f2c2b8980ee80a8a6ae0c5ef` (0.1.812). Rust candidate `6f326fb8652b40d28c030305910078032ebabfff`; digests in `meta.json`.
- Owner: Squawk job `beta5-r4-followup`, worker @1825.9 under @1825. Started 2026-12-21 01:41Z; benchmark 01:45Z to 02:09Z.
- Machine: one disposable Boat sandbox `bx_x74uszwt`, `default` type, AMD EPYC family 26 model 68, BogoMIPS 8583.86 (the Ryzen 9 9950X class). Calibration SHA-256 2584/2617/2622 MiB/s. This is a different class from the first R4 run (family 25 model 17, BogoMIPS 6499.99), so the two runs do not compare. The script deleted the sandbox after the fetch.

## What happened

- `ref@ts` and `ref@rust` exited 0 with no gate errors. One repetition each: no speed or score claim.
- `stress@rust-6f326fb8652b` exited 1 after 12.4 min (steal 0.0%) with five gate errors:
  - **wt1, wt2, wt5, `wrong or late broad 23`: late, not wrong.** `status --wait` timed out at 300 s (code 3, outcome `timeout`) at revision 19 with 404, 204 and 204 of 500 test files current and the rest pending; 0 stale, 0 unknown, 0 unmatched. wt0, wt3 and wt4 settled pass with 500 of 500 current at revision 19 in 269, 283 and 271 s.
  - **wt4, `missed fix 19` and `missing recovery delivery 19`: late, not wrong.** The step-18 break settled fail at revision 15 (150 tests). Its PASS -> FAIL notice was delivered by the fourth PostToolBatch after the fix edit, naming revision 16 as pending. About 60 s of PostToolBatch polls after that delivered nothing. The fix verdict settled pass at revision 16 after 65.0 s (`pushOk: false`), after the notice window had closed.
- Every other break and fix step in all six worktrees was correct. No `lost daemon` error. Store, code and lint integrity ok.
- The supervisor stopped the schedule: `stress@ts-5ccbbc7cc169` did not run. `scorecard.md` reports `Correctness: FAILED`.

## Limits

- n=1 per cell. No comparison with TS stress exists from this run.
- The harness copies daemon logs only for TS legs (`paired-cell.mjs`, `o.backend === "ts"`), so the Rust stress diagnostics are `cell.json`, `samples.json` and the six `session-wt*.jsonl` files.
