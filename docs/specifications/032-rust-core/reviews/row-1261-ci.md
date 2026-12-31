# Row 032-1261: CI import and reuse

PASS `8d0cc6466d93cf2ffe3b5f5e44aa417ba9e535b3`. 0 open blockers, 1 repaired, 0 should-fix, 1 nit. Spec 018 D3, D11 and D14, spec 032 D15. The repair restores a single view of current failures. The new comparison skips the 40 unchanged files on all ten edits, without skipping a changed dependency list in the cases below.

## Verification

`export GIT_NO_REPLACE_OBJECTS=1`. The assigned checkout started at `d9324486e7`, not the requested head. Switched a clean review branch to `fe90a72131`, then fast-forwarded through `3cbb0f810d` to the repair. `git rev-parse HEAD` matched the full remote head above; `git status --short` was empty. Base `e6b193722ba68d9a1725c12d48eca93bfcf4ff0f`. The intervening beta.261 stamp `4d97584036` is outside the CI review.

GitHub Actions, Ubuntu 24.04. Each probe checked out and verified the stated commit, not the probe tree. `cargo build --locked -p squeal-ci`, `rustc --edition=2024` against Cargo's reported libraries, external drivers and generated data only. No local builds or tests.

- Run `52940783819`: `pnpm install --frozen-lockfile` on the runner; `pnpm run lint` (`Checked 5680 files`, 16 warnings, 2 infos), `pnpm run typecheck`, `pnpm run build`: each exit 0. `git status --short`: empty.
- Run `52940646110`: `cargo test --locked -p squeal-ci --test ci ci::transfer::`: `16 passed; 0 failed`, 53 filtered out, including passes for the new handoff and moved-list tests.
- `gh run list -R hearsay-tools/squeal --commit <head>`: Private material `52939740950` and `52939724919` succeeded. Rust parity `52939743613` and Rust `52939739874` still running at review. No full-suite verdict.

- `squeal checks` and `squeal status --wait 60000 <11 changed paths>`: revision 3, `8d0cc646 + 0`, no affected verdict. The remote refused listing because installed dependencies differ. No Rust coverage inferred from silence.
- Probe `52940070276` (`4ec1e6240e`): both paired comparisons below passed. The job failed separately: my transaction probe expected an integer where the binding returned a nonzero integer, and Cargo refused two positional test filters. Corrected checks reported separately. An earlier probe `52937516872` compared the first change after correcting the initial Cargo artifact path.

### Paired imports

`SQUEAL_TEST_NOW_MS=100 python3 -u "$TMPDIR/run.py"`. Identical copies of a WAL store and gzip export per pair, frozen store schema. Compared each table by all declared columns, including refusal reasons, provenance, keys, known states, transitions and original map text. For trigger nonces `closure-writes` and `states-marker.*`, compared presence, change from the seed and 16-hex shape instead of requiring two random draws to match. Compared direct import counts and checked dry runs against the untouched seed.

- `MATCH`: 36 queued, 29 direct, 3 dry. 69,184 rekeys, 594 `list` and 64 `commit` refusals across the paired scenarios, counted on one side. Seeds 126100 to 126123: four projects, five possible holders including unregistered ones, file and test checks, current, stale, pending and missing rows, local observations and held keys. Both directions of absent files, same names across projects, quotes, spaces, case pairs, composed and decomposed accents, CJK and emoji. The 33,001-file export stored 33,001 results on each path. The file query binds three parameters regardless of file count.
- Empty export: zero results, no startup entries. Startup-only: a current state outside the export blocked `unit` but not `web`. A foreign repository label and unavailable commit stored 32 results per path at exported keys, not local rekeys. The label is provenance, not a repository check. `take.rs:204` still checks the ref commit before transfer. No network fetch simulated here.
- Separate WAL connections committed between `protected` plus `prepare` and `BEGIN IMMEDIATE`. A local or new peer failure, an edit invalidating a current state, a map change and a newly held result key each took two attempts on both sides. A declined attempt wrote zero rows. The current failure stayed at the local key and a held result was not replaced. A different file becoming current cost two attempts on base, one on candidate, with identical final tables. Startup-only took one on both.
- Fault controls, not product outcomes: feeding the fresh protected set alongside deliberately stale prepared maps admitted a pass at a rekey the clean run refused. The comparator caught `import_files`, `import_rekeys`, `meta` and `results`. Overwriting only the late failure with a pass in a copy tripped `results` alone.

### Query plans and cost

Bundled SQLite 3.55.0, dev profile, identical generated stores with 20,000 checks across 12 holders, 240,000 states, half current. Export of 64 files with both protected and unprotected entries, one startup project. Five samples per side, medians in milliseconds. Reader measures protection only. Writer measures from acquiring `BEGIN IMMEDIATE` through `Upload::begin` and rollback, not queueing, proof or result batches.

| Cost | Base | Candidate |
| --- | ---: | ---: |
| Reader | 49.587 | 0.826 |
| Under write lock | 51.172 | 0.982 |

`EXPLAIN QUERY PLAN` on the source SQL: base `SCAN s`, check rowid lookup and `USE TEMP B-TREE FOR DISTINCT`. Candidate seeks the first and successive holders with covering `sqlite_autoindex_known_states_1` (`worktree_id>?`). It searches `sqlite_autoindex_checks_1` by project and path, by project alone for startup, then `sqlite_autoindex_known_states_1` by worktree and check. Scans are of the recursive holder list and `json_each`, not all states. A startup project with no current match can still walk its checks. This is not a measurement of a live store or the release benchmark (beta rules, process 6d).

### Which files get taken again

`SQUEAL_TEST_NOW_MS=100 python3 -u "$TMPDIR/move.py"`. Eighteen paired changes. Start from an actual upload. Read `import_rekeys`, apply the base's bare-list expression from the private `Work::relisted` or candidate `transfer::moved`, then call `relisted` and `Upload` through proof, write and finish for nonempty selections. Check stored list digest, key, refusal and result against an independent reconstruction. These are counts of nonempty transfer calls and files proved, not network requests or a timed daemon run.

- Both took one file for a new or removed import, additional or replaced observation, empty array, deleted observation map, a newly available list, and removal or restoration of a required export input. Losing the required input refused `list`; restoring it rekeyed. The **first** observation outside the imports was missed on base (0, stored key no longer matched the new list), caught on head (1, matched).
- Head took none for an unchanged union: the file alone, implicit or explicit self, duplicates, reordering and paths switching between imported and observed. A missing own list waited. The file itself always contributed. Changing the blob id for each member separately, including the test file, produced no result at that changed key. The proof stays at the export commit; editing bytes alone does not require reimport.
- In a negative control I discarded the selection after replacing `run.json` with `é.json`. The stored digest still began `dfcad282`, expected `8a1ea75d`, and the key also differed. The clean selection took the file and matched.

Forty imported files each read `run.json` outside their imports. Another file alternated `old.js` and `new.js` ten times, excluding the initial load:

| Mover | Base calls / files | Head calls / files |
| --- | ---: | ---: |
| Outside export | 10 / 400 | 0 / 0 |
| Inside export | 10 / 410 | 10 / 10 |

## B1 (proven, repaired): a handoff lost continuous protection

Before repair: `rust/crates/squeal-ci/src/transfer/lists.rs:76-82` and `transfer/mod.rs:139-147`. The direct `squeal import` path (`squeal-cli/src/transfer/mod.rs:190-218`, `squeal-ci/src/transfer/repository.rs:92`) is available when the importing worktree has no live daemon, even though peers are running. A real, non-dry import ran the holder query and the per-file queries in autocommit. The pre-repair code could see a combination that never existed. This broke the row's same-result rule and the 032-1120 protection against moving a current failure's key.

1. In two identical WAL stores A holds a current failure on `unit/Case.ts`, with no runtime reads. Its stored closure contains only the file. The incoming pass also read `runtime.js`. B has no states yet.
2. In an external SQLite statement trace, pause `transfer::import_at` after enumerating holders, before its first `SELECT EXISTS`. On base pause after its single `DISTINCT`, before its first writer. On another connection commit B's current failure and held result key, then commit A becoming stale. A or B is current at **every** instant.
3. Resume. Runs `52938572615` on `fe90a72131` and `52939638596` on `3cbb0f810d`: base `observed: 0, rekeyed: 0`, `refused='list'`, pass only at the exported key. Candidate `observed: 1, rekeyed: 1`, no refusal. It adds `runtime.js` and places the pass at a new local key. `meta`, `import_rekeys`, `import_files` and `results` differ. The original failure row still exists. This is a wrong local placement, not an update of that row.

**Re-review.** `lists.rs:79-94` opens a read transaction only in autocommit. The first read pins the snapshot through the last path; the reader ends before the writer starts. Verified `probe.rs` and `run.py` in `7b4fbe38e8` unchanged from my handoff probe. Read run `52939834146` directly: base and repair both `observed: 0, rekeyed: 0`, `('list', None)`, failure `de3786db…`, exported pass `159da004…`. Its later daemon fixture failed during `start` on both sides (no worktree Node executable). The raw comparator still named `results`.

Run `52940646110` (`af3242fc29`), same handoff with a column comparison ordered by check id and key: `column comparison fail {}`. Only `recorded_at` and `last_used_at` differed on the pass, both by 38,488 ms. These are the two `clock()` values written by `transfer/rows.rs` from the same batch time. The driver fixes the import option time but not the process clock in this case. No other column or table differed.

For the daemon control I set `SQUEAL_RUNNER_HOST` to the committed bundle for the out-of-tree Cargo build. A two-file node:test donor passed and exported. While direct import was paused in a third worktree, B ran and failed and A removed the test. On both versions B retained the failure: `status x.test.mjs`, then `status --wait 20000 x.test.mjs` after restart, then a forced run each exited 1. This is a control: node:test recorded the file itself in the map, unlike the missing entry in B1. The proof of B1 is the paired store, not a wrong CLI verdict.

`52940783819`, external `headtxn`: set SQLite length limit to 4,096 bytes and bind an 8,000-byte second path. The statement trace counted one file query before `TooBig` (18). With no outer transaction, autocommit was true after both success and error. Inside `BEGIN IMMEDIATE` the probe saw the uncommitted second failure before and after the error, and autocommit remained false. Caller rollback left one protected file, caller commit left two. Both returned to autocommit. `fresh writer ok`.

## Nit N1 (proven): unrelated-file assertion cannot distinguish the base plan

`rust/crates/squeal-ci/tests/ci/transfer/admission.rs:107,132-137`: check 4 is current already, and check 5 is current in `b` before `d` gets it. Neither changes the old distinct file set. Start 4 stale or add a new unrelated file. The independent `other.sql` case changes membership and actually distinguishes two attempts from one.

## What fits and what remains unverified

- Preserve the reader's `protected` then `prepare` on one snapshot (`registration/shared/take.rs:170-174`). `Upload::begin` checks freshness inside the writer before any map write. The plan gets up to three attempts. Startup still checks the entire project inside the writer, not only exported paths. The dry run uses its existing transaction. Direct imports now match the base snapshot rule; neither version guarantees a recheck for a state first appearing **after** that direct snapshot.
- `transfer/lists/declared.rs` now shares `whole` with proof. Both use `observed`, not the extra provenance maps, and `rows::list_hash`. `take.rs:94-124` still skips refusals other than `list` and `unlisted` and does not start a partial import from a fallback identity. No wire or schema change.
- The relist probe begins when comparison runs. It does not establish when an observation alone wakes a running daemon. The unchanged `served` shortcut (`take.rs:126-138`, `analysis/walks.rs:149-156`) compares own lists, not stored observations. I did not simulate remote publication, invalid map encodings or slot exhaustion. Keep the two-connection handoff and changed-list controls for future changes.
