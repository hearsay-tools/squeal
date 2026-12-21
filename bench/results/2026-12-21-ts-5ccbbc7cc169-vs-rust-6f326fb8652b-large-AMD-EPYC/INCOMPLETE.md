# Incomplete: the Rust stress leg failed on the second machine

Beta.5 R4 diagnostic, authorized by the coordinator after the default-machine runs
`../2026-12-21-ts-5ccbbc7cc169-vs-rust-6f326fb8652b-default-AMD-EPYC/` and `…-default-AMD-EPYC-2/`.
`large` is the second machine in `bench/README.md`: it separates a CPU shortage from a problem in
Squeal's design. The harness and schedule were unmodified: ref TS, ref Rust, stress Rust, stress TS.

## Inputs

- Command: `bench/boat-run.sh --ref 5ccbbc7cc1693f03f2c2b8980ee80a8a6ae0c5ef --rust 6f326fb8652b40d28c030305910078032ebabfff --type large --profile default --cells ref,stress --steps 24 --repeat 1`, with `GIT_NO_REPLACE_OBJECTS=1`. The worktree held `6f326fb8652b40d28c030305910078032ebabfff` plus the two earlier R4 results commits, and nothing outside `bench/results/` had changed.
- TS control `5ccbbc7cc1693f03f2c2b8980ee80a8a6ae0c5ef` (0.1.812). Rust candidate `6f326fb8652b40d28c030305910078032ebabfff`; digests in `meta.json`.
- Owner: Squawk job `beta5-r4-large`, worker @1825.9 under @1825. Started 2026-12-21 02:11Z; benchmark 02:19Z to 02:43Z.
- Machine: one disposable Boat sandbox `bx_ujzgdu5t`, `large` type (8 vCPU, 15.6 GiB), AMD EPYC family 25 model 160, BogoMIPS 5100.00. Calibration SHA-256 1373/1357/1372 MiB/s. The script deleted the sandbox after the fetch. A third CPU class across the three R4 runs, so no speed comparison across sandboxes.

## What happened

- `ref@ts` and `ref@rust` exited 0 with no gate errors. n=1: no speed or score claim.
- `stress@rust-6f326fb8652b` exited 1 after 12.1 min (steal 0.0%). Gate errors, by kind:
  - **Broad edit, step 23.** wt2's wait timed out at 300 s (code 3) at revision 19, with 423 of 500 test files current and 77 pending; 0 stale, 0 unknown. wt0, wt1, wt3, wt4 and wt5 settled pass, 500 of 500 current at revision 19, in 248, 231, 267, 215 and 300 s.
  - **Recovery notices.** Fixes wt1:9 and wt4:4 settled pass after 65.1 s and 64.3 s. No FAIL -> PASS notice was delivered in the harness's window (`pushOk: false`). The `-2` run had the same pattern at wt4:19.
  - **`hook failure, omission or timeout`, wt1, wt2, wt4, wt5.** The gate (`paired-sessions.mjs`, `checkHooks`) fails any hook over 2000 ms. The hooks over it were all PostToolBatch, all exit 0, none delivered: wt1 2018, 2021, 2024 ms; wt2 2037, 2029 ms; wt4 2025 ms; wt5 2001 ms. No hook exited non-zero.
  - **`no SessionStart binding`, wt5.** Its SessionStart hook exited 0 in 666 ms with no text. The other five returned the `SQUEAL · registered` text.
- No settled verdict was wrong. Store, code and lint integrity ok. No `lost daemon` error.
- The supervisor stopped the schedule: `stress@ts-5ccbbc7cc169` did not run. `scorecard.md` reports `Correctness: FAILED`.

## Limits

- n=1 per cell, and no TS stress leg, so this run has no comparison with TS under stress.
- The harness copies daemon logs only for TS legs (`paired-cell.mjs`), so the Rust stress evidence is `cell.json`, `samples.json` and the six `session-wt*.jsonl` files.
