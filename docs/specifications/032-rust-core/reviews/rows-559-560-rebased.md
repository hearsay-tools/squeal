PASS 88756b52f4e3fb65f229170a8962977d76d336ab (row 560 part 3, with test commit 2f1ae42d6cfddfd9ec1c33e695ad3e6f36ae1324).
PASS 9fe323be4b92532a452f11ac0dd23fafb76cdebf (row 559).

Zero proven blockers for either group. No new required repair or nonblocking finding.

## Scope and comparison

Base: `090f3627640ce13057e7f926c998ee9f15a02355`. Final head: `9fe323be4b92532a452f11ac0dd23fafb76cdebf`. Reviewed the eight commits in the brief, on the new base containing published row 574, row 571 and row 573. This is a bounded integration review, not a repeat of the original mechanism reviews or a review of those base changes.

With replacement objects disabled, the initial checkout was the preceding row-574 findings commit. I created `review/032-559-560-rebased` at the supplied final head before inspecting this range. Its tracked tree was clean. The findings file is the only repository change.

Earlier findings were read from `cez/60735288-records`: `row-560-edit-first.md`, `row-560-edit-first-r2.md`, `row-559-packed.md`, `row-559-stands.md`, `row-559-stands-r2.md`, and the row-571, row-573 and row-574-r3 reports. Their settled limitations and verification claims retain their original scope.

```text
git range-diff 8ca231cd03^..2b2170af98 090f362764..2f1ae42d6c
8ca231cd03 = 69d9b5040d  older edits behind newer work
2f1b187283 = 44d41d9967  engine startup classification
cfe7003125 = 88756b52f4  fair turn
2b2170af98 = 2f1ae42d6c  manual-group/older-file regression test

git range-diff 8dc5818e7b^..0e7a43507c 2f1ae42d6c..9fe323be4b
8dc5818e7b = edad0e5994  graph packing and routing policy sample
9d8ab95d99 = a7fac2188c  completion comparison
693b1cbce6 = 05b8b345eb  one .git sample
0e7a43507c = 9fe323be4b  declared-membership comparison repair
```

All eight entries are equal. The old ranges also contain version stamps and earlier row-574 commits, which range-diff correctly shows as removed. They are not missing from this candidate: the repaired row 574 is in its base. No rebasing edit changed the eight patches. Row 559 changes no scheduler file; `git diff --quiet 2f1ae42d6c 9fe323be4b -- rust/crates/squeal-scheduler` exits 0.

## Blockers

None proven.

## Verification

Heavy work ran only in an owned secret-free boat.dev sandbox, with four Cargo jobs and one Rust test thread. Fixtures used their own repositories, homes and stores. No live checkout, installation or remote runner pool was exercised. No full workspace suite or benchmark was run.

The sandbox's reconstructed commit and tracked tree matched the final head before checks. One historical benchmark fixture was altered during snapshot transfer; restoring its original blob made the entire tree match. Rustup's self-update check also failed after installing the requested compiler; disabling self-update allowed verification to proceed with the installed Rust 1.100.1. Neither setup attempt ran a failing candidate test.

Node 26.13.0 and Node 22.19.0 were explicitly supplied to the runner fixtures; pnpm was 12.15.0. No validating project daemon was attached to the disposable snapshot, so the task-required focused checks ran directly. The session's Squeal status described its unrelated remote as dormant with tests not listed; no affected-check pass is claimed from it.

On the exact final head:

| Command | Actual result |
| --- | --- |
| `pnpm install --frozen-lockfile` | Exit 0; lockfile up to date |
| `pnpm run lint` | Exit 0; 5,557 files checked, 3 existing warnings and 2 infos; no fixes |
| `pnpm run typecheck`; `pnpm run build` | Exit 0 each |
| `git diff --exit-code HEAD` after build and checks | Exit 0; no tracked build drift |
| In `rust/`: `cargo fmt --check` | Exit 0 |
| `cargo clippy --locked -p squeal-scheduler -p squeal-engine -p squeal-remote --all-targets -- -D warnings` | Exit 0 |
| `cargo test --locked -p squeal-scheduler` | 226 passed, 0 failed, 1 ignored across binaries |
| `cargo test --locked -p squeal-engine --lib keying::` | 4 passed, 0 failed |
| `cargo test --locked -p squeal-engine --test keying` | 52 passed, 0 failed, 3 ignored |
| Engine assembly `edit_first::`, ignored cases enabled | 6 passed on Node 26; 6 on Node 22 |
| Engine assembly `twice::`, ignored cases enabled | 2 passed on each Node |
| Engine assembly `look_again::`, ignored cases enabled | 3 passed on each Node |
| Engine assembly `groups::`, ignored cases enabled | 19 passed on each Node |
| Engine assembly `globs::`, ignored cases enabled | 21 passed on Node 26 |
| `cargo test --locked -p squeal-remote --test remote lane:: -- --test-threads=1` | 45 passed, 0 failed |
| `cargo test --locked -p squeal-daemon --features dev-harness,daemon-allocator --test store_and_engine hook_read:: -- --include-ignored --test-threads=1` | 15 passed, 0 failed |
| Independent scheduler integration probes | 3 passed; same probes on the pre-574 scheduler: 3 expected failures |
| Independent real-Vitest combined restart/edit/manual-group probe | 1 passed on each Node |

The assembly commands use `cargo test --locked -p squeal-engine --test assembly <filter> -- --include-ignored --test-threads=1`. All invoked candidate checks passed. The first reviewer scheduler probe omitted older files used as first-tier fillers and assumed remote work could not overlap; its corrected drain loop accounts for both. A subsequent reviewer-only borrow error was corrected before the final three-probe run. These discarded probe attempts are not candidate failures.

The sandbox was then moved to the exact intermediate head `2f1ae42d6cfddfd9ec1c33e695ad3e6f36ae1324`, with its reconstructed tracked tree checked before execution. On Node 26, its scheduler suite passed **226 tests with one ignored**, its `edit_first::` engine filter passed **6**, and the same combined real-Vitest probe passed **1**, again with 33 accepted automatic results followed by seven accepted manual results and 40/40 current. These are actual checks of the row-560 composition, not results attributed backwards from the final head.

The intermediate job stopped in reviewer cleanup because it restored the final head's assembly test file before reapplying the row-559 patch. All its tests had already passed. Restoring the intermediate file first allowed the patch to apply; the final head and original final tree were restored and `git diff --exit-code HEAD` passed. No probe or instrumentation remains in either checkout.

Independent probe sources and command scripts are preserved outside the repository.

## Row 560: the cancellation loop does not return

**Verified by experiment and source.** Independent scheduler probe `one_edit_then_all_older_files_finish_without_manual_cancellations` queues 96 older CatchUp files and seven manual-group Edit entries per lane, then adds a fresh edit. The fresh file leads the first tier. With no further edits, the probe advances through the former 20-second recurrence while background tiers are open, accepts their reports, and drains every older file. It then requests the manual files and drains them too.

```text
remote=false lanes=1 older=96  manual=7  cuts=0
remote=false lanes=2 older=192 manual=14 cuts=0
remote=true  lanes=1 older=96  manual=7  cuts=0
remote=true  lanes=2 older=192 manual=14 cuts=0
```

These traces include full 32-file background tiers. The two other probes verify that a requested group starts at the next available step, before the remaining background queue, and that a named wait retains its batch priority beside the requested group. Remote work that does not occupy the group's needed room can overlap it. All three probes fail on the original row-560 scheduler at `cfe7003125`, without row 574. The drain probe fails specifically because manual Edit entries cancel the background run. This negative control establishes sensitivity to the reported defect; it is not a failure of the reviewed range.

The real-Vitest probe `newest_edit_then_all_32_older_results_beside_seven_manual_files` also crosses the engine boundary:

1. Configure a manual Vitest check named `browser`, selected by `tests: ["**/manual*.test.mjs"]`, `runner.tierSize: 4`, `runner.backlogTierSize: 32`, and baseline `lookup-then-run-missing`.
2. Prime actual results for 40 tests, including the seven manually requested files, and preserve the engine's accepted ledger and Known results as a stopped-store seed.
3. While stopped, change 32 distinct source files, fixing their previously failing tests. Restart, acknowledge its first disk pass, then edit one shared source before the first full listing. That single new edit reaches `newest.test.mjs` and all seven manual files. Make no further edit.
4. Observe every started tier and every result acknowledgement. Require the newest test in the first Edit tier, an accepted failure for its new bytes, accepted passing results for all 32 older files, and no cancelled/crashed result batch.
5. Require the seven manual files still queued and noncurrent; call the engine operation behind `squeal run browser`; require their seven accepted results and all 40 files current.

On each Node version the output was:

```text
first=Edit tier containing newest.test.mjs and three older fillers
accepted=33, complete_batches=2, manual_queued=7
after_request accepted_manual=7, current=40/40
```

Thus the newest test starts in the first tier, not after the catch-up queue. Spare places can contain older work, as accepted in the earlier review. The seven manual files intentionally receive no automatic result; every automatic file completes, and every manual file completes when requested. A user reaches this state with the configuration above, changes made while Squeal was stopped, a restart and an edit of a source shared with the manual check. It requires no special flags or live-pool manipulation.

The invariant is at `squeal-scheduler/src/lib.rs:347`: `due` includes only ready entries outside groups. Both fast selection and `runs.rs:87` cancellation use it. Changing older-work rank cannot turn a manual-group file into a waiting fast edit. `squeal-engine/src/assembly/earlier.rs:42` also returns for a group before marking it older, so ordinary group-file ordering does not acquire the new startup rank.

Requested groups still use the common `next_asked` selector in `asked.rs:101` for both admission and room-making; the rebased change does not replace it. The scheduler suite includes the B1/B2 repairs, three-lost-start isolation, claimed/unavailable/dependent groups, default-size queues and randomized progress cases. The new older-work and named-wait probes exercise their interaction. Fair-turn tests and both-Node engine cases also pass: a steady stream of fresh edits still leaves the fifth tier to eligible older work; quiet, unavailable-host and named-priority constraints retain their documented scope. No new queue-depth-independent wall-clock promise is inferred.

## Row 559: the new base retains the completion fences

**Read in source and checked by focused tests.** The new completion comparison is reached only after `complete` calls `completion_moved` (`assembly/writer.rs:281`). A disturbed full observation returns before `stands_keyed`, retains the deferred work and takes row 573's bounded pause. An old index is not evidence that the failed observation succeeded. `stands_keyed` additionally requires settled/current inventory, unchanged ledger capability, no native rediscovery, no tentative or omitted inventory and complete remote-key evidence. Otherwise it takes the former full-key path.

The exact-head `look_again::` tests pass on both Nodes for active runs, runs ending during a disturbed look, comparison refusal and exhaustion/recovery. The `twice::` tests pass on both Nodes while edits, restored-mtime writes, imported/glob inputs and installs move during the inventory acknowledgement window. The declared-membership repair is present unchanged: `Keying::stands` first compares the raw Git names saved by the key step (`keying/policy.rs:69`), so a new declared file forces rekeying. The four keying unit cases include that comparison and the one-sample `.git` regression. The earlier red proof and its repair were not re-prosecuted.

Graph reuse (`keying/reads/memo.rs:24`) still requires equal complete import vectors for the same test reference. It reuses packed representation, not a file key, selected inputs or result currentness. Route policy cells still live for one `refresh_routes` invocation and one runner part (`assembly/remote/mod.rs:293`); actual dispatch retains its separate policy read. No policy cell survives into a later request. The 21 glob cases, 45 remote-lane cases and group/paired-completion cases pass with the rebased code.

Row 571's image/digest/consumer implementation is unchanged by both groups. Result acceptance, selected-input observation and result-write acknowledgement remain separate from the packed graph and shortcut. The hook-read suite passes all 15 cases on this composition, including fresh failure/withdrawal, queued holds, paired settlement, large walks and the Tool-only foreign-walk allowance. This verifies the exercised consumer boundaries, not the large-store timing target or a measured number of hooks until delivery.

No new store shape, key encoding, runner protocol, installer, machine-control or rollback operation is introduced by this range. The caches and startup rank are memory-only. The previous rollback/format conclusions stand; no installed rollback experiment was repeated.

## Limits and handoff

`gh run list --repo hearsay-tools/squeal --commit 9fe323be4b92532a452f11ac0dd23fafb76cdebf --json databaseId,name,status,conclusion,headSha,url --limit 15` returned `[]` at final inspection. Exact-head CI is unavailable, not passed. The parent is running CI on the larger stack at `c6ec0c3c29`; that different SHA is not substituted for either verdict's CI. Stamped candidates still need their own exact-head checks.

The parent confirmed no benchmark exists for the rebased inputs. Benchmark evidence is unavailable. Relevant functional inputs are base `090f362764` and final head `9fe323be4b`, with the row-560 intermediate at `2f1ae42d6c`. No elapsed-time, large-repository RSS, stable-versus-beta performance or hook-delivery latency claim is made. The few ignored host/timing tests remain ignored as counted above.

Only this findings file is committed. No push or board edit.
