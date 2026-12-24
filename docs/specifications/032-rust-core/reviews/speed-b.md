PASS 79ad514f901a6fd97630d1e2091fa03699213a11

Review of B, `d4c7d4555f61df21b66c654db91b7cff1b4f5cbb..79ad514f901a6fd97630d1e2091fa03699213a11`, on A and beta.53. Zero blockers. A has a separate reviewer. This checks integration with the later base, bounded by the earlier passes in `row-577.md` and `row-584.md`; it does not repeat those reviews or judge performance.

## Verification

An isolated sandbox checked out the exact candidate with `GIT_NO_REPLACE_OBJECTS=1`. `pnpm install --frozen-lockfile`, `pnpm run lint`, `pnpm run typecheck`, `pnpm run build`, `cargo fmt --all --check`, and `cargo clippy --locked -p squeal-daemon --features dev-harness --all-targets -j 2 -- -D warnings` passed. Lint reported three existing warnings and two informational diagnostics. The tracked tree stayed clean.

On Node 26.13.0 and 22.19.0, with the other executable supplied as `SQUEAL_PEER_NODE`, these exact-candidate commands passed:

```sh
cargo test --locked -p squeal-daemon --features dev-harness --lib test_news::parity::kept -j 2 -- --test-threads=1
cargo test --locked -p squeal-daemon --features dev-harness --lib live::reread::tool -j 2 -- --include-ignored --test-threads=1
cargo test --locked -p squeal-daemon --features dev-harness --lib live::told -j 2 -- --include-ignored --test-threads=1
```

Results per Node: 7, 5 and 7 passed; none failed or ignored. These exercise contact-only reuse, changed engine evidence, other writes, another consumer, concurrent writer snapshots, two worktrees, a moved own key, two projects, and news arriving beside a silent hook, including delivery at Stop.

Supplemental sandbox-only probes appended two tests without changing production code. On each Node both passed: a rejected fix followed by the same failure remains news independently for two sessions while a linked worktree publishes; a deliberately over-budget comparison pays no fix debt, and subsequent hooks offer the fix exactly once before the next failure. The timeout probe initially demanded the fix on the immediately following hook; that assertion was too strict. It was changed to check recovery and once-only delivery across five hooks, allowing the existing bounded comparison/refusal path.

With those test additions present, existing `live::reread::lost` (5), `live::reread::a_comparison_that_ends_late` (1), `live::settling::a_second_worktree_gets_its_own_news_only` (1), and `test_news::parity::images` (1) also passed on each Node. These are supplemental probe-tree results, not additional pristine-candidate results. The attempted `consumers::expiry` filter selected zero tests and supplies no evidence. Probe edits were removed afterward.

Squeal on the review branch listed zero test files; it supplies no Rust validation here. Exact-candidate CI is unavailable for this unpushed stack. No full suite, benchmark, or new base red proof was run. Speed measurement belongs to the coordinator's Cezar check.

## What fits

- The carried projection is data, not a retained delivery authority. Reuse requires the same consumer pin, mode and full engine Evidence, then a new `rows::prior` digest. The read receives the new epoch guard and current view. Consumer views and marks therefore cannot silently reuse an earlier delivery decision.
- Production `Effect::Settlement` writers remain limited to contact and consumer settlement. Result, edit, ledger, cleanup and turn changes invalidate the carried read. A peer publication and a second consumer do not inherit another reader's proof. Writer shrink invalidates the fence; a restarted writer has no image.
- B's silent shortcut requires fresh mode, no vote and a successful comparison reporting published movement. It sets a bit only on that read's guard, so the settlement writer refuses every mark. Timeout, WouldBlock, nonfresh reads and messages with a vote keep their refusal path. The next hook gets a new guard and still owes arriving news.
- Named-message proof and whole-worktree/count proof remain separate. B does not relax the earlier row-584 checks for counts or the row-576 rule for a failure after an untold fix. It adds no claim that A's first part proves the whole listing, or that a resting or intentionally omitted file passed.
- The original hook deadline is retained; the shortcut adds no new timeout. Installation, switching, rollback, store format and public commands are unchanged by this range. Their implementation was compared, not exercised through a new install cycle.

## Notes and next input

A silent hook overtaken by a publication can leave its news to the next hook or Stop; it must not record that news as told. A timeout can require another bounded comparison before a fix is offerable. The recovery probe observed this without lost debt. This is a note, not a blocking failure.

C must keep that per-read refusal boundary while admitting only individually proven partial-listing fixes. No change requested in B.
