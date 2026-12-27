PASS 1b19fdf0e9412ee2bce322924d6e61df0472dbba

## N1 repair re-review

0 blockers, 0 remaining notes in this delta. **N1 resolved.** Reviewed only
`1b696ccd6a25a481c6d40e02c651c8e22eca1b23..1b19fdf0e9412ee2bce322924d6e61df0472dbba`.
The earlier review below remains evidence for the passed base, not fresh test
results for this SHA.

`GIT_NO_REPLACE_OBJECTS=1` inspection confirmed HEAD and origin's candidate are the
requested SHA. It has exactly one parent, the previously reviewed candidate.
`git diff --stat` reports only `remote/discover.rs`, +47/-1: bounds-checked
`Walks::answer`, its production call site, and the regression test. Nothing else
moved. Review and verification used this isolated worktree; live checkouts,
the installed Squeal and beta.22's worktree were untouched.

### Why the repair closes N1

`answer` checks and writes the slot while holding the same progress mutex used by
both extractions. A write before extraction belongs to the extracted walks; a write
after extraction sees an empty vector and returns `Interrupted`. The guard is
released normally, with no mutex poisoning. The existing worker error path stops
assigning new calls and returns the error through the joined workers instead of
unwinding the routed host.

The end-of-scan `mem::take` also uses this mutex, after the closure workers join.
If the engine extracts first, the old call may take an empty default at its end,
but `interrupt_scan` has already removed that Discovery from the active scan. Its
receiver is discarded and its answer cannot be published; empty projects would
also fail `Discovered::accept`. If completion extracts first, its result belongs
to the old discarded receiver and the replacement scan conservatively rediscovers.

All accesses to `known` are mutex-protected Option operations (`is_some`, `as_mut`,
`take_if`, or assignment). Extraction leaves None, so later old-call accesses do
not index missing data, resurrect an extracted cache, or affect the new scan's
separate progress object. No additional retirement flag is needed to prevent the
reported panic or stale publication.

### Focused verification at the new SHA

Dependencies: `pnpm install --frozen-lockfile --ignore-scripts`, exit 0. Node 26.13.0
was supplied as `SQUEAL_NODE`. Cargo used `nice -n 19`, `--locked`, `-j 4` and
`--test-threads=4` throughout.

| Command/filter | Actual result |
| --- | --- |
| `cargo test -p squeal-engine --lib an_answer_after_the_walks_were_taken_is_an_interruption -- --nocapture --test-threads=4` | 1 passed |
| Negative control: replace the helper's checked slot access with the former unchecked `self.closures[n] = Some(walk)`; run the same new test | Exit 101; 1 failed with `index out of bounds: the len is 0 but the index is 1` |
| Restore exact candidate; `git diff --exit-code` | Exit 0 |
| `cargo test -p squeal-engine --test assembly remote::routing::regrow:: -- --include-ignored --test-threads=4` | 8 passed |
| Same command, filter `remote::routing::discovery::` | 5 passed |
| Final `git diff --exit-code` before report | Exit 0 |

**14 focused tests passed on the clean candidate.** The one expected failure is
only the temporary negative control, which was restored before integration tests.
The new test correctly discriminates the repair from unchecked behavior; it
models the serialized late-write state without relying on scheduling or load.

Exact-SHA CI observed: Private material success (51395673176); Rust (51395673307),
Rust parity (51395673189) and Rust release bundles (51395673073) in progress.
No full suite, benchmark, installed-Squeal affected checks, lint/typecheck/build
repeat or end-to-end forced extraction interleaving was run for this one-file
Rust repair. The broader earlier evidence below is tied to its named base SHA.
The negative control and this worktree's temporary build/dependency directories
were removed. The delivery commit contains only this report.

## Original review, retained as history

PASS 1b696ccd6a25a481c6d40e02c651c8e22eca1b23

0 blockers. 1 proven, nonblocking note. Reviewed only
`46d8bfd36108f9741d4b03d1c78d72132b6fc447..1b696ccd6a25a481c6d40e02c651c8e22eca1b23`.
Git inspection used `GIT_NO_REPLACE_OBJECTS=1`; HEAD matched the requested candidate.
The product tree was clean before verification and after removal of the temporary probe.

## Verification

Commands ran in this review's isolated worktree. Node was 26.13.0, supplied through
`SQUEAL_NODE`; dependencies were installed with `pnpm install --frozen-lockfile --ignore-scripts`
(325 packages reused, exit 0). All Cargo commands used `nice -n 19`, `--locked`, `-j 4`
and at most four test threads. No full suite or performance/load run was requested.

| Command/filter | Actual result |
| --- | --- |
| `pnpm run lint` | Exit 0; 5,555 files, 3 warnings and 2 informational diagnostics; no fixes |
| `pnpm run typecheck` | Exit 0 |
| `pnpm run build` followed by `git diff --exit-code` | Exit 0; no tracked build drift |
| `cargo test -p squeal-engine --test assembly discovery::second_edit:: -- --include-ignored --test-threads=4` | 3 passed |
| Same command, filter `remote::routing::regrow::` | 8 passed |
| Same command, filter `remote::routing::discovery::` | 5 passed |
| Same command, filter `remote::routing::pytest::` | 2 passed |
| Same command, filter `kit::same_stat_changes_hash_and_direct_and_transitive_readers` | 1 passed |
| Same command, filter `remote::routing::provisional::` | 7 passed |
| `cargo test -p squeal-code-pass --test code_pass crap:: -- --test-threads=4` | 17 passed |

Total: **43 focused tests passed**, none failed or skipped in the selected filters.
The three second-edit tests also compare the retained engine's keys with a cold engine
on the same final disk tree.

A separate temporary unit probe for N1 ran with
`cargo test -p squeal-engine --lib interrupted_routed_walk_does_not_panic_after_partial_extraction -- --nocapture`.
It failed as intended: `index out of bounds: the len is 0 but the index is 0`, then
`a superseded routed closure worker panicked` (0 passed, 1 failed). This was a
test-only modified tree, not an exact-candidate test result. The probe was removed
before the 43 clean-candidate tests above.

Exact-SHA CI observed through `gh run list --commit <candidate> --json ...`:
Private material **success** (51392595706), Rust release bundles **success**
(51392596098); Rust (51392595834), Rust parity (51392595762), and CI (51392595910)
were **in progress** at report time. This review does not replace passing exact-SHA
full-suite CI before release. Squeal affected-check evidence was not collected:
the installed Squeal and live registrations were left untouched as instructed.
The separate performance measurement mentioned in the brief was not independently
run or verified here.

## Blockers

None under the supplied release criteria. No wrong/current result, permanent loss
of validation or alerts, file damage, or broken rollback was established.

## N1: proven, nonblocking interrupted remote-worker panic

`rust/crates/squeal-engine/src/assembly/remote/discover.rs:242,278`.
`Discovery::walks()` replaces the saved walks with an empty default while an old
closure worker can already have upgraded its weak progress token. If that worker
gets the mutex after extraction, its unchecked `closures[*n]` write indexes an
empty vector. Dropping the Discovery does not revoke the worker's upgraded Arc.

The deterministic private probe constructed a Discovery with one pending slot,
paused a worker after upgrading the production weak token, called the actual
`Discovery::walks()`, dropped the Discovery, then resumed the production-equivalent
slot assignment. It reproduced the panic without load or timing dependence.

The worker's panic propagates through the scoped `join().unwrap()` into the routed
host worker. It does not expose a partial successful inventory. The replacement
call observes the closed channel; `step_with_load` takes its existing loss path,
bars in-flight results, retires the hosts, and schedules rediscovery. The old
poisoned progress mutex is not read by the replacement scan. Consequently the
established effect is a recoverable interruption and runner restart, not a wrong
result or permanent loss. Recovery was traced in source, not forced through an
end-to-end daemon test.

Bounded follow-up: retire extraction atomically under the same progress mutex and
make subsequent slot writes return Interrupted when retired. Include a deterministic
extraction/write regression test. A weak token alone does not close this interval.

## What fits

- Invalidations accumulate until a complete scan. Repeated path/kind pairs move to
  the end; differing kinds remain ordered and force the conservative path. Reverts
  cannot erase a previously observed edit from this accumulated set.
- Local interrupted scans rebuild the file order from the completed prefix, unread
  window and unsubmitted suffix. Untouched later parts remain available. Native
  parts are excluded from retained JS walks. Incomplete or glob-bearing walks are
  not retained as reusable closures.
- Before reuse, runner invalidation/relist, affected-file answers, edited closure
  paths and runner files invalidate saved evidence. Environments are fetched again
  and compared. Nonincremental changes clear the cache; a reconcile without pending
  edits also clears it. Host retirement clears it, and routed identity comparison
  rejects another machine/environment. A moved partial listing cannot masquerade
  as the previously published list.
- `first_edit` admits only existing UTF-8 paths with both old and new content hashes,
  no moved/touched entries, and the same incremental filter. Dormant inventory wake
  gating and proof-kit named-edit restrictions remain in the path. Discovery still
  passes through the disk fence, keying, publication acknowledgement and flight-result
  fences; kept walks do not themselves publish a result.
- Remote workers store replies in original file slots, preserving closure order.
  An error rejects the whole discovery; no partial successful answer is published.
  Serial-lane replies renew the shared progress timer, while transport calls remain
  bounded. Shutdown and supersession abandon the old reply channel.
- Coverage indexing retains the first source for duplicate paths, preserves unread
  membership, and never uses HashMap iteration to order signatures or evidence.
  The version delta keeps the existing stable Codex/Antigravity pinning behavior.

## Limits

No exhaustive edit-at-every-stage schedule, real machine migration, actual stalled
network shutdown, full base/candidate differential, Node 22 run, or rollback install
was performed. Two-part scan ordering, edit/reconcile/revert interleavings, and the
post-publication flight fences were also inspected in source rather than tested in
every combination. No live checkout, installed runtime, or beta.22 worktree was used
or changed. Full-suite and benchmark conclusions remain with their exact-candidate
jobs and the release coordinator.
