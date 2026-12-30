# 032-1176 initial paired hook benchmark

Superseded input: Rust `0426d0fc4fa236ba16036a5bd58b2c55f8b0f805` against
stable `ace84ed8f3eb094a23aca0bf28fb20aa36366dfe`. The later pair against
`4e2bbab4db` follows the final quiet-cache product paths. Do not substitute
this earlier tree for it.

Command: `bench/boat-run.sh --ref squeal--v0.1.812 --rust 0426d0fc4f --cells @hooks --steps 12 --repeat 1`.
The two legs share one AMD EPYC boat sandbox. One repetition cannot separate
version changes from timing noise. `meta.json` records exact artifacts and
machine calibration; each cell records its own calibration and steal.

Overall **FAILED**, process exit 1. The `ref` and `wt-3` cells have no
correctness gate failures on either side. Stable/Rust scores: ref 80.5/90.5,
wt-3 63/90.5. PreToolUse p95: ref 108/89 ms, wt-3 225/144 ms.
PostToolBatch p95: ref 150/167 ms, wt-3 290/493 ms. These are descriptive
single measurements, not a regression finding.

Stress uses six worktrees and full external CPU load. Stable completed its
sessions but lost a daemon during the idle boundary; several edit logs and
broad waits were late or mismatched. Rust failed during peer startup with
`missing or invalid clone Stats during settlement`, before sessions began.
The stress pair is unmatched and has no valid comparison score. Both sides
closed and passed available store integrity checks. No passing stress claim,
no assertion that the two failure mechanisms match, and no new repair is
inferred from this superseded input.

The full logs, samples, scripted session observations and scorecard are kept
here. Failed stores are preserved as compressed task snapshots rather than
committing large SQLite files:

- [Stable stress stores](/p/squeal/tasks/5c782e83-69c3-4d03-9cbb-059cddd00ce9/files?artifact=66afc89f-a8a5-4285-8069-5b7bc3e36870), SHA-256 `373a083802c34eaa3318692bca142856f5461fcc8a0fe781c92ee83b7eb85ea8`.
- [Rust stress stores](/p/squeal/tasks/5c782e83-69c3-4d03-9cbb-059cddd00ce9/files?artifact=f0414ffc-adfd-4d6e-8a52-87926f53336f), SHA-256 `5137d23c407d5168f9c443898aca598250b043fe85f1ddf65f8ce8f41a11811f`.
