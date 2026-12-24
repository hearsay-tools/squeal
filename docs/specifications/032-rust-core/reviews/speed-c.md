PASS c34e32a3fa85911d44af9295db4963d1cd3d8c10

Review of C, `79ad514f901a6fd97630d1e2091fa03699213a11..c34e32a3fa85911d44af9295db4963d1cd3d8c10`, stacked on B, A and beta.53. Zero blockers. A is reviewed separately; B's verdict is in `speed-b.md`. This review is bounded by the earlier row-584(a) pass, and checks its combination with the newer base rather than reopening the settled earlier review.

## Verification

An isolated sandbox checked out the exact candidate with `GIT_NO_REPLACE_OBJECTS=1`. `pnpm install --frozen-lockfile`, `pnpm run lint`, `pnpm run typecheck`, `pnpm run build`, `cargo fmt --all --check`, and `cargo clippy --locked -p squeal-daemon -p squeal-engine --features squeal-daemon/dev-harness --all-targets -j 2 -- -D warnings` passed. Lint reported the same three existing warnings and two informational diagnostics as B. The tracked tree stayed clean.

On Node 26.13.0 and 22.19.0, with the other executable supplied as `SQUEAL_PEER_NODE`, these focused exact-candidate commands passed:

```sh
# One invocation for each filter below:
cargo test --locked -p squeal-daemon --features dev-harness --lib <filter> -j 2 -- --include-ignored --test-threads=1
# Filters: live::first_part, live::told, live::counts, live::reread::lost
cargo test --locked -p squeal-engine --test assembly first_part -j 2 -- --include-ignored --test-threads=1 --skip a_native_runner_is_not_asked --skip a_runner_that_comes_back
```

Results per Node: daemon 6 + 7 + 2 + 5 passed; engine 19 passed. None failed or remained ignored in those selections. The engine selection includes two loopback remote first-part routing checks. The two explicitly skipped fixtures concern a native Python runner and repairing a missing mixed runner; they are unverified here, not failures. No real remote pool or lease was used.

The checks cover a fix before the rest is listed; an edit after the read that withdraws the old fix and eventually reports the next failure; a sibling failure beside a named fix; the same path in two projects; counts whose peer-worktree proof moves; rejected, late and missing votes; edits during a first-part run; branch switches, deletion, runner loss, owed work, and resting tests. The committed Vitest exclusion test proves that an intentionally omitted file does not prevent partial standing.

A supplemental sandbox-only probe added a node:test exclusion to the wide first-part fixture and exercised two sessions. Each received the individually proven fix while the rest stayed unlisted; a rejected vote reoffered it, acceptance paid it once, and three later hooks per session did not duplicate it. The message named neither the already-told failing sibling nor the excluded file, and contained no whole-worktree failure count, current-file count or claim that all affected tests had run. Completing the listing retained no runnable key for the excluded file. This passed on both Nodes with a fresh hook and a 1,800 ms request bound on every attempt. These are supplemental probe-tree results; production code was unchanged and probe edits were removed afterward.

The first supplemental harness used the fixture's generic eight-second call and stopped at an Unavailable response before delivery. It was corrected to use the shipping tool-hook budget and fresh requests, matching `Repo::try_hook`; both supported Node environments then passed. This is not a claim that the initial harness passed.

Squeal on the review branch listed zero test files and remained remote-dormant; it supplies no Rust validation. The documentation-path wait returned unknown because the revision was not listed. Exact-candidate CI is unavailable for this unpushed stack. No full suite, benchmark or new base red proof was run. The coordinator owns the Cezar speed check.

## What fits

- C's product patch matches the earlier passed row-584(a) patch; the newer base also accepts explained omissions through `omitted.is_some()`. The extra C commits repair timing-dependent test seams and add the omission regression test. The tests above check that combination with A and B.
- `part_stands` requires a fresh index, unchanged withdrawal evidence, no pending contradiction and no ended-but-unjudged flight. It remains separate from readiness. Ordinary status does not call the partial worktree current.
- A fix admitted from an unanswered read must match a current engine check outcome, its current key and revision, and the SQL outcome. A resting, queued or unknown file cannot supply that proof. A sibling's state cannot prove the named file; project/path identity remains explicit.
- `Draft::alone` limits the message to proven named entries. Whole-worktree headers and counts retain their whole proof and remain owed when that proof is missing. The two-worktree count tests pass on this stack, as do the named-fix/sibling-failure controls.
- C does not make B's silent refusal persistent or turn an unanswered read into fresh authority. The additional standing request leaves 300 ms for printing and settlement inside the existing deadline. Lost or rejected votes retain debt; a failure after an untold proven pass is reported again.
- No installation, switch, rollback, store-format or public-command code changes in C. Those surfaces were compared, not subjected to another install cycle.

## Notes and next input

A partial fix still explicitly says that the workspace is not confirmed and that new test files are not counted. The line for the saved result remains labelled as recorded/stale while the whole revision is unconfirmed. That is conservative wording, not an all-passing claim.

No change requested. Keep the named-file proof separate from whole-listing evidence in subsequent speed work. Neither this verdict nor B's substitutes for A's independent review or the coordinator's speed measurement.
