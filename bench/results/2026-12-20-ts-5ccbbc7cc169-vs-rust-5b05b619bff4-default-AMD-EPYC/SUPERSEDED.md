# Superseded after the first pair (not a correctness failure)

Beta.5 R3 verification run: TS `5ccbbc7cc1693f03f2c2b8980ee80a8a6ae0c5ef` against Rust
candidate `5b05b619bff4a090babb752dffd74149baa8de28`, using `bench/boat-run.sh --ref <TS> --rust <candidate>
--profile default --cells @hooks --steps 24 --repeat 3`. It ran on one Boat sandbox
(`default` type, AMD EPYC family 26 model 68, BogoMIPS 8583.82, the Ryzen 9 9950X class), job
`beta5-r3-bench` owned by Squawk worker @1825.5, started 2026-12-20 22:13Z.

On 2026-12-20 a reviewer found an R3 blocker for manual group readers. The coordinator
stopped this run as superseded: R4 changes the code and needs a fresh run. A watcher on
the sandbox sent SIGTERM to the `boat-remote.sh` supervisor when `run.log` showed the
second ref pair starting (22:41:20Z). That log line comes only after the first pair is
saved and both of its legs exited 0. The supervisor recorded `FINISHED` 143 and `PARTIAL`.
No cell directory of the second pair was created. The sandbox was deleted after the fetch.

## What the first pair shows

- `scorecard.md` and `scores.json`: the unchanged harness over the full schedule. Its
  `Correctness: FAILED` comes only from the 16 legs that never ran (r2, r3, wt-3, stress:
  "missing leg"). The two run legs have no gate errors and match (clone, keys, edits, final).
- `scorecard-pair1.md`: the same harness with the schedule cut to the first pair:
  **Correctness: PASS**.
- Both legs: breaks at steps 3, 8, 13 and 18 fail, the fixes at 4, 9, 14 and 19 pass, and
  every benign edit passes. Step 23, the `src/core.ts` broad edit, returns code 0 with
  500 of 500 test files current and passing at revision 19, and 0 unmatched. These are the
  ten steps that failed at `121af592d029` and in the pre-change control.
- Single-repetition numbers (`ref`, r1): Rust scored 92.5 and TS 58.5. Broad verdict: Rust
  55.1 s, TS 122.6 s. PreToolUse p95: Rust 172 ms, TS 303 ms. PostToolBatch p95: Rust 393 ms,
  TS 407 ms. Status p95: Rust 66 ms, TS 445 ms.

## Limits

- One repetition of `ref` only. `wt-3` and `stress` did not run. No matched-repetition
  comparison exists, so this run supports no speed or score claim.
- The TS leg ran with 18.9% CPU steal (10.3 min) and the Rust leg with 6.5% (7.4 min).
  This is a noisy neighbour on a shared host, and it biases the TS timings upward.
- Rust hooks are still outside healthy limits: PreToolUse p95 172 ms and PostToolBatch p95
  393 ms, against a limit of 80 ms.
- The watcher's own log stayed on the sandbox and was deleted with it; `run.log` holds the
  boundary.
