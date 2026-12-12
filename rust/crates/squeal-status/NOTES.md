# squeal-status: notes (row 032-08, 2026-12-12)

Pathless `squeal status --json` (spec 032 D10, Slice 1b), byte-identical to TypeScript's `status` in `src/cli/main.ts` on the parity cases of `test/contracts/cli/status-cases.ts` and `cases.ts` (`status-json`). It assembles the sections the crates of Waves 2b and 2c proved one by one.

## Where things are

- `open.rs`: `withStatusStore` and `withConfigProblems`. The worktree root and common dir, one `squeal_store::read` of `store.sqlite` (busy retry 5 s, `CLI_READ_RETRY_MS`), each unavailable result with TypeScript's reason and message, and an unavailable result inside a worktree with `configProblems` and `ignoredConfig` (no daemon read). `squeal code` uses the same mapping (`squeal-cli/src/code.rs`).
- `snapshot.rs`: `snapshot()` in its key order. The header and the states sections come from `squeal_states::states_sections`, the identity from `squeal_presence::status_identity`, the other store sections from `squeal-sections`, the policy sections from `squeal_policy::status`. Spread sections go in with `Object::insert`, which keeps an existing key's place, as a JavaScript spread does.
- `policy.rs`: `readPolicy(root)` for one read: each root's `LoadedPolicy` and its `PolicyFacts`, read at first use and kept for the read (leaked, at most one per worktree root in a process); the plain `CodePolicy` and `RuntimePolicy` the sections take.
- `unknown.rs`: `unknownTestFilesOf`'s inputs: the states as `StatesView`, lookup-only, and `claimant_of`.
- `json.rs`: `statusSnapshotJson`'s leave-outs, unit-tested.
- `lib.rs`: `status_json(request)` and the fingerprint rules.

## How each input is wired

| Input | Source |
|---|---|
| Policy facts | `PolicyFacts::of(root, load_policy(root))`, once per root per read, for every root a section asks (the worktree's, and a slow-slot holder's). |
| Daemon view | `squeal_presence::daemon_view` with `System` probes, inside the read. A busy retry runs it, and its lock probe, again. |
| Code and lint stores | One attempt each under the 1,000 ms busy timeout (`ReadOptions::ONCE`), as `codeSource` and `openForReading` open them (`DEFAULT_BUSY_TIMEOUT_MS`). A store locked past it leaves its section out; the main store keeps its 5 s retry, and an optional store's failure never retries the main read (review wave 2d B2). |
| Identity | `status_identity(root, latest revision, header.commit, view)`; `header.commit` is read back from the header's JSON. |
| Host probes | `HostProbes::new(row.commonDir)`, `None` without a row. The host load is `host_load`, read at most once by `states_sections`' `OnceCell`, only when a section asks. |
| Slow slot | `states_sections` keeps `None` (no section) apart from `Some([])`. |
| Claimant | `squeal_states::claimant_of`, re-exported by agreement (coordinator, 2026-12-12). |
| Collation | `Collation::from_env` on the command's environment. |
| Clock | `SQUEAL_TEST_NOW_MS` when it is a whole number, else the real clock (`squeal-cli`). The lint block's CPU wait reads the real clock, as TypeScript's `readCpuWait` reads `Date.now()`. |
| Shell session | `wait_consumer` on the command's environment. |
| Fingerprint rules | Temp roots as `os.tmpdir()` gives them (`TMPDIR`, `TMP`, `TEMP`, else `/tmp`; trailing slashes cut), its real path and `/tmp`. The terminal-control pattern is Node 24.21 and later's (`VtPattern::Node24_21`), the development Node 26's. Which pattern a Rust daemon uses stays the open question of the Wave 1 review (B4). |
| Version | `squealVersion()` is the binary's `package.json` version, for `ignoredConfig`. |

## Unavailable results and thrown errors

- Outside a worktree, no store, a newer store (`store-newer`), an older one, a corrupt one, a busy one: TypeScript's JSON, exit 1. Each has a parity case except a corrupt and a busy store; `squeal code` maps all of them through the same `open::unavailable_of`.
- What TypeScript throws inside the read becomes `store-unreadable` with `store unreadable: ${String(error)}`, exit 1, as `readOnce` catches it. Rust words each class it can meet there as `String(error)` does (`open::js_text`, `open::fs_text`; review wave 2d B1):

| Class | TypeScript throws | Rust maps | Case |
|---|---|---|---|
| A JSON column that does not parse (`codec.ts`'s `json`) | `SyntaxError: <V8 message>` | `StoreError::Json` keeps the column's text; `squeal_policy::json_parse_error` (V8's scanner, `v8_json.rs`) words it. Raised by `Snapshot::json` in the main store's reads: `runs.test_files` (states, presence), `revisions.changes`, `test_files.closure_paths` (imports). The message stays a `JsString`: V8 quotes one UTF-16 code unit of the bad token, half of an emoji, which `JSON.stringify` writes as `\ud83d`. | `malformed-run`, `malformed-run-surrogate` |
| SQLite errors (`node:sqlite`) | `Error: <sqlite3_errmsg>` | `StoreError::Sqlite` as `Error: ` and `StoreError::sqlite_message`, per rusqlite variant: `SqliteFailure(_, Some(message))` gives `message` (rusqlite reads `sqlite3_errmsg`, or `sqlite3_errstr` when the connection's error code moved on); `SqlInputError { msg, .. }`, a prepare error, gives `msg` alone, without the SQL and offset its display adds. `SqliteFailure(_, None)` comes only without a connection handle (SQLite could not allocate one) or from configuration calls the reader makes none of, and every other variant is a Rust-side conversion the reads do not make (they take `ValueRef`s): those print `Error: ` and rusqlite's display, with no case. A missing versioned table that `Snapshot::select` refuses before SQLite sees the query, `StoreError::MissingTable`, is `Error: no such table: <table>`, as SQLite's prepare words it. Corrupt and busy stores keep their own reasons, above. | `missing-runs-table`, `renamed-runs-column` |
| A column of a value the codec refuses (`codec.ts`'s `str`, `num`, `oneOf`) | `TypeError: squeal store: <column> <reason>` | `StoreError::Decode` as the same line with its column and reason. The reasons of `oneOf` (`has unexpected value <v>`) and `str` (`is not text`) are the codec's words. STRICT tables keep a wrong storage class out, so only a NULL where the reader wants a value, or a text outside a union, reaches it. | `unknown-trigger` |
| A file that exists and cannot be read (`readGitHead`'s `readFileSync`) | `Error: <CODE>: <libuv message>, open '<path>'` | presence's HEAD reader wraps the error in an `FsCall` (syscall and path), worded by `squeal_policy::node_error` with its errno table. | `unreadable-head` |
| `worktreeIdFor`'s `realpathSync` | `Error: <CODE>: <message>, lstat '<path>'` | Reached only when the root goes away between finding it and reading it. Rust has no failing path there and prints `Error: <CODE>: <message>, lstat`. | none: a race |
| A policy whose facts cannot be computed | the glob compiler's error | `Error: ` and the facts error. The loader leaves out every glob that does not compile, so this is not reached from a config file. | none |

The message is a `JsString` from the scanner to the JSON output (`Unavailable.message`, also `squeal code`'s): only `squeal code`'s text form makes it UTF-8, writing a lone surrogate as U+FFFD, as Node's stdout does. The other parts are UTF-8 already and lose nothing TypeScript keeps: SQLite's message is C text, which rusqlite and `node:sqlite` both decode replacing invalid UTF-8 with U+FFFD; a path in an fs error or the outside message is decoded the same way by `Path::display` and by Node. A policy facts error stays a `JsString`.

The rendering was checked on Node 26.13 and 22.19 (the parity cases, both binaries).

## Known gaps (`test/contracts/binary-gaps.ts`, rust)

- `cli/status-json-code-store-older`, `cli/status-json-lint-store-older`: TypeScript migrates an older `code.sqlite` or `lint.sqlite` and gives its block; Rust gives no code block and the lint block's unreadable line (spec 032 D8, until cutover).
- `cli/status-json-shared-node-differs`: with `shared.ref` set and the newest import on another Node, `sharedOf` reads `pinnedNode(root)`, which may start Node binaries (spec 032 D10, Wave 5). Rust prints `shared` with `ref` and the mismatch fields, without `node`. `cli/status-json-shared` (same Node) passes.
- The `git status` notice does not reach `status --json` (it is the text's `statusLead`), so no case lists it.

## Parity harness changes

- `CliCase.ownProcess`: TypeScript runs in a process of its own (`ts-main.ts`). In the test process `squealVersion()` is the fixed test version (`test/fixed-version.ts`, 0.1.590); a process of its own reads `package.json`, as the binary does. The cases that print `ignoredConfig` set it.
- `status-json-shared*` build their stores with row 032-14's imports fixtures, which write the contract's fixed worktree id; the recipe then moves every `worktree_id` row to the case's id (`rehome`).
- `status-json-held-lock*` keep the daemon lock held by the parity test's process for its lifetime.
- `CliCase.hold` (timing, review wave 2d round 2 N1): a lock taken before each side's run and released after it. `status-holds.ts` holds `lint.sqlite` or `code.sqlite` exclusively from a process of its own, since the binary's run blocks the test's event loop; its timer starts once this process acknowledges the lock and drops it 4 s later, 3 s past the busy timeout and short of the 5 s retry. Each side must leave the locked section out, and must end before the timer's release: one that ends after it may have read the store unlocked and fails as `fixture-inconclusive`, naming the release and end times. `status-json-lint-store-locked` and `status-json-code-store-locked` use it; each side ends 1.0 to 1.2 s after the lock (Rust binary and TypeScript wrapper, Node 26.13 and 22.19). Put back to the 5 s retry on lint, the lint case fails as fixture-inconclusive: released at 4,006 ms, ended at 4,097 ms.
- `damagedStoreRecipe(sql)`: the seeded store after one SQL statement, for the thrown-error cases.

## Smoke run (2026-12-12, this repository's live store, a daemon running)

Release binary (`cargo build --locked --release -p squeal-cli`) and the committed bundle 0.1.802 (`node plugins/claude-code/dist/cli/squeal.mjs status --json`), started together from this worktree. `store.sqlite` 1.6 GB, `code.sqlite` 600 MB, 88,273 code states.

- 5 runs: 4 byte-identical (22,842 and 22,843 bytes, exit 0 on both sides). In 1 run, `daemon.lastHeartbeatAt` differed: a heartbeat landed between the two reads. That is the only field seen to differ, and it differs only in time. Others that can, by the same mechanism: `revision`, the counts while a run moves, `dirty` and `dirtyObservedAt`, `daemon.late`, `runsOpen`.
- Time, each run alone (`/usr/bin/time`, 3 runs): Rust 0.33 to 0.35 s at 38.9 MB peak RSS; TypeScript 0.32 to 0.34 s at 126 MB.
- Before commit 29345b930d, Rust took 0.63 to 0.66 s. Timed by sections in a scratch build: `states_sections` 81 to 91 ms; the states read again for `unknownTestFiles` about 60 ms; the code block 520 ms, of which counting the pending files took 370 ms. Rust decoded every file's count where TypeScript's `files.uncounted` runs one query; the block now runs that query. Not changed: the code block's coverage part (about 160 ms) and the second states read.
- Nothing from the store was copied into the repository.

## Release binary size

| | bytes | stripped |
|---|---|---|
| row 032-07 (`code` only, its notes) | 4,642,240 | 4,188,080 |
| this row | 9,986,672 | 8,260,080 |

## Decisions the brief did not settle

- A policy facts error is recorded when a section asks for that root, and the read then gives `store-unreadable` with the error. It never falls back to default facts. Rust computes a root's facts when it loads the policy; TypeScript compiles a glob only when it matches, so a broken slow glob may throw in Rust where TypeScript, never matching, would not.
- `unknownTestFiles` reads the worktree's states a second time: `states_sections` keeps its own read. Both reads are in the same transaction, so the two see the same rows.
- `NotableState.summary` takes `KnownState.summary`, a `String`; a lone surrogate in a stored summary is not kept there.
- Every other `status` form (text, paths, `--wait`, `--at`, `--full`, `--notes`, `--check`, `--help`) exits 2 with "only pathless status --json is in this build".
