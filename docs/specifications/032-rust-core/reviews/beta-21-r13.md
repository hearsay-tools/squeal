PASS efe0ef9e9f931aea773595fa135e78a316e46a0b

Zero blockers or required fixes. Reviewed only `0b02d456815d9c3ac5c01fc3c0cdaab34c9d86c1..efe0ef9e9f931aea773595fa135e78a316e46a0b`: seven files, +59/-9. The parent has a PASS. `git --no-replace-objects rev-parse HEAD HEAD^` returned these candidate and parent commits. Tests ran on the clean, detached candidate; no product files were edited.

## Findings

None. The three changed boundaries retain their correctness fences:

- **Epoch retention:** `warm()` only tests whether decoded rows or a seed exist. It does not sample freshness or grant reuse. Commit successors, external `data_version` changes, rollback/error invalidation, schema checks and snapshot pinning still retire or reject epochs exactly as before. An old reader can populate only its detached epoch. Keeping the current epoch longer does not bypass any of these checks.
- **Locks and queue:** `warm()` takes the observer mutex under the queue mutex, but no observer-locked path takes the queue mutex. `sample` performs its short SQLite read under that mutex; decoding runs outside it. `committed` and `invalidate` release it before queue accounting. The observer has zero busy timeout and no job callback. Queue predicates still test entries and close under the queue lock; enqueue clears idle and notifies. The elapsed deadline is rechecked after waiting, including when a read became warm during the first wait. Jobs and shrink run outside the queue lock. No spin, missed close or lost wake path was found.
- **SQLite ownership:** writer connections belong to their dedicated writer threads; snapshot connections belong to the invoking read. The persistent observer connection is always behind its mutex. No changed connection is used concurrently. The thread-local bound connection pointer is an identity check, and progress/authorizer callbacks execute on the using thread. `SQLITE_OPEN_NO_MUTEX` removes no application ownership fence.
- **Waiter handoff:** allowing a larger forward turn gap only broadens when an already displaced waiter publishes a notice. The contender still needs the notice for its own owner, engine, generation and turn, then rereads that exact stamp before fresh admission. The notice cannot transfer a continuation or an answer. Exclusive acquisition of the same, still-current marker precedes notice consumption, which is one-use. Same-turn contenders and replacement generations gain no grant; two waiters cannot hold the marker together.

The new retention test proves reuse beyond the old one-second limit, including row identity. It does not measure large-store speed or prove the thirty-second upper bound by sleeping; the queue deadline supplies that bound. Existing invalidation and handoff tests cover the adjacent failure modes.

## Verification

From `rust/`, pinned Rust 1.100.1, four build jobs maximum, no parallel test copies:

```sh
export PATH="$HOME/.nvm/versions/node/v26.13.0/bin:$PATH"
export SQUEAL_NODE="$HOME/.nvm/versions/node/v26.13.0/bin/node"
export SQUEAL_PEER_NODE="$HOME/.nvm/versions/node/v22.19.0/bin/node"
nice ~/.cargo/bin/cargo test --locked -j 4 -p squeal-daemon --features dev-harness --lib -- \
  --include-ignored --test-threads=4 test_news::parity::
```

Exit 0: `20 passed; 0 failed; 0 ignored; 656 filtered out`, 7.00s. Includes the new kept-read test, arbitrary/external/rollback lineage, stale readers, schema changes, guarded writes and settlement successors. Clean build: 1m 52s.

```sh
nice ~/.cargo/bin/cargo test --locked -j 4 -p squeal-daemon --features dev-harness --test store_and_engine -- \
  --test-threads=4 \
  writer::idle_truncates_and_shrinks_then_wakes_each_store \
  writer::ordering::concurrent_producers_fill_independent_queues_close_drains_and_rejects_late_submit \
  writer::rollback_returns_the_owned_job_without_publishing_partial_state \
  writer::panic_then_failed_commit_cannot_poison_peer_and_unknown_is_not_replayed
```

Exit 0: `4 passed; 0 failed; 0 ignored; 252 filtered out`, 1.08s.

```sh
nice ~/.cargo/bin/cargo test --locked -j 4 -p squeal-daemon --features dev-harness --test hook_protocol -- \
  --test-threads=4 \
  waiter_lock::handoff::only_a_matching_contender_can_take_a_notice_once \
  waiter_lock::handoff::intervening_winner_or_marker_removal_invalidates_the_notice
```

Exit 0: `2 passed; 0 failed; 0 ignored; 66 filtered out`, 0.02s.

```sh
nice ~/.cargo/bin/cargo test --locked -j 4 -p squeal-cli --test cli -- --test-threads=1 \
  a_prompt_during_the_restart_ends_the_old_waiter_and_the_next_stop_wakes \
  hooks_of_the_same_turn_beside_the_restart_do_not_end_the_waiter \
  a_replaced_consumer_ends_the_waiter_without_its_news
```

Exit 0: `3 passed; 0 failed; 0 ignored; 448 filtered out`, 12.65s. The prompt/restart regression exercises orderly shutdown and death, both with and without overlapping waiters, and checks eventual single delivery.

From the root:

```sh
~/.local/bin/squeal status --wait 60000 \
  rust/crates/squeal-cli/src/hook/provider/handoff.rs \
  rust/crates/squeal-daemon/src/writer/queue.rs \
  rust/crates/squeal-daemon/src/writer/transaction.rs \
  rust/crates/squeal-daemon/src/writer/database.rs \
  rust/crates/squeal-daemon/src/test_news/cache.rs \
  rust/crates/squeal-daemon/src/test_news/parity.rs
```

Exit 3: `Revision: 0`, `no daemon is running`, no listed test verdict. Focused Cargo tests provide the local evidence: **29 passed, zero failed**. `git --no-replace-objects diff --exit-code efe0ef9e9f931aea773595fa135e78a316e46a0b -- rust/crates` exited 0.

`gh run list --commit efe0ef9e9f931aea773595fa135e78a316e46a0b --limit 10 --json workflowName,status,conclusion,databaseId,headSha` showed CI `51370904110`, Rust `51370906371` and Rust parity `51370906226` in progress; Private material `51370906426` and Rust release bundles `51370906291` succeeded. Full-suite CI is not yet a verified pass in this report.

No full suite, TypeScript install/lint/typecheck/build, macOS runtime test, stress run or benchmark ran locally. The supplied private-store measurement was 46,000 checks, 1 of 36 tool hooks cut at 1.8s; no raw artifact or benchmark job was supplied, so that performance claim remains independently unverified. No new dependency, schema, wire shape or public command change. This commit contains only this report.
