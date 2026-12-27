PASS 96b9fce9f439660c746d62b4dcb59a930d3fa485

Zero proven beta blockers. Four nonblocking notes. Reviewed only
`8008a0139dcdeb822e633a39d253af4e7ccb440e..96b9fce9f439660c746d62b4dcb59a930d3fa485`.

## Findings

1. **Plausible: little handover margin after ten seconds.**
   `rust/crates/squeal-cli/src/hook/provider/handoff.rs:127` allows two
   seconds for owner lookup, after sleeps of 750 ms, while a competing
   Stop waits only one second. A contender arriving just after that sleep
   starts leaves about 250 ms for the old waiter's snapshot, Ping, settings,
   Stats and notice. A slow lookup could publish after the contender exits;
   both waiters then end and the failure waits for another boundary.
   No failing timing reproduction obtained. Add a deterministic late-cadence,
   delayed-lookup control before claiming this handover on slow machines.

2. **Proven, bounded residue after offline SessionEnd.**
   `rust/crates/squeal-cli/src/hook/provider.rs:376` requires Ping before
   ending the consumer. Stop the daemon, then close the session: SessionEnd
   leaves its consumer and this newly surviving waiter. The independent
   probe confirmed both. The waiter reads and pings until its original
   deadline, up to one hour, with a later interval of 750 ms. It starts
   nothing. The offline cleanup path is unchanged, but its process lifetime
   effect is new. A bounded follow-up is to use the existing guarded offline
   departure path from this provider.

3. **Proven in source: the residual native waiter lacks an orphan flag.**
   `rust/crates/squeal-ps/src/snapshot/flags_processes.rs:109` considers only
   Node processes running `dist/waiter.mjs`. If the session parent disappears,
   the surviving native waiter does not get `orphan-waiter`. This affects
   diagnosis, not validation. Extend the detector with native waiter identity.

4. **Proven in source: admission reloads the policy pin.**
   `rust/crates/squeal-cli/src/hook/provider/handoff.rs:142` joins with fresh
   settings and the daemon binds a new policy digest. Changing only
   `stop.waitMs` can refuse the old Poll and admit the same turn under the new
   policy. The original policy pin from the brief is not retained. No wrong
   result demonstrated; current input and policy guards still apply. Clarify
   this continuation contract and test that policy-only change explicitly.

The delivery review found no duplicate-vote path. An Answer cut in transit
has produced no client output or vote. Its unseen offer reserves news for
at most five seconds; admission remains Busy meanwhile. Trim survives in
the durable turn. Seen occurs at the original deadline. Framing errors and
late replies can map to Transport rather than Invalid; the same reasoning
covers them. No retry follows a received Answer or a failed vote.

The NULL guard keeps only previously keyed debt with a present NULL row.
Missing rows trim; witnessed K2 trims permanently; another file's failure
still wakes immediately. Permanently NULL debt expires without a wake.
Checked-out tokens have no parked state and cannot be replaced. Equal entry
clocks and windows rely on the held flock to exclude another live process.
Tool batch, prompt and ordinary Stop take no new continuation path.

## Verification

All candidate runs below used the exact SHA on a clean product tree,
`GIT_NO_REPLACE_OBJECTS=1`, `CARGO_INCREMENTAL=0`, normal target directories
and at most `-j 6`. No full suite or CI rerun was requested.

- HEAD matched; `pnpm install --frozen-lockfile` passed.
  `pnpm run lint` passed with three warnings and two informational messages.
  `pnpm run typecheck`, `pnpm run build`, `cargo fmt --check` and
  `git diff --check` passed. Build left the tree clean.
- `cargo clippy --locked -j 6 -p squeal-cli -p squeal-daemon --features
  squeal-daemon/dev-harness --all-targets -- -D warnings`: passed.
- `cargo test --locked -j 6 -p squeal-cli --test cli --
  daemon::restart::waiter::resumed:: --test-threads=1`: 8 passed.
- The narrower selector
  `daemon::restart::waiter::resumed::an_idle_waiter_wakes_once_after`
  passed five repetitions on each of Node 22.19.0 and 26.13.0: 30/30
  executions across orderly restart, killed daemon and single-root restart.
- `cargo test --locked -j 6 -p squeal-daemon --features dev-harness --lib --
  driver::idle::live::admission:: --test-threads=1`: 8 passed, 2 ignored
  on each Node order. The same command with selector
  `driver::idle::live::cuts:: --ignored`: 14 passed on each order.
  `SQUEAL_NODE` and `SQUEAL_PEER_NODE` named the two runtimes.
- `cargo test --locked -j 6 -p squeal-daemon --features dev-harness
  --test daemon_service -- invocation::join::a_refused_poll
  --test-threads=1`: 1 passed.
- Independent temporary CLI probes passed: offline SessionEnd followed by
  deleting the store caused no recreation and a quiet deadline exit;
  native update, native rollback, reinstall and shell rollback succeeded
  with the same stopped native waiter alive. The launcher was restored
  byte-for-byte and SQLite integrity was `ok`. Cutover used local fixture
  packages, not downloaded release assets.

Red controls used a temporary export of the base plus the candidate tests.
All three new restart tests failed with `left before the result`.
`a_returning_waiter_replaces_only_its_own_parked_token` failed with Busy.
Three new withdrawal tests failed because debt was trimmed:
`a_withdrawn_key_keeps_the_owed_file_and_its_result_still_wakes`,
`an_old_failure_wakes_neither_at_null_nor_at_the_next_key`, and
`a_file_that_never_gets_a_key_does_not_delay_another_files_failure`.
`a_wait_left_with_only_an_unkeyed_file_ends_at_its_deadline` also passes
without the fix; it is a deadline control. Other tests were not separately
red-tested. Initial daemon selectors matched zero tests and were corrected;
those empty runs are not coverage. The first CLI command named a nonexistent
`daemon` target and ran no tests.

Squeal reported no closure for the two named Rust product paths, exit 3.
Its worktree status had 279/2913 files not current, including running,
queued and unknown files. Direct Rust checks supplied this review's evidence.

Exact-SHA CI was read, never rerun:

- CI 51233086189: Node 24 and Node 26 jobs passed; Node 22 shards pending.
- Rust 51233086406: Linux x64 failed only
  `status_wait::boundary::a_publication_crossing_the_last_pass_is_never_a_stale_verdict`
  at `tests/status_wait/relay.rs:237`, first refresh connection reset;
  425 passed, 1 failed, 3 ignored. Those files are unchanged in this range.
  ARM64 and macOS pending. This review does not waive that red run.
- Parity 51233086254: both native hook-process jobs, dev-first clone daemon
  and kit passed; CLI/engine and floor-first clone daemon pending.
- Packages 51233086259: all four passed, including both Linux packages.

## Not checked

No full suite, intentional host load, macOS timing reproduction, installed
release package, real interactive host, remote guest, or downloaded-asset
rollback. No deterministic slow-owner handover or transport-cut injection.
Policy reload, native orphan visibility and a stable daemon serving beside
the retained native waiter were read in source only.
Paired performance measurements were not run; current process step 6d
replaces that gate for betas. This PASS is a review verdict, not a release
or CI approval.
