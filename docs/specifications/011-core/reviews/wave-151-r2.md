# Wave 151 re-review: rows 011-489 and 011-490

## Verification

Pinned candidate `cand/011-489-0.1.758`: `66dc236de19717c52a843102f3ba0cfe3b95604b`. `git rev-parse HEAD` matched; `git status --short` was empty during checks. This re-review covers `041977d130..66dc236de1`: repair `85aeb1bc1d`, spec/status `ffc516b5d0`, rebuilt bundles `8543dde974`, and the version-sensitive list entry `66dc236de1`. It is bounded by B1, B2 and N1 in `wave-151.md`; the original review's other conclusions stand.

Commands and actual results, 2026-12-05:

| Command | Result |
| --- | --- |
| `pnpm install --frozen-lockfile` | Exit 0; lockfile up to date; 32 ms |
| `pnpm run lint` | Exit 0; 4,904 files checked; 3 warnings and 2 infos in unchanged files |
| `pnpm run typecheck` | Exit 0 |
| Targeted command below, Node 26.13.0 | 6 files, 30 tests passed; 15.31 s |
| Same command, Node 22.19.0 | 6 files, 30 tests passed; 14.81 s |

The independent test runs and source substitutions used a disposable boat.dev sandbox:

```sh
timeout 180s pnpm exec vitest run \
  test/scheduler/borrowed-list-provenance.test.ts \
  test/scheduler/proven-walks-rule.test.ts \
  test/scheduler/borrowed-list-moved-key.test.ts \
  test/scheduler/borrowed-list-node-test.test.ts \
  test/harness/work-per-call.test.ts \
  test/version-sensitive.test.ts --maxWorkers=2
```

Squeal, using `~/.codex/plugins/data/squeal-hearsay/bin/squeal status --wait 60000` with those six paths, reported at revision 4, `66dc236d + 0`: **6 test files, each with a current result, no known failures**, after 39.8 s. Worktree-wide it reported **1 known failure**, the latency check discussed below, and 628 of 2,645 files not current. This is not full-suite evidence.

Exact-candidate [CI 47535811609](https://github.com/hearsay-tools/squeal/actions/runs/47535811609) was still in progress at filing. Node 26's version-sensitive job passed; Node 24's lint/typecheck/version-sensitive job and all six Node 22 shards were pending: full-suite CI is **unverified**. [Private material 47535811534](https://github.com/hearsay-tools/squeal/actions/runs/47535811534) passed. No paired benchmark for this repaired candidate is recorded in the row notes or trend: performance remains **unverified**, nonblocking. No full suite or `pnpm run build` ran. Bundle rebuild reproducibility is unverified; the hook work test builds its own disposable fixture as designed.

## Verdict: PASS

Zero blockers. B1 and B2 are closed for the demonstrated production paths. N1 is fixed. Two nonblocking notes remain: legacy writer/timestamp reuse, and an observed latency failure whose attribution to this wave is unverified.

Inputs: the first review; the repair diff and its regression tests; updated C3/C7 and status amendment; the wave briefs and both row notes. No live Squawk store was opened, and no commands ran in its worktrees.

## B1 closed: invalidate proof when the list is rewritten

`revision.ts:418` captures each list's timestamp once and supplies the same writer/time to both `test_files` and `recordImportGraph`, inside the existing transaction. `recordImportGraph` initially marks every written list walkless and removes that mark only when it has a keyed walk to record. Its early return now accounts for walkless writes. `writeListWalks` deletes their prior records, including equal-path writes with an unchanged key, timestamp or writer.

`list-walks.ts:139` joins the record against the current list's writer, timestamp and path JSON. An older release need not know the new table: its different writer or timestamp prevents the stale record from matching. The committed older-connection test prepares its `test_files` write before another connection creates the table, then successfully uses that connection afterwards; the new reader refuses the rewritten list. A trust instance constructed before the table appears continues to refuse conservatively.

All production list writers were traced again with `rg` over `closure_paths` and `testFiles.put`:

| Writer | Result |
| --- | --- |
| Bootstrap/retry resolution and refinement through `storeClosures` | A supplied walk records its identity; no walk deletes the old proof. Changed-meanwhile walks excluded by `bindWalks` take the deletion path. |
| Run-observed growth in `endRecord`, proven-miss reuse in `unprovenWalks`, and cache-served closures | Their walkless `storeClosures` writes now delete proof, even for equal contents. This can cause another walk later, but cannot borrow a proof. |
| CI/shared imports through `transfer-rows.addClosures` | Inserts only when `test_files` has no row. Its writer is `import:<id>`; provenance writers are worktree IDs, 16 hex characters. A stale record left by removal cannot match the imported reinsert, even at the same timestamp. |
| Earlier-release daemon | Different worktrees have different writer IDs; a sequential rewrite by the same worktree has a later timestamp under normal clock progression. The clock-reuse limitation is N2 below. |

There are no other production `test_files` write entrances. `test_file_closure_paths` is a separate cache table. Removing a list can leave an orphan proof row, but the join refuses it while the list is absent; a current reinsertion replaces/deletes its proof, and an imported reinsertion has the disjoint writer namespace above.

## B2 closed: verify the actual walk at the recorded key

`import-edges.ts:245` records SHA-256 over the writing walk's serialized `[path, static, dynamic]` entries. `proven-walks.ts:175` inflates the stored walk and checks that hash before decoding it for trust. `FileImports.sha1` remains outside this stored representation and outside keys.

`insertWalk` still keeps the first walk at a key. The equal-key symlink regression now refuses the second list when that first walk differs. Recording the same walk again remains valid. Hashing the inflated representation also avoids confusing a different compression encoding with different walk contents. No first-stored walk is overwritten and no existing reader's data changes.

The concurrent interleavings remain safe:

| Interleaving | Assessment |
| --- | --- |
| A and B write the same file concurrently | SQLite serializes the write transactions; the last commit supplies both list and proof, or a list without proof. Equal-key/different-walk conflicts now refuse through the hash check. |
| Reader gets A's list, then B commits before the provenance query | Different path JSON refuses. Equal JSON uses B's current, matching proof, or refuses if B wrote without one. |
| Reader gets A's record, then B commits/prunes before the walk read | A missing walk refuses; a different walk at that key fails its hash. |
| Reader decodes A's matching walk before a later prune | The already-read list and walk match; pruning cannot change those decoded bytes. |
| New writer records a walk without replacing the list | The existing prune retains the walk named by the list record. An older pruner may remove it; the new reader then refuses conservatively. |

No start-path read or await moved in this repair. `bootstrap.ts` is unchanged. The join and hash check run at the existing trust read, only when an absent listed path requires a writing walk. No hook caller or hook store call was added; the committed work-per-call limits pass unchanged on both Node versions. The node:test annotation and all previously reviewed walk consumers remain unchanged. `RunnerClosure.imports` now correctly documents complete node:test closures and their incomplete-closure exclusion, closing N1. Keys and adapter versions still need no change.

## The regressions discriminate

In the sandbox, retained the candidate's tests and replaced only `revision.ts`, `proven-walks.ts`, `import-edges.ts` and `list-walks.ts` with their `041977d130` versions. Ran:

```sh
timeout 180s pnpm exec vitest run \
  test/scheduler/borrowed-list-provenance.test.ts \
  test/scheduler/proven-walks-rule.test.ts -t 'B1|B2' --maxWorkers=2
```

Actual: **6 failed, 12 skipped**, 6.13 s, exit 1. All three new provenance cases and all three new rule cases fail. The scheduler case reaches its final required walk assertion: expected `[nt/test/n.test.mjs]`, received `[]`. The older-connection and symlink cases return `null` trust instead of `no-writer-walk`; the current walkless rule case retains the row it should delete. These are behavioral failures, not schema or collection failures. The same six cases pass with the repair. Candidate files were restored after the substitutions; the sandbox was disposable.

## Nonblocking notes

**N2, plausible production limitation: writer/time is not a unique write token.** Location: `src/core/store/list-walks.ts:142`; C7's claim that any later write ends a record needs the clock assumption stated. A disposable mutation of the current walkless rule test, making both writes `at=1, by=w`, passes: explicit deletion covers ordinary same-millisecond current writes. A separate mutation of the legacy raw-write case to `updatedAt=1, updatedBy=w` fails: the join accepts the old proof (`null` instead of `no-writer-walk`). Each run used `timeout 90s`, the single rule file, its specific test-name filter and `--maxWorkers=2`; one selected test each, 14 skipped.

The latter deliberately duplicates identity metadata. It is not a demonstrated production interleaving: the daemon singleton prevents two releases from serving one realpath concurrently, and separate worktrees have different IDs. Reaching it would require a same-path downgrade/reuse plus a repeated wall-clock timestamp, for example after clock rollback. I judge this residual acceptable for this repair and nonblocking. Suggested follow-up: qualify the legacy clock assumption; if rollback/downgrade collisions must be covered, invalidate proof at the database write boundary rather than treating wall time as a unique identity.

**N3, observed failure; regression attribution unverified: hook latency.** At the final pin, Squeal's current `test/harness/latency.test.ts:274` result is `post-tool-batch: expected 80 to be less than 80`. The coordinator separately observed 81 ms. Do not report this check as passing. `squeal why` also records an earlier post-tool-batch 80 ms failure followed by a pass at identical tracked inputs; W2's notes record the other hook's main/branch boundary flakes, 3/10 versus 3/9. Those observations support timing instability, not proof that this exact candidate meets the limit. Hook callers are unchanged and work counts pass, so this is not a proven regression from the repair and does not reopen a blocker. Keep the failed timing result visible; obtain paired performance evidence before claiming unchanged latency.

## Inputs for integration

No repair row is required by this re-review. Preserve the existing start/read/await order, transaction boundary and hook work budgets. Keep all six discriminating B1/B2 cases and the new version-sensitive entry. Release still needs passing full-suite CI for the exact release commit; current CI and the missing candidate benchmark are not green evidence. Retain N2's clock limitation and N3's timing uncertainty in any performance or compatibility claim.
