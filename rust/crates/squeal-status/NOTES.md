# squeal-status: notes (row 032-08, 2026-12-12)

Pathless `squeal status --json` (spec 032 D10, Slice 1b; text `status` is row 032-22's, at the end), byte-identical to TypeScript's `status` in `src/cli/main.ts` on the parity cases of `test/contracts/cli/status-cases.ts` and `cases.ts` (`status-json`). It assembles the sections the crates of Waves 2b and 2c proved one by one.

## Where things are

- `open.rs`: `withStatusStore` and `withConfigProblems`. The worktree root and common dir, one `squeal_store::read` of `store.sqlite` (busy retry 5 s, `CLI_READ_RETRY_MS`), each unavailable result with TypeScript's reason and message, and an unavailable result inside a worktree with `configProblems` and `ignoredConfig` (no daemon read). `squeal code` uses the same mapping (`squeal-cli/src/code.rs`).
- `snapshot.rs`: `snapshot()` in its key order. The header and the states sections come from `squeal_states::states_sections`, the identity from `squeal_presence::status_identity`, the other store sections from `squeal-sections`, the policy sections from `squeal_policy::status`. Spread sections go in with `Object::insert`, which keeps an existing key's place, as a JavaScript spread does.
- `policy.rs`: `readPolicy(root)` for one read: each root's `LoadedPolicy` and its `PolicyFacts`, held by `Rc` handles for the read, including the unavailable path (032-31); the plain `CodePolicy` and `RuntimePolicy` the sections take.
- `unknown.rs`: `unknownTestFilesOf`'s inputs: the states as `StatesView`, lookup-only, and `claimant_of`.
- `json.rs`: `statusSnapshotJson`'s leave-outs, unit-tested.
- `lib.rs`: `status_json(request)` and the fingerprint rules.

## How each input is wired

| Input | Source |
|---|---|
| Policy facts | `PolicyFacts::of(root, &policy.loaded)` on first view, once per root per read (the worktree and any live slow-slot holder). `LoadedPolicy::of` and the explicit `crap.enabled` and `coverage.untested` flags use the same `read_config` result. |
| Daemon view | `squeal_presence::daemon_view` with `System` probes, inside the read. A busy retry runs it, and its lock probe, again. |
| Code and lint stores | One attempt each under the 1,000 ms busy timeout (`ReadOptions::ONCE`), as `codeSource` and `openForReading` open them (`DEFAULT_BUSY_TIMEOUT_MS`). A store locked past it leaves its section out; the main store keeps its 5 s retry, and an optional store's failure never retries the main read (review wave 2d B2). |
| Identity | `status_identity(root, latest revision, header.commit, view)`; `header.commit` is read back from the header's JSON. |
| Host probes | `HostProbes::with_env` takes the row's `commonDir` (`None` without a row), `HostEnv` from `Request.env` and `Request.home_dir`, and `Request.uid`. The host load is `host_load`, read at most once by `states_sections`' `OnceCell`, only when a section asks. |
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
- Since 032-37, `states_sections` returns `StatesSections` with the JSON and its `WorktreeStates`. `unknown_files` borrows the latter for `StatesView`. Each `snapshot` attempt supplies the header's worktree and revision, including known absences. A live peer still reads its own states. Extend `StatesSections` with the typed key list for 032-38. `src/snapshot/queries.rs` traces expanded SQL in the real retry loop, with a scratch WAL write and an injected busy error after the first snapshot.
- `NotableState.summary` takes `KnownState.summary`, a `String`; a lone surrogate in a stored summary is not kept there.
- Every other `status` form (paths, `--wait`, `--at`, `--check`, `--help`) exits 2 with "not in this build" (row 032-22 added text, `--full` and `--notes`).

# Text `status` (row 032-22, 2026-12-12)

Pathless `squeal status`, `squeal status --full` and `squeal status --notes` (and `--json` with either), byte-identical to TypeScript's `status` in `src/cli/main.ts` on the parity cases of `test/contracts/cli/status-text-cases.ts`. The renderers are `squeal-text`'s (rows 032-17, 032-19, 032-21); this row decodes the snapshot once, orders them as `formatStatus` does, and wires the reads text adds.

## Where things are

- `text.rs`: `formatStatus` and `formatUnavailable`, with the lines `formatStatus` builds itself (`knownFailuresLine` and each failure's lines, `affected` and `freshText`, `owedLine`, `excludedLine`, `listText`, `More:`).
- `text_view.rs`: `TextView`, the snapshot decoded once into `squeal-text`'s views (`WorkSnapshot`, `IdentityView`, `NotCurrentHeader`, `FullSuiteHeader`, `UnlistedView`, `ImportsView`, `SharedStatus`, `TierHeader`, `DetailView`, `CodeStatus`, `LintStatus`, `ConfigView`) and the fields `formatStatus` reads itself (`KnownFailure`, the breakdown, `counts`, `fileLevelCounts`, `slowPending`, `checkpoint.owed`, `vitestExcluded*`, `testFilesWithoutChecks.pending`).
- `notice.rs`: `noDaemonNotice`, `statusLead` and `staleness` (`src/cli/status-stale.ts`). `squeal code`'s text report leads with the same notice, which closes the gap `cli/code-dead-daemon-hashes`.
- `harness.rs`: `statusCommand` and the four harness lines (`src/cli/{codex,pi,opencode,antigravity}/status.ts`), with `usesSquealAt`, `antigravityPlugin`, `piInstallCommand` and Node's `path.posix.join`/`normalize`.
- `timing.rs`: `call-timing.ts` and `timedStatus`'s record.
- `lib.rs`: `status_text`, `status_json` (now taking `ImportsDetail`), `baseOf` and `path.posix.relative`.
- `snapshot.rs`: `ImportsDetail`. `Newest` (the default) splices `importsOf`'s `newestImport`, which `statusSnapshotJson` leaves out, so `--json`'s bytes are unchanged; `All` (`--full`, `--notes`) reads every import into `imports`, before `shared`, as TypeScript's spread places it.

## How each input is wired

| Input | Source |
|---|---|
| Zone | `squeal_text::zone::Local` (`squeal-zone`'s `TZ` resolution). |
| Clock | `SQUEAL_TEST_NOW_MS` when pinned, as `--json` reads it (`Io.now`). |
| Command | `harness::status_command(env, current_exe)`. |
| `--full`, `--notes` | `--notes` implies `--full`; `full` is `OutstandingOptions.all`, `focusedLines`' `full`, `squealMismatchLines`' and `commitLines`' `full`. |
| `base` | `baseOf(worktreeRoot, cwd)` when available, else `""`; the cwd and then its real path, as `baseOf` tries them. |
| `locked` | `false`: only a wait sets it. |
| Collation | `squeal_code::Collation::from_env`, comparing the texts' UTF-8 (a lone surrogate compares as U+FFFD, which no snapshot text reaches in the cases). |
| Own version | the binary's `package.json` version (`ignored_config_lines`' `own`). |

## The no-daemon notice

The remedy follows the same stop and start evidence as status (032 D15, decision 18549). A held stop names only `start`, an ordinary stop needs a hook that observes an edit or `start`, and a start in progress takes precedence. This changes text only.

Read only when the snapshot is available and its daemon is not alive, in a read of its own (`withStatusStore` with the 5 s retry), as TypeScript's:
- no notice while the worktree's row says a daemon is alive (`worktreeLiveness`), with an empty `file_hashes`, or when git fails or is late;
- `git status --porcelain=v1 -z --untracked-files=all --ignore-submodules=all` in the worktree root, with `GIT_DIR`, `GIT_WORK_TREE`, `GIT_INDEX_FILE`, `GIT_COMMON_DIR` and `GIT_OBJECT_DIRECTORY` removed and `GIT_OPTIONAL_LOCKS=0`; stdin is `/dev/null` and no path goes to git (its argv is fixed). It runs through `squeal-exec`'s collector with `Policy::spawn_sync(1 s)`, as `spawnSync` read as `status === 0` answers (review wave-3c B3): past 1 s a running git gets `SIGTERM`, and its exit decides: killed by it, no notice; a git that exits 0 on it answers with what it wrote, as `spawnSync` waits for the exit and reads `status === 0` (review wave-3c-r2 B3: `a_git_that_exits_0_on_the_deadlines_sigterm_answers`, and `cli/status-text-dead-daemon-git-sigterm-exit-0`, a `git` first on `PATH` that does so at the real 1 s deadline, the notice naming `new.ts` and `src/gone.ts` on both binaries; both fail on the collector before `squeal-exec` kept that exit); a git that exited 0 while a child it left holds stdout gives what was read by the deadline; more than 1 MiB over stdout and stderr together (`ENOBUFS`) is no notice while git still runs, since it is then sent `SIGTERM`; a git that exits 0 before that lands answers in Node and here alike, so the unit stubs past the limit keep running (`sleep 5`), where Node 26 gives `status: null` every time. Unit tests run a `git` stub for each (the fixed argv, the root, `GIT_OPTIONAL_LOCKS`; 1,048,576 bytes answer and 1,048,577 do not; a late git; a grandchild; a git that fails or cannot start), each boundary checked against Node 26's `spawnSync`. `cli/status-text-dead-daemon-git-overflow` runs real git on 6,000 untracked files with 200-character names (about 1.3 MB): no notice on both binaries, and the notice when the limit is lifted;
- The stub tests (review wave-3c-r2 N2) keep how each call ended in their failure messages: the start error, the exit, `SIGTERM`, the deadline and the limit. A stub executed while another test thread's fork still held it open for writing failed to start with `ETXTBSY` ("Text file busy"), 66 of 300 runs here and the ARM CI failure. Stub writes take a write lock and each started command a read lock (`FORKS`), so no fork in the test process overlaps a write: 0 of 500 runs, 0 of 300 at 32 test threads, and with the collector that keeps the exit, 0 of 300 and 0 of 100 at 32 threads.
- each cached path whose `lstat` differs (Node's `mtimeMs`/`ctimeMs` through `squeal_keys::js::stat_ms`, size, inode), then each listed path the cache does not hold that is on disk, sorted by UTF-16 code units;
- the `HEAD` the last pass saw: `readRevisionCommit`'s head (`squeal_states::header::revision_commit`, made public for this by agreement), else the latest revision's, else the start scan's (`daemon-bootstrapped:<id>`); `HEAD` from `squeal_presence::read_git_head`. A `HEAD` that cannot be read is what TypeScript throws inside the read: no notice.

## Harness lines and the command

`statusCommand` reads `CODEX_SESSION_ID`, `PI_SESSION_ID`, `OPENCODE_SESSION_ID`, `ANTIGRAVITY_CONVERSATION_ID` in that order. Wave 11 (032-335): Codex and Antigravity name the first installed file of `PLUGIN_DATA/bin/squeal`, `PLUGIN_ROOT/bin/squeal`, then the legacy `node --disable-warning=ExperimentalWarning <PLUGIN_ROOT>/dist/cli/squeal.mjs` for a plugin root without a native launcher. Without a root or launcher, and always in Pi and OpenCode, Rust names its own shell-quoted executable. `COMMAND_PATH_GAPS` in `test/contracts/binary-gaps.ts` remains intentional for `codex-bundle`, `pi` and `opencode-session`: the TypeScript source running the contract names its own script (and Pi's and OpenCode's Node); the bundled reference names the bundle, and the standalone binary names itself. Substituting the source path would print a command the user cannot run. No comparator changes.

Each line re-reads the store's consumers (`withStatusStore` with no options: one 1 s busy timeout, retried for 1 s). The line is said when no consumer of the session is registered, or when the store answers `no-store` (outside a worktree included); any other unavailable read says nothing. Pi's install command reads `package.json` three directories above the binary, as `piInstallCommand` reads it above the bundle. Antigravity reads `HOME`'s `.gemini/config/plugins/squeal/plugin.json` and `.gemini/config/config.json`.

## The slow-call record (`timedStatus`)

A call slower than 5,000 ms (`SLOW_CALL_MS`) writes one record; a faster one writes nothing:
- text: one line appended to `<common dir>/squeal/logs/cli-<worktree id>.log`, `<ISO time> slow status call: <total> ms (start .. ms, store open .. ms, busy retries .. ms (n), sync settle .. ms, reads .. ms (n), render .. ms), exit <code|thrown>: squeal status <args>`, only when the store directory exists (it creates `logs/`);
- `--json`: one line on stderr, `{"slowStatusCall":{"at","args","exit",...phases}}`.

The phases are measured around `squeal_store::read`, which does not expose its own: `storeOpen` is from the read's call to the first run of its body, `busyRetries` from that run to the last one's start (`busyAttempts` re-runs), `reads` the last body. The origin is the `Instant` the binary takes at its start, not the process's exec. The ISO time is the real clock, as `new Date()` is.

## Thrown errors

`toISOString` of a time out of range throws in TypeScript (`RangeError: Invalid time value`), uncaught: exit 1 with the stack on stderr. Rust prints `squeal status: RangeError: Invalid time value` and exits 1. A snapshot field of a type TypeScript's types exclude fails the decode (`snapshot not of its type: <path>`), exit 1; TypeScript has no such failure.

## JavaScript strings at the boundaries (review wave-3c B2)

Text status keeps every value a `JsString` from the snapshot to stdout, which is written as UTF-8 with each lone surrogate as U+FFFD, as Node writes it. The renderers' collation compares code units through `squeal-code`'s `Collation::compare_utf16` (added there, `src/collate.rs`): Node's ICU sorts a lone surrogate as an unassigned code point (after U+D7FF, before U+E000), where ICU4X's own UTF-16 entry and a lossy conversion both read it as U+FFFD. The Antigravity manifest's `version` is any nonempty `JsString`, as `typeof version === "string"`. Each boundary of this row, audited:

| Boundary | Reads |
|---|---|
| The collation the renderers sort by | code units (fixed: `status-{full,text,notes}-lone-surrogate-notes`) |
| The Antigravity manifest's `version` | `JsString` (fixed: `status-text-antigravity-lone-surrogate-version`) |
| `worktreeRoot` for `baseOf` | `JsString`, `posix_relative` over code units |
| The Pi manifest's `name`, `daemon.state` | compared with ASCII (`squeal-pi`, `alive`): a lone surrogate never equals either, in both |
| The commit's `head` for the notice | built by `squeal-states`' `revision_commit` from text; its `head-move` reader converts lossily, outside this row (reported to the coordinator) |
| Files, `git status`'s output, argv, the environment, paths | bytes decoded as UTF-8 with U+FFFD, as Node decodes them |
| stdout and the CLI log | UTF-8, lone surrogates as U+FFFD, as Node encodes them |

## Parity cases (`status-text-cases.ts`)

- Every pathless `status --json` case's recipe but the two timed ones (`hold`, whose check reads stdout as JSON), in each of `status`, `status --full`, `status --notes`: 102 cases.
- `dead-daemon-hashes` in each form: no daemon, a cached file gone, files git lists untracked.
- Harness shells: Codex unregistered, registered and outside a worktree with `PLUGIN_ROOT`, and Codex without it; Pi; OpenCode with a session, with `OPENCODE=1` alone, and outside a set-up repository; Antigravity with no plugin, disabled and enabled (a home of the case's own); a registered Claude Code session.
- `fall-back-warsaw` (`--json` and the three text forms) and `fall-back-utc`: two promoted files, each in a batch whose end is 02:30 in Warsaw, at 00:30 UTC (summer time) and 01:30 UTC (winter time) on 2026-10-25. Warsaw prints 02:30:00 twice, UTC 00:30:00 and 01:30:00. A zone read at "now" (summer time on the 9th) would print 02:30:00 and 03:30:00. The two never share a line in a store: a published batch's position is its own (`publishedBatches`), and the position is in the group id; `squeal-states`' `standing_groups.rs` test keeps the merge case with hand-made standings.
- `status-json-full-shared`: `status --json --full`, which prints `imports`.
- `lone-surrogate-notes` in each form: two notes stopping `\ud800z` and `\ufffda`, which Node sorts in that order; and `antigravity-lone-surrogate-version`: a manifest `{"version":"\ud800","disabled":true}` and no config, a disabled plugin (review wave-3c B2). Back on the lossy collation and `as_str`, `status-full-lone-surrogate-notes` differs at byte 1399 and the Antigravity case at byte 1066.
- `dead-daemon-git-overflow`: git's output past 1 MiB, no notice (review wave-3c B3, "The no-daemon notice").
- `dead-daemon-git-sigterm-exit-0` (`ownProcess`, a `git` stub first on `PATH`): git exits 0 on the deadline's `SIGTERM`, so the notice names `new.ts` (review wave-3c-r2 B3).
- Review wave-3c B5, each a `status --json` case and so in the three text forms too (52 cases): `checkpoint-owed-baseline`, `checkpoint-owed-run-all`, `checkpoint-running`, `excluded-projects`, `excluded-files`, `excluded-both`, `counts`, `counts-file-level`, `on-request`, `unlisted-failure`, `failures-in-src`, `quiet`, `no-store-config-problem`.

## The branches `formatStatus` builds itself (review wave-3c B5)

`text.rs` orders the renderers of rows 032-17, 032-19 and 032-21, whose own branches their goldens cover. The branches `formatStatus`, `affected`, `freshText`, `owedLine`, `excludedLine`, `listText` and `formatUnavailable` take are this row's. Each is taken by the cases named, found by a temporary per-branch log in the binary over every `status-` case (not committed), or has the reason given.

| Branch | Cases (`status-{text,full,notes}-…` unless named) |
|---|---|
| Unavailable: the message alone; with the config problems; with problems and ignored keys | `outside`, `no-store` and the other unavailable recipes (32 runs); `no-store-config-problem`; `no-store-config-problems` |
| `testFilesListed` false: no `Known failures:` without a failure; with one, both lines | `empty` and four other recipes (15 runs); `unlisted-failure` |
| A failure's summary, empty or not; a location or none; recorded facts, recorded unknown, neither | `failures`, `failures-in-src`, `unlisted-failure` and the other recipes with failures: each of the seven taken in 6 to 21 runs |
| A failure's retry path from a `base` below the root (`fromBase`), and the outstanding lines' | `failures-in-src` |
| `Affected checks:` skipped, stale, unknown, on request | `counts`, `counts-file-level`; `on-request` (stale also in an earlier recipe) |
| The same with no file-level counts (`fileLevelCounts`, `fileLevelByOutcome` or `fileLevelByPhase` absent) | Not reachable from the CLI: `readStatus` always builds all three (`header-part.ts`, `snapshot.ts` `breakdownOf`); they are optional only in the type |
| `freshText`: no running file without checks; some running | every other case; `checkpoint-running`, `checkpoint-owed-*` |
| `owedLine`: none; the baseline; `run --all` | every other case; `checkpoint-owed-baseline`; `checkpoint-owed-run-all` |
| `excludedLine`: projects; globs; both | `excluded-projects`; `excluded-files`; `excluded-both` |
| `--full` and `--notes` against `More:` | the three forms of every case |
| `listText` of `More:`'s parts: one; two; three | `quiet`; most cases (43 runs); a recipe with test files without a result and notes (3 runs). None is not reachable: "the worktree and daemon" is always a part. The function's own unit test covers none to three |
| `capitalize_first` of a message starting with a lowercase ASCII letter | every unavailable case. A non-ASCII first letter is not reachable: every message starts `status unavailable` |

Removal probes, each a rebuilt binary over every `status-` case: dropping `owed_line` and `excluded_lines` (the review's mutation) fails 15 cases (`checkpoint-owed-*`, `excluded-*`, each form); `owed_line` always naming the baseline fails the 3 `checkpoint-owed-run-all`; `fresh_text` always empty fails the 9 `checkpoint-*`; the `Known failures:` line dropped whenever unlisted and `skipped` never counted fail the 9 `counts`, `counts-file-level` and `unlisted-failure`. Each restored, every case passes.

## Known gaps added

- `cli/status-{text,full,notes}-code-store-older`, and `-lint-store-older` (032 D8, until cutover): the `--json` cases' gaps, read by text.
- `cli/status-text-codex-bundle`, `-pi`, `-opencode-session`, for both binaries: the command path.

Removed: `cli/code-dead-daemon-hashes`.

## Smoke run (2026-12-12, this repository's live store, read-only)

Release binary (`cargo build --locked --release -p squeal-cli`) against the committed bundle 0.1.805 (`node plugins/claude-code/dist/cli/squeal.mjs status`), started back to back with one `SQUEAL_TEST_NOW_MS`, the harness variables unset. `store.sqlite` 1.5 GB, `code.sqlite` 606 MB. Host load 2.6 to 3.8 on 16 CPUs.

- This worktree, a daemon running, 5 runs of each form: `status` 5 of 5 byte-identical (1,110 bytes), `--full` 5 of 5 (10,718 bytes), `--notes` 4 of 5 (10,718 bytes); in the fifth, the daemon line's heartbeat age differed, a heartbeat landing between the two reads. With that clock field masked, 15 of 15 identical. Exit 0 on both sides each time.
- The main checkout, no daemon (the notice path, `git status` on the whole repository): 3 of 3 byte-identical (1,307 bytes), each led by the notice.
- Time and peak RSS, each run alone (`/usr/bin/time`, 3 runs): `status` Rust 0.31 to 0.32 s at 39.5 MB, TypeScript 0.31 to 0.32 s at 127 to 130 MB; `status --full` Rust 0.32 s at 39.5 MB, TypeScript 0.33 to 0.35 s at 127 to 133 MB; no daemon, with the notice: Rust 0.36 to 0.37 s at 32.1 MB, TypeScript 0.55 to 0.57 s at 163 MB.
- Nothing from the store was copied into the repository; the captured outputs were deleted after the comparison.

## Release binary size

| | bytes | stripped |
|---|---|---|
| row 032-08 (`status --json`) | 9,986,672 | 8,260,080 |
| this row | 11,270,040 | 9,235,320 |

## Shared Node pin (032-49, spec 018 D19)

`src/snapshot/shared.rs` keeps the newest import's two Node versions and
`notCurrent.environment` count, the count of Node-only imports, and the
policy root. It does so only with `shared.ref` and a Node difference on the
newest import with a file here. An older difference alone does not count.
The store read includes D21. After `timing::read` returns, `open::read_status`
finishes only the successful attempt, filling `shared` in place in the order
`ref`, optional `node`, optional `squeal`. Both renderers use that one result.

`Request.pinned_node` takes that root and returns `io::Result<PinnedNode>`.
A registered caller can supply its own `WorktreeEnv::pinned_node` for that
root. The standalone CLI has no session Node executable. It registers the
caller's OS environment on demand and uses 032-44's manager and PATH search,
not a daemon identity or a mandatory `node` on PATH. It takes an absolute
`HOME` or the password database home, the first absolute `TMPDIR`, `TMP`,
`TEMP` or `/tmp`. Registration errors make the read unavailable. Probe
failures are not registration errors: see `../squeal-worktree/NOTES.md` for
search limits and the `missing` result. Pin files and the `node` setting
are read after the snapshot, so can reflect a later edit.

`test/contracts/cli/status-shared.ts` covers all six states and both pinned
messages, including D19 and D21 together. `status-pin.test.ts` runs the Rust
binary from a subdirectory. A PATH shim records the root and waits while a
writer advances revision 2 to 3 and runs `wal_checkpoint(TRUNCATE)` with zero
busy timeout. Expected: `(0, 0, 0)`, one probe, the resolved pin and revision
2. Agreement and no ref make zero calls, including under `--full`.
