PASS a58efe197f109949032062a27017e76e77d1c553

What was not tested: full-suite CI, release/rollback, macOS, performance limits, and live stores. Author report and benchmark not read; speed is outside this review. The author report did not yet exist when this review finished; the coordinator identified paired speed run [52429991087](https://github.com/hearsay-tools/squeal/actions/runs/52429991087) as still pending and instructed this review to settle independently. This is not a speed or release approval.

## Scope and verdict

Independent review of row 032-1110 part 4, base `acb98be80cde3c0bfd7cff693e629c79e04c4b87` to head `a58efe197f109949032062a27017e76e77d1c553`. Initial `git rev-parse HEAD` matched the head; initial tree was clean. Every git invocation used `GIT_NO_REPLACE_OBJECTS=1`.

**Zero proven blockers.** No wrong current/stale/unknown/pending result, lost or doubled alert, crash, damage, or sibling mutation was reproduced. The one surviving mutation is an equivalent guard relaxation in the tested no-removal/no-retention domain. No product code was repaired. This commit contains this findings file alone; disposable probe code remains on `cez/60735288-rev-verified-probes`.

The review recorded its possible invariant failures before reading the candidate tests. Independent source findings and completed A/B/C results were recorded before attempting to read the author report. The coordinator confirmed that report was absent and explicitly waived waiting for it.

## Verification on the exact head

Dependencies were already installed by Squawk (`pnpm install --frozen-lockfile`, reported 1 s); local setup was not repeated. All heavy runs used GitHub Actions through `rust.yml` on the reviewer probe branch. Each verification job checked out the pinned head, asserted its SHA and clean tree, and used `pipefail`. Probe mutations asserted their replacement and restoration. Cargo results required actual nonzero `test result` output, not job colours or compiler exits.

Raw logs: [Node 22.19.0](https://github.com/hearsay-tools/squeal/actions/runs/52430626940/job/162188901641), [Node 26.13.0](https://github.com/hearsay-tools/squeal/actions/runs/52430626940/job/162188901330). These jobs used clean exact-head checkouts, although the workflow itself lives on the probe commit.

| Command | Node 22.19.0 | Node 26.13.0 |
| --- | --- | --- |
| `pnpm install --frozen-lockfile` | completed | completed |
| `pnpm run lint` | 5,668 files; 7 warnings, 2 infos; no fixes | same counts; no fixes |
| `pnpm run typecheck` | exit 0 | exit 0 |
| `pnpm run build`, then `git diff --exit-code` | exit 0; no tracked drift | exit 0; no tracked drift |
| `cargo fmt --check` | exit 0 | exit 0 |
| `cargo clippy --locked --features squeal-daemon/dev-harness --all-targets -- -D warnings` | exit 0 | exit 0 |
| `cargo build --locked -p squeal-cli` | completed | completed |
| `cargo test --locked -p squeal-daemon --features dev-harness --lib results::inventory::tests::first:: -- --nocapture` | 3 passed; 1 ignored | 3 passed; 1 ignored |
| Same Cargo invocation, filter `results::inventory::tests::first::sequences::`, arguments `--ignored --nocapture` | 1 passed; 104.03 s | 1 passed; 140.59 s |
| `cargo test --locked -p squeal-daemon --features dev-harness --test store_and_engine journal::growth:: -- --ignored --nocapture --test-threads=1` | 4 passed; 12.00 s | 4 passed; 15.25 s |

Both `SQUEAL_NODE` and `SQUEAL_PEER_NODE` named the matrix runtime. Each side ran eight focused tests, including the branch's own 20,000-sequence test. That test is separate from independent run A.

The first invocation omitted `dev-harness` and emitted four compile errors in existing feature-gated test modules before running any test. It is **unverified**, not a pass and not a finding against this range. Corrected invocations above have actual test results. No full local suite was run. At initial inspection the only available exact-head CI run was the successful private-material check; full-suite CI remains unverified.

Squeal's initial coverage was 1,488 current of 2,959 test files. `squeal checks` reported the default tests group, with no Rust coverage and no typecheck/build coverage. Its affected TypeScript check caught up without a new test failure during probe development. Probe-only Python complexity exceeded the local threshold; those disposable files are absent from this findings branch. Final affected status is recorded below.

## A. Independent random states and sequences

[Raw job log and artifact](https://github.com/hearsay-tools/squeal/actions/runs/52431833145/job/162193009321). Probe source: `aea48d89dd358fa4f8491eec16ce5c60702a20a3`, `review-probes/independent_a.rs`. The production algorithms are the pinned head's full and short functions. A probe-only unit module and rusqlite `backup` feature expose them for comparison; this is differential probe evidence, not an unmodified-tree gate.

The author's generator limits were identified first: fixed seven-file/two-worktree seed; mutations concentrated on four app file names; initial tests only; restricted outcomes/derived cells; comparisons of three tables plus aggregate writes. It does exercise foreign connections, restarts, inheritance, imports and damaged summaries. The independent generator does not claim those are missing.

Independent A uses three worktrees and five project identities for Vitest, node:test, Jest, pytest and a group; ten files per worktree; test/file/lint/setup kinds; missing-membership states; pass/fail/skip/unknown; NULL, queued, running, malformed and empty pending values; random initial validity, provenance, durations and locations; high check IDs; valid, absent, malformed and subsequently damaged witnesses; lost producer runs; NULL-to-key restoration, demand movement, late results and separately committed second-connection changes.

For every comparison it copies the same source database with SQLite backup, runs full `reclassify` on the copy and actual `reclassify_partial` on the source, then compares every column of every table. This is all 31 declared store tables, `sqlite_sequence`, and an added `review_audit` table. The audit trigger records each updated check's old/new validity and pending phase. It detects wrong or missing trigger firings, including no-op updates. Total SQLite change counts are also equal. Random marker tokens are compared as unchanged versus changed relative to the same starting token; independent random nonce bytes and intra-transaction update order are not treated as semantic differences. No timestamp, provenance, ordinary meta or history column is masked.

Raw output:

```text
A RESULT random_states=20000 sequences=20000 comparisons=160000 short_path_calls=160000 nonnull_key_calls=139649 all_null_calls=20351 copies=160000
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 1143 filtered out; finished in 1451.82s
```

Each sequence has its initial comparison and seven subsequent comparisons. **All 20,000 sequences execute the short function and all 20,000 contain comparisons with surviving non-NULL keys.** The 139,649 and 20,351 counts are calls, not sequences.

Whole-inventory cases: the complete ten-file root membership is seeded and never removed by any sequence operation. No adoption/retained-file operation occurs, and full classification receives an empty removed list. In particular, the final comparison of each of the **20,000 sequences** is a whole-inventory state with the same complete membership, no removed or retained files, and a restored non-NULL key. These 20,000 cases agree in all 33 tables too. This count follows from the executed fixed loop and membership-preserving operations; it is not an extra unrun test. The classifier has no partial flag, so the same transaction states establish equivalence for whole inventories in this domain.

Two discarded setup attempts produced no comparison result: one generated a failed result without its required failure-text record; another tried to seed run history through the existing writer using very large check IDs. Final A retains those large IDs in raw adversarial states but seeds its valid run evidence using ordinary IDs. Neither setup failure is presented as a candidate fault. A compares post-write table contents; it does not prove arbitrary third-party triggers' intermediate statement-order semantics.

## B. Real daemon, real store and plain runner oracle

The fixture contains 64 actual Vitest files across projects alpha/bravo and one explicit node:test group. Each round runs the plain Vitest JSON and node:test TAP oracle, checks all 65 stored test outcomes and shared results at the current file keys, and checks delivery. No manual `run`, retry or named status wait creates edit demand. Hooks and the actual daemon observe edits. There are broken/fixed tests, shared-source changes, a branch switch, two restarts, an actively running test stopped before restart, and five pairs of edits 100 ms apart.

**Shipping control**, exact base/head binaries: [raw log](https://github.com/hearsay-tools/squeal/actions/runs/52431322962/job/162191287726). Base 40 rounds, head 40 rounds, 2,600 per-file oracle comparisons each, zero errors. Each side delivers 20 failures and 20 fixes exactly once. Selected status counts match in every paired round. This run has no call counter, so its short-path execution is unknown and it is a control only.

**Instrumented coverage proof**: [raw log and artifact](https://github.com/hearsay-tools/squeal/actions/runs/52432490725/job/162195268774), probe source `f36a6a502843050d64fe9bfa36a542a2ea860dad`.

Both builds use probe-only `whole_listing=2` and `long_listing=0`; each round adds an untracked source beside the named edit to require broad withdrawal. Only head has a call-site append after successful `reclassify_partial`, recording revision, NULL-key rows and keyed rows. The trace destination comes from the registered worktree environment, not the detached daemon's ambient environment. These modifications and the trace are disclosed; they are not claimed as an unmodified shipping build.

```text
B EXERCISE base rounds 0 with_keyed 0
B EXERCISE head rounds 30 with_keyed 30
test result: ok. B base=40 head=40 rounds; errors=0; per-round files=65
```

Head executes **31 successful short-way calls in 30/40 rounds**, exceeding the requested 20-round target. Thirty calls have 64 NULL-key rows and one keyed row; one has 62 NULL-key rows and three keyed rows. All 30 exercised rounds have surviving keys. The ten other head rounds are reported as controls. Base has no new call site, so its counter is zero by construction.

Both sides again complete 40 rounds and 2,600 per-file oracle comparisons. Each delivers 20 failures and 20 fixes exactly once. All recorded counts agree each round: `counts`, `knownFailureCounts`, `testFilesWithoutChecks`, `testFilesListed`, `fileLevelCounts`, `testFileCounts`, `testFilesByPhase`, `testsByPhase` and `runsOpen` (plus optional phase fields if present). Settled states have 130 current checks, no pending/stale/unknown checks, and alternating zero/one current failures. The same branch, stop, restart and rapid-edit cases run on both sides. A one-time initial B setup assumption expected 65 checks instead of 130 test/file checks; that discarded run reached zero comparison rounds and was corrected as probe setup only.

## C. Seven asserted mutations

[Raw logs, named failures and JSON artifact](https://github.com/hearsay-tools/squeal/actions/runs/52430626940/job/162188901777). All three unit-test controls and the four-test journal-growth control passed first. Every source replacement was unique, asserted and restored. Every kill has a named `FAILED` test and an actual failed test-result line. **Six killed, one equivalent survivor, zero invalid executions.**

Names below are under `results::inventory::tests::first::` unless stated otherwise.

| Mutation | Observed branch test |
| --- | --- |
| Skip the bulk UPDATE | `a_withdrawn_key_keeps_debt_but_never_proves_a_result` fails |
| Treat NULL as current | same test fails |
| Drop pending precedence | same test fails |
| Drop unknown case | `every_surviving_key_needs_its_own_witness` fails |
| Omit keyed `idle.js` | same test fails |
| Omit state worktree scope | `a_withdrawn_key_keeps_debt_but_never_proves_a_result` fails, including sibling differences |
| Allow the short way for whole inventories | all four `journal::growth::` tests pass |

The survivor removes only `partial &&` from the new branch; it preserves `known`, empty retained files and empty removed files. It does not remove delisting handling. For this domain full and short classification have the same durable effect regardless of whether the listing is partial: A's 20,000 complete-membership final states establish that experimentally. **Proven observation, non-blocking equivalent mutation note**, not a claim that seven mutants were killed. The coordinator explicitly accepted this interpretation after asking for the whole-inventory count. No artificial failing assertion was added.

## Invariants and what fits

1. **NULL keys cannot establish currency.** `results/mod.rs:244` requires a non-NULL result equal to the current key. At NULL, pending takes precedence, then unknown outcome, else stale. The new SQL expresses exactly that partition and changes only validity/pending phase. A verifies every column and write/trigger footprint.
2. **Skipped evidence has no durable repair side effect.** `results/history.rs:37-158` reads witnesses/runs/state cells and updates only local digest and witness caches. Full `visit` writes derived validity/pending state; it does not repair malformed evidence, forget history, change provenance, or publish a durable epoch flag. Both paths still execute runners metadata reconciliation (`inventory.rs:138`). Fewer cached NULL-file images and dev/test counters are not currency authority.
3. **Verified remains sufficient for later narrow saves.** `writer/transaction.rs:133-136` supplies it only from a current writer epoch. `test_news/cache.rs:462-464` retires the old image before marking the root verified. NULL-to-key movement marks the file dirty (`inventory/mod.rs:178-186`) and rechecks its evidence. Other connections invalidate the epoch through observer/writer data-version samples (`writer/transaction.rs:365-403`); arbitrary writes and Worktree effects also revoke it. Damaged skipped NULL-key evidence cannot later promote a keyed result without a visit.
4. **The caller preserves its fallback conditions.** Replacement, shared publication and adoption precede the guard (`journal/batch.rs:146-172`). Shared growth not known to the engine, retained results, removals and whole-inventory paths retain the full classifier. Partial membership can preserve older keys, but every non-NULL key still goes through the same evidence visitor, across all projects, runners and groups. Empty bootstrap still reconciles runners. States without file membership and lint/setup kinds are skipped identically. Both key and state worktree predicates remain in the bulk UPDATE.
5. **Trigger and sibling boundaries match.** Actual known-state UPDATE triggers move the state marker; birth marks are insert/delete only. Both implementations avoid no-op writes, retain observed timestamps/history columns, and affect the intended worktree only. A tests the real schema plus per-row updates and independently committed second-connection changes. B tests actual status and notification consumers.

## Inputs for the coordinator

No fix wave is required by these findings. Keep the guard and existing full fallback for retained/removed files; always recheck all surviving keyed files. A future narrow save must continue marking NULL-to-key movements dirty, and external-writer fencing must stay intact. The equivalent mutation note authorizes no product expansion. Speed, formal benchmark results and exact-release full CI remain separate coordinator evidence.

Final affected-status command: `~/.codex/plugins/data/squeal-hearsay/bin/squeal status --wait 60000 docs/specifications/032-rust-core/reviews/row-1110-verified.md`. Actual output at revision 18: `No verdict: no test file's closure holds docs/specifications/032-rust-core/reviews/row-1110-verified.md.` Worktree snapshot: `known failures 0; not current: 153 of 2959 test files (1 running, 152 unknown), 16 tests (16 running)`. Exit 3 means no affected test selects this documentation file. These global pending/unknown checks are not claimed passed; focused Rust evidence comes from the explicit Actions runs above.
