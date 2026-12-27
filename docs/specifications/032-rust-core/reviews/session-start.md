PASS 09bb8c145f7f954e8593ac466cc33fc90ffa0c92

Independent review of faster session registration and its message. Zero proven
blockers. Scope: provenance, delivery and normal-use correctness in the review
brief, with a focused 2-CPU, 2,000-file timing probe. Timing remains pending.

| Commit | Verdict | Change |
| --- | --- | --- |
| `7c7a218530c65b1a62c56d36a818472fd58ad89e` | PASS | Reuse the registration read's decoded results. |
| `f24e282868cae34db175768f9eb1f9381f0e748f` | PASS | Compare with disk once, after projecting the start message. |
| `09bb8c145f7f954e8593ac466cc33fc90ffa0c92` | PASS | Keep decoded results after accepting a start message. |

The first two were checked on base `238a33921c`. Range comparison against their
rebased forms `e0b8988fbf` and `a829c07c1a` preserves the production patches.
The rebased second commit also adapts the CLI test's Git-call barrier.

Verification on the original first-two candidate:

- `pnpm install --frozen-lockfile`, `pnpm run build`, `pnpm run typecheck`,
  `cargo fmt --check`, and `cargo clippy --locked -j 4 --features
  squeal-daemon/dev-harness --all-targets -- -D warnings`: exit 0.
- `cargo test --locked -j 4 -p squeal-daemon --features dev-harness --lib
  reread:: -- --include-ignored --test-threads=1`: 53 passed on Node 26.13.0.
- The targeted `test_news::parity::opening::` filter: 2 passed on each of
  Node 26.13.0 and 22.19.0. Quiet-start and edit-before-comparison targeted
  checks also passed on Node 22.19.0.
- Independent test module: three checks passed on Node 26; the expanded four
  passed on Node 22. Both harnesses were exercised. Tests place a real failure
  or fix after lifecycle registration and between projection and the final
  comparison. They also edit or remove a test at the comparison seam and
  exercise two sessions receiving each later transition exactly once.
- Shipping binaries, base and candidate: simultaneous Claude Code and Codex
  starts, subsequent failure and fix, repeat starts, branch switch, test
  removal and stop/start completed without lost or duplicated transitions.
- Stable 0.1.812 to candidate handover: an undelivered failure remains visible;
  the initial unconfirmed workspace is marked recorded, later confirmation
  does not repeat that known failure, and both harnesses receive the later fix.
- Squeal declares zero test files for this worktree and does not cover Rust.
  The explicit targeted checks above supply that evidence. No full local suite
  was run. Exact-head CI for the third candidate is recorded below.

Nonblocking verification notes:

- `pnpm run lint`: two errors in the pre-existing temporary benchmark script
  `bench/speed-start/start.mjs` (format and import order), plus seven warnings.
- The original candidate's CLI peer-start fixture waits for Git call three;
  the optimized start finishes after call two. Its assertion fails after a
  correct registration message. The rebased second patch updates that fixture;
  its updated test passes on the third candidate.
- An initial timing probe warmed stable results, then required native results
  to be current without running them. Native reported all 2,000 files stale,
  with no pending work. This is not a successful timing measurement. The
  continued probe explicitly warms native before measuring candidate and base.

What fits: the registration retains the revision it actually read. An edit or
result arriving during projection cannot turn recorded evidence into a current
claim. Consumer-specific delivery state is read again; registration reuse does
not acknowledge a later unseen transition. Accepted startup evidence is not
repeated at the next tool call. Neither patch changes eligibility or hook limits.

Third-commit verification, exact source at `09bb8c145f`:

- `cargo fmt --check`, the clippy command above, debug and release CLI builds:
  exit 0 before adding independent test-only probes.
- `test_news::parity::opening::`: 3 passed; `test_news::parity::settlement::jobs::`:
  6 passed; corrected CLI `daemon::peer_start::`: 1 passed.
- `reread::started::`: 5 passed on Node 26 and 5 on Node 22. These compare kept
  results with a forced full read after new results, retries, branch switches
  and a peer worktree's result, and check reuse after an accepted start.
- Independent module: 6 passed on each Node version. Besides the original four
  race/delivery cases, it compares startup text byte-for-byte against a forced
  full read after a second session, accepted failure delivery, test removal and
  a config change excluding the previously failing test. Both harnesses pass;
  the next hook does not repeat an accepted start's known failure.
- The only production cleanup caller deletes the current consumer's saved
  header and lifecycle lines from `meta`. It cannot change results, keys,
  inventory or another consumer's view. Turn advancement still invalidates
  everything. Result, retry, branch, inventory and peer writes keep their
  existing effects. The change retains result images, not consumer authority.
- Exact-head Rust parity CI `52030604480`: success. Rust CI `52030601905`:
  both Linux jobs succeed; macOS stops at clippy because the pre-existing
  Linux-only test helper constant `TELL` is unused on macOS, at
  `rust/crates/squeal-engine/tests/assembly/memory.rs:5`. This is outside the
  three patches. macOS tests remain unverified; this is not all-green CI.

Focused preliminary timing used the official generator: 2,000 files, 12,000
cases, affinity restricted to two processors. Order was stable (13 calls),
original first-two (13 calls, then one after 125 seconds), original base
(13 calls). Every complete start text was retained. The initial eight base
calls (median 261 ms) and the after-rest call (272 ms) said `Recorded at
revision 0; workspace not confirmed.` and `2000 of 2000 test files matched
recorded inputs.` They are not comparable with the first-two calls, which said
`all 2000 test files are current (run on the files as they are now).` After
refreshing the Git index, all five calls on each side said current: base median
546 ms, maximum 555 ms; first-two median 357 ms, maximum 407 ms. All original
first-two calls were below the 1,800 ms hook budget. The resting result is
honestly marked, not a current-result speed claim.

The expanded matrix remains pending: 20 measured current-result starts per
version with coverage off and on, using matched rebased base `57765c695f`,
first-two `a829c07c1a`, all-three `09bb8c145f`, and stable 0.1.812. Alternating
five-call blocks reverse the version order, with untimed priming after each
restart. No product repair is requested by this correctness review.
