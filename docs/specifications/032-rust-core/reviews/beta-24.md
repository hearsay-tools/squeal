PASS 9d303d6df54b0899d75b1fbf82169469d71f0d81

Current verdict: round 2 below. The prior round is retained with its original SHA and evidence.

# Round 1: beta.24

PASS 5cee533c6b6805650243fb5bab5581f47bdff414

## Blockers

None. Reviewed only
`1b19fdf0e9412ee2bce322924d6e61df0472dbba..5cee533c6b6805650243fb5bab5581f47bdff414`
for 032-550. Git inspection used `GIT_NO_REPLACE_OBJECTS=1`; HEAD and fetched
candidate matched the requested SHA. No new wrong closure, stale current result,
permanently skipped validation, file damage or rollback defect was established.

## Notes

No additional proven finding. The scope of the checks and pending CI below are
verification limits, not findings against this candidate. This review does not
claim every possible runner interleaving was exercised.

## Verification

All work ran in the review worktree. No live checkout, daemon, installed Squeal
or beta.23 worktree was used or changed. Every Cargo command used
`nice -n 19`, `--locked`, `-j 4` and `--test-threads=4`. Node 26.13.0 was supplied
as `SQUEAL_NODE`; the peer tests used Node 22.19.0 as `SQUEAL_PEER_NODE`.

`pnpm install --frozen-lockfile --ignore-scripts` reused 325 packages, exit 0.
`pnpm run lint` passed (5,555 files, 3 warnings, 2 informational diagnostics,
no fixes). `pnpm run typecheck` and `pnpm run build` passed. A subsequent
`git diff --exit-code` confirmed no tracked build drift.

For `cargo test -p squeal-engine`, these explicit targets and filters passed:

| Target and filter | Actual result |
| --- | --- |
| `--lib assembly::scan::packed::tests::` | 1 passed |
| `--test assembly discovery::kept_walks:: -- --include-ignored` | 6 passed |
| `--test assembly discovery::incremental_edit_only_fetches_readers_but_structure_and_settings_relist -- --include-ignored` | 1 passed |
| `--test assembly discovery::second_edit:: -- --include-ignored` | 3 passed |
| `--test assembly remote::routing::regrow:: -- --include-ignored` | 8 passed |
| `--test assembly remote::routing::discovery:: -- --include-ignored` | 5 passed |
| `--test peer peer_ -- --include-ignored` | 2 passed |
| `--test peer pending_inventory_is_immutable_and_globs_wake_quiet_without_runtime_reads -- --include-ignored` | 1 passed |
| `--test assembly discovery::a_new_runtime_read_rekeys_its_file_without_listing_the_others -- --include-ignored` | 1 passed |
| `--test assembly discovery::busy_controls::a_reload_during_a_detached_tier_keeps_its_session_to_ack -- --include-ignored` | 1 passed |
| `--test assembly discovery::invalidate_and_environment_can_revoke_list_reuse -- --include-ignored` | 1 passed |

**30 focused tests passed on the clean candidate.** No full suite or load test ran.
The selected kept-walk tests include cold-engine key comparisons, pause/install
changes, a touched file, a saved file during keying, and an overtaken run.

Three additional temporary Vitest probes passed under filter `review_b24_`:

1. Start with `import './pick'` resolving to `pick.ts`; pause, add and commit a
   higher-priority `pick.js`, then switch back to the original commit, deleting
   that winner. The held closure changed to JS and back to TS; the key moved and
   final keys matched a cold engine.
2. Pause with a Vitest alias pointing to `left.mjs`; retarget the config to
   `right.mjs`. The old path left the held closure, the new path appeared, and
   final keys matched a cold engine.
3. Pause with an eager `import.meta.glob('./g/*.mjs')`; add a matching module,
   resume, then edit that module. The new path appeared, its edit changed the
   key, and final keys matched a cold engine.

These three passes were on a tree with test-only probes, not the clean candidate.
The probes were removed before the final six clean-candidate checks above.
`git diff --exit-code` passed after restoration. Temporary build and dependency
directories were removed; the delivery commit contains only this report.

## Safety arguments checked

- `begin_scan` retains walks on no-edit scans, but additions/deletions and other
  nonincremental changes still clear them. Config, tsconfig/jsconfig, manifests,
  lockfiles and node_modules changes take the conservative path. Accumulated
  invalidations survive interrupted scans and are replayed before reuse. Branch
  changes still pass through the listing and withdrawal fences.
- `Part::affected` is used only when every file in the saved list has a retained
  walk. It identifies readers from those paths; invalidation removes those walks
  before reuse. Runtime observations remain separate key inputs and are accounted
  for by edit cuts and growth handling. Missing, incomplete or glob-bearing walks
  force fresh discovery. A touch still drops walks naming the touched path, even
  though it adds no changed bytes to the affected query.
- A no-edit refresh still lists files and fetches the environment. The `listed`
  flag keeps the new list rather than replacing it with a saved one. A regrowth
  may retain the prior list, but removes both flights' walks and grown file IDs.
  Losing a host, changing launch/settings or failing a probe still retires hosts
  and clears the cache.
- A pause packs only reusable closures, with names and modules interned per Part.
  `open` restores path/import order, duplicates, hashes, package names, manifest
  flags and optional fields. There is no shared table between worktrees. It
  unpacks before affected queries and invalidation. Ignored installs are checked
  before waking; environment movement clears the closed hosts' saved walks.
- Retaining walks beside a replacement listing host does not certify the old
  run's result. The detached host retains its own report/proof; current-host and
  completion checks still force revalidation. A routed lane lists and reads its
  environment and actual machine identity again before matching saved evidence.
  Runtime-only growth removes the relevant walks rather than the shared observed
  union. The peer tests verify merged growth changes keys as a restart does and
  prevents an old in-flight key from becoming current.
- `Inputs::verify` turns only missing or mismatching verification bytes into
  WouldBlock. I/O errors from reads/hashing still propagate, and disagreement
  with a runner's reported import hash remains InvalidData. `raced` permits one
  such deferral per numbered revision. The next comparison either observes the
  edit or a second WouldBlock at the same revision follows the ordinary error,
  loss and retry path. There is no unbounded successful deferral at one revision
  and no path that turns the mismatch into a published index.

## Stable comparison and limits

Compared the unchanged TypeScript reference paths in
`src/core/scheduler/refinement.ts`, `fresh-walks.ts`, `import-rewalk.ts`,
`src/core/daemon/composite-gate.ts`, and the JS/Vitest runner graph code. Stable
also retains unaffected closures, re-resolves touched readers, carries stale
walks forward to another refinement, and treats runtime observations separately.
The Rust optimization changes when calls occur; the inspected publication and
key-byte checks remain in place. No separately installed stable runtime was run.

Exact-SHA CI observed: Private material success (51406194346) and Rust release
bundles success (51406194535); Rust (51406194358), Rust parity (51406194275) and
CI (51406194368) were still in progress. Full-suite release proof remains with
those jobs, not these local checks. The reported packaging-size failures were
not reproduced or independently classified here.

No full base/candidate differential, real remote machine migration/reconnect,
exhaustive pause/edit timing, repeated-WouldBlock fault injection, direct tsconfig
retarget experiment, rollback install, or performance benchmark ran. Those paths
were assessed in source where applicable. Installed-Squeal affected-test status
was not requested because the installed runtime and live registrations were to
remain untouched.


# Round 2: beta.24 r2

PASS 9d303d6df54b0899d75b1fbf82169469d71f0d81

## Blockers

None. Reviewed only
`5cee533c6b6805650243fb5bab5581f47bdff414..9d303d6df54b0899d75b1fbf82169469d71f0d81`.
The requested origin branch and clean checkout matched that full SHA under
`GIT_NO_REPLACE_OBJECTS=1`. The range contains exactly the three named commits
and five changed files. No product files were retained from the review probes.

## What this round establishes

- `d99b3f42e0` works independently of the adjacent edit-cut work. With saved
  walks, `Affected` can be the first call that opens a lane after a pause.
  Invalidation alone does not establish a remote session; `Affected` calls
  readiness, tree installation and runner startup. Giving it the existing
  startup window closes the premature engine timeout. The later environment
  and closure phases keep their previous budgets, and answer, interruption,
  supersession, shutdown and publication checks are unchanged.
- The new remote regression is discriminating: with only the new condition
  removed, the 2.5-second cold installation exceeds the 2-second `Affected`
  budget and reports `routed affected timed out after 2000 ms`. The unchanged
  candidate passes, including quiet/reopen, edit and ready-at-new-revision
  assertions. It needs no edit-cut change to do so.
- `install.sh:1481` sets SQLite's busy handler on each checkpoint connection
  before `wal_checkpoint(TRUNCATE)`. Daemons have already stopped; a session's
  remaining read transaction can now leave before the bounded wait expires.
  The existing `busy === 0` requirement and `finally` close remain in force.
  This does not turn a failed checkpoint into a successful switch.
- Install and upgrade share the same `stop`/checkpoint path before
  `commit(usable)`. Rollback stages its restored files before that path but
  applies them only in `commit()`. `replace` and `tree` stage changes; they do
  not switch the launcher, current link, ownership or history while waiting.
  The persistent-reader probes verified those owned trees remained identical
  after refusal, then recovered successfully once the reader was released.
  Daemons are intentionally stopped before refusal; physical WAL checkpoint
  work is not claimed to be absent.
- `5769ef7664` changes only the deterministic publication fixture. Reverting
  the edit at `BeforePoll` makes the second keying race occur at the same
  numbered revision, exercising the existing error rule rather than the
  ordinary edit-recovery path. Both named regressions and their eight nearby
  publication tests passed.

## Verification

All work used this isolated review worktree and disposable fixture HOMEs.
No live checkout, daemon, installed Squeal or another worktree was used or
modified. No full suite, benchmark or stress run was requested or executed.
Every Cargo invocation used `nice -n 19`, `--locked` and `-j 4`; test runs
also used `--test-threads=4`. Rust remote/daemon tests used Node 26.13.0 as
`SQUEAL_NODE` and Node 22.19.0 as `SQUEAL_PEER_NODE`.

Clean-candidate checks:

| Command/filter | Actual result |
| --- | --- |
| `pnpm install --frozen-lockfile` | exit 0; 325 packages reused |
| `pnpm run lint` | exit 0; 5,555 files, 3 warnings and 2 informational diagnostics; no fixes |
| `pnpm run typecheck` | exit 0 |
| `pnpm run build` | exit 0; no tracked build drift |
| `cargo test -p squeal-engine --test assembly remote::routing::discovery -- --include-ignored` | 6 passed, none ignored |
| `cargo test -p squeal-daemon --features daemon-allocator --lib registration::faults::publication -- --include-ignored` | 10 passed, none ignored |
| `cargo build -p squeal-cli` | exit 0; own native CLI used by installer fixtures |
| Node 22.19.0: `pnpm exec vitest run test/cli/install-sh-removed-worktree.test.ts -t 'waits for a reader that outlives\|names a removed linked worktree'` | 2 passed; 8 intentionally filtered |

The Node floor was checked directly (`node --version` printed `v22.19.0`).
Vitest, its reader child processes and the installer's fixture `node` all used
that binary. The committed installer regression passed with a reader that
remained for one second after daemon exit, then restored the TypeScript
launcher and obtained a passing status. Removing only the busy-timeout call
made that same regression fail with `busy store: .../store.sqlite`, as expected.

Five temporary Node 22.19.0 probes also passed:

1. A reader holding its transaction indefinitely makes initial install refuse.
2. The same reader makes upgrade/reinstall refuse.
3. The same reader makes rollback refuse.
4. A reader leaving one second after daemon exit permits install.
5. That delayed reader also permits upgrade/reinstall.

Each persistent-reader case asserted `busy store`, termination between 4.5
and 20 seconds, and identical installation bytes, modes, links and directory
structure under native home, bin, state, data and config. After releasing the
reader it checked SQLite integrity, retried successfully, rolled back where
needed and obtained a passing TypeScript status. These upgrade probes used
the same fixture release version; source inspection covers the shared path
for a version-changing upgrade. The fixture rollback restores this checkout's
TypeScript bundle, not a separately installed 0.1.812 binary. The actual live
used-store release/rollback check remains the coordinator's responsibility.

Thus **18 focused tests passed on the clean candidate**, plus five temporary
probes on a test-modified tree. The remote red check used a deliberately
modified production condition; the installer red check removed only its new
busy-timeout call. All three touched files were restored byte-for-byte, and
`git diff --exit-code <candidate>` passed before this report was written.
The report commit contains only this file.

Initial invocation corrections: discovery tests were first left ignored;
the publication filter was first aimed at an integration target with no
matching tests. Neither was counted as a pass. A subsequent daemon library
build without `daemon-allocator` failed because `test_settings` is gated by
that feature; the corrected command above compiled and passed all ten tests.

Exact-SHA CI observed: Private material (51415853836) and Rust release bundles
(51415853905) succeeded. Rust parity (51415853659), Rust (51415853815) and CI
(51415853972) were still in progress. This review supplies no full-suite
release proof. No performance benchmark ran for this narrow repair; no live
affected-test status was requested because installed Squeal and live
registrations were explicitly out of bounds.

## Notes and limits

No additional proven finding. The engine deadline tests whether projects
have been populated, not whether a lane is physically cold: a warm pre-list
`Affected` also receives at least the 300-second startup window. The existing
remote call timeout remains 120 seconds. This broadens latency, without
changing the validity of retained walks or accepting a stale result.

The five-second busy timeout is per checkpoint connection, not a global
installer deadline. Multiple blocked stores can therefore consume multiple
bounded waits. The first still-busy store causes refusal before installation
commit; no indefinite retry loop was added. These are notes, not blockers.
