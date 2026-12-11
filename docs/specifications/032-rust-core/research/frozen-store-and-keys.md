# Research: frozen-store-and-keys (spec 032)

Source read at `9793c268d6` (equal to `origin/main` on 2026-12-11). Node 26.13.0 (SQLite 3.54.0) ran the probes; Node 22.19.0 ships SQLite 3.50.4. Rust crate sources read from the local cargo registry: `serde_json` 1.0.151, `regex-syntax` 0.8.11. Probes: `probes/frozen-store-and-keys/` (throwaway; see its README). Live stores were opened read-only only.

## Questions answered

| # | Question | Answer in one line | Tag |
|---|---|---|---|
| 1 | Tables, pragmas, meta, files | 3 WAL stores at `user_version` 1, each with versioned V1 DDL plus additive tables, indexes and triggers created lazily with no version raise; live stores hold more than V1 and one column no source declares | read in source code; verified by experiment |
| 2 | Key byte layout | Six hashes, each `sha256` (or `sha1`) over `JSON.stringify` arrays or NUL-joined text with a version tag; reproduced byte-for-byte from the layout alone | verified by experiment |
| 3 | Golden vectors | JSONL under `test/contracts/`, written by a TS generator that reuses the validity harness's `key` cases, checked by Vitest (no drift) and Rust (same outputs) | inferred (design) |
| 4 | SQLite round trip | Rust writes nothing before cutover; a TS-generated schema snapshot and a logical dump are the contract | inferred (design) |
| 5 | Concurrency | A read-only connection on the live store is safe: 150 reads, 0 errors, p95 1.74 ms, while 56 commits landed | verified by experiment |
| 6 | Baseline movers | 6 additive tables, 2 indexes, `VIEW_ENCODING` 1 to 2, `COUNTER_VERSION` 5 to 6 since 2026-11-27; 025-58 adds `worktree_listing_views` and `VIEW_ENCODING` /6 on its branch | read in source code |

## 1. What is on disk

**Stores.** All three are WAL, `synchronous=NORMAL`, `auto_vacuum=INCREMENTAL` (2, set only on an empty file), page size 4096, UTF-8, `application_id` 0, `journal_size_limit` 64 MiB, `user_version` 1 (`src/core/store/open.ts:116-147`, `src/core/code/store/open.ts:74-88`, `src/core/lint/store/open.ts:92-105`). Every table is `STRICT`. Times are integer epoch ms, booleans 0/1, lists JSON text (`src/core/store/schema.ts:7-15`). Migrations: `MIGRATIONS[i]` moves `user_version` from i to i+1 under `BEGIN IMMEDIATE` (`schema.ts:207-268`). A newer `user_version` is refused (`open.ts:119-122`). Read-only openers require an exact version match (`open.ts:284-302`).

| Store | Versioned V1 tables (`path:line`) | Additive, made at open or on first write, no version raise |
|---|---|---|
| `store.sqlite` | `schema.ts:16-205`: meta, worktrees, revisions, file_hashes, test_files, test_file_keys, checks, failure_texts, results, checkpoints, runs, known_states, transitions, consumers, consumer_views | Indexes `STORE_INDEXES` (`schema.ts:234`, daemon open). Tables on first write: environments, worktree_environment_hashes (`environments.ts:22`); test_file_imports, environment_walks (`import-edges.ts:51`); test_file_closure_paths (`import-edges.ts:77`); test_file_list_walks, test_file_own_walks (`list-walks.ts:31,172`); test_file_list_package_views (`list-packages.ts:45`); request_covered_files + index (`covered-files.ts:25-36`); imports, import_files, import_exported_files (`imports.ts:32,61`); import_identities (`transfer-identities.ts:34`); import_rekeys (`transfer-rekeys.ts:29`). At daemon start (`daemon.ts:820-822`): state_born + 2 triggers (`state-born.ts:43,91`), 9 `squeal_marker_*` triggers (`write-markers.ts:74,111`) |
| `code.sqlite` | `code/store/schema.ts:28-116`: meta, counts, files, checks, states, transitions, views, coverage | `CODE_INDEXES` (`:150`), `CODE_TABLES` coverage_parts (`:191`); `CODE_RETIRED_INDEXES` states_by_blob dropped by prune (`:177`) |
| `lint.sqlite` | `lint/store/schema.ts:23-86`: meta, checks, results, states, transitions, views | `LINT_INDEXES` views_by_check (`:102`) |

Live dump (`dump-schema.mjs`, verified by experiment): this clone's `store.sqlite` holds every table above except the five `import*` tables and `test_file_closure_paths` (never written here). It also holds `checks.runner TEXT`, which no current source declares: 0.1.303 added it with `ALTER TABLE` (`887459f320`) and `3dcf148890` moved the record to a meta row, so stores opened by that release keep the column. **A reader must select by column name, tolerate extra columns, and treat a missing lazy table as empty.** No `lint.sqlite` exists in this clone; another clone's matched the source exactly.

**Encoded values whose encoding is a contract.**

| Column | Encoding | Source |
|---|---|---|
| `test_file_imports.imports`, `environment_walks.imports` | raw deflate (no zlib header) of JSON `[[path, static, dynamic], ...]`, unique by path | `import-edges.ts:122-129` |
| `test_file_closure_paths.paths` | raw deflate of JSON list of unique paths | `import-edges.ts:191` |
| `test_file_list_walks.walk_hash` | base64 sha256 of the inflated JSON | `list-walks.ts:60` |
| `test_file_own_walks.view`, `test_file_list_package_views.view` | base64 sha256 over `VIEW_ENCODING\0env\0installed\0` then `path\0hash-or-"-"\n` per path | `walk-view.ts:38-61` |
| `coverage.record`, `coverage_parts.part` | concatenated byte-aligned raw-deflate pieces of a JSON manifest; key `(result_key, COVERAGE_RECORD_VERSION=4)` | `code/coverage/parts.ts:10-23,90-106`, `writer.ts:314` |
| `environments.descriptor` | JSON `EnvironmentDescriptor`, insertion key order, `browser` optional | `environment-descriptor.ts:14-70` |
| `failure_texts.id` | sha256 hex of `JSON.stringify([summary, JSON.stringify(errors)])` | `repos/results.ts:178-197` |
| `counts.functions/errors`, `findings`, `added/removed`, `revisions.changes`, `runs.test_files` | JSON text | schema comments |

Deflate output bytes depend on the compressor; a Rust writer would produce different blobs for equal content (inferred). Readers only inflate, so reading is safe.

**meta rows.** 74 per-worktree families are registered with their owner in `WORKTREE_META_ROWS` (`src/core/types/store.ts:376`, key `prefix + worktreeId`). Shared families that feed keys: `observed.<project>`, `observedDirect.<project>`, `observedModules.<project>`, `globListings.<project>` (JSON map test path to sorted paths; `keys/observed.ts:18,29`, `modules.ts:7`, `glob-listings.ts:15`). Markers: `states-marker.<wt>` and `closure-writes` hold random hex rewritten by triggers on every `known_states`, `test_file_keys`, `test_files` write (`write-markers.ts:39-42`); `store.recovered`, `store.full-check` (`open.ts:76,83`).

**Files under `<commonDir>/squeal/`** (verified by listing, paths from source): `repository-id` (random hex, `daemon/scratch.ts:61-64`); `checkouts.lock` (`checkout/checkout.ts:53`); `runs/<uuid>/report.json` and runner log; `logs/daemon-<wt>.log`, `cli-<wt>.log`, `store-code.log`; `run-groups/<sha256(root)[:16]>.json` `{v:2,runs}` (`daemon/run-groups.ts:41-81`); `remote-bundles/*.bundle` and `bundle.lock.sqlite`; `store.sqlite.check-failed` fault mark (`store/mark.ts:122`); `locks/`: `<wt>.sqlite` daemon lock (empty DB, `journal_mode=delete`, held by `locking_mode=EXCLUSIVE` + `BEGIN EXCLUSIVE`, `daemon/lock.ts:84-108`), beside it `.starting`, `.spawned`, `.stopped` (JSON `{at,tree}`), `.stopped.lock` (`presence/marks.ts:34-57`); `waiter-<id>.sqlite` (`waiter-lock.ts:25`); `store-code.sqlite` store-process lock (`store-process/paths.ts:21`); `store-recovery.sqlite` (`store/mark.ts:58`). Worktree id: first 16 hex of sha256 of the realpath string (`fs/git-layout.ts:56`); clone id: same over the common dir (`store-process/paths.ts:17`). Reading a held lock DB returns `SQLITE_BUSY` (verified on `store-code.sqlite`).

## 2. Key byte layout

Verified by experiment (`golden-keys.mjs`): an independent re-implementation written from the layout below gives the same environment hash and check keys as the real TS modules for 011-35's golden inputs, a dependency segment, a listing segment and an env value with quotes, control characters, U+007F, U+2028 and an astral character (`SAME` on all five).

- **Environment hash** (`keys/environment-hash.ts:160-181`): `sha256hex(JSON.stringify(["squeal-environment/1", KEY_FORMAT_VERSION(21), nodeVersion, platform, arch, installedDependencies, envEntriesSortedByName, project, runnerName, runnerVersion, adapterVersion, resolvedConfig(string), runnerFilesUniqueSorted.map(p => [p, blobOrNull])]))`. `nodeVersion`, `platform`, `arch` are Node's `process.version`, `process.platform`, `process.arch` (`environment.ts:45-47`): `darwin`, `x64`, `arm64`, where Rust's `std::env::consts` says `macos`, `x86_64`, `aarch64` (read in official docs). Unset allow-listed variables are omitted, empty ones kept (`environment.ts:36-41`). Adapter versions: vitest 3, node:test 12, pytest 4, jest 1.
- **Installed fingerprint** (`environment.ts:156-175`): sha256 over `lockfilePath\0` then one of `stale\0folders`, `squeal-installed/2\0readerText`, or raw lockfile bytes, then per patch file `\0path\0len\0bytes`. The reader text comes from npm and pnpm lockfile parsers (`packages.ts`, `pnpm-install.ts`, `pnpm-lockfile.ts`, `hidden-lockfile.ts`, about 1,050 lines): the largest port surface.
- **Dependency segment** (`dependencies.ts:68-83`): `""`, `whole:<fingerprint>`, or sha256 of `JSON.stringify(["squeal-packages/1", identities])`; environment side `["squeal-installed-scoped/1", shared, patches]`.
- **Check key** (`check-key.ts:39-77`): `sha256hex(JSON.stringify(["squeal-check-key/2", envHash, project, testPath, dependencies, ...(runtime ? [runtime] : [])]) + "\0" + segments)`. Segment per closure path in order: `path\0` + (`names on disk ` when the path ends in `/`) + `hash\0`; a `null` hash adds nothing. Runtime is `JSON.stringify(["squeal-runtime-files/1", paths(, {missing})])` (`runtime-files.ts:230`, `key-index.ts:330`).
- **File hash** (`hash/blob.ts:17`): git blob id, `sha1("blob <len>\0" + bytes)` or sha256 in `objectFormat=sha256` repos; no git filters; a symlink hashes its target path bytes. Listing hash (`observed.ts:421`): `sha1(names sorted, joined by \0)`, always sha1, with markers `sha1("\0absent")`, `sha1("\0empty")`; the worktree's `.git` hashes as `sha1(".git file")` or `sha1(".git directory")` (`observed.ts:117,237`).
- **Lint key** (`lint/pass/keys.ts:11,161-176`): `checkKey` over environment `sha256(JSON.stringify(["squeal-lint-key/4", tool, toolVersion, providerVersion, nodeMajor, installedOrNull, env, config]))`, closure = file plus config inputs, dependencies `program:<segment>` for whole-program files (`:137-151`). Lint fingerprint: `sha1(...)[:16]` (`lint/fingerprint.ts`).
- **Code store keys**: `counts` by `(blob, language, COUNTER_VERSION=6)` (`code/count/index.ts:22`); code check identity uses `bodyHash = sha1(text with \s removed)[:16]` (`code/count/walk.ts:181-184`).

Three traps for a port, each verified by experiment unless tagged:

1. **Sort order.** Every sort is UTF-16 code-unit order (`fs/compare.ts:2`, bare `.sort()` in `runtime-files.ts`, `lint/pass/keys.ts:29`). Rust `str` orders by UTF-8 bytes. For `U+1F600, U+E000, U+FF5E` the orders differ.
2. **`\s`.** JS `/\s/` matches U+FEFF and not U+0085; Rust `regex` `\s` is Unicode `White_Space` (`regex-syntax` 0.8.11 `unicode_tables/perl_space.rs:12-23`), the reverse. `bodyHash` and `lineHash` would drift on such text.
3. **Stat times.** `file_hashes.mtime_ms/ctime_ms` are Node's `sec*1000 + nsec/1e6` in f64: 3,528 of 3,528 timestamps matched that formula; `totalNs/1e6` matched only 2,552. `inode` is a JS number, so an inode above 2^53 is rounded (inferred).

JSON escaping matches: `serde_json` 1.0.151 escapes only `"`, `\`, and 0x00-0x1F (short forms for `\b\t\n\f\r`, otherwise `\u00xx` lowercase; `ser.rs:1786,2142-2165`), as `JSON.stringify` did in the probe. JS strings may carry lone surrogates, Rust strings may not (inferred; only reachable from non-UTF-8 paths or env values).

**What `test/keys/key-format.test.ts` pins.** No absolute value: there is no 40- or 64-hex expected key anywhere in `test/`. It is a differential alarm (`:31-43`): it esbuild-bundles the validity entries (`test/keys/validity/entries/global.ts` and per-adapter) at the last release tag and at the tree; when emitted code differs it runs the corpus (65 case files under `test/keys/validity/cases/`) at both and fails a version that moved without a differing case, or stayed with one. Other tests: adapter-only bumps move only that runner (`:46-115`); `engines.node` changes fire every component, and edits outside the entries fire none (`:117-158`). The `key` kind cases (`cases/key/golden.ts`, `installed.ts`, `pnpm.ts`) hold inputs only.

## 3. Golden vectors

Recommendation (inferred): `test/contracts/keys.jsonl`, first line a header `{"contract":"squeal-keys","keyFormat":21,"encodings":{...all version tags above...}}`, then one object per vector `{"kind","name","input","output"}`; bytes as `hex`. Generator `test/contracts/generate.ts`, run by a `pnpm run contracts:write` script, calls: `environmentHash`, `environmentRecord` (descriptor), `checkKey`, `keyFromSegments`, `encodeSegment`, `runtimeIdentity`, `blobHash`, `namesHash`, `ABSENT_LISTING`, `gitEntryByKind`, `installedDependencies` over a written tree and `dependencyKeys` (reuse the validity harness's `key()`, `test/keys/validity/harness.ts:39-61`, and the corpus `key` cases), `lintKey`, `createLintKeyer`, `programSegment`, `environmentOf`, `lintFingerprint`, `lineHash`, `describeFailure`, `walkHash`, `worktreeIdOfRealPath`, `cloneIdOf`, `compare`, and the f64 stat formula. Unexported helpers need an export or a pure wrapper: `bodyHash` (`walk.ts:182`), `storeFailureText` (`results.ts:178`), the view of `walkViews` (needs context). Add edge inputs: astral and private-use names, U+FEFF and U+0085 text, a listing path, a null hash, a sha256 repo, an empty env.

Checks: a Vitest test regenerates in memory and compares to the file, so a TS change that moves any output fails until the file is rewritten; a Rust test in `rust/` reads the same file and must match every output, so the rewrite fails the Rust job until the port follows. The CI Rust job must run on `test/contracts/**` changes too.

## 4. SQLite round trip

- **Rust writes nothing** to the three stores before cutover (recommendation). Lock probing for `ps` uses only lock files, never store tables.
- **Schema snapshot** `test/contracts/store-schema.sql`: TS opens fresh stores with `create: true`, forces every lazy table, index and trigger (the `ensure*` functions and first writes listed in section 1), and writes `sqlite_schema` ordered by type and name plus the pragmas. Vitest fails on drift. The Rust test asserts every table and column its reader names exists in the snapshot.
- **Logical dump** `test/contracts/store-rows.jsonl`: TS writes a scratch store through the real repositories with a pinned clock (one worktree, revisions, checks, results with failure text, states, transitions, a deflated import walk, a coverage record, meta families), then dumps every row as typed JSON (integer vs real kept apart, blobs hex, plus decoded forms of each encoded column). Rust loads the same `.sql` into an in-memory database, runs its decoders and must emit the same JSON. Committing SQL text rather than a `.sqlite` keeps diffs readable; the file format itself is SQLite's.
- **Tolerance rules**, each a Rust test against a mutated copy: an extra column (`checks.runner`), a missing lazy table, an unknown meta key, `user_version` other than 1 (refuse, as `open.ts:294`).
- **Reverse direction** is needed only at cutover: the same dump run with Rust as writer and TS as reader.

## 5. Concurrency against live TS daemons

Verified by experiment (`ro-concurrency.mjs`, load average 5.9): on this clone's 1.7 GB `store.sqlite` with live daemons, a `readOnly` connection with `busy_timeout` 1000 ran 150 short read transactions 200 ms apart: 0 errors, 0 busy, p50 1.00 ms, p95 1.74 ms, max 12.8 ms; `PRAGMA data_version` took 56 values, so other connections committed during the run. An `UPDATE` on it failed with `SQLITE_READONLY` (8).

Facts a Rust reader must respect (read in source code unless tagged):

- Writers use `BEGIN IMMEDIATE` (`store/connection.ts:47-60`), busy timeout 1,000 ms by default (`open.ts:52`). Daemon connections set `wal_autocheckpoint=0` and run a passive checkpoint when the WAL is at least 4 MiB, every 15 s, plus a `TRUNCATE` checkpoint after 60 s quiet with a 100 ms busy wait (`daemon/idle-checkpoint.ts:12-15,62-66`).
- An open read transaction stops a checkpoint at its end mark and blocks WAL reset; always-overlapping readers grow the WAL without bound (read in official docs, sqlite.org/wal.html "Checkpoint starvation"). The live WAL was 176 MB during the probe, over the 64 MiB limit. So: one short read transaction per command, never held across a wait.
- Read-only WAL needs SQLite at least 3.22 and existing `-shm`/`-wal` or a writable directory (wal.html section 5). `STRICT` needs at least 3.37 (sqlite.org/stricttables.html section 4). The WAL-reset bug affects 3.7.0 to 3.51.2, fixed in 3.51.3 and backported to 3.44.6 and 3.50.7 (wal.html section 11). Use `rusqlite` with bundled SQLite at least 3.51.3. Node 22.19's SQLite 3.50.4 is in the affected range.
- `code.sqlite` writes go through one store process per clone holding `locks/store-code.sqlite` (`store-process/paths.ts:21`, `owner.ts`). This adds no rule for a reader.
- A read-only close checkpoints nothing (`open.ts:263-266`).
- To find changes cheaply: poll `PRAGMA data_version` (verified), or read the trigger-kept `states-marker.<wt>` meta row (read in source code).

## 6. What moves the baseline

`git log origin/main --since=2026-11-27` over `src/core/{store,keys,code,lint,scheduler}`, filtered for DDL and version constants:

| Commit | Date | Change |
|---|---|---|
| `78688b15dd` | 12-02 | `test_file_closure_paths` |
| `d7665adf1d` | 12-04 | `COUNTER_VERSION` 5 to 6 |
| `4aaa32eaa7`, `1ae1a1331a`, `fda86d28bb` | 12-05 | `import_rekeys`, `import_exported_files`, `import_identities` |
| `3809eb2014` | 12-05 | `test_file_list_walks` |
| `46d0e887b5` | 12-07 | index `known_states_import_origin` |
| `5de641bfa0` | 12-07 | lint index `views_by_check` |
| `e82518bd34`, `da78bd468a` | 12-11 | `test_file_own_walks`; `VIEW_ENCODING` /1 to /2 |
| `e0954ccfb9` | 12-11 | `test_file_list_package_views` |

`KEY_FORMAT_VERSION` last moved on 2026-10-31 (`6b1cc0fef7`, to 21), and no adapter version moved after 2026-11-26 (jest; the others 2026-11-12). Row 025-58: branch `cez/0a7d5d82` (`21dc0bf21e`, 2026-12-11 15:50) adds `worktree_listing_views (worktree_id, path, identity, trusted, view, recorded_at)`, created on first write, and `VIEW_ENCODING` `squeal-walk-view/6`. Earlier candidates used /4 and /5. All of this churn is additive, with no `user_version` raise.

## Recommendation

Freeze three artefacts, all generated by TS and read by Rust: the schema snapshot, the key vectors and the row dump. Rust must read by column name, tolerate extra columns and absent lazy tables, use short read-only transactions, and write nothing before cutover. Port key computation only behind the vectors, with UTF-16 order, the JS `\s` class and Node's stat-ms formula made explicit.

## Open questions for the human

1. A Rust daemon has no `process.version`. Should `nodeVersion`, `platform` and `arch` come from the Node runner host (keeping every key) or from Rust (re-keying every check once at cutover)?
2. Freeze point: is the baseline the release that ships 025-58, so that `worktree_listing_views` and `VIEW_ENCODING` /6 are included? Otherwise the vectors move once more.
3. Should Squeal pin SQLite at 3.51.3 or later for the TS side too? The Node 22.19 floor ships 3.50.4.

## Sources

Repository at `9793c268d6`, paths as cited; branch `cez/0a7d5d82` at `21dc0bf21e`. sqlite.org/wal.html, sqlite.org/stricttables.html (fetched 2026-12-11). doc.rust-lang.org/std/env/consts (OS, ARCH); nodejs.org/api/process.html. Cargo registry sources: `serde_json` 1.0.151 `src/ser.rs`, `regex-syntax` 0.8.11 `src/unicode_tables/perl_space.rs`. Probes: `probes/frozen-store-and-keys/{dump-schema,golden-keys,ro-concurrency,stat-ms}.mjs`.
