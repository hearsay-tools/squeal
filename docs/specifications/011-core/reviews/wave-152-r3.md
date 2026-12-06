# Wave 152, round 3 rebase review: PASS

Candidate `cand/0.1.764`, exact commit `9ddb69764a320906dd9d8e0f748c1ea7d7619d6d`. Rows 011-491/011-492, gh-353. Reviewed 2026-12-06.

## Verification

HEAD matched the requested commit. `git status --short` was empty before verification, after build, and after the probes. Only this report is committed. Commands below ran on the clean exact candidate. The task explicitly requested targeted manual runs; no full suite was run or requested.

| Command | Actual result |
| --- | --- |
| `git rev-parse HEAD`; `git status --short` | `9ddb69764a320906dd9d8e0f748c1ea7d7619d6d`; empty status. |
| `timeout 120s pnpm install --frozen-lockfile` | Exit 0. Lockfile up to date; resolution skipped. pnpm 12.15.0. |
| `timeout 120s pnpm run lint` | Exit 0. Checked 4924 files; no fixes; 3 warnings and 2 infos in unchanged files. |
| `timeout 120s pnpm run typecheck` | Exit 0, `tsrs --fast --noEmit`. |
| `timeout 120s pnpm run build` | Exit 0, including all five plugin builds. No tracked drift. |
| `timeout 120s pnpm exec vitest run test/cli/kept-selected.test.ts test/cli/status-wait-direct-promote.test.ts test/cli/status-wait-source-promote.test.ts test/store/write-markers.test.ts --maxWorkers=2 --testTimeout=60000 --hookTimeout=60000` | Node 26.13.0: 4 files, 31 tests passed, 4.74 s. |
| The preceding command with `PATH=$HOME/.nvm/versions/node/v22.19.0/bin:$PATH` | Node 22.19.0: 4 files, 31 tests passed, 5.52 s. SQLite experimental warnings only. |
| `timeout 90s pnpm exec vitest run --config "$probe_dir/vitest.config.mts" "$probe_dir/boundary.test.ts" --testTimeout=20000 --hookTimeout=20000` | Node 26.13.0: final independent boundary probe, 1 file, 6 tests passed, 2.51 s. One fork; fixed test version. |

`probe_dir` above denotes the task scratch directory outside the checkout, `~/projects/squeal/.ai/squawk/t/11e46e72/squeal-wave152-r3-uy3n3xe3`. No source or repository test was edited. An initial five-case probe passed; the final run added the cache-hit snapshot interleaving described below. There were no failing probe runs.

**Squeal, narrow current evidence; broader coverage unverified.** Used `~/.codex/plugins/data/squeal-hearsay/bin/squeal`. `squeal checks` listed the default edit-triggered test check, 2660 files; typecheck/build/e2e are outside coverage. `timeout 70s squeal status --wait 60000 test/cli/kept-selected.test.ts test/cli/status-wait-direct-promote.test.ts test/cli/status-wait-source-promote.test.ts test/store/write-markers.test.ts` returned exit 0 after 10.9 s: `Named test files at revision 75: no known failures; 4 test files, each with a current result`. The worktree had known failures 0; 1542 of 2660 test files were not current (4 running, 1537 queued, 1 unknown). Its revision line was `9ddb6976 + 2`, following build writes, so this daemon evidence is not an exact-clean-commit pass. The independent manual runs above provide that evidence. The registration's earlier bundle failure recovered as `FAIL -> PASS` at revision 73; the local exact-candidate build also left no drift.

**CI, unverified full-suite result.** Read `gh run list --commit 9ddb69764a320906dd9d8e0f748c1ea7d7619d6d --limit 5 --json databaseId,status,conclusion,name,url` and `gh run view 47589969608 --json status,conclusion,jobs`. [Private material, 47589969575](https://github.com/hearsay-tools/squeal/actions/runs/47589969575) passed. [CI, 47589969608](https://github.com/hearsay-tools/squeal/actions/runs/47589969608) remained in progress: Node 24, Node 26 and all six Node 22 shards were running at the last read. No full-suite pass is claimed.

## Verdict and scope

**PASS: 0 proven blockers, 0 plausible findings, 0 should-fix items, 0 nits.** The verification gaps above are unverified, not blockers.

Read `wave-152-r2.md` first. Its B1/B2/S1 closures stand. This review covers only the rebase overlap in `src/cli/wait/named.ts`, introduced by main 0.1.763's row 025-48 (`a6822dfe4e`): `reading = keptSelected.read(...)` now feeds both `countsOf` and row 011-491's `currentIds`. Supporting readers, marker triggers and tests were traced only to establish that boundary. Scheduler policy and the other settled round-2 findings were not reopened. The prior scheduler benchmark gap remains unverified and outside this overlap; no new benchmark was run.

The contract is 011 C4's 2026-12-06 amendment, `spec.md:166`: “a source path's direct-importer promotion ... counts only selected files without a current result against its cap of 50.”

## What fits, proven within the stated scope

### The marker covers every input that decides currentness

`named.ts:128` gives `currentIds` at `named.ts:229` the same local reading used for the poll's counts. `promotion.ts:33` applies `classOf(file.row, file.checks)` only. `classOf` reads the file key row's existence, key and pending mark, plus its checks' count and validity tally (`core/state/file-class.ts:203`). It does not derive currentness from heartbeat, revision number, run claims or promotion records.

`KeptSelected.read` keeps the selected key rows and state tallies only when the trusted marker and ordered selected ids match (`kept-selected.ts:52-60`). The states marker has INSERT/UPDATE/DELETE triggers on both `known_states` and `test_file_keys` (`core/store/write-markers.ts:62-84`). Their effects share the writer's transaction. Changes to check identities enter through state writes; the `checks` identity columns are not updated by repository writers. Its separate metadata update changes locations/templates, which `classOf` does not read. Missing markers or triggers force fresh rows. A selection change forces fresh rows too.

The repository tests verify trigger coverage, fallback, selection changes, a state write between polls and a writer between marker and row reads. The independent probe additionally compared cached and fresh `currentIds` after a key-only queue, a key-only release, a state-only stale update, a completed run and a key-row deletion. Every comparison matched. A current file becoming pending or stale stopped being skipped; an unlisted file did not become current.

### Reused rows still produce this poll's reading and promotion

The cache keeps rows, not a `Reading`: each call rebuilds the header and calls `readingOf` with this poll's files and `fixed` (`kept-selected.ts:58-60`). The instance belongs to one `namedPoll` and its fixed root. Each poll runs inside `withStatusStore`'s read transaction (`core/status/open.ts:149`, `cli/wait/wait.ts:281`). Reading the trusted marker therefore checks the rows against this transaction's snapshot. A concurrent commit after that read belongs to the next poll; it cannot change the snapshot halfway through classification.

Independent promotion recipe: seed 60 direct readers with stored closures and import walks, 55 current and 5 queued; arm the marker; invoke the same `namedPoll` in successive read transactions. Keep sync pending for two reads, then answer synced with the same ordered selection. Capture promotion and compare every kept reading's `currentIds` with a fresh `readSelected` inside its transaction. The first two reads reuse the identical key-row object but return different `Reading` objects; neither promotes. At the first ready read:

| Between the cached polls and readiness | Promoted files |
| --- | --- |
| No state/key write | Exactly the 5 queued readers; the ready poll still reuses the rows. |
| Queue one current reader using only its key row | Those 5 plus that reader. |
| Make one current reader stale using only its check state | Those 5 plus that reader. |
| Finish one queued reader | Exactly the remaining 4. |

Each sends one promotion, `wakeCatchUp: true`, `selected: 60`. Thus current readers consume no direct-promotion slots, and newly noncurrent readers are not omitted after cached polls.

A sixth probe warms the cache, then commits a queued reader's completion from a second connection immediately after the cache-hit marker value is read. Cached and fresh reads both still classify it pending in that transaction. The next transaction sees the moved marker and classifies it current. This specifically checks that cache reuse does not substitute another poll's observed state for the current snapshot.

## Inputs for the coordinator

No repair wave is required for this overlap. Preserve the shared local reading, marker coverage of both tables and the poll read transaction. The round-2 judgment covers the remaining candidate behavior. Require passing full-suite CI for the exact release commit before release; the pending CI and incomplete broad affected results above are not that evidence.
