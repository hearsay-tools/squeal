PASS 802318e34fa2ba9c8f776edf620c8a36324dce45

# Independent review: narrowed withdrawal and first edits

No proven blocker in `073e2d03f219606da75522d0571f18ec0eb26648..802318e34fa2ba9c8f776edf620c8a36324dce45`. This verdict covers 1159, writer settings, 1151, startup notes, retained exact-proof pages and the late targeted recheck. Exact HEAD was checked out and confirmed before review. No product files were repaired by this reviewer.

The original d44 review remains FAIL in `row-1151.md`, commit `f7376e18b5`. Its B1 is closed here: changing root imports after capture now withdraws all eight keys in every tested row. This is a correctness verdict, not a claim that general CI is green. The six parity failures below are a proven conservative fallback in unborn repositories; the parent accepted that caveat and is preparing a bounded follow-up.

## Verification on the exact clean candidate

[52650838676](https://github.com/hearsay-tools/squeal/actions/runs/52650838676) separately checked exact 802318e34f on Node 22.19.0 and 26.13.0. HEAD matched; `git status --short` was empty before and after each build. Dependencies were already installed locally. Installation below occurred only in Actions.

| Command | Node 22.19.0 | Node 26.13.0 |
| --- | --- | --- |
| `pnpm install --frozen-lockfile` | exit 0 | exit 0 |
| `pnpm run lint` | exit 0 | exit 0 |
| `pnpm run typecheck` | exit 0 | exit 0 |
| `pnpm run build` | exit 0, clean | exit 0, clean |
| `cargo fmt --check` | exit 0 | exit 0 |
| `cargo test --locked -p squeal-daemon --features dev-harness --lib large_writes_use_the_main_writers_cache_and_memory_temp_store -- --nocapture` | 1 passed | 1 passed |
| `cargo test --locked -p squeal-keys --test vectors packages -- --nocapture` | 21 passed | 21 passed |
| `cargo test --locked -p squeal-daemon --features dev-harness --test store_and_engine -- journal::markers:: --ignored --nocapture --test-threads=1` | 7 passed | 7 passed |
| `cargo test --locked -p squeal-daemon --features dev-harness --lib registration::drive::first_edit:: -- --ignored --nocapture --test-threads=1` | 4 passed | 4 passed |
| `cargo test --locked -p squeal-daemon --features dev-harness --test store_and_engine ledger:: -- --nocapture --test-threads=1` | 10 passed, 1 ignored | 10 passed, 1 ignored |

Squeal selected no affected Rust tests. The named status wait exited 3 because the configured remote refused the installed dependency state. No affected-test pass is claimed. Heavy and repeated probes ran in Actions, not on this host. Store reads were short separate processes. No local full suite or independent Clippy run was performed.

## Invariants

The original retained-key invariants were recorded before earlier reviews. Additional first-edit invariants were recorded before reading first-edit reviews: only the two note writes preserve existing verified trust; no note can create it; observations, unknown/remote writers and another revision invalidate it. Retained exact pages require the full cursor stamp, row digest, revision and names. Revision replacement and stamp rotation must commit atomically. Restoring identical rows and revision numbers must never revive an old proof.

The late recheck must reject changed shared inputs, HEAD, index identity and new nearer package/config/lock files. An ordinary second save must still permit narrowing. A run that withdraws everything does not establish that the narrow path works.

## Cold parity and startup

The production Journal probe ran `python3 scripts/review-1151/probe.py <npm|pnpm> random 0` and the corresponding startup/window modes on a probe-only branch based on exact 802318e34f. The published scripts and workflow preserve every command and row.

- 60 random sessions, 30 per manager, produced 420 cold comparisons and zero differences. Sessions include edits, commits, branch switches, restarts and 60 sibling edits.
- Restart before every ordinary edit produced 120 edits. Every one withdrew exactly 1 of 8 keys and retained seven keys equal to fresh.
- 30 startup cases, 15 per manager, combine clean/SIGKILL shutdown with edit, configuration or installed-package changes before or immediately after restart. All 30 matched fresh.
- A separate [52656780747](https://github.com/hearsay-tools/squeal/actions/runs/52656780747) exercised 10 actual sibling revision-before-first-edit rows. The own registration restarted and became ready, a sibling committed revision 1, then the own first edit proposed subset 1. The writer withdrew all eight in every row. All ten matched fresh.

## Post-capture windows

There were 225 windows: 175 ordinary cases and 50 more with tracked shared files already dirty before baseline/capture. Every raw row was recounted. There were no harness errors and no retained-key differences. The table gives actual withdrawal, out of eight, after a mutation between captured pass and journal commit. Counts include dirty-baseline repetitions.

| Window | npm / pnpm rows | Subset before mutation | Withdrawn | Seen |
| --- | --- | --- | --- | --- |
| root imports | 10 / 10 | 1 | 8 | B1 closed |
| root exports | 10 / 10 | 1 | 8 | no wrong pass |
| project lock | 10 / 10 | 1 | 8 | no wrong pass |
| tsconfig | 10 / 10 | 1 | 8 | no wrong pass |
| ignore state | 10 / 10 | 1 | 8 | no wrong pass |
| hidden installed lock | 5 / 5 | 1 | 8 | no wrong pass |
| HEAD | 5 / 5 | 1 | 8 | no wrong pass |
| nearer manifest | 5 / 5 | 1 | 8 | no wrong pass |
| nearer lock | 5 / 5 | 1 | 8 | no wrong pass |
| nearer tsconfig | 5 / 5 | 1 | 8 | no wrong pass |
| git add | 5 / 5 | 1 | 8 | no wrong pass |
| git rm --cached | 5 / 5 | 1 | 8 | no wrong pass |
| during recheck | 5 / 5 | 1 | 8 | no wrong pass |
| ordinary second save | 5 / 5 | 1 | 1 | retained seven match fresh |
| ordinary unrelated save | 5 / 5 | 1 | 1 | retained seven match fresh |
| moved link target | 5 / 5 | none already | 8 | conservative fallback |
| .modules.yaml | 0 / 5 | 1 | 8 | no wrong pass |
| installed package exports | 5 / 5 | 1 | 1 | inherited seven wrong passes |

Ignore-state rows change `.gitignore` so a genuinely untracked input becomes ignored. The index rows stage an untracked input or remove a tracked input with `git rm --cached`. Both invalidate the captured proof. The moved-link fixture already refused narrowing before the mutation. Its full withdrawal is useful fallback evidence, not proof of a narrowed recheck.

The during-recheck gate asserts subset 1 before arming. A git wrapper obtains the real `rev-parse --verify HEAD` output, then changes the selected hidden installed lock, package version and package bytes before returning. This is inside the real checkout recheck, after install replay has completed. All ten gates fired and withdrew eight. The wrapper supplies no fake git result and changes no product code. Each raw row records the exact gate. This tests that particular late window; it is not an exhaustive interleaving proof.

**Proven, pre-existing note:** in all ten installed-exports rows the seven retained tests load `p` through `require('p')` and now fail plain `node --test`. They are `t1.test.mjs` through `t6.test.mjs` and `sub/t7.test.mjs`. Fresh keys miss the installed-exports mutation too. Base and stable have the same coverage defect, as recorded per row in the original review. These rows do not establish a regression in this range. The fixture uses node:test; no Vitest outcome is claimed.

The main run has 675 cold comparisons: 420 random, 30 startup, 225 windows. None has a differing retained key. Fully withdrawn/rekeyed warm keys do differ from fresh in 20 root-imports rows (eight keys), ten nearer-manifest rows (one key), and ten moved-link rows (eight keys). These are observation-history differences, with correct final failure verdicts and no retained keys. Thus this review does not claim that every full key map is identical.

## Writer trust and exact-proof crashes

The independent library probe ran alongside existing first-edit tests: five tests passed per Node version, including ten printed before/after-capture cases. Note-only writes retained seven keys. Unknown, remote, new-observation and foreign-writer writes retained none. The focused run additionally writes a note after each invalidating write: ten printed records and one test passed per manager. A note cannot restore verified classification after trust is lost. Source inspection found only the two intended note writes receiving the broader declaration.

The exact-proof probe made 120 actual SIGKILL cuts, 60 per Node version: edit/stat-only/HEAD-only, five repetitions each at before-apply, uncommitted-after-apply, after-commit and roundtrip points. Before commit the rolled-back old complete state still accepts its original proof. After commit the old proof is rejected. Stat/HEAD roundtrips restore identical rows and revision numbers but still reject it. The physical exact row remains present in every case (`raw=1`). No partial state or revived proof was seen. The stamp rotation remains in the same SQLite transaction as revision rows.

The unchanged 1159 behavior was already independently checked in [52642340463](https://github.com/hearsay-tools/squeal/actions/runs/52642340463): the correct library target ran three tests. Both notification orders printed matching adopted key and producer; the recipient did not execute the test. Earlier zero-test attempts do not count. Main-writer cache/temp-store tests above pass; reader defaults remain unchanged.

## General CI caveat

Exact-head Rust parity [52651308308](https://github.com/hearsay-tools/squeal/actions/runs/52651308308) failed. Rust [52651303750](https://github.com/hearsay-tools/squeal/actions/runs/52651303750) was cancelled. Private-material [52651305511](https://github.com/hearsay-tools/squeal/actions/runs/52651305511) passed. This is not a full-suite pass.

Four host jobs reported six distinct failures:

- `discovery::incremental_edit_only_fetches_readers_but_structure_and_settings_relist`
- `discovery::invalidate_and_environment_can_revoke_list_reuse`
- `lazy_imports::an_edit_withdraws_only_what_it_reaches_beside_lazy_imports`
- `package_readings::an_edit_reads_the_packages_three_times`
- `late_package_scan_failure_cannot_certify_an_unchanged_opaque_segment`
- `missing_lazy_scan_cannot_certify_an_unchanged_opaque_segment`

Their fixture initializes Git but never commits (`squeal-engine/tests/assembly.rs:20-43`). The new checkout recheck refuses a missing HEAD (`listing/git.rs:215-219`). The tests expect a subset through `pending_withdrawal().unwrap()` or `assert!(narrow)` and instead receive safe full withdrawal. This proves conservative behavior and a test-precondition mismatch, not a wrong retained result. The parent agrees this caveat is non-blocking for this correctness verdict. An unborn/absent-index follow-up is outside this pinned verdict until its addendum is checked.

## Evidence and limits

Published raw evidence and probe sources (kept with the review task) contains the 225-row expected/seen/readers table, raw logs, recount assertions, scripts, workflows, exact checks, crash rows and parity failures. ZIP SHA256: `d79580832cb39b30e31b750981f5ef84d549124b39e16a0b07d8d1a949b5f1c0`. Probe commits are `ab71a8f41a` and `2f36bc10a9`; they are not product commits.

The original 190-row comparison and shipping CLI kill controls remain in the original review and its artifact. They are not rerun or relabelled as evidence on 802. Public named CLI guards can prevent a wrong result in the deliberately inserted post-capture window; the original B1 used the brief's stronger retained-key criterion.

Performance measurements belong to author worker 6524.142. The earlier raw measurements are examined in the original report. The current targeted-recheck cost comparison remains with the author/parent. No independent standard benchmark or score is claimed here. The verdict supplies correctness evidence; release still needs the applicable exact-commit CI and policy checks.

## Addendum: PASS ea531d6690d37ae616b16d7e4e919ea02e39a705

This extends the correctness verdict to `073e2d03f2..802318e34f` **plus the single commit** `ea531d6690d37ae616b16d7e4e919ea02e39a705`. Exact ea531d6690 HEAD was checked out and confirmed before this pass. Its parent also contains inventory rows 1163 and 1164. Those intermediate changes, and row 1165, are outside this review. This addendum does not claim that every commit through ea531d6690 was reviewed here.

The delta compares a confirmed unborn ref and an absent index as real comparison values. An absent index still cannot authorize membership caching across passes. Both late HEAD queries are pinned to this checkout with `--git-dir=.git`; malformed or unreadable local metadata cannot borrow a matching enclosing repository. Source inspection found no new writer trust classification or exact-proof change.

The independent npm probe used the real Journal, captured an ordinary edit, changed Git state before commit and read the store before repair/reconcile. All 55 cases asserted subset 1 before the mutation. Every case ran five times:

| Window | Expected | Seen in all five |
| --- | --- | --- |
| unborn ref becomes first commit, default index remains absent | full withdrawal | 8/8 withdrawn |
| absent index becomes present through `git add` | full withdrawal | 8/8 withdrawn |
| unreadable HEAD | veto narrow proof | 8/8 withdrawn; refresh reports PermissionDenied |
| detach HEAD at the same commit, unchanged index | narrow | 1/8 withdrawn, seven retained keys match fresh |
| switch branch ref to the same commit, unchanged index | narrow | 1/8 withdrawn, seven retained keys match fresh |
| broken committed HEAD inside a matching outer repository | veto narrow proof | 8/8 withdrawn; refresh reports unsafe clone layout |
| broken unborn HEAD inside a matching unborn outer repository | veto narrow proof | 8/8 withdrawn; refresh reports unsafe clone layout |
| unchanged unborn ref and absent index | narrow | 1/8 withdrawn, seven retained keys match fresh |
| unchanged unborn ref and present index | narrow | 1/8 withdrawn, seven retained keys match fresh |
| unchanged committed HEAD and absent index | narrow | 1/8 withdrawn, seven retained keys match fresh |
| unborn ref switches to another unborn branch | full withdrawal | 8/8 withdrawn |

Same-commit ref transitions use real Git plumbing (`update-ref --no-deref HEAD` or `symbolic-ref HEAD`) to isolate HEAD comparison from index replacement. They are not claims about whether a porcelain checkout rewrites the index. First-commit rows use an alternate index and assert the default index stays absent, separating the HEAD and index vetoes. Nested rows prove unpinned Git discovery would answer from the matching outer checkout. The late pinned check rejects that answer.

There are 30 full withdrawals and 25 narrow withdrawals. No retained key differs from fresh. All 55 final key maps match a fresh store. In broken-HEAD cases the metadata is restored and the failed Journal is restarted before that final comparison.

**Error ordering is explicit:** in all 15 unreadable/broken cases, the revision and full withdrawal commit first. `Journal::committed` then calls `refresh_shared`, whose layout/snapshot read fails. The raw store has revision 1 instead of 0, eight null keys and only stale previous states. This is safe full withdrawal followed by a reported refresh error. It is not a rolled-back write or a successful ready result while Git is broken. No old pass was retained under the narrow proof.

The 40 ordinary/control rows are from [52658752579](https://github.com/hearsay-tools/squeal/actions/runs/52658752579). Its 15 broken-HEAD attempts incorrectly panicked in the probe on the expected error. A second probe incorrectly assumed an error implied rollback. Neither failed capture counts as a completed case. The corrected [52661173748](https://github.com/hearsay-tools/squeal/actions/runs/52661173748) records the durable rows before assertions and completes all 15 with no harness errors. The evidence includes all attempts and the correction, rather than hiding them behind a green workflow conclusion.

[52660234143](https://github.com/hearsay-tools/squeal/actions/runs/52660234143), with dependencies installed in Actions, ran:

- `cargo test --locked -p squeal-engine --test assembly -- git_entry:: --ignored --nocapture --test-threads=1`: **8 passed**, exit 0, including the new unborn/absent-index regression.
- `cargo test --locked -p squeal-engine --test assembly -- <the six exact names in the CI caveat above> --ignored --nocapture --test-threads=1`: **6 passed**, exit 0. Every previous parity failure was actually executed and passed.

The first run also ran `cargo test --locked -p squeal-wire --test tree_git --test tree_bounds -- --nocapture --test-threads=1`: **1 + 4 passed**, exit 0. Its broader Git/discovery groups lacked Vitest/tsx dependencies and do not supply passing evidence. The corrected run installed the missing dependencies remotely and reran only the required groups. This addendum used Node 26.13.0 and npm fixtures. It did not repeat Node 22, pnpm, the original 190-row matrix, exact-proof crash rows, lint/typecheck/build, or general full-suite CI. Their earlier evidence remains tied to the SHAs recorded above. The six former parity regressions are now focused green; no general-CI pass on ea531d6690 is claimed.

Git addendum evidence (kept with the review task) preserves all raw rows, test outputs, the 55-row comparison, recount assertions, independent invariants and all probe-source/workflow versions (`a58f8b6028`, `6418beda3f`, `bfaa675fdb`). ZIP SHA256: `3064970e5470a961ffa1e6abdf7e5fe522bb43b89f1dde1a0221a4d50f7004de`. No new proven blocker was found in the bounded delta.
