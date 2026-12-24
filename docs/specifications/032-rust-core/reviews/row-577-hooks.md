PASS eb9dc3a2b1cafe7a8b8f8bc9d1326f57d3160c4f

Prior blocker resolved

- The preceding trace commit had a proven ordering defect: `ordinary::news` called `trace::Path::log` before returning the reply. The repair in d029723acc moves logging to a best-effort worker with a bounded 64-line queue, so the hook does not wait for disk I/O. Its unit test confirms FIFO order for the retained lines and dropping beyond the bound.

Verification

- Candidate judged: PASS eb9dc3a2b1cafe7a8b8f8bc9d1326f57d3160c4f, with `GIT_NO_REPLACE_OBJECTS=1`.
- `pnpm install --frozen-lockfile`: PASS.
- `pnpm run lint`: exit 0; existing warnings/infos only.
- `pnpm run typecheck`: PASS.
- `pnpm run build`: PASS.
- `cargo test --locked -p squeal-daemon --features daemon-allocator,dev-harness --test hooks_and_settlement delivery::news::`: 6 passed, 0 failed.
- `... --test hooks_and_settlement recorded_stop:: -- --include-ignored` with Node 22.19.0/26.13.0: 16 passed, 0 failed.
- `... --lib test_news::parity::images::concerned::`: 4 passed, 0 failed in 23.19 s, including the new birth-boundary, high-water mark and partial-guard tests.
- `... --test daemon_service socket::hooks::`: 2 passed, 0 failed.
- Node 22.19.0 and 26.13.0 were installed from nodejs.org tarballs. The paired recorded-stop suite ran all 16 tests: 16 passed, 0 failed in 4.41 s. The earlier Vitest work-per-call slice also passed 1/1.
- Squeal status could not select Rust test files (remote dormant; no verdict), so Rust evidence is from the targeted cargo runs above.

Mutation evidence and repaired guards

Seven deliberate mutations were applied one at a time and restored after each on db39d9d2ec. The parity test caught three: replacing the non-pass predicate with pass, reversing the changed-key predicate, and making the told read use `changed_only=true`. Four escaped that one test. Running each against the full squeal-daemon library (526 active, 246 ignored) showed:

- Birth boundary `id>?4` -> `id>=?4`: 526 passed; no test catches it. This can repeat a pass born exactly at the told mark.
- `with_others` guard digest replaced with a constant: 526 passed; no test catches it. An unrelated store change can pass a stale guard and lose or delay news.
- Quiet owed-news guard disabled: 525 passed, 1 failed in `hook_read::quiet::tests::a_quiet_hook_leaves_nothing_unsaid`; covered.
- `told_up_to` accepted `high+1`: 526 passed; no test catches it. A mark beyond the birth high-water mark can suppress later births.

The daemon integration hook tests also ran (2 passed) and did not cover those three escaped guards. The repaired eb9 head adds one focused regression for each; the concerned-image module now runs 4/4 green. The escaped mutations were therefore closed as test gaps on the judged head.

What fits / limitations

- Source inspection and focused tests cover the silent-path categories, narrow concerned-file reads, guard recomputation, and Stop predecode invalidation. The six delivery-news tests and recorded-stop tests passed.
- A real old-versus-new process run was completed on the candidate package (`0.2.0-beta.67`, containing `eb9dc3a2b1cafe7a8b8f8bc9d1326f57d3160c4f`) against beta.56. The seeded driver used two independent ten-file worktrees and two sessions, and repeated 200 failure/fix rounds with a waited run, PostToolBatch hooks for sessions 1 and 2, daemon stop/start, and SessionStart resume. It produced 600 full hook replies per build. On Node 22.19.0, the full sequences were equal (600/600); each session had 200/200 equal hook sequences and equal told-line sets (200 unique lines each). The same run on Node 26.13.0 also produced 600/600 equal replies, 200/200 equal sequences and equal per-session sets. Revision/path-only normalization was not needed for these outputs; the captured full text compared byte-for-byte.
- A generated beta.54 store was created with 1,000 test files × 46 checks = 46,000 checks; beta.54 reported 47,000 passes and 1,000 files current. Two copies were made. Each copy received two registered sessions, a pending failure, and a pending fix, then the first PostToolBatch hook for both sessions was run with beta.56 and with the candidate. On both Node 22.19.0 and Node 26.13.0, the normalized base/head outputs were equal (one complete hook reply, 1,744 bytes, per side).
- These external drivers did not attempt every example event from the broader random-sequence brief (for example policy edits, commit hooks, or SessionEnd/Stop-slow/waiter variants); the focused Rust and recorded-stop tests cover the corresponding state transitions that were changed. No repository-wide full suite or benchmark, and no private store, was used. The four mutation checks intentionally ran the Rust daemon library test target as requested.

Coordinator's note, 2026-12-24: the build that goes out is `e4cba328686a76d173f093dd17e2e5c47c244e5f` (beta.67). It holds this change moved to beta.56 (`62bda0c2c4` to `e6c327541e`, `ca2dad2fc5`, `dba93f9d94`, `f4a465105b`, `818924f73d`); the run against beta.56 above used the package of `ef94f64ecb`, which has all of it but the last three. Those are the log line, the guard tests and the log written after the answer.
