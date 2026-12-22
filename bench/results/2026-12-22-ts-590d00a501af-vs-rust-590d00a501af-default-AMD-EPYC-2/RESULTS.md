# 032-435: candidate 9, three worktrees

**Passed, exit 0.** All three pairs finished. The separate [stress
failure](../2026-12-22-ts-590d00a501af-vs-rust-590d00a501af-default-AMD-EPYC/INCOMPLETE.md)
still blocks the candidate.

Worker @1825.191 for @1825, Squawk job `r9-wt`, one fresh four-vCPU Boat,
default profile. [Both inputs](meta.json) 0.2.0-beta.7, same clean stamped
HEAD. Before launch `git diff --exit-code` against the stamp was empty for
`bench/*.sh`, `bench/*.mjs` and `rust/shims/client/socket.mjs`. Verified
all 29 disk blobs including the shim staged as `clone-socket.mjs`.
[SHA-256 manifest](harness.sha256), paths from repository root. No changes
to the harness, deadlines, scoring or workload. No retries.

```sh
export GIT_NO_REPLACE_OBJECTS=1
bench/boat-run.sh --ref 590d00a501afe8b07e31dfb26066639193de36ab --rust 590d00a501afe8b07e31dfb26066639193de36ab --steps 24 --repeat 3 --cells wt-3
```

## Correctness

[Six leg exits 0](run.log). All 18 startups settled with 500 current
files at revision 0. All 18 sessions exited 0. Rechecked `checkSession`
on 432 steps: no errors, all 144 pushes matched, maximum hook 1,027 ms.
Each broad wait selected exactly `test/m0.test.ts` to `test/m499.test.ts`
for `src/core.ts` at revision 19 and returned 500 current passes. First pair
in root order, edit to verdict (seconds): TS 162.16/111.79/147.12, Rust
138.52/118.92/135.13. All 57 edit hashes per leg matched across backends
and R6 Rust. R9 key digests match by root and phase, not across candidates.

## Rust serial stops

[First samples](cells/wt-3@rust-590d00a501af-r1/samples.json) relative
to the last session Stop: the harness observed the 420 s boundary at
+420.011 s. Owner PID 47960 last appeared at +420.720 s and was absent
at +420.797 s. All three CLI stops reported stopped. The same outcome
held in both later repetitions. `statsBusy` counts startup Stats replies,
not CLI refusals. TS has no such poll.

| Leg | statsBusy wt0/1/2 | CLI exits | CLI ms wt0/1/2 | Owner absent by | Closed | Impact exit / files |
|---|---|---|---|---:|---|---|
| [r1](cells/wt-3@rust-590d00a501af-r1/cell.json) | 0/0/0 | 0/0/0 | 152.52/111.56/104.93 | +420.797 s | yes | 0 / 500 |
| [r2](cells/wt-3@rust-590d00a501af-r2/cell.json) | 0/0/0 | 0/0/0 | 111.37/99.54/114.34 | +420.632 s | yes | 0 / 500 |
| [r3](cells/wt-3@rust-590d00a501af-r3/cell.json) | 0/0/0 | 0/0/0 | 86.10/96.70/108.52 | +420.576 s | yes | 0 / 500 |

Zero owner, cleanup, writer, ambiguous or maintenance failures. TS also
had nine stop exits 0 and three closed impact checks covering 500. No
stop killed. All final samples empty. Store and code integrity OK, zero
foreign key violations, lint OK in Rust and disabled in TS. Closed proofs
per root: 500 current, 3,500 passes, none inherited, 500 manifests and
2,980 parts. Each source and code count was 501.

R3 `529546820a` saw 0/1 Busy/0 in 359/74/265 ms, the clone still present
52 seconds later and no closed proof. R6 `20dc2fd4fe` had nine Rust stop
exits 0 and all three closed proofs. Neither R7 nor R8 reached this cell.
No evidence here that a stop coincided with background expiry or exercised
474's bounded admission wait.

## Timing

[Matched means](scorecard.md), TS to Rust: score 71 to 91, status p95
260 to 81 ms, broad verdict 154 to 125 s (overlap). Hooks got slower:
PreToolUse p95 147 to 295 ms (overlap), PostToolBatch p95 224 to 627 ms.
Both exceeded the 80 ms target. No 15-point score drop.

| Pair | Steal TS / Rust | Cold checkpoint s TS / Rust |
|---|---|---|
| r1 | 1.49% / 1.01% | 57.28 / 57.59 |
| r2 | 4.13% / 1.00% | 67.27 / 52.62 |
| r3 | 0.05% / 0.03% | 42.57 / 41.11 |

No plain Vitest measurement for this multi-root cell. Separate machines
and builds for the three schedules. Compare only within this schedule.
