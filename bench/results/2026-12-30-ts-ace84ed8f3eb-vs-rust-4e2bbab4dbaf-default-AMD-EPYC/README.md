# 032-1176 paired hook benchmark

Command: `bench/boat-run.sh --ref squeal--v0.1.812 --rust 4e2bbab4db --cells @hooks --steps 12 --repeat 1`.
Stable is `ace84ed8f3eb094a23aca0bf28fb20aa36366dfe`. Rust is
`4e2bbab4dbaf40e609f8ffaf949f162fb31ed853`. They share one AMD EPYC boat
sandbox. One repetition cannot separate a version change from timing noise.

This input includes the delivery and quiet-cache repair before review.
It excludes the later session-writer guard `11d09a3782` and silent-boundary
closure repair `9c5f9c1941`. Their focused checks and live cost run are separate.
This comparison cannot verify those later paths.

Overall **FAILED**, exit 1. In `ref` and `wt-3`, both versions have zero
correctness gate failures, no missed failure or recovery, no wrong verdict,
no wrong session, and no hook timeout. Stable/Rust scores: ref 76/91,
wt-3 66/81. PreToolUse p95: ref 172/121 ms, wt-3 188/191 ms.
PostToolBatch p95: ref 260/160 ms, wt-3 287/406 ms. The latter is 41% higher
in Rust in this single measurement; it is not a noise-separated regression
claim. All metrics and machine calibration are in `scorecard.md`, `scores.json`
and the per-cell raw data.

Both stress legs failed their initial 500-file checkpoint at revision 0,
before the scripted sessions. Both waited 600 seconds and returned exit 3,
with no verdict. Stable still reported 100 files running; Rust said not every
file had a result at present inputs. Neither leg reached the six-worktree
sessions, so no stress notification or timing parity is established. This is
a shared checkpoint deadline symptom, not proof of the same cause. All
available closed-store integrity and foreign-key checks passed on both sides.
The failed correctness result stays failed.

Failed stores are task snapshots, not large SQLite blobs in git:

- [Stable stress stores](/p/squeal/tasks/5c782e83-69c3-4d03-9cbb-059cddd00ce9/files?artifact=39ce6a7a-2a26-406c-8423-de4d5962777c), SHA-256 `6607501a2f328275dace641761b228dd15f2e958b5131a600e9467994d8a0660`.
- [Rust stress stores](/p/squeal/tasks/5c782e83-69c3-4d03-9cbb-059cddd00ce9/files?artifact=c1c3aeae-fe83-4433-90e4-c193b9c30a4b), SHA-256 `6313a3f5cc20cff8e0b8c9ace5e08eec358d4950556a2d383795c5e73463361d`.
