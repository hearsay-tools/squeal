PASS f24e282868cae34db175768f9eb1f9381f0e748f

Independent review of faster session registration and its message. Zero proven
blockers. Scope: provenance, delivery and normal-use correctness in the review
brief, with a focused 2-CPU, 2,000-file timing probe. Timing remains pending.

| Commit | Verdict | Change |
| --- | --- | --- |
| `7c7a218530c65b1a62c56d36a818472fd58ad89e` | PASS | Reuse the registration read's decoded results. |
| `f24e282868cae34db175768f9eb1f9381f0e748f` | PASS | Compare with disk once, after projecting the start message. |
| `09bb8c145f7f954e8593ac466cc33fc90ffa0c92` | Pending | Keep decoded results after accepting a start message. |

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
  was run. Exact-head full-suite CI for the third candidate remains pending.

Nonblocking verification notes:

- `pnpm run lint`: two errors in the pre-existing temporary benchmark script
  `bench/speed-start/start.mjs` (format and import order), plus seven warnings.
- The original candidate's CLI peer-start fixture waits for Git call three;
  the optimized start finishes after call two. Its assertion fails after a
  correct registration message. The rebased second patch updates that fixture;
  its new result is pending here.
- An initial timing probe warmed stable results, then required native results
  to be current without running them. Native reported all 2,000 files stale,
  with no pending work. This is not a successful timing measurement. The
  continued probe explicitly warms native before measuring candidate and base.

What fits: the registration retains the revision it actually read. An edit or
result arriving during projection cannot turn recorded evidence into a current
claim. Consumer-specific delivery state is read again; registration reuse does
not acknowledge a later unseen transition. Accepted startup evidence is not
repeated at the next tool call. Neither patch changes eligibility or hook limits.

Next: finish timing, exercise the third commit against forced full reads after
each relevant write, and append its verdict here. No product repair is requested.
